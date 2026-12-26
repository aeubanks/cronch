use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use bevy::audio::{AudioSinkPlayback, PlaybackMode, Volume};
use bevy::prelude::*;
use cronch_core::{Caste, CreatureEmote};

use crate::AppSet;
use crate::hud::HudAction;

pub const SAMPLE_RATE: u32 = 44_100;
const SAMPLE_RATE_F32: f32 = 44_100.0;
pub const CHANNELS: u16 = 1;
pub const BITS_PER_SAMPLE: u16 = 16;
pub const WAV_HEADER_BYTES: usize = 44;
pub const MAX_SYNTH_PEAK: f32 = 0.85;
pub const MASTER_VOLUME_LINEAR: f32 = 0.55;
pub const MAX_SIMULTANEOUS_VOICES: usize = 8;
pub const MAX_SIMULTANEOUS_CHATTER_VOICES: usize = 4;
pub const ARCHETYPE_VOICE_GAP_SECS: f64 = 0.120;
const VOICE_TTL_MARGIN_SECS: f32 = 0.15;
const CRITTER_COOLDOWN_SLOTS: usize = 32;

pub const EMOTE_COUNT: usize = 7;

pub const ALL_EMOTES: [CreatureEmote; EMOTE_COUNT] = [
    CreatureEmote::Heart,
    CreatureEmote::Rage,
    CreatureEmote::Alert,
    CreatureEmote::Forage,
    CreatureEmote::Cook,
    CreatureEmote::Panic,
    CreatureEmote::Stun,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SfxPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SfxKind {
    PickChomp,
    PressStamp,
    CannonFire,
    ClashRing,
    RigImpact,
    DrillTick,
    HatchTransition,
    RelicDraft,
    LeaderAlert,
    BrothSlurp,
    Fanfare,
}

impl SfxKind {
    pub const COUNT: usize = 11;

    pub const ALL: [Self; Self::COUNT] = [
        Self::PickChomp,
        Self::PressStamp,
        Self::CannonFire,
        Self::ClashRing,
        Self::RigImpact,
        Self::DrillTick,
        Self::HatchTransition,
        Self::RelicDraft,
        Self::LeaderAlert,
        Self::BrothSlurp,
        Self::Fanfare,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::PickChomp => 0,
            Self::PressStamp => 1,
            Self::CannonFire => 2,
            Self::ClashRing => 3,
            Self::RigImpact => 4,
            Self::DrillTick => 5,
            Self::HatchTransition => 6,
            Self::RelicDraft => 7,
            Self::LeaderAlert => 8,
            Self::BrothSlurp => 9,
            Self::Fanfare => 10,
        }
    }

    #[must_use]
    pub const fn duration_secs(self) -> f32 {
        match self {
            Self::PickChomp => 0.095,
            Self::PressStamp => 0.160,
            Self::CannonFire => 0.240,
            Self::ClashRing => 0.210,
            Self::RigImpact => 0.220,
            Self::DrillTick => 0.055,
            Self::HatchTransition => 0.340,
            Self::RelicDraft => 0.320,
            Self::LeaderAlert => 0.420,
            Self::BrothSlurp => 0.200,
            Self::Fanfare => 0.560,
        }
    }

    #[must_use]
    pub const fn cooldown_secs(self) -> f64 {
        match self {
            Self::PickChomp | Self::ClashRing => 0.067,
            Self::PressStamp => 0.117,
            Self::CannonFire => 0.100,
            Self::RigImpact => 0.133,
            Self::DrillTick => 0.083,
            Self::HatchTransition => 0.300,
            Self::RelicDraft => 0.200,
            Self::LeaderAlert => 0.500,
            Self::BrothSlurp => 0.150,
            Self::Fanfare => 0.600,
        }
    }

    #[must_use]
    pub const fn priority(self) -> SfxPriority {
        match self {
            Self::DrillTick => SfxPriority::Low,
            Self::PickChomp | Self::PressStamp | Self::ClashRing | Self::BrothSlurp => {
                SfxPriority::Normal
            }
            Self::CannonFire | Self::RigImpact | Self::HatchTransition | Self::RelicDraft => {
                SfxPriority::High
            }
            Self::LeaderAlert | Self::Fanfare => SfxPriority::Critical,
        }
    }

    #[must_use]
    pub const fn base_gain(self) -> f32 {
        match self {
            Self::PickChomp => 0.65,
            Self::PressStamp | Self::Fanfare => 0.78,
            Self::CannonFire => 0.80,
            Self::ClashRing => 0.62,
            Self::RigImpact => 0.82,
            Self::DrillTick => 0.42,
            Self::HatchTransition => 0.70,
            Self::RelicDraft => 0.68,
            Self::LeaderAlert => 0.76,
            Self::BrothSlurp => 0.66,
        }
    }

    const fn noise_seed(self) -> u32 {
        match self {
            Self::PickChomp => 0x11A3_7C01,
            Self::PressStamp => 0x22B4_8D02,
            Self::CannonFire => 0x33C5_9E03,
            Self::ClashRing => 0x44D6_AF04,
            Self::RigImpact => 0x55E7_B005,
            Self::DrillTick => 0x66F8_C106,
            Self::HatchTransition => 0x7709_D207,
            Self::RelicDraft => 0x881A_E308,
            Self::LeaderAlert => 0x992B_F409,
            Self::BrothSlurp => 0xAA3C_050A,
            Self::Fanfare => 0xBB4D_160B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceArchetype {
    SlimeGrazer,
    SlimeCrown,
    BeetleWorker,
    BeetleMatriarch,
    GoblinScavenger,
    GoblinChef,
    GoblinTinker,
    GoblinWarchief,
    CaveGrub,
}

impl VoiceArchetype {
    pub const COUNT: usize = 9;

    pub const ALL: [Self; Self::COUNT] = [
        Self::SlimeGrazer,
        Self::SlimeCrown,
        Self::BeetleWorker,
        Self::BeetleMatriarch,
        Self::GoblinScavenger,
        Self::GoblinChef,
        Self::GoblinTinker,
        Self::GoblinWarchief,
        Self::CaveGrub,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::SlimeGrazer => 0,
            Self::SlimeCrown => 1,
            Self::BeetleWorker => 2,
            Self::BeetleMatriarch => 3,
            Self::GoblinScavenger => 4,
            Self::GoblinChef => 5,
            Self::GoblinTinker => 6,
            Self::GoblinWarchief => 7,
            Self::CaveGrub => 8,
        }
    }

    #[must_use]
    pub const fn from_caste(caste: Caste) -> Self {
        match caste {
            Caste::SlimeGrazer => Self::SlimeGrazer,
            Caste::SlimeCrown => Self::SlimeCrown,
            Caste::BeetleMiner | Caste::BeetleGuard => Self::BeetleWorker,
            Caste::BeetleMatriarch => Self::BeetleMatriarch,
            Caste::GoblinScavenger => Self::GoblinScavenger,
            Caste::GoblinChef => Self::GoblinChef,
            Caste::GoblinTinker => Self::GoblinTinker,
            Caste::GoblinWarchief => Self::GoblinWarchief,
            Caste::CaveGrub => Self::CaveGrub,
        }
    }

    const fn seed_tag(self) -> u32 {
        match self {
            Self::SlimeGrazer => 1,
            Self::SlimeCrown => 2,
            Self::BeetleWorker => 3,
            Self::BeetleMatriarch => 4,
            Self::GoblinScavenger => 5,
            Self::GoblinChef => 6,
            Self::GoblinTinker => 7,
            Self::GoblinWarchief => 8,
            Self::CaveGrub => 9,
        }
    }

    const fn base_timing_ms(self) -> (f32, f32) {
        match self {
            Self::SlimeGrazer => (66.0, 20.0),
            Self::SlimeCrown => (82.0, 24.0),
            Self::BeetleWorker | Self::GoblinScavenger => (64.0, 18.0),
            Self::BeetleMatriarch => (82.0, 22.0),
            Self::GoblinChef => (72.0, 18.0),
            Self::GoblinTinker => (44.0, 11.0),
            Self::GoblinWarchief => (84.0, 22.0),
            Self::CaveGrub => (52.0, 16.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicePriority {
    Ambient = 0,
    Reactive = 1,
    Urgent = 2,
}

#[must_use]
pub const fn emote_index(emote: CreatureEmote) -> usize {
    match emote {
        CreatureEmote::Heart => 0,
        CreatureEmote::Rage => 1,
        CreatureEmote::Alert => 2,
        CreatureEmote::Forage => 3,
        CreatureEmote::Cook => 4,
        CreatureEmote::Panic => 5,
        CreatureEmote::Stun => 6,
    }
}

#[must_use]
pub const fn emote_voice_priority(emote: CreatureEmote) -> VoicePriority {
    match emote {
        CreatureEmote::Forage | CreatureEmote::Cook => VoicePriority::Ambient,
        CreatureEmote::Alert | CreatureEmote::Rage => VoicePriority::Reactive,
        CreatureEmote::Heart | CreatureEmote::Panic | CreatureEmote::Stun => VoicePriority::Urgent,
    }
}

#[must_use]
pub const fn emote_sfx_priority(emote: CreatureEmote) -> SfxPriority {
    match emote_voice_priority(emote) {
        VoicePriority::Ambient => SfxPriority::Low,
        VoicePriority::Reactive | VoicePriority::Urgent => SfxPriority::Normal,
    }
}

#[must_use]
pub const fn emote_cooldown_secs(emote: CreatureEmote) -> f64 {
    match emote_voice_priority(emote) {
        VoicePriority::Ambient => 2.60,
        VoicePriority::Reactive => 1.00,
        VoicePriority::Urgent => 0.65,
    }
}

const fn emote_base_syllables(emote: CreatureEmote) -> u8 {
    match emote {
        CreatureEmote::Rage
        | CreatureEmote::Alert
        | CreatureEmote::Forage
        | CreatureEmote::Stun => 2,
        CreatureEmote::Heart | CreatureEmote::Cook => 3,
        CreatureEmote::Panic => 4,
    }
}

const fn emote_seed_tag(emote: CreatureEmote) -> u32 {
    match emote {
        CreatureEmote::Heart => 1,
        CreatureEmote::Rage => 2,
        CreatureEmote::Alert => 3,
        CreatureEmote::Forage => 4,
        CreatureEmote::Cook => 5,
        CreatureEmote::Panic => 6,
        CreatureEmote::Stun => 7,
    }
}

const fn emote_playback_speed_bias(emote: CreatureEmote) -> f32 {
    match emote {
        CreatureEmote::Heart => 1.04,
        CreatureEmote::Rage => 0.94,
        CreatureEmote::Alert => 1.06,
        CreatureEmote::Forage => 0.98,
        CreatureEmote::Cook => 1.00,
        CreatureEmote::Panic => 1.14,
        CreatureEmote::Stun => 0.86,
    }
}

#[must_use]
pub const fn utterance_syllables(archetype: VoiceArchetype, emote: CreatureEmote) -> u8 {
    let base = emote_base_syllables(emote);
    match archetype {
        VoiceArchetype::GoblinTinker => {
            if base < 4 {
                base + 1
            } else {
                4
            }
        }
        VoiceArchetype::GoblinWarchief => {
            if base > 3 {
                3
            } else {
                base
            }
        }
        VoiceArchetype::CaveGrub => {
            if base > 2 {
                2
            } else {
                base
            }
        }
        VoiceArchetype::SlimeGrazer
        | VoiceArchetype::SlimeCrown
        | VoiceArchetype::BeetleWorker
        | VoiceArchetype::BeetleMatriarch
        | VoiceArchetype::GoblinScavenger
        | VoiceArchetype::GoblinChef => base,
    }
}

#[must_use]
pub fn critter_voice_speed(critter_id: u32, emote: CreatureEmote) -> f32 {
    let mut mixed = critter_id.wrapping_add(0x9E37_79B9);
    mixed = (mixed ^ (mixed >> 16)).wrapping_mul(0x85EB_CA6B);
    mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xC2B2_AE35);
    mixed ^= mixed >> 16;
    let signed = u32_to_signed_unit(mixed);
    let individual = 1.0 + signed * 0.09;
    (individual * emote_playback_speed_bias(emote)).clamp(0.78, 1.32)
}

#[derive(Clone, Copy)]
struct EmoteProsody {
    pitch_mult: f32,
    speed_mult: f32,
    sweep: f32,
    vib_hz: f32,
    vib_depth: f32,
    drive: f32,
    gain: f32,
}

const fn prosody_for(emote: CreatureEmote) -> EmoteProsody {
    match emote {
        CreatureEmote::Heart => EmoteProsody {
            pitch_mult: 1.16,
            speed_mult: 1.04,
            sweep: 0.28,
            vib_hz: 6.0,
            vib_depth: 0.025,
            drive: 1.05,
            gain: 0.66,
        },
        CreatureEmote::Rage => EmoteProsody {
            pitch_mult: 0.86,
            speed_mult: 1.20,
            sweep: -0.30,
            vib_hz: 18.0,
            vib_depth: 0.030,
            drive: 1.45,
            gain: 0.72,
        },
        CreatureEmote::Alert => EmoteProsody {
            pitch_mult: 1.12,
            speed_mult: 1.26,
            sweep: 0.36,
            vib_hz: 0.0,
            vib_depth: 0.0,
            drive: 1.15,
            gain: 0.68,
        },
        CreatureEmote::Forage => EmoteProsody {
            pitch_mult: 0.98,
            speed_mult: 0.90,
            sweep: 0.08,
            vib_hz: 4.0,
            vib_depth: 0.015,
            drive: 1.0,
            gain: 0.54,
        },
        CreatureEmote::Cook => EmoteProsody {
            pitch_mult: 1.04,
            speed_mult: 0.92,
            sweep: 0.14,
            vib_hz: 8.5,
            vib_depth: 0.035,
            drive: 1.05,
            gain: 0.60,
        },
        CreatureEmote::Panic => EmoteProsody {
            pitch_mult: 1.36,
            speed_mult: 1.42,
            sweep: 0.22,
            vib_hz: 22.0,
            vib_depth: 0.085,
            drive: 1.20,
            gain: 0.70,
        },
        CreatureEmote::Stun => EmoteProsody {
            pitch_mult: 0.78,
            speed_mult: 0.72,
            sweep: -0.42,
            vib_hz: 5.5,
            vib_depth: 0.105,
            drive: 1.10,
            gain: 0.64,
        },
    }
}

fn usize_to_f32(value: usize) -> f32 {
    let hi = u16::try_from((value >> 16).min(usize::from(u16::MAX))).unwrap_or(u16::MAX);
    let lo = u16::try_from(value & 0xFFFF).unwrap_or(0);
    f32::from(hi) * 65_536.0 + f32::from(lo)
}

fn u32_to_signed_unit(bits: u32) -> f32 {
    let hi = u16::try_from(bits >> 16).unwrap_or(0);
    (f32::from(hi) / 32_767.5) - 1.0
}

fn secs_to_sample_count(secs: f32) -> usize {
    if !secs.is_finite() || secs <= 0.0 {
        return 0;
    }
    let target = (secs * SAMPLE_RATE_F32).round();
    let mut lo: u32 = 0;
    let mut hi: u32 = SAMPLE_RATE.saturating_mul(4);
    while lo < hi {
        let mid = lo.midpoint(hi);
        let mid_f = usize_to_f32(usize::try_from(mid).unwrap_or(0));
        if mid_f < target {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    usize::try_from(lo).unwrap_or(0)
}

struct NoiseRng(u32);

impl NoiseRng {
    const fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    fn next_u32(&mut self) -> u32 {
        let mut state = self.0;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.0 = state;
        state
    }

    fn next_signed(&mut self) -> f32 {
        u32_to_signed_unit(self.next_u32())
    }
}

struct OnePoleLp {
    alpha: f32,
    state: f32,
}

impl OnePoleLp {
    fn new(cutoff_hz: f32) -> Self {
        let alpha = (1.0 - (-TAU * cutoff_hz / SAMPLE_RATE_F32).exp()).clamp(0.01, 0.99);
        Self { alpha, state: 0.0 }
    }

    fn tick(&mut self, input: f32) -> f32 {
        self.state += self.alpha * (input - self.state);
        self.state
    }
}

struct Resonator {
    coeff_a1: f32,
    coeff_a2: f32,
    gain: f32,
    prev_y1: f32,
    prev_y2: f32,
}

impl Resonator {
    fn new(freq_hz: f32, bandwidth_hz: f32) -> Self {
        let freq = freq_hz.clamp(60.0, SAMPLE_RATE_F32 * 0.44);
        let radius = (-PI * bandwidth_hz.max(20.0) / SAMPLE_RATE_F32)
            .exp()
            .clamp(0.05, 0.995);
        let omega = TAU * freq / SAMPLE_RATE_F32;
        let coeff_a1 = -2.0 * radius * omega.cos();
        let coeff_a2 = radius * radius;
        let gain = (1.0 - radius)
            * (1.0 + radius * radius - 2.0 * radius * (2.0 * omega).cos())
                .max(1e-6)
                .sqrt();
        Self {
            coeff_a1,
            coeff_a2,
            gain,
            prev_y1: 0.0,
            prev_y2: 0.0,
        }
    }

    fn tick(&mut self, input: f32) -> f32 {
        let output =
            self.gain * input - self.coeff_a1 * self.prev_y1 - self.coeff_a2 * self.prev_y2;
        self.prev_y2 = self.prev_y1;
        self.prev_y1 = output;
        output
    }
}

fn sine(phase: f32) -> f32 {
    (phase * TAU).sin()
}

fn triangle(phase: f32) -> f32 {
    1.0 - 4.0 * (phase.rem_euclid(1.0) - 0.5).abs()
}

fn soft_square(phase: f32) -> f32 {
    ((phase * TAU).sin() * 3.0).tanh()
}

fn lowpass(prev: f32, input: f32, alpha: f32) -> f32 {
    prev + alpha.clamp(0.0, 1.0) * (input - prev)
}

fn envelope_ad(time: f32, dur: f32, attack: f32, decay_pow: f32) -> f32 {
    if time <= 0.0 || time >= dur || dur <= 0.0 {
        return 0.0;
    }
    if attack > 0.0 && time < attack {
        return (time / attack).clamp(0.0, 1.0);
    }
    let span = (dur - attack).max(0.0001);
    ((dur - time) / span).clamp(0.0, 1.0).powf(decay_pow)
}

fn raised_cosine_env(progress: f32, attack: f32, release: f32) -> f32 {
    if progress < attack {
        0.5 - 0.5 * (PI * progress / attack).cos()
    } else if progress > 1.0 - release {
        0.5 - 0.5 * (PI * (1.0 - progress) / release).cos()
    } else {
        1.0
    }
}

fn edge_taper(index: usize, len: usize) -> f32 {
    if len < 2 || index == 0 || index + 1 >= len {
        return 0.0;
    }
    let fade_in = (usize_to_f32(index) / 64.0).min(1.0);
    let fade_out = (usize_to_f32(len - 1 - index) / 128.0).min(1.0);
    fade_in.min(fade_out)
}

#[must_use]
pub fn float_to_i16(sample: f32) -> i16 {
    if !sample.is_finite() {
        return 0;
    }
    let clamped = sample.clamp(-1.0, 1.0);
    let scaled = (clamped * f32::from(i16::MAX)).round();
    let bits = scaled.to_bits();
    let negative = (bits >> 31) != 0;
    let exp_bits = (bits >> 23) & 0xFF;
    if exp_bits < 127 {
        return 0;
    }
    let exp = exp_bits - 127;
    if exp >= 15 {
        return if negative { i16::MIN } else { i16::MAX };
    }
    let mantissa = (bits & 0x007F_FFFF) | 0x0080_0000;
    let mag = u16::try_from(mantissa >> (23 - exp)).unwrap_or(0);
    if negative {
        i16::try_from(-i32::from(mag)).unwrap_or(i16::MIN)
    } else {
        i16::try_from(mag).unwrap_or(i16::MAX)
    }
}

struct SfxOscState {
    phase_a: f32,
    phase_b: f32,
    phase_c: f32,
    lp_state: f32,
}

impl SfxOscState {
    const fn new() -> Self {
        Self {
            phase_a: 0.0,
            phase_b: 0.0,
            phase_c: 0.0,
            lp_state: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct SfxSampleContext {
    elapsed: f32,
    dur: f32,
    dt: f32,
    noise: f32,
}

fn eval_sfx_melodic_sample(
    kind: SfxKind,
    ctx: SfxSampleContext,
    ratio: f32,
    osc: &mut SfxOscState,
) -> f32 {
    match kind {
        SfxKind::HatchTransition => {
            let hum_freq = 85.0 + (130.0 - 85.0) * ratio;
            osc.phase_a += hum_freq * ctx.dt;
            let hiss_env = envelope_ad(ctx.elapsed - 0.04, 0.24, 0.025, 1.6);
            osc.lp_state = lowpass(osc.lp_state, ctx.noise, 0.26);
            let latch_elapsed = ctx.elapsed - 0.25;
            let latch_ratio = (latch_elapsed / 0.09).clamp(0.0, 1.0);
            osc.phase_b += (190.0 + (70.0 - 190.0) * latch_ratio) * ctx.dt;
            let hum = triangle(osc.phase_a) * envelope_ad(ctx.elapsed, 0.30, 0.015, 1.4);
            let latch = sine(osc.phase_b) * envelope_ad(latch_elapsed, 0.09, 0.002, 2.0);
            hum * 0.48 + osc.lp_state * hiss_env * 0.42 + latch * 0.65
        }
        SfxKind::RelicDraft => {
            let notes = [(0.000_f32, 523.25_f32), (0.065, 659.25), (0.130, 783.99)];
            let mut acc = 0.0;
            for (start, freq) in notes {
                let note_t = ctx.elapsed - start;
                let env = envelope_ad(note_t, 0.19, 0.006, 2.1);
                if env > 0.0 {
                    let phase = note_t * freq;
                    acc += (sine(phase) * 0.68 + triangle(phase * 2.0) * 0.24) * env;
                }
            }
            acc * 0.72
        }
        SfxKind::LeaderAlert => {
            osc.phase_a += 440.0 * ctx.dt;
            osc.phase_b += 622.25 * ctx.dt;
            let pulse_a = envelope_ad(ctx.elapsed, 0.18, 0.005, 1.2);
            let pulse_b = envelope_ad(ctx.elapsed - 0.22, 0.18, 0.005, 1.2);
            let env = pulse_a.max(pulse_b);
            (soft_square(osc.phase_a) * 0.52 + soft_square(osc.phase_b) * 0.48) * env
        }
        SfxKind::BrothSlurp => {
            let wobble = (ctx.elapsed * 24.0 * TAU).sin();
            let freq = 260.0 + (880.0 - 260.0) * ratio.powf(1.3) + wobble * 45.0;
            osc.phase_a += freq * ctx.dt;
            osc.lp_state = lowpass(osc.lp_state, ctx.noise, 0.18);
            let env = envelope_ad(ctx.elapsed, ctx.dur, 0.012, 1.6);
            let mod_amp = 0.75 + 0.25 * wobble;
            (sine(osc.phase_a) * 0.72 * mod_amp + osc.lp_state * 0.30) * env
        }
        SfxKind::Fanfare => {
            let notes = [
                (0.00_f32, 0.16_f32, 523.25_f32),
                (0.10, 0.16, 659.25),
                (0.20, 0.16, 783.99),
                (0.30, 0.26, 1046.50),
            ];
            let mut acc = 0.0;
            for (start, note_dur, freq) in notes {
                let note_t = ctx.elapsed - start;
                let env = envelope_ad(note_t, note_dur, 0.006, 1.5);
                if env > 0.0 {
                    let phase = note_t * freq;
                    acc += (soft_square(phase) * 0.48 + triangle(phase * 0.5) * 0.36) * env;
                }
            }
            acc * 0.70
        }
        SfxKind::PickChomp
        | SfxKind::PressStamp
        | SfxKind::CannonFire
        | SfxKind::ClashRing
        | SfxKind::RigImpact
        | SfxKind::DrillTick => 0.0,
    }
}

fn eval_sfx_sample(kind: SfxKind, ctx: SfxSampleContext, osc: &mut SfxOscState) -> f32 {
    let ratio = (ctx.elapsed / ctx.dur).clamp(0.0, 1.0);
    match kind {
        SfxKind::PickChomp => {
            let freq = 340.0 + (95.0 - 340.0) * ratio;
            osc.phase_a += freq * ctx.dt;
            let body = triangle(osc.phase_a) * envelope_ad(ctx.elapsed, ctx.dur, 0.003, 2.2);
            let crunch = ctx.noise * envelope_ad(ctx.elapsed, 0.045, 0.002, 2.5);
            body * 0.72 + crunch * 0.42
        }
        SfxKind::PressStamp => {
            let freq = 155.0 + (42.0 - 155.0) * ratio.powf(0.7);
            osc.phase_a += freq * ctx.dt;
            osc.phase_b += 480.0 * ctx.dt;
            osc.lp_state = lowpass(osc.lp_state, ctx.noise, 0.14);
            let thud = sine(osc.phase_a) * envelope_ad(ctx.elapsed, ctx.dur, 0.003, 1.8);
            let slam = osc.lp_state * envelope_ad(ctx.elapsed, ctx.dur, 0.002, 2.2);
            let ping = triangle(osc.phase_b) * envelope_ad(ctx.elapsed, 0.030, 0.001, 2.4);
            thud * 0.78 + slam * 0.55 + ping * 0.25
        }
        SfxKind::CannonFire => {
            let freq = 220.0 + (38.0 - 220.0) * ratio.powf(0.55);
            osc.phase_a += freq * ctx.dt;
            let alpha = 0.45 + (0.06 - 0.45) * ratio;
            osc.lp_state = lowpass(osc.lp_state, ctx.noise, alpha);
            let boom = sine(osc.phase_a) * envelope_ad(ctx.elapsed, ctx.dur, 0.002, 1.8);
            let blast = osc.lp_state * envelope_ad(ctx.elapsed, ctx.dur, 0.002, 1.5);
            boom * 0.72 + blast * 0.65
        }
        SfxKind::ClashRing => {
            osc.phase_a += 1180.0 * ctx.dt;
            osc.phase_b += 1790.0 * ctx.dt;
            osc.phase_c += 2640.0 * ctx.dt;
            let ring_env = envelope_ad(ctx.elapsed, ctx.dur, 0.001, 2.4);
            let bell =
                sine(osc.phase_a) * 0.50 + sine(osc.phase_b) * 0.32 + sine(osc.phase_c) * 0.22;
            let hit = ctx.noise * envelope_ad(ctx.elapsed, 0.018, 0.001, 2.0);
            bell * ring_env + hit * 0.35
        }
        SfxKind::RigImpact => {
            let freq = 125.0 + (32.0 - 125.0) * ratio.powf(0.65);
            osc.phase_a += freq * ctx.dt;
            osc.phase_b += 290.0 * ctx.dt;
            osc.lp_state = lowpass(osc.lp_state, ctx.noise, 0.22);
            let hull =
                (sine(osc.phase_a) * 1.8).tanh() * envelope_ad(ctx.elapsed, ctx.dur, 0.002, 1.9);
            let crunch = osc.lp_state * envelope_ad(ctx.elapsed, ctx.dur, 0.002, 2.0);
            let clang = triangle(osc.phase_b) * envelope_ad(ctx.elapsed, 0.090, 0.001, 2.4);
            hull * 0.72 + crunch * 0.52 + clang * 0.28
        }
        SfxKind::DrillTick => {
            let freq = 210.0 + (150.0 - 210.0) * ratio;
            osc.phase_a += freq * ctx.dt;
            osc.lp_state = lowpass(osc.lp_state, ctx.noise, 0.35);
            let env = envelope_ad(ctx.elapsed, ctx.dur, 0.002, 2.0);
            (soft_square(osc.phase_a) * 0.62 + osc.lp_state * 0.38) * env
        }
        SfxKind::HatchTransition
        | SfxKind::RelicDraft
        | SfxKind::LeaderAlert
        | SfxKind::BrothSlurp
        | SfxKind::Fanfare => eval_sfx_melodic_sample(kind, ctx, ratio, osc),
    }
}

#[must_use]
pub fn synthesize_samples(kind: SfxKind) -> Vec<f32> {
    let dur = kind.duration_secs();
    let len = secs_to_sample_count(dur).max(2);
    let dt = 1.0 / SAMPLE_RATE_F32;
    let gain = kind.base_gain().min(MAX_SYNTH_PEAK);
    let mut rng = NoiseRng::new(kind.noise_seed());
    let mut osc = SfxOscState::new();
    let mut out = Vec::with_capacity(len);

    for idx in 0..len {
        let ctx = SfxSampleContext {
            elapsed: usize_to_f32(idx) * dt,
            dur,
            dt,
            noise: rng.next_signed(),
        };
        let raw = eval_sfx_sample(kind, ctx, &mut osc);
        let shaped = raw.tanh() * gain * edge_taper(idx, len);
        out.push(shaped.clamp(-MAX_SYNTH_PEAK, MAX_SYNTH_PEAK) + 0.0);
    }

    out
}

#[derive(Clone, Copy)]
struct SyllableSpec {
    count: usize,
    pitch_scale: f32,
    prosody: EmoteProsody,
    syl_idx: usize,
    is_last: bool,
}

fn synth_slime_syllable(out: &mut Vec<f32>, is_crown: bool, spec: SyllableSpec) {
    let base_f0 = (if is_crown { 340.0 } else { 420.0 }) * spec.pitch_scale;
    let chirp_end = if spec.prosody.sweep < -0.2 {
        0.78
    } else {
        1.52
    };
    let end_mult = chirp_end
        + if spec.is_last {
            spec.prosody.sweep * 0.45
        } else {
            0.0
        };
    let mut phase = 0.0_f32;
    let mut pop_phase = 0.0_f32;
    let mut bell_phase = 0.0_f32;
    let denom = usize_to_f32(spec.count.max(1));

    for idx in 0..spec.count {
        let ratio = usize_to_f32(idx) / denom;
        let elapsed = usize_to_f32(idx) / SAMPLE_RATE_F32;
        let vib = 1.0 + spec.prosody.vib_depth * (TAU * spec.prosody.vib_hz * elapsed).sin();
        let freq = base_f0 * (1.0 + (end_mult - 1.0) * (ratio * ratio)) * vib;
        phase += TAU * freq / SAMPLE_RATE_F32;
        pop_phase += TAU * (freq * 2.3) / SAMPLE_RATE_F32;
        bell_phase += TAU * (base_f0 * 0.5) / SAMPLE_RATE_F32;

        let env = raised_cosine_env(ratio, 0.14, 0.34);
        let bubble = phase.sin() + 0.20 * (phase * 0.5).sin();
        let pop = pop_phase.sin() * (-elapsed * 140.0).exp() * 0.45;
        let bell = if is_crown {
            let decay = (-elapsed * 14.0).exp();
            (bell_phase.sin() * 0.32
                + (bell_phase * 2.0).sin() * 0.20
                + (bell_phase * 2.76).sin() * 0.14)
                * decay
        } else {
            0.0
        };
        out.push((bubble * 0.72 + pop + bell) * env);
    }
}

fn synth_beetle_syllable(
    out: &mut Vec<f32>,
    is_matriarch: bool,
    spec: SyllableSpec,
    rng: &mut NoiseRng,
) {
    let base_f0 = (if is_matriarch { 105.0 } else { 148.0 }) * spec.pitch_scale;
    let mut buzz_lp = OnePoleLp::new(if is_matriarch { 780.0 } else { 620.0 });
    let mut brass = Resonator::new(base_f0 * 3.0, 160.0);
    let mut phase = 0.0_f32;
    let click_len = secs_to_sample_count(0.009);
    let click_gap = secs_to_sample_count(0.013);
    let denom = usize_to_f32(spec.count.max(1));

    for idx in 0..spec.count {
        let ratio = usize_to_f32(idx) / denom;
        let elapsed = usize_to_f32(idx) / SAMPLE_RATE_F32;
        let trill = if is_matriarch {
            1.0 + 0.055 * (TAU * 28.0 * elapsed).sin()
        } else {
            1.0
        };
        let vib = 1.0 + spec.prosody.vib_depth * (TAU * spec.prosody.vib_hz * elapsed).sin();
        let freq = base_f0 * (1.0 + spec.prosody.sweep * 0.35 * ratio) * vib * trill;
        phase = (phase + freq / SAMPLE_RATE_F32).fract();

        let saw = 2.0 * phase - 1.0;
        let buzz = buzz_lp.tick(saw);
        let brass_layer = if is_matriarch {
            brass.tick(saw) * (0.48 + 0.20 * (TAU * 28.0 * elapsed).sin())
        } else {
            0.0
        };

        let click = if idx < click_len || (idx >= click_gap && idx < click_gap + click_len) {
            let click_idx = if idx < click_len {
                idx
            } else {
                idx - click_gap
            };
            let click_t = usize_to_f32(click_idx) / SAMPLE_RATE_F32;
            let decay = (-click_t * 260.0).exp();
            ((TAU * 1180.0 * click_t).sin() * 0.55
                + (TAU * 1840.0 * click_t).sin() * 0.35
                + rng.next_signed() * 0.25)
                * decay
        } else {
            0.0
        };

        let env = raised_cosine_env(ratio, 0.08, 0.26);
        out.push((buzz * 0.65 + brass_layer) * env + click * 0.78);
    }
}

fn synth_goblin_syllable(
    out: &mut Vec<f32>,
    archetype: VoiceArchetype,
    spec: SyllableSpec,
    rng: &mut NoiseRng,
) {
    const VOWELS: [(f32, f32); 5] = [
        (720.0, 1180.0),
        (540.0, 1850.0),
        (340.0, 2220.0),
        (480.0, 920.0),
        (600.0, 1340.0),
    ];

    let (base_f0, duty, extra_vib_hz, extra_vib_depth, vowel_idx) = match archetype {
        VoiceArchetype::GoblinChef => (270.0, 0.38, 11.0, 0.055, [3, 0, 4, 3][spec.syl_idx % 4]),
        VoiceArchetype::GoblinTinker => (355.0, 0.22, 16.0, 0.025, [2, 1, 2, 4][spec.syl_idx % 4]),
        VoiceArchetype::GoblinWarchief => (158.0, 0.34, 0.0, 0.0, [0, 3, 4, 0][spec.syl_idx % 4]),
        VoiceArchetype::SlimeGrazer
        | VoiceArchetype::SlimeCrown
        | VoiceArchetype::BeetleWorker
        | VoiceArchetype::BeetleMatriarch
        | VoiceArchetype::GoblinScavenger
        | VoiceArchetype::CaveGrub => (
            255.0,
            0.32,
            0.0,
            0.0,
            (spec.syl_idx + usize::try_from(rng.next_u32() % 5).unwrap_or(0)) % 5,
        ),
    };

    let (formant_a, formant_b) = VOWELS[vowel_idx];
    let formant_scale = match archetype {
        VoiceArchetype::GoblinTinker => 1.18,
        VoiceArchetype::GoblinWarchief => 0.80,
        VoiceArchetype::SlimeGrazer
        | VoiceArchetype::SlimeCrown
        | VoiceArchetype::BeetleWorker
        | VoiceArchetype::BeetleMatriarch
        | VoiceArchetype::GoblinScavenger
        | VoiceArchetype::GoblinChef
        | VoiceArchetype::CaveGrub => 1.0,
    };
    let mut res_a = Resonator::new(formant_a * formant_scale, 130.0);
    let mut res_b = Resonator::new(formant_b * formant_scale, 190.0);
    let mut rasp_lp = OnePoleLp::new(900.0);
    let mut phase = 0.0_f32;
    let mut sub_phase = 0.0_f32;
    let denom = usize_to_f32(spec.count.max(1));

    let local_sweep = if spec.is_last {
        spec.prosody.sweep
    } else if spec.syl_idx.is_multiple_of(2) {
        0.18
    } else {
        -0.15
    };
    let attack = if archetype == VoiceArchetype::GoblinTinker {
        0.08
    } else {
        0.14
    };

    for idx in 0..spec.count {
        let ratio = usize_to_f32(idx) / denom;
        let elapsed = usize_to_f32(idx) / SAMPLE_RATE_F32;
        let vib = 1.0
            + spec.prosody.vib_depth * (TAU * spec.prosody.vib_hz * elapsed).sin()
            + extra_vib_depth * (TAU * extra_vib_hz * elapsed).sin();
        let freq = base_f0 * spec.pitch_scale * (1.0 + local_sweep * ratio) * vib;
        phase = (phase + freq / SAMPLE_RATE_F32).fract();
        sub_phase = (sub_phase + (freq * 0.5) / SAMPLE_RATE_F32).fract();

        let pulse = if phase < duty { 1.0 } else { -1.0 };
        let tri = 4.0 * (phase - 0.5).abs() - 1.0;
        let mut glottal = pulse * 0.62 + tri * 0.38;

        if archetype == VoiceArchetype::GoblinWarchief {
            let sub = if sub_phase < 0.5 { 1.0 } else { -1.0 };
            let grit = rasp_lp.tick(rng.next_signed());
            glottal = glottal * 0.72 + sub * 0.24 + grit * 0.18;
        }

        let shaped = res_a.tick(glottal) * 0.65 + res_b.tick(glottal) * 0.42;
        let env = raised_cosine_env(ratio, attack, 0.26);
        out.push(shaped * env);
    }
}

fn synth_grub_syllable(out: &mut Vec<f32>, spec: SyllableSpec) {
    let base_f0 = 560.0 * spec.pitch_scale;
    let mut phase = 0.0_f32;
    let denom = usize_to_f32(spec.count.max(1));

    for idx in 0..spec.count {
        let ratio = usize_to_f32(idx) / denom;
        let elapsed = usize_to_f32(idx) / SAMPLE_RATE_F32;
        let vib = 1.0 + spec.prosody.vib_depth * (TAU * spec.prosody.vib_hz * elapsed).sin();
        let freq = base_f0 * (1.0 + (0.22 + spec.prosody.sweep * 0.4) * ratio) * vib;
        phase += freq / SAMPLE_RATE_F32;

        let env = raised_cosine_env(ratio, 0.16, 0.32);
        let chirp = sine(phase) * 0.72 + triangle(phase * 1.5) * 0.28;
        out.push(chirp * env);
    }
}

const fn emote_contour_bias(
    emote: CreatureEmote,
    step_ratio: f32,
    idx: usize,
    is_last: bool,
) -> f32 {
    match emote {
        CreatureEmote::Heart => 0.90 + 0.24 * step_ratio,
        CreatureEmote::Rage => 1.08 - 0.22 * step_ratio,
        CreatureEmote::Alert => {
            if is_last {
                1.16
            } else {
                0.96
            }
        }
        CreatureEmote::Cook => {
            if idx.is_multiple_of(2) {
                1.0
            } else {
                1.10
            }
        }
        CreatureEmote::Panic => 1.0 + 0.14 * step_ratio,
        CreatureEmote::Stun => 1.05 - 0.28 * step_ratio,
        CreatureEmote::Forage => 0.98 + 0.06 * step_ratio,
    }
}

#[must_use]
pub fn synthesize_voice_samples(archetype: VoiceArchetype, emote: CreatureEmote) -> Vec<f32> {
    let prosody = prosody_for(emote);
    let seed = archetype.seed_tag().wrapping_mul(73_856_093)
        ^ emote_seed_tag(emote).wrapping_mul(19_349_663)
        ^ 0x5A17_C0DE;
    let mut rng = NoiseRng::new(seed);
    let syl_count = usize::from(utterance_syllables(archetype, emote));
    let (base_syl_ms, base_gap_ms) = archetype.base_timing_ms();
    let mut raw_pcm = Vec::with_capacity(usize::try_from(SAMPLE_RATE / 2).unwrap_or(22_050));

    for syl_idx in 0..syl_count {
        let jitter = 1.0 + rng.next_signed() * 0.06;
        let dur_secs = ((base_syl_ms / prosody.speed_mult) * jitter).clamp(30.0, 140.0) / 1000.0;
        let count = secs_to_sample_count(dur_secs).max(2);
        let is_last = syl_idx + 1 == syl_count;
        let step_ratio = if syl_count > 1 {
            usize_to_f32(syl_idx) / usize_to_f32(syl_count - 1)
        } else {
            0.5
        };
        let contour = emote_contour_bias(emote, step_ratio, syl_idx, is_last);
        let pitch_scale = prosody.pitch_mult * contour * (1.0 + rng.next_signed() * 0.05);
        let spec = SyllableSpec {
            count,
            pitch_scale,
            prosody,
            syl_idx,
            is_last,
        };

        match archetype {
            VoiceArchetype::SlimeGrazer => synth_slime_syllable(&mut raw_pcm, false, spec),
            VoiceArchetype::SlimeCrown => synth_slime_syllable(&mut raw_pcm, true, spec),
            VoiceArchetype::BeetleWorker => {
                synth_beetle_syllable(&mut raw_pcm, false, spec, &mut rng);
            }
            VoiceArchetype::BeetleMatriarch => {
                synth_beetle_syllable(&mut raw_pcm, true, spec, &mut rng);
            }
            VoiceArchetype::GoblinScavenger
            | VoiceArchetype::GoblinChef
            | VoiceArchetype::GoblinTinker
            | VoiceArchetype::GoblinWarchief => {
                synth_goblin_syllable(&mut raw_pcm, archetype, spec, &mut rng);
            }
            VoiceArchetype::CaveGrub => synth_grub_syllable(&mut raw_pcm, spec),
        }

        if !is_last {
            let gap_secs = (base_gap_ms / prosody.speed_mult) * 0.001;
            let gap_samples = secs_to_sample_count(gap_secs);
            raw_pcm.resize(raw_pcm.len().saturating_add(gap_samples), 0.0);
        }
    }

    if raw_pcm.len() < 2 {
        return vec![0.0, 0.0];
    }

    let driven_peak = raw_pcm.iter().fold(0.001_f32, |acc, &sample| {
        acc.max((sample * prosody.drive).tanh().abs())
    });
    let target_gain = prosody.gain.min(MAX_SYNTH_PEAK);
    let norm = target_gain / driven_peak.max(0.25);
    let len = raw_pcm.len();

    raw_pcm
        .into_iter()
        .enumerate()
        .map(|(idx, sample)| {
            let shaped = (sample * prosody.drive).tanh() * norm * edge_taper(idx, len);
            shaped.clamp(-MAX_SYNTH_PEAK, MAX_SYNTH_PEAK) + 0.0
        })
        .collect()
}

#[must_use]
pub fn encode_wav_pcm16(samples: &[f32]) -> Vec<u8> {
    let max_samples = usize::try_from((u32::MAX - 36) / 2).unwrap_or(usize::MAX);
    let count = samples.len().min(max_samples);
    let data_bytes_usize = count.saturating_mul(2);
    let data_bytes = u32::try_from(data_bytes_usize).unwrap_or(0);
    let chunk_size = 36_u32.saturating_add(data_bytes);
    let byte_rate = SAMPLE_RATE
        .saturating_mul(u32::from(CHANNELS))
        .saturating_mul(u32::from(BITS_PER_SAMPLE / 8));
    let block_align = CHANNELS.saturating_mul(BITS_PER_SAMPLE / 8);

    let mut out = Vec::with_capacity(WAV_HEADER_BYTES.saturating_add(data_bytes_usize));
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&chunk_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for &sample in samples.iter().take(count) {
        out.extend_from_slice(&float_to_i16(sample).to_le_bytes());
    }

    out
}

#[must_use]
pub fn generate_sfx_wav(kind: SfxKind) -> Vec<u8> {
    let samples = synthesize_samples(kind);
    encode_wav_pcm16(&samples)
}

const fn voice_clip_slot(archetype: VoiceArchetype, emote: CreatureEmote) -> usize {
    archetype.index() * EMOTE_COUNT + emote_index(emote)
}

#[derive(Debug, Clone, Copy)]
struct CritterCooldownSlot {
    critter_id: u32,
    last_played_secs: f64,
    last_priority: VoicePriority,
    cooldown_secs: f64,
}

#[derive(Resource, Debug)]
pub struct SfxCooldownGate {
    last_played_secs: [Option<f64>; SfxKind::COUNT],
    last_archetype_secs: [Option<f64>; VoiceArchetype::COUNT],
    critter_slots: [Option<CritterCooldownSlot>; CRITTER_COOLDOWN_SLOTS],
}

impl Default for SfxCooldownGate {
    fn default() -> Self {
        Self {
            last_played_secs: [None; SfxKind::COUNT],
            last_archetype_secs: [None; VoiceArchetype::COUNT],
            critter_slots: [None; CRITTER_COOLDOWN_SLOTS],
        }
    }
}

impl SfxCooldownGate {
    pub fn try_acquire(&mut self, kind: SfxKind, now_secs: f64) -> bool {
        if !now_secs.is_finite() {
            return false;
        }
        let idx = kind.index();
        if let Some(prev) = self.last_played_secs[idx]
            && (now_secs < prev || (now_secs - prev) < kind.cooldown_secs())
        {
            return false;
        }
        self.last_played_secs[idx] = Some(now_secs);
        true
    }

    pub fn try_acquire_voice(
        &mut self,
        critter_id: u32,
        archetype: VoiceArchetype,
        emote: CreatureEmote,
        now_secs: f64,
    ) -> bool {
        if !now_secs.is_finite() {
            return false;
        }
        let arch_idx = archetype.index();
        if let Some(prev_arch) = self.last_archetype_secs[arch_idx]
            && (now_secs < prev_arch || (now_secs - prev_arch) < ARCHETYPE_VOICE_GAP_SECS)
        {
            return false;
        }

        let priority = emote_voice_priority(emote);
        let mut target_slot = None;
        let mut oldest_slot = 0;
        let mut oldest_time = f64::INFINITY;

        for (idx, entry) in self.critter_slots.iter().enumerate() {
            match entry {
                Some(slot) if slot.critter_id == critter_id => {
                    let within_cd = now_secs < slot.last_played_secs
                        || (now_secs - slot.last_played_secs) < slot.cooldown_secs;
                    let preempt =
                        priority == VoicePriority::Urgent && slot.last_priority < priority;
                    if within_cd && !preempt {
                        return false;
                    }
                    target_slot = Some(idx);
                    break;
                }
                Some(slot) => {
                    if slot.last_played_secs < oldest_time {
                        oldest_time = slot.last_played_secs;
                        oldest_slot = idx;
                    }
                }
                None => {
                    if target_slot.is_none() {
                        target_slot = Some(idx);
                    }
                }
            }
        }

        let write_idx = target_slot.unwrap_or(oldest_slot);
        self.critter_slots[write_idx] = Some(CritterCooldownSlot {
            critter_id,
            last_played_secs: now_secs,
            last_priority: priority,
            cooldown_secs: emote_cooldown_secs(emote),
        });
        self.last_archetype_secs[arch_idx] = Some(now_secs);
        true
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaySfx(pub SfxKind);

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayCritterVoice {
    pub critter_id: u32,
    pub caste: Caste,
    pub emote: CreatureEmote,
}

#[derive(Resource)]
pub struct SfxBank {
    handles: [Handle<AudioSource>; SfxKind::COUNT],
    voice_clips: Vec<(Handle<AudioSource>, f32)>,
}

impl SfxBank {
    #[must_use]
    pub fn handle(&self, kind: SfxKind) -> Handle<AudioSource> {
        self.handles[kind.index()].clone()
    }

    #[must_use]
    pub fn voice_clip(
        &self,
        archetype: VoiceArchetype,
        emote: CreatureEmote,
    ) -> Option<(Handle<AudioSource>, f32)> {
        self.voice_clips
            .get(voice_clip_slot(archetype, emote))
            .cloned()
    }
}

#[derive(Resource, Debug, Default)]
pub struct AudioMuteState {
    muted: bool,
}

impl AudioMuteState {
    #[must_use]
    pub const fn is_muted(&self) -> bool {
        self.muted
    }
}

#[derive(Component, Debug)]
pub struct ActiveSfxVoice {
    pub priority: SfxPriority,
    pub remaining_secs: f32,
    pub is_voice: bool,
}

pub struct CronchAudioPlugin;

impl Plugin for CronchAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySfx>()
            .add_message::<PlayCritterVoice>()
            .init_resource::<SfxCooldownGate>()
            .init_resource::<AudioMuteState>()
            .add_systems(Startup, init_sfx_bank)
            .add_systems(
                Update,
                (
                    tick_active_sfx_voices,
                    dispatch_sfx_messages,
                    dispatch_critter_voices,
                )
                    .chain()
                    .in_set(AppSet::PostRender),
            );
    }
}

fn init_sfx_bank(
    mut commands: Commands,
    assets: Option<ResMut<Assets<AudioSource>>>,
    global_volume: Option<ResMut<GlobalVolume>>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    if let Some(mut gv) = global_volume {
        gv.volume = Volume::Linear(MASTER_VOLUME_LINEAR);
    }
    let handles = SfxKind::ALL.map(|kind| {
        let bytes = generate_sfx_wav(kind);
        assets.add(AudioSource {
            bytes: Arc::from(bytes),
        })
    });
    let mut voice_clips = Vec::with_capacity(VoiceArchetype::COUNT * EMOTE_COUNT);
    for archetype in VoiceArchetype::ALL {
        for emote in ALL_EMOTES {
            let samples = synthesize_voice_samples(archetype, emote);
            let duration_secs = usize_to_f32(samples.len()) / SAMPLE_RATE_F32;
            let bytes = encode_wav_pcm16(&samples);
            let handle = assets.add(AudioSource {
                bytes: Arc::from(bytes),
            });
            voice_clips.push((handle, duration_secs));
        }
    }
    commands.insert_resource(SfxBank {
        handles,
        voice_clips,
    });
}

pub(crate) fn apply_hud_mute(
    mut actions: MessageReader<HudAction>,
    mut mute: ResMut<AudioMuteState>,
    global_volume: Option<ResMut<GlobalVolume>>,
    mut sinks: Query<&mut AudioSink, With<ActiveSfxVoice>>,
) {
    let toggled = actions
        .read()
        .any(|action| matches!(action, HudAction::ToggleMute));
    if !toggled {
        return;
    }
    mute.muted = !mute.muted;
    if let Some(mut gv) = global_volume {
        gv.volume = if mute.muted {
            Volume::SILENT
        } else {
            Volume::Linear(MASTER_VOLUME_LINEAR)
        };
    }
    for mut sink in &mut sinks {
        if mute.muted {
            sink.mute();
        } else {
            sink.unmute();
        }
    }
}

fn tick_active_sfx_voices(
    mut commands: Commands,
    time: Res<Time>,
    mut voices: Query<(Entity, &mut ActiveSfxVoice)>,
) {
    let dt = time.into_inner().delta_secs();
    for (entity, mut voice) in &mut voices {
        voice.remaining_secs -= dt;
        if voice.remaining_secs <= 0.0 {
            commands.entity(entity).try_despawn();
        }
    }
}

fn find_steal_victim(
    tracked: &[(Entity, SfxPriority, f32, bool)],
    incoming_priority: SfxPriority,
    only_voices: bool,
) -> Option<usize> {
    tracked
        .iter()
        .enumerate()
        .filter(|(_, (_, prio, _, is_voice))| {
            *prio < incoming_priority && (!only_voices || *is_voice)
        })
        .min_by(|(_, (_, prio_a, rem_a, _)), (_, (_, prio_b, rem_b, _))| {
            prio_a.cmp(prio_b).then_with(|| rem_a.total_cmp(rem_b))
        })
        .map(|(idx, _)| idx)
}

fn dispatch_sfx_messages(
    mut commands: Commands,
    time: Res<Time>,
    bank: Option<Res<SfxBank>>,
    mute: Res<AudioMuteState>,
    mut gate: ResMut<SfxCooldownGate>,
    mut messages: MessageReader<PlaySfx>,
    mut active_voices: Query<(Entity, &ActiveSfxVoice)>,
) {
    let Some(bank) = bank.map(Res::into_inner) else {
        messages.clear();
        return;
    };
    if mute.into_inner().is_muted() {
        messages.clear();
        return;
    }

    let now_secs = time.into_inner().elapsed_secs_f64();
    let mut tracked: Vec<(Entity, SfxPriority, f32, bool)> = active_voices
        .iter_mut()
        .filter(|(_, voice)| voice.remaining_secs > 0.0)
        .map(|(entity, voice)| (entity, voice.priority, voice.remaining_secs, voice.is_voice))
        .collect();

    for PlaySfx(kind) in messages.read().copied() {
        if !gate.try_acquire(kind, now_secs) {
            continue;
        }
        let incoming_priority = kind.priority();
        if tracked.len() >= MAX_SIMULTANEOUS_VOICES {
            let Some(victim_idx) = find_steal_victim(&tracked, incoming_priority, false) else {
                continue;
            };
            let (victim_entity, _, _, _) = tracked.swap_remove(victim_idx);
            commands.entity(victim_entity).try_despawn();
        }

        let ttl = kind.duration_secs() + VOICE_TTL_MARGIN_SECS;
        let entity = commands
            .spawn((
                AudioPlayer::new(bank.handle(kind)),
                PlaybackSettings {
                    mode: PlaybackMode::Despawn,
                    volume: Volume::Linear(1.0),
                    ..default()
                },
                ActiveSfxVoice {
                    priority: incoming_priority,
                    remaining_secs: ttl,
                    is_voice: false,
                },
            ))
            .id();
        tracked.push((entity, incoming_priority, ttl, false));
    }
}

fn dispatch_critter_voices(
    mut commands: Commands,
    time: Res<Time>,
    bank: Option<Res<SfxBank>>,
    mute: Res<AudioMuteState>,
    mut gate: ResMut<SfxCooldownGate>,
    mut messages: MessageReader<PlayCritterVoice>,
    mut active_voices: Query<(Entity, &ActiveSfxVoice)>,
) {
    let Some(bank) = bank.map(Res::into_inner) else {
        messages.clear();
        return;
    };
    if mute.into_inner().is_muted() {
        messages.clear();
        return;
    }

    let now_secs = time.into_inner().elapsed_secs_f64();
    let mut tracked: Vec<(Entity, SfxPriority, f32, bool)> = active_voices
        .iter_mut()
        .filter(|(_, voice)| voice.remaining_secs > 0.0)
        .map(|(entity, voice)| (entity, voice.priority, voice.remaining_secs, voice.is_voice))
        .collect();

    for request in messages.read().copied() {
        let archetype = VoiceArchetype::from_caste(request.caste);
        if !gate.try_acquire_voice(request.critter_id, archetype, request.emote, now_secs) {
            continue;
        }
        let Some((handle, base_duration)) = bank.voice_clip(archetype, request.emote) else {
            continue;
        };

        let incoming_priority = emote_sfx_priority(request.emote);
        let active_chatter = tracked
            .iter()
            .filter(|(_, _, _, is_voice)| *is_voice)
            .count();
        if active_chatter >= MAX_SIMULTANEOUS_CHATTER_VOICES {
            let Some(victim_idx) = find_steal_victim(&tracked, incoming_priority, true) else {
                continue;
            };
            let (victim_entity, _, _, _) = tracked.swap_remove(victim_idx);
            commands.entity(victim_entity).try_despawn();
        } else if tracked.len() >= MAX_SIMULTANEOUS_VOICES {
            let Some(victim_idx) = find_steal_victim(&tracked, incoming_priority, false) else {
                continue;
            };
            let (victim_entity, _, _, _) = tracked.swap_remove(victim_idx);
            commands.entity(victim_entity).try_despawn();
        }

        let speed = critter_voice_speed(request.critter_id, request.emote);
        let ttl = (base_duration / speed) + VOICE_TTL_MARGIN_SECS;
        let entity = commands
            .spawn((
                AudioPlayer::new(handle),
                PlaybackSettings {
                    mode: PlaybackMode::Despawn,
                    volume: Volume::Linear(0.88),
                    speed,
                    ..default()
                },
                ActiveSfxVoice {
                    priority: incoming_priority,
                    remaining_secs: ttl,
                    is_voice: true,
                },
            ))
            .id();
        tracked.push((entity, incoming_priority, ttl, true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
        let slice = bytes.get(offset..offset + 2)?;
        Some(u16::from_le_bytes([slice[0], slice[1]]))
    }

    fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
        let slice = bytes.get(offset..offset + 4)?;
        Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn assert_valid_wav_header(wav: &[u8]) {
        assert!(wav.len() > WAV_HEADER_BYTES);
        let payload_len = wav.len() - WAV_HEADER_BYTES;
        assert_eq!(payload_len % 2, 0);
        let payload_u32 = u32::try_from(payload_len).expect("payload fits u32");

        assert_eq!(wav.get(0..4), Some(&b"RIFF"[..]));
        assert_eq!(read_u32_le(wav, 4), Some(36 + payload_u32));
        assert_eq!(wav.get(8..12), Some(&b"WAVE"[..]));
        assert_eq!(wav.get(12..16), Some(&b"fmt "[..]));
        assert_eq!(read_u32_le(wav, 16), Some(16));
        assert_eq!(read_u16_le(wav, 20), Some(1));
        assert_eq!(read_u16_le(wav, 22), Some(CHANNELS));
        assert_eq!(read_u32_le(wav, 24), Some(SAMPLE_RATE));
        assert_eq!(read_u32_le(wav, 28), Some(SAMPLE_RATE * 2));
        assert_eq!(read_u16_le(wav, 32), Some(2));
        assert_eq!(read_u16_le(wav, 34), Some(BITS_PER_SAMPLE));
        assert_eq!(wav.get(36..40), Some(&b"data"[..]));
        assert_eq!(read_u32_le(wav, 40), Some(payload_u32));
    }

    fn assert_bounded_and_click_free(samples: &[f32]) {
        assert!(samples.len() >= 2);
        assert_eq!(
            samples.first().map(|s| s.to_bits()),
            Some(0.0_f32.to_bits())
        );
        assert_eq!(samples.last().map(|s| s.to_bits()), Some(0.0_f32.to_bits()));

        let mut peak: f32 = 0.0;
        for &sample in samples {
            assert!(sample.is_finite());
            assert!(sample.abs() <= MAX_SYNTH_PEAK);
            peak = peak.max(sample.abs());
        }
        assert!(peak > 0.05);

        let max_pcm = i32::from(float_to_i16(MAX_SYNTH_PEAK)) + 1;
        let wav = encode_wav_pcm16(samples);
        assert!(wav.len() > WAV_HEADER_BYTES);
        if let Some(payload) = wav.get(WAV_HEADER_BYTES..) {
            for &chunk in payload.as_chunks::<2>().0 {
                let pcm = i16::from_le_bytes(chunk);
                assert!(i32::from(pcm).abs() <= max_pcm);
            }
        }
    }

    #[test]
    fn wav_headers_valid_for_all_sfx_and_voice_variants() {
        for kind in SfxKind::ALL {
            let wav = generate_sfx_wav(kind);
            assert_eq!(wav, generate_sfx_wav(kind));
            assert_valid_wav_header(&wav);
        }

        for archetype in VoiceArchetype::ALL {
            for emote in ALL_EMOTES {
                let wav = encode_wav_pcm16(&synthesize_voice_samples(archetype, emote));
                assert_eq!(
                    wav,
                    encode_wav_pcm16(&synthesize_voice_samples(archetype, emote))
                );
                assert_valid_wav_header(&wav);
            }
        }
    }

    #[test]
    fn samples_bounded_and_click_free() {
        assert_eq!(float_to_i16(f32::NAN), 0);
        assert_eq!(float_to_i16(f32::INFINITY), 0);
        assert_eq!(float_to_i16(f32::NEG_INFINITY), 0);
        assert_eq!(float_to_i16(2.5), i16::MAX);
        assert_eq!(float_to_i16(-2.5), -i16::MAX);

        for kind in SfxKind::ALL {
            let samples = synthesize_samples(kind);
            assert_bounded_and_click_free(&samples);
        }

        for archetype in VoiceArchetype::ALL {
            for emote in ALL_EMOTES {
                let samples = synthesize_voice_samples(archetype, emote);
                assert_bounded_and_click_free(&samples);
            }
        }
    }

    #[test]
    fn cooldown_gate_blocks_bursts_and_allows_after_window() {
        let mut gate = SfxCooldownGate::default();
        let cd = SfxKind::PickChomp.cooldown_secs();

        assert!(!gate.try_acquire(SfxKind::PickChomp, f64::NAN));
        assert!(gate.try_acquire(SfxKind::PickChomp, 0.0));
        assert!(!gate.try_acquire(SfxKind::PickChomp, 0.0));
        assert!(!gate.try_acquire(SfxKind::PickChomp, cd * 0.5));
        assert!(gate.try_acquire(SfxKind::ClashRing, cd * 0.5));
        assert!(!gate.try_acquire(SfxKind::PickChomp, cd - 0.001));
        assert!(gate.try_acquire(SfxKind::PickChomp, cd));
        assert!(!gate.try_acquire(SfxKind::PickChomp, cd + 0.01));
        assert!(gate.try_acquire(SfxKind::PickChomp, cd * 2.0 + 0.001));
    }

    #[test]
    fn voice_cooldown_and_critter_modulation_invariants() {
        let mut gate = SfxCooldownGate::default();
        assert!(!gate.try_acquire_voice(
            1,
            VoiceArchetype::GoblinScavenger,
            CreatureEmote::Forage,
            f64::NAN,
        ));
        assert!(gate.try_acquire_voice(
            1,
            VoiceArchetype::GoblinScavenger,
            CreatureEmote::Forage,
            0.0,
        ));
        assert!(!gate.try_acquire_voice(
            2,
            VoiceArchetype::GoblinScavenger,
            CreatureEmote::Alert,
            0.05,
        ));
        assert!(gate.try_acquire_voice(
            2,
            VoiceArchetype::GoblinScavenger,
            CreatureEmote::Alert,
            ARCHETYPE_VOICE_GAP_SECS + 0.01,
        ));
        assert!(!gate.try_acquire_voice(
            1,
            VoiceArchetype::GoblinScavenger,
            CreatureEmote::Forage,
            0.50,
        ));
        assert!(gate.try_acquire_voice(
            1,
            VoiceArchetype::GoblinScavenger,
            CreatureEmote::Panic,
            0.50,
        ));

        let panic_speed = critter_voice_speed(42, CreatureEmote::Panic);
        let heart_speed = critter_voice_speed(42, CreatureEmote::Heart);
        let rage_speed = critter_voice_speed(42, CreatureEmote::Rage);
        let stun_speed = critter_voice_speed(42, CreatureEmote::Stun);
        assert_eq!(
            panic_speed.to_bits(),
            critter_voice_speed(42, CreatureEmote::Panic).to_bits()
        );
        assert!(panic_speed > heart_speed);
        assert!(heart_speed > rage_speed);
        assert!(rage_speed > stun_speed);
        assert_ne!(
            critter_voice_speed(1, CreatureEmote::Heart).to_bits(),
            critter_voice_speed(2, CreatureEmote::Heart).to_bits()
        );

        assert_eq!(
            VoiceArchetype::from_caste(Caste::SlimeGrazer),
            VoiceArchetype::SlimeGrazer
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::SlimeCrown),
            VoiceArchetype::SlimeCrown
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::BeetleMiner),
            VoiceArchetype::BeetleWorker
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::BeetleGuard),
            VoiceArchetype::BeetleWorker
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::BeetleMatriarch),
            VoiceArchetype::BeetleMatriarch
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::GoblinScavenger),
            VoiceArchetype::GoblinScavenger
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::GoblinChef),
            VoiceArchetype::GoblinChef
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::GoblinTinker),
            VoiceArchetype::GoblinTinker
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::GoblinWarchief),
            VoiceArchetype::GoblinWarchief
        );
        assert_eq!(
            VoiceArchetype::from_caste(Caste::CaveGrub),
            VoiceArchetype::CaveGrub
        );
    }
}
