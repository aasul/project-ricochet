#![allow(dead_code)]

use crate::arena::ArenaArchetype;
use crate::enemies::EnemyKind;
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

pub const VERTICAL_MANIFEST_REL: &str = "vertical/manifest.json";
pub const VERTICAL_CONTACT_GAUNTLET_GLB: &str = "vertical/actors/player_gauntlets_contact.glb";

pub const VERTICAL_MAP_VISUAL_GLBS: [(ArenaArchetype, &str); 4] = [
    (ArenaArchetype::SunkenFoundry, "vertical/maps/sunken_foundry.glb"),
    (ArenaArchetype::TwinCraterYard, "vertical/maps/twin_crater_yard.glb"),
    (ArenaArchetype::SkybridgeCitadel, "vertical/maps/skybridge_citadel.glb"),
    (ArenaArchetype::PillarColosseum, "vertical/maps/pillar_colosseum.glb"),
];

pub const VERTICAL_MAP_COLLISION_GLBS: [(ArenaArchetype, &str); 4] = [
    (
        ArenaArchetype::SunkenFoundry,
        "vertical/collision/sunken_foundry.glb",
    ),
    (
        ArenaArchetype::TwinCraterYard,
        "vertical/collision/twin_crater_yard.glb",
    ),
    (
        ArenaArchetype::SkybridgeCitadel,
        "vertical/collision/skybridge_citadel.glb",
    ),
    (
        ArenaArchetype::PillarColosseum,
        "vertical/collision/pillar_colosseum.glb",
    ),
];

pub const VERTICAL_LOD_GLBS: [(EnemyKind, &str); 4] = [
    (EnemyKind::Swarmer, "vertical/actors/lod/swarmer.glb"),
    (EnemyKind::Brute, "vertical/actors/lod/brute.glb"),
    (EnemyKind::Stalker, "vertical/actors/lod/enemy_stalker.glb"),
    (
        EnemyKind::Shieldbearer,
        "vertical/actors/lod/enemy_shieldbearer.glb",
    ),
];

/// Exact 101 first-person parkour clip names present on all 9 viewmodel GLBs and `player_gauntlets_contact.glb`.
pub const FP_PK_CLIP_NAMES: [&str; 101] = [
    "pk_climb_up",
    "pk_mantle_chest",
    "pk_surface_approach",
    "pk_grip_left",
    "pk_grip_right",
    "pk_attach_both",
    "pk_climb_down",
    "pk_climb_left",
    "pk_climb_right",
    "pk_hang",
    "pk_hang_one_handed",
    "pk_reach_higher",
    "pk_reposition_hands",
    "pk_climb_pull",
    "pk_pillar_front",
    "pk_pillar_alternate",
    "pk_pillar_lateral",
    "pk_pillar_cylinder",
    "pk_pillar_next_face",
    "pk_corner_external",
    "pk_corner_internal",
    "pk_pillar_top_reach",
    "pk_pillar_top_out",
    "pk_pillar_launch",
    "pk_grip_fail",
    "pk_climb_release",
    "pk_fall_away",
    "pk_jump_away",
    "pk_emergency_grab",
    "pk_missed_grip_recovery",
    "pk_mantle_low",
    "pk_mantle_waist",
    "pk_ledge_overhead",
    "pk_hang_to_mantle",
    "pk_running_mantle",
    "pk_sprinting_mantle",
    "pk_airborne_ledge",
    "pk_falling_ledge_recovery",
    "pk_sideways_ledge",
    "pk_one_handed_ledge",
    "pk_grapple_to_ledge",
    "pk_dash_to_ledge",
    "pk_ledge_release",
    "pk_vault_low",
    "pk_vault_running",
    "pk_vault_sprinting",
    "pk_vault_one_handed",
    "pk_vault_two_handed",
    "pk_vault_directional",
    "pk_vault_to_air",
    "pk_vault_to_land",
    "pk_wall_run_left_entry",
    "pk_wall_run_right_entry",
    "pk_wall_run_left",
    "pk_wall_run_right",
    "pk_wall_run_accelerate",
    "pk_wall_run_release",
    "pk_wall_run_jump",
    "pk_wall_run_to_grapple",
    "pk_wall_run_to_mantle",
    "pk_wall_run_to_dash",
    "pk_wall_kick_front",
    "pk_wall_kick_left",
    "pk_wall_kick_right",
    "pk_wall_jump_backward",
    "pk_wall_jump_upward",
    "pk_wall_jump_directional",
    "pk_wall_jump_recovery",
    "pk_slide_entry",
    "pk_slide_hold",
    "pk_slide_left",
    "pk_slide_right",
    "pk_slide_recovery",
    "pk_slide_to_jump",
    "pk_slide_to_attack",
    "pk_air_speed",
    "pk_air_adjust_left",
    "pk_air_adjust_right",
    "pk_air_fall",
    "pk_air_controlled_descent",
    "pk_land_light",
    "pk_land_heavy",
    "pk_land_momentum",
    "pk_land_to_sprint",
    "pk_land_to_attack",
    "pk_pillar_launch_attack",
    "pk_climb_to_meteor",
    "pk_wall_run_to_meteor",
    "pk_wall_jump_melee",
    "pk_grapple_air",
    "pk_grapple_hang",
    "pk_grapple_to_climb",
    "pk_grapple_to_mantle",
    "pk_climb_to_dash",
    "pk_air_parry",
    "pk_air_melee_left",
    "pk_air_melee_right",
    "pk_hang_guard_right",
    "pk_elevated_glory_entry",
    "pk_air_glory_entry",
    "pk_traversal_interrupt",
];

/// Type-safe index into `FP_PK_CLIP_NAMES` (and `GauntletPkClips::nodes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
#[repr(usize)]
pub enum FpPkClip {
    ClimbUp = 0,
    MantleChest = 1,
    SurfaceApproach = 2,
    GripLeft = 3,
    GripRight = 4,
    AttachBoth = 5,
    ClimbDown = 6,
    ClimbLeft = 7,
    ClimbRight = 8,
    Hang = 9,
    HangOneHanded = 10,
    ReachHigher = 11,
    RepositionHands = 12,
    ClimbPull = 13,
    PillarFront = 14,
    PillarAlternate = 15,
    PillarLateral = 16,
    PillarCylinder = 17,
    PillarNextFace = 18,
    CornerExternal = 19,
    CornerInternal = 20,
    PillarTopReach = 21,
    PillarTopOut = 22,
    PillarLaunch = 23,
    GripFail = 24,
    ClimbRelease = 25,
    FallAway = 26,
    JumpAway = 27,
    EmergencyGrab = 28,
    MissedGripRecovery = 29,
    MantleLow = 30,
    MantleWaist = 31,
    LedgeOverhead = 32,
    HangToMantle = 33,
    RunningMantle = 34,
    SprintingMantle = 35,
    AirborneLedge = 36,
    FallingLedgeRecovery = 37,
    SidewaysLedge = 38,
    OneHandedLedge = 39,
    GrappleToLedge = 40,
    DashToLedge = 41,
    LedgeRelease = 42,
    VaultLow = 43,
    VaultRunning = 44,
    VaultSprinting = 45,
    VaultOneHanded = 46,
    VaultTwoHanded = 47,
    VaultDirectional = 48,
    VaultToAir = 49,
    VaultToLand = 50,
    WallRunLeftEntry = 51,
    WallRunRightEntry = 52,
    WallRunLeft = 53,
    WallRunRight = 54,
    WallRunAccelerate = 55,
    WallRunRelease = 56,
    WallRunJump = 57,
    WallRunToGrapple = 58,
    WallRunToMantle = 59,
    WallRunToDash = 60,
    WallKickFront = 61,
    WallKickLeft = 62,
    WallKickRight = 63,
    WallJumpBackward = 64,
    WallJumpUpward = 65,
    WallJumpDirectional = 66,
    WallJumpRecovery = 67,
    SlideEntry = 68,
    SlideHold = 69,
    SlideLeft = 70,
    SlideRight = 71,
    SlideRecovery = 72,
    SlideToJump = 73,
    SlideToAttack = 74,
    AirSpeed = 75,
    AirAdjustLeft = 76,
    AirAdjustRight = 77,
    AirFall = 78,
    AirControlledDescent = 79,
    LandLight = 80,
    LandHeavy = 81,
    LandMomentum = 82,
    LandToSprint = 83,
    LandToAttack = 84,
    PillarLaunchAttack = 85,
    ClimbToMeteor = 86,
    WallRunToMeteor = 87,
    WallJumpMelee = 88,
    GrappleAir = 89,
    GrappleHang = 90,
    GrappleToClimb = 91,
    GrappleToMantle = 92,
    ClimbToDash = 93,
    AirParry = 94,
    AirMeleeLeft = 95,
    AirMeleeRight = 96,
    HangGuardRight = 97,
    ElevatedGloryEntry = 98,
    AirGloryEntry = 99,
    TraversalInterrupt = 100,
}

impl FpPkClip {
    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn name(self) -> &'static str {
        FP_PK_CLIP_NAMES[self as usize]
    }

    #[inline]
    pub const fn is_surface_contact(self) -> bool {
        matches!(
            self,
            Self::ClimbUp
                | Self::MantleChest
                | Self::SurfaceApproach
                | Self::GripLeft
                | Self::GripRight
                | Self::AttachBoth
                | Self::ClimbDown
                | Self::ClimbLeft
                | Self::ClimbRight
                | Self::Hang
                | Self::HangOneHanded
                | Self::ReachHigher
                | Self::RepositionHands
                | Self::ClimbPull
                | Self::PillarFront
                | Self::PillarAlternate
                | Self::PillarLateral
                | Self::PillarCylinder
                | Self::PillarNextFace
                | Self::CornerExternal
                | Self::CornerInternal
                | Self::PillarTopReach
                | Self::PillarTopOut
                | Self::EmergencyGrab
                | Self::MantleLow
                | Self::MantleWaist
                | Self::LedgeOverhead
                | Self::HangToMantle
                | Self::RunningMantle
                | Self::SprintingMantle
                | Self::AirborneLedge
                | Self::FallingLedgeRecovery
                | Self::SidewaysLedge
                | Self::OneHandedLedge
                | Self::GrappleToLedge
                | Self::DashToLedge
                | Self::VaultLow
                | Self::VaultRunning
                | Self::VaultSprinting
                | Self::VaultOneHanded
                | Self::VaultTwoHanded
                | Self::VaultDirectional
                | Self::WallRunLeftEntry
                | Self::WallRunRightEntry
                | Self::WallRunLeft
                | Self::WallRunRight
                | Self::WallRunAccelerate
                | Self::WallRunToMantle
                | Self::WallKickFront
                | Self::WallKickLeft
                | Self::WallKickRight
                | Self::GrappleHang
                | Self::GrappleToClimb
                | Self::GrappleToMantle
                | Self::HangGuardRight
        )
    }

    #[inline]
    pub const fn is_looping(self) -> bool {
        matches!(
            self,
            Self::ClimbUp
                | Self::ClimbDown
                | Self::ClimbLeft
                | Self::ClimbRight
                | Self::Hang
                | Self::HangOneHanded
                | Self::PillarFront
                | Self::PillarAlternate
                | Self::PillarLateral
                | Self::PillarCylinder
                | Self::WallRunLeft
                | Self::WallRunRight
                | Self::WallRunAccelerate
                | Self::SlideHold
                | Self::SlideLeft
                | Self::SlideRight
                | Self::AirSpeed
                | Self::AirFall
                | Self::AirControlledDescent
                | Self::HangGuardRight
        )
    }
}

/// Core 14 elevated pursuit clips present on all 13 enemy/boss rigs.
pub const ENEMY_CORE_PK_CLIP_NAMES: [&str; 14] = [
    "pk_elevated_approach",
    "pk_look_up",
    "pk_reach_up",
    "pk_climb_attempt",
    "pk_ledge_grab",
    "pk_platform_pull",
    "pk_elevated_jump",
    "pk_elevated_land",
    "pk_climb_fail",
    "pk_elevated_fall",
    "pk_air_impact",
    "pk_attack_above",
    "pk_attack_after_climb",
    "pk_climb_to_combat",
];

/// 21 support/brace + collapse clips present on Shieldbearer, Brute, Swarmer, and Stalker.
pub const ENEMY_SUPPORT_PK_CLIP_NAMES: [&str; 21] = [
    "pk_brace_wall",
    "pk_lower_center",
    "pk_support_crouch",
    "pk_support_load",
    "pk_support_hold",
    "pk_support_shift",
    "pk_support_balance",
    "pk_support_overload",
    "pk_support_impact",
    "pk_support_stumble",
    "pk_support_collapse",
    "pk_collapse_support_removed",
    "pk_collapse_knockaway",
    "pk_collapse_partial",
    "pk_collapse_full",
    "pk_collapse_fall_low",
    "pk_collapse_fall_high",
    "pk_collapse_collision",
    "pk_collapse_ragdoll",
    "pk_collapse_recover",
    "pk_collapse_to_combat",
];

/// 19 stack-climb + upper-attacker clips present on Brute, Swarmer, and Stalker.
pub const ENEMY_STACK_PK_CLIP_NAMES: [&str; 19] = [
    "pk_stack_approach",
    "pk_stack_grab",
    "pk_stack_place_hands",
    "pk_stack_step_on",
    "pk_stack_pull",
    "pk_stack_over_shoulders",
    "pk_stack_reposition_feet",
    "pk_stack_higher_reach",
    "pk_stack_layer_transition",
    "pk_stack_platform_exit",
    "pk_stack_launch",
    "pk_stack_lost_support",
    "pk_upper_balance",
    "pk_upper_reach",
    "pk_upper_ledge_grab",
    "pk_upper_lunge",
    "pk_upper_jump",
    "pk_upper_attack",
    "pk_upper_fall",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
pub enum EnemyPkClip {
    // Core 14
    ElevatedApproach,
    LookUp,
    ReachUp,
    ClimbAttempt,
    LedgeGrab,
    PlatformPull,
    ElevatedJump,
    ElevatedLand,
    ClimbFail,
    ElevatedFall,
    AirImpact,
    AttackAbove,
    AttackAfterClimb,
    ClimbToCombat,
    // Support & collapse (21)
    BraceWall,
    LowerCenter,
    SupportCrouch,
    SupportLoad,
    SupportHold,
    SupportShift,
    SupportBalance,
    SupportOverload,
    SupportImpact,
    SupportStumble,
    SupportCollapse,
    CollapseSupportRemoved,
    CollapseKnockaway,
    CollapsePartial,
    CollapseFull,
    CollapseFallLow,
    CollapseFallHigh,
    CollapseCollision,
    CollapseRagdoll,
    CollapseRecover,
    CollapseToCombat,
    // Stack & upper (19)
    StackApproach,
    StackGrab,
    StackPlaceHands,
    StackStepOn,
    StackPull,
    StackOverShoulders,
    StackRepositionFeet,
    StackHigherReach,
    StackLayerTransition,
    StackPlatformExit,
    StackLaunch,
    StackLostSupport,
    UpperBalance,
    UpperReach,
    UpperLedgeGrab,
    UpperLunge,
    UpperJump,
    UpperAttack,
    UpperFall,
}

impl EnemyPkClip {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ElevatedApproach => "pk_elevated_approach",
            Self::LookUp => "pk_look_up",
            Self::ReachUp => "pk_reach_up",
            Self::ClimbAttempt => "pk_climb_attempt",
            Self::LedgeGrab => "pk_ledge_grab",
            Self::PlatformPull => "pk_platform_pull",
            Self::ElevatedJump => "pk_elevated_jump",
            Self::ElevatedLand => "pk_elevated_land",
            Self::ClimbFail => "pk_climb_fail",
            Self::ElevatedFall => "pk_elevated_fall",
            Self::AirImpact => "pk_air_impact",
            Self::AttackAbove => "pk_attack_above",
            Self::AttackAfterClimb => "pk_attack_after_climb",
            Self::ClimbToCombat => "pk_climb_to_combat",
            Self::BraceWall => "pk_brace_wall",
            Self::LowerCenter => "pk_lower_center",
            Self::SupportCrouch => "pk_support_crouch",
            Self::SupportLoad => "pk_support_load",
            Self::SupportHold => "pk_support_hold",
            Self::SupportShift => "pk_support_shift",
            Self::SupportBalance => "pk_support_balance",
            Self::SupportOverload => "pk_support_overload",
            Self::SupportImpact => "pk_support_impact",
            Self::SupportStumble => "pk_support_stumble",
            Self::SupportCollapse => "pk_support_collapse",
            Self::CollapseSupportRemoved => "pk_collapse_support_removed",
            Self::CollapseKnockaway => "pk_collapse_knockaway",
            Self::CollapsePartial => "pk_collapse_partial",
            Self::CollapseFull => "pk_collapse_full",
            Self::CollapseFallLow => "pk_collapse_fall_low",
            Self::CollapseFallHigh => "pk_collapse_fall_high",
            Self::CollapseCollision => "pk_collapse_collision",
            Self::CollapseRagdoll => "pk_collapse_ragdoll",
            Self::CollapseRecover => "pk_collapse_recover",
            Self::CollapseToCombat => "pk_collapse_to_combat",
            Self::StackApproach => "pk_stack_approach",
            Self::StackGrab => "pk_stack_grab",
            Self::StackPlaceHands => "pk_stack_place_hands",
            Self::StackStepOn => "pk_stack_step_on",
            Self::StackPull => "pk_stack_pull",
            Self::StackOverShoulders => "pk_stack_over_shoulders",
            Self::StackRepositionFeet => "pk_stack_reposition_feet",
            Self::StackHigherReach => "pk_stack_higher_reach",
            Self::StackLayerTransition => "pk_stack_layer_transition",
            Self::StackPlatformExit => "pk_stack_platform_exit",
            Self::StackLaunch => "pk_stack_launch",
            Self::StackLostSupport => "pk_stack_lost_support",
            Self::UpperBalance => "pk_upper_balance",
            Self::UpperReach => "pk_upper_reach",
            Self::UpperLedgeGrab => "pk_upper_ledge_grab",
            Self::UpperLunge => "pk_upper_lunge",
            Self::UpperJump => "pk_upper_jump",
            Self::UpperAttack => "pk_upper_attack",
            Self::UpperFall => "pk_upper_fall",
        }
    }

    pub const fn is_looping(self) -> bool {
        matches!(
            self,
            Self::ElevatedApproach
                | Self::LookUp
                | Self::BraceWall
                | Self::SupportCrouch
                | Self::SupportHold
                | Self::SupportBalance
                | Self::StackApproach
                | Self::UpperBalance
        )
    }
}

// ============================================================================
// Typed Serde Schema for `assets/vertical/manifest.json`
// ============================================================================

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalManifestFile {
    pub schema_version: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_vm_yaw")]
    pub viewmodel_parent_yaw_radians: f32,
    #[serde(default)]
    pub modules: Vec<VerticalMapModule>,
    #[serde(default)]
    pub maps: Vec<VerticalMapManifest>,
    #[serde(default)]
    pub actors: Vec<VerticalActorManifest>,
}

fn default_fps() -> u32 {
    24
}

fn default_vm_yaw() -> f32 {
    std::f32::consts::PI
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalMapManifest {
    pub id: String,
    pub file: String,
    pub collision_file: String,
    #[serde(default)]
    pub modules: Vec<VerticalMapModule>,
    pub zone: VerticalMapZone,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalMapZone {
    pub approach: [f32; 3],
    pub stacking: [f32; 3],
    #[serde(default)]
    pub collapse_bounds_m: [f32; 3],
    #[serde(default)]
    pub rejoin_landmark: String,
    pub grapple: [f32; 3],
    #[serde(default)]
    pub waypoints: Vec<[f32; 3]>,
    #[serde(default)]
    pub segment_modes: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalBoxVolume {
    pub center: [f32; 3],
    pub size_m: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalMapModule {
    pub id: String,
    pub module: String,
    pub origin: [f32; 3],
    pub size_m: [f32; 3],
    #[serde(default)]
    pub surfaces: Vec<VerticalSurface>,
    #[serde(default)]
    pub collision: Vec<VerticalCollision>,
    #[serde(default)]
    pub ledge: Vec<[f32; 3]>,
    #[serde(default)]
    pub mantle_target: Option<[f32; 3]>,
    #[serde(default)]
    pub top_out: Option<[f32; 3]>,
    #[serde(default)]
    pub vault_bounds: Vec<[f32; 3]>,
    #[serde(default)]
    pub clearance: Option<VerticalBoxVolume>,
    #[serde(default)]
    pub enemy_approach: Option<[f32; 3]>,
    #[serde(default)]
    pub stacking_region: Option<VerticalBoxVolume>,
    #[serde(default)]
    pub support_surface: Option<VerticalBoxVolume>,
    #[serde(default)]
    pub safe_exit: Option<[f32; 3]>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalSurface {
    pub id: String,
    #[serde(default)]
    pub modes: Vec<String>,
    #[serde(default = "default_surface_geometry")]
    pub geometry: String,
    #[serde(default)]
    pub normal: Option<[f32; 3]>,
    #[serde(default)]
    pub boundary: Vec<[f32; 3]>,
    #[serde(default)]
    pub axis: Option<[f32; 3]>,
    #[serde(default)]
    pub radius_m: Option<f32>,
    #[serde(default)]
    pub grab_radius_m: Option<f32>,
    #[serde(default)]
    pub climb_height_range_m: Option<[f32; 2]>,
    #[serde(default = "default_hand_inset")]
    pub hand_contact_inset_m: f32,
}

fn default_surface_geometry() -> String {
    "planar".to_string()
}

fn default_hand_inset() -> f32 {
    0.055
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalCollision {
    pub id: String,
    pub shape: String,
    #[serde(default)]
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub size_m: Option<[f32; 3]>,
    #[serde(default = "default_col_surface")]
    pub surface: String,
}

fn default_col_surface() -> String {
    "ricochet".to_string()
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalActorManifest {
    pub id: String,
    pub file: String,
    #[serde(default)]
    pub skeleton: String,
    #[serde(default)]
    pub clips: Vec<VerticalClipManifest>,
    #[serde(default)]
    pub sockets: Vec<VerticalSocketManifest>,
    #[serde(default)]
    pub lod: Option<String>,
    #[serde(default)]
    pub contact_variant: Option<String>,
    #[serde(default)]
    pub can_climb_formation: bool,
    #[serde(default)]
    pub can_support_formation: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalHandPhase {
    pub phase: String,
    pub start: u32,
    pub end: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalGripReference {
    pub frame: u32,
    pub point: [f32; 3],
    #[serde(default = "default_normal_neg_z")]
    pub surface_normal: [f32; 3],
    #[serde(default = "default_wrist_offset")]
    pub wrist_to_contact_m: f32,
    #[serde(default = "default_quat_xyzw")]
    pub wrist_rotation_xyzw: [f32; 4],
    #[serde(default = "default_finger_curl")]
    pub finger_curl_radians: f32,
}

fn default_normal_neg_z() -> [f32; 3] {
    [0.0, 0.0, -1.0]
}

fn default_wrist_offset() -> f32 {
    0.095
}

fn default_quat_xyzw() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn default_finger_curl() -> f32 {
    0.55
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalFootPlacement {
    #[serde(default)]
    pub event: String,
    #[serde(default)]
    pub frame: u32,
    #[serde(default)]
    pub reference_node: String,
    #[serde(default)]
    pub normal_hint: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalClipManifest {
    pub id: String,
    #[serde(default)]
    pub duration_s: f32,
    #[serde(default)]
    pub frames: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub r#loop: bool,
    #[serde(default)]
    pub entry_pose: String,
    #[serde(default)]
    pub exit_pose: String,
    #[serde(default)]
    pub compatible_transitions: Vec<String>,
    #[serde(default)]
    pub events: HashMap<String, f32>,
    #[serde(default)]
    pub hand_phases_frames: HashMap<String, Vec<VerticalHandPhase>>,
    #[serde(default)]
    pub grip_references: HashMap<String, Vec<VerticalGripReference>>,
    #[serde(default)]
    pub interruptible_frames: Vec<u32>,
    #[serde(default)]
    pub reference_eye_track: Vec<[f32; 3]>,
    #[serde(default)]
    pub reference_eye_yaw_rad: Vec<f32>,
    #[serde(default)]
    pub requires_runtime_ik: bool,
    #[serde(default)]
    pub runtime_mode: Option<String>,
    #[serde(default)]
    pub foot_placements: Vec<VerticalFootPlacement>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VerticalSocketManifest {
    pub id: String,
    pub bone: String,
    pub translation: [f32; 3],
    pub kind: String,
    #[serde(default)]
    pub normal: [f32; 3],
    #[serde(default = "default_quat_xyzw")]
    pub rotation: [f32; 4],
    #[serde(default)]
    pub radius_m: f32,
    #[serde(default)]
    pub usable_dimensions_m: Option<[f32; 2]>,
    #[serde(default)]
    pub compatible_states: Vec<String>,
}

// ============================================================================
// Runtime VerticalRegistry Resource
// ============================================================================

#[derive(Resource, Clone, Debug, Default)]
pub struct VerticalRegistry {
    pub manifest: Option<VerticalManifestFile>,
    maps_by_archetype: HashMap<ArenaArchetype, usize>,
    actors_by_id: HashMap<String, usize>,
    fp_clips_by_name: HashMap<String, VerticalClipManifest>,
    enemy_clips_by_kind: HashMap<EnemyKind, HashMap<String, VerticalClipManifest>>,
    enemy_sockets_by_kind: HashMap<EnemyKind, Vec<VerticalSocketManifest>>,
    fp_sockets: Vec<VerticalSocketManifest>,
}

impl VerticalRegistry {
    pub fn load_from_assets_dir(assets_dir: &str) -> Self {
        let path = Path::new(assets_dir).join(VERTICAL_MANIFEST_REL);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            info!(
                "Vertical combat manifest not found at {}; running with milestone asset baseline",
                path.display()
            );
            return Self::default();
        };
        match serde_json::from_str::<VerticalManifestFile>(&raw) {
            Ok(parsed) => {
                let reg = Self::from_manifest(parsed);
                info!(
                    "Loaded vertical combat manifest: {} actors, {} maps, {} kit modules, {} FP pk_* clips",
                    reg.actor_count(),
                    reg.map_count(),
                    reg.module_count(),
                    reg.fp_clips_by_name.len(),
                );
                reg
            }
            Err(err) => {
                warn!(
                    "Failed to parse vertical manifest `{}`: {err}; falling back to milestone baseline",
                    path.display()
                );
                Self::default()
            }
        }
    }

    pub fn from_manifest(manifest: VerticalManifestFile) -> Self {
        let mut maps_by_archetype = HashMap::new();
        for (idx, m) in manifest.maps.iter().enumerate() {
            if let Some(arch) = map_id_to_archetype(&m.id) {
                maps_by_archetype.insert(arch, idx);
            }
        }
        let mut actors_by_id = HashMap::new();
        let mut fp_clips_by_name = HashMap::new();
        let mut fp_sockets = Vec::new();
        let mut enemy_clips_by_kind: HashMap<EnemyKind, HashMap<String, VerticalClipManifest>> =
            HashMap::new();
        let mut enemy_sockets_by_kind: HashMap<EnemyKind, Vec<VerticalSocketManifest>> =
            HashMap::new();

        for (idx, a) in manifest.actors.iter().enumerate() {
            actors_by_id.insert(a.id.clone(), idx);
            if a.id == "player_gauntlets" {
                for c in &a.clips {
                    fp_clips_by_name.insert(c.id.clone(), c.clone());
                }
                fp_sockets = a.sockets.clone();
            }
            if let Some(kind) = actor_id_to_enemy_kind(&a.id) {
                let map = enemy_clips_by_kind.entry(kind).or_default();
                for c in &a.clips {
                    map.insert(c.id.clone(), c.clone());
                }
                enemy_sockets_by_kind.insert(kind, a.sockets.clone());
            }
        }

        Self {
            manifest: Some(manifest),
            maps_by_archetype,
            actors_by_id,
            fp_clips_by_name,
            enemy_clips_by_kind,
            enemy_sockets_by_kind,
            fp_sockets,
        }
    }

    #[inline]
    pub fn is_available(&self) -> bool {
        self.manifest.is_some()
    }

    pub fn actor_count(&self) -> usize {
        self.manifest.as_ref().map(|m| m.actors.len()).unwrap_or(0)
    }

    pub fn map_count(&self) -> usize {
        self.manifest.as_ref().map(|m| m.maps.len()).unwrap_or(0)
    }

    pub fn module_count(&self) -> usize {
        self.manifest.as_ref().map(|m| m.modules.len()).unwrap_or(0)
    }

    pub fn map_for_archetype(&self, arch: ArenaArchetype) -> Option<&VerticalMapManifest> {
        let idx = *self.maps_by_archetype.get(&arch)?;
        self.manifest.as_ref()?.maps.get(idx)
    }

    pub fn actor_by_id(&self, id: &str) -> Option<&VerticalActorManifest> {
        let idx = *self.actors_by_id.get(id)?;
        self.manifest.as_ref()?.actors.get(idx)
    }

    pub fn fp_clip(&self, clip: FpPkClip) -> Option<&VerticalClipManifest> {
        self.fp_clips_by_name.get(clip.name())
    }

    pub fn fp_clip_duration(&self, clip: FpPkClip) -> f32 {
        self.fp_clip(clip)
            .map(|c| c.duration_s.max(0.12))
            .unwrap_or(0.55)
    }

    pub fn fp_sockets(&self) -> &[VerticalSocketManifest] {
        &self.fp_sockets
    }

    pub fn enemy_clip(&self, kind: EnemyKind, clip: EnemyPkClip) -> Option<&VerticalClipManifest> {
        self.enemy_clips_by_kind.get(&kind)?.get(clip.name())
    }

    pub fn enemy_clip_duration(&self, kind: EnemyKind, clip: EnemyPkClip) -> f32 {
        self.enemy_clip(kind, clip)
            .map(|c| c.duration_s.max(0.18))
            .unwrap_or(0.65)
    }

    pub fn enemy_sockets(&self, kind: EnemyKind) -> &[VerticalSocketManifest] {
        self.enemy_sockets_by_kind
            .get(&kind)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn can_climb_formation(&self, kind: EnemyKind) -> bool {
        let Some(id) = enemy_kind_to_actor_id(kind) else {
            return false;
        };
        self.actor_by_id(id)
            .map(|a| a.can_climb_formation)
            .unwrap_or(false)
    }

    pub fn can_support_formation(&self, kind: EnemyKind) -> bool {
        let Some(id) = enemy_kind_to_actor_id(kind) else {
            return false;
        };
        self.actor_by_id(id)
            .map(|a| a.can_support_formation)
            .unwrap_or(false)
    }
}

pub fn map_id_to_archetype(id: &str) -> Option<ArenaArchetype> {
    match id {
        "sunken_foundry" => Some(ArenaArchetype::SunkenFoundry),
        "twin_crater_yard" => Some(ArenaArchetype::TwinCraterYard),
        "skybridge_citadel" => Some(ArenaArchetype::SkybridgeCitadel),
        "pillar_colosseum" => Some(ArenaArchetype::PillarColosseum),
        _ => None,
    }
}

pub fn actor_id_to_enemy_kind(id: &str) -> Option<EnemyKind> {
    match id {
        "swarmer" => Some(EnemyKind::Swarmer),
        "brute" => Some(EnemyKind::Brute),
        "volatile_orb" => Some(EnemyKind::VolatileOrb),
        "enemy_stalker" => Some(EnemyKind::Stalker),
        "enemy_shieldbearer" => Some(EnemyKind::Shieldbearer),
        "enemy_mortar" => Some(EnemyKind::Bombardier),
        "enemy_siphon" => Some(EnemyKind::SiphonWeaver),
        "enemy_splitter" => Some(EnemyKind::Splitter),
        "enemy_phaser" => Some(EnemyKind::Phaser),
        "boss_warden" => Some(EnemyKind::IronWarden),
        "boss_overlord" => Some(EnemyKind::RicochetOverlord),
        "boss_cryo_archon" => Some(EnemyKind::CryoArchon),
        "boss_apex_colossus" => Some(EnemyKind::ApexColossus),
        _ => None,
    }
}

pub fn enemy_kind_to_actor_id(kind: EnemyKind) -> Option<&'static str> {
    Some(match kind {
        EnemyKind::Swarmer => "swarmer",
        EnemyKind::Brute => "brute",
        EnemyKind::VolatileOrb => "volatile_orb",
        EnemyKind::Stalker => "enemy_stalker",
        EnemyKind::Shieldbearer => "enemy_shieldbearer",
        EnemyKind::Bombardier => "enemy_mortar",
        EnemyKind::SiphonWeaver => "enemy_siphon",
        EnemyKind::Splitter => "enemy_splitter",
        EnemyKind::Phaser => "enemy_phaser",
        EnemyKind::IronWarden => "boss_warden",
        EnemyKind::RicochetOverlord => "boss_overlord",
        EnemyKind::CryoArchon => "boss_cryo_archon",
        EnemyKind::ApexColossus => "boss_apex_colossus",
    })
}

/// Converts a `milestone/characters/<id>.glb` path into `vertical/actors/<id>.glb` when
/// vertical combat assets are loaded.
pub fn vertical_actor_path_for_milestone(milestone_path: &str) -> Option<&'static str> {
    match milestone_path {
        "milestone/characters/player_gauntlets.glb" => {
            Some("vertical/actors/player_gauntlets.glb")
        }
        "milestone/characters/char_reaper_claws.glb" => {
            Some("vertical/actors/char_reaper_claws.glb")
        }
        "milestone/characters/char_volt_tethers.glb" => {
            Some("vertical/actors/char_volt_tethers.glb")
        }
        "milestone/characters/char_colossus_hammers.glb" => {
            Some("vertical/actors/char_colossus_hammers.glb")
        }
        "milestone/characters/char_bastion_shield.glb" => {
            Some("vertical/actors/char_bastion_shield.glb")
        }
        "milestone/characters/char_vulcan_pilebunker.glb" => {
            Some("vertical/actors/char_vulcan_pilebunker.glb")
        }
        "milestone/characters/mod_pilebunker_lances.glb" => {
            Some("vertical/actors/mod_pilebunker_lances.glb")
        }
        "milestone/characters/mod_gravity_palms.glb" => {
            Some("vertical/actors/mod_gravity_palms.glb")
        }
        "milestone/characters/mod_arc_knuckles.glb" => {
            Some("vertical/actors/mod_arc_knuckles.glb")
        }
        "milestone/characters/swarmer.glb" => Some("vertical/actors/swarmer.glb"),
        "milestone/characters/brute.glb" => Some("vertical/actors/brute.glb"),
        "milestone/characters/volatile_orb.glb" => Some("vertical/actors/volatile_orb.glb"),
        "milestone/characters/enemy_stalker.glb" => Some("vertical/actors/enemy_stalker.glb"),
        "milestone/characters/enemy_shieldbearer.glb" => {
            Some("vertical/actors/enemy_shieldbearer.glb")
        }
        "milestone/characters/enemy_mortar.glb" => Some("vertical/actors/enemy_mortar.glb"),
        "milestone/characters/enemy_siphon.glb" => Some("vertical/actors/enemy_siphon.glb"),
        "milestone/characters/enemy_splitter.glb" => Some("vertical/actors/enemy_splitter.glb"),
        "milestone/characters/enemy_phaser.glb" => Some("vertical/actors/enemy_phaser.glb"),
        "milestone/characters/boss_warden.glb" => Some("vertical/actors/boss_warden.glb"),
        "milestone/characters/boss_overlord.glb" => Some("vertical/actors/boss_overlord.glb"),
        "milestone/characters/boss_cryo_archon.glb" => {
            Some("vertical/actors/boss_cryo_archon.glb")
        }
        "milestone/characters/boss_apex_colossus.glb" => {
            Some("vertical/actors/boss_apex_colossus.glb")
        }
        _ => None,
    }
}

// ============================================================================
// World-Space Traversal Geometry Derived from Vertical Map Modules
// ============================================================================

#[derive(Clone, Debug)]
pub enum SurfaceShape {
    Planar {
        center: Vec3,
        normal: Vec3,
        tangent_u: Vec3,
        half_width: f32,
        min_y: f32,
        max_y: f32,
    },
    Cylinder {
        origin: Vec3,
        radius_m: f32,
        grab_radius_m: f32,
        min_y: f32,
        max_y: f32,
    },
}

#[derive(Clone, Debug)]
pub struct WorldVerticalSurface {
    pub id: String,
    pub module_id: String,
    pub shape: SurfaceShape,
    pub allows_climb: bool,
    pub allows_wall_run: bool,
    pub allows_mantle: bool,
    pub allows_vault: bool,
    pub is_pillar: bool,
    pub hand_contact_inset_m: f32,
}

#[derive(Clone, Debug)]
pub struct WorldLedge {
    pub module_id: String,
    pub edge_a: Vec3,
    pub edge_b: Vec3,
    pub outward_normal: Vec3,
    pub mantle_target: Vec3,
    pub top_out: Vec3,
    pub can_vault: bool,
    pub clearance_center: Vec3,
    pub clearance_size: Vec3,
}

#[derive(Clone, Debug)]
pub struct WorldStackingZone {
    pub module_id: String,
    pub approach_point: Vec3,
    pub stacking_center: Vec3,
    pub stacking_size: Vec3,
    pub support_top_center: Vec3,
    pub support_top_size: Vec3,
    pub safe_exit: Vec3,
}

/// Builds world-space surfaces, ledges, and enemy stacking zones from a map's vertical manifest.
pub fn extract_world_vertical_geometry(
    map: &VerticalMapManifest,
) -> (
    Vec<WorldVerticalSurface>,
    Vec<WorldLedge>,
    Vec<WorldStackingZone>,
) {
    let mut surfaces = Vec::new();
    let mut ledges = Vec::new();
    let mut stacking_zones = Vec::new();

    for mod_spec in &map.modules {
        let origin = Vec3::from_array(mod_spec.origin);
        let is_pillar = mod_spec.module.contains("pillar")
            || mod_spec.module.contains("pier")
            || mod_spec.module.contains("reactor_support")
            || mod_spec.id == "bearing_column";

        for s in &mod_spec.surfaces {
            let allows_climb = s.modes.iter().any(|m| m == "climb");
            let allows_wall_run = s.modes.iter().any(|m| m == "wall_run");
            let allows_mantle = s.modes.iter().any(|m| m == "mantle" || m == "ledge");
            let allows_vault = s.modes.iter().any(|m| m == "vault");

            let shape = if s.geometry == "cylinder" {
                let r = s.radius_m.unwrap_or(mod_spec.size_m[0] * 0.5).max(0.35);
                let gr = s.grab_radius_m.unwrap_or(r + 0.06).max(r);
                let [min_h, max_h] = s.climb_height_range_m.unwrap_or([0.25, mod_spec.size_m[1]]);
                SurfaceShape::Cylinder {
                    origin,
                    radius_m: r,
                    grab_radius_m: gr,
                    min_y: origin.y + min_h,
                    max_y: origin.y + max_h,
                }
            } else {
                let n = s
                    .normal
                    .map(Vec3::from_array)
                    .unwrap_or(Vec3::Z)
                    .normalize_or_zero();
                let normal = if n.length_squared() > 0.01 { n } else { Vec3::Z };
                let tangent_u = Vec3::Y.cross(normal).normalize_or_zero();
                let tangent_u = if tangent_u.length_squared() > 0.01 {
                    tangent_u
                } else {
                    Vec3::X
                };

                let (center, half_width, min_y, max_y) = if !s.boundary.is_empty() {
                    let mut sum = Vec3::ZERO;
                    let mut min_u = f32::INFINITY;
                    let mut max_u = f32::NEG_INFINITY;
                    let mut lo_y = f32::INFINITY;
                    let mut hi_y = f32::NEG_INFINITY;
                    for pt in &s.boundary {
                        let wp = origin + Vec3::from_array(*pt);
                        sum += wp;
                        let u = (wp - origin).dot(tangent_u);
                        min_u = min_u.min(u);
                        max_u = max_u.max(u);
                        lo_y = lo_y.min(wp.y);
                        hi_y = hi_y.max(wp.y);
                    }
                    let c = sum / s.boundary.len() as f32;
                    let hw = ((max_u - min_u) * 0.5).max(0.45);
                    if let Some([ch0, ch1]) = s.climb_height_range_m {
                        lo_y = lo_y.min(origin.y + ch0);
                        hi_y = hi_y.max(origin.y + ch1);
                    }
                    (c, hw, lo_y, hi_y)
                } else {
                    let [ch0, ch1] = s.climb_height_range_m.unwrap_or([0.2, mod_spec.size_m[1]]);
                    let c = origin
                        + Vec3::Y * ((ch0 + ch1) * 0.5)
                        + normal * (mod_spec.size_m[2] * 0.5);
                    (c, (mod_spec.size_m[0] * 0.5).max(0.5), origin.y + ch0, origin.y + ch1)
                };

                SurfaceShape::Planar {
                    center,
                    normal,
                    tangent_u,
                    half_width,
                    min_y,
                    max_y,
                }
            };

            surfaces.push(WorldVerticalSurface {
                id: s.id.clone(),
                module_id: mod_spec.id.clone(),
                shape,
                allows_climb,
                allows_wall_run,
                allows_mantle,
                allows_vault,
                is_pillar,
                hand_contact_inset_m: s.hand_contact_inset_m,
            });
        }

        if mod_spec.ledge.len() >= 2 {
            let edge_a = origin + Vec3::from_array(mod_spec.ledge[0]);
            let edge_b = origin + Vec3::from_array(mod_spec.ledge[1]);
            let mantle_target = mod_spec
                .mantle_target
                .map(|v| origin + Vec3::from_array(v))
                .unwrap_or_else(|| (edge_a + edge_b) * 0.5 + Vec3::Y * 0.25);
            let top_out = mod_spec
                .top_out
                .map(|v| origin + Vec3::from_array(v))
                .unwrap_or(mantle_target);
            let mid = (edge_a + edge_b) * 0.5;
            let raw_n = Vec3::new(mid.x - mantle_target.x, 0.0, mid.z - mantle_target.z);
            let outward_normal = if raw_n.length_squared() > 0.001 {
                raw_n.normalize()
            } else {
                Vec3::Z
            };
            let (clearance_center, clearance_size) = mod_spec
                .clearance
                .as_ref()
                .map(|c| (origin + Vec3::from_array(c.center), Vec3::from_array(c.size_m)))
                .unwrap_or((mantle_target + Vec3::Y * 0.9, Vec3::new(1.2, 1.7, 1.0)));

            ledges.push(WorldLedge {
                module_id: mod_spec.id.clone(),
                edge_a,
                edge_b,
                outward_normal,
                mantle_target,
                top_out,
                can_vault: !mod_spec.vault_bounds.is_empty(),
                clearance_center,
                clearance_size,
            });
        }

