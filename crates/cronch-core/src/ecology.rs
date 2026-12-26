use core::mem::discriminant;

use crate::grid::{Tile, TileGrid};
use crate::machines::{Machine, MachineKind, tamper_machine};
use crate::types::{
    Dir, EntityId, GRAVITY_SUB, ItemKind, RawKind, RoomId, SimEvent, SubCoord, SubPos, SubVel,
    TILE_SUB, TickRng,
};

pub const JUMP_OVER_TICKS: u16 = 24;
pub const JUMP_OVER_VX: i32 = 32;
pub const JUMP_OVER_VY0: i32 = 46;
pub const STUN_DURATION_TICKS: u16 = 180;
pub const PACIFIED_DURATION_TICKS: u16 = 90;
pub const MORALE_SHATTER_TICKS: u16 = 300;
pub const AURA_RADIUS_SUB: i32 = 6 * TILE_SUB;
pub const BURROW_RESPAWN_TICKS: u16 = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    GlowSlime,
    ArmoredBeetle,
    RivalGoblin,
    CaveGrub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Caste {
    SlimeGrazer,
    SlimeCrown,
    BeetleMiner,
    BeetleGuard,
    BeetleMatriarch,
    GoblinScavenger,
    GoblinChef,
    GoblinTinker,
    GoblinWarchief,
    CaveGrub,
}

impl Caste {
    #[must_use]
    pub const fn species(self) -> Species {
        match self {
            Self::SlimeGrazer | Self::SlimeCrown => Species::GlowSlime,
            Self::BeetleMiner | Self::BeetleGuard | Self::BeetleMatriarch => Species::ArmoredBeetle,
            Self::GoblinScavenger
            | Self::GoblinChef
            | Self::GoblinTinker
            | Self::GoblinWarchief => Species::RivalGoblin,
            Self::CaveGrub => Species::CaveGrub,
        }
    }

    #[must_use]
    pub const fn is_leader(self) -> bool {
        matches!(
            self,
            Self::SlimeCrown | Self::BeetleMatriarch | Self::GoblinWarchief
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CreatureEmote {
    Heart,
    Rage,
    Alert,
    Forage,
    Cook,
    Panic,
    Stun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FactionRelation {
    Hostile,
    Neutral,
    Prey,
}

#[must_use]
pub const fn faction_relation(actor: Species, target: Species) -> FactionRelation {
    match (actor, target) {
        (Species::GlowSlime, Species::ArmoredBeetle)
        | (Species::CaveGrub, Species::ArmoredBeetle | Species::RivalGoblin) => {
            FactionRelation::Prey
        }
        (Species::ArmoredBeetle, Species::GlowSlime | Species::RivalGoblin | Species::CaveGrub)
        | (Species::RivalGoblin, Species::ArmoredBeetle | Species::CaveGrub) => {
            FactionRelation::Hostile
        }
        (Species::GlowSlime, Species::GlowSlime | Species::RivalGoblin | Species::CaveGrub)
        | (Species::ArmoredBeetle, Species::ArmoredBeetle)
        | (Species::RivalGoblin, Species::GlowSlime | Species::RivalGoblin)
        | (Species::CaveGrub, Species::GlowSlime | Species::CaveGrub) => FactionRelation::Neutral,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CritterBehavior {
    Roam { patrol_ticks: u16 },
    Flee { away_dir: Dir, ticks: u16 },
    SeekBait { target_x: i32 },
    Pacified { ticks_remaining: u16 },
    Graze { progress: u16, cooldown: u16 },
    MineSeam { progress: u16 },
    TelegraphCharge { dir: Dir, ticks_remaining: u16 },
    Charge { dir: Dir, ticks_remaining: u16 },
    Scavenge { target_x: i32 },
    HaulToNest { carried: RawKind },
    FlankAmbush { dir: Dir, lunge_ticks: u16 },
    JumpOver { dir: Dir, elapsed_ticks: u16 },
    BrewBroth { progress: u16 },
    TamperMachine { target_id: EntityId, cooldown: u16 },
    StunnedRagdoll { ticks_remaining: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Critter {
    pub id: EntityId,
    pub caste: Caste,
    pub pos: SubPos,
    pub vel: SubVel,
    pub facing: Dir,
    pub on_ground: bool,
    pub nest_pos: SubPos,
    pub behavior: CritterBehavior,
    pub morale_shatter_ticks: u16,
    pub speech_ticks_left: u8,
    pub speech_emote: CreatureEmote,
    pub chatter_cooldown_ticks: u16,
}

impl Critter {
    #[must_use]
    pub const fn new(id: EntityId, caste: Caste, pos: SubPos, nest_pos: SubPos) -> Self {
        Self {
            id,
            caste,
            pos,
            vel: SubVel { vx: 0, vy: 0 },
            facing: Dir::Right,
            on_ground: true,
            nest_pos,
            behavior: CritterBehavior::Roam { patrol_ticks: 60 },
            morale_shatter_ticks: 0,
            speech_ticks_left: 0,
            speech_emote: CreatureEmote::Forage,
            chatter_cooldown_ticks: 0,
        }
    }

    #[must_use]
    pub const fn is_stunned(&self) -> bool {
        matches!(self.behavior, CritterBehavior::StunnedRagdoll { .. })
    }

    #[must_use]
    pub const fn is_capturable(&self) -> bool {
        matches!(
            self.behavior,
            CritterBehavior::StunnedRagdoll { .. } | CritterBehavior::Pacified { .. }
        )
    }

    #[must_use]
    pub const fn behavior_emote(&self) -> CreatureEmote {
        match self.behavior {
            CritterBehavior::Pacified { .. } => CreatureEmote::Heart,
            CritterBehavior::TelegraphCharge { .. }
            | CritterBehavior::Charge { .. }
            | CritterBehavior::FlankAmbush { .. } => CreatureEmote::Rage,
            CritterBehavior::TamperMachine { .. } | CritterBehavior::JumpOver { .. } => {
                CreatureEmote::Alert
            }
            CritterBehavior::Roam { .. }
            | CritterBehavior::SeekBait { .. }
            | CritterBehavior::Graze { .. }
            | CritterBehavior::MineSeam { .. }
            | CritterBehavior::Scavenge { .. }
            | CritterBehavior::HaulToNest { .. } => CreatureEmote::Forage,
            CritterBehavior::BrewBroth { .. } => CreatureEmote::Cook,
            CritterBehavior::Flee { .. } => CreatureEmote::Panic,
            CritterBehavior::StunnedRagdoll { .. } => CreatureEmote::Stun,
        }
    }

    #[must_use]
    pub const fn emote(&self) -> CreatureEmote {
        if self.speech_ticks_left > 0 {
            self.speech_emote
        } else {
            self.behavior_emote()
        }
    }

    pub fn speak(
        &mut self,
        emote: CreatureEmote,
        force: bool,
        room: RoomId,
        rng: &mut TickRng,
        events: &mut Vec<SimEvent>,
    ) {
        if !force && self.chatter_cooldown_ticks > 0 {
            return;
        }
        let speech = 18u8.saturating_add(u8::try_from(rng.next_range_u32(13)).unwrap_or(0));
        let cooldown = 90u16.saturating_add(u16::try_from(rng.next_range_u32(61)).unwrap_or(0));
        self.speech_ticks_left = speech;
        self.speech_emote = emote;
        self.chatter_cooldown_ticks = cooldown;
        events.push(SimEvent::CreatureChatter {
            id: self.id,
            species: self.caste.species(),
            caste: self.caste,
            emote,
            room,
            pos: self.pos,
        });
    }

    pub fn transition_behavior(
        &mut self,
        next: CritterBehavior,
        room: RoomId,
        rng: &mut TickRng,
        events: &mut Vec<SimEvent>,
    ) {
        let changed = discriminant(&self.behavior) != discriminant(&next);
        let urgent = matches!(
            next,
            CritterBehavior::StunnedRagdoll { .. }
                | CritterBehavior::Flee { .. }
                | CritterBehavior::Pacified { .. }
                | CritterBehavior::TelegraphCharge { .. }
        );
        self.behavior = next;
        if changed {
            let emote = self.behavior_emote();
            self.speak(emote, urgent, room, rng, events);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CritterBurrow {
    pub x: u16,
    pub y: u16,
    pub spawn_caste: Caste,
    pub respawn_timer: u16,
    pub max_population: u8,
}

#[must_use]
pub const fn jump_over_step(dir: Dir, elapsed_ticks: u16) -> (i32, i32) {
    if elapsed_ticks >= JUMP_OVER_TICKS {
        return (0, 0);
    }
    let vx = dir.sign().saturating_mul(JUMP_OVER_VX);
    let vy = JUMP_OVER_VY0.saturating_sub(GRAVITY_SUB.saturating_mul(elapsed_ticks as i32));
    (vx, vy)
}

pub fn trigger_morale_shatter(
    critters: &mut [Critter],
    origin: SubPos,
    room: RoomId,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) {
    events.push(SimEvent::LeaderDisrupted {
        room,
        caste: Caste::GoblinWarchief,
    });
    for c in critters.iter_mut() {
        if c.caste.species() == Species::RivalGoblin
            && !c.is_stunned()
            && c.pos.manhattan_dist(origin) <= 10 * TILE_SUB
        {
            c.morale_shatter_ticks = MORALE_SHATTER_TICKS;
            let away = if c.pos.x.0 >= origin.x.0 {
                Dir::Right
            } else {
                Dir::Left
            };
            c.facing = away;
            c.transition_behavior(
                CritterBehavior::Flee {
                    away_dir: away,
                    ticks: MORALE_SHATTER_TICKS,
                },
                room,
                rng,
                events,
            );
        }
    }
}

pub fn stun_critter(
    critters: &mut [Critter],
    idx: usize,
    room: RoomId,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) {
    let Some((id, caste, pos)) = critters.get(idx).map(|c| (c.id, c.caste, c.pos)) else {
        return;
    };
    if let Some(c) = critters.get_mut(idx) {
        c.vel = SubVel { vx: 0, vy: 18 };
        c.on_ground = false;
        c.transition_behavior(
            CritterBehavior::StunnedRagdoll {
                ticks_remaining: STUN_DURATION_TICKS,
            },
            room,
            rng,
            events,
        );
    }
    events.push(SimEvent::CritterStunned { room, id, caste });
    match caste {
        Caste::GoblinWarchief => trigger_morale_shatter(critters, pos, room, rng, events),
        Caste::SlimeCrown | Caste::BeetleMatriarch => {
            events.push(SimEvent::LeaderDisrupted { room, caste });
        }
        Caste::SlimeGrazer
        | Caste::BeetleMiner
        | Caste::BeetleGuard
        | Caste::GoblinScavenger
        | Caste::GoblinChef
        | Caste::GoblinTinker
        | Caste::CaveGrub => {}
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EcologyItemSnapshot {
    pub index: usize,
    pub kind: ItemKind,
    pub pos: SubPos,
}

#[derive(Clone, Debug, Default)]
pub struct EcologyTickSummary {
    pub spawned_items: Vec<(ItemKind, SubPos, SubVel)>,
    pub consumed_item_indices: Vec<usize>,
    pub stunned_targets: Vec<usize>,
    pub tampered_machines: Vec<usize>,
    pub rig_chip_damage: u16,
}

#[derive(Clone, Copy)]
struct CritterSnapshot {
    id: EntityId,
    caste: Caste,
    pos: SubPos,
    stunned: bool,
    speaking: bool,
}

pub struct EcologyContext<'a> {
    pub room: RoomId,
    pub tick: u64,
    pub grid: &'a TileGrid,
    pub machines: &'a mut [Machine],
    pub items: &'a [EcologyItemSnapshot],
    pub player_pos: Option<SubPos>,
}

pub fn tick_ecology(
    ctx: &mut EcologyContext<'_>,
    critters: &mut Vec<Critter>,
    burrows: &mut [CritterBurrow],
    rng: &mut TickRng,
    next_entity_id: &mut u32,
    events: &mut Vec<SimEvent>,
) -> EcologyTickSummary {
    let mut summary = EcologyTickSummary::default();
    let snapshots: Vec<CritterSnapshot> = critters
        .iter()
        .map(|c| CritterSnapshot {
            id: c.id,
            caste: c.caste,
            pos: c.pos,
            stunned: c.is_stunned(),
            speaking: c.speech_ticks_left > 0,
        })
        .collect();

    for idx in 0..critters.len() {
        let Some(mut c) = critters.get(idx).copied() else {
            continue;
        };
        c.speech_ticks_left = c.speech_ticks_left.saturating_sub(1);
        c.chatter_cooldown_ticks = c.chatter_cooldown_ticks.saturating_sub(1);
        c.morale_shatter_ticks = c.morale_shatter_ticks.saturating_sub(1);

        let slime_aura = has_leader_aura(&snapshots, Caste::SlimeCrown, c.pos);
        let beetle_aura = has_leader_aura(&snapshots, Caste::BeetleMatriarch, c.pos);
        let meta = StepMeta {
            snapshots: &snapshots,
            slime_aura,
            beetle_aura,
        };
        let mut step_mut = EcologyStepMut {
            rng,
            events,
            summary: &mut summary,
        };

        step_critter_behavior(ctx, &mut c, &meta, &mut step_mut);
        maybe_social_banter(ctx, &mut c, &snapshots, step_mut.rng, step_mut.events);

        integrate_critter_physics(ctx, &mut c, step_mut.rng, step_mut.events, step_mut.summary);

        if let Some(slot) = critters.get_mut(idx) {
            *slot = c;
        }
    }

    let targets = core::mem::take(&mut summary.stunned_targets);
    for target_idx in targets {
        if critters.get(target_idx).is_some_and(|c| !c.is_stunned()) {
            stun_critter(critters, target_idx, ctx.room, rng, events);
        }
    }

    let tampered = core::mem::take(&mut summary.tampered_machines);
    for m_idx in tampered {
        if let Some(m) = ctx.machines.get_mut(m_idx) {
            tamper_machine(m);
        }
    }

    tick_burrows(burrows, critters, next_entity_id);
    summary
}

fn has_leader_aura(snapshots: &[CritterSnapshot], leader_caste: Caste, pos: SubPos) -> bool {
    snapshots.iter().any(|s| {
        s.caste == leader_caste && !s.stunned && pos.manhattan_dist(s.pos) <= AURA_RADIUS_SUB
    })
}

fn maybe_social_banter(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) {
    if c.is_stunned()
        || c.chatter_cooldown_ticks > 0
        || c.speech_ticks_left > 0
        || matches!(c.behavior, CritterBehavior::Flee { .. })
    {
        return;
    }
    let species = c.caste.species();
    let buddy_speaking = snapshots.iter().any(|s| {
        s.id != c.id
            && !s.stunned
            && s.speaking
            && s.caste.species() == species
            && c.pos.manhattan_dist(s.pos) <= 3 * TILE_SUB
    });
    if buddy_speaking && rng.next_range_u32(24) == 0 {
        let emote = c.behavior_emote();
        c.speak(emote, false, ctx.room, rng, events);
    }
}

struct StepMeta<'a> {
    snapshots: &'a [CritterSnapshot],
    slime_aura: bool,
    beetle_aura: bool,
}

struct EcologyStepMut<'a> {
    rng: &'a mut TickRng,
    events: &'a mut Vec<SimEvent>,
    summary: &'a mut EcologyTickSummary,
}

fn step_critter_behavior(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    meta: &StepMeta<'_>,
    step: &mut EcologyStepMut<'_>,
) {
    if step_override_behavior(ctx, c, step) {
        return;
    }

    match c.caste {
        Caste::SlimeGrazer | Caste::SlimeCrown => {
            step_slime(
                ctx,
                c,
                meta.snapshots,
                meta.slime_aura,
                step.rng,
                step.events,
                step.summary,
            );
        }
        Caste::BeetleMiner | Caste::BeetleMatriarch => {
            step_beetle_miner(
                ctx,
                c,
                meta.beetle_aura,
                step.rng,
                step.events,
                step.summary,
            );
        }
        Caste::BeetleGuard => {
            step_beetle_guard(
                ctx,
                c,
                meta.snapshots,
                meta.beetle_aura,
                step.rng,
                step.events,
                step.summary,
            );
        }
        Caste::GoblinScavenger | Caste::GoblinWarchief => {
            step_goblin_scavenger(ctx, c, meta.snapshots, step.rng, step.events, step.summary);
        }
        Caste::GoblinChef => {
            step_goblin_chef(ctx, c, step.rng, step.events, step.summary);
        }
        Caste::GoblinTinker => {
            step_goblin_tinker(ctx, c, step.rng, step.events, step.summary);
        }
        Caste::CaveGrub => {
            step_cave_grub(ctx, c, meta.snapshots, step.rng, step.events);
        }
    }
}

fn step_override_behavior(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    step: &mut EcologyStepMut<'_>,
) -> bool {
    match c.behavior {
        CritterBehavior::StunnedRagdoll { ticks_remaining } => {
            if ticks_remaining <= 1 {
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 60 },
                    ctx.room,
                    step.rng,
                    step.events,
                );
            } else {
                c.behavior = CritterBehavior::StunnedRagdoll {
                    ticks_remaining: ticks_remaining - 1,
                };
            }
            true
        }
        CritterBehavior::Pacified { ticks_remaining } => {
            c.vel.vx = 0;
            if ticks_remaining <= 1 {
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 60 },
                    ctx.room,
                    step.rng,
                    step.events,
                );
            } else {
                c.behavior = CritterBehavior::Pacified {
                    ticks_remaining: ticks_remaining - 1,
                };
            }
            true
        }
        CritterBehavior::JumpOver { dir, elapsed_ticks } => {
            if elapsed_ticks >= JUMP_OVER_TICKS {
                c.vel = SubVel { vx: 0, vy: 0 };
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 45 },
                    ctx.room,
                    step.rng,
                    step.events,
                );
            } else {
                let (vx, vy) = jump_over_step(dir, elapsed_ticks);
                c.vel = SubVel { vx, vy };
                c.facing = dir;
                c.behavior = CritterBehavior::JumpOver {
                    dir,
                    elapsed_ticks: elapsed_ticks + 1,
                };
            }
            true
        }
        CritterBehavior::Roam { .. }
        | CritterBehavior::Flee { .. }
        | CritterBehavior::SeekBait { .. }
        | CritterBehavior::Graze { .. }
        | CritterBehavior::MineSeam { .. }
        | CritterBehavior::TelegraphCharge { .. }
        | CritterBehavior::Charge { .. }
        | CritterBehavior::Scavenge { .. }
        | CritterBehavior::HaulToNest { .. }
        | CritterBehavior::FlankAmbush { .. }
        | CritterBehavior::BrewBroth { .. }
        | CritterBehavior::TamperMachine { .. } => false,
    }
}

fn step_slime(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    slime_aura: bool,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if let Some(threat_x) =
        find_nearest_species_x(snapshots, c.id, c.pos, Species::ArmoredBeetle, 6 * TILE_SUB)
    {
        let away = if c.pos.x.0 >= threat_x {
            Dir::Right
        } else {
            Dir::Left
        };
        c.facing = away;
        c.vel.vx = away.sign() * 14;
        c.transition_behavior(
            CritterBehavior::Flee {
                away_dir: away,
                ticks: 30,
            },
            ctx.room,
            rng,
            events,
        );
        return;
    }

    if let Some((item_idx, item_pos)) = find_nearest_bait(ctx.items, c.pos, 6 * TILE_SUB) {
        let dx = item_pos.x.0.saturating_sub(c.pos.x.0);
        if dx.saturating_abs() <= TILE_SUB / 2
            && item_pos.y.0.saturating_sub(c.pos.y.0).saturating_abs() <= TILE_SUB
        {
            let on_trap = has_trap_at_pos(ctx.machines, c.pos);
            if !on_trap && !summary.consumed_item_indices.contains(&item_idx) {
                summary.consumed_item_indices.push(item_idx);
                c.vel.vx = 0;
                c.transition_behavior(
                    CritterBehavior::Pacified {
                        ticks_remaining: PACIFIED_DURATION_TICKS,
                    },
                    ctx.room,
                    rng,
                    events,
                );
                return;
            }
        }
        let dir = if dx >= 0 { Dir::Right } else { Dir::Left };
        c.facing = dir;
        c.vel.vx = dir.sign() * 12;
        c.transition_behavior(
            CritterBehavior::SeekBait {
                target_x: item_pos.x.0,
            },
            ctx.room,
            rng,
            events,
        );
        return;
    }

    if step_slime_graze(ctx, c, slime_aura, rng, events, summary) {
        return;
    }

    step_roam(ctx, c, 8, rng, events);
}

fn step_slime_graze(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    slime_aura: bool,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) -> bool {
    if let CritterBehavior::Graze { progress, cooldown } = c.behavior {
        c.vel.vx = 0;
        if cooldown > 0 {
            c.behavior = CritterBehavior::Graze {
                progress: 0,
                cooldown: cooldown - 1,
            };
            return true;
        }
        if is_adjacent_to_tile(ctx.grid, c.pos, Tile::FloraPatch) {
            let gain = if slime_aura { 2 } else { 1 };
            let next_progress = progress.saturating_add(gain);
            if next_progress >= 240 {
                summary.spawned_items.push((
                    ItemKind::Raw(RawKind::Flora),
                    c.pos,
                    SubVel { vx: 0, vy: 8 },
                ));
                if slime_aura || c.caste == Caste::SlimeCrown {
                    c.speak(CreatureEmote::Heart, false, ctx.room, rng, events);
                }
                c.behavior = CritterBehavior::Graze {
                    progress: 0,
                    cooldown: 120,
                };
            } else {
                c.behavior = CritterBehavior::Graze {
                    progress: next_progress,
                    cooldown: 0,
                };
            }
            return true;
        }
    }

    if is_adjacent_to_tile(ctx.grid, c.pos, Tile::FloraPatch) {
        c.vel.vx = 0;
        c.transition_behavior(
            CritterBehavior::Graze {
                progress: 0,
                cooldown: 0,
            },
            ctx.room,
            rng,
            events,
        );
        return true;
    }
    false
}

fn step_beetle_miner(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    beetle_aura: bool,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if is_adjacent_to_tile(ctx.grid, c.pos, Tile::OreSeam) {
        c.vel.vx = 0;
        let gain = if beetle_aura && ctx.tick.is_multiple_of(2) {
            2
        } else {
            1
        };
        let progress = if let CritterBehavior::MineSeam { progress } = c.behavior {
            progress.saturating_add(gain)
        } else {
            c.transition_behavior(
                CritterBehavior::MineSeam { progress: gain },
                ctx.room,
                rng,
                events,
            );
            return;
        };
        if progress >= 240 {
            let kick_vx = c.facing.flip().sign().saturating_mul(16);
            summary.spawned_items.push((
                ItemKind::Raw(RawKind::Ore),
                c.pos,
                SubVel {
                    vx: kick_vx,
                    vy: 16,
                },
            ));
            c.speak(CreatureEmote::Forage, false, ctx.room, rng, events);
            c.behavior = CritterBehavior::MineSeam { progress: 0 };
        } else {
            c.behavior = CritterBehavior::MineSeam { progress };
        }
        return;
    }

    step_roam(ctx, c, 10, rng, events);
}

fn step_beetle_guard(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    beetle_aura: bool,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if step_guard_active_charge(ctx, c, snapshots, rng, events, summary) {
        return;
    }

    let detect_range = if beetle_aura {
        9 * TILE_SUB
    } else {
        7 * TILE_SUB
    };
    if let Some(dir) = find_guard_target(ctx, snapshots, c.id, c.pos, detect_range) {
        c.facing = dir;
        c.vel.vx = 0;
        c.transition_behavior(
            CritterBehavior::TelegraphCharge {
                dir,
                ticks_remaining: 30,
            },
            ctx.room,
            rng,
            events,
        );
        return;
    }

    step_roam(ctx, c, 12, rng, events);
}

fn step_guard_active_charge(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) -> bool {
    match c.behavior {
        CritterBehavior::TelegraphCharge {
            dir,
            ticks_remaining,
        } => {
            c.vel.vx = 0;
            c.facing = dir;
            if ticks_remaining <= 1 {
                c.transition_behavior(
                    CritterBehavior::Charge {
                        dir,
                        ticks_remaining: 45,
                    },
                    ctx.room,
                    rng,
                    events,
                );
            } else {
                c.behavior = CritterBehavior::TelegraphCharge {
                    dir,
                    ticks_remaining: ticks_remaining - 1,
                };
            }
            true
        }
        CritterBehavior::Charge {
            dir,
            ticks_remaining,
        } => {
            c.facing = dir;
            c.vel.vx = dir.sign() * 32;
            for (t_idx, s) in snapshots.iter().enumerate() {
                if s.id == c.id || s.stunned {
                    continue;
                }
                if faction_relation(Species::ArmoredBeetle, s.caste.species())
                    == FactionRelation::Hostile
                    && c.pos.manhattan_dist(s.pos) <= TILE_SUB
                {
                    summary.stunned_targets.push(t_idx);
                    c.vel.vx = 0;
                    c.transition_behavior(
                        CritterBehavior::Roam { patrol_ticks: 45 },
                        ctx.room,
                        rng,
                        events,
                    );
                    return true;
                }
            }
            if ctx.room == RoomId::CavernWorld
                && c.pos.y.to_tile_floor() >= 19
                && let Some(tc) = ctx.grid.coord_at_sub(c.pos)
                && let Some(m_idx) = ctx.machines.iter().position(|m| m.occupies(tc.x(), tc.y()))
            {
                summary.tampered_machines.push(m_idx);
                c.vel.vx = 0;
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 60 },
                    ctx.room,
                    rng,
                    events,
                );
                return true;
            }
            if ticks_remaining <= 1 {
                c.vel.vx = 0;
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 45 },
                    ctx.room,
                    rng,
                    events,
                );
            } else {
                c.behavior = CritterBehavior::Charge {
                    dir,
                    ticks_remaining: ticks_remaining - 1,
                };
            }
            true
        }
        CritterBehavior::Roam { .. }
        | CritterBehavior::Flee { .. }
        | CritterBehavior::SeekBait { .. }
        | CritterBehavior::Pacified { .. }
        | CritterBehavior::Graze { .. }
        | CritterBehavior::MineSeam { .. }
        | CritterBehavior::Scavenge { .. }
        | CritterBehavior::HaulToNest { .. }
        | CritterBehavior::FlankAmbush { .. }
        | CritterBehavior::JumpOver { .. }
        | CritterBehavior::BrewBroth { .. }
        | CritterBehavior::TamperMachine { .. }
        | CritterBehavior::StunnedRagdoll { .. } => false,
    }
}

fn find_guard_target(
    ctx: &EcologyContext<'_>,
    snapshots: &[CritterSnapshot],
    self_id: EntityId,
    pos: SubPos,
    detect_range: i32,
) -> Option<Dir> {
    for s in snapshots {
        if s.id == self_id || s.stunned {
            continue;
        }
        if faction_relation(Species::ArmoredBeetle, s.caste.species()) == FactionRelation::Hostile
            && s.pos.y.0.saturating_sub(pos.y.0).saturating_abs() <= 2 * TILE_SUB
            && s.pos.x.0.saturating_sub(pos.x.0).saturating_abs() <= detect_range
        {
            return Some(if s.pos.x.0 >= pos.x.0 {
                Dir::Right
            } else {
                Dir::Left
            });
        }
    }
    if let Some(ppos) = ctx.player_pos
        && ppos.y.0.saturating_sub(pos.y.0).saturating_abs() <= 2 * TILE_SUB
        && ppos.x.0.saturating_sub(pos.x.0).saturating_abs() <= detect_range
    {
        return Some(if ppos.x.0 >= pos.x.0 {
            Dir::Right
        } else {
            Dir::Left
        });
    }
    if ctx.room == RoomId::CavernWorld && pos.y.to_tile_floor() >= 19 {
        for m in &*ctx.machines {
            let mpos = SubPos::tile_center(m.x, m.y);
            if mpos.y.0.saturating_sub(pos.y.0).saturating_abs() <= 2 * TILE_SUB
                && mpos.x.0.saturating_sub(pos.x.0).saturating_abs() <= detect_range
            {
                return Some(if mpos.x.0 >= pos.x.0 {
                    Dir::Right
                } else {
                    Dir::Left
                });
            }
        }
        if pos.x.to_tile_floor() >= 25 {
            return Some(Dir::Right);
        }
    }
    None
}

fn step_goblin_scavenger(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if step_goblin_active_state(ctx, c, snapshots, rng, events, summary) {
        return;
    }

    if c.morale_shatter_ticks == 0 && trap_one_step_ahead(ctx.machines, c.pos, c.facing) {
        let dir = c.facing;
        c.transition_behavior(
            CritterBehavior::JumpOver {
                dir,
                elapsed_ticks: 0,
            },
            ctx.room,
            rng,
            events,
        );
        let (vx, vy) = jump_over_step(dir, 0);
        c.vel = SubVel { vx, vy };
        c.behavior = CritterBehavior::JumpOver {
            dir,
            elapsed_ticks: 1,
        };
        return;
    }

    if let CritterBehavior::HaulToNest { carried } = c.behavior {
        let dx = c.nest_pos.x.0.saturating_sub(c.pos.x.0);
        if dx.saturating_abs() <= TILE_SUB / 2 {
            summary.spawned_items.push((
                ItemKind::Raw(carried),
                c.nest_pos,
                SubVel { vx: 0, vy: 8 },
            ));
            c.vel.vx = 0;
            c.transition_behavior(
                CritterBehavior::Roam { patrol_ticks: 45 },
                ctx.room,
                rng,
                events,
            );
            return;
        }
        let dir = if dx >= 0 { Dir::Right } else { Dir::Left };
        c.facing = dir;
        c.vel.vx = dir.sign() * 14;
        return;
    }

    if try_start_goblin_ambush(ctx, c, snapshots, rng, events) {
        return;
    }

    if let Some((item_idx, raw, item_pos)) =
        find_nearest_scavenge(ctx.items, c.pos, c.nest_pos, 8 * TILE_SUB)
    {
        let dx = item_pos.x.0.saturating_sub(c.pos.x.0);
        if dx.saturating_abs() <= TILE_SUB / 2
            && item_pos.y.0.saturating_sub(c.pos.y.0).saturating_abs() <= TILE_SUB
            && !summary.consumed_item_indices.contains(&item_idx)
        {
            summary.consumed_item_indices.push(item_idx);
            c.transition_behavior(
                CritterBehavior::HaulToNest { carried: raw },
                ctx.room,
                rng,
                events,
            );
            return;
        }
        let dir = if dx >= 0 { Dir::Right } else { Dir::Left };
        c.facing = dir;
        c.vel.vx = dir.sign() * 14;
        c.transition_behavior(
            CritterBehavior::Scavenge {
                target_x: item_pos.x.0,
            },
            ctx.room,
            rng,
            events,
        );
        return;
    }

    step_roam(ctx, c, 12, rng, events);
}

fn step_goblin_active_state(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) -> bool {
    match c.behavior {
        CritterBehavior::Flee { away_dir, ticks } => {
            c.facing = away_dir;
            c.vel.vx = away_dir.sign() * 18;
            if ticks <= 1 {
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 45 },
                    ctx.room,
                    rng,
                    events,
                );
            } else {
                c.behavior = CritterBehavior::Flee {
                    away_dir,
                    ticks: ticks - 1,
                };
            }
            true
        }
        CritterBehavior::FlankAmbush { dir, lunge_ticks } => {
            c.facing = dir;
            c.vel.vx = dir.sign() * 24;
            for (t_idx, s) in snapshots.iter().enumerate() {
                if s.id == c.id || s.stunned {
                    continue;
                }
                if s.caste.species() == Species::ArmoredBeetle
                    && c.pos.manhattan_dist(s.pos) <= TILE_SUB
                {
                    summary.stunned_targets.push(t_idx);
                    c.vel.vx = 0;
                    c.transition_behavior(
                        CritterBehavior::Roam { patrol_ticks: 45 },
                        ctx.room,
                        rng,
                        events,
                    );
                    return true;
                }
            }
            if lunge_ticks <= 1 {
                c.transition_behavior(
                    CritterBehavior::Roam { patrol_ticks: 45 },
                    ctx.room,
                    rng,
                    events,
                );
            } else {
                c.behavior = CritterBehavior::FlankAmbush {
                    dir,
                    lunge_ticks: lunge_ticks - 1,
                };
            }
            true
        }
        CritterBehavior::Roam { .. }
        | CritterBehavior::SeekBait { .. }
        | CritterBehavior::Pacified { .. }
        | CritterBehavior::Graze { .. }
        | CritterBehavior::MineSeam { .. }
        | CritterBehavior::TelegraphCharge { .. }
        | CritterBehavior::Charge { .. }
        | CritterBehavior::Scavenge { .. }
        | CritterBehavior::HaulToNest { .. }
        | CritterBehavior::JumpOver { .. }
        | CritterBehavior::BrewBroth { .. }
        | CritterBehavior::TamperMachine { .. }
        | CritterBehavior::StunnedRagdoll { .. } => false,
    }
}

fn try_start_goblin_ambush(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) -> bool {
    for s in snapshots {
        if s.id == c.id || s.stunned {
            continue;
        }
        if s.caste.species() == Species::ArmoredBeetle
            && s.pos.manhattan_dist(c.nest_pos) <= 8 * TILE_SUB
            && s.pos.manhattan_dist(c.pos) <= 8 * TILE_SUB
        {
            let dir = if s.pos.x.0 >= c.pos.x.0 {
                Dir::Right
            } else {
                Dir::Left
            };
            c.facing = dir;
            c.vel.vx = dir.sign() * 24;
            c.transition_behavior(
                CritterBehavior::FlankAmbush {
                    dir,
                    lunge_ticks: 36,
                },
                ctx.room,
                rng,
                events,
            );
            return true;
        }
    }
    false
}

fn step_goblin_chef(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if let CritterBehavior::Flee { away_dir, ticks } = c.behavior {
        c.facing = away_dir;
        c.vel.vx = away_dir.sign() * 16;
        if ticks <= 1 {
            c.transition_behavior(
                CritterBehavior::Roam { patrol_ticks: 45 },
                ctx.room,
                rng,
                events,
            );
        } else {
            c.behavior = CritterBehavior::Flee {
                away_dir,
                ticks: ticks - 1,
            };
        }
        return;
    }

    if let CritterBehavior::BrewBroth { progress } = c.behavior {
        c.vel.vx = 0;
        let next = progress.saturating_add(1);
        if next >= 180 {
            summary.spawned_items.push((
                ItemKind::GoblinBroth,
                c.nest_pos,
                SubVel { vx: 0, vy: 8 },
            ));
            c.speak(CreatureEmote::Cook, false, ctx.room, rng, events);
            c.transition_behavior(
                CritterBehavior::Roam { patrol_ticks: 60 },
                ctx.room,
                rng,
                events,
            );
        } else {
            c.behavior = CritterBehavior::BrewBroth { progress: next };
        }
        return;
    }

    for item in ctx.items {
        if matches!(item.kind, ItemKind::Raw(RawKind::Flora | RawKind::Critter))
            && item.pos.manhattan_dist(c.nest_pos) <= 3 * TILE_SUB
            && !summary.consumed_item_indices.contains(&item.index)
        {
            summary.consumed_item_indices.push(item.index);
            c.vel.vx = 0;
            c.transition_behavior(
                CritterBehavior::BrewBroth { progress: 0 },
                ctx.room,
                rng,
                events,
            );
            return;
        }
    }

    step_roam(ctx, c, 8, rng, events);
}

fn step_goblin_tinker(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if let Some(ppos) = ctx.player_pos
        && c.pos.manhattan_dist(ppos) <= 3 * TILE_SUB
    {
        let away = if c.pos.x.0 >= ppos.x.0 {
            Dir::Right
        } else {
            Dir::Left
        };
        c.facing = away;
        c.vel.vx = away.sign() * 18;
        c.transition_behavior(
            CritterBehavior::Flee {
                away_dir: away,
                ticks: 45,
            },
            ctx.room,
            rng,
            events,
        );
        return;
    }

    if let CritterBehavior::Flee { away_dir, ticks } = c.behavior {
        c.facing = away_dir;
        c.vel.vx = away_dir.sign() * 18;
        if ticks <= 1 {
            c.transition_behavior(
                CritterBehavior::Roam { patrol_ticks: 45 },
                ctx.room,
                rng,
                events,
            );
        } else {
            c.behavior = CritterBehavior::Flee {
                away_dir,
                ticks: ticks - 1,
            };
        }
        return;
    }

    if let CritterBehavior::TamperMachine {
        target_id,
        cooldown,
    } = c.behavior
        && cooldown > 0
    {
        c.vel.vx = 0;
        c.behavior = CritterBehavior::TamperMachine {
            target_id,
            cooldown: cooldown - 1,
        };
        return;
    }

    if let Some((m_idx, mid, mpos, dist)) = find_tinker_target_machine(ctx.machines, c.pos) {
        if dist <= TILE_SUB {
            summary.tampered_machines.push(m_idx);
            c.vel.vx = 0;
            c.speak(CreatureEmote::Alert, false, ctx.room, rng, events);
            c.transition_behavior(
                CritterBehavior::TamperMachine {
                    target_id: mid,
                    cooldown: 120,
                },
                ctx.room,
                rng,
                events,
            );
            return;
        }
        let dir = if mpos.x.0 >= c.pos.x.0 {
            Dir::Right
        } else {
            Dir::Left
        };
        c.facing = dir;
        c.vel.vx = dir.sign() * 14;
        c.transition_behavior(
            CritterBehavior::TamperMachine {
                target_id: mid,
                cooldown: 0,
            },
            ctx.room,
            rng,
            events,
        );
        return;
    }

    step_roam(ctx, c, 12, rng, events);
}

fn find_tinker_target_machine(
    machines: &[Machine],
    pos: SubPos,
) -> Option<(usize, EntityId, SubPos, i32)> {
    let mut best: Option<(usize, EntityId, SubPos, i32)> = None;
    for (m_idx, m) in machines.iter().enumerate() {
        if m.kind == MachineKind::PneumaticLift && is_mid_column_lift(machines, m.x, m.y) {
            continue;
        }
        let mpos = SubPos::tile_center(m.x, m.y);
        if mpos.y.0.saturating_sub(pos.y.0).saturating_abs() > 2 * TILE_SUB {
            continue;
        }
        let dist = pos.manhattan_dist(mpos);
        if dist <= 8 * TILE_SUB && best.is_none_or(|(_, _, _, best_d)| dist < best_d) {
            best = Some((m_idx, m.id, mpos, dist));
        }
    }
    best
}

fn step_cave_grub(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    snapshots: &[CritterSnapshot],
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) {
    for s in snapshots {
        if s.id == c.id || s.stunned {
            continue;
        }
        if faction_relation(Species::CaveGrub, s.caste.species()) == FactionRelation::Prey
            && c.pos.manhattan_dist(s.pos) <= 4 * TILE_SUB
        {
            let away = if c.pos.x.0 >= s.pos.x.0 {
                Dir::Right
            } else {
                Dir::Left
            };
            c.facing = away;
            c.vel.vx = away.sign() * 12;
            c.transition_behavior(
                CritterBehavior::Flee {
                    away_dir: away,
                    ticks: 30,
                },
                ctx.room,
                rng,
                events,
            );
            return;
        }
    }
    step_roam(ctx, c, 6, rng, events);
}

fn step_roam(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    speed: i32,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) {
    let patrol = if let CritterBehavior::Roam { patrol_ticks } = c.behavior {
        patrol_ticks
    } else {
        c.transition_behavior(
            CritterBehavior::Roam { patrol_ticks: 60 },
            ctx.room,
            rng,
            events,
        );
        60
    };
    if patrol <= 1 {
        c.facing = c.facing.flip();
        c.behavior = CritterBehavior::Roam { patrol_ticks: 60 };
    } else {
        c.behavior = CritterBehavior::Roam {
            patrol_ticks: patrol - 1,
        };
    }
    c.vel.vx = c.facing.sign().saturating_mul(speed);
}

fn integrate_critter_physics(
    ctx: &EcologyContext<'_>,
    c: &mut Critter,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
    summary: &mut EcologyTickSummary,
) {
    if matches!(c.behavior, CritterBehavior::JumpOver { .. }) {
        let cur_row = c.pos.y.to_tile_floor();
        let next_x = c.pos.x.0.saturating_add(c.vel.vx);
        let next_col = SubCoord(next_x).to_tile_floor();
        if !ctx.grid.is_solid_i32(next_col, cur_row) {
            c.pos.x = SubCoord(next_x);
        }
        let final_col = c.pos.x.to_tile_floor();
        let next_y = c.pos.y.0.saturating_add(c.vel.vy);
        let cand_row = SubCoord(next_y).to_tile_floor();
        if c.vel.vy <= 0 && ctx.grid.is_solid_i32(final_col, cand_row) {
            c.pos.y = SubCoord::from_tiles(cand_row.saturating_add(1));
            c.on_ground = true;
        } else if !ctx.grid.is_solid_i32(final_col, cand_row) {
            c.pos.y = SubCoord(next_y);
            c.on_ground = false;
        }
        return;
    }

    let cur_col = c.pos.x.to_tile_floor();
    let tile_y = c.pos.y.to_tile_floor();
    let next_x = c.pos.x.0.saturating_add(c.vel.vx);
    let tile_x = SubCoord(next_x).to_tile_floor();
    let ledge_ahead = c.on_ground
        && c.vel.vx != 0
        && tile_x != cur_col
        && !matches!(
            c.behavior,
            CritterBehavior::Charge { .. }
                | CritterBehavior::Flee { .. }
                | CritterBehavior::StunnedRagdoll { .. }
                | CritterBehavior::JumpOver { .. }
        )
        && !ctx.grid.is_solid_i32(tile_x, tile_y - 1)
        && !ctx.grid.is_platform_i32(tile_x, tile_y - 1);

    if ctx.grid.is_solid_i32(tile_x, tile_y) {
        if matches!(c.behavior, CritterBehavior::Charge { .. }) {
            if ctx
                .grid
                .coord_i32(tile_x, tile_y)
                .is_some_and(|coord| ctx.grid.get(coord) == Tile::RigHull)
            {
                summary.rig_chip_damage = summary.rig_chip_damage.saturating_add(4);
            }
            c.vel = SubVel { vx: 0, vy: 16 };
            c.transition_behavior(
                CritterBehavior::StunnedRagdoll {
                    ticks_remaining: STUN_DURATION_TICKS,
                },
                ctx.room,
                rng,
                events,
            );
            events.push(SimEvent::CritterStunned {
                room: ctx.room,
                id: c.id,
                caste: c.caste,
            });
        } else {
            c.facing = c.facing.flip();
            c.vel.vx = 0;
        }
    } else if ledge_ahead {
        c.facing = c.facing.flip();
        c.vel.vx = 0;
    } else {
        c.pos.x = SubCoord(next_x);
    }

    c.vel.vy = c.vel.vy.saturating_sub(GRAVITY_SUB).max(-64);
    let next_y = c.pos.y.0.saturating_add(c.vel.vy);
    let standing_col = c.pos.x.to_tile_floor();
    let target_row = SubCoord(next_y).to_tile_floor();

    if c.vel.vy <= 0
        && (ctx.grid.is_solid_i32(standing_col, target_row)
            || (target_row < tile_y && ctx.grid.is_platform_i32(standing_col, target_row)))
    {
        c.pos.y = SubCoord::from_tiles(target_row.saturating_add(1));
        c.vel.vy = 0;
        c.on_ground = true;
    } else if c.vel.vy > 0 && ctx.grid.is_solid_i32(standing_col, target_row) {
        c.vel.vy = 0;
        c.on_ground = false;
    } else {
        c.pos.y = SubCoord(next_y);
        c.on_ground = false;
    }
}

fn tick_burrows(
    burrows: &mut [CritterBurrow],
    critters: &mut Vec<Critter>,
    next_entity_id: &mut u32,
) {
    for b in burrows.iter_mut() {
        let count = critters.iter().filter(|c| c.caste == b.spawn_caste).count();
        if count >= usize::from(b.max_population) {
            b.respawn_timer = BURROW_RESPAWN_TICKS;
            continue;
        }
        if b.respawn_timer <= 1 {
            let id = EntityId(*next_entity_id);
            *next_entity_id = next_entity_id.saturating_add(1);
            let pos = SubPos::tile_floor_origin(b.x, b.y);
            critters.push(Critter::new(id, b.spawn_caste, pos, pos));
            b.respawn_timer = BURROW_RESPAWN_TICKS;
        } else {
            b.respawn_timer -= 1;
        }
    }
}

fn find_nearest_species_x(
    snapshots: &[CritterSnapshot],
    self_id: EntityId,
    pos: SubPos,
    species: Species,
    max_dist: i32,
) -> Option<i32> {
    let mut best: Option<(i32, i32)> = None;
    for s in snapshots {
        if s.id == self_id || s.stunned || s.caste.species() != species {
            continue;
        }
        let d = pos.manhattan_dist(s.pos);
        if d <= max_dist && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, s.pos.x.0));
        }
    }
    best.map(|(_, x)| x)
}

fn find_nearest_bait(
    items: &[EcologyItemSnapshot],
    pos: SubPos,
    max_dist: i32,
) -> Option<(usize, SubPos)> {
    let mut best: Option<(i32, usize, SubPos)> = None;
    for item in items {
        if !matches!(
            item.kind,
            ItemKind::Raw(RawKind::Flora) | ItemKind::GoblinBroth
        ) {
            continue;
        }
        if item.pos.y.0.saturating_sub(pos.y.0).saturating_abs() > 2 * TILE_SUB {
            continue;
        }
        let d = pos.manhattan_dist(item.pos);
        if d <= max_dist && best.is_none_or(|(bd, _, _)| d < bd) {
            best = Some((d, item.index, item.pos));
        }
    }
    best.map(|(_, idx, p)| (idx, p))
}

fn find_nearest_scavenge(
    items: &[EcologyItemSnapshot],
    pos: SubPos,
    nest_pos: SubPos,
    max_dist: i32,
) -> Option<(usize, RawKind, SubPos)> {
    let mut best: Option<(i32, usize, RawKind, SubPos)> = None;
    for item in items {
        let ItemKind::Raw(raw @ (RawKind::Ore | RawKind::Flora)) = item.kind else {
            continue;
        };
        if item.pos.manhattan_dist(nest_pos) <= 2 * TILE_SUB {
            continue;
        }
        if item.pos.y.0.saturating_sub(pos.y.0).saturating_abs() > 2 * TILE_SUB {
            continue;
        }
        let d = pos.manhattan_dist(item.pos);
        if d <= max_dist && best.is_none_or(|(bd, _, _, _)| d < bd) {
            best = Some((d, item.index, raw, item.pos));
        }
    }
    best.map(|(_, idx, raw, p)| (idx, raw, p))
}

fn is_mid_column_lift(machines: &[Machine], x: u16, y: u16) -> bool {
    let above = y.checked_add(1).is_some_and(|ny| {
        machines
            .iter()
            .any(|m| m.kind == MachineKind::PneumaticLift && m.occupies(x, ny))
    });
    let below = y.checked_sub(1).is_some_and(|ny| {
        machines
            .iter()
            .any(|m| m.kind == MachineKind::PneumaticLift && m.occupies(x, ny))
    });
    above && below
}

fn is_adjacent_to_tile(grid: &TileGrid, pos: SubPos, target: Tile) -> bool {
    let tx = pos.x.to_tile_floor();
    let ty = pos.y.to_tile_floor();
    let offsets = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];
    for (dx, dy) in offsets {
        if let Some(c) = grid.coord_i32(tx.saturating_add(dx), ty.saturating_add(dy))
            && grid.get(c) == target
        {
            return true;
        }
    }
    false
}

fn has_trap_at_pos(machines: &[Machine], pos: SubPos) -> bool {
    let Ok(tx) = u16::try_from(pos.x.to_tile_floor()) else {
        return false;
    };
    let Ok(ty) = u16::try_from(pos.y.to_tile_floor()) else {
        return false;
    };
    machines.iter().any(|m| {
        matches!(m.kind, MachineKind::Conveyor | MachineKind::CronchPress) && m.occupies(tx, ty)
    })
}

fn trap_one_step_ahead(machines: &[Machine], pos: SubPos, facing: Dir) -> bool {
    let next_tx = pos.x.to_tile_floor().saturating_add(facing.sign());
    let cur_ty = pos.y.to_tile_floor();
    let Ok(tx) = u16::try_from(next_tx) else {
        return false;
    };
    let Ok(ty) = u16::try_from(cur_ty) else {
        return false;
    };
    machines.iter().any(|m| {
        matches!(m.kind, MachineKind::Conveyor | MachineKind::CronchPress) && m.occupies(tx, ty)
    })
}
