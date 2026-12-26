use crate::types::{ItemKind, RawKind, RoomId, SubPos};

pub const CAVERN_DIMS: GridDims = GridDims {
    width: 64,
    height: 40,
};
pub const RIG_INTERIOR_DIMS: GridDims = GridDims {
    width: 28,
    height: 18,
};
pub const COLONY_VAULT_DIMS: GridDims = GridDims {
    width: 24,
    height: 16,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridDims {
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileCoord {
    x: u16,
    y: u16,
}

impl TileCoord {
    #[must_use]
    pub const fn x(self) -> u16 {
        self.x
    }

    #[must_use]
    pub const fn y(self) -> u16 {
        self.y
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Empty,
    Bedrock,
    Loam { hp: u8 },
    Basalt { hp: u8 },
    OreSeam,
    FloraPatch,
    Scaffold,
    RigHull,
    IntakeHopper,
    FeedPipe,
    CannonBreech,
}

impl Tile {
    #[must_use]
    pub const fn is_solid(self) -> bool {
        matches!(
            self,
            Self::Bedrock
                | Self::Loam { .. }
                | Self::Basalt { .. }
                | Self::OreSeam
                | Self::FloraPatch
                | Self::RigHull
        )
    }

    #[must_use]
    pub const fn is_one_way_platform(self) -> bool {
        matches!(self, Self::Scaffold)
    }

    #[must_use]
    pub const fn drillable_raw(self) -> Option<RawKind> {
        match self {
            Self::OreSeam => Some(RawKind::Ore),
            Self::FloraPatch => Some(RawKind::Flora),
            Self::Empty
            | Self::Bedrock
            | Self::Loam { .. }
            | Self::Basalt { .. }
            | Self::Scaffold
            | Self::RigHull
            | Self::IntakeHopper
            | Self::FeedPipe
            | Self::CannonBreech => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Doorway {
    pub x: u16,
    pub y: u16,
    pub target_room: RoomId,
    pub target_x: u16,
    pub target_y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MineResult {
    NoOp,
    Damaged,
    Harvested(Option<ItemKind>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileGrid {
    width: u16,
    height: u16,
    tiles: Vec<Tile>,
}

impl TileGrid {
    #[must_use]
    pub fn new(dims: GridDims, fill: Tile) -> Self {
        let count = usize::from(dims.width).saturating_mul(usize::from(dims.height));
        Self {
            width: dims.width,
            height: dims.height,
            tiles: vec![fill; count],
        }
    }

    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u16 {
        self.height
    }

    #[must_use]
    pub const fn dims(&self) -> GridDims {
        GridDims {
            width: self.width,
            height: self.height,
        }
    }

    #[must_use]
    pub const fn coord(&self, x: u16, y: u16) -> Option<TileCoord> {
        if x < self.width && y < self.height {
            Some(TileCoord { x, y })
        } else {
            None
        }
    }

    #[must_use]
    pub fn coord_i32(&self, x: i32, y: i32) -> Option<TileCoord> {
        let ux = u16::try_from(x).ok()?;
        let uy = u16::try_from(y).ok()?;
        self.coord(ux, uy)
    }

    #[must_use]
    pub fn coord_at_sub(&self, pos: SubPos) -> Option<TileCoord> {
        self.coord_i32(pos.x.to_tile_floor(), pos.y.to_tile_floor())
    }

    fn index(&self, c: TileCoord) -> usize {
        usize::from(c.y)
            .saturating_mul(usize::from(self.width))
            .saturating_add(usize::from(c.x))
    }

    #[must_use]
    pub fn get(&self, c: TileCoord) -> Tile {
        self.tiles
            .get(self.index(c))
            .copied()
            .unwrap_or(Tile::Bedrock)
    }

    #[must_use]
    pub fn get_xy(&self, x: u16, y: u16) -> Option<Tile> {
        let c = self.coord(x, y)?;
        Some(self.get(c))
    }

    pub fn set(&mut self, c: TileCoord, tile: Tile) {
        let idx = self.index(c);
        if let Some(slot) = self.tiles.get_mut(idx) {
            *slot = tile;
        }
    }

    pub fn set_xy(&mut self, x: u16, y: u16, tile: Tile) -> bool {
        if let Some(c) = self.coord(x, y) {
            self.set(c, tile);
            true
        } else {
            false
        }
    }

    #[must_use]
    pub fn is_solid_i32(&self, x: i32, y: i32) -> bool {
        self.coord_i32(x, y).is_none_or(|c| self.get(c).is_solid())
    }

    #[must_use]
    pub fn is_platform_i32(&self, x: i32, y: i32) -> bool {
        self.coord_i32(x, y)
            .is_some_and(|c| self.get(c).is_one_way_platform())
    }

    pub fn mine_tile(&mut self, c: TileCoord) -> MineResult {
        match self.get(c) {
            Tile::Loam { hp } => {
                let next = hp.saturating_sub(1);
                if next == 0 {
                    self.set(c, Tile::Empty);
                    MineResult::Harvested(None)
                } else {
                    self.set(c, Tile::Loam { hp: next });
                    MineResult::Damaged
                }
            }
            Tile::Basalt { hp } => {
                let next = hp.saturating_sub(1);
                if next == 0 {
                    self.set(c, Tile::Empty);
                    MineResult::Harvested(None)
                } else {
                    self.set(c, Tile::Basalt { hp: next });
                    MineResult::Damaged
                }
            }
            Tile::OreSeam => MineResult::Harvested(Some(ItemKind::Raw(RawKind::Ore))),
            Tile::FloraPatch => MineResult::Harvested(Some(ItemKind::Raw(RawKind::Flora))),
            Tile::Empty
            | Tile::Bedrock
            | Tile::Scaffold
            | Tile::RigHull
            | Tile::IntakeHopper
            | Tile::FeedPipe
            | Tile::CannonBreech => MineResult::NoOp,
        }
    }
}
