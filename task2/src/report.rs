use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::Path;

use bmap_core::model::BmapModel;
use bmap_core::queue::{
    BatchSizeStats, QueueEventKind, QueueParams, QueueSimulation, QueueStatistics,
};

pub fn write_results(
    output_dir: &Path,
    config_path: &Path,
    model: &BmapModel,
    params: &QueueParams,
    horizon: f64,
    seed: u64,
    initial_state: usize,
    simulation: &QueueSimulation,
) -> Result<(), String> {
    fs::create_dir_all(output_dir).map_err(|error| {
        format!(
            "Не удалось создать каталог результатов '{}': {}",
            output_dir.display(),
            error
        )
    })?;

    write_text(
        &output_dir.join("report.txt"),
        &build_text_report(
            config_path,
            model,
            params,
            horizon,
            seed,
            initial_state,
            &simulation.statistics,
            simulation.trace.len(),
        ),
    )?;
    write_text(
        &output_dir.join("summary.csv"),
        &build_summary_csv(
            model,
            params,
            horizon,
            seed,
            initial_state,
            &simulation.statistics,
        ),
    )?;
    write_text(
        &output_dir.join("wait_by_batch_size.csv"),
        &build_batch_csv(&simulation.statistics.by_batch_size),
    )?;
    write_text(&output_dir.join("trace.csv"), &build_trace_csv(simulation))?;

    Ok(())
}

fn build_text_report(
    config_path: &Path,
    model: &BmapModel,
    params: &QueueParams,
    horizon: f64,
    seed: u64,
    initial_state: usize,
    statistics: &QueueStatistics,
    trace_records: usize,
) -> String {
    let mut report = String::new();

    writeln!(
        report,
        "ЗАДАНИЕ 2. МОДЕЛИРОВАНИЕ СМО С ПАКЕТНЫМ ОБСЛУЖИВАНИЕМ BMAP-ЗАЯВОК"
    )
    .unwrap();
    writeln!(
        report,
        "=============================================================="
    )
    .unwrap();
    writeln!(report).unwrap();

    writeln!(report, "1. Параметры запуска").unwrap();
    writeln!(report, "--------------------").unwrap();
    writeln!(report, "Файл модели: {}", config_path.display()).unwrap();
    writeln!(report, "Число состояний n = {}", model.n).unwrap();
    writeln!(report, "Максимальный размер пакета K = {}", model.k_max).unwrap();
    writeln!(
        report,
        "Интенсивности lambda = {}",
        format_values(&model.lambdas, 6)
    )
    .unwrap();
    writeln!(
        report,
        "Интенсивность обслуживания μ = {:.6}",
        params.service_rate
    )
    .unwrap();
    writeln!(report, "Число приборов = {}", params.servers).unwrap();
    writeln!(report, "Горизонт моделирования T = {:.6}", horizon).unwrap();
    writeln!(report, "Seed = {}", seed).unwrap();
    writeln!(report, "Начальное состояние = {}", initial_state).unwrap();
    writeln!(report).unwrap();

    writeln!(report, "2. Дисциплина обслуживания").unwrap();
    writeln!(report, "---------------------------").unwrap();
    writeln!(
        report,
        "BMAP-поток задаёт пакеты из k заявок (k = 0…K). Пакет с k > 0 при"
    )
    .unwrap();
    writeln!(
        report,
        "поступлении занимает k свободных приборов, если их не меньше k,"
    )
    .unwrap();
    writeln!(
        report,
        "и начинает обслуживание; иначе он встаёт в конец неограниченной"
    )
    .unwrap();
    writeln!(
        report,
        "очереди FIFO. Пакеты начинают обслуживание только целиком: после"
    )
    .unwrap();
    writeln!(
        report,
        "каждого освобождения прибора голова очереди стартует, если"
    )
    .unwrap();
    writeln!(
        report,
        "свободных приборов не меньше её размера. Заявки одного пакета"
    )
    .unwrap();
    writeln!(
        report,
        "обслуживаются независимо, время обслуживания каждой —"
    )
    .unwrap();
    writeln!(
        report,
        "экспоненциальное с параметром μ. Пакеты, оставшиеся в очереди"
    )
    .unwrap();
    writeln!(report, "при t = T, считаются право-цензурированными.").unwrap();
    writeln!(report).unwrap();
    writeln!(
        report,
        "Дисциплина: {}",
        discipline_text(params.strict_fifo)
    )
    .unwrap();
    writeln!(report).unwrap();

    writeln!(report, "2.1. Принятые допущения").unwrap();
    writeln!(report, "-----------------------").unwrap();
    if params.strict_fifo {
        writeln!(
            report,
            "1. Очередь строго FIFO: пакет, поступивший при непустой очереди, встаёт"
        )
        .unwrap();
        writeln!(
            report,
            "   в хвост, даже если для него самого свободных приборов достаточно"
        )
        .unwrap();
        writeln!(report, "   (обгона нет).").unwrap();
    } else {
        writeln!(
            report,
            "1. При непустой очереди новый пакет может начать обслуживание раньше"
        )
        .unwrap();
        writeln!(
            report,
            "   стоящих в ней, если для него достаточно свободных приборов (обгон"
        )
        .unwrap();
        writeln!(
            report,
            "   разрешён; строгий запрет обгона задаётся флагом --strict-fifo)."
        )
        .unwrap();
    }
    writeln!(
        report,
        "2. Пакет с k = 0 считается эпохой управляющего процесса без поступления."
    )
    .unwrap();
    writeln!(
        report,
        "3. Конфигурация, где пакет с положительной вероятностью требует больше"
    )
    .unwrap();
    writeln!(report, "   приборов, чем есть, отклоняется с ошибкой.").unwrap();
    writeln!(report).unwrap();

    writeln!(report, "3. Сводка процесса").unwrap();
    writeln!(report, "-------------------").unwrap();
    writeln!(report, "Пакетов поступило = {}", statistics.packets_arrived).unwrap();
    writeln!(report, "Заявок поступило = {}", statistics.requests_arrived).unwrap();
    writeln!(
        report,
        "Пакетов начали обслуживание = {}",
        statistics.packets_served
    )
    .unwrap();
    writeln!(
        report,
        "Пакетов ожидали обслуживания = {}",
        statistics.packets_delayed
    )
    .unwrap();
    writeln!(
        report,
        "Доля ожидавших пакетов (от начавших обслуживание к t = T) = {:.6}",
        ratio(statistics.packets_delayed, statistics.packets_served)
    )
    .unwrap();
    writeln!(
        report,
        "Доля пакетов, не начавших обслуживание к t = T = {:.6}",
        ratio(statistics.packets_left_in_queue, statistics.packets_arrived)
    )
    .unwrap();
    writeln!(
        report,
        "Среднее число занятых приборов = {:.6}",
        statistics.mean_busy_servers
    )
    .unwrap();
    writeln!(report, "Загрузка приборов = {:.6}", statistics.utilization).unwrap();
    writeln!(
        report,
        "Среднее число пакетов в очереди = {:.6}",
        statistics.mean_packets_in_queue
    )
    .unwrap();
    writeln!(
        report,
        "Среднее число заявок в очереди = {:.6}",
        statistics.mean_requests_in_queue
    )
    .unwrap();
    writeln!(
        report,
        "Среднее время простоя пакета в очереди = {}",
        format_optional(statistics.mean_waiting_time, 6)
    )
    .unwrap();
    writeln!(
        report,
        "Максимальное время простоя = {:.6}",
        statistics.max_waiting_time
    )
    .unwrap();
    writeln!(
        report,
        "Пакетов осталось в очереди при t = T = {}",
        statistics.packets_left_in_queue
    )
    .unwrap();
    writeln!(
        report,
        "Заявок осталось в очереди при t = T = {}",
        statistics.requests_left_in_queue
    )
    .unwrap();
    writeln!(
        report,
        "В trace.csv записано первых {} событий.",
        trace_records
    )
    .unwrap();
    writeln!(report).unwrap();

    writeln!(report, "4. Показатели по размерам пакета").unwrap();
    writeln!(report, "---------------------------------").unwrap();
    writeln!(report, "   k   packets    delayed   mean_waiting_time").unwrap();
    for stats in &statistics.by_batch_size {
        writeln!(
            report,
            "{:>4}  {:>8}  {:>9}  {:>17}",
            stats.batch_size,
            stats.packets,
            stats.delayed,
            format_optional(stats.mean_waiting_time, 6)
        )
        .unwrap();
    }

    report
}

fn build_summary_csv(
    model: &BmapModel,
    params: &QueueParams,
    horizon: f64,
    seed: u64,
    initial_state: usize,
    statistics: &QueueStatistics,
) -> String {
    let mut csv = String::from(
        "n;k_max;lambdas;mu;servers;strict_fifo;simulation_time;seed;initial_state;packets_arrived;requests_arrived;packets_served;packets_delayed;mean_waiting_time;mean_waiting_time_delayed;max_waiting_time;mean_busy_servers;utilization;mean_packets_in_queue;mean_requests_in_queue;packets_left_in_queue;requests_left_in_queue\n",
    );
    writeln!(
        csv,
        "{};{};{};{:.6};{};{};{:.6};{};{};{};{};{};{};{};{};{:.6};{:.6};{:.6};{:.6};{:.6};{};{}",
        model.n,
        model.k_max,
        format_values(&model.lambdas, 6),
        params.service_rate,
        params.servers,
        params.strict_fifo as u8,
        horizon,
        seed,
        initial_state,
        statistics.packets_arrived,
        statistics.requests_arrived,
        statistics.packets_served,
        statistics.packets_delayed,
        csv_optional(statistics.mean_waiting_time),
        csv_optional(statistics.mean_waiting_time_delayed),
        statistics.max_waiting_time,
        statistics.mean_busy_servers,
        statistics.utilization,
        statistics.mean_packets_in_queue,
        statistics.mean_requests_in_queue,
        statistics.packets_left_in_queue,
        statistics.requests_left_in_queue
    )
    .unwrap();
    csv
}

fn build_batch_csv(batches: &[BatchSizeStats]) -> String {
    let mut csv = String::from("k;packets;delayed;mean_waiting_time\n");
    for stats in batches {
        writeln!(
            csv,
            "{};{};{};{}",
            stats.batch_size,
            stats.packets,
            stats.delayed,
            csv_optional(stats.mean_waiting_time)
        )
        .unwrap();
    }
    csv
}

fn build_trace_csv(simulation: &QueueSimulation) -> String {
    let mut csv = String::from(
        "index;time;kind;from_state;to_state;batch_size;waiting_time;free_servers;queue_length\n",
    );
    for record in &simulation.trace {
        let (kind, from_state, to_state, batch_size, waiting_time) = match record.kind {
            QueueEventKind::PacketArrival {
                from_state,
                to_state,
                batch_size,
            } => (
                "packet_arrival",
                from_state.to_string(),
                to_state.to_string(),
                batch_size.to_string(),
                String::new(),
            ),
            QueueEventKind::ServiceStart {
                batch_size,
                waiting_time,
            } => (
                "service_start",
                String::new(),
                String::new(),
                batch_size.to_string(),
                format!("{:.6}", waiting_time),
            ),
            QueueEventKind::RequestCompletion => (
                "request_completion",
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ),
        };
        writeln!(
            csv,
            "{};{:.6};{};{};{};{};{};{};{}",
            record.index,
            record.time,
            kind,
            from_state,
            to_state,
            batch_size,
            waiting_time,
            record.free_servers,
            record.queue_length
        )
        .unwrap();
    }
    csv
}

fn discipline_text(strict_fifo: bool) -> &'static str {
    if strict_fifo {
        "строгая FIFO — пакет при непустой очереди встаёт в хвост,\n   даже если для него достаточно свободных приборов"
    } else {
        "пакет стартует при наличии k свободных приборов, поэтому\n   поступивший пакет может обогнать стоящие в очереди; внутри\n   очереди пакеты обслуживаются в порядке поступления"
    }
}

fn format_values(values: &[f64], digits: usize) -> String {
    values
        .iter()
        .map(|value| format!("{:.*}", digits, value))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_optional(value: Option<f64>, digits: usize) -> String {
    match value {
        Some(number) => format!("{:.*}", digits, number),
        None => "N/A".to_string(),
    }
}

fn csv_optional(value: Option<f64>) -> String {
    match value {
        Some(number) => format!("{:.6}", number),
        None => String::new(),
    }
}

fn ratio(numerator: u64, denominator: u64) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text)
        .map_err(|error| format!("Не удалось записать файл '{}': {}", path.display(), error))
}
