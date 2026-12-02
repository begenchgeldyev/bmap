use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const PROBABILITY_SUM_TOLERANCE: f64 = 1.0e-9;

/// Параметры BMAP в представлении через экспоненциальные выдержки и
/// условные вероятности маркированных переходов.
#[derive(Clone, Debug)]
pub struct BmapModel {
    pub n: usize,
    pub k_max: usize,
    pub lambdas: Vec<f64>,
    probabilities: Vec<f64>,
}

impl BmapModel {
    pub fn new(
        n: usize,
        k_max: usize,
        lambdas: Vec<f64>,
        probabilities: Vec<f64>,
    ) -> Result<Self, String> {
        if n == 0 {
            return Err("Число состояний n должно быть положительным".to_string());
        }

        if lambdas.len() != n {
            return Err(format!(
                "Ожидалось {} значений lambda, получено {}",
                n,
                lambdas.len()
            ));
        }

        for (i, &lambda) in lambdas.iter().enumerate() {
            if !lambda.is_finite() || lambda <= 0.0 {
                return Err(format!(
                    "lambda[{}] должна быть конечным положительным числом, получено {}",
                    i, lambda
                ));
            }
        }

        let batch_count = k_max
            .checked_add(1)
            .ok_or_else(|| "Переполнение при вычислении числа размеров пакета".to_string())?;
        let row_width = n
            .checked_mul(batch_count)
            .ok_or_else(|| "Переполнение при вычислении размера строки вероятностей".to_string())?;
        let expected_probability_count = n
            .checked_mul(row_width)
            .ok_or_else(|| "Переполнение при вычислении числа вероятностей".to_string())?;

        if probabilities.len() != expected_probability_count {
            return Err(format!(
                "Ожидалось {} вероятностей, получено {}",
                expected_probability_count,
                probabilities.len()
            ));
        }

        for (index, &probability) in probabilities.iter().enumerate() {
            if !probability.is_finite() || probability < 0.0 {
                return Err(format!(
                    "Вероятность с плоским индексом {} должна быть конечной и неотрицательной, получено {}",
                    index, probability
                ));
            }
        }

        for i in 0..n {
            let start = i * row_width;
            let end = start + row_width;
            let sum: f64 = probabilities[start..end].iter().sum();
            if (sum - 1.0).abs() > PROBABILITY_SUM_TOLERANCE {
                return Err(format!(
                    "Для состояния {} сумма вероятностей должна быть равна 1, получено {:.15}",
                    i, sum
                ));
            }
        }

        Ok(Self {
            n,
            k_max,
            lambdas,
            probabilities,
        })
    }

    /// Загружает конфигурацию простого текстового формата из model.cfg.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|error| {
            format!(
                "Не удалось прочитать файл конфигурации '{}': {}",
                path.display(),
                error
            )
        })?;

        let mut n: Option<usize> = None;
        let mut k_max: Option<usize> = None;
        let mut lambdas: Option<Vec<f64>> = None;
        let mut probability_rows: BTreeMap<usize, Vec<f64>> = BTreeMap::new();

        for (line_index, raw_line) in text.lines().enumerate() {
            let line_number = line_index + 1;
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }

            let (raw_key, raw_value) = line.split_once('=').ok_or_else(|| {
                format!(
                    "Строка {}: ожидалась запись вида ключ = значение",
                    line_number
                )
            })?;
            let key = raw_key.trim();
            let value = raw_value.trim();

            match key {
                "n" => {
                    if n.is_some() {
                        return Err(format!("Строка {}: параметр n задан повторно", line_number));
                    }
                    n = Some(parse_usize(value, "n", line_number)?);
                }
                "k_max" => {
                    if k_max.is_some() {
                        return Err(format!(
                            "Строка {}: параметр k_max задан повторно",
                            line_number
                        ));
                    }
                    k_max = Some(parse_usize(value, "k_max", line_number)?);
                }
                "lambdas" => {
                    if lambdas.is_some() {
                        return Err(format!(
                            "Строка {}: параметр lambdas задан повторно",
                            line_number
                        ));
                    }
                    lambdas = Some(parse_f64_list(value, "lambdas", line_number)?);
                }
                _ => {
                    let row_index_text = key.strip_prefix('p').ok_or_else(|| {
                        format!("Строка {}: неизвестный параметр '{}'", line_number, key)
                    })?;
                    if row_index_text.is_empty()
                        || !row_index_text
                            .chars()
                            .all(|character| character.is_ascii_digit())
                    {
                        return Err(format!(
                            "Строка {}: имя строки вероятностей должно иметь вид p0, p1, ...",
                            line_number
                        ));
                    }
                    let row_index = row_index_text.parse::<usize>().map_err(|error| {
                        format!(
                            "Строка {}: не удалось разобрать индекс строки '{}': {}",
                            line_number, row_index_text, error
                        )
                    })?;
                    let row = parse_f64_list(value, key, line_number)?;
                    if probability_rows.insert(row_index, row).is_some() {
                        return Err(format!(
                            "Строка {}: строка вероятностей p{} задана повторно",
                            line_number, row_index
                        ));
                    }
                }
            }
        }

        let n = n.ok_or_else(|| "В конфигурации отсутствует параметр n".to_string())?;
        let k_max = k_max.ok_or_else(|| "В конфигурации отсутствует параметр k_max".to_string())?;
        let lambdas =
            lambdas.ok_or_else(|| "В конфигурации отсутствует параметр lambdas".to_string())?;

        for &unexpected_index in probability_rows.keys() {
            if unexpected_index >= n {
                return Err(format!(
                    "Строка p{} лишняя: для n={} допустимы только p0..p{}",
                    unexpected_index,
                    n,
                    n - 1
                ));
            }
        }

        let batch_count = k_max
            .checked_add(1)
            .ok_or_else(|| "Переполнение при вычислении числа размеров пакета".to_string())?;
        let row_width = n
            .checked_mul(batch_count)
            .ok_or_else(|| "Переполнение при вычислении размера строки вероятностей".to_string())?;
        let probability_count = n
            .checked_mul(row_width)
            .ok_or_else(|| "Переполнение при вычислении числа вероятностей".to_string())?;
        let mut probabilities = Vec::with_capacity(probability_count);

        for i in 0..n {
            let row = probability_rows
                .get(&i)
                .ok_or_else(|| format!("В конфигурации отсутствует строка p{}", i))?;
            if row.len() != row_width {
                return Err(format!(
                    "Строка p{} должна содержать {} значений, получено {}",
                    i,
                    row_width,
                    row.len()
                ));
            }
            probabilities.extend_from_slice(row);
        }

        Self::new(n, k_max, lambdas, probabilities)
    }

    pub fn probability(&self, i: usize, j: usize, k: usize) -> f64 {
        self.probabilities[self.flat_index(i, j, k)]
    }

    pub fn flat_index(&self, i: usize, j: usize, k: usize) -> usize {
        assert!(i < self.n, "Индекс исходного состояния вне диапазона");
        assert!(j < self.n, "Индекс конечного состояния вне диапазона");
        assert!(k <= self.k_max, "Размер пакета вне диапазона");
        (i * self.n + j) * (self.k_max + 1) + k
    }

    pub fn source_row(&self, i: usize) -> &[f64] {
        assert!(i < self.n, "Индекс исходного состояния вне диапазона");
        let width = self.n * (self.k_max + 1);
        let start = i * width;
        &self.probabilities[start..start + width]
    }

    pub fn probability_count(&self) -> usize {
        self.probabilities.len()
    }
}

fn parse_usize(value: &str, name: &str, line_number: usize) -> Result<usize, String> {
    value.parse::<usize>().map_err(|error| {
        format!(
            "Строка {}: параметр {} не является целым неотрицательным числом: {}",
            line_number, name, error
        )
    })
}

fn parse_f64_list(value: &str, name: &str, line_number: usize) -> Result<Vec<f64>, String> {
    if value.trim().is_empty() {
        return Err(format!(
            "Строка {}: список {} не должен быть пустым",
            line_number, name
        ));
    }

    value
        .split(',')
        .enumerate()
        .map(|(index, item)| {
            item.trim().parse::<f64>().map_err(|error| {
                format!(
                    "Строка {}: элемент {} списка {} не является числом: {}",
                    line_number,
                    index + 1,
                    name,
                    error
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::BmapModel;

    #[test]
    fn valid_model_is_accepted() {
        let model = BmapModel::new(1, 1, vec![2.0], vec![0.25, 0.75]).unwrap();
        assert_eq!(model.n, 1);
        assert_eq!(model.k_max, 1);
        assert_eq!(model.probability(0, 0, 0), 0.25);
        assert_eq!(model.probability(0, 0, 1), 0.75);
    }

    #[test]
    fn invalid_probability_sum_is_rejected() {
        let error = BmapModel::new(1, 1, vec![2.0], vec![0.25, 0.50]).unwrap_err();
        assert!(error.contains("сумма вероятностей"));
    }
}
