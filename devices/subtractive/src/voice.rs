// Copyright (C) 2026 The Suhina contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! One Subtractive voice: envelopes, modulation, oscillators, drive staging, filter and pan.
//! All state is bounded and every operation is allocation-free.

use renandaw_device_api::{NoteExpressionKind, NoteExpressionState, NoteInstanceId};
use renandaw_dsp::envelope::{Adsr, AdsrStage, cycling};
use renandaw_dsp::lfo::{ModShape, mod_wave};
use renandaw_dsp::oscillator::{Oscillator, Waveform};
use renandaw_dsp::shape::knee_clip;
use renandaw_dsp::synth_filter::{FilterKind, SynthFilter, SynthFilterSettings};
use renandaw_dsp::wrap_into;

use crate::params::{self, SYNC_BEATS};

/// Nominal linear amplitude of -6.0 dB, the filter's headroom reference.
const REFERENCE_GAIN: f64 = 0.501_187_233_627_272_2;
/// Most a source is allowed to reach after modulation, so hostile settings stay bounded.
const MAX_SOURCE_GAIN: f64 = 16.0;
/// Effective resonance at which a voice filter is seeded to start self-oscillating.
pub(crate) const SELF_OSCILLATION_RESONANCE: f64 = 1.0;
/// Volume at or below which a voice is silent before loudness compensation.
const SILENCE_DB: f64 = -70.0;

/// Which slot of a note group a voice is, so the live voice-mode controls can shape it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoiceRole {
    Single,
    Mono(u8),
    Stereo(u8),
    Unison(u8),
}

/// Pan, linear level and detune in cents for `role`, from the current voice-mode controls.
pub(crate) fn voice_layout(
    role: VoiceRole,
    mono_thickness: f64,
    stereo_spread: f64,
    unison_strength: f64,
) -> (f32, f32, f64) {
    let clamp = |value: f64| if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
    match role {
        VoiceRole::Single => (0.0, 1.0, 0.0),
        VoiceRole::Mono(index) => {
            let thickness = clamp(mono_thickness);
            let extra = thickness * 0.75;
            let norm = 1.0 + 3.0 * extra;
            let index = index.min(3) as usize;
            let level = if index == 0 { 1.0 / norm } else { extra / norm };
            let detunes = [0.0, -5.0 * thickness, 4.0 * thickness, 8.0 * thickness];
            (0.0, level as f32, detunes[index])
        }
        VoiceRole::Stereo(side) => {
            let spread = clamp(stereo_spread);
            let separation = 0.25 + 0.75 * spread;
            let sign = if side == 0 { -1.0 } else { 1.0 };
            ((sign * separation) as f32, std::f64::consts::FRAC_1_SQRT_2 as f32, sign * 2.5 * spread)
        }
        VoiceRole::Unison(index) => {
            let strength = clamp(unison_strength);
            let index = index.min(3) as usize;
            let offsets = [-1.0, -0.35, 0.35, 1.0];
            let pans = [-0.75, -0.25, 0.25, 0.75];
            (pans[index], 0.5, offsets[index] * strength * 30.0)
        }
    }
}

/// Everything a voice reads from the device for one sample.
#[derive(Debug, Clone)]
pub(crate) struct FrameParams {
    pub sample_rate: f64,
    pub beats_per_second: f64,
    pub osc1_on: bool,
    pub osc1_wave: Waveform,
    pub osc1_oct: f64,
    pub osc1_shape: f64,
    pub osc1_shape_mod_src: usize,
    pub osc1_shape_mod_amount: f64,
    pub osc1_gain_db: f64,
    pub osc1_to_filter: bool,
    pub osc2_on: bool,
    pub osc2_wave: Waveform,
    pub osc2_oct: f64,
    pub osc2_detune: f64,
    pub osc2_gain_db: f64,
    pub osc2_to_filter: bool,
    pub noise_on: bool,
    pub noise_gain_db: f64,
    pub noise_to_filter: bool,
    pub sub_on: bool,
    pub sub_oct: f64,
    pub sub_gain_db: f64,
    pub sub_to_filter: bool,
    pub pitch_mods: [(usize, f64); 2],
    pub filter_kind: FilterKind,
    pub filter_freq_log2: f64,
    pub filter_res: f64,
    pub filter_key: f64,
    pub filter_hp_log2: f64,
    pub filter_mods: [(usize, f64); 2],
    pub env1: [f64; 4],
    pub env2: [f64; 4],
    /// The modulation sources to work out on this sample; see `Subtractive::process`.
    pub heard: Heard,
    pub env2_cycling: bool,
    pub env2_tilt: f64,
    pub env2_hold: f64,
    pub env2_rate_mode: usize,
    pub env2_rate: f64,
    pub env2_ratio: f64,
    pub env2_time: f64,
    pub env2_beats: f64,
    pub lfo_wave: ModShape,
    pub lfo_rate_mode: usize,
    pub lfo_rate: f64,
    pub lfo_ratio: f64,
    pub lfo_time: f64,
    pub lfo_beats: f64,
    pub lfo_on: bool,
    pub lfo_amount: f64,
    pub lfo_amount_mod_src: usize,
    pub lfo_amount_mod_amount: f64,
    pub lfo2_wave: ModShape,
    pub lfo2_rate_mode: usize,
    pub lfo2_rate: f64,
    pub lfo2_ratio: f64,
    pub lfo2_time: f64,
    pub lfo2_beats: f64,
    pub lfo2_on: bool,
    pub lfo2_amount: f64,
    pub lfo2_amount_mod_src: usize,
    pub lfo2_amount_mod_amount: f64,
    /// The matrix rows, those that do something first: the first `live_mods`, in their own order.
    pub mods: [(usize, usize, f64); 3],
    pub live_mods: usize,
    /// Phase steps per sample of LFO 1 and LFO 2 when neither the note nor the matrix moves them.
    pub lfo_fixed_steps: [Option<f64>; 2],
    pub variation: f64,
    pub variation_seed: u32,
    pub transpose: f64,
    pub pitch_bend_range: f64,
    pub note_pb: bool,
    pub volume_db: f64,
    pub vel_to_vol: f64,
    pub glide_seconds: f64,
    pub mono_thickness: f64,
    pub stereo_spread: f64,
    pub unison_strength: f64,
    pub mod_wheel: f64,
    pub pressure: f64,
    pub pitch_bend: f64,
}

/// The modulation sources something hears.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Heard {
    pub env2: bool,
    pub lfo: bool,
    pub lfo2: bool,
}

impl Heard {
    pub const ALL: Self = Self { env2: true, lfo: true, lfo2: true };
}

impl FrameParams {
    /// The matrix rows that do something.
    pub(crate) fn live_mods(&self) -> &[(usize, usize, f64)] {
        &self.mods[..self.live_mods]
    }

    /// What can be heard: a source with a modulation slot of nonzero amount while it is on, or as an
    /// LFO amount's modulation source, which reads a raw LFO. Osc 1 Shape's slot counts at any
    /// amount, since that one is smoothed within the block. Every field that names a source has to
    /// be read here, or its modulation stops between block ends.
    pub(crate) fn sources_heard(&self) -> Heard {
        let heard = |source: usize, on: bool| {
            let routed = self.osc1_shape_mod_src == source
                || self.pitch_mods.iter().chain(&self.filter_mods).any(|&(src, amount)| src == source && amount != 0.0)
                || self.live_mods().iter().any(|&(src, ..)| src == source);
            let modulates_amount = self.lfo_amount_mod_src == source || self.lfo2_amount_mod_src == source;
            (on && routed) || modulates_amount
        };
        Heard {
            env2: heard(params::SOURCE_ENV2, true),
            lfo: heard(params::SOURCE_LFO1, self.lfo_on),
            lfo2: heard(params::SOURCE_LFO2, self.lfo2_on),
        }
    }
}

/// The last result of a costly function of one number, computed again only when its input moves:
/// most of a held voice's inputs stay put from sample to sample. The result is the function's own,
/// bit for bit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Memo {
    input: f64,
    output: f64,
}

impl Memo {
    /// Holds nothing yet: no number equals NaN, so the first call computes.
    pub(crate) const EMPTY: Self = Self { input: f64::NAN, output: 0.0 };

    #[inline]
    pub(crate) fn of(&mut self, input: f64, compute: impl FnOnce(f64) -> f64) -> f64 {
        if input != self.input {
            *self = Self { input, output: compute(input) };
        }
        self.output
    }
}

/// A single voice slot.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Voice {
    pub slot: u8,
    pub active: bool,
    pub key: u8,
    pub velocity: f32,
    pub down: bool,
    pub sustained: bool,
    pub seq: i64,
    pub pan: f32,
    pub level: f32,
    pub detune_cents: f64,
    pub role: VoiceRole,
    /// Pitch in semitones relative to MIDI key zero, without transpose, including glide.
    pub pitch_now: f64,
    pub pitch_from: f64,
    pub pitch_target: f64,
    pub glide_pos: f64,
    pub osc1: Oscillator,
    pub osc2: Oscillator,
    pub sub: Oscillator,
    pub env1: Adsr,
    pub env2: Adsr,
    pub lfo_phase: f64,
    pub lfo_prev: f64,
    pub lfo2_phase: f64,
    pub lfo2_prev: f64,
    pub env2_prev: f64,
    pub cyc_phase: f64,
    pub filter: SynthFilter,
    /// Whether the current note's filter has been seeded for self-oscillation. Seeded once on each
    /// upward crossing of [`SELF_OSCILLATION_RESONANCE`], so later resonance changes can start it
    /// without reinjecting energy every sample.
    pub filter_oscillating: bool,
    pub noise_state: u32,
    pub instance: Option<NoteInstanceId>,
    pub expression: NoteExpressionState,
    osc1_hz: Memo,
    osc2_hz: Memo,
    sub_hz: Memo,
    note_hz: Memo,
    lfo_speed: Memo,
    lfo2_speed: Memo,
    cycle_speed: Memo,
    osc1_gain: Memo,
    osc2_gain: Memo,
    noise_gain: Memo,
    sub_gain: Memo,
    cutoff: Memo,
    high_pass: Memo,
    master: Memo,
    /// The seed [`Self::variation`] was drawn for, and its offsets for Osc 1, Osc 2, filter and sub.
    variation_seed: Option<u32>,
    variation: [f64; 4],
}

impl Voice {
    /// An inactive voice for `slot`.
    pub fn at(slot: usize) -> Self {
        let s = slot as u8;
        Self {
            slot: s,
            active: false,
            key: 0,
            velocity: 0.0,
            down: false,
            sustained: false,
            seq: -1,
            pan: 0.0,
            level: 1.0,
            detune_cents: 0.0,
            role: VoiceRole::Single,
            pitch_now: 60.0,
            pitch_from: 60.0,
            pitch_target: 60.0,
            glide_pos: 1.0,
            osc1: Oscillator::new(hash_signed(0x1234_5678, u64::from(s), 11) + 0.5),
            osc2: Oscillator::new(hash_signed(0x1234_5678, u64::from(s), 12) + 0.5),
            sub: Oscillator::new(hash_signed(0x1234_5678, u64::from(s), 13) + 0.5),
            env1: Adsr::default(),
            env2: Adsr::default(),
            lfo_phase: 0.0,
            lfo_prev: 0.0,
            lfo2_phase: 0.0,
            lfo2_prev: 0.0,
            env2_prev: 0.0,
            cyc_phase: 0.0,
            filter: SynthFilter::new(),
            filter_oscillating: false,
            noise_state: noise_seed(1, s),
            instance: None,
            expression: NoteExpressionState::NEUTRAL,
            osc1_hz: Memo::EMPTY,
            osc2_hz: Memo::EMPTY,
            sub_hz: Memo::EMPTY,
            note_hz: Memo::EMPTY,
            lfo_speed: Memo::EMPTY,
            lfo2_speed: Memo::EMPTY,
            cycle_speed: Memo::EMPTY,
            osc1_gain: Memo::EMPTY,
            osc2_gain: Memo::EMPTY,
            noise_gain: Memo::EMPTY,
            sub_gain: Memo::EMPTY,
            cutoff: Memo::EMPTY,
            high_pass: Memo::EMPTY,
            master: Memo::EMPTY,
            variation_seed: None,
            variation: [0.0; 4],
        }
    }

    /// Whether the voice still produces sound.
    pub fn is_playing(&self) -> bool {
        self.active && self.level > 0.0 && (!self.env1.is_idle() || self.down || self.sustained)
    }

    /// Whether this voice is held or sustained by the pedal.
    pub fn is_held(&self) -> bool {
        self.active && (self.down || self.sustained)
    }

    /// Starts or retriggers the envelopes and initializes the phase state for a new note.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        &mut self,
        retrigger: bool,
        lfo_phase: f64,
        lfo2_phase: f64,
        phase_offset: f64,
        pan: f32,
        level: f32,
        detune_cents: f64,
    ) {
        self.active = true;
        self.down = true;
        self.sustained = false;
        self.pan = pan;
        self.level = level;
        self.detune_cents = detune_cents;
        self.pitch_from = self.pitch_target;
        self.pitch_now = self.pitch_target;
        self.glide_pos = 1.0;
        if retrigger {
            self.osc1.set_phase(phase_offset);
            self.osc2.set_phase(phase_offset);
            self.sub.set_phase(phase_offset);
        }
        self.env1.reset();
        self.env1.gate_on();
        self.env2.reset();
        self.env2.gate_on();
        self.cyc_phase = 0.0;
        self.env2_prev = 0.0;
        self.lfo_phase = lfo_phase;
        self.lfo_prev = 0.0;
        self.lfo2_phase = lfo2_phase;
        self.lfo2_prev = 0.0;
        self.filter.reset();
        self.filter_oscillating = false;
    }

    /// Releases the envelope gate for this voice.
    pub fn release(&mut self) {
        self.env1.gate_off();
        self.env2.gate_off();
    }

    /// Changes the target pitch, optionally gliding from the current pitch in Mono legato.
    pub fn retune(&mut self, key: u8, glide: bool) {
        self.key = key;
        self.pitch_target = f64::from(key);
        if glide {
            self.pitch_from = self.pitch_now;
            self.glide_pos = 0.0;
        } else {
            self.pitch_now = self.pitch_target;
            self.pitch_from = self.pitch_target;
            self.glide_pos = 1.0;
        }
    }

    /// Renders one stereo sample and advances every state.
    pub fn render(&mut self, f: &FrameParams) -> [f64; 2] {
        if !self.active {
            return [0.0, 0.0];
        }
        let layout = voice_layout(self.role, f.mono_thickness, f.stereo_spread, f.unison_strength);
        self.pan = layout.0;
        self.level = layout.1;
        self.detune_cents = layout.2;
        // Glide toward the target pitch.
        if self.glide_pos < 1.0 {
            if f.glide_seconds.is_finite() && f.glide_seconds > 0.0 && f.sample_rate > 0.0 {
                self.glide_pos = (self.glide_pos + 1.0 / (f.glide_seconds * f.sample_rate)).min(1.0);
                self.pitch_now = self.pitch_from + (self.pitch_target - self.pitch_from) * self.glide_pos;
            } else {
                self.pitch_now = self.pitch_target;
                self.glide_pos = 1.0;
            }
        }
        let env1 = self.env1.next(f.env1[0], f.env1[1], f.env1[2], f.env1[3], f.sample_rate);
        let pressure =
            if self.instance.is_some() { self.expression.value(NoteExpressionKind::Pressure) } else { f.pressure };
        let slide = if self.instance.is_some() { self.expression.value(NoteExpressionKind::Timbre) } else { 0.0 };
        let key_semitones = self.pitch_now + f.transpose;
        let key_source = ((key_semitones - 60.0) / 60.0).clamp(-1.0, 1.0);
        let velocity = f64::from(self.velocity.clamp(0.0, 1.0));

        let mut previous = [0.0f64; 10];
        previous[1] = env1;
        previous[params::SOURCE_ENV2] = self.env2_prev;
        previous[params::SOURCE_LFO1] = self.lfo_prev;
        previous[4] = key_source;
        previous[5] = velocity;
        previous[6] = f.mod_wheel;
        previous[7] = pressure;
        previous[8] = slide;
        previous[params::SOURCE_LFO2] = self.lfo2_prev;

        // Matrix destinations for the rates are computed from the previous sample's sources
        // so the modulation has no algebraic loop.
        let mut lfo_octaves = 0.0;
        let mut lfo2_octaves = 0.0;
        let mut cyc_octaves = 0.0;
        for &(src, dst, amount) in f.live_mods() {
            let value = source_value(src, &previous);
            if dst == params::DESTINATION_LFO1_RATE {
                lfo_octaves += value * amount * 4.0;
            } else if dst == params::DESTINATION_CYCLE_RATE {
                cyc_octaves += value * amount * 4.0;
            } else if dst == params::DESTINATION_LFO2_RATE {
                lfo2_octaves += value * amount * 4.0;
            }
        }

        let expr_pitch =
            if self.instance.is_some() && f.note_pb { self.expression.value(NoteExpressionKind::Pitch) } else { 0.0 };
        let bend_semitones = f.pitch_bend * f.pitch_bend_range;
        // The ratio-mode LFO and cycling envelope follow the note's pitch-modulated frequency;
        // using the previous sample's sources keeps the LFO's own pitch modulation loop-free.
        let needs_note_hz = f.lfo_rate_mode == 1 || f.lfo2_rate_mode == 1 || (f.env2_cycling && f.env2_rate_mode == 1);
        let note_frequency = if needs_note_hz {
            let mut pitch_mod = 0.0;
            for &(src, amount) in &f.pitch_mods {
                pitch_mod += source_value(src, &previous) * amount * 48.0;
            }
            self.note_hz.of(key_semitones + bend_semitones + expr_pitch + pitch_mod, frequency_from_semitones)
        } else {
            0.0
        };

        // LFO phase and value.
        let lfo_increment = match f.lfo_fixed_steps[0] {
            Some(step) => step,
            None => {
                let rate = Rate::new(f.lfo_rate_mode, f.lfo_rate, f.lfo_ratio, f.lfo_time, f.lfo_beats);
                let hz = rate_frequency(&rate, note_frequency, f.beats_per_second, f.sample_rate)
                    * self.lfo_speed.of(lfo_octaves.clamp(-8.0, 8.0), |octaves| 2.0f64.powf(octaves));
                (hz / f.sample_rate).max(0.0)
            }
        };
        if f.lfo_wave.is_one_shot() {
            self.lfo_phase = (self.lfo_phase + lfo_increment).min(1.0);
        } else {
            // Keep the cycle count in the integer part: Sample & Hold and Wander choose a new
            // random value per whole cycle, and the periodic waves wrap their own fraction.
            self.lfo_phase += lfo_increment;
            if self.lfo_phase > 1e9 {
                self.lfo_phase -= 1e9;
            }
        }
        let lfo_raw = if f.heard.lfo {
            let seed = u64::from(f.variation_seed).wrapping_mul(0x9e37_79b9) ^ u64::from(self.slot);
            mod_wave(f.lfo_wave, self.lfo_phase, seed)
        } else {
            0.0
        };

        // Second LFO phase and value: independent rate, wave and modulation.
        let lfo2_increment = match f.lfo_fixed_steps[1] {
            Some(step) => step,
            None => {
                let rate = Rate::new(f.lfo2_rate_mode, f.lfo2_rate, f.lfo2_ratio, f.lfo2_time, f.lfo2_beats);
                let hz = rate_frequency(&rate, note_frequency, f.beats_per_second, f.sample_rate)
                    * self.lfo2_speed.of(lfo2_octaves.clamp(-8.0, 8.0), |octaves| 2.0f64.powf(octaves));
                (hz / f.sample_rate).max(0.0)
            }
        };
        if f.lfo2_wave.is_one_shot() {
            self.lfo2_phase = (self.lfo2_phase + lfo2_increment).min(1.0);
        } else {
            self.lfo2_phase += lfo2_increment;
            if self.lfo2_phase > 1e9 {
                self.lfo2_phase -= 1e9;
            }
        }
        let lfo2_raw = if f.heard.lfo2 {
            let seed = u64::from(f.variation_seed).wrapping_mul(0x85eb_ca6b) ^ u64::from(self.slot) ^ 0x51ed_270b;
            mod_wave(f.lfo2_wave, self.lfo2_phase, seed)
        } else {
            0.0
        };

        // Env 2 or the cycling envelope.
        let env2 = if f.env2_cycling {
            let cyc_choice = Rate::new(f.env2_rate_mode, f.env2_rate, f.env2_ratio, f.env2_time, f.env2_beats);
            let cyc_frequency = rate_frequency(&cyc_choice, note_frequency, f.beats_per_second, f.sample_rate)
                * self.cycle_speed.of(cyc_octaves.clamp(-8.0, 8.0), |octaves| 2.0f64.powf(octaves));
            self.cyc_phase = wrap_into(self.cyc_phase + (cyc_frequency / f.sample_rate).max(0.0), 1.0);
            if f.heard.env2 { cycling(f.env2_tilt, f.env2_hold, self.cyc_phase) } else { 0.0 }
        } else {
            self.env2.advance(f.env2, f.sample_rate, f.heard.env2)
        };

        let mut sources = previous;
        sources[1] = env1;
        sources[params::SOURCE_ENV2] = env2;
        sources[params::SOURCE_LFO1] = lfo_raw;
        sources[params::SOURCE_LFO2] = lfo2_raw;
        let lfo_amount = if f.lfo_on {
            (f.lfo_amount + f.lfo_amount_mod_amount * source_value(f.lfo_amount_mod_src, &sources)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lfo2_amount = if f.lfo2_on {
            (f.lfo2_amount + f.lfo2_amount_mod_amount * source_value(f.lfo2_amount_mod_src, &sources)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lfo = lfo_raw * lfo_amount;
        let lfo2 = lfo2_raw * lfo2_amount;
        sources[params::SOURCE_LFO1] = lfo;
        sources[params::SOURCE_LFO2] = lfo2;

        // Matrix destination sums, indexed by destination choice.
        let mut destination = [0.0f64; 13];
        for &(src, dst, amount) in f.live_mods() {
            if (1..13).contains(&dst)
                && let Some(slot) = destination.get_mut(dst)
            {
                *slot += source_value(src, &sources) * amount;
            }
        }

        let mut pitch_mod = 0.0;
        for &(src, amount) in &f.pitch_mods {
            pitch_mod += source_value(src, &sources) * amount * 48.0;
        }
        let shape =
            (f.osc1_shape + f.osc1_shape_mod_amount * source_value(f.osc1_shape_mod_src, &sources) + destination[2])
                .clamp(0.0, 1.0);

        let variation = f.variation.clamp(0.0, 1.0);
        if self.variation_seed != Some(f.variation_seed) {
            let draw = |stream| hash_signed(u64::from(f.variation_seed), u64::from(self.slot), stream);
            self.variation = [draw(1), draw(2), draw(3), draw(4)];
            self.variation_seed = Some(f.variation_seed);
        }
        let variation1_cents = self.variation[0] * 12.0 * variation;
        let variation2_cents = self.variation[1] * 12.0 * variation;
        let variation_filter_octaves = self.variation[2] * 0.35 * variation;
        let variation_sub_cents = self.variation[3] * 12.0 * variation;

        let base_pitch = self.pitch_now + f.transpose + bend_semitones + expr_pitch + pitch_mod;
        let detune = self.detune_cents / 100.0;
        let semitones1 = base_pitch + detune + 12.0 * f.osc1_oct + variation1_cents / 100.0;
        let semitones2 =
            base_pitch + detune + 12.0 * f.osc2_oct + f.osc2_detune + destination[4] * 12.0 + variation2_cents / 100.0;
        let semitones_sub = base_pitch + detune + 12.0 * f.sub_oct + variation_sub_cents / 100.0;
        let sample_rate = if f.sample_rate > 0.0 { f.sample_rate } else { 48_000.0 };

        let osc1_gain =
            if f.osc1_on { self.osc1_gain.of(f.osc1_gain_db + destination[1] * 36.0, amplitude) } else { 0.0 };
        let osc2_gain =
            if f.osc2_on { self.osc2_gain.of(f.osc2_gain_db + destination[3] * 36.0, amplitude) } else { 0.0 };
        let noise_gain =
            if f.noise_on { self.noise_gain.of(f.noise_gain_db + destination[5] * 36.0, amplitude) } else { 0.0 };
        let sub_gain = if f.sub_on { self.sub_gain.of(f.sub_gain_db, amplitude) } else { 0.0 };
        let w1 = if f.osc1_on {
            self.osc1.tick(f.osc1_wave, shape, self.osc1_hz.of(semitones1, frequency_from_semitones), sample_rate)
        } else {
            0.0
        };
        let w2 = if f.osc2_on {
            self.osc2.tick(f.osc2_wave, 0.0, self.osc2_hz.of(semitones2, frequency_from_semitones), sample_rate)
        } else {
            0.0
        };
        let wsub = if f.sub_on {
            self.sub.tick(
                Waveform::Rectangle,
                0.0,
                self.sub_hz.of(semitones_sub, frequency_from_semitones),
                sample_rate,
            )
        } else {
            0.0
        };
        let noise = if f.noise_on { noise_next(&mut self.noise_state) } else { 0.0 };

        let mut filtered_in = 0.0;
        let mut bypass = 0.0;
        let mut max_filtered_amp = 0.0f64;
        for (gain, wave, to_filter) in [
            (osc1_gain, w1, f.osc1_to_filter),
            (osc2_gain, w2, f.osc2_to_filter),
            (noise_gain, noise, f.noise_to_filter),
        ] {
            if gain <= 0.0 {
                continue;
            }
            if to_filter {
                filtered_in += wave * (gain / REFERENCE_GAIN);
                max_filtered_amp = max_filtered_amp.max(gain);
            } else {
                bypass += wave * gain;
            }
        }
        if sub_gain > 0.0 {
            if f.sub_to_filter {
                filtered_in += wsub * (sub_gain / REFERENCE_GAIN);
                max_filtered_amp = max_filtered_amp.max(sub_gain);
            } else {
                bypass += wsub * sub_gain;
            }
        }
        let pre = knee_clip(filtered_in.clamp(-64.0, 64.0), 1.0);
        let mut cutoff_octaves = f.filter_freq_log2
            + f.filter_key * (key_semitones - 60.0) / 12.0
            + variation_filter_octaves
            + f.filter_mods[0].1 * source_value(f.filter_mods[0].0, &sources) * 9.0
            + f.filter_mods[1].1 * source_value(f.filter_mods[1].0, &sources) * 9.0
            + destination[6] * 9.0;
        if !cutoff_octaves.is_finite() {
            cutoff_octaves = 13.0;
        }
        let cutoff = self.cutoff.of(cutoff_octaves.clamp(4.0, 15.0), |octaves| 2.0f64.powf(octaves));
        let mut hp_octaves = f.filter_hp_log2 + destination[8] * 9.0;
        if !hp_octaves.is_finite() {
            hp_octaves = 4.0;
        }
        let high_pass = self.high_pass.of(hp_octaves.clamp(3.0, 15.0), |octaves| 2.0f64.powf(octaves));
        let resonance = (f.filter_res + destination[7]).clamp(0.0, 1.3);
        self.filter.set(&SynthFilterSettings { sample_rate, kind: f.filter_kind, cutoff, resonance, high_pass });
        if resonance >= SELF_OSCILLATION_RESONANCE {
            if !self.filter_oscillating {
                // One deterministic seed on each upward crossing: a high resonance reached later
                // or by modulation starts oscillating even with every source silent.
                let seed = f64::from(self.slot) + f64::from(self.velocity) * 0.37 + f64::from(self.key) * 0.01;
                self.filter.excite(seed);
                self.filter_oscillating = true;
            }
        } else {
            self.filter_oscillating = false;
        }
        let filtered_out = self.filter.process(pre);
        let post_drive = max_filtered_amp.clamp(1.0, 8.0);
        let filtered_scaled = knee_clip(filtered_out * post_drive, 1.0) / post_drive * REFERENCE_GAIN;
        let mixed = filtered_scaled + bypass;

        // Amplitude: Env 1, velocity, loudness compensation and Volume, with the matrix's move.
        // The silence floor applies to the volume before low-note compensation, so a low note
        // never leaks past minimum Volume.
        let velocity_gain = (1.0 - f.vel_to_vol) + f.vel_to_vol * velocity;
        let compensation_db = 2.5 * ((60.0 - f64::from(self.key)) / 36.0).clamp(0.0, 1.0).powi(2);
        let master_db = f.volume_db + destination[11] * 36.0;
        let master = if master_db.is_finite() && master_db > SILENCE_DB {
            self.master.of(master_db + compensation_db, amplitude)
        } else {
            0.0
        };
        let amplitude_out = env1 * velocity_gain * master * f64::from(self.level);
        let out = mixed * amplitude_out;

        let pan = f64::from(self.pan.clamp(-1.0, 1.0));
        let left = (1.0 - pan).min(1.0);
        let right = (1.0 + pan).min(1.0);
        let stereo = [out * left, out * right];
        self.lfo_prev = lfo;
        self.lfo2_prev = lfo2;
        self.env2_prev = env2;
        if !self.down && !self.sustained && self.env1.stage() == AdsrStage::Idle {
            self.active = false;
            self.instance = None;
        }
        stereo
    }
}

/// The value of modulation source `index` in `sources`, or zero for Off or an unknown index.
#[inline]
fn source_value(index: usize, sources: &[f64]) -> f64 {
    if index == 0 { 0.0 } else { sources.get(index).copied().unwrap_or(0.0) }
}

/// Equal-tempered frequency of a MIDI-key position in semitones, safely bounded.
#[inline]
pub(crate) fn frequency_from_semitones(semitones: f64) -> f64 {
    if !semitones.is_finite() {
        return 440.0;
    }
    let s = semitones.clamp(-200.0, 200.0);
    440.0 * 2.0f64.powf((s - 69.0) / 12.0)
}

/// One LFO or cycling-envelope time choice.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rate {
    pub mode: usize,
    pub rate: f64,
    pub ratio: f64,
    pub time: f64,
    pub beats: f64,
}

impl Rate {
    pub const fn new(mode: usize, rate: f64, ratio: f64, time: f64, beats: f64) -> Self {
        Self { mode, rate, ratio, time, beats }
    }
}

/// Frequency in hertz of an LFO or cycling envelope in one of the four time modes.
pub(crate) fn rate_frequency(choice: &Rate, note_hz: f64, beats_per_second: f64, sample_rate: f64) -> f64 {
    let top = sample_rate.max(1.0) * 0.95;
    let hz = match choice.mode {
        1 => note_hz * choice.ratio.max(0.0),
        2 => 1.0 / choice.time.max(1e-6),
        3 => beats_per_second / choice.beats.max(1e-6),
        _ => choice.rate,
    };
    if hz.is_finite() { hz.clamp(0.0, top) } else { 0.0 }
}

/// Beat length for a sync choice index.
pub(crate) fn sync_beats(index: usize) -> f64 {
    SYNC_BEATS.get(index).copied().unwrap_or(1.0)
}

/// Linear gain from decibels; at or below -70 dB is exact silence.
#[inline]
fn amplitude(db: f64) -> f64 {
    if !db.is_finite() || db <= -70.0 { 0.0 } else { 10.0f64.powf(db / 20.0).min(MAX_SOURCE_GAIN) }
}

/// A deterministic signed value in -1..1 for `seed`, `slot` and `stream` (splitmix64).
pub(crate) fn hash_signed(seed: u64, slot: u64, stream: u64) -> f64 {
    let mut x = seed
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(slot.wrapping_mul(0xbf58_476d_1ce4_e5b9))
        .wrapping_add(stream.wrapping_mul(0x94d0_49bb_1331_11eb));
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    ((x >> 11) as f64) / ((1u64 << 53) as f64) * 2.0 - 1.0
}

/// Nonzero xorshift state derived from a seed and slot for white noise.
pub(crate) fn noise_seed(seed: u32, slot: u8) -> u32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ u32::from(slot).wrapping_mul(0x85eb_ca6b) ^ 0x6d2b_79f5;
    x |= 1;
    x
}

#[inline]
fn noise_next(state: &mut u32) -> f64 {
    let mut x = *state;
    if x == 0 {
        x = 0x6d2b_79f5;
    }
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as f64 / 4_294_967_295.0) * 2.0 - 1.0
}
