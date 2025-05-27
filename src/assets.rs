use crate::{
    arena::ArenaArchetype,
    audio::{GameAudio, MusicAssets},
    milestone::{MAP_COLLISION_GLBS, MAP_VISUAL_GLBS, STAGED_EXECUTIONS},
    state::{CharacterId, GameState, GauntletModId},
    vertical::{
        ENEMY_CORE_PK_CLIP_NAMES, ENEMY_STACK_PK_CLIP_NAMES, ENEMY_SUPPORT_PK_CLIP_NAMES,
        EnemyPkClip, FP_PK_CLIP_NAMES, FpPkClip, VERTICAL_CONTACT_GAUNTLET_GLB, VERTICAL_LOD_GLBS,
        VERTICAL_MAP_COLLISION_GLBS, VERTICAL_MAP_VISUAL_GLBS, VerticalRegistry,
        vertical_actor_path_for_milestone,
    },
};
use bevy::{
    asset::{LoadState, RenderAssetUsages},
    camera::visibility::RenderLayers,
    gltf::Gltf,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    world_serialization::{WorldAsset, WorldInstanceReady},
};
use std::{
    collections::{BTreeMap, HashMap},
    hash::{DefaultHasher, Hash, Hasher},
};

/// Core 50 runtime GLBs: all 22 character/viewmodel/enemy rigs load from the append-only
/// `milestone/characters/` superset (preserving all legacy/pin clips + 477 `rc_*` clips + `SOCKET_*` nodes).
pub const GLB_FILES: [&str; 50] = [
    // 6 Playable Character Viewmodels (milestone superset)
    "milestone/characters/player_gauntlets.glb",
    "milestone/characters/char_reaper_claws.glb",
    "milestone/characters/char_volt_tethers.glb",
    "milestone/characters/char_colossus_hammers.glb",
    "milestone/characters/char_bastion_shield.glb",
    "milestone/characters/char_vulcan_pilebunker.glb",
    // 3 Unlockable Gauntlet Loadout Mod Viewmodels (milestone superset)
    "milestone/characters/mod_pilebunker_lances.glb",
    "milestone/characters/mod_gravity_palms.glb",
    "milestone/characters/mod_arc_knuckles.glb",
    // 9 Standard Enemies (milestone superset)
    "milestone/characters/swarmer.glb",
    "milestone/characters/brute.glb",
    "milestone/characters/volatile_orb.glb",
    "milestone/characters/enemy_stalker.glb",
    "milestone/characters/enemy_shieldbearer.glb",
    "milestone/characters/enemy_mortar.glb",
    "milestone/characters/enemy_siphon.glb",
    "milestone/characters/enemy_splitter.glb",
    "milestone/characters/enemy_phaser.glb",
    // 4 Multi-Phase Bosses (milestone superset)
    "milestone/characters/boss_warden.glb",
    "milestone/characters/boss_overlord.glb",
    "milestone/characters/boss_cryo_archon.glb",
    "milestone/characters/boss_apex_colossus.glb",
    // World Interactables (6)
    "lootbox.glb",
    "shrine_blood.glb",
    "shrine_cursed_contract.glb",
    "relic_pedestal.glb",
    "forge_terminal.glb",
    "biome_portal.glb",
    // Biome & Arena Hazards (7)
    "explosive_barrel.glb",
    "spike_pillar.glb",
    "hazard_laser_pylon.glb",
    "hazard_crusher_piston.glb",
    "hazard_gravity_well.glb",
    "hazard_cryo_mine.glb",
    "hazard_bounce_bumper.glb",
    // Debris, Currency & Gore Gibs (15)
    "debris_armor_plate.glb",
    "debris_core_shard.glb",
    "debris_piston.glb",
    "debris_rusted_cube.glb",
    "debris_spike_cluster.glb",
    "debris_vent.glb",
    "debris_cryo_shard.glb",
    "debris_reactor_coil.glb",
    "pickup_scrap_cell.glb",
    "gib_skull_split.glb",
    "gib_ribcage.glb",
    "gib_severed_arm.glb",
    "gib_spinal_cord.glb",
    "gib_viscera_chunk.glb",
    "gib_hydraulic_heart.glb",
];

pub const TOTAL_EXPECTED_GLBS: usize =
    GLB_FILES.len() + MAP_VISUAL_GLBS.len() + MAP_COLLISION_GLBS.len() + STAGED_EXECUTIONS.len() * 2;

pub const VERTICAL_EXTRA_GLBS: usize = 1
    + VERTICAL_LOD_GLBS.len()
    + VERTICAL_MAP_VISUAL_GLBS.len()
    + VERTICAL_MAP_COLLISION_GLBS.len();

pub const TOTAL_EXPECTED_GLBS_WITH_VERTICAL: usize = TOTAL_EXPECTED_GLBS + VERTICAL_EXTRA_GLBS;

/// All 101 first-person vertical parkour clips (`pk_*`) bound to a viewmodel animation graph.
#[derive(Clone, Copy, Debug)]
pub struct GauntletPkClips {
    pub nodes: [AnimationNodeIndex; 101],
}

impl GauntletPkClips {
    #[inline]
    pub fn get(&self, clip: FpPkClip) -> AnimationNodeIndex {
        self.nodes[clip.index()]
    }
}

/// Vertical combat enemy clip tier matching the vertical manifest per-archetype contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnemyPkTier {
    /// 14 elevated pursuit clips (hover, ranged, splitter, phaser, bosses).
    CoreOnly,
    /// 14 core + 21 support/brace/collapse clips (Shieldbearer).
    CoreAndSupport,
    /// 14 core + 21 support/collapse + 19 stack/upper clips (Swarmer, Brute, Stalker).
    FullFormation,
}

/// Vertical combat enemy animation clips (`pk_*`) bound to an enemy animation graph.
#[derive(Clone, Copy, Debug)]
pub struct EnemyPkClips {
    pub core: [AnimationNodeIndex; 14],
    pub support: Option<[AnimationNodeIndex; 21]>,
    pub stack: Option<[AnimationNodeIndex; 19]>,
}

impl EnemyPkClips {
    pub fn get(&self, clip: EnemyPkClip) -> Option<AnimationNodeIndex> {
        use EnemyPkClip::*;
        match clip {
            ElevatedApproach => Some(self.core[0]),
            LookUp => Some(self.core[1]),
            ReachUp => Some(self.core[2]),
            ClimbAttempt => Some(self.core[3]),
            LedgeGrab => Some(self.core[4]),
            PlatformPull => Some(self.core[5]),
            ElevatedJump => Some(self.core[6]),
            ElevatedLand => Some(self.core[7]),
            ClimbFail => Some(self.core[8]),
            ElevatedFall => Some(self.core[9]),
            AirImpact => Some(self.core[10]),
            AttackAbove => Some(self.core[11]),
            AttackAfterClimb => Some(self.core[12]),
            ClimbToCombat => Some(self.core[13]),
            BraceWall => self.support.map(|s| s[0]),
            LowerCenter => self.support.map(|s| s[1]),
            SupportCrouch => self.support.map(|s| s[2]),
            SupportLoad => self.support.map(|s| s[3]),
            SupportHold => self.support.map(|s| s[4]),
            SupportShift => self.support.map(|s| s[5]),
            SupportBalance => self.support.map(|s| s[6]),
            SupportOverload => self.support.map(|s| s[7]),
            SupportImpact => self.support.map(|s| s[8]),
            SupportStumble => self.support.map(|s| s[9]),
            SupportCollapse => self.support.map(|s| s[10]),
            CollapseSupportRemoved => self.support.map(|s| s[11]),
            CollapseKnockaway => self.support.map(|s| s[12]),
            CollapsePartial => self.support.map(|s| s[13]),
            CollapseFull => self.support.map(|s| s[14]),
            CollapseFallLow => self.support.map(|s| s[15]),
            CollapseFallHigh => self.support.map(|s| s[16]),
            CollapseCollision => self.support.map(|s| s[17]),
            CollapseRagdoll => self.support.map(|s| s[18]),
            CollapseRecover => self.support.map(|s| s[19]),
            CollapseToCombat => self.support.map(|s| s[20]),
            StackApproach => self.stack.map(|s| s[0]),
            StackGrab => self.stack.map(|s| s[1]),
            StackPlaceHands => self.stack.map(|s| s[2]),
            StackStepOn => self.stack.map(|s| s[3]),
            StackPull => self.stack.map(|s| s[4]),
            StackOverShoulders => self.stack.map(|s| s[5]),
            StackRepositionFeet => self.stack.map(|s| s[6]),
            StackHigherReach => self.stack.map(|s| s[7]),
            StackLayerTransition => self.stack.map(|s| s[8]),
            StackPlatformExit => self.stack.map(|s| s[9]),
            StackLaunch => self.stack.map(|s| s[10]),
            StackLostSupport => self.stack.map(|s| s[11]),
            UpperBalance => self.stack.map(|s| s[12]),
            UpperReach => self.stack.map(|s| s[13]),
            UpperLedgeGrab => self.stack.map(|s| s[14]),
            UpperLunge => self.stack.map(|s| s[15]),
            UpperJump => self.stack.map(|s| s[16]),
            UpperAttack => self.stack.map(|s| s[17]),
            UpperFall => self.stack.map(|s| s[18]),
        }
    }
}

/// Pre-merged single-draw-call distant enemy LOD mesh extracted from `vertical/actors/lod/*.glb`.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct EnemyLodMesh {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    pub tri_count: u64,
}

/// 27 milestone first-person locomotion, combat, ability & reaction clips (`rc_*`)
/// plus the 14 synchronized execution player takes (`rc_gk_*`).
#[derive(Clone, Copy, Debug)]
pub struct GauntletRcClips {
    pub breathe: AnimationNodeIndex,
    pub walk: AnimationNodeIndex,
    pub sprint: AnimationNodeIndex,
    pub strafe_l: AnimationNodeIndex,
    pub strafe_r: AnimationNodeIndex,
    pub backpedal: AnimationNodeIndex,
    pub jump: AnimationNodeIndex,
    pub fall: AnimationNodeIndex,
    pub land_light: AnimationNodeIndex,
    pub land_heavy: AnimationNodeIndex,
    pub punch_l: AnimationNodeIndex,
    pub punch_r: AnimationNodeIndex,
    pub punch_combo: AnimationNodeIndex,
    pub parry_l: AnimationNodeIndex,
    pub parry_r: AnimationNodeIndex,
    pub dash_l: AnimationNodeIndex,
    pub dash_r: AnimationNodeIndex,
    pub dash_forward: AnimationNodeIndex,
    pub dash_back: AnimationNodeIndex,
    pub grapple_deploy: AnimationNodeIndex,
    pub grapple_pull: AnimationNodeIndex,
    pub grapple_release: AnimationNodeIndex,
    pub meteor_slam: AnimationNodeIndex,
    pub hurt_l: AnimationNodeIndex,
    pub hurt_r: AnimationNodeIndex,
    pub ability: AnimationNodeIndex,
    pub recovery: AnimationNodeIndex,
    /// 14 synchronized execution player clips indexed identically to `STAGED_EXECUTIONS`.
    pub staged_executions: [AnimationNodeIndex; 14],
    /// 101 vertical parkour clips (`pk_*`) when vertical asset package is loaded.
    pub pk: Option<GauntletPkClips>,
}

/// 18 milestone enemy animation clips (`rc_*`) + optional synchronized victim execution clips.
#[derive(Clone, Copy, Debug)]
pub struct EnemyRcClips {
    pub walk: AnimationNodeIndex,
    pub run: AnimationNodeIndex,
    pub idle: AnimationNodeIndex,
    pub turn_l: AnimationNodeIndex,
    pub turn_r: AnimationNodeIndex,
    pub attack_windup: AnimationNodeIndex,
    pub attack_strike: AnimationNodeIndex,
    pub attack_recover: AnimationNodeIndex,
    pub hit_l: AnimationNodeIndex,
    pub hit_r: AnimationNodeIndex,
    pub hit_front: AnimationNodeIndex,
    pub hit_back: AnimationNodeIndex,
    pub heavy_stagger: AnimationNodeIndex,
    pub glory_ready: AnimationNodeIndex,
    pub airborne: AnimationNodeIndex,
    pub knockback: AnimationNodeIndex,
    pub death: AnimationNodeIndex,
    pub ragdoll_entry: AnimationNodeIndex,
    /// Primary staged synchronized execution victim clip (`rc_gk_*`).
    pub staged_gk_primary: Option<AnimationNodeIndex>,
    /// Secondary staged execution clip (e.g. Swarmer `RearSpineSnap`).
    pub staged_gk_secondary: Option<AnimationNodeIndex>,
    /// Vertical pursuit, support formation, stack climb & collapse clips (`pk_*`).
    pub pk: Option<EnemyPkClips>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct StaticMapChunk {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    pub sector: (u8, u8),
    pub center: Vec3,
    pub radius: f32,
    pub tri_count: u64,
}

/// Optional component attached to static GPU-only batched meshes so telemetry can count visible
/// triangles even after CPU-side mesh data is freed via `RenderAssetUsages::RENDER_WORLD`.
#[derive(Component, Clone, Copy, Debug)]
pub struct StaticMeshTriCount(pub u64);

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct AuthoredMapAssets {
    pub visual_scene: Handle<WorldAsset>,
    pub visual_gltf: Handle<Gltf>,
    pub collision_gltf: Handle<Gltf>,
    pub batched_chunks: Vec<StaticMapChunk>,
    pub vertical_visual_scene: Option<Handle<WorldAsset>>,
    pub vertical_collision_gltf: Option<Handle<Gltf>>,
    pub vertical_batched_chunks: Vec<StaticMapChunk>,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct GauntletClips {
    pub idle: AnimationNodeIndex,
    pub punch_left: AnimationNodeIndex,
    pub punch_right: AnimationNodeIndex,
    pub slam_down: AnimationNodeIndex,
    pub grapple_fire: AnimationNodeIndex,
    pub gk_swarmer_jaw_rip: AnimationNodeIndex,
    pub gk_swarmer_spine_snap: AnimationNodeIndex,
    pub gk_swarmer_piston_curb: AnimationNodeIndex,
    pub gk_swarmer_arm_beatdown: AnimationNodeIndex,
    pub gk_swarmer_clap_crush: AnimationNodeIndex,
    pub gk_brute_helm_crusher: AnimationNodeIndex,
    pub gk_brute_arm_breaker: AnimationNodeIndex,
    pub gk_brute_core_excision: AnimationNodeIndex,
    pub gk_brute_uppercut_decap: AnimationNodeIndex,
    pub gk_orb_core_shove: AnimationNodeIndex,
    pub ability_special: AnimationNodeIndex,
    pub gk_stalker_finisher: AnimationNodeIndex,
    pub gk_shieldbearer_finisher: AnimationNodeIndex,
    pub gk_mortar_finisher: AnimationNodeIndex,
    pub gk_siphon_finisher: AnimationNodeIndex,
    pub gk_boss_finisher: AnimationNodeIndex,
    pub gk_splitter_finisher: AnimationNodeIndex,
    pub gk_phaser_finisher: AnimationNodeIndex,
    // 15 Pin-Down / Struggle-Escape + Counter-Smash / Counter-Gore clips
    pub pin_swarmer_loop: AnimationNodeIndex,
    pub pin_swarmer_smash: AnimationNodeIndex,
    pub pin_swarmer_gore: AnimationNodeIndex,
    pub pin_stalker_loop: AnimationNodeIndex,
    pub pin_stalker_smash: AnimationNodeIndex,
    pub pin_stalker_gore: AnimationNodeIndex,
    pub pin_brute_loop: AnimationNodeIndex,
    pub pin_brute_smash: AnimationNodeIndex,
    pub pin_brute_gore: AnimationNodeIndex,
    pub pin_orb_loop: AnimationNodeIndex,
    pub pin_orb_gore: AnimationNodeIndex,
    pub pin_siphon_loop: AnimationNodeIndex,
    pub pin_siphon_gore: AnimationNodeIndex,
    pub pin_shield_crush_counter: AnimationNodeIndex,
    pub pin_mortar_press_counter: AnimationNodeIndex,
    pub rc: GauntletRcClips,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct StandardEnemyClips {
    pub idle: AnimationNodeIndex,
    pub r#move: AnimationNodeIndex,
    pub attack_windup: AnimationNodeIndex,
    pub attack_strike: AnimationNodeIndex,
    pub stagger: AnimationNodeIndex,
    pub stagger_glory_ready: AnimationNodeIndex,
    pub ragdoll_tumble: AnimationNodeIndex,
    pub ragdoll_wall_splat: AnimationNodeIndex,
    pub gk_finisher: AnimationNodeIndex,
    pub pin_loop: Option<AnimationNodeIndex>,
    pub pin_smash: Option<AnimationNodeIndex>,
    pub pin_gore: Option<AnimationNodeIndex>,
    pub pin_counter: Option<AnimationNodeIndex>,
    pub rc: EnemyRcClips,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct BossClips {
    pub idle: AnimationNodeIndex,
    pub r#move: AnimationNodeIndex,
    pub windup_slam: AnimationNodeIndex,
    pub windup_barrage: AnimationNodeIndex,
    pub phase_transition: AnimationNodeIndex,
    pub idle_phase_2: AnimationNodeIndex,
    pub stagger_glory_ready: AnimationNodeIndex,
    pub gk_boss_finisher: AnimationNodeIndex,
    pub death: AnimationNodeIndex,
    pub rc: EnemyRcClips,
}

#[derive(Clone, Copy, Debug)]
pub struct ShrineClips {
    pub idle_active: AnimationNodeIndex,
    pub activate: AnimationNodeIndex,
    pub idle_depleted: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct RelicPedestalClips {
    pub idle_hover: AnimationNodeIndex,
    pub claim: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct ForgeTerminalClips {
    pub idle_active: AnimationNodeIndex,
    pub forge_hammer: AnimationNodeIndex,
    pub idle_depleted: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct BiomePortalClips {
    pub idle_dormant: AnimationNodeIndex,
    pub activate: AnimationNodeIndex,
    pub idle_open: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct HazardLaserClips {
    pub idle_spin: AnimationNodeIndex,
    pub overcharge: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct HazardCrusherClips {
    pub idle_raised: AnimationNodeIndex,
    pub windup: AnimationNodeIndex,
    pub slam_impact: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct HazardGravityWellClips {
    pub idle_pull: AnimationNodeIndex,
    pub pulse_eject: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct HazardCryoMineClips {
    pub idle_pulse: AnimationNodeIndex,
}

#[derive(Clone, Copy, Debug)]
pub struct HazardBumperClips {
    pub idle: AnimationNodeIndex,
    pub rebound_hit: AnimationNodeIndex,
}

