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

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct SwarmerClips {
    pub idle: AnimationNodeIndex,
    pub run: AnimationNodeIndex,
    pub stagger: AnimationNodeIndex,
    pub flail: AnimationNodeIndex,
    pub stagger_glory_ready: AnimationNodeIndex,
    pub ragdoll_tumble: AnimationNodeIndex,
    pub ragdoll_wall_splat: AnimationNodeIndex,
    pub gk_swarmer_jaw_rip: AnimationNodeIndex,
    pub gk_swarmer_spine_snap: AnimationNodeIndex,
    pub gk_swarmer_piston_curb: AnimationNodeIndex,
    pub gk_swarmer_arm_beatdown: AnimationNodeIndex,
    pub gk_swarmer_clap_crush: AnimationNodeIndex,
    pub pin_swarmer_loop: AnimationNodeIndex,
    pub pin_swarmer_smash: AnimationNodeIndex,
    pub pin_swarmer_gore: AnimationNodeIndex,
    pub rc: EnemyRcClips,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct BruteClips {
    pub idle: AnimationNodeIndex,
    pub walk: AnimationNodeIndex,
    pub windup: AnimationNodeIndex,
    pub stagger: AnimationNodeIndex,
    pub stagger_glory_ready: AnimationNodeIndex,
    pub ragdoll_tumble: AnimationNodeIndex,
    pub ragdoll_wall_splat: AnimationNodeIndex,
    pub gk_brute_helm_crusher: AnimationNodeIndex,
    pub gk_brute_arm_breaker: AnimationNodeIndex,
    pub gk_brute_core_excision: AnimationNodeIndex,
    pub gk_brute_uppercut_decap: AnimationNodeIndex,
    pub pin_brute_loop: AnimationNodeIndex,
    pub pin_brute_smash: AnimationNodeIndex,
    pub pin_brute_gore: AnimationNodeIndex,
    pub rc: EnemyRcClips,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct OrbClips {
    pub hover_idle: AnimationNodeIndex,
    pub pulse_critical: AnimationNodeIndex,
    pub stagger_glory_ready: AnimationNodeIndex,
    pub ragdoll_tumble: AnimationNodeIndex,
    pub ragdoll_wall_splat: AnimationNodeIndex,
    pub gk_orb_core_shove: AnimationNodeIndex,
    pub pin_orb_loop: AnimationNodeIndex,
    pub pin_orb_gore: AnimationNodeIndex,
    pub rc: EnemyRcClips,
}

#[derive(Clone, Copy, Debug)]
pub struct LootboxClips {
    pub spawn_drop: AnimationNodeIndex,
    pub idle_closed: AnimationNodeIndex,
    pub open: AnimationNodeIndex,
    pub idle_open: AnimationNodeIndex,
}

#[derive(Resource)]
struct PendingGltfLoads {
    handles: Vec<(&'static str, Handle<Gltf>)>,
}

/// All preloaded GLB scenes, animation graphs, procedural textures, materials, and VFX meshes.
/// Zero asset allocations occur during active combat.
#[derive(Resource)]
pub struct GameAssets {
    // GLTF handles retained to keep sub-assets alive
    pub _gltf_handles: Vec<Handle<Gltf>>,

    // Animated scenes & prebuilt animation graphs (4 playable characters)
    pub gauntlets_scene: Handle<WorldAsset>,
    pub gauntlets_graph: Handle<AnimationGraph>,
    pub gauntlets_clips: GauntletClips,

    pub reaper_scene: Handle<WorldAsset>,
    pub reaper_graph: Handle<AnimationGraph>,
    pub reaper_clips: GauntletClips,

    pub volt_scene: Handle<WorldAsset>,
    pub volt_graph: Handle<AnimationGraph>,
    pub volt_clips: GauntletClips,

    pub colossus_scene: Handle<WorldAsset>,
    pub colossus_graph: Handle<AnimationGraph>,
    pub colossus_clips: GauntletClips,

    pub bastion_scene: Handle<WorldAsset>,
    pub bastion_graph: Handle<AnimationGraph>,
    pub bastion_clips: GauntletClips,

    pub vulcan_scene: Handle<WorldAsset>,
    pub vulcan_graph: Handle<AnimationGraph>,
    pub vulcan_clips: GauntletClips,

    // 3 Unlockable Gauntlet Loadout Mods
    pub mod_lances_scene: Handle<WorldAsset>,
    pub mod_lances_graph: Handle<AnimationGraph>,
    pub mod_lances_clips: GauntletClips,

    pub mod_gravity_scene: Handle<WorldAsset>,
    pub mod_gravity_graph: Handle<AnimationGraph>,
    pub mod_gravity_clips: GauntletClips,

    pub mod_arc_scene: Handle<WorldAsset>,
    pub mod_arc_graph: Handle<AnimationGraph>,
    pub mod_arc_clips: GauntletClips,

    // Legacy enemies
    pub swarmer_scene: Handle<WorldAsset>,
    pub swarmer_graph: Handle<AnimationGraph>,
    pub swarmer_clips: SwarmerClips,

    pub brute_scene: Handle<WorldAsset>,
    pub brute_graph: Handle<AnimationGraph>,
    pub brute_clips: BruteClips,

    pub orb_scene: Handle<WorldAsset>,
    pub orb_graph: Handle<AnimationGraph>,
    pub orb_clips: OrbClips,

    // Expansion enemies & multi-phase bosses
    pub stalker_scene: Handle<WorldAsset>,
    pub stalker_graph: Handle<AnimationGraph>,
    pub stalker_clips: StandardEnemyClips,

    pub shieldbearer_scene: Handle<WorldAsset>,
    pub shieldbearer_graph: Handle<AnimationGraph>,
    pub shieldbearer_clips: StandardEnemyClips,

    pub mortar_scene: Handle<WorldAsset>,
    pub mortar_graph: Handle<AnimationGraph>,
    pub mortar_clips: StandardEnemyClips,

    pub siphon_scene: Handle<WorldAsset>,
    pub siphon_graph: Handle<AnimationGraph>,
    pub siphon_clips: StandardEnemyClips,

    pub splitter_scene: Handle<WorldAsset>,
    pub splitter_graph: Handle<AnimationGraph>,
    pub splitter_clips: StandardEnemyClips,

    pub phaser_scene: Handle<WorldAsset>,
    pub phaser_graph: Handle<AnimationGraph>,
    pub phaser_clips: StandardEnemyClips,

    pub boss_warden_scene: Handle<WorldAsset>,
    pub boss_warden_graph: Handle<AnimationGraph>,
    pub boss_warden_clips: BossClips,

    pub boss_overlord_scene: Handle<WorldAsset>,
    pub boss_overlord_graph: Handle<AnimationGraph>,
    pub boss_overlord_clips: BossClips,

    pub boss_cryo_archon_scene: Handle<WorldAsset>,
    pub boss_cryo_archon_graph: Handle<AnimationGraph>,
    pub boss_cryo_archon_clips: BossClips,

    pub boss_apex_colossus_scene: Handle<WorldAsset>,
    pub boss_apex_colossus_graph: Handle<AnimationGraph>,
    pub boss_apex_colossus_clips: BossClips,

    // Interactables (Lootbox, Blood Altar, Cursed Contract, Relic Pedestal, Forge, Biome Portal)
    pub lootbox_scene: Handle<WorldAsset>,
    pub lootbox_graph: Handle<AnimationGraph>,
    pub lootbox_clips: LootboxClips,

    pub shrine_scene: Handle<WorldAsset>,
    pub shrine_graph: Handle<AnimationGraph>,
    pub shrine_clips: ShrineClips,

    pub cursed_contract_scene: Handle<WorldAsset>,
    pub cursed_contract_graph: Handle<AnimationGraph>,
    pub cursed_contract_clips: ShrineClips,

    pub relic_pedestal_scene: Handle<WorldAsset>,
    pub relic_pedestal_graph: Handle<AnimationGraph>,
    pub relic_pedestal_clips: RelicPedestalClips,

    pub forge_terminal_scene: Handle<WorldAsset>,
    pub forge_terminal_graph: Handle<AnimationGraph>,
    pub forge_terminal_clips: ForgeTerminalClips,

    pub biome_portal_scene: Handle<WorldAsset>,
    pub biome_portal_graph: Handle<AnimationGraph>,
    pub biome_portal_clips: BiomePortalClips,

    // Animated Biome Hazards (5 new GLBs)
    pub hazard_laser_scene: Handle<WorldAsset>,
    pub hazard_laser_graph: Handle<AnimationGraph>,
    pub hazard_laser_clips: HazardLaserClips,

    pub hazard_crusher_scene: Handle<WorldAsset>,
    pub hazard_crusher_graph: Handle<AnimationGraph>,
    pub hazard_crusher_clips: HazardCrusherClips,

    pub hazard_gravity_well_scene: Handle<WorldAsset>,
    pub hazard_gravity_well_graph: Handle<AnimationGraph>,
    pub hazard_gravity_well_clips: HazardGravityWellClips,

    pub hazard_cryo_mine_scene: Handle<WorldAsset>,
    pub hazard_cryo_mine_graph: Handle<AnimationGraph>,
    pub hazard_cryo_mine_clips: HazardCryoMineClips,

    pub hazard_bounce_bumper_scene: Handle<WorldAsset>,
    pub hazard_bounce_bumper_graph: Handle<AnimationGraph>,
    pub hazard_bounce_bumper_clips: HazardBumperClips,

    // Static / Debris / Biome Debris / Currency / Gore Gib / Hazard scenes
    pub debris_scenes: [Handle<WorldAsset>; 6],
    pub cryo_debris_scene: Handle<WorldAsset>,
    pub reactor_debris_scene: Handle<WorldAsset>,
    pub scrap_cell_scene: Handle<WorldAsset>,
    pub gib_scenes: [Handle<WorldAsset>; 6],
    pub explosive_barrel_scene: Handle<WorldAsset>,
    pub spike_pillar_scene: Handle<WorldAsset>,

    // Authored Milestone Maps (4 archetypes: visual GLB + collision GLB + optional vertical overlay)
    pub map_sunken_foundry: AuthoredMapAssets,
    pub map_twin_crater_yard: AuthoredMapAssets,
    pub map_skybridge_citadel: AuthoredMapAssets,
    pub map_pillar_colosseum: AuthoredMapAssets,

    // Vertical Combat Articulated Contact Gauntlets (traversal-only visual swap for stock Vanguard)
    pub contact_gauntlets_scene: Option<Handle<WorldAsset>>,
    pub contact_gauntlets_graph: Option<Handle<AnimationGraph>>,
    pub contact_gauntlets_clips: Option<GauntletPkClips>,

    // Vertical Combat Distant Enemy LOD Meshes (single-draw-call merged support-pose meshes)
    pub swarmer_lod_mesh: Option<EnemyLodMesh>,
    pub brute_lod_mesh: Option<EnemyLodMesh>,
    pub stalker_lod_mesh: Option<EnemyLodMesh>,
    pub shieldbearer_lod_mesh: Option<EnemyLodMesh>,

    // Decal & Environmental VFX Materials & Meshes
    pub blood_decal_mat: Handle<StandardMaterial>,
    pub scorch_decal_mat: Handle<StandardMaterial>,
    pub decal_quad_mesh: Handle<Mesh>,
    pub steam_mote_mat: Handle<StandardMaterial>,
    pub cryo_mote_mat: Handle<StandardMaterial>,
    pub reactor_mote_mat: Handle<StandardMaterial>,
    pub ambient_mote_mesh: Handle<Mesh>,
    pub terminal_active_mat: Handle<StandardMaterial>,

    // Pre-merged direct single-mesh handles for static debris & gore gibs (1 entity / 1 draw call each!)
    pub atlas_material: Option<Handle<StandardMaterial>>,
    pub debris_meshes: [Option<Handle<Mesh>>; 6],
    pub cryo_debris_mesh: Option<Handle<Mesh>>,
    pub reactor_debris_mesh: Option<Handle<Mesh>>,
    pub gib_meshes: [Option<Handle<Mesh>>; 6],

    // Pre-cached shared arena helper meshes (zero Mesh allocations on run restart / act transition)
    pub anchor_ring_mesh: Handle<Mesh>,
    pub term_beacon_mesh: Handle<Mesh>,
    pub jump_pad_mesh: Handle<Mesh>,
    pub laser_beam_mesh: Handle<Mesh>,
    pub unit_cuboid_mesh: Handle<Mesh>,

    // Procedural Arena Materials
    pub floor_mat: Handle<StandardMaterial>,
    pub pit_floor_mat: Handle<StandardMaterial>,
    pub wall_mat: Handle<StandardMaterial>,
    pub trim_hazard_mat: Handle<StandardMaterial>,
    pub platform_mat: Handle<StandardMaterial>,
    pub catwalk_mat: Handle<StandardMaterial>,
    pub ramp_mat: Handle<StandardMaterial>,
    pub pillar_mat: Handle<StandardMaterial>,
    pub railing_mat: Handle<StandardMaterial>,
    pub jump_pad_mat: Handle<StandardMaterial>,
    pub pinball_bumper_mat: Handle<StandardMaterial>,
    pub cryo_floor_mat: Handle<StandardMaterial>,
    pub cryo_ice_zone_mat: Handle<StandardMaterial>,
    pub reactor_floor_mat: Handle<StandardMaterial>,
    pub laser_beam_mat: Handle<StandardMaterial>,
    pub cryo_shockwave_mat: Handle<StandardMaterial>,
    pub portal_beacon_mat: Handle<StandardMaterial>,
    pub forge_beacon_mat: Handle<StandardMaterial>,
    pub cursed_shrine_mat: Handle<StandardMaterial>,
    // Elite Affix emissive aura materials
    pub affix_vampiric_mat: Handle<StandardMaterial>,
    pub affix_splitter_mat: Handle<StandardMaterial>,
    pub affix_magnetic_mat: Handle<StandardMaterial>,
    pub affix_juggernaut_mat: Handle<StandardMaterial>,
    pub affix_volatile_mat: Handle<StandardMaterial>,
    pub affix_phase_mat: Handle<StandardMaterial>,
    pub affix_armored_mat: Handle<StandardMaterial>,
    pub affix_frenzied_mat: Handle<StandardMaterial>,
    pub affix_shielded_mat: Handle<StandardMaterial>,
    pub affix_regenerating_mat: Handle<StandardMaterial>,
    pub affix_support_mat: Handle<StandardMaterial>,

    // VFX & Pickup Materials & Meshes
    pub hit_flash_mat: Handle<StandardMaterial>,
    pub elite_aura_mat: Handle<StandardMaterial>,
    pub brute_telegraph_mat: Handle<StandardMaterial>,
    pub spawn_portal_mat: Handle<StandardMaterial>,
    pub shockwave_mat: Handle<StandardMaterial>,
    pub overdrive_shockwave_mat: Handle<StandardMaterial>,
    pub explosion_shockwave_mat: Handle<StandardMaterial>,
    pub parry_shockwave_mat: Handle<StandardMaterial>,
    pub lootbox_shockwave_mat: Handle<StandardMaterial>,
    pub lootbox_beacon_mat: Handle<StandardMaterial>,
    pub tether_mat: Handle<StandardMaterial>,
    pub spark_mat: Handle<StandardMaterial>,
    pub xp_shard_mat: Handle<StandardMaterial>,
    pub health_shard_mat: Handle<StandardMaterial>,
    pub barrel_respawn_mat: Handle<StandardMaterial>,
    pub blood_mist_mat: Handle<StandardMaterial>,
    pub blood_spark_mat: Handle<StandardMaterial>,
    pub glory_glow_mat: Handle<StandardMaterial>,
    pub siphon_tether_mat: Handle<StandardMaterial>,
    pub mortar_telegraph_mat: Handle<StandardMaterial>,
    pub mortar_shell_mat: Handle<StandardMaterial>,
    pub shrine_glow_mat: Handle<StandardMaterial>,
    pub relic_gold_mat: Handle<StandardMaterial>,
    pub boss_shield_mat: Handle<StandardMaterial>,
    pub volt_lightning_mat: Handle<StandardMaterial>,

    pub shockwave_mesh: Handle<Mesh>,
    pub tether_mesh: Handle<Mesh>,
    pub spark_mesh: Handle<Mesh>,
    pub shard_mesh: Handle<Mesh>,
    pub aura_ring_mesh: Handle<Mesh>,
    pub beacon_beam_mesh: Handle<Mesh>,
    pub mortar_shell_mesh: Handle<Mesh>,
}

impl GameAssets {
    pub fn character_scene(&self, ch: CharacterId) -> Handle<WorldAsset> {
        match ch {
            CharacterId::Vanguard => self.gauntlets_scene.clone(),
            CharacterId::Reaper => self.reaper_scene.clone(),
            CharacterId::Volt => self.volt_scene.clone(),
            CharacterId::Colossus => self.colossus_scene.clone(),
            CharacterId::Bastion => self.bastion_scene.clone(),
            CharacterId::Vulcan => self.vulcan_scene.clone(),
        }
    }

    pub fn character_graph(&self, ch: CharacterId) -> Handle<AnimationGraph> {
        match ch {
            CharacterId::Vanguard => self.gauntlets_graph.clone(),
            CharacterId::Reaper => self.reaper_graph.clone(),
            CharacterId::Volt => self.volt_graph.clone(),
            CharacterId::Colossus => self.colossus_graph.clone(),
            CharacterId::Bastion => self.bastion_graph.clone(),
            CharacterId::Vulcan => self.vulcan_graph.clone(),
        }
    }

    pub fn character_clips(&self, ch: CharacterId) -> &GauntletClips {
        match ch {
            CharacterId::Vanguard => &self.gauntlets_clips,
            CharacterId::Reaper => &self.reaper_clips,
            CharacterId::Volt => &self.volt_clips,
            CharacterId::Colossus => &self.colossus_clips,
            CharacterId::Bastion => &self.bastion_clips,
            CharacterId::Vulcan => &self.vulcan_clips,
        }
    }

    pub fn viewmodel_scene(&self, ch: CharacterId, mod_id: GauntletModId) -> Handle<WorldAsset> {
        match mod_id {
            GauntletModId::Standard => self.character_scene(ch),
            GauntletModId::PilebunkerLances => self.mod_lances_scene.clone(),
            GauntletModId::GravityPalms => self.mod_gravity_scene.clone(),
            GauntletModId::ArcKnuckles => self.mod_arc_scene.clone(),
        }
    }

    pub fn viewmodel_graph(
        &self,
        ch: CharacterId,
        mod_id: GauntletModId,
    ) -> Handle<AnimationGraph> {
        match mod_id {
            GauntletModId::Standard => self.character_graph(ch),
            GauntletModId::PilebunkerLances => self.mod_lances_graph.clone(),
            GauntletModId::GravityPalms => self.mod_gravity_graph.clone(),
            GauntletModId::ArcKnuckles => self.mod_arc_graph.clone(),
        }
    }

    pub fn viewmodel_clips(&self, ch: CharacterId, mod_id: GauntletModId) -> &GauntletClips {
        match mod_id {
            GauntletModId::Standard => self.character_clips(ch),
            GauntletModId::PilebunkerLances => &self.mod_lances_clips,
            GauntletModId::GravityPalms => &self.mod_gravity_clips,
            GauntletModId::ArcKnuckles => &self.mod_arc_clips,
        }
    }

    pub fn authored_map(&self, archetype: ArenaArchetype) -> &AuthoredMapAssets {
        match archetype {
            ArenaArchetype::SunkenFoundry => &self.map_sunken_foundry,
            ArenaArchetype::TwinCraterYard => &self.map_twin_crater_yard,
            ArenaArchetype::SkybridgeCitadel => &self.map_skybridge_citadel,
            ArenaArchetype::PillarColosseum => &self.map_pillar_colosseum,
        }
    }

    pub fn enemy_rc_clips(&self, kind: crate::enemies::EnemyKind) -> &EnemyRcClips {
        use crate::enemies::EnemyKind;
        match kind {
            EnemyKind::Swarmer => &self.swarmer_clips.rc,
            EnemyKind::Brute => &self.brute_clips.rc,
            EnemyKind::VolatileOrb => &self.orb_clips.rc,
            EnemyKind::Stalker => &self.stalker_clips.rc,
            EnemyKind::Shieldbearer => &self.shieldbearer_clips.rc,
            EnemyKind::Bombardier => &self.mortar_clips.rc,
            EnemyKind::SiphonWeaver => &self.siphon_clips.rc,
            EnemyKind::Splitter => &self.splitter_clips.rc,
            EnemyKind::Phaser => &self.phaser_clips.rc,
            EnemyKind::IronWarden => &self.boss_warden_clips.rc,
            EnemyKind::RicochetOverlord => &self.boss_overlord_clips.rc,
            EnemyKind::CryoArchon => &self.boss_cryo_archon_clips.rc,
            EnemyKind::ApexColossus => &self.boss_apex_colossus_clips.rc,
        }
    }

    pub fn enemy_lod_mesh(&self, kind: crate::enemies::EnemyKind) -> Option<&EnemyLodMesh> {
        use crate::enemies::EnemyKind;
        match kind {
            EnemyKind::Swarmer => self.swarmer_lod_mesh.as_ref(),
            EnemyKind::Brute => self.brute_lod_mesh.as_ref(),
            EnemyKind::Stalker => self.stalker_lod_mesh.as_ref(),
            EnemyKind::Shieldbearer => self.shieldbearer_lod_mesh.as_ref(),
            _ => None,
        }
    }
}

/// Telemetry resource used for automated Gate 1 asset & animation verification.
#[derive(Resource, Reflect, Default, Debug)]
#[reflect(Resource)]
pub struct AssetAuditStats {
    pub glbs_expected: usize,
    pub glbs_loaded: usize,
    pub glbs_failed: usize,
    pub music_expected: usize,
    pub music_loaded: usize,
    pub music_failed: usize,
    pub sfx_expected: usize,
    pub sfx_loaded: usize,
    pub sfx_failed: usize,
    pub bound_animation_players: usize,
    pub unbound_animation_errors: usize,
    pub clip_fallback_warnings: usize,
    pub pin_clips_bound: usize,
    pub rc_clips_bound: usize,
    pub staged_exec_clips_bound: usize,
    pub pk_clips_bound: usize,
    pub authored_maps_loaded: usize,
    pub vertical_enabled: bool,
    pub vertical_maps_loaded: usize,
    pub vertical_lods_loaded: usize,
    pub contact_gauntlet_loaded: bool,
    pub all_assets_ready: bool,
}

/// Attached to any entity spawning a `WorldAssetRoot` that requires animation binding or render layer assignment.
#[derive(Component, Clone)]
pub struct RigAnimationBinding {
    pub graph: Option<Handle<AnimationGraph>>,
    pub initial_clip: Option<AnimationNodeIndex>,
    pub loop_initial: bool,
    pub render_layer: Option<usize>,
    pub disable_shadows: bool,
    /// Optional owner entity (e.g. parent Enemy, Lootbox, or PlayerViewmodel) that should receive `BoundAnimationPlayer`.
    pub owner_entity: Option<Entity>,
}

/// Cached direct handle to the spawned `AnimationPlayer` entity inside a GLTF hierarchy.
#[derive(Component, Debug, Clone, Copy)]
pub struct BoundAnimationPlayer {
    pub player_entity: Entity,
    pub current_clip: Option<AnimationNodeIndex>,
}

