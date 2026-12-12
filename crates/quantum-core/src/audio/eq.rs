//! Biquad filters and frequency response of the EQ chain.

use std::f64::consts::PI;

use crate::presets::{EQ_FREQS, EQ_Q};

use super::AudioSettings;

const SAMPLE_RATE: f64 = 48000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterKind {
    Peaking,
    LowShelf,
    HighShelf,
    HighPass,
}

impl FilterKind {
    pub(super) fn label(self) -> &'static str {
        match self {
            FilterKind::Peaking => "bq_peaking",
            FilterKind::LowShelf => "bq_lowshelf",
            FilterKind::HighShelf => "bq_highshelf",
            FilterKind::HighPass => "bq_highpass",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biquad {
    pub kind: FilterKind,
    pub freq: f64,
    pub q: f64,
    pub gain_db: f64,
}

impl Biquad {
    /// Coefficients per the RBJ Audio EQ Cookbook (like PipeWire's bq_*), normalized to a0 = 1.
    fn coeffs(&self) -> ([f64; 3], [f64; 3]) {
        let w0 = 2.0 * PI * self.freq / SAMPLE_RATE;
        let (sin, cos) = w0.sin_cos();
        let a = 10f64.powf(self.gain_db / 40.0);
        let alpha = sin / (2.0 * self.q);
        let (b, a_) = match self.kind {
            FilterKind::Peaking => (
                [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            ),
            FilterKind::HighPass => (
                [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
                [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
            ),
            FilterKind::LowShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    [
                        a * ((a + 1.0) - (a - 1.0) * cos + s),
                        2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                        a * ((a + 1.0) - (a - 1.0) * cos - s),
                    ],
                    [
                        (a + 1.0) + (a - 1.0) * cos + s,
                        -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                        (a + 1.0) + (a - 1.0) * cos - s,
                    ],
                )
            }
            FilterKind::HighShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    [
                        a * ((a + 1.0) + (a - 1.0) * cos + s),
                        -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                        a * ((a + 1.0) + (a - 1.0) * cos - s),
                    ],
                    [
                        (a + 1.0) - (a - 1.0) * cos + s,
                        2.0 * ((a - 1.0) - (a + 1.0) * cos),
                        (a + 1.0) - (a - 1.0) * cos - s,
                    ],
                )
            }
        };
        let n = a_[0];
        ([b[0] / n, b[1] / n, b[2] / n], [1.0, a_[1] / n, a_[2] / n])
    }

    /// Magnitude response in dB at `f` Hz.
    pub fn response_db(&self, f: f64) -> f64 {
        let (b, a) = self.coeffs();
        let w = 2.0 * PI * f / SAMPLE_RATE;
        let z1 = (w.cos(), -w.sin());
        let z2 = ((2.0 * w).cos(), -(2.0 * w).sin());
        let num = (b[0] + b[1] * z1.0 + b[2] * z2.0, b[1] * z1.1 + b[2] * z2.1);
        let den = (a[0] + a[1] * z1.0 + a[2] * z2.0, a[1] * z1.1 + a[2] * z2.1);
        let mag2 = (num.0 * num.0 + num.1 * num.1) / (den.0 * den.0 + den.1 * den.1);
        10.0 * mag2.log10()
    }
}

/// The complete chain (without preamp) for the given settings: the 10-band EQ.
pub fn filter_chain(settings: &AudioSettings) -> Vec<Biquad> {
    EQ_FREQS
        .iter()
        .zip(settings.eq_gains)
        .map(|(&f, g)| Biquad {
            kind: FilterKind::Peaking,
            freq: f as f64,
            q: EQ_Q as f64,
            gain_db: g as f64,
        })
        .collect()
}

/// Frequency response of the chain at `points` log-spaced points between 20 Hz and 20 kHz.
pub fn response_curve(settings: &AudioSettings, points: usize) -> Vec<(f64, f64)> {
    let chain = filter_chain(settings);
    let pre = preamp_db(settings);
    (0..points)
        .map(|i| {
            let f = 20.0 * 1000f64.powf(i as f64 / (points - 1).max(1) as f64);
            (f, pre + chain.iter().map(|b| b.response_db(f)).sum::<f64>())
        })
        .collect()
}

/// Negative preamp so the chain never boosts above 0 dB (protection against clipping).
pub fn preamp_db(settings: &AudioSettings) -> f64 {
    let chain = filter_chain(settings);
    let peak = (0..400)
        .map(|i| 20.0 * 1000f64.powf(i as f64 / 399.0))
        .map(|f| chain.iter().map(|b| b.response_db(f)).sum::<f64>())
        .fold(0.0f64, f64::max);
    -(peak.max(0.0) * 100.0).ceil() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_chain_is_flat() {
        let s = AudioSettings::default();
        for (f, db) in response_curve(&s, 50) {
            assert!(db.abs() < 0.05, "{f} Hz: {db} dB");
        }
        assert_eq!(preamp_db(&s), 0.0);
    }

    #[test]
    fn peaking_hits_gain_at_center() {
        let b = Biquad {
            kind: FilterKind::Peaking,
            freq: 1000.0,
            q: 1.0,
            gain_db: 6.0,
        };
        assert!((b.response_db(1000.0) - 6.0).abs() < 0.01);
        let hs = Biquad {
            kind: FilterKind::HighShelf,
            freq: 4000.0,
            q: std::f64::consts::FRAC_1_SQRT_2,
            gain_db: -2.0,
        };
        assert!((hs.response_db(18000.0) + 2.0).abs() < 0.2);
    }

    #[test]
    fn preamp_prevents_boost() {
        let s = AudioSettings {
            eq_gains: [6.0, 6.0, 4.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..Default::default()
        };
        let pre = preamp_db(&s);
        assert!(pre < -6.0, "{pre}");
        assert!(response_curve(&s, 200).iter().all(|&(_, db)| db <= 0.05));
    }
}
