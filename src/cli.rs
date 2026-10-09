use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct CliOptions {
    pub config_path: PathBuf,
    pub simulation_time: f64,
    pub seed: u64,
    pub initial_state: usize,
    pub output_dir: PathBuf,
    pub trace_limit: usize,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            config_path: PathBuf::from("model.cfg"),
            simulation_time: 1_000_000.0,
            seed: 20_260_930,
            initial_state: 0,
            output_dir: PathBuf::from("results"),
            trace_limit: 100,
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
                options.config_path = PathBuf::from(next_value(&arguments, &mut index, "--config")?);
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
            "--output" => {
                options.output_dir = PathBuf::from(next_value(&arguments, &mut index, "--output")?);
            }
            "--trace-limit" => {
                let value = next_value(&arguments, &mut index, "--trace-limit")?;
                options.trace_limit = value.parse::<usize>().map_err(|error| {
                    format!(
                        "Некорректное значение --trace-limit '{}': {}",
                        value, error
                    )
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
    r#"BMAP simulator (Rust)

Использование:
  cargo run --release -- [параметры]

Параметры:
  --config <path>          Файл модели (по умолчанию model.cfg)
  --time <T>               Время моделирования (по умолчанию 1000000)
  --seed <u64>             Seed генератора (по умолчанию 20260930)
  --initial-state <i>      Начальное состояние (по умолчанию 0)
  --output <directory>     Каталог результатов (по умолчанию results)
  --trace-limit <count>    Число переходов в trace.csv (по умолчанию 100)
  -h, --help               Показать справку

Пример:
  cargo run --release -- --config model.cfg --time 1000000 \
      --seed 20260930 --output results --trace-limit 100
"#
}

#[cfg(test)]
mod tests {
    use super::{parse_arguments, CliAction};

    #[test]
    fn parses_selected_options() {
        let action = parse_arguments(vec![
            "--time".to_string(),
            "500".to_string(),
            "--seed".to_string(),
            "17".to_string(),
        ])
        .unwrap();

        match action {
            CliAction::Run(options) => {
                assert_eq!(options.simulation_time, 500.0);
                assert_eq!(options.seed, 17);
            }
            CliAction::Help => panic!("Ожидался запуск, а не справка"),
        }
    }
}
