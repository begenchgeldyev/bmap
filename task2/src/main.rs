mod cli;
mod report;

use std::process;

use bmap_core::model::BmapModel;
use bmap_core::queue::{simulate_queue, QueueParams};
use cli::{CliAction, CliOptions};

fn main() {
    match cli::parse_env() {
        Ok(CliAction::Help) => {
            print!("{}", cli::help_text());
        }
        Ok(CliAction::Run(options)) => {
            if let Err(error) = run(options) {
                eprintln!("Ошибка: {}", error);
                process::exit(1);
            }
        }
        Err(error) => {
            eprintln!("Ошибка аргументов: {}", error);
            eprintln!("Используйте --help для справки.");
            process::exit(2);
        }
    }
}

fn run(options: CliOptions) -> Result<(), String> {
    let model = BmapModel::from_file(&options.config_path)?;
    let params = QueueParams {
        servers: options.servers,
        service_rate: options.service_rate,
        strict_fifo: options.strict_fifo,
    };
    let simulation = simulate_queue(
        &model,
        &params,
        options.simulation_time,
        options.initial_state,
        options.seed,
        options.trace_limit,
    )?;

    report::write_results(
        &options.output_dir,
        &options.config_path,
        &model,
        &params,
        options.simulation_time,
        options.seed,
        options.initial_state,
        &simulation,
    )?;

    let statistics = &simulation.statistics;
    let delayed_share = if statistics.packets_served > 0 {
        statistics.packets_delayed as f64 / statistics.packets_served as f64
    } else {
        0.0
    };

    println!("Моделирование СМО завершено.");
    println!("Пакетов поступило: {}", statistics.packets_arrived);
    println!("Заявок поступило: {}", statistics.requests_arrived);
    println!("Пакетов начали обслуживание: {}", statistics.packets_served);
    println!("Доля ожидавших пакетов: {:.6}", delayed_share);
    println!("Загрузка приборов: {:.6}", statistics.utilization);
    println!(
        "Среднее число пакетов в очереди: {:.6}",
        statistics.mean_packets_in_queue
    );
    println!(
        "Среднее число заявок в очереди: {:.6}",
        statistics.mean_requests_in_queue
    );
    println!(
        "Результаты записаны в каталог '{}'.",
        options.output_dir.display()
    );

    Ok(())
}
