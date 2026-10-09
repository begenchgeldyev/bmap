use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::Path;

use crate::estimation::{Estimates, QualitySummary};
use crate::model::BmapModel;
use crate::simulation::SimulationResult;

pub fn write_results(
    output_dir: &Path,
    config_path: &Path,
    model: &BmapModel,
    simulation: &SimulationResult,
    estimates: &Estimates,
    quality: &QualitySummary,
    seed: u64,
    initial_state: usize,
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
            simulation,
            estimates,
            quality,
            seed,
            initial_state,
        ),
    )?;
    write_text(
        &output_dir.join("lambda_estimates.csv"),
        &build_lambda_csv(model, simulation, estimates, quality),
    )?;
    write_text(
        &output_dir.join("probability_estimates.csv"),
        &build_probability_csv(model, simulation, estimates, quality),
    )?;
    write_text(
        &output_dir.join("trace.csv"),
        &build_trace_csv(simulation),
    )?;
    write_text(
        &output_dir.join("summary.csv"),
        &build_summary_csv(model, simulation, quality, seed, initial_state),
    )?;

    Ok(())
}

fn build_text_report(
    config_path: &Path,
    model: &BmapModel,
    simulation: &SimulationResult,
    estimates: &Estimates,
    quality: &QualitySummary,
    seed: u64,
    initial_state: usize,
) -> String {
    let mut report = String::new();

    writeln!(report, "ЗАДАНИЕ 1. ИМИТАЦИОННАЯ МОДЕЛЬ BMAP-ПОТОКА").unwrap();
    writeln!(report, "================================================").unwrap();
    writeln!(report).unwrap();
    writeln!(report, "1. Принятая интерпретация модели").unwrap();
    writeln!(report, "--------------------------------").unwrap();
    writeln!(
        report,
        "В состоянии i длительность очередной выдержки имеет экспоненциальное"
    )
    .unwrap();
    writeln!(
        report,
        "распределение с параметром lambda_i. После окончания выдержки выбирается"
    )
    .unwrap();
    writeln!(
        report,
        "пара (j, k) с вероятностью p_ij^(k): управляющий процесс переходит в"
    )
    .unwrap();
    writeln!(
        report,
        "состояние j, а в поток поступает пакет из k событий. При k=0 пакет не"
    )
    .unwrap();
    writeln!(report, "создаётся. Самопереходы i=j допускаются.").unwrap();
    writeln!(report).unwrap();
    writeln!(report, "Оценки по наблюдаемой реализации:").unwrap();
    writeln!(report, "  lambda_hat_i = N_i / S_i,").unwrap();
    writeln!(
        report,
        "  p_hat_ij^(k) = N_ij^(k) / N_i,"
    )
    .unwrap();
    writeln!(
        report,
        "где S_i - суммарное время в состоянии i, N_i - число завершённых"
    )
    .unwrap();
    writeln!(
        report,
        "выдержек из состояния i, N_ij^(k) - число переходов i->j с пакетом k."
    )
    .unwrap();
    writeln!(
        report,
        "Показатель качества: q(a) = |a - a_hat| / |a|."
    )
    .unwrap();
    writeln!(
        report,
        "Суммарный показатель Q - арифметическое среднее всех определённых q(a)."
    )
    .unwrap();
    writeln!(report).unwrap();

    writeln!(report, "2. Параметры запуска").unwrap();
    writeln!(report, "--------------------").unwrap();
    writeln!(report, "Файл модели: {}", config_path.display()).unwrap();
    writeln!(report, "n = {}", model.n).unwrap();
    writeln!(report, "K = {}", model.k_max).unwrap();
    writeln!(report, "T = {:.6}", simulation.horizon).unwrap();
    writeln!(report, "Начальное состояние = {}", initial_state).unwrap();
    writeln!(report, "Seed = {}", seed).unwrap();
    writeln!(report).unwrap();

    writeln!(report, "3. Сводка реализации").unwrap();
    writeln!(report, "---------------------").unwrap();
    writeln!(
        report,
        "Число внутренних эпох перехода = {}",
        simulation.transition_epochs
    )
    .unwrap();
    writeln!(
        report,
        "Число ненулевых пакетов = {}",
        simulation.arrival_batches
    )
    .unwrap();
    writeln!(
        report,
        "Суммарное число поступивших событий = {}",
        simulation.arrived_events
    )
    .unwrap();
    writeln!(
        report,
        "Средняя интенсивность поступления событий = {:.9}",
        simulation.arrived_events as f64 / simulation.horizon
    )
    .unwrap();
    writeln!(report, "Конечное состояние = {}", simulation.final_state).unwrap();
    writeln!(
        report,
        "В trace.csv записано первых {} переходов.",
        simulation.trace.len()
    )
    .unwrap();
    writeln!(report).unwrap();

    writeln!(report, "4. Оценки параметров lambda").unwrap();
    writeln!(report, "---------------------------").unwrap();
    writeln!(
        report,
        " i       lambda      lambda_hat       q              q, %        S_i             N_i"
    )
    .unwrap();
    for i in 0..model.n {
        let error = quality.lambda_relative_errors[i];
        writeln!(
            report,
            "{:>2}  {:>11.6}  {:>14.9}  {:>13}  {:>11}  {:>14.6}  {:>10}",
            i,
            model.lambdas[i],
            estimates.lambdas[i],
            format_optional(error, 9),
            format_optional(error.map(|value| value * 100.0), 6),
            simulation.time_in_state[i],
            simulation.transitions_from_state[i]
        )
        .unwrap();
    }
    writeln!(report).unwrap();

    writeln!(report, "5. Оценки вероятностей p_ij^(k)").unwrap();
    writeln!(report, "--------------------------------").unwrap();
    writeln!(
        report,
        " i  j  k      p_true          p_hat          q              q, %       count"
    )
    .unwrap();
    for i in 0..model.n {
        for j in 0..model.n {
            for k in 0..=model.k_max {
                let index = model.flat_index(i, j, k);
                let error = quality.probability_relative_errors[index];
                writeln!(
                    report,
                    "{:>2} {:>2} {:>2}  {:>11.6}  {:>14.9}  {:>13}  {:>11}  {:>10}",
                    i,
                    j,
                    k,
                    model.probability(i, j, k),
                    estimates.probabilities[index],
                    format_optional(error, 9),
                    format_optional(error.map(|value| value * 100.0), 6),
                    simulation.transition_count(model, i, j, k)
                )
                .unwrap();
            }
        }
    }
    writeln!(report).unwrap();

    writeln!(report, "6. Итог проверки качества").unwrap();
    writeln!(report, "--------------------------").unwrap();
    writeln!(
        report,
        "Всего параметров: {}",
        model.n + model.probability_count()
    )
    .unwrap();
    writeln!(
        report,
        "Параметров с определённым относительным показателем: {}",
        quality.defined_parameter_count
    )
    .unwrap();
    writeln!(
        report,
        "Параметров с неопределённым показателем (истинное значение равно 0): {}",
        quality.undefined_parameter_count
    )
    .unwrap();
    writeln!(
        report,
        "Q = {}",
        format_optional(quality.average_relative_error, 12)
    )
    .unwrap();
    writeln!(
        report,
        "Q, % = {}",
        format_optional(
            quality.average_relative_error.map(|value| value * 100.0),
            9
        )
    )
    .unwrap();
    writeln!(
        report,
        "Максимальный q = {}",
        format_optional(quality.maximum_relative_error, 12)
    )
    .unwrap();
    writeln!(
        report,
        "Максимальный q, % = {}",
        format_optional(
            quality.maximum_relative_error.map(|value| value * 100.0),
            9
        )
    )
    .unwrap();
    writeln!(report).unwrap();

    if let Some(average) = quality.average_relative_error {
        writeln!(
            report,
            "Вывод: при T={:.0} среднее относительное отклонение оценок от",
            simulation.horizon
        )
        .unwrap();
        writeln!(
            report,
            "истинных параметров по принятому показателю составляет {:.6}%.",
            average * 100.0
        )
        .unwrap();
        writeln!(
            report,
            "Это характеризует данную реализацию модели как адекватную по критерию,"
        )
        .unwrap();
        writeln!(report, "заданному в условии работы.").unwrap();
    }

    report
}

fn build_lambda_csv(
    model: &BmapModel,
    simulation: &SimulationResult,
    estimates: &Estimates,
    quality: &QualitySummary,
) -> String {
    let mut csv = String::from(
        "state,true_lambda,estimated_lambda,relative_error,relative_error_percent,time_in_state,transitions_from_state\n",
    );
    for i in 0..model.n {
        let error = quality.lambda_relative_errors[i];
        writeln!(
            csv,
            "{},{:.12},{:.12},{},{},{:.12},{}",
            i,
            model.lambdas[i],
            estimates.lambdas[i],
            csv_optional(error),
            csv_optional(error.map(|value| value * 100.0)),
            simulation.time_in_state[i],
            simulation.transitions_from_state[i]
        )
        .unwrap();
    }
    csv
}

fn build_probability_csv(
    model: &BmapModel,
    simulation: &SimulationResult,
    estimates: &Estimates,
    quality: &QualitySummary,
) -> String {
    let mut csv = String::from(
        "from_state,to_state,batch_size,true_probability,estimated_probability,count,transitions_from_source,relative_error,relative_error_percent\n",
    );
    for i in 0..model.n {
        for j in 0..model.n {
            for k in 0..=model.k_max {
                let index = model.flat_index(i, j, k);
                let error = quality.probability_relative_errors[index];
                writeln!(
                    csv,
                    "{},{},{},{:.12},{:.12},{},{},{},{}",
                    i,
                    j,
                    k,
                    model.probability(i, j, k),
                    estimates.probabilities[index],
                    simulation.transition_count(model, i, j, k),
                    simulation.transitions_from_state[i],
                    csv_optional(error),
                    csv_optional(error.map(|value| value * 100.0))
                )
                .unwrap();
            }
        }
    }
    csv
}

fn build_trace_csv(simulation: &SimulationResult) -> String {
    let mut csv = String::from(
        "transition_index,time,from_state,to_state,batch_size,sojourn\n",
    );
    for record in &simulation.trace {
        writeln!(
            csv,
            "{},{:.12},{},{},{},{:.12}",
            record.transition_index,
            record.time,
            record.from_state,
            record.to_state,
            record.batch_size,
            record.sojourn
        )
        .unwrap();
    }
    csv
}

fn build_summary_csv(
    model: &BmapModel,
    simulation: &SimulationResult,
    quality: &QualitySummary,
    seed: u64,
    initial_state: usize,
) -> String {
    let mut csv = String::from("metric,value\n");
    writeln!(csv, "n,{}", model.n).unwrap();
    writeln!(csv, "k_max,{}", model.k_max).unwrap();
    writeln!(csv, "simulation_time,{:.12}", simulation.horizon).unwrap();
    writeln!(csv, "seed,{}", seed).unwrap();
    writeln!(csv, "initial_state,{}", initial_state).unwrap();
    writeln!(csv, "final_state,{}", simulation.final_state).unwrap();
    writeln!(csv, "transition_epochs,{}", simulation.transition_epochs).unwrap();
    writeln!(csv, "arrival_batches,{}", simulation.arrival_batches).unwrap();
    writeln!(csv, "arrived_events,{}", simulation.arrived_events).unwrap();
    writeln!(
        csv,
        "event_intensity,{:.12}",
        simulation.arrived_events as f64 / simulation.horizon
    )
    .unwrap();
    writeln!(
        csv,
        "parameter_count,{}",
        model.n + model.probability_count()
    )
    .unwrap();
    writeln!(
        csv,
        "defined_quality_count,{}",
        quality.defined_parameter_count
    )
    .unwrap();
    writeln!(
        csv,
        "undefined_quality_count,{}",
        quality.undefined_parameter_count
    )
    .unwrap();
    writeln!(
        csv,
        "average_relative_error,{}",
        csv_optional(quality.average_relative_error)
    )
    .unwrap();
    writeln!(
        csv,
        "average_relative_error_percent,{}",
        csv_optional(quality.average_relative_error.map(|value| value * 100.0))
    )
    .unwrap();
    writeln!(
        csv,
        "maximum_relative_error,{}",
        csv_optional(quality.maximum_relative_error)
    )
    .unwrap();
    csv
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| {
        format!(
            "Не удалось записать файл '{}': {}",
            path.display(),
            error
        )
    })
}

fn format_optional(value: Option<f64>, digits_after_decimal: usize) -> String {
    match value {
        Some(number) => format!("{:.*}", digits_after_decimal, number),
        None => "N/A".to_string(),
    }
}

fn csv_optional(value: Option<f64>) -> String {
    match value {
        Some(number) => format!("{:.12}", number),
        None => String::new(),
    }
}
