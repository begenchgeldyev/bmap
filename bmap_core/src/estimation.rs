use crate::model::BmapModel;
use crate::simulation::SimulationResult;

#[derive(Clone, Debug)]
pub struct Estimates {
    pub lambdas: Vec<f64>,
    pub probabilities: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct QualitySummary {
    pub lambda_relative_errors: Vec<Option<f64>>,
    pub probability_relative_errors: Vec<Option<f64>>,
    pub average_relative_error: Option<f64>,
    pub defined_parameter_count: usize,
    pub undefined_parameter_count: usize,
    pub maximum_relative_error: Option<f64>,
}

pub fn estimate_parameters(model: &BmapModel, simulation: &SimulationResult) -> Estimates {
    let lambdas: Vec<f64> = (0..model.n)
        .map(|i| {
            let exposure = simulation.time_in_state[i];
            if exposure > 0.0 {
                simulation.transitions_from_state[i] as f64 / exposure
            } else {
                f64::NAN
            }
        })
        .collect();

    let mut probabilities = Vec::with_capacity(model.probability_count());
    for i in 0..model.n {
        let denominator = simulation.transitions_from_state[i];
        for j in 0..model.n {
            for k in 0..=model.k_max {
                let estimate = if denominator > 0 {
                    simulation.transition_count(model, i, j, k) as f64 / denominator as f64
                } else {
                    f64::NAN
                };
                probabilities.push(estimate);
            }
        }
    }

    Estimates {
        lambdas,
        probabilities,
    }
}

pub fn evaluate_quality(model: &BmapModel, estimates: &Estimates) -> QualitySummary {
    let lambda_relative_errors: Vec<Option<f64>> = model
        .lambdas
        .iter()
        .zip(estimates.lambdas.iter())
        .map(|(&true_value, &estimate)| relative_error(true_value, estimate))
        .collect();

    let mut probability_relative_errors = Vec::with_capacity(model.probability_count());
    for i in 0..model.n {
        for j in 0..model.n {
            for k in 0..=model.k_max {
                let index = model.flat_index(i, j, k);
                probability_relative_errors.push(relative_error(
                    model.probability(i, j, k),
                    estimates.probabilities[index],
                ));
            }
        }
    }

    let all_errors = lambda_relative_errors
        .iter()
        .chain(probability_relative_errors.iter())
        .filter_map(|value| *value)
        .collect::<Vec<_>>();

    let defined_parameter_count = all_errors.len();
    let total_parameter_count = lambda_relative_errors.len() + probability_relative_errors.len();
    let undefined_parameter_count = total_parameter_count - defined_parameter_count;

    let average_relative_error = if all_errors.is_empty() {
        None
    } else {
        Some(all_errors.iter().sum::<f64>() / all_errors.len() as f64)
    };
    let maximum_relative_error = all_errors.into_iter().reduce(f64::max);

    QualitySummary {
        lambda_relative_errors,
        probability_relative_errors,
        average_relative_error,
        defined_parameter_count,
        undefined_parameter_count,
        maximum_relative_error,
    }
}

/// Показатель из задания: |a - a_hat| / |a|.
/// Для нулевого истинного значения он математически не определён.
fn relative_error(true_value: f64, estimate: f64) -> Option<f64> {
    if !true_value.is_finite() || !estimate.is_finite() || true_value == 0.0 {
        None
    } else {
        Some((true_value - estimate).abs() / true_value.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::{estimate_parameters, evaluate_quality};
    use crate::model::BmapModel;
    use crate::simulation::SimulationResult;

    #[test]
    fn estimators_use_exposure_and_transition_counts() {
        let model = BmapModel::new(1, 1, vec![2.0], vec![0.25, 0.75]).unwrap();
        let simulation = SimulationResult {
            horizon: 5.0,
            final_state: 0,
            time_in_state: vec![5.0],
            transitions_from_state: vec![10],
            transition_counts: vec![3, 7],
            transition_epochs: 10,
            arrival_batches: 7,
            arrived_events: 7,
            trace: Vec::new(),
        };

        let estimates = estimate_parameters(&model, &simulation);
        assert!((estimates.lambdas[0] - 2.0).abs() < 1.0e-12);
        assert!((estimates.probabilities[0] - 0.3).abs() < 1.0e-12);
        assert!((estimates.probabilities[1] - 0.7).abs() < 1.0e-12);

        let quality = evaluate_quality(&model, &estimates);
        assert_eq!(quality.defined_parameter_count, 3);
        assert_eq!(quality.undefined_parameter_count, 0);
    }
}
