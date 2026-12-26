use core::num::NonZeroU16;

use crate::types::{BASE_HEAD_STACK_CAP, BASE_RIG_MAX_HP, TickRng, nz_u16};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelicKind {
    TwinStamp,
    TurboConveyors,
    RicochetBunt,
    VampiricPress,
    ChainOverclock,
    FourStackCrown,
    ClusterFlak,
    FrackingDrills,
    ArmorMeltSlugs,
    CrackedMagmaBelts,
    CrackedHairTrigger,
    CrackedGlassCannon,
}

impl RelicKind {
    pub const ALL: [Self; 12] = [
        Self::TwinStamp,
        Self::TurboConveyors,
        Self::RicochetBunt,
        Self::VampiricPress,
        Self::ChainOverclock,
        Self::FourStackCrown,
        Self::ClusterFlak,
        Self::FrackingDrills,
        Self::ArmorMeltSlugs,
        Self::CrackedMagmaBelts,
        Self::CrackedHairTrigger,
        Self::CrackedGlassCannon,
    ];

    pub const NORMAL: [Self; 9] = [
        Self::TwinStamp,
        Self::TurboConveyors,
        Self::RicochetBunt,
        Self::VampiricPress,
        Self::ChainOverclock,
        Self::FourStackCrown,
        Self::ClusterFlak,
        Self::FrackingDrills,
        Self::ArmorMeltSlugs,
    ];

    pub const CRACKED: [Self; 3] = [
        Self::CrackedMagmaBelts,
        Self::CrackedHairTrigger,
        Self::CrackedGlassCannon,
    ];

    #[must_use]
    pub const fn bit(self) -> u16 {
        1u16 << (self as u16)
    }

    #[must_use]
    pub const fn is_cracked(self) -> bool {
        matches!(
            self,
            Self::CrackedMagmaBelts | Self::CrackedHairTrigger | Self::CrackedGlassCannon
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RelicSet(u16);

impl RelicSet {
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[must_use]
    pub const fn has(self, relic: RelicKind) -> bool {
        (self.0 & relic.bit()) != 0
    }

    pub fn insert(&mut self, relic: RelicKind) -> bool {
        let already = self.has(relic);
        self.0 |= relic.bit();
        !already
    }

    #[must_use]
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    #[must_use]
    pub const fn effective_rig_max_hp(self) -> NonZeroU16 {
        if self.has(RelicKind::CrackedGlassCannon) {
            nz_u16::<90>()
        } else {
            BASE_RIG_MAX_HP
        }
    }

    #[must_use]
    pub const fn head_stack_cap(self) -> usize {
        if self.has(RelicKind::FourStackCrown) {
            BASE_HEAD_STACK_CAP + 1
        } else {
            BASE_HEAD_STACK_CAP
        }
    }

    #[must_use]
    pub const fn slurp_radius_sub(self) -> i32 {
        if self.has(RelicKind::FourStackCrown) {
            640
        } else {
            384
        }
    }

    #[must_use]
    pub const fn conveyor_speed_sub(self) -> i32 {
        let mut speed = 12;
        if self.has(RelicKind::TurboConveyors) {
            speed = speed * 7 / 4;
        }
        if self.has(RelicKind::CrackedMagmaBelts) {
            speed *= 2;
        }
        speed
    }

    #[must_use]
    pub const fn lift_speed_sub(self) -> i32 {
        if self.has(RelicKind::TurboConveyors) {
            28
        } else {
            16
        }
    }

    #[must_use]
    pub const fn press_cycle_ticks(self, overclocked: bool) -> u16 {
        let base = if self.has(RelicKind::CrackedHairTrigger) {
            45
        } else {
            90
        };
        if overclocked { base / 2 } else { base }
    }

    #[must_use]
    pub const fn drill_cycle_ticks(self, overclocked: bool) -> u16 {
        let base = if self.has(RelicKind::FrackingDrills) {
            112
        } else {
            150
        };
        if overclocked { base / 2 } else { base }
    }

    #[must_use]
    pub const fn overclock_duration_ticks(self) -> u16 {
        if self.has(RelicKind::ChainOverclock) {
            360
        } else {
            180
        }
    }

    #[must_use]
    pub const fn flak_shard_count(self) -> u8 {
        if self.has(RelicKind::ClusterFlak) {
            5
        } else {
            3
        }
    }

    #[must_use]
    pub fn apply_player_shell_damage(self, base_damage: u16) -> u16 {
        let with_flat = if self.has(RelicKind::CrackedMagmaBelts) {
            base_damage.saturating_add(10)
        } else {
            base_damage
        };
        if self.has(RelicKind::CrackedGlassCannon) {
            let scaled = u32::from(with_flat).saturating_mul(7) / 5;
            u16::try_from(scaled).unwrap_or(u16::MAX)
        } else {
            with_flat
        }
    }

    #[must_use]
    pub fn scale_rival_interval(self, base_ticks: u16) -> u16 {
        let scaled = if self.has(RelicKind::CrackedHairTrigger) {
            let reduced = u32::from(base_ticks).saturating_mul(4) / 5;
            u16::try_from(reduced).unwrap_or(u16::MAX)
        } else {
            base_ticks
        };
        scaled.max(30)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftOption {
    Relic(RelicKind),
    SalvageCache,
}

pub const SALVAGE_CACHE_BOLTS: u16 = 15;
pub const SALVAGE_CACHE_HEAL: u16 = 30;

#[must_use]
pub fn roll_draft_offers(owned: RelicSet, rng: &mut TickRng) -> [DraftOption; 3] {
    let mut normals = [RelicKind::TwinStamp; 9];
    let mut normal_len = 0usize;
    for relic in RelicKind::NORMAL {
        if !owned.has(relic)
            && let Some(slot) = normals.get_mut(normal_len)
        {
            *slot = relic;
            normal_len += 1;
        }
    }

    let mut pick_normal = |rng: &mut TickRng| -> DraftOption {
        if normal_len == 0 {
            return DraftOption::SalvageCache;
        }
        let idx = rng.next_range_usize(normal_len);
        let chosen = normals.get(idx).copied();
        normal_len -= 1;
        if let Some(last) = normals.get(normal_len).copied()
            && let Some(slot) = normals.get_mut(idx)
        {
            *slot = last;
        }
        chosen.map_or(DraftOption::SalvageCache, DraftOption::Relic)
    };

    let slot_0 = pick_normal(rng);
    let slot_1 = pick_normal(rng);

    let mut cracked = [RelicKind::CrackedMagmaBelts; 3];
    let mut cracked_len = 0usize;
    for relic in RelicKind::CRACKED {
        if !owned.has(relic)
            && let Some(slot) = cracked.get_mut(cracked_len)
        {
            *slot = relic;
            cracked_len += 1;
        }
    }

    let slot_2 = if cracked_len == 0 {
        DraftOption::SalvageCache
    } else {
        let idx = rng.next_range_usize(cracked_len);
        cracked
            .get(idx)
            .copied()
            .map_or(DraftOption::SalvageCache, DraftOption::Relic)
    };

    [slot_0, slot_1, slot_2]
}
