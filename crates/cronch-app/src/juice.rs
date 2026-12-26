use std::f32::consts::TAU;

use bevy::prelude::Resource;
use cronch_core::{EntityId, Species};

pub const HITSTOP_MIN_FRAMES: u8 = 2;
pub const HITSTOP_MAX_FRAMES: u8 = 5;

pub const DEFAULT_MAX_SHAKE_OFFSET_PX: f32 = 10.0;
pub const DEFAULT_MAX_SHAKE_ROTATION_RAD: f32 = 0.035;
pub const DEFAULT_TRAUMA_DECAY_PER_SEC: f32 = 1.85;

pub const TRAUMA_PICK_CHOMP: f32 = 0.20;
pub const TRAUMA_PRESS_STAMP: f32 = 0.28;
pub const TRAUMA_SHELL_CLASH: f32 = 0.36;
pub const TRAUMA_BOSS_HIT: f32 = 0.45;
pub const TRAUMA_RIG_DAMAGE: f32 = 0.62;
pub const TRAUMA_SIEGE_INTERRUPT: f32 = 0.78;

pub const MAX_ENTITY_FLASHES: usize = 32;
pub const MAX_PARTICLES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitstopKind {
    PickChomp,
    PressStamp,
    ShellClash,
    BossHit,
    SiegeInterrupt,
}

impl HitstopKind {
    #[must_use]
    pub const fn frames(self) -> u8 {
        match self {
            Self::PickChomp => 2,
            Self::PressStamp | Self::ShellClash => 3,
            Self::BossHit => 4,
            Self::SiegeInterrupt => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitstopTimer {
    remaining_frames: u8,
}

impl HitstopTimer {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            remaining_frames: 0,
        }
    }

    pub fn trigger(&mut self, kind: HitstopKind) {
        self.trigger_frames(kind.frames());
    }

    pub fn trigger_frames(&mut self, frames: u8) {
        let clamped = frames.clamp(HITSTOP_MIN_FRAMES, HITSTOP_MAX_FRAMES);
        self.remaining_frames = self.remaining_frames.max(clamped);
    }

    #[cfg(test)]
    #[must_use]
    pub const fn is_frozen(self) -> bool {
        self.remaining_frames > 0
    }

    #[cfg(test)]
    #[must_use]
    pub const fn remaining(self) -> u8 {
        self.remaining_frames
    }

    pub fn advance_frame(&mut self) -> bool {
        if self.remaining_frames > 0 {
            self.remaining_frames -= 1;
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.remaining_frames = 0;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShakeSample {
    pub offset_x: f32,
    pub offset_y: f32,
    pub rotation_rad: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraShake {
    trauma: f32,
    phase: f32,
    decay_per_sec: f32,
    max_offset_px: f32,
    max_rotation_rad: f32,
}

impl Default for CameraShake {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraShake {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            trauma: 0.0,
            phase: 0.0,
            decay_per_sec: DEFAULT_TRAUMA_DECAY_PER_SEC,
            max_offset_px: DEFAULT_MAX_SHAKE_OFFSET_PX,
            max_rotation_rad: DEFAULT_MAX_SHAKE_ROTATION_RAD,
        }
    }

    #[cfg(test)]
    #[must_use]
    pub fn with_limits(max_offset_px: f32, max_rotation_rad: f32, decay_per_sec: f32) -> Self {
        Self {
            trauma: 0.0,
            phase: 0.0,
            decay_per_sec: if decay_per_sec.is_finite() {
                decay_per_sec.max(0.05)
            } else {
                DEFAULT_TRAUMA_DECAY_PER_SEC
            },
            max_offset_px: if max_offset_px.is_finite() {
                max_offset_px.max(0.0)
            } else {
                DEFAULT_MAX_SHAKE_OFFSET_PX
            },
            max_rotation_rad: if max_rotation_rad.is_finite() {
                max_rotation_rad.max(0.0)
            } else {
                DEFAULT_MAX_SHAKE_ROTATION_RAD
            },
        }
    }

    pub fn add_trauma(&mut self, amount: f32) {
        if !amount.is_finite() || amount <= 0.0 {
            return;
        }
        self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
    }

    #[cfg(test)]
    #[must_use]
    pub const fn trauma(&self) -> f32 {
        self.trauma
    }

    #[must_use]
    pub const fn shake_strength(&self) -> f32 {
        self.trauma * self.trauma
    }

    pub fn step(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt_clamped = dt.min(0.1);
        self.phase = (self.phase + dt_clamped).rem_euclid(1024.0);
        self.trauma = (self.trauma - self.decay_per_sec * dt_clamped).clamp(0.0, 1.0);
    }

    #[must_use]
    pub fn sample(&self) -> ShakeSample {
        let strength = self.shake_strength();
        if strength <= 1e-6 {
            return ShakeSample::default();
        }
        let t = self.phase;
        let wx = 0.65 * (t * 37.0).sin() + 0.35 * (t * 71.0 + 1.3).sin();
        let wy = 0.65 * (t * 43.0 + 0.7).sin() + 0.35 * (t * 83.0 + 2.1).sin();
        let wr = 0.70 * (t * 29.0 + 2.4).sin() + 0.30 * (t * 59.0 + 0.5).sin();

        let offset_x =
            (strength * self.max_offset_px * wx).clamp(-self.max_offset_px, self.max_offset_px);
        let offset_y =
            (strength * self.max_offset_px * wy).clamp(-self.max_offset_px, self.max_offset_px);
        let rotation_rad = (strength * self.max_rotation_rad * wr)
            .clamp(-self.max_rotation_rad, self.max_rotation_rad);

        ShakeSample {
            offset_x,
            offset_y,
            rotation_rad,
        }
    }

    pub fn clear(&mut self) {
        self.trauma = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlashKind {
    HitWhite,
    CritGold,
    DamageRed,
    OverclockCyan,
}

impl FlashKind {
    #[must_use]
    pub const fn rgba(self) -> [u8; 4] {
        match self {
            Self::HitWhite => [246, 244, 238, 220],
            Self::CritGold => [250, 206, 98, 220],
            Self::DamageRed => [226, 74, 68, 190],
            Self::OverclockCyan => [108, 220, 212, 200],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EntityFlashSlot {
    entity_id: EntityId,
    kind: FlashKind,
    remaining_frames: u8,
    total_frames: u8,
}

impl EntityFlashSlot {
    const EMPTY: Self = Self {
        entity_id: EntityId(0),
        kind: FlashKind::HitWhite,
        remaining_frames: 0,
        total_frames: 1,
    };

    const fn is_active(self) -> bool {
        self.remaining_frames > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImpactFlashState {
    screen_kind: FlashKind,
    screen_remaining: u8,
    screen_total: u8,
    slots: [EntityFlashSlot; MAX_ENTITY_FLASHES],
}

impl Default for ImpactFlashState {
    fn default() -> Self {
        Self::new()
    }
}

impl ImpactFlashState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            screen_kind: FlashKind::HitWhite,
            screen_remaining: 0,
            screen_total: 1,
            slots: [EntityFlashSlot::EMPTY; MAX_ENTITY_FLASHES],
        }
    }

    pub fn trigger_screen(&mut self, kind: FlashKind, frames: u8) {
        let clamped = frames.clamp(1, 12);
        self.screen_kind = kind;
        self.screen_remaining = self.screen_remaining.max(clamped);
        self.screen_total = self.screen_total.max(self.screen_remaining).max(1);
    }

    pub fn trigger_entity(&mut self, entity_id: EntityId, kind: FlashKind, frames: u8) {
        let clamped = frames.clamp(1, 12);
        let mut free_idx: Option<usize> = None;
        let mut weakest_idx: usize = 0;
        let mut weakest_frames: u8 = u8::MAX;

        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_active() && slot.entity_id == entity_id {
                slot.kind = kind;
                slot.remaining_frames = slot.remaining_frames.max(clamped);
                slot.total_frames = slot.total_frames.max(slot.remaining_frames).max(1);
                return;
            }
            if !slot.is_active() && free_idx.is_none() {
                free_idx = Some(idx);
            }
            if slot.remaining_frames < weakest_frames {
                weakest_frames = slot.remaining_frames;
                weakest_idx = idx;
            }
        }

        let target_idx = free_idx.unwrap_or(weakest_idx);
        if let Some(slot) = self.slots.get_mut(target_idx) {
            *slot = EntityFlashSlot {
                entity_id,
                kind,
                remaining_frames: clamped,
                total_frames: clamped,
            };
        }
    }

    #[must_use]
    pub fn screen_flash(&self) -> Option<(FlashKind, f32)> {
        if self.screen_remaining == 0 {
            return None;
        }
        let intensity = (f32::from(self.screen_remaining) / f32::from(self.screen_total.max(1)))
            .clamp(0.0, 1.0);
        Some((self.screen_kind, intensity))
    }

    #[must_use]
    pub fn entity_flash(&self, entity_id: EntityId) -> Option<(FlashKind, f32)> {
        for slot in &self.slots {
            if slot.is_active() && slot.entity_id == entity_id {
                let intensity = (f32::from(slot.remaining_frames)
                    / f32::from(slot.total_frames.max(1)))
                .clamp(0.0, 1.0);
                return Some((slot.kind, intensity));
            }
        }
        None
    }

    pub fn advance_frame(&mut self) {
        self.screen_remaining = self.screen_remaining.saturating_sub(1);
        if self.screen_remaining == 0 {
            self.screen_total = 1;
        }
        for slot in &mut self.slots {
            if slot.remaining_frames > 0 {
                slot.remaining_frames -= 1;
                if slot.remaining_frames == 0 {
                    slot.total_frames = 1;
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.screen_remaining = 0;
        self.screen_total = 1;
        self.slots = [EntityFlashSlot::EMPTY; MAX_ENTITY_FLASHES];
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticleKind {
    Spark,
    Smoke,
    Ember,
    RockChip,
    SlimeDrop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleSpawn {
    pub kind: ParticleKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub lifetime_secs: f32,
    pub size_px: f32,
    pub color_rgba: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub active: bool,
    pub kind: ParticleKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age_secs: f32,
    pub lifetime_secs: f32,
    pub size_px: f32,
    pub color_rgba: [u8; 4],
}

impl Particle {
    const INACTIVE: Self = Self {
        active: false,
        kind: ParticleKind::Spark,
        x: 0.0,
        y: 0.0,
        vx: 0.0,
        vy: 0.0,
        age_secs: 0.0,
        lifetime_secs: 0.0,
        size_px: 1.0,
        color_rgba: [0, 0, 0, 0],
    };

    #[must_use]
    pub fn life_ratio(&self) -> f32 {
        if !self.active || self.lifetime_secs <= 0.0 {
            return 0.0;
        }
        (1.0 - self.age_secs / self.lifetime_secs).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn pixel_pos(&self) -> (f32, f32) {
        (self.x.round(), self.y.round())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParticlePool {
    slots: [Particle; MAX_PARTICLES],
    active_count: usize,
    next_cursor: usize,
    rng_state: u64,
}

impl Default for ParticlePool {
    fn default() -> Self {
        Self::new(0x5A17_C0DE_1234_5678)
    }
}

impl ParticlePool {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        let mixed = seed ^ 0x9E37_79B9_7F4A_7C15;
        Self {
            slots: [Particle::INACTIVE; MAX_PARTICLES],
            active_count: 0,
            next_cursor: 0,
            rng_state: if mixed == 0 {
                0xD1B5_4A32_D192_ED03
            } else {
                mixed
            },
        }
    }

    #[cfg(test)]
    #[must_use]
    pub const fn active_count(&self) -> usize {
        self.active_count
    }

    pub fn spawn(&mut self, spec: ParticleSpawn) {
        if !spec.x.is_finite()
            || !spec.y.is_finite()
            || !spec.vx.is_finite()
            || !spec.vy.is_finite()
            || !spec.lifetime_secs.is_finite()
            || spec.lifetime_secs <= 0.0
        {
            return;
        }

        let size_px = if spec.size_px.is_finite() {
            spec.size_px.clamp(1.0, 8.0)
        } else {
            2.0
        };

        let particle = Particle {
            active: true,
            kind: spec.kind,
            x: spec.x,
            y: spec.y,
            vx: spec.vx,
            vy: spec.vy,
            age_secs: 0.0,
            lifetime_secs: spec.lifetime_secs.min(4.0),
            size_px,
            color_rgba: spec.color_rgba,
        };

        if self.active_count < MAX_PARTICLES {
            for offset in 0..MAX_PARTICLES {
                let idx = (self.next_cursor + offset) % MAX_PARTICLES;
                if let Some(slot) = self.slots.get_mut(idx)
                    && !slot.active
                {
                    *slot = particle;
                    self.active_count += 1;
                    self.next_cursor = (idx + 1) % MAX_PARTICLES;
                    return;
                }
            }
        }

        let idx = self.next_cursor % MAX_PARTICLES;
        if let Some(slot) = self.slots.get_mut(idx) {
            *slot = particle;
            self.next_cursor = (idx + 1) % MAX_PARTICLES;
        }
    }

    pub fn emit_burst(&mut self, kind: ParticleKind, x: f32, y: f32, count: u8) {
        for _ in 0..count {
            let spec = self.build_burst_spec(kind, x, y);
            self.spawn(spec);
        }
    }

    fn build_burst_spec(&mut self, kind: ParticleKind, x: f32, y: f32) -> ParticleSpawn {
        let angle = self.next_unit_f32() * TAU;
        let u = self.next_unit_f32();
        let v = self.next_unit_f32();
        match kind {
            ParticleKind::Spark => {
                let speed = 55.0 + u * 115.0;
                ParticleSpawn {
                    kind,
                    x,
                    y,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed + 25.0,
                    lifetime_secs: 0.14 + v * 0.16,
                    size_px: if u > 0.6 { 2.0 } else { 1.0 },
                    color_rgba: if v > 0.45 {
                        [255, 232, 160, 255]
                    } else {
                        [242, 168, 72, 255]
                    },
                }
            }
            ParticleKind::Smoke => ParticleSpawn {
                kind,
                x: x + (u - 0.5) * 4.0,
                y: y + (v - 0.5) * 4.0,
                vx: (u * 2.0 - 1.0) * 28.0,
                vy: 18.0 + v * 34.0,
                lifetime_secs: 0.36 + u * 0.36,
                size_px: 2.0 + (v * 2.0).round(),
                color_rgba: if v > 0.5 {
                    [128, 134, 142, 195]
                } else {
                    [92, 98, 108, 210]
                },
            },
            ParticleKind::Ember => ParticleSpawn {
                kind,
                x,
                y,
                vx: (u * 2.0 - 1.0) * 44.0,
                vy: 26.0 + v * 52.0,
                lifetime_secs: 0.42 + u * 0.44,
                size_px: if u > 0.7 { 2.0 } else { 1.0 },
                color_rgba: if v > 0.4 {
                    [236, 114, 54, 255]
                } else {
                    [255, 184, 88, 255]
                },
            },
            ParticleKind::RockChip => ParticleSpawn {
                kind,
                x,
                y,
                vx: (u * 2.0 - 1.0) * 86.0,
                vy: 42.0 + v * 78.0,
                lifetime_secs: 0.22 + u * 0.20,
                size_px: if u > 0.5 { 3.0 } else { 2.0 },
                color_rgba: if v > 0.5 {
                    [118, 106, 94, 255]
                } else {
                    [84, 78, 74, 255]
                },
            },
            ParticleKind::SlimeDrop => ParticleSpawn {
                kind,
                x,
                y,
                vx: (u * 2.0 - 1.0) * 64.0,
                vy: 32.0 + v * 62.0,
                lifetime_secs: 0.24 + u * 0.22,
                size_px: 2.0,
                color_rgba: if v > 0.4 {
                    [102, 212, 186, 235]
                } else {
                    [156, 236, 214, 235]
                },
            },
        }
    }

    pub fn step(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt_clamped = dt.min(0.1);
        let mut live = 0usize;

        for slot in &mut self.slots {
            if !slot.active {
                continue;
            }
            slot.age_secs += dt_clamped;
            if slot.age_secs >= slot.lifetime_secs {
                slot.active = false;
                continue;
            }
            let (gravity, drag) = match slot.kind {
                ParticleKind::Spark => (-260.0_f32, 0.94_f32),
                ParticleKind::Smoke => (28.0_f32, 0.90_f32),
                ParticleKind::Ember => (18.0_f32, 0.95_f32),
                ParticleKind::RockChip => (-340.0_f32, 0.98_f32),
                ParticleKind::SlimeDrop => (-220.0_f32, 0.96_f32),
            };
            let drag_step = drag.powf(dt_clamped * 60.0);
            slot.vx *= drag_step;
            slot.vy = slot.vy * drag_step + gravity * dt_clamped;
            slot.x += slot.vx * dt_clamped;
            slot.y += slot.vy * dt_clamped;
            live += 1;
        }

        self.active_count = live;
    }

    pub fn active_particles(&self) -> impl Iterator<Item = &Particle> {
        self.slots.iter().filter(|p| p.active)
    }

    pub fn clear(&mut self) {
        self.slots = [Particle::INACTIVE; MAX_PARTICLES];
        self.active_count = 0;
        self.next_cursor = 0;
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_unit_f32(&mut self) -> f32 {
        let bits = u16::try_from(self.next_u64() >> 48).unwrap_or(0);
        f32::from(bits) / 65_536.0
    }
}

#[derive(Resource, Clone, Debug)]
pub struct JuiceState {
    pub hitstop: HitstopTimer,
    pub shake: CameraShake,
    pub flashes: ImpactFlashState,
    pub particles: ParticlePool,
}

impl Default for JuiceState {
    fn default() -> Self {
        Self::new(0xC00C_4E1D_9001_0001)
    }
}

impl JuiceState {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            hitstop: HitstopTimer::new(),
            shake: CameraShake::new(),
            flashes: ImpactFlashState::new(),
            particles: ParticlePool::new(seed),
        }
    }

    pub fn on_pick_chomp(&mut self, x: f32, y: f32, shattered: bool) {
        self.hitstop.trigger(HitstopKind::PickChomp);
        self.shake
            .add_trauma(if shattered { TRAUMA_PICK_CHOMP } else { 0.12 });
        self.particles
            .emit_burst(ParticleKind::RockChip, x, y, if shattered { 8 } else { 4 });
        self.particles.emit_burst(ParticleKind::Spark, x, y, 4);
    }

    pub fn on_press_stamp(&mut self, x: f32, y: f32, machine_id: EntityId, twin_bonus: bool) {
        self.hitstop.trigger(HitstopKind::PressStamp);
        self.shake.add_trauma(if twin_bonus {
            TRAUMA_PRESS_STAMP + 0.12
        } else {
            TRAUMA_PRESS_STAMP
        });
        self.flashes.trigger_entity(
            machine_id,
            if twin_bonus {
                FlashKind::CritGold
            } else {
                FlashKind::HitWhite
            },
            4,
        );
        self.particles
            .emit_burst(ParticleKind::Spark, x, y, if twin_bonus { 12 } else { 7 });
        self.particles.emit_burst(ParticleKind::Smoke, x, y, 5);
    }

    pub fn on_shell_clash(&mut self, x: f32, y: f32, cp_cancelled: u8) {
        self.hitstop.trigger(HitstopKind::ShellClash);
        let boost = f32::from(cp_cancelled.min(5)) * 0.05;
        self.shake.add_trauma(TRAUMA_SHELL_CLASH + boost);
        self.flashes.trigger_screen(FlashKind::CritGold, 2);
        self.particles.emit_burst(ParticleKind::Spark, x, y, 10);
        self.particles.emit_burst(ParticleKind::Ember, x, y, 6);
        self.particles.emit_burst(ParticleKind::Smoke, x, y, 4);
    }

    pub fn on_boss_hit(&mut self, x: f32, y: f32, heavy: bool) {
        self.hitstop.trigger(if heavy {
            HitstopKind::SiegeInterrupt
        } else {
            HitstopKind::BossHit
        });
        self.shake.add_trauma(if heavy {
            TRAUMA_BOSS_HIT + 0.18
        } else {
            TRAUMA_BOSS_HIT
        });
        self.flashes.trigger_screen(
            if heavy {
                FlashKind::CritGold
            } else {
                FlashKind::HitWhite
            },
            3,
        );
        self.particles
            .emit_burst(ParticleKind::Spark, x, y, if heavy { 14 } else { 9 });
        self.particles
            .emit_burst(ParticleKind::Ember, x, y, if heavy { 10 } else { 6 });
        self.particles.emit_burst(ParticleKind::Smoke, x, y, 5);
    }

    pub fn on_rig_damaged(&mut self, x: f32, y: f32, amount: u16) {
        self.hitstop.trigger(HitstopKind::BossHit);
        let scale = (f32::from(amount.min(60)) / 60.0) * 0.25;
        self.shake.add_trauma(TRAUMA_RIG_DAMAGE + scale);
        self.flashes.trigger_screen(FlashKind::DamageRed, 4);
        self.particles.emit_burst(ParticleKind::Ember, x, y, 10);
        self.particles.emit_burst(ParticleKind::Smoke, x, y, 8);
    }

    pub fn on_siege_beam_interrupted(&mut self, x: f32, y: f32) {
        self.hitstop.trigger(HitstopKind::SiegeInterrupt);
        self.shake.add_trauma(TRAUMA_SIEGE_INTERRUPT);
        self.flashes.trigger_screen(FlashKind::OverclockCyan, 5);
        self.particles.emit_burst(ParticleKind::Spark, x, y, 18);
        self.particles.emit_burst(ParticleKind::Ember, x, y, 12);
        self.particles.emit_burst(ParticleKind::Smoke, x, y, 8);
    }

    pub fn on_critter_stunned(&mut self, x: f32, y: f32, critter_id: EntityId, species: Species) {
        self.hitstop.trigger(HitstopKind::PickChomp);
        self.shake.add_trauma(0.18);
        self.flashes
            .trigger_entity(critter_id, FlashKind::HitWhite, 4);
        let burst_kind = if species == Species::GlowSlime {
            ParticleKind::SlimeDrop
        } else {
            ParticleKind::Spark
        };
        self.particles.emit_burst(burst_kind, x, y, 7);
    }

    pub fn step_fixed_tick(&mut self, dt: f32) -> bool {
        let frozen = self.hitstop.advance_frame();
        self.shake.step(dt);
        self.flashes.advance_frame();
        if !frozen {
            self.particles.step(dt);
        }
        frozen
    }

    pub fn clear(&mut self) {
        self.hitstop.clear();
        self.shake.clear();
        self.flashes.clear();
        self.particles.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hitstop_clamps_range_and_decays_exact_frames() {
        let mut timer = HitstopTimer::new();
        assert!(!timer.is_frozen());
        assert!(!timer.advance_frame());

        timer.trigger_frames(0);
        assert_eq!(timer.remaining(), HITSTOP_MIN_FRAMES);
        timer.trigger_frames(99);
        assert_eq!(timer.remaining(), HITSTOP_MAX_FRAMES);

        for expected_after in (0..HITSTOP_MAX_FRAMES).rev() {
            assert!(timer.advance_frame());
            assert_eq!(timer.remaining(), expected_after);
        }
        assert!(!timer.is_frozen());
        assert!(!timer.advance_frame());

        timer.trigger(HitstopKind::BossHit);
        assert_eq!(timer.remaining(), 4);
        timer.trigger(HitstopKind::PickChomp);
        assert_eq!(timer.remaining(), 4);
    }

    #[test]
    fn camera_shake_clamps_trauma_and_bounds_outputs() {
        let mut shake = CameraShake::with_limits(8.0, 0.03, 2.0);
        shake.add_trauma(f32::NAN);
        shake.add_trauma(-5.0);
        assert!((shake.trauma() - 0.0).abs() < 1e-6);

        shake.add_trauma(2.5);
        assert!((shake.trauma() - 1.0).abs() < 1e-6);
        assert!((shake.shake_strength() - 1.0).abs() < 1e-6);

        for _ in 0..45 {
            shake.step(1.0 / 60.0);
            let sample = shake.sample();
            assert!(sample.offset_x.abs() <= 8.0 + 1e-5);
            assert!(sample.offset_y.abs() <= 8.0 + 1e-5);
            assert!(sample.rotation_rad.abs() <= 0.03 + 1e-5);
        }

        assert!(shake.trauma() < 0.01);
        assert_eq!(shake.sample(), ShakeSample::default());
    }

    #[test]
    fn impact_flash_decays_and_bounds_entity_pool() {
        let mut flashes = ImpactFlashState::new();
        flashes.trigger_screen(FlashKind::DamageRed, 3);
        assert_eq!(flashes.screen_flash(), Some((FlashKind::DamageRed, 1.0)));

        for id in 0..u32::try_from(MAX_ENTITY_FLASHES + 10).unwrap() {
            flashes.trigger_entity(EntityId(id), FlashKind::HitWhite, 2);
        }

        let latest_id = EntityId(u32::try_from(MAX_ENTITY_FLASHES + 9).unwrap());
        assert_eq!(
            flashes.entity_flash(latest_id),
            Some((FlashKind::HitWhite, 1.0))
        );

        flashes.advance_frame();
        let (_, screen_mid) = flashes.screen_flash().unwrap();
        assert!(screen_mid > 0.0 && screen_mid < 1.0);
        flashes.advance_frame();
        assert!(flashes.entity_flash(latest_id).is_none());
        flashes.advance_frame();
        assert!(flashes.screen_flash().is_none());
    }

    #[test]
    fn particle_pool_stays_bounded_and_expires_particles() {
        let mut pool = ParticlePool::new(42);
        assert_eq!(pool.active_count(), 0);

        for i in 0..20u16 {
            let x = f32::from(i);
            pool.emit_burst(ParticleKind::Spark, x, 0.0, 20);
            pool.emit_burst(ParticleKind::Smoke, x, 0.0, 10);
            pool.emit_burst(ParticleKind::Ember, x, 0.0, 10);
            assert!(pool.active_count() <= MAX_PARTICLES);
            assert_eq!(pool.active_particles().count(), pool.active_count());
        }
        assert_eq!(pool.active_count(), MAX_PARTICLES);

        for _ in 0..120 {
            pool.step(1.0 / 60.0);
        }
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.active_particles().count(), 0);
    }
}
