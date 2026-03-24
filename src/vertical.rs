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

