pub mod combat;
pub mod ecology;
pub mod grid;
pub mod machines;
pub mod recipes;
pub mod relics;
pub mod types;
pub mod world;

pub use combat::{
    AffixSet, BattleRigState, BoardingPayload, CHASM_MAX_X, CHASM_MID_X, CHASM_MIN_X, CannonOrder,
    DreadnoughtAffix, DreadnoughtKind, DreadnoughtState, FlightMode, MAX_SIPHON_STALLS, Projectile,
    ProjectileOwner, RIG_MUZZLE_POS, RIVAL_MUZZLE_POS, SIEGE_BEAM_BACKLASH,
    SIEGE_BEAM_CHARGE_TICKS, SIEGE_BEAM_DAMAGE, SIEGE_BEAM_STUN_TICKS, SiegeBeamState,
    WAVE_TRANSITION_TICKS, apply_dreadnought_damage, resolve_clashes, spawn_dreadnought,
};
pub use ecology::{
    AURA_RADIUS_SUB, Caste, CreatureEmote, Critter, CritterBehavior, CritterBurrow,
    FactionRelation, JUMP_OVER_TICKS, JUMP_OVER_VX, JUMP_OVER_VY0, MORALE_SHATTER_TICKS,
    PACIFIED_DURATION_TICKS, STUN_DURATION_TICKS, Species, faction_relation, jump_over_step,
};
pub use grid::{
    CAVERN_DIMS, COLONY_VAULT_DIMS, Doorway, GridDims, MineResult, RIG_INTERIOR_DIMS, Tile,
    TileCoord, TileGrid,
};
pub use machines::{
    DemolishResult, Machine, MachineKind, MachineWork, PlacementError, demolish_at, slap_machine,
    tamper_machine, validate_placement,
};
pub use recipes::{
    ShellSpecial, ShellStats, breech_shell_for_item, press_ingredient_for_item, press_recipe,
    shell_stats,
};
pub use relics::{
    DraftOption, RelicKind, RelicSet, SALVAGE_CACHE_BOLTS, SALVAGE_CACHE_HEAL, roll_draft_offers,
};
pub use types::{
    BASE_HEAD_STACK_CAP, BASE_RIG_MAX_HP, BuildSelection, CavernArchetype, Dir, EntityId,
    GRAVITY_SUB, InputButtons, InputFrame, ItemKind, RawKind, RoomId, ShellKind, SimEvent,
    SubCoord, SubPos, SubVel, TICK_HZ, TILE_SUB, TickRng, nz_u8, nz_u16, nz_u64,
};
pub use world::{
    ACTION_REACH_TILES, BUILD_REACH_TILES, COYOTE_TICKS, DOOR_COOLDOWN_TICKS, HeadStack,
    JUMP_BUFFER_TICKS, LAUNCH_SWEET_MAX, LAUNCH_SWEET_MIN, LooseItem, PICKUP_LOCK_TICKS,
    PLAYER_JUMP_CUT_VY, PLAYER_JUMP_VY, PlayerState, RoomOutbox, RoomState, RunPhase,
    SPECIALIST_RESPAWN_TICKS, STARTING_BOLTS, SimWorld, within_tile_reach,
};

#[cfg(test)]
mod tests {
    use core::num::NonZeroU16;

    use crate::combat::{
        AffixSet, BattleRigState, BoardingPayload, CHASM_MID_X, DreadnoughtAffix, DreadnoughtKind,
        FlightMode, Projectile, ProjectileOwner, RIG_MUZZLE_POS, SiegeBeamState,
        apply_dreadnought_damage, effective_dreadnought_interval, resolve_clashes,
        spawn_dreadnought, split_flak_projectiles, tick_dreadnought,
    };
    use crate::ecology::{
        Caste, CreatureEmote, Critter, CritterBehavior, EcologyContext, EcologyItemSnapshot,
        FactionRelation, JUMP_OVER_TICKS, Species, faction_relation, jump_over_step, stun_critter,
        tick_ecology,
    };
    use crate::grid::{CAVERN_DIMS, COLONY_VAULT_DIMS, RIG_INTERIOR_DIMS, Tile, TileGrid};
    use crate::machines::{
        Machine, MachineKind, MachineWork, PlacementError, demolish_at, slap_machine,
        tamper_machine, tick_machines, validate_placement,
    };
    use crate::recipes::{breech_shell_for_item, press_ingredient_for_item, press_recipe};
    use crate::relics::{DraftOption, RelicKind, RelicSet, roll_draft_offers};
    use crate::types::{
        BuildSelection, CavernArchetype, Dir, EntityId, InputButtons, InputFrame, ItemKind,
        RawKind, RoomId, ShellKind, SimEvent, SubCoord, SubPos, SubVel, TickRng, nz_u8, nz_u16,
        nz_u64,
    };
    use crate::world::{HeadStack, LooseItem, RunPhase, SimWorld};

    fn start_world(seed: u64) -> SimWorld {
        let mut world = SimWorld::new(seed);
        world.step(InputFrame {
            draft_pick: Some(0),
            ..InputFrame::default()
        });
        assert_eq!(world.phase, RunPhase::ActiveCombat);
        world
    }

    fn flat_test_grid() -> TileGrid {
        let mut grid = TileGrid::new(RIG_INTERIOR_DIMS, Tile::Empty);
        for x in 0..28 {
            grid.set_xy(x, 0, Tile::Bedrock);
        }
        grid.set_xy(5, 1, Tile::FloraPatch);
        grid.set_xy(18, 1, Tile::Bedrock);
        grid
    }

    fn make_projectile(
        id: u32,
        owner: ProjectileOwner,
        shell: Option<ShellKind>,
        x: u16,
        cp: u8,
        damage: u16,
    ) -> Projectile {
        Projectile {
            id: EntityId(id),
            owner,
            shell,
            pos: SubPos::tile_center(x, 22),
            vel: SubVel {
                vx: if owner == ProjectileOwner::Player {
                    44
                } else {
                    -32
                },
                vy: 0,
            },
            flight: FlightMode::Linear,
            clash_power: cp,
            damage,
            pierce_cp1_ready: matches!(shell, Some(ShellKind::SlagLance)),
            split_pending: matches!(shell, Some(ShellKind::FlakHopper)),
            deflected: false,
            boarding: BoardingPayload::None,
        }
    }

    #[test]
    fn non_zero_const_constructors() {
        assert_eq!(nz_u8::<5>().get(), 5);
        assert_eq!(nz_u16::<120>().get(), 120);
        assert_eq!(nz_u64::<999>().get(), 999);
    }

    #[test]
    fn four_seeded_cavern_archetypes_have_distinct_features() {
        let mut found = [None; 4];
        for seed in 0..256u64 {
            let idx = match CavernArchetype::from_seed(seed) {
                CavernArchetype::SkyVeinOverhang => 0,
                CavernArchetype::AbyssalVaults => 1,
                CavernArchetype::SwarmCatacombs => 2,
                CavernArchetype::SplitFoundry => 3,
            };
            if found[idx].is_none() {
                found[idx] = Some(seed);
            }
        }
        assert!(found.iter().all(Option::is_some));

        let sky = SimWorld::new(found[0].unwrap());
        let abyss = SimWorld::new(found[1].unwrap());
        let swarm = SimWorld::new(found[2].unwrap());
        let split = SimWorld::new(found[3].unwrap());

        assert_eq!(
            sky.room(RoomId::CavernWorld).grid.get_xy(16, 30),
            Some(Tile::Empty)
        );
        assert_eq!(
            sky.room(RoomId::CavernWorld).grid.get_xy(18, 35),
            Some(Tile::OreSeam)
        );
        assert_eq!(
            abyss.room(RoomId::CavernWorld).grid.get_xy(12, 4),
            Some(Tile::Empty)
        );
        assert_eq!(
            abyss.room(RoomId::CavernWorld).grid.get_xy(11, 2),
            Some(Tile::OreSeam)
        );
        assert_eq!(swarm.room(RoomId::CavernWorld).burrows.len(), 5);
        assert_eq!(sky.room(RoomId::CavernWorld).burrows.len(), 3);
        assert_eq!(
            split.room(RoomId::CavernWorld).grid.get_xy(18, 23),
            Some(Tile::Scaffold)
        );
        assert_eq!(
            split.room(RoomId::CavernWorld).grid.get_xy(26, 25),
            Some(Tile::Scaffold)
        );

        for world in [&sky, &abyss, &swarm, &split] {
            let cav = world.room(RoomId::CavernWorld);
            assert_eq!(cav.grid.dims(), CAVERN_DIMS);
            assert!(
                cav.doorways
                    .iter()
                    .any(|d| d.target_room == RoomId::ColonyVault)
            );
            assert!(
                cav.doorways
                    .iter()
                    .any(|d| d.target_room == RoomId::RigInterior)
            );
        }
    }

    #[test]
    fn starter_crag_slug_fires_within_150_ticks() {
        let mut world = start_world(42);
        let mut fired_tick = None;
        for _ in 0..150 {
            world.step(InputFrame::default());
            if world.events.iter().any(|ev| {
                matches!(
                    ev,
                    SimEvent::ShellFired {
                        shell: ShellKind::CragSlug,
                        from_breech: false
                    }
                )
            }) {
                fired_tick = Some(world.tick);
                break;
            }
        }
        let tick = fired_tick.expect("starter CragSlug must auto-fire");
        assert!(tick <= 150, "fired at tick {tick}");
    }

    #[test]
    fn exhaustive_nine_recipe_pairs_and_item_mappings() {
        for a in RawKind::ALL {
            for b in RawKind::ALL {
                assert_eq!(press_recipe(a, b), press_recipe(b, a));
            }
        }
        assert_eq!(
            press_recipe(RawKind::Ore, RawKind::Ore),
            ShellKind::CragSlug
        );
        assert_eq!(
            press_recipe(RawKind::Ore, RawKind::Flora),
            ShellKind::FlakHopper
        );
        assert_eq!(
            press_recipe(RawKind::Ore, RawKind::Critter),
            ShellKind::SlagLance
        );
        assert_eq!(
            press_recipe(RawKind::Critter, RawKind::Critter),
            ShellKind::OverchargeCore
        );
        assert_eq!(
            press_recipe(RawKind::Flora, RawKind::Flora),
            ShellKind::MendSlurry
        );
        assert_eq!(
            press_recipe(RawKind::Flora, RawKind::Critter),
            ShellKind::SporeSiphon
        );

        assert_eq!(
            breech_shell_for_item(ItemKind::Raw(RawKind::Ore)),
            ShellKind::JunkClod
        );
        assert_eq!(
            breech_shell_for_item(ItemKind::GoblinBroth),
            ShellKind::MendSlurry
        );
        assert_eq!(
            press_ingredient_for_item(ItemKind::GoblinBroth),
            Some(RawKind::Flora)
        );
        assert_eq!(
            press_ingredient_for_item(ItemKind::Shell(ShellKind::CragSlug)),
            None
        );
    }

    #[test]
    fn machine_footprints_and_placement_validation() {
        assert_eq!(MachineKind::Conveyor.footprint(), (1, 1));
        assert_eq!(MachineKind::PneumaticLift.footprint(), (1, 1));
        assert_eq!(MachineKind::AutoDrill.footprint(), (1, 1));
        assert_eq!(MachineKind::CronchPress.footprint(), (2, 2));

        let mut grid = TileGrid::new(RIG_INTERIOR_DIMS, Tile::Empty);
        grid.set_xy(5, 5, Tile::OreSeam);
        grid.set_xy(10, 5, Tile::Bedrock);
        let machines = vec![Machine::new(
            EntityId(1),
            MachineKind::CronchPress,
            6,
            6,
            Dir::Right,
        )];

        assert_eq!(
            validate_placement(
                RoomId::RigInterior,
                &grid,
                &machines,
                MachineKind::CronchPress,
                grid.coord(27, 17).unwrap(),
                20,
            ),
            Err(PlacementError::OutOfBounds)
        );
        assert_eq!(
            validate_placement(
                RoomId::RigInterior,
                &grid,
                &machines,
                MachineKind::Conveyor,
                grid.coord(10, 5).unwrap(),
                20,
            ),
            Err(PlacementError::BlockedByTile)
        );
        assert_eq!(
            validate_placement(
                RoomId::RigInterior,
                &grid,
                &machines,
                MachineKind::CronchPress,
                grid.coord(7, 7).unwrap(),
                20,
            ),
            Err(PlacementError::OverlapsMachine)
        );
        assert_eq!(
            validate_placement(
                RoomId::RigInterior,
                &grid,
                &machines,
                MachineKind::AutoDrill,
                grid.coord(2, 2).unwrap(),
                20,
            ),
            Err(PlacementError::NeedsAdjacentSeam)
        );
        assert_eq!(
            validate_placement(
                RoomId::RigInterior,
                &grid,
                &machines,
                MachineKind::AutoDrill,
                grid.coord(6, 5).unwrap(),
                2,
            ),
            Err(PlacementError::InsufficientBolts)
        );
        assert!(
            validate_placement(
                RoomId::RigInterior,
                &grid,
                &machines,
                MachineKind::AutoDrill,
                grid.coord(6, 5).unwrap(),
                10,
            )
            .is_ok()
        );
    }

    #[test]
    fn machine_overclock_chain_fracking_and_exact_refunds() {
        let mut grid = TileGrid::new(RIG_INTERIOR_DIMS, Tile::Empty);
        grid.set_xy(5, 5, Tile::OreSeam);
        let mut machines = vec![
            Machine::new(EntityId(1), MachineKind::CronchPress, 6, 6, Dir::Right),
            Machine::new(EntityId(2), MachineKind::AutoDrill, 6, 5, Dir::Right),
        ];

        let mut relics = RelicSet::empty();
        relics.insert(RelicKind::ChainOverclock);
        relics.insert(RelicKind::FrackingDrills);

        let oc = slap_machine(&mut machines, 0, relics);
        assert_eq!(oc.len(), 2);
        assert_eq!(machines[0].overclock_ticks, 360);
        assert_eq!(machines[1].overclock_ticks, 360);

        let mut events = Vec::new();
        let mut produced_ore = 0usize;
        let mut frack_bolts = 0u16;
        for _ in 0..60 {
            let summary = tick_machines(
                RoomId::RigInterior,
                &grid,
                &mut machines,
                relics,
                &mut events,
            );
            produced_ore += summary.spawns.len();
            frack_bolts += summary.bonus_bolts;
        }
        assert_eq!(produced_ore, 1);
        assert_eq!(frack_bolts, 1);

        assert!(machines[0].ingest_raw(RawKind::Ore, relics));
        assert!(machines[0].ingest_raw(RawKind::Flora, relics));
        assert!(matches!(machines[0].work, MachineWork::Pressing { .. }));

        let demo = demolish_at(&mut machines, 7, 7).expect("demolish 2x2 via upper-right cell");
        assert_eq!(demo.refund_bolts, 6);
        assert_eq!(
            demo.popped_items,
            [
                Some(ItemKind::Raw(RawKind::Ore)),
                Some(ItemKind::Raw(RawKind::Flora))
            ]
        );
    }

    #[test]
    fn slime_pacify_chatter_emote_and_crown_aura() {
        assert_eq!(
            faction_relation(Species::GlowSlime, Species::ArmoredBeetle),
            FactionRelation::Prey
        );
        assert_eq!(
            faction_relation(Species::ArmoredBeetle, Species::RivalGoblin),
            FactionRelation::Hostile
        );
        assert_eq!(
            faction_relation(Species::RivalGoblin, Species::CaveGrub),
            FactionRelation::Hostile
        );
        assert_eq!(
            faction_relation(Species::CaveGrub, Species::RivalGoblin),
            FactionRelation::Prey
        );

        let grid = flat_test_grid();
        let mut rng = TickRng::new(7);
        let mut next_id = 100u32;
        let mut events = Vec::new();
        let mut machines = Vec::new();
        let mut burrows = Vec::new();

        let slime = Critter::new(
            EntityId(1),
            Caste::SlimeGrazer,
            SubPos::tile_floor_origin(6, 1),
            SubPos::tile_floor_origin(6, 1),
        );
        let crown = Critter::new(
            EntityId(2),
            Caste::SlimeCrown,
            SubPos::tile_floor_origin(7, 1),
            SubPos::tile_floor_origin(7, 1),
        );
        assert_eq!(slime.emote(), CreatureEmote::Forage);

        let bait = vec![EcologyItemSnapshot {
            index: 0,
            kind: ItemKind::Raw(RawKind::Flora),
            pos: SubPos::tile_floor_origin(6, 1),
        }];
        let mut critters = vec![slime, crown];
        {
            let mut ctx = EcologyContext {
                room: RoomId::RigInterior,
                tick: 1,
                grid: &grid,
                machines: &mut machines,
                items: &bait,
                player_pos: None,
            };
            let summary = tick_ecology(
                &mut ctx,
                &mut critters,
                &mut burrows,
                &mut rng,
                &mut next_id,
                &mut events,
            );
            assert_eq!(summary.consumed_item_indices, vec![0]);
        }
        assert_eq!(critters[0].emote(), CreatureEmote::Heart);
        assert!(critters[0].speech_ticks_left >= 18);
        assert!(critters[0].chatter_cooldown_ticks >= 90);
        assert!(events.iter().any(|ev| matches!(
            ev,
            SimEvent::CreatureChatter {
                species: Species::GlowSlime,
                caste: Caste::SlimeGrazer,
                emote: CreatureEmote::Heart,
                ..
            }
        )));

        let mut aura_critters = vec![slime, crown];
        let mut flora_spawned = 0usize;
        for t in 0..125u64 {
            let mut ctx = EcologyContext {
                room: RoomId::RigInterior,
                tick: t,
                grid: &grid,
                machines: &mut machines,
                items: &[],
                player_pos: None,
            };
            let summary = tick_ecology(
                &mut ctx,
                &mut aura_critters,
                &mut burrows,
                &mut rng,
                &mut next_id,
                &mut events,
            );
            flora_spawned += summary.spawned_items.len();
        }
        assert!(flora_spawned >= 1);
    }

    #[test]
    fn beetle_guard_charge_and_goblin_chef_broth() {
        let grid = flat_test_grid();
        let mut rng = TickRng::new(11);
        let mut next_id = 200u32;
        let mut events = Vec::new();
        let mut machines = Vec::new();
        let mut burrows = Vec::new();

        let mut guard = vec![Critter::new(
            EntityId(20),
            Caste::BeetleGuard,
            SubPos::tile_floor_origin(15, 1),
            SubPos::tile_floor_origin(15, 1),
        )];
        guard[0].behavior = CritterBehavior::Charge {
            dir: Dir::Right,
            ticks_remaining: 45,
        };
        for t in 0..40u64 {
            let mut ctx = EcologyContext {
                room: RoomId::RigInterior,
                tick: t,
                grid: &grid,
                machines: &mut machines,
                items: &[],
                player_pos: None,
            };
            tick_ecology(
                &mut ctx,
                &mut guard,
                &mut burrows,
                &mut rng,
                &mut next_id,
                &mut events,
            );
        }
        assert!(guard[0].is_stunned());
        assert_eq!(guard[0].emote(), CreatureEmote::Stun);

        let mut chef = vec![Critter::new(
            EntityId(30),
            Caste::GoblinChef,
            SubPos::tile_floor_origin(10, 1),
            SubPos::tile_floor_origin(10, 1),
        )];
        let camp_flora = vec![EcologyItemSnapshot {
            index: 0,
            kind: ItemKind::Raw(RawKind::Flora),
            pos: SubPos::tile_floor_origin(10, 1),
        }];
        let mut brewed = false;
        for t in 0..185u64 {
            let floor_items = if t == 0 { camp_flora.as_slice() } else { &[] };
            let mut ctx = EcologyContext {
                room: RoomId::RigInterior,
                tick: t,
                grid: &grid,
                machines: &mut machines,
                items: floor_items,
                player_pos: None,
            };
            let s = tick_ecology(
                &mut ctx,
                &mut chef,
                &mut burrows,
                &mut rng,
                &mut next_id,
                &mut events,
            );
            if t == 1 {
                assert_eq!(chef[0].emote(), CreatureEmote::Cook);
            }
            brewed |= s
                .spawned_items
                .iter()
                .any(|(k, _, _)| *k == ItemKind::GoblinBroth);
        }
        assert!(brewed);
    }

    #[test]
    fn goblin_jump_over_tinker_and_morale_shatter() {
        let mut dx = 0i32;
        let mut dy = 0i32;
        let mut peak_dy = 0i32;
        for t in 0..JUMP_OVER_TICKS {
            let (vx, vy) = jump_over_step(Dir::Right, t);
            dx += vx;
            dy += vy;
            peak_dy = peak_dy.max(dy);
        }
        assert_eq!((dx, peak_dy, dy), (768, 288, 0));

        let mut conv = Machine::new(EntityId(40), MachineKind::Conveyor, 10, 1, Dir::Right);
        tamper_machine(&mut conv);
        assert_eq!(conv.dir, Dir::Left);
        let mut press = Machine::new(EntityId(41), MachineKind::CronchPress, 12, 1, Dir::Right);
        tamper_machine(&mut press);
        assert_eq!(press.stall_ticks, 180);

        let grid = flat_test_grid();
        let mut rng = TickRng::new(13);
        let mut next_id = 300u32;
        let mut events = Vec::new();
        let mut burrows = Vec::new();

        let mut clan = vec![
            Critter::new(
                EntityId(50),
                Caste::GoblinWarchief,
                SubPos::tile_floor_origin(10, 1),
                SubPos::tile_floor_origin(10, 1),
            ),
            Critter::new(
                EntityId(51),
                Caste::GoblinScavenger,
                SubPos::tile_floor_origin(12, 1),
                SubPos::tile_floor_origin(12, 1),
            ),
        ];
        stun_critter(&mut clan, 0, RoomId::CavernWorld, &mut rng, &mut events);
        assert!(clan[1].morale_shatter_ticks > 0);
        assert_eq!(clan[1].emote(), CreatureEmote::Panic);
        assert!(events.iter().any(|ev| matches!(
            ev,
            SimEvent::LeaderDisrupted {
                caste: Caste::GoblinWarchief,
                ..
            }
        )));

        let mut jumper = vec![Critter::new(
            EntityId(60),
            Caste::GoblinScavenger,
            SubPos::tile_floor_origin(9, 1),
            SubPos::tile_floor_origin(9, 1),
        )];
        let mut trap_machines = vec![Machine::new(
            EntityId(61),
            MachineKind::Conveyor,
            10,
            1,
            Dir::Right,
        )];
        let mut ctx = EcologyContext {
            room: RoomId::RigInterior,
            tick: 1,
            grid: &grid,
            machines: &mut trap_machines,
            items: &[],
            player_pos: None,
        };
        tick_ecology(
            &mut ctx,
            &mut jumper,
            &mut burrows,
            &mut rng,
            &mut next_id,
            &mut events,
        );
        assert!(matches!(
            jumper[0].behavior,
            CritterBehavior::JumpOver { .. }
        ));
        assert_eq!(jumper[0].emote(), CreatureEmote::Alert);
    }

    #[test]
    fn three_rooms_transitions_and_cross_room_piping() {
        let mut world = start_world(99);
        assert_eq!(world.room(RoomId::CavernWorld).grid.dims(), CAVERN_DIMS);
        assert_eq!(
            world.room(RoomId::RigInterior).grid.dims(),
            RIG_INTERIOR_DIMS
        );
        assert_eq!(
            world.room(RoomId::ColonyVault).grid.dims(),
            COLONY_VAULT_DIMS
        );
        assert!(world.room(RoomId::RigInterior).grid.coord(28, 0).is_none());
        assert!(world.room(RoomId::ColonyVault).grid.coord(24, 0).is_none());

        let cap = world.head_stack_cap();
        assert!(
            world
                .player
                .head_stack
                .push(ItemKind::Raw(RawKind::Ore), cap)
        );
        world.player.pos = SubPos::tile_floor_origin(36, 19);
        world.step(InputFrame {
            buttons: InputButtons::ENTER_DOOR_PRESSED,
            ..InputFrame::default()
        });
        assert_eq!(world.active_room, RoomId::RigInterior);
        assert_eq!(world.player.head_stack.len(), 1);
        assert_eq!(
            world.player.head_stack.get(0),
            Some(ItemKind::Raw(RawKind::Ore))
        );
        assert_eq!(world.player.door_cooldown, 10);
        assert!(world.events.iter().any(|ev| matches!(
            ev,
            SimEvent::RoomChanged {
                from: RoomId::CavernWorld,
                to: RoomId::RigInterior
            }
        )));

        world.step(InputFrame {
            buttons: InputButtons::ENTER_DOOR_PRESSED,
            ..InputFrame::default()
        });
        assert_eq!(world.active_room, RoomId::RigInterior);

        let raw_id = world.alloc_id();
        world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .push(LooseItem {
                id: raw_id,
                kind: ItemKind::Raw(RawKind::Ore),
                pos: SubPos::tile_center(33, 19),
                vel: SubVel { vx: 0, vy: 0 },
                pickup_lock_ticks: 0,
                on_ground: true,
                player_dropped: false,
            });
        world.step(InputFrame::default());
        assert!(
            world.rooms[RoomId::RigInterior.index()]
                .loose_items
                .iter()
                .any(|it| it.kind == ItemKind::Raw(RawKind::Ore)
                    && it.pos.x.to_tile_floor() == 2
                    && it.pos.y.to_tile_floor() == 9)
        );

        let shell_id = world.alloc_id();
        world.rooms[RoomId::RigInterior.index()]
            .loose_items
            .push(LooseItem {
                id: shell_id,
                kind: ItemKind::Shell(ShellKind::SlagLance),
                pos: SubPos::tile_center(26, 7),
                vel: SubVel { vx: 0, vy: 0 },
                pickup_lock_ticks: 0,
                on_ground: true,
                player_dropped: false,
            });
        world.step(InputFrame::default());
        assert!(world.events.iter().any(|ev| matches!(
            ev,
            SimEvent::ShellFired {
                shell: ShellKind::SlagLance,
                from_breech: true
            }
        )));
        assert!(
            world
                .projectiles
                .iter()
                .any(|p| p.shell == Some(ShellKind::SlagLance))
        );
    }

    #[test]
    fn clash_power_flak_split_and_launch_deflection() {
        let mut events = Vec::new();
        let mut projs = vec![
            make_projectile(
                1,
                ProjectileOwner::Player,
                Some(ShellKind::SlagLance),
                46,
                3,
                30,
            ),
            make_projectile(2, ProjectileOwner::Rival, None, 46, 1, 8),
        ];
        resolve_clashes(&mut projs, &mut events);
        assert_eq!(projs.len(), 1);
        assert_eq!(projs[0].clash_power, 3);
        assert!(!projs[0].pierce_cp1_ready);

        projs.push(make_projectile(3, ProjectileOwner::Rival, None, 46, 2, 10));
        resolve_clashes(&mut projs, &mut events);
        assert_eq!(projs.len(), 1);
        assert_eq!(projs[0].clash_power, 1);

        let mut flak = vec![make_projectile(
            4,
            ProjectileOwner::Player,
            Some(ShellKind::FlakHopper),
            48,
            2,
            10,
        )];
        flak[0].pos.x = SubCoord(CHASM_MID_X);
        let mut next_id = 50;
        let mut relics = RelicSet::empty();
        relics.insert(RelicKind::ClusterFlak);
        split_flak_projectiles(&mut flak, relics, &mut next_id);
        assert_eq!(flak.len(), 5);

        let mut world = start_world(12);
        world.relics.insert(RelicKind::RicochetBunt);
        world.player.pos = SubPos::tile_center(40, 22);
        world.player.launch_dash_ticks = 10;
        world
            .projectiles
            .push(make_projectile(99, ProjectileOwner::Rival, None, 41, 2, 10));
        world.step(InputFrame::default());
        assert!(world.events.iter().any(|ev| matches!(
            ev,
            SimEvent::ShellDeflected {
                damage: 40,
                cp: 3,
                ..
            }
        )));
    }

    #[test]
    fn relic_draft_exhaustion_armor_and_siege_beam() {
        let mut rng = TickRng::new(12345);
        let mut owned = RelicSet::empty();
        for _ in 0..10 {
            for opt in roll_draft_offers(owned, &mut rng) {
                if let DraftOption::Relic(r) = opt {
                    assert!(!owned.has(r));
                    owned.insert(r);
                }
            }
        }
        assert_eq!(owned.count(), 12);
        assert_eq!(
            roll_draft_offers(owned, &mut rng),
            [DraftOption::SalvageCache; 3]
        );
        assert_eq!(owned.effective_rig_max_hp().get(), 90);
        assert_eq!(owned.head_stack_cap(), 4);
        assert_eq!(owned.press_cycle_ticks(false), 45);
        assert_eq!(owned.flak_shard_count(), 5);
        assert_eq!(owned.apply_player_shell_damage(20), 42);

        let mut kiln = spawn_dreadnought(nz_u16::<2>(), &mut rng);
        kiln.armor = 80;
        kiln.max_armor = 80;
        let mut events = Vec::new();
        apply_dreadnought_damage(
            &mut kiln,
            20,
            Some(ShellKind::CragSlug),
            RelicSet::empty(),
            &mut events,
        );
        assert_eq!(kiln.armor, 70);
        apply_dreadnought_damage(
            &mut kiln,
            30,
            Some(ShellKind::SlagLance),
            RelicSet::empty(),
            &mut events,
        );
        assert_eq!(kiln.armor, 10);

        let mut citadel = spawn_dreadnought(nz_u16::<3>(), &mut rng);
        citadel.siege_beam = SiegeBeamState::Charging {
            ticks_remaining: 200,
            stalls_applied: 0,
        };
        for _ in 0..3 {
            let imp = apply_dreadnought_damage(
                &mut citadel,
                20,
                Some(ShellKind::SporeSiphon),
                RelicSet::empty(),
                &mut events,
            );
            assert!(imp.lob_stunned_critter);
        }
        assert_eq!(
            citadel.siege_beam,
            SiegeBeamState::Charging {
                ticks_remaining: 380,
                stalls_applied: 2
            }
        );
        apply_dreadnought_damage(
            &mut citadel,
            70,
            Some(ShellKind::OverchargeCore),
            RelicSet::empty(),
            &mut events,
        );
        assert_eq!(citadel.siege_beam, SiegeBeamState::Inactive);
        assert_eq!(citadel.stun_ticks, 90);
    }

    #[test]
    fn gauntlet_endless_progression_and_all_five_affixes() {
        let mut world = start_world(77);
        for wave in 1..=3u16 {
            assert_eq!(world.dreadnought.wave.get(), wave);
            world.dreadnought.armor = 0;
            world.dreadnought.hp = 1;
            world.projectiles.push(make_projectile(
                500 + u32::from(wave),
                ProjectileOwner::Player,
                Some(ShellKind::CragSlug),
                54,
                2,
                25,
            ));
            world.step(InputFrame::default());
            if wave < 3 {
                assert!(matches!(world.phase, RunPhase::WaveTransition { .. }));
                for _ in 0..210 {
                    world.step(InputFrame::default());
                }
                assert!(matches!(world.phase, RunPhase::SalvageDraft { .. }));
                world.step(InputFrame {
                    draft_pick: Some(0),
                    ..InputFrame::default()
                });
                assert_eq!(world.phase, RunPhase::ActiveCombat);
            } else {
                assert_eq!(world.phase, RunPhase::VictoryChoice);
            }
        }

        world.step(InputFrame {
            buttons: InputButtons::CONTINUE_ENDLESS,
            ..InputFrame::default()
        });
        assert!(matches!(
            world.phase,
            RunPhase::SalvageDraft { next_wave, .. } if next_wave.get() == 4
        ));
        world.step(InputFrame {
            draft_pick: Some(0),
            ..InputFrame::default()
        });
        assert_eq!(world.dreadnought.wave.get(), 4);
        assert_eq!(world.dreadnought.kind, DreadnoughtKind::IronGullet);
        assert!(world.dreadnought.max_hp.get() > 120);

        let mut rng = TickRng::new(999);
        let mut all_affixes = AffixSet::empty();
        for a in DreadnoughtAffix::ALL {
            all_affixes.insert(a);
        }
        let mut boss = spawn_dreadnought(NonZeroU16::new(6).unwrap(), &mut rng);
        boss.affixes = all_affixes;
        assert!(effective_dreadnought_interval(&boss, RelicSet::empty()) < 150);
        let mut rig = BattleRigState { hp: 120 };
        let mut shots = Vec::new();
        let mut nid = 900u32;
        let mut events = Vec::new();
        boss.attack_timer = 1;
        boss.attack_index = 0;
        tick_dreadnought(
            &mut boss,
            &mut rig,
            RelicSet::empty(),
            &mut shots,
            &mut nid,
            &mut events,
        );
        assert!(shots.iter().any(|s| s.flight == FlightMode::Ballistic));
        assert!(boss.pending_stagger_shots >= 1);
    }

    #[test]
    fn strict_determinism_across_300_ticks() {
        let mut a = SimWorld::new(2026);
        let mut b = SimWorld::new(2026);
        let mut c = SimWorld::new(2027);

        let mut events_a = Vec::new();
        let mut events_b = Vec::new();

        for t in 0..300u32 {
            let input = match t {
                0 => InputFrame {
                    draft_pick: Some(1),
                    ..InputFrame::default()
                },
                10..=25 => InputFrame {
                    move_x: 1,
                    ..InputFrame::default()
                },
                30 => InputFrame {
                    buttons: InputButtons::CHOMP_PRESSED,
                    aim_tile: Some((26, 19)),
                    ..InputFrame::default()
                },
                50 => InputFrame {
                    buttons: InputButtons::SLURP_PRESSED,
                    ..InputFrame::default()
                },
                70 => InputFrame {
                    build_action: Some(BuildSelection::Machine(MachineKind::Conveyor)),
                    aim_tile: Some((24, 19)),
                    ..InputFrame::default()
                },
                100 => InputFrame {
                    buttons: InputButtons::THROW_PRESSED,
                    ..InputFrame::default()
                },
                _ => InputFrame::default(),
            };

            a.step(input);
            b.step(input);
            c.step(input);

            events_a.extend(a.drain_events());
            events_b.extend(b.drain_events());
            assert_eq!(a, b);
        }

        assert_eq!(events_a, events_b);
        assert_ne!(a, c);
        assert_eq!(RIG_MUZZLE_POS.x.to_tile_floor(), 41);
    }

    #[test]
    fn hazards_mend_slurry_cap_twin_stamp_vampiric_and_defeat() {
        let mut world = start_world(55);
        world.relics.insert(RelicKind::CrackedGlassCannon);
        world.relics.insert(RelicKind::CrackedMagmaBelts);
        world.relics.insert(RelicKind::TwinStamp);
        world.relics.insert(RelicKind::VampiricPress);
        world.rig.hp = 70;

        let mend_id = world.alloc_id();
        world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .push(LooseItem {
                id: mend_id,
                kind: ItemKind::Shell(ShellKind::MendSlurry),
                pos: SubPos::tile_center(33, 19),
                vel: SubVel { vx: 0, vy: 0 },
                pickup_lock_ticks: 0,
                on_ground: true,
                player_dropped: false,
            });
        world.step(InputFrame::default());
        assert_eq!(world.rig.hp, 90);

        let grid = flat_test_grid();
        let mut press = vec![Machine::new(
            EntityId(80),
            MachineKind::CronchPress,
            6,
            1,
            Dir::Right,
        )];
        let mut events = Vec::new();
        let mut non_critter_shells = 0usize;
        let mut non_critter_heal = 0u16;
        for _ in 0..2 {
            assert!(press[0].ingest_raw(RawKind::Ore, world.relics));
            assert!(press[0].ingest_raw(RawKind::Ore, world.relics));
            for _ in 0..95 {
                let s = tick_machines(
                    RoomId::CavernWorld,
                    &grid,
                    &mut press,
                    world.relics,
                    &mut events,
                );
                non_critter_shells += s.spawns.len();
                non_critter_heal += s.rig_heal_bonus;
            }
        }
        assert_eq!(non_critter_shells, 3);
        assert_eq!(non_critter_heal, 0);

        assert!(press[0].ingest_raw(RawKind::Ore, world.relics));
        assert!(press[0].ingest_raw(RawKind::Critter, world.relics));
        let mut critter_heal = 0u16;
        for _ in 0..95 {
            let s = tick_machines(
                RoomId::CavernWorld,
                &grid,
                &mut press,
                world.relics,
                &mut events,
            );
            critter_heal += s.rig_heal_bonus;
        }
        assert_eq!(critter_heal, 10);

        world.player.pos = SubPos::tile_floor_origin(28, 19);
        for _ in 0..46 {
            world.player.pos = SubPos::tile_floor_origin(28, 19);
            world.step(InputFrame::default());
        }
        assert!(world.player.daze_ticks > 0);

        let vault = world.room(RoomId::ColonyVault);
        assert_eq!(
            validate_placement(
                RoomId::ColonyVault,
                &vault.grid,
                &vault.machines,
                MachineKind::Conveyor,
                vault.grid.coord(5, 1).unwrap(),
                20,
            ),
            Err(PlacementError::ForbiddenInRoom)
        );

        world.rig.hp = 5;
        world.projectiles.push(make_projectile(
            777,
            ProjectileOwner::Rival,
            None,
            41,
            1,
            10,
        ));
        world.step(InputFrame::default());
        assert_eq!(world.phase, RunPhase::Defeat);
        assert!(
            world
                .events
                .iter()
                .any(|ev| matches!(ev, SimEvent::RunDefeat { .. }))
        );
    }

    #[test]
    fn head_stack_enforces_bounded_cap() {
        let mut stack = HeadStack::new();
        assert!(stack.push(ItemKind::Raw(RawKind::Ore), 3));
        assert!(stack.push(ItemKind::Raw(RawKind::Flora), 3));
        assert!(stack.push(ItemKind::Raw(RawKind::Critter), 3));
        assert!(!stack.push(ItemKind::GoblinBroth, 3));
        assert!(stack.push(ItemKind::GoblinBroth, 4));
        assert!(!stack.push(ItemKind::GoblinBroth, 99));
        assert_eq!(stack.len(), 4);
        assert_eq!(stack.pop(), Some(ItemKind::GoblinBroth));
        assert_eq!(stack.len(), 3);
    }

    #[test]
    fn end_to_end_drill_conveyor_press_hopper_damages_boss() {
        let mut world = start_world(42);
        let initial_boss_hp = world.dreadnought.hp;
        let initial_boss_armor = world.dreadnought.armor;
        let cav = &mut world.rooms[RoomId::CavernWorld.index()];
        cav.loose_items.clear();
        cav.grid.set_xy(21, 19, Tile::OreSeam);
        cav.grid.set_xy(21, 20, Tile::OreSeam);
        let drill_a = world.alloc_id();
        let drill_b = world.alloc_id();
        let conv_a = world.alloc_id();
        let conv_b = world.alloc_id();
        let conv_c = world.alloc_id();
        let cav = &mut world.rooms[RoomId::CavernWorld.index()];
        cav.machines.push(Machine::new(
            drill_a,
            MachineKind::AutoDrill,
            22,
            19,
            Dir::Right,
        ));
        cav.machines.push(Machine::new(
            drill_b,
            MachineKind::AutoDrill,
            22,
            20,
            Dir::Right,
        ));
        for (id, x) in [(conv_a, 23), (conv_b, 24), (conv_c, 25)] {
            cav.machines
                .push(Machine::new(id, MachineKind::Conveyor, x, 19, Dir::Right));
        }

        let mut pressed = false;
        let mut fired = false;
        let mut damaged = false;
        for t in 0..800u16 {
            let input = if t == 0 {
                InputFrame {
                    buttons: InputButtons::CHOMP_PRESSED,
                    aim_tile: Some((22, 19)),
                    ..InputFrame::default()
                }
            } else if t < 120 {
                InputFrame {
                    move_x: 1,
                    ..InputFrame::default()
                }
            } else {
                InputFrame::default()
            };
            world.step(input);
            for ev in world.drain_events() {
                if matches!(
                    ev,
                    SimEvent::CronchPressed {
                        shell: ShellKind::CragSlug,
                        ..
                    }
                ) {
                    pressed = true;
                } else if matches!(
                    ev,
                    SimEvent::ShellFired {
                        shell: ShellKind::CragSlug,
                        from_breech: false,
                    }
                ) {
                    fired = true;
                } else if matches!(ev, SimEvent::DreadnoughtDamaged { .. }) {
                    damaged = true;
                }
            }
            if damaged {
                break;
            }
        }
        assert!(pressed, "drill -> conveyor -> press must stamp CragSlug");
        assert!(fired, "conveyor -> hopper must fire CragSlug");
        assert!(damaged, "fired CragSlug must cross chasm and damage boss");
        assert!(
            world.dreadnought.hp < initial_boss_hp || world.dreadnought.armor < initial_boss_armor
        );
    }

    #[test]
    fn mortar_rain_hits_rig_and_chasm_drop_misses_and_flak_scales_linearly() {
        let mut world = start_world(77);
        world.dreadnought.affixes = AffixSet::empty();
        world
            .dreadnought
            .affixes
            .insert(DreadnoughtAffix::MortarRain);
        world.dreadnought.attack_timer = 1;
        world.dreadnought.attack_index = 2;
        world.rooms[RoomId::CavernWorld.index()].loose_items.clear();

        let start_hp = world.rig.hp;
        let mut mortar_hit = false;
        for _ in 0..90 {
            world.step(InputFrame::default());
            if world
                .drain_events()
                .into_iter()
                .any(|ev| matches!(ev, SimEvent::RigDamaged { amount: 8, .. }))
            {
                mortar_hit = true;
                break;
            }
        }
        assert!(mortar_hit && world.rig.hp < start_hp);

        let hp_before_chasm_drop = world.rig.hp;
        let short_id = world.alloc_id();
        world.projectiles.push(Projectile {
            id: short_id,
            owner: ProjectileOwner::Rival,
            shell: None,
            pos: SubPos::tile_center(48, 22),
            vel: SubVel { vx: 0, vy: -8 },
            flight: FlightMode::Ballistic,
            clash_power: 1,
            damage: 8,
            pierce_cp1_ready: false,
            split_pending: false,
            deflected: false,
            boarding: BoardingPayload::None,
        });
        for _ in 0..40 {
            world.step(InputFrame::default());
        }
        assert_eq!(world.rig.hp, hp_before_chasm_drop);

        let mut relics = RelicSet::empty();
        relics.insert(RelicKind::ClusterFlak);
        relics.insert(RelicKind::CrackedMagmaBelts);
        relics.insert(RelicKind::CrackedGlassCannon);
        let mut flak = vec![make_projectile(
            901,
            ProjectileOwner::Player,
            Some(ShellKind::FlakHopper),
            48,
            2,
            10,
        )];
        flak[0].pos.x = SubCoord(CHASM_MID_X);
        let mut nid = 950;
        split_flak_projectiles(&mut flak, relics, &mut nid);
        assert_eq!(flak.len(), 5);
        let volley_sum: u16 = flak.iter().map(|p| p.damage).sum();
        assert_eq!(volley_sum, 84);

        let mut pod_world = start_world(77);
        pod_world.dreadnought.affixes = AffixSet::empty();
        pod_world.dreadnought.attack_timer = 1;
        pod_world.dreadnought.attack_index = 2;
        pod_world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .clear();
        pod_world.step(InputFrame::default());
        assert!(
            pod_world
                .projectiles
                .iter()
                .any(|p| !matches!(p.boarding, BoardingPayload::None))
        );
        let slug_id = pod_world.alloc_id();
        pod_world.projectiles.push(make_projectile(
            slug_id.0,
            ProjectileOwner::Player,
            Some(ShellKind::CragSlug),
            42,
            2,
            25,
        ));
        let mut clashed = false;
        for _ in 0..60 {
            pod_world.step(InputFrame::default());
            if pod_world
                .drain_events()
                .into_iter()
                .any(|ev| matches!(ev, SimEvent::ShellClashed { .. }))
            {
                clashed = true;
                break;
            }
        }
        assert!(
            clashed,
            "BoardingPod must remain within interceptable clash height"
        );
    }

    #[test]
    fn movement_lift_descent_chasm_rescue_and_seam_drop() {
        let mut world = start_world(42);
        let start_y = world.player.pos.y.0;
        let mut peak_y = start_y;
        for t in 0..40u8 {
            let buttons = if t == 0 {
                InputButtons::JUMP_PRESSED.with(InputButtons::JUMP_HELD)
            } else {
                InputButtons::JUMP_HELD
            };
            world.step(InputFrame {
                buttons,
                ..InputFrame::default()
            });
            peak_y = peak_y.max(world.player.pos.y.0);
        }
        assert!(peak_y - start_y >= 2 * crate::TILE_SUB + crate::TILE_SUB / 2);

        world.player.pos = SubPos::tile_floor_origin(20, 19);
        world.player.vel = SubVel { vx: 0, vy: 0 };
        for _ in 0..35 {
            world.step(InputFrame {
                buttons: InputButtons::HOLD_DOWN,
                ..InputFrame::default()
            });
        }
        assert!(world.player.pos.y.to_tile_floor() < 16);

        world.player.pos = SubPos::tile_floor_origin(46, 2);
        world.player.vel = SubVel { vx: 0, vy: -32 };
        world.step(InputFrame::default());
        assert_eq!(world.player.pos.x.to_tile_floor(), 35);
        assert_eq!(world.player.pos.y.to_tile_floor(), 26);
        assert_eq!(world.player.daze_ticks, 30);

        let cav = &mut world.rooms[RoomId::CavernWorld.index()];
        cav.loose_items.clear();
        cav.grid.set_xy(15, 19, Tile::OreSeam);
        world.player.pos = SubPos::tile_floor_origin(13, 19);
        world.player.vel = SubVel { vx: 0, vy: 0 };
        world.player.facing = Dir::Right;
        world.step(InputFrame {
            buttons: InputButtons::CHOMP_PRESSED,
            aim_tile: Some((15, 19)),
            ..InputFrame::default()
        });
        let cav_room = world.room(RoomId::CavernWorld);
        assert_eq!(cav_room.loose_items.len(), 1);
        let dropped = &cav_room.loose_items[0];
        assert_eq!(dropped.pos.x.to_tile_floor(), 14);
        assert_eq!(dropped.pos.y.to_tile_floor(), 19);
        assert!(
            !cav_room
                .grid
                .is_solid_i32(dropped.pos.x.to_tile_floor(), dropped.pos.y.to_tile_floor())
        );

        let mut walled_grid = TileGrid::new(RIG_INTERIOR_DIMS, Tile::Empty);
        walled_grid.set_xy(5, 5, Tile::OreSeam);
        walled_grid.set_xy(7, 5, Tile::Bedrock);
        let drill_blocked_right =
            Machine::new(EntityId(1), MachineKind::AutoDrill, 6, 5, Dir::Right);
        assert_eq!(
            drill_blocked_right.safe_eject_tile(&walled_grid),
            (6, 6, None)
        );
        walled_grid.set_xy(7, 5, Tile::Empty);
        assert_eq!(
            drill_blocked_right.safe_eject_tile(&walled_grid),
            (7, 5, Some(Dir::Right))
        );
    }

    #[test]
    fn grounded_items_reach_guards_and_rig_interior_lower_breech() {
        let mut stable_world = start_world(42);
        stable_world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .clear();
        let item_id = stable_world.alloc_id();
        stable_world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .push(LooseItem {
                id: item_id,
                kind: ItemKind::Raw(RawKind::Ore),
                pos: SubPos::tile_center(15, 19),
                vel: SubVel { vx: 0, vy: 0 },
                pickup_lock_ticks: 0,
                on_ground: false,
                player_dropped: false,
            });
        for _ in 0..15 {
            stable_world.step(InputFrame::default());
        }
        for _ in 0..15 {
            stable_world.step(InputFrame::default());
            let it = &stable_world.rooms[RoomId::CavernWorld.index()].loose_items[0];
            assert!(
                it.on_ground,
                "grounded item must stay on ground without bouncing"
            );
            assert_eq!(it.pos.y.0, 19 * crate::TILE_SUB);
        }

        let bolts_before = stable_world.bolts;
        stable_world.step(InputFrame {
            build_action: Some(BuildSelection::Machine(MachineKind::AutoDrill)),
            aim_tile: Some((12, 30)),
            ..InputFrame::default()
        });
        assert_eq!(stable_world.bolts, bolts_before);

        stable_world.player.pos = SubPos::tile_floor_origin(31, 19);
        stable_world.player.facing = Dir::Left;
        let cap = stable_world.head_stack_cap();
        assert!(
            stable_world
                .player
                .head_stack
                .push(ItemKind::Raw(RawKind::Ore), cap)
        );
        let loose_before = stable_world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .len();
        stable_world.step(InputFrame {
            buttons: InputButtons::THROW_PRESSED,
            aim_tile: Some((29, 19)),
            ..InputFrame::default()
        });
        assert!(
            stable_world.rooms[RoomId::CavernWorld.index()]
                .loose_items
                .len()
                > loose_before
        );

        let mut rig_world = start_world(99);
        for x in 2..=25u16 {
            let cid = rig_world.alloc_id();
            rig_world.rooms[RoomId::RigInterior.index()]
                .machines
                .push(Machine::new(cid, MachineKind::Conveyor, x, 7, Dir::Right));
        }
        let raw_id = rig_world.alloc_id();
        rig_world.rooms[RoomId::CavernWorld.index()]
            .loose_items
            .push(LooseItem {
                id: raw_id,
                kind: ItemKind::Raw(RawKind::Ore),
                pos: SubPos::tile_center(33, 19),
                vel: SubVel { vx: 0, vy: 0 },
                pickup_lock_ticks: 0,
                on_ground: true,
                player_dropped: false,
            });
        let mut fired_lower_breech = false;
        for _ in 0..600 {
            rig_world.step(InputFrame::default());
            if rig_world.drain_events().into_iter().any(|ev| {
                matches!(
                    ev,
                    SimEvent::ShellFired {
                        shell: ShellKind::JunkClod,
                        from_breech: true
                    }
                )
            }) {
                fired_lower_breech = true;
                break;
            }
        }
        assert!(
            fired_lower_breech,
            "piped item must automate straight to RigInterior lower breech (26, 7)"
        );
    }

    #[test]
    fn live_cavern_ecology_grazes_kicks_ore_brews_broth_and_respects_ledges() {
        let mut world = start_world(42);
        let mut slime_grazed = false;
        let mut beetle_kicked_ore = false;
        let mut broth_brewed = false;
        let mut chatter_seen = false;
        for _ in 0..500 {
            world.step(InputFrame::default());
            for ev in world.drain_events() {
                if matches!(ev, SimEvent::CreatureChatter { .. }) {
                    chatter_seen = true;
                }
            }
            let cav = world.room(RoomId::CavernWorld);
            if cav
                .loose_items
                .iter()
                .any(|it| it.kind == ItemKind::Raw(RawKind::Flora) && it.pos.y.to_tile_floor() == 6)
            {
                slime_grazed = true;
            }
            if cav.loose_items.iter().any(|it| {
                it.kind == ItemKind::Raw(RawKind::Ore)
                    && it.pos.y.to_tile_floor() == 6
                    && it.vel.vx != 0
            }) {
                beetle_kicked_ore = true;
            }
            if cav
                .loose_items
                .iter()
                .any(|it| it.kind == ItemKind::GoblinBroth)
            {
                broth_brewed = true;
            }
        }
        assert!(slime_grazed, "Slimes must graze floor-adjacent FloraPatch");
        assert!(beetle_kicked_ore, "Beetles must mine and kick Ore backward");
        assert!(
            broth_brewed,
            "GoblinScavenger + GoblinChef must haul and brew GoblinBroth"
        );
        assert!(chatter_seen, "Colonies must emit CreatureChatter");

        let tinker = world
            .room(RoomId::CavernWorld)
            .critters
            .iter()
            .find(|c| c.caste == Caste::GoblinTinker)
            .expect("GoblinTinker must remain in CavernWorld");
        assert_eq!(
            tinker.pos.y.to_tile_floor(),
            12,
            "GoblinTinker must turn at ledges instead of falling off x=20 shaft"
        );

        let swarm_seed = (0..256u64)
            .find(|&s| CavernArchetype::from_seed(s) == CavernArchetype::SwarmCatacombs)
            .expect("SwarmCatacombs seed exists");
        let swarm = SimWorld::new(swarm_seed);
        let grid = &swarm.room(RoomId::CavernWorld).grid;
        assert_eq!(grid.get_xy(5, 6), Some(Tile::FloraPatch));
        assert!(grid.is_solid_i32(16, 11));
    }

    #[test]
    fn pacified_slime_shattered_goblin_and_broth_provenance() {
        let mut world = start_world(42);
        let cav_idx = RoomId::CavernWorld.index();
        let slime_id = world.alloc_id();
        let mut pacified_slime = Critter::new(
            slime_id,
            Caste::SlimeGrazer,
            SubPos::tile_floor_origin(15, 19),
            SubPos::tile_floor_origin(15, 19),
        );
        pacified_slime.behavior = CritterBehavior::Pacified {
            ticks_remaining: 90,
        };
        world.rooms[cav_idx].critters.push(pacified_slime);
        world.player.pos = SubPos::tile_floor_origin(15, 19);
        world.step(InputFrame {
            buttons: InputButtons::SLURP_PRESSED,
            ..InputFrame::default()
        });
        assert!(
            world
                .player
                .head_stack
                .iter()
                .any(|it| it == ItemKind::Raw(RawKind::Critter))
        );

        let gob_id = world.alloc_id();
        let mut shattered = Critter::new(
            gob_id,
            Caste::GoblinScavenger,
            SubPos::tile_floor_origin(29, 19),
            SubPos::tile_floor_origin(29, 19),
        );
        shattered.morale_shatter_ticks = 120;
        shattered.behavior = CritterBehavior::Flee {
            away_dir: Dir::Left,
            ticks: 120,
        };
        world.rooms[cav_idx].critters.push(shattered);
        let start_x = shattered.pos.x.0;
        world.step(InputFrame::default());
        let moved = world.rooms[cav_idx]
            .critters
            .iter()
            .find(|c| c.id == gob_id)
            .expect("shattered goblin remains on belt");
        assert!(
            moved.pos.x.0 > start_x - 18,
            "Conveyor must pull morale-shattered goblins"
        );

        world.player.head_stack.pop();
        let broth_id = world.alloc_id();
        world.rooms[cav_idx].loose_items.push(LooseItem {
            id: broth_id,
            kind: ItemKind::GoblinBroth,
            pos: SubPos::tile_floor_origin(14, 19),
            vel: SubVel { vx: 0, vy: 0 },
            pickup_lock_ticks: 0,
            on_ground: true,
            player_dropped: false,
        });
        world.step(InputFrame {
            buttons: InputButtons::SLURP_PRESSED,
            ..InputFrame::default()
        });
        assert!(world.drain_events().into_iter().any(|ev| matches!(
            ev,
            SimEvent::ItemScooped {
                item: ItemKind::GoblinBroth,
                from_player_drop: false,
                ..
            }
        )));
        world.step(InputFrame {
            buttons: InputButtons::THROW_PRESSED,
            aim_tile: Some((14, 19)),
            ..InputFrame::default()
        });
        world.step(InputFrame {
            buttons: InputButtons::SLURP_PRESSED,
            ..InputFrame::default()
        });
        assert!(world.drain_events().into_iter().any(|ev| matches!(
            ev,
            SimEvent::ItemScooped {
                item: ItemKind::GoblinBroth,
                from_player_drop: true,
                ..
            }
        )));
    }

    #[test]
    fn warchief_single_disruption_specialist_respawn_and_player_polish() {
        let mut world = start_world(42);
        let cav_idx = RoomId::CavernWorld.index();
        let mut leader_events = 0usize;
        let warchief_pos = world.rooms[cav_idx]
            .critters
            .iter()
            .find(|c| c.caste == Caste::GoblinWarchief)
            .expect("Warchief present")
            .pos;
        world.player.pos = warchief_pos;
        world.step(InputFrame {
            buttons: InputButtons::CHOMP_PRESSED,
            aim_tile: Some((
                u16::try_from(warchief_pos.x.to_tile_floor()).unwrap(),
                u16::try_from(warchief_pos.y.to_tile_floor()).unwrap(),
            )),
            ..InputFrame::default()
        });
        leader_events += world
            .drain_events()
            .into_iter()
            .filter(|ev| {
                matches!(
                    ev,
                    SimEvent::LeaderDisrupted {
                        caste: Caste::GoblinWarchief,
                        ..
                    }
                )
            })
            .count();
        world.step(InputFrame {
            buttons: InputButtons::SLURP_PRESSED,
            ..InputFrame::default()
        });
        leader_events += world
            .drain_events()
            .into_iter()
            .filter(|ev| {
                matches!(
                    ev,
                    SimEvent::LeaderDisrupted {
                        caste: Caste::GoblinWarchief,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(leader_events, 1, "Bonk + slurp must not double-disrupt");

        assert!(
            !world.rooms[cav_idx]
                .critters
                .iter()
                .any(|c| c.caste == Caste::GoblinWarchief)
        );
        world.dreadnought.armor = 0;
        world.dreadnought.hp = 1;
        world.projectiles.push(make_projectile(
            999,
            ProjectileOwner::Player,
            Some(ShellKind::CragSlug),
            54,
            2,
            25,
        ));
        world.step(InputFrame::default());
        assert!(
            world.rooms[cav_idx]
                .critters
                .iter()
                .any(|c| c.caste == Caste::GoblinWarchief),
            "Missing colony specialists must respawn on wave clear"
        );

        world.player.launch_dash_ticks = 1;
        world.player.launch_sweet_spot = true;
        world.player.head_stack = HeadStack::new();
        world.player.pos = SubPos::tile_floor_origin(29, 19);
        world.step(InputFrame::default());
        assert!(!world.player.launch_sweet_spot);
        assert!(
            world.player.head_stack.is_empty(),
            "Passive auto-pickup must not steal items riding conveyors"
        );
    }
}
