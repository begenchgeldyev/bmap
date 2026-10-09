mod cli;
mod estimation;
mod model;
mod report;
mod rng;
mod simulation;

use std::process;

use cli::{CliAction, CliOptions};
use estimation::{estimate_parameters, evaluate_quality};
use model::BmapModel;
use simulation::simulate;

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
    let simulation = simulate(
        &model,
        options.simulation_time,
        options.initial_state,
        options.seed,
        options.trace_limit,
    )?;
    let estimates = estimate_parameters(&model, &simulation);
    let quality = evaluate_quality(&model, &estimates);

    report::write_results(
        &options.output_dir,
        &options.config_path,
        &model,
        &simulation,
        &estimates,
        &quality,
        options.seed,
        options.initial_state,
    )?;

    println!("Моделирование завершено.");
    println!("Переходов: {}", simulation.transition_epochs);
    println!("Ненулевых пакетов: {}", simulation.arrival_batches);
    println!("Событий в пакетах: {}", simulation.arrived_events);
    match quality.average_relative_error {
        Some(value) => println!(
            "Суммарный показатель качества Q = {:.12} ({:.6}%)",
            value,
            value * 100.0
        ),
        None => println!("Суммарный показатель качества Q не определён"),
    }
    println!(
        "Результаты записаны в каталог '{}'.",
        options.output_dir.display()
    );

    Ok(())
}
