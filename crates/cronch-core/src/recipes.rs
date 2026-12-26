use crate::types::{ItemKind, RawKind, ShellKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellSpecial {
    None,
    SplitMidChasm,
    ArmorPiercingLance,
    SiegeInterrupt,
    MendRig { heal_hp: u16 },
    SporeStall { stall_ticks: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellStats {
    pub clash_power: u8,
    pub base_damage: u16,
    pub speed_sub: i32,
    pub special: ShellSpecial,
}

#[must_use]
pub const fn press_recipe(a: RawKind, b: RawKind) -> ShellKind {
    match (a, b) {
        (RawKind::Ore, RawKind::Ore) => ShellKind::CragSlug,
        (RawKind::Ore, RawKind::Flora) | (RawKind::Flora, RawKind::Ore) => ShellKind::FlakHopper,
        (RawKind::Ore, RawKind::Critter) | (RawKind::Critter, RawKind::Ore) => ShellKind::SlagLance,
        (RawKind::Critter, RawKind::Critter) => ShellKind::OverchargeCore,
        (RawKind::Flora, RawKind::Flora) => ShellKind::MendSlurry,
        (RawKind::Flora, RawKind::Critter) | (RawKind::Critter, RawKind::Flora) => {
            ShellKind::SporeSiphon
        }
    }
}

#[must_use]
pub const fn shell_stats(kind: ShellKind) -> ShellStats {
    match kind {
        ShellKind::CragSlug => ShellStats {
            clash_power: 2,
            base_damage: 25,
            speed_sub: 44,
            special: ShellSpecial::None,
        },
        ShellKind::FlakHopper => ShellStats {
            clash_power: 2,
            base_damage: 10,
            speed_sub: 34,
            special: ShellSpecial::SplitMidChasm,
        },
        ShellKind::SlagLance => ShellStats {
            clash_power: 3,
            base_damage: 30,
            speed_sub: 48,
            special: ShellSpecial::ArmorPiercingLance,
        },
        ShellKind::OverchargeCore => ShellStats {
            clash_power: 5,
            base_damage: 70,
            speed_sub: 30,
            special: ShellSpecial::SiegeInterrupt,
        },
        ShellKind::MendSlurry => ShellStats {
            clash_power: 2,
            base_damage: 10,
            speed_sub: 36,
            special: ShellSpecial::MendRig { heal_hp: 25 },
        },
        ShellKind::SporeSiphon => ShellStats {
            clash_power: 2,
            base_damage: 20,
            speed_sub: 34,
            special: ShellSpecial::SporeStall { stall_ticks: 90 },
        },
        ShellKind::JunkClod => ShellStats {
            clash_power: 1,
            base_damage: 8,
            speed_sub: 32,
            special: ShellSpecial::None,
        },
    }
}

#[must_use]
pub const fn press_ingredient_for_item(item: ItemKind) -> Option<RawKind> {
    match item {
        ItemKind::Raw(raw) => Some(raw),
        ItemKind::GoblinBroth => Some(RawKind::Flora),
        ItemKind::Shell(_) => None,
    }
}

#[must_use]
pub const fn breech_shell_for_item(item: ItemKind) -> ShellKind {
    match item {
        ItemKind::Shell(shell) => shell,
        ItemKind::Raw(_) => ShellKind::JunkClod,
        ItemKind::GoblinBroth => ShellKind::MendSlurry,
    }
}
