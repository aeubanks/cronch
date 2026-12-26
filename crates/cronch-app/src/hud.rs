use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button as UiButton, observe},
};
use cronch_core::{
    DraftOption, DreadnoughtAffix, DreadnoughtKind, ItemKind, MachineKind, RawKind, RelicKind,
    RoomId, RunPhase, SALVAGE_CACHE_BOLTS, SALVAGE_CACHE_HEAL, SIEGE_BEAM_CHARGE_TICKS, ShellKind,
    SiegeBeamState, SimWorld, TICK_HZ, WAVE_TRANSITION_TICKS,
};

use crate::AppSet;
use crate::input::InputLatch;
use crate::sprites::{SpriteAtlas, SpriteId};

const BG_PANEL: Color = Color::srgba(0.09, 0.10, 0.12, 0.92);
const BG_INSET: Color = Color::srgba(0.05, 0.06, 0.08, 0.95);
const BG_BUTTON_HOVER: Color = Color::srgba(0.16, 0.15, 0.14, 0.96);
const BG_BUTTON_PRESSED: Color = Color::srgba(0.22, 0.18, 0.11, 0.98);
const BG_BUTTON_SELECTED: Color = Color::srgba(0.20, 0.17, 0.10, 0.96);
const BG_BUTTON_DISABLED: Color = Color::srgba(0.07, 0.08, 0.09, 0.72);
const SCRIM: Color = Color::srgba(0.02, 0.03, 0.04, 0.72);
const BRASS_BORDER: Color = Color::srgba(0.68, 0.53, 0.28, 1.0);
const BRASS_BRIGHT: Color = Color::srgba(0.94, 0.78, 0.42, 1.0);
const BORDER_MUTED: Color = Color::srgba(0.26, 0.28, 0.32, 0.85);
const CRIMSON_CRACKED: Color = Color::srgba(0.86, 0.20, 0.24, 1.0);
const CRIMSON_HOVER: Color = Color::srgba(1.0, 0.34, 0.38, 1.0);
const CRIMSON_DARK: Color = Color::srgba(0.24, 0.06, 0.08, 0.94);
const HP_GOOD: Color = Color::srgba(0.26, 0.78, 0.46, 1.0);
const HP_WARN: Color = Color::srgba(0.92, 0.68, 0.20, 1.0);
const BOSS_HP: Color = Color::srgba(0.82, 0.24, 0.28, 1.0);
const SIEGE_FILL: Color = Color::srgba(0.28, 0.80, 0.96, 1.0);
const ROOM_CAVERN: Color = Color::srgba(0.18, 0.62, 0.58, 1.0);
const ROOM_RIG: Color = Color::srgba(0.74, 0.54, 0.24, 1.0);
const ROOM_VAULT: Color = Color::srgba(0.66, 0.36, 0.82, 1.0);
const TEXT_PRIMARY: Color = Color::srgba(0.95, 0.93, 0.88, 1.0);
const TEXT_MUTED: Color = Color::srgba(0.64, 0.65, 0.68, 1.0);
const DISRUPTION_SLIME: Color = Color::srgba(0.30, 0.88, 0.42, 1.0);
const DISRUPTION_GOBLIN: Color = Color::srgba(0.96, 0.62, 0.18, 1.0);
const DISRUPTION_BROTH: Color = Color::srgba(0.84, 0.30, 0.90, 1.0);

const AFFIX_PLATED_ACCENT: Color = Color::srgba(0.62, 0.74, 0.86, 1.0);
const AFFIX_TWIN_ACCENT: Color = Color::srgba(0.96, 0.58, 0.24, 1.0);
const AFFIX_SWARM_ACCENT: Color = Color::srgba(0.34, 0.86, 0.46, 1.0);
const AFFIX_OVERCLOCK_ACCENT: Color = Color::srgba(0.92, 0.80, 0.28, 1.0);
const AFFIX_MORTAR_ACCENT: Color = Color::srgba(0.86, 0.34, 0.88, 1.0);

const Z_PERSISTENT_HUD: i32 = 10;
const Z_INTERMISSION: i32 = 20;
const Z_TOAST: i32 = 30;
const Z_RELIC_DRAFT: i32 = 40;
const Z_END_OVERLAY: i32 = 50;

const TOAST_DURATION_SECS: f32 = 2.4;
const TOAST_FADE_IN_SECS: f32 = 0.15;
const TOAST_HOLD_END_SECS: f32 = 1.90;
const TOAST_TOP_DEFAULT_PX: f32 = 82.0;
const TOAST_TOP_INTERMISSION_PX: f32 = 164.0;

const MAX_AFFIX_SLOTS: usize = 3;
const MAX_HEAD_STACK_SLOTS: usize = 4;

const MACHINE_SLOTS: [MachineKind; 4] = [
    MachineKind::Conveyor,
    MachineKind::PneumaticLift,
    MachineKind::AutoDrill,
    MachineKind::CronchPress,
];

const HOTKEY_CANDIDATES: [KeyCode; 8] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::KeyC,
    KeyCode::KeyR,
    KeyCode::KeyN,
    KeyCode::KeyM,
];

pub const RECIPES: [RecipeEntry; 6] = [
    RecipeEntry {
        input_a: RawKind::Ore,
        input_b: RawKind::Ore,
        output: ShellKind::CragSlug,
    },
    RecipeEntry {
        input_a: RawKind::Ore,
        input_b: RawKind::Flora,
        output: ShellKind::FlakHopper,
    },
    RecipeEntry {
        input_a: RawKind::Ore,
        input_b: RawKind::Critter,
        output: ShellKind::SlagLance,
    },
    RecipeEntry {
        input_a: RawKind::Critter,
        input_b: RawKind::Critter,
        output: ShellKind::OverchargeCore,
    },
    RecipeEntry {
        input_a: RawKind::Flora,
        input_b: RawKind::Flora,
        output: ShellKind::MendSlurry,
    },
    RecipeEntry {
        input_a: RawKind::Flora,
        input_b: RawKind::Critter,
        output: ShellKind::SporeSiphon,
    },
];

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HudPhase {
    #[default]
    ActiveDuel,
    RelicDraft,
    Intermission,
    GrandVictory,
    Defeat,
}

impl HudPhase {
    #[must_use]
    pub const fn from_run_phase(phase: RunPhase) -> Self {
        match phase {
            RunPhase::ActiveCombat => Self::ActiveDuel,
            RunPhase::SalvageDraft { .. } => Self::RelicDraft,
            RunPhase::WaveTransition { .. } => Self::Intermission,
            RunPhase::VictoryChoice => Self::GrandVictory,
            RunPhase::Defeat => Self::Defeat,
        }
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudAction {
    SelectMachine(MachineKind),
    PickRelic(u8),
    ContinueEndless,
    NewRun,
    RetrySameSeed,
    NewSeed,
    ToggleMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisruptionKind {
    SlimeBloomBroken,
    GoblinMoraleShattered,
    BrothStolen,
}

impl DisruptionKind {
    #[must_use]
    pub const fn headline(self) -> &'static str {
        match self {
            Self::SlimeBloomBroken => "SLIME BLOOM BROKEN!",
            Self::GoblinMoraleShattered => "GOBLIN MORALE SHATTERED!",
            Self::BrothStolen => "BROTH STOLEN!",
        }
    }

    #[must_use]
    pub const fn subline(self) -> &'static str {
        match self {
            Self::SlimeBloomBroken => "Rival regeneration halted",
            Self::GoblinMoraleShattered => "Rival crew fire rate dropped",
            Self::BrothStolen => "Rival surge buff stripped",
        }
    }

    #[must_use]
    pub const fn accent(self) -> Color {
        match self {
            Self::SlimeBloomBroken => DISRUPTION_SLIME,
            Self::GoblinMoraleShattered => DISRUPTION_GOBLIN,
            Self::BrothStolen => DISRUPTION_BROTH,
        }
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct EcosystemDisruption {
    pub kind: DisruptionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossTier {
    Campaign { index: u8, total: u8 },
    Endless { depth: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeEntry {
    pub input_a: RawKind,
    pub input_b: RawKind,
    pub output: ShellKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntermissionView {
    pub remaining_secs: f32,
    pub total_secs: f32,
    pub bounty_bolts: u32,
    pub hull_repair: u32,
    pub next_tier: BossTier,
    pub next_boss_name: String,
}

impl Default for IntermissionView {
    fn default() -> Self {
        let total_secs = wave_transition_total_secs();
        Self {
            remaining_secs: total_secs,
            total_secs,
            bounty_bolts: 0,
            hull_repair: 25,
            next_tier: BossTier::Campaign { index: 2, total: 3 },
            next_boss_name: dreadnought_name(DreadnoughtKind::BastionKiln).to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummaryView {
    pub bosses_cleared: u32,
    pub depth: u32,
    pub seed: u64,
    pub relics_owned: u32,
    pub rig_hp: u32,
    pub rig_max_hp: u32,
    pub defeated_by_tier: BossTier,
    pub defeated_by_name: String,
}

impl Default for RunSummaryView {
    fn default() -> Self {
        Self {
            bosses_cleared: 0,
            depth: 1,
            seed: 0,
            relics_owned: 0,
            rig_hp: 120,
            rig_max_hp: 120,
            defeated_by_tier: BossTier::Campaign { index: 1, total: 3 },
            defeated_by_name: dreadnought_name(DreadnoughtKind::IronGullet).to_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HudSimContext {
    pub selected_machine: Option<MachineKind>,
    pub muted: bool,
    pub last_bounty_bolts: u16,
}

#[derive(Resource, Default, Clone)]
pub struct HudIcons {
    pub bolt: Handle<Image>,
    pub item_ore: Handle<Image>,
    pub item_flora: Handle<Image>,
    pub item_critter: Handle<Image>,
    pub item_crag_slug: Handle<Image>,
    pub item_flak_hopper: Handle<Image>,
    pub item_slag_lance: Handle<Image>,
    pub item_overcharge_core: Handle<Image>,
    pub item_mend_slurry: Handle<Image>,
    pub item_spore_siphon: Handle<Image>,
    pub item_junk_clod: Handle<Image>,
    pub item_goblin_broth: Handle<Image>,
    pub machine_conveyor: Handle<Image>,
    pub machine_lift: Handle<Image>,
    pub machine_drill: Handle<Image>,
    pub machine_press: Handle<Image>,
    pub relics: [Handle<Image>; 12],
    pub salvage_cache: Handle<Image>,
}

impl HudIcons {
    #[must_use]
    pub(crate) fn from_atlas(atlas: &SpriteAtlas) -> Self {
        Self {
            bolt: atlas.handle(SpriteId::UiBolt),
            item_ore: atlas.handle(SpriteId::IngOre),
            item_flora: atlas.handle(SpriteId::IngFlora),
            item_critter: atlas.handle(SpriteId::IngCritter),
            item_crag_slug: atlas.handle(SpriteId::ShellSlug),
            item_flak_hopper: atlas.handle(SpriteId::ShellFlak),
            item_slag_lance: atlas.handle(SpriteId::ShellSlag),
            item_overcharge_core: atlas.handle(SpriteId::ShellOvercharge),
            item_mend_slurry: atlas.handle(SpriteId::ShellMend),
            item_spore_siphon: atlas.handle(SpriteId::ShellSiphon),
            item_junk_clod: atlas.handle(SpriteId::IngOre),
            item_goblin_broth: atlas.handle(SpriteId::ShellMend),
            machine_conveyor: atlas.handle(SpriteId::MachConveyor),
            machine_lift: atlas.handle(SpriteId::MachLift),
            machine_drill: atlas.handle(SpriteId::MachDrill),
            machine_press: atlas.handle(SpriteId::MachPress),
            relics: [
                atlas.handle(SpriteId::RelicTwinStamp),
                atlas.handle(SpriteId::RelicTurboBelts),
                atlas.handle(SpriteId::RelicRicochetBunt),
                atlas.handle(SpriteId::RelicVampiricPress),
                atlas.handle(SpriteId::RelicChainOverclock),
                atlas.handle(SpriteId::RelicFourStack),
                atlas.handle(SpriteId::RelicClusterFlak),
                atlas.handle(SpriteId::RelicFrackingDrills),
                atlas.handle(SpriteId::RelicArmorMelt),
                atlas.handle(SpriteId::RelicCrackedMagma),
                atlas.handle(SpriteId::RelicCrackedHairtrigger),
                atlas.handle(SpriteId::RelicCrackedGlasscannon),
            ],
            salvage_cache: atlas.handle(SpriteId::UiBolt),
        }
    }

    #[must_use]
    pub fn item(&self, item: ItemKind) -> Handle<Image> {
        match item {
            ItemKind::Raw(RawKind::Ore) => self.item_ore.clone(),
            ItemKind::Raw(RawKind::Flora) => self.item_flora.clone(),
            ItemKind::Raw(RawKind::Critter) => self.item_critter.clone(),
            ItemKind::Shell(ShellKind::CragSlug) => self.item_crag_slug.clone(),
            ItemKind::Shell(ShellKind::FlakHopper) => self.item_flak_hopper.clone(),
            ItemKind::Shell(ShellKind::SlagLance) => self.item_slag_lance.clone(),
            ItemKind::Shell(ShellKind::OverchargeCore) => self.item_overcharge_core.clone(),
            ItemKind::Shell(ShellKind::MendSlurry) => self.item_mend_slurry.clone(),
            ItemKind::Shell(ShellKind::SporeSiphon) => self.item_spore_siphon.clone(),
            ItemKind::Shell(ShellKind::JunkClod) => self.item_junk_clod.clone(),
            ItemKind::GoblinBroth => self.item_goblin_broth.clone(),
        }
    }

    #[must_use]
    pub fn machine(&self, kind: MachineKind) -> Handle<Image> {
        match kind {
            MachineKind::Conveyor => self.machine_conveyor.clone(),
            MachineKind::PneumaticLift => self.machine_lift.clone(),
            MachineKind::AutoDrill => self.machine_drill.clone(),
            MachineKind::CronchPress => self.machine_press.clone(),
        }
    }

    #[must_use]
    pub fn draft_option(&self, option: DraftOption) -> Handle<Image> {
        match option {
            DraftOption::Relic(relic) => self
                .relics
                .get(relic as usize)
                .cloned()
                .unwrap_or_else(|| self.salvage_cache.clone()),
            DraftOption::SalvageCache => self.salvage_cache.clone(),
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct HudViewState {
    pub phase: HudPhase,
    pub rig_hp: u32,
    pub rig_max_hp: u32,
    pub bolts: u32,
    pub room: RoomId,
    pub muted: bool,
    pub boss_tier: BossTier,
    pub boss_name: String,
    pub boss_hp: u32,
    pub boss_max_hp: u32,
    pub boss_affixes: Vec<DreadnoughtAffix>,
    pub siege_progress: f32,
    pub head_stack_capacity: u8,
    pub head_stack_items: Vec<ItemKind>,
    pub selected_machine: Option<MachineKind>,
    pub machine_costs: [u32; 4],
    pub draft_offers: [DraftOption; 3],
    pub intermission: IntermissionView,
    pub summary: RunSummaryView,
}

impl Default for HudViewState {
    fn default() -> Self {
        Self {
            phase: HudPhase::ActiveDuel,
            rig_hp: 120,
            rig_max_hp: 120,
            bolts: 10,
            room: RoomId::CavernWorld,
            muted: false,
            boss_tier: BossTier::Campaign { index: 1, total: 3 },
            boss_name: dreadnought_name(DreadnoughtKind::IronGullet).to_owned(),
            boss_hp: 120,
            boss_max_hp: 120,
            boss_affixes: Vec::new(),
            siege_progress: 0.0,
            head_stack_capacity: 3,
            head_stack_items: Vec::new(),
            selected_machine: None,
            machine_costs: [
                u32::from(MachineKind::Conveyor.bolt_cost()),
                u32::from(MachineKind::PneumaticLift.bolt_cost()),
                u32::from(MachineKind::AutoDrill.bolt_cost()),
                u32::from(MachineKind::CronchPress.bolt_cost()),
            ],
            draft_offers: [
                DraftOption::Relic(RelicKind::TwinStamp),
                DraftOption::Relic(RelicKind::TurboConveyors),
                DraftOption::Relic(RelicKind::CrackedMagmaBelts),
            ],
            intermission: IntermissionView::default(),
            summary: RunSummaryView::default(),
        }
    }
}

impl HudViewState {
    #[must_use]
    pub fn from_sim(world: &SimWorld, ctx: HudSimContext) -> Self {
        let wave = world.dreadnought.wave.get();
        let boss_tier = boss_tier_for_wave(wave);
        let boss_name = dreadnought_name(world.dreadnought.kind).to_owned();
        let rig_hp = u32::from(world.rig.hp);
        let rig_max_hp = u32::from(world.effective_rig_max_hp().get());

        let boss_affixes = DreadnoughtAffix::ALL
            .into_iter()
            .filter(|affix| world.dreadnought.affixes.has(*affix))
            .collect();

        let siege_progress = match world.dreadnought.siege_beam {
            SiegeBeamState::Inactive => 0.0,
            SiegeBeamState::Charging {
                ticks_remaining, ..
            } => siege_charge_progress(ticks_remaining),
        };

        let draft_offers = if let RunPhase::SalvageDraft { offers, .. } = world.phase {
            offers
        } else {
            [DraftOption::SalvageCache; 3]
        };

        let intermission = build_intermission_view(world, ctx.last_bounty_bolts);
        let bosses_cleared = if matches!(world.phase, RunPhase::VictoryChoice) {
            u32::from(wave)
        } else {
            u32::from(wave.saturating_sub(1))
        };

        let summary = RunSummaryView {
            bosses_cleared,
            depth: u32::from(wave),
            seed: world.seed,
            relics_owned: world.relics.count(),
            rig_hp,
            rig_max_hp,
            defeated_by_tier: boss_tier,
            defeated_by_name: boss_name.clone(),
        };

        Self {
            phase: HudPhase::from_run_phase(world.phase),
            rig_hp,
            rig_max_hp,
            bolts: u32::from(world.bolts),
            room: world.active_room,
            muted: ctx.muted,
            boss_tier,
            boss_name,
            boss_hp: u32::from(world.dreadnought.hp),
            boss_max_hp: u32::from(world.dreadnought.max_hp.get()),
            boss_affixes,
            siege_progress,
            head_stack_capacity: u8::try_from(world.head_stack_cap()).unwrap_or(4),
            head_stack_items: world.player.head_stack.iter().collect(),
            selected_machine: ctx.selected_machine,
            machine_costs: [
                u32::from(MachineKind::Conveyor.bolt_cost()),
                u32::from(MachineKind::PneumaticLift.bolt_cost()),
                u32::from(MachineKind::AutoDrill.bolt_cost()),
                u32::from(MachineKind::CronchPress.bolt_cost()),
            ],
            draft_offers,
            intermission,
            summary,
        }
    }
}

fn build_intermission_view(world: &SimWorld, last_bounty_bolts: u16) -> IntermissionView {
    let RunPhase::WaveTransition {
        ticks_remaining,
        next_wave,
    } = world.phase
    else {
        return IntermissionView::default();
    };
    let next_kind = dreadnought_kind_for_wave(next_wave.get());
    let hull_repair = if world.relics.has(RelicKind::VampiricPress) {
        35
    } else {
        25
    };
    IntermissionView {
        remaining_secs: f32::from(ticks_remaining.get()) / f32::from(TICK_HZ),
        total_secs: wave_transition_total_secs(),
        bounty_bolts: u32::from(last_bounty_bolts),
        hull_repair,
        next_tier: boss_tier_for_wave(next_wave.get()),
        next_boss_name: dreadnought_name(next_kind).to_owned(),
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct HudButtonStyle {
    pub normal_bg: Color,
    pub hover_bg: Color,
    pub pressed_bg: Color,
    pub selected_bg: Color,
    pub normal_border: Color,
    pub hover_border: Color,
    pub pressed_border: Color,
    pub selected_border: Color,
    pub selected: bool,
    pub disabled: bool,
}

impl HudButtonStyle {
    #[must_use]
    pub const fn brass() -> Self {
        Self {
            normal_bg: BG_PANEL,
            hover_bg: BG_BUTTON_HOVER,
            pressed_bg: BG_BUTTON_PRESSED,
            selected_bg: BG_BUTTON_SELECTED,
            normal_border: BRASS_BORDER,
            hover_border: BRASS_BRIGHT,
            pressed_border: BRASS_BRIGHT,
            selected_border: BRASS_BRIGHT,
            selected: false,
            disabled: false,
        }
    }

    #[must_use]
    pub const fn brass_primary() -> Self {
        Self {
            normal_bg: BG_BUTTON_SELECTED,
            hover_bg: BG_BUTTON_HOVER,
            pressed_bg: BG_BUTTON_PRESSED,
            selected_bg: BG_BUTTON_SELECTED,
            normal_border: BRASS_BRIGHT,
            hover_border: BRASS_BRIGHT,
            pressed_border: BRASS_BRIGHT,
            selected_border: BRASS_BRIGHT,
            selected: false,
            disabled: false,
        }
    }

    #[must_use]
    pub const fn crimson() -> Self {
        Self {
            normal_bg: BG_PANEL,
            hover_bg: CRIMSON_DARK,
            pressed_bg: CRIMSON_DARK,
            selected_bg: CRIMSON_DARK,
            normal_border: CRIMSON_CRACKED,
            hover_border: CRIMSON_HOVER,
            pressed_border: CRIMSON_CRACKED,
            selected_border: CRIMSON_CRACKED,
            selected: false,
            disabled: false,
        }
    }

    #[must_use]
    pub const fn resolve_colors(self, hovered: bool, pressed: bool) -> (Color, Color) {
        if self.disabled {
            return (BG_BUTTON_DISABLED, BORDER_MUTED);
        }
        if pressed {
            (self.pressed_bg, self.pressed_border)
        } else if hovered {
            (self.hover_bg, self.hover_border)
        } else if self.selected {
            (self.selected_bg, self.selected_border)
        } else {
            (self.normal_bg, self.normal_border)
        }
    }
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<HudPhase>()
            .init_resource::<HudIcons>()
            .init_resource::<HudViewState>()
            .add_message::<HudAction>()
            .add_message::<EcosystemDisruption>()
            .add_systems(PostStartup, spawn_persistent_hud)
            .add_systems(OnEnter(HudPhase::RelicDraft), spawn_relic_draft_modal)
            .add_systems(OnEnter(HudPhase::Intermission), spawn_intermission_banner)
            .add_systems(OnEnter(HudPhase::GrandVictory), spawn_grand_victory_overlay)
            .add_systems(OnEnter(HudPhase::Defeat), spawn_defeat_overlay)
            .add_systems(
                Update,
                (
                    sync_hud_phase,
                    update_button_visuals,
                    update_top_bar_rig,
                    update_boss_identity,
                    update_boss_bars,
                    update_top_bar_affixes,
                    update_top_bar_room_and_mute,
                    update_head_stack_strip,
                    update_machine_hotbar,
                    update_recipe_strip,
                    sync_hud_icons,
                    sync_relic_draft_modal.run_if(in_state(HudPhase::RelicDraft)),
                    update_intermission_banner.run_if(in_state(HudPhase::Intermission)),
                    handle_disruption_toasts,
                    tick_disruption_toast,
                )
                    .in_set(AppSet::PostRender),
            );
    }
}

#[derive(Component)]
struct RigHpText;

#[derive(Component)]
struct RigHpFill;

#[derive(Component)]
struct BoltIconNode;

#[derive(Component)]
struct BoltCountText;

#[derive(Component)]
struct BossTierBadge;

#[derive(Component)]
struct BossTierText;

#[derive(Component)]
struct BossNameText;

#[derive(Component)]
struct AffixBadgeSlot(usize);

#[derive(Component)]
struct AffixBadgeText(usize);

#[derive(Component)]
struct BossHpFill;

#[derive(Component)]
struct BossHpText;

#[derive(Component)]
struct SiegeBarFrame;

#[derive(Component)]
struct SiegeBarFill;

#[derive(Component)]
struct SiegeBarText;

#[derive(Component)]
struct RoomBadgeFrame;

#[derive(Component)]
struct RoomBadgeText;

#[derive(Component)]
struct MuteButton;

#[derive(Component)]
struct MuteButtonText;

#[derive(Component)]
struct HeadStackHeaderText;

#[derive(Component)]
struct HeadStackPip(usize);

#[derive(Component)]
struct HeadStackPipIcon(usize);

#[derive(Component)]
struct MachineSlotButton(MachineKind);

#[derive(Component)]
struct MachineSlotIcon(MachineKind);

#[derive(Component)]
struct MachineCostText(MachineKind);

#[derive(Component)]
struct RecipeCell(usize);

#[derive(Clone, Copy)]
enum RecipeIconSlot {
    InputA,
    InputB,
    Output,
}

#[derive(Component)]
struct RecipeIconNode {
    recipe_index: usize,
    slot: RecipeIconSlot,
}

#[derive(Component)]
struct RelicDraftModal {
    offers: [DraftOption; 3],
}

#[derive(Component)]
struct IntermissionTimerText;

#[derive(Component)]
struct IntermissionBarFill;

#[derive(Component)]
struct IntermissionBountyText;

#[derive(Component)]
struct IntermissionNextBossText;

#[derive(Component)]
struct DisruptionToastRoot {
    kind: DisruptionKind,
    elapsed: f32,
}

#[derive(Component)]
struct DisruptionToastCard;

#[derive(Component)]
struct DisruptionToastText {
    base_color: Color,
}

struct RelicCardCopy {
    name: &'static str,
    primary: &'static str,
    drawback: Option<&'static str>,
}

#[must_use]
pub fn boss_tier_for_wave(wave: u16) -> BossTier {
    match wave {
        0 | 1 => BossTier::Campaign { index: 1, total: 3 },
        2 => BossTier::Campaign { index: 2, total: 3 },
        3 => BossTier::Campaign { index: 3, total: 3 },
        depth => BossTier::Endless {
            depth: u32::from(depth),
        },
    }
}

#[must_use]
pub const fn dreadnought_kind_for_wave(wave: u16) -> DreadnoughtKind {
    match wave.saturating_sub(1) % 3 {
        0 => DreadnoughtKind::IronGullet,
        1 => DreadnoughtKind::BastionKiln,
        _ => DreadnoughtKind::LichBaronCitadel,
    }
}

#[must_use]
pub const fn dreadnought_name(kind: DreadnoughtKind) -> &'static str {
    match kind {
        DreadnoughtKind::IronGullet => "IRON GULLET",
        DreadnoughtKind::BastionKiln => "BASTION KILN",
        DreadnoughtKind::LichBaronCitadel => "LICH-BARON CITADEL",
    }
}

#[must_use]
pub const fn room_label(room: RoomId) -> &'static str {
    match room {
        RoomId::CavernWorld => "CAVERN",
        RoomId::RigInterior => "RIG INTERIOR",
        RoomId::ColonyVault => "COLONY VAULT",
    }
}

#[must_use]
pub const fn room_accent(room: RoomId) -> Color {
    match room {
        RoomId::CavernWorld => ROOM_CAVERN,
        RoomId::RigInterior => ROOM_RIG,
        RoomId::ColonyVault => ROOM_VAULT,
    }
}

#[must_use]
pub const fn machine_slot_index(kind: MachineKind) -> usize {
    match kind {
        MachineKind::Conveyor => 0,
        MachineKind::PneumaticLift => 1,
        MachineKind::AutoDrill => 2,
        MachineKind::CronchPress => 3,
    }
}

#[must_use]
pub const fn machine_keycap(kind: MachineKind) -> &'static str {
    match kind {
        MachineKind::Conveyor => "[1]",
        MachineKind::PneumaticLift => "[2]",
        MachineKind::AutoDrill => "[3]",
        MachineKind::CronchPress => "[4]",
    }
}

#[must_use]
pub const fn machine_label(kind: MachineKind) -> &'static str {
    match kind {
        MachineKind::Conveyor => "Belt",
        MachineKind::PneumaticLift => "Lift",
        MachineKind::AutoDrill => "Drill",
        MachineKind::CronchPress => "Press",
    }
}

#[must_use]
pub const fn affix_label(affix: DreadnoughtAffix) -> &'static str {
    match affix {
        DreadnoughtAffix::Plated => "PLATED",
        DreadnoughtAffix::TwinVolley => "TWIN VOLLEY",
        DreadnoughtAffix::SwarmPods => "SWARM PODS",
        DreadnoughtAffix::OverclockedReload => "OVERCLOCKED",
        DreadnoughtAffix::MortarRain => "MORTAR RAIN",
    }
}

#[must_use]
pub const fn affix_accent(affix: DreadnoughtAffix) -> Color {
    match affix {
        DreadnoughtAffix::Plated => AFFIX_PLATED_ACCENT,
        DreadnoughtAffix::TwinVolley => AFFIX_TWIN_ACCENT,
        DreadnoughtAffix::SwarmPods => AFFIX_SWARM_ACCENT,
        DreadnoughtAffix::OverclockedReload => AFFIX_OVERCLOCK_ACCENT,
        DreadnoughtAffix::MortarRain => AFFIX_MORTAR_ACCENT,
    }
}

#[must_use]
pub fn format_boss_tier(tier: BossTier) -> String {
    match tier {
        BossTier::Campaign { index, total } => format!("[{index}/{total}]"),
        BossTier::Endless { depth } => format!("ENDLESS D{depth}"),
    }
}

#[must_use]
pub fn rig_hp_color(hp: u32, max_hp: u32) -> Color {
    if max_hp == 0 {
        return CRIMSON_CRACKED;
    }
    let hp_wide = u64::from(hp);
    let max_wide = u64::from(max_hp);
    if hp_wide.saturating_mul(2) > max_wide {
        HP_GOOD
    } else if hp_wide.saturating_mul(4) >= max_wide {
        HP_WARN
    } else {
        CRIMSON_CRACKED
    }
}

#[must_use]
pub fn bar_percent(cur: f32, max: f32) -> f32 {
    if !cur.is_finite() || !max.is_finite() || max <= 0.0 {
        return 0.0;
    }
    ((cur / max) * 100.0).clamp(0.0, 100.0)
}

#[must_use]
pub fn ratio_percent_u32(cur: u32, max: u32) -> f32 {
    if max == 0 {
        return 0.0;
    }
    let clamped = cur.min(max);
    let basis_points =
        u16::try_from((u64::from(clamped) * 10_000) / u64::from(max)).unwrap_or(10_000);
    f32::from(basis_points) / 100.0
}

#[must_use]
pub fn wave_transition_total_secs() -> f32 {
    f32::from(WAVE_TRANSITION_TICKS.get()) / f32::from(TICK_HZ)
}

#[must_use]
pub fn siege_charge_progress(ticks_remaining: u16) -> f32 {
    let elapsed =
        SIEGE_BEAM_CHARGE_TICKS.saturating_sub(ticks_remaining.min(SIEGE_BEAM_CHARGE_TICKS));
    f32::from(elapsed) / f32::from(SIEGE_BEAM_CHARGE_TICKS)
}

#[must_use]
pub fn format_hp_fraction(cur: u32, max: u32) -> String {
    format!("{cur} / {max}")
}

#[must_use]
pub fn format_siege_label(siege_progress: f32) -> String {
    let pct = bar_percent(siege_progress, 1.0);
    format!("SIEGE {pct:.0}%")
}

#[must_use]
pub fn format_countdown_secs(remaining_secs: f32) -> String {
    let clamped = if remaining_secs.is_finite() {
        remaining_secs.max(0.0)
    } else {
        0.0
    };
    format!("{clamped:.1}s")
}

#[must_use]
pub fn format_intermission_bounty(bolts: u32, hull_repair: u32) -> String {
    if hull_repair > 0 {
        format!("BOUNTY: +{bolts} BOLTS  +{hull_repair} HP")
    } else {
        format!("BOUNTY: +{bolts} BOLTS")
    }
}

#[must_use]
pub fn toast_alpha(elapsed: f32, total: f32) -> f32 {
    if !elapsed.is_finite()
        || !total.is_finite()
        || total <= 0.0
        || elapsed <= 0.0
        || elapsed >= total
    {
        return 0.0;
    }
    let fade_in = TOAST_FADE_IN_SECS.min(total * 0.25);
    let fade_out_start = if total >= TOAST_DURATION_SECS {
        TOAST_HOLD_END_SECS
    } else {
        total * 0.75
    };
    if elapsed < fade_in {
        (elapsed / fade_in).clamp(0.0, 1.0)
    } else if elapsed <= fade_out_start {
        1.0
    } else {
        let fade_out_len = total - fade_out_start;
        if fade_out_len <= 0.0 {
            0.0
        } else {
            ((total - elapsed) / fade_out_len).clamp(0.0, 1.0)
        }
    }
}

#[must_use]
pub const fn route_hotkey(phase: HudPhase, key: KeyCode) -> Option<HudAction> {
    if matches!(key, KeyCode::KeyM) {
        return Some(HudAction::ToggleMute);
    }
    match phase {
        HudPhase::RelicDraft => match key {
            KeyCode::Digit1 => Some(HudAction::PickRelic(0)),
            KeyCode::Digit2 => Some(HudAction::PickRelic(1)),
            KeyCode::Digit3 => Some(HudAction::PickRelic(2)),
            _ => None,
        },
        HudPhase::ActiveDuel | HudPhase::Intermission => match key {
            KeyCode::Digit1 => Some(HudAction::SelectMachine(MachineKind::Conveyor)),
            KeyCode::Digit2 => Some(HudAction::SelectMachine(MachineKind::PneumaticLift)),
            KeyCode::Digit3 => Some(HudAction::SelectMachine(MachineKind::AutoDrill)),
            KeyCode::Digit4 => Some(HudAction::SelectMachine(MachineKind::CronchPress)),
            _ => None,
        },
        HudPhase::GrandVictory => match key {
            KeyCode::KeyC => Some(HudAction::ContinueEndless),
            KeyCode::KeyR => Some(HudAction::NewRun),
            _ => None,
        },
        HudPhase::Defeat => match key {
            KeyCode::KeyR => Some(HudAction::RetrySameSeed),
            KeyCode::KeyN => Some(HudAction::NewSeed),
            _ => None,
        },
    }
}

#[must_use]
pub const fn recipe_matches_top_item(recipe: RecipeEntry, top_item: Option<ItemKind>) -> bool {
    let ingredient = match top_item {
        Some(ItemKind::Raw(raw)) => raw,
        Some(ItemKind::GoblinBroth) => RawKind::Flora,
        Some(ItemKind::Shell(_)) | None => return false,
    };
    matches!(
        (recipe.input_a, recipe.input_b, ingredient),
        (RawKind::Ore, _, RawKind::Ore)
            | (_, RawKind::Ore, RawKind::Ore)
            | (RawKind::Flora, _, RawKind::Flora)
            | (_, RawKind::Flora, RawKind::Flora)
            | (RawKind::Critter, _, RawKind::Critter)
            | (_, RawKind::Critter, RawKind::Critter)
    )
}

const fn relic_card_copy(relic: RelicKind) -> RelicCardCopy {
    match relic {
        RelicKind::TwinStamp => RelicCardCopy {
            name: "Twin Stamp",
            primary: "Every 2nd Cronch Press stamps a bonus shell",
            drawback: None,
        },
        RelicKind::TurboConveyors => RelicCardCopy {
            name: "Turbo Conveyors",
            primary: "Conveyors and Lifts transport items 75% faster",
            drawback: None,
        },
        RelicKind::RicochetBunt => RelicCardCopy {
            name: "Ricochet Bunt",
            primary: "Deflected shells upgrade to CP 3 and 40 damage",
            drawback: None,
        },
        RelicKind::VampiricPress => RelicCardCopy {
            name: "Vampiric Press",
            primary: "Pressing a Critter mends Battle Rig +10 HP",
            drawback: None,
        },
        RelicKind::ChainOverclock => RelicCardCopy {
            name: "Chain Overclock",
            primary: "Overclock lasts 2x and chains to neighbor machines",
            drawback: None,
        },
        RelicKind::FourStackCrown => RelicCardCopy {
            name: "Four-Stack Crown",
            primary: "Head-stack holds 4 items with wider Slurp reach",
            drawback: None,
        },
        RelicKind::ClusterFlak => RelicCardCopy {
            name: "Cluster Flak",
            primary: "Flak Hopper splits into 5 mid-chasm shards",
            drawback: None,
        },
        RelicKind::FrackingDrills => RelicCardCopy {
            name: "Fracking Drills",
            primary: "Auto-Drills run 25% faster and yield +1 Bolt",
            drawback: None,
        },
        RelicKind::ArmorMeltSlugs => RelicCardCopy {
            name: "Armor-Melt Slugs",
            primary: "Crag Slugs deal 2x damage to Armor and Ward",
            drawback: None,
        },
        RelicKind::CrackedMagmaBelts => RelicCardCopy {
            name: "Magma Belts",
            primary: "2x belt speed and +10 player shell damage",
            drawback: Some("Standing on belts inflicts heat daze"),
        },
        RelicKind::CrackedHairTrigger => RelicCardCopy {
            name: "Hair-Trigger",
            primary: "Cronch Press cycle halved to 45 ticks",
            drawback: Some("Rival Dreadnought fires 20% faster"),
        },
        RelicKind::CrackedGlassCannon => RelicCardCopy {
            name: "Glass Cannon",
            primary: "+40% player shell damage across all ordnance",
            drawback: Some("Battle Rig max HP reduced to 90"),
        },
    }
}

fn spawn_persistent_hud(mut commands: Commands, view: Res<HudViewState>, icons: Res<HudIcons>) {
    let view = view.into_inner();
    let icons = icons.into_inner();
    spawn_top_duel_bar(&mut commands, view, icons);
    spawn_bottom_diegetic_strip(&mut commands, view, icons);
}

fn spawn_top_duel_bar(commands: &mut Commands, view: &HudViewState, icons: &HudIcons) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(12.0),
                right: Val::Px(12.0),
                height: Val::Px(64.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor::all(BRASS_BORDER),
            GlobalZIndex(Z_PERSISTENT_HUD),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            spawn_top_left_cluster(bar, view, icons);
            spawn_top_center_cluster(bar, view);
            spawn_top_right_cluster(bar, view);
        });
}

fn spawn_top_left_cluster(
    parent: &mut ChildSpawnerCommands,
    view: &HudViewState,
    icons: &HudIcons,
) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|left| {
            spawn_rig_hp_module(left, view);
            spawn_bolt_counter(left, view, icons);
        });
}

fn spawn_rig_hp_module(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                width: Val::Px(190.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|hp_col| {
            hp_col
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    row.spawn((
                        Text::new("RIG HP"),
                        TextFont::from_font_size(11.0),
                        TextColor(TEXT_MUTED),
                        Pickable::IGNORE,
                    ));
                    row.spawn((
                        RigHpText,
                        Text::new(format_hp_fraction(view.rig_hp, view.rig_max_hp)),
                        TextFont::from_font_size(13.0),
                        TextColor(TEXT_PRIMARY),
                        Pickable::IGNORE,
                    ));
                });

            hp_col
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(14.0),
                        overflow: Overflow::clip(),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(BG_INSET),
                    Pickable::IGNORE,
                ))
                .with_children(|track| {
                    track.spawn((
                        RigHpFill,
                        Node {
                            width: Val::Percent(ratio_percent_u32(view.rig_hp, view.rig_max_hp)),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(rig_hp_color(view.rig_hp, view.rig_max_hp)),
                        Pickable::IGNORE,
                    ));
                });
        });
}

fn spawn_bolt_counter(parent: &mut ChildSpawnerCommands, view: &HudViewState, icons: &HudIcons) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(BG_INSET),
            BorderColor::all(BRASS_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|bolts| {
            bolts.spawn((
                BoltIconNode,
                ImageNode::new(icons.bolt.clone()),
                Node {
                    width: Val::Px(18.0),
                    height: Val::Px(18.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            bolts.spawn((
                BoltCountText,
                Text::new(view.bolts.to_string()),
                TextFont::from_font_size(16.0),
                TextColor(BRASS_BRIGHT),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_top_center_cluster(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                max_width: Val::Px(560.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|center| {
            spawn_boss_identity_row(center, view);
            spawn_boss_bars_row(center, view);
        });
}

fn spawn_boss_identity_row(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|identity| {
            spawn_boss_title_group(identity, view);
            spawn_affix_badges_row(identity);
        });
}

fn spawn_boss_title_group(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    let tier_border = match view.boss_tier {
        BossTier::Campaign { .. } => BRASS_BORDER,
        BossTier::Endless { .. } => BRASS_BRIGHT,
    };
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|boss_id| {
            boss_id
                .spawn((
                    BossTierBadge,
                    Node {
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(BG_INSET),
                    BorderColor::all(tier_border),
                    Pickable::IGNORE,
                ))
                .with_children(|badge| {
                    badge.spawn((
                        BossTierText,
                        Text::new(format_boss_tier(view.boss_tier)),
                        TextFont::from_font_size(12.0),
                        TextColor(tier_border),
                        Pickable::IGNORE,
                    ));
                });

            boss_id.spawn((
                BossNameText,
                Text::new(view.boss_name.clone()),
                TextFont::from_font_size(15.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_affix_badges_row(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::FlexEnd,
                column_gap: Val::Px(6.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|affixes| {
            for idx in 0..MAX_AFFIX_SLOTS {
                affixes
                    .spawn((
                        AffixBadgeSlot(idx),
                        Node {
                            display: Display::None,
                            padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(BG_INSET),
                        BorderColor::all(BORDER_MUTED),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        pill.spawn((
                            AffixBadgeText(idx),
                            Text::new(""),
                            TextFont::from_font_size(11.0),
                            TextColor(TEXT_PRIMARY),
                            Pickable::IGNORE,
                        ));
                    });
            }
        });
}

fn spawn_boss_bars_row(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|bars| {
            spawn_boss_hp_bar(bars, view);
            spawn_siege_bar(bars, view);
        });
}

fn spawn_boss_hp_bar(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                height: Val::Px(14.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(BG_INSET),
            Pickable::IGNORE,
        ))
        .with_children(|boss_bar| {
            boss_bar.spawn((
                BossHpFill,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Percent(ratio_percent_u32(view.boss_hp, view.boss_max_hp)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(BOSS_HP),
                Pickable::IGNORE,
            ));
            boss_bar.spawn((
                BossHpText,
                Text::new(format_hp_fraction(view.boss_hp, view.boss_max_hp)),
                TextFont::from_font_size(11.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_siege_bar(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            SiegeBarFrame,
            Node {
                width: Val::Px(150.0),
                height: Val::Px(14.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(BG_INSET),
            BorderColor::all(BORDER_MUTED),
            Pickable::IGNORE,
        ))
        .with_children(|siege| {
            siege.spawn((
                SiegeBarFill,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    width: Val::Percent(bar_percent(view.siege_progress, 1.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(SIEGE_FILL),
                Pickable::IGNORE,
            ));
            siege.spawn((
                SiegeBarText,
                Text::new(format_siege_label(view.siege_progress)),
                TextFont::from_font_size(11.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_top_right_cluster(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|right| {
            right
                .spawn((
                    RoomBadgeFrame,
                    Node {
                        min_width: Val::Px(116.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(BG_INSET),
                    BorderColor::all(room_accent(view.room)),
                    Pickable::IGNORE,
                ))
                .with_children(|badge| {
                    badge.spawn((
                        RoomBadgeText,
                        Text::new(room_label(view.room)),
                        TextFont::from_font_size(13.0),
                        TextColor(TEXT_PRIMARY),
                        Pickable::IGNORE,
                    ));
                });

            let mute_style = if view.muted {
                HudButtonStyle::crimson()
            } else {
                HudButtonStyle::brass()
            };
            let mute_label = if view.muted { "[M] MUTE" } else { "[M] SFX" };
            let mute_text_color = if view.muted { TEXT_MUTED } else { TEXT_PRIMARY };

            right
                .spawn((
                    MuteButton,
                    UiButton,
                    Hovered::default(),
                    Pickable::default(),
                    mute_style,
                    Node {
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(mute_style.normal_bg),
                    BorderColor::all(mute_style.normal_border),
                    observe(
                        |_activate: On<Activate>, mut actions: MessageWriter<HudAction>| {
                            actions.write(HudAction::ToggleMute);
                        },
                    ),
                ))
                .with_children(|button| {
                    button.spawn((
                        MuteButtonText,
                        Text::new(mute_label),
                        TextFont::from_font_size(13.0),
                        TextColor(mute_text_color),
                        Pickable::IGNORE,
                    ));
                });
        });
}

fn spawn_bottom_diegetic_strip(commands: &mut Commands, view: &HudViewState, icons: &HudIcons) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Px(12.0),
                right: Val::Px(12.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexEnd,
                column_gap: Val::Px(12.0),
                ..default()
            },
            GlobalZIndex(Z_PERSISTENT_HUD),
            Pickable::IGNORE,
        ))
        .with_children(|strip| {
            spawn_head_stack_panel(strip, view);
            spawn_machine_hotbar_panel(strip, view, icons);
            spawn_recipe_legend_panel(strip, icons);
        });
}

fn spawn_head_stack_panel(parent: &mut ChildSpawnerCommands, view: &HudViewState) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor::all(BRASS_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn((
                HeadStackHeaderText,
                Text::new(format!(
                    "STACK {}/{}",
                    view.head_stack_items.len(),
                    view.head_stack_capacity
                )),
                TextFont::from_font_size(11.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));

            panel
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(6.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    for idx in 0..MAX_HEAD_STACK_SLOTS {
                        let display = if idx == 3 && view.head_stack_capacity < 4 {
                            Display::None
                        } else {
                            Display::Flex
                        };
                        row.spawn((
                            HeadStackPip(idx),
                            Node {
                                display,
                                width: Val::Px(38.0),
                                height: Val::Px(38.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(BG_INSET),
                            BorderColor::all(BORDER_MUTED),
                            Pickable::IGNORE,
                        ))
                        .with_children(|pip| {
                            pip.spawn((
                                HeadStackPipIcon(idx),
                                ImageNode::new(Handle::default()),
                                Node {
                                    display: Display::None,
                                    width: Val::Px(28.0),
                                    height: Val::Px(28.0),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                        });
                    }
                });
        });
}

fn spawn_machine_hotbar_panel(
    parent: &mut ChildSpawnerCommands,
    view: &HudViewState,
    icons: &HudIcons,
) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor::all(BRASS_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            for kind in MACHINE_SLOTS {
                spawn_machine_slot_button(panel, view, icons, kind);
            }
        });
}

fn spawn_machine_slot_button(
    parent: &mut ChildSpawnerCommands,
    view: &HudViewState,
    icons: &HudIcons,
    kind: MachineKind,
) {
    let cost = view
        .machine_costs
        .get(machine_slot_index(kind))
        .copied()
        .unwrap_or_default();
    let mut style = HudButtonStyle::brass();
    style.selected = view.selected_machine == Some(kind);
    let cost_color = if view.bolts >= cost {
        BRASS_BRIGHT
    } else {
        CRIMSON_CRACKED
    };
    let (init_bg, init_border) = style.resolve_colors(false, false);

    parent
        .spawn((
            MachineSlotButton(kind),
            UiButton,
            Hovered::default(),
            Pickable::default(),
            style,
            Node {
                width: Val::Px(86.0),
                height: Val::Px(64.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::all(Val::Px(4.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(init_bg),
            BorderColor::all(init_border),
            observe(
                move |_activate: On<Activate>, mut actions: MessageWriter<HudAction>| {
                    actions.write(HudAction::SelectMachine(kind));
                },
            ),
        ))
        .with_children(|slot| {
            spawn_machine_slot_top_row(slot, kind, cost, cost_color);
            slot.spawn((
                MachineSlotIcon(kind),
                ImageNode::new(icons.machine(kind)),
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(24.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            slot.spawn((
                Text::new(machine_label(kind)),
                TextFont::from_font_size(12.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_machine_slot_top_row(
    parent: &mut ChildSpawnerCommands,
    kind: MachineKind,
    cost: u32,
    cost_color: Color,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|top_row| {
            top_row
                .spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(BG_INSET),
                    Pickable::IGNORE,
                ))
                .with_children(|cap| {
                    cap.spawn((
                        Text::new(machine_keycap(kind)),
                        TextFont::from_font_size(11.0),
                        TextColor(TEXT_PRIMARY),
                        Pickable::IGNORE,
                    ));
                });

            top_row.spawn((
                MachineCostText(kind),
                Text::new(format!("{cost}B")),
                TextFont::from_font_size(11.0),
                TextColor(cost_color),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_recipe_legend_panel(parent: &mut ChildSpawnerCommands, icons: &HudIcons) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor::all(BRASS_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("RECIPES"),
                TextFont::from_font_size(11.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));

            panel
                .spawn((
                    Node {
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::px(3, 88.0),
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(4.0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|grid| {
                    for (idx, recipe) in RECIPES.into_iter().enumerate() {
                        spawn_recipe_cell(grid, idx, recipe, icons);
                    }
                });
        });
}

fn spawn_recipe_cell(
    parent: &mut ChildSpawnerCommands,
    idx: usize,
    recipe: RecipeEntry,
    icons: &HudIcons,
) {
    parent
        .spawn((
            RecipeCell(idx),
            Node {
                height: Val::Px(24.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceEvenly,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(BG_INSET),
            BorderColor::all(BORDER_MUTED),
            Pickable::IGNORE,
        ))
        .with_children(|cell| {
            cell.spawn((
                RecipeIconNode {
                    recipe_index: idx,
                    slot: RecipeIconSlot::InputA,
                },
                ImageNode::new(icons.item(ItemKind::Raw(recipe.input_a))),
                Node {
                    width: Val::Px(16.0),
                    height: Val::Px(16.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            cell.spawn((
                Text::new("+"),
                TextFont::from_font_size(11.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));
            cell.spawn((
                RecipeIconNode {
                    recipe_index: idx,
                    slot: RecipeIconSlot::InputB,
                },
                ImageNode::new(icons.item(ItemKind::Raw(recipe.input_b))),
                Node {
                    width: Val::Px(16.0),
                    height: Val::Px(16.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            cell.spawn((
                Text::new(">"),
                TextFont::from_font_size(11.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));
            cell.spawn((
                RecipeIconNode {
                    recipe_index: idx,
                    slot: RecipeIconSlot::Output,
                },
                ImageNode::new(icons.item(ItemKind::Shell(recipe.output))),
                Node {
                    width: Val::Px(16.0),
                    height: Val::Px(16.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

fn spawn_relic_draft_modal(mut commands: Commands, view: Res<HudViewState>, icons: Res<HudIcons>) {
    spawn_relic_draft_modal_inner(&mut commands, view.into_inner(), icons.into_inner());
}

fn spawn_relic_draft_modal_inner(commands: &mut Commands, view: &HudViewState, icons: &HudIcons) {
    commands
        .spawn((
            RelicDraftModal {
                offers: view.draft_offers,
            },
            DespawnOnExit(HudPhase::RelicDraft),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            },
            BackgroundColor(SCRIM),
            GlobalZIndex(Z_RELIC_DRAFT),
            Pickable::default(),
        ))
        .with_children(|scrim| {
            scrim.spawn((
                Text::new("SALVAGE RELIC DRAFT"),
                TextFont::from_font_size(28.0),
                TextColor(BRASS_BRIGHT),
                Pickable::IGNORE,
            ));
            scrim.spawn((
                Text::new("Select 1 upgrade - Click a card or press [1] [2] [3]"),
                TextFont::from_font_size(14.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));

            scrim
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(18.0),
                        align_items: AlignItems::Stretch,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    for (idx, offer) in view.draft_offers.into_iter().enumerate() {
                        let card_index = match idx {
                            0 => 0u8,
                            1 => 1u8,
                            _ => 2u8,
                        };
                        spawn_draft_card(row, card_index, offer, icons);
                    }
                });
        });
}

fn spawn_draft_card(
    parent: &mut ChildSpawnerCommands,
    card_index: u8,
    offer: DraftOption,
    icons: &HudIcons,
) {
    let is_crimson_slot = card_index == 2;
    let style = if is_crimson_slot {
        HudButtonStyle::crimson()
    } else {
        HudButtonStyle::brass()
    };
    let border_px = if is_crimson_slot { 3.0 } else { 2.0 };
    let keycap = match card_index {
        0 => "[1]",
        1 => "[2]",
        _ => "[3]",
    };
    let meta = draft_card_meta(offer);

    parent
        .spawn((
            UiButton,
            Hovered::default(),
            Pickable::default(),
            style,
            Node {
                width: Val::Px(248.0),
                min_height: Val::Px(296.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(border_px)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(style.normal_bg),
            BorderColor::all(style.normal_border),
            observe(
                move |_activate: On<Activate>, mut actions: MessageWriter<HudAction>| {
                    actions.write(HudAction::PickRelic(card_index));
                },
            ),
        ))
        .with_children(|card| {
            if is_crimson_slot {
                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(3.0),
                        ..default()
                    },
                    BackgroundColor(CRIMSON_CRACKED),
                    Pickable::IGNORE,
                ));
            }
            spawn_draft_card_header(card, keycap, style.normal_border, is_crimson_slot, &meta);
            spawn_draft_card_icon_well(card, icons.draft_option(offer));
            spawn_draft_card_copy(card, &meta);
        });
}

struct DraftCardMeta {
    pill_label: &'static str,
    pill_color: Color,
    title: &'static str,
    body: String,
    drawback: Option<&'static str>,
}

fn draft_card_meta(offer: DraftOption) -> DraftCardMeta {
    match offer {
        DraftOption::Relic(relic) => {
            let copy = relic_card_copy(relic);
            if relic.is_cracked() {
                DraftCardMeta {
                    pill_label: "CRACKED RELIC",
                    pill_color: CRIMSON_CRACKED,
                    title: copy.name,
                    body: copy.primary.to_owned(),
                    drawback: copy.drawback,
                }
            } else {
                DraftCardMeta {
                    pill_label: "SALVAGE RELIC",
                    pill_color: TEXT_MUTED,
                    title: copy.name,
                    body: copy.primary.to_owned(),
                    drawback: None,
                }
            }
        }
        DraftOption::SalvageCache => DraftCardMeta {
            pill_label: "SALVAGE CACHE",
            pill_color: BRASS_BRIGHT,
            title: "Salvage Cache",
            body: format!("+{SALVAGE_CACHE_BOLTS} Bolts & +{SALVAGE_CACHE_HEAL} Rig HP"),
            drawback: None,
        },
    }
}

fn spawn_draft_card_header(
    parent: &mut ChildSpawnerCommands,
    keycap: &'static str,
    border_color: Color,
    is_crimson_slot: bool,
    meta: &DraftCardMeta,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|header| {
            header
                .spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(BG_INSET),
                    BorderColor::all(border_color),
                    Pickable::IGNORE,
                ))
                .with_children(|cap| {
                    cap.spawn((
                        Text::new(keycap),
                        TextFont::from_font_size(13.0),
                        TextColor(TEXT_PRIMARY),
                        Pickable::IGNORE,
                    ));
                });

            header
                .spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(BG_INSET),
                    BorderColor::all(if is_crimson_slot {
                        CRIMSON_CRACKED
                    } else {
                        BORDER_MUTED
                    }),
                    Pickable::IGNORE,
                ))
                .with_children(|pill| {
                    pill.spawn((
                        Text::new(meta.pill_label),
                        TextFont::from_font_size(11.0),
                        TextColor(meta.pill_color),
                        Pickable::IGNORE,
                    ));
                });
        });
}

fn spawn_draft_card_icon_well(parent: &mut ChildSpawnerCommands, icon: Handle<Image>) {
    parent
        .spawn((
            Node {
                width: Val::Px(84.0),
                height: Val::Px(84.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(BG_INSET),
            Pickable::IGNORE,
        ))
        .with_children(|well| {
            well.spawn((
                ImageNode::new(icon),
                Node {
                    width: Val::Px(64.0),
                    height: Val::Px(64.0),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
}

fn spawn_draft_card_copy(parent: &mut ChildSpawnerCommands, meta: &DraftCardMeta) {
    parent.spawn((
        Text::new(meta.title),
        TextFont::from_font_size(18.0),
        TextColor(TEXT_PRIMARY),
        TextLayout::justify(Justify::Center),
        Pickable::IGNORE,
    ));

    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|copy_col| {
            copy_col.spawn((
                Text::new(meta.body.clone()),
                TextFont::from_font_size(14.0),
                TextColor(TEXT_PRIMARY),
                TextLayout::justify(Justify::Center),
                Pickable::IGNORE,
            ));
            if let Some(drawback_text) = meta.drawback {
                copy_col.spawn((
                    Text::new(drawback_text),
                    TextFont::from_font_size(12.0),
                    TextColor(CRIMSON_CRACKED),
                    TextLayout::justify(Justify::Center),
                    Pickable::IGNORE,
                ));
            }
        });
}

fn spawn_intermission_banner(mut commands: Commands, view: Res<HudViewState>) {
    let view = view.into_inner();
    commands
        .spawn((
            DespawnOnExit(HudPhase::Intermission),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(84.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(Z_INTERMISSION),
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    width: Val::Px(460.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor::all(BRASS_BRIGHT),
                Pickable::IGNORE,
            ))
            .with_children(|banner| {
                spawn_intermission_header(banner, &view.intermission);
                spawn_intermission_bar(banner, &view.intermission);
                spawn_intermission_footer(banner, &view.intermission);
            });
        });
}

fn spawn_intermission_header(parent: &mut ChildSpawnerCommands, intermission: &IntermissionView) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|top| {
            top.spawn((
                Text::new("RIVAL PLUNGE INCOMING"),
                TextFont::from_font_size(16.0),
                TextColor(BRASS_BRIGHT),
                Pickable::IGNORE,
            ));
            top.spawn((
                IntermissionTimerText,
                Text::new(format_countdown_secs(intermission.remaining_secs)),
                TextFont::from_font_size(16.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_intermission_bar(parent: &mut ChildSpawnerCommands, intermission: &IntermissionView) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(8.0),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(BG_INSET),
            Pickable::IGNORE,
        ))
        .with_children(|track| {
            track.spawn((
                IntermissionBarFill,
                Node {
                    width: Val::Percent(bar_percent(
                        intermission.remaining_secs,
                        intermission.total_secs,
                    )),
                    height: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(BRASS_BRIGHT),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_intermission_footer(parent: &mut ChildSpawnerCommands, intermission: &IntermissionView) {
    let tier = format_boss_tier(intermission.next_tier);
    let next_name = &intermission.next_boss_name;
    let next_label = format!("NEXT: {tier} {next_name}");

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|bottom| {
            bottom.spawn((
                IntermissionBountyText,
                Text::new(format_intermission_bounty(
                    intermission.bounty_bolts,
                    intermission.hull_repair,
                )),
                TextFont::from_font_size(13.0),
                TextColor(HP_GOOD),
                Pickable::IGNORE,
            ));
            bottom.spawn((
                IntermissionNextBossText,
                Text::new(next_label),
                TextFont::from_font_size(13.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_grand_victory_overlay(mut commands: Commands, view: Res<HudViewState>) {
    let summary = &view.into_inner().summary;
    let stats = format!(
        "Rig HP: {}/{}  |  Relics: {}  |  Seed: #{:04X}",
        summary.rig_hp, summary.rig_max_hp, summary.relics_owned, summary.seed
    );
    spawn_end_overlay(
        &mut commands,
        HudPhase::GrandVictory,
        EndOverlayCopy {
            title: "GRAND VICTORY",
            title_color: BRASS_BRIGHT,
            border_color: BRASS_BRIGHT,
            subtitle: "All 3 Rival Rigs Crushed".to_owned(),
            stats,
            primary_label: "[C] Continue Endless",
            primary_action: HudAction::ContinueEndless,
            secondary_label: "[R] New Run",
            secondary_action: HudAction::NewRun,
        },
    );
}

fn spawn_defeat_overlay(mut commands: Commands, view: Res<HudViewState>) {
    let summary = &view.into_inner().summary;
    let subtitle = format!(
        "Fell at {} {}",
        format_boss_tier(summary.defeated_by_tier),
        summary.defeated_by_name
    );
    let stats = format!(
        "Bosses Cleared: {}  |  Relics: {}  |  Seed: #{:04X}",
        summary.bosses_cleared, summary.relics_owned, summary.seed
    );
    spawn_end_overlay(
        &mut commands,
        HudPhase::Defeat,
        EndOverlayCopy {
            title: "RIG BREACHED",
            title_color: CRIMSON_CRACKED,
            border_color: CRIMSON_CRACKED,
            subtitle,
            stats,
            primary_label: "[R] Retry",
            primary_action: HudAction::RetrySameSeed,
            secondary_label: "[N] New Seed",
            secondary_action: HudAction::NewSeed,
        },
    );
}

struct EndOverlayCopy {
    title: &'static str,
    title_color: Color,
    border_color: Color,
    subtitle: String,
    stats: String,
    primary_label: &'static str,
    primary_action: HudAction,
    secondary_label: &'static str,
    secondary_action: HudAction,
}

fn spawn_end_overlay(commands: &mut Commands, phase: HudPhase, copy: EndOverlayCopy) {
    commands
        .spawn((
            DespawnOnExit(phase),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(SCRIM),
            GlobalZIndex(Z_END_OVERLAY),
            Pickable::default(),
        ))
        .with_children(|scrim| {
            spawn_end_overlay_card(scrim, copy);
        });
}

fn spawn_end_overlay_card(parent: &mut ChildSpawnerCommands, copy: EndOverlayCopy) {
    parent
        .spawn((
            Node {
                width: Val::Px(480.0),
                padding: UiRect::all(Val::Px(24.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(16.0),
                border: UiRect::all(Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor::all(copy.border_color),
            Pickable::IGNORE,
        ))
        .with_children(|card| {
            card.spawn((
                Text::new(copy.title),
                TextFont::from_font_size(30.0),
                TextColor(copy.title_color),
                TextLayout::justify(Justify::Center),
                Pickable::IGNORE,
            ));

            card.spawn((
                Text::new(copy.subtitle),
                TextFont::from_font_size(15.0),
                TextColor(TEXT_PRIMARY),
                TextLayout::justify(Justify::Center),
                Pickable::IGNORE,
            ));

            card.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(BG_INSET),
                Pickable::IGNORE,
            ))
            .with_children(|strip| {
                strip.spawn((
                    Text::new(copy.stats),
                    TextFont::from_font_size(13.0),
                    TextColor(TEXT_PRIMARY),
                    Pickable::IGNORE,
                ));
            });

            card.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(14.0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|actions_row| {
                spawn_overlay_action_button(
                    actions_row,
                    copy.primary_label,
                    copy.primary_action,
                    HudButtonStyle::brass_primary(),
                );
                spawn_overlay_action_button(
                    actions_row,
                    copy.secondary_label,
                    copy.secondary_action,
                    HudButtonStyle::brass(),
                );
            });
        });
}

fn spawn_overlay_action_button(
    parent: &mut ChildSpawnerCommands,
    label: &'static str,
    action: HudAction,
    style: HudButtonStyle,
) {
    parent
        .spawn((
            UiButton,
            Hovered::default(),
            Pickable::default(),
            style,
            Node {
                padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(style.normal_bg),
            BorderColor::all(style.normal_border),
            observe(
                move |_activate: On<Activate>, mut actions: MessageWriter<HudAction>| {
                    actions.write(action);
                },
            ),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont::from_font_size(15.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn sync_hud_phase(
    view: Res<HudViewState>,
    current_phase: Res<State<HudPhase>>,
    mut next_phase: ResMut<NextState<HudPhase>>,
) {
    let target = view.into_inner().phase;
    if target != *current_phase.into_inner().get() {
        next_phase.set(target);
    }
}

pub(crate) fn handle_hud_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    view: Res<HudViewState>,
    latch: Res<InputLatch>,
    mut actions: MessageWriter<HudAction>,
) {
    if !latch.into_inner().is_window_focused() {
        return;
    }
    let keys = keys.into_inner();
    let active_phase = view.into_inner().phase;
    for key in HOTKEY_CANDIDATES {
        if keys.just_pressed(key)
            && let Some(action) = route_hotkey(active_phase, key)
        {
            actions.write(action);
        }
    }
}

type ButtonVisualQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static HudButtonStyle,
        &'static Hovered,
        Has<Pressed>,
        &'static mut BackgroundColor,
        &'static mut BorderColor,
    ),
    With<UiButton>,
>;

type BossTierTextQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Text, &'static mut TextColor),
    (With<BossTierText>, Without<BossNameText>),
>;

type MuteTextQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Text, &'static mut TextColor),
    (With<MuteButtonText>, Without<RoomBadgeText>),
>;

type BoltIconQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut ImageNode,
    (
        With<BoltIconNode>,
        Without<MachineSlotIcon>,
        Without<RecipeIconNode>,
    ),
>;

type MachineIconQuery<'w, 's> = Query<
    'w,
    's,
    (&'static MachineSlotIcon, &'static mut ImageNode),
    (Without<BoltIconNode>, Without<RecipeIconNode>),
>;

type RecipeIconQuery<'w, 's> = Query<
    'w,
    's,
    (&'static RecipeIconNode, &'static mut ImageNode),
    (Without<BoltIconNode>, Without<MachineSlotIcon>),
>;

type IntermissionTimerQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Text,
    (
        With<IntermissionTimerText>,
        Without<IntermissionBountyText>,
        Without<IntermissionNextBossText>,
    ),
>;

type IntermissionBountyQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Text,
    (
        With<IntermissionBountyText>,
        Without<IntermissionTimerText>,
        Without<IntermissionNextBossText>,
    ),
>;

type IntermissionNextQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Text,
    (
        With<IntermissionNextBossText>,
        Without<IntermissionTimerText>,
        Without<IntermissionBountyText>,
    ),
>;

fn update_button_visuals(mut query: ButtonVisualQuery) {
    for (style, hovered, pressed, mut bg, mut border) in &mut query {
        let (next_bg, next_border) = style.resolve_colors(hovered.get(), pressed);
        if bg.0 != next_bg {
            bg.0 = next_bg;
        }
        let target_border = BorderColor::all(next_border);
        if *border != target_border {
            *border = target_border;
        }
    }
}

fn update_top_bar_rig(
    view: Res<HudViewState>,
    mut hp_fill: Query<(&mut Node, &mut BackgroundColor), With<RigHpFill>>,
    mut hp_text: Query<&mut Text, (With<RigHpText>, Without<BoltCountText>)>,
    mut bolt_text: Query<&mut Text, (With<BoltCountText>, Without<RigHpText>)>,
) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    let width = Val::Percent(ratio_percent_u32(view.rig_hp, view.rig_max_hp));
    let fill_color = rig_hp_color(view.rig_hp, view.rig_max_hp);
    for (mut node, mut bg) in &mut hp_fill {
        if node.width != width {
            node.width = width;
        }
        if bg.0 != fill_color {
            bg.0 = fill_color;
        }
    }
    let hp_label = format_hp_fraction(view.rig_hp, view.rig_max_hp);
    for mut text in &mut hp_text {
        if text.0 != hp_label {
            text.0.clone_from(&hp_label);
        }
    }
    let bolts_label = view.bolts.to_string();
    for mut text in &mut bolt_text {
        if text.0 != bolts_label {
            text.0.clone_from(&bolts_label);
        }
    }
}

fn update_boss_identity(
    view: Res<HudViewState>,
    mut tier_badge: Query<&mut BorderColor, With<BossTierBadge>>,
    mut tier_text: BossTierTextQuery,
    mut name_text: Query<&mut Text, (With<BossNameText>, Without<BossTierText>)>,
) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    let tier_color = match view.boss_tier {
        BossTier::Campaign { .. } => BRASS_BORDER,
        BossTier::Endless { .. } => BRASS_BRIGHT,
    };
    let tier_border = BorderColor::all(tier_color);
    for mut border in &mut tier_badge {
        if *border != tier_border {
            *border = tier_border;
        }
    }
    let tier_label = format_boss_tier(view.boss_tier);
    for (mut text, mut color) in &mut tier_text {
        if text.0 != tier_label {
            text.0.clone_from(&tier_label);
        }
        if color.0 != tier_color {
            color.0 = tier_color;
        }
    }
    for mut text in &mut name_text {
        if text.0 != view.boss_name {
            text.0.clone_from(&view.boss_name);
        }
    }
}

fn update_boss_bars(
    view: Res<HudViewState>,
    mut boss_hp_fill: Query<&mut Node, (With<BossHpFill>, Without<SiegeBarFill>)>,
    mut boss_hp_text: Query<&mut Text, (With<BossHpText>, Without<SiegeBarText>)>,
    mut siege_frame: Query<&mut BorderColor, With<SiegeBarFrame>>,
    mut siege_fill: Query<&mut Node, (With<SiegeBarFill>, Without<BossHpFill>)>,
    mut siege_text: Query<&mut Text, (With<SiegeBarText>, Without<BossHpText>)>,
) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    let boss_width = Val::Percent(ratio_percent_u32(view.boss_hp, view.boss_max_hp));
    for mut node in &mut boss_hp_fill {
        if node.width != boss_width {
            node.width = boss_width;
        }
    }
    let boss_hp_label = format_hp_fraction(view.boss_hp, view.boss_max_hp);
    for mut text in &mut boss_hp_text {
        if text.0 != boss_hp_label {
            text.0.clone_from(&boss_hp_label);
        }
    }

    let siege_border = if view.siege_progress >= 0.85 {
        BorderColor::all(SIEGE_FILL)
    } else {
        BorderColor::all(BORDER_MUTED)
    };
    for mut border in &mut siege_frame {
        if *border != siege_border {
            *border = siege_border;
        }
    }
    let siege_width = Val::Percent(bar_percent(view.siege_progress, 1.0));
    for mut node in &mut siege_fill {
        if node.width != siege_width {
            node.width = siege_width;
        }
    }
    let siege_label = format_siege_label(view.siege_progress);
    for mut text in &mut siege_text {
        if text.0 != siege_label {
            text.0.clone_from(&siege_label);
        }
    }
}

fn update_top_bar_affixes(
    view: Res<HudViewState>,
    mut slots: Query<(
        &AffixBadgeSlot,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut texts: Query<(&AffixBadgeText, &mut Text, &mut TextColor)>,
) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    for (slot, mut node, mut bg, mut border) in &mut slots {
        if let Some(&affix) = view.boss_affixes.get(slot.0) {
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
            let target_border = BorderColor::all(affix_accent(affix));
            if bg.0 != BG_INSET {
                bg.0 = BG_INSET;
            }
            if *border != target_border {
                *border = target_border;
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }

    for (slot, mut text, mut color) in &mut texts {
        if let Some(&affix) = view.boss_affixes.get(slot.0) {
            let label = affix_label(affix);
            if text.0 != label {
                label.clone_into(&mut text.0);
            }
            if color.0 != TEXT_PRIMARY {
                color.0 = TEXT_PRIMARY;
            }
        } else if !text.0.is_empty() {
            text.0.clear();
        }
    }
}

fn update_top_bar_room_and_mute(
    view: Res<HudViewState>,
    mut room_frame: Query<&mut BorderColor, With<RoomBadgeFrame>>,
    mut room_text: Query<&mut Text, (With<RoomBadgeText>, Without<MuteButtonText>)>,
    mut mute_button: Query<&mut HudButtonStyle, With<MuteButton>>,
    mut mute_text: MuteTextQuery,
) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    let room_border = BorderColor::all(room_accent(view.room));
    for mut border in &mut room_frame {
        if *border != room_border {
            *border = room_border;
        }
    }
    let next_room_label = room_label(view.room);
    for mut text in &mut room_text {
        if text.0 != next_room_label {
            next_room_label.clone_into(&mut text.0);
        }
    }
    let next_mute_style = if view.muted {
        HudButtonStyle::crimson()
    } else {
        HudButtonStyle::brass()
    };
    for mut style in &mut mute_button {
        if style.normal_border != next_mute_style.normal_border {
            *style = next_mute_style;
        }
    }
    let (next_mute_label, next_mute_color) = if view.muted {
        ("[M] MUTE", TEXT_MUTED)
    } else {
        ("[M] SFX", TEXT_PRIMARY)
    };
    for (mut text, mut color) in &mut mute_text {
        if text.0 != next_mute_label {
            next_mute_label.clone_into(&mut text.0);
        }
        if color.0 != next_mute_color {
            color.0 = next_mute_color;
        }
    }
}

fn update_head_stack_strip(
    view: Res<HudViewState>,
    icons: Res<HudIcons>,
    mut header_text: Query<&mut Text, With<HeadStackHeaderText>>,
    mut pips: Query<(&HeadStackPip, &mut Node, &mut BorderColor), Without<HeadStackPipIcon>>,
    mut pip_icons: Query<(&HeadStackPipIcon, &mut Node, &mut ImageNode), Without<HeadStackPip>>,
) {
    if !view.is_changed() && !icons.is_changed() {
        return;
    }
    let view = view.into_inner();
    let icons = icons.into_inner();
    let capacity = usize::from(view.head_stack_capacity.clamp(3, 4));
    let header_label = format!("STACK {}/{capacity}", view.head_stack_items.len());
    for mut text in &mut header_text {
        if text.0 != header_label {
            text.0.clone_from(&header_label);
        }
    }

    let top_index = view.head_stack_items.len().checked_sub(1);
    for (pip, mut node, mut border) in &mut pips {
        let visible = pip.0 < capacity;
        let next_display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != next_display {
            node.display = next_display;
        }
        let next_border = if Some(pip.0) == top_index {
            BorderColor::all(BRASS_BRIGHT)
        } else if pip.0 < view.head_stack_items.len() {
            BorderColor::all(BRASS_BORDER)
        } else {
            BorderColor::all(BORDER_MUTED)
        };
        if *border != next_border {
            *border = next_border;
        }
    }

    for (icon_slot, mut node, mut image_node) in &mut pip_icons {
        if let Some(item) = view.head_stack_items.get(icon_slot.0).copied() {
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
            let handle = icons.item(item);
            if image_node.image != handle {
                image_node.image = handle;
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

fn update_machine_hotbar(
    view: Res<HudViewState>,
    mut buttons: Query<(&MachineSlotButton, &mut HudButtonStyle)>,
    mut costs: Query<(&MachineCostText, &mut Text, &mut TextColor)>,
) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    for (slot, mut style) in &mut buttons {
        style.selected = view.selected_machine == Some(slot.0);
    }
    for (slot, mut text, mut color) in &mut costs {
        let cost = view
            .machine_costs
            .get(machine_slot_index(slot.0))
            .copied()
            .unwrap_or_default();
        let next_label = format!("{cost}B");
        if text.0 != next_label {
            text.0 = next_label;
        }
        let next_color = if view.bolts >= cost {
            BRASS_BRIGHT
        } else {
            CRIMSON_CRACKED
        };
        if color.0 != next_color {
            color.0 = next_color;
        }
    }
}

fn update_recipe_strip(view: Res<HudViewState>, mut cells: Query<(&RecipeCell, &mut BorderColor)>) {
    if !view.is_changed() {
        return;
    }
    let view = view.into_inner();
    let top_item = view.head_stack_items.last().copied();
    for (cell, mut border) in &mut cells {
        let highlighted = RECIPES
            .get(cell.0)
            .is_some_and(|recipe| recipe_matches_top_item(*recipe, top_item));
        let next_border = if highlighted {
            BorderColor::all(BRASS_BRIGHT)
        } else {
            BorderColor::all(BORDER_MUTED)
        };
        if *border != next_border {
            *border = next_border;
        }
    }
}

fn sync_hud_icons(
    icons: Res<HudIcons>,
    mut bolt_icon: BoltIconQuery,
    mut machine_icons: MachineIconQuery,
    mut recipe_icons: RecipeIconQuery,
) {
    if !icons.is_changed() {
        return;
    }
    let icons = icons.into_inner();
    for mut image in &mut bolt_icon {
        if image.image != icons.bolt {
            image.image = icons.bolt.clone();
        }
    }
    for (slot, mut image) in &mut machine_icons {
        let next = icons.machine(slot.0);
        if image.image != next {
            image.image = next;
        }
    }
    for (node, mut image) in &mut recipe_icons {
        if let Some(recipe) = RECIPES.get(node.recipe_index) {
            let item = match node.slot {
                RecipeIconSlot::InputA => ItemKind::Raw(recipe.input_a),
                RecipeIconSlot::InputB => ItemKind::Raw(recipe.input_b),
                RecipeIconSlot::Output => ItemKind::Shell(recipe.output),
            };
            let next = icons.item(item);
            if image.image != next {
                image.image = next;
            }
        }
    }
}

fn sync_relic_draft_modal(
    mut commands: Commands,
    view: Res<HudViewState>,
    icons: Res<HudIcons>,
    mut modals: Query<(Entity, &RelicDraftModal)>,
) {
    let icons_changed = icons.is_changed();
    if !view.is_changed() && !icons_changed {
        return;
    }
    let view = view.into_inner();
    let icons = icons.into_inner();
    let needs_respawn = modals
        .iter_mut()
        .next()
        .is_none_or(|(_, modal)| modal.offers != view.draft_offers || icons_changed);
    if !needs_respawn {
        return;
    }
    for (entity, _) in &mut modals {
        commands.entity(entity).despawn();
    }
    spawn_relic_draft_modal_inner(&mut commands, view, icons);
}

fn update_intermission_banner(
    view: Res<HudViewState>,
    mut timer_text: IntermissionTimerQuery,
    mut bar_fill: Query<&mut Node, With<IntermissionBarFill>>,
    mut bounty_text: IntermissionBountyQuery,
    mut next_text: IntermissionNextQuery,
) {
    if !view.is_changed() {
        return;
    }
    let intermission = &view.into_inner().intermission;
    let timer_label = format_countdown_secs(intermission.remaining_secs);
    for mut text in &mut timer_text {
        if text.0 != timer_label {
            text.0.clone_from(&timer_label);
        }
    }
    let width = Val::Percent(bar_percent(
        intermission.remaining_secs,
        intermission.total_secs,
    ));
    for mut node in &mut bar_fill {
        if node.width != width {
            node.width = width;
        }
    }
    let bounty_label =
        format_intermission_bounty(intermission.bounty_bolts, intermission.hull_repair);
    for mut text in &mut bounty_text {
        if text.0 != bounty_label {
            text.0.clone_from(&bounty_label);
        }
    }
    let next_label = format!(
        "NEXT: {} {}",
        format_boss_tier(intermission.next_tier),
        intermission.next_boss_name
    );
    for mut text in &mut next_text {
        if text.0 != next_label {
            text.0.clone_from(&next_label);
        }
    }
}

fn handle_disruption_toasts(
    mut commands: Commands,
    mut reader: MessageReader<EcosystemDisruption>,
    phase: Res<State<HudPhase>>,
    mut existing: Query<Entity, With<DisruptionToastRoot>>,
) {
    let mut latest = None;
    for msg in reader.read() {
        latest = Some(msg.kind);
    }
    let Some(kind) = latest else {
        return;
    };
    for entity in &mut existing {
        commands.entity(entity).despawn();
    }
    let top_px = if *phase.into_inner().get() == HudPhase::Intermission {
        TOAST_TOP_INTERMISSION_PX
    } else {
        TOAST_TOP_DEFAULT_PX
    };
    let accent = kind.accent();

    commands
        .spawn((
            DisruptionToastRoot { kind, elapsed: 0.0 },
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(top_px),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(Z_TOAST),
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                DisruptionToastCard,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::axes(Val::Px(20.0), Val::Px(10.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL.with_alpha(0.0)),
                BorderColor::all(accent.with_alpha(0.0)),
                Pickable::IGNORE,
            ))
            .with_children(|card| {
                card.spawn((
                    DisruptionToastText { base_color: accent },
                    Text::new(kind.headline()),
                    TextFont::from_font_size(18.0),
                    TextColor(accent.with_alpha(0.0)),
                    Pickable::IGNORE,
                ));
                card.spawn((
                    DisruptionToastText {
                        base_color: TEXT_PRIMARY,
                    },
                    Text::new(kind.subline()),
                    TextFont::from_font_size(15.0),
                    TextColor(TEXT_PRIMARY.with_alpha(0.0)),
                    Pickable::IGNORE,
                ));
            });
        });
}

fn tick_disruption_toast(
    mut commands: Commands,
    time: Res<Time>,
    phase: Res<State<HudPhase>>,
    mut roots: Query<(Entity, &mut DisruptionToastRoot, &mut Node)>,
    mut cards: Query<(&mut BackgroundColor, &mut BorderColor), With<DisruptionToastCard>>,
    mut texts: Query<(&DisruptionToastText, &mut TextColor)>,
) {
    let dt = time.into_inner().delta_secs();
    let target_top = Val::Px(if *phase.into_inner().get() == HudPhase::Intermission {
        TOAST_TOP_INTERMISSION_PX
    } else {
        TOAST_TOP_DEFAULT_PX
    });

    let mut active_state = None;
    for (entity, mut root, mut node) in &mut roots {
        root.elapsed += dt;
        if root.elapsed >= TOAST_DURATION_SECS {
            commands.entity(entity).despawn();
            continue;
        }
        if node.top != target_top {
            node.top = target_top;
        }
        active_state = Some((root.kind, toast_alpha(root.elapsed, TOAST_DURATION_SECS)));
    }

    let Some((kind, alpha)) = active_state else {
        return;
    };
    let accent = kind.accent();
    let next_bg = BG_PANEL.with_alpha(BG_PANEL.alpha() * alpha);
    let next_border = BorderColor::all(accent.with_alpha(accent.alpha() * alpha));
    for (mut bg, mut border) in &mut cards {
        bg.0 = next_bg;
        *border = next_border;
    }
    for (meta, mut color) in &mut texts {
        color.0 = meta.base_color.with_alpha(meta.base_color.alpha() * alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cronch_core::nz_u16;

    #[test]
    fn phase_isolated_hotkey_routing() {
        let all_phases = [
            HudPhase::ActiveDuel,
            HudPhase::RelicDraft,
            HudPhase::Intermission,
            HudPhase::GrandVictory,
            HudPhase::Defeat,
        ];
        for phase in all_phases {
            assert_eq!(
                route_hotkey(phase, KeyCode::KeyM),
                Some(HudAction::ToggleMute)
            );
            assert_eq!(route_hotkey(phase, KeyCode::Space), None);
        }

        assert_eq!(
            route_hotkey(HudPhase::RelicDraft, KeyCode::Digit1),
            Some(HudAction::PickRelic(0))
        );
        assert_eq!(
            route_hotkey(HudPhase::RelicDraft, KeyCode::Digit2),
            Some(HudAction::PickRelic(1))
        );
        assert_eq!(
            route_hotkey(HudPhase::RelicDraft, KeyCode::Digit3),
            Some(HudAction::PickRelic(2))
        );
        assert_eq!(route_hotkey(HudPhase::RelicDraft, KeyCode::Digit4), None);
        assert_eq!(route_hotkey(HudPhase::RelicDraft, KeyCode::KeyR), None);
        assert_eq!(route_hotkey(HudPhase::RelicDraft, KeyCode::KeyC), None);

        for phase in [HudPhase::ActiveDuel, HudPhase::Intermission] {
            assert_eq!(
                route_hotkey(phase, KeyCode::Digit1),
                Some(HudAction::SelectMachine(MachineKind::Conveyor))
            );
            assert_eq!(
                route_hotkey(phase, KeyCode::Digit2),
                Some(HudAction::SelectMachine(MachineKind::PneumaticLift))
            );
            assert_eq!(
                route_hotkey(phase, KeyCode::Digit3),
                Some(HudAction::SelectMachine(MachineKind::AutoDrill))
            );
            assert_eq!(
                route_hotkey(phase, KeyCode::Digit4),
                Some(HudAction::SelectMachine(MachineKind::CronchPress))
            );
            assert_eq!(route_hotkey(phase, KeyCode::KeyC), None);
            assert_eq!(route_hotkey(phase, KeyCode::KeyR), None);
            assert_eq!(route_hotkey(phase, KeyCode::KeyN), None);
        }

        assert_eq!(
            route_hotkey(HudPhase::GrandVictory, KeyCode::KeyC),
            Some(HudAction::ContinueEndless)
        );
        assert_eq!(
            route_hotkey(HudPhase::GrandVictory, KeyCode::KeyR),
            Some(HudAction::NewRun)
        );
        assert_eq!(route_hotkey(HudPhase::GrandVictory, KeyCode::Digit1), None);
        assert_eq!(route_hotkey(HudPhase::GrandVictory, KeyCode::KeyN), None);

        assert_eq!(
            route_hotkey(HudPhase::Defeat, KeyCode::KeyR),
            Some(HudAction::RetrySameSeed)
        );
        assert_eq!(
            route_hotkey(HudPhase::Defeat, KeyCode::KeyN),
            Some(HudAction::NewSeed)
        );
        assert_eq!(route_hotkey(HudPhase::Defeat, KeyCode::KeyC), None);
        assert_eq!(route_hotkey(HudPhase::Defeat, KeyCode::Digit1), None);
    }

    #[test]
    fn boss_tier_and_hp_siege_formatting() {
        assert_eq!(format_boss_tier(boss_tier_for_wave(1)), "[1/3]");
        assert_eq!(format_boss_tier(boss_tier_for_wave(3)), "[3/3]");
        assert_eq!(format_boss_tier(boss_tier_for_wave(4)), "ENDLESS D4");
        assert_eq!(format_boss_tier(boss_tier_for_wave(12)), "ENDLESS D12");

        assert_eq!(format_hp_fraction(85, 120), "85 / 120");
        assert_eq!(format_siege_label(0.0), "SIEGE 0%");
        assert_eq!(format_siege_label(0.744), "SIEGE 74%");
        assert_eq!(format_siege_label(1.0), "SIEGE 100%");
        assert_eq!(format_siege_label(1.5), "SIEGE 100%");
        assert_eq!(format_siege_label(f32::NAN), "SIEGE 0%");

        assert!((bar_percent(1.75, 3.5) - 50.0).abs() < 1e-4);
        assert!((bar_percent(-5.0, 10.0) - 0.0).abs() < 1e-4);
        assert!((bar_percent(20.0, 10.0) - 100.0).abs() < 1e-4);
        assert!((bar_percent(5.0, 0.0) - 0.0).abs() < 1e-4);
        assert!((bar_percent(f32::INFINITY, 10.0) - 0.0).abs() < 1e-4);

        assert!((ratio_percent_u32(0, 120) - 0.0).abs() < 1e-4);
        assert!((ratio_percent_u32(60, 120) - 50.0).abs() < 1e-4);
        assert!((ratio_percent_u32(150, 120) - 100.0).abs() < 1e-4);
        assert!((ratio_percent_u32(10, 0) - 0.0).abs() < 1e-4);

        assert_eq!(rig_hp_color(61, 120), HP_GOOD);
        assert_eq!(rig_hp_color(60, 120), HP_WARN);
        assert_eq!(rig_hp_color(30, 120), HP_WARN);
        assert_eq!(rig_hp_color(29, 120), CRIMSON_CRACKED);
        assert_eq!(rig_hp_color(0, 0), CRIMSON_CRACKED);
    }

    #[test]
    fn toast_alpha_and_diegetic_helpers() {
        assert!((toast_alpha(0.0, TOAST_DURATION_SECS) - 0.0).abs() < 1e-4);
        assert!((toast_alpha(0.075, TOAST_DURATION_SECS) - 0.5).abs() < 1e-4);
        assert!((toast_alpha(0.15, TOAST_DURATION_SECS) - 1.0).abs() < 1e-4);
        assert!((toast_alpha(1.0, TOAST_DURATION_SECS) - 1.0).abs() < 1e-4);
        assert!((toast_alpha(1.90, TOAST_DURATION_SECS) - 1.0).abs() < 1e-4);
        assert!((toast_alpha(2.15, TOAST_DURATION_SECS) - 0.5).abs() < 1e-4);
        assert!((toast_alpha(2.40, TOAST_DURATION_SECS) - 0.0).abs() < 1e-4);
        assert!((toast_alpha(f32::NAN, TOAST_DURATION_SECS) - 0.0).abs() < 1e-4);
        assert!((toast_alpha(1.0, 0.0) - 0.0).abs() < 1e-4);

        let mut style = HudButtonStyle::brass();
        assert_eq!(
            style.resolve_colors(false, false),
            (style.normal_bg, style.normal_border)
        );
        style.selected = true;
        assert_eq!(
            style.resolve_colors(false, false),
            (style.selected_bg, style.selected_border)
        );
        assert_eq!(
            style.resolve_colors(true, false),
            (style.hover_bg, style.hover_border)
        );
        assert_eq!(
            style.resolve_colors(true, true),
            (style.pressed_bg, style.pressed_border)
        );
        style.disabled = true;
        assert_eq!(
            style.resolve_colors(true, true),
            (BG_BUTTON_DISABLED, BORDER_MUTED)
        );

        assert!(recipe_matches_top_item(
            RECIPES[1],
            Some(ItemKind::Raw(RawKind::Ore))
        ));
        assert!(recipe_matches_top_item(
            RECIPES[1],
            Some(ItemKind::GoblinBroth)
        ));
        assert!(!recipe_matches_top_item(
            RECIPES[0],
            Some(ItemKind::Raw(RawKind::Critter))
        ));
        assert!(!recipe_matches_top_item(
            RECIPES[0],
            Some(ItemKind::Shell(ShellKind::CragSlug))
        ));
        assert!(!recipe_matches_top_item(RECIPES[0], None));

        assert_eq!(
            HudPhase::from_run_phase(RunPhase::ActiveCombat),
            HudPhase::ActiveDuel
        );
        assert_eq!(
            HudPhase::from_run_phase(RunPhase::SalvageDraft {
                next_wave: nz_u16::<1>(),
                offers: [DraftOption::SalvageCache; 3],
            }),
            HudPhase::RelicDraft
        );
        assert_eq!(
            HudPhase::from_run_phase(RunPhase::WaveTransition {
                ticks_remaining: nz_u16::<210>(),
                next_wave: nz_u16::<2>(),
            }),
            HudPhase::Intermission
        );
        assert_eq!(
            HudPhase::from_run_phase(RunPhase::VictoryChoice),
            HudPhase::GrandVictory
        );
        assert_eq!(HudPhase::from_run_phase(RunPhase::Defeat), HudPhase::Defeat);
    }
}
