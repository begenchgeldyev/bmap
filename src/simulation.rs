use crate::model::BmapModel;
use crate::rng::SplitMix64;

#[derive(Clone, Debug)]
pub struct TraceRecord {
    pub transition_index: u64,
    pub time: f64,
    pub from_state: usize,
    pub to_state: usize,
    pub batch_size: usize,
    pub sojourn: f64,
}

#[derive(Clone, Debug)]
pub struct SimulationResult {
    pub horizon: f64,
    pub final_state: usize,
    pub time_in_state: Vec<f64>,
    pub transitions_from_state: Vec<u64>,
    pub transition_counts: Vec<u64>,
    pub transition_epochs: u64,
    pub arrival_batches: u64,
    pub arrived_events: u64,
    pub trace: Vec<TraceRecord>,
}

impl SimulationResult {
    pub fn transition_count(
        &self,
        model: &BmapModel,
        i: usize,
        j: usize,
        k: usize,
    ) -> u64 {
        self.transition_counts[model.flat_index(i, j, k)]
    }
}

/// Выполняет дискретно-событийное моделирование до момента `horizon`.
pub fn simulate(
    model: &BmapModel,
    horizon: f64,
    initial_state: usize,
    seed: u64,
    trace_limit: usize,
) -> Result<SimulationResult, String> {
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

    let mut rng = SplitMix64::new(seed);
    let mut time = 0.0;
    let mut state = initial_state;
    let mut time_in_state = vec![0.0; model.n];
    let mut transitions_from_state = vec![0_u64; model.n];
    let mut transition_counts = vec![0_u64; model.probability_count()];
    let mut transition_epochs = 0_u64;
    let mut arrival_batches = 0_u64;
    let mut arrived_events = 0_u64;
    let mut trace = Vec::with_capacity(trace_limit.min(10_000));

    while time < horizon {
        let lambda = model.lambdas[state];
        let sojourn = -rng.next_f64_open01().ln() / lambda;
        if !sojourn.is_finite() || sojourn <= 0.0 {
            return Err(format!(
                "Не удалось получить корректную длительность в состоянии {}: {}",
                state, sojourn
            ));
        }
        let next_time = time + sojourn;
        if !next_time.is_finite() || next_time <= time {
            return Err(format!(
                "Численная ошибка при обновлении времени: t={}, tau={}",
                time, sojourn
            ));
        }

        if next_time > horizon {
            time_in_state[state] += horizon - time;
            time = horizon;
            break;
        }

        let from_state = state;
        time_in_state[from_state] += sojourn;
        time = next_time;

        let (to_state, batch_size) = sample_marked_transition(model, from_state, &mut rng);
        transitions_from_state[from_state] += 1;
        transition_counts[model.flat_index(from_state, to_state, batch_size)] += 1;
        transition_epochs += 1;

        if batch_size > 0 {
            arrival_batches += 1;
            arrived_events += batch_size as u64;
        }

        if trace.len() < trace_limit {
            trace.push(TraceRecord {
                transition_index: transition_epochs,
                time,
                from_state,
                to_state,
                batch_size,
                sojourn,
            });
        }

        state = to_state;
    }

    Ok(SimulationResult {
        horizon,
        final_state: state,
        time_in_state,
        transitions_from_state,
        transition_counts,
        transition_epochs,
        arrival_batches,
        arrived_events,
        trace,
    })
}

fn sample_marked_transition(
    model: &BmapModel,
    state: usize,
    rng: &mut SplitMix64,
) -> (usize, usize) {
    let row = model.source_row(state);
    let choice = rng.next_f64_open01();
    let mut cumulative = 0.0;
    let mut selected_index = row.len() - 1;

    for (index, &probability) in row.iter().enumerate() {
        cumulative += probability;
        if choice < cumulative {
            selected_index = index;
            break;
        }
    }

    let batch_count = model.k_max + 1;
    let to_state = selected_index / batch_count;
    let batch_size = selected_index % batch_count;
    (to_state, batch_size)
}

#[cfg(test)]
mod tests {
    use super::simulate;
    use crate::model::BmapModel;

    #[test]
    fn simulation_accumulates_exact_horizon() {
        let model = BmapModel::new(1, 0, vec![2.0], vec![1.0]).unwrap();
        let result = simulate(&model, 100.0, 0, 42, 10).unwrap();
        assert!((result.time_in_state[0] - 100.0).abs() < 1.0e-10);
        assert_eq!(result.transition_epochs, result.transitions_from_state[0]);
    }
}
