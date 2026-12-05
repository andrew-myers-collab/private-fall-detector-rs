//! Signal helpers: magnitude, low-pass, angle, SD and rounding.

use std::f64::consts::PI;

/// Vector magnitude sqrt(x^2 + y^2 + z^2).
pub fn magnitude(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Smoothing factor of a first-order low-pass with this corner frequency.
pub fn lowpass_alpha(fs: f64, corner_hz: f64) -> f64 {
    1.0 - (-2.0 * PI * corner_hz / fs).exp()
}

/// First-order low-pass on each axis. It starts at the first sample.
#[derive(Debug, Clone)]
pub struct LowPass {
    alpha: f64,
    state: Option<[f64; 3]>,
}

impl LowPass {
    /// Low-pass with the 0.5 Hz corner of the gravity estimate.
    pub fn new(fs: f64) -> LowPass {
        LowPass::with_corner(fs, 0.5)
    }

    pub fn with_corner(fs: f64, corner_hz: f64) -> LowPass {
        LowPass {
            alpha: lowpass_alpha(fs, corner_hz),
            state: None,
        }
    }

    /// Add one sample and return the new filter output.
    pub fn update(&mut self, v: [f64; 3]) -> [f64; 3] {
        let next = match self.state {
            None => v,
            Some(mut g) => {
                for i in 0..3 {
                    g[i] += self.alpha * (v[i] - g[i]);
                }
                g
            }
        };
        self.state = Some(next);
        next
    }
}

/// Unit vector; a zero vector gives a zero vector.
pub fn normalize(v: [f64; 3]) -> [f64; 3] {
    let n = magnitude(v);
    if n == 0.0 {
        return [0.0, 0.0, 0.0];
    }
    [v[0] / n, v[1] / n, v[2] / n]
}

/// Angle between two vectors in degrees. A zero vector gives 0.
pub fn angle_deg(p: [f64; 3], q: [f64; 3]) -> f64 {
    let np = magnitude(p);
    let nq = magnitude(q);
    if np == 0.0 || nq == 0.0 {
        return 0.0;
    }
    let c = (p[0] * q[0] + p[1] * q[1] + p[2] * q[2]) / (np * nq);
    c.max(-1.0).min(1.0).acos() * 180.0 / PI
}

/// Population SD from count, sum and sum of squares.
pub fn sd_from_sums(n: usize, s: f64, ss: f64) -> f64 {
    if n == 0 {
        return 0.0;
    }
    let count = n as f64;
    let mean = s / count;
    (ss / count - mean * mean).max(0.0).sqrt()
}

/// Round to a number of decimals through the correctly rounded decimal text.
pub fn round_to(x: f64, digits: usize) -> f64 {
    let text = format!("{:.*}", digits, x);
    match text.parse::<f64>() {
        Ok(v) => v,
        Err(_) => x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnitude_3_4_12() {
        assert!((magnitude([3.0, 4.0, 12.0]) - 13.0).abs() < 1e-12);
    }

    #[test]
    fn lowpass_gain_at_corner() {
        let mut lp = LowPass::new(50.0);
        let out: Vec<f64> = (0..50 * 30)
            .map(|k| lp.update([(2.0 * PI * 0.5 * k as f64 / 50.0).sin(), 0.0, 0.0])[0])
            .collect();
        let peak = out[out.len() - 200..].iter().cloned().fold(f64::MIN, f64::max);
        assert!((peak - 0.707).abs() < 0.05);
    }

    #[test]
    fn lowpass_step_response() {
        let mut lp = LowPass::new(50.0);
        lp.update([0.0, 0.0, 0.0]);
        let out: Vec<f64> = (0..250).map(|_| lp.update([1.0, 0.0, 0.0])[0]).collect();
        assert!((out[15] - 0.63).abs() < 0.03); // one time constant (0.32 s)
        assert!(out[249] > 0.999);
    }

    #[test]
    fn angle_zero_and_ninety() {
        assert!(angle_deg([0.0, 0.0, 1.0], [0.0, 0.0, 2.0]).abs() < 1e-5);
        assert!((angle_deg([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]) - 90.0).abs() < 1e-5);
    }

    #[test]
    fn angle_zero_vector_guard() {
        assert_eq!(angle_deg([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), 0.0);
        assert_eq!(angle_deg([0.0, 0.0, 1.0], [0.0, 0.0, 0.0]), 0.0);
    }

    #[test]
    fn sd_of_constant_is_zero() {
        assert_eq!(sd_from_sums(0, 0.0, 0.0), 0.0);
        assert!(sd_from_sums(4, 4.0, 4.0).abs() < 1e-12);
    }

    #[test]
    fn round_to_digits() {
        assert_eq!(round_to(4.1949, 2), 4.19);
        assert_eq!(round_to(85.06, 1), 85.1);
        assert_eq!(round_to(0.0216, 3), 0.022);
    }
}
