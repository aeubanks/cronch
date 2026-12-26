use core::num::{NonZeroU8, NonZeroU16, NonZeroU64};

pub const TICK_HZ: u16 = 60;
pub const TILE_SUB: i32 = 256;
pub const GRAVITY_SUB: i32 = 4;
pub const BASE_RIG_MAX_HP: NonZeroU16 = nz_u16::<120>();
pub const BASE_HEAD_STACK_CAP: usize = 3;

#[must_use]
pub const fn nz_u8<const N: u8>() -> NonZeroU8 {
    const { NonZeroU8::MIN.saturating_add(N - 1) }
}

#[must_use]
pub const fn nz_u16<const N: u16>() -> NonZeroU16 {
    const { NonZeroU16::MIN.saturating_add(N - 1) }
}

#[must_use]
pub const fn nz_u64<const N: u64>() -> NonZeroU64 {
    const { NonZeroU64::MIN.saturating_add(N - 1) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubCoord(pub i32);

impl SubCoord {
    #[must_use]
    pub const fn from_tiles(tiles: i32) -> Self {
        Self(tiles.saturating_mul(TILE_SUB))
    }

    #[must_use]
    pub const fn tile_center(tile: u16) -> Self {
        Self(
            (tile as i32)
                .saturating_mul(TILE_SUB)
                .saturating_add(TILE_SUB / 2),
        )
    }

    #[must_use]
    pub const fn to_tile_floor(self) -> i32 {
        self.0.div_euclid(TILE_SUB)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SubPos {
    pub x: SubCoord,
    pub y: SubCoord,
}

impl SubPos {
    #[must_use]
    pub const fn tile_center(x: u16, y: u16) -> Self {
        Self {
            x: SubCoord::tile_center(x),
            y: SubCoord::tile_center(y),
        }
    }

    #[must_use]
    pub const fn tile_floor_origin(x: u16, y: u16) -> Self {
        Self {
            x: SubCoord::tile_center(x),
            y: SubCoord::from_tiles(y as i32),
        }
    }

    #[must_use]
    pub const fn manhattan_dist(self, other: Self) -> i32 {
        self.x
            .0
            .saturating_sub(other.x.0)
            .saturating_abs()
            .saturating_add(self.y.0.saturating_sub(other.y.0).saturating_abs())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SubVel {
    pub vx: i32,
    pub vy: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Left,
    Right,
}

impl Dir {
    #[must_use]
    pub const fn flip(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    #[must_use]
    pub const fn sign(self) -> i32 {
        match self {
            Self::Left => -1,
            Self::Right => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomId {
    CavernWorld,
    RigInterior,
    ColonyVault,
}

impl RoomId {
    pub const ALL: [Self; 3] = [Self::CavernWorld, Self::RigInterior, Self::ColonyVault];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::CavernWorld => 0,
            Self::RigInterior => 1,
            Self::ColonyVault => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickRng {
    state: NonZeroU64,
}

impl TickRng {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        let mixed = seed ^ 0x9E37_79B9_7F4A_7C15;
        let state = match NonZeroU64::new(mixed) {
            Some(nz) => nz,
            None => nz_u64::<0xD1B5_4A32_D192_ED03>(),
        };
        Self { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = NonZeroU64::new(x).unwrap_or(nz_u64::<0xD1B5_4A32_D192_ED03>());
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_range_u32(&mut self, upper_exclusive: u32) -> u32 {
        if upper_exclusive <= 1 {
            return 0;
        }
        let rem = self.next_u64() % u64::from(upper_exclusive);
        u32::try_from(rem).unwrap_or(0)
    }

    pub fn next_range_usize(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        let bound = u64::try_from(upper_exclusive).unwrap_or(u64::MAX);
        let rem = self.next_u64() % bound;
        usize::try_from(rem).unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CavernArchetype {
    SkyVeinOverhang,
    AbyssalVaults,
    SwarmCatacombs,
    SplitFoundry,
}

impl CavernArchetype {
    pub const ALL: [Self; 4] = [
        Self::SkyVeinOverhang,
        Self::AbyssalVaults,
        Self::SwarmCatacombs,
        Self::SplitFoundry,
    ];

    #[must_use]
    pub const fn from_seed(seed: u64) -> Self {
        match (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 62) & 0b11 {
            0 => Self::SkyVeinOverhang,
            1 => Self::AbyssalVaults,
            2 => Self::SwarmCatacombs,
            _ => Self::SplitFoundry,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RawKind {
    Ore,
    Flora,
    Critter,
}

impl RawKind {
    pub const ALL: [Self; 3] = [Self::Ore, Self::Flora, Self::Critter];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShellKind {
    CragSlug,
    FlakHopper,
    SlagLance,
    OverchargeCore,
    MendSlurry,
    SporeSiphon,
    JunkClod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Raw(RawKind),
    Shell(ShellKind),
    GoblinBroth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildSelection {
    Machine(crate::machines::MachineKind),
    Demolish,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputButtons(u16);

impl InputButtons {
    pub const HOLD_DOWN: Self = Self(1 << 0);
    pub const JUMP_PRESSED: Self = Self(1 << 1);
    pub const JUMP_HELD: Self = Self(1 << 2);
    pub const ENTER_DOOR_PRESSED: Self = Self(1 << 3);
    pub const LAUNCH_HELD: Self = Self(1 << 4);
    pub const LAUNCH_RELEASED: Self = Self(1 << 5);
    pub const CHOMP_PRESSED: Self = Self(1 << 6);
    pub const THROW_PRESSED: Self = Self(1 << 7);
    pub const SLURP_PRESSED: Self = Self(1 << 8);
    pub const CONTINUE_ENDLESS: Self = Self(1 << 9);

    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[must_use]
    pub const fn with(self, flag: Self) -> Self {
        Self(self.0 | flag.0)
    }

    #[must_use]
    pub const fn has(self, flag: Self) -> bool {
        (self.0 & flag.0) != 0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputFrame {
    pub move_x: i8,
    pub buttons: InputButtons,
    pub aim_tile: Option<(u16, u16)>,
    pub build_action: Option<BuildSelection>,
    pub draft_pick: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimEvent {
    RockShattered {
        room: RoomId,
        x: u16,
        y: u16,
        dropped: Option<ItemKind>,
    },
    CronchPressed {
        room: RoomId,
        x: u16,
        y: u16,
        shell: ShellKind,
        twin_bonus: bool,
    },
    ShellFired {
        shell: ShellKind,
        from_breech: bool,
    },
    ShellClashed {
        x: SubCoord,
        y: SubCoord,
        cp_cancelled: u8,
    },
    ShellDeflected {
        x: SubCoord,
        y: SubCoord,
        damage: u16,
        cp: u8,
    },
    RigDamaged {
        amount: u16,
        remaining_hp: u16,
    },
    RigHealed {
        amount: u16,
        new_hp: u16,
    },
    DreadnoughtDamaged {
        amount: u16,
        armor_absorbed: u16,
        remaining_hp: u16,
        remaining_armor: u16,
    },
    DreadnoughtDefeated {
        wave: NonZeroU16,
        bolts_awarded: u16,
    },
    DreadnoughtArrived {
        wave: NonZeroU16,
        kind: crate::combat::DreadnoughtKind,
    },
    SiegeBeamInterrupted {
        backlash_damage: u16,
        stun_ticks: u16,
    },
    CritterStunned {
        room: RoomId,
        id: EntityId,
        caste: crate::ecology::Caste,
    },
    CreatureChatter {
        id: EntityId,
        species: crate::ecology::Species,
        caste: crate::ecology::Caste,
        emote: crate::ecology::CreatureEmote,
        room: RoomId,
        pos: SubPos,
    },
    LeaderDisrupted {
        room: RoomId,
        caste: crate::ecology::Caste,
    },
    ItemScooped {
        room: RoomId,
        item: ItemKind,
        from_player_drop: bool,
    },
    Overclocked {
        room: RoomId,
        x: u16,
        y: u16,
        duration: u16,
    },
    MachinePlaced {
        room: RoomId,
        kind: crate::machines::MachineKind,
        x: u16,
        y: u16,
    },
    MachineDemolished {
        room: RoomId,
        kind: crate::machines::MachineKind,
        x: u16,
        y: u16,
        refund_bolts: u16,
    },
    RoomChanged {
        from: RoomId,
        to: RoomId,
    },
    DraftResolved {
        option: crate::relics::DraftOption,
    },
    RunVictoryChoice {
        wave: NonZeroU16,
    },
    RunDefeat {
        wave: NonZeroU16,
    },
}
