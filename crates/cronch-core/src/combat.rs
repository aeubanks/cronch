use core::num::NonZeroU16;

use crate::ecology::Caste;
use crate::recipes::{ShellSpecial, shell_stats};
use crate::relics::{RelicKind, RelicSet};
use crate::types::{
    EntityId, GRAVITY_SUB, ShellKind, SimEvent, SubCoord, SubPos, SubVel, TILE_SUB, TickRng, nz_u16,
};

pub const CHASM_MIN_X: i32 = 42 * TILE_SUB;
pub const CHASM_MID_X: i32 = 48 * TILE_SUB;
pub const CHASM_MAX_X: i32 = 54 * TILE_SUB;
pub const RIG_MUZZLE_POS: SubPos = SubPos {
    x: SubCoord(41 * TILE_SUB + TILE_SUB / 2),
    y: SubCoord(22 * TILE_SUB + TILE_SUB / 2),
};
pub const RIVAL_MUZZLE_POS: SubPos = SubPos {
    x: SubCoord(54 * TILE_SUB),
    y: SubCoord(22 * TILE_SUB + TILE_SUB / 2),
};
pub const WAVE_TRANSITION_TICKS: NonZeroU16 = nz_u16::<210>();
pub const SIEGE_BEAM_CHARGE_TICKS: u16 = 240;
pub const SIEGE_BEAM_DAMAGE: u16 = 35;
pub const SIEGE_BEAM_BACKLASH: u16 = 20;
pub const SIEGE_BEAM_STUN_TICKS: u16 = 90;
pub const MAX_SIPHON_STALLS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DreadnoughtKind {
    IronGullet,
    BastionKiln,
    LichBaronCitadel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DreadnoughtAffix {
    Plated,
    TwinVolley,
    SwarmPods,
    OverclockedReload,
    MortarRain,
}

impl DreadnoughtAffix {
    pub const ALL: [Self; 5] = [
        Self::Plated,
        Self::TwinVolley,
        Self::SwarmPods,
        Self::OverclockedReload,
        Self::MortarRain,
    ];

    #[must_use]
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AffixSet(u8);

impl AffixSet {
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[must_use]
    pub const fn has(self, affix: DreadnoughtAffix) -> bool {
        (self.0 & affix.bit()) != 0
    }

    pub fn insert(&mut self, affix: DreadnoughtAffix) -> bool {
        let already = self.has(affix);
        self.0 |= affix.bit();
        !already
    }

    #[must_use]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiegeBeamState {
    Inactive,
    Charging {
        ticks_remaining: u16,
        stalls_applied: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DreadnoughtState {
    pub wave: NonZeroU16,
    pub kind: DreadnoughtKind,
    pub hp: u16,
    pub max_hp: NonZeroU16,
    pub armor: u16,
    pub max_armor: u16,
    pub affixes: AffixSet,
    pub attack_timer: u16,
    pub attack_index: u8,
    pub pending_stagger_shots: u8,
    pub stagger_timer: u16,
    pub siege_beam: SiegeBeamState,
    pub stun_ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BattleRigState {
    pub hp: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardingPayload {
    None,
    Drop {
        primary: Caste,
        secondary: Option<Caste>,
        extra_swarm: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileOwner {
    Player,
    Rival,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightMode {
    Linear,
    Ballistic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projectile {
    pub id: EntityId,
    pub owner: ProjectileOwner,
    pub shell: Option<ShellKind>,
    pub pos: SubPos,
    pub vel: SubVel,
    pub flight: FlightMode,
    pub clash_power: u8,
    pub damage: u16,
    pub pierce_cp1_ready: bool,
    pub split_pending: bool,
    pub deflected: bool,
    pub boarding: BoardingPayload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CannonOrder {
    pub shell: ShellKind,
    pub from_breech: bool,
}

#[must_use]
pub const fn dreadnought_base_interval(kind: DreadnoughtKind) -> u16 {
    match kind {
        DreadnoughtKind::IronGullet => 180,
        DreadnoughtKind::BastionKiln => 165,
        DreadnoughtKind::LichBaronCitadel => 150,
    }
}

#[must_use]
pub const fn dreadnought_defeat_bolts(wave: NonZeroU16) -> u16 {
    match wave.get() {
        1 => 12,
        2 => 16,
        _ => 20,
    }
}

#[must_use]
pub fn spawn_dreadnought(wave: NonZeroU16, rng: &mut TickRng) -> DreadnoughtState {
    let w = wave.get();
    let kind = match (w - 1) % 3 {
        0 => DreadnoughtKind::IronGullet,
        1 => DreadnoughtKind::BastionKiln,
        _ => DreadnoughtKind::LichBaronCitadel,
    };
    let (base_hp, base_armor) = match kind {
        DreadnoughtKind::IronGullet => (120u16, 0u16),
        DreadnoughtKind::BastionKiln => (140u16, 80u16),
        DreadnoughtKind::LichBaronCitadel => (180u16, 60u16),
    };
    let cycle = (w - 1) / 3;
    let scaled_hp = base_hp.saturating_add(
        u16::try_from(u32::from(base_hp).saturating_mul(u32::from(cycle)) / 4).unwrap_or(0),
    );
    let max_hp = NonZeroU16::new(scaled_hp).unwrap_or(nz_u16::<120>());
    let mut max_armor = base_armor.saturating_add(20u16.saturating_mul(cycle));

    let affix_count = match w {
        1 | 2 => 1usize,
        3..=5 => 2usize,
        _ => 3usize,
    };
    let mut pool = DreadnoughtAffix::ALL;
    let mut pool_len = pool.len();
    let mut affixes = AffixSet::empty();
    for _ in 0..affix_count {
        if pool_len == 0 {
            break;
        }
        let idx = rng.next_range_usize(pool_len);
        if let Some(&chosen) = pool.get(idx) {
            affixes.insert(chosen);
        }
        pool_len -= 1;
        if let Some(&last) = pool.get(pool_len)
            && let Some(slot) = pool.get_mut(idx)
        {
            *slot = last;
        }
    }

    if affixes.has(DreadnoughtAffix::Plated) {
        max_armor = max_armor.saturating_add(40);
    }

    let base_interval = dreadnought_base_interval(kind);
    let interval = if affixes.has(DreadnoughtAffix::OverclockedReload) {
        (u32::from(base_interval) * 3 / 4)
            .max(30)
            .try_into()
            .unwrap_or(base_interval)
    } else {
        base_interval
    };

    DreadnoughtState {
        wave,
        kind,
        hp: max_hp.get(),
        max_hp,
        armor: max_armor,
        max_armor,
        affixes,
        attack_timer: interval,
        attack_index: 0,
        pending_stagger_shots: 0,
        stagger_timer: 0,
        siege_beam: SiegeBeamState::Inactive,
        stun_ticks: 0,
    }
}

#[must_use]
pub fn effective_dreadnought_interval(dreadnought: &DreadnoughtState, relics: RelicSet) -> u16 {
    let base = dreadnought_base_interval(dreadnought.kind);
    let with_affix = if dreadnought.affixes.has(DreadnoughtAffix::OverclockedReload) {
        u16::try_from((u32::from(base) * 3) / 4)
            .unwrap_or(base)
            .max(30)
    } else {
        base
    };
    relics.scale_rival_interval(with_affix)
}

pub fn fire_player_shell(
    order: CannonOrder,
    relics: RelicSet,
    rig: &mut BattleRigState,
    projectiles: &mut Vec<Projectile>,
    next_entity_id: &mut u32,
    events: &mut Vec<SimEvent>,
) {
    let stats = shell_stats(order.shell);
    let damage = relics.apply_player_shell_damage(stats.base_damage);
    let id = EntityId(*next_entity_id);
    *next_entity_id = next_entity_id.saturating_add(1);

    projectiles.push(Projectile {
        id,
        owner: ProjectileOwner::Player,
        shell: Some(order.shell),
        pos: RIG_MUZZLE_POS,
        vel: SubVel {
            vx: stats.speed_sub,
            vy: 0,
        },
        flight: FlightMode::Linear,
        clash_power: stats.clash_power,
        damage,
        pierce_cp1_ready: matches!(stats.special, ShellSpecial::ArmorPiercingLance),
        split_pending: matches!(stats.special, ShellSpecial::SplitMidChasm),
        deflected: false,
        boarding: BoardingPayload::None,
    });

    events.push(SimEvent::ShellFired {
        shell: order.shell,
        from_breech: order.from_breech,
    });

    if let ShellSpecial::MendRig { heal_hp } = stats.special {
        let cap = relics.effective_rig_max_hp().get();
        let before = rig.hp;
        rig.hp = rig.hp.saturating_add(heal_hp).min(cap);
        let healed = rig.hp.saturating_sub(before);
        if healed > 0 {
            events.push(SimEvent::RigHealed {
                amount: healed,
                new_hp: rig.hp,
            });
        }
    }
}

pub struct DreadnoughtImpactResult {
    pub lob_stunned_critter: bool,
}

pub fn apply_dreadnought_damage(
    dreadnought: &mut DreadnoughtState,
    raw_damage: u16,
    shell: Option<ShellKind>,
    relics: RelicSet,
    events: &mut Vec<SimEvent>,
) -> DreadnoughtImpactResult {
    let mut result = DreadnoughtImpactResult {
        lob_stunned_critter: false,
    };

    let anti_armor = matches!(shell, Some(ShellKind::SlagLance))
        || (matches!(shell, Some(ShellKind::CragSlug)) && relics.has(RelicKind::ArmorMeltSlugs));

    let mut hp_damage = raw_damage;
    let mut armor_absorbed = 0u16;

    if dreadnought.armor > 0 {
        let effective_armor_dmg = if anti_armor {
            raw_damage.saturating_mul(2)
        } else if dreadnought.kind == DreadnoughtKind::BastionKiln {
            (raw_damage / 2).max(1)
        } else {
            raw_damage
        };

        if effective_armor_dmg >= dreadnought.armor {
            armor_absorbed = dreadnought.armor;
            let leftover = effective_armor_dmg.saturating_sub(dreadnought.armor);
            dreadnought.armor = 0;
            hp_damage = if anti_armor {
                leftover / 2
            } else if dreadnought.kind == DreadnoughtKind::BastionKiln {
                leftover.saturating_mul(2).min(raw_damage)
            } else {
                leftover
            };
        } else {
            armor_absorbed = effective_armor_dmg;
            dreadnought.armor = dreadnought.armor.saturating_sub(effective_armor_dmg);
            hp_damage = 0;
        }
    }

    if hp_damage > 0 {
        dreadnought.hp = dreadnought.hp.saturating_sub(hp_damage);
    }

    events.push(SimEvent::DreadnoughtDamaged {
        amount: hp_damage,
        armor_absorbed,
        remaining_hp: dreadnought.hp,
        remaining_armor: dreadnought.armor,
    });

    if matches!(shell, Some(ShellKind::OverchargeCore))
        && matches!(dreadnought.siege_beam, SiegeBeamState::Charging { .. })
    {
        dreadnought.siege_beam = SiegeBeamState::Inactive;
        dreadnought.hp = dreadnought.hp.saturating_sub(SIEGE_BEAM_BACKLASH);
        dreadnought.stun_ticks = SIEGE_BEAM_STUN_TICKS;
        events.push(SimEvent::SiegeBeamInterrupted {
            backlash_damage: SIEGE_BEAM_BACKLASH,
            stun_ticks: SIEGE_BEAM_STUN_TICKS,
        });
    }

    if matches!(shell, Some(ShellKind::SporeSiphon)) {
        result.lob_stunned_critter = true;
        match dreadnought.siege_beam {
            SiegeBeamState::Charging {
                ticks_remaining,
                stalls_applied,
            } => {
                if stalls_applied < MAX_SIPHON_STALLS {
                    dreadnought.siege_beam = SiegeBeamState::Charging {
                        ticks_remaining: ticks_remaining.saturating_add(90),
                        stalls_applied: stalls_applied + 1,
                    };
                }
            }
            SiegeBeamState::Inactive => {
                dreadnought.attack_timer = dreadnought.attack_timer.saturating_add(90);
            }
        }
    }

    result
}

pub fn resolve_clashes(projectiles: &mut Vec<Projectile>, events: &mut Vec<SimEvent>) {
    let len = projectiles.len();
    for i in 0..len {
        for j in (i + 1)..len {
            let Some(a) = projectiles.get(i).copied() else {
                continue;
            };
            let Some(b) = projectiles.get(j).copied() else {
                continue;
            };
            if a.clash_power == 0 || b.clash_power == 0 || a.owner == b.owner {
                continue;
            }
            let dx = a.pos.x.0.saturating_sub(b.pos.x.0).saturating_abs();
            let dy = a.pos.y.0.saturating_sub(b.pos.y.0).saturating_abs();
            if dx > TILE_SUB || dy > TILE_SUB {
                continue;
            }

            let (p_idx, r_idx) = if a.owner == ProjectileOwner::Player {
                (i, j)
            } else {
                (j, i)
            };

            let (p_pierce, p_cp, r_cp, mid_x, mid_y) = {
                let Some(p) = projectiles.get(p_idx) else {
                    continue;
                };
                let Some(r) = projectiles.get(r_idx) else {
                    continue;
                };
                (
                    p.pierce_cp1_ready,
                    p.clash_power,
                    r.clash_power,
                    SubCoord(p.pos.x.0.midpoint(r.pos.x.0)),
                    SubCoord(p.pos.y.0.midpoint(r.pos.y.0)),
                )
            };

            if p_pierce && r_cp == 1 {
                if let Some(p) = projectiles.get_mut(p_idx) {
                    p.pierce_cp1_ready = false;
                }
                if let Some(r) = projectiles.get_mut(r_idx) {
                    r.clash_power = 0;
                }
                events.push(SimEvent::ShellClashed {
                    x: mid_x,
                    y: mid_y,
                    cp_cancelled: 1,
                });
            } else {
                let cancel = p_cp.min(r_cp);
                if let Some(p) = projectiles.get_mut(p_idx) {
                    p.clash_power = p.clash_power.saturating_sub(cancel);
                }
                if let Some(r) = projectiles.get_mut(r_idx) {
                    r.clash_power = r.clash_power.saturating_sub(cancel);
                }
                events.push(SimEvent::ShellClashed {
                    x: mid_x,
                    y: mid_y,
                    cp_cancelled: cancel,
                });
            }
        }
    }

    projectiles.retain(|p| p.clash_power > 0);
}

pub fn tick_dreadnought(
    dreadnought: &mut DreadnoughtState,
    rig: &mut BattleRigState,
    relics: RelicSet,
    projectiles: &mut Vec<Projectile>,
    next_entity_id: &mut u32,
    events: &mut Vec<SimEvent>,
) {
    if dreadnought.stun_ticks > 0 {
        dreadnought.stun_ticks -= 1;
        return;
    }

    if let SiegeBeamState::Charging {
        ticks_remaining,
        stalls_applied,
    } = dreadnought.siege_beam
    {
        if ticks_remaining <= 1 {
            dreadnought.siege_beam = SiegeBeamState::Inactive;
            rig.hp = rig.hp.saturating_sub(SIEGE_BEAM_DAMAGE);
            events.push(SimEvent::RigDamaged {
                amount: SIEGE_BEAM_DAMAGE,
                remaining_hp: rig.hp,
            });
            dreadnought.attack_timer = effective_dreadnought_interval(dreadnought, relics);
        } else {
            dreadnought.siege_beam = SiegeBeamState::Charging {
                ticks_remaining: ticks_remaining - 1,
                stalls_applied,
            };
        }
        return;
    }

    if dreadnought.pending_stagger_shots > 0 {
        if dreadnought.stagger_timer <= 1 {
            dreadnought.pending_stagger_shots -= 1;
            dreadnought.stagger_timer = 18;
            let dmg = match dreadnought.kind {
                DreadnoughtKind::IronGullet => 6,
                DreadnoughtKind::BastionKiln => 9,
                DreadnoughtKind::LichBaronCitadel => 8,
            };
            spawn_direct_shot(projectiles, next_entity_id, 1, dmg, -32);
        } else {
            dreadnought.stagger_timer -= 1;
        }
    }

    if dreadnought.attack_timer > 1 {
        dreadnought.attack_timer -= 1;
        return;
    }

    dreadnought.attack_timer = effective_dreadnought_interval(dreadnought, relics);
    fire_dreadnought_attack(dreadnought, projectiles, next_entity_id);
}

fn fire_dreadnought_attack(
    dreadnought: &mut DreadnoughtState,
    projectiles: &mut Vec<Projectile>,
    next_entity_id: &mut u32,
) {
    let cycle = dreadnought.attack_index % 3;
    dreadnought.attack_index = dreadnought.attack_index.wrapping_add(1);
    let extra_swarm = dreadnought.affixes.has(DreadnoughtAffix::SwarmPods);
    let twin = u8::from(dreadnought.affixes.has(DreadnoughtAffix::TwinVolley));

    match (dreadnought.kind, cycle) {
        (DreadnoughtKind::IronGullet, 0) => {
            spawn_direct_shot(projectiles, next_entity_id, 2, 10, -34);
            queue_stagger(dreadnought, twin);
        }
        (DreadnoughtKind::IronGullet, 1) => {
            spawn_direct_shot(projectiles, next_entity_id, 1, 6, -32);
            queue_stagger(dreadnought, 1 + twin);
        }
        (DreadnoughtKind::IronGullet, _) => {
            spawn_boarding_pod(
                projectiles,
                next_entity_id,
                Caste::SlimeGrazer,
                None,
                extra_swarm,
            );
        }
        (DreadnoughtKind::BastionKiln, 0) => {
            spawn_direct_shot(projectiles, next_entity_id, 1, 9, -32);
            queue_stagger(dreadnought, 1 + twin);
        }
        (DreadnoughtKind::BastionKiln, 1) => {
            spawn_direct_shot(projectiles, next_entity_id, 2, 14, -36);
            queue_stagger(dreadnought, twin);
        }
        (DreadnoughtKind::BastionKiln, _) => {
            spawn_boarding_pod(
                projectiles,
                next_entity_id,
                Caste::BeetleGuard,
                Some(Caste::SlimeGrazer),
                extra_swarm,
            );
        }
        (DreadnoughtKind::LichBaronCitadel, 0) => {
            spawn_direct_shot(projectiles, next_entity_id, 1, 8, -34);
            queue_stagger(dreadnought, 1 + twin);
        }
        (DreadnoughtKind::LichBaronCitadel, 1) => {
            spawn_boarding_pod(
                projectiles,
                next_entity_id,
                Caste::BeetleGuard,
                Some(Caste::CaveGrub),
                extra_swarm,
            );
        }
        (DreadnoughtKind::LichBaronCitadel, _) => {
            dreadnought.siege_beam = SiegeBeamState::Charging {
                ticks_remaining: SIEGE_BEAM_CHARGE_TICKS,
                stalls_applied: 0,
            };
        }
    }

    if dreadnought.affixes.has(DreadnoughtAffix::MortarRain) {
        spawn_rival_shot(
            projectiles,
            next_entity_id,
            RivalShotSpec {
                clash_power: 1,
                damage: 8,
                vel: SubVel { vx: -76, vy: 108 },
                flight: FlightMode::Ballistic,
                boarding: BoardingPayload::None,
            },
        );
    }
}

#[derive(Clone, Copy)]
struct RivalShotSpec {
    clash_power: u8,
    damage: u16,
    vel: SubVel,
    flight: FlightMode,
    boarding: BoardingPayload,
}

fn spawn_direct_shot(
    projectiles: &mut Vec<Projectile>,
    next_entity_id: &mut u32,
    clash_power: u8,
    damage: u16,
    vx: i32,
) {
    spawn_rival_shot(
        projectiles,
        next_entity_id,
        RivalShotSpec {
            clash_power,
            damage,
            vel: SubVel { vx, vy: 0 },
            flight: FlightMode::Linear,
            boarding: BoardingPayload::None,
        },
    );
}

fn queue_stagger(dreadnought: &mut DreadnoughtState, count: u8) {
    if count > 0 {
        dreadnought.pending_stagger_shots = dreadnought.pending_stagger_shots.saturating_add(count);
        dreadnought.stagger_timer = 18;
    }
}

fn spawn_boarding_pod(
    projectiles: &mut Vec<Projectile>,
    next_entity_id: &mut u32,
    primary: Caste,
    secondary: Option<Caste>,
    extra_swarm: bool,
) {
    spawn_rival_shot(
        projectiles,
        next_entity_id,
        RivalShotSpec {
            clash_power: 1,
            damage: 0,
            vel: SubVel { vx: -28, vy: 2 },
            flight: FlightMode::Linear,
            boarding: BoardingPayload::Drop {
                primary,
                secondary,
                extra_swarm,
            },
        },
    );
}

fn spawn_rival_shot(
    projectiles: &mut Vec<Projectile>,
    next_entity_id: &mut u32,
    spec: RivalShotSpec,
) {
    let id = EntityId(*next_entity_id);
    *next_entity_id = next_entity_id.saturating_add(1);
    projectiles.push(Projectile {
        id,
        owner: ProjectileOwner::Rival,
        shell: None,
        pos: RIVAL_MUZZLE_POS,
        vel: spec.vel,
        flight: spec.flight,
        clash_power: spec.clash_power,
        damage: spec.damage,
        pierce_cp1_ready: false,
        split_pending: false,
        deflected: false,
        boarding: spec.boarding,
    });
}

pub fn split_flak_projectiles(
    projectiles: &mut Vec<Projectile>,
    relics: RelicSet,
    next_entity_id: &mut u32,
) {
    let mut new_shards = Vec::new();
    for p in projectiles.iter_mut() {
        if p.owner == ProjectileOwner::Player && p.split_pending && p.pos.x.0 >= CHASM_MID_X {
            p.split_pending = false;
            p.clash_power = 0;
            let count = relics.flak_shard_count();
            let count_u16 = u16::from(count).max(1);
            let total_dmg = relics.apply_player_shell_damage(10u16.saturating_mul(count_u16));
            let base_dmg = total_dmg / count_u16;
            let rem_dmg = total_dmg % count_u16;
            let half = i32::from(count) / 2;
            for idx in 0..count {
                let id = EntityId(*next_entity_id);
                *next_entity_id = next_entity_id.saturating_add(1);
                let fan = (i32::from(idx) - half).saturating_mul(6);
                let shard_dmg = base_dmg.saturating_add(u16::from(u16::from(idx) < rem_dmg));
                new_shards.push(Projectile {
                    id,
                    owner: ProjectileOwner::Player,
                    shell: Some(ShellKind::FlakHopper),
                    pos: p.pos,
                    vel: SubVel { vx: 38, vy: fan },
                    flight: FlightMode::Linear,
                    clash_power: 1,
                    damage: shard_dmg,
                    pierce_cp1_ready: false,
                    split_pending: false,
                    deflected: false,
                    boarding: BoardingPayload::None,
                });
            }
        }
    }
    projectiles.retain(|p| p.clash_power > 0);
    projectiles.extend(new_shards);
}

pub fn advance_projectile_motion(p: &mut Projectile) {
    p.pos.x = SubCoord(p.pos.x.0.saturating_add(p.vel.vx));
    p.pos.y = SubCoord(p.pos.y.0.saturating_add(p.vel.vy));
    if p.flight == FlightMode::Ballistic {
        p.vel.vy = p.vel.vy.saturating_sub(GRAVITY_SUB);
    }
}
