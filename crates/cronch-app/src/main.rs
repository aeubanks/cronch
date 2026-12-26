mod input;
mod render;
mod sprites;

use bevy::prelude::*;
use bevy::window::WindowResolution;
use cronch_core::{SimEvent, SimWorld};

use crate::input::{InputLatch, ResetCommand};

const INITIAL_SEED: u64 = 0xC00C_4001_2026_0001;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum SimSet {
    Step,
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum AppSet {
    Input,
    RenderSync,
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

fn next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xD1B5_4A32_D192_ED03)
}

fn setup_sim(mut commands: Commands) {
    commands.insert_resource(SimResource {
        state: SimWorld::new(INITIAL_SEED),
    });
}

fn step_sim(
    mut sim: ResMut<SimResource>,
    mut latch: ResMut<InputLatch>,
    mut event_queue: ResMut<SimEventQueue>,
) {
    if let Some(reset) = latch.take_reset_command() {
        let seed = match reset {
            ResetCommand::SameSeed => sim.state.seed,
            ResetCommand::NewSeed => next_seed(sim.state.seed),
        };
        sim.state = SimWorld::new(seed);
        latch.clear_edges();
        event_queue.events.clear();
        return;
    }

    let frame = latch.consume_input_frame(&sim.state.active_room_state().grid);
    sim.state.step(frame);
    let mut drained = sim.state.drain_events();
    event_queue.events.append(&mut drained);
}

fn clear_sim_events(mut event_queue: ResMut<SimEventQueue>) {
    event_queue.events.clear();
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.071, 0.063, 0.102)))
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .init_resource::<InputLatch>()
        .init_resource::<SimEventQueue>()
        .add_plugins(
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
        )
        .configure_sets(
            Update,
            (AppSet::Input, AppSet::RenderSync, AppSet::ClearEvents).chain(),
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
                )
                    .chain()
                    .in_set(AppSet::Input),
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
