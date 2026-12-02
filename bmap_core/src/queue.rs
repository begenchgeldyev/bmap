use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, VecDeque};

use crate::model::BmapModel;
use crate::rng::SplitMix64;
use crate::simulation::sample_marked_transition;

#[derive(Clone, Debug)]
pub struct QueueParams {
    pub servers: usize,
    pub service_rate: f64,
    pub strict_fifo: bool,
}

#[derive(Clone, Debug)]
pub struct BatchSizeStats {
    pub batch_size: usize,
    pub packets: u64,
    pub delayed: u64,
    pub mean_waiting_time: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct QueueStatistics {
    pub packets_arrived: u64,
    pub requests_arrived: u64,
    pub packets_served: u64,
    pub packets_delayed: u64,
    pub mean_waiting_time: Option<f64>,
    pub mean_waiting_time_delayed: Option<f64>,
    pub max_waiting_time: f64,
    pub mean_busy_servers: f64,
    pub utilization: f64,
    pub mean_packets_in_queue: f64,
    pub mean_requests_in_queue: f64,
    pub packets_left_in_queue: u64,
    pub requests_left_in_queue: u64,
    pub by_batch_size: Vec<BatchSizeStats>,
}

#[derive(Clone, Debug)]
pub enum QueueEventKind {
    PacketArrival {
        from_state: usize,
        to_state: usize,
        batch_size: usize,
    },
    ServiceStart {
        batch_size: usize,
        waiting_time: f64,
    },
    RequestCompletion,
}

#[derive(Clone, Debug)]
pub struct QueueTraceRecord {
    pub index: u64,
    pub time: f64,
    pub kind: QueueEventKind,
    pub free_servers: usize,
    pub queue_length: usize,
}

#[derive(Clone, Debug)]
pub struct QueueSimulation {
    pub statistics: QueueStatistics,
    pub trace: Vec<QueueTraceRecord>,
}

pub fn simulate_queue(
    model: &BmapModel,
    params: &QueueParams,
    horizon: f64,
    initial_state: usize,
    seed: u64,
    trace_limit: usize,
) -> Result<QueueSimulation, String> {
    if !horizon.is_finite() || horizon <= 0.0 {
        return Err(format!(
            "Время моделирования T должно быть конечным положительным числом, получено {}",
            horizon
        ));
    }
    if initial_state >= model.n {
        return Err(format!(
            "Начальное состояние {} вне диапазона 0..{}",
            initial_state,
            model.n - 1
        ));
    }
    if params.servers < 1 {
        return Err("Число приборов должно быть не меньше 1".to_string());
    }
    if !params.service_rate.is_finite() || params.service_rate <= 0.0 {
        return Err(format!(
            "Параметр mu должен быть конечным положительным числом, получено {}",
            params.service_rate
        ));
    }

    for batch_size in 1..=model.k_max {
        if batch_size <= params.servers {
            continue;
        }
        let has_positive_probability =
            (0..model.n).any(|i| (0..model.n).any(|j| model.probability(i, j, batch_size) > 0.0));
        if has_positive_probability {
            return Err(format!(
                "Пакет размера {} не может быть обслужен: приборов всего {}. Уменьшите K или увеличьте число приборов",
                batch_size, params.servers
            ));
        }
    }

    let mut simulator = Simulator::new(model, params, horizon, initial_state, seed, trace_limit)?;
    simulator.run()?;
    Ok(simulator.finish())
}

#[derive(Clone, Debug)]
struct QueuedPacket {
    arrival_time: f64,
    size: usize,
}

#[derive(Clone, Debug)]
struct Completion {
    time: f64,
    sequence: u64,
}

impl PartialEq for Completion {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Completion {}

impl PartialOrd for Completion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Completion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.time
            .total_cmp(&other.time)
            .then(self.sequence.cmp(&other.sequence))
    }
}

#[derive(Clone, Debug)]
struct BatchAccumulator {
    packets: u64,
    served: u64,
    delayed: u64,
    waiting_sum: f64,
}

struct Simulator<'a> {
    model: &'a BmapModel,
    service_rate: f64,
    servers: usize,
    strict_fifo: bool,
    horizon: f64,
    rng: SplitMix64,
    time: f64,
    state: usize,
    next_arrival: f64,
    busy_servers: usize,
    queue: VecDeque<QueuedPacket>,
    queued_requests: u64,
    completions: BinaryHeap<Reverse<Completion>>,
    completion_sequence: u64,
    busy_area: f64,
    packets_in_queue_area: f64,
    requests_in_queue_area: f64,
    packets_arrived: u64,
    requests_arrived: u64,
    packets_served: u64,
    packets_delayed: u64,
    waiting_sum: f64,
    waiting_sum_delayed: f64,
    max_waiting_time: f64,
    batches: Vec<BatchAccumulator>,
    trace: Vec<QueueTraceRecord>,
    trace_limit: usize,
    trace_index: u64,
}

impl<'a> Simulator<'a> {
    fn new(
        model: &'a BmapModel,
        params: &QueueParams,
        horizon: f64,
        initial_state: usize,
        seed: u64,
        trace_limit: usize,
    ) -> Result<Self, String> {
        let mut rng = SplitMix64::new(seed);
        let sojourn = sample_exponential(&mut rng, model.lambdas[initial_state])?;
        let mut batches = Vec::with_capacity(model.k_max);
        for _ in 1..=model.k_max {
            batches.push(BatchAccumulator {
                packets: 0,
                served: 0,
                delayed: 0,
                waiting_sum: 0.0,
            });
        }

        Ok(Self {
            model,
            service_rate: params.service_rate,
            servers: params.servers,
            strict_fifo: params.strict_fifo,
            horizon,
            rng,
            time: 0.0,
            state: initial_state,
            next_arrival: sojourn,
            busy_servers: 0,
            queue: VecDeque::new(),
            queued_requests: 0,
            completions: BinaryHeap::new(),
            completion_sequence: 0,
            busy_area: 0.0,
            packets_in_queue_area: 0.0,
            requests_in_queue_area: 0.0,
            packets_arrived: 0,
            requests_arrived: 0,
            packets_served: 0,
            packets_delayed: 0,
            waiting_sum: 0.0,
            waiting_sum_delayed: 0.0,
            max_waiting_time: 0.0,
            batches,
            trace: Vec::with_capacity(trace_limit.min(10_000)),
            trace_limit,
            trace_index: 0,
        })
    }

    fn run(&mut self) -> Result<(), String> {
        loop {
            let completion_time = self
                .completions
                .peek()
                .map(|Reverse(item)| item.time)
                .filter(|time| *time <= self.horizon);
            let arrival_in_horizon = self.next_arrival <= self.horizon;

            let (event_time, is_arrival) = match (arrival_in_horizon, completion_time) {
                (false, None) => break,
                (true, None) => (self.next_arrival, true),
                (false, Some(time)) => (time, false),
                (true, Some(time)) if self.next_arrival < time => (self.next_arrival, true),
                (true, Some(time)) => (time, false),
            };

            self.integrate_to(event_time);
            self.time = event_time;

            if is_arrival {
                self.process_arrival()?;
            } else {
                self.process_completion()?;
            }
        }

        self.integrate_to(self.horizon);
        Ok(())
    }

    fn integrate_to(&mut self, target: f64) {
        let duration = target - self.time;
        if duration <= 0.0 {
            return;
        }
        self.busy_area += self.busy_servers as f64 * duration;
        self.packets_in_queue_area += self.queue.len() as f64 * duration;
        self.requests_in_queue_area += self.queued_requests as f64 * duration;
    }

    fn process_arrival(&mut self) -> Result<(), String> {
        let from_state = self.state;
        let (to_state, batch_size) =
            sample_marked_transition(self.model, from_state, &mut self.rng);
        self.state = to_state;

        let free_servers = self.servers - self.busy_servers;
        self.record(
            QueueEventKind::PacketArrival {
                from_state,
                to_state,
                batch_size,
            },
            free_servers,
        );

        if batch_size > 0 {
            self.packets_arrived += 1;
            self.requests_arrived += batch_size as u64;
            self.batches[batch_size - 1].packets += 1;

            let queue_allows_start = !self.strict_fifo || self.queue.is_empty();
            if queue_allows_start && free_servers >= batch_size {
                self.start_packet(
                    QueuedPacket {
                        arrival_time: self.time,
                        size: batch_size,
                    },
                    free_servers,
                )?;
            } else {
                self.queue.push_back(QueuedPacket {
                    arrival_time: self.time,
                    size: batch_size,
                });
                self.queued_requests += batch_size as u64;
            }
        }

        self.schedule_next_arrival()
    }

    fn process_completion(&mut self) -> Result<(), String> {
        if self.completions.pop().is_none() {
            return Err("Календарь завершений опустел неожиданно".to_string());
        }
        self.busy_servers = self
            .busy_servers
            .checked_sub(1)
            .ok_or_else(|| "Число занятых приборов стало отрицательным".to_string())?;

        let free_servers = self.servers - self.busy_servers;
        self.record(QueueEventKind::RequestCompletion, free_servers);
        self.start_queued_packets()
    }

    fn start_queued_packets(&mut self) -> Result<(), String> {
        loop {
            let Some(front) = self.queue.front() else {
                break;
            };
            let size = front.size;
            let free_servers = self.servers - self.busy_servers;
            if free_servers < size {
                break;
            }
            let packet = self
                .queue
                .pop_front()
                .ok_or_else(|| "Очередь опустела неожиданно".to_string())?;
            self.queued_requests -= size as u64;
            self.start_packet(packet, free_servers)?;
        }
        Ok(())
    }

    fn start_packet(&mut self, packet: QueuedPacket, free_servers: usize) -> Result<(), String> {
        let waiting_time = self.time - packet.arrival_time;
        self.record(
            QueueEventKind::ServiceStart {
                batch_size: packet.size,
                waiting_time,
            },
            free_servers,
        );

        self.busy_servers += packet.size;
        self.packets_served += 1;
        self.waiting_sum += waiting_time;
        if waiting_time > 0.0 {
            self.packets_delayed += 1;
            self.waiting_sum_delayed += waiting_time;
        }
        if waiting_time > self.max_waiting_time {
            self.max_waiting_time = waiting_time;
        }

        let accumulator = &mut self.batches[packet.size - 1];
        accumulator.served += 1;
        accumulator.waiting_sum += waiting_time;
        if waiting_time > 0.0 {
            accumulator.delayed += 1;
        }

        for _ in 0..packet.size {
            let completion_time = self.time + sample_exponential(&mut self.rng, self.service_rate)?;
            if !completion_time.is_finite() || completion_time <= self.time {
                return Err(format!(
                    "Не удалось получить корректный момент завершения обслуживания: {}",
                    completion_time
                ));
            }
            self.completion_sequence += 1;
            self.completions.push(Reverse(Completion {
                time: completion_time,
                sequence: self.completion_sequence,
            }));
        }

        Ok(())
    }

    fn schedule_next_arrival(&mut self) -> Result<(), String> {
        let sojourn = sample_exponential(&mut self.rng, self.model.lambdas[self.state])?;
        let next_arrival = self.time + sojourn;
        if !next_arrival.is_finite() || next_arrival <= self.time {
            return Err(format!(
                "Численная ошибка при планировании поступления: t={}, tau={}",
                self.time, sojourn
            ));
        }
        self.next_arrival = next_arrival;
        Ok(())
    }

    fn record(&mut self, kind: QueueEventKind, free_servers: usize) {
        self.trace_index += 1;
        if self.trace.len() >= self.trace_limit {
            return;
        }
        self.trace.push(QueueTraceRecord {
            index: self.trace_index,
            time: self.time,
            kind,
            free_servers,
            queue_length: self.queue.len(),
        });
    }

    fn finish(self) -> QueueSimulation {
        let packets_served = self.packets_served;
        let packets_delayed = self.packets_delayed;
        let by_batch_size = self
            .batches
            .into_iter()
            .enumerate()
            .map(|(index, accumulator)| BatchSizeStats {
                batch_size: index + 1,
                packets: accumulator.packets,
                delayed: accumulator.delayed,
                mean_waiting_time: if accumulator.served > 0 {
                    Some(accumulator.waiting_sum / accumulator.served as f64)
                } else {
                    None
                },
            })
            .collect();

        let statistics = QueueStatistics {
            packets_arrived: self.packets_arrived,
            requests_arrived: self.requests_arrived,
            packets_served,
            packets_delayed,
            mean_waiting_time: if packets_served > 0 {
                Some(self.waiting_sum / packets_served as f64)
            } else {
                None
            },
            mean_waiting_time_delayed: if packets_delayed > 0 {
                Some(self.waiting_sum_delayed / packets_delayed as f64)
            } else {
                None
            },
            max_waiting_time: self.max_waiting_time,
            mean_busy_servers: self.busy_area / self.horizon,
            utilization: self.busy_area / (self.servers as f64 * self.horizon),
            mean_packets_in_queue: self.packets_in_queue_area / self.horizon,
            mean_requests_in_queue: self.requests_in_queue_area / self.horizon,
            packets_left_in_queue: self.queue.len() as u64,
            requests_left_in_queue: self.queued_requests,
            by_batch_size,
        };

        QueueSimulation {
            statistics,
            trace: self.trace,
        }
    }
}

fn sample_exponential(rng: &mut SplitMix64, rate: f64) -> Result<f64, String> {
    let uniform = rng.next_f64_open01();
    let value = -uniform.ln() / rate;
    if !value.is_finite() || value <= 0.0 {
        return Err(format!(
            "Не удалось получить корректную экспоненциальную выдержку: {}",
            value
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::path::Path;

    use super::{simulate_queue, QueueEventKind, QueueParams, QueueSimulation};
    use crate::model::BmapModel;

    fn poisson_model(rate: f64) -> BmapModel {
        BmapModel::new(1, 1, vec![rate], vec![0.0, 1.0]).unwrap()
    }

    fn config_path() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("model.cfg")
    }

    fn erlang_c(rate: f64, service_rate: f64, servers: usize) -> f64 {
        let offered_load = rate / service_rate;
        let mut factorial = 1.0;
        let mut partial_sum = 0.0;
        for j in 0..servers {
            if j > 0 {
                factorial *= j as f64;
            }
            partial_sum += offered_load.powi(j as i32) / factorial;
        }
        let factorial_n = factorial * servers as f64;
        let tail = offered_load.powi(servers as i32) / factorial_n * servers as f64
            / (servers as f64 - offered_load);
        tail / (partial_sum + tail)
    }

    #[test]
    fn poisson_single_server_matches_mm1() {
        let model = poisson_model(0.7);
        let params = QueueParams {
            servers: 1,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let simulation = simulate_queue(&model, &params, 1_000_000.0, 0, 10_007, 0).unwrap();
        let estimate = simulation.statistics.mean_waiting_time.unwrap();
        let theoretical = 0.7 / (1.0 - 0.7);
        assert!(
            (estimate - theoretical).abs() / theoretical < 0.02,
            "W_hat = {}, W_q = {}",
            estimate,
            theoretical
        );
    }

    #[test]
    fn poisson_multi_server_matches_erlang_c() {
        let rate = 8.0;
        let service_rate = 1.0;
        let servers = 10;
        let model = poisson_model(rate);
        let params = QueueParams {
            servers,
            service_rate,
            strict_fifo: false,
        };
        let simulation = simulate_queue(&model, &params, 1_000_000.0, 0, 20_260_930, 0).unwrap();
        let estimate = simulation.statistics.mean_waiting_time.unwrap();
        let probability_wait = erlang_c(rate, service_rate, servers);
        let theoretical = probability_wait / (servers as f64 * service_rate - rate);
        // Допуск 2 % — регрессионный: фактические отклонения здесь 0.16–0.60 %.
        assert!(
            (estimate - theoretical).abs() / theoretical < 0.02,
            "W_hat = {}, W_q = {}, C = {}",
            estimate,
            theoretical,
            probability_wait
        );
    }

    #[test]
    fn arrival_load_is_consistent() {
        let model = BmapModel::from_file(&config_path()).unwrap();
        let params = QueueParams {
            servers: 3,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let horizon = 200_000.0;
        let simulation = simulate_queue(&model, &params, horizon, 0, 10_007, 0).unwrap();
        let statistics = &simulation.statistics;
        let offered_load = statistics.requests_arrived as f64 / horizon / params.service_rate;
        assert!(
            (statistics.mean_busy_servers - offered_load).abs() / offered_load < 0.05,
            "mean_busy_servers = {}, offered_load = {}",
            statistics.mean_busy_servers,
            offered_load
        );
    }

    #[test]
    fn packets_start_in_arrival_order() {
        let model = BmapModel::from_file(&config_path()).unwrap();
        let params = QueueParams {
            servers: 3,
            service_rate: 1.0,
            strict_fifo: true,
        };
        let trace_limit = 10_000_000;
        let simulation = simulate_queue(&model, &params, 2000.0, 0, 10_007, trace_limit).unwrap();
        assert!(simulation.trace.len() < trace_limit);

        let mut queue = VecDeque::new();
        for record in &simulation.trace {
            match record.kind {
                QueueEventKind::PacketArrival { batch_size, .. } => {
                    if batch_size > 0 {
                        queue.push_back(batch_size);
                    }
                }
                QueueEventKind::ServiceStart { batch_size, .. } => {
                    assert!(
                        record.free_servers >= batch_size,
                        "Старт пакета размера {} при {} свободных приборах",
                        batch_size,
                        record.free_servers
                    );
                    assert_eq!(
                        queue.front().copied(),
                        Some(batch_size),
                        "Пакет размера {} начал обслуживание вне порядка поступления",
                        batch_size
                    );
                    queue.pop_front();
                }
                QueueEventKind::RequestCompletion => {}
            }
        }

        let statistics = &simulation.statistics;
        assert_eq!(queue.len() as u64, statistics.packets_left_in_queue);
        assert_eq!(
            statistics.packets_served + statistics.packets_left_in_queue,
            statistics.packets_arrived
        );
        assert!(statistics.packets_served > 0);
        assert!(statistics.packets_delayed > 0);
    }

    #[test]
    fn zero_batch_model_produces_no_packets() {
        let model = BmapModel::new(1, 1, vec![1.0], vec![1.0, 0.0]).unwrap();
        let params = QueueParams {
            servers: 1,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let simulation = simulate_queue(&model, &params, 1000.0, 0, 1, 10_000).unwrap();
        let statistics = &simulation.statistics;
        assert_eq!(statistics.packets_arrived, 0);
        assert_eq!(statistics.packets_served, 0);
        assert_eq!(statistics.mean_waiting_time, None);
        assert_eq!(statistics.mean_busy_servers, 0.0);
        assert!(simulation
            .trace
            .iter()
            .all(|record| !matches!(record.kind, QueueEventKind::ServiceStart { .. })));
    }

    #[test]
    fn queue_area_matches_waiting_sum() {
        let model = BmapModel::from_file(&config_path()).unwrap();
        let params = QueueParams {
            servers: 3,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let horizon = 200_000.0;
        let simulation = simulate_queue(&model, &params, horizon, 0, 10_007, 0).unwrap();
        let statistics = &simulation.statistics;
        let lambda_served = statistics.packets_served as f64 / horizon;
        let waiting_mass = lambda_served * statistics.mean_waiting_time.unwrap();
        let in_queue_mass = statistics.mean_packets_in_queue;
        assert!(waiting_mass > 0.0);
        let deviation = (in_queue_mass - waiting_mass).abs() / waiting_mass;
        assert!(
            deviation < 0.05,
            "L_q = {}, lambda_served * W_q = {}, расхождение = {}",
            in_queue_mass,
            waiting_mass,
            deviation
        );
    }

    #[test]
    fn single_packet_size_matches_mg1() {
        let lambda = 0.2;
        let model = BmapModel::new(1, 3, vec![lambda], vec![0.0, 0.0, 0.0, 1.0]).unwrap();
        let params = QueueParams {
            servers: 3,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let simulation = simulate_queue(&model, &params, 1_000_000.0, 0, 20_260_930, 0).unwrap();
        let estimate = simulation.statistics.mean_waiting_time.unwrap();
        let mean_service = 11.0 / 6.0;
        let second_moment_service = 170.0 / 36.0;
        let theoretical = lambda * second_moment_service / (2.0 * (1.0 - lambda * mean_service));
        assert!(
            (estimate - theoretical).abs() / theoretical < 0.03,
            "W_hat = {}, W_q = {}",
            estimate,
            theoretical
        );
    }

    #[test]
    fn strict_fifo_delays_more_packets() {
        let model = BmapModel::from_file(&config_path()).unwrap();
        let horizon = 200_000.0;
        let literal = simulate_queue(
            &model,
            &QueueParams {
                servers: 3,
                service_rate: 1.0,
                strict_fifo: false,
            },
            horizon,
            0,
            10_007,
            0,
        )
        .unwrap();
        let strict = simulate_queue(
            &model,
            &QueueParams {
                servers: 3,
                service_rate: 1.0,
                strict_fifo: true,
            },
            horizon,
            0,
            10_007,
            0,
        )
        .unwrap();
        assert!(strict.statistics.packets_delayed >= literal.statistics.packets_delayed);
        assert!(
            strict.statistics.mean_waiting_time.unwrap()
                >= literal.statistics.mean_waiting_time.unwrap()
        );
    }

    fn overtakes_queue(simulation: &QueueSimulation) -> usize {
        let trace = &simulation.trace;
        trace
            .iter()
            .enumerate()
            .filter(|(index, record)| {
                let QueueEventKind::PacketArrival { batch_size, .. } = record.kind else {
                    return false;
                };
                if batch_size == 0 || record.queue_length == 0 {
                    return false;
                }
                matches!(
                    trace.get(index + 1),
                    Some(next) if next.time == record.time
                        && matches!(
                            next.kind,
                            QueueEventKind::ServiceStart {
                                batch_size: started,
                                waiting_time,
                            } if started == batch_size && waiting_time == 0.0
                        )
                )
            })
            .count()
    }

    #[test]
    fn literal_mode_allows_overtaking() {
        let model = BmapModel::from_file(&config_path()).unwrap();
        let horizon = 20_000.0;
        let run = |strict_fifo: bool| {
            simulate_queue(
                &model,
                &QueueParams {
                    servers: 3,
                    service_rate: 1.0,
                    strict_fifo,
                },
                horizon,
                0,
                10_007,
                usize::MAX,
            )
            .unwrap()
        };

        let literal = run(false);
        let strict = run(true);
        let literal_overtakes = overtakes_queue(&literal);
        let strict_overtakes = overtakes_queue(&strict);

        assert!(
            literal_overtakes > 0,
            "Пакет ни разу не обогнал очередь без strict_fifo: {} обгонов",
            literal_overtakes
        );
        assert_eq!(
            strict_overtakes, 0,
            "При strict_fifo найдено {} обгонов очереди",
            strict_overtakes
        );
    }

    #[test]
    fn rejects_batch_larger_than_servers() {
        let model = BmapModel::new(1, 3, vec![1.0], vec![0.0, 0.0, 0.0, 1.0]).unwrap();
        let params = QueueParams {
            servers: 2,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let error = simulate_queue(&model, &params, 100.0, 0, 1, 0).unwrap_err();
        assert!(error.contains("не может быть обслужен"));
    }

    #[test]
    fn no_partial_service_start() {
        let model = BmapModel::from_file(&config_path()).unwrap();
        let params = QueueParams {
            servers: 3,
            service_rate: 1.0,
            strict_fifo: false,
        };
        let simulation = simulate_queue(&model, &params, 500.0, 0, 10_007, 100_000).unwrap();
        let mut busy = 0_usize;
        let mut started = 0_usize;
        for record in &simulation.trace {
            match record.kind {
                QueueEventKind::ServiceStart { batch_size, .. } => {
                    assert_eq!(record.free_servers + busy, params.servers);
                    assert!(record.free_servers >= batch_size);
                    busy += batch_size;
                    started += 1;
                }
                QueueEventKind::RequestCompletion => {
                    busy -= 1;
                    assert_eq!(record.free_servers + busy, params.servers);
                }
                QueueEventKind::PacketArrival { .. } => {}
            }
        }
        assert!(started > 0);
    }
}
