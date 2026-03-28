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

        if let (Some(stack_reg), Some(supp)) = (&mod_spec.stacking_region, &mod_spec.support_surface)
        {
            stacking_zones.push(WorldStackingZone {
                module_id: mod_spec.id.clone(),
                approach_point: mod_spec
                    .enemy_approach
                    .map(|v| origin + Vec3::from_array(v))
                    .unwrap_or_else(|| origin + Vec3::from_array(stack_reg.center)),
                stacking_center: origin + Vec3::from_array(stack_reg.center),
                stacking_size: Vec3::from_array(stack_reg.size_m),
                support_top_center: origin + Vec3::from_array(supp.center),
                support_top_size: Vec3::from_array(supp.size_m),
                safe_exit: mod_spec
                    .safe_exit
                    .map(|v| origin + Vec3::from_array(v))
                    .unwrap_or(origin + Vec3::Z * 3.0),
            });
        }
    }

    (surfaces, ledges, stacking_zones)
}

#[derive(Clone, Debug)]
pub struct SurfaceHit {
    pub surface_idx: usize,
    pub point: Vec3,
    pub normal: Vec3,
    pub tangent: Vec3,
    pub distance: f32,
    pub is_cylinder: bool,
    pub is_pillar: bool,
    pub min_y: f32,
    pub max_y: f32,
    pub cylinder_origin: Option<Vec3>,
    pub cylinder_radius: f32,
}

/// Projects `pos` onto a finite vertical surface (planar face or cylinder) and returns contact details.
pub fn project_onto_surface(
    surface_idx: usize,
    surf: &WorldVerticalSurface,
    pos: Vec3,
) -> SurfaceHit {
    match surf.shape {
        SurfaceShape::Planar {
            center,
            normal,
            tangent_u,
            half_width,
            min_y,
            max_y,
        } => {
            let rel = pos - center;
            let u = rel.dot(tangent_u).clamp(-half_width, half_width);
            let y = pos.y.clamp(min_y, max_y);
            let point = Vec3::new(
                center.x + tangent_u.x * u,
                y,
                center.z + tangent_u.z * u,
            );
            let signed_d = (pos - point).dot(normal);
            let dist = (pos - point).length();
            SurfaceHit {
                surface_idx,
                point,
                normal: if signed_d < -0.15 { -normal } else { normal },
                tangent: tangent_u,
                distance: dist,
                is_cylinder: false,
                is_pillar: surf.is_pillar,
                min_y,
                max_y,
                cylinder_origin: None,
                cylinder_radius: 0.0,
            }
        }
        SurfaceShape::Cylinder {
            origin,
            radius_m,
            grab_radius_m: _,
            min_y,
            max_y,
        } => {
            let radial = Vec3::new(pos.x - origin.x, 0.0, pos.z - origin.z);
            let n = if radial.length_squared() > 1e-4 {
                radial.normalize()
            } else {
                Vec3::Z
            };
            let tangent = Vec3::Y.cross(n).normalize_or_zero();
            let y = pos.y.clamp(min_y, max_y);
            let point = Vec3::new(origin.x + n.x * radius_m, y, origin.z + n.z * radius_m);
            SurfaceHit {
                surface_idx,
                point,
                normal: n,
                tangent,
                distance: (pos - point).length(),
                is_cylinder: true,
                is_pillar: true,
                min_y,
                max_y,
                cylinder_origin: Some(origin),
                cylinder_radius: radius_m,
            }
        }
    }
}

/// Finds the best reachable climb surface facing the player within `max_dist`.
pub fn find_best_climb_surface(
    surfaces: &[WorldVerticalSurface],
    pos: Vec3,
    facing_fwd: Vec3,
    max_dist: f32,
) -> Option<SurfaceHit> {
    let mut best: Option<(SurfaceHit, f32)> = None;
    let fwd = Vec3::new(facing_fwd.x, 0.0, facing_fwd.z).normalize_or_zero();

    for (idx, surf) in surfaces.iter().enumerate() {
        if !surf.allows_climb {
            continue;
        }
        let hit = project_onto_surface(idx, surf, pos);
        if hit.distance > max_dist {
            continue;
        }
        if pos.y < hit.min_y - 0.85 || pos.y > hit.max_y + 0.55 {
            continue;
        }
        // Player should face roughly toward the surface (`fwd` opposite outward `hit.normal`)
        let approach_dot = fwd.dot(-hit.normal);
        if approach_dot < 0.22 {
            continue;
        }
        let score = approach_dot * 2.0 - hit.distance;
        if best.as_ref().map(|(_, s)| score > *s).unwrap_or(true) {
            best = Some((hit, score));
        }
    }
    best.map(|(h, _)| h)
}

/// Finds the best wall-run surface adjacent to either the left or right side of the player.
/// Returns `(SurfaceHit, wall_side)` where `wall_side < 0.0` is Left wall and `> 0.0` is Right wall.
pub fn find_best_wall_run_surface(
    surfaces: &[WorldVerticalSurface],
    pos: Vec3,
    facing_fwd: Vec3,
    facing_right: Vec3,
    max_dist: f32,
) -> Option<(SurfaceHit, f32)> {
    let mut best: Option<(SurfaceHit, f32, f32)> = None;
    let fwd = Vec3::new(facing_fwd.x, 0.0, facing_fwd.z).normalize_or_zero();
    let right = Vec3::new(facing_right.x, 0.0, facing_right.z).normalize_or_zero();

    for (idx, surf) in surfaces.iter().enumerate() {
        if !surf.allows_wall_run && !surf.allows_climb {
            continue;
        }
        if matches!(surf.shape, SurfaceShape::Cylinder { .. }) {
            continue;
        }
        let hit = project_onto_surface(idx, surf, pos);
        if hit.distance > max_dist {
            continue;
        }
        if pos.y < hit.min_y - 0.5 || pos.y > hit.max_y + 0.4 {
            continue;
        }
        // Wall normal should be mostly perpendicular to player forward (glancing angle)
        let parallel = hit.tangent.dot(fwd).abs();
        if parallel < 0.45 {
            continue;
        }
        // If outward normal points right, wall is on the player's LEFT (-1.0)
        let side_dot = (-hit.normal).dot(right);
        if side_dot.abs() < 0.35 {
            continue;
        }
        let wall_side = if side_dot >= 0.0 { 1.0 } else { -1.0 };
        let mode_bonus = if surf.allows_wall_run { 1.2 } else { 0.0 };
        let score = parallel * 1.5 + mode_bonus - hit.distance;
        if best.as_ref().map(|(_, _, s)| score > *s).unwrap_or(true) {
            best = Some((hit, wall_side, score));
        }
    }
    best.map(|(h, side, _)| (h, side))
}

#[derive(Clone, Debug)]
pub struct LedgeHit {
    pub ledge_idx: usize,
    pub grab_point: Vec3,
    pub outward_normal: Vec3,
    pub mantle_target: Vec3,
    pub top_out: Vec3,
    pub can_vault: bool,
    pub height_delta: f32,
    pub horizontal_dist: f32,
}

/// Finds the best reachable ledge or vault barrier in front of `pos`.
pub fn find_best_ledge(
    ledges: &[WorldLedge],
    pos: Vec3,
    facing_fwd: Vec3,
    max_horiz_dist: f32,
) -> Option<LedgeHit> {
    let mut best: Option<(LedgeHit, f32)> = None;
    let fwd = Vec3::new(facing_fwd.x, 0.0, facing_fwd.z).normalize_or_zero();

    for (idx, ledge) in ledges.iter().enumerate() {
        let ab = ledge.edge_b - ledge.edge_a;
        let ab_len_sq = ab.length_squared().max(1e-5);
        let t = ((pos - ledge.edge_a).dot(ab) / ab_len_sq).clamp(0.0, 1.0);
        let grab_point = ledge.edge_a + ab * t;
        let to_grab = Vec3::new(grab_point.x - pos.x, 0.0, grab_point.z - pos.z);
        let horiz_dist = to_grab.length();
        if horiz_dist > max_horiz_dist {
            continue;
        }
        let height_delta = grab_point.y - (pos.y - 0.95); // relative to player feet
        if !(-0.2..=2.85).contains(&height_delta) {
            continue;
        }
        let dir = to_grab.normalize_or_zero();
        let facing_dot = if horiz_dist > 0.08 {
            fwd.dot(dir)
        } else {
            1.0
        };
        if facing_dot < 0.25 {
            continue;
        }
        let score = facing_dot * 2.0 - horiz_dist - (height_delta - 1.1).abs() * 0.25;
        let candidate = LedgeHit {
            ledge_idx: idx,
            grab_point,
            outward_normal: ledge.outward_normal,
            mantle_target: ledge.mantle_target,
            top_out: ledge.top_out,
            can_vault: ledge.can_vault,
            height_delta,
            horizontal_dist: horiz_dist,
        };
        if best.as_ref().map(|(_, s)| score > *s).unwrap_or(true) {
            best = Some((candidate, score));
        }
    }
    best.map(|(h, _)| h)
}

/// Constructs an orthonormal palm frame `(wrist_pos, palm_rotation)` from a surface contact point,
/// outward surface normal, grip tangent, and authored `wrist_to_contact_m` offset.
pub fn construct_palm_frame(
    contact_point: Vec3,
    outward_normal: Vec3,
    grip_tangent: Vec3,
    wrist_to_contact_m: f32,
) -> (Vec3, Quat) {
    let n = outward_normal.normalize_or_zero();
    let n = if n.length_squared() > 0.01 { n } else { Vec3::Z };
    // Project tangent perpendicular to normal with stable fallback near vertical/curved walls
    let mut t = grip_tangent - n * grip_tangent.dot(n);
    if t.length_squared() < 1e-4 {
        let fallback = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        t = fallback.cross(n);
    }
    let t = t.normalize();
    let b = n.cross(t).normalize();
    let wrist_pos = contact_point + n * wrist_to_contact_m.clamp(0.04, 0.18);
    let rot = Quat::from_mat3(&Mat3::from_cols(t, b, n));
    (wrist_pos, rot)
}

/// Evaluates the active hand phase name (`"approach"`, `"grip"`, `"support"`, `"reposition"`, `"release"`)
/// and normalized blend weight `(0.0..=1.0)` at `time_s` for `"L"` or `"R"`.
pub fn evaluate_hand_phase(
    clip: &VerticalClipManifest,
    side: &str,
    time_s: f32,
) -> (&'static str, f32) {
    let fps = clip.fps.max(1) as f32;
    let total_frames = clip.frames.max(1) as f32;
    let frame = if clip.r#loop {
        (time_s * fps).rem_euclid(total_frames)
    } else {
        (time_s * fps).clamp(0.0, total_frames)
    };
    let Some(phases) = clip.hand_phases_frames.get(side) else {
        return ("free", 0.0);
    };
    for p in phases {
        let s = p.start as f32;
        let e = p.end.max(p.start + 1) as f32;
        if frame >= s && frame <= e {
            let t = ((frame - s) / (e - s)).clamp(0.0, 1.0);
            return match p.phase.as_str() {
                "approach" => ("approach", t * 0.75),
                "grip" => ("grip", 0.75 + t * 0.25),
                "support" => ("support", 1.0),
                "reposition" => ("reposition", 0.15 * (1.0 - (t * std::f32::consts::PI).sin())),
                "release" => ("release", (1.0 - t).clamp(0.0, 1.0)),
                _ => ("free", 0.0),
            };
        }
    }
    ("free", 0.0)
}

/// Detects all authored clip events crossed in `(prev_t, curr_t]`, properly handling
/// loop wrap-around (`curr_t < prev_t`) and large frame steps (`dt > duration`).
pub fn crossed_events_with_wrap(
    events: &HashMap<String, f32>,
    prev_t: f32,
    curr_t: f32,
    duration_s: f32,
    looping: bool,
) -> Vec<&str> {
    let mut fired = Vec::new();
    let dur = duration_s.max(0.001);
    for (name, &ev_t) in events {
        let hit = if prev_t < 0.0 && curr_t >= 0.0 {
            (0.0 <= ev_t && ev_t <= curr_t) || (looping && curr_t >= dur)
        } else if looping {
            let p = prev_t.rem_euclid(dur);
            let c = curr_t.rem_euclid(dur);
            let step = curr_t - prev_t;
            if step >= dur {
                true
            } else if c >= p {
                p < ev_t && ev_t <= c
            } else {
                // Wrapped across loop boundary: (p, dur] U [0, c]
                (p < ev_t && ev_t <= dur) || (0.0 <= ev_t && ev_t <= c)
            }
        } else {
            prev_t < ev_t && ev_t <= curr_t
        };
        if hit {
            fired.push(name.as_str());
        }
    }
    fired
}

// ============================================================================
// Directed Enemy Formation Support Graph (Cycle-Free, Generation-Checked)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportReservation {
    pub climber: Entity,
    pub support: Entity,
    pub socket_id: String,
    pub generation: u32,
    pub layer_depth: u8,
}

#[derive(Resource, Default, Debug)]
pub struct FormationSupportGraph {
    generation: u32,
    /// Map from climber entity -> its active support reservation.
    climber_to_support: HashMap<Entity, SupportReservation>,
    /// Map from support entity -> list of dependent climber entities.
    support_to_climbers: HashMap<Entity, Vec<Entity>>,
}

impl FormationSupportGraph {
    pub fn clear(&mut self) {
        self.climber_to_support.clear();
        self.support_to_climbers.clear();
        self.generation = self.generation.wrapping_add(1);
    }

    /// Maximum simultaneous climbers an enemy archetype can safely support.
    pub fn capacity_for_kind(kind: EnemyKind) -> usize {
        match kind {
            EnemyKind::Brute => 2,
            EnemyKind::Shieldbearer => 2,
            EnemyKind::Swarmer => 1,
            EnemyKind::Stalker => 1,
            _ => 0,
        }
    }

    pub fn active_edge_count(&self) -> usize {
        self.climber_to_support.len()
    }

    pub fn active_support_count(&self) -> usize {
        self.support_to_climbers
            .values()
            .filter(|v| !v.is_empty())
            .count()
    }

    pub fn support_of(&self, climber: Entity) -> Option<&SupportReservation> {
        self.climber_to_support.get(&climber)
    }

    pub fn climbers_on(&self, support: Entity) -> &[Entity] {
        self.support_to_climbers
            .get(&support)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn is_supporting(&self, entity: Entity) -> bool {
        !self.climbers_on(entity).is_empty()
    }

    pub fn iter_reservations(&self) -> impl Iterator<Item = &SupportReservation> {
        self.climber_to_support.values()
    }

    /// Returns true if `ancestor` is reachable by walking support edges starting from `start`.
    fn would_create_cycle(&self, climber: Entity, candidate_support: Entity) -> bool {
        if climber == candidate_support {
            return true;
        }
        let mut cursor = Some(candidate_support);
        let mut visited = HashSet::new();
        while let Some(curr) = cursor {
            if curr == climber {
                return true;
            }
            if !visited.insert(curr) {
                return true;
            }
            cursor = self.climber_to_support.get(&curr).map(|r| r.support);
        }
        false
    }

    /// Computes stack height layer (0 = grounded support, 1 = climbing layer 0, 2 = climbing layer 1).
    pub fn layer_of(&self, entity: Entity) -> u8 {
        let mut depth = 0u8;
        let mut cursor = self.climber_to_support.get(&entity).map(|r| r.support);
        while let Some(sup) = cursor {
            depth = depth.saturating_add(1);
            if depth >= 4 {
                break;
            }
            cursor = self.climber_to_support.get(&sup).map(|r| r.support);
        }
        depth
    }

    /// Attempts to reserve a directed support edge `climber -> support` on `socket_id`.
    /// Rejects self-loops, cycles, stack depth > 2, occupied sockets, and overcapacity assignments.
    pub fn try_reserve(
        &mut self,
        climber: Entity,
        support: Entity,
        support_kind: EnemyKind,
        socket_id: impl Into<String>,
    ) -> Option<SupportReservation> {
        let capacity = Self::capacity_for_kind(support_kind);
        if capacity == 0 {
            return None;
        }
        if self.would_create_cycle(climber, support) {
            return None;
        }
        let support_layer = self.layer_of(support);
        if support_layer >= 2 {
            // Cap formation stack height at 3 actors (layer 0 -> 1 -> 2)
            return None;
        }
        let socket_str = socket_id.into();
        let current_climbers = self.support_to_climbers.entry(support).or_default();
        let already_here = current_climbers.contains(&climber);
        if !already_here && current_climbers.len() >= capacity {
            return None;
        }
        // Prevent two climbers from reserving the exact same socket on the same support
        for &other in current_climbers.iter() {
            if other != climber
                && let Some(res) = self.climber_to_support.get(&other)
                && res.socket_id == socket_str
            {
                return None;
            }
        }

        // Release any previous reservation held by this climber
        self.release_climber(climber);

        self.generation = self.generation.wrapping_add(1);
        let reservation = SupportReservation {
            climber,
            support,
            socket_id: socket_str,
            generation: self.generation,
            layer_depth: support_layer + 1,
        };
        self.climber_to_support
            .insert(climber, reservation.clone());
        self.support_to_climbers
            .entry(support)
            .or_default()
            .push(climber);
        Some(reservation)
    }

    /// Releases a single climber's reservation cleanly.
    pub fn release_climber(&mut self, climber: Entity) {
        if let Some(prev) = self.climber_to_support.remove(&climber)
            && let Some(list) = self.support_to_climbers.get_mut(&prev.support)
        {
            list.retain(|&e| e != climber);
            if list.is_empty() {
                self.support_to_climbers.remove(&prev.support);
            }
        }
    }

    /// Releases `removed_support` (e.g., killed, staggered, knocked back, or despawned) and
    /// cascades through all dependent upper layers in breadth-first layer order.
    /// Returns `(affected_climber, layer_depth)` ordered from lowest dependent layer upward.
    pub fn release_support_and_cascade(&mut self, removed_support: Entity) -> Vec<(Entity, u8)> {
        self.release_climber(removed_support);

        let mut cascaded = Vec::new();
        let mut queue: VecDeque<(Entity, u8)> = VecDeque::new();
        if let Some(direct) = self.support_to_climbers.remove(&removed_support) {
            for c in direct {
                self.climber_to_support.remove(&c);
                queue.push_back((c, 1));
            }
        }

        while let Some((curr, depth)) = queue.pop_front() {
            cascaded.push((curr, depth));
            if let Some(upper) = self.support_to_climbers.remove(&curr) {
                for u in upper {
                    self.climber_to_support.remove(&u);
                    queue.push_back((u, depth.saturating_add(1)));
                }
            }
        }

        cascaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_manifest_parses_all_actors_maps_and_clips() {
        let reg = VerticalRegistry::load_from_assets_dir("assets");
        assert!(
            reg.is_available(),
            "assets/vertical/manifest.json should parse cleanly"
        );
        assert_eq!(reg.actor_count(), 22);
        assert_eq!(reg.map_count(), 4);
        assert_eq!(reg.module_count(), 20);
        assert_eq!(reg.fp_clips_by_name.len(), 101);

        // Verify all 4 arenas map and extract world geometry cleanly
        for arch in [
            ArenaArchetype::SunkenFoundry,
            ArenaArchetype::TwinCraterYard,
            ArenaArchetype::SkybridgeCitadel,
            ArenaArchetype::PillarColosseum,
        ] {
            let map = reg
                .map_for_archetype(arch)
                .unwrap_or_else(|| panic!("Missing vertical map for {arch:?}"));
            let (surfs, ledges, stacks) = extract_world_vertical_geometry(map);
            assert!(
                !surfs.is_empty() && !ledges.is_empty() && !stacks.is_empty(),
                "Map {} missing derived vertical geometry",
                map.id
            );
        }

        // Verify formation flags match handoff contract
        assert!(reg.can_climb_formation(EnemyKind::Swarmer));
        assert!(reg.can_climb_formation(EnemyKind::Stalker));
        assert!(reg.can_climb_formation(EnemyKind::Brute));
        assert!(!reg.can_climb_formation(EnemyKind::Shieldbearer));
        assert!(reg.can_support_formation(EnemyKind::Shieldbearer));
        assert!(!reg.can_support_formation(EnemyKind::VolatileOrb));
    }

    #[test]
    fn event_crossing_handles_loop_wrap_and_large_dt() {
        let mut events = HashMap::new();
        events.insert("grip_L_0".to_string(), 0.0);
        events.insert("release_L_12".to_string(), 0.5);
        events.insert("grip_R_22".to_string(), 0.92);

        // Normal forward step crossing 0.5
        let f1 = crossed_events_with_wrap(&events, 0.45, 0.55, 1.0, true);
        assert_eq!(f1, vec!["release_L_12"]);

        // Wrap crossing 0.92 and 0.0 across loop end (0.88 -> 1.05)
        let mut f2 = crossed_events_with_wrap(&events, 0.88, 1.05, 1.0, true);
        f2.sort();
        assert_eq!(f2, vec!["grip_L_0", "grip_R_22"]);

        // Large step exceeding full clip duration fires all events
        let f3 = crossed_events_with_wrap(&events, 0.1, 1.5, 1.0, true);
        assert_eq!(f3.len(), 3);
    }

    #[test]
    fn palm_frame_and_cylinder_projection_stay_orthonormal_and_finite() {
        let cyl = WorldVerticalSurface {
            id: "ribbed_pillar.wrap".into(),
            module_id: "bearing_column".into(),
            shape: SurfaceShape::Cylinder {
                origin: Vec3::new(10.0, 0.0, 10.0),
                radius_m: 0.84,
                grab_radius_m: 0.90,
                min_y: 0.23,
                max_y: 4.10,
            },
            allows_climb: true,
            allows_wall_run: false,
            allows_mantle: false,
            allows_vault: false,
            is_pillar: true,
            hand_contact_inset_m: 0.055,
        };
        let hit = project_onto_surface(0, &cyl, Vec3::new(11.5, 2.0, 10.0));
        assert!((hit.normal - Vec3::X).length() < 1e-4);
        assert!((hit.point - Vec3::new(10.84, 2.0, 10.0)).length() < 1e-4);

        let (wrist, rot) = construct_palm_frame(hit.point, hit.normal, hit.tangent, 0.095);
        assert!(wrist.is_finite() && rot.is_normalized());
        assert!((wrist.x - 10.935).abs() < 1e-4);
    }

    #[test]
    fn formation_support_graph_rejects_cycles_enforces_capacity_and_cascades_in_order() {
        let mut g = FormationSupportGraph::default();
        let e_brute = Entity::from_bits(1);
        let e_swarmer1 = Entity::from_bits(2);
        let e_swarmer2 = Entity::from_bits(3);
        let e_swarmer3 = Entity::from_bits(4);
        let e_stalker = Entity::from_bits(5);

        // Brute supports up to 2 distinct sockets
        assert!(g
            .try_reserve(e_swarmer1, e_brute, EnemyKind::Brute, "PK_Support_UpperBack")
            .is_some());
        // Duplicate socket rejected
        assert!(g
            .try_reserve(e_swarmer2, e_brute, EnemyKind::Brute, "PK_Support_UpperBack")
            .is_none());
        assert!(g
            .try_reserve(e_swarmer2, e_brute, EnemyKind::Brute, "PK_Support_Shoulder_L")
            .is_some());
        // 3rd climber exceeds Brute capacity of 2
        assert!(g
            .try_reserve(e_swarmer3, e_brute, EnemyKind::Brute, "PK_Support_Shoulder_R")
            .is_none());

        // Layer 2: stalker climbs swarmer1
        assert!(g
            .try_reserve(
                e_stalker,
                e_swarmer1,
                EnemyKind::Swarmer,
                "PK_Support_UpperBack"
            )
            .is_some());

        // Cycle rejected: brute cannot climb stalker or swarmer1
        assert!(g
            .try_reserve(
                e_brute,
                e_stalker,
                EnemyKind::Stalker,
                "PK_Support_UpperBack"
            )
            .is_none());
        assert!(g
            .try_reserve(
                e_brute,
                e_swarmer1,
                EnemyKind::Swarmer,
                "PK_Support_LowerBack"
            )
            .is_none());

        // Cascade collapse of brute frees layer 1 (swarmer1, swarmer2) BEFORE layer 2 (stalker)
        let cascade = g.release_support_and_cascade(e_brute);
        assert_eq!(cascade.len(), 3);
        assert_eq!(cascade[0].1, 1);
        assert_eq!(cascade[1].1, 1);
        assert_eq!(cascade[2], (e_stalker, 2));
        assert_eq!(g.active_edge_count(), 0);
    }
}
