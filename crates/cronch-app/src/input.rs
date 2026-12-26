use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button as UiButton;
use bevy::window::{PrimaryWindow, WindowFocused};
use cronch_core::{
    BuildSelection, InputButtons, InputFrame, MachineKind, RunPhase, TileCoord, TileGrid,
};

use crate::SimResource;
use crate::render::TILE_PX;

const HELD_LEFT: u8 = 1 << 0;
const HELD_RIGHT: u8 = 1 << 1;
const HELD_DOWN: u8 = 1 << 2;
const HELD_JUMP: u8 = 1 << 3;
const HELD_LAUNCH: u8 = 1 << 4;

const EDGE_JUMP: u16 = 1 << 0;
const EDGE_DOOR: u16 = 1 << 1;
const EDGE_LAUNCH_RELEASED: u16 = 1 << 2;
const EDGE_CHOMP: u16 = 1 << 3;
const EDGE_THROW: u16 = 1 << 4;
const EDGE_SLURP: u16 = 1 << 5;
const EDGE_BUILD_TRIGGER: u16 = 1 << 6;
const EDGE_RESET_NEW_SEED: u16 = 1 << 7;
const EDGE_RESET_SAME_SEED: u16 = 1 << 8;
const EDGE_CONTINUE_ENDLESS: u16 = 1 << 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuildTool {
    Conveyor,
    PneumaticLift,
    AutoDrill,
    CronchPress,
    Demolish,
}

impl BuildTool {
    #[must_use]
    pub(crate) const fn machine_kind(self) -> Option<MachineKind> {
        match self {
            Self::Conveyor => Some(MachineKind::Conveyor),
            Self::PneumaticLift => Some(MachineKind::PneumaticLift),
            Self::AutoDrill => Some(MachineKind::AutoDrill),
            Self::CronchPress => Some(MachineKind::CronchPress),
            Self::Demolish => None,
        }
    }

    #[must_use]
    pub(crate) const fn to_selection(self) -> BuildSelection {
        match self.machine_kind() {
            Some(kind) => BuildSelection::Machine(kind),
            None => BuildSelection::Demolish,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResetCommand {
    NewSeed,
    SameSeed,
}

#[derive(Resource)]
pub(crate) struct InputLatch {
    window_focused: bool,
    held_mask: u8,
    edge_mask: u16,
    pub(crate) draft_choice: Option<u8>,
    pub(crate) selected_tool: Option<BuildTool>,
    pub(crate) cursor_world: Option<Vec2>,
}

impl Default for InputLatch {
    fn default() -> Self {
        Self {
            window_focused: true,
            held_mask: 0,
            edge_mask: 0,
            draft_choice: None,
            selected_tool: None,
            cursor_world: None,
        }
    }
}

impl InputLatch {
    #[must_use]
    pub(crate) const fn is_window_focused(&self) -> bool {
        self.window_focused
    }

    pub(crate) fn set_window_focused(&mut self, focused: bool) {
        self.window_focused = focused;
        if !focused {
            self.clear_held_and_edges();
        }
    }

    pub(crate) fn toggle_machine(&mut self, kind: MachineKind) {
        let tool = match kind {
            MachineKind::Conveyor => BuildTool::Conveyor,
            MachineKind::PneumaticLift => BuildTool::PneumaticLift,
            MachineKind::AutoDrill => BuildTool::AutoDrill,
            MachineKind::CronchPress => BuildTool::CronchPress,
        };
        self.toggle_tool(tool);
    }

    pub(crate) fn latch_continue_endless(&mut self) {
        self.latch_edge(EDGE_CONTINUE_ENDLESS);
    }

    pub(crate) fn latch_reset_new_seed(&mut self) {
        self.latch_edge(EDGE_RESET_NEW_SEED);
    }

    pub(crate) fn latch_reset_same_seed(&mut self) {
        self.latch_edge(EDGE_RESET_SAME_SEED);
    }

    pub(crate) fn clear_held_and_edges(&mut self) {
        self.held_mask = 0;
        self.clear_edges();
    }

    pub(crate) fn clear_edges(&mut self) {
        self.edge_mask = 0;
        self.draft_choice = None;
    }

    fn set_held(&mut self, bit: u8, active: bool) {
        if active {
            self.held_mask |= bit;
        } else {
            self.held_mask &= !bit;
        }
    }

    const fn has_held(&self, bit: u8) -> bool {
        (self.held_mask & bit) != 0
    }

    fn latch_edge(&mut self, bit: u16) {
        self.edge_mask |= bit;
    }

    const fn has_edge(&self, bit: u16) -> bool {
        (self.edge_mask & bit) != 0
    }

    pub(crate) fn take_reset_command(&mut self) -> Option<ResetCommand> {
        if self.has_edge(EDGE_RESET_SAME_SEED) {
            self.edge_mask &= !(EDGE_RESET_SAME_SEED | EDGE_RESET_NEW_SEED);
            Some(ResetCommand::SameSeed)
        } else if self.has_edge(EDGE_RESET_NEW_SEED) {
            self.edge_mask &= !EDGE_RESET_NEW_SEED;
            Some(ResetCommand::NewSeed)
        } else {
            None
        }
    }

    #[must_use]
    pub(crate) fn consume_input_frame(&mut self, grid: &TileGrid) -> InputFrame {
        let left = self.has_held(HELD_LEFT);
        let right = self.has_held(HELD_RIGHT);
        let move_x = match (left, right) {
            (true, false) => -1,
            (false, true) => 1,
            _ => 0,
        };
        let aim_tile =
            cursor_tile_for_grid(self.cursor_world, grid).map(|coord| (coord.x(), coord.y()));
        let build_action = if self.has_edge(EDGE_BUILD_TRIGGER) {
            self.selected_tool.map(BuildTool::to_selection)
        } else {
            None
        };
        let mut buttons = InputButtons::empty();
        if self.has_held(HELD_DOWN) {
            buttons = buttons.with(InputButtons::HOLD_DOWN);
        }
        if self.has_edge(EDGE_JUMP) {
            buttons = buttons.with(InputButtons::JUMP_PRESSED);
        }
        if self.has_held(HELD_JUMP) {
            buttons = buttons.with(InputButtons::JUMP_HELD);
        }
        if self.has_edge(EDGE_DOOR) {
            buttons = buttons.with(InputButtons::ENTER_DOOR_PRESSED);
        }
        if self.has_held(HELD_LAUNCH) {
            buttons = buttons.with(InputButtons::LAUNCH_HELD);
        }
        if self.has_edge(EDGE_LAUNCH_RELEASED) {
            buttons = buttons.with(InputButtons::LAUNCH_RELEASED);
        }
        if self.has_edge(EDGE_CHOMP) {
            buttons = buttons.with(InputButtons::CHOMP_PRESSED);
        }
        if self.has_edge(EDGE_THROW) {
            buttons = buttons.with(InputButtons::THROW_PRESSED);
        }
        if self.has_edge(EDGE_SLURP) {
            buttons = buttons.with(InputButtons::SLURP_PRESSED);
        }
        if self.has_edge(EDGE_CONTINUE_ENDLESS) {
            buttons = buttons.with(InputButtons::CONTINUE_ENDLESS);
        }
        let frame = InputFrame {
            move_x,
            buttons,
            aim_tile,
            build_action,
            draft_pick: self.draft_choice,
        };
        self.clear_edges();
        frame
    }

    fn toggle_tool(&mut self, tool: BuildTool) {
        if self.selected_tool == Some(tool) {
            self.selected_tool = None;
        } else {
            self.selected_tool = Some(tool);
        }
    }
}

#[must_use]
pub(crate) fn world_to_tile_u16(world_px: f32, limit: u16) -> Option<u16> {
    if !world_px.is_finite() || world_px < 0.0 || limit == 0 {
        return None;
    }
    if world_px >= f32::from(limit) * TILE_PX {
        return None;
    }
    let mut lo: u16 = 0;
    let mut hi: u16 = limit;
    while lo < hi {
        let mid = lo.midpoint(hi);
        if f32::from(mid) * TILE_PX <= world_px {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo.checked_sub(1).filter(|&tile| tile < limit)
}

#[must_use]
pub(crate) fn cursor_tile_for_grid(
    cursor_world: Option<Vec2>,
    grid: &TileGrid,
) -> Option<TileCoord> {
    let pos = cursor_world?;
    let tx = world_to_tile_u16(pos.x, grid.width())?;
    let ty = world_to_tile_u16(pos.y, grid.height())?;
    grid.coord(tx, ty)
}

pub(crate) fn clear_input_on_focus_loss(
    mut focus_reader: MessageReader<WindowFocused>,
    mut latch: ResMut<InputLatch>,
) {
    for event in focus_reader.read() {
        latch.set_window_focused(event.focused);
    }
}

pub(crate) fn update_cursor_world(
    mut windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut latch: ResMut<InputLatch>,
) {
    let Ok(window) = windows.single_mut() else {
        latch.cursor_world = None;
        return;
    };
    let Ok((camera, cam_transform)) = cameras.single_mut() else {
        latch.cursor_world = None;
        return;
    };
    latch.cursor_world = window
        .cursor_position()
        .and_then(|pos| camera.viewport_to_world_2d(cam_transform, pos).ok());
}

pub(crate) fn capture_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    sim: Res<SimResource>,
    mut ui_buttons: Query<&Hovered, With<UiButton>>,
    mut latch: ResMut<InputLatch>,
) {
    let ui_pointer_over = ui_buttons.iter_mut().any(Hovered::get);
    capture_input_state(
        keys.into_inner(),
        mouse.into_inner(),
        sim.into_inner().state.phase,
        ui_pointer_over,
        &mut latch,
    );
}

fn capture_input_state(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    phase: RunPhase,
    ui_pointer_over: bool,
    latch: &mut InputLatch,
) {
    if !latch.window_focused {
        return;
    }

    let shift_held = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let was_launch_held = latch.has_held(HELD_LAUNCH);

    latch.set_held(
        HELD_LEFT,
        keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft),
    );
    latch.set_held(
        HELD_RIGHT,
        keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight),
    );
    latch.set_held(
        HELD_DOWN,
        keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown),
    );
    latch.set_held(HELD_JUMP, keys.pressed(KeyCode::Space));
    latch.set_held(HELD_LAUNCH, shift_held);

    if was_launch_held && !shift_held {
        latch.latch_edge(EDGE_LAUNCH_RELEASED);
    }
    if keys.just_pressed(KeyCode::Space) {
        latch.latch_edge(EDGE_JUMP);
    }
    if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
        latch.latch_edge(EDGE_DOOR);
    }
    if keys.just_pressed(KeyCode::KeyE) {
        latch.latch_edge(EDGE_SLURP);
    }
    if (!ui_pointer_over && mouse.just_pressed(MouseButton::Right))
        || keys.just_pressed(KeyCode::KeyK)
    {
        latch.latch_edge(EDGE_THROW);
    }
    if (!ui_pointer_over && mouse.just_pressed(MouseButton::Left))
        || keys.just_pressed(KeyCode::KeyJ)
    {
        if latch.selected_tool.is_some() {
            latch.latch_edge(EDGE_BUILD_TRIGGER);
        } else {
            latch.latch_edge(EDGE_CHOMP);
        }
    }

    capture_phase_and_tool_keys(keys, phase, shift_held, latch);
}

fn capture_phase_and_tool_keys(
    keys: &ButtonInput<KeyCode>,
    phase: RunPhase,
    shift_held: bool,
    latch: &mut InputLatch,
) {
    if matches!(
        phase,
        RunPhase::ActiveCombat | RunPhase::WaveTransition { .. }
    ) {
        if keys.just_pressed(KeyCode::KeyX) {
            latch.toggle_tool(BuildTool::Demolish);
        } else if keys.just_pressed(KeyCode::Escape) {
            latch.selected_tool = None;
        }

        if keys.just_pressed(KeyCode::KeyR) {
            if shift_held {
                latch.latch_edge(EDGE_RESET_SAME_SEED);
            } else {
                latch.latch_edge(EDGE_RESET_NEW_SEED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cronch_core::{GridDims, Tile};

    #[test]
    fn world_to_tile_u16_respects_bounds_and_non_finite_inputs() {
        assert_eq!(world_to_tile_u16(-0.1, 64), None);
        assert_eq!(world_to_tile_u16(f32::NAN, 64), None);
        assert_eq!(world_to_tile_u16(f32::INFINITY, 64), None);
        assert_eq!(world_to_tile_u16(0.0, 64), Some(0));
        assert_eq!(world_to_tile_u16(31.99, 64), Some(0));
        assert_eq!(world_to_tile_u16(32.0, 64), Some(1));
        assert_eq!(world_to_tile_u16(63.0 * TILE_PX + 15.0, 64), Some(63));
        assert_eq!(world_to_tile_u16(64.0 * TILE_PX, 64), None);
    }

    #[test]
    fn focus_loss_clears_held_and_edge_states_without_spurious_release() {
        let grid = TileGrid::new(
            GridDims {
                width: 28,
                height: 18,
            },
            Tile::Empty,
        );
        let mut latch = InputLatch::default();
        latch.set_held(HELD_RIGHT, true);
        latch.set_held(HELD_LAUNCH, true);
        latch.latch_edge(EDGE_JUMP);
        latch.draft_choice = Some(1);

        latch.clear_held_and_edges();
        let frame = latch.consume_input_frame(&grid);
        assert_eq!(frame.move_x, 0);
        assert!(!frame.buttons.has(InputButtons::JUMP_PRESSED));
        assert!(!frame.buttons.has(InputButtons::LAUNCH_HELD));
        assert!(!frame.buttons.has(InputButtons::LAUNCH_RELEASED));
        assert_eq!(frame.draft_pick, None);
    }

    #[test]
    fn consume_input_frame_clears_edges_but_preserves_held_inputs() {
        let grid = TileGrid::new(
            GridDims {
                width: 28,
                height: 18,
            },
            Tile::Empty,
        );
        let mut latch = InputLatch::default();
        latch.set_held(HELD_LEFT, true);
        latch.latch_edge(EDGE_CHOMP);
        latch.cursor_world = Some(Vec2::new(3.5 * TILE_PX, 2.2 * TILE_PX));

        let first = latch.consume_input_frame(&grid);
        assert_eq!(first.move_x, -1);
        assert!(first.buttons.has(InputButtons::CHOMP_PRESSED));
        assert_eq!(first.aim_tile, Some((3, 2)));

        let second = latch.consume_input_frame(&grid);
        assert_eq!(second.move_x, -1);
        assert!(!second.buttons.has(InputButtons::CHOMP_PRESSED));
    }

    #[test]
    fn unfocused_window_blocks_input_capture_until_focus_returns() {
        let grid = TileGrid::new(
            GridDims {
                width: 28,
                height: 18,
            },
            Tile::Empty,
        );
        let mut keys = ButtonInput::<KeyCode>::default();
        let mouse = ButtonInput::<MouseButton>::default();
        let mut latch = InputLatch::default();

        keys.press(KeyCode::KeyD);
        keys.press(KeyCode::Space);
        capture_input_state(&keys, &mouse, RunPhase::ActiveCombat, false, &mut latch);
        let focused_frame = latch.consume_input_frame(&grid);
        assert_eq!(focused_frame.move_x, 1);
        assert!(focused_frame.buttons.has(InputButtons::JUMP_PRESSED));

        latch.set_window_focused(false);
        capture_input_state(&keys, &mouse, RunPhase::ActiveCombat, false, &mut latch);
        let unfocused_frame = latch.consume_input_frame(&grid);
        assert_eq!(unfocused_frame.move_x, 0);
        assert!(!unfocused_frame.buttons.has(InputButtons::JUMP_PRESSED));
        assert!(!unfocused_frame.buttons.has(InputButtons::JUMP_HELD));

        latch.set_window_focused(true);
        capture_input_state(&keys, &mouse, RunPhase::ActiveCombat, false, &mut latch);
        let refocused_frame = latch.consume_input_frame(&grid);
        assert_eq!(refocused_frame.move_x, 1);
    }

    #[test]
    fn ui_button_hover_blocks_world_mouse_clicks_without_blocking_keyboard() {
        let grid = TileGrid::new(
            GridDims {
                width: 28,
                height: 18,
            },
            Tile::Empty,
        );
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut mouse = ButtonInput::<MouseButton>::default();
        let mut latch = InputLatch::default();

        mouse.press(MouseButton::Left);
        capture_input_state(&keys, &mouse, RunPhase::ActiveCombat, true, &mut latch);
        let blocked = latch.consume_input_frame(&grid);
        assert!(!blocked.buttons.has(InputButtons::CHOMP_PRESSED));

        keys.press(KeyCode::KeyJ);
        capture_input_state(&keys, &mouse, RunPhase::ActiveCombat, true, &mut latch);
        let keyboard = latch.consume_input_frame(&grid);
        assert!(keyboard.buttons.has(InputButtons::CHOMP_PRESSED));
    }
}
