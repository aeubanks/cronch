use crate::grid::{Tile, TileCoord, TileGrid};
use crate::recipes::press_recipe;
use crate::relics::{RelicKind, RelicSet};
use crate::types::{Dir, EntityId, ItemKind, RawKind, RoomId, ShellKind, SimEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MachineKind {
    Conveyor,
    PneumaticLift,
    AutoDrill,
    CronchPress,
}

impl MachineKind {
    #[must_use]
    pub const fn footprint(self) -> (u8, u8) {
        match self {
            Self::Conveyor | Self::PneumaticLift | Self::AutoDrill => (1, 1),
            Self::CronchPress => (2, 2),
        }
    }

    #[must_use]
    pub const fn bolt_cost(self) -> u16 {
        match self {
            Self::Conveyor | Self::PneumaticLift => 0,
            Self::AutoDrill => 4,
            Self::CronchPress => 6,
        }
    }

    #[must_use]
    pub const fn max_count(self) -> usize {
        match self {
            Self::Conveyor => 60,
            Self::PneumaticLift => 40,
            Self::AutoDrill => 16,
            Self::CronchPress => 12,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineWork {
    Idle,
    Drilling {
        seam: RawKind,
        ticks_remaining: u16,
    },
    Pressing {
        slot_a: RawKind,
        slot_b: RawKind,
        ticks_remaining: u16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    pub id: EntityId,
    pub kind: MachineKind,
    pub x: u16,
    pub y: u16,
    pub dir: Dir,
    pub overclock_ticks: u16,
    pub stall_ticks: u16,
    pub staged_raw: Option<RawKind>,
    pub work: MachineWork,
    pub press_completions: u32,
}

impl Machine {
    #[must_use]
    pub const fn new(id: EntityId, kind: MachineKind, x: u16, y: u16, dir: Dir) -> Self {
        Self {
            id,
            kind,
            x,
            y,
            dir,
            overclock_ticks: 0,
            stall_ticks: 0,
            staged_raw: None,
            work: MachineWork::Idle,
            press_completions: 0,
        }
    }

    #[must_use]
    pub const fn occupies(&self, x: u16, y: u16) -> bool {
        let (w, h) = self.kind.footprint();
        x >= self.x
            && x < self.x.saturating_add(w as u16)
            && y >= self.y
            && y < self.y.saturating_add(h as u16)
    }

    #[must_use]
    pub fn overlaps_rect(&self, ox: u16, oy: u16, ow: u16, oh: u16) -> bool {
        let (w, h) = self.kind.footprint();
        let mw = u16::from(w);
        let mh = u16::from(h);
        self.x < ox.saturating_add(ow)
            && ox < self.x.saturating_add(mw)
            && self.y < oy.saturating_add(oh)
            && oy < self.y.saturating_add(mh)
    }

    #[must_use]
    pub fn is_orthogonally_adjacent(&self, other: &Self) -> bool {
        let (w1, h1) = self.kind.footprint();
        let (w2, h2) = other.kind.footprint();
        let x1_end = self.x.saturating_add(u16::from(w1));
        let y1_end = self.y.saturating_add(u16::from(h1));
        let x2_end = other.x.saturating_add(u16::from(w2));
        let y2_end = other.y.saturating_add(u16::from(h2));

        let x_overlap = self.x < x2_end && other.x < x1_end;
        let y_overlap = self.y < y2_end && other.y < y1_end;
        let x_touch = x1_end == other.x || x2_end == self.x;
        let y_touch = y1_end == other.y || y2_end == self.y;

        (x_touch && y_overlap) || (y_touch && x_overlap)
    }

    #[must_use]
    pub fn adjacent_seam(&self, grid: &TileGrid) -> Option<RawKind> {
        let neighbors = [
            (i32::from(self.x) - 1, i32::from(self.y)),
            (i32::from(self.x) + 1, i32::from(self.y)),
            (i32::from(self.x), i32::from(self.y) - 1),
            (i32::from(self.x), i32::from(self.y) + 1),
        ];
        for (nx, ny) in neighbors {
            if let Some(c) = grid.coord_i32(nx, ny)
                && let Some(raw) = grid.get(c).drillable_raw()
            {
                return Some(raw);
            }
        }
        None
    }

    #[must_use]
    pub const fn can_ingest_raw(&self) -> bool {
        matches!(self.kind, MachineKind::CronchPress) && matches!(self.work, MachineWork::Idle)
    }

    pub fn ingest_raw(&mut self, raw: RawKind, relics: RelicSet) -> bool {
        if !self.can_ingest_raw() {
            return false;
        }
        if let Some(first) = self.staged_raw.take() {
            let ticks = relics.press_cycle_ticks(self.overclock_ticks > 0);
            self.work = MachineWork::Pressing {
                slot_a: first,
                slot_b: raw,
                ticks_remaining: ticks,
            };
        } else {
            self.staged_raw = Some(raw);
        }
        true
    }

    #[must_use]
    pub fn safe_eject_tile(&self, grid: &TileGrid) -> (u16, u16, Option<Dir>) {
        let (w, h) = self.kind.footprint();
        let x0 = i32::from(self.x);
        let y0 = i32::from(self.y);
        let w_i32 = i32::from(w);
        let h_i32 = i32::from(h);
        let right_x = x0.saturating_add(w_i32);
        let left_x = x0.saturating_sub(1);
        let (primary_x, opposite_x) = match self.dir {
            Dir::Right => (right_x, left_x),
            Dir::Left => (left_x, right_x),
        };
        let candidates = [
            (primary_x, y0, Some(self.dir)),
            (opposite_x, y0, Some(self.dir.flip())),
            (x0, y0.saturating_add(h_i32), None),
        ];
        for (cx, cy, dir) in candidates {
            if let Some(coord) = grid.coord_i32(cx, cy)
                && !grid.get(coord).is_solid()
            {
                return (coord.x(), coord.y(), dir);
            }
        }
        (self.x, self.y, None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    OutOfBounds,
    BlockedByTile,
    OverlapsMachine,
    InsufficientBolts,
    CapReached,
    NeedsAdjacentSeam,
    ForbiddenInRoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DemolishResult {
    pub kind: MachineKind,
    pub x: u16,
    pub y: u16,
    pub refund_bolts: u16,
    pub popped_items: [Option<ItemKind>; 2],
}

pub fn validate_placement(
    room: RoomId,
    grid: &TileGrid,
    machines: &[Machine],
    kind: MachineKind,
    origin: TileCoord,
    bolts: u16,
) -> Result<(), PlacementError> {
    if room == RoomId::ColonyVault {
        return Err(PlacementError::ForbiddenInRoom);
    }

    let (w, h) = kind.footprint();
    let w16 = u16::from(w);
    let h16 = u16::from(h);
    let end_x = origin.x().saturating_add(w16);
    let end_y = origin.y().saturating_add(h16);

    if end_x > grid.width() || end_y > grid.height() {
        return Err(PlacementError::OutOfBounds);
    }

    if room == RoomId::CavernWorld && end_x > 42 {
        return Err(PlacementError::BlockedByTile);
    }

    for dy in 0..h16 {
        for dx in 0..w16 {
            let Some(c) = grid.coord(origin.x().saturating_add(dx), origin.y().saturating_add(dy))
            else {
                return Err(PlacementError::OutOfBounds);
            };
            if grid.get(c) != Tile::Empty {
                return Err(PlacementError::BlockedByTile);
            }
        }
    }

    for m in machines {
        if m.overlaps_rect(origin.x(), origin.y(), w16, h16) {
            return Err(PlacementError::OverlapsMachine);
        }
    }

    let existing_count = machines.iter().filter(|m| m.kind == kind).count();
    if existing_count >= kind.max_count() {
        return Err(PlacementError::CapReached);
    }

    if bolts < kind.bolt_cost() {
        return Err(PlacementError::InsufficientBolts);
    }

    if kind == MachineKind::AutoDrill {
        let probe = Machine::new(EntityId(0), kind, origin.x(), origin.y(), Dir::Right);
        if probe.adjacent_seam(grid).is_none() {
            return Err(PlacementError::NeedsAdjacentSeam);
        }
    }

    Ok(())
}

pub fn demolish_at(machines: &mut Vec<Machine>, x: u16, y: u16) -> Option<DemolishResult> {
    let idx = machines.iter().position(|m| m.occupies(x, y))?;
    let removed = machines.remove(idx);
    let popped_items = match removed.work {
        MachineWork::Pressing { slot_a, slot_b, .. } => {
            [Some(ItemKind::Raw(slot_a)), Some(ItemKind::Raw(slot_b))]
        }
        MachineWork::Idle | MachineWork::Drilling { .. } => {
            [removed.staged_raw.map(ItemKind::Raw), None]
        }
    };
    Some(DemolishResult {
        kind: removed.kind,
        x: removed.x,
        y: removed.y,
        refund_bolts: removed.kind.bolt_cost(),
        popped_items,
    })
}

pub fn slap_machine(
    machines: &mut [Machine],
    idx: usize,
    relics: RelicSet,
) -> Vec<(u16, u16, u16)> {
    let Some(target) = machines.get_mut(idx) else {
        return Vec::new();
    };
    match target.kind {
        MachineKind::Conveyor | MachineKind::PneumaticLift => {
            target.dir = target.dir.flip();
            Vec::new()
        }
        MachineKind::AutoDrill | MachineKind::CronchPress => {
            let duration = relics.overclock_duration_ticks();
            let mut overclocked_positions = Vec::new();
            let mut queue = Vec::new();
            let mut visited = vec![false; machines.len()];

            if let Some(slot) = visited.get_mut(idx) {
                *slot = true;
                queue.push(idx);
            }

            let mut head = 0usize;
            while let Some(&cur_idx) = queue.get(head) {
                head += 1;
                let Some(cur_copy) = machines.get(cur_idx).copied() else {
                    continue;
                };
                if let Some(m) = machines.get_mut(cur_idx) {
                    m.overclock_ticks = duration;
                    m.stall_ticks = 0;
                    overclocked_positions.push((m.x, m.y, duration));
                }

                if relics.has(RelicKind::ChainOverclock) {
                    for next_idx in 0..machines.len() {
                        if visited.get(next_idx).copied().unwrap_or(true) {
                            continue;
                        }
                        if let Some(candidate) = machines.get(next_idx) {
                            let is_work_machine = matches!(
                                candidate.kind,
                                MachineKind::AutoDrill | MachineKind::CronchPress
                            );
                            if is_work_machine && cur_copy.is_orthogonally_adjacent(candidate) {
                                if let Some(slot) = visited.get_mut(next_idx) {
                                    *slot = true;
                                }
                                queue.push(next_idx);
                            }
                        }
                    }
                }
            }
            overclocked_positions
        }
    }
}

pub fn tamper_machine(machine: &mut Machine) {
    match machine.kind {
        MachineKind::Conveyor | MachineKind::PneumaticLift => {
            machine.dir = machine.dir.flip();
        }
        MachineKind::AutoDrill | MachineKind::CronchPress => {
            machine.stall_ticks = 180;
            machine.overclock_ticks = 0;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MachineSpawn {
    pub item: ItemKind,
    pub x: u16,
    pub y: u16,
    pub dir: Option<Dir>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineTickSummary {
    pub spawns: Vec<MachineSpawn>,
    pub bonus_bolts: u16,
    pub rig_heal_bonus: u16,
}

pub fn tick_machines(
    room: RoomId,
    grid: &TileGrid,
    machines: &mut [Machine],
    relics: RelicSet,
    events: &mut Vec<SimEvent>,
) -> MachineTickSummary {
    let mut summary = MachineTickSummary::default();

    for m in machines.iter_mut() {
        m.overclock_ticks = m.overclock_ticks.saturating_sub(1);
        if m.stall_ticks > 0 {
            m.stall_ticks = m.stall_ticks.saturating_sub(1);
            continue;
        }

        let is_overclocked = m.overclock_ticks > 0;

        match m.kind {
            MachineKind::AutoDrill => {
                tick_auto_drill(m, grid, relics, is_overclocked, &mut summary);
            }
            MachineKind::CronchPress => {
                tick_cronch_press(room, grid, m, relics, is_overclocked, &mut summary, events);
            }
            MachineKind::Conveyor | MachineKind::PneumaticLift => {}
        }
    }

    summary
}

fn tick_auto_drill(
    m: &mut Machine,
    grid: &TileGrid,
    relics: RelicSet,
    is_overclocked: bool,
    summary: &mut MachineTickSummary,
) {
    match m.work {
        MachineWork::Idle => {
            if let Some(seam) = m.adjacent_seam(grid) {
                let cycle = relics.drill_cycle_ticks(is_overclocked);
                m.work = MachineWork::Drilling {
                    seam,
                    ticks_remaining: cycle.saturating_sub(1),
                };
            }
        }
        MachineWork::Drilling {
            seam,
            mut ticks_remaining,
        } => {
            if is_overclocked {
                let cap = relics.drill_cycle_ticks(true);
                if ticks_remaining > cap {
                    ticks_remaining = cap;
                }
            }
            if ticks_remaining <= 1 {
                let (ex, ey, eject_dir) = m.safe_eject_tile(grid);
                summary.spawns.push(MachineSpawn {
                    item: ItemKind::Raw(seam),
                    x: ex,
                    y: ey,
                    dir: eject_dir,
                });
                if relics.has(RelicKind::FrackingDrills) {
                    summary.bonus_bolts = summary.bonus_bolts.saturating_add(1);
                }
                m.work = MachineWork::Idle;
            } else {
                m.work = MachineWork::Drilling {
                    seam,
                    ticks_remaining: ticks_remaining - 1,
                };
            }
        }
        MachineWork::Pressing { .. } => {
            m.work = MachineWork::Idle;
        }
    }
}

fn tick_cronch_press(
    room: RoomId,
    grid: &TileGrid,
    m: &mut Machine,
    relics: RelicSet,
    is_overclocked: bool,
    summary: &mut MachineTickSummary,
    events: &mut Vec<SimEvent>,
) {
    if let MachineWork::Pressing {
        slot_a,
        slot_b,
        mut ticks_remaining,
    } = m.work
    {
        if is_overclocked {
            let cap = relics.press_cycle_ticks(true);
            if ticks_remaining > cap {
                ticks_remaining = cap;
            }
        }
        if ticks_remaining <= 1 {
            let shell: ShellKind = press_recipe(slot_a, slot_b);
            m.press_completions = m.press_completions.saturating_add(1);
            let twin_bonus =
                relics.has(RelicKind::TwinStamp) && m.press_completions.is_multiple_of(2);
            let (ex, ey, eject_dir) = m.safe_eject_tile(grid);
            summary.spawns.push(MachineSpawn {
                item: ItemKind::Shell(shell),
                x: ex,
                y: ey,
                dir: eject_dir,
            });
            if twin_bonus {
                summary.spawns.push(MachineSpawn {
                    item: ItemKind::Shell(shell),
                    x: ex,
                    y: ey,
                    dir: eject_dir,
                });
            }
            if relics.has(RelicKind::VampiricPress)
                && (slot_a == RawKind::Critter || slot_b == RawKind::Critter)
            {
                summary.rig_heal_bonus = summary.rig_heal_bonus.saturating_add(10);
            }
            events.push(SimEvent::CronchPressed {
                room,
                x: m.x,
                y: m.y,
                shell,
                twin_bonus,
            });
            m.work = MachineWork::Idle;
        } else {
            m.work = MachineWork::Pressing {
                slot_a,
                slot_b,
                ticks_remaining: ticks_remaining - 1,
            };
        }
    }
}
