use core::num::NonZeroU16;

use crate::combat::{
    BattleRigState, BoardingPayload, CHASM_MAX_X, CHASM_MIN_X, CannonOrder, DreadnoughtState,
    FlightMode, Projectile, ProjectileOwner, RIG_MUZZLE_POS, WAVE_TRANSITION_TICKS,
    advance_projectile_motion, apply_dreadnought_damage, dreadnought_defeat_bolts,
    fire_player_shell, resolve_clashes, spawn_dreadnought, split_flak_projectiles,
    tick_dreadnought,
};
use crate::ecology::{
    BURROW_RESPAWN_TICKS, Caste, Critter, CritterBehavior, CritterBurrow, EcologyContext,
    EcologyItemSnapshot, STUN_DURATION_TICKS, Species, stun_critter, tick_ecology,
    trigger_morale_shatter,
};
use crate::grid::{
    CAVERN_DIMS, COLONY_VAULT_DIMS, Doorway, MineResult, RIG_INTERIOR_DIMS, Tile, TileGrid,
};
use crate::machines::{
    Machine, MachineKind, demolish_at, slap_machine, tick_machines, validate_placement,
};
use crate::recipes::{breech_shell_for_item, press_ingredient_for_item};
use crate::relics::{
    DraftOption, RelicKind, RelicSet, SALVAGE_CACHE_BOLTS, SALVAGE_CACHE_HEAL, roll_draft_offers,
};
use crate::types::{
    BASE_RIG_MAX_HP, BuildSelection, CavernArchetype, Dir, EntityId, GRAVITY_SUB, InputButtons,
    InputFrame, ItemKind, RawKind, RoomId, ShellKind, SimEvent, SubCoord, SubPos, SubVel, TILE_SUB,
    TickRng, nz_u16,
};

pub const COYOTE_TICKS: u8 = 7;
pub const JUMP_BUFFER_TICKS: u8 = 7;
pub const PLAYER_JUMP_VY: i32 = 76;
pub const PLAYER_JUMP_CUT_VY: i32 = 24;
pub const ACTION_REACH_TILES: i32 = 4;
pub const BUILD_REACH_TILES: i32 = 6;
pub const LAUNCH_SWEET_MIN: u8 = 33;
pub const LAUNCH_SWEET_MAX: u8 = 42;
pub const PICKUP_LOCK_TICKS: u8 = 21;
pub const DOOR_COOLDOWN_TICKS: u8 = 10;
pub const STARTING_BOLTS: u16 = 10;
pub const SPECIALIST_RESPAWN_TICKS: u16 = 1800;

#[must_use]
pub const fn within_tile_reach(
    origin: SubPos,
    target_x: u16,
    target_y: u16,
    max_tiles: i32,
) -> bool {
    let px = origin.x.to_tile_floor();
    let py = origin.y.to_tile_floor();
    let dx = (target_x as i32).saturating_sub(px).saturating_abs();
    let dy = (target_y as i32).saturating_sub(py).saturating_abs();
    dx <= max_tiles && dy <= max_tiles
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPhase {
    SalvageDraft {
        next_wave: NonZeroU16,
        offers: [DraftOption; 3],
    },
    ActiveCombat,
    WaveTransition {
        ticks_remaining: NonZeroU16,
        next_wave: NonZeroU16,
    },
    VictoryChoice,
    Defeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LooseItem {
    pub id: EntityId,
    pub kind: ItemKind,
    pub pos: SubPos,
    pub vel: SubVel,
    pub pickup_lock_ticks: u8,
    pub on_ground: bool,
    pub player_dropped: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeadStack {
    slots: [Option<ItemKind>; 4],
    len: u8,
}

impl HeadStack {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [None; 4],
            len: 0,
        }
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push(&mut self, item: ItemKind, cap: usize) -> bool {
        let limit = cap.min(self.slots.len());
        let idx = self.len();
        if idx >= limit {
            return false;
        }
        if let Some(slot) = self.slots.get_mut(idx) {
            *slot = Some(item);
            self.len = self.len.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn pop(&mut self) -> Option<ItemKind> {
        let new_len = self.len.checked_sub(1)?;
        self.len = new_len;
        self.slots
            .get_mut(usize::from(new_len))
            .and_then(Option::take)
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<ItemKind> {
        if index >= self.len() {
            return None;
        }
        self.slots.get(index).copied().flatten()
    }

    pub fn iter(&self) -> impl Iterator<Item = ItemKind> + '_ {
        self.slots.iter().take(self.len()).copied().flatten()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    pub pos: SubPos,
    pub vel: SubVel,
    pub facing: Dir,
    pub on_ground: bool,
    pub coyote_ticks: u8,
    pub jump_buffer_ticks: u8,
    pub drop_through_ticks: u8,
    pub launch_charge_ticks: u8,
    pub launch_dash_ticks: u8,
    pub launch_sweet_spot: bool,
    pub daze_ticks: u8,
    pub belt_heat_ticks: u8,
    pub door_cooldown: u8,
    pub head_stack: HeadStack,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomOutbox {
    pub pipe_to_rig_interior: Vec<RawKind>,
    pub cannon_orders: Vec<CannonOrder>,
    pub bonus_bolts: u16,
    pub rig_heal_bonus: u16,
    pub rig_chip_damage: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomState {
    pub id: RoomId,
    pub grid: TileGrid,
    pub doorways: Vec<Doorway>,
    pub machines: Vec<Machine>,
    pub loose_items: Vec<LooseItem>,
    pub critters: Vec<Critter>,
    pub burrows: Vec<CritterBurrow>,
    pub goblin_hoard_pos: Option<SubPos>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimWorld {
    pub seed: u64,
    pub tick: u64,
    pub archetype: CavernArchetype,
    pub phase: RunPhase,
    pub active_room: RoomId,
    pub rooms: [RoomState; 3],
    pub player: PlayerState,
    pub rig: BattleRigState,
    pub dreadnought: DreadnoughtState,
    pub projectiles: Vec<Projectile>,
    pub bolts: u16,
    pub relics: RelicSet,
    pub rng: TickRng,
    pub events: Vec<SimEvent>,
    specialist_respawn_timer: u16,
    next_entity_id: u32,
}

impl SimWorld {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut rng = TickRng::new(seed);
        let archetype = CavernArchetype::from_seed(seed);
        let mut next_entity_id = 1u32;

        let cavern = build_cavern_room(archetype, &mut rng, &mut next_entity_id);
        let rig_interior = build_rig_interior_room(&mut next_entity_id);
        let colony_vault = build_colony_vault_room(&mut next_entity_id);

        let dreadnought = spawn_dreadnought(nz_u16::<1>(), &mut rng);
        let offers = roll_draft_offers(RelicSet::empty(), &mut rng);

        let player = PlayerState {
            pos: SubPos {
                x: SubCoord(24 * TILE_SUB + TILE_SUB / 2),
                y: SubCoord::from_tiles(19),
            },
            vel: SubVel { vx: 0, vy: 0 },
            facing: Dir::Right,
            on_ground: true,
            coyote_ticks: COYOTE_TICKS,
            jump_buffer_ticks: 0,
            drop_through_ticks: 0,
            launch_charge_ticks: 0,
            launch_dash_ticks: 0,
            launch_sweet_spot: false,
            daze_ticks: 0,
            belt_heat_ticks: 0,
            door_cooldown: 0,
            head_stack: HeadStack::new(),
        };

        Self {
            seed,
            tick: 0,
            archetype,
            phase: RunPhase::SalvageDraft {
                next_wave: nz_u16::<1>(),
                offers,
            },
            active_room: RoomId::CavernWorld,
            rooms: [cavern, rig_interior, colony_vault],
            player,
            rig: BattleRigState {
                hp: BASE_RIG_MAX_HP.get(),
            },
            dreadnought,
            projectiles: Vec::new(),
            bolts: STARTING_BOLTS,
            relics: RelicSet::empty(),
            rng,
            events: Vec::new(),
            specialist_respawn_timer: SPECIALIST_RESPAWN_TICKS,
            next_entity_id,
        }
    }

    #[must_use]
    pub const fn effective_rig_max_hp(&self) -> NonZeroU16 {
        self.relics.effective_rig_max_hp()
    }

    #[must_use]
    pub const fn head_stack_cap(&self) -> usize {
        self.relics.head_stack_cap()
    }

    #[must_use]
    pub const fn room(&self, id: RoomId) -> &RoomState {
        &self.rooms[id.index()]
    }

    #[must_use]
    pub const fn active_room_state(&self) -> &RoomState {
        self.room(self.active_room)
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        core::mem::take(&mut self.events)
    }

    pub fn alloc_id(&mut self) -> EntityId {
        let id = EntityId(self.next_entity_id);
        self.next_entity_id = self.next_entity_id.saturating_add(1);
        id
    }

    pub fn step(&mut self, input: InputFrame) {
        self.events.clear();

        if !self.handle_phase_gate(input) {
            return;
        }

        self.tick = self.tick.saturating_add(1);
        let mut outbox = RoomOutbox::default();

        self.step_player(input, &mut outbox);
        self.tick_all_rooms(&mut outbox);
        self.tick_specialist_respawn();
        self.flush_outbox(outbox);
        self.step_combat_and_waves();
    }

    fn handle_phase_gate(&mut self, input: InputFrame) -> bool {
        match self.phase {
            RunPhase::SalvageDraft { next_wave, offers } => {
                let Some(pick) = input.draft_pick else {
                    return false;
                };
                let Some(&chosen) = offers.get(usize::from(pick)) else {
                    return false;
                };
                self.apply_draft_option(chosen);
                if next_wave.get() > 1 {
                    self.dreadnought = spawn_dreadnought(next_wave, &mut self.rng);
                }
                self.phase = RunPhase::ActiveCombat;
                self.events.push(SimEvent::DraftResolved { option: chosen });
                self.events.push(SimEvent::DreadnoughtArrived {
                    wave: self.dreadnought.wave,
                    kind: self.dreadnought.kind,
                });
                true
            }
            RunPhase::VictoryChoice => {
                if input.buttons.has(InputButtons::CONTINUE_ENDLESS) {
                    let offers = roll_draft_offers(self.relics, &mut self.rng);
                    self.phase = RunPhase::SalvageDraft {
                        next_wave: nz_u16::<4>(),
                        offers,
                    };
                }
                false
            }
            RunPhase::Defeat => false,
            RunPhase::ActiveCombat | RunPhase::WaveTransition { .. } => true,
        }
    }

    fn apply_draft_option(&mut self, option: DraftOption) {
        match option {
            DraftOption::Relic(relic) => {
                self.relics.insert(relic);
                let cap = self.effective_rig_max_hp().get();
                if self.rig.hp > cap {
                    self.rig.hp = cap;
                }
            }
            DraftOption::SalvageCache => {
                self.bolts = self.bolts.saturating_add(SALVAGE_CACHE_BOLTS);
                self.heal_rig(SALVAGE_CACHE_HEAL);
            }
        }
    }

    fn heal_rig(&mut self, amount: u16) {
        if amount == 0 {
            return;
        }
        let cap = self.effective_rig_max_hp().get();
        let before = self.rig.hp;
        self.rig.hp = self.rig.hp.saturating_add(amount).min(cap);
        let healed = self.rig.hp.saturating_sub(before);
        if healed > 0 {
            self.events.push(SimEvent::RigHealed {
                amount: healed,
                new_hp: self.rig.hp,
            });
        }
    }

    fn step_player(&mut self, input: InputFrame, outbox: &mut RoomOutbox) {
        self.player.door_cooldown = self.player.door_cooldown.saturating_sub(1);
        self.player.drop_through_ticks = self.player.drop_through_ticks.saturating_sub(1);
        self.player.daze_ticks = self.player.daze_ticks.saturating_sub(1);

        if input.buttons.has(InputButtons::ENTER_DOOR_PRESSED) && self.try_enter_doorway() {
            return;
        }

        self.step_player_movement(input);
        self.step_player_actions(input, outbox);
    }

    fn try_enter_doorway(&mut self) -> bool {
        if self.player.door_cooldown > 0 {
            return false;
        }
        let room_idx = self.active_room.index();
        let ppos = self.player.pos;
        let door = self.rooms[room_idx]
            .doorways
            .iter()
            .copied()
            .find(|d| ppos.manhattan_dist(SubPos::tile_floor_origin(d.x, d.y)) <= TILE_SUB);

        let Some(d) = door else {
            return false;
        };
        let from = self.active_room;
        self.active_room = d.target_room;
        self.player.pos = SubPos::tile_floor_origin(d.target_x, d.target_y);
        self.player.vel = SubVel { vx: 0, vy: 0 };
        self.player.door_cooldown = DOOR_COOLDOWN_TICKS;
        self.events.push(SimEvent::RoomChanged {
            from,
            to: d.target_room,
        });
        true
    }

    fn step_player_movement(&mut self, input: InputFrame) {
        self.apply_player_horizontal_and_launch(input);
        let room_idx = self.active_room.index();
        let on_lift = machine_at_sub(
            &self.rooms[room_idx].machines,
            self.player.pos,
            MachineKind::PneumaticLift,
        );

        if input.buttons.has(InputButtons::JUMP_PRESSED) {
            if input.buttons.has(InputButtons::HOLD_DOWN) {
                self.player.drop_through_ticks = 10;
            } else {
                self.player.jump_buffer_ticks = JUMP_BUFFER_TICKS;
            }
        } else {
            self.player.jump_buffer_ticks = self.player.jump_buffer_ticks.saturating_sub(1);
        }

        if self.player.on_ground {
            self.player.coyote_ticks = COYOTE_TICKS;
        } else {
            self.player.coyote_ticks = self.player.coyote_ticks.saturating_sub(1);
        }

        if self.player.jump_buffer_ticks > 0 && self.player.coyote_ticks > 0 {
            self.player.vel.vy = PLAYER_JUMP_VY;
            self.player.on_ground = false;
            self.player.coyote_ticks = 0;
            self.player.jump_buffer_ticks = 0;
        }

        if !input.buttons.has(InputButtons::JUMP_HELD)
            && self.player.vel.vy > PLAYER_JUMP_CUT_VY
            && self.player.launch_dash_ticks == 0
        {
            self.player.vel.vy = PLAYER_JUMP_CUT_VY;
        }

        if let Some(lift_dir) = on_lift
            && !input.buttons.has(InputButtons::HOLD_DOWN)
        {
            self.player.vel.vy = self.relics.lift_speed_sub();
            let tx = self.player.pos.x.to_tile_floor();
            let ty = self.player.pos.y.to_tile_floor();
            let lift_above = u16::try_from(tx)
                .ok()
                .zip(u16::try_from(ty + 1).ok())
                .is_some_and(|(ux, uy)| {
                    self.rooms[room_idx]
                        .machines
                        .iter()
                        .any(|m| m.kind == MachineKind::PneumaticLift && m.occupies(ux, uy))
                });
            if !lift_above {
                self.player.vel.vx = self
                    .player
                    .vel
                    .vx
                    .saturating_add(lift_dir.sign().saturating_mul(16));
            }
        } else if self.player.launch_dash_ticks == 0 {
            self.player.vel.vy = self.player.vel.vy.saturating_sub(GRAVITY_SUB).max(-72);
        }

        integrate_player_physics(&self.rooms[room_idx].grid, &mut self.player);

        if self.active_room == RoomId::CavernWorld
            && self.player.pos.x.0 >= CHASM_MIN_X
            && self.player.pos.x.0 < CHASM_MAX_X
            && self.player.pos.y.0 < 2 * TILE_SUB
        {
            self.player.pos = SubPos::tile_floor_origin(35, 26);
            self.player.vel = SubVel { vx: 0, vy: 24 };
            self.player.on_ground = false;
            self.player.daze_ticks = 30;
        }
    }

    fn apply_player_horizontal_and_launch(&mut self, input: InputFrame) {
        if input.move_x < 0 {
            self.player.facing = Dir::Left;
        } else if input.move_x > 0 {
            self.player.facing = Dir::Right;
        }

        if input.buttons.has(InputButtons::LAUNCH_HELD) {
            self.player.launch_charge_ticks =
                self.player.launch_charge_ticks.saturating_add(1).min(60);
        } else if input.buttons.has(InputButtons::LAUNCH_RELEASED)
            && self.player.launch_charge_ticks > 0
        {
            let charge = self.player.launch_charge_ticks;
            let sweet = (LAUNCH_SWEET_MIN..=LAUNCH_SWEET_MAX).contains(&charge);
            let speed = if sweet { 56 } else { 38 };
            self.player.launch_dash_ticks = 18;
            self.player.launch_sweet_spot = sweet;
            self.player.launch_charge_ticks = 0;
            self.player.vel.vx = self.player.facing.sign().saturating_mul(speed);
            self.player.vel.vy = if sweet { 16 } else { 8 };
        }

        if self.player.launch_dash_ticks > 0 {
            self.player.launch_dash_ticks -= 1;
            if self.player.launch_dash_ticks == 0 {
                self.player.launch_sweet_spot = false;
            }
        } else {
            let base_speed = if self.player.daze_ticks > 0 { 10 } else { 24 };
            let target_vx = i32::from(input.move_x.clamp(-1, 1)).saturating_mul(base_speed);
            self.player.vel.vx = target_vx;
        }

        let room_idx = self.active_room.index();
        let on_conveyor = machine_at_sub(
            &self.rooms[room_idx].machines,
            self.player.pos,
            MachineKind::Conveyor,
        );

        if let Some(conv_dir) = on_conveyor {
            self.player.vel.vx = self.player.vel.vx.saturating_add(
                conv_dir
                    .sign()
                    .saturating_mul(self.relics.conveyor_speed_sub()),
            );
            if self.relics.has(RelicKind::CrackedMagmaBelts) {
                self.player.belt_heat_ticks = self.player.belt_heat_ticks.saturating_add(1);
                if self.player.belt_heat_ticks >= 45 {
                    self.player.daze_ticks = 60;
                    self.player.belt_heat_ticks = 0;
                }
            }
        } else {
            self.player.belt_heat_ticks = self.player.belt_heat_ticks.saturating_sub(2);
        }
    }

    fn step_player_actions(&mut self, input: InputFrame, outbox: &mut RoomOutbox) {
        if input.buttons.has(InputButtons::CHOMP_PRESSED) {
            self.perform_chomp(input.aim_tile);
        }
        if input.buttons.has(InputButtons::SLURP_PRESSED) {
            self.perform_slurp();
        }
        if input.buttons.has(InputButtons::THROW_PRESSED) {
            if self.player.head_stack.is_empty() {
                self.perform_slurp();
            } else {
                self.perform_throw(input.aim_tile, outbox);
            }
        }
        if let Some(action) = input.build_action {
            self.perform_build_action(action, input.aim_tile);
        }
        self.perform_auto_pickup();
    }

    fn perform_chomp(&mut self, aim_tile: Option<(u16, u16)>) {
        let room_idx = self.active_room.index();
        let room_id = self.active_room;
        let Some((target_x, target_y)) =
            resolve_action_tile(&self.player, aim_tile, ACTION_REACH_TILES)
        else {
            return;
        };

        if let Some(m_idx) = self.rooms[room_idx]
            .machines
            .iter()
            .position(|m| m.occupies(target_x, target_y))
        {
            let overclocked = slap_machine(&mut self.rooms[room_idx].machines, m_idx, self.relics);
            for (mx, my, duration) in overclocked {
                self.events.push(SimEvent::Overclocked {
                    room: room_id,
                    x: mx,
                    y: my,
                    duration,
                });
            }
            return;
        }

        let target_pos = SubPos::tile_center(target_x, target_y);
        if let Some((c_idx, _)) = self.rooms[room_idx]
            .critters
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                !c.is_stunned()
                    && (c.pos.manhattan_dist(target_pos) <= 2 * TILE_SUB
                        || c.pos.manhattan_dist(self.player.pos) <= 2 * TILE_SUB)
            })
            .min_by_key(|(_, c)| c.pos.manhattan_dist(target_pos))
        {
            stun_critter(
                &mut self.rooms[room_idx].critters,
                c_idx,
                room_id,
                &mut self.rng,
                &mut self.events,
            );
            return;
        }

        if let Some(coord) = self.rooms[room_idx].grid.coord(target_x, target_y)
            && let MineResult::Harvested(dropped) = self.rooms[room_idx].grid.mine_tile(coord)
        {
            if let Some(item_kind) = dropped {
                let (drop_x, drop_y) = if self.rooms[room_idx].grid.get(coord).is_solid() {
                    nearest_open_drop_tile(
                        &self.rooms[room_idx].grid,
                        target_x,
                        target_y,
                        self.player.pos,
                    )
                } else {
                    (target_x, target_y)
                };
                let id = self.alloc_id();
                self.rooms[room_idx].loose_items.push(LooseItem {
                    id,
                    kind: item_kind,
                    pos: SubPos::tile_center(drop_x, drop_y),
                    vel: SubVel { vx: 0, vy: 12 },
                    pickup_lock_ticks: 0,
                    on_ground: false,
                    player_dropped: false,
                });
            }
            self.events.push(SimEvent::RockShattered {
                room: room_id,
                x: target_x,
                y: target_y,
                dropped,
            });
        }
    }

    fn perform_slurp(&mut self) {
        let cap = self.head_stack_cap();
        let radius = self.relics.slurp_radius_sub();
        let room_idx = self.active_room.index();
        let room_id = self.active_room;
        let ppos = self.player.pos;

        while self.player.head_stack.len() < cap {
            if let Some(item_idx) = self.rooms[room_idx]
                .loose_items
                .iter()
                .position(|it| it.pos.manhattan_dist(ppos) <= radius)
            {
                let removed = self.rooms[room_idx].loose_items.remove(item_idx);
                if self.player.head_stack.push(removed.kind, cap) {
                    self.events.push(SimEvent::ItemScooped {
                        room: room_id,
                        item: removed.kind,
                        from_player_drop: removed.player_dropped,
                    });
                }
                continue;
            }

            if let Some(c_idx) = self.rooms[room_idx]
                .critters
                .iter()
                .position(|c| c.is_capturable() && c.pos.manhattan_dist(ppos) <= radius)
            {
                let removed = self.rooms[room_idx].critters.remove(c_idx);
                if removed.caste == Caste::GoblinWarchief && !removed.is_stunned() {
                    trigger_morale_shatter(
                        &mut self.rooms[room_idx].critters,
                        removed.pos,
                        room_id,
                        &mut self.rng,
                        &mut self.events,
                    );
                }
                let item = ItemKind::Raw(RawKind::Critter);
                if self.player.head_stack.push(item, cap) {
                    self.events.push(SimEvent::ItemScooped {
                        room: room_id,
                        item,
                        from_player_drop: false,
                    });
                }
                continue;
            }
            break;
        }
    }

    fn perform_throw(&mut self, aim_tile: Option<(u16, u16)>, outbox: &mut RoomOutbox) {
        let Some(item) = self.player.head_stack.pop() else {
            return;
        };
        let room_idx = self.active_room.index();
        let ppos = self.player.pos;

        if let Some((ax, ay)) = resolve_action_tile(&self.player, aim_tile, ACTION_REACH_TILES) {
            let aim_pos = SubPos::tile_center(ax, ay);

            if let Some(raw) = press_ingredient_for_item(item)
                && let Some(press) = self.rooms[room_idx].machines.iter_mut().find(|m| {
                    let press_center = SubPos {
                        x: SubCoord(
                            i32::from(m.x)
                                .saturating_mul(TILE_SUB)
                                .saturating_add(TILE_SUB),
                        ),
                        y: SubCoord(
                            i32::from(m.y)
                                .saturating_mul(TILE_SUB)
                                .saturating_add(TILE_SUB),
                        ),
                    };
                    m.can_ingest_raw() && press_center.manhattan_dist(aim_pos) <= 2 * TILE_SUB
                })
                && press.ingest_raw(raw, self.relics)
            {
                return;
            }

            if let Some(tile) = find_nearby_deposit_tile(&self.rooms[room_idx].grid, aim_pos) {
                match tile {
                    Tile::IntakeHopper => {
                        route_intake_hopper(item, outbox);
                        return;
                    }
                    Tile::CannonBreech => {
                        outbox.cannon_orders.push(CannonOrder {
                            shell: breech_shell_for_item(item),
                            from_breech: true,
                        });
                        return;
                    }
                    Tile::Empty
                    | Tile::Bedrock
                    | Tile::Loam { .. }
                    | Tile::Basalt { .. }
                    | Tile::OreSeam
                    | Tile::FloraPatch
                    | Tile::Scaffold
                    | Tile::RigHull
                    | Tile::FeedPipe => {}
                }
            }
        }

        let throw_dir = if let Some((ax, _)) = aim_tile {
            match i32::from(ax).cmp(&ppos.x.to_tile_floor()) {
                core::cmp::Ordering::Less => Dir::Left,
                core::cmp::Ordering::Greater => Dir::Right,
                core::cmp::Ordering::Equal => self.player.facing,
            }
        } else {
            self.player.facing
        };

        let id = self.alloc_id();
        self.rooms[room_idx].loose_items.push(LooseItem {
            id,
            kind: item,
            pos: SubPos {
                x: SubCoord(ppos.x.0.saturating_add(throw_dir.sign() * 96)),
                y: SubCoord(ppos.y.0.saturating_add(TILE_SUB / 2)),
            },
            vel: SubVel {
                vx: throw_dir.sign().saturating_mul(24),
                vy: 24,
            },
            pickup_lock_ticks: PICKUP_LOCK_TICKS,
            on_ground: false,
            player_dropped: true,
        });
    }

    fn perform_build_action(&mut self, action: BuildSelection, aim_tile: Option<(u16, u16)>) {
        let room_idx = self.active_room.index();
        let room_id = self.active_room;
        let Some((tx, ty)) = resolve_action_tile(&self.player, aim_tile, BUILD_REACH_TILES) else {
            return;
        };

        match action {
            BuildSelection::Machine(kind) => {
                let Some(origin) = self.rooms[room_idx].grid.coord(tx, ty) else {
                    return;
                };
                if validate_placement(
                    room_id,
                    &self.rooms[room_idx].grid,
                    &self.rooms[room_idx].machines,
                    kind,
                    origin,
                    self.bolts,
                )
                .is_ok()
                {
                    self.bolts = self.bolts.saturating_sub(kind.bolt_cost());
                    let id = self.alloc_id();
                    self.rooms[room_idx].machines.push(Machine::new(
                        id,
                        kind,
                        origin.x(),
                        origin.y(),
                        self.player.facing,
                    ));
                    self.events.push(SimEvent::MachinePlaced {
                        room: room_id,
                        kind,
                        x: origin.x(),
                        y: origin.y(),
                    });
                }
            }
            BuildSelection::Demolish => {
                if let Some(res) = demolish_at(&mut self.rooms[room_idx].machines, tx, ty) {
                    self.bolts = self.bolts.saturating_add(res.refund_bolts);
                    for popped in res.popped_items.into_iter().flatten() {
                        let id = self.alloc_id();
                        self.rooms[room_idx].loose_items.push(LooseItem {
                            id,
                            kind: popped,
                            pos: SubPos::tile_center(res.x, res.y),
                            vel: SubVel { vx: 0, vy: 18 },
                            pickup_lock_ticks: 0,
                            on_ground: false,
                            player_dropped: false,
                        });
                    }
                    self.events.push(SimEvent::MachineDemolished {
                        room: room_id,
                        kind: res.kind,
                        x: res.x,
                        y: res.y,
                        refund_bolts: res.refund_bolts,
                    });
                }
            }
        }
    }

    fn perform_auto_pickup(&mut self) {
        let cap = self.head_stack_cap();
        if self.player.head_stack.len() >= cap {
            return;
        }
        let room_idx = self.active_room.index();
        let room_id = self.active_room;
        let ppos = self.player.pos;
        let mut idx = 0usize;
        while idx < self.rooms[room_idx].loose_items.len() && self.player.head_stack.len() < cap {
            let can_pick = self.rooms[room_idx].loose_items.get(idx).is_some_and(|it| {
                it.pickup_lock_ticks == 0
                    && it.pos.manhattan_dist(ppos) <= TILE_SUB / 2
                    && machine_at_sub(
                        &self.rooms[room_idx].machines,
                        it.pos,
                        MachineKind::Conveyor,
                    )
                    .is_none()
                    && machine_at_sub(
                        &self.rooms[room_idx].machines,
                        it.pos,
                        MachineKind::PneumaticLift,
                    )
                    .is_none()
            });
            if can_pick {
                let removed = self.rooms[room_idx].loose_items.remove(idx);
                if self.player.head_stack.push(removed.kind, cap) {
                    self.events.push(SimEvent::ItemScooped {
                        room: room_id,
                        item: removed.kind,
                        from_player_drop: removed.player_dropped,
                    });
                }
            } else {
                idx += 1;
            }
        }
    }

    fn tick_all_rooms(&mut self, outbox: &mut RoomOutbox) {
        let active_room = self.active_room;
        let player_pos = self.player.pos;
        let mut ctx = RoomTickCtx {
            relics: self.relics,
            tick: self.tick,
            rng: &mut self.rng,
            next_entity_id: &mut self.next_entity_id,
            outbox,
            events: &mut self.events,
        };

        for room in &mut self.rooms {
            let room_player_pos = if room.id == active_room {
                Some(player_pos)
            } else {
                None
            };
            tick_room(room, room_player_pos, &mut ctx);
        }
    }

    fn flush_outbox(&mut self, outbox: RoomOutbox) {
        if outbox.bonus_bolts > 0 {
            self.bolts = self.bolts.saturating_add(outbox.bonus_bolts);
        }

        for raw in outbox.pipe_to_rig_interior {
            let id = self.alloc_id();
            self.rooms[RoomId::RigInterior.index()]
                .loose_items
                .push(LooseItem {
                    id,
                    kind: ItemKind::Raw(raw),
                    pos: SubPos::tile_center(2, 9),
                    vel: SubVel { vx: 12, vy: 0 },
                    pickup_lock_ticks: 0,
                    on_ground: false,
                    player_dropped: false,
                });
        }

        for order in outbox.cannon_orders {
            fire_player_shell(
                order,
                self.relics,
                &mut self.rig,
                &mut self.projectiles,
                &mut self.next_entity_id,
                &mut self.events,
            );
        }

        if outbox.rig_chip_damage > 0 {
            self.rig.hp = self.rig.hp.saturating_sub(outbox.rig_chip_damage);
            self.events.push(SimEvent::RigDamaged {
                amount: outbox.rig_chip_damage,
                remaining_hp: self.rig.hp,
            });
        }

        self.heal_rig(outbox.rig_heal_bonus);
    }

    fn tick_specialist_respawn(&mut self) {
        if self.specialist_respawn_timer <= 1 {
            self.respawn_missing_specialists();
            self.specialist_respawn_timer = SPECIALIST_RESPAWN_TICKS;
        } else {
            self.specialist_respawn_timer -= 1;
        }
    }

    fn respawn_missing_specialists(&mut self) {
        let cav_idx = RoomId::CavernWorld.index();
        let goblin_hoard_pos = self.rooms[cav_idx]
            .goblin_hoard_pos
            .unwrap_or_else(|| SubPos::tile_floor_origin(16, 12));
        let roster = [
            (
                Caste::SlimeCrown,
                11u16,
                6u16,
                SubPos::tile_floor_origin(11, 6),
            ),
            (
                Caste::BeetleMatriarch,
                31,
                6,
                SubPos::tile_floor_origin(31, 6),
            ),
            (Caste::GoblinWarchief, 17, 12, goblin_hoard_pos),
            (Caste::GoblinChef, 16, 12, goblin_hoard_pos),
            (Caste::GoblinTinker, 18, 12, goblin_hoard_pos),
        ];
        for (caste, x, y, nest) in roster {
            let exists = self.rooms[cav_idx]
                .critters
                .iter()
                .any(|c| c.caste == caste);
            if !exists {
                let id = self.alloc_id();
                self.rooms[cav_idx].critters.push(Critter::new(
                    id,
                    caste,
                    SubPos::tile_floor_origin(x, y),
                    nest,
                ));
            }
        }
    }

    fn step_combat_and_waves(&mut self) {
        match self.phase {
            RunPhase::ActiveCombat => {
                tick_dreadnought(
                    &mut self.dreadnought,
                    &mut self.rig,
                    self.relics,
                    &mut self.projectiles,
                    &mut self.next_entity_id,
                    &mut self.events,
                );

                for p in &mut self.projectiles {
                    advance_projectile_motion(p);
                }

                split_flak_projectiles(
                    &mut self.projectiles,
                    self.relics,
                    &mut self.next_entity_id,
                );
                self.resolve_launch_deflections();
                resolve_clashes(&mut self.projectiles, &mut self.events);
                self.resolve_projectile_impacts();

                if self.rig.hp == 0 {
                    self.phase = RunPhase::Defeat;
                    self.events.push(SimEvent::RunDefeat {
                        wave: self.dreadnought.wave,
                    });
                } else if self.dreadnought.hp == 0 {
                    self.handle_dreadnought_defeat();
                }
            }
            RunPhase::WaveTransition {
                ticks_remaining,
                next_wave,
            } => {
                if let Some(next_ticks) = NonZeroU16::new(ticks_remaining.get().saturating_sub(1)) {
                    self.phase = RunPhase::WaveTransition {
                        ticks_remaining: next_ticks,
                        next_wave,
                    };
                } else {
                    let offers = roll_draft_offers(self.relics, &mut self.rng);
                    self.phase = RunPhase::SalvageDraft { next_wave, offers };
                }
            }
            RunPhase::SalvageDraft { .. } | RunPhase::VictoryChoice | RunPhase::Defeat => {}
        }
    }

    fn resolve_launch_deflections(&mut self) {
        if self.active_room != RoomId::CavernWorld || self.player.launch_dash_ticks == 0 {
            return;
        }
        let ppos = self.player.pos;
        let bunt = self.relics.has(RelicKind::RicochetBunt);
        for p in &mut self.projectiles {
            if p.owner == ProjectileOwner::Rival
                && p.clash_power <= 2
                && p.pos.manhattan_dist(ppos) <= 2 * TILE_SUB + TILE_SUB / 2
            {
                let cp = if bunt { 3 } else { 2 };
                let damage = if bunt { 40 } else { 20 };
                p.owner = ProjectileOwner::Player;
                p.deflected = true;
                p.clash_power = cp;
                p.damage = damage;
                p.vel = SubVel { vx: 44, vy: 0 };
                p.flight = FlightMode::Linear;
                p.boarding = BoardingPayload::None;
                self.events.push(SimEvent::ShellDeflected {
                    x: p.pos.x,
                    y: p.pos.y,
                    damage,
                    cp,
                });
            }
        }
    }

    fn resolve_projectile_impacts(&mut self) {
        let mut surviving = Vec::with_capacity(self.projectiles.len());
        let mut lobs = 0usize;
        let mut boarders: Vec<Caste> = Vec::new();
        let all = core::mem::take(&mut self.projectiles);

        for p in all {
            match p.owner {
                ProjectileOwner::Player => {
                    if p.pos.x.0 >= CHASM_MAX_X {
                        let impact = apply_dreadnought_damage(
                            &mut self.dreadnought,
                            p.damage,
                            p.shell,
                            self.relics,
                            &mut self.events,
                        );
                        if impact.lob_stunned_critter {
                            lobs += 1;
                        }
                    } else if p.pos.y.0 >= 0 && p.pos.y.0 < i32::from(CAVERN_DIMS.height) * TILE_SUB
                    {
                        surviving.push(p);
                    }
                }
                ProjectileOwner::Rival => {
                    let hit_rig = p.flight == FlightMode::Linear && p.pos.x.0 <= RIG_MUZZLE_POS.x.0;
                    let hit_deck = p.flight == FlightMode::Ballistic
                        && p.pos.x.0 <= CHASM_MIN_X
                        && (p.pos.y.0 <= 19 * TILE_SUB
                            || (p.pos.x.0 >= 33 * TILE_SUB && p.pos.y.0 <= 25 * TILE_SUB));
                    if hit_rig || hit_deck {
                        match p.boarding {
                            BoardingPayload::Drop {
                                primary,
                                secondary,
                                extra_swarm,
                            } => {
                                boarders.push(primary);
                                if let Some(sec) = secondary {
                                    boarders.push(sec);
                                }
                                if extra_swarm {
                                    boarders.push(Caste::SlimeGrazer);
                                }
                            }
                            BoardingPayload::None => {
                                if p.damage > 0 {
                                    self.rig.hp = self.rig.hp.saturating_sub(p.damage);
                                    self.events.push(SimEvent::RigDamaged {
                                        amount: p.damage,
                                        remaining_hp: self.rig.hp,
                                    });
                                }
                            }
                        }
                    } else if p.pos.y.0 >= 0 {
                        surviving.push(p);
                    }
                }
            }
        }

        self.projectiles = surviving;

        for _ in 0..lobs {
            let id = self.alloc_id();
            let pos = SubPos::tile_floor_origin(25, 21);
            let mut grub = Critter::new(id, Caste::CaveGrub, pos, pos);
            grub.behavior = CritterBehavior::StunnedRagdoll {
                ticks_remaining: STUN_DURATION_TICKS,
            };
            self.rooms[RoomId::CavernWorld.index()].critters.push(grub);
        }

        for (offset, caste) in boarders.into_iter().enumerate() {
            let id = self.alloc_id();
            let x = 28u16.saturating_add(u16::try_from(offset % 4).unwrap_or(0));
            let pos = SubPos::tile_floor_origin(x, 20);
            self.rooms[RoomId::CavernWorld.index()]
                .critters
                .push(Critter::new(id, caste, pos, pos));
        }
    }

    fn handle_dreadnought_defeat(&mut self) {
        let wave = self.dreadnought.wave;
        let bolts_awarded = dreadnought_defeat_bolts(wave);
        self.bolts = self.bolts.saturating_add(bolts_awarded);
        let heal = 25u16.saturating_add(if self.relics.has(RelicKind::VampiricPress) {
            10
        } else {
            0
        });
        self.heal_rig(heal);
        self.projectiles.clear();
        self.respawn_missing_specialists();
        self.specialist_respawn_timer = SPECIALIST_RESPAWN_TICKS;
        self.events.push(SimEvent::DreadnoughtDefeated {
            wave,
            bolts_awarded,
        });

        if wave.get() == 3 {
            self.phase = RunPhase::VictoryChoice;
            self.events.push(SimEvent::RunVictoryChoice { wave });
        } else {
            let next_wave = NonZeroU16::new(wave.get().saturating_add(1)).unwrap_or(nz_u16::<2>());
            self.phase = RunPhase::WaveTransition {
                ticks_remaining: WAVE_TRANSITION_TICKS,
                next_wave,
            };
        }
    }
}

struct RoomTickCtx<'a> {
    relics: RelicSet,
    tick: u64,
    rng: &'a mut TickRng,
    next_entity_id: &'a mut u32,
    outbox: &'a mut RoomOutbox,
    events: &'a mut Vec<SimEvent>,
}

fn tick_room(room: &mut RoomState, player_pos: Option<SubPos>, ctx: &mut RoomTickCtx<'_>) {
    let m_summary = tick_machines(
        room.id,
        &room.grid,
        &mut room.machines,
        ctx.relics,
        ctx.events,
    );
    ctx.outbox.bonus_bolts = ctx.outbox.bonus_bolts.saturating_add(m_summary.bonus_bolts);
    ctx.outbox.rig_heal_bonus = ctx
        .outbox
        .rig_heal_bonus
        .saturating_add(m_summary.rig_heal_bonus);
    for sp in m_summary.spawns {
        let id = EntityId(*ctx.next_entity_id);
        *ctx.next_entity_id = ctx.next_entity_id.saturating_add(1);
        room.loose_items.push(LooseItem {
            id,
            kind: sp.item,
            pos: SubPos::tile_center(sp.x, sp.y),
            vel: SubVel {
                vx: sp.dir.map_or(0, |d| d.sign().saturating_mul(8)),
                vy: 0,
            },
            pickup_lock_ticks: 0,
            on_ground: false,
            player_dropped: false,
        });
    }

    let item_snaps: Vec<EcologyItemSnapshot> = room
        .loose_items
        .iter()
        .enumerate()
        .map(|(index, it)| EcologyItemSnapshot {
            index,
            kind: it.kind,
            pos: it.pos,
        })
        .collect();

    let mut eco_ctx = EcologyContext {
        room: room.id,
        tick: ctx.tick,
        grid: &room.grid,
        machines: &mut room.machines,
        items: &item_snaps,
        player_pos,
    };
    let e_summary = tick_ecology(
        &mut eco_ctx,
        &mut room.critters,
        &mut room.burrows,
        ctx.rng,
        ctx.next_entity_id,
        ctx.events,
    );

    let mut consumed = e_summary.consumed_item_indices;
    consumed.sort_unstable();
    consumed.dedup();
    for idx in consumed.into_iter().rev() {
        if idx < room.loose_items.len() {
            room.loose_items.remove(idx);
        }
    }

    for (kind, pos, vel) in e_summary.spawned_items {
        let id = EntityId(*ctx.next_entity_id);
        *ctx.next_entity_id = ctx.next_entity_id.saturating_add(1);
        room.loose_items.push(LooseItem {
            id,
            kind,
            pos,
            vel,
            pickup_lock_ticks: 0,
            on_ground: false,
            player_dropped: false,
        });
    }
    ctx.outbox.rig_chip_damage = ctx
        .outbox
        .rig_chip_damage
        .saturating_add(e_summary.rig_chip_damage);

    tick_critter_machine_interactions(room, ctx.relics, ctx.rng, ctx.events);
    tick_loose_items(room, ctx.relics, ctx.outbox);
}

fn tick_critter_machine_interactions(
    room: &mut RoomState,
    relics: RelicSet,
    rng: &mut TickRng,
    events: &mut Vec<SimEvent>,
) {
    let mut ingested_warchief_pos: Option<SubPos> = None;
    let mut idx = 0usize;

    while idx < room.critters.len() {
        let Some(c) = room.critters.get(idx).copied() else {
            break;
        };
        let is_bait_slime = c.caste.species() == Species::GlowSlime
            && matches!(c.behavior, CritterBehavior::SeekBait { .. });
        let is_shattered_goblin =
            c.caste.species() == Species::RivalGoblin && c.morale_shatter_ticks > 0;
        let eligible = c.is_capturable() || is_bait_slime || is_shattered_goblin;

        if eligible {
            if let Some(tc) = room.grid.coord_at_sub(c.pos)
                && let Some(press) = room
                    .machines
                    .iter_mut()
                    .find(|m| m.can_ingest_raw() && m.occupies(tc.x(), tc.y()))
                && press.ingest_raw(RawKind::Critter, relics)
            {
                if c.caste == Caste::GoblinWarchief && !c.is_stunned() {
                    ingested_warchief_pos = Some(c.pos);
                }
                room.critters.remove(idx);
                continue;
            }
            if let Some(conv_dir) = machine_at_sub(&room.machines, c.pos, MachineKind::Conveyor) {
                if let Some(slot) = room.critters.get_mut(idx) {
                    let cand_x = slot.pos.x.0.saturating_add(
                        conv_dir.sign().saturating_mul(relics.conveyor_speed_sub()),
                    );
                    if !room
                        .grid
                        .is_solid_i32(SubCoord(cand_x).to_tile_floor(), slot.pos.y.to_tile_floor())
                    {
                        slot.pos.x = SubCoord(cand_x);
                    }
                }
            } else if let Some(lift_dir) =
                machine_at_sub(&room.machines, c.pos, MachineKind::PneumaticLift)
            {
                let tx = c.pos.x.to_tile_floor();
                let ty = c.pos.y.to_tile_floor();
                let lift_above = u16::try_from(tx)
                    .ok()
                    .zip(u16::try_from(ty + 1).ok())
                    .is_some_and(|(ux, uy)| {
                        room.machines
                            .iter()
                            .any(|m| m.kind == MachineKind::PneumaticLift && m.occupies(ux, uy))
                    });
                if let Some(slot) = room.critters.get_mut(idx) {
                    if lift_above {
                        let cand_y = slot.pos.y.0.saturating_add(relics.lift_speed_sub());
                        if !room.grid.is_solid_i32(tx, SubCoord(cand_y).to_tile_floor()) {
                            slot.pos.y = SubCoord(cand_y);
                        }
                    } else {
                        let cand_x = slot.pos.x.0.saturating_add(
                            lift_dir.sign().saturating_mul(relics.conveyor_speed_sub()),
                        );
                        if !room.grid.is_solid_i32(SubCoord(cand_x).to_tile_floor(), ty) {
                            slot.pos.x = SubCoord(cand_x);
                        }
                    }
                }
            }
        }
        idx += 1;
    }

    if let Some(origin) = ingested_warchief_pos {
        trigger_morale_shatter(&mut room.critters, origin, room.id, rng, events);
    }
}

fn tick_loose_items(room: &mut RoomState, relics: RelicSet, outbox: &mut RoomOutbox) {
    let mut surviving = Vec::with_capacity(room.loose_items.len());
    let items = core::mem::take(&mut room.loose_items);

    for mut it in items {
        it.pickup_lock_ticks = it.pickup_lock_ticks.saturating_sub(1);

        if let Some(tc) = room.grid.coord_at_sub(it.pos)
            && let Some(raw) = press_ingredient_for_item(it.kind)
            && let Some(press) = room
                .machines
                .iter_mut()
                .find(|m| m.can_ingest_raw() && m.occupies(tc.x(), tc.y()))
            && press.ingest_raw(raw, relics)
        {
            continue;
        }

        if let Some(conv_dir) = machine_at_sub(&room.machines, it.pos, MachineKind::Conveyor) {
            it.vel.vx = conv_dir.sign().saturating_mul(relics.conveyor_speed_sub());
            it.vel.vy = 0;
        } else if let Some(lift_dir) =
            machine_at_sub(&room.machines, it.pos, MachineKind::PneumaticLift)
        {
            let tx = it.pos.x.to_tile_floor();
            let ty = it.pos.y.to_tile_floor();
            let lift_above = u16::try_from(tx)
                .ok()
                .zip(u16::try_from(ty + 1).ok())
                .is_some_and(|(ux, uy)| {
                    room.machines
                        .iter()
                        .any(|m| m.kind == MachineKind::PneumaticLift && m.occupies(ux, uy))
                });
            if lift_above {
                it.vel.vx = 0;
                it.vel.vy = relics.lift_speed_sub();
            } else {
                it.vel.vx = lift_dir.sign().saturating_mul(relics.conveyor_speed_sub());
                it.vel.vy = 0;
            }
        } else {
            it.vel.vy = it.vel.vy.saturating_sub(GRAVITY_SUB).max(-64);
            if it.on_ground {
                it.vel.vx = 0;
            }
        }

        integrate_item_physics(&room.grid, &mut it);

        if let Some(tc) = room.grid.coord_at_sub(it.pos) {
            match room.grid.get(tc) {
                Tile::IntakeHopper => {
                    route_intake_hopper(it.kind, outbox);
                    continue;
                }
                Tile::CannonBreech => {
                    outbox.cannon_orders.push(CannonOrder {
                        shell: breech_shell_for_item(it.kind),
                        from_breech: true,
                    });
                    continue;
                }
                Tile::Empty
                | Tile::Bedrock
                | Tile::Loam { .. }
                | Tile::Basalt { .. }
                | Tile::OreSeam
                | Tile::FloraPatch
                | Tile::Scaffold
                | Tile::RigHull
                | Tile::FeedPipe => {}
            }
        }

        surviving.push(it);
    }

    room.loose_items = surviving;
}

fn route_intake_hopper(item: ItemKind, outbox: &mut RoomOutbox) {
    match item {
        ItemKind::Shell(shell) => {
            outbox.cannon_orders.push(CannonOrder {
                shell,
                from_breech: false,
            });
        }
        ItemKind::Raw(raw) => {
            outbox.pipe_to_rig_interior.push(raw);
        }
        ItemKind::GoblinBroth => {
            outbox.cannon_orders.push(CannonOrder {
                shell: ShellKind::MendSlurry,
                from_breech: false,
            });
        }
    }
}

fn integrate_item_physics(grid: &TileGrid, it: &mut LooseItem) {
    let start_row = it.pos.y.to_tile_floor();
    let cand_x = it.pos.x.0.saturating_add(it.vel.vx);
    let cand_col = SubCoord(cand_x).to_tile_floor();
    if grid.is_solid_i32(cand_col, start_row) {
        it.vel.vx = 0;
    } else {
        it.pos.x = SubCoord(cand_x);
    }

    let final_col = it.pos.x.to_tile_floor();
    let cand_y = it.pos.y.0.saturating_add(it.vel.vy);
    let cand_row = SubCoord(cand_y).to_tile_floor();

    if it.vel.vy <= 0
        && (grid.is_solid_i32(final_col, cand_row)
            || (cand_row < start_row && grid.is_platform_i32(final_col, cand_row)))
    {
        it.pos.y = SubCoord::from_tiles(cand_row.saturating_add(1));
        it.vel.vy = 0;
        it.on_ground = true;
    } else if it.vel.vy > 0 && grid.is_solid_i32(final_col, cand_row) {
        it.vel.vy = 0;
        it.on_ground = false;
    } else {
        it.pos.y = SubCoord(cand_y);
        it.on_ground = false;
    }
}

fn integrate_player_physics(grid: &TileGrid, player: &mut PlayerState) {
    let start_row = player.pos.y.to_tile_floor();
    let cand_x = player.pos.x.0.saturating_add(player.vel.vx);
    let cand_col = SubCoord(cand_x).to_tile_floor();
    if grid.is_solid_i32(cand_col, start_row) {
        if player.on_ground
            && !grid.is_solid_i32(cand_col, start_row.saturating_add(1))
            && !grid.is_solid_i32(player.pos.x.to_tile_floor(), start_row.saturating_add(1))
        {
            player.pos.x = SubCoord(cand_x);
            player.pos.y = SubCoord::from_tiles(start_row.saturating_add(1));
        } else {
            player.vel.vx = 0;
        }
    } else {
        player.pos.x = SubCoord(cand_x);
    }

    let final_col = player.pos.x.to_tile_floor();
    let prev_row = player.pos.y.to_tile_floor();
    let cand_y = player.pos.y.0.saturating_add(player.vel.vy);
    let cand_row = SubCoord(cand_y).to_tile_floor();

    let hit_platform = player.drop_through_ticks == 0
        && cand_row < prev_row
        && grid.is_platform_i32(final_col, cand_row);

    if player.vel.vy <= 0 && (grid.is_solid_i32(final_col, cand_row) || hit_platform) {
        player.pos.y = SubCoord::from_tiles(cand_row.saturating_add(1));
        player.vel.vy = 0;
        player.on_ground = true;
    } else if player.vel.vy > 0 && grid.is_solid_i32(final_col, cand_row) {
        player.vel.vy = 0;
        player.on_ground = false;
    } else {
        player.pos.y = SubCoord(cand_y);
        player.on_ground = false;
    }
}

fn machine_at_sub(machines: &[Machine], pos: SubPos, kind: MachineKind) -> Option<Dir> {
    let tx = u16::try_from(pos.x.to_tile_floor()).ok()?;
    let ty = u16::try_from(pos.y.to_tile_floor()).ok()?;
    machines
        .iter()
        .find(|m| m.kind == kind && m.occupies(tx, ty))
        .map(|m| m.dir)
}

fn resolve_action_tile(
    player: &PlayerState,
    aim_tile: Option<(u16, u16)>,
    max_reach_tiles: i32,
) -> Option<(u16, u16)> {
    if let Some((ax, ay)) = aim_tile {
        return within_tile_reach(player.pos, ax, ay, max_reach_tiles).then_some((ax, ay));
    }
    let tx = player
        .pos
        .x
        .to_tile_floor()
        .saturating_add(player.facing.sign());
    let ty = player.pos.y.to_tile_floor();
    Some((
        u16::try_from(tx.max(0)).unwrap_or(0),
        u16::try_from(ty.max(0)).unwrap_or(0),
    ))
}

fn nearest_open_drop_tile(grid: &TileGrid, tx: u16, ty: u16, player_pos: SubPos) -> (u16, u16) {
    let x0 = i32::from(tx);
    let y0 = i32::from(ty);
    let mut best: Option<(i32, u16, u16)> = None;
    for (nx, ny) in [(x0 - 1, y0), (x0 + 1, y0), (x0, y0 - 1), (x0, y0 + 1)] {
        if let Some(c) = grid.coord_i32(nx, ny)
            && !grid.get(c).is_solid()
        {
            let d = SubPos::tile_center(c.x(), c.y()).manhattan_dist(player_pos);
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, c.x(), c.y()));
            }
        }
    }
    if let Some((_, ox, oy)) = best {
        (ox, oy)
    } else {
        (
            u16::try_from(player_pos.x.to_tile_floor().max(0)).unwrap_or(tx),
            u16::try_from(player_pos.y.to_tile_floor().max(0)).unwrap_or(ty),
        )
    }
}

fn find_nearby_deposit_tile(grid: &TileGrid, aim_pos: SubPos) -> Option<Tile> {
    let cx = aim_pos.x.to_tile_floor();
    let cy = aim_pos.y.to_tile_floor();
    for dy in -1..=1 {
        for dx in -1..=1 {
            if let Some(c) = grid.coord_i32(cx.saturating_add(dx), cy.saturating_add(dy)) {
                let t = grid.get(c);
                if matches!(t, Tile::IntakeHopper | Tile::CannonBreech) {
                    return Some(t);
                }
            }
        }
    }
    None
}

fn build_cavern_room(
    archetype: CavernArchetype,
    rng: &mut TickRng,
    next_entity_id: &mut u32,
) -> RoomState {
    let grid = build_cavern_grid(archetype, rng);
    let (machines, loose_items) = build_cavern_starter_factory(next_entity_id);
    let goblin_hoard_pos = SubPos::tile_floor_origin(16, 12);
    let (critters, burrows) = build_cavern_colonies(archetype, goblin_hoard_pos, next_entity_id);

    let doorways = vec![
        Doorway {
            x: 36,
            y: 19,
            target_room: RoomId::RigInterior,
            target_x: 3,
            target_y: 1,
        },
        Doorway {
            x: 8,
            y: 6,
            target_room: RoomId::ColonyVault,
            target_x: 3,
            target_y: 1,
        },
    ];

    RoomState {
        id: RoomId::CavernWorld,
        grid,
        doorways,
        machines,
        loose_items,
        critters,
        burrows,
        goblin_hoard_pos: Some(goblin_hoard_pos),
    }
}

fn build_cavern_grid(archetype: CavernArchetype, rng: &mut TickRng) -> TileGrid {
    let mut grid = TileGrid::new(CAVERN_DIMS, Tile::Empty);

    for y in 0..CAVERN_DIMS.height {
        grid.set_xy(0, y, Tile::Bedrock);
        grid.set_xy(1, y, Tile::Bedrock);
    }
    for x in 0..42 {
        grid.set_xy(x, 0, Tile::Bedrock);
        grid.set_xy(x, 1, Tile::Bedrock);
        grid.set_xy(x, 39, Tile::Bedrock);
        grid.set_xy(x, 18, Tile::Bedrock);
    }
    for y in 2..18 {
        for x in 2..42 {
            grid.set_xy(x, y, Tile::Basalt { hp: 3 });
        }
    }
    for y in 29..39 {
        for x in 2..42 {
            grid.set_xy(x, y, Tile::Loam { hp: 1 });
        }
    }

    grid.set_xy(18, 18, Tile::Scaffold);
    grid.set_xy(19, 18, Tile::Scaffold);
    grid.set_xy(20, 18, Tile::Empty);
    grid.set_xy(21, 18, Tile::Scaffold);

    for y in 6..=17 {
        grid.set_xy(20, y, Tile::Empty);
    }
    for x in 6..=34 {
        for y in 6..=9 {
            grid.set_xy(x, y, Tile::Empty);
        }
    }
    for x in 10..=30 {
        for y in 12..=15 {
            grid.set_xy(x, y, Tile::Empty);
        }
    }
    for y in 6..=15 {
        grid.set_xy(14, y, Tile::Empty);
        grid.set_xy(28, y, Tile::Empty);
    }
    grid.set_xy(14, 11, Tile::Scaffold);
    grid.set_xy(28, 11, Tile::Scaffold);

    for (x, y, tile) in [
        (12, 31, Tile::OreSeam),
        (13, 31, Tile::OreSeam),
        (22, 32, Tile::FloraPatch),
        (23, 32, Tile::FloraPatch),
        (8, 5, Tile::FloraPatch),
        (9, 5, Tile::FloraPatch),
        (5, 6, Tile::FloraPatch),
        (33, 5, Tile::OreSeam),
        (34, 5, Tile::OreSeam),
        (35, 6, Tile::OreSeam),
    ] {
        grid.set_xy(x, y, tile);
    }

    for _ in 0..4 {
        let sx = 4u16.saturating_add(u16::try_from(rng.next_range_u32(34)).unwrap_or(0));
        let sy = 3u16.saturating_add(u16::try_from(rng.next_range_u32(13)).unwrap_or(0));
        if grid
            .get_xy(sx, sy)
            .is_some_and(|t| matches!(t, Tile::Basalt { .. }))
        {
            grid.set_xy(sx, sy, Tile::OreSeam);
        }
    }

    apply_archetype_features(&mut grid, archetype);
    carve_rigs_and_chasm(&mut grid);
    grid
}

fn carve_rigs_and_chasm(grid: &mut TileGrid) {
    for y in 19..=25 {
        for x in 33..=41 {
            grid.set_xy(x, y, Tile::RigHull);
        }
    }
    grid.set_xy(33, 19, Tile::IntakeHopper);
    grid.set_xy(33, 21, Tile::IntakeHopper);
    grid.set_xy(34, 19, Tile::Empty);
    grid.set_xy(35, 19, Tile::Empty);
    grid.set_xy(36, 19, Tile::Empty);
    grid.set_xy(32, 20, Tile::Scaffold);
    grid.set_xy(32, 22, Tile::Scaffold);
    grid.set_xy(32, 24, Tile::Scaffold);
    grid.set_xy(42, 21, Tile::Scaffold);
    grid.set_xy(43, 21, Tile::Scaffold);
    grid.set_xy(42, 23, Tile::Scaffold);

    for y in 0..=18 {
        for x in 54..64 {
            grid.set_xy(x, y, Tile::Bedrock);
        }
    }
    for y in 19..=25 {
        for x in 54..63 {
            grid.set_xy(x, y, Tile::RigHull);
        }
    }
}

fn build_cavern_starter_factory(next_entity_id: &mut u32) -> (Vec<Machine>, Vec<LooseItem>) {
    let mut machines = Vec::new();
    for y in 6..=20 {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        machines.push(Machine::new(
            id,
            MachineKind::PneumaticLift,
            20,
            y,
            Dir::Right,
        ));
    }
    let press_id = EntityId(*next_entity_id);
    *next_entity_id = next_entity_id.saturating_add(1);
    machines.push(Machine::new(
        press_id,
        MachineKind::CronchPress,
        26,
        19,
        Dir::Right,
    ));
    for x in 28..=32 {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        machines.push(Machine::new(id, MachineKind::Conveyor, x, 19, Dir::Right));
    }

    let mut loose_items = Vec::new();
    for (kind, pos) in [
        (
            ItemKind::Shell(ShellKind::CragSlug),
            SubPos::tile_center(29, 19),
        ),
        (ItemKind::Raw(RawKind::Ore), SubPos::tile_center(22, 19)),
        (ItemKind::Raw(RawKind::Ore), SubPos::tile_center(23, 19)),
        (ItemKind::Raw(RawKind::Flora), SubPos::tile_center(25, 19)),
        (
            ItemKind::Raw(RawKind::Flora),
            SubPos::tile_floor_origin(12, 12),
        ),
    ] {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        loose_items.push(LooseItem {
            id,
            kind,
            pos,
            vel: SubVel { vx: 0, vy: 0 },
            pickup_lock_ticks: 0,
            on_ground: true,
            player_dropped: false,
        });
    }
    (machines, loose_items)
}

fn build_cavern_colonies(
    archetype: CavernArchetype,
    goblin_hoard_pos: SubPos,
    next_entity_id: &mut u32,
) -> (Vec<Critter>, Vec<CritterBurrow>) {
    let mut critters = Vec::new();
    for (caste, x, y, nest) in [
        (
            Caste::SlimeGrazer,
            9u16,
            6u16,
            SubPos::tile_floor_origin(9, 6),
        ),
        (Caste::SlimeCrown, 11, 6, SubPos::tile_floor_origin(11, 6)),
        (Caste::BeetleMiner, 32, 6, SubPos::tile_floor_origin(32, 6)),
        (Caste::BeetleGuard, 30, 6, SubPos::tile_floor_origin(30, 6)),
        (
            Caste::BeetleMatriarch,
            31,
            6,
            SubPos::tile_floor_origin(31, 6),
        ),
        (Caste::GoblinScavenger, 15, 12, goblin_hoard_pos),
        (Caste::GoblinChef, 16, 12, goblin_hoard_pos),
        (Caste::GoblinTinker, 18, 12, goblin_hoard_pos),
        (Caste::GoblinWarchief, 17, 12, goblin_hoard_pos),
        (Caste::CaveGrub, 24, 6, SubPos::tile_floor_origin(24, 6)),
    ] {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        critters.push(Critter::new(
            id,
            caste,
            SubPos::tile_floor_origin(x, y),
            nest,
        ));
    }

    let mut burrows = vec![
        CritterBurrow {
            x: 10,
            y: 6,
            spawn_caste: Caste::SlimeGrazer,
            respawn_timer: BURROW_RESPAWN_TICKS,
            max_population: 3,
        },
        CritterBurrow {
            x: 32,
            y: 6,
            spawn_caste: Caste::BeetleMiner,
            respawn_timer: BURROW_RESPAWN_TICKS,
            max_population: 3,
        },
        CritterBurrow {
            x: 16,
            y: 12,
            spawn_caste: Caste::GoblinScavenger,
            respawn_timer: BURROW_RESPAWN_TICKS,
            max_population: 3,
        },
    ];
    if archetype == CavernArchetype::SwarmCatacombs {
        burrows.push(CritterBurrow {
            x: 24,
            y: 6,
            spawn_caste: Caste::CaveGrub,
            respawn_timer: BURROW_RESPAWN_TICKS,
            max_population: 4,
        });
        burrows.push(CritterBurrow {
            x: 26,
            y: 12,
            spawn_caste: Caste::BeetleGuard,
            respawn_timer: BURROW_RESPAWN_TICKS,
            max_population: 2,
        });
    }
    (critters, burrows)
}

fn apply_archetype_features(grid: &mut TileGrid, archetype: CavernArchetype) {
    match archetype {
        CavernArchetype::SkyVeinOverhang => {
            for y in 29..=34 {
                grid.set_xy(16, y, Tile::Empty);
                grid.set_xy(23, y, Tile::Empty);
            }
            for x in 14..=26 {
                grid.set_xy(x, 35, Tile::OreSeam);
            }
            grid.set_xy(17, 32, Tile::FloraPatch);
            grid.set_xy(24, 32, Tile::FloraPatch);
        }
        CavernArchetype::AbyssalVaults => {
            for y in 3..=17 {
                grid.set_xy(12, y, Tile::Empty);
                grid.set_xy(30, y, Tile::Empty);
            }
            grid.set_xy(12, 5, Tile::Scaffold);
            grid.set_xy(30, 5, Tile::Scaffold);
            for x in 10..=32 {
                grid.set_xy(x, 3, Tile::Empty);
            }
            grid.set_xy(11, 2, Tile::OreSeam);
            grid.set_xy(29, 2, Tile::OreSeam);
            grid.set_xy(31, 2, Tile::OreSeam);
        }
        CavernArchetype::SwarmCatacombs => {
            for x in 3..=4 {
                for y in 6..=15 {
                    grid.set_xy(x, y, Tile::Empty);
                }
            }
            for x in [7u16, 8, 32, 33] {
                grid.set_xy(x, 10, Tile::Empty);
                grid.set_xy(x, 11, Tile::Empty);
            }
        }
        CavernArchetype::SplitFoundry => {
            for x in 16..=19 {
                grid.set_xy(x, 20, Tile::Scaffold);
            }
            for x in 13..=16 {
                grid.set_xy(x, 22, Tile::Scaffold);
            }
            for x in 15..=21 {
                grid.set_xy(x, 23, Tile::Scaffold);
            }
            for x in 24..=30 {
                grid.set_xy(x, 25, Tile::Scaffold);
            }
        }
    }
}

fn build_rig_interior_room(next_entity_id: &mut u32) -> RoomState {
    let mut grid = TileGrid::new(RIG_INTERIOR_DIMS, Tile::Empty);

    for x in 0..RIG_INTERIOR_DIMS.width {
        grid.set_xy(x, 0, Tile::Bedrock);
        grid.set_xy(x, RIG_INTERIOR_DIMS.height - 1, Tile::Bedrock);
    }
    for y in 0..RIG_INTERIOR_DIMS.height {
        grid.set_xy(0, y, Tile::Bedrock);
        grid.set_xy(RIG_INTERIOR_DIMS.width - 1, y, Tile::Bedrock);
    }

    for x in 1..(RIG_INTERIOR_DIMS.width - 1) {
        if x != 1 && x != 14 {
            grid.set_xy(x, 6, Tile::Scaffold);
            grid.set_xy(x, 12, Tile::Scaffold);
        }
    }

    grid.set_xy(2, 10, Tile::FeedPipe);
    grid.set_xy(26, 7, Tile::CannonBreech);
    grid.set_xy(26, 13, Tile::CannonBreech);

    let mut machines = Vec::new();
    for y in 1..=13 {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        machines.push(Machine::new(
            id,
            MachineKind::PneumaticLift,
            1,
            y,
            Dir::Right,
        ));
    }

    let doorways = vec![Doorway {
        x: 3,
        y: 1,
        target_room: RoomId::CavernWorld,
        target_x: 36,
        target_y: 19,
    }];

    RoomState {
        id: RoomId::RigInterior,
        grid,
        doorways,
        machines,
        loose_items: Vec::new(),
        critters: Vec::new(),
        burrows: Vec::new(),
        goblin_hoard_pos: None,
    }
}

fn build_colony_vault_room(next_entity_id: &mut u32) -> RoomState {
    let mut grid = TileGrid::new(COLONY_VAULT_DIMS, Tile::Empty);

    for x in 0..COLONY_VAULT_DIMS.width {
        grid.set_xy(x, 0, Tile::Bedrock);
        grid.set_xy(x, COLONY_VAULT_DIMS.height - 1, Tile::Bedrock);
    }
    for y in 0..COLONY_VAULT_DIMS.height {
        grid.set_xy(0, y, Tile::Bedrock);
        grid.set_xy(COLONY_VAULT_DIMS.width - 1, y, Tile::Bedrock);
    }

    for x in 4..=6 {
        grid.set_xy(x, 2, Tile::Scaffold);
    }
    for x in 1..=3 {
        grid.set_xy(x, 4, Tile::Scaffold);
    }
    for x in 4..20 {
        grid.set_xy(x, 6, Tile::Scaffold);
    }
    for y in 2..=4 {
        grid.set_xy(21, y, Tile::OreSeam);
    }
    for y in 7..=9 {
        grid.set_xy(21, y, Tile::FloraPatch);
    }

    let mut loose_items = Vec::new();
    let hoard = [
        (ItemKind::Raw(RawKind::Ore), 15u16),
        (ItemKind::Raw(RawKind::Ore), 16),
        (ItemKind::Raw(RawKind::Ore), 17),
        (ItemKind::Raw(RawKind::Flora), 18),
        (ItemKind::Raw(RawKind::Flora), 19),
        (ItemKind::GoblinBroth, 20),
    ];
    for (kind, x) in hoard {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        loose_items.push(LooseItem {
            id,
            kind,
            pos: SubPos::tile_center(x, 1),
            vel: SubVel { vx: 0, vy: 0 },
            pickup_lock_ticks: 0,
            on_ground: true,
            player_dropped: false,
        });
    }

    let mut critters = Vec::new();
    for (caste, x, y) in [
        (Caste::BeetleGuard, 12u16, 1u16),
        (Caste::BeetleMiner, 19, 1),
        (Caste::GoblinScavenger, 14, 7),
    ] {
        let id = EntityId(*next_entity_id);
        *next_entity_id = next_entity_id.saturating_add(1);
        let pos = SubPos::tile_floor_origin(x, y);
        critters.push(Critter::new(id, caste, pos, pos));
    }

    let doorways = vec![Doorway {
        x: 3,
        y: 1,
        target_room: RoomId::CavernWorld,
        target_x: 8,
        target_y: 6,
    }];

    RoomState {
        id: RoomId::ColonyVault,
        grid,
        doorways,
        machines: Vec::new(),
        loose_items,
        critters,
        burrows: Vec::new(),
        goblin_hoard_pos: Some(SubPos::tile_floor_origin(18, 1)),
    }
}
