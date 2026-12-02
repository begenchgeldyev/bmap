use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct CliOptions {
    pub config_path: PathBuf,
    pub simulation_time: f64,
    pub seed: u64,
    pub initial_state: usize,
    pub service_rate: f64,
    pub servers: usize,
    pub output_dir: PathBuf,
    pub trace_limit: usize,
    pub strict_fifo: bool,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            config_path: PathBuf::from("model.cfg"),
            simulation_time: 1_000_000.0,
            seed: 20_260_930,
            initial_state: 0,
            service_rate: 1.0,
            servers: 3,
            output_dir: PathBuf::from("results/task2"),
            trace_limit: 100,
            strict_fifo: false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum CliAction {
    Run(CliOptions),
    Help,
}

pub fn parse_env() -> Result<CliAction, String> {
    parse_arguments(env::args().skip(1).collect())
}

fn parse_arguments(arguments: Vec<String>) -> Result<CliAction, String> {
    let mut options = CliOptions::default();
    let mut index = 0;

    while index < arguments.len() {
        match arguments[index].as_str() {
            "-h" | "--help" => return Ok(CliAction::Help),
            "--config" => {
                options.config_path =
                    PathBuf::from(next_value(&arguments, &mut index, "--config")?);
            }
            "--time" => {
                let value = next_value(&arguments, &mut index, "--time")?;
                options.simulation_time = value.parse::<f64>().map_err(|error| {
                    format!("Некорректное значение --time '{}': {}", value, error)
                })?;
            }
            "--seed" => {
                let value = next_value(&arguments, &mut index, "--seed")?;
                options.seed = value.parse::<u64>().map_err(|error| {
                    format!("Некорректное значение --seed '{}': {}", value, error)
                })?;
            }
            "--initial-state" => {
                let value = next_value(&arguments, &mut index, "--initial-state")?;
                options.initial_state = value.parse::<usize>().map_err(|error| {
                    format!(
                        "Некорректное значение --initial-state '{}': {}",
                        value, error
                    )
                })?;
            }
            "--mu" => {
                let value = next_value(&arguments, &mut index, "--mu")?;
                options.service_rate = value.parse::<f64>().map_err(|error| {
                    format!("Некорректное значение --mu '{}': {}", value, error)
                })?;
            }
            "--servers" => {
                let value = next_value(&arguments, &mut index, "--servers")?;
                options.servers = value.parse::<usize>().map_err(|error| {
                    format!("Некорректное значение --servers '{}': {}", value, error)
                })?;
            }
            "--strict-fifo" => {
                options.strict_fifo = true;
            }
            "--output" => {
                options.output_dir = PathBuf::from(next_value(&arguments, &mut index, "--output")?);
            }
            "--trace-limit" => {
                let value = next_value(&arguments, &mut index, "--trace-limit")?;
                options.trace_limit = value.parse::<usize>().map_err(|error| {
                    format!("Некорректное значение --trace-limit '{}': {}", value, error)
                })?;
            }
            unknown => {
                return Err(format!(
                    "Неизвестный аргумент '{}'. Используйте --help для справки.",
                    unknown
                ));
            }
        }
        index += 1;
    }

    if !options.simulation_time.is_finite() || options.simulation_time <= 0.0 {
        return Err("Параметр --time должен быть конечным положительным числом".to_string());
    }
    if !options.service_rate.is_finite() || options.service_rate <= 0.0 {
        return Err("Параметр --mu должен быть конечным положительным числом".to_string());
    }
    if options.servers < 1 {
        return Err("Параметр --servers должен быть не меньше 1".to_string());
    }

    Ok(CliAction::Run(options))
}

fn next_value<'a>(
    arguments: &'a [String],
    index: &mut usize,
    option_name: &str,
) -> Result<&'a str, String> {
    *index += 1;
    arguments
        .get(*index)
        .map(String::as_str)
        .ok_or_else(|| format!("После {} требуется значение", option_name))
}

pub fn help_text() -> &'static str {
    r#"BMAP simulator: задание 2

Использование:
  cargo run --release -p bmap_task2 -- [параметры]

Параметры:
  --config <path>          Файл модели (по умолчанию model.cfg)
  --time <T>               Время моделирования (по умолчанию 1000000)
  --seed <u64>             Seed генератора (по умолчанию 20260930)
  --initial-state <i>      Начальное состояние (по умолчанию 0)
  --mu <f64>               Интенсивность обслуживания (по умолчанию 1.0)
  --servers <count>        Число приборов СМО (по умолчанию 3)
  --output <directory>     Каталог результатов (по умолчанию results/task2)
  --trace-limit <count>    Число событий в trace.csv (по умолчанию 100)
  --strict-fifo            Строгая FIFO: пакет не обгоняет непустую очередь
  -h, --help               Показать справку

Пример:
  cargo run --release -p bmap_task2 -- --config model.cfg --time 1000000 \
      --seed 20260930 --initial-state 0 --mu 1.0 --servers 3 \
      --output results/task2 --trace-limit 100 [--strict-fifo]
"#
}

#[cfg(test)]
mod tests {
    use super::{parse_arguments, CliAction};

    #[test]
    fn parses_queue_options() {
        let action = parse_arguments(vec![
            "--mu".to_string(),
            "2.5".to_string(),
            "--servers".to_string(),
            "5".to_string(),
            "--time".to_string(),
            "500".to_string(),
        ])
        .unwrap();

        match action {
            CliAction::Run(options) => {
                assert_eq!(options.service_rate, 2.5);
                assert_eq!(options.servers, 5);
                assert_eq!(options.simulation_time, 500.0);
            }
            CliAction::Help => panic!("Ожидался запуск, а не справка"),
        }
    }

    #[test]
    fn rejects_invalid_queue_options() {
        let zero_mu = parse_arguments(vec!["--mu".to_string(), "0".to_string()]).unwrap_err();
        assert!(zero_mu.contains("--mu"));

        let zero_servers =
            parse_arguments(vec!["--servers".to_string(), "0".to_string()]).unwrap_err();
        assert!(zero_servers.contains("--servers"));

        let infinite_mu = parse_arguments(vec!["--mu".to_string(), "inf".to_string()]).unwrap_err();
        assert!(infinite_mu.contains("--mu"));
    }
}
