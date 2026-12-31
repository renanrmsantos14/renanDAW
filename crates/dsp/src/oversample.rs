// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Oversampling. A waveshaper creates harmonics above Nyquist that fold back as inharmonic
//! aliasing; running it at twice the sample rate, between a half-band interpolator and
//! decimator, keeps most of them out.

use crate::flush;

/// Taps of the half-band filter. A half-band filter's center tap is 1/2 and every other tap is
/// zero, so only the odd-offset taps are stored and computed.
const TAPS: usize = 63;
/// Center of the filter, in samples at the high rate.
const CENTER: usize = (TAPS - 1) / 2;
/// Non-zero taps on one side of the center.
const HALF: usize = TAPS.div_ceil(4);
/// Kaiser window β: about 80 dB of stopband attenuation.
const KAISER_BETA: f64 = 8.0;

/// The non-zero taps at offsets ±1, ±3, ±5, … from the center (the same on both sides).
fn side_taps() -> [f64; HALF] {
    let mut taps = [0.0; HALF];
    let i0_beta = bessel_i0(KAISER_BETA);
    for (j, tap) in taps.iter_mut().enumerate() {
        let offset = (2 * j + 1) as f64;
        let sinc = (std::f64::consts::FRAC_PI_2 * offset).sin() / (std::f64::consts::PI * offset);
        let ratio = offset / CENTER as f64;
        let window = bessel_i0(KAISER_BETA * (1.0 - ratio * ratio).max(0.0).sqrt()) / i0_beta;
        *tap = sinc * window;
    }
    taps
}

/// Modified Bessel function of the first kind, order zero (series; converges fast for the β
/// used here).
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..50 {
        let f = x / (2.0 * k as f64);
        term *= f * f;
        sum += term;
        if term < 1e-12 * sum {
            break;
        }
    }
    sum
}

/// Samples one pass of the filter looks at.
const WINDOW: usize = 2 * HALF;

/// The last [`WINDOW`] samples of `N` channels, each written twice so they always lie in a row.
type History<const N: usize> = [[[f64; N]; WINDOW]; 2];

/// Writes `x` at `at` and adds the taps' sum over the last [`WINDOW`] samples to `sum`.
#[inline]
fn filter<const N: usize>(
    taps: &[f64; HALF],
    history: &mut History<N>,
    at: usize,
    x: [f64; N],
    mut sum: [f64; N],
) -> [f64; N] {
    for copy in history.iter_mut() {
        if let Some(slot) = copy.get_mut(at) {
            *slot = x;
        }
    }
    let samples = history.as_flattened().get(at + 1..=at + WINDOW).unwrap_or_default();
    let (older, newer) = samples.split_at(samples.len() / 2);
    for ((tap, newer), older) in taps.iter().zip(newer).zip(older.iter().rev()) {
        for ((sum, newer), older) in sum.iter_mut().zip(newer).zip(older) {
            *sum += tap * (newer + older);
        }
    }
    sum
}

/// Runs a per-sample process at twice the sample rate for `N` channels, filtered together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oversampler2x<const N: usize> {
    taps: [f64; HALF],
    /// Recent input samples, for the interpolator.
    input: History<N>,
    /// The first high-rate sample of each recent frame, which the decimator's side taps fall on.
    /// Its center falls on a second one that lines up with an input sample, so the delay is a
    /// whole number of base-rate frames.
    first: History<N>,
    /// The second high-rate samples, until the decimator's center reaches them.
    second: [[f64; N]; HALF],
    /// Where the next frame goes in the histories.
    at: usize,
}

impl<const N: usize> Default for Oversampler2x<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Oversampler2x<N> {
    /// Delay the round trip adds, in frames at the base rate.
    pub const LATENCY: u32 = CENTER as u32;

    pub fn new() -> Self {
        Self::silent(side_taps())
    }

    fn silent(taps: [f64; HALF]) -> Self {
        let zero = [0.0; N];
        Self { taps, input: [[zero; WINDOW]; 2], first: [[zero; WINDOW]; 2], second: [zero; HALF], at: 0 }
    }

    /// Feeds one sample of each channel, runs `process` on the two samples at the high rate, and
    /// returns one sample of each at the base rate.
    #[inline]
    pub fn process(&mut self, x: [f64; N], mut process: impl FnMut([f64; N]) -> [f64; N]) -> [f64; N] {
        let at = self.at;
        self.at = (at + 1) % WINDOW;
        // Zero-stuffed input filtered by the half-band, times two for the lost energy. The
        // sample between two inputs uses the odd taps; the one on an input is the center tap
        // alone, a delayed copy.
        let between = filter(&self.taps, &mut self.input, at, x.map(flush), [0.0; N]);
        let on = self.input.as_flattened().get(at + 1 + HALF).copied().unwrap_or([0.0; N]);
        let first = process(between.map(|v| 2.0 * v)).map(flush);
        let second = process(on).map(flush);
        let center = self.second.get_mut(at % HALF).map_or([0.0; N], |slot| std::mem::replace(slot, second));
        filter(&self.taps, &mut self.first, at, first, center.map(|v| 0.5 * v))
    }

    pub fn reset(&mut self) {
        *self = Self::silent(self.taps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48_000.0;

    fn sine(hz: f64, n: usize) -> f64 {
        (std::f64::consts::TAU * hz * n as f64 / SR).sin()
    }

    /// Amplitude of `hz` in `signal` (a single DFT bin).
    fn level(signal: &[f64], hz: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in signal.iter().enumerate() {
            let w = std::f64::consts::TAU * hz * n as f64 / SR;
            re += x * w.cos();
            im += x * w.sin();
        }
        2.0 * re.hypot(im) / signal.len() as f64
    }

    #[test]
    fn the_filter_has_unity_gain() {
        let taps = side_taps();
        assert!((0.5 + 2.0 * taps.iter().sum::<f64>() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn an_impulse_comes_out_after_the_latency() {
        let mut o = Oversampler2x::new();
        let out: Vec<f64> = (0..100).map(|n| o.process([if n == 0 { 1.0 } else { 0.0 }], |x| x)[0]).collect();
        let peak = out
            .iter()
            .enumerate()
            .fold((0, 0.0f64), |best, (i, &v)| if v.abs() > best.1.abs() { (i, v) } else { best });
        assert_eq!(peak.0, Oversampler2x::<1>::LATENCY as usize, "{peak:?}");
    }

    #[test]
    fn passes_the_audio_band_unchanged() {
        for hz in [100.0, 1_000.0, 10_000.0, 18_000.0] {
            let mut o = Oversampler2x::new();
            let latency = Oversampler2x::<1>::LATENCY as usize;
            let out: Vec<f64> = (0..4_800).map(|n| o.process([sine(hz, n)], |x| x)[0]).collect();
            let worst = (1_000..4_800).map(|n| (out[n] - sine(hz, n - latency)).abs()).fold(0.0, f64::max);
            assert!(worst < 0.01, "{hz} Hz: {worst}");
        }
    }

    #[test]
    fn keeps_harmonics_above_nyquist_from_folding_back() {
        // Squaring a 15 kHz sine makes 30 kHz, which at 48 kHz without oversampling would fold
        // back to 18 kHz.
        let mut o = Oversampler2x::new();
        let out: Vec<f64> = (0..48_000).map(|n| o.process([sine(15_000.0, n)], |[x]| [x * x])[0]).collect();
        let folded = level(&out[1_000..], 18_000.0);
        assert!(folded < 1e-3, "{folded}");
        let naive: Vec<f64> = (0..48_000).map(|n| sine(15_000.0, n).powi(2)).collect();
        assert!(level(&naive[1_000..], 18_000.0) > 0.4);
    }

    #[test]
    fn broken_input_does_not_stick() {
        let mut o = Oversampler2x::new();
        o.process([f64::NAN], |x| x);
        o.process([f64::INFINITY], |x| x);
        let out: Vec<f64> = (0..200).map(|n| o.process([sine(1_000.0, n)], |x| x)[0]).collect();
        assert!(out[150..].iter().all(|v| v.is_finite() && v.abs() < 1.1));
    }

    #[test]
    fn channels_run_together_as_they_do_alone() {
        let mut both = Oversampler2x::new();
        let mut alone = [Oversampler2x::<1>::new(); 2];
        for n in 0..1_000 {
            let x = [sine(1_000.0, n), sine(7_000.0, n)];
            let [left, right] = &mut alone;
            let expected = [left.process([x[0]], |[v]| [v * v])[0], right.process([x[1]], |[v]| [v * v])[0]];
            assert_eq!(both.process(x, |v| v.map(|v| v * v)), expected, "frame {n}");
        }
    }
}
