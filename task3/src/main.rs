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
        0,
    )?;

    report::write_results(
        &options.output_dir,
        &options.config_path,
        &model,
        &params,
        options.simulation_time,
        options.seed,
        options.initial_state,
        &simulation.statistics,
    )?;

    match simulation.statistics.mean_waiting_time {
        Some(value) => println!("Среднее время простоя пакета в очереди: {:.6}", value),
        None => println!("Среднее время простоя пакета в очереди: не определено"),
    }
    println!(
        "Результаты записаны в каталог '{}'.",
        options.output_dir.display()
    );

    Ok(())
}
