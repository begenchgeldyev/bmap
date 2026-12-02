/// Небольшой детерминированный генератор псевдослучайных чисел SplitMix64.
///
/// Он реализован внутри проекта, поэтому внешние crate-зависимости не нужны.
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Возвращает значение строго внутри интервала (0, 1).
    pub fn next_f64_open01(&mut self) -> f64 {
        const TWO_POW_53: f64 = 9_007_199_254_740_992.0;
        let mantissa = self.next_u64() >> 11;
        (mantissa as f64 + 0.5) / TWO_POW_53
    }
}

#[cfg(test)]
mod tests {
    use super::SplitMix64;

    #[test]
    fn first_value_for_zero_seed_matches_reference() {
        let mut rng = SplitMix64::new(0);
        assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn generated_uniform_values_are_inside_open_interval() {
        let mut rng = SplitMix64::new(123);
        for _ in 0..10_000 {
            let value = rng.next_f64_open01();
            assert!(value > 0.0 && value < 1.0);
        }
    }
}
