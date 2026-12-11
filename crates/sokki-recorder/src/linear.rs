//! Linear resampling of mono audio across callbacks (the Windows loopback,
//! `crate::loopback`, when a rebuilt capture runs at another rate).

/// Linear interpolation from one rate to another, across callbacks. Good
/// enough for speech going to a 16 kHz model.
pub(crate) struct Linear {
    /// Input samples per output sample.
    step: f64,
    /// Position of the next output in the extended input, where index 0 is
    /// the last sample of the previous call and 1..=n this call's.
    t: f64,
    prev: f32,
}

impl Linear {
    pub(crate) fn new(from: u32, to: u32) -> Self {
        Self {
            step: f64::from(from) / f64::from(to.max(1)),
            t: 1.0,
            prev: 0.0,
        }
    }

    pub(crate) fn run(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let n = input.len();
        if n == 0 {
            return;
        }
        let at = |k: usize| if k == 0 { self.prev } else { input[k - 1] };
        while self.t <= n as f64 {
            let i = self.t.floor() as usize;
            let frac = (self.t - i as f64) as f32;
            let a = at(i);
            let b = if i + 1 <= n { at(i + 1) } else { a };
            out.push(a + (b - a) * frac);
            self.t += self.step;
        }
        self.t -= n as f64;
        self.prev = input[n - 1];
    }
}

#[cfg(test)]
mod tests {
    use super::Linear;

    #[test]
    fn same_rate_passes_through() {
        let mut r = Linear::new(48_000, 48_000);
        let mut out = Vec::new();
        r.run(&[0.1, 0.2, 0.3], &mut out);
        assert_eq!(out.len(), 3);
        assert!((out[2] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn keeps_the_count_across_calls() {
        let mut r = Linear::new(44_100, 48_000);
        let mut out = Vec::new();
        for _ in 0..100 {
            r.run(&[0.5; 441], &mut out);
        }
        // 44 100 in → 48 000 out, give or take one.
        assert!((out.len() as i64 - 48_000).abs() <= 1, "{}", out.len());
        assert!(out.iter().skip(1).all(|&v| (v - 0.5).abs() < 1e-6));
    }
}
