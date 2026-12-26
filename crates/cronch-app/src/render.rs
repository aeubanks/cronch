use core::f32::consts::PI;

use bevy::camera::ScalingMode;
use bevy::ecs::query::QueryFilter;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use cronch_core::{
    Caste, CreatureEmote, Critter, CritterBehavior, Dir, DreadnoughtKind, ItemKind, MachineKind,
    ProjectileOwner, RawKind, RoomId, RoomState, ShellKind, SiegeBeamState, SimEvent, SimWorld,
    Species, TILE_SUB, Tile, validate_placement,
};

use crate::hud::HudIcons;
use crate::input::{InputLatch, cursor_tile_for_grid};
use crate::juice::{FlashKind, JuiceState};
use crate::sprites::{SpriteAtlas, SpriteId};
use crate::{SimEventQueue, SimResource};

pub(crate) const TILE_PX: f32 = 32.0;

const VIRTUAL_WIDTH: f32 = 1280.0;
const VIRTUAL_HEIGHT: f32 = 720.0;
const ROOM_FLASH_DURATION: f32 = 0.22;
const ROOM_FLASH_PEAK_REMAINING: f32 = 0.16;
const ROOM_FLASH_MAX_ALPHA: f32 = 0.78;
const PLAYER_RIG_CENTER: Vec2 = Vec2::new(37.5 * TILE_PX, 22.0 * TILE_PX);
const PLAYER_CANNON_POS: Vec2 = Vec2::new(40.5 * TILE_PX, 22.5 * TILE_PX);
const RIVAL_RIG_CENTER: Vec2 = Vec2::new(58.0 * TILE_PX, 22.0 * TILE_PX);
const RIVAL_CANNON_POS: Vec2 = Vec2::new(54.5 * TILE_PX, 22.5 * TILE_PX);
const RIVAL_MUZZLE_POS: Vec2 = Vec2::new(54.0 * TILE_PX, 22.5 * TILE_PX);

pub(crate) mod z_layer {
    pub(crate) const BACKDROP: f32 = 0.0;
    pub(crate) const ROOM_PROPS_NESTS: f32 = 2.0;
    pub(crate) const TERRAIN_TILES: f32 = 4.0;
    pub(crate) const RIG_CHASSIS: f32 = 6.0;
    pub(crate) const RIG_CANNONS: f32 = 7.0;
    pub(crate) const MACHINES: f32 = 8.0;
    pub(crate) const LEADER_AURA: f32 = 9.0;
    pub(crate) const LOOSE_ITEMS: f32 = 10.0;
    pub(crate) const CRITTERS: f32 = 12.0;
    pub(crate) const LEADERS: f32 = 12.5;
    pub(crate) const CRITTER_MOUTHS: f32 = 13.0;
    pub(crate) const PLAYER: f32 = 14.0;
    pub(crate) const HEAD_STACK: f32 = 15.0;
    pub(crate) const PROJECTILES: f32 = 16.0;
    pub(crate) const TELEGRAPHS_GHOST: f32 = 18.0;
    pub(crate) const INTENT_EMOTES: f32 = 19.0;
    pub(crate) const DISRUPTION_GLYPHS: f32 = 20.0;
    pub(crate) const COMBAT_FX: f32 = 22.0;
    pub(crate) const ROOM_FLASH: f32 = 25.0;
}

#[derive(Resource)]
pub(crate) struct LeaderAuraAssets {
    mesh: Handle<Mesh>,
    material: Handle<ColorMaterial>,
}

#[derive(Component)]
pub(crate) struct MainCamera;

#[derive(Component)]
pub(crate) struct BackdropSprite;

#[derive(Component)]
pub(crate) struct RoomFlashOverlay;

#[derive(Component)]
pub(crate) struct TileSprite;

#[derive(Component, Default)]
pub(crate) struct WorldSprite;

#[derive(Component, Default)]
pub(crate) struct CritterPoolSprite;

#[derive(Component)]
pub(crate) struct LeaderAuraMesh;

#[derive(Component)]
pub(crate) struct DisruptionGlyph;

#[derive(Resource, Default)]
pub(crate) struct TileRenderCache {
    room: Option<RoomId>,
    width: u16,
    height: u16,
    tiles: Vec<Tile>,
    entities: Vec<Option<Entity>>,
}

struct TransientFx {
    room: RoomId,
    sprite: SpriteId,
    pos: Vec2,
    color: Color,
    remaining_secs: f32,
    total_secs: f32,
}

#[derive(Resource, Default)]
pub(crate) struct RenderVisualState {
    last_room: Option<RoomId>,
    camera_pos: Vec2,
    room_flash_remaining: f32,
    cannon_recoil_secs: f32,
    rival_hit_flash_secs: f32,
    hero_action_secs: f32,
    fx_list: Vec<TransientFx>,
}

impl RenderVisualState {
    fn push_fx(
        &mut self,
        room: RoomId,
        sprite: SpriteId,
        pos: Vec2,
        color: Color,
        duration_secs: f32,
    ) {
        self.fx_list.push(TransientFx {
            room,
            sprite,
            pos,
            color,
            remaining_secs: duration_secs,
            total_secs: duration_secs,
        });
    }
}

#[derive(Component, Default)]
pub(crate) struct ParticlePoolSprite;

#[derive(Resource, Default)]
pub(crate) struct WorldRenderPools {
    sprites: Vec<Entity>,
    particles: Vec<Entity>,
}

#[derive(Resource, Default)]
pub(crate) struct CritterRenderPools {
    sprites: Vec<Entity>,
    auras: Vec<Entity>,
    glyphs: Vec<Entity>,
}

struct SpriteSlot {
    sprite: SpriteId,
    pos: Vec3,
    color: Color,
    flip_x: bool,
    custom_size: Option<Vec2>,
    scale: Vec3,
    rotation: Quat,
}

impl SpriteSlot {
    fn simple(sprite: SpriteId, pos: Vec3) -> Self {
        Self {
            sprite,
            pos,
            color: Color::WHITE,
            flip_x: false,
            custom_size: None,
            scale: Vec3::ONE,
            rotation: Quat::IDENTITY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MouthOverlay {
    MouthO,
    MouthAh,
    MouthGrin,
}

impl MouthOverlay {
    #[must_use]
    pub(crate) const fn sprite_id(self) -> SpriteId {
        match self {
            Self::MouthO => SpriteId::MouthO,
            Self::MouthAh => SpriteId::MouthAh,
            Self::MouthGrin => SpriteId::MouthGrin,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TalkPose {
    pub(crate) mouth: Option<MouthOverlay>,
    pub(crate) anchor_px: (i16, i16),
    pub(crate) scale_x: f32,
    pub(crate) scale_y: f32,
    pub(crate) bob_y_px: f32,
    pub(crate) env: f32,
}

impl TalkPose {
    pub(crate) const REST: Self = Self {
        mouth: None,
        anchor_px: (0, 0),
        scale_x: 1.0,
        scale_y: 1.0,
        bob_y_px: 0.0,
        env: 0.0,
    };
}

type MainCameraQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut Transform,
    (
        With<MainCamera>,
        Without<BackdropSprite>,
        Without<RoomFlashOverlay>,
    ),
>;

type BackdropQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Sprite, &'static mut Transform),
    (
        With<BackdropSprite>,
        Without<MainCamera>,
        Without<RoomFlashOverlay>,
    ),
>;

type RoomFlashQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Sprite, &'static mut Transform),
    (
        With<RoomFlashOverlay>,
        Without<MainCamera>,
        Without<BackdropSprite>,
    ),
>;

#[derive(SystemParam)]
pub(crate) struct CameraVisualQueries<'w, 's> {
    camera: MainCameraQuery<'w, 's>,
    backdrop: BackdropQuery<'w, 's>,
    flash: RoomFlashQuery<'w, 's>,
}

type CritterSpriteQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (
        With<CritterPoolSprite>,
        Without<LeaderAuraMesh>,
        Without<DisruptionGlyph>,
    ),
>;

type LeaderAuraQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (
        With<LeaderAuraMesh>,
        Without<CritterPoolSprite>,
        Without<DisruptionGlyph>,
    ),
>;

type DisruptionGlyphQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Text2d,
        &'static mut TextColor,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (
        With<DisruptionGlyph>,
        Without<CritterPoolSprite>,
        Without<LeaderAuraMesh>,
    ),
>;

#[derive(SystemParam)]
pub(crate) struct CritterQueries<'w, 's> {
    sprites: CritterSpriteQuery<'w, 's>,
    auras: LeaderAuraQuery<'w, 's>,
    glyphs: DisruptionGlyphQuery<'w, 's>,
}

#[must_use]
pub(crate) fn sub_to_world(sub: i32) -> f32 {
    let tiles = i16::try_from(sub.div_euclid(TILE_SUB)).unwrap_or(0);
    let rem = u8::try_from(sub.rem_euclid(TILE_SUB)).unwrap_or(0);
    f32::from(tiles) * TILE_PX + f32::from(rem) * 0.125
}

#[must_use]
pub(crate) const fn emote_sprite_id(emote: CreatureEmote) -> SpriteId {
    match emote {
        CreatureEmote::Heart => SpriteId::EmoteHeart,
        CreatureEmote::Rage => SpriteId::EmoteRage,
        CreatureEmote::Alert => SpriteId::EmoteAlert,
        CreatureEmote::Forage => SpriteId::EmoteForage,
        CreatureEmote::Cook => SpriteId::EmoteCook,
        CreatureEmote::Panic => SpriteId::EmotePanic,
        CreatureEmote::Stun => SpriteId::EmoteStun,
    }
}

#[must_use]
pub(crate) const fn syllable_period_ticks(caste: Caste, emote: CreatureEmote) -> f32 {
    let base = match caste {
        Caste::GoblinTinker => 5.5,
        Caste::SlimeCrown | Caste::BeetleMatriarch | Caste::GoblinWarchief => 9.0,
        Caste::GoblinChef => 8.0,
        Caste::SlimeGrazer
        | Caste::BeetleMiner
        | Caste::BeetleGuard
        | Caste::GoblinScavenger
        | Caste::CaveGrub => 7.2,
    };
    let factor = match emote {
        CreatureEmote::Panic => 0.78,
        CreatureEmote::Alert | CreatureEmote::Rage => 0.88,
        CreatureEmote::Heart => 0.96,
        CreatureEmote::Cook | CreatureEmote::Forage => 1.08,
        CreatureEmote::Stun => 1.24,
    };
    base * factor
}

#[must_use]
pub(crate) const fn face_anchor_px(caste: Caste, facing: Dir) -> (i16, i16) {
    let (dx, dy) = match caste {
        Caste::SlimeGrazer => (4, 14),
        Caste::SlimeCrown => (6, 20),
        Caste::BeetleMiner | Caste::BeetleGuard => (12, 12),
        Caste::BeetleMatriarch => (16, 15),
        Caste::GoblinScavenger => (7, 20),
        Caste::GoblinChef => (7, 22),
        Caste::GoblinTinker => (7, 19),
        Caste::GoblinWarchief => (10, 24),
        Caste::CaveGrub => (8, 10),
    };
    match facing {
        Dir::Right => (dx, dy),
        Dir::Left => (-dx, dy),
    }
}

#[must_use]
pub(crate) fn eval_talk_pose(critter: &Critter, interp_alpha: f32) -> TalkPose {
    if critter.speech_ticks_left == 0 {
        return TalkPose::REST;
    }
    let emote = critter.emote();
    let remaining = (f32::from(critter.speech_ticks_left) - interp_alpha.clamp(0.0, 1.0)).max(0.0);
    let period = syllable_period_ticks(critter.caste, emote);
    let syl_pos = remaining / period;
    let mut syl_idx: u8 = 0;
    while syl_idx < 12 && f32::from(syl_idx + 1) <= syl_pos {
        syl_idx += 1;
    }
    let slot_u = (1.0 - (syl_pos - f32::from(syl_idx))).clamp(0.0, 1.0);

    let raw_env = if slot_u < 0.74 {
        (PI * (slot_u / 0.74)).sin().max(0.0).powf(0.75)
    } else {
        0.0
    };
    let tail_fade = (remaining / 4.0).clamp(0.0, 1.0);
    let env = raw_env * tail_fade;
    let mouth = pick_mouth_overlay(emote, critter.caste, env, syl_idx);

    let (amp, bob_px) = talk_motion_tuning(critter.caste);
    let rebound = if slot_u >= 0.74 {
        -0.25 * ((slot_u - 0.74) / 0.26 * PI).sin() * tail_fade
    } else {
        0.0
    };
    let stretch = amp * (env + rebound);
    let scale_y = (1.0 + stretch).clamp(0.88, 1.15);
    let scale_x = (1.0 / scale_y).clamp(0.88, 1.15);
    let bob_y_px = (bob_px * env).max(0.0);

    let (ax, ay) = face_anchor_px(critter.caste, critter.facing);
    let jaw_drop = i16::from(mouth == Some(MouthOverlay::MouthAh) && env > 0.68);

    TalkPose {
        mouth,
        anchor_px: (ax, ay - jaw_drop),
        scale_x,
        scale_y,
        bob_y_px,
        env,
    }
}

const fn pick_mouth_overlay(
    emote: CreatureEmote,
    caste: Caste,
    env: f32,
    syl_idx: u8,
) -> Option<MouthOverlay> {
    if env < 0.16 {
        return None;
    }
    Some(match emote {
        CreatureEmote::Heart | CreatureEmote::Cook => {
            if env >= 0.64 && !syl_idx.is_multiple_of(2) {
                MouthOverlay::MouthAh
            } else {
                MouthOverlay::MouthGrin
            }
        }
        CreatureEmote::Rage => {
            if env >= 0.42 || matches!(caste, Caste::GoblinWarchief) {
                MouthOverlay::MouthAh
            } else {
                MouthOverlay::MouthO
            }
        }
        CreatureEmote::Alert => {
            if env >= 0.56 {
                MouthOverlay::MouthAh
            } else {
                MouthOverlay::MouthO
            }
        }
        CreatureEmote::Panic | CreatureEmote::Stun => {
            if env >= 0.45 && syl_idx.is_multiple_of(2) {
                MouthOverlay::MouthO
            } else {
                MouthOverlay::MouthAh
            }
        }
        CreatureEmote::Forage => {
            if syl_idx.is_multiple_of(2) {
                MouthOverlay::MouthO
            } else {
                MouthOverlay::MouthGrin
            }
        }
    })
}

const fn talk_motion_tuning(caste: Caste) -> (f32, f32) {
    match caste {
        Caste::SlimeGrazer => (0.11, 2.0),
        Caste::SlimeCrown => (0.095, 1.6),
        Caste::BeetleMiner | Caste::BeetleGuard => (0.045, 0.8),
        Caste::BeetleMatriarch => (0.05, 1.0),
        Caste::GoblinScavenger => (0.08, 1.5),
        Caste::GoblinChef => (0.09, 1.8),
        Caste::GoblinTinker => (0.085, 1.6),
        Caste::GoblinWarchief => (0.075, 1.3),
        Caste::CaveGrub => (0.06, 1.0),
    }
}

pub(crate) fn setup_renderer(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let atlas = SpriteAtlas::load(&mut images);
    let backdrop_handle = atlas.handle(SpriteId::BgCavernStrata);
    let hud_icons = HudIcons::from_atlas(&atlas);
    commands.insert_resource(atlas);
    commands.insert_resource(hud_icons);

    let aura_mesh = meshes.add(Annulus::new(22.0, 26.0));
    let aura_material = materials.add(ColorMaterial::from_color(Color::srgba(
        0.91, 0.74, 0.32, 0.55,
    )));
    commands.insert_resource(LeaderAuraAssets {
        mesh: aura_mesh,
        material: aura_material,
    });

    commands.init_resource::<TileRenderCache>();
    commands.init_resource::<RenderVisualState>();
    commands.init_resource::<WorldRenderPools>();
    commands.init_resource::<CritterRenderPools>();

    commands.spawn((
        MainCamera,
        Camera2d,
        Msaa::Off,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: VIRTUAL_WIDTH,
                min_height: VIRTUAL_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_xyz(42.0 * TILE_PX, 22.5 * TILE_PX, 0.0),
    ));

    let mut backdrop = Sprite::from_image(backdrop_handle);
    backdrop.custom_size = Some(Vec2::new(1440.0, 810.0));
    commands.spawn((
        BackdropSprite,
        backdrop,
        Transform::from_xyz(42.0 * TILE_PX, 22.5 * TILE_PX, z_layer::BACKDROP),
    ));

    commands.spawn((
        RoomFlashOverlay,
        Sprite::from_color(
            Color::srgba(0.071, 0.063, 0.102, 0.0),
            Vec2::new(1920.0, 1080.0),
        ),
        Transform::from_xyz(42.0 * TILE_PX, 22.5 * TILE_PX, z_layer::ROOM_FLASH),
    ));
}

pub(crate) fn sync_events_and_camera(
    time: Res<Time>,
    sim: Res<SimResource>,
    events: Res<SimEventQueue>,
    atlas: Res<SpriteAtlas>,
    juice: Res<JuiceState>,
    mut visual: ResMut<RenderVisualState>,
    mut queries: CameraVisualQueries,
) {
    let dt = time.into_inner().delta_secs();
    let world = &sim.into_inner().state;
    let event_list = &events.into_inner().events;
    let atlas = atlas.into_inner();
    let juice = juice.into_inner();

    visual.room_flash_remaining = (visual.room_flash_remaining - dt).max(0.0);
    visual.cannon_recoil_secs = (visual.cannon_recoil_secs - dt).max(0.0);
    visual.rival_hit_flash_secs = (visual.rival_hit_flash_secs - dt).max(0.0);
    visual.hero_action_secs = (visual.hero_action_secs - dt).max(0.0);
    for fx in &mut visual.fx_list {
        fx.remaining_secs = (fx.remaining_secs - dt).max(0.0);
    }
    visual.fx_list.retain(|fx| fx.remaining_secs > 0.0);

    ingest_sim_events(event_list, &mut visual);

    let room_switched = visual.last_room != Some(world.active_room);
    if room_switched {
        visual.last_room = Some(world.active_room);
        visual.room_flash_remaining = ROOM_FLASH_DURATION;
    }

    let target = camera_target_for_world(world);
    if room_switched {
        visual.camera_pos = target;
    } else {
        let blend = 1.0 - (-10.0 * dt).exp();
        visual.camera_pos = visual.camera_pos.lerp(target, blend);
    }

    let shake = juice.shake.sample();
    let snapped = (visual.camera_pos + Vec2::new(shake.offset_x, shake.offset_y)).round();
    if let Ok(mut cam_tf) = queries.camera.single_mut() {
        cam_tf.translation.x = snapped.x;
        cam_tf.translation.y = snapped.y;
        cam_tf.rotation = Quat::from_rotation_z(shake.rotation_rad);
    }
    update_backdrop_and_flash(
        world,
        snapped,
        visual.room_flash_remaining,
        juice.flashes.screen_flash(),
        atlas,
        &mut queries,
    );
}

fn ingest_sim_events(events: &[SimEvent], visual: &mut RenderVisualState) {
    for &event in events {
        match event {
            SimEvent::RoomChanged { .. } => {
                visual.room_flash_remaining = ROOM_FLASH_DURATION;
            }
            SimEvent::ShellFired { .. } => {
                visual.cannon_recoil_secs = 0.14;
            }
            SimEvent::ShellClashed { x, y, .. } => {
                visual.push_fx(
                    RoomId::CavernWorld,
                    SpriteId::FxClash,
                    Vec2::new(sub_to_world(x.0), sub_to_world(y.0)),
                    Color::WHITE,
                    0.22,
                );
            }
            SimEvent::ShellDeflected { x, y, .. } => {
                visual.hero_action_secs = 0.18;
                visual.push_fx(
                    RoomId::CavernWorld,
                    SpriteId::FxClash,
                    Vec2::new(sub_to_world(x.0), sub_to_world(y.0)),
                    Color::srgb(0.49, 0.96, 0.86),
                    0.24,
                );
            }
            SimEvent::DreadnoughtDamaged { .. } => {
                visual.rival_hit_flash_secs = 0.16;
                visual.push_fx(
                    RoomId::CavernWorld,
                    SpriteId::FxExplosion,
                    RIVAL_CANNON_POS + Vec2::new(24.0, 8.0),
                    Color::WHITE,
                    0.28,
                );
            }
            SimEvent::RigDamaged { .. } => {
                visual.push_fx(
                    RoomId::CavernWorld,
                    SpriteId::FxExplosion,
                    PLAYER_CANNON_POS + Vec2::new(-16.0, 8.0),
                    Color::WHITE,
                    0.28,
                );
            }
            SimEvent::SiegeBeamInterrupted { .. } => {
                visual.rival_hit_flash_secs = 0.26;
                visual.push_fx(
                    RoomId::CavernWorld,
                    SpriteId::FxExplosion,
                    RIVAL_MUZZLE_POS,
                    Color::srgb(0.76, 0.94, 1.0),
                    0.36,
                );
            }
            SimEvent::RockShattered { room, x, y, .. } => {
                visual.hero_action_secs = 0.14;
                visual.push_fx(
                    room,
                    SpriteId::FxClash,
                    tile_center_world(x, y),
                    Color::srgb(0.95, 0.86, 0.72),
                    0.16,
                );
            }
            SimEvent::CronchPressed { room, x, y, .. } => {
                visual.push_fx(
                    room,
                    SpriteId::FxTelegraph,
                    Vec2::new(
                        (f32::from(x) + 1.0) * TILE_PX,
                        (f32::from(y) + 1.0) * TILE_PX,
                    ),
                    Color::srgb(1.0, 0.78, 0.38),
                    0.20,
                );
            }
            SimEvent::Overclocked { .. } | SimEvent::CritterStunned { .. } => {
                visual.hero_action_secs = 0.14;
            }
            SimEvent::RigHealed { .. }
            | SimEvent::DreadnoughtDefeated { .. }
            | SimEvent::DreadnoughtArrived { .. }
            | SimEvent::CreatureChatter { .. }
            | SimEvent::LeaderDisrupted { .. }
            | SimEvent::ItemScooped { .. }
            | SimEvent::MachinePlaced { .. }
            | SimEvent::MachineDemolished { .. }
            | SimEvent::DraftResolved { .. }
            | SimEvent::RunVictoryChoice { .. }
            | SimEvent::RunDefeat { .. } => {}
        }
    }
}

fn camera_target_for_world(world: &SimWorld) -> Vec2 {
    let room = world.active_room_state();
    let room_w = f32::from(room.grid.width()) * TILE_PX;
    let room_h = f32::from(room.grid.height()) * TILE_PX;
    if world.active_room != RoomId::CavernWorld {
        return Vec2::new(room_w * 0.5, room_h * 0.5);
    }

    let min_x = VIRTUAL_WIDTH * 0.5;
    let max_x = (room_w - VIRTUAL_WIDTH * 0.5).max(min_x);
    let min_y = VIRTUAL_HEIGHT * 0.5;
    let max_y = (room_h - VIRTUAL_HEIGHT * 0.5).max(min_y);

    let player_x = sub_to_world(world.player.pos.x.0);
    let player_y = sub_to_world(world.player.pos.y.0);
    let player_tile_y = world.player.pos.y.to_tile_floor();
    if player_tile_y >= 17 {
        Vec2::new(
            (42.0 * TILE_PX).clamp(min_x, max_x),
            (22.5 * TILE_PX).clamp(min_y, max_y),
        )
    } else {
        Vec2::new(player_x.clamp(min_x, max_x), player_y.clamp(min_y, max_y))
    }
}

fn update_backdrop_and_flash(
    world: &SimWorld,
    cam_pos: Vec2,
    flash_remaining: f32,
    screen_flash: Option<(FlashKind, f32)>,
    atlas: &SpriteAtlas,
    queries: &mut CameraVisualQueries,
) {
    let room = world.active_room_state();
    let center = Vec2::new(
        f32::from(room.grid.width()) * 0.5 * TILE_PX,
        f32::from(room.grid.height()) * 0.5 * TILE_PX,
    );
    if let Ok((mut sprite, mut tf)) = queries.backdrop.single_mut() {
        match world.active_room {
            RoomId::CavernWorld => {
                sprite.image = atlas.handle(SpriteId::BgCavernStrata);
                sprite.custom_size = Some(Vec2::new(1440.0, 810.0));
                sprite.color = Color::WHITE;
                let parallax = cam_pos - (cam_pos - center) * 0.25;
                tf.translation =
                    Vec3::new(parallax.x.round(), parallax.y.round(), z_layer::BACKDROP);
            }
            RoomId::RigInterior => {
                sprite.image = atlas.handle(SpriteId::BgRigInterior);
                sprite.custom_size = Some(Vec2::new(960.0, 600.0));
                sprite.color = Color::WHITE;
                tf.translation = Vec3::new(center.x.round(), center.y.round(), z_layer::BACKDROP);
            }
            RoomId::ColonyVault => {
                sprite.image = atlas.handle(SpriteId::BgCavernStrata);
                sprite.custom_size = Some(Vec2::new(1440.0, 810.0));
                sprite.color = Color::srgb(0.58, 0.62, 0.74);
                tf.translation = Vec3::new(center.x.round(), center.y.round(), z_layer::BACKDROP);
            }
        }
    }

    if let Ok((mut flash_sprite, mut flash_tf)) = queries.flash.single_mut() {
        let room_alpha = if flash_remaining <= 0.0 {
            0.0
        } else if flash_remaining > ROOM_FLASH_PEAK_REMAINING {
            let rise = (ROOM_FLASH_DURATION - flash_remaining)
                / (ROOM_FLASH_DURATION - ROOM_FLASH_PEAK_REMAINING);
            (rise.clamp(0.0, 1.0)) * ROOM_FLASH_MAX_ALPHA
        } else {
            (flash_remaining / ROOM_FLASH_PEAK_REMAINING).clamp(0.0, 1.0) * ROOM_FLASH_MAX_ALPHA
        };
        flash_sprite.color = if room_alpha > 0.01 {
            Color::srgba(0.071, 0.063, 0.102, room_alpha)
        } else if let Some((kind, intensity)) = screen_flash {
            let [r, g, b, a] = kind.rgba();
            Color::srgba(
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                (f32::from(a) / 255.0) * intensity * 0.28,
            )
        } else {
            Color::srgba(0.071, 0.063, 0.102, 0.0)
        };
        flash_tf.translation = Vec3::new(cam_pos.x, cam_pos.y, z_layer::ROOM_FLASH);
    }
}

pub(crate) fn sync_tile_grid(
    mut commands: Commands,
    sim: Res<SimResource>,
    atlas: Res<SpriteAtlas>,
    mut cache: ResMut<TileRenderCache>,
    mut tile_sprites: Query<&mut Sprite, With<TileSprite>>,
) {
    let world = &sim.into_inner().state;
    let atlas = atlas.into_inner();
    let room = world.active_room_state();
    let width = room.grid.width();
    let height = room.grid.height();
    let total = usize::from(width) * usize::from(height);

    let needs_rebuild =
        cache.room != Some(world.active_room) || cache.width != width || cache.height != height;
    if needs_rebuild {
        for entity in cache.entities.drain(..).flatten() {
            commands.entity(entity).despawn();
        }
        cache.room = Some(world.active_room);
        cache.width = width;
        cache.height = height;
        cache.tiles.clear();
        cache.tiles.resize(total, Tile::Empty);
        cache.entities.resize(total, None);
    }

    for ty in 0..height {
        for tx in 0..width {
            let idx = usize::from(ty) * usize::from(width) + usize::from(tx);
            let tile = room.grid.get_xy(tx, ty).unwrap_or(Tile::Empty);
            let prev = cache.tiles.get(idx).copied().unwrap_or(Tile::Empty);
            if !needs_rebuild && prev == tile {
                continue;
            }
            if let Some(slot) = cache.tiles.get_mut(idx) {
                *slot = tile;
            }
            let existing = cache.entities.get(idx).copied().flatten();
            let visual = tile_visual(tile);
            match (existing, visual) {
                (Some(entity), None) => {
                    commands.entity(entity).despawn();
                    if let Some(entry) = cache.entities.get_mut(idx) {
                        *entry = None;
                    }
                }
                (Some(entity), Some((sprite_id, color, size))) => {
                    if let Ok(mut sprite) = tile_sprites.get_mut(entity) {
                        sprite.image = atlas.handle(sprite_id);
                        sprite.color = color;
                        sprite.custom_size = size;
                    }
                }
                (None, Some((sprite_id, color, size))) => {
                    let mut sprite = Sprite::from_image(atlas.handle(sprite_id));
                    sprite.color = color;
                    sprite.custom_size = size;
                    let center = tile_center_world(tx, ty);
                    let entity = commands
                        .spawn((
                            TileSprite,
                            sprite,
                            Transform::from_xyz(center.x, center.y, z_layer::TERRAIN_TILES),
                        ))
                        .id();
                    if let Some(entry) = cache.entities.get_mut(idx) {
                        *entry = Some(entity);
                    }
                }
                (None, None) => {}
            }
        }
    }
}

fn tile_visual(tile: Tile) -> Option<(SpriteId, Color, Option<Vec2>)> {
    match tile {
        Tile::Empty => None,
        Tile::Bedrock => Some((
            SpriteId::TileBedrock,
            Color::WHITE,
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::Loam { hp } => {
            let tint = if hp <= 1 {
                Color::srgb(0.82, 0.76, 0.72)
            } else {
                Color::WHITE
            };
            Some((SpriteId::TileLoam, tint, Some(Vec2::splat(TILE_PX))))
        }
        Tile::Basalt { hp } => {
            let tint = if hp <= 2 {
                Color::srgb(0.78, 0.78, 0.84)
            } else {
                Color::WHITE
            };
            Some((SpriteId::TileBasalt, tint, Some(Vec2::splat(TILE_PX))))
        }
        Tile::OreSeam => Some((
            SpriteId::TileOreSeam,
            Color::WHITE,
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::FloraPatch => Some((
            SpriteId::TileGlowCap,
            Color::WHITE,
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::Scaffold => Some((
            SpriteId::TileScaffold,
            Color::WHITE,
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::RigHull => Some((
            SpriteId::TileRigWall,
            Color::WHITE,
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::IntakeHopper => Some((
            SpriteId::MachCannonBreech,
            Color::srgb(0.84, 0.94, 0.88),
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::FeedPipe => Some((
            SpriteId::MachLift,
            Color::srgb(0.75, 0.86, 0.96),
            Some(Vec2::splat(TILE_PX)),
        )),
        Tile::CannonBreech => Some((SpriteId::MachCannonBreech, Color::WHITE, None)),
    }
}

#[derive(SystemParam)]
pub(crate) struct RenderReadCtx<'w> {
    sim: Res<'w, SimResource>,
    atlas: Res<'w, SpriteAtlas>,
    juice: Res<'w, JuiceState>,
}

pub(crate) type WorldSpriteQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<WorldSprite>, Without<ParticlePoolSprite>),
>;

pub(crate) type ParticlePoolQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<ParticlePoolSprite>, Without<WorldSprite>),
>;

pub(crate) fn sync_world_entities(
    mut commands: Commands,
    ctx: RenderReadCtx,
    latch: Res<InputLatch>,
    visual: Res<RenderVisualState>,
    mut pools: ResMut<WorldRenderPools>,
    mut sprite_query: WorldSpriteQuery,
    mut particle_query: ParticlePoolQuery,
) {
    let world = &ctx.sim.into_inner().state;
    let latch = latch.into_inner();
    let atlas = ctx.atlas.into_inner();
    let visual = visual.into_inner();
    let juice = ctx.juice.into_inner();
    let room = world.active_room_state();
    let tick_phase = f32::from(u16::try_from(world.tick % 1024).unwrap_or(0));

    let mut desired = Vec::with_capacity(96);
    collect_room_props(room, &mut desired);
    if world.active_room == RoomId::CavernWorld {
        collect_battle_rigs(world, visual, tick_phase, &mut desired);
    }
    collect_machines(room, juice, tick_phase, &mut desired);
    collect_loose_items(room, &mut desired);
    collect_hero_and_stack(world, visual, &mut desired);
    if world.active_room == RoomId::CavernWorld {
        collect_projectiles(world, &mut desired);
    }
    collect_build_ghost(world, room, latch, &mut desired);
    collect_transient_fx(world.active_room, visual, &mut desired);

    sync_sprite_pool::<WorldSprite, _>(
        &mut commands,
        atlas,
        &mut pools.sprites,
        &desired,
        &mut sprite_query,
    );
    sync_particle_pool(
        &mut commands,
        juice,
        &mut pools.particles,
        &mut particle_query,
    );
}

fn collect_room_props(room: &RoomState, out: &mut Vec<SpriteSlot>) {
    for door in &room.doorways {
        let cx = (f32::from(door.x) + 0.5) * TILE_PX;
        let cy = f32::from(door.y) * TILE_PX + 24.0;
        out.push(SpriteSlot::simple(
            SpriteId::TileDoorHatch,
            Vec3::new(cx, cy, z_layer::ROOM_PROPS_NESTS),
        ));
    }
    for burrow in &room.burrows {
        let sprite = match burrow.spawn_caste.species() {
            Species::GlowSlime => SpriteId::TileSlimeNest,
            Species::ArmoredBeetle => SpriteId::TileBeetleBurrow,
            Species::RivalGoblin => SpriteId::TileGoblinCauldron,
            Species::CaveGrub => SpriteId::TileGrubHoard,
        };
        let cx = (f32::from(burrow.x) + 0.5) * TILE_PX;
        let cy = f32::from(burrow.y) * TILE_PX + 24.0;
        out.push(SpriteSlot::simple(
            sprite,
            Vec3::new(cx, cy, z_layer::ROOM_PROPS_NESTS),
        ));
    }
    if let Some(hoard_pos) = room.goblin_hoard_pos {
        out.push(SpriteSlot::simple(
            SpriteId::TileGoblinCauldron,
            Vec3::new(
                sub_to_world(hoard_pos.x.0).round(),
                (sub_to_world(hoard_pos.y.0) + 24.0).round(),
                z_layer::ROOM_PROPS_NESTS,
            ),
        ));
    }
}

fn collect_battle_rigs(
    world: &SimWorld,
    visual: &RenderVisualState,
    tick_phase: f32,
    out: &mut Vec<SpriteSlot>,
) {
    let mut player_chassis = SpriteSlot::simple(
        SpriteId::RigPlayerChassis,
        PLAYER_RIG_CENTER.extend(z_layer::RIG_CHASSIS),
    );
    player_chassis.custom_size = Some(Vec2::new(256.0, 192.0));
    out.push(player_chassis);

    let recoil_px = (visual.cannon_recoil_secs / 0.14).clamp(0.0, 1.0) * 6.0;
    let mut player_cannon = SpriteSlot::simple(
        SpriteId::RigPlayerCannon,
        Vec3::new(
            (PLAYER_CANNON_POS.x - recoil_px).round(),
            PLAYER_CANNON_POS.y,
            z_layer::RIG_CANNONS,
        ),
    );
    player_cannon.custom_size = Some(Vec2::new(128.0, 80.0));
    out.push(player_cannon);

    let rival_sprite = match world.dreadnought.kind {
        DreadnoughtKind::IronGullet => SpriteId::RigRivalChassis,
        DreadnoughtKind::BastionKiln => SpriteId::RigRivalKiln,
        DreadnoughtKind::LichBaronCitadel => SpriteId::RigRivalCitadel,
    };
    let rival_color = if visual.rival_hit_flash_secs > 0.0 {
        Color::srgb(1.0, 0.72, 0.68)
    } else if world.dreadnought.stun_ticks > 0 {
        Color::srgb(0.74, 0.86, 1.0)
    } else {
        Color::WHITE
    };
    let hover = if matches!(world.dreadnought.kind, DreadnoughtKind::LichBaronCitadel) {
        (tick_phase * 0.08).sin() * 2.0
    } else {
        0.0
    };

    let mut rival_chassis = SpriteSlot::simple(
        rival_sprite,
        Vec3::new(
            RIVAL_RIG_CENTER.x,
            (RIVAL_RIG_CENTER.y + hover).round(),
            z_layer::RIG_CHASSIS,
        ),
    );
    rival_chassis.custom_size = Some(Vec2::new(256.0, 192.0));
    rival_chassis.color = rival_color;
    out.push(rival_chassis);

    let mut rival_cannon = SpriteSlot::simple(
        SpriteId::RigRivalCannon,
        Vec3::new(
            RIVAL_CANNON_POS.x,
            (RIVAL_CANNON_POS.y + hover).round(),
            z_layer::RIG_CANNONS,
        ),
    );
    rival_cannon.custom_size = Some(Vec2::new(128.0, 80.0));
    rival_cannon.color = rival_color;
    out.push(rival_cannon);

    if let SiegeBeamState::Charging {
        ticks_remaining, ..
    } = world.dreadnought.siege_beam
    {
        let pulse = 1.0 + 0.25 * (tick_phase * 0.32).sin();
        let charge_ratio = (1.0 - f32::from(ticks_remaining) / 240.0).clamp(0.0, 1.0);
        let mut telegraph = SpriteSlot::simple(
            SpriteId::FxTelegraph,
            RIVAL_MUZZLE_POS.extend(z_layer::TELEGRAPHS_GHOST),
        );
        telegraph.color = Color::srgba(1.0, 0.52 - 0.22 * charge_ratio, 0.28, 0.85);
        telegraph.scale = Vec3::splat((1.0 + 0.6 * charge_ratio) * pulse);
        out.push(telegraph);
    }
}

fn collect_machines(
    room: &RoomState,
    juice: &JuiceState,
    tick_phase: f32,
    out: &mut Vec<SpriteSlot>,
) {
    for machine in &room.machines {
        let (w, h) = machine.kind.footprint();
        let cx = (f32::from(machine.x) + f32::from(w) * 0.5) * TILE_PX;
        let cy = (f32::from(machine.y) + f32::from(h) * 0.5) * TILE_PX;
        let sprite = machine_sprite_id(machine.kind);
        let color = if let Some((kind, _)) = juice.flashes.entity_flash(machine.id) {
            flash_tint(kind)
        } else if machine.stall_ticks > 0 {
            Color::srgb(0.62, 0.58, 0.74)
        } else if machine.overclock_ticks > 0 {
            let glow = 0.08 * (tick_phase * 0.25).sin();
            Color::srgb(1.0, 0.86 + glow, 0.54 + glow)
        } else {
            Color::WHITE
        };
        let mut slot = SpriteSlot::simple(sprite, Vec3::new(cx, cy, z_layer::MACHINES));
        slot.flip_x = machine.dir == Dir::Left;
        slot.color = color;
        out.push(slot);
    }
}

fn collect_loose_items(room: &RoomState, out: &mut Vec<SpriteSlot>) {
    for item in &room.loose_items {
        let (sprite, color) = item_sprite_and_tint(item.kind);
        let mut slot = SpriteSlot::simple(
            sprite,
            Vec3::new(
                sub_to_world(item.pos.x.0).round(),
                (sub_to_world(item.pos.y.0) + 12.0).round(),
                z_layer::LOOSE_ITEMS,
            ),
        );
        slot.color = color;
        out.push(slot);
    }
}

fn collect_hero_and_stack(world: &SimWorld, visual: &RenderVisualState, out: &mut Vec<SpriteSlot>) {
    let player = &world.player;
    let hero_sprite = if player.launch_dash_ticks > 0
        || player.launch_charge_ticks > 0
        || visual.hero_action_secs > 0.0
    {
        SpriteId::HeroAction
    } else if player.head_stack.is_empty() {
        SpriteId::HeroIdle
    } else {
        SpriteId::HeroCarry
    };
    let feet_x = sub_to_world(player.pos.x.0);
    let feet_y = sub_to_world(player.pos.y.0);
    let charge_squash = if player.launch_charge_ticks > 0 {
        0.92
    } else {
        1.0
    };
    let mut hero = SpriteSlot::simple(
        hero_sprite,
        Vec3::new(
            feet_x.round(),
            (feet_y + 24.0 * charge_squash).round(),
            z_layer::PLAYER,
        ),
    );
    hero.flip_x = player.facing == Dir::Left;
    hero.scale = Vec3::new(1.0 / charge_squash, charge_squash, 1.0);
    hero.color = if player.daze_ticks > 0 {
        Color::srgb(1.0, 0.68, 0.56)
    } else if player.launch_sweet_spot {
        Color::srgb(1.0, 0.90, 0.55)
    } else {
        Color::WHITE
    };
    out.push(hero);

    for (idx, item_kind) in player.head_stack.iter().enumerate() {
        let (sprite, color) = item_sprite_and_tint(item_kind);
        let idx_f = f32::from(u8::try_from(idx).unwrap_or(u8::MAX));
        let mut stack_slot = SpriteSlot::simple(
            sprite,
            Vec3::new(
                feet_x.round(),
                (feet_y + 46.0 + idx_f * 20.0).round(),
                z_layer::HEAD_STACK + idx_f * 0.05,
            ),
        );
        stack_slot.color = color;
        stack_slot.custom_size = Some(Vec2::splat(24.0));
        out.push(stack_slot);
    }
}

fn collect_projectiles(world: &SimWorld, out: &mut Vec<SpriteSlot>) {
    for proj in &world.projectiles {
        let (sprite, mut color) = match (proj.owner, proj.shell) {
            (ProjectileOwner::Player, Some(shell)) => item_sprite_and_tint(ItemKind::Shell(shell)),
            (ProjectileOwner::Player, None) => (SpriteId::ShellSlug, Color::WHITE),
            (ProjectileOwner::Rival, _) => {
                let id = if proj.clash_power >= 3 {
                    SpriteId::ShellSlag
                } else {
                    SpriteId::ShellSlug
                };
                (id, Color::srgb(0.95, 0.36, 0.42))
            }
        };
        if proj.deflected {
            color = Color::srgb(0.58, 0.96, 1.0);
        }
        let mut slot = SpriteSlot::simple(
            sprite,
            Vec3::new(
                sub_to_world(proj.pos.x.0).round(),
                sub_to_world(proj.pos.y.0).round(),
                z_layer::PROJECTILES,
            ),
        );
        slot.color = color;
        slot.flip_x = proj.vel.vx < 0;
        out.push(slot);
    }
}

fn collect_build_ghost(
    world: &SimWorld,
    room: &RoomState,
    latch: &InputLatch,
    out: &mut Vec<SpriteSlot>,
) {
    let Some(tool) = latch.selected_tool else {
        return;
    };
    let Some(coord) = cursor_tile_for_grid(latch.cursor_world, &room.grid) else {
        return;
    };
    let ghost = if let Some(kind) = tool.machine_kind() {
        let (w, h) = kind.footprint();
        let valid = validate_placement(
            world.active_room,
            &room.grid,
            &room.machines,
            kind,
            coord,
            world.bolts,
        )
        .is_ok();
        let cx = (f32::from(coord.x()) + f32::from(w) * 0.5) * TILE_PX;
        let cy = (f32::from(coord.y()) + f32::from(h) * 0.5) * TILE_PX;
        let mut slot = SpriteSlot::simple(
            machine_sprite_id(kind),
            Vec3::new(cx, cy, z_layer::TELEGRAPHS_GHOST),
        );
        slot.color = if valid {
            Color::srgba(0.49, 0.96, 0.86, 0.55)
        } else {
            Color::srgba(0.95, 0.36, 0.42, 0.55)
        };
        slot
    } else {
        let has_target = room
            .machines
            .iter()
            .any(|m| m.occupies(coord.x(), coord.y()));
        let center = tile_center_world(coord.x(), coord.y());
        let mut slot = SpriteSlot::simple(
            SpriteId::FxTelegraph,
            center.extend(z_layer::TELEGRAPHS_GHOST),
        );
        slot.custom_size = Some(Vec2::splat(TILE_PX));
        slot.color = if has_target {
            Color::srgba(0.95, 0.36, 0.42, 0.72)
        } else {
            Color::srgba(0.55, 0.56, 0.64, 0.35)
        };
        slot
    };
    out.push(ghost);
}

fn collect_transient_fx(
    active_room: RoomId,
    visual: &RenderVisualState,
    out: &mut Vec<SpriteSlot>,
) {
    for fx in &visual.fx_list {
        if fx.room != active_room {
            continue;
        }
        let ratio = (fx.remaining_secs / fx.total_secs.max(0.01)).clamp(0.0, 1.0);
        let srgba = fx.color.to_srgba();
        let mut slot = SpriteSlot::simple(
            fx.sprite,
            Vec3::new(fx.pos.x.round(), fx.pos.y.round(), z_layer::COMBAT_FX),
        );
        slot.color = Color::srgba(srgba.red, srgba.green, srgba.blue, srgba.alpha * ratio);
        slot.scale = Vec3::splat(0.85 + 0.45 * (1.0 - ratio));
        out.push(slot);
    }
}

pub(crate) fn sync_critters_and_talk(
    mut commands: Commands,
    fixed_time: Res<Time<Fixed>>,
    ctx: RenderReadCtx,
    aura_assets: Res<LeaderAuraAssets>,
    mut pools: ResMut<CritterRenderPools>,
    mut queries: CritterQueries,
) {
    let interp_alpha = fixed_time.into_inner().overstep_fraction();
    let world = &ctx.sim.into_inner().state;
    let atlas = ctx.atlas.into_inner();
    let aura_assets = aura_assets.into_inner();
    let juice = ctx.juice.into_inner();
    let room = world.active_room_state();
    let tick_phase = f32::from(u16::try_from(world.tick % 1024).unwrap_or(0));

    let mut desired_sprites = Vec::with_capacity(room.critters.len() * 3);
    let mut desired_auras = Vec::new();
    let mut desired_glyphs = Vec::new();

    for critter in &room.critters {
        push_critter_visuals(
            critter,
            juice.flashes.entity_flash(critter.id),
            interp_alpha,
            tick_phase,
            &mut desired_sprites,
            &mut desired_auras,
            &mut desired_glyphs,
        );
    }

    sync_sprite_pool::<CritterPoolSprite, _>(
        &mut commands,
        atlas,
        &mut pools.sprites,
        &desired_sprites,
        &mut queries.sprites,
    );
    sync_aura_pool(
        &mut commands,
        aura_assets,
        &mut pools.auras,
        &desired_auras,
        &mut queries.auras,
    );
    sync_glyph_pool(
        &mut commands,
        &mut pools.glyphs,
        &desired_glyphs,
        &mut queries.glyphs,
    );
}

struct AuraSlot {
    pos: Vec3,
    scale: f32,
}

struct GlyphSlot {
    text: &'static str,
    color: Color,
    pos: Vec3,
}

fn push_critter_visuals(
    critter: &Critter,
    flash: Option<(FlashKind, f32)>,
    interp_alpha: f32,
    tick_phase: f32,
    sprites: &mut Vec<SpriteSlot>,
    auras: &mut Vec<AuraSlot>,
    glyphs: &mut Vec<GlyphSlot>,
) {
    let (body_sprite, sprite_h) = critter_sprite_and_height(critter.caste);
    let feet_x = sub_to_world(critter.pos.x.0);
    let feet_y = sub_to_world(critter.pos.y.0);
    let talk = eval_talk_pose(critter, interp_alpha);
    let is_stunned = matches!(critter.behavior, CritterBehavior::StunnedRagdoll { .. });

    let body_z = if critter.caste.is_leader() {
        z_layer::LEADERS
    } else {
        z_layer::CRITTERS
    };
    let mut body = SpriteSlot::simple(
        body_sprite,
        Vec3::new(
            feet_x.round(),
            (feet_y + sprite_h * 0.5 * talk.scale_y + talk.bob_y_px).round(),
            body_z,
        ),
    );
    body.flip_x = critter.facing == Dir::Left;
    body.scale = Vec3::new(talk.scale_x, talk.scale_y, 1.0);
    if is_stunned {
        body.rotation = Quat::from_rotation_z(0.26 * (tick_phase * 0.35).sin());
        body.color = Color::srgb(0.84, 0.92, 1.0);
    }
    if let Some((kind, _)) = flash {
        body.color = flash_tint(kind);
    }
    sprites.push(body);

    if let Some(mouth) = talk.mouth {
        let mx = (feet_x + f32::from(talk.anchor_px.0) * talk.scale_x).round();
        let my = (feet_y + talk.bob_y_px + f32::from(talk.anchor_px.1) * talk.scale_y).round();
        let mut mouth_slot = SpriteSlot::simple(
            mouth.sprite_id(),
            Vec3::new(mx, my, z_layer::CRITTER_MOUTHS),
        );
        mouth_slot.flip_x = critter.facing == Dir::Left;
        sprites.push(mouth_slot);
    }

    if critter.caste.is_leader() && !is_stunned {
        auras.push(AuraSlot {
            pos: Vec3::new(
                feet_x.round(),
                (feet_y + sprite_h * 0.5).round(),
                z_layer::LEADER_AURA,
            ),
            scale: 1.0 + 0.08 * (tick_phase * 0.12).sin(),
        });
    }

    let show_emote =
        !matches!(critter.behavior, CritterBehavior::Roam { .. }) || critter.speech_ticks_left > 0;
    if show_emote {
        let emote = critter.emote();
        let phase_offset = f32::from(u8::try_from(critter.id.0 % 64).unwrap_or(0));
        let bob = (tick_phase * 0.14 + phase_offset).sin() * 2.0;
        let pop = if critter.speech_ticks_left > 0 {
            1.0 + 0.12 * talk.env
        } else {
            1.0
        };
        let mut emote_slot = SpriteSlot::simple(
            emote_sprite_id(emote),
            Vec3::new(
                feet_x.round(),
                (feet_y + sprite_h + 10.0 + bob).round(),
                z_layer::INTENT_EMOTES,
            ),
        );
        emote_slot.scale = Vec3::splat(pop);
        sprites.push(emote_slot);
    }

    if let Some((text, color)) = disruption_glyph_for(critter) {
        let bob = (tick_phase * 0.22).sin() * 1.5;
        glyphs.push(GlyphSlot {
            text,
            color,
            pos: Vec3::new(
                (feet_x + 16.0).round(),
                (feet_y + sprite_h + 14.0 + bob).round(),
                z_layer::DISRUPTION_GLYPHS,
            ),
        });
    }
}

const fn disruption_glyph_for(critter: &Critter) -> Option<(&'static str, Color)> {
    if critter.morale_shatter_ticks > 0 {
        return Some(("!", Color::srgb(0.95, 0.36, 0.42)));
    }
    match critter.behavior {
        CritterBehavior::TelegraphCharge { .. } | CritterBehavior::FlankAmbush { .. } => {
            Some(("!", Color::srgb(1.0, 0.68, 0.26)))
        }
        CritterBehavior::StunnedRagdoll { .. } => Some(("*", Color::srgb(0.49, 0.96, 0.86))),
        CritterBehavior::Roam { .. }
        | CritterBehavior::Flee { .. }
        | CritterBehavior::SeekBait { .. }
        | CritterBehavior::Pacified { .. }
        | CritterBehavior::Graze { .. }
        | CritterBehavior::MineSeam { .. }
        | CritterBehavior::Charge { .. }
        | CritterBehavior::Scavenge { .. }
        | CritterBehavior::HaulToNest { .. }
        | CritterBehavior::JumpOver { .. }
        | CritterBehavior::BrewBroth { .. }
        | CritterBehavior::TamperMachine { .. } => None,
    }
}

fn sync_sprite_pool<M: Component + Default, F: QueryFilter>(
    commands: &mut Commands,
    atlas: &SpriteAtlas,
    pool: &mut Vec<Entity>,
    desired: &[SpriteSlot],
    query: &mut Query<(&mut Sprite, &mut Transform, &mut Visibility), F>,
) {
    for (idx, slot) in desired.iter().enumerate() {
        if let Some(&entity) = pool.get(idx) {
            if let Ok((mut sprite, mut tf, mut vis)) = query.get_mut(entity) {
                sprite.image = atlas.handle(slot.sprite);
                sprite.color = slot.color;
                sprite.flip_x = slot.flip_x;
                sprite.custom_size = slot.custom_size;
                tf.translation = slot.pos;
                tf.scale = slot.scale;
                tf.rotation = slot.rotation;
                *vis = Visibility::Inherited;
            }
        } else {
            let mut sprite = Sprite::from_image(atlas.handle(slot.sprite));
            sprite.color = slot.color;
            sprite.flip_x = slot.flip_x;
            sprite.custom_size = slot.custom_size;
            let tf = Transform {
                translation: slot.pos,
                rotation: slot.rotation,
                scale: slot.scale,
            };
            let entity = commands
                .spawn((M::default(), sprite, tf, Visibility::Inherited))
                .id();
            pool.push(entity);
        }
    }
    for &entity in pool.iter().skip(desired.len()) {
        if let Ok((_, _, mut vis)) = query.get_mut(entity) {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_aura_pool(
    commands: &mut Commands,
    assets: &LeaderAuraAssets,
    pool: &mut Vec<Entity>,
    desired: &[AuraSlot],
    query: &mut LeaderAuraQuery,
) {
    for (idx, slot) in desired.iter().enumerate() {
        if let Some(&entity) = pool.get(idx) {
            if let Ok((mut tf, mut vis)) = query.get_mut(entity) {
                tf.translation = slot.pos;
                tf.scale = Vec3::splat(slot.scale);
                *vis = Visibility::Inherited;
            }
        } else {
            let entity = commands
                .spawn((
                    LeaderAuraMesh,
                    Mesh2d(assets.mesh.clone()),
                    MeshMaterial2d(assets.material.clone()),
                    Transform::from_translation(slot.pos).with_scale(Vec3::splat(slot.scale)),
                    Visibility::Inherited,
                ))
                .id();
            pool.push(entity);
        }
    }
    for &entity in pool.iter().skip(desired.len()) {
        if let Ok((_, mut vis)) = query.get_mut(entity) {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_glyph_pool(
    commands: &mut Commands,
    pool: &mut Vec<Entity>,
    desired: &[GlyphSlot],
    query: &mut DisruptionGlyphQuery,
) {
    for (idx, slot) in desired.iter().enumerate() {
        if let Some(&entity) = pool.get(idx) {
            if let Ok((mut text, mut color, mut tf, mut vis)) = query.get_mut(entity) {
                if text.0 != slot.text {
                    text.0 = slot.text.to_string();
                }
                color.0 = slot.color;
                tf.translation = slot.pos;
                *vis = Visibility::Inherited;
            }
        } else {
            let entity = commands
                .spawn((
                    DisruptionGlyph,
                    Text2d::new(slot.text),
                    TextFont::from_font_size(18.0),
                    TextColor(slot.color),
                    Transform::from_translation(slot.pos),
                    Visibility::Inherited,
                ))
                .id();
            pool.push(entity);
        }
    }
    for &entity in pool.iter().skip(desired.len()) {
        if let Ok((_, _, _, mut vis)) = query.get_mut(entity) {
            *vis = Visibility::Hidden;
        }
    }
}

fn flash_tint(kind: FlashKind) -> Color {
    let [r, g, b, _] = kind.rgba();
    Color::srgb(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    )
}

fn sync_particle_pool(
    commands: &mut Commands,
    juice: &JuiceState,
    pool: &mut Vec<Entity>,
    query: &mut ParticlePoolQuery,
) {
    let mut used = 0usize;
    for particle in juice.particles.active_particles() {
        let [r, g, b, a] = particle.color_rgba;
        let alpha = (f32::from(a) / 255.0) * particle.life_ratio();
        let color = Color::srgba(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            alpha,
        );
        let (px, py) = particle.pixel_pos();
        let size = Vec2::splat((particle.size_px * 2.0).max(2.0));
        let pos = Vec3::new(px, py, z_layer::COMBAT_FX + 0.5);

        if let Some(&entity) = pool.get(used) {
            if let Ok((mut sprite, mut tf, mut vis)) = query.get_mut(entity) {
                sprite.color = color;
                sprite.custom_size = Some(size);
                tf.translation = pos;
                *vis = Visibility::Inherited;
            }
        } else {
            let entity = commands
                .spawn((
                    ParticlePoolSprite,
                    Sprite::from_color(color, size),
                    Transform::from_translation(pos),
                    Visibility::Inherited,
                ))
                .id();
            pool.push(entity);
        }
        used += 1;
    }
    for &entity in pool.iter().skip(used) {
        if let Ok((_, _, mut vis)) = query.get_mut(entity) {
            *vis = Visibility::Hidden;
        }
    }
}

fn tile_center_world(tx: u16, ty: u16) -> Vec2 {
    Vec2::new(
        (f32::from(tx) + 0.5) * TILE_PX,
        (f32::from(ty) + 0.5) * TILE_PX,
    )
}

const fn machine_sprite_id(kind: MachineKind) -> SpriteId {
    match kind {
        MachineKind::Conveyor => SpriteId::MachConveyor,
        MachineKind::PneumaticLift => SpriteId::MachLift,
        MachineKind::AutoDrill => SpriteId::MachDrill,
        MachineKind::CronchPress => SpriteId::MachPress,
    }
}

const fn critter_sprite_and_height(caste: Caste) -> (SpriteId, f32) {
    match caste {
        Caste::SlimeGrazer => (SpriteId::EnemySlime, 48.0),
        Caste::SlimeCrown => (SpriteId::EnemySlimeCrown, 56.0),
        Caste::BeetleMiner => (SpriteId::EnemyBeetle, 48.0),
        Caste::BeetleGuard => (SpriteId::EnemyBeetleGuard, 48.0),
        Caste::BeetleMatriarch => (SpriteId::EnemyBeetleMatriarch, 56.0),
        Caste::GoblinScavenger => (SpriteId::EnemyGoblinScavenger, 48.0),
        Caste::GoblinChef => (SpriteId::EnemyGoblinChef, 48.0),
        Caste::GoblinTinker => (SpriteId::EnemyGoblinTinker, 48.0),
        Caste::GoblinWarchief => (SpriteId::EnemyGoblinWarchief, 56.0),
        Caste::CaveGrub => (SpriteId::EnemyGrub, 40.0),
    }
}

const fn item_sprite_and_tint(kind: ItemKind) -> (SpriteId, Color) {
    match kind {
        ItemKind::Raw(RawKind::Ore) => (SpriteId::IngOre, Color::WHITE),
        ItemKind::Raw(RawKind::Flora) => (SpriteId::IngFlora, Color::WHITE),
        ItemKind::Raw(RawKind::Critter) => (SpriteId::IngCritter, Color::WHITE),
        ItemKind::Shell(ShellKind::CragSlug) => (SpriteId::ShellSlug, Color::WHITE),
        ItemKind::Shell(ShellKind::FlakHopper) => (SpriteId::ShellFlak, Color::WHITE),
        ItemKind::Shell(ShellKind::SlagLance) => (SpriteId::ShellSlag, Color::WHITE),
        ItemKind::Shell(ShellKind::OverchargeCore) => (SpriteId::ShellOvercharge, Color::WHITE),
        ItemKind::Shell(ShellKind::MendSlurry) => (SpriteId::ShellMend, Color::WHITE),
        ItemKind::Shell(ShellKind::SporeSiphon) => (SpriteId::ShellSiphon, Color::WHITE),
        ItemKind::Shell(ShellKind::JunkClod) => (SpriteId::IngOre, Color::srgb(0.68, 0.64, 0.60)),
        ItemKind::GoblinBroth => (SpriteId::ShellMend, Color::srgb(0.49, 0.96, 0.86)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_to_world_is_exact_power_of_two_scale() {
        assert!((sub_to_world(0) - 0.0).abs() < f32::EPSILON);
        assert!((sub_to_world(TILE_SUB) - TILE_PX).abs() < f32::EPSILON);
        assert!((sub_to_world(TILE_SUB / 2) - 16.0).abs() < f32::EPSILON);
        assert!((sub_to_world(-TILE_SUB / 2) + 16.0).abs() < f32::EPSILON);
        assert!((sub_to_world(64 * TILE_SUB) - 2048.0).abs() < f32::EPSILON);
    }

    #[test]
    fn face_anchor_mirrors_horizontally_by_facing_direction() {
        for caste in [
            Caste::SlimeGrazer,
            Caste::SlimeCrown,
            Caste::BeetleMiner,
            Caste::BeetleGuard,
            Caste::BeetleMatriarch,
            Caste::GoblinScavenger,
            Caste::GoblinChef,
            Caste::GoblinTinker,
            Caste::GoblinWarchief,
            Caste::CaveGrub,
        ] {
            let (rx, ry) = face_anchor_px(caste, Dir::Right);
            let (lx, ly) = face_anchor_px(caste, Dir::Left);
            assert_eq!(rx, -lx);
            assert_eq!(ry, ly);
            assert!(ry > 0);
        }
    }

    #[test]
    fn z_layers_are_strictly_increasing_and_distinct() {
        let ordered = [
            z_layer::BACKDROP,
            z_layer::ROOM_PROPS_NESTS,
            z_layer::TERRAIN_TILES,
            z_layer::RIG_CHASSIS,
            z_layer::RIG_CANNONS,
            z_layer::MACHINES,
            z_layer::LEADER_AURA,
            z_layer::LOOSE_ITEMS,
            z_layer::CRITTERS,
            z_layer::LEADERS,
            z_layer::CRITTER_MOUTHS,
            z_layer::PLAYER,
            z_layer::HEAD_STACK,
            z_layer::PROJECTILES,
            z_layer::TELEGRAPHS_GHOST,
            z_layer::INTENT_EMOTES,
            z_layer::DISRUPTION_GLYPHS,
            z_layer::COMBAT_FX,
            z_layer::ROOM_FLASH,
        ];
        for pair in ordered.windows(2) {
            assert!(
                pair[0] < pair[1],
                "z layer {} must be < {}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn all_seven_emotes_map_to_distinct_emote_sprites_and_talk_pose_cycles() {
        use cronch_core::{EntityId, SubPos};

        let emotes = [
            CreatureEmote::Heart,
            CreatureEmote::Rage,
            CreatureEmote::Alert,
            CreatureEmote::Forage,
            CreatureEmote::Cook,
            CreatureEmote::Panic,
            CreatureEmote::Stun,
        ];
        for (i, &a) in emotes.iter().enumerate() {
            assert!(syllable_period_ticks(Caste::GoblinScavenger, a) > 0.0);
            for &b in emotes.iter().skip(i + 1) {
                assert_ne!(emote_sprite_id(a), emote_sprite_id(b));
            }
        }
        assert_eq!(
            pick_mouth_overlay(CreatureEmote::Heart, Caste::SlimeGrazer, 0.10, 0),
            None
        );
        assert_eq!(
            pick_mouth_overlay(CreatureEmote::Heart, Caste::SlimeGrazer, 0.50, 0),
            Some(MouthOverlay::MouthGrin)
        );
        assert_eq!(
            pick_mouth_overlay(CreatureEmote::Rage, Caste::GoblinWarchief, 0.60, 0),
            Some(MouthOverlay::MouthAh)
        );
        assert_eq!(
            pick_mouth_overlay(CreatureEmote::Alert, Caste::GoblinTinker, 0.35, 0),
            Some(MouthOverlay::MouthO)
        );

        let mut critter = Critter::new(
            EntityId(1),
            Caste::GoblinChef,
            SubPos::tile_floor_origin(10, 5),
            SubPos::tile_floor_origin(10, 5),
        );
        assert_eq!(eval_talk_pose(&critter, 0.5), TalkPose::REST);

        critter.behavior = CritterBehavior::BrewBroth { progress: 40 };
        let mut saw_open_mouth = false;
        for ticks_left in 1..=24u8 {
            critter.speech_ticks_left = ticks_left;
            let pose = eval_talk_pose(&critter, 0.25);
            assert!((pose.scale_x * pose.scale_y - 1.0).abs() < 0.02);
            assert!(pose.bob_y_px >= 0.0);
            if pose.mouth.is_some() {
                saw_open_mouth = true;
            }
        }
        assert!(saw_open_mouth);
    }
}
