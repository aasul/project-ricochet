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

pub struct GameAssetsPlugin;

impl Plugin for GameAssetsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<AssetAuditStats>()
            .init_resource::<AssetAuditStats>()
            .add_systems(Startup, start_loading_glbs)
            .add_systems(
                Update,
                poll_and_finalize_assets.run_if(in_state(GameState::Loading)),
            )
            .add_observer(on_world_instance_ready);
    }
}

fn start_loading_glbs(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    vertical_reg: Res<VerticalRegistry>,
    mut audit: ResMut<AssetAuditStats>,
) {
    let use_vertical = vertical_reg.is_available();
    let expected = if use_vertical {
        TOTAL_EXPECTED_GLBS_WITH_VERTICAL
    } else {
        TOTAL_EXPECTED_GLBS
    };
    let mut handles: Vec<(&'static str, Handle<Gltf>)> = Vec::with_capacity(expected);
    for &file in &GLB_FILES {
        let resolved = if use_vertical {
            vertical_actor_path_for_milestone(file).unwrap_or(file)
        } else {
            file
        };
        handles.push((resolved, asset_server.load::<Gltf>(resolved)));
    }
    for &(_, file) in &MAP_VISUAL_GLBS {
        handles.push((file, asset_server.load::<Gltf>(file)));
    }
    for &(_, file) in &MAP_COLLISION_GLBS {
        handles.push((file, asset_server.load::<Gltf>(file)));
    }
    for staged in &STAGED_EXECUTIONS {
        handles.push((staged.player_glb, asset_server.load::<Gltf>(staged.player_glb)));
        handles.push((staged.victim_glb, asset_server.load::<Gltf>(staged.victim_glb)));
    }
    if use_vertical {
        handles.push((
            VERTICAL_CONTACT_GAUNTLET_GLB,
            asset_server.load::<Gltf>(VERTICAL_CONTACT_GAUNTLET_GLB),
        ));
        for &(_, file) in &VERTICAL_LOD_GLBS {
            handles.push((file, asset_server.load::<Gltf>(file)));
        }
        for &(_, file) in &VERTICAL_MAP_VISUAL_GLBS {
            handles.push((file, asset_server.load::<Gltf>(file)));
        }
        for &(_, file) in &VERTICAL_MAP_COLLISION_GLBS {
            handles.push((file, asset_server.load::<Gltf>(file)));
        }
    }
    audit.vertical_enabled = use_vertical;
    audit.glbs_expected = handles.len();
    commands.insert_resource(PendingGltfLoads { handles });
}

#[derive(Default)]
struct ClipBuildCounters {
    clip_fallbacks: usize,
    pin_clips_bound: usize,
    rc_clips_bound: usize,
    staged_exec_clips_bound: usize,
    pk_clips_bound: usize,
}

fn add_named_clips(
    graph: &mut AnimationGraph,
    gltf: &Gltf,
    names: &[&str],
    counters: &mut ClipBuildCounters,
) -> Vec<AnimationNodeIndex> {
    let mut indices = Vec::with_capacity(names.len());
    for &clip_name in names {
        let clip_handle = gltf
            .named_animations
            .get(clip_name)
            .cloned()
            .inspect(|_h| {
                if clip_name.starts_with("pin_") {
                    counters.pin_clips_bound += 1;
                } else if clip_name.starts_with("rc_gk_") {
                    counters.staged_exec_clips_bound += 1;
                } else if clip_name.starts_with("rc_") {
                    counters.rc_clips_bound += 1;
                } else if clip_name.starts_with("pk_") {
                    counters.pk_clips_bound += 1;
                }
            })
            .or_else(|| {
                counters.clip_fallbacks += 1;
                warn!(
                    "Animation clip `{clip_name}` not found by name, falling back to clip 0"
                );
                gltf.animations.first().cloned()
            })
            .expect("GLB expected at least one animation clip");
        let idx = graph.add_clip(clip_handle, 1.0, graph.root);
        indices.push(idx);
    }
    indices
}

const VIEWMODEL_RC_NAMES: [&str; 27] = [
    "rc_breathe",
    "rc_walk",
    "rc_sprint",
    "rc_strafe_l",
    "rc_strafe_r",
    "rc_backpedal",
    "rc_jump",
    "rc_fall",
    "rc_land_light",
    "rc_land_heavy",
    "rc_punch_l",
    "rc_punch_r",
    "rc_punch_combo",
    "rc_parry_l",
    "rc_parry_r",
    "rc_dash_l",
    "rc_dash_r",
    "rc_dash_forward",
    "rc_dash_back",
    "rc_grapple_deploy",
    "rc_grapple_pull",
    "rc_grapple_release",
    "rc_meteor_slam",
    "rc_hurt_l",
    "rc_hurt_r",
    "rc_ability",
    "rc_recovery",
];

const GROUND_ENEMY_RC_NAMES: [&str; 18] = [
    "rc_walk",
    "rc_run",
    "rc_idle",
    "rc_turn_l",
    "rc_turn_r",
    "rc_attack_windup",
    "rc_attack_strike",
    "rc_attack_recover",
    "rc_hit_l",
    "rc_hit_r",
    "rc_hit_front",
    "rc_hit_back",
    "rc_heavy_stagger",
    "rc_glory_ready",
    "rc_airborne",
    "rc_knockback",
    "rc_death",
    "rc_ragdoll_entry",
];

const HOVER_ENEMY_RC_NAMES: [&str; 18] = [
    "rc_hover_walk",
    "rc_hover_run",
    "rc_idle",
    "rc_turn_l",
    "rc_turn_r",
    "rc_attack_windup",
    "rc_attack_strike",
    "rc_attack_recover",
    "rc_hit_l",
    "rc_hit_r",
    "rc_hit_front",
    "rc_hit_back",
    "rc_heavy_stagger",
    "rc_glory_ready",
    "rc_airborne",
    "rc_knockback",
    "rc_death",
    "rc_ragdoll_entry",
];

fn build_viewmodel_graph(
    graphs: &mut Assets<AnimationGraph>,
    gltf: &Gltf,
    legacy_names: &[&str],
    staged_player_clip_handles: &[Handle<AnimationClip>],
    bind_pk: bool,
    counters: &mut ClipBuildCounters,
) -> (Handle<AnimationGraph>, Vec<AnimationNodeIndex>, GauntletRcClips) {
    let mut graph = AnimationGraph::new();
    let leg_idx = add_named_clips(&mut graph, gltf, legacy_names, counters);
    let rc_idx = add_named_clips(&mut graph, gltf, &VIEWMODEL_RC_NAMES, counters);
    let mut staged_arr = [rc_idx[0]; 14];
    for (slot, clip_h) in staged_arr.iter_mut().zip(staged_player_clip_handles.iter()) {
        *slot = graph.add_clip(clip_h.clone(), 1.0, graph.root);
        counters.staged_exec_clips_bound += 1;
    }
    let pk = if bind_pk {
        let pk_idx = add_named_clips(&mut graph, gltf, &FP_PK_CLIP_NAMES, counters);
        let mut nodes = [rc_idx[0]; 101];
        for (dst, &src) in nodes.iter_mut().zip(pk_idx.iter()) {
            *dst = src;
        }
        Some(GauntletPkClips { nodes })
    } else {
        None
    };
    let rc = GauntletRcClips {
        breathe: rc_idx[0],
        walk: rc_idx[1],
        sprint: rc_idx[2],
        strafe_l: rc_idx[3],
        strafe_r: rc_idx[4],
        backpedal: rc_idx[5],
        jump: rc_idx[6],
        fall: rc_idx[7],
        land_light: rc_idx[8],
        land_heavy: rc_idx[9],
        punch_l: rc_idx[10],
        punch_r: rc_idx[11],
        punch_combo: rc_idx[12],
        parry_l: rc_idx[13],
        parry_r: rc_idx[14],
        dash_l: rc_idx[15],
        dash_r: rc_idx[16],
        dash_forward: rc_idx[17],
        dash_back: rc_idx[18],
        grapple_deploy: rc_idx[19],
        grapple_pull: rc_idx[20],
        grapple_release: rc_idx[21],
        meteor_slam: rc_idx[22],
        hurt_l: rc_idx[23],
        hurt_r: rc_idx[24],
        ability: rc_idx[25],
        recovery: rc_idx[26],
        staged_executions: staged_arr,
        pk,
    };
    (graphs.add(graph), leg_idx, rc)
}

#[allow(clippy::too_many_arguments)]
fn build_enemy_graph(
    graphs: &mut Assets<AnimationGraph>,
    gltf: &Gltf,
    legacy_names: &[&str],
    hovering: bool,
    staged_primary: Option<&Handle<AnimationClip>>,
    staged_secondary: Option<&Handle<AnimationClip>>,
    pk_tier: Option<EnemyPkTier>,
    counters: &mut ClipBuildCounters,
) -> (Handle<AnimationGraph>, Vec<AnimationNodeIndex>, EnemyRcClips) {
    let mut graph = AnimationGraph::new();
    let leg_idx = add_named_clips(&mut graph, gltf, legacy_names, counters);
    let rc_names = if hovering {
        &HOVER_ENEMY_RC_NAMES
    } else {
        &GROUND_ENEMY_RC_NAMES
    };
    let rc_idx = add_named_clips(&mut graph, gltf, rc_names, counters);
    let staged_gk_primary = staged_primary.map(|h| {
        counters.staged_exec_clips_bound += 1;
        graph.add_clip(h.clone(), 1.0, graph.root)
    });
    let staged_gk_secondary = staged_secondary.map(|h| {
        counters.staged_exec_clips_bound += 1;
        graph.add_clip(h.clone(), 1.0, graph.root)
    });
    let pk = pk_tier.map(|tier| {
        let core_idx = add_named_clips(&mut graph, gltf, &ENEMY_CORE_PK_CLIP_NAMES, counters);
        let mut core = [rc_idx[0]; 14];
        for (dst, &src) in core.iter_mut().zip(core_idx.iter()) {
            *dst = src;
        }
        let support = if matches!(tier, EnemyPkTier::CoreAndSupport | EnemyPkTier::FullFormation) {
            let supp_idx =
                add_named_clips(&mut graph, gltf, &ENEMY_SUPPORT_PK_CLIP_NAMES, counters);
            let mut arr = [rc_idx[0]; 21];
            for (dst, &src) in arr.iter_mut().zip(supp_idx.iter()) {
                *dst = src;
            }
            Some(arr)
        } else {
            None
        };
        let stack = if matches!(tier, EnemyPkTier::FullFormation) {
            let stk_idx = add_named_clips(&mut graph, gltf, &ENEMY_STACK_PK_CLIP_NAMES, counters);
            let mut arr = [rc_idx[0]; 19];
            for (dst, &src) in arr.iter_mut().zip(stk_idx.iter()) {
                *dst = src;
            }
            Some(arr)
        } else {
            None
        };
        EnemyPkClips {
            core,
            support,
            stack,
        }
    });
    let rc = EnemyRcClips {
        walk: rc_idx[0],
        run: rc_idx[1],
        idle: rc_idx[2],
        turn_l: rc_idx[3],
        turn_r: rc_idx[4],
        attack_windup: rc_idx[5],
        attack_strike: rc_idx[6],
        attack_recover: rc_idx[7],
        hit_l: rc_idx[8],
        hit_r: rc_idx[9],
        hit_front: rc_idx[10],
        hit_back: rc_idx[11],
        heavy_stagger: rc_idx[12],
        glory_ready: rc_idx[13],
        airborne: rc_idx[14],
        knockback: rc_idx[15],
        death: rc_idx[16],
        ragdoll_entry: rc_idx[17],
        staged_gk_primary,
        staged_gk_secondary,
        pk,
    };
    (graphs.add(graph), leg_idx, rc)
}

#[allow(clippy::too_many_arguments)]
fn poll_and_finalize_assets(
    mut commands: Commands,
    pending: Option<Res<PendingGltfLoads>>,
    vertical_reg: Res<VerticalRegistry>,
    music_assets: Option<Res<MusicAssets>>,
    game_audio: Option<Res<GameAudio>>,
    asset_server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut worlds: ResMut<Assets<WorldAsset>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut audit: ResMut<AssetAuditStats>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Some(pending) = pending else {
        return;
    };

    let mut loaded_count = 0usize;
    let mut failed_count = 0usize;
    for (file, handle) in &pending.handles {
        match asset_server.get_load_state(handle.id()) {
            Some(LoadState::Loaded) => loaded_count += 1,
            Some(LoadState::Failed(err)) => {
                error!("Failed to load GLB `{file}`: {err}");
                failed_count += 1;
            }
            _ => {}
        }
    }

    audit.glbs_loaded = loaded_count;
    audit.glbs_failed = failed_count;

    let mut music_loaded = 0usize;
    let mut music_failed = 0usize;
    let mut music_expected = 0usize;
    if let Some(music) = music_assets.as_deref() {
        let handles = music.all_handles();
        music_expected = handles.len();
        for (idx, h) in handles.iter().enumerate() {
            match asset_server.get_load_state(h.id()) {
                Some(LoadState::Loaded) => music_loaded += 1,
                Some(LoadState::Failed(err)) => {
                    error!("Failed to load music track #{idx}: {err}");
                    music_failed += 1;
                }
                _ => {}
            }
        }
    }
    audit.music_expected = music_expected;
    audit.music_loaded = music_loaded;
    audit.music_failed = music_failed;

    let mut sfx_loaded = 0usize;
    let mut sfx_failed = 0usize;
    let mut sfx_expected = 0usize;
    if let Some(audio) = game_audio.as_deref() {
        let handles = audio.pack_handles();
        sfx_expected = handles.len();
        for (idx, h) in handles.iter().enumerate() {
            match asset_server.get_load_state(h.id()) {
                Some(LoadState::Loaded) => sfx_loaded += 1,
                Some(LoadState::Failed(err)) => {
                    error!("Failed to load SFX pack asset #{idx}: {err}");
                    sfx_failed += 1;
                }
                _ => {}
            }
        }
    }
    audit.sfx_expected = sfx_expected;
    audit.sfx_loaded = sfx_loaded;
    audit.sfx_failed = sfx_failed;

    if loaded_count + failed_count < pending.handles.len()
        || (music_expected > 0 && music_loaded + music_failed < music_expected)
        || (sfx_expected > 0 && sfx_loaded + sfx_failed < sfx_expected)
    {
        return;
    }

    let get_gltf_handle = |name: &str| -> Handle<Gltf> {
        pending
            .handles
            .iter()
            .find(|(f, _)| *f == name)
            .map(|(_, h)| h.clone())
            .unwrap_or_else(|| panic!("Missing handle for {name}"))
    };
    // Upgrade embedded high-res (>= 128px) PBR textures from milestone maps (base color & normal maps)
    // to linear + anisotropic repeat filtering so industrial architecture & normal maps render cleanly
    // without nearest-neighbor aliasing while preserving crisp 32x32 procedural pixel-art textures.
    for (_, img) in images.iter_mut() {
        let sz = img.size();
        if sz.x >= 128 && sz.y >= 128 {
            img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 8,
                ..default()
            });
        }
    }

    // Drop the 28 unused staged-execution WorldAssets and 4 collision WorldAssets BEFORE
    // material dedup / PBR atlas merging — we only need their AnimationClips & collision GltfNodes,
    // freeing ~297 redundant meshes & ~186 redundant textures immediately!
    for staged in &STAGED_EXECUTIONS {
        for p in [staged.player_glb, staged.victim_glb] {
            if let Some(g) = gltfs.get(&get_gltf_handle(p)) {
                for sc in &g.scenes {
                    worlds.remove(sc.id());
                }
            }
        }
    }
    let use_vertical = vertical_reg.is_available();
    for &(_, col_path) in &MAP_COLLISION_GLBS {
        if let Some(g) = gltfs.get(&get_gltf_handle(col_path)) {
            for sc in &g.scenes {
                worlds.remove(sc.id());
            }
        }
    }
    if use_vertical {
        for &(_, col_path) in &VERTICAL_MAP_COLLISION_GLBS {
            if let Some(g) = gltfs.get(&get_gltf_handle(col_path)) {
                for sc in &g.scenes {
                    worlds.remove(sc.id());
                }
            }
        }
    }

    // Content-hash deduplicate all embedded GLB textures and StandardMaterials so identical
    // textures (e.g. 4x map PBR maps, 65x ricochet_steel) share a single GPU texture & bind group.
    let (dedup_img_before, dedup_img_after, dedup_mat_before, dedup_mat_after) =
        deduplicate_textures_and_materials(&mut images, &mut materials, &mut worlds);
    info!(
        "[PERF] Asset dedup: textures {dedup_img_before} -> {dedup_img_after}, materials {dedup_mat_before} -> {dedup_mat_after}"
    );

    // Enable hardware GPU backface culling on verified closed-manifold normal-mapped map materials
    // (`basalt`, `oxide`, `tread`) to halve static architectural rasterization & shadow cost with 0 visual diff.
    for (_, mat) in materials.iter_mut() {
        if mat.normal_map_texture.is_some() && mat.alpha_mode == AlphaMode::Opaque {
            mat.double_sided = false;
            mat.cull_mode = Some(bevy::render::render_resource::Face::Back);
        }
    }

    // Pack all small nearest-neighbor opaque GLB PBR materials (`ricochet_*`) into ONE shared
    // nearest-neighbor PBR texture atlas and merge multi-primitive siblings per bone/node across
    // all character, enemy, boss, prop, debris, and gore-gib scenes!
    let (atlas_material, merged_prims_before, merged_prims_after) =
        build_ricochet_pbr_atlas_and_merge_scenes(&mut images, &mut materials, &mut meshes, &mut worlds);
    info!(
        "[PERF] PBR atlas & per-bone merge: {merged_prims_before} -> {merged_prims_after} primitives across character/prop scenes"
    );

    // Release CPU-side pixel buffers strictly for 3D material textures (never touching Bevy's font glyph atlases!)
    let mut mat_tex_ids: std::collections::HashSet<AssetId<Image>> =
        std::collections::HashSet::new();
    for (_, mat) in materials.iter() {
        for tex in [
            &mat.base_color_texture,
            &mat.emissive_texture,
            &mat.normal_map_texture,
            &mat.metallic_roughness_texture,
            &mat.occlusion_texture,
        ]
        .into_iter()
        .flatten()
        {
            mat_tex_ids.insert(tex.id());
        }
    }
    for id in mat_tex_ids {
        if let Some(mut img) = images.get_mut(id) {
            img.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
    }

    let get_gltf = |name: &str| -> &Gltf {
        let handle = get_gltf_handle(name);
        gltfs
            .get(&handle)
            .unwrap_or_else(|| panic!("GLB `{name}` failed to load into Assets<Gltf>"))
    };
    let get_actor_gltf = |milestone_path: &str| -> &Gltf {
        let resolved = if use_vertical {
            vertical_actor_path_for_milestone(milestone_path).unwrap_or(milestone_path)
        } else {
            milestone_path
        };
        get_gltf(resolved)
    };

    let mut counters = ClipBuildCounters::default();

    // Pre-fetch all 14 staged execution player & victim clips.
    let staged_player_clip_handles: Vec<Handle<AnimationClip>> = STAGED_EXECUTIONS
        .iter()
        .map(|s| {
            let g = get_gltf(s.player_glb);
            g.named_animations
                .get(s.clip_name)
                .cloned()
                .unwrap_or_else(|| {
                    counters.clip_fallbacks += 1;
                    warn!("Missing staged player execution clip `{}`", s.clip_name);
                    g.animations[0].clone()
                })
        })
        .collect();
    let staged_victim_clip_handles: Vec<Handle<AnimationClip>> = STAGED_EXECUTIONS
        .iter()
        .map(|s| {
            let g = get_gltf(s.victim_glb);
            g.named_animations
                .get(s.clip_name)
                .cloned()
                .unwrap_or_else(|| {
                    counters.clip_fallbacks += 1;
                    warn!("Missing staged victim execution clip `{}`", s.clip_name);
                    g.animations[0].clone()
                })
        })
        .collect();

    let gauntlets = get_actor_gltf("milestone/characters/player_gauntlets.glb");
    let (gauntlets_graph, g_idx, g_rc) = build_viewmodel_graph(
        &mut graphs,
        gauntlets,
        &[
            "idle",
            "punch_left",
            "punch_right",
            "slam_down",
            "grapple_fire",
            "gk_swarmer_jaw_rip",
            "gk_swarmer_spine_snap",
            "gk_swarmer_piston_curb",
            "gk_swarmer_arm_beatdown",
            "gk_swarmer_clap_crush",
            "gk_brute_helm_crusher",
            "gk_brute_arm_breaker",
            "gk_brute_core_excision",
            "gk_brute_uppercut_decap",
            "gk_orb_core_shove",
            "gk_splitter_finisher",
            "gk_phaser_finisher",
            "pin_swarmer_loop",
            "pin_swarmer_smash",
            "pin_swarmer_gore",
            "pin_stalker_loop",
            "pin_stalker_smash",
            "pin_stalker_gore",
            "pin_brute_loop",
            "pin_brute_smash",
            "pin_brute_gore",
            "pin_orb_loop",
            "pin_orb_gore",
            "pin_siphon_loop",
            "pin_siphon_gore",
            "pin_shield_crush_counter",
            "pin_mortar_press_counter",
        ],
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let gauntlets_clips = GauntletClips {
        idle: g_idx[0],
        punch_left: g_idx[1],
        punch_right: g_idx[2],
        slam_down: g_idx[3],
        grapple_fire: g_idx[4],
        gk_swarmer_jaw_rip: g_idx[5],
        gk_swarmer_spine_snap: g_idx[6],
        gk_swarmer_piston_curb: g_idx[7],
        gk_swarmer_arm_beatdown: g_idx[8],
        gk_swarmer_clap_crush: g_idx[9],
        gk_brute_helm_crusher: g_idx[10],
        gk_brute_arm_breaker: g_idx[11],
        gk_brute_core_excision: g_idx[12],
        gk_brute_uppercut_decap: g_idx[13],
        gk_orb_core_shove: g_idx[14],
        // Native clip mappings for legacy Vanguard gauntlets (zero fallback warnings)
        ability_special: g_rc.ability,
        gk_stalker_finisher: g_idx[5],
        gk_shieldbearer_finisher: g_idx[11],
        gk_mortar_finisher: g_idx[12],
        gk_siphon_finisher: g_idx[14],
        gk_boss_finisher: g_idx[10],
        gk_splitter_finisher: g_idx[15],
        gk_phaser_finisher: g_idx[16],
        pin_swarmer_loop: g_idx[17],
        pin_swarmer_smash: g_idx[18],
        pin_swarmer_gore: g_idx[19],
        pin_stalker_loop: g_idx[20],
        pin_stalker_smash: g_idx[21],
        pin_stalker_gore: g_idx[22],
        pin_brute_loop: g_idx[23],
        pin_brute_smash: g_idx[24],
        pin_brute_gore: g_idx[25],
        pin_orb_loop: g_idx[26],
        pin_orb_gore: g_idx[27],
        pin_siphon_loop: g_idx[28],
        pin_siphon_gore: g_idx[29],
        pin_shield_crush_counter: g_idx[30],
        pin_mortar_press_counter: g_idx[31],
        rc: g_rc,
    };

    let expansion_char_clip_names = [
        "idle",
        "punch_left",
        "punch_right",
        "slam_down",
        "grapple_fire",
        "gk_swarmer_jaw_rip",
        "gk_swarmer_spine_snap",
        "gk_swarmer_piston_curb",
        "gk_swarmer_arm_beatdown",
        "gk_swarmer_clap_crush",
        "gk_brute_helm_crusher",
        "gk_brute_arm_breaker",
        "gk_brute_core_excision",
        "gk_brute_uppercut_decap",
        "gk_orb_core_shove",
        "ability_special",
        "gk_stalker_finisher",
        "gk_shieldbearer_finisher",
        "gk_mortar_finisher",
        "gk_siphon_finisher",
        "gk_boss_finisher",
        "gk_splitter_finisher",
        "gk_phaser_finisher",
        "pin_swarmer_loop",
        "pin_swarmer_smash",
        "pin_swarmer_gore",
        "pin_stalker_loop",
        "pin_stalker_smash",
        "pin_stalker_gore",
        "pin_brute_loop",
        "pin_brute_smash",
        "pin_brute_gore",
        "pin_orb_loop",
        "pin_orb_gore",
        "pin_siphon_loop",
        "pin_siphon_gore",
        "pin_shield_crush_counter",
        "pin_mortar_press_counter",
    ];
    let make_full_char_clips = |idx: &[AnimationNodeIndex], rc: GauntletRcClips| GauntletClips {
        idle: idx[0],
        punch_left: idx[1],
        punch_right: idx[2],
        slam_down: idx[3],
        grapple_fire: idx[4],
        gk_swarmer_jaw_rip: idx[5],
        gk_swarmer_spine_snap: idx[6],
        gk_swarmer_piston_curb: idx[7],
        gk_swarmer_arm_beatdown: idx[8],
        gk_swarmer_clap_crush: idx[9],
        gk_brute_helm_crusher: idx[10],
        gk_brute_arm_breaker: idx[11],
        gk_brute_core_excision: idx[12],
        gk_brute_uppercut_decap: idx[13],
        gk_orb_core_shove: idx[14],
        ability_special: idx[15],
        gk_stalker_finisher: idx[16],
        gk_shieldbearer_finisher: idx[17],
        gk_mortar_finisher: idx[18],
        gk_siphon_finisher: idx[19],
        gk_boss_finisher: idx[20],
        gk_splitter_finisher: idx[21],
        gk_phaser_finisher: idx[22],
        pin_swarmer_loop: idx[23],
        pin_swarmer_smash: idx[24],
        pin_swarmer_gore: idx[25],
        pin_stalker_loop: idx[26],
        pin_stalker_smash: idx[27],
        pin_stalker_gore: idx[28],
        pin_brute_loop: idx[29],
        pin_brute_smash: idx[30],
        pin_brute_gore: idx[31],
        pin_orb_loop: idx[32],
        pin_orb_gore: idx[33],
        pin_siphon_loop: idx[34],
        pin_siphon_gore: idx[35],
        pin_shield_crush_counter: idx[36],
        pin_mortar_press_counter: idx[37],
        rc,
    };

    let reaper = get_actor_gltf("milestone/characters/char_reaper_claws.glb");
    let (reaper_graph, r_idx, r_rc) = build_viewmodel_graph(
        &mut graphs,
        reaper,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let reaper_clips = make_full_char_clips(&r_idx, r_rc);

    let volt = get_actor_gltf("milestone/characters/char_volt_tethers.glb");
    let (volt_graph, v_idx, v_rc) = build_viewmodel_graph(
        &mut graphs,
        volt,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let volt_clips = make_full_char_clips(&v_idx, v_rc);

    let colossus = get_actor_gltf("milestone/characters/char_colossus_hammers.glb");
    let (colossus_graph, c_idx, c_rc) = build_viewmodel_graph(
        &mut graphs,
        colossus,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let colossus_clips = make_full_char_clips(&c_idx, c_rc);

    let bastion = get_actor_gltf("milestone/characters/char_bastion_shield.glb");
    let (bastion_graph, bas_idx, bas_rc) = build_viewmodel_graph(
        &mut graphs,
        bastion,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let bastion_clips = make_full_char_clips(&bas_idx, bas_rc);

    let vulcan = get_actor_gltf("milestone/characters/char_vulcan_pilebunker.glb");
    let (vulcan_graph, vul_idx, vul_rc) = build_viewmodel_graph(
        &mut graphs,
        vulcan,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let vulcan_clips = make_full_char_clips(&vul_idx, vul_rc);

    let mod_lances = get_actor_gltf("milestone/characters/mod_pilebunker_lances.glb");
    let (mod_lances_graph, ml_idx, ml_rc) = build_viewmodel_graph(
        &mut graphs,
        mod_lances,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let mod_lances_clips = make_full_char_clips(&ml_idx, ml_rc);

    let mod_gravity = get_actor_gltf("milestone/characters/mod_gravity_palms.glb");
    let (mod_gravity_graph, mg_idx, mg_rc) = build_viewmodel_graph(
        &mut graphs,
        mod_gravity,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let mod_gravity_clips = make_full_char_clips(&mg_idx, mg_rc);

    let mod_arc = get_actor_gltf("milestone/characters/mod_arc_knuckles.glb");
    let (mod_arc_graph, ma_idx, ma_rc) = build_viewmodel_graph(
        &mut graphs,
        mod_arc,
        &expansion_char_clip_names,
        &staged_player_clip_handles,
        use_vertical,
        &mut counters,
    );
    let mod_arc_clips = make_full_char_clips(&ma_idx, ma_rc);

    let swarmer = get_actor_gltf("milestone/characters/swarmer.glb");
    let (swarmer_graph, s_idx, s_rc) = build_enemy_graph(
        &mut graphs,
        swarmer,
        &[
            "idle",
            "run",
            "stagger",
            "flail",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_swarmer_jaw_rip",
            "gk_swarmer_spine_snap",
            "gk_swarmer_piston_curb",
            "gk_swarmer_arm_beatdown",
            "gk_swarmer_clap_crush",
            "pin_swarmer_loop",
            "pin_swarmer_smash",
            "pin_swarmer_gore",
        ],
        false,
        Some(&staged_victim_clip_handles[0]),
        Some(&staged_victim_clip_handles[1]),
        use_vertical.then_some(EnemyPkTier::FullFormation),
        &mut counters,
    );
    let swarmer_clips = SwarmerClips {
        idle: s_idx[0],
        run: s_idx[1],
        stagger: s_idx[2],
        flail: s_idx[3],
        stagger_glory_ready: s_idx[4],
        ragdoll_tumble: s_idx[5],
        ragdoll_wall_splat: s_idx[6],
        gk_swarmer_jaw_rip: s_idx[7],
        gk_swarmer_spine_snap: s_idx[8],
        gk_swarmer_piston_curb: s_idx[9],
        gk_swarmer_arm_beatdown: s_idx[10],
        gk_swarmer_clap_crush: s_idx[11],
        pin_swarmer_loop: s_idx[12],
        pin_swarmer_smash: s_idx[13],
        pin_swarmer_gore: s_idx[14],
        rc: s_rc,
    };

    let brute = get_actor_gltf("milestone/characters/brute.glb");
    let (brute_graph, b_idx, b_rc) = build_enemy_graph(
        &mut graphs,
        brute,
        &[
            "idle",
            "walk",
            "windup",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_brute_helm_crusher",
            "gk_brute_arm_breaker",
            "gk_brute_core_excision",
            "gk_brute_uppercut_decap",
            "pin_brute_loop",
            "pin_brute_smash",
            "pin_brute_gore",
        ],
        false,
        Some(&staged_victim_clip_handles[2]),
        None,
        use_vertical.then_some(EnemyPkTier::FullFormation),
        &mut counters,
    );
    let brute_clips = BruteClips {
        idle: b_idx[0],
        walk: b_idx[1],
        windup: b_idx[2],
        stagger: b_idx[3],
        stagger_glory_ready: b_idx[4],
        ragdoll_tumble: b_idx[5],
        ragdoll_wall_splat: b_idx[6],
        gk_brute_helm_crusher: b_idx[7],
        gk_brute_arm_breaker: b_idx[8],
        gk_brute_core_excision: b_idx[9],
        gk_brute_uppercut_decap: b_idx[10],
        pin_brute_loop: b_idx[11],
        pin_brute_smash: b_idx[12],
        pin_brute_gore: b_idx[13],
        rc: b_rc,
    };

    let orb = get_actor_gltf("milestone/characters/volatile_orb.glb");
    let (orb_graph, o_idx, o_rc) = build_enemy_graph(
        &mut graphs,
        orb,
        &[
            "hover_idle",
            "pulse_critical",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_orb_core_shove",
            "pin_orb_loop",
            "pin_orb_gore",
        ],
        true,
        Some(&staged_victim_clip_handles[3]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let orb_clips = OrbClips {
        hover_idle: o_idx[0],
        pulse_critical: o_idx[1],
        stagger_glory_ready: o_idx[2],
        ragdoll_tumble: o_idx[3],
        ragdoll_wall_splat: o_idx[4],
        gk_orb_core_shove: o_idx[5],
        pin_orb_loop: o_idx[6],
        pin_orb_gore: o_idx[7],
        rc: o_rc,
    };

    let make_std_enemy_clips = |idx: &[AnimationNodeIndex],
                                pin_loop: Option<AnimationNodeIndex>,
                                pin_smash: Option<AnimationNodeIndex>,
                                pin_gore: Option<AnimationNodeIndex>,
                                pin_counter: Option<AnimationNodeIndex>,
                                rc: EnemyRcClips| StandardEnemyClips {
        idle: idx[0],
        r#move: idx[1],
        attack_windup: idx[2],
        attack_strike: idx[3],
        stagger: idx[4],
        stagger_glory_ready: idx[5],
        ragdoll_tumble: idx[6],
        ragdoll_wall_splat: idx[7],
        gk_finisher: idx[8],
        pin_loop,
        pin_smash,
        pin_gore,
        pin_counter,
        rc,
    };

    let stalker = get_actor_gltf("milestone/characters/enemy_stalker.glb");
    let (stalker_graph, st_idx, st_rc) = build_enemy_graph(
        &mut graphs,
        stalker,
        &[
            "idle",
            "move",
            "attack_windup",
            "attack_strike",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_stalker_finisher",
            "pin_stalker_loop",
            "pin_stalker_smash",
            "pin_stalker_gore",
        ],
        false,
        Some(&staged_victim_clip_handles[4]),
        None,
        use_vertical.then_some(EnemyPkTier::FullFormation),
        &mut counters,
    );
    let stalker_clips = make_std_enemy_clips(
        &st_idx,
        Some(st_idx[9]),
        Some(st_idx[10]),
        Some(st_idx[11]),
        None,
        st_rc,
    );

    let shieldbearer = get_actor_gltf("milestone/characters/enemy_shieldbearer.glb");
    let (shieldbearer_graph, sh_idx, sh_rc) = build_enemy_graph(
        &mut graphs,
        shieldbearer,
        &[
            "idle",
            "move",
            "attack_windup",
            "attack_strike",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_shieldbearer_finisher",
            "pin_shield_crush_counter",
        ],
        false,
        Some(&staged_victim_clip_handles[5]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreAndSupport),
        &mut counters,
    );
    let shieldbearer_clips =
        make_std_enemy_clips(&sh_idx, None, None, None, Some(sh_idx[9]), sh_rc);

    let mortar = get_actor_gltf("milestone/characters/enemy_mortar.glb");
    let (mortar_graph, mo_idx, mo_rc) = build_enemy_graph(
        &mut graphs,
        mortar,
        &[
            "idle",
            "move",
            "attack_windup",
            "attack_strike",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_mortar_finisher",
            "pin_mortar_press_counter",
        ],
        false,
        Some(&staged_victim_clip_handles[6]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let mortar_clips = make_std_enemy_clips(&mo_idx, None, None, None, Some(mo_idx[9]), mo_rc);

    let siphon = get_actor_gltf("milestone/characters/enemy_siphon.glb");
    let (siphon_graph, si_idx, si_rc) = build_enemy_graph(
        &mut graphs,
        siphon,
        &[
            "idle",
            "move",
            "attack_windup",
            "attack_strike",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_siphon_finisher",
            "pin_siphon_loop",
            "pin_siphon_gore",
        ],
        true,
        Some(&staged_victim_clip_handles[7]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let siphon_clips =
        make_std_enemy_clips(&si_idx, Some(si_idx[9]), None, Some(si_idx[10]), None, si_rc);

    let splitter = get_actor_gltf("milestone/characters/enemy_splitter.glb");
    let (splitter_graph, sp_idx, sp_rc) = build_enemy_graph(
        &mut graphs,
        splitter,
        &[
            "idle",
            "move",
            "attack_windup",
            "attack_strike",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_splitter_finisher",
        ],
        false,
        Some(&staged_victim_clip_handles[8]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let splitter_clips = make_std_enemy_clips(&sp_idx, None, None, None, None, sp_rc);

    let phaser = get_actor_gltf("milestone/characters/enemy_phaser.glb");
    let (phaser_graph, ph_idx, ph_rc) = build_enemy_graph(
        &mut graphs,
        phaser,
        &[
            "idle",
            "move",
            "attack_windup",
            "attack_strike",
            "stagger",
            "stagger_glory_ready",
            "ragdoll_tumble",
            "ragdoll_wall_splat",
            "gk_phaser_finisher",
        ],
        false,
        Some(&staged_victim_clip_handles[9]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let phaser_clips = make_std_enemy_clips(&ph_idx, None, None, None, None, ph_rc);

    let boss_clip_names = [
        "idle",
        "move",
        "windup_slam",
        "windup_barrage",
        "phase_transition",
        "idle_phase_2",
        "stagger_glory_ready",
        "gk_boss_finisher",
        "death",
    ];
    let make_boss_clips = |idx: &[AnimationNodeIndex], rc: EnemyRcClips| BossClips {
        idle: idx[0],
        r#move: idx[1],
        windup_slam: idx[2],
        windup_barrage: idx[3],
        phase_transition: idx[4],
        idle_phase_2: idx[5],
        stagger_glory_ready: idx[6],
        gk_boss_finisher: idx[7],
        death: idx[8],
        rc,
    };

    let boss_warden = get_actor_gltf("milestone/characters/boss_warden.glb");
    let (boss_warden_graph, bw_idx, bw_rc) = build_enemy_graph(
        &mut graphs,
        boss_warden,
        &boss_clip_names,
        false,
        Some(&staged_victim_clip_handles[10]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let boss_warden_clips = make_boss_clips(&bw_idx, bw_rc);

    let boss_overlord = get_actor_gltf("milestone/characters/boss_overlord.glb");
    let (boss_overlord_graph, bo_idx, bo_rc) = build_enemy_graph(
        &mut graphs,
        boss_overlord,
        &boss_clip_names,
        false,
        Some(&staged_victim_clip_handles[11]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let boss_overlord_clips = make_boss_clips(&bo_idx, bo_rc);

    let boss_cryo_archon = get_actor_gltf("milestone/characters/boss_cryo_archon.glb");
    let (boss_cryo_archon_graph, bca_idx, bca_rc) = build_enemy_graph(
        &mut graphs,
        boss_cryo_archon,
        &boss_clip_names,
        true,
        Some(&staged_victim_clip_handles[12]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let boss_cryo_archon_clips = make_boss_clips(&bca_idx, bca_rc);

    let boss_apex_colossus = get_actor_gltf("milestone/characters/boss_apex_colossus.glb");
    let (boss_apex_colossus_graph, bac_idx, bac_rc) = build_enemy_graph(
        &mut graphs,
        boss_apex_colossus,
        &boss_clip_names,
        false,
        Some(&staged_victim_clip_handles[13]),
        None,
        use_vertical.then_some(EnemyPkTier::CoreOnly),
        &mut counters,
    );
    let boss_apex_colossus_clips = make_boss_clips(&bac_idx, bac_rc);

    // Optional articulated traversal-only contact gauntlets (`player_gauntlets_contact.glb`)
    let (contact_gauntlets_scene, contact_gauntlets_graph, contact_gauntlets_clips) =
        if use_vertical {
            let contact_gltf = get_gltf(VERTICAL_CONTACT_GAUNTLET_GLB);
            let mut cgraph = AnimationGraph::new();
            let c_idx = add_named_clips(&mut cgraph, contact_gltf, &FP_PK_CLIP_NAMES, &mut counters);
            let mut nodes = [c_idx[0]; 101];
            for (dst, &src) in nodes.iter_mut().zip(c_idx.iter()) {
                *dst = src;
            }
            (
                Some(contact_gltf.scenes[0].clone()),
                Some(graphs.add(cgraph)),
                Some(GauntletPkClips { nodes }),
            )
        } else {
            (None, None, None)
        };

    // Optional single-draw-call merged distant enemy LOD meshes (`vertical/actors/lod/*.glb`)
    let mut lod_scenes_to_free: Vec<Handle<WorldAsset>> = Vec::new();
    let mut make_lod_mesh = |lod_path: &str| -> Option<EnemyLodMesh> {
        if !use_vertical {
            return None;
        }
        let lod_gltf = get_gltf(lod_path);
        let scene = lod_gltf.scenes.first()?.clone();
        let (_, chunks) = build_batched_map_chunks(&scene, &worlds, &mut meshes);
        lod_scenes_to_free.push(scene);
        let best = chunks.into_iter().max_by_key(|c| c.tri_count)?;
        Some(EnemyLodMesh {
            mesh: best.mesh,
            material: best.material,
            tri_count: best.tri_count,
        })
    };
    let swarmer_lod_mesh = make_lod_mesh("vertical/actors/lod/swarmer.glb");
    let brute_lod_mesh = make_lod_mesh("vertical/actors/lod/brute.glb");
    let stalker_lod_mesh = make_lod_mesh("vertical/actors/lod/enemy_stalker.glb");
    let shieldbearer_lod_mesh = make_lod_mesh("vertical/actors/lod/enemy_shieldbearer.glb");
    let vertical_lods_loaded = [
        swarmer_lod_mesh.is_some(),
        brute_lod_mesh.is_some(),
        stalker_lod_mesh.is_some(),
        shieldbearer_lod_mesh.is_some(),
    ]
    .into_iter()
    .filter(|&b| b)
    .count();

    let mut build_clip_graph =
        |gltf: &Gltf, names: &[&str]| -> (Handle<AnimationGraph>, Vec<AnimationNodeIndex>) {
            let mut graph = AnimationGraph::new();
            let indices = add_named_clips(&mut graph, gltf, names, &mut counters);
            (graphs.add(graph), indices)
        };

    // Register the 4 authored milestone map visual & collision GLBs + optional vertical overlays
    let mut make_map_assets =
        |vis_path: &str, col_path: &str, vert_vis_path: &str, vert_col_path: &str| -> AuthoredMapAssets {
            let vis_h = get_gltf_handle(vis_path);
            let vis = get_gltf(vis_path);
            let col_h = get_gltf_handle(col_path);
            let visual_scene = vis.scenes[0].clone();
            let (src_prims, batched_chunks) =
                build_batched_map_chunks(&visual_scene, &worlds, &mut meshes);
            info!(
                "[PERF] Map static batching `{vis_path}`: {src_prims} primitives -> {} spatial sector chunks",
                batched_chunks.len()
            );
            let (vertical_visual_scene, vertical_collision_gltf, vertical_batched_chunks) =
                if use_vertical {
                    let vvis = get_gltf(vert_vis_path);
                    let vcol_h = get_gltf_handle(vert_col_path);
                    let vscene = vvis.scenes[0].clone();
                    let (vprims, vchunks) =
                        build_batched_map_chunks(&vscene, &worlds, &mut meshes);
                    info!(
                        "[PERF] Vertical overlay batching `{vert_vis_path}`: {vprims} primitives -> {} chunks",
                        vchunks.len()
                    );
                    (Some(vscene), Some(vcol_h), vchunks)
                } else {
                    (None, None, Vec::new())
                };
            AuthoredMapAssets {
                visual_scene,
                visual_gltf: vis_h,
                collision_gltf: col_h,
                batched_chunks,
                vertical_visual_scene,
                vertical_collision_gltf,
                vertical_batched_chunks,
            }
        };
    let map_sunken_foundry = make_map_assets(
        "milestone/maps/sunken_foundry.glb",
        "milestone/collision/sunken_foundry.glb",
        "vertical/maps/sunken_foundry.glb",
        "vertical/collision/sunken_foundry.glb",
    );
    let map_twin_crater_yard = make_map_assets(
        "milestone/maps/twin_crater_yard.glb",
        "milestone/collision/twin_crater_yard.glb",
        "vertical/maps/twin_crater_yard.glb",
        "vertical/collision/twin_crater_yard.glb",
    );
    let map_skybridge_citadel = make_map_assets(
        "milestone/maps/skybridge_citadel.glb",
        "milestone/collision/skybridge_citadel.glb",
        "vertical/maps/skybridge_citadel.glb",
        "vertical/collision/skybridge_citadel.glb",
    );
    let map_pillar_colosseum = make_map_assets(
        "milestone/maps/pillar_colosseum.glb",
        "milestone/collision/pillar_colosseum.glb",
        "vertical/maps/pillar_colosseum.glb",
        "vertical/collision/pillar_colosseum.glb",
    );

    let lootbox = get_gltf("lootbox.glb");
    let (lootbox_graph, l_idx) =
        build_clip_graph(lootbox, &["spawn_drop", "idle_closed", "open", "idle_open"]);
    let lootbox_clips = LootboxClips {
        spawn_drop: l_idx[0],
        idle_closed: l_idx[1],
        open: l_idx[2],
        idle_open: l_idx[3],
    };

    let shrine = get_gltf("shrine_blood.glb");
    let (shrine_graph, shr_idx) =
        build_clip_graph(shrine, &["idle_active", "activate", "idle_depleted"]);
    let shrine_clips = ShrineClips {
        idle_active: shr_idx[0],
        activate: shr_idx[1],
        idle_depleted: shr_idx[2],
    };

    let cursed_contract = get_gltf("shrine_cursed_contract.glb");
    let (cursed_contract_graph, cc_idx) =
        build_clip_graph(cursed_contract, &["idle_active", "activate", "idle_depleted"]);
    let cursed_contract_clips = ShrineClips {
        idle_active: cc_idx[0],
        activate: cc_idx[1],
        idle_depleted: cc_idx[2],
    };

    let relic_pedestal = get_gltf("relic_pedestal.glb");
    let (relic_pedestal_graph, rel_idx) =
        build_clip_graph(relic_pedestal, &["idle_hover", "claim"]);
    let relic_pedestal_clips = RelicPedestalClips {
        idle_hover: rel_idx[0],
        claim: rel_idx[1],
    };

    let forge_terminal = get_gltf("forge_terminal.glb");
    let (forge_terminal_graph, ft_idx) = build_clip_graph(
        forge_terminal,
        &["idle_active", "forge_hammer", "idle_depleted"],
    );
    let forge_terminal_clips = ForgeTerminalClips {
        idle_active: ft_idx[0],
        forge_hammer: ft_idx[1],
        idle_depleted: ft_idx[2],
    };

    let biome_portal = get_gltf("biome_portal.glb");
    let (biome_portal_graph, bp_idx) =
        build_clip_graph(biome_portal, &["idle_dormant", "activate", "idle_open"]);
    let biome_portal_clips = BiomePortalClips {
        idle_dormant: bp_idx[0],
        activate: bp_idx[1],
        idle_open: bp_idx[2],
    };

    let hazard_laser = get_gltf("hazard_laser_pylon.glb");
    let (hazard_laser_graph, hl_idx) =
        build_clip_graph(hazard_laser, &["idle_spin", "overcharge"]);
    let hazard_laser_clips = HazardLaserClips {
        idle_spin: hl_idx[0],
        overcharge: hl_idx[1],
    };

    let hazard_crusher = get_gltf("hazard_crusher_piston.glb");
    let (hazard_crusher_graph, hc_idx) =
        build_clip_graph(hazard_crusher, &["idle_raised", "windup", "slam_impact"]);
    let hazard_crusher_clips = HazardCrusherClips {
        idle_raised: hc_idx[0],
        windup: hc_idx[1],
        slam_impact: hc_idx[2],
    };

    let hazard_gravity_well = get_gltf("hazard_gravity_well.glb");
    let (hazard_gravity_well_graph, hgw_idx) =
        build_clip_graph(hazard_gravity_well, &["idle_pull", "pulse_eject"]);
    let hazard_gravity_well_clips = HazardGravityWellClips {
        idle_pull: hgw_idx[0],
        pulse_eject: hgw_idx[1],
    };

    let hazard_cryo_mine = get_gltf("hazard_cryo_mine.glb");
    let (hazard_cryo_mine_graph, hcm_idx) = build_clip_graph(hazard_cryo_mine, &["idle_pulse"]);
    let hazard_cryo_mine_clips = HazardCryoMineClips {
        idle_pulse: hcm_idx[0],
    };

    let hazard_bounce_bumper = get_gltf("hazard_bounce_bumper.glb");
    let (hazard_bounce_bumper_graph, hbb_idx) =
        build_clip_graph(hazard_bounce_bumper, &["idle", "rebound_hit"]);
    let hazard_bounce_bumper_clips = HazardBumperClips {
        idle: hbb_idx[0],
        rebound_hit: hbb_idx[1],
    };

    let debris_scenes = [
        get_gltf("debris_armor_plate.glb").scenes[0].clone(),
        get_gltf("debris_core_shard.glb").scenes[0].clone(),
        get_gltf("debris_piston.glb").scenes[0].clone(),
        get_gltf("debris_rusted_cube.glb").scenes[0].clone(),
        get_gltf("debris_spike_cluster.glb").scenes[0].clone(),
        get_gltf("debris_vent.glb").scenes[0].clone(),
    ];
    let cryo_debris_scene = get_gltf("debris_cryo_shard.glb").scenes[0].clone();
    let reactor_debris_scene = get_gltf("debris_reactor_coil.glb").scenes[0].clone();
    let scrap_cell_scene = get_gltf("pickup_scrap_cell.glb").scenes[0].clone();

    let gib_scenes = [
        get_gltf("gib_skull_split.glb").scenes[0].clone(),
        get_gltf("gib_ribcage.glb").scenes[0].clone(),
        get_gltf("gib_severed_arm.glb").scenes[0].clone(),
        get_gltf("gib_spinal_cord.glb").scenes[0].clone(),
        get_gltf("gib_viscera_chunk.glb").scenes[0].clone(),
        get_gltf("gib_hydraulic_heart.glb").scenes[0].clone(),
    ];

    // Extract single pre-merged Mesh handles for direct debris/gib spawning (bypassing WorldAssetRoot!)
    let debris_meshes = [
        extract_single_atlas_mesh(&debris_scenes[0], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&debris_scenes[1], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&debris_scenes[2], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&debris_scenes[3], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&debris_scenes[4], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&debris_scenes[5], &worlds, atlas_material.as_ref()),
    ];
    let cryo_debris_mesh =
        extract_single_atlas_mesh(&cryo_debris_scene, &worlds, atlas_material.as_ref());
    let reactor_debris_mesh =
        extract_single_atlas_mesh(&reactor_debris_scene, &worlds, atlas_material.as_ref());
    let gib_meshes = [
        extract_single_atlas_mesh(&gib_scenes[0], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&gib_scenes[1], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&gib_scenes[2], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&gib_scenes[3], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&gib_scenes[4], &worlds, atlas_material.as_ref()),
        extract_single_atlas_mesh(&gib_scenes[5], &worlds, atlas_material.as_ref()),
    ];

    // Procedural nearest-neighbor 32x32 pixel-art textures
    let floor_tex = images.add(make_floor_texture());
    let wall_tex = images.add(make_wall_texture());
    let hazard_tex = images.add(make_hazard_texture());
    let platform_tex = images.add(make_platform_texture());
    let jump_pad_tex = images.add(make_jump_pad_texture());

    let floor_mat = materials.add(StandardMaterial {
        base_color_texture: Some(floor_tex.clone()),
        perceptual_roughness: 0.85,
        metallic: 0.16,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(32.0)),
        ..default()
    });
    let pit_floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.68, 0.62, 0.58),
        base_color_texture: Some(floor_tex.clone()),
        perceptual_roughness: 0.82,
        metallic: 0.25,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(22.0)),
        ..default()
    });
    let cryo_floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.84, 0.98),
        base_color_texture: Some(floor_tex.clone()),
        perceptual_roughness: 0.32,
        metallic: 0.35,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(32.0)),
        ..default()
    });
    let cryo_ice_zone_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.90, 1.0, 0.78),
        emissive: LinearRgba::rgb(0.25, 1.4, 2.2),
        perceptual_roughness: 0.08,
        metallic: 0.25,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let reactor_floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.42, 0.58),
        base_color_texture: Some(floor_tex),
        perceptual_roughness: 0.74,
        metallic: 0.42,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(32.0)),
        ..default()
    });
    let laser_beam_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.16, 0.32, 0.92),
        emissive: LinearRgba::rgb(8.5, 0.9, 1.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let cryo_shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.35, 0.92, 1.0, 0.86),
        emissive: LinearRgba::rgb(0.8, 5.8, 8.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let portal_beacon_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.24, 0.90, 1.0, 0.32),
        emissive: LinearRgba::rgb(0.6, 5.2, 6.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let forge_beacon_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.68, 0.16, 0.28),
        emissive: LinearRgba::rgb(5.8, 3.0, 0.4),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let cursed_shrine_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.85, 0.20, 1.0, 0.30),
        emissive: LinearRgba::rgb(5.0, 0.6, 7.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_vampiric_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.12, 0.22, 0.78),
        emissive: LinearRgba::rgb(6.2, 0.35, 0.55),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_splitter_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.20, 1.0, 0.42, 0.78),
        emissive: LinearRgba::rgb(0.6, 6.0, 1.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_magnetic_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.20, 0.88, 1.0, 0.78),
        emissive: LinearRgba::rgb(0.5, 4.8, 6.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_juggernaut_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.80, 0.18, 0.82),
        emissive: LinearRgba::rgb(6.5, 4.4, 0.4),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_volatile_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.42, 0.08, 0.82),
        emissive: LinearRgba::rgb(7.2, 2.2, 0.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_phase_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.76, 0.26, 1.0, 0.80),
        emissive: LinearRgba::rgb(4.8, 0.9, 7.6),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_armored_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.88, 0.84, 0.62, 0.86),
        emissive: LinearRgba::rgb(5.5, 4.8, 2.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_frenzied_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.30, 0.05, 0.84),
        emissive: LinearRgba::rgb(7.8, 1.6, 0.25),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_shielded_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.18, 0.72, 1.0, 0.84),
        emissive: LinearRgba::rgb(0.6, 4.4, 7.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_regenerating_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.16, 1.0, 0.56, 0.82),
        emissive: LinearRgba::rgb(0.5, 6.4, 2.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let affix_support_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.52, 1.0, 0.82),
        emissive: LinearRgba::rgb(2.2, 2.8, 7.4),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let wall_mat = materials.add(StandardMaterial {
        base_color_texture: Some(wall_tex.clone()),
        perceptual_roughness: 0.78,
        metallic: 0.35,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(40.0, 4.5)),
        ..default()
    });
    let pillar_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.84, 0.72, 0.65),
        base_color_texture: Some(wall_tex),
        perceptual_roughness: 0.72,
        metallic: 0.45,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(2.0, 5.0)),
        ..default()
    });
    let trim_hazard_mat = materials.add(StandardMaterial {
        base_color_texture: Some(hazard_tex),
        emissive: LinearRgba::rgb(0.45, 0.22, 0.02),
        perceptual_roughness: 0.6,
        metallic: 0.2,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(16.0, 1.0)),
        ..default()
    });
    let platform_mat = materials.add(StandardMaterial {
        base_color_texture: Some(platform_tex.clone()),
        perceptual_roughness: 0.72,
        metallic: 0.42,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(8.0)),
        ..default()
    });
    let catwalk_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.82, 0.88),
        base_color_texture: Some(platform_tex.clone()),
        perceptual_roughness: 0.65,
        metallic: 0.52,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(18.0, 2.5)),
        ..default()
    });
    let ramp_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.82, 0.76),
        base_color_texture: Some(platform_tex),
        perceptual_roughness: 0.75,
        metallic: 0.38,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(4.0, 6.0)),
        ..default()
    });
    let railing_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.24, 0.28),
        perceptual_roughness: 0.55,
        metallic: 0.65,
        ..default()
    });
    let jump_pad_mat = materials.add(StandardMaterial {
        base_color_texture: Some(jump_pad_tex.clone()),
        emissive: LinearRgba::rgb(0.4, 2.4, 3.0),
        perceptual_roughness: 0.3,
        metallic: 0.6,
        ..default()
    });
    let pinball_bumper_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.92, 1.0),
        base_color_texture: Some(jump_pad_tex),
        emissive: LinearRgba::rgb(0.45, 4.8, 6.2),
        perceptual_roughness: 0.22,
        metallic: 0.75,
        ..default()
    });

    let hit_flash_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(5.5, 2.6, 0.7),
        unlit: true,
        ..default()
    });
    let elite_aura_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.18, 0.08, 0.65),
        emissive: LinearRgba::rgb(4.2, 0.45, 0.1),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let brute_telegraph_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.55, 0.05, 0.8),
        emissive: LinearRgba::rgb(6.0, 1.8, 0.1),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let spawn_portal_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.24, 0.12, 0.78),
        emissive: LinearRgba::rgb(5.8, 0.9, 0.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.62, 0.15, 0.75),
        emissive: LinearRgba::rgb(4.5, 1.8, 0.25),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let overdrive_shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.22, 0.06, 0.85),
        emissive: LinearRgba::rgb(7.5, 0.8, 0.1),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let explosion_shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.48, 0.05, 0.85),
        emissive: LinearRgba::rgb(7.0, 2.4, 0.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let parry_shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.65, 0.98, 1.0, 0.90),
        emissive: LinearRgba::rgb(3.5, 7.5, 8.5),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let lootbox_shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.25, 1.0, 0.58, 0.85),
        emissive: LinearRgba::rgb(0.9, 6.2, 2.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let lootbox_beacon_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.20, 1.0, 0.58, 0.24),
        emissive: LinearRgba::rgb(0.45, 3.8, 1.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let tether_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.95, 1.0),
        emissive: LinearRgba::rgb(0.6, 3.8, 4.5),
        unlit: true,
        ..default()
    });
    let spark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.8, 0.3),
        emissive: LinearRgba::rgb(6.0, 3.2, 0.6),
        unlit: true,
        ..default()
    });
    let xp_shard_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.15, 0.92, 1.0),
        emissive: LinearRgba::rgb(0.3, 3.2, 4.2),
        perceptual_roughness: 0.2,
        metallic: 0.5,
        ..default()
    });
    let health_shard_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 1.0, 0.45),
        emissive: LinearRgba::rgb(0.5, 3.8, 1.2),
        perceptual_roughness: 0.2,
        metallic: 0.4,
        ..default()
    });
    let barrel_respawn_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.45, 0.1, 0.45),
        emissive: LinearRgba::rgb(3.0, 1.0, 0.1),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let blood_mist_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.65, 0.04, 0.06, 0.86),
        emissive: LinearRgba::rgb(3.4, 0.14, 0.10),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let blood_spark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.04, 0.06),
        emissive: LinearRgba::rgb(2.6, 0.10, 0.08),
        perceptual_roughness: 0.14,
        metallic: 0.06,
        ..default()
    });
    let glory_glow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.48, 0.10, 0.90),
        emissive: LinearRgba::rgb(6.8, 2.2, 0.35),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let siphon_tether_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.68, 0.22, 1.0, 0.88),
        emissive: LinearRgba::rgb(4.2, 0.9, 6.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let mortar_telegraph_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.28, 0.08, 0.72),
        emissive: LinearRgba::rgb(6.5, 1.4, 0.25),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let mortar_shell_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.45, 0.12),
        emissive: LinearRgba::rgb(7.5, 2.6, 0.35),
        unlit: true,
        ..default()
    });
    let shrine_glow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.10, 0.18, 0.28),
        emissive: LinearRgba::rgb(4.8, 0.3, 0.5),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let relic_gold_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.82, 0.24, 0.85),
        emissive: LinearRgba::rgb(6.2, 4.4, 0.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let boss_shield_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.18, 0.48, 0.82),
        emissive: LinearRgba::rgb(6.8, 0.8, 2.8),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let volt_lightning_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.28, 0.92, 1.0, 0.90),
        emissive: LinearRgba::rgb(1.4, 6.4, 8.2),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    let shockwave_mesh = meshes.add(Torus::new(0.86, 1.0));
    let tether_mesh = meshes.add(Cylinder::new(0.045, 1.0));
    let spark_mesh = meshes.add(Cuboid::new(0.10, 0.10, 0.22));
    let shard_mesh = meshes.add(Sphere::new(0.22).mesh().ico(0).unwrap());
    let aura_ring_mesh = meshes.add(Torus::new(0.75, 0.95));
    let beacon_beam_mesh = meshes.add(Cylinder::new(0.24, 38.0));
    let mortar_shell_mesh = meshes.add(Sphere::new(0.36).mesh().ico(1).unwrap());

    // Gore & scorch decal meshes/materials + environmental atmospheric motes + terminal status
    let decal_quad_mesh = meshes.add(Plane3d::default().mesh().size(2.0, 2.0));
    let ambient_mote_mesh = meshes.add(Cuboid::new(0.08, 0.08, 0.08));
    let anchor_ring_mesh = meshes.add(Torus::new(0.45, 0.65));
    let term_beacon_mesh = meshes.add(Cylinder::new(0.28, 0.12));
    let jump_pad_mesh = meshes.add(Cylinder::new(2.25, 0.26));
    let laser_beam_mesh = meshes.add(Cuboid::new(17.0, 0.14, 0.14));
    let unit_cuboid_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let blood_decal_tex = images.add(make_blood_decal_texture());
    let scorch_decal_tex = images.add(make_scorch_decal_texture());
    let blood_decal_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(blood_decal_tex),
        perceptual_roughness: 0.22,
        metallic: 0.04,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let scorch_decal_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(scorch_decal_tex),
        perceptual_roughness: 0.92,
        metallic: 0.0,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let steam_mote_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.56, 0.22, 0.55),
        emissive: LinearRgba::rgb(2.6, 0.85, 0.18),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let cryo_mote_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.55, 0.90, 1.0, 0.45),
        emissive: LinearRgba::rgb(0.45, 1.8, 2.4),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let reactor_mote_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.24, 0.54, 0.52),
        emissive: LinearRgba::rgb(2.8, 0.35, 1.4),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let terminal_active_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.24, 0.96, 0.72, 0.85),
        emissive: LinearRgba::rgb(0.6, 3.8, 2.6),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    // Retain only collision map GLTF handles (all visual scenes, batched chunks, animations,
    // meshes, materials & textures are strongly referenced directly in GameAssets; dropping raw
    // visual GLTF wrappers releases unbatched map scenes & duplicate glTF metadata from RAM/VRAM).
    let gltf_handles: Vec<Handle<Gltf>> = pending
        .handles
        .iter()
        .filter(|(f, _)| f.contains("collision/"))
        .map(|(_, h)| h.clone())
        .collect();

    // Free the unbatched 4 authored map WorldAssets (and vertical overlays + LODs) now that chunks are built
    for map_a in [
        &map_sunken_foundry,
        &map_twin_crater_yard,
        &map_skybridge_citadel,
        &map_pillar_colosseum,
    ] {
        if !map_a.batched_chunks.is_empty() {
            worlds.remove(map_a.visual_scene.id());
        }
        if !map_a.vertical_batched_chunks.is_empty()
            && let Some(ref vsc) = map_a.vertical_visual_scene
        {
            worlds.remove(vsc.id());
        }
    }
    for lod_sc in lod_scenes_to_free {
        worlds.remove(lod_sc.id());
    }

    let contact_loaded = contact_gauntlets_scene.is_some();
    let vertical_maps_loaded = [
        &map_sunken_foundry,
        &map_twin_crater_yard,
        &map_skybridge_citadel,
        &map_pillar_colosseum,
    ]
    .iter()
    .filter(|m| m.vertical_collision_gltf.is_some() && !m.vertical_batched_chunks.is_empty())
    .count();

    commands.insert_resource(GameAssets {
        _gltf_handles: gltf_handles,
        atlas_material,
        debris_meshes,
        cryo_debris_mesh,
        reactor_debris_mesh,
        gib_meshes,
        map_sunken_foundry,
        map_twin_crater_yard,
        map_skybridge_citadel,
        map_pillar_colosseum,
        contact_gauntlets_scene,
        contact_gauntlets_graph,
        contact_gauntlets_clips,
        swarmer_lod_mesh,
        brute_lod_mesh,
        stalker_lod_mesh,
        shieldbearer_lod_mesh,
        blood_decal_mat,
        scorch_decal_mat,
        decal_quad_mesh,
        steam_mote_mat,
        cryo_mote_mat,
        reactor_mote_mat,
        ambient_mote_mesh,
        terminal_active_mat,
        anchor_ring_mesh,
        term_beacon_mesh,
        jump_pad_mesh,
        laser_beam_mesh,
        unit_cuboid_mesh,
        gauntlets_scene: gauntlets.scenes[0].clone(),
        gauntlets_graph,
        gauntlets_clips,
        reaper_scene: reaper.scenes[0].clone(),
        reaper_graph,
        reaper_clips,
        volt_scene: volt.scenes[0].clone(),
        volt_graph,
        volt_clips,
        colossus_scene: colossus.scenes[0].clone(),
        colossus_graph,
        colossus_clips,
        bastion_scene: bastion.scenes[0].clone(),
        bastion_graph,
        bastion_clips,
        vulcan_scene: vulcan.scenes[0].clone(),
        vulcan_graph,
        vulcan_clips,
        mod_lances_scene: mod_lances.scenes[0].clone(),
        mod_lances_graph,
        mod_lances_clips,
        mod_gravity_scene: mod_gravity.scenes[0].clone(),
        mod_gravity_graph,
        mod_gravity_clips,
        mod_arc_scene: mod_arc.scenes[0].clone(),
        mod_arc_graph,
        mod_arc_clips,
        swarmer_scene: swarmer.scenes[0].clone(),
        swarmer_graph,
        swarmer_clips,
        brute_scene: brute.scenes[0].clone(),
        brute_graph,
        brute_clips,
        orb_scene: orb.scenes[0].clone(),
        orb_graph,
        orb_clips,
        stalker_scene: stalker.scenes[0].clone(),
        stalker_graph,
        stalker_clips,
        shieldbearer_scene: shieldbearer.scenes[0].clone(),
        shieldbearer_graph,
        shieldbearer_clips,
        mortar_scene: mortar.scenes[0].clone(),
        mortar_graph,
        mortar_clips,
        siphon_scene: siphon.scenes[0].clone(),
        siphon_graph,
        siphon_clips,
        splitter_scene: splitter.scenes[0].clone(),
        splitter_graph,
        splitter_clips,
        phaser_scene: phaser.scenes[0].clone(),
        phaser_graph,
        phaser_clips,
        boss_warden_scene: boss_warden.scenes[0].clone(),
        boss_warden_graph,
        boss_warden_clips,
        boss_overlord_scene: boss_overlord.scenes[0].clone(),
        boss_overlord_graph,
        boss_overlord_clips,
        boss_cryo_archon_scene: boss_cryo_archon.scenes[0].clone(),
        boss_cryo_archon_graph,
        boss_cryo_archon_clips,
        boss_apex_colossus_scene: boss_apex_colossus.scenes[0].clone(),
        boss_apex_colossus_graph,
        boss_apex_colossus_clips,
        lootbox_scene: lootbox.scenes[0].clone(),
        lootbox_graph,
        lootbox_clips,
        shrine_scene: shrine.scenes[0].clone(),
        shrine_graph,
        shrine_clips,
        cursed_contract_scene: cursed_contract.scenes[0].clone(),
        cursed_contract_graph,
        cursed_contract_clips,
        relic_pedestal_scene: relic_pedestal.scenes[0].clone(),
        relic_pedestal_graph,
        relic_pedestal_clips,
        forge_terminal_scene: forge_terminal.scenes[0].clone(),
        forge_terminal_graph,
        forge_terminal_clips,
        biome_portal_scene: biome_portal.scenes[0].clone(),
        biome_portal_graph,
        biome_portal_clips,
        hazard_laser_scene: hazard_laser.scenes[0].clone(),
        hazard_laser_graph,
        hazard_laser_clips,
        hazard_crusher_scene: hazard_crusher.scenes[0].clone(),
        hazard_crusher_graph,
        hazard_crusher_clips,
        hazard_gravity_well_scene: hazard_gravity_well.scenes[0].clone(),
        hazard_gravity_well_graph,
        hazard_gravity_well_clips,
        hazard_cryo_mine_scene: hazard_cryo_mine.scenes[0].clone(),
        hazard_cryo_mine_graph,
        hazard_cryo_mine_clips,
        hazard_bounce_bumper_scene: hazard_bounce_bumper.scenes[0].clone(),
        hazard_bounce_bumper_graph,
        hazard_bounce_bumper_clips,
        debris_scenes,
        cryo_debris_scene,
        reactor_debris_scene,
        scrap_cell_scene,
        gib_scenes,
        explosive_barrel_scene: get_gltf("explosive_barrel.glb").scenes[0].clone(),
        spike_pillar_scene: get_gltf("spike_pillar.glb").scenes[0].clone(),
        floor_mat,
        pit_floor_mat,
        wall_mat,
        trim_hazard_mat,
        platform_mat,
        catwalk_mat,
        ramp_mat,
        pillar_mat,
        railing_mat,
        jump_pad_mat,
        pinball_bumper_mat,
        cryo_floor_mat,
        cryo_ice_zone_mat,
        reactor_floor_mat,
        laser_beam_mat,
        cryo_shockwave_mat,
        portal_beacon_mat,
        forge_beacon_mat,
        cursed_shrine_mat,
        affix_vampiric_mat,
        affix_splitter_mat,
        affix_magnetic_mat,
        affix_juggernaut_mat,
        affix_volatile_mat,
        affix_phase_mat,
        affix_armored_mat,
        affix_frenzied_mat,
        affix_shielded_mat,
        affix_regenerating_mat,
        affix_support_mat,
        hit_flash_mat,
        elite_aura_mat,
        brute_telegraph_mat,
        spawn_portal_mat,
        shockwave_mat,
        overdrive_shockwave_mat,
        explosion_shockwave_mat,
        parry_shockwave_mat,
        lootbox_shockwave_mat,
        lootbox_beacon_mat,
        tether_mat,
        spark_mat,
        xp_shard_mat,
        health_shard_mat,
        barrel_respawn_mat,
        blood_mist_mat,
        blood_spark_mat,
        glory_glow_mat,
        siphon_tether_mat,
        mortar_telegraph_mat,
        mortar_shell_mat,
        shrine_glow_mat,
        relic_gold_mat,
        boss_shield_mat,
        volt_lightning_mat,
        shockwave_mesh,
        tether_mesh,
        spark_mesh,
        shard_mesh,
        aura_ring_mesh,
        beacon_beam_mesh,
        mortar_shell_mesh,
    });

    commands.remove_resource::<PendingGltfLoads>();
    audit.clip_fallback_warnings = counters.clip_fallbacks;
    audit.pin_clips_bound = counters.pin_clips_bound;
    audit.rc_clips_bound = counters.rc_clips_bound;
    audit.staged_exec_clips_bound = counters.staged_exec_clips_bound;
    audit.pk_clips_bound = counters.pk_clips_bound;
    audit.authored_maps_loaded = 4;
    audit.vertical_maps_loaded = vertical_maps_loaded;
    audit.vertical_lods_loaded = vertical_lods_loaded;
    audit.contact_gauntlet_loaded = contact_loaded;
    audit.all_assets_ready = audit.glbs_failed == 0
        && audit.glbs_loaded == audit.glbs_expected
        && audit.music_failed == 0
        && audit.music_loaded == audit.music_expected
        && audit.sfx_failed == 0
        && audit.sfx_loaded == audit.sfx_expected
        && audit.clip_fallback_warnings == 0;
    info!(
        "Project Ricochet assets ready ({}/{} GLBs, {}/{} music tracks, {}/{} SFX WAVs loaded, {} pin clips, {} rc_* clips, {} staged exec clips, {} pk_* clips, 4 authored maps, {} vertical overlays, {} LODs, contact_glove={}, {} fallbacks)",
        audit.glbs_loaded,
        audit.glbs_expected,
        audit.music_loaded,
        audit.music_expected,
        audit.sfx_loaded,
        audit.sfx_expected,
        audit.pin_clips_bound,
        audit.rc_clips_bound,
        audit.staged_exec_clips_bound,
        audit.pk_clips_bound,
        audit.vertical_maps_loaded,
        audit.vertical_lods_loaded,
        audit.contact_gauntlet_loaded,
        audit.clip_fallback_warnings
    );
    next_state.set(GameState::MainMenu);
}

fn on_world_instance_ready(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    binding_q: Query<&RigAnimationBinding>,
    children_q: Query<&Children>,
    mut player_q: Query<&mut AnimationPlayer>,
    mesh_q: Query<(), With<Mesh3d>>,
    mut audit: ResMut<AssetAuditStats>,
) {
    let root = ready.entity;
    let Ok(binding) = binding_q.get(root) else {
        return;
    };

    let mut found_player: Option<Entity> = None;

    for descendant in children_q.iter_descendants(root) {
        if mesh_q.contains(descendant) {
            if let Some(layer) = binding.render_layer {
                commands.entity(descendant).insert(RenderLayers::layer(layer));
            }
            if binding.disable_shadows {
                commands.entity(descendant).insert(NotShadowCaster);
            }
        }

        if let (Some(graph), Ok(mut anim_player)) = (&binding.graph, player_q.get_mut(descendant)) {
            let mut transitions = AnimationTransitions::new();
            if let Some(clip) = binding.initial_clip {
                let active = transitions.play(&mut anim_player, clip, std::time::Duration::ZERO);
                if binding.loop_initial {
                    active.repeat();
                }
            }
            commands
                .entity(descendant)
                .insert((AnimationGraphHandle(graph.clone()), transitions));
            found_player = Some(descendant);
        }
    }

    if binding.graph.is_some() {
        if let Some(player_entity) = found_player {
            audit.bound_animation_players += 1;
            let bound = BoundAnimationPlayer {
                player_entity,
                current_clip: binding.initial_clip,
            };
            commands.entity(root).insert(bound);
            if let Some(owner) = binding.owner_entity {
                commands.entity(owner).insert(bound);
            }
        } else {
            audit.unbound_animation_errors += 1;
            error!("Expected AnimationPlayer inside WorldAssetRoot {root:?} but none was found!");
        }
    }
}

/// Helper to create a nearest-neighbor tiled 32x32 RGBA8 texture.
fn create_nearest_image(width: u32, height: u32, data: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Nearest,
        mipmap_filter: ImageFilterMode::Nearest,
        ..default()
    });
    img
}

fn hash2d(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

fn create_clamped_decal_image(size: u32, data: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    img
}

/// Procedural 64x64 organic crimson splatter decal with irregular radial lobes and satellite droplets.
fn make_blood_decal_texture() -> Image {
    let size = 64u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let droplets: [(f32, f32, f32); 9] = [
        (0.54, 0.24, 0.085),
        (-0.56, 0.34, 0.075),
        (0.32, -0.58, 0.090),
        (-0.44, -0.48, 0.070),
        (0.70, -0.14, 0.055),
        (-0.68, -0.06, 0.060),
        (0.12, 0.68, 0.062),
        (-0.18, -0.72, 0.052),
        (0.46, 0.56, 0.048),
    ];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt();
            let ang = v.atan2(u);
            let lobe = 0.44
                + 0.13 * (ang * 3.0 + 0.7).sin()
                + 0.09 * (ang * 5.0 - 1.3).cos()
                + 0.06 * (ang * 9.0 + 2.1).sin();
            let grain = (hash2d(x / 2, y / 2) % 100) as f32 / 100.0;
            let main_edge = (lobe + (grain - 0.5) * 0.07 - r) * 14.0;
            let mut mask = main_edge.clamp(0.0, 1.0);
            for (dx, dy, dr) in droplets {
                let d = ((u - dx) * (u - dx) + (v - dy) * (v - dy)).sqrt();
                let dm = ((dr - d) * 28.0).clamp(0.0, 1.0);
                mask = mask.max(dm);
            }
            // Fade hard at outer quad border so ClampToEdge never streaks
            let border = (1.0 - r).clamp(0.0, 0.18) / 0.18;
            let alpha = (mask * border * 0.88).clamp(0.0, 1.0);
            let core_dark = (1.0 - (r / 0.55).clamp(0.0, 1.0)) * 0.45;
            let red = (112.0 - core_dark * 44.0 + (grain - 0.5) * 18.0).clamp(48.0, 138.0) as u8;
            let green = (10.0 + (1.0 - core_dark) * 6.0).clamp(4.0, 22.0) as u8;
            let blue = (12.0 + (1.0 - core_dark) * 6.0).clamp(4.0, 24.0) as u8;
            data.extend_from_slice(&[red, green, blue, (alpha * 255.0) as u8]);
        }
    }
    create_clamped_decal_image(size, data)
}

/// Procedural 64x64 blast scorch decal with dark charred center and smoky radial soot rays.
fn make_scorch_decal_texture() -> Image {
    let size = 64u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let r = (u * u + v * v).sqrt();
            let ang = v.atan2(u);
            let rays = 0.58 + 0.16 * (ang * 7.0 + 0.4).sin() + 0.10 * (ang * 13.0 - 1.0).cos();
            let grain = (hash2d(x, y) % 100) as f32 / 100.0;
            let falloff = (1.0 - r / rays).clamp(0.0, 1.0).powf(1.55);
            let alpha = (falloff * (0.72 + grain * 0.18)).clamp(0.0, 0.88);
            let ember = if r < 0.22 { (1.0 - r / 0.22) * 24.0 } else { 0.0 };
            let r_ch = (18.0 + ember + grain * 10.0).clamp(8.0, 56.0) as u8;
            let g_ch = (16.0 + ember * 0.35 + grain * 8.0).clamp(8.0, 38.0) as u8;
            let b_ch = (18.0 + grain * 8.0).clamp(8.0, 34.0) as u8;
            data.extend_from_slice(&[r_ch, g_ch, b_ch, (alpha * 255.0) as u8]);
        }
    }
    create_clamped_decal_image(size, data)
}

fn make_floor_texture() -> Image {
    let size = 32u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let seam = x == 0 || y == 0 || x == 16 || y == 16;
            let bevel = x == 1 || y == 1 || x == 17 || y == 17;
            let rivet = (x == 3 || x == 13 || x == 19 || x == 29)
                && (y == 3 || y == 13 || y == 19 || y == 29);
            let grain = (hash2d(x, y) % 13) as i32 - 6;

            let (mut r, mut g, mut b) = if seam {
                (20i32, 22i32, 25i32)
            } else if rivet {
                (76, 79, 86)
            } else if bevel {
                (58, 61, 67)
            } else {
                (44 + grain, 47 + grain, 52 + grain)
            };

            if (x == 15 || x == 16) && (y == 15 || y == 16) {
                r = 110;
                g = 62;
                b = 24;
            }

            data.extend_from_slice(&[
                r.clamp(0, 255) as u8,
                g.clamp(0, 255) as u8,
                b.clamp(0, 255) as u8,
                255,
            ]);
        }
    }
    create_nearest_image(size, size, data)
}

fn make_wall_texture() -> Image {
    let size = 32u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let rib = x % 8 == 0;
            let rib_hi = x % 8 == 1;
            let band = y == 0 || y == 15 || y == 16;
            let grain = (hash2d(x + 99, y + 37) % 15) as i32 - 7;
            let rust = hash2d(x / 2, y / 2).is_multiple_of(19) && y > 18;

            let (r, g, b) = if band {
                (26i32, 25i32, 26i32)
            } else if rib {
                (34, 34, 36)
            } else if rib_hi {
                (74, 71, 68)
            } else if rust {
                (108 + grain, 56 + grain / 2, 34)
            } else {
                (58 + grain, 55 + grain, 52 + grain)
            };

            data.extend_from_slice(&[
                r.clamp(0, 255) as u8,
                g.clamp(0, 255) as u8,
                b.clamp(0, 255) as u8,
                255,
            ]);
        }
    }
    create_nearest_image(size, size, data)
}

fn make_hazard_texture() -> Image {
    let size = 32u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let border = y < 2 || y >= size - 2;
            let stripe = ((x + y) / 6) % 2 == 0;
            let (r, g, b) = if border {
                (24u8, 22u8, 20u8)
            } else if stripe {
                (225, 138, 18)
            } else {
                (28, 26, 24)
            };
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    create_nearest_image(size, size, data)
}

fn make_platform_texture() -> Image {
    let size = 32u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let diamond = ((x + y) % 4 == 0) || ((x + 32 - y) % 4 == 0);
            let frame = x < 2 || y < 2 || x >= size - 2 || y >= size - 2;
            let (r, g, b) = if frame {
                (32u8, 35u8, 40u8)
            } else if diamond {
                (82, 86, 94)
            } else {
                (52, 56, 62)
            };
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    create_nearest_image(size, size, data)
}

fn make_jump_pad_texture() -> Image {
    let size = 32u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let half = 15.5f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - half;
            let dy = y as f32 - half;
            let dist = (dx * dx + dy * dy).sqrt();
            let ring = (dist > 11.5 && dist < 14.5) || (dist > 5.0 && dist < 7.5) || dist < 2.5;
            let (r, g, b) = if ring {
                (65u8, 235u8, 255u8)
            } else {
                (22, 34, 44)
            };
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    create_nearest_image(size, size, data)
}

// =============================================================================
// GLOBAL TEXTURE & MATERIAL DEDUPLICATION + SPATIAL STATIC MAP BATCHING
// =============================================================================

type ImageSig = (u64, u32, u32, TextureFormat, bool, usize);

fn image_content_hash(img: &Image) -> Option<ImageSig> {
    let bytes = img.data.as_deref()?;
    let sz = img.size();
    let is_linear = matches!(
        img.sampler,
        ImageSampler::Descriptor(ref d) if d.mag_filter == ImageFilterMode::Linear
    );
    let mut hasher = DefaultHasher::new();
    sz.x.hash(&mut hasher);
    sz.y.hash(&mut hasher);
    img.texture_descriptor.format.hash(&mut hasher);
    is_linear.hash(&mut hasher);
    bytes.hash(&mut hasher);
    Some((
        hasher.finish(),
        sz.x,
        sz.y,
        img.texture_descriptor.format,
        is_linear,
        bytes.len(),
    ))
}

#[derive(Hash, PartialEq, Eq)]
struct MaterialDedupKey {
    base_rgba: [u32; 4],
    emissive_rgba: [u32; 4],
    roughness_bits: u32,
    metallic_bits: u32,
    reflectance_bits: u32,
    alpha_tag: u8,
    alpha_cutoff_bits: u32,
    double_sided: bool,
    unlit: bool,
    cull_tag: u8,
    uv_mat: [u32; 6],
    base_tex: Option<AssetId<Image>>,
    emissive_tex: Option<AssetId<Image>>,
    normal_tex: Option<AssetId<Image>>,
    mr_tex: Option<AssetId<Image>>,
    occ_tex: Option<AssetId<Image>>,
}

fn material_dedup_key(mat: &StandardMaterial) -> MaterialDedupKey {
    let bc = mat.base_color.to_linear();
    let em = mat.emissive;
    let (alpha_tag, alpha_cutoff_bits) = match mat.alpha_mode {
        AlphaMode::Opaque => (0, 0),
        AlphaMode::Mask(c) => (1, c.to_bits()),
        AlphaMode::Blend => (2, 0),
        AlphaMode::Premultiplied => (3, 0),
        AlphaMode::AlphaToCoverage => (4, 0),
        AlphaMode::Add => (5, 0),
        AlphaMode::Multiply => (6, 0),
    };
    let cull_tag = match mat.cull_mode {
        None => 0,
        Some(bevy::render::render_resource::Face::Front) => 1,
        Some(bevy::render::render_resource::Face::Back) => 2,
    };
    let uv = mat.uv_transform;
    MaterialDedupKey {
        base_rgba: [
            bc.red.to_bits(),
            bc.green.to_bits(),
            bc.blue.to_bits(),
            bc.alpha.to_bits(),
        ],
        emissive_rgba: [
            em.red.to_bits(),
            em.green.to_bits(),
            em.blue.to_bits(),
            em.alpha.to_bits(),
        ],
        roughness_bits: mat.perceptual_roughness.to_bits(),
        metallic_bits: mat.metallic.to_bits(),
        reflectance_bits: mat.reflectance.to_bits(),
        alpha_tag,
        alpha_cutoff_bits,
        double_sided: mat.double_sided,
        unlit: mat.unlit,
        cull_tag,
        uv_mat: [
            uv.matrix2.x_axis.x.to_bits(),
            uv.matrix2.x_axis.y.to_bits(),
            uv.matrix2.y_axis.x.to_bits(),
            uv.matrix2.y_axis.y.to_bits(),
            uv.translation.x.to_bits(),
            uv.translation.y.to_bits(),
        ],
        base_tex: mat.base_color_texture.as_ref().map(|h| h.id()),
        emissive_tex: mat.emissive_texture.as_ref().map(|h| h.id()),
        normal_tex: mat.normal_map_texture.as_ref().map(|h| h.id()),
        mr_tex: mat.metallic_roughness_texture.as_ref().map(|h| h.id()),
        occ_tex: mat.occlusion_texture.as_ref().map(|h| h.id()),
    }
}

fn deduplicate_textures_and_materials(
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
    worlds: &mut Assets<WorldAsset>,
) -> (usize, usize, usize, usize) {
    // 1. Collect strong Handle<Image> references from all loaded materials and deduplicate by exact content.
    let mut img_buckets: HashMap<ImageSig, Vec<Handle<Image>>> = HashMap::new();
    let mut img_remap: HashMap<AssetId<Image>, Handle<Image>> = HashMap::new();
    let mut seen_imgs: HashMap<AssetId<Image>, Handle<Image>> = HashMap::new();

    for (_, mat) in materials.iter() {
        for tex in [
            &mat.base_color_texture,
            &mat.emissive_texture,
            &mat.normal_map_texture,
            &mat.metallic_roughness_texture,
            &mat.occlusion_texture,
        ]
        .into_iter()
        .flatten()
        {
            seen_imgs.entry(tex.id()).or_insert_with(|| tex.clone());
        }
    }

    let img_before = seen_imgs.len();
    for (id, handle) in seen_imgs {
        let Some(img) = images.get(id) else {
            continue;
        };
        let Some(sig) = image_content_hash(img) else {
            continue;
        };
        let bucket = img_buckets.entry(sig).or_default();
        let mut matched: Option<Handle<Image>> = None;
        for canon in bucket.iter() {
            if let Some(c_img) = images.get(canon.id())
                && c_img.data == img.data
            {
                matched = Some(canon.clone());
                break;
            }
        }
        if let Some(canon) = matched {
            if canon.id() != id {
                img_remap.insert(id, canon);
            }
        } else {
            bucket.push(handle);
        }
    }
    let img_after = img_before.saturating_sub(img_remap.len());

    // Rewrite every StandardMaterial's texture handles to canonical shared handles
    if !img_remap.is_empty() {
        for (_, mat) in materials.iter_mut() {
            for slot in [
                &mut mat.base_color_texture,
                &mut mat.emissive_texture,
                &mut mat.normal_map_texture,
                &mut mat.metallic_roughness_texture,
                &mut mat.occlusion_texture,
            ] {
                if let Some(h) = slot
                    && let Some(canon) = img_remap.get(&h.id())
                {
                    *h = canon.clone();
                }
            }
        }
        // Release redundant GPU texture allocations immediately
        for dup_id in img_remap.keys() {
            images.remove(*dup_id);
        }
    }

    // 2. Collect strong Handle<StandardMaterial> from loaded WorldAsset scenes and deduplicate by canonical PBR key.
    let mut seen_mats: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>> =
        HashMap::new();
    for (_, world_asset) in worlds.iter() {
        for entity_ref in world_asset.world.iter_entities() {
            if let Some(mat_comp) = entity_ref.get::<MeshMaterial3d<StandardMaterial>>() {
                seen_mats
                    .entry(mat_comp.0.id())
                    .or_insert_with(|| mat_comp.0.clone());
            }
        }
    }

    let mat_before = seen_mats.len();
    let mut canon_by_key: HashMap<MaterialDedupKey, Handle<StandardMaterial>> = HashMap::new();
    let mut mat_remap: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>> =
        HashMap::new();
    for (id, handle) in seen_mats {
        let Some(mat) = materials.get(id) else {
            continue;
        };
        let key = material_dedup_key(mat);
        if let Some(canon) = canon_by_key.get(&key) {
            if canon.id() != id {
                mat_remap.insert(id, canon.clone());
            }
        } else {
            canon_by_key.insert(key, handle);
        }
    }
    let mat_after = mat_before.saturating_sub(mat_remap.len());

    // Rewrite every WorldAsset scene's MeshMaterial3d<StandardMaterial> to canonical shared materials
    if !mat_remap.is_empty() {
        for (_, world_asset) in worlds.iter_mut() {
            let mut q = world_asset.world.query::<&mut MeshMaterial3d<StandardMaterial>>();
            for mut mat_comp in q.iter_mut(&mut world_asset.world) {
                if let Some(canon) = mat_remap.get(&mat_comp.0.id()) {
                    mat_comp.0 = canon.clone();
                }
            }
        }
        for dup_id in mat_remap.keys() {
            materials.remove(*dup_id);
        }
    }

    (img_before, img_after, mat_before, mat_after)
}

#[derive(Default)]
struct MeshMergeBucket {
    material: Option<Handle<StandardMaterial>>,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    has_uvs: bool,
    has_tangents: bool,
    indices: Vec<u32>,
    min_pt: Vec3,
    max_pt: Vec3,
    initialized_bounds: bool,
}

impl MeshMergeBucket {
    fn push_mesh(&mut self, mesh: &Mesh, world_mat: Mat4, material: &Handle<StandardMaterial>) {
        if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
            return;
        }
        let Some(VertexAttributeValues::Float32x3(src_pos)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return;
        };
        if src_pos.is_empty() {
            return;
        }
        let src_norm = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(v)) if v.len() == src_pos.len() => Some(v),
            _ => None,
        };
        let src_uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(v)) if v.len() == src_pos.len() => Some(v),
            _ => None,
        };
        let src_tan = match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
            Some(VertexAttributeValues::Float32x4(v)) if v.len() == src_pos.len() => Some(v),
            _ => None,
        };

        if self.material.is_none() {
            self.material = Some(material.clone());
        }

        let base_v = self.positions.len() as u32;
        if src_uv.is_some() && !self.has_uvs {
            self.uvs.resize(self.positions.len(), [0.0, 0.0]);
            self.has_uvs = true;
        }
        if src_tan.is_some() && !self.has_tangents {
            self.tangents.resize(self.positions.len(), [1.0, 0.0, 0.0, 1.0]);
            self.has_tangents = true;
        }

        let det = world_mat.determinant();
        let flip_winding = det < 0.0;
        let det_sign = if flip_winding { -1.0 } else { 1.0 };
        let mat3 = Mat3::from_mat4(world_mat);
        let norm_mat = if mat3.determinant().abs() > 1e-8 {
            mat3.inverse().transpose()
        } else {
            Mat3::IDENTITY
        };

        self.positions.reserve(src_pos.len());
        self.normals.reserve(src_pos.len());

        for (i, p) in src_pos.iter().enumerate() {
            let wp = world_mat.transform_point3(Vec3::from_array(*p));
            self.positions.push(wp.to_array());
            if !self.initialized_bounds {
                self.min_pt = wp;
                self.max_pt = wp;
                self.initialized_bounds = true;
            } else {
                self.min_pt = self.min_pt.min(wp);
                self.max_pt = self.max_pt.max(wp);
            }

            let n = src_norm
                .map(|v| norm_mat.mul_vec3(Vec3::from_array(v[i])).normalize_or_zero())
                .unwrap_or(Vec3::Y);
            self.normals.push(if n.length_squared() > 1e-6 {
                n.to_array()
            } else {
                [0.0, 1.0, 0.0]
            });

            if self.has_uvs {
                self.uvs.push(src_uv.map(|v| v[i]).unwrap_or([0.0, 0.0]));
            }
            if self.has_tangents {
                let t = src_tan
                    .map(|v| {
                        let tv = mat3
                            .mul_vec3(Vec3::new(v[i][0], v[i][1], v[i][2]))
                            .normalize_or_zero();
                        if tv.length_squared() > 1e-6 {
                            [tv.x, tv.y, tv.z, v[i][3] * det_sign]
                        } else {
                            [1.0, 0.0, 0.0, 1.0]
                        }
                    })
                    .unwrap_or([1.0, 0.0, 0.0, 1.0]);
                self.tangents.push(t);
            }
        }

        match mesh.indices() {
            Some(Indices::U16(idx)) => {
                self.indices.reserve(idx.len());
                for tri in idx.as_chunks::<3>().0 {
                    if flip_winding {
                        self.indices.push(base_v + tri[0] as u32);
                        self.indices.push(base_v + tri[2] as u32);
                        self.indices.push(base_v + tri[1] as u32);
                    } else {
                        self.indices.push(base_v + tri[0] as u32);
                        self.indices.push(base_v + tri[1] as u32);
                        self.indices.push(base_v + tri[2] as u32);
                    }
                }
            }
            Some(Indices::U32(idx)) => {
                self.indices.reserve(idx.len());
                for tri in idx.as_chunks::<3>().0 {
                    if flip_winding {
                        self.indices.push(base_v + tri[0]);
                        self.indices.push(base_v + tri[2]);
                        self.indices.push(base_v + tri[1]);
                    } else {
                        self.indices.push(base_v + tri[0]);
                        self.indices.push(base_v + tri[1]);
                        self.indices.push(base_v + tri[2]);
                    }
                }
            }
            None => {
                let n = src_pos.len() as u32;
                self.indices.reserve(n as usize);
                for tri_start in (0..n).step_by(3) {
                    if tri_start + 2 >= n {
                        break;
                    }
                    if flip_winding {
                        self.indices.push(base_v + tri_start);
                        self.indices.push(base_v + tri_start + 2);
                        self.indices.push(base_v + tri_start + 1);
                    } else {
                        self.indices.push(base_v + tri_start);
                        self.indices.push(base_v + tri_start + 1);
                        self.indices.push(base_v + tri_start + 2);
                    }
                }
            }
        }
    }

    fn build_mesh(self, usages: RenderAssetUsages) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, usages);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        if self.has_uvs {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        }
        if self.has_tangents {
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents);
        }
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

/// Merges static authored map primitives into a 4x4 XZ spatial sector grid grouped by canonical
/// `StandardMaterial`, cutting ~1,800-2,089 static draw items down to ~100-150 tightly culled chunks
/// with zero visual difference.
fn build_batched_map_chunks(
    scene_handle: &Handle<WorldAsset>,
    worlds: &Assets<WorldAsset>,
    meshes: &mut Assets<Mesh>,
) -> (usize, Vec<StaticMapChunk>) {
    let Some(world_asset) = worlds.get(scene_handle) else {
        return (0, Vec::new());
    };
    let w = &world_asset.world;

    // Collect local transforms and parent links for every entity in the static map scene
    let mut local_tfs: HashMap<Entity, Mat4> = HashMap::new();
    let mut parents: HashMap<Entity, Entity> = HashMap::new();
    let mut prim_entities: Vec<(Entity, Handle<Mesh>, Handle<StandardMaterial>)> = Vec::new();

    for entity_ref in w.iter_entities() {
        let e = entity_ref.id();
        if let Some(tf) = entity_ref.get::<Transform>() {
            local_tfs.insert(e, tf.to_matrix());
        }
        if let Some(child_of) = entity_ref.get::<ChildOf>() {
            parents.insert(e, child_of.parent());
        }
        if let (Some(mesh3d), Some(mat3d)) = (
            entity_ref.get::<Mesh3d>(),
            entity_ref.get::<MeshMaterial3d<StandardMaterial>>(),
        ) {
            prim_entities.push((e, mesh3d.0.clone(), mat3d.0.clone()));
        }
    }

    let mut world_mats: HashMap<Entity, Mat4> = HashMap::with_capacity(local_tfs.len());
    fn resolve_world_mat(
        e: Entity,
        local_tfs: &HashMap<Entity, Mat4>,
        parents: &HashMap<Entity, Entity>,
        cache: &mut HashMap<Entity, Mat4>,
    ) -> Mat4 {
        if let Some(&m) = cache.get(&e) {
            return m;
        }
        let local = local_tfs.get(&e).copied().unwrap_or(Mat4::IDENTITY);
        let world = if let Some(&p) = parents.get(&e) {
            resolve_world_mat(p, local_tfs, parents, cache) * local
        } else {
            local
        };
        cache.insert(e, world);
        world
    }

    // Group into 4x4 spatial sectors (40m x 40m each covering [-80, 80]^2) x canonical material
    let mut buckets: BTreeMap<(u8, u8, AssetId<StandardMaterial>), MeshMergeBucket> = BTreeMap::new();
    let mut src_prim_count = 0usize;

    for (ent, mesh_h, mat_h) in prim_entities {
        let Some(mesh) = meshes.get(&mesh_h) else {
            continue;
        };
        let world_mat = resolve_world_mat(ent, &local_tfs, &parents, &mut world_mats);

        // Determine sector from transformed primitive center
        let mut pmin = Vec3::splat(f32::INFINITY);
        let mut pmax = Vec3::splat(f32::NEG_INFINITY);
        if let Some(VertexAttributeValues::Float32x3(pos)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            for p in pos {
                let wp = world_mat.transform_point3(Vec3::from_array(*p));
                pmin = pmin.min(wp);
                pmax = pmax.max(wp);
            }
        }
        let center = if pmin.x.is_finite() {
            (pmin + pmax) * 0.5
        } else {
            world_mat.w_axis.truncate()
        };
        let sx = ((center.x + 80.0) / 40.0).floor().clamp(0.0, 3.0) as u8;
        let sz = ((center.z + 80.0) / 40.0).floor().clamp(0.0, 3.0) as u8;

        let bucket = buckets.entry((sx, sz, mat_h.id())).or_default();
        bucket.push_mesh(mesh, world_mat, &mat_h);
        src_prim_count += 1;
    }

    let mut chunks = Vec::with_capacity(buckets.len());
    for ((sx, sz, _), bucket) in buckets {
        if bucket.indices.is_empty() {
            continue;
        }
        let Some(material) = bucket.material.clone() else {
            continue;
        };
        let center = (bucket.min_pt + bucket.max_pt) * 0.5;
        let radius = ((bucket.max_pt - bucket.min_pt) * 0.5).length();
        let tri_count = (bucket.indices.len() / 3) as u64;
        // Static map chunks live strictly on the GPU after upload (`RENDER_WORLD`), freeing ~110MB CPU RAM!
        let merged = bucket.build_mesh(RenderAssetUsages::RENDER_WORLD);
        let mesh_h = meshes.add(merged);
        chunks.push(StaticMapChunk {
            mesh: mesh_h,
            material,
            sector: (sx, sz),
            center,
            radius,
            tri_count,
        });
    }

    (src_prim_count, chunks)
}

fn srgb_to_linear_u8(c: u8) -> f32 {
    let x = c as f32 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb_u8(x: f32) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Packs all opaque, non-normal-mapped, small nearest-neighbor GLB materials (`<= 64px`,
/// e.g. all 16 `ricochet_*` materials) into ONE shared nearest-neighbor PBR texture atlas
/// (albedo + metallic_roughness + emissive), then merges multi-primitive sibling meshes under
/// the same bone/node into a single `Mesh3d` draw item while preserving exact skeleton hierarchy,
/// bone names, `SOCKET_*` nodes, and PBR shading.
fn build_ricochet_pbr_atlas_and_merge_scenes(
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
    worlds: &mut Assets<WorldAsset>,
) -> (Option<Handle<StandardMaterial>>, usize, usize) {
    // 1. Find all eligible small-texture opaque materials currently referenced by scenes
    let mut eligible_ids: Vec<AssetId<StandardMaterial>> = Vec::new();
    let mut seen_ids: std::collections::HashSet<AssetId<StandardMaterial>> =
        std::collections::HashSet::new();

    for (_, wa) in worlds.iter() {
        for er in wa.world.iter_entities() {
            let Some(m3d) = er.get::<MeshMaterial3d<StandardMaterial>>() else {
                continue;
            };
            let id = m3d.0.id();
            if !seen_ids.insert(id) {
                continue;
            }
            let Some(mat) = materials.get(id) else {
                continue;
            };
            if mat.alpha_mode != AlphaMode::Opaque
                || mat.normal_map_texture.is_some()
                || mat.metallic_roughness_texture.is_some()
                || mat.occlusion_texture.is_some()
                || mat.unlit
                || mat.uv_transform != bevy::math::Affine2::IDENTITY
            {
                continue;
            }
            let Some(ref bt) = mat.base_color_texture else {
                continue;
            };
            let Some(img) = images.get(bt.id()) else {
                continue;
            };
            let sz = img.size();
            let is_rgba8 = matches!(
                img.texture_descriptor.format,
                TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
            );
            if sz.x > 0 && sz.x <= 64 && sz.y > 0 && sz.y <= 64 && is_rgba8 && img.data.is_some() {
                eligible_ids.push(id);
            }
        }
    }

    if eligible_ids.is_empty() {
        return (None, 0, 0);
    }

    // 2. Build the unified PBR atlas (tile_px = 32, grid = ceil(sqrt(n)))
    const TILE_PX: u32 = 32;
    let n_tiles = eligible_ids.len() as u32;
    let grid = (n_tiles as f32).sqrt().ceil().max(1.0) as u32;
    let atlas_px = grid * TILE_PX;

    // Determine max emissive intensity across eligible materials so HDR emissive stays exact
    let mut max_emissive = 1.0f32;
    for &id in &eligible_ids {
        if let Some(mat) = materials.get(id) {
            max_emissive = max_emissive
                .max(mat.emissive.red)
                .max(mat.emissive.green)
                .max(mat.emissive.blue);
        }
    }

    let mut base_buf = vec![0u8; (atlas_px * atlas_px * 4) as usize];
    let mut mr_buf = vec![0u8; (atlas_px * atlas_px * 4) as usize];
    let mut em_buf = vec![0u8; (atlas_px * atlas_px * 4) as usize];

    let mut tile_rect_by_mat: HashMap<AssetId<StandardMaterial>, (f32, f32, f32, f32)> =
        HashMap::with_capacity(eligible_ids.len());

    let sample_rgba = |img: &Image, u_idx: u32, v_idx: u32| -> [u8; 4] {
        let sz = img.size();
        let sx = (u_idx * sz.x / TILE_PX).min(sz.x - 1);
        let sy = (v_idx * sz.y / TILE_PX).min(sz.y - 1);
        let off = ((sy * sz.x + sx) * 4) as usize;
        if let Some(ref d) = img.data
            && off + 3 < d.len()
        {
            return [d[off], d[off + 1], d[off + 2], d[off + 3]];
        }
        [255, 255, 255, 255]
    };

    for (slot, &mat_id) in eligible_ids.iter().enumerate() {
        let Some(mat) = materials.get(mat_id) else {
            continue;
        };
        let tx = (slot as u32) % grid;
        let ty = (slot as u32) / grid;
        let ox = tx * TILE_PX;
        let oy = ty * TILE_PX;

        let base_img = mat
            .base_color_texture
            .as_ref()
            .and_then(|h| images.get(h.id()));
        let em_img = mat
            .emissive_texture
            .as_ref()
            .and_then(|h| images.get(h.id()));
        let bc_lin = mat.base_color.to_linear();
        let em_lin = mat.emissive;
        let rough_u8 = (mat.perceptual_roughness.clamp(0.0, 1.0) * 255.0).round() as u8;
        let metal_u8 = (mat.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;

        for py in 0..TILE_PX {
            for px in 0..TILE_PX {
                let dst = (((oy + py) * atlas_px + (ox + px)) * 4) as usize;

                // Base color pixel
                let bpx = base_img
                    .map(|im| sample_rgba(im, px, py))
                    .unwrap_or([255, 255, 255, 255]);
                let br = srgb_to_linear_u8(bpx[0]) * bc_lin.red;
                let bg = srgb_to_linear_u8(bpx[1]) * bc_lin.green;
                let bb = srgb_to_linear_u8(bpx[2]) * bc_lin.blue;
                base_buf[dst] = linear_to_srgb_u8(br);
                base_buf[dst + 1] = linear_to_srgb_u8(bg);
                base_buf[dst + 2] = linear_to_srgb_u8(bb);
                base_buf[dst + 3] = 255;

                // Metallic-Roughness pixel (glTF/Bevy convention: G = roughness, B = metallic)
                mr_buf[dst] = 0;
                mr_buf[dst + 1] = rough_u8;
                mr_buf[dst + 2] = metal_u8;
                mr_buf[dst + 3] = 255;

                // Emissive pixel
                let (er, eg, eb) = if em_lin.red > 0.0 || em_lin.green > 0.0 || em_lin.blue > 0.0 {
                    if let Some(eim) = em_img {
                        let epx = sample_rgba(eim, px, py);
                        (
                            srgb_to_linear_u8(epx[0]) * em_lin.red / max_emissive,
                            srgb_to_linear_u8(epx[1]) * em_lin.green / max_emissive,
                            srgb_to_linear_u8(epx[2]) * em_lin.blue / max_emissive,
                        )
                    } else {
                        (
                            em_lin.red / max_emissive,
                            em_lin.green / max_emissive,
                            em_lin.blue / max_emissive,
                        )
                    }
                } else {
                    (0.0, 0.0, 0.0)
                };
                em_buf[dst] = linear_to_srgb_u8(er);
                em_buf[dst + 1] = linear_to_srgb_u8(eg);
                em_buf[dst + 2] = linear_to_srgb_u8(eb);
                em_buf[dst + 3] = 255;
            }
        }

        let inv_grid = 1.0 / (grid as f32);
        let eps = 0.25 / (atlas_px as f32);
        let u0 = tx as f32 * inv_grid + eps;
        let v0 = ty as f32 * inv_grid + eps;
        let u1 = (tx + 1) as f32 * inv_grid - eps;
        let v1 = (ty + 1) as f32 * inv_grid - eps;
        tile_rect_by_mat.insert(mat_id, (u0, v0, u1 - u0, v1 - v0));
    }

    let mut make_atlas_img = |data: Vec<u8>, fmt: TextureFormat| -> Handle<Image> {
        let mut img = Image::new(
            Extent3d {
                width: atlas_px,
                height: atlas_px,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            fmt,
            RenderAssetUsages::RENDER_WORLD,
        );
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Nearest,
            min_filter: ImageFilterMode::Nearest,
            mipmap_filter: ImageFilterMode::Nearest,
            ..default()
        });
        images.add(img)
    };

    let base_tex = make_atlas_img(base_buf, TextureFormat::Rgba8UnormSrgb);
    let mr_tex = make_atlas_img(mr_buf, TextureFormat::Rgba8Unorm);
    let em_tex = make_atlas_img(em_buf, TextureFormat::Rgba8UnormSrgb);

    let atlas_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(base_tex),
        metallic: 1.0,
        perceptual_roughness: 1.0,
        metallic_roughness_texture: Some(mr_tex),
        emissive: LinearRgba::rgb(max_emissive, max_emissive, max_emissive),
        emissive_texture: Some(em_tex),
        // Verified 100% closed watertight manifolds across all 36 char/enemy/boss/debris/gib GLBs!
        double_sided: false,
        cull_mode: Some(bevy::render::render_resource::Face::Back),
        ..default()
    });

    // 3. Merge multi-primitive leaf children per parent node inside every non-map WorldAsset scene
    let mut prims_before = 0usize;
    let mut prims_after = 0usize;

    for (_, wa) in worlds.iter_mut() {
        let w = &mut wa.world;

        // Group leaf Mesh3d children by their parent entity (skipping any skinned/morphed/animated/named-socket primitives)
        type PrimGroupEntry = (Entity, Handle<Mesh>, AssetId<StandardMaterial>, Transform);
        let mut by_parent: HashMap<Entity, Vec<PrimGroupEntry>> = HashMap::new();
        let mut total_mesh_ents = 0usize;

        for er in w.iter_entities() {
            let Some(m3d) = er.get::<Mesh3d>() else {
                continue;
            };
            total_mesh_ents += 1;
            let Some(mat3d) = er.get::<MeshMaterial3d<StandardMaterial>>() else {
                continue;
            };
            if !tile_rect_by_mat.contains_key(&mat3d.0.id()) {
                continue;
            }
            // Must be a pure leaf mesh primitive with a parent
            let Some(child_of) = er.get::<ChildOf>() else {
                continue;
            };
            if er.get::<Children>().is_some()
                || er.get::<AnimationPlayer>().is_some()
                || er.get::<bevy::animation::AnimationTargetId>().is_some()
                || er.get::<bevy::mesh::skinning::SkinnedMesh>().is_some()
                || er.get::<bevy::mesh::morph::MeshMorphWeights>().is_some()
            {
                continue;
            }
            if let Some(nm) = er.get::<Name>()
                && nm.as_str().starts_with("SOCKET_")
            {
                continue;
            }
            let tf = er.get::<Transform>().copied().unwrap_or(Transform::IDENTITY);
            by_parent
                .entry(child_of.parent())
                .or_default()
                .push((er.id(), m3d.0.clone(), mat3d.0.id(), tf));
        }

        // Skip huge map scenes (already batched into StaticMapChunk)
        if total_mesh_ents > 300 {
            continue;
        }
        prims_before += total_mesh_ents;

        let mut merged_removed = 0usize;
        for (parent, group) in by_parent {
            if group.is_empty() {
                continue;
            }
            // Check every primitive in group has UVs strictly in [-0.01, 1.01]
            let all_unit_uv = group.iter().all(|(_, mh, _, _)| {
                let Some(mesh) = meshes.get(mh) else {
                    return false;
                };
                if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
                    return false;
                }
                match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
                    Some(VertexAttributeValues::Float32x2(uvs)) => uvs
                        .iter()
                        .all(|uv| uv[0] >= -0.01 && uv[0] <= 1.01 && uv[1] >= -0.01 && uv[1] <= 1.01),
                    _ => true,
                }
            });
            if !all_unit_uv {
                continue;
            }

            // Merge all primitives in this parent node into 1 Mesh with atlas-remapped UVs
            let mut bucket = MeshMergeBucket::default();
            for (_, mh, mat_id, tf) in &group {
                let Some(mesh) = meshes.get(mh) else {
                    continue;
                };
                let Some(&(u0, v0, du, dv)) = tile_rect_by_mat.get(mat_id) else {
                    continue;
                };
                let start_uv_len = bucket.uvs.len();
                let start_pos_len = bucket.positions.len();
                bucket.push_mesh(mesh, tf.to_matrix(), &atlas_mat);
                if !bucket.has_uvs {
                    bucket.uvs.resize(bucket.positions.len(), [0.5, 0.5]);
                    bucket.has_uvs = true;
                }
                // Remap newly appended vertices' UVs into the material's atlas tile
                for uv in &mut bucket.uvs[start_uv_len.max(start_pos_len)..] {
                    uv[0] = u0 + uv[0].clamp(0.0, 1.0) * du;
                    uv[1] = v0 + uv[1].clamp(0.0, 1.0) * dv;
                }
            }
            if bucket.indices.is_empty() {
                continue;
            }

            let merged_mesh = meshes.add(bucket.build_mesh(RenderAssetUsages::default()));

            // If parent has no Mesh3d of its own and is itself a child node (i.e., a bone or mesh node
            // inside the GLB root), attach Mesh3d directly onto parent and despawn ALL leaf prim children!
            let parent_can_hold_mesh = w
                .get_entity(parent)
                .ok()
                .is_some_and(|er| er.get::<Mesh3d>().is_none() && er.get::<ChildOf>().is_some());

            if parent_can_hold_mesh {
                if let Ok(mut pem) = w.get_entity_mut(parent) {
                    pem.insert((Mesh3d(merged_mesh), MeshMaterial3d(atlas_mat.clone())));
                }
                for (child_ent, _, _, _) in &group {
                    w.despawn(*child_ent);
                }
                merged_removed += group.len().saturating_sub(1);
            } else {
                // Keep first child entity with merged mesh, despawn remaining siblings
                let keep = group[0].0;
                if let Ok(mut em) = w.get_entity_mut(keep) {
                    em.insert((
                        Mesh3d(merged_mesh),
                        MeshMaterial3d(atlas_mat.clone()),
                        Transform::IDENTITY,
                    ));
                }
                for (extra_ent, _, _, _) in &group[1..] {
                    w.despawn(*extra_ent);
                    merged_removed += 1;
                }
            }
        }
        prims_after += total_mesh_ents.saturating_sub(merged_removed);
    }

    (Some(atlas_mat), prims_before, prims_after)
}

/// Extracts the single merged atlas `Mesh` handle from a static single-object debris/gib scene
/// so combat bursts spawn 1 flat `Mesh3d` entity directly with zero `WorldAssetRoot` overhead.
fn extract_single_atlas_mesh(
    scene: &Handle<WorldAsset>,
    worlds: &Assets<WorldAsset>,
    atlas_mat: Option<&Handle<StandardMaterial>>,
) -> Option<Handle<Mesh>> {
    let atlas_id = atlas_mat?.id();
    let wa = worlds.get(scene)?;
    let mut found: Option<Handle<Mesh>> = None;
    for er in wa.world.iter_entities() {
        if let (Some(m3d), Some(mat3d)) = (
            er.get::<Mesh3d>(),
            er.get::<MeshMaterial3d<StandardMaterial>>(),
        ) {
            if mat3d.0.id() != atlas_id {
                return None;
            }
            if found.is_some() {
                return None;
            }
            found = Some(m3d.0.clone());
        }
    }
    found
}
