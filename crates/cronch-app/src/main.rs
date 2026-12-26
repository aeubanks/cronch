mod audio;
mod hud;
mod input;
mod juice;
mod render;
mod sprites;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::WindowResolution;
use cronch_core::{Caste, EntityId, ItemKind, SimEvent, SimWorld};

use crate::audio::{AudioMuteState, CronchAudioPlugin, PlayCritterVoice, PlaySfx, SfxKind};
use crate::hud::{
    DisruptionKind, EcosystemDisruption, HudAction, HudPlugin, HudSimContext, HudViewState,
};
use crate::input::{BuildTool, InputLatch, ResetCommand};
use crate::juice::JuiceState;
use crate::render::{TILE_PX, sub_to_world};

const INITIAL_SEED: u64 = 0xC00C_4001_2026_0001;
const PLAYER_RIG_IMPACT_POS: Vec2 = Vec2::new(38.0 * TILE_PX, 22.5 * TILE_PX);
const RIVAL_RIG_IMPACT_POS: Vec2 = Vec2::new(56.0 * TILE_PX, 22.5 * TILE_PX);
const RIVAL_MUZZLE_IMPACT_POS: Vec2 = Vec2::new(54.0 * TILE_PX, 22.5 * TILE_PX);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum SimSet {
    Step,
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum AppSet {
    Input,
    SimBridge,
    RenderSync,
    PostRender,
    ClearEvents,
}

#[derive(Resource)]
pub(crate) struct SimResource {
    pub(crate) state: SimWorld,
}

#[derive(Resource, Default)]
pub(crate) struct SimEventQueue {
    pub(crate) events: Vec<SimEvent>,
}

#[derive(Resource, Default)]
struct HudRuntimeState {
    last_bounty_bolts: u16,
}

impl HudRuntimeState {
    fn clear(&mut self) {
        self.last_bounty_bolts = 0;
    }
}

fn next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xD1B5_4A32_D192_ED03)
}

fn setup_sim(mut commands: Commands) {
    let state = SimWorld::new(INITIAL_SEED);
    let initial_hud = HudViewState::from_sim(
        &state,
        HudSimContext {
            selected_machine: None,
            muted: false,
            last_bounty_bolts: 0,
        },
    );
    commands.insert_resource(SimResource { state });
    commands.insert_resource(initial_hud);
}

fn step_sim(
    mut sim: ResMut<SimResource>,
    mut latch: ResMut<InputLatch>,
    mut juice: ResMut<JuiceState>,
    mut hud_runtime: ResMut<HudRuntimeState>,
    mut event_queue: ResMut<SimEventQueue>,
) {
    if let Some(reset) = latch.take_reset_command() {
        let seed = match reset {
            ResetCommand::SameSeed => sim.state.seed,
            ResetCommand::NewSeed => next_seed(sim.state.seed),
        };
        sim.state = SimWorld::new(seed);
        juice.clear();
        hud_runtime.clear();
        latch.clear_edges();
        event_queue.events.clear();
        return;
    }

    if juice.step_fixed_tick(1.0 / 60.0) {
        return;
    }

    let frame = latch.consume_input_frame(&sim.state.active_room_state().grid);
    sim.state.step(frame);
    let mut drained = sim.state.drain_events();
    event_queue.events.append(&mut drained);
}

fn apply_hud_actions(mut actions: MessageReader<HudAction>, mut latch: ResMut<InputLatch>) {
    for action in actions.read().copied() {
        match action {
            HudAction::SelectMachine(kind) => latch.toggle_machine(kind),
            HudAction::PickRelic(slot) => latch.draft_choice = Some(slot),
            HudAction::ContinueEndless => latch.latch_continue_endless(),
            HudAction::NewRun | HudAction::NewSeed => latch.latch_reset_new_seed(),
            HudAction::RetrySameSeed => latch.latch_reset_same_seed(),
            HudAction::ToggleMute => {}
        }
    }
}

#[derive(SystemParam)]
struct SimBridgeOutputs<'w> {
    juice: ResMut<'w, JuiceState>,
    hud_runtime: ResMut<'w, HudRuntimeState>,
    hud_view: ResMut<'w, HudViewState>,
    sfx: MessageWriter<'w, PlaySfx>,
    voices: MessageWriter<'w, PlayCritterVoice>,
    disruptions: MessageWriter<'w, EcosystemDisruption>,
}

fn bridge_sim_events(
    sim: Res<SimResource>,
    latch: Res<InputLatch>,
    mute: Res<AudioMuteState>,
    event_queue: Res<SimEventQueue>,
    mut out: SimBridgeOutputs,
) {
    let world = &sim.into_inner().state;
    let latch = latch.into_inner();
    let muted = mute.into_inner().is_muted();
    let events = &event_queue.into_inner().events;

    for &event in events {
        apply_juice_for_event(world, event, &mut out.juice);
        emit_audio_and_disruptions(
            world,
            event,
            &mut out.hud_runtime,
            &mut out.sfx,
            &mut out.voices,
            &mut out.disruptions,
        );
    }

    let selected_machine = latch.selected_tool.and_then(BuildTool::machine_kind);
    *out.hud_view = HudViewState::from_sim(
        world,
        HudSimContext {
            selected_machine,
            muted,
            last_bounty_bolts: out.hud_runtime.last_bounty_bolts,
        },
    );
}

fn apply_juice_for_event(world: &SimWorld, event: SimEvent, juice: &mut JuiceState) {
    match event {
        SimEvent::RockShattered {
            room,
            x,
            y,
            dropped,
        } if room == world.active_room => {
            juice.on_pick_chomp(
                (f32::from(x) + 0.5) * TILE_PX,
                (f32::from(y) + 0.5) * TILE_PX,
                dropped.is_none(),
            );
        }
        SimEvent::CronchPressed {
            room,
            x,
            y,
            twin_bonus,
            ..
        } if room == world.active_room => {
            let machine_id = world
                .room(room)
                .machines
                .iter()
                .find(|m| m.x == x && m.y == y)
                .map_or(EntityId(0), |m| m.id);
            juice.on_press_stamp(
                (f32::from(x) + 1.0) * TILE_PX,
                (f32::from(y) + 1.0) * TILE_PX,
                machine_id,
                twin_bonus,
            );
        }
        SimEvent::ShellClashed { x, y, cp_cancelled } => {
            juice.on_shell_clash(sub_to_world(x.0), sub_to_world(y.0), cp_cancelled);
        }
        SimEvent::ShellDeflected { x, y, cp, .. } => {
            juice.on_shell_clash(sub_to_world(x.0), sub_to_world(y.0), cp);
        }
        SimEvent::RigDamaged { amount, .. } => {
            juice.on_rig_damaged(PLAYER_RIG_IMPACT_POS.x, PLAYER_RIG_IMPACT_POS.y, amount);
        }
        SimEvent::DreadnoughtDamaged {
            amount,
            armor_absorbed,
            ..
        } => {
            juice.on_boss_hit(
                RIVAL_RIG_IMPACT_POS.x,
                RIVAL_RIG_IMPACT_POS.y,
                amount.saturating_add(armor_absorbed) >= 40,
            );
        }
        SimEvent::DreadnoughtDefeated { .. } => {
            juice.on_boss_hit(RIVAL_RIG_IMPACT_POS.x, RIVAL_RIG_IMPACT_POS.y, true);
        }
        SimEvent::SiegeBeamInterrupted { .. } => {
            juice.on_siege_beam_interrupted(RIVAL_MUZZLE_IMPACT_POS.x, RIVAL_MUZZLE_IMPACT_POS.y);
        }
        SimEvent::CritterStunned { room, id, caste } if room == world.active_room => {
            if let Some(c) = world.room(room).critters.iter().find(|c| c.id == id) {
                juice.on_critter_stunned(
                    sub_to_world(c.pos.x.0),
                    sub_to_world(c.pos.y.0) + 16.0,
                    id,
                    caste.species(),
                );
            }
        }
        SimEvent::RockShattered { .. }
        | SimEvent::CronchPressed { .. }
        | SimEvent::CritterStunned { .. }
        | SimEvent::ShellFired { .. }
        | SimEvent::DreadnoughtArrived { .. }
        | SimEvent::CreatureChatter { .. }
        | SimEvent::LeaderDisrupted { .. }
        | SimEvent::ItemScooped { .. }
        | SimEvent::Overclocked { .. }
        | SimEvent::MachinePlaced { .. }
        | SimEvent::MachineDemolished { .. }
        | SimEvent::RoomChanged { .. }
        | SimEvent::DraftResolved { .. }
        | SimEvent::RunVictoryChoice { .. }
        | SimEvent::RigHealed { .. }
        | SimEvent::RunDefeat { .. } => {}
    }
}

fn emit_audio_and_disruptions(
    world: &SimWorld,
    event: SimEvent,
    hud_runtime: &mut HudRuntimeState,
    sfx: &mut MessageWriter<PlaySfx>,
    voices: &mut MessageWriter<PlayCritterVoice>,
    disruptions: &mut MessageWriter<EcosystemDisruption>,
) {
    match event {
        SimEvent::RockShattered { .. }
        | SimEvent::CritterStunned { .. }
        | SimEvent::MachineDemolished { .. } => {
            sfx.write(PlaySfx(SfxKind::PickChomp));
        }
        SimEvent::CronchPressed { .. } => {
            sfx.write(PlaySfx(SfxKind::PressStamp));
        }
        SimEvent::ShellFired { .. } => {
            sfx.write(PlaySfx(SfxKind::CannonFire));
        }
        SimEvent::ShellClashed { .. }
        | SimEvent::ShellDeflected { .. }
        | SimEvent::SiegeBeamInterrupted { .. } => {
            sfx.write(PlaySfx(SfxKind::ClashRing));
        }
        SimEvent::RigDamaged { .. } | SimEvent::DreadnoughtDamaged { .. } => {
            sfx.write(PlaySfx(SfxKind::RigImpact));
        }
        SimEvent::DreadnoughtDefeated { bolts_awarded, .. } => {
            hud_runtime.last_bounty_bolts = bolts_awarded;
            sfx.write(PlaySfx(SfxKind::Fanfare));
        }
        SimEvent::DreadnoughtArrived { .. } => {
            sfx.write(PlaySfx(SfxKind::LeaderAlert));
        }
        SimEvent::CreatureChatter {
            id,
            caste,
            emote,
            room,
            ..
        } if room == world.active_room => {
            voices.write(PlayCritterVoice {
                critter_id: id.0,
                caste,
                emote,
            });
        }
        SimEvent::LeaderDisrupted { caste, .. } => {
            sfx.write(PlaySfx(SfxKind::LeaderAlert));
            match caste {
                Caste::SlimeCrown => {
                    disruptions.write(EcosystemDisruption {
                        kind: DisruptionKind::SlimeBloomBroken,
                    });
                }
                Caste::GoblinWarchief | Caste::BeetleMatriarch => {
                    disruptions.write(EcosystemDisruption {
                        kind: DisruptionKind::GoblinMoraleShattered,
                    });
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
        SimEvent::ItemScooped { item, .. } => {
            if item == ItemKind::GoblinBroth {
                sfx.write(PlaySfx(SfxKind::BrothSlurp));
                disruptions.write(EcosystemDisruption {
                    kind: DisruptionKind::BrothStolen,
                });
            } else {
                sfx.write(PlaySfx(SfxKind::DrillTick));
            }
        }
        SimEvent::Overclocked { .. } | SimEvent::MachinePlaced { .. } => {
            sfx.write(PlaySfx(SfxKind::DrillTick));
        }
        SimEvent::RoomChanged { .. } => {
            sfx.write(PlaySfx(SfxKind::HatchTransition));
        }
        SimEvent::DraftResolved { .. } => {
            sfx.write(PlaySfx(SfxKind::RelicDraft));
        }
        SimEvent::RunVictoryChoice { .. } => {
            sfx.write(PlaySfx(SfxKind::Fanfare));
        }
        SimEvent::CreatureChatter { .. }
        | SimEvent::RigHealed { .. }
        | SimEvent::RunDefeat { .. } => {}
    }
}

fn clear_sim_events(mut event_queue: ResMut<SimEventQueue>) {
    event_queue.events.clear();
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.071, 0.063, 0.102)))
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .init_resource::<InputLatch>()
        .init_resource::<JuiceState>()
        .init_resource::<HudRuntimeState>()
        .init_resource::<SimEventQueue>()
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "CRONCH".to_string(),
                        resolution: WindowResolution::new(1280, 720),
                        resizable: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
            CronchAudioPlugin,
            HudPlugin,
        ))
        .configure_sets(
            Update,
            (
                AppSet::Input,
                AppSet::SimBridge,
                AppSet::RenderSync,
                AppSet::PostRender,
                AppSet::ClearEvents,
            )
                .chain(),
        )
        .add_systems(Startup, (setup_sim, render::setup_renderer).chain())
        .add_systems(FixedUpdate, step_sim.in_set(SimSet::Step))
        .add_systems(
            Update,
            (
                (
                    input::clear_input_on_focus_loss,
                    input::update_cursor_world,
                    input::capture_input,
                    hud::handle_hud_hotkeys,
                    apply_hud_actions,
                    audio::apply_hud_mute,
                )
                    .chain()
                    .in_set(AppSet::Input),
                bridge_sim_events.in_set(AppSet::SimBridge),
                (
                    render::sync_events_and_camera,
                    render::sync_tile_grid,
                    render::sync_world_entities,
                    render::sync_critters_and_talk,
                )
                    .chain()
                    .in_set(AppSet::RenderSync),
                clear_sim_events.in_set(AppSet::ClearEvents),
            ),
        )
        .run();
}
