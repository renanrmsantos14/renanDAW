// Copyright 2026 by the renanDAW contributors
//
// This file is part of Viola Ex Machina.
//
// Viola Ex Machina is free software: you can redistribute it and/or modify it under the terms
// of the GNU Lesser General Public License as published by the Free Software Foundation, either
// version 2.1 of the License, or (at your option) any later version.
//
// Viola Ex Machina is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See
// the GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License along with Viola Ex Machina.
// If not, see <https://www.gnu.org/licenses/>.
// Added by renanDAW contributors on 2026-12-30; see ../VENDORED.md for the change list.

// crates/strings-fft/tests/vendored_synth.rs builds this file on its own to run its tests, so it
// uses nothing else from this crate.

use realfft::num_complex::Complex;
use realfft::RealFftPlanner;

/// How many spectrum sizes each curve keeps at once. Sizes this far apart share a slot, so a wide
/// vibrato on the lowest Bass keys, or two notes whose sizes meet in one slot, fill it again.
const SLOTS: usize = 64;

/// The FFT plans and the per-bin curves shared by all the instruments of a director. Each curve
/// depends only on the spectrum size and is filled in on its own, so a decaying note, which only
/// reads the damping, never pays for the others. Bin 0 is never used.
pub struct Spectral {
    pub planner: RealFftPlanner<f32>,
    bow: Curves<f32>,
    damping: Curves<f32>,
    rotation: Curves<Complex<f32>>,
    coeff: (f32, f32, f32, f32),
    phase_shift: f32,
}

impl Spectral {
    /// Allocates every slot up front, so that filling one on the audio thread does not.
    pub fn new(
        planner: RealFftPlanner<f32>,
        max_spectrum_size: usize,
        coeff: (f32, f32, f32, f32),
        phase_shift: f32,
    ) -> Self {
        // An instrument with no phase shift never reads the rotation.
        let rotation_size = if phase_shift != 0.0 { max_spectrum_size } else { 0 };
        Self {
            planner,
            bow: Curves::new(max_spectrum_size, 0.0),
            damping: Curves::new(max_spectrum_size, 0.0),
            rotation: Curves::new(rotation_size, Complex::new(1.0, 0.0)),
            coeff,
            phase_shift,
        }
    }

    /// The empirical spectrum of the bow excitation, based on coefficients determined from
    /// fitting to samples.
    pub fn bow(&mut self, size: usize) -> &[f32] {
        let (m1, b1, m2, b2) = self.coeff;
        self.bow.get(size, |i, size| {
            let logx = (i / size).ln();
            f32::min(f32::exp(-m1 * logx + b1), f32::exp(-m2 * logx + b2))
        })
    }

    /// How much each bin loses in one period, before the note's own decay rate.
    pub fn damping(&mut self, size: usize) -> &[f32] {
        self.damping.get(size, |i, size| (0.07 - 0.06 * (-8.0 * (i / size)).exp()) * size.sqrt())
    }

    /// The phase rotation of one period; empty when the instrument has none.
    pub fn rotation(&mut self, size: usize) -> &[Complex<f32>] {
        let phase_shift = self.phase_shift;
        self.rotation.get(size, |i, size| Complex::cis(phase_shift * i / size))
    }
}

/// One curve for each of the last spectrum sizes, as the size and its bins.
struct Curves<T>(Vec<(usize, Vec<T>)>);

impl<T: Copy> Curves<T> {
    fn new(max_size: usize, value: T) -> Self {
        Self((0..SLOTS).map(|_| (0, vec![value; max_size])).collect())
    }

    /// The curve for `size` bins, worked out from the bin and the size only when the slot holds
    /// another size.
    fn get(&mut self, size: usize, value: impl Fn(f32, f32) -> T) -> &[T] {
        let (kept, bins) = &mut self.0[size % SLOTS];
        let size = size.min(bins.len());
        let bins = &mut bins[..size];
        if *kept != size {
            *kept = size;
            for (i, bin) in bins.iter_mut().enumerate().skip(1) {
                *bin = value(i as f32, size as f32);
            }
        }
        bins
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COEFF: (f32, f32, f32, f32) = (0.6, -2.2, 1.0, -2.1);

    #[test]
    fn sizes_that_share_a_slot_each_get_their_own_curves() {
        let new = || Spectral::new(RealFftPlanner::new(), 300, COEFF, 0.35);
        let mut shared = new();
        for size in [100, 100 + SLOTS, 100, 101, 100 + 2 * SLOTS] {
            let mut fresh = new();
            assert_eq!(shared.bow(size).len(), size);
            assert_eq!(shared.bow(size)[1..], fresh.bow(size)[1..]);
            assert_eq!(shared.damping(size)[1..], fresh.damping(size)[1..]);
            assert_eq!(shared.rotation(size)[1..], fresh.rotation(size)[1..]);
        }
    }

    #[test]
    fn the_curves_follow_their_formulas() {
        let mut spectral = Spectral::new(RealFftPlanner::new(), 200, COEFF, 0.35);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} is not {b}");
        // x = 0.5: 0.5^-0.6 * e^-2.2 is under 0.5^-1 * e^-2.1.
        near(spectral.bow(100)[50], 0.5f32.powf(-0.6) * (-2.2f32).exp());
        near(spectral.damping(100)[50], (0.07 - 0.06 * (-4.0f32).exp()) * 10.0);
        near(spectral.rotation(100)[50].re, 0.175f32.cos());
        near(spectral.rotation(100)[50].im, 0.175f32.sin());
    }

    #[test]
    fn reading_the_damping_fills_no_other_curve() {
        let mut spectral = Spectral::new(RealFftPlanner::new(), 200, COEFF, 0.35);
        spectral.damping(100);
        assert!(spectral.bow.0.iter().all(|(size, _)| *size == 0));
        assert!(spectral.rotation.0.iter().all(|(size, _)| *size == 0));
    }

    #[test]
    fn a_size_past_the_largest_is_held_at_it() {
        let mut spectral = Spectral::new(RealFftPlanner::new(), 200, COEFF, 0.0);
        assert_eq!(spectral.bow(5_000).len(), 200);
        assert!(spectral.rotation(5_000).is_empty());
    }
}
