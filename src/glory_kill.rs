use crate::{
    arena::{ARENA_HALF_SIZE, ArenaLayout},
    assets::{BoundAnimationPlayer, GameAssets},
    audio::{PlaySfx, SfxKind},
    combat::{
        BlastSource, CombatOutputs, CombatState, Debris, DebrisPool, GLORY_KILL_CONE_COS,
        GLORY_KILL_ORB_RANGE, GLORY_KILL_POST_IFRAMES, GLORY_KILL_RANGE, GloryKillKind,
        HIT_STOP_GLORY_KILL, MAX_DEBRIS, ORB_CORE_SHOVE_SPEED, RadialBlastMessage,
        launch_enemy_state, spawn_gore_gib_burst,
    },
    enemies::{BossHealth, BruteTelegraphRing, Enemy, EnemyAnimState, EnemyKind, GloryReadyAura},
    milestone::MilestoneRegistry,
    player::{
        CameraImpulse, EYE_HEIGHT, Player, PlayerCamera, PlayerHealth, PlayerInputBuffer,
        VIEWMODEL_FOV_DEG, ViewmodelAnimRequest, ViewmodelCamera, ViewmodelRig,
    },
    quests::{QuestEvent, SpawnRelicPedestalRequest},
    state::{
        CharacterId, GameLayer, GameState, GauntletModId, HitStopState, RunStats,
        SelectedOverclock, SimSet,
    },
    upgrades::{ActiveUpgrades, PickupKind, UpgradeId, spawn_pickup_shard},
    vfx::{
        DecalKind, HudFeedbackState, ShockwaveStyle, SpawnCombatLight, SpawnDecal, SpawnShockwave,
        SpawnSparks, StyleFeedAccent, TriggerHitFlash,
    },
};
use avian3d::prelude::*;
use bevy::{
    app::AnimationSystems,
    ecs::system::SystemParam,
    prelude::*,
    transform::TransformSystems,
};
use std::{
    collections::{HashMap, VecDeque},
    f32::consts::{FRAC_PI_2, PI, TAU},
    time::Duration,
};

// ============================================================================
// Constants
// ============================================================================

pub const PLAYER_CAPSULE_RADIUS: f32 = 0.45;
pub const PLAYER_FOOT_TO_CENTER: f32 = 0.95;
pub const APPROACH_SPEED_MPS: f32 = 28.0;
pub const APPROACH_MIN_SECS: f32 = 0.085;
pub const APPROACH_MAX_SECS: f32 = 0.22;
pub const ALIGNMENT_SETTLE_SECS: f32 = 0.045;
pub const CONTACT_MAX_SECS: f32 = 0.14;
pub const CONTACT_THRESHOLD_METERS: f32 = 0.14;
pub const RELEASE_SECS: f32 = 0.12;
pub const RECOVERY_SECS: f32 = 0.11;
pub const RECENT_HISTORY_CAPACITY: usize = 4;
pub const FIST_TIP_OFFSET: f32 = 0.145;
pub const FIST_SURFACE_CLEARANCE: f32 = 0.085;
pub const MAX_SHOULDER_PROTRACTION: f32 = 0.52;
pub const RAGDOLL_LIFETIME_SECS: f32 = 4.8;

// ============================================================================
// Core State Machine & Context Types
// ============================================================================

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GloryKillPhase {
    #[default]
    Inactive,
    /// Closing distance smoothly from entry velocity without teleporting or snapping.
    Approach,
    /// Fine settle into the shared execution coordinate frame & grounded/airborne pose.
    Alignment,
    /// Hands extend via 2-bone IK until verified physical contact with target attachment sockets.
    Contact,
    /// Synchronized player + enemy execution choreography with event beats and bone reactions.
    Execution,
    /// Hands release/fling victim into physics ragdoll (or Orb rocket shove) and blend IK out.
    Release,
    /// Smooth FOV, camera, and animation recovery back to full player control.
    Recovery,
}

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ApproachSector {
    #[default]
    Front,
    Rear,
    LeftSide,
    RightSide,
    Above,
}

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExecutionDomain {
    #[default]
    Grounded,
    Airborne,
    AerialDrop,
}

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerMoveContext {
    #[default]
    Standing,
    Dashing,
    Airborne,
    Slamming,
    Grappling,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnemySocketKind {
    HeadCrown,
    HeadLeftTemple,
    HeadRightTemple,
    JawFront,
    NeckBack,
    TorsoChest,
    TorsoBack,
    CoreFront,
    ShoulderLeft,
    ShoulderRight,
    ElbowLeft,
    ElbowRight,
    SpineMid,
    WeaponArm,
}

impl EnemySocketKind {
    /// Exact exported `SOCKET_*` child node name inside the milestone character GLBs.
    pub const fn node_name(self) -> &'static str {
        match self {
            Self::HeadCrown => "SOCKET_HeadCrown",
            Self::HeadLeftTemple => "SOCKET_HeadLeftTemple",
            Self::HeadRightTemple => "SOCKET_HeadRightTemple",
            Self::JawFront => "SOCKET_JawFront",
            Self::NeckBack => "SOCKET_NeckBack",
            Self::TorsoChest => "SOCKET_TorsoChest",
            Self::TorsoBack => "SOCKET_TorsoBack",
            Self::CoreFront => "SOCKET_CoreFront",
            Self::ShoulderLeft => "SOCKET_ShoulderLeft",
            Self::ShoulderRight => "SOCKET_ShoulderRight",
            Self::ElbowLeft => "SOCKET_ElbowLeft",
            Self::ElbowRight => "SOCKET_ElbowRight",
            Self::SpineMid => "SOCKET_SpineMid",
            Self::WeaponArm => "SOCKET_WeaponArm",
        }
    }
}

/// Maps `(EnemyKind, ExecutionVariantId)` to one of the 14 synchronized milestone execution pairs
/// (`(player_staged_index_0..14, victim_slot_0_or_1, variant_manifest_name)`).
pub const fn staged_execution_slot(
    kind: EnemyKind,
    variant: ExecutionVariantId,
) -> Option<(usize, u8, &'static str)> {
    match (kind, variant) {
        (EnemyKind::Swarmer, ExecutionVariantId::FrontJawRip) => Some((0, 0, "FrontJawRip")),
        (EnemyKind::Swarmer, ExecutionVariantId::RearSpineSnap) => Some((1, 1, "RearSpineSnap")),
        (EnemyKind::Brute, ExecutionVariantId::BruteFrontCoreExcision) => {
            Some((2, 0, "BruteFrontCoreExcision"))
        }
        (EnemyKind::VolatileOrb, ExecutionVariantId::OrbCoreShove) => Some((3, 0, "OrbCoreShove")),
        (EnemyKind::Stalker, ExecutionVariantId::StalkerFrontRip) => {
            Some((4, 0, "StalkerFrontRip"))
        }
        (EnemyKind::Shieldbearer, ExecutionVariantId::ShieldbearerFrontBreach) => {
            Some((5, 0, "ShieldbearerFrontBreach"))
        }
        (EnemyKind::Bombardier, ExecutionVariantId::MortarFrontTurretCrush) => {
            Some((6, 0, "MortarFrontTurretCrush"))
        }
        (EnemyKind::SiphonWeaver, ExecutionVariantId::SiphonAirborneCoreRip) => {
            Some((7, 0, "SiphonAirborneCoreRip"))
        }
        (EnemyKind::Splitter, ExecutionVariantId::SplitterFrontShellCrack) => {
            Some((8, 0, "SplitterFrontShellCrack"))
        }
        (EnemyKind::Phaser, ExecutionVariantId::PhaserFrontVisorShatter) => {
            Some((9, 0, "PhaserFrontVisorShatter"))
        }
        (EnemyKind::IronWarden, ExecutionVariantId::BossFrontCoreExecution) => {
            Some((10, 0, "BossFrontCoreExecution"))
        }
        (EnemyKind::RicochetOverlord, ExecutionVariantId::BossAirborneExecution) => {
            Some((11, 0, "BossAirborneExecution"))
        }
        (EnemyKind::CryoArchon, ExecutionVariantId::BossAirborneExecution) => {
            Some((12, 0, "BossAirborneExecution"))
        }
        (EnemyKind::ApexColossus, ExecutionVariantId::BossFrontCoreExecution) => {
            Some((13, 0, "BossFrontCoreExecution"))
        }
        _ => None,
    }
}

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExecutionVariantId {
    #[default]
    FrontJawRip,
    RearSpineSnap,
    GroundedPistonCurb,
    SideArmBeatdown,
    FrontClapCrush,
    AirborneMidairCrush,
    AirborneAerialSlam,
    BruteFrontHelmCrusher,
    BruteSideArmBreaker,
    BruteFrontCoreExcision,
    BruteFrontUppercut,
    BruteRearBackbreaker,
    BruteAirborneDropCrush,
    OrbCoreShove,
    StalkerFrontRip,
    StalkerRearNeckSnap,
    StalkerSideFlankBreak,
    StalkerAirborneSlam,
    ShieldbearerFrontBreach,
    ShieldbearerRearTakedown,
    ShieldbearerSideShieldRip,
    ShieldbearerAirborneDrop,
    MortarFrontTurretCrush,
    MortarRearCoreTear,
    MortarSideLegSnap,
    MortarAirborneSlam,
    SiphonAirborneCoreRip,
    SplitterFrontShellCrack,
    SplitterRearSpineSplit,
    SplitterAirborneDrop,
    PhaserFrontVisorShatter,
    PhaserRearWingTear,
    PhaserSideBladeSnap,
    PhaserAirborneIntercept,
    BossFrontCoreExecution,
    BossRearReactorTear,
    BossAirborneExecution,
}

// ============================================================================
// Skeletal Rig & Enemy Attachment Profiles
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct SocketAnchor {
    pub bone_name: &'static str,
    pub fallback_bones: &'static [&'static str],
    /// Offset in enemy-canonical axes (+X right, +Y up, -Z forward) from the bone's origin.
    pub local_offset: Vec3,
    /// Outward surface normal in enemy-canonical axes (points away from the enemy body).
    pub outward_normal: Vec3,
    pub surface_radius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EnemyBodyEnvelope {
    pub body_radius: f32,
    pub body_half_height: f32,
    pub head_radius: f32,
    pub grounded_center_h: f32,
    pub strike_clearance: f32,
    pub aim_y_offset: f32,
    pub ellipsoid_center_y: f32,
    pub ellipsoid_radii: Vec3,
}

pub fn enemy_body_envelope(kind: EnemyKind, scale: f32) -> EnemyBodyEnvelope {
    let s = scale.clamp(0.7, 2.0);
    let base = match kind {
        EnemyKind::Swarmer => EnemyBodyEnvelope {
            body_radius: 0.35,
            body_half_height: 0.56,
            head_radius: 0.17,
            grounded_center_h: 0.64,
            strike_clearance: 0.24,
            aim_y_offset: 0.26,
            ellipsoid_center_y: 0.16,
            ellipsoid_radii: Vec3::new(0.28, 0.42, 0.24),
        },
        EnemyKind::Brute => EnemyBodyEnvelope {
            body_radius: 0.72,
            body_half_height: 1.15,
            head_radius: 0.26,
            grounded_center_h: 1.22,
            strike_clearance: 0.28,
            aim_y_offset: 0.48,
            ellipsoid_center_y: 0.32,
            ellipsoid_radii: Vec3::new(0.60, 0.78, 0.44),
        },
        EnemyKind::VolatileOrb => EnemyBodyEnvelope {
            body_radius: 0.55,
            body_half_height: 0.55,
            head_radius: 0.55,
            grounded_center_h: 0.65,
            strike_clearance: 0.24,
            aim_y_offset: 0.02,
            ellipsoid_center_y: 0.0,
            ellipsoid_radii: Vec3::splat(0.48),
        },
        EnemyKind::Stalker => EnemyBodyEnvelope {
            body_radius: 0.42,
            body_half_height: 0.78,
            head_radius: 0.18,
            grounded_center_h: 0.88,
            strike_clearance: 0.26,
            aim_y_offset: 0.22,
            ellipsoid_center_y: 0.08,
            ellipsoid_radii: Vec3::new(0.32, 0.46, 0.34),
        },
        EnemyKind::Shieldbearer => EnemyBodyEnvelope {
            body_radius: 0.56,
            body_half_height: 0.96,
            head_radius: 0.22,
            grounded_center_h: 1.05,
            strike_clearance: 0.30,
            aim_y_offset: 0.34,
            ellipsoid_center_y: 0.20,
            ellipsoid_radii: Vec3::new(0.46, 0.62, 0.40),
        },
        EnemyKind::Bombardier => EnemyBodyEnvelope {
            body_radius: 0.54,
            body_half_height: 0.86,
            head_radius: 0.26,
            grounded_center_h: 0.96,
            strike_clearance: 0.28,
            aim_y_offset: 0.26,
            ellipsoid_center_y: 0.18,
            ellipsoid_radii: Vec3::new(0.44, 0.54, 0.42),
        },
        EnemyKind::SiphonWeaver => EnemyBodyEnvelope {
            body_radius: 0.58,
            body_half_height: 0.68,
            head_radius: 0.32,
            grounded_center_h: 0.95,
            strike_clearance: 0.28,
            aim_y_offset: 0.05,
            ellipsoid_center_y: 0.0,
            ellipsoid_radii: Vec3::new(0.46, 0.52, 0.46),
        },
        EnemyKind::Splitter => EnemyBodyEnvelope {
            body_radius: 0.50,
            body_half_height: 0.80,
            head_radius: 0.26,
            grounded_center_h: 0.88,
            strike_clearance: 0.28,
            aim_y_offset: 0.22,
            ellipsoid_center_y: 0.12,
            ellipsoid_radii: Vec3::new(0.45, 0.50, 0.42),
        },
        EnemyKind::Phaser => EnemyBodyEnvelope {
            body_radius: 0.42,
            body_half_height: 0.88,
            head_radius: 0.19,
            grounded_center_h: 0.94,
            strike_clearance: 0.26,
            aim_y_offset: 0.34,
            ellipsoid_center_y: 0.16,
            ellipsoid_radii: Vec3::new(0.32, 0.58, 0.28),
        },
        EnemyKind::IronWarden => EnemyBodyEnvelope {
            body_radius: 1.05,
            body_half_height: 1.65,
            head_radius: 0.34,
            grounded_center_h: 1.75,
            strike_clearance: 0.32,
            aim_y_offset: 0.68,
            ellipsoid_center_y: 0.35,
            ellipsoid_radii: Vec3::new(0.84, 1.05, 0.65),
        },
        EnemyKind::RicochetOverlord => EnemyBodyEnvelope {
            body_radius: 1.18,
            body_half_height: 1.85,
            head_radius: 0.38,
            grounded_center_h: 2.10,
            strike_clearance: 0.34,
            aim_y_offset: 0.68,
            ellipsoid_center_y: 0.40,
            ellipsoid_radii: Vec3::new(0.92, 1.15, 0.72),
        },
        EnemyKind::CryoArchon => EnemyBodyEnvelope {
            body_radius: 1.12,
            body_half_height: 1.80,
            head_radius: 0.35,
            grounded_center_h: 2.20,
            strike_clearance: 0.34,
            aim_y_offset: 0.65,
            ellipsoid_center_y: 0.35,
            ellipsoid_radii: Vec3::new(0.86, 1.10, 0.68),
        },
        EnemyKind::ApexColossus => EnemyBodyEnvelope {
            body_radius: 1.32,
            body_half_height: 2.10,
            head_radius: 0.42,
            grounded_center_h: 2.25,
            strike_clearance: 0.36,
            aim_y_offset: 0.80,
            ellipsoid_center_y: 0.45,
            ellipsoid_radii: Vec3::new(1.05, 1.30, 0.82),
        },
    };
    EnemyBodyEnvelope {
        body_radius: base.body_radius * s,
        body_half_height: base.body_half_height * s,
        head_radius: base.head_radius * s,
        grounded_center_h: base.grounded_center_h * s,
        strike_clearance: base.strike_clearance,
        aim_y_offset: base.aim_y_offset * s,
        ellipsoid_center_y: base.ellipsoid_center_y * s,
        ellipsoid_radii: base.ellipsoid_radii * s,
    }
}

/// Returns the enemy-specific skeletal attachment socket definition mapped to verified GLB bone names.
pub fn enemy_socket_anchor(kind: EnemyKind, socket: EnemySocketKind) -> SocketAnchor {
    match kind {
        EnemyKind::Swarmer => match socket {
            EnemySocketKind::JawFront => SocketAnchor {
                bone_name: "jaw",
                fallback_bones: &["head", "torso", "root"],
                local_offset: Vec3::new(0.0, -0.01, -0.08),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.08,
            },
            EnemySocketKind::HeadCrown => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.22, -0.04),
                outward_normal: Vec3::new(0.0, 0.85, -0.52).normalize(),
                surface_radius: 0.14,
            },
            EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.17, 0.10, -0.06),
                outward_normal: Vec3::new(-0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.14,
            },
            EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.17, 0.10, -0.06),
                outward_normal: Vec3::new(0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.14,
            },
            EnemySocketKind::NeckBack => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.06, 0.15),
                outward_normal: Vec3::Z,
                surface_radius: 0.12,
            },
            EnemySocketKind::TorsoChest | EnemySocketKind::CoreFront => SocketAnchor {
                bone_name: "torso",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.18, -0.18),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.18,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid => SocketAnchor {
                bone_name: "torso",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.18, 0.21),
                outward_normal: Vec3::Z,
                surface_radius: 0.18,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shoulder_L",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.08, 0.04, -0.04),
                outward_normal: Vec3::new(-0.85, 0.25, -0.45).normalize(),
                surface_radius: 0.10,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shoulder_R",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.08, 0.04, -0.04),
                outward_normal: Vec3::new(0.85, 0.25, -0.45).normalize(),
                surface_radius: 0.10,
            },
            EnemySocketKind::ElbowLeft | EnemySocketKind::WeaponArm => SocketAnchor {
                bone_name: "elbow_L",
                fallback_bones: &["shoulder_L", "torso"],
                local_offset: Vec3::new(-0.04, 0.0, -0.08),
                outward_normal: Vec3::new(-0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.08,
            },
            EnemySocketKind::ElbowRight => SocketAnchor {
                bone_name: "elbow_R",
                fallback_bones: &["shoulder_R", "torso"],
                local_offset: Vec3::new(0.04, 0.0, -0.08),
                outward_normal: Vec3::new(0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.08,
            },
        },
        EnemyKind::Brute => match socket {
            EnemySocketKind::JawFront => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.16, -0.32),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.22,
            },
            EnemySocketKind::HeadCrown => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.42, -0.08),
                outward_normal: Vec3::new(0.0, 0.9, -0.43).normalize(),
                surface_radius: 0.24,
            },
            EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.25, 0.22, -0.08),
                outward_normal: Vec3::new(-0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.22,
            },
            EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.25, 0.22, -0.08),
                outward_normal: Vec3::new(0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.22,
            },
            EnemySocketKind::NeckBack => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.18, 0.25),
                outward_normal: Vec3::Z,
                surface_radius: 0.22,
            },
            EnemySocketKind::TorsoChest | EnemySocketKind::CoreFront => SocketAnchor {
                bone_name: "torso",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.48, -0.44),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.34,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid => SocketAnchor {
                bone_name: "torso",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.46, 0.46),
                outward_normal: Vec3::Z,
                surface_radius: 0.34,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shoulder_L",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.18, 0.08, -0.14),
                outward_normal: Vec3::new(-0.82, 0.22, -0.52).normalize(),
                surface_radius: 0.22,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shoulder_R",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.18, 0.08, -0.14),
                outward_normal: Vec3::new(0.82, 0.22, -0.52).normalize(),
                surface_radius: 0.22,
            },
            EnemySocketKind::ElbowLeft | EnemySocketKind::WeaponArm => SocketAnchor {
                bone_name: "elbow_L",
                fallback_bones: &["shoulder_L", "torso"],
                local_offset: Vec3::new(-0.08, -0.06, -0.18),
                outward_normal: Vec3::new(-0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.16,
            },
            EnemySocketKind::ElbowRight => SocketAnchor {
                bone_name: "elbow_R",
                fallback_bones: &["shoulder_R", "torso"],
                local_offset: Vec3::new(0.08, -0.06, -0.18),
                outward_normal: Vec3::new(0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.16,
            },
        },
        EnemyKind::VolatileOrb => match socket {
            EnemySocketKind::ShoulderLeft | EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "gyro_L",
                fallback_bones: &["gyro", "hover", "root"],
                local_offset: Vec3::new(-0.24, 0.0, -0.12),
                outward_normal: Vec3::new(-0.88, 0.0, -0.47).normalize(),
                surface_radius: 0.22,
            },
            EnemySocketKind::ShoulderRight | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "gyro_R",
                fallback_bones: &["gyro", "hover", "root"],
                local_offset: Vec3::new(0.24, 0.0, -0.12),
                outward_normal: Vec3::new(0.88, 0.0, -0.47).normalize(),
                surface_radius: 0.22,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "hover",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.04, 0.45),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.26,
                }
            }
            _ => SocketAnchor {
                bone_name: "core",
                fallback_bones: &["hover", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.10),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.24,
            },
        },
        EnemyKind::Stalker => match socket {
            EnemySocketKind::HeadCrown | EnemySocketKind::JawFront => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(0.0, 0.08, -0.16),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.15,
            },
            EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(-0.16, 0.04, -0.06),
                outward_normal: Vec3::new(-0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.14,
            },
            EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(0.16, 0.04, -0.06),
                outward_normal: Vec3::new(0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.14,
            },
            EnemySocketKind::NeckBack | EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid => {
                SocketAnchor {
