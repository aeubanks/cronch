use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType, TextureError};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum SpriteId {
    HeroIdle = 0,
    HeroAction = 1,
    HeroCarry = 2,
    RigPlayerChassis = 3,
    RigPlayerCannon = 4,
    RigRivalChassis = 5,
    RigRivalKiln = 6,
    RigRivalCitadel = 7,
    RigRivalCannon = 8,
    EnemySlime = 9,
    EnemySlimeCrown = 10,
    EnemyBeetle = 11,
    EnemyBeetleGuard = 12,
    EnemyBeetleMatriarch = 13,
    EnemyGrub = 14,
    EnemyGoblinScavenger = 15,
    EnemyGoblinChef = 16,
    EnemyGoblinTinker = 17,
    EnemyGoblinWarchief = 18,
    MachConveyor = 19,
    MachLift = 20,
    MachDrill = 21,
    MachPress = 22,
    MachCannonBreech = 23,
    TileDoorHatch = 24,
    TileGoblinCauldron = 25,
    TileLoam = 26,
    TileBasalt = 27,
    TileBedrock = 28,
    TileOreSeam = 29,
    TileGlowCap = 30,
    TileScaffold = 31,
    TileRigWall = 32,
    TileSlimeNest = 33,
    TileBeetleBurrow = 34,
    TileGrubHoard = 35,
    IngOre = 36,
    IngFlora = 37,
    IngCritter = 38,
    ShellSlug = 39,
    ShellFlak = 40,
    ShellSlag = 41,
    ShellOvercharge = 42,
    ShellMend = 43,
    ShellSiphon = 44,
    FxExplosion = 45,
    FxClash = 46,
    FxTelegraph = 47,
    RelicTwinStamp = 48,
    RelicTurboBelts = 49,
    RelicRicochetBunt = 50,
    RelicVampiricPress = 51,
    RelicChainOverclock = 52,
    RelicFourStack = 53,
    RelicClusterFlak = 54,
    RelicFrackingDrills = 55,
    RelicArmorMelt = 56,
    RelicCrackedMagma = 57,
    RelicCrackedHairtrigger = 58,
    RelicCrackedGlasscannon = 59,
    UiSlot = 60,
    UiHeart = 61,
    UiBolt = 62,
    UiCronchCrest = 63,
    UiPeriscopeBadge = 64,
    BgCavernStrata = 65,
    BgRigInterior = 66,
    EmoteHeart = 67,
    EmoteRage = 68,
    EmoteAlert = 69,
    EmoteForage = 70,
    EmoteCook = 71,
    EmotePanic = 72,
    EmoteStun = 73,
    MouthO = 74,
    MouthAh = 75,
    MouthGrin = 76,
}

impl SpriteId {
    pub(crate) const COUNT: usize = 77;

    pub(crate) const ALL: [Self; Self::COUNT] = [
        Self::HeroIdle,
        Self::HeroAction,
        Self::HeroCarry,
        Self::RigPlayerChassis,
        Self::RigPlayerCannon,
        Self::RigRivalChassis,
        Self::RigRivalKiln,
        Self::RigRivalCitadel,
        Self::RigRivalCannon,
        Self::EnemySlime,
        Self::EnemySlimeCrown,
        Self::EnemyBeetle,
        Self::EnemyBeetleGuard,
        Self::EnemyBeetleMatriarch,
        Self::EnemyGrub,
        Self::EnemyGoblinScavenger,
        Self::EnemyGoblinChef,
        Self::EnemyGoblinTinker,
        Self::EnemyGoblinWarchief,
        Self::MachConveyor,
        Self::MachLift,
        Self::MachDrill,
        Self::MachPress,
        Self::MachCannonBreech,
        Self::TileDoorHatch,
        Self::TileGoblinCauldron,
        Self::TileLoam,
        Self::TileBasalt,
        Self::TileBedrock,
        Self::TileOreSeam,
        Self::TileGlowCap,
        Self::TileScaffold,
        Self::TileRigWall,
        Self::TileSlimeNest,
        Self::TileBeetleBurrow,
        Self::TileGrubHoard,
        Self::IngOre,
        Self::IngFlora,
        Self::IngCritter,
        Self::ShellSlug,
        Self::ShellFlak,
        Self::ShellSlag,
        Self::ShellOvercharge,
        Self::ShellMend,
        Self::ShellSiphon,
        Self::FxExplosion,
        Self::FxClash,
        Self::FxTelegraph,
        Self::RelicTwinStamp,
        Self::RelicTurboBelts,
        Self::RelicRicochetBunt,
        Self::RelicVampiricPress,
        Self::RelicChainOverclock,
        Self::RelicFourStack,
        Self::RelicClusterFlak,
        Self::RelicFrackingDrills,
        Self::RelicArmorMelt,
        Self::RelicCrackedMagma,
        Self::RelicCrackedHairtrigger,
        Self::RelicCrackedGlasscannon,
        Self::UiSlot,
        Self::UiHeart,
        Self::UiBolt,
        Self::UiCronchCrest,
        Self::UiPeriscopeBadge,
        Self::BgCavernStrata,
        Self::BgRigInterior,
        Self::EmoteHeart,
        Self::EmoteRage,
        Self::EmoteAlert,
        Self::EmoteForage,
        Self::EmoteCook,
        Self::EmotePanic,
        Self::EmoteStun,
        Self::MouthO,
        Self::MouthAh,
        Self::MouthGrin,
    ];

    #[must_use]
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub(crate) const fn filename(self) -> &'static str {
        match self {
            Self::HeroIdle => "hero_idle.png",
            Self::HeroAction => "hero_action.png",
            Self::HeroCarry => "hero_carry.png",
            Self::RigPlayerChassis => "rig_player_chassis.png",
            Self::RigPlayerCannon => "rig_player_cannon.png",
            Self::RigRivalChassis => "rig_rival_chassis.png",
            Self::RigRivalKiln => "rig_rival_kiln.png",
            Self::RigRivalCitadel => "rig_rival_citadel.png",
            Self::RigRivalCannon => "rig_rival_cannon.png",
            Self::EnemySlime => "enemy_slime.png",
            Self::EnemySlimeCrown => "enemy_slime_crown.png",
            Self::EnemyBeetle => "enemy_beetle.png",
            Self::EnemyBeetleGuard => "enemy_beetle_guard.png",
            Self::EnemyBeetleMatriarch => "enemy_beetle_matriarch.png",
            Self::EnemyGrub => "enemy_grub.png",
            Self::EnemyGoblinScavenger => "enemy_goblin_scavenger.png",
            Self::EnemyGoblinChef => "enemy_goblin_chef.png",
            Self::EnemyGoblinTinker => "enemy_goblin_tinker.png",
            Self::EnemyGoblinWarchief => "enemy_goblin_warchief.png",
            Self::MachConveyor => "mach_conveyor.png",
            Self::MachLift => "mach_lift.png",
            Self::MachDrill => "mach_drill.png",
            Self::MachPress => "mach_press.png",
            Self::MachCannonBreech => "mach_cannon_breech.png",
            Self::TileDoorHatch => "tile_door_hatch.png",
            Self::TileGoblinCauldron => "tile_goblin_cauldron.png",
            Self::TileLoam => "tile_loam.png",
            Self::TileBasalt => "tile_basalt.png",
            Self::TileBedrock => "tile_bedrock.png",
            Self::TileOreSeam => "tile_ore_seam.png",
            Self::TileGlowCap => "tile_glow_cap.png",
            Self::TileScaffold => "tile_scaffold.png",
            Self::TileRigWall => "tile_rig_wall.png",
            Self::TileSlimeNest => "tile_slime_nest.png",
            Self::TileBeetleBurrow => "tile_beetle_burrow.png",
            Self::TileGrubHoard => "tile_grub_hoard.png",
            Self::IngOre => "ing_ore.png",
            Self::IngFlora => "ing_flora.png",
            Self::IngCritter => "ing_critter.png",
            Self::ShellSlug => "shell_slug.png",
            Self::ShellFlak => "shell_flak.png",
            Self::ShellSlag => "shell_slag.png",
            Self::ShellOvercharge => "shell_overcharge.png",
            Self::ShellMend => "shell_mend.png",
            Self::ShellSiphon => "shell_siphon.png",
            Self::FxExplosion => "fx_explosion.png",
            Self::FxClash => "fx_clash.png",
            Self::FxTelegraph => "fx_telegraph.png",
            Self::RelicTwinStamp => "relic_twin_stamp.png",
            Self::RelicTurboBelts => "relic_turbo_belts.png",
            Self::RelicRicochetBunt => "relic_ricochet_bunt.png",
            Self::RelicVampiricPress => "relic_vampiric_press.png",
            Self::RelicChainOverclock => "relic_chain_overclock.png",
            Self::RelicFourStack => "relic_four_stack.png",
            Self::RelicClusterFlak => "relic_cluster_flak.png",
            Self::RelicFrackingDrills => "relic_fracking_drills.png",
            Self::RelicArmorMelt => "relic_armor_melt.png",
            Self::RelicCrackedMagma => "relic_cracked_magma.png",
            Self::RelicCrackedHairtrigger => "relic_cracked_hairtrigger.png",
            Self::RelicCrackedGlasscannon => "relic_cracked_glasscannon.png",
            Self::UiSlot => "ui_slot.png",
            Self::UiHeart => "ui_heart.png",
            Self::UiBolt => "ui_bolt.png",
            Self::UiCronchCrest => "ui_cronch_crest.png",
            Self::UiPeriscopeBadge => "ui_periscope_badge.png",
            Self::BgCavernStrata => "bg_cavern_strata.png",
            Self::BgRigInterior => "bg_rig_interior.png",
            Self::EmoteHeart => "emote_heart.png",
            Self::EmoteRage => "emote_rage.png",
            Self::EmoteAlert => "emote_alert.png",
            Self::EmoteForage => "emote_forage.png",
            Self::EmoteCook => "emote_cook.png",
            Self::EmotePanic => "emote_panic.png",
            Self::EmoteStun => "emote_stun.png",
            Self::MouthO => "mouth_o.png",
            Self::MouthAh => "mouth_ah.png",
            Self::MouthGrin => "mouth_grin.png",
        }
    }

    #[must_use]
    pub(crate) const fn bytes(self) -> &'static [u8] {
        macro_rules! png {
            ($name:literal) => {
                include_bytes!(concat!("../../../assets/sprites/", $name))
            };
        }
        match self {
            Self::HeroIdle => png!("hero_idle.png"),
            Self::HeroAction => png!("hero_action.png"),
            Self::HeroCarry => png!("hero_carry.png"),
            Self::RigPlayerChassis => png!("rig_player_chassis.png"),
            Self::RigPlayerCannon => png!("rig_player_cannon.png"),
            Self::RigRivalChassis => png!("rig_rival_chassis.png"),
            Self::RigRivalKiln => png!("rig_rival_kiln.png"),
            Self::RigRivalCitadel => png!("rig_rival_citadel.png"),
            Self::RigRivalCannon => png!("rig_rival_cannon.png"),
            Self::EnemySlime => png!("enemy_slime.png"),
            Self::EnemySlimeCrown => png!("enemy_slime_crown.png"),
            Self::EnemyBeetle => png!("enemy_beetle.png"),
            Self::EnemyBeetleGuard => png!("enemy_beetle_guard.png"),
            Self::EnemyBeetleMatriarch => png!("enemy_beetle_matriarch.png"),
            Self::EnemyGrub => png!("enemy_grub.png"),
            Self::EnemyGoblinScavenger => png!("enemy_goblin_scavenger.png"),
            Self::EnemyGoblinChef => png!("enemy_goblin_chef.png"),
            Self::EnemyGoblinTinker => png!("enemy_goblin_tinker.png"),
            Self::EnemyGoblinWarchief => png!("enemy_goblin_warchief.png"),
            Self::MachConveyor => png!("mach_conveyor.png"),
            Self::MachLift => png!("mach_lift.png"),
            Self::MachDrill => png!("mach_drill.png"),
            Self::MachPress => png!("mach_press.png"),
            Self::MachCannonBreech => png!("mach_cannon_breech.png"),
            Self::TileDoorHatch => png!("tile_door_hatch.png"),
            Self::TileGoblinCauldron => png!("tile_goblin_cauldron.png"),
            Self::TileLoam => png!("tile_loam.png"),
            Self::TileBasalt => png!("tile_basalt.png"),
            Self::TileBedrock => png!("tile_bedrock.png"),
            Self::TileOreSeam => png!("tile_ore_seam.png"),
            Self::TileGlowCap => png!("tile_glow_cap.png"),
            Self::TileScaffold => png!("tile_scaffold.png"),
            Self::TileRigWall => png!("tile_rig_wall.png"),
            Self::TileSlimeNest => png!("tile_slime_nest.png"),
            Self::TileBeetleBurrow => png!("tile_beetle_burrow.png"),
            Self::TileGrubHoard => png!("tile_grub_hoard.png"),
            Self::IngOre => png!("ing_ore.png"),
            Self::IngFlora => png!("ing_flora.png"),
            Self::IngCritter => png!("ing_critter.png"),
            Self::ShellSlug => png!("shell_slug.png"),
            Self::ShellFlak => png!("shell_flak.png"),
            Self::ShellSlag => png!("shell_slag.png"),
            Self::ShellOvercharge => png!("shell_overcharge.png"),
            Self::ShellMend => png!("shell_mend.png"),
            Self::ShellSiphon => png!("shell_siphon.png"),
            Self::FxExplosion => png!("fx_explosion.png"),
            Self::FxClash => png!("fx_clash.png"),
            Self::FxTelegraph => png!("fx_telegraph.png"),
            Self::RelicTwinStamp => png!("relic_twin_stamp.png"),
            Self::RelicTurboBelts => png!("relic_turbo_belts.png"),
            Self::RelicRicochetBunt => png!("relic_ricochet_bunt.png"),
            Self::RelicVampiricPress => png!("relic_vampiric_press.png"),
            Self::RelicChainOverclock => png!("relic_chain_overclock.png"),
            Self::RelicFourStack => png!("relic_four_stack.png"),
            Self::RelicClusterFlak => png!("relic_cluster_flak.png"),
            Self::RelicFrackingDrills => png!("relic_fracking_drills.png"),
            Self::RelicArmorMelt => png!("relic_armor_melt.png"),
            Self::RelicCrackedMagma => png!("relic_cracked_magma.png"),
            Self::RelicCrackedHairtrigger => png!("relic_cracked_hairtrigger.png"),
            Self::RelicCrackedGlasscannon => png!("relic_cracked_glasscannon.png"),
            Self::UiSlot => png!("ui_slot.png"),
            Self::UiHeart => png!("ui_heart.png"),
            Self::UiBolt => png!("ui_bolt.png"),
            Self::UiCronchCrest => png!("ui_cronch_crest.png"),
            Self::UiPeriscopeBadge => png!("ui_periscope_badge.png"),
            Self::BgCavernStrata => png!("bg_cavern_strata.png"),
            Self::BgRigInterior => png!("bg_rig_interior.png"),
            Self::EmoteHeart => png!("emote_heart.png"),
            Self::EmoteRage => png!("emote_rage.png"),
            Self::EmoteAlert => png!("emote_alert.png"),
            Self::EmoteForage => png!("emote_forage.png"),
            Self::EmoteCook => png!("emote_cook.png"),
            Self::EmotePanic => png!("emote_panic.png"),
            Self::EmoteStun => png!("emote_stun.png"),
            Self::MouthO => png!("mouth_o.png"),
            Self::MouthAh => png!("mouth_ah.png"),
            Self::MouthGrin => png!("mouth_grin.png"),
        }
    }
}

pub(crate) fn decode_sprite_png(id: SpriteId) -> Result<Image, TextureError> {
    Image::from_buffer(
        id.bytes(),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[derive(Resource)]
pub(crate) struct SpriteAtlas {
    handles: [Handle<Image>; SpriteId::COUNT],
}

impl SpriteAtlas {
    #[must_use]
    pub(crate) fn load(images: &mut Assets<Image>) -> Self {
        let handles = core::array::from_fn(|idx| {
            let id = SpriteId::ALL[idx];
            match decode_sprite_png(id) {
                Ok(image) => images.add(image),
                Err(err) => {
                    error!("failed to decode sprite {}: {err}", id.filename());
                    images.add(Image::default())
                }
            }
        });
        Self { handles }
    }

    #[must_use]
    pub(crate) fn handle(&self, id: SpriteId) -> Handle<Image> {
        self.handles[id.index()].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::image::ImageFilterMode;

    #[test]
    fn all_embedded_png_sprites_decode_with_nearest_sampler_and_nonzero_dims() {
        assert_eq!(SpriteId::ALL.len(), SpriteId::COUNT);
        for (expected_idx, id) in SpriteId::ALL.iter().copied().enumerate() {
            assert_eq!(id.index(), expected_idx, "mismatch for {}", id.filename());
            let image = decode_sprite_png(id)
                .unwrap_or_else(|err| panic!("failed to decode {}: {err}", id.filename()));
            assert!(image.width() > 0, "{} has zero width", id.filename());
            assert!(image.height() > 0, "{} has zero height", id.filename());
            match image.sampler {
                ImageSampler::Descriptor(ref desc) => {
                    assert_eq!(
                        desc.mag_filter,
                        ImageFilterMode::Nearest,
                        "{} mag_filter must be Nearest",
                        id.filename()
                    );
                    assert_eq!(
                        desc.min_filter,
                        ImageFilterMode::Nearest,
                        "{} min_filter must be Nearest",
                        id.filename()
                    );
                }
                ImageSampler::Default => {
                    panic!(
                        "{} must set explicit ImageSampler::nearest()",
                        id.filename()
                    );
                }
            }
        }
    }
}
