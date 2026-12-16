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
                    bone_name: "thorax",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.14, 0.22),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.18,
                }
            }
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shoulder_L",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(-0.10, 0.04, -0.06),
                outward_normal: Vec3::new(-0.85, 0.2, -0.45).normalize(),
                surface_radius: 0.12,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shoulder_R",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(0.10, 0.04, -0.06),
                outward_normal: Vec3::new(0.85, 0.2, -0.45).normalize(),
                surface_radius: 0.12,
            },
            EnemySocketKind::ElbowLeft | EnemySocketKind::WeaponArm => SocketAnchor {
                bone_name: "elbow_L",
                fallback_bones: &["scythe_L", "shoulder_L"],
                local_offset: Vec3::new(-0.06, 0.0, -0.08),
                outward_normal: Vec3::new(-0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.10,
            },
            EnemySocketKind::ElbowRight => SocketAnchor {
                bone_name: "elbow_R",
                fallback_bones: &["scythe_R", "shoulder_R"],
                local_offset: Vec3::new(0.06, 0.0, -0.08),
                outward_normal: Vec3::new(0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.10,
            },
            _ => SocketAnchor {
                bone_name: "thorax",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.12, -0.22),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.18,
            },
        },
        EnemyKind::Shieldbearer => match socket {
            EnemySocketKind::WeaponArm | EnemySocketKind::ElbowLeft => SocketAnchor {
                bone_name: "shield",
                fallback_bones: &["elbow_L", "shoulder_L", "torso"],
                local_offset: Vec3::new(-0.04, 0.06, -0.14),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.16,
            },
            EnemySocketKind::HeadCrown | EnemySocketKind::JawFront => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.16, -0.18),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.18,
            },
            EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.18, 0.12, -0.06),
                outward_normal: Vec3::new(-0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.16,
            },
            EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "head",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.18, 0.12, -0.06),
                outward_normal: Vec3::new(0.92, 0.1, -0.36).normalize(),
                surface_radius: 0.16,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shoulder_L",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.12, 0.04, -0.08),
                outward_normal: Vec3::new(-0.85, 0.2, -0.45).normalize(),
                surface_radius: 0.16,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shoulder_R",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.12, 0.04, -0.08),
                outward_normal: Vec3::new(0.85, 0.2, -0.45).normalize(),
                surface_radius: 0.16,
            },
            EnemySocketKind::ElbowRight => SocketAnchor {
                bone_name: "elbow_R",
                fallback_bones: &["baton", "shoulder_R"],
                local_offset: Vec3::new(0.08, 0.0, -0.10),
                outward_normal: Vec3::new(0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.12,
            },
            EnemySocketKind::NeckBack | EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid => {
                SocketAnchor {
                    bone_name: "torso",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.28, 0.28),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.24,
                }
            }
            _ => SocketAnchor {
                bone_name: "torso",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.26, -0.28),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.24,
            },
        },
        EnemyKind::Bombardier => match socket {
            EnemySocketKind::HeadCrown | EnemySocketKind::WeaponArm => SocketAnchor {
                bone_name: "barrel",
                fallback_bones: &["turret", "root"],
                local_offset: Vec3::new(0.0, 0.22, -0.14),
                outward_normal: Vec3::new(0.0, 0.65, -0.76).normalize(),
                surface_radius: 0.18,
            },
            EnemySocketKind::ShoulderLeft | EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "turret",
                fallback_bones: &["root"],
                local_offset: Vec3::new(-0.34, 0.10, -0.10),
                outward_normal: Vec3::new(-0.9, 0.15, -0.4).normalize(),
                surface_radius: 0.20,
            },
            EnemySocketKind::ShoulderRight | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "turret",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.34, 0.10, -0.10),
                outward_normal: Vec3::new(0.9, 0.15, -0.4).normalize(),
                surface_radius: 0.20,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "turret",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.14, 0.34),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.22,
                }
            }
            _ => SocketAnchor {
                bone_name: "turret",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.12, -0.34),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.22,
            },
        },
        EnemyKind::SiphonWeaver => match socket {
            EnemySocketKind::ShoulderLeft | EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "fin_2",
                fallback_bones: &["orbit", "root"],
                local_offset: Vec3::new(-0.18, 0.0, -0.14),
                outward_normal: Vec3::new(-0.85, 0.0, -0.52).normalize(),
                surface_radius: 0.18,
            },
            EnemySocketKind::ShoulderRight | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "fin_3",
                fallback_bones: &["orbit", "root"],
                local_offset: Vec3::new(0.18, 0.0, -0.14),
                outward_normal: Vec3::new(0.85, 0.0, -0.52).normalize(),
                surface_radius: 0.18,
            },
            _ => SocketAnchor {
                bone_name: "core",
                fallback_bones: &["orbit", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.22),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.22,
            },
        },
        EnemyKind::Splitter => match socket {
            EnemySocketKind::ShoulderLeft | EnemySocketKind::HeadLeftTemple => SocketAnchor {
                bone_name: "shell_L",
                fallback_bones: &["chassis", "root"],
                local_offset: Vec3::new(-0.12, 0.04, -0.14),
                outward_normal: Vec3::new(-0.85, 0.15, -0.5).normalize(),
                surface_radius: 0.20,
            },
            EnemySocketKind::ShoulderRight | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "shell_R",
                fallback_bones: &["chassis", "root"],
                local_offset: Vec3::new(0.12, 0.04, -0.14),
                outward_normal: Vec3::new(0.85, 0.15, -0.5).normalize(),
                surface_radius: 0.20,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "chassis",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.14, 0.34),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.22,
                }
            }
            _ => SocketAnchor {
                bone_name: "core_inner",
                fallback_bones: &["chassis", "root"],
                local_offset: Vec3::new(0.0, 0.02, -0.22),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.20,
            },
        },
        EnemyKind::Phaser => match socket {
            EnemySocketKind::HeadCrown
            | EnemySocketKind::JawFront
            | EnemySocketKind::HeadLeftTemple
            | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "visor",
                fallback_bones: &["torso", "root"],
                local_offset: match socket {
                    EnemySocketKind::HeadLeftTemple => Vec3::new(-0.16, 0.04, -0.06),
                    EnemySocketKind::HeadRightTemple => Vec3::new(0.16, 0.04, -0.06),
                    EnemySocketKind::HeadCrown => Vec3::new(0.0, 0.14, -0.06),
                    _ => Vec3::new(0.0, 0.0, -0.14),
                },
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.15,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shoulder_L",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(-0.10, 0.04, -0.06),
                outward_normal: Vec3::new(-0.85, 0.15, -0.48).normalize(),
                surface_radius: 0.12,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shoulder_R",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.10, 0.04, -0.06),
                outward_normal: Vec3::new(0.85, 0.15, -0.48).normalize(),
                surface_radius: 0.12,
            },
            EnemySocketKind::ElbowLeft | EnemySocketKind::WeaponArm => SocketAnchor {
                bone_name: "blade_L",
                fallback_bones: &["shoulder_L", "torso"],
                local_offset: Vec3::new(-0.04, 0.0, -0.08),
                outward_normal: Vec3::new(-0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.10,
            },
            EnemySocketKind::ElbowRight => SocketAnchor {
                bone_name: "blade_R",
                fallback_bones: &["shoulder_R", "torso"],
                local_offset: Vec3::new(0.04, 0.0, -0.08),
                outward_normal: Vec3::new(0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.10,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "torso",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.36, 0.24),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.18,
                }
            }
            _ => SocketAnchor {
                bone_name: "torso",
                fallback_bones: &["root"],
                local_offset: Vec3::new(0.0, 0.34, -0.22),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.18,
            },
        },
        EnemyKind::IronWarden => match socket {
            EnemySocketKind::HeadCrown
            | EnemySocketKind::JawFront
            | EnemySocketKind::HeadLeftTemple
            | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "helm",
                fallback_bones: &["torso", "root"],
                local_offset: match socket {
                    EnemySocketKind::HeadLeftTemple => Vec3::new(-0.28, 0.16, -0.14),
                    EnemySocketKind::HeadRightTemple => Vec3::new(0.28, 0.16, -0.14),
                    _ => Vec3::new(0.0, 0.18, -0.28),
                },
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.28,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "rib_L",
                fallback_bones: &["shoulder_L", "torso"],
                local_offset: Vec3::new(-0.14, 0.04, -0.16),
                outward_normal: Vec3::new(-0.65, 0.05, -0.75).normalize(),
                surface_radius: 0.24,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "rib_R",
                fallback_bones: &["shoulder_R", "torso"],
                local_offset: Vec3::new(0.14, 0.04, -0.16),
                outward_normal: Vec3::new(0.65, 0.05, -0.75).normalize(),
                surface_radius: 0.24,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "torso",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.62, 0.56),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.36,
                }
            }
            _ => SocketAnchor {
                bone_name: "furnace",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.20),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.30,
            },
        },
        EnemyKind::RicochetOverlord => match socket {
            EnemySocketKind::HeadCrown
            | EnemySocketKind::JawFront
            | EnemySocketKind::HeadLeftTemple
            | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "halo",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.34),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.30,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shutter_L",
                fallback_bones: &["shoulder_upper_L", "torso"],
                local_offset: Vec3::new(-0.14, 0.0, -0.18),
                outward_normal: Vec3::new(-0.65, 0.0, -0.75).normalize(),
                surface_radius: 0.26,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shutter_R",
                fallback_bones: &["shoulder_upper_R", "torso"],
                local_offset: Vec3::new(0.14, 0.0, -0.18),
                outward_normal: Vec3::new(0.65, 0.0, -0.75).normalize(),
                surface_radius: 0.26,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "torso",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.80, 0.62),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.38,
                }
            }
            _ => SocketAnchor {
                bone_name: "reactor",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.22),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.32,
            },
        },
        EnemyKind::CryoArchon => match socket {
            EnemySocketKind::HeadCrown
            | EnemySocketKind::JawFront
            | EnemySocketKind::HeadLeftTemple
            | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "crown",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(0.0, 0.08, -0.28),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.26,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "shoulder_L",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(-0.16, 0.0, -0.18),
                outward_normal: Vec3::new(-0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.24,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "shoulder_R",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(0.16, 0.0, -0.18),
                outward_normal: Vec3::new(0.7, 0.0, -0.7).normalize(),
                surface_radius: 0.24,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "thorax",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 0.80, 0.54),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.34,
                }
            }
            _ => SocketAnchor {
                bone_name: "core_prism",
                fallback_bones: &["thorax", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.22),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.28,
            },
        },
        EnemyKind::ApexColossus => match socket {
            EnemySocketKind::HeadCrown
            | EnemySocketKind::JawFront
            | EnemySocketKind::HeadLeftTemple
            | EnemySocketKind::HeadRightTemple => SocketAnchor {
                bone_name: "jaw_visor",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.28),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.30,
            },
            EnemySocketKind::ShoulderLeft => SocketAnchor {
                bone_name: "cage_L",
                fallback_bones: &["shoulder_L", "torso"],
                local_offset: Vec3::new(-0.14, 0.0, -0.18),
                outward_normal: Vec3::new(-0.65, 0.0, -0.75).normalize(),
                surface_radius: 0.28,
            },
            EnemySocketKind::ShoulderRight => SocketAnchor {
                bone_name: "cage_R",
                fallback_bones: &["shoulder_R", "torso"],
                local_offset: Vec3::new(0.14, 0.0, -0.18),
                outward_normal: Vec3::new(0.65, 0.0, -0.75).normalize(),
                surface_radius: 0.28,
            },
            EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid | EnemySocketKind::NeckBack => {
                SocketAnchor {
                    bone_name: "torso",
                    fallback_bones: &["root"],
                    local_offset: Vec3::new(0.0, 1.25, 0.72),
                    outward_normal: Vec3::Z,
                    surface_radius: 0.42,
                }
            }
            _ => SocketAnchor {
                bone_name: "reactor_core",
                fallback_bones: &["torso", "root"],
                local_offset: Vec3::new(0.0, 0.0, -0.26),
                outward_normal: Vec3::NEG_Z,
                surface_radius: 0.34,
            },
        },
    }
}

pub fn primary_torso_bone(kind: EnemyKind) -> &'static str {
    match kind {
        EnemyKind::Stalker | EnemyKind::CryoArchon => "thorax",
        EnemyKind::Splitter => "chassis",
        EnemyKind::Bombardier => "turret",
        EnemyKind::VolatileOrb => "hover",
        EnemyKind::SiphonWeaver => "orbit",
        _ => "torso",
    }
}

pub fn primary_head_bone(kind: EnemyKind) -> &'static str {
    match kind {
        EnemyKind::IronWarden => "helm",
        EnemyKind::RicochetOverlord => "halo",
        EnemyKind::CryoArchon => "crown",
        EnemyKind::ApexColossus => "jaw_visor",
        EnemyKind::Phaser => "visor",
        EnemyKind::Bombardier => "barrel",
        EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver => "core",
        EnemyKind::Splitter => "core_inner",
        _ => "head",
    }
}

// ============================================================================
// Execution Choreography & Synchronized Animation Events
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionEventKind {
    GrabContact,
    StrainGroan,
    PreImpactStrike,
    LethalImpact,
}

#[derive(Clone, Copy, Debug)]
pub struct ExecutionEventSpec {
    /// Normalized time `[0.0, 1.0]` within the `Execution` phase.
    pub normalized_time: f32,
    pub kind: ExecutionEventKind,
    pub socket: EnemySocketKind,
    pub hit_stop_secs: f32,
    pub cam_recoil_pitch: f32,
    pub cam_recoil_roll: f32,
    pub cam_dip: f32,
    pub trauma: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct HandChoreography {
    pub socket: EnemySocketKind,
    /// Offset in shared execution frame during Grab/Contact (`+X` right, `+Y` up, `+Z` forward toward enemy).
    pub grab_offset: Vec3,
    /// Offset during Strain/Windup (`t` from 0 to impact).
    pub strain_offset: Vec3,
    /// Offset at Impact peak.
    pub impact_offset: Vec3,
    /// Offset during Release follow-through.
    pub release_offset: Vec3,
    /// If true, at impact the hand may press slightly inside the surface radius (e.g., core punch).
    pub allow_impact_penetration: bool,
    /// Weight multiplier for IK tracking on this hand (`0.0` = clip-only, `1.0` = full IK).
    pub ik_strength: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EnemyReactionSpec {
    /// Additive torso pitch/yaw/roll (radians) at peak strain before impact.
    pub strain_torso_euler: Vec3,
    /// Additive head pitch/yaw/roll (radians) at peak strain before impact.
    pub strain_head_euler: Vec3,
    /// Additive torso pitch/yaw/roll (radians) at impact recoil.
    pub impact_torso_euler: Vec3,
    /// Additive head pitch/yaw/roll (radians) at impact recoil.
    pub impact_head_euler: Vec3,
    /// Optional limb bone name to wrench/recoil during side/arm executions.
    pub wrench_bone: Option<&'static str>,
    pub wrench_euler: Vec3,
    /// High-frequency physical resistance tremor amplitude (radians) during struggle.
    pub resistance_tremor: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CameraChoreographySpec {
    /// Subtle camera pitch/roll/forward lean during strain.
    pub strain_pitch: f32,
    pub strain_roll: f32,
    pub strain_lean_z: f32,
    /// Camera pull-in / dip at impact.
    pub impact_pitch: f32,
    pub impact_roll: f32,
    pub impact_lean_z: f32,
    pub fov_zoom_delta: f32,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ExecutionChoreography {
    pub variant: ExecutionVariantId,
    pub clip_kind: GloryKillKind,
    pub domain: ExecutionDomain,
    pub preferred_sectors: &'static [ApproachSector],
    /// Relative victim yaw vs. facing player (`0.0` = faces player, `PI` = faces away for rear takedown, `±FRAC_PI_2` = side).
    pub victim_yaw_offset: f32,
    pub strike_dist_delta: f32,
    pub left_hand: HandChoreography,
    pub right_hand: HandChoreography,
    pub enemy_reaction: EnemyReactionSpec,
    pub camera: CameraChoreographySpec,
    pub events: &'static [ExecutionEventSpec],
    /// Release velocity in shared execution frame (`+X` right, `+Y` up, `+Z` forward away from player).
    pub release_impulse: Vec3,
    /// Release angular spin in shared execution frame (rad/s).
    pub release_spin: Vec3,
}

const EVENTS_STANDARD_FRONT: &[ExecutionEventSpec] = &[
    ExecutionEventSpec {
        normalized_time: 0.04,
        kind: ExecutionEventKind::GrabContact,
        socket: EnemySocketKind::HeadLeftTemple,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.025,
        cam_recoil_roll: 0.015,
        cam_dip: -0.03,
        trauma: 0.14,
    },
    ExecutionEventSpec {
        normalized_time: 0.30,
        kind: ExecutionEventKind::StrainGroan,
        socket: EnemySocketKind::JawFront,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: 0.018,
        cam_recoil_roll: -0.025,
        cam_dip: -0.02,
        trauma: 0.18,
    },
    ExecutionEventSpec {
        normalized_time: 0.56,
        kind: ExecutionEventKind::LethalImpact,
        socket: EnemySocketKind::JawFront,
        hit_stop_secs: HIT_STOP_GLORY_KILL,
        cam_recoil_pitch: 0.105,
        cam_recoil_roll: 0.065,
        cam_dip: -0.12,
        trauma: 0.72,
    },
];

const EVENTS_REAR_SNAP: &[ExecutionEventSpec] = &[
    ExecutionEventSpec {
        normalized_time: 0.04,
        kind: ExecutionEventKind::GrabContact,
        socket: EnemySocketKind::NeckBack,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.03,
        cam_recoil_roll: -0.02,
        cam_dip: -0.04,
        trauma: 0.16,
    },
    ExecutionEventSpec {
        normalized_time: 0.28,
        kind: ExecutionEventKind::StrainGroan,
        socket: EnemySocketKind::SpineMid,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.02,
        cam_recoil_roll: 0.035,
        cam_dip: -0.03,
        trauma: 0.22,
    },
    ExecutionEventSpec {
        normalized_time: 0.55,
        kind: ExecutionEventKind::LethalImpact,
        socket: EnemySocketKind::SpineMid,
        hit_stop_secs: HIT_STOP_GLORY_KILL + 0.01,
        cam_recoil_pitch: -0.095,
        cam_recoil_roll: -0.075,
        cam_dip: -0.14,
        trauma: 0.78,
    },
];

const EVENTS_SIDE_BREAK: &[ExecutionEventSpec] = &[
    ExecutionEventSpec {
        normalized_time: 0.05,
        kind: ExecutionEventKind::GrabContact,
        socket: EnemySocketKind::ShoulderLeft,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.02,
        cam_recoil_roll: 0.03,
        cam_dip: -0.03,
        trauma: 0.15,
    },
    ExecutionEventSpec {
        normalized_time: 0.34,
        kind: ExecutionEventKind::PreImpactStrike,
        socket: EnemySocketKind::ElbowLeft,
        hit_stop_secs: 0.026,
        cam_recoil_pitch: 0.04,
        cam_recoil_roll: -0.05,
        cam_dip: -0.06,
        trauma: 0.36,
    },
    ExecutionEventSpec {
        normalized_time: 0.62,
        kind: ExecutionEventKind::LethalImpact,
        socket: EnemySocketKind::HeadLeftTemple,
        hit_stop_secs: HIT_STOP_GLORY_KILL,
        cam_recoil_pitch: 0.09,
        cam_recoil_roll: 0.085,
        cam_dip: -0.11,
        trauma: 0.74,
    },
];

const EVENTS_HEAVY_CORE: &[ExecutionEventSpec] = &[
    ExecutionEventSpec {
        normalized_time: 0.05,
        kind: ExecutionEventKind::GrabContact,
        socket: EnemySocketKind::ShoulderLeft,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.03,
        cam_recoil_roll: 0.02,
        cam_dip: -0.05,
        trauma: 0.18,
    },
    ExecutionEventSpec {
        normalized_time: 0.32,
        kind: ExecutionEventKind::PreImpactStrike,
        socket: EnemySocketKind::CoreFront,
        hit_stop_secs: 0.032,
        cam_recoil_pitch: 0.05,
        cam_recoil_roll: -0.035,
        cam_dip: -0.07,
        trauma: 0.42,
    },
    ExecutionEventSpec {
        normalized_time: 0.59,
        kind: ExecutionEventKind::LethalImpact,
        socket: EnemySocketKind::CoreFront,
        hit_stop_secs: HIT_STOP_GLORY_KILL + 0.015,
        cam_recoil_pitch: 0.125,
        cam_recoil_roll: 0.06,
        cam_dip: -0.16,
        trauma: 0.85,
    },
];

const EVENTS_AIRBORNE_SLAM: &[ExecutionEventSpec] = &[
    ExecutionEventSpec {
        normalized_time: 0.04,
        kind: ExecutionEventKind::GrabContact,
        socket: EnemySocketKind::ShoulderRight,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.04,
        cam_recoil_roll: 0.02,
        cam_dip: -0.04,
        trauma: 0.18,
    },
    ExecutionEventSpec {
        normalized_time: 0.54,
        kind: ExecutionEventKind::LethalImpact,
        socket: EnemySocketKind::HeadCrown,
        hit_stop_secs: HIT_STOP_GLORY_KILL + 0.01,
        cam_recoil_pitch: -0.13,
        cam_recoil_roll: 0.05,
        cam_dip: -0.18,
        trauma: 0.80,
    },
];

const EVENTS_ORB_SHOVE: &[ExecutionEventSpec] = &[
    ExecutionEventSpec {
        normalized_time: 0.05,
        kind: ExecutionEventKind::GrabContact,
        socket: EnemySocketKind::ShoulderLeft,
        hit_stop_secs: 0.0,
        cam_recoil_pitch: -0.02,
        cam_recoil_roll: 0.02,
        cam_dip: -0.02,
        trauma: 0.14,
    },
    ExecutionEventSpec {
        normalized_time: 0.58,
        kind: ExecutionEventKind::LethalImpact,
        socket: EnemySocketKind::CoreFront,
        hit_stop_secs: HIT_STOP_GLORY_KILL,
        cam_recoil_pitch: 0.09,
        cam_recoil_roll: -0.05,
        cam_dip: -0.08,
        trauma: 0.68,
    },
];

pub fn choreography_for_variant(variant: ExecutionVariantId) -> ExecutionChoreography {
    use ApproachSector::*;
    use EnemySocketKind::*;
    use ExecutionDomain::*;

    match variant {
        ExecutionVariantId::FrontJawRip => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::SwarmerJawRip,
            domain: Grounded,
            preferred_sectors: &[Front],
            victim_yaw_offset: 0.0,
            strike_dist_delta: -0.06,
            left_hand: HandChoreography {
                socket: HeadRightTemple,
                grab_offset: Vec3::new(-0.04, 0.02, 0.0),
                strain_offset: Vec3::new(-0.06, 0.04, -0.06),
                impact_offset: Vec3::new(-0.18, -0.10, -0.16),
                release_offset: Vec3::new(-0.22, -0.06, -0.24),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: JawFront,
                grab_offset: Vec3::new(0.02, -0.02, 0.0),
                strain_offset: Vec3::new(0.04, -0.05, -0.08),
                impact_offset: Vec3::new(0.16, 0.18, -0.20),
                release_offset: Vec3::new(0.20, 0.12, -0.26),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.18, 0.0, 0.08),
                strain_head_euler: Vec3::new(0.22, -0.18, 0.12),
                impact_torso_euler: Vec3::new(-0.48, 0.15, -0.14),
                impact_head_euler: Vec3::new(-0.85, 0.35, -0.28),
                wrench_bone: Some("jaw"),
                wrench_euler: Vec3::new(0.95, 0.0, 0.25),
                resistance_tremor: 0.045,
            },
            camera: CameraChoreographySpec {
                strain_pitch: -0.03,
                strain_roll: -0.03,
                strain_lean_z: 0.08,
                impact_pitch: 0.08,
                impact_roll: 0.05,
                impact_lean_z: -0.06,
                fov_zoom_delta: -9.0,
            },
            events: EVENTS_STANDARD_FRONT,
            release_impulse: Vec3::new(1.5, 4.5, 13.0),
            release_spin: Vec3::new(-9.0, 4.0, 5.5),
        },

        ExecutionVariantId::RearSpineSnap => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::SwarmerSpineSnap,
            domain: Grounded,
            preferred_sectors: &[Rear],
            victim_yaw_offset: PI,
            strike_dist_delta: -0.08,
            left_hand: HandChoreography {
                socket: ShoulderLeft,
                grab_offset: Vec3::new(-0.04, 0.04, 0.04),
                strain_offset: Vec3::new(-0.06, 0.08, -0.10),
                impact_offset: Vec3::new(-0.10, -0.18, 0.08),
                release_offset: Vec3::new(-0.14, -0.12, 0.20),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: NeckBack,
                grab_offset: Vec3::new(0.03, 0.02, 0.02),
                strain_offset: Vec3::new(0.05, 0.10, -0.12),
                impact_offset: Vec3::new(0.08, -0.22, 0.12),
                release_offset: Vec3::new(0.12, -0.14, 0.24),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(-0.28, 0.0, -0.10),
                strain_head_euler: Vec3::new(-0.35, 0.20, 0.14),
                impact_torso_euler: Vec3::new(-0.78, 0.0, 0.16),
                impact_head_euler: Vec3::new(-0.95, -0.25, -0.22),
                wrench_bone: None,
                wrench_euler: Vec3::ZERO,
                resistance_tremor: 0.055,
            },
            camera: CameraChoreographySpec {
                strain_pitch: 0.04,
                strain_roll: 0.04,
                strain_lean_z: 0.10,
                impact_pitch: -0.10,
                impact_roll: -0.06,
                impact_lean_z: 0.12,
                fov_zoom_delta: -10.0,
            },
            events: EVENTS_REAR_SNAP,
            release_impulse: Vec3::new(0.0, 2.5, 14.5),
            release_spin: Vec3::new(11.0, 2.5, -3.5),
        },

        ExecutionVariantId::GroundedPistonCurb => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::SwarmerPistonCurb,
            domain: Grounded,
            preferred_sectors: &[Front, Above],
            victim_yaw_offset: 0.0,
            strike_dist_delta: -0.04,
            left_hand: HandChoreography {
                socket: ShoulderRight,
                grab_offset: Vec3::new(-0.04, 0.0, 0.0),
                strain_offset: Vec3::new(-0.06, -0.14, 0.04),
                impact_offset: Vec3::new(-0.08, -0.22, 0.06),
                release_offset: Vec3::new(-0.14, -0.10, -0.12),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: HeadCrown,
                grab_offset: Vec3::new(0.04, 0.08, -0.04),
                strain_offset: Vec3::new(0.10, 0.30, -0.16),
                impact_offset: Vec3::new(0.02, -0.28, 0.12),
                release_offset: Vec3::new(0.10, -0.18, 0.04),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.32, 0.0, 0.0),
                strain_head_euler: Vec3::new(0.28, 0.0, 0.0),
                impact_torso_euler: Vec3::new(0.76, 0.0, 0.10),
                impact_head_euler: Vec3::new(0.95, 0.12, -0.16),
                wrench_bone: None,
                wrench_euler: Vec3::ZERO,
                resistance_tremor: 0.04,
            },
            camera: CameraChoreographySpec {
                strain_pitch: 0.05,
                strain_roll: -0.03,
                strain_lean_z: 0.06,
                impact_pitch: -0.14,
                impact_roll: 0.05,
                impact_lean_z: 0.14,
                fov_zoom_delta: -9.5,
            },
            events: EVENTS_STANDARD_FRONT,
            release_impulse: Vec3::new(0.5, 1.5, 9.5),
            release_spin: Vec3::new(12.0, 1.5, 2.5),
        },

        ExecutionVariantId::SideArmBeatdown => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::SwarmerArmBeatdown,
            domain: Grounded,
            preferred_sectors: &[LeftSide, RightSide],
            victim_yaw_offset: FRAC_PI_2 * 0.65,
            strike_dist_delta: -0.05,
            left_hand: HandChoreography {
                socket: ShoulderLeft,
                grab_offset: Vec3::new(-0.03, 0.02, 0.0),
                strain_offset: Vec3::new(-0.08, 0.06, -0.06),
                impact_offset: Vec3::new(-0.04, -0.06, 0.08),
                release_offset: Vec3::new(-0.14, 0.0, -0.14),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: ElbowLeft,
                grab_offset: Vec3::new(0.04, 0.0, 0.0),
                strain_offset: Vec3::new(0.18, 0.16, -0.14),
                impact_offset: Vec3::new(-0.16, 0.08, 0.14),
                release_offset: Vec3::new(-0.22, 0.04, 0.18),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.10, -0.35, 0.22),
                strain_head_euler: Vec3::new(0.14, -0.40, 0.18),
                impact_torso_euler: Vec3::new(-0.28, 0.68, -0.42),
                impact_head_euler: Vec3::new(-0.42, 0.85, -0.52),
                wrench_bone: Some("shoulder_L"),
                wrench_euler: Vec3::new(-1.1, -0.65, 0.75),
                resistance_tremor: 0.05,
            },
            camera: CameraChoreographySpec {
                strain_pitch: -0.02,
                strain_roll: 0.055,
                strain_lean_z: 0.08,
                impact_pitch: 0.05,
                impact_roll: -0.085,
                impact_lean_z: 0.10,
                fov_zoom_delta: -8.5,
            },
            events: EVENTS_SIDE_BREAK,
            release_impulse: Vec3::new(-9.5, 4.0, 9.0),
            release_spin: Vec3::new(-5.0, 12.0, -8.5),
        },

        ExecutionVariantId::FrontClapCrush => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::SwarmerClapCrush,
            domain: Grounded,
            preferred_sectors: &[Front],
            victim_yaw_offset: 0.0,
            strike_dist_delta: -0.08,
            left_hand: HandChoreography {
                socket: HeadRightTemple,
                grab_offset: Vec3::new(-0.14, 0.02, 0.0),
                strain_offset: Vec3::new(-0.26, 0.06, -0.06),
                impact_offset: Vec3::new(0.12, 0.0, 0.06),
                release_offset: Vec3::new(-0.12, -0.04, -0.10),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: HeadLeftTemple,
                grab_offset: Vec3::new(0.14, 0.02, 0.0),
                strain_offset: Vec3::new(0.26, 0.06, -0.06),
                impact_offset: Vec3::new(-0.12, 0.0, 0.06),
                release_offset: Vec3::new(0.12, -0.04, -0.10),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.10, 0.0, 0.0),
                strain_head_euler: Vec3::new(0.12, 0.0, 0.0),
                impact_torso_euler: Vec3::new(-0.34, 0.0, 0.08),
                impact_head_euler: Vec3::new(-0.48, 0.20, 0.25),
                wrench_bone: None,
                wrench_euler: Vec3::ZERO,
                resistance_tremor: 0.04,
            },
            camera: CameraChoreographySpec {
                strain_pitch: 0.02,
                strain_roll: 0.0,
                strain_lean_z: 0.06,
                impact_pitch: -0.06,
                impact_roll: 0.02,
                impact_lean_z: 0.16,
                fov_zoom_delta: -11.0,
            },
            events: EVENTS_STANDARD_FRONT,
            release_impulse: Vec3::new(0.0, 3.0, 12.5),
            release_spin: Vec3::new(-10.0, 2.0, 4.0),
        },

        ExecutionVariantId::AirborneMidairCrush | ExecutionVariantId::AirborneAerialSlam => {
            let is_slam = variant == ExecutionVariantId::AirborneAerialSlam;
            ExecutionChoreography {
                variant,
                clip_kind: if is_slam {
                    GloryKillKind::SwarmerPistonCurb
                } else {
                    GloryKillKind::SwarmerClapCrush
                },
                domain: if is_slam { AerialDrop } else { Airborne },
                preferred_sectors: &[Above, Front, Rear, LeftSide, RightSide],
                victim_yaw_offset: 0.0,
                strike_dist_delta: -0.06,
                left_hand: HandChoreography {
                    socket: ShoulderRight,
                    grab_offset: Vec3::new(-0.05, 0.04, 0.0),
                    strain_offset: Vec3::new(-0.08, 0.14, -0.04),
                    impact_offset: Vec3::new(-0.04, -0.26, 0.12),
                    release_offset: Vec3::new(-0.14, -0.18, 0.04),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: HeadCrown,
                    grab_offset: Vec3::new(0.05, 0.06, 0.0),
                    strain_offset: Vec3::new(0.08, 0.24, -0.10),
                    impact_offset: Vec3::new(0.04, -0.32, 0.14),
                    release_offset: Vec3::new(0.14, -0.22, 0.08),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(-0.22, 0.0, 0.08),
                    strain_head_euler: Vec3::new(-0.28, 0.12, 0.0),
                    impact_torso_euler: Vec3::new(0.82, 0.0, -0.18),
                    impact_head_euler: Vec3::new(0.95, -0.20, 0.20),
                    wrench_bone: None,
                    wrench_euler: Vec3::ZERO,
                    resistance_tremor: 0.045,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: 0.06,
                    strain_roll: 0.03,
                    strain_lean_z: 0.06,
                    impact_pitch: -0.16,
                    impact_roll: -0.05,
                    impact_lean_z: 0.16,
                    fov_zoom_delta: -10.0,
                },
                events: EVENTS_AIRBORNE_SLAM,
                release_impulse: Vec3::new(0.0, -16.5, 11.5),
                release_spin: Vec3::new(14.0, 3.0, -4.0),
            }
        }

        ExecutionVariantId::BruteFrontHelmCrusher | ExecutionVariantId::BruteAirborneDropCrush => {
            let airborne = variant == ExecutionVariantId::BruteAirborneDropCrush;
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::BruteHelmCrusher,
                domain: if airborne { AerialDrop } else { Grounded },
                preferred_sectors: if airborne { &[Above, Front] } else { &[Front] },
                victim_yaw_offset: 0.0,
                strike_dist_delta: 0.0,
                left_hand: HandChoreography {
                    socket: HeadRightTemple,
                    grab_offset: Vec3::new(-0.08, 0.12, -0.04),
                    strain_offset: Vec3::new(-0.12, 0.30, -0.14),
                    impact_offset: Vec3::new(-0.04, -0.26, 0.12),
                    release_offset: Vec3::new(-0.14, -0.16, -0.08),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: HeadLeftTemple,
                    grab_offset: Vec3::new(0.08, 0.12, -0.04),
                    strain_offset: Vec3::new(0.12, 0.30, -0.14),
                    impact_offset: Vec3::new(0.04, -0.26, 0.12),
                    release_offset: Vec3::new(0.14, -0.16, -0.08),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.26, 0.0, 0.0),
                    strain_head_euler: Vec3::new(0.22, 0.0, 0.0),
                    impact_torso_euler: Vec3::new(0.68, 0.0, 0.08),
                    impact_head_euler: Vec3::new(0.85, 0.14, -0.14),
                    wrench_bone: None,
                    wrench_euler: Vec3::ZERO,
                    resistance_tremor: 0.04,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: 0.07,
                    strain_roll: 0.0,
                    strain_lean_z: 0.06,
                    impact_pitch: -0.15,
                    impact_roll: 0.04,
                    impact_lean_z: 0.16,
                    fov_zoom_delta: -9.0,
                },
                events: EVENTS_HEAVY_CORE,
                release_impulse: Vec3::new(0.0, if airborne { -12.0 } else { 2.0 }, 11.0),
                release_spin: Vec3::new(9.5, 2.0, 2.0),
            }
        }

        ExecutionVariantId::BruteSideArmBreaker => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::BruteArmBreaker,
            domain: Grounded,
            preferred_sectors: &[LeftSide, RightSide],
            victim_yaw_offset: FRAC_PI_2 * 0.65,
            strike_dist_delta: 0.02,
            left_hand: HandChoreography {
                socket: ShoulderLeft,
                grab_offset: Vec3::new(-0.05, 0.02, 0.0),
                strain_offset: Vec3::new(-0.08, 0.04, -0.08),
                impact_offset: Vec3::new(-0.10, -0.12, 0.08),
                release_offset: Vec3::new(-0.18, -0.08, -0.14),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: ElbowLeft,
                grab_offset: Vec3::new(0.05, 0.0, 0.0),
                strain_offset: Vec3::new(0.14, 0.14, -0.12),
                impact_offset: Vec3::new(-0.18, 0.18, 0.14),
                release_offset: Vec3::new(-0.22, 0.10, 0.16),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.16, -0.28, 0.24),
                strain_head_euler: Vec3::new(0.12, -0.32, 0.22),
                impact_torso_euler: Vec3::new(-0.34, 0.56, -0.45),
                impact_head_euler: Vec3::new(-0.46, 0.68, -0.40),
                wrench_bone: Some("shoulder_L"),
                wrench_euler: Vec3::new(-1.15, -0.7, 0.65),
                resistance_tremor: 0.055,
            },
            camera: CameraChoreographySpec {
                strain_pitch: -0.02,
                strain_roll: 0.06,
                strain_lean_z: 0.08,
                impact_pitch: 0.07,
                impact_roll: -0.09,
                impact_lean_z: 0.10,
                fov_zoom_delta: -8.5,
            },
            events: EVENTS_SIDE_BREAK,
            release_impulse: Vec3::new(-8.5, 3.5, 10.0),
            release_spin: Vec3::new(-4.0, 9.5, -6.5),
        },

        ExecutionVariantId::BruteFrontCoreExcision | ExecutionVariantId::BruteRearBackbreaker => {
            let is_rear = variant == ExecutionVariantId::BruteRearBackbreaker;
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::BruteCoreExcision,
                domain: Grounded,
                preferred_sectors: if is_rear { &[Rear] } else { &[Front] },
                victim_yaw_offset: if is_rear { PI } else { 0.0 },
                strike_dist_delta: -0.02,
                left_hand: HandChoreography {
                    socket: if is_rear { ShoulderLeft } else { ShoulderRight },
                    grab_offset: Vec3::new(-0.04, 0.0, 0.0),
                    strain_offset: Vec3::new(-0.06, 0.02, -0.06),
                    impact_offset: Vec3::new(-0.06, -0.04, 0.06),
                    release_offset: Vec3::new(-0.14, 0.0, -0.14),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: if is_rear { SpineMid } else { CoreFront },
                    grab_offset: Vec3::new(0.04, -0.02, -0.04),
                    strain_offset: Vec3::new(0.06, -0.04, 0.12),
                    impact_offset: Vec3::new(0.08, 0.12, -0.28),
                    release_offset: Vec3::new(0.16, 0.14, -0.32),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(if is_rear { -0.28 } else { 0.28 }, 0.0, 0.08),
                    strain_head_euler: Vec3::new(if is_rear { -0.32 } else { 0.24 }, 0.12, 0.0),
                    impact_torso_euler: Vec3::new(-0.58, 0.0, -0.14),
                    impact_head_euler: Vec3::new(-0.74, 0.22, -0.18),
                    wrench_bone: None,
                    wrench_euler: Vec3::ZERO,
                    resistance_tremor: 0.055,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: -0.03,
                    strain_roll: -0.04,
                    strain_lean_z: 0.12,
                    impact_pitch: 0.10,
                    impact_roll: 0.06,
                    impact_lean_z: -0.14,
                    fov_zoom_delta: -10.5,
                },
                events: if is_rear {
                    EVENTS_REAR_SNAP
                } else {
                    EVENTS_HEAVY_CORE
                },
                release_impulse: Vec3::new(0.0, 3.0, 12.5),
                release_spin: Vec3::new(-8.5, 2.5, 3.0),
            }
        }

        ExecutionVariantId::BruteFrontUppercut => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::BruteUppercutDecap,
            domain: Grounded,
            preferred_sectors: &[Front],
            victim_yaw_offset: 0.0,
            strike_dist_delta: 0.02,
            left_hand: HandChoreography {
                socket: ShoulderRight,
                grab_offset: Vec3::new(-0.04, 0.0, 0.0),
                strain_offset: Vec3::new(-0.06, -0.06, 0.04),
                impact_offset: Vec3::new(-0.14, -0.08, -0.14),
                release_offset: Vec3::new(-0.16, -0.04, -0.18),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: JawFront,
                grab_offset: Vec3::new(0.06, -0.18, -0.08),
                strain_offset: Vec3::new(0.12, -0.32, -0.18),
                impact_offset: Vec3::new(0.04, 0.26, 0.12),
                release_offset: Vec3::new(0.08, 0.30, 0.06),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.20, 0.0, 0.0),
                strain_head_euler: Vec3::new(0.18, 0.0, 0.0),
                impact_torso_euler: Vec3::new(-0.66, 0.0, -0.16),
                impact_head_euler: Vec3::new(-1.15, 0.25, -0.24),
                wrench_bone: None,
                wrench_euler: Vec3::ZERO,
                resistance_tremor: 0.04,
            },
            camera: CameraChoreographySpec {
                strain_pitch: -0.08,
                strain_roll: 0.05,
                strain_lean_z: -0.04,
                impact_pitch: 0.16,
                impact_roll: -0.07,
                impact_lean_z: 0.12,
                fov_zoom_delta: -9.0,
            },
            events: EVENTS_HEAVY_CORE,
            release_impulse: Vec3::new(0.5, 9.5, 13.5),
            release_spin: Vec3::new(-12.0, 2.0, -3.5),
        },

        ExecutionVariantId::OrbCoreShove => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::OrbCoreShove,
            domain: Airborne,
            preferred_sectors: &[Front, Rear, LeftSide, RightSide, Above],
            victim_yaw_offset: 0.0,
            strike_dist_delta: -0.04,
            left_hand: HandChoreography {
                socket: ShoulderRight,
                grab_offset: Vec3::new(-0.04, 0.0, 0.0),
                strain_offset: Vec3::new(-0.06, 0.02, -0.08),
                impact_offset: Vec3::new(-0.14, 0.0, -0.16),
                release_offset: Vec3::new(-0.20, 0.0, -0.22),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: CoreFront,
                grab_offset: Vec3::new(0.06, 0.0, -0.10),
                strain_offset: Vec3::new(0.12, 0.02, -0.24),
                impact_offset: Vec3::new(0.0, 0.02, 0.18),
                release_offset: Vec3::new(0.04, 0.04, 0.26),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.0, 0.0, 0.18),
                strain_head_euler: Vec3::new(0.0, 0.35, 0.0),
                impact_torso_euler: Vec3::new(-0.45, 0.0, -0.25),
                impact_head_euler: Vec3::new(0.0, 0.0, 0.0),
                wrench_bone: Some("gyro"),
                wrench_euler: Vec3::new(0.55, 0.85, 0.4),
                resistance_tremor: 0.06,
            },
            camera: CameraChoreographySpec {
                strain_pitch: 0.0,
                strain_roll: 0.035,
                strain_lean_z: -0.04,
                impact_pitch: 0.06,
                impact_roll: -0.055,
                impact_lean_z: 0.16,
                fov_zoom_delta: -8.0,
            },
            events: EVENTS_ORB_SHOVE,
            release_impulse: Vec3::new(0.0, 2.0, ORB_CORE_SHOVE_SPEED),
            release_spin: Vec3::new(8.0, 12.0, 4.0),
        },

        ExecutionVariantId::StalkerFrontRip
        | ExecutionVariantId::StalkerRearNeckSnap
        | ExecutionVariantId::StalkerSideFlankBreak
        | ExecutionVariantId::StalkerAirborneSlam => {
            let (domain, sectors, yaw_off, left_sock, right_sock, events, release) = match variant {
                ExecutionVariantId::StalkerRearNeckSnap => (
                    Grounded,
                    &[Rear][..],
                    PI,
                    ShoulderLeft,
                    NeckBack,
                    EVENTS_REAR_SNAP,
                    Vec3::new(0.0, 3.0, 14.0),
                ),
                ExecutionVariantId::StalkerSideFlankBreak => (
                    Grounded,
                    &[LeftSide, RightSide][..],
                    FRAC_PI_2 * 0.6,
                    ShoulderLeft,
                    ElbowLeft,
                    EVENTS_SIDE_BREAK,
                    Vec3::new(-10.0, 4.5, 9.5),
                ),
                ExecutionVariantId::StalkerAirborneSlam => (
                    Airborne,
                    &[Above, Front, Rear][..],
                    0.0,
                    ShoulderRight,
                    HeadCrown,
                    EVENTS_AIRBORNE_SLAM,
                    Vec3::new(0.0, -16.0, 11.0),
                ),
                _ => (
                    Grounded,
                    &[Front][..],
                    0.0,
                    HeadRightTemple,
                    JawFront,
                    EVENTS_STANDARD_FRONT,
                    Vec3::new(1.5, 4.5, 13.5),
                ),
            };
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::StalkerFinisher,
                domain,
                preferred_sectors: sectors,
                victim_yaw_offset: yaw_off,
                strike_dist_delta: -0.04,
                left_hand: HandChoreography {
                    socket: left_sock,
                    grab_offset: Vec3::new(-0.04, 0.02, 0.0),
                    strain_offset: Vec3::new(-0.08, 0.06, -0.08),
                    impact_offset: Vec3::new(-0.16, -0.10, 0.08),
                    release_offset: Vec3::new(-0.20, -0.08, -0.12),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: right_sock,
                    grab_offset: Vec3::new(0.04, 0.0, 0.0),
                    strain_offset: Vec3::new(0.10, 0.14, -0.12),
                    impact_offset: Vec3::new(0.10, -0.16, 0.14),
                    release_offset: Vec3::new(0.16, -0.10, 0.10),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.20, -0.18, 0.14),
                    strain_head_euler: Vec3::new(0.24, -0.26, 0.18),
                    impact_torso_euler: Vec3::new(-0.54, 0.42, -0.30),
                    impact_head_euler: Vec3::new(-0.85, 0.56, -0.35),
                    wrench_bone: Some("shoulder_L"),
                    wrench_euler: Vec3::new(-0.8, -0.5, 0.6),
                    resistance_tremor: 0.055,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: -0.03,
                    strain_roll: 0.04,
                    strain_lean_z: 0.08,
                    impact_pitch: 0.08,
                    impact_roll: -0.07,
                    impact_lean_z: 0.12,
                    fov_zoom_delta: -9.5,
                },
                events,
                release_impulse: release,
                release_spin: Vec3::new(-9.0, 8.5, -5.0),
            }
        }

        ExecutionVariantId::ShieldbearerFrontBreach
        | ExecutionVariantId::ShieldbearerRearTakedown
        | ExecutionVariantId::ShieldbearerSideShieldRip
        | ExecutionVariantId::ShieldbearerAirborneDrop => {
            let (domain, sectors, yaw_off, left_sock, right_sock, events, release) = match variant {
                ExecutionVariantId::ShieldbearerRearTakedown => (
                    Grounded,
                    &[Rear][..],
                    PI,
                    ShoulderLeft,
                    SpineMid,
                    EVENTS_REAR_SNAP,
                    Vec3::new(0.0, 2.5, 13.0),
                ),
                ExecutionVariantId::ShieldbearerSideShieldRip => (
                    Grounded,
                    &[LeftSide, RightSide][..],
                    FRAC_PI_2 * 0.6,
                    WeaponArm,
                    HeadLeftTemple,
                    EVENTS_SIDE_BREAK,
                    Vec3::new(-8.5, 3.5, 10.5),
                ),
                ExecutionVariantId::ShieldbearerAirborneDrop => (
                    AerialDrop,
                    &[Above][..],
                    0.0,
                    ShoulderRight,
                    HeadCrown,
                    EVENTS_AIRBORNE_SLAM,
                    Vec3::new(0.0, -14.0, 10.5),
                ),
                _ => (
                    Grounded,
                    &[Front][..],
                    0.0,
                    WeaponArm,
                    HeadCrown,
                    EVENTS_HEAVY_CORE,
                    Vec3::new(1.0, 3.5, 12.5),
                ),
            };
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::ShieldbearerFinisher,
                domain,
                preferred_sectors: sectors,
                victim_yaw_offset: yaw_off,
                strike_dist_delta: 0.0,
                left_hand: HandChoreography {
                    socket: left_sock,
                    grab_offset: Vec3::new(-0.05, 0.02, 0.0),
                    strain_offset: Vec3::new(-0.18, 0.06, -0.06),
                    impact_offset: Vec3::new(-0.24, -0.08, -0.10),
                    release_offset: Vec3::new(-0.26, -0.04, -0.16),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: right_sock,
                    grab_offset: Vec3::new(0.04, 0.02, -0.04),
                    strain_offset: Vec3::new(0.10, 0.16, -0.14),
                    impact_offset: Vec3::new(0.02, -0.14, 0.16),
                    release_offset: Vec3::new(0.10, -0.10, 0.10),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.14, 0.28, -0.16),
                    strain_head_euler: Vec3::new(0.16, 0.22, -0.12),
                    impact_torso_euler: Vec3::new(-0.46, -0.32, 0.24),
                    impact_head_euler: Vec3::new(-0.78, -0.35, 0.28),
                    wrench_bone: Some("shield"),
                    wrench_euler: Vec3::new(-0.45, -1.05, 0.55),
                    resistance_tremor: 0.05,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: -0.02,
                    strain_roll: -0.05,
                    strain_lean_z: 0.08,
                    impact_pitch: 0.09,
                    impact_roll: 0.07,
                    impact_lean_z: 0.14,
                    fov_zoom_delta: -9.0,
                },
                events,
                release_impulse: release,
                release_spin: Vec3::new(-7.5, 6.0, 4.5),
            }
        }

        ExecutionVariantId::MortarFrontTurretCrush
        | ExecutionVariantId::MortarRearCoreTear
        | ExecutionVariantId::MortarSideLegSnap
        | ExecutionVariantId::MortarAirborneSlam => {
            let (domain, sectors, yaw_off, left_sock, right_sock, events, release) = match variant {
                ExecutionVariantId::MortarRearCoreTear => (
                    Grounded,
                    &[Rear][..],
                    PI,
                    ShoulderLeft,
                    SpineMid,
                    EVENTS_REAR_SNAP,
                    Vec3::new(0.0, 3.0, 12.0),
                ),
                ExecutionVariantId::MortarSideLegSnap => (
                    Grounded,
                    &[LeftSide, RightSide][..],
                    FRAC_PI_2 * 0.65,
                    ShoulderLeft,
                    WeaponArm,
                    EVENTS_SIDE_BREAK,
                    Vec3::new(-9.0, 4.0, 9.0),
                ),
                ExecutionVariantId::MortarAirborneSlam => (
                    AerialDrop,
                    &[Above][..],
                    0.0,
                    ShoulderRight,
                    WeaponArm,
                    EVENTS_AIRBORNE_SLAM,
                    Vec3::new(0.0, -14.0, 10.0),
                ),
                _ => (
                    Grounded,
                    &[Front][..],
                    0.0,
                    ShoulderRight,
                    WeaponArm,
                    EVENTS_HEAVY_CORE,
                    Vec3::new(0.5, 3.5, 11.5),
                ),
            };
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::MortarFinisher,
                domain,
                preferred_sectors: sectors,
                victim_yaw_offset: yaw_off,
                strike_dist_delta: 0.0,
                left_hand: HandChoreography {
                    socket: left_sock,
                    grab_offset: Vec3::new(-0.04, 0.02, 0.0),
                    strain_offset: Vec3::new(-0.08, 0.06, -0.06),
                    impact_offset: Vec3::new(-0.10, -0.14, 0.08),
                    release_offset: Vec3::new(-0.16, -0.10, -0.10),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: right_sock,
                    grab_offset: Vec3::new(0.04, 0.04, 0.0),
                    strain_offset: Vec3::new(0.08, 0.18, -0.10),
                    impact_offset: Vec3::new(0.02, -0.22, 0.14),
                    release_offset: Vec3::new(0.10, -0.14, 0.08),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.22, -0.14, 0.12),
                    strain_head_euler: Vec3::new(0.32, 0.0, 0.16),
                    impact_torso_euler: Vec3::new(0.55, 0.20, -0.22),
                    impact_head_euler: Vec3::new(0.95, 0.0, -0.35),
                    wrench_bone: Some("barrel"),
                    wrench_euler: Vec3::new(0.85, 0.0, -0.3),
                    resistance_tremor: 0.05,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: 0.03,
                    strain_roll: -0.04,
                    strain_lean_z: 0.08,
                    impact_pitch: -0.12,
                    impact_roll: 0.06,
                    impact_lean_z: 0.14,
                    fov_zoom_delta: -9.5,
                },
                events,
                release_impulse: release,
                release_spin: Vec3::new(8.5, 4.5, -5.0),
            }
        }

        ExecutionVariantId::SiphonAirborneCoreRip => ExecutionChoreography {
            variant,
            clip_kind: GloryKillKind::SiphonFinisher,
            domain: Airborne,
            preferred_sectors: &[Front, Rear, LeftSide, RightSide, Above],
            victim_yaw_offset: 0.0,
            strike_dist_delta: -0.04,
            left_hand: HandChoreography {
                socket: ShoulderLeft,
                grab_offset: Vec3::new(-0.04, 0.0, 0.0),
                strain_offset: Vec3::new(-0.14, 0.04, -0.06),
                impact_offset: Vec3::new(-0.22, 0.06, -0.14),
                release_offset: Vec3::new(-0.24, 0.02, -0.18),
                allow_impact_penetration: false,
                ik_strength: 1.0,
            },
            right_hand: HandChoreography {
                socket: CoreFront,
                grab_offset: Vec3::new(0.02, 0.0, -0.02),
                strain_offset: Vec3::new(0.06, 0.02, 0.10),
                impact_offset: Vec3::new(0.14, 0.08, -0.24),
                release_offset: Vec3::new(0.18, 0.06, -0.28),
                allow_impact_penetration: true,
                ik_strength: 1.0,
            },
            enemy_reaction: EnemyReactionSpec {
                strain_torso_euler: Vec3::new(0.18, 0.35, 0.15),
                strain_head_euler: Vec3::new(0.0, 0.45, 0.0),
                impact_torso_euler: Vec3::new(-0.52, -0.45, -0.32),
                impact_head_euler: Vec3::new(-0.4, -0.6, 0.0),
                wrench_bone: None,
                wrench_euler: Vec3::ZERO,
                resistance_tremor: 0.065,
            },
            camera: CameraChoreographySpec {
                strain_pitch: -0.02,
                strain_roll: 0.04,
                strain_lean_z: 0.10,
                impact_pitch: 0.09,
                impact_roll: -0.06,
                impact_lean_z: -0.10,
                fov_zoom_delta: -10.0,
            },
            events: EVENTS_HEAVY_CORE,
            release_impulse: Vec3::new(0.0, -8.5, 13.5),
            release_spin: Vec3::new(-10.0, 14.0, 6.0),
        },

        ExecutionVariantId::SplitterFrontShellCrack
        | ExecutionVariantId::SplitterRearSpineSplit
        | ExecutionVariantId::SplitterAirborneDrop => {
            let (domain, sectors, yaw_off, events, release) = match variant {
                ExecutionVariantId::SplitterRearSpineSplit => (
                    Grounded,
                    &[Rear][..],
                    PI,
                    EVENTS_REAR_SNAP,
                    Vec3::new(0.0, 3.0, 12.5),
                ),
                ExecutionVariantId::SplitterAirborneDrop => (
                    AerialDrop,
                    &[Above][..],
                    0.0,
                    EVENTS_AIRBORNE_SLAM,
                    Vec3::new(0.0, -14.5, 10.5),
                ),
                _ => (
                    Grounded,
                    &[Front, LeftSide, RightSide][..],
                    0.0,
                    EVENTS_HEAVY_CORE,
                    Vec3::new(0.0, 3.5, 12.5),
                ),
            };
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::SplitterFinisher,
                domain,
                preferred_sectors: sectors,
                victim_yaw_offset: yaw_off,
                strike_dist_delta: -0.04,
                left_hand: HandChoreography {
                    socket: ShoulderRight,
                    grab_offset: Vec3::new(-0.04, 0.02, 0.0),
                    strain_offset: Vec3::new(-0.20, 0.04, -0.06),
                    impact_offset: Vec3::new(-0.28, 0.02, -0.12),
                    release_offset: Vec3::new(-0.28, -0.04, -0.16),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: CoreFront,
                    grab_offset: Vec3::new(0.06, 0.0, -0.04),
                    strain_offset: Vec3::new(0.14, 0.06, -0.14),
                    impact_offset: Vec3::new(0.02, -0.04, 0.18),
                    release_offset: Vec3::new(0.12, 0.0, 0.14),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.16, 0.0, 0.12),
                    strain_head_euler: Vec3::new(0.0, 0.0, 0.0),
                    impact_torso_euler: Vec3::new(-0.48, 0.18, -0.22),
                    impact_head_euler: Vec3::new(0.0, 0.0, 0.0),
                    wrench_bone: Some("shell_L"),
                    wrench_euler: Vec3::new(0.0, 0.65, -0.55),
                    resistance_tremor: 0.055,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: -0.02,
                    strain_roll: -0.035,
                    strain_lean_z: 0.08,
                    impact_pitch: 0.08,
                    impact_roll: 0.06,
                    impact_lean_z: 0.14,
                    fov_zoom_delta: -9.5,
                },
                events,
                release_impulse: release,
                release_spin: Vec3::new(-8.0, 5.5, 4.0),
            }
        }

        ExecutionVariantId::PhaserFrontVisorShatter
        | ExecutionVariantId::PhaserRearWingTear
        | ExecutionVariantId::PhaserSideBladeSnap
        | ExecutionVariantId::PhaserAirborneIntercept => {
            let (domain, sectors, yaw_off, left_sock, right_sock, events, release) = match variant {
                ExecutionVariantId::PhaserRearWingTear => (
                    Grounded,
                    &[Rear][..],
                    PI,
                    ShoulderLeft,
                    SpineMid,
                    EVENTS_REAR_SNAP,
                    Vec3::new(0.0, 4.0, 14.5),
                ),
                ExecutionVariantId::PhaserSideBladeSnap => (
                    Grounded,
                    &[LeftSide, RightSide][..],
                    FRAC_PI_2 * 0.65,
                    ShoulderLeft,
                    ElbowLeft,
                    EVENTS_SIDE_BREAK,
                    Vec3::new(-9.5, 4.5, 10.5),
                ),
                ExecutionVariantId::PhaserAirborneIntercept => (
                    Airborne,
                    &[Above, Front, Rear][..],
                    0.0,
                    ShoulderRight,
                    HeadCrown,
                    EVENTS_AIRBORNE_SLAM,
                    Vec3::new(0.0, -15.5, 12.0),
                ),
                _ => (
                    Grounded,
                    &[Front][..],
                    0.0,
                    JawFront,
                    ShoulderLeft,
                    EVENTS_STANDARD_FRONT,
                    Vec3::new(1.5, 4.5, 14.0),
                ),
            };
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::PhaserFinisher,
                domain,
                preferred_sectors: sectors,
                victim_yaw_offset: yaw_off,
                strike_dist_delta: -0.04,
                left_hand: HandChoreography {
                    socket: left_sock,
                    grab_offset: Vec3::new(-0.04, 0.0, 0.0),
                    strain_offset: Vec3::new(-0.10, 0.06, -0.10),
                    impact_offset: Vec3::new(0.06, 0.08, 0.16),
                    release_offset: Vec3::new(0.10, 0.06, 0.18),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                right_hand: HandChoreography {
                    socket: right_sock,
                    grab_offset: Vec3::new(0.04, 0.02, 0.0),
                    strain_offset: Vec3::new(0.12, -0.04, -0.08),
                    impact_offset: Vec3::new(-0.14, 0.12, -0.12),
                    release_offset: Vec3::new(-0.18, 0.06, -0.16),
                    allow_impact_penetration: false,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.16, 0.25, -0.18),
                    strain_head_euler: Vec3::new(0.20, 0.30, -0.22),
                    impact_torso_euler: Vec3::new(-0.56, -0.45, 0.32),
                    impact_head_euler: Vec3::new(-0.90, -0.58, 0.42),
                    wrench_bone: Some("wing_L"),
                    wrench_euler: Vec3::new(-0.4, -0.8, 0.9),
                    resistance_tremor: 0.06,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: -0.02,
                    strain_roll: 0.06,
                    strain_lean_z: 0.08,
                    impact_pitch: 0.10,
                    impact_roll: -0.08,
                    impact_lean_z: 0.12,
                    fov_zoom_delta: -9.5,
                },
                events,
                release_impulse: release,
                release_spin: Vec3::new(-10.0, 11.0, -6.5),
            }
        }

        ExecutionVariantId::BossFrontCoreExecution
        | ExecutionVariantId::BossRearReactorTear
        | ExecutionVariantId::BossAirborneExecution => {
            let (domain, sectors, yaw_off, right_sock, events) = match variant {
                ExecutionVariantId::BossRearReactorTear => (
                    Grounded,
                    &[Rear][..],
                    PI,
                    SpineMid,
                    EVENTS_REAR_SNAP,
                ),
                ExecutionVariantId::BossAirborneExecution => (
                    Airborne,
                    &[Above, Front, Rear, LeftSide, RightSide][..],
                    0.0,
                    CoreFront,
                    EVENTS_HEAVY_CORE,
                ),
                _ => (
                    Grounded,
                    &[Front, LeftSide, RightSide][..],
                    0.0,
                    CoreFront,
                    EVENTS_HEAVY_CORE,
                ),
            };
            ExecutionChoreography {
                variant,
                clip_kind: GloryKillKind::BossFinisher,
                domain,
                preferred_sectors: sectors,
                victim_yaw_offset: yaw_off,
                strike_dist_delta: 0.05,
                left_hand: HandChoreography {
                    socket: ShoulderLeft,
                    grab_offset: Vec3::new(-0.08, 0.04, 0.0),
                    strain_offset: Vec3::new(-0.14, 0.08, -0.08),
                    impact_offset: Vec3::new(-0.18, -0.06, -0.10),
                    release_offset: Vec3::new(-0.24, -0.06, -0.18),
                    allow_impact_penetration: false,
                    ik_strength: 0.95,
                },
                right_hand: HandChoreography {
                    socket: right_sock,
                    grab_offset: Vec3::new(0.06, 0.0, -0.04),
                    strain_offset: Vec3::new(0.10, 0.04, 0.14),
                    impact_offset: Vec3::new(0.08, 0.16, -0.30),
                    release_offset: Vec3::new(0.18, 0.16, -0.34),
                    allow_impact_penetration: true,
                    ik_strength: 1.0,
                },
                enemy_reaction: EnemyReactionSpec {
                    strain_torso_euler: Vec3::new(0.18, 0.0, 0.08),
                    strain_head_euler: Vec3::new(0.22, 0.14, 0.0),
                    impact_torso_euler: Vec3::new(-0.52, 0.0, -0.16),
                    impact_head_euler: Vec3::new(-0.68, 0.22, -0.20),
                    wrench_bone: None,
                    wrench_euler: Vec3::ZERO,
                    resistance_tremor: 0.045,
                },
                camera: CameraChoreographySpec {
                    strain_pitch: 0.04,
                    strain_roll: -0.04,
                    strain_lean_z: 0.12,
                    impact_pitch: 0.12,
                    impact_roll: 0.07,
                    impact_lean_z: -0.14,
                    fov_zoom_delta: -11.0,
                },
                events,
                release_impulse: Vec3::new(0.0, 3.5, 11.0),
                release_spin: Vec3::new(-6.0, 2.0, 2.5),
            }
        }
    }
}

pub fn candidate_variants_for_enemy(kind: EnemyKind) -> &'static [ExecutionVariantId] {
    use ExecutionVariantId::*;
    match kind {
        EnemyKind::Swarmer => &[
            FrontJawRip,
            RearSpineSnap,
            GroundedPistonCurb,
            SideArmBeatdown,
            FrontClapCrush,
            AirborneMidairCrush,
            AirborneAerialSlam,
        ],
        EnemyKind::Brute => &[
            BruteFrontHelmCrusher,
            BruteSideArmBreaker,
            BruteFrontCoreExcision,
            BruteFrontUppercut,
            BruteRearBackbreaker,
            BruteAirborneDropCrush,
        ],
        EnemyKind::VolatileOrb => &[OrbCoreShove],
        EnemyKind::Stalker => &[
            StalkerFrontRip,
            StalkerRearNeckSnap,
            StalkerSideFlankBreak,
            StalkerAirborneSlam,
        ],
        EnemyKind::Shieldbearer => &[
            ShieldbearerFrontBreach,
            ShieldbearerRearTakedown,
            ShieldbearerSideShieldRip,
            ShieldbearerAirborneDrop,
        ],
        EnemyKind::Bombardier => &[
            MortarFrontTurretCrush,
            MortarRearCoreTear,
            MortarSideLegSnap,
            MortarAirborneSlam,
        ],
        EnemyKind::SiphonWeaver => &[SiphonAirborneCoreRip],
        EnemyKind::Splitter => &[
            SplitterFrontShellCrack,
            SplitterRearSpineSplit,
            SplitterAirborneDrop,
        ],
        EnemyKind::Phaser => &[
            PhaserFrontVisorShatter,
            PhaserRearWingTear,
            PhaserSideBladeSnap,
            PhaserAirborneIntercept,
        ],
        EnemyKind::IronWarden | EnemyKind::ApexColossus => &[
            BossFrontCoreExecution,
            BossRearReactorTear,
            BossAirborneExecution,
        ],
        EnemyKind::RicochetOverlord | EnemyKind::CryoArchon => &[BossAirborneExecution],
    }
}

/// Computes the player's approach sector relative to the enemy's current orientation and elevation.
pub fn compute_approach_sector(
    player_pos: Vec3,
    victim_pos: Vec3,
    victim_rot: Quat,
    victim_head_height: f32,
) -> ApproachSector {
    let to_player = player_pos - victim_pos;
    let horiz = Vec3::new(to_player.x, 0.0, to_player.z);
    let horiz_dist = horiz.length();
    if to_player.y > (victim_head_height * 0.72).max(0.85) && to_player.y > horiz_dist * 0.45 {
        return ApproachSector::Above;
    }
    if horiz_dist < 0.001 {
        return ApproachSector::Front;
    }
    let dir = horiz / horiz_dist;
    let enemy_fwd = {
        let f = victim_rot * Vec3::NEG_Z;
        Vec3::new(f.x, 0.0, f.z).normalize_or_zero()
    };
    let enemy_right = {
        let r = victim_rot * Vec3::X;
        Vec3::new(r.x, 0.0, r.z).normalize_or_zero()
    };
    let fwd_dot = dir.dot(enemy_fwd);
    let right_dot = dir.dot(enemy_right);

    if fwd_dot >= 0.48 {
        ApproachSector::Front
    } else if fwd_dot <= -0.48 {
        ApproachSector::Rear
    } else if right_dot >= 0.0 {
        ApproachSector::RightSide
    } else {
        ApproachSector::LeftSide
    }
}

/// Selects the best contextual execution variant matching approach sector, domain (grounded vs airborne),
/// movement state, and avoiding recently played variants whenever alternatives exist.
pub fn select_execution_variant(
    enemy_kind: EnemyKind,
    sector: ApproachSector,
    domain: ExecutionDomain,
    move_ctx: PlayerMoveContext,
    recent: &VecDeque<(EnemyKind, ExecutionVariantId)>,
    counter: u32,
) -> ExecutionVariantId {
    let candidates = candidate_variants_for_enemy(enemy_kind);
    if candidates.len() <= 1 {
        return candidates[0];
    }

    // Strict domain filter first: NEVER pick a grounded-only finisher when the interaction is Airborne!
    let domain_compatible = |c_dom: ExecutionDomain| -> bool {
        match domain {
            ExecutionDomain::Grounded => c_dom == ExecutionDomain::Grounded,
            ExecutionDomain::Airborne => {
                matches!(c_dom, ExecutionDomain::Airborne | ExecutionDomain::AerialDrop)
            }
            ExecutionDomain::AerialDrop => {
                matches!(c_dom, ExecutionDomain::AerialDrop | ExecutionDomain::Airborne)
            }
        }
    };

    let mut best_variant = candidates[0];
    let mut best_score = f32::NEG_INFINITY;

    for (idx, &cand) in candidates.iter().enumerate() {
        let ch = choreography_for_variant(cand);
        let mut score = 0.0f32;

        // Strong domain match / hard penalty for mismatch
        if domain_compatible(ch.domain) {
            score += 40.0;
            if ch.domain == domain {
                score += 10.0;
            }
        } else if domain != ExecutionDomain::Grounded && ch.domain == ExecutionDomain::Grounded {
            score -= 60.0;
        } else {
            score -= 20.0;
        }

        // Approach sector alignment
        if ch.preferred_sectors.contains(&sector) {
            score += 24.0;
        } else if sector == ApproachSector::Above
            && ch.preferred_sectors.contains(&ApproachSector::Front)
        {
            score += 6.0;
        }

        // Movement state affinity
        match move_ctx {
            PlayerMoveContext::Slamming => {
                if matches!(
                    cand,
                    ExecutionVariantId::AirborneAerialSlam
                        | ExecutionVariantId::GroundedPistonCurb
                        | ExecutionVariantId::BruteAirborneDropCrush
                        | ExecutionVariantId::BruteFrontHelmCrusher
                        | ExecutionVariantId::ShieldbearerAirborneDrop
                        | ExecutionVariantId::MortarAirborneSlam
                        | ExecutionVariantId::SplitterAirborneDrop
                ) {
                    score += 14.0;
                }
            }
            PlayerMoveContext::Dashing | PlayerMoveContext::Grappling => {
                if matches!(
                    cand,
                    ExecutionVariantId::FrontClapCrush
                        | ExecutionVariantId::BruteFrontUppercut
                        | ExecutionVariantId::PhaserAirborneIntercept
                        | ExecutionVariantId::StalkerFrontRip
                ) {
                    score += 8.0;
                }
            }
            _ => {}
        }

        // Anti-repetition penalty (strongest for most recent, decaying over history)
        for (age, &(prev_kind, prev_var)) in recent.iter().rev().enumerate() {
            if prev_kind == enemy_kind && prev_var == cand {
                score -= match age {
                    0 => 28.0,
                    1 => 14.0,
                    2 => 7.0,
                    _ => 3.0,
                };
                break;
            }
        }

        // Deterministic tie-breaker rotating across counter so identical front approaches still vary!
        let rot_bonus = (((idx as u32).wrapping_add(counter)) % (candidates.len() as u32)) as f32
            * 0.35;
        score += rot_bonus;

        if score > best_score {
            best_score = score;
            best_variant = cand;
        }
    }

    best_variant
}

// ============================================================================
// Pure Math: Shared Frame, 2-Bone Analytical IK, Shoulder Protraction, Anti-Clip
// ============================================================================

#[derive(Reflect, Default, Clone, Copy, Debug)]
pub struct ExecutionFrame {
    pub origin: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub ground_y: f32,
    pub is_airborne: bool,
    pub player_target_pos: Vec3,
    pub victim_target_pos: Vec3,
    pub player_target_yaw: f32,
    pub player_target_pitch: f32,
    pub victim_target_yaw: f32,
}

impl ExecutionFrame {
    /// Transforms a local offset `(+X right, +Y up, +Z forward from player toward victim)` into world space.
    pub fn local_dir_to_world(&self, v: Vec3) -> Vec3 {
        self.right * v.x + self.up * v.y + self.forward * v.z
    }
}

/// Analytical 2-bone inverse kinematics solver (Law of Cosines) with zero-NaN guards.
/// Returns `(elbow_pos, solved_wrist_pos)` in the same coordinate space as inputs.
pub fn solve_two_bone_ik(
    shoulder: Vec3,
    target: Vec3,
    pole: Vec3,
    upper_len: f32,
    lower_len: f32,
) -> (Vec3, Vec3) {
    let l1 = upper_len.max(0.001);
    let l2 = lower_len.max(0.001);

    let to_target = target - shoulder;
    let raw_dist = to_target.length();
    let dir = if raw_dist > 1e-5 {
        to_target / raw_dist
    } else {
        Vec3::NEG_Z
    };

    let min_reach = (l1 - l2).abs() + 0.015;
    let max_reach = (l1 + l2) * 0.988;
    let d = raw_dist.clamp(min_reach, max_reach);
    let clamped_wrist = shoulder + dir * d;

    // Bend plane normal from pole hint
    let to_pole = pole - shoulder;
    let pole_proj = to_pole - dir * to_pole.dot(dir);
    let bend_dir = if pole_proj.length_squared() > 1e-6 {
        pole_proj.normalize()
    } else {
        let fallback = if dir.y.abs() < 0.9 { Vec3::NEG_Y } else { Vec3::X };
        (fallback - dir * fallback.dot(dir)).normalize_or_zero()
    };

    // Law of cosines for angle at shoulder
    let cos_alpha = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_alpha = (1.0 - cos_alpha * cos_alpha).max(0.0).sqrt();

    let elbow = shoulder + dir * (l1 * cos_alpha) + bend_dir * (l1 * sin_alpha);
    (elbow, clamped_wrist)
}

/// Computes a smooth, anatomically bounded shoulder protraction (leaning forward into the grab/strike)
/// when the target wrist exceeds the natural resting arm reach.
pub fn protract_shoulder(
    rest_shoulder: Vec3,
    target_wrist: Vec3,
    max_arm_reach: f32,
    max_protraction: f32,
) -> Vec3 {
    let delta = target_wrist - rest_shoulder;
    let dist = delta.length();
    let comfortable_reach = max_arm_reach * 0.92;
    if dist <= comfortable_reach || dist < 1e-5 {
        return rest_shoulder;
    }
    let excess = (dist - comfortable_reach).min(max_protraction.max(0.0));
    rest_shoulder + (delta / dist) * excess
}

/// Pushes a hand target point outside an enemy's body ellipsoid so hands wrap around geometry
/// rather than slicing through the torso/skull.
pub fn push_out_of_ellipsoid(
    point: Vec3,
    center: Vec3,
    radii: Vec3,
    margin: f32,
) -> Vec3 {
    let r = Vec3::new(
        (radii.x + margin).max(0.05),
        (radii.y + margin).max(0.05),
        (radii.z + margin).max(0.05),
    );
    let rel = point - center;
    let norm = Vec3::new(rel.x / r.x, rel.y / r.y, rel.z / r.z);
    let len_sq = norm.length_squared();
    if len_sq >= 1.0 {
        return point;
    }
    let dir = if len_sq > 1e-6 {
        norm / len_sq.sqrt()
    } else {
        Vec3::NEG_Z
    };
    center + Vec3::new(dir.x * r.x, dir.y * r.y, dir.z * r.z)
}

fn lerp_angle_shortest(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a) % TAU;
    if diff > PI {
        diff -= TAU;
    } else if diff < -PI {
        diff += TAU;
    }
    a + diff * t
}

fn angle_diff_shortest(a: f32, b: f32) -> f32 {
    let mut diff = (b - a) % TAU;
    if diff > PI {
        diff -= TAU;
    } else if diff < -PI {
        diff += TAU;
    }
    diff
}

/// Velocity-continuous cubic Hermite interpolation from `p0` (with velocity `v0`) to `p1` (resting velocity `0`)
/// over duration `dur` at normalized parameter `u in [0, 1]`.
pub fn hermite_approach(p0: Vec3, v0: Vec3, p1: Vec3, dur: f32, u: f32) -> Vec3 {
    let t = u.clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    // Clamp tangent magnitude so high entry velocity never overshoots behind the victim
    let max_tangent = (p1 - p0).length() * 1.15;
    let m0 = (v0 * dur).clamp_length_max(max_tangent.max(0.25));
    p0 * h00 + m0 * h10 + p1 * h01
}

// ============================================================================
// Skeletal Caching Components & Ragdoll Corpse Component
// ============================================================================

/// Computes rest-roll-preserving swing rotations for a 3-bone arm chain (`shoulder -> elbow -> wrist`)
/// whose bones extend along local `+Y`, preserving the exact authored Blender gauntlet/claw/hammer roll.
pub fn solve_arm_chain_rotations(
    shoulder_rest: Quat,
    elbow_rest: Quat,
    wrist_rest: Quat,
    upper_dir_vr: Vec3,
    lower_dir_vr: Vec3,
    wrist_dir_vr: Vec3,
    side_sign: f32,
) -> (Quat, Quat, Quat) {
    let rest_upper_dir = (shoulder_rest * Vec3::Y).normalize_or_zero();
    let shoulder_swing = if upper_dir_vr.length_squared() > 0.5 && rest_upper_dir.length_squared() > 0.5 {
        Quat::from_rotation_arc(rest_upper_dir, upper_dir_vr.normalize())
    } else {
        Quat::IDENTITY
    };
    let shoulder_rot_vr = (shoulder_swing * shoulder_rest).normalize();

    let rest_elbow_vr = (shoulder_rot_vr * elbow_rest).normalize();
    let rest_lower_dir = (rest_elbow_vr * Vec3::Y).normalize_or_zero();
    let elbow_swing = if lower_dir_vr.length_squared() > 0.5 && rest_lower_dir.length_squared() > 0.5 {
        Quat::from_rotation_arc(rest_lower_dir, lower_dir_vr.normalize())
    } else {
        Quat::IDENTITY
    };
    let elbow_rot_vr = (elbow_swing * rest_elbow_vr).normalize();
    let elbow_local_rot = (shoulder_rot_vr.inverse() * elbow_rot_vr).normalize();

    let rest_wrist_vr = (elbow_rot_vr * wrist_rest).normalize();
    let rest_wrist_dir = (rest_wrist_vr * Vec3::Y).normalize_or_zero();
    let wrist_swing = if wrist_dir_vr.length_squared() > 0.5 && rest_wrist_dir.length_squared() > 0.5 {
        Quat::from_rotation_arc(rest_wrist_dir, wrist_dir_vr.normalize())
    } else {
        Quat::IDENTITY
    };
    // Subtle inward grip cup around forearm +Y axis so palms face inward toward enemy body
    let grip_cup = Quat::from_rotation_y(-side_sign * 0.28);
    let wrist_rot_vr = (wrist_swing * rest_wrist_vr * grip_cup).normalize();
    let wrist_local_rot = (elbow_rot_vr.inverse() * wrist_rot_vr).normalize();

    (shoulder_rot_vr, elbow_local_rot, wrist_local_rot)
}

/// Mirrors a lateral socket when approaching from the enemy's right flank so right-side
/// takedowns naturally target the enemy's right arm/flank instead of spinning them 130 degrees.
pub fn mirror_socket_for_right_flank(socket: EnemySocketKind) -> EnemySocketKind {
    match socket {
        EnemySocketKind::ShoulderLeft => EnemySocketKind::ShoulderRight,
        EnemySocketKind::ShoulderRight => EnemySocketKind::ShoulderLeft,
        EnemySocketKind::ElbowLeft => EnemySocketKind::ElbowRight,
        EnemySocketKind::ElbowRight => EnemySocketKind::ElbowLeft,
        EnemySocketKind::HeadLeftTemple => EnemySocketKind::HeadRightTemple,
        EnemySocketKind::HeadRightTemple => EnemySocketKind::HeadLeftTemple,
        other => other,
    }
}

pub fn mirror_bone_name_for_right_flank(name: &'static str) -> &'static str {
    match name {
        "shoulder_L" => "shoulder_R",
        "shoulder_R" => "shoulder_L",
        "elbow_L" => "elbow_R",
        "elbow_R" => "elbow_L",
        "wing_L" => "wing_R",
        "wing_R" => "wing_L",
        "shell_L" => "shell_R",
        "shell_R" => "shell_L",
        other => other,
    }
}

/// Returns a choreography adapted for the actual approach sector (e.g., mirroring side takedowns
/// cleanly when approaching from the enemy's right flank).
pub fn choreography_for_context(
    variant: ExecutionVariantId,
    sector: ApproachSector,
) -> ExecutionChoreography {
    let mut ch = choreography_for_variant(variant);
    let is_side_choreo = ch.victim_yaw_offset.abs() > 0.1 && ch.victim_yaw_offset.abs() < 2.5;
    if is_side_choreo && sector == ApproachSector::RightSide {
        ch.victim_yaw_offset = -ch.victim_yaw_offset;
        ch.left_hand.socket = mirror_socket_for_right_flank(ch.left_hand.socket);
        ch.right_hand.socket = mirror_socket_for_right_flank(ch.right_hand.socket);
        ch.enemy_reaction.strain_torso_euler.y = -ch.enemy_reaction.strain_torso_euler.y;
        ch.enemy_reaction.strain_torso_euler.z = -ch.enemy_reaction.strain_torso_euler.z;
        ch.enemy_reaction.impact_torso_euler.y = -ch.enemy_reaction.impact_torso_euler.y;
        ch.enemy_reaction.impact_torso_euler.z = -ch.enemy_reaction.impact_torso_euler.z;
        ch.enemy_reaction.wrench_bone = ch
            .enemy_reaction
            .wrench_bone
            .map(mirror_bone_name_for_right_flank);
        ch.enemy_reaction.wrench_euler.y = -ch.enemy_reaction.wrench_euler.y;
        ch.enemy_reaction.wrench_euler.z = -ch.enemy_reaction.wrench_euler.z;
        ch.camera.strain_roll = -ch.camera.strain_roll;
        ch.camera.impact_roll = -ch.camera.impact_roll;
        ch.release_impulse.x = -ch.release_impulse.x;
        ch.release_spin.y = -ch.release_spin.y;
        ch.release_spin.z = -ch.release_spin.z;
    }
    ch
}

#[derive(Clone, Debug)]
pub struct CachedBoneInfo {
    pub entity: Entity,
    /// Rest rotation relative to the enemy's root entity (for canonical enemy-space socket offsets).
    pub rest_rot_in_owner: Quat,
}

#[derive(Component, Debug, Default)]
pub struct EnemyBoneCache {
    pub visual_root: Option<Entity>,
    pub visual_scale: f32,
    pub bones: HashMap<String, CachedBoneInfo>,
}

#[derive(Clone, Copy, Debug)]
pub struct ArmChainCache {
    pub shoulder: Entity,
    pub elbow: Entity,
    pub wrist: Entity,
    pub upper_len: f32,
    pub lower_len: f32,
    pub shoulder_rest_local: Transform,
    pub elbow_rest_local: Transform,
    pub wrist_rest_local: Transform,
}

#[derive(Component, Debug)]
pub struct ViewmodelArmCache {
    pub view_root: Entity,
    pub left: ArmChainCache,
    pub right: ArmChainCache,
}

#[derive(Component, Debug)]
pub struct GloryKillRagdoll {
    pub kind: EnemyKind,
    pub splat_played: bool,
    pub prev_speed: f32,
    pub age: f32,
}

pub(crate) fn release_corpse(
    commands: &mut Commands,
    debris_pool: &mut DebrisPool,
    entity: Entity,
    kind: EnemyKind,
    (velocity, spin): (Vec3, Vec3),
    bounty: Option<(u64, u32)>,
) {
    while debris_pool.entities.len() >= MAX_DEBRIS {
        if let Some(oldest) = debris_pool.entities.pop_front() {
            commands.entity(oldest).try_despawn();
        }
    }
    let mut corpse = commands.entity(entity);
    corpse.remove::<(Enemy, BossHealth)>().insert((
        GloryKillRagdoll {
            kind,
            splat_played: false,
            prev_speed: velocity.length(),
            age: 0.0,
        },
        Debris {
            lifetime: RAGDOLL_LIFETIME_SECS,
        },
        LockedAxes::new(),
        LinearVelocity(velocity),
        AngularVelocity(spin),
        GravityScale(2.7),
        Friction::new(0.62),
        Restitution::new(0.28),
        LinearDamping(0.32),
        AngularDamping(0.45),
        CollisionLayers::new(GameLayer::Debris, [GameLayer::Arena]),
    ));
    if let Some(bounty) = bounty {
        corpse.insert(crate::roadmap::parasite::CorpseBounty(bounty));
    }
    debris_pool.entities.push_back(entity);
}

// ============================================================================
// Resources: ActiveGloryKill (Extended, Backward-Compatible), Debug & Telemetry
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct DebugCandidateSample {
    pub pos: Vec3,
    pub accepted: bool,
}

#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct GloryKillDebugConfig {
    pub enabled: bool,
    pub draw_sockets: bool,
    pub draw_ik_chains: bool,
    pub draw_alignment_frame: bool,
    pub draw_candidates: bool,
    pub log_events: bool,
}

impl Default for GloryKillDebugConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            draw_sockets: true,
            draw_ik_chains: true,
            draw_alignment_frame: true,
            draw_candidates: true,
            log_events: false,
        }
    }
}

#[derive(Resource, Default, Debug, Clone)]
pub struct GloryKillRuntimeTelemetry {
    pub left_target_world: Option<Vec3>,
    pub right_target_world: Option<Vec3>,
    pub left_wrist_world: Option<Vec3>,
    pub right_wrist_world: Option<Vec3>,
    pub left_elbow_world: Option<Vec3>,
    pub right_elbow_world: Option<Vec3>,
    pub left_shoulder_world: Option<Vec3>,
    pub right_shoulder_world: Option<Vec3>,
    pub left_hand_error: f32,
    pub right_hand_error: f32,
    pub position_error: f32,
    pub yaw_error_deg: f32,
    pub last_impact_world: Option<Vec3>,
    pub tested_candidates: Vec<DebugCandidateSample>,
    pub recent_history: VecDeque<(EnemyKind, ExecutionVariantId)>,
    pub saved_player_layers: Option<CollisionLayers>,
    pub saved_victim_layers: Option<CollisionLayers>,
    pub saved_player_gravity: f32,
    pub saved_victim_gravity: f32,
    pub clips_paused_for_hitstop: bool,
}

impl GloryKillRuntimeTelemetry {
    pub fn clear_active_frame(&mut self) {
        self.left_target_world = None;
        self.right_target_world = None;
        self.left_wrist_world = None;
        self.right_wrist_world = None;
        self.left_elbow_world = None;
        self.right_elbow_world = None;
        self.left_shoulder_world = None;
        self.right_shoulder_world = None;
        self.left_hand_error = 0.0;
        self.right_hand_error = 0.0;
        self.position_error = 0.0;
        self.yaw_error_deg = 0.0;
        self.tested_candidates.clear();
        self.saved_player_layers = None;
        self.saved_victim_layers = None;
        self.clips_paused_for_hitstop = false;
    }
}

/// Primary Glory Kill state machine resource.
/// Preserves existing public fields (`active`, `victim`, `kind`, `execution_counter`, `total_glory_kills`, `reset`)
/// used by `verify.rs`, `showcase.rs`, and `combat.rs`.
#[derive(Resource, Reflect, Default, Debug, Clone)]
#[reflect(Resource)]
pub struct ActiveGloryKill {
    pub active: bool,
    pub phase: GloryKillPhase,
    pub victim: Option<Entity>,
    pub victim_kind: Option<EnemyKind>,
    pub victim_scale: f32,
    pub kind: Option<GloryKillKind>,
    pub variant: ExecutionVariantId,
    pub approach_sector: ApproachSector,
    pub domain: ExecutionDomain,
    pub frame: ExecutionFrame,

    // Approach & Alignment state
    pub phase_timer: f32,
    pub lunge_timer: f32,
    pub lunge_duration: f32,
    pub start_pos: Vec3,
    pub entry_velocity: Vec3,
    pub target_pos: Vec3,
    pub start_yaw: f32,
    pub start_pitch: f32,
    pub target_yaw: f32,
    pub target_pitch: f32,
    pub victim_start_pos: Vec3,
    pub victim_pos: Vec3,
    pub victim_start_yaw: f32,
    pub victim_face_yaw: f32,

    // Synchronized execution timeline & events
    pub anim_started: bool,
    pub anim_elapsed: f32,
    pub anim_duration: f32,
    pub impact_time: f32,
    pub impact_fired: bool,
    pub fired_event_mask: u32,
    pub ik_weight: f32,
    pub fov_blend: f32,
    pub contact_verified: bool,
    pub camera_offset_local: Vec3,
    pub camera_euler_offset: Vec3,
    pub preserved_exit_vel: Vec3,
    /// When `Some((player_idx, victim_slot))`, plays the matched synchronized `rc_gk_*` clip pair.
    pub staged_execution: Option<(usize, u8)>,
    pub staged_release_time: Option<f32>,
    /// True if live `SOCKET_*` GLB child nodes were resolved during this execution.
    pub resolved_socket_node: bool,

    // Counters
    pub execution_counter: u32,
    pub total_glory_kills: u32,
}

impl ActiveGloryKill {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn normalized_exec_time(&self) -> f32 {
        if self.anim_duration <= 0.001 {
            return 0.0;
        }
        (self.anim_elapsed / self.anim_duration).clamp(0.0, 1.0)
    }

    #[allow(dead_code)]
    pub fn expected_gauntlet_clip(
        &self,
        clips: &crate::assets::GauntletClips,
    ) -> Option<AnimationNodeIndex> {
        if let Some((idx, _)) = self.staged_execution {
            Some(clips.rc.staged_executions[idx.min(13)])
        } else {
            self.kind.map(|gk| gk.gauntlet_clip(clips))
        }
    }

    #[allow(dead_code)]
    pub fn expected_victim_clip(
        &self,
        assets: &GameAssets,
        kind: EnemyKind,
    ) -> Option<AnimationNodeIndex> {
        if let Some((_, slot)) = self.staged_execution {
            let rc = assets.enemy_rc_clips(kind);
            if slot == 1 {
                rc.staged_gk_secondary.or(rc.staged_gk_primary)
            } else {
                rc.staged_gk_primary
            }
        } else {
            self.kind.map(|gk| gk.victim_clip(assets, kind))
        }
    }
}

// ============================================================================
// Plugin Registration
// ============================================================================

pub struct GloryKillPlugin;

impl Plugin for GloryKillPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<GloryKillPhase>()
            .register_type::<ApproachSector>()
            .register_type::<ExecutionDomain>()
            .register_type::<PlayerMoveContext>()
            .register_type::<EnemySocketKind>()
            .register_type::<ExecutionVariantId>()
            .register_type::<ExecutionFrame>()
            .register_type::<GloryKillDebugConfig>()
            .register_type::<ActiveGloryKill>()
            .init_resource::<ActiveGloryKill>()
            .init_resource::<GloryKillDebugConfig>()
            .init_resource::<GloryKillRuntimeTelemetry>()
            .add_systems(
                Update,
                (
                    toggle_glory_kill_debug,
                    cache_enemy_skeletons,
                    cache_viewmodel_arm_rig,
                    sync_glory_kill_animations_and_hitstop,
                    sync_viewmodel_camera_fov,
                    draw_glory_kill_debug_gizmos,
                )
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                update_glory_kill_ragdolls
                    .in_set(SimSet::Cleanup)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                PostUpdate,
                (
                    apply_glory_kill_enemy_bone_reactions,
                    apply_glory_kill_hand_ik,
                )
                    .chain()
                    .after(AnimationSystems)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

// ============================================================================
// Skeletal Caching Systems (Automatic & Extensible for All GLB Rigs)
// ============================================================================

#[allow(clippy::type_complexity)]
fn cache_enemy_skeletons(
    mut commands: Commands,
    enemy_q: Query<Entity, (With<Enemy>, With<BoundAnimationPlayer>, Without<EnemyBoneCache>)>,
    children_q: Query<&Children>,
    node_q: Query<(Option<&Name>, &Transform)>,
) {
    for enemy_ent in &enemy_q {
        let mut cache = EnemyBoneCache {
            visual_root: None,
            visual_scale: 1.0,
            bones: HashMap::new(),
        };

        // First child with a Transform and children is the GLB visual root
        if let Ok(kids) = children_q.get(enemy_ent) {
            for &kid in kids {
                if let Ok((name_opt, tf)) = node_q.get(kid) {
                    let is_helper = name_opt
                        .map(|n| {
                            matches!(
                                n.as_str(),
                                "EliteAura" | "BruteTelegraph" | "GloryReadyAura"
                            )
                        })
                        .unwrap_or(false);
                    if !is_helper && children_q.get(kid).is_ok() {
                        cache.visual_root = Some(kid);
                        cache.visual_scale = tf.scale.x.max(0.01);
                        // Walk descendants accumulating rest rotation in enemy-owner space
                        let mut stack: Vec<(Entity, Quat)> = vec![(kid, tf.rotation)];
                        while let Some((curr, parent_rot)) = stack.pop() {
                            if let Ok(curr_kids) = children_q.get(curr) {
                                for &child in curr_kids {
                                    if let Ok((cname, ctf)) = node_q.get(child) {
                                        let rot_in_owner = parent_rot * ctf.rotation;
                                        if let Some(n) = cname {
                                            let s = n.as_str();
                                            if !s.ends_with("_mesh") && !s.ends_with("_rig") {
                                                cache.bones.insert(
                                                    s.to_string(),
                                                    CachedBoneInfo {
                                                        entity: child,
                                                        rest_rot_in_owner: rot_in_owner,
                                                    },
                                                );
                                            }
                                        }
                                        stack.push((child, rot_in_owner));
                                    }
                                }
                            }
                        }
                        break;
                    }
                }
            }
        }

        if !cache.bones.is_empty() {
            commands.entity(enemy_ent).insert(cache);
        }
    }
}

#[allow(clippy::type_complexity)]
fn cache_viewmodel_arm_rig(
    mut commands: Commands,
    rig_q: Query<Entity, (With<ViewmodelRig>, With<BoundAnimationPlayer>, Without<ViewmodelArmCache>)>,
    children_q: Query<&Children>,
    node_q: Query<(Option<&Name>, &Transform)>,
) {
    for rig_ent in &rig_q {
        let mut by_name: HashMap<String, (Entity, Transform)> = HashMap::new();
        for desc in children_q.iter_descendants(rig_ent) {
            if let Ok((Some(name), tf)) = node_q.get(desc) {
                let s = name.as_str();
                if matches!(
                    s,
                    "view_root"
                        | "shoulder_L"
                        | "elbow_L"
                        | "wrist_L"
                        | "shoulder_R"
                        | "elbow_R"
                        | "wrist_R"
                ) {
                    by_name.insert(s.to_string(), (desc, *tf));
                }
            }
        }

        let build_side = |s_name: &str, e_name: &str, w_name: &str| -> Option<ArmChainCache> {
            let &(shoulder, s_tf) = by_name.get(s_name)?;
            let &(elbow, e_tf) = by_name.get(e_name)?;
            let &(wrist, w_tf) = by_name.get(w_name)?;
            let upper_len = e_tf.translation.length().max(0.18);
            let lower_len = w_tf.translation.length().max(0.18);
            Some(ArmChainCache {
                shoulder,
                elbow,
                wrist,
                upper_len,
                lower_len,
                shoulder_rest_local: s_tf,
                elbow_rest_local: e_tf,
                wrist_rest_local: w_tf,
            })
        };

        if let (Some(&(view_root, _)), Some(left), Some(right)) = (
            by_name.get("view_root"),
            build_side("shoulder_L", "elbow_L", "wrist_L"),
            build_side("shoulder_R", "elbow_R", "wrist_R"),
        ) {
            commands.entity(rig_ent).insert(ViewmodelArmCache {
                view_root,
                left,
                right,
            });
        }
    }
}

// ============================================================================
// Ground & Spatial Alignment Solver (Walls, Slopes, Obstacles, Airborne)
// ============================================================================

#[derive(Clone, Copy, Debug)]
struct GroundProbe {
    grounded: bool,
    ground_y: f32,
    normal: Vec3,
    clearance: f32,
}

fn probe_ground_below(
    spatial_query: &SpatialQuery,
    layout: &ArenaLayout,
    pos: Vec3,
    body_half_height: f32,
    exclude: &[Entity],
) -> GroundProbe {
    let filter = SpatialQueryFilter::from_excluded_entities(exclude.iter().copied())
        .with_mask(GameLayer::Arena);
    let max_probe = body_half_height + 2.4;
    let probe_origin = pos + Vec3::Y * 0.25;

    let hit = spatial_query
        .cast_ray(probe_origin, Dir3::NEG_Y, max_probe, true, &filter)
        .filter(|h| h.normal.y > 0.55);

    if let Some(h) = hit {
        let hit_y = probe_origin.y - h.distance;
        let feet_y = pos.y - body_half_height;
        let clearance = (feet_y - hit_y).max(0.0);
        GroundProbe {
            grounded: clearance <= 0.65,
            ground_y: hit_y,
            normal: h.normal.normalize_or_zero(),
            clearance,
        }
    } else {
        let fallback_y = layout.ground_y_at(pos.x, pos.z);
        let feet_y = pos.y - body_half_height;
        let clearance = (feet_y - fallback_y).max(0.0);
        GroundProbe {
            grounded: clearance <= 0.65,
            ground_y: fallback_y,
            normal: Vec3::Y,
            clearance,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn solve_shared_execution_frame(
    spatial_query: &SpatialQuery,
    layout: &ArenaLayout,
    player_ent: Entity,
    victim_ent: Entity,
    player_pos: Vec3,
    victim_pos: Vec3,
    victim_rot: Quat,
    victim_kind: EnemyKind,
    victim_scale: f32,
    player_grounded: bool,
    player_slamming: bool,
    choreography: &ExecutionChoreography,
    tested_out: &mut Vec<DebugCandidateSample>,
) -> Option<ExecutionFrame> {
    tested_out.clear();
    let env = enemy_body_envelope(victim_kind, victim_scale);
    let exclude = [player_ent, victim_ent];
    let arena_filter =
        SpatialQueryFilter::from_excluded_entities(exclude).with_mask(GameLayer::Arena);
    let obstacle_filter = SpatialQueryFilter::from_excluded_entities(exclude)
        .with_mask([GameLayer::Arena, GameLayer::Hazard]);

    let victim_probe = probe_ground_below(
        spatial_query,
        layout,
        victim_pos,
        env.grounded_center_h,
        &exclude,
    );

    let is_airborne = victim_kind.is_hovering()
        || !victim_probe.grounded
        || choreography.domain != ExecutionDomain::Grounded
        || (!player_grounded && victim_probe.clearance > 0.55);

    // 1. Check if victim is pushed tightly into an arena wall/pillar and compute safe micro-pushout
    let mut resolved_victim_pos = victim_pos;
    if !is_airborne {
        resolved_victim_pos.y = victim_probe.ground_y + env.grounded_center_h;
    }

    let mut wall_push = Vec3::ZERO;
    let check_dist = env.body_radius + 0.35;
    for dir in [Dir3::X, Dir3::NEG_X, Dir3::Z, Dir3::NEG_Z] {
        if let Some(hit) =
            spatial_query.cast_ray(resolved_victim_pos, dir, check_dist, true, &arena_filter)
            && hit.normal.y.abs() < 0.35
        {
            let pen = (check_dist - hit.distance).max(0.0);
            wall_push += Vec3::new(hit.normal.x, 0.0, hit.normal.z).normalize_or_zero() * pen;
        }
    }
    if wall_push.length_squared() > 1e-4 {
        let clamped_push = wall_push.clamp_length_max(0.65);
        let push_dir = clamped_push.normalize_or_zero();
        let blocked = spatial_query
            .cast_ray(
                resolved_victim_pos,
                Dir3::new(push_dir).unwrap_or(Dir3::Z),
                clamped_push.length() + env.body_radius,
                true,
                &arena_filter,
            )
            .is_some();
        if !blocked {
            resolved_victim_pos += clamped_push;
            if !is_airborne {
                let re_probe = probe_ground_below(
                    spatial_query,
                    layout,
                    resolved_victim_pos,
                    env.grounded_center_h,
                    &exclude,
                );
                if re_probe.grounded {
                    resolved_victim_pos.y = re_probe.ground_y + env.grounded_center_h;
                }
            }
        }
    }

    let limit = ARENA_HALF_SIZE - (PLAYER_CAPSULE_RADIUS + 0.55);
    resolved_victim_pos.x = resolved_victim_pos.x.clamp(-limit, limit);
    resolved_victim_pos.z = resolved_victim_pos.z.clamp(-limit, limit);

    // 2. Desired approach direction (from victim toward player)
    let to_player_horiz = Vec3::new(
        player_pos.x - resolved_victim_pos.x,
        0.0,
        player_pos.z - resolved_victim_pos.z,
    );
    let base_approach = if to_player_horiz.length_squared() > 0.001 {
        to_player_horiz.normalize()
    } else {
        let f = victim_rot * Vec3::NEG_Z;
        let fh = Vec3::new(f.x, 0.0, f.z).normalize_or_zero();
        if fh.length_squared() > 0.5 { fh } else { Vec3::Z }
    };

    // Biomechanically accurate strike distance: close enough that hands reach the body naturally
    // without clipping inside the enemy's torso capsule!
    let strike_dist = (PLAYER_CAPSULE_RADIUS
        + env.body_radius
        + env.strike_clearance
        + choreography.strike_dist_delta)
        .clamp(0.86, 1.85);

    // 3. Evaluate angular candidates around the preferred approach direction
    const ANGLE_OFFSETS_DEG: [f32; 13] = [
        0.0, 20.0, -20.0, 42.0, -42.0, 68.0, -68.0, 96.0, -96.0, 126.0, -126.0, 155.0, 180.0,
    ];
    let body_probe = Collider::sphere(PLAYER_CAPSULE_RADIUS * 0.88);
    let mut best_candidate: Option<(Vec3, Vec3, f32, f32)> = None;

    for &deg in &ANGLE_OFFSETS_DEG {
        let rot = Quat::from_rotation_y(deg.to_radians());
        let dir = (rot * base_approach).normalize_or_zero();
        let cand_xz = Vec3::new(
            (resolved_victim_pos.x + dir.x * strike_dist).clamp(-limit, limit),
            resolved_victim_pos.y,
            (resolved_victim_pos.z + dir.z * strike_dist).clamp(-limit, limit),
        );

        let actual_horiz_dist = Vec2::new(
            cand_xz.x - resolved_victim_pos.x,
            cand_xz.z - resolved_victim_pos.z,
        )
        .length();
        if actual_horiz_dist < PLAYER_CAPSULE_RADIUS + env.body_radius * 0.65 {
            tested_out.push(DebugCandidateSample {
                pos: cand_xz,
                accepted: false,
            });
            continue;
        }

        // Sweep from victim toward candidate to ensure no wall/pillar between player and victim
        let sweep_dir = Dir3::new(
            Vec3::new(
                cand_xz.x - resolved_victim_pos.x,
                0.0,
                cand_xz.z - resolved_victim_pos.z,
            )
            .normalize_or_zero(),
        );
        let wall_blocked = if let Ok(sdir) = sweep_dir {
            let cfg = ShapeCastConfig::from_max_distance(actual_horiz_dist + 0.15);
            spatial_query
                .cast_shape(
                    &body_probe,
                    resolved_victim_pos + Vec3::Y * 0.25,
                    Quat::IDENTITY,
                    sdir,
                    &cfg,
                    &obstacle_filter,
                )
                .is_some()
        } else {
            true
        };
        if wall_blocked {
            tested_out.push(DebugCandidateSample {
                pos: cand_xz,
                accepted: false,
            });
            continue;
        }

        // Determine candidate vertical placement and floor/ceiling clearance
        let (cand_pos, floor_normal, ground_y) = if is_airborne {
            let min_floor = layout.ground_y_at(cand_xz.x, cand_xz.z) + PLAYER_FOOT_TO_CENTER + 0.25;
            let ideal_y = if choreography.domain == ExecutionDomain::AerialDrop || player_slamming {
                (resolved_victim_pos.y + env.aim_y_offset * 0.45).max(min_floor)
            } else {
                (resolved_victim_pos.y + env.aim_y_offset - EYE_HEIGHT * 0.72).max(min_floor)
            };
            (Vec3::new(cand_xz.x, ideal_y, cand_xz.z), Vec3::Y, min_floor - PLAYER_FOOT_TO_CENTER)
        } else {
            let p_probe = probe_ground_below(
                spatial_query,
                layout,
                cand_xz + Vec3::Y * 0.7,
                PLAYER_FOOT_TO_CENTER,
                &exclude,
            );
            // Reject ledges/drop-offs or excessively steep slopes for grounded executions!
            let height_diff = (p_probe.ground_y - victim_probe.ground_y).abs();
            if p_probe.normal.y < 0.62 || height_diff > 0.90 {
                tested_out.push(DebugCandidateSample {
                    pos: Vec3::new(cand_xz.x, p_probe.ground_y + PLAYER_FOOT_TO_CENTER, cand_xz.z),
                    accepted: false,
                });
                continue;
            }
            (
                Vec3::new(
                    cand_xz.x,
                    p_probe.ground_y + PLAYER_FOOT_TO_CENTER,
                    cand_xz.z,
                ),
                p_probe.normal,
                p_probe.ground_y,
            )
        };

        // Check ceiling headroom above candidate position
        let ceiling_blocked = spatial_query
            .cast_ray(cand_pos, Dir3::Y, EYE_HEIGHT + 0.40, true, &arena_filter)
            .is_some();
        if ceiling_blocked {
            tested_out.push(DebugCandidateSample {
                pos: cand_pos,
                accepted: false,
            });
            continue;
        }

        // Check clear line of sight from player's current position to candidate spot (prefer minimal detour)
        let travel = cand_pos - player_pos;
        let travel_dist = travel.length();
        let travel_penalty = if travel_dist > 0.35
            && let Ok(tdir) = Dir3::new(travel / travel_dist)
            && spatial_query
                .cast_ray(player_pos, tdir, travel_dist - 0.25, true, &arena_filter)
                .is_some()
        {
            8.0
        } else {
            0.0
        };

        tested_out.push(DebugCandidateSample {
            pos: cand_pos,
            accepted: true,
        });

        let score = -deg.abs() * 0.08 - travel_dist * 0.25 - travel_penalty;
        if best_candidate.map(|b| score > b.3).unwrap_or(true) {
            best_candidate = Some((cand_pos, floor_normal, ground_y, score));
            if deg == 0.0 && travel_penalty == 0.0 {
                break;
            }
        }
    }

    // If grounded candidates all failed (e.g., victim perched right on a narrow ledge edge), allow an
    // airborne fallback placement if space directly in front is open, or reject cleanly rather than clipping!
    let (player_target_pos, up_normal, ground_y, final_airborne) =
        if let Some((pos, norm, gy, _)) = best_candidate {
            (pos, norm, gy, is_airborne)
        } else {
            let fallback_pos = Vec3::new(
                (resolved_victim_pos.x + base_approach.x * strike_dist).clamp(-limit, limit),
                (resolved_victim_pos.y + env.aim_y_offset - EYE_HEIGHT * 0.72)
                    .max(layout.ground_y_at(resolved_victim_pos.x, resolved_victim_pos.z) + PLAYER_FOOT_TO_CENTER),
                (resolved_victim_pos.z + base_approach.z * strike_dist).clamp(-limit, limit),
            );
            // Only accept fallback if not embedded inside an arena collider
            let embedded = spatial_query
                .cast_shape(
                    &body_probe,
                    resolved_victim_pos + Vec3::Y * 0.25,
                    Quat::IDENTITY,
                    Dir3::new(base_approach).unwrap_or(Dir3::Z),
                    &ShapeCastConfig::from_max_distance(strike_dist),
                    &arena_filter,
                )
                .is_some();
            if embedded {
                return None;
            }
            (fallback_pos, Vec3::Y, fallback_pos.y - PLAYER_FOOT_TO_CENTER, true)
        };

    // Build canonical shared execution orthonormal basis
    let forward_horiz = Vec3::new(
        resolved_victim_pos.x - player_target_pos.x,
        0.0,
        resolved_victim_pos.z - player_target_pos.z,
    )
    .normalize_or_zero();
    let forward = if forward_horiz.length_squared() > 0.5 {
        forward_horiz
    } else {
        Vec3::NEG_Z
    };
    let up = if final_airborne {
        Vec3::Y
    } else {
        // Blend slope normal subtly so basis stays natural on ramps without disorienting camera roll
        Vec3::Y.lerp(up_normal, 0.55).normalize_or_zero()
    };
    let right = forward.cross(up).normalize_or_zero();
    let forward_ortho = up.cross(right).normalize_or_zero();

    // Compute exact eye aim toward enemy's live torso/head center
    let eye_at_target = player_target_pos + Vec3::Y * EYE_HEIGHT;
    let aim_point = resolved_victim_pos + Vec3::Y * env.aim_y_offset;
    let look_vec = (aim_point - eye_at_target).normalize_or_zero();
    let player_target_yaw = (-look_vec.x).atan2(-look_vec.z);
    let horiz_len = Vec2::new(look_vec.x, look_vec.z).length().max(0.001);
    let player_target_pitch = look_vec.y.atan2(horiz_len).clamp(-0.92, 0.85);

    // Victim faces player + variant yaw offset (0 = face player, PI = rear takedown, ±PI/2 = side flank!)
    let facing_player_yaw = (forward.x).atan2(forward.z);
    let victim_target_yaw = facing_player_yaw + choreography.victim_yaw_offset;

    Some(ExecutionFrame {
        origin: Vec3::new(resolved_victim_pos.x, ground_y, resolved_victim_pos.z),
        forward: forward_ortho,
        right,
        up,
        ground_y,
        is_airborne: final_airborne,
        player_target_pos,
        victim_target_pos: resolved_victim_pos,
        player_target_yaw,
        player_target_pitch,
        victim_target_yaw,
    })
}

// ============================================================================
// Exact Same-Frame World Transform Helper (Zero-Lag Hierarchical Traversal)
// ============================================================================

fn compute_entity_world_transform(
    entity: Entity,
    tf_q: &Query<&Transform>,
    parent_q: &Query<&ChildOf>,
) -> Option<GlobalTransform> {
    let mut chain = [Transform::IDENTITY; 16];
    let mut len = 0usize;
    let mut curr = entity;
    loop {
        if len >= chain.len() {
            break;
        }
        let Ok(tf) = tf_q.get(curr) else {
            return None;
        };
        chain[len] = *tf;
        len += 1;
        if let Ok(parent) = parent_q.get(curr) {
            curr = parent.parent();
        } else {
            break;
        }
    }
    let mut accum = GlobalTransform::IDENTITY;
    for i in (0..len).rev() {
        accum = accum * chain[i];
    }
    Some(accum)
}

/// Evaluates an enemy attachment socket's exact current-frame world position and outward surface normal.
pub fn resolve_enemy_socket_world(
    victim_ent: Entity,
    victim_kind: EnemyKind,
    socket: EnemySocketKind,
    bone_cache: Option<&EnemyBoneCache>,
    tf_q: &Query<&Transform>,
    parent_q: &Query<&ChildOf>,
) -> Option<(Vec3, Vec3)> {
    let victim_world = compute_entity_world_transform(victim_ent, tf_q, parent_q)?;
    let (_, victim_rot, victim_pos) = victim_world.to_scale_rotation_translation();
    let anchor = enemy_socket_anchor(victim_kind, socket);

    if let Some(cache) = bone_cache {
        // 1. Prefer exported `SOCKET_*` child nodes from milestone character GLBs (follows live bone directly!)
        if let Some(sock_info) = cache.bones.get(socket.node_name())
            && let Some(sock_world) =
                compute_entity_world_transform(sock_info.entity, tf_q, parent_q)
        {
            let (_, sock_world_rot, sock_world_pos) = sock_world.to_scale_rotation_translation();
            let rot_in_owner = victim_rot.inverse() * sock_world_rot;
            let live_delta = rot_in_owner * sock_info.rest_rot_in_owner.inverse();
            let world_delta = victim_rot * live_delta;
            let world_normal = (world_delta * anchor.outward_normal).normalize_or_zero();
            return Some((
                sock_world_pos,
                if world_normal.length_squared() > 0.5 {
                    world_normal
                } else {
                    Vec3::NEG_Z
                },
            ));
        }

        // 2. Fallback to parent bone + canonical offset for any rig lacking explicit `SOCKET_*` nodes
        let bone_info = cache.bones.get(anchor.bone_name).or_else(|| {
            anchor
                .fallback_bones
                .iter()
                .find_map(|name| cache.bones.get(*name))
        });

        if let Some(info) = bone_info
            && let Some(bone_world) = compute_entity_world_transform(info.entity, tf_q, parent_q)
        {
            let (_, bone_world_rot, bone_world_pos) = bone_world.to_scale_rotation_translation();
            // Convert bone's current live world rotation relative to its rest rotation in enemy space
            // so `local_offset` and `outward_normal` in canonical enemy axes rotate accurately with animation!
            let bone_rot_in_owner = victim_rot.inverse() * bone_world_rot;
            let live_delta = bone_rot_in_owner * info.rest_rot_in_owner.inverse();
            let world_delta = victim_rot * live_delta;

            let s = cache.visual_scale;
            let world_pos = bone_world_pos + world_delta * (anchor.local_offset * s);
            let world_normal = (world_delta * anchor.outward_normal).normalize_or_zero();
            return Some((
                world_pos,
                if world_normal.length_squared() > 0.5 {
                    world_normal
                } else {
                    Vec3::NEG_Z
                },
            ));
        }
    }

    // Fallback when bone cache isn't ready yet: derive from enemy body envelope
    let env = enemy_body_envelope(victim_kind, 1.0);
    let fallback_local = match socket {
        EnemySocketKind::HeadCrown => Vec3::new(0.0, env.aim_y_offset + env.head_radius, -0.05),
        EnemySocketKind::HeadLeftTemple => {
            Vec3::new(-env.head_radius, env.aim_y_offset, -0.06)
        }
        EnemySocketKind::HeadRightTemple => {
            Vec3::new(env.head_radius, env.aim_y_offset, -0.06)
        }
        EnemySocketKind::JawFront => Vec3::new(0.0, env.aim_y_offset - 0.04, -env.head_radius),
        EnemySocketKind::NeckBack | EnemySocketKind::TorsoBack | EnemySocketKind::SpineMid => {
            Vec3::new(0.0, env.aim_y_offset * 0.7, env.body_radius)
        }
        EnemySocketKind::ShoulderLeft | EnemySocketKind::ElbowLeft | EnemySocketKind::WeaponArm => {
            Vec3::new(-env.body_radius, env.aim_y_offset * 0.8, -0.10)
        }
        EnemySocketKind::ShoulderRight | EnemySocketKind::ElbowRight => {
            Vec3::new(env.body_radius, env.aim_y_offset * 0.8, -0.10)
        }
        EnemySocketKind::TorsoChest | EnemySocketKind::CoreFront => {
            Vec3::new(0.0, env.aim_y_offset * 0.7, -env.body_radius)
        }
    };
    let pos = victim_pos + victim_rot * fallback_local;
    let normal = (victim_rot * anchor.outward_normal).normalize_or_zero();
    Some((pos, normal))
}

// ============================================================================
// Main FixedUpdate Glory Kill State Machine (Called from CombatPlugin)
// ============================================================================

#[derive(SystemParam)]
pub struct GloryKillDriverParams<'w> {
    pub time: Res<'w, Time>,
    pub assets: Option<Res<'w, GameAssets>>,
    pub milestone: Res<'w, MilestoneRegistry>,
    pub layout: Res<'w, ArenaLayout>,
    pub upgrades: Res<'w, ActiveUpgrades>,
    pub buf: ResMut<'w, PlayerInputBuffer>,
    pub combat: ResMut<'w, CombatState>,
    pub stats: ResMut<'w, RunStats>,
    pub hit_stop: ResMut<'w, HitStopState>,
    pub physics_time: ResMut<'w, Time<Physics>>,
    pub debris_pool: ResMut<'w, DebrisPool>,
    pub hud_feedback: ResMut<'w, HudFeedbackState>,
    pub active_gk: ResMut<'w, ActiveGloryKill>,
    pub telemetry: ResMut<'w, GloryKillRuntimeTelemetry>,
    pub debug_cfg: Res<'w, GloryKillDebugConfig>,
}

#[allow(clippy::too_many_arguments)]
fn cleanup_and_abort_glory_kill(
    commands: &mut Commands,
    active_gk: &mut ActiveGloryKill,
    telemetry: &mut GloryKillRuntimeTelemetry,
    player_ent: Entity,
    player: &mut Player,
    player_hp: &mut PlayerHealth,
    player_grav: &mut GravityScale,
    out: &mut CombatOutputs,
    restore_victim: Option<(Entity, &mut Enemy, &mut GravityScale)>,
) {
    player.glory_kill_active = false;
    player_grav.0 = if telemetry.saved_player_gravity > 0.1 {
        telemetry.saved_player_gravity
    } else {
        2.85
    };
    player_hp.invuln_timer = player_hp.invuln_timer.max(GLORY_KILL_POST_IFRAMES);
    if let Some(layers) = telemetry.saved_player_layers {
        commands.entity(player_ent).insert(layers);
    } else {
        commands.entity(player_ent).insert(CollisionLayers::new(
            GameLayer::Player,
            [GameLayer::Arena, GameLayer::Enemy, GameLayer::Hazard],
        ));
    }

    if let Some((v_ent, v_enemy, v_grav)) = restore_victim {
        v_enemy.being_glory_killed = false;
        v_grav.0 = if telemetry.saved_victim_gravity >= 0.0 {
            telemetry.saved_victim_gravity
        } else {
            v_enemy.kind.default_gravity_scale()
        };
        if let Some(v_layers) = telemetry.saved_victim_layers {
            commands.entity(v_ent).insert(v_layers);
        }
    }

    active_gk.active = false;
    active_gk.phase = GloryKillPhase::Inactive;
    active_gk.victim = None;
    active_gk.victim_kind = None;
    active_gk.kind = None;
    active_gk.ik_weight = 0.0;
    active_gk.fov_blend = 0.0;
    active_gk.camera_offset_local = Vec3::ZERO;
    active_gk.camera_euler_offset = Vec3::ZERO;
    telemetry.clear_active_frame();
    out.vm_anim.write(ViewmodelAnimRequest::Idle);
}

type PlayerGkQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Position,
        &'static mut Player,
        &'static mut PlayerHealth,
        &'static mut LinearVelocity,
        &'static mut GravityScale,
        &'static CollisionLayers,
    ),
    Without<Enemy>,
>;

type EnemyGkQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Position,
        &'static mut Rotation,
        &'static mut LinearVelocity,
        &'static mut Enemy,
        &'static mut Friction,
        &'static mut GravityScale,
        &'static CollisionLayers,
        Option<&'static mut BossHealth>,
        Option<&'static EnemyBoneCache>,
        Option<&'static Children>,
    ),
    Without<Player>,
>;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn drive_glory_kill_execution(
    mut commands: Commands,
    mut p: GloryKillDriverParams,
    mut out: CombatOutputs,
    mut world_q: ParamSet<(SpatialQuery, (PlayerGkQuery, EnemyGkQuery))>,
    cam_q: Query<&GlobalTransform, (With<PlayerCamera>, Without<Player>, Without<Enemy>)>,
    aura_child_q: Query<
        Entity,
        Or<(
            With<GloryReadyAura>,
            With<BruteTelegraphRing>,
            With<Name>,
        )>,
    >,
    name_q: Query<&Name>,
    tf_q: Query<&Transform>,
    parent_q: Query<&ChildOf>,
) {
    let Ok(cam_tf) = cam_q.single() else {
        return;
    };

    // ========================================================================
    // 1. INITIATE A NEW GLORY KILL
    // ========================================================================
    if !p.active_gk.active {
        let want_glory = p.buf.glory_kill_pressed || p.buf.primary_fire_pressed;
        if !want_glory {
            return;
        }

        let origin = cam_tf.translation();
        let forward = cam_tf.forward().as_vec3();

        // Snapshot player & candidate enemies while holding `world_q.p1()` so `SpatialQuery`
        // (`world_q.p0()`) can run with zero ECS aliasing conflicts.
        let (
            player_ent,
            player_pos_val,
            player_grounded,
            player_slam_active,
            player_grapple_active,
            player_dashing,
            candidates,
        ) = {
            let (player_q, enemy_q) = world_q.p1();
            let Ok((p_ent, p_pos, pl, _, _, _, _)) = player_q.single() else {
                return;
            };
            if pl.pin_active {
                return;
            }
            let mut cands: Vec<(Entity, Vec3, Quat, EnemyKind, f32, f32, f32)> = Vec::new();
            for (e, e_pos, e_rot, _, enemy, _, _, _, _, bone_cache, _) in &enemy_q {
                let pos = e_pos.0;
                let to = pos - origin;
                let dist = to.length();
                let base_range = if enemy.kind == EnemyKind::VolatileOrb {
                    GLORY_KILL_ORB_RANGE
                } else if enemy.kind.is_boss() {
                    GLORY_KILL_RANGE + 2.2
                } else {
                    GLORY_KILL_RANGE
                };
                let max_range = base_range * pl.glory_range_mult;
                if dist < 0.05 || dist > max_range {
                    continue;
                }
                if !enemy.is_glory_executable(dist) {
                    continue;
                }
                let dot = forward.dot(to / dist);
                if dot >= GLORY_KILL_CONE_COS {
                    let scale = bone_cache.map(|c| c.visual_scale).unwrap_or(if enemy.elite {
                        1.14
                    } else {
                        1.0
                    });
                    let score = dot * 2.2 - (dist / max_range.max(1.0)) * 0.6;
                    cands.push((e, pos, e_rot.0, enemy.kind, scale, dist, score));
                }
            }
            (
                p_ent,
                p_pos.0,
                pl.grounded,
                pl.slam_active,
                pl.grapple_active,
                pl.is_dashing(),
                cands,
            )
        };

        // Resolve line-of-sight, ground probe, variant choice, and shared execution frame via SpatialQuery
        let (victim_ent, victim_pos, victim_rot, victim_kind, victim_scale, sector, domain, final_variant, choreo, frame) = {
            let spatial_query = world_q.p0();
            let mut best: Option<(Entity, Vec3, Quat, EnemyKind, f32, f32)> = None;
            for (e, pos, rot, kind, scale, dist, score) in candidates {
                let to = pos - origin;
                let los_filter = SpatialQueryFilter::from_excluded_entities([player_ent, e])
                    .with_mask(GameLayer::Arena);
                if let Ok(dir) = Dir3::new(to / dist)
                    && dist > 1.2
                    && spatial_query
                        .cast_ray(origin, dir, dist - 0.55, true, &los_filter)
                        .is_some()
                {
                    continue;
                }
                if best.map(|b| score > b.5).unwrap_or(true) {
                    best = Some((e, pos, rot, kind, scale, score));
                }
            }

            let Some((v_ent, v_pos, v_rot, v_kind, v_scale, _)) = best else {
                p.buf.glory_kill_pressed = false;
                return;
            };

            let env = enemy_body_envelope(v_kind, v_scale);
            let victim_probe = probe_ground_below(
                &spatial_query,
                &p.layout,
                v_pos,
                env.grounded_center_h,
                &[player_ent, v_ent],
            );

            let move_ctx = if player_slam_active {
                PlayerMoveContext::Slamming
            } else if player_grapple_active {
                PlayerMoveContext::Grappling
            } else if player_dashing {
                PlayerMoveContext::Dashing
            } else if !player_grounded {
                PlayerMoveContext::Airborne
            } else {
                PlayerMoveContext::Standing
            };

            let sector = compute_approach_sector(
                player_pos_val,
                v_pos,
                v_rot,
                env.body_half_height * 1.4,
            );

            let domain = if v_kind.is_hovering() || !victim_probe.grounded {
                ExecutionDomain::Airborne
            } else if player_slam_active
                || (!player_grounded && (player_pos_val.y - v_pos.y) > 0.85)
            {
                ExecutionDomain::AerialDrop
            } else {
                ExecutionDomain::Grounded
            };

            let variant = select_execution_variant(
                v_kind,
                sector,
                domain,
                move_ctx,
                &p.telemetry.recent_history,
                p.active_gk.execution_counter,
            );
            let mut choreo = choreography_for_context(variant, sector);

            let Some(frame) = solve_shared_execution_frame(
                &spatial_query,
                &p.layout,
                player_ent,
                v_ent,
                player_pos_val,
                v_pos,
                v_rot,
                v_kind,
                v_scale,
                player_grounded,
                player_slam_active,
                &choreo,
                &mut p.telemetry.tested_candidates,
            ) else {
                p.buf.glory_kill_pressed = false;
                return;
            };

            let final_variant = if frame.is_airborne && choreo.domain == ExecutionDomain::Grounded {
                let air_var = select_execution_variant(
                    v_kind,
                    sector,
                    ExecutionDomain::Airborne,
                    move_ctx,
                    &p.telemetry.recent_history,
                    p.active_gk.execution_counter,
                );
                choreo = choreography_for_context(air_var, sector);
                air_var
            } else {
                variant
            };

            (
                v_ent,
                v_pos,
                v_rot,
                v_kind,
                v_scale,
                sector,
                domain,
                final_variant,
                choreo,
                frame,
            )
        };

        let (mut player_q, mut enemy_q) = world_q.p1();
        let Ok((
            player_ent,
            player_pos,
            mut player,
            mut player_hp,
            mut player_vel,
            mut player_grav,
            player_layers,
        )) = player_q.single_mut()
        else {
            return;
        };

        // Consume trigger inputs so regular punch / lootbox open don't double-fire
        p.buf.glory_kill_pressed = false;
        p.buf.primary_fire_pressed = false;
        p.buf.interact_pressed = false;
        p.buf.secondary_fire_released = false;

        let kind = choreo.clip_kind;
        p.active_gk.execution_counter = p.active_gk.execution_counter.wrapping_add(1);
        p.telemetry.recent_history.push_back((victim_kind, final_variant));
        while p.telemetry.recent_history.len() > RECENT_HISTORY_CAPACITY {
            p.telemetry.recent_history.pop_front();
        }

        // Compute distance-proportional approach duration (smooth & fast, never teleporting!)
        let approach_dist = player_pos.0.distance(frame.player_target_pos);
        let lunge_duration =
            (approach_dist / APPROACH_SPEED_MPS).clamp(APPROACH_MIN_SECS, APPROACH_MAX_SECS);

        // Opt into synchronized milestone `rc_gk_*` execution pairs when `(victim_kind, variant)`
        // has an authored pair and the player is equipped with the baseline `player_gauntlets` rig.
        let use_baseline_gauntlets = player.character == CharacterId::Vanguard
            && player.gauntlet_mod == GauntletModId::Standard;
        let (staged_execution, duration, impact_time, staged_release_time) = if use_baseline_gauntlets
            && let Some((idx, slot, variant_name)) = staged_execution_slot(victim_kind, final_variant)
            && let Some(meta) = p.milestone.execution_for(victim_kind, variant_name)
        {
            (
                Some((idx, slot)),
                meta.duration_s.max(0.45),
                meta.events.impact.clamp(0.15, meta.duration_s - 0.12),
                Some(meta.events.release.clamp(meta.events.impact + 0.06, meta.duration_s)),
            )
        } else {
            (None, kind.duration_secs(), kind.impact_time_secs(), None)
        };

        // Save original collision layers & gravity so cleanup/abort restores them accurately
        p.telemetry.saved_player_layers = Some(*player_layers);
        p.telemetry.saved_player_gravity = player_grav.0;
        let victim_start_yaw = victim_rot.to_euler(EulerRot::YXZ).0;

        if let Ok((_, _, _, mut v_vel, mut v_enemy, _, mut v_grav, v_layers, _, _, _)) =
            enemy_q.get_mut(victim_ent)
        {
            p.telemetry.saved_victim_layers = Some(*v_layers);
            p.telemetry.saved_victim_gravity = v_grav.0;

            v_enemy.being_glory_killed = true;
            v_enemy.launched = false;
            v_enemy.glory_ready_timer = 0.0;
            v_enemy.stagger_timer = 0.0;
            v_enemy.windup_timer = 0.0;
            v_enemy.charge_timer = 0.0;
            v_enemy.lunge_windup_timer = 0.0;
            v_enemy.lunge_timer = 0.0;
            v_vel.0 = Vec3::ZERO;
            v_grav.0 = 0.0;
        }

        // Disable Player <-> Victim collision fighting during execution while preserving Arena awareness
        commands.entity(player_ent).insert(CollisionLayers::new(
            GameLayer::Player,
            [GameLayer::Arena],
        ));
        commands.entity(victim_ent).insert(CollisionLayers::new(
            GameLayer::Enemy,
            [GameLayer::Arena],
        ));

        let entry_vel = player_vel.0;
        let preserved_exit = Vec3::new(entry_vel.x, 0.0, entry_vel.z).clamp_length_max(12.0) * 0.35;

        player.glory_kill_active = true;
        player.dash_active_timer = 0.0;
        player.slam_active = false;
        player.grapple_active = false;
        player.grapple_target = None;
        player_vel.0 = Vec3::ZERO;
        player_grav.0 = 0.0;
        player_hp.invuln_timer = player_hp.invuln_timer.max(
            lunge_duration
                + ALIGNMENT_SETTLE_SECS
                + CONTACT_MAX_SECS
                + duration
                + RELEASE_SECS
                + RECOVERY_SECS
                + GLORY_KILL_POST_IFRAMES,
        );

        p.active_gk.active = true;
        p.active_gk.phase = GloryKillPhase::Approach;
        p.active_gk.victim = Some(victim_ent);
        p.active_gk.victim_kind = Some(victim_kind);
        p.active_gk.victim_scale = victim_scale;
        p.active_gk.kind = Some(kind);
        p.active_gk.variant = final_variant;
        p.active_gk.approach_sector = sector;
        p.active_gk.domain = if frame.is_airborne {
            if domain == ExecutionDomain::AerialDrop {
                out.vm_anim.write(ViewmodelAnimRequest::ParkourCombat(
                    crate::vertical::FpPkClip::ElevatedGloryEntry,
                ));
                ExecutionDomain::AerialDrop
            } else {
                out.vm_anim.write(ViewmodelAnimRequest::ParkourCombat(
                    crate::vertical::FpPkClip::AirGloryEntry,
                ));
                ExecutionDomain::Airborne
            }
        } else {
            ExecutionDomain::Grounded
        };
        p.active_gk.frame = frame;
        p.active_gk.phase_timer = 0.0;
        p.active_gk.lunge_timer = 0.0;
        p.active_gk.lunge_duration = lunge_duration;
        p.active_gk.start_pos = player_pos.0;
        p.active_gk.entry_velocity = entry_vel;
        p.active_gk.target_pos = frame.player_target_pos;
        p.active_gk.start_yaw = player.yaw;
        p.active_gk.start_pitch = player.pitch;
        p.active_gk.target_yaw = frame.player_target_yaw;
        p.active_gk.target_pitch = frame.player_target_pitch;
        p.active_gk.victim_start_pos = victim_pos;
        p.active_gk.victim_pos = frame.victim_target_pos;
        p.active_gk.victim_start_yaw = victim_start_yaw;
        p.active_gk.victim_face_yaw = frame.victim_target_yaw;
        p.active_gk.anim_started = false;
        p.active_gk.anim_elapsed = 0.0;
        p.active_gk.anim_duration = duration;
        p.active_gk.impact_time = impact_time;
        p.active_gk.impact_fired = false;
        p.active_gk.fired_event_mask = 0;
        p.active_gk.ik_weight = 0.0;
        p.active_gk.fov_blend = 0.0;
        p.active_gk.contact_verified = false;
        p.active_gk.camera_offset_local = Vec3::ZERO;
        p.active_gk.camera_euler_offset = Vec3::ZERO;
        p.active_gk.preserved_exit_vel = preserved_exit;
        p.active_gk.staged_execution = staged_execution;
        p.active_gk.staged_release_time = staged_release_time;
        p.active_gk.resolved_socket_node = false;

        if p.debug_cfg.log_events {
            info!(
                "[GLORY KILL] Start {:?} on {:?} | sector={:?} domain={:?} dist={:.2}m",
                final_variant, victim_kind, sector, p.active_gk.domain, approach_dist
            );
        }

        out.sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.32, 0.70));
        out.cam_impulses.write(CameraImpulse {
            recoil_pitch: -0.025,
            recoil_roll: 0.0,
            landing_dip: 0.0,
            trauma: 0.14,
        });
        return;
    }

    // ========================================================================
    // 2. DRIVE ACTIVE GLORY KILL STATE MACHINE
    // ========================================================================
    let (mut player_q, mut enemy_q) = world_q.p1();
    let Ok((
        player_ent,
        mut player_pos,
        mut player,
        mut player_hp,
        mut player_vel,
        mut player_grav,
        _,
    )) = player_q.single_mut()
    else {
        return;
    };

    let dt = p.time.delta_secs();
    p.buf.primary_fire_pressed = false;
    p.buf.secondary_fire_pressed = false;
    p.buf.secondary_fire_released = false;
    p.buf.slam_pressed = false;
    p.buf.glory_kill_pressed = false;
    p.buf.interact_pressed = false;
    p.buf.ability_pressed = false;
    p.buf.shrine_alt_pressed = false;

    player.glory_kill_active = true;
    player_vel.0 = Vec3::ZERO;
    player_grav.0 = 0.0;
    player_hp.invuln_timer = player_hp.invuln_timer.max(GLORY_KILL_POST_IFRAMES + 0.12);

    let (Some(kind), Some(victim_ent), Some(victim_kind)) =
        (p.active_gk.kind, p.active_gk.victim, p.active_gk.victim_kind)
    else {
        cleanup_and_abort_glory_kill(
            &mut commands,
            &mut p.active_gk,
            &mut p.telemetry,
            player_ent,
            &mut player,
            &mut player_hp,
            &mut player_grav,
            &mut out,
            None,
        );
        return;
    };

    // Guard against victim disappearing or invalid NaN state before lethal impact (zero soft-lock!)
    let victim_missing = !p.active_gk.impact_fired
        && !matches!(
            p.active_gk.phase,
            GloryKillPhase::Release | GloryKillPhase::Recovery
        )
        && enemy_q.get(victim_ent).is_err();
    if victim_missing || !player_pos.0.is_finite() || !p.active_gk.target_pos.is_finite() {
        cleanup_and_abort_glory_kill(
            &mut commands,
            &mut p.active_gk,
            &mut p.telemetry,
            player_ent,
            &mut player,
            &mut player_hp,
            &mut player_grav,
            &mut out,
            None,
        );
        return;
    }

    let choreo = choreography_for_context(p.active_gk.variant, p.active_gk.approach_sector);
    let hitstop_active = p.hit_stop.remaining > 0.0;

    // Update alignment telemetry every tick
    p.telemetry.position_error = player_pos.0.distance(p.active_gk.target_pos);
    p.telemetry.yaw_error_deg =
        angle_diff_shortest(player.yaw, p.active_gk.target_yaw).to_degrees().abs();

    match p.active_gk.phase {
        // --------------------------------------------------------------------
        // PHASE 1: APPROACH (Velocity-continuous Hermite close-in, smooth turn)
        // --------------------------------------------------------------------
        GloryKillPhase::Approach => {
            p.active_gk.lunge_timer =
                (p.active_gk.lunge_timer + dt).min(p.active_gk.lunge_duration);
            p.active_gk.phase_timer += dt;
            let u = (p.active_gk.lunge_timer / p.active_gk.lunge_duration.max(0.001)).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);

            player_pos.0 = hermite_approach(
                p.active_gk.start_pos,
                p.active_gk.entry_velocity,
                p.active_gk.target_pos,
                p.active_gk.lunge_duration,
                u,
            );
            player.yaw = lerp_angle_shortest(p.active_gk.start_yaw, p.active_gk.target_yaw, s);
            player.pitch = p.active_gk.start_pitch
                + (p.active_gk.target_pitch - p.active_gk.start_pitch) * s;
            p.active_gk.fov_blend = (s * 0.75).clamp(0.0, 1.0);
            p.active_gk.ik_weight = (s * 0.35).clamp(0.0, 0.35);

            // Smoothly settle victim position & yaw into shared frame (NO sudden 1-frame snap!)
            if let Ok((_, mut v_pos, mut v_rot, mut v_vel, _, _, mut v_grav, _, _, _, _)) =
                enemy_q.get_mut(victim_ent)
            {
                v_pos.0 = p.active_gk.victim_start_pos.lerp(p.active_gk.victim_pos, s);
                let cur_yaw = lerp_angle_shortest(
                    p.active_gk.victim_start_yaw,
                    p.active_gk.victim_face_yaw,
                    s,
                );
                v_rot.0 = Quat::from_rotation_y(cur_yaw);
                v_vel.0 = Vec3::ZERO;
                v_grav.0 = 0.0;
            }

            if p.active_gk.lunge_timer >= p.active_gk.lunge_duration {
                p.active_gk.phase = GloryKillPhase::Alignment;
                p.active_gk.phase_timer = 0.0;
            }
        }

        // --------------------------------------------------------------------
        // PHASE 2: ALIGNMENT (Fine settle into exact shared frame + start reach)
        // --------------------------------------------------------------------
        GloryKillPhase::Alignment => {
            p.active_gk.phase_timer += dt;
            let u = (p.active_gk.phase_timer / ALIGNMENT_SETTLE_SECS).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);

            player_pos.0 = player_pos.0.lerp(p.active_gk.target_pos, (dt * 36.0).min(1.0));
            player.yaw = lerp_angle_shortest(player.yaw, p.active_gk.target_yaw, (dt * 36.0).min(1.0));
            player.pitch = player.pitch
                + (p.active_gk.target_pitch - player.pitch) * (dt * 36.0).min(1.0);
            p.active_gk.fov_blend = (0.75 + 0.25 * s).clamp(0.0, 1.0);
            p.active_gk.ik_weight = (0.35 + 0.45 * s).clamp(0.0, 0.80);

            if let Ok((_, mut v_pos, mut v_rot, mut v_vel, _, _, mut v_grav, _, _, _, _)) =
                enemy_q.get_mut(victim_ent)
            {
                v_pos.0 = p.active_gk.victim_pos;
                v_rot.0 = Quat::from_rotation_y(p.active_gk.victim_face_yaw);
                v_vel.0 = Vec3::ZERO;
                v_grav.0 = 0.0;
            }

            if p.active_gk.phase_timer >= ALIGNMENT_SETTLE_SECS {
                player_pos.0 = p.active_gk.target_pos;
                player.yaw = p.active_gk.target_yaw;
                player.pitch = p.active_gk.target_pitch;
                p.active_gk.phase = GloryKillPhase::Contact;
                p.active_gk.phase_timer = 0.0;
            }
        }

        // --------------------------------------------------------------------
        // PHASE 3: CONTACT (Hands reach via IK and verify contact BEFORE impact!)
        // --------------------------------------------------------------------
        GloryKillPhase::Contact => {
            p.active_gk.phase_timer += dt;
            let u = (p.active_gk.phase_timer / (CONTACT_MAX_SECS * 0.72)).clamp(0.0, 1.0);
            p.active_gk.fov_blend = 1.0;
            p.active_gk.ik_weight = (0.80 + 0.20 * u).clamp(0.0, 1.0);
            player_pos.0 = p.active_gk.target_pos;
            player.yaw = p.active_gk.target_yaw;
            player.pitch = p.active_gk.target_pitch;

            if let Ok((_, mut v_pos, mut v_rot, mut v_vel, _, _, mut v_grav, _, _, _, _)) =
                enemy_q.get_mut(victim_ent)
            {
                v_pos.0 = p.active_gk.victim_pos;
                v_rot.0 = Quat::from_rotation_y(p.active_gk.victim_face_yaw);
                v_vel.0 = Vec3::ZERO;
                v_grav.0 = 0.0;
            }

            // Require hands to visibly make contact (or reach minimum contact dwell + safety timeout)
            let hands_connected = p.active_gk.phase_timer >= 0.045
                && (p.telemetry.left_hand_error <= CONTACT_THRESHOLD_METERS
                    || p.telemetry.right_hand_error <= CONTACT_THRESHOLD_METERS);
            if hands_connected || p.active_gk.phase_timer >= CONTACT_MAX_SECS {
                p.active_gk.contact_verified = hands_connected;
                p.active_gk.phase = GloryKillPhase::Execution;
                p.active_gk.phase_timer = 0.0;
                p.active_gk.anim_started = true;
                p.active_gk.anim_elapsed = 0.0;
                p.active_gk.ik_weight = 1.0;

                // Start synchronized paired clips on BOTH ViewmodelRig and victim!
                if let Some((staged_idx, victim_slot)) = p.active_gk.staged_execution {
                    if let Ok((_, _, _, _, mut v_enemy, _, _, _, _, _, _)) =
                        enemy_q.get_mut(victim_ent)
                    {
                        v_enemy.anim_state = EnemyAnimState::StagedGloryKillVictim(victim_slot);
                    }
                    out.vm_anim.write(ViewmodelAnimRequest::StagedGloryKill(
                        staged_idx,
                        p.active_gk.anim_duration,
                    ));
                } else {
                    if let Ok((_, _, _, _, mut v_enemy, _, _, _, _, _, _)) =
                        enemy_q.get_mut(victim_ent)
                    {
                        v_enemy.anim_state = EnemyAnimState::GloryKillVictim(kind);
                    }
                    out.vm_anim.write(ViewmodelAnimRequest::GloryKill(kind));
                }

                if p.debug_cfg.log_events {
                    info!(
                        "[GLORY KILL] Contact verified={} (L_err={:.3}m R_err={:.3}m) -> Execution",
                        hands_connected,
                        p.telemetry.left_hand_error,
                        p.telemetry.right_hand_error
                    );
                }
            }
        }

        // --------------------------------------------------------------------
        // PHASE 4: EXECUTION (Synchronized timeline, animation events, impact)
        // --------------------------------------------------------------------
        GloryKillPhase::Execution => {
            // Freeze execution clock during Hit-Stop so impacts have real tactile freeze-frame weight!
            if !hitstop_active {
                p.active_gk.anim_elapsed += dt;
                p.active_gk.phase_timer += dt;
            }
            p.active_gk.fov_blend = 1.0;
            p.active_gk.ik_weight = 1.0;

            let norm_t = p.active_gk.normalized_exec_time();
            let impact_norm = (p.active_gk.impact_time / p.active_gk.anim_duration.max(0.01))
                .clamp(0.25, 0.85);

            // Compute subtle physical camera choreography that follows the struggle & impact
            let (cam_pitch_off, cam_roll_off, cam_lean_z) = if norm_t < impact_norm {
                let st = (norm_t / impact_norm).clamp(0.0, 1.0);
                let s = st * st;
                (
                    choreo.camera.strain_pitch * s,
                    choreo.camera.strain_roll * s,
                    choreo.camera.strain_lean_z * s,
                )
            } else {
                let rt = ((norm_t - impact_norm) / (1.0 - impact_norm).max(0.05)).clamp(0.0, 1.0);
                let decay = (1.0 - rt).powi(2);
                (
                    choreo.camera.impact_pitch * decay,
                    choreo.camera.impact_roll * decay,
                    choreo.camera.impact_lean_z * decay,
                )
            };
            p.active_gk.camera_offset_local = Vec3::new(0.0, 0.0, -cam_lean_z);
            p.active_gk.camera_euler_offset = Vec3::new(cam_pitch_off, 0.0, cam_roll_off);

            player_pos.0 = p.active_gk.target_pos;
            player.yaw = p.active_gk.target_yaw;
            player.pitch = p.active_gk.target_pitch;

            // Keep victim anchored in shared execution frame (except Orb after OrbCoreShove launches it!)
            let keep_victim_locked =
                !p.active_gk.impact_fired || kind != GloryKillKind::OrbCoreShove;
            if keep_victim_locked
                && let Ok((_, mut v_pos, mut v_rot, mut v_vel, mut v_enemy, _, mut v_grav, _, _, _, _)) =
                    enemy_q.get_mut(victim_ent)
            {
                v_pos.0 = p.active_gk.victim_pos;
                v_rot.0 = Quat::from_rotation_y(p.active_gk.victim_face_yaw);
                v_vel.0 = Vec3::ZERO;
                v_grav.0 = 0.0;
                v_enemy.anim_state = EnemyAnimState::GloryKillVictim(kind);
            }

            // Fire ordered choreography animation events
            for (ev_idx, ev) in choreo.events.iter().enumerate() {
                let bit = 1u32 << ev_idx;
                if (p.active_gk.fired_event_mask & bit) != 0 {
                    continue;
                }
                let should_fire = if ev.kind == ExecutionEventKind::LethalImpact {
                    p.active_gk.anim_elapsed >= p.active_gk.impact_time
                        || norm_t >= ev.normalized_time
                } else {
                    norm_t >= ev.normalized_time
                };
                if !should_fire {
                    continue;
                }
                p.active_gk.fired_event_mask |= bit;

                let contact_pos = {
                    let bone_cache_opt = enemy_q
                        .get(victim_ent)
                        .ok()
                        .and_then(|(_, _, _, _, _, _, _, _, _, cache, _)| cache);
                    resolve_enemy_socket_world(
                        victim_ent,
                        victim_kind,
                        ev.socket,
                        bone_cache_opt,
                        &tf_q,
                        &parent_q,
                    )
                    .map(|(pos, _)| pos)
                    .unwrap_or(p.active_gk.victim_pos + Vec3::Y * 0.25)
                };

                let aim_forward =
                    Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0) * Vec3::NEG_Z;

                match ev.kind {
                    ExecutionEventKind::GrabContact => {
                        out.sfx
                            .write(PlaySfx::pitched(SfxKind::HeavyStrike, 0.72, 0.58));
                        out.sparks
                            .write(SpawnSparks::metal(contact_pos, -aim_forward * 4.5, 5));
                        out.cam_impulses.write(CameraImpulse {
                            recoil_pitch: ev.cam_recoil_pitch,
                            recoil_roll: ev.cam_recoil_roll,
                            landing_dip: ev.cam_dip,
                            trauma: ev.trauma,
                        });
                    }
                    ExecutionEventKind::StrainGroan => {
                        out.sfx
                            .write(PlaySfx::pitched(SfxKind::ShieldBlock, 0.62, 0.48));
                        out.sparks
                            .write(SpawnSparks::blood(contact_pos, Vec3::Y * 4.0, 6));
                        out.cam_impulses.write(CameraImpulse {
                            recoil_pitch: ev.cam_recoil_pitch,
                            recoil_roll: ev.cam_recoil_roll,
                            landing_dip: ev.cam_dip,
                            trauma: ev.trauma,
                        });
                    }
                    ExecutionEventKind::PreImpactStrike => {
                        if ev.hit_stop_secs > 0.0 {
                            p.hit_stop.trigger(ev.hit_stop_secs, &mut p.physics_time);
                        }
                        out.sfx
                            .write(PlaySfx::pitched(SfxKind::HeavyStrike, 1.08, 0.85));
                        out.sfx
                            .write(PlaySfx::pitched(SfxKind::Shatter, 0.82, 0.62));
                        out.sparks
                            .write(SpawnSparks::blood(contact_pos, aim_forward * 10.0, 12));
                        out.flashes.write(TriggerHitFlash {
                            entity: victim_ent,
                            duration: 0.10,
                        });
                        out.cam_impulses.write(CameraImpulse {
                            recoil_pitch: ev.cam_recoil_pitch,
                            recoil_roll: ev.cam_recoil_roll,
                            landing_dip: ev.cam_dip,
                            trauma: ev.trauma,
                        });
                    }
                    ExecutionEventKind::LethalImpact => {
                        if !p.active_gk.impact_fired {
                            p.active_gk.impact_fired = true;
                            p.active_gk.total_glory_kills += 1;
                            p.telemetry.last_impact_world = Some(contact_pos);

                            p.hit_stop
                                .trigger(ev.hit_stop_secs.max(HIT_STOP_GLORY_KILL), &mut p.physics_time);
                            // Layered DOOM-style brutal impact SFX: visceral snap + heavy meaty bass + metallic shatter
                            out.sfx.write(PlaySfx::simple(SfxKind::GlorySnap));
                            out.sfx
                                .write(PlaySfx::pitched(SfxKind::HeavyStrike, 0.68, 0.88));
                            out.sfx
                                .write(PlaySfx::pitched(SfxKind::Shatter, 0.94, 0.65));

                            out.cam_impulses.write(CameraImpulse {
                                recoil_pitch: ev.cam_recoil_pitch,
                                recoil_roll: ev.cam_recoil_roll,
                                landing_dip: ev.cam_dip,
                                trauma: ev.trauma,
                            });
                            out.shockwaves.write(SpawnShockwave {
                                origin: contact_pos,
                                max_radius: 4.4,
                                duration: 0.28,
                                style: ShockwaveStyle::BloodMist,
                            });
                            out.sparks.write(SpawnSparks::blood(
                                contact_pos,
                                aim_forward * 14.0,
                                22,
                            ));
                            out.sparks.write(SpawnSparks::metal(
                                contact_pos,
                                (aim_forward + Vec3::Y * 0.4).normalize_or_zero() * 10.0,
                                8,
                            ));
                            out.flashes.write(TriggerHitFlash {
                                entity: victim_ent,
                                duration: 0.14,
                            });

                            p.hud_feedback.crosshair_bloom = 1.0;
                            p.hud_feedback.hit_marker_timer = 0.28;
                            p.hud_feedback.hit_marker_kill = true;
                            p.hud_feedback.glory_callout_timer = 1.45;
                            p.hud_feedback.glory_splatter_timer = 0.58;
                            let callout = if p.active_gk.domain != ExecutionDomain::Grounded {
                                "+AERIAL GLORY KILL"
                            } else if p.active_gk.approach_sector == ApproachSector::Rear {
                                "+BACKSTAB GLORY KILL"
                            } else {
                                "+GLORY KILL"
                            };
                            p.hud_feedback
                                .push_style_event(callout, StyleFeedAccent::Crimson);

                            // Rewards, boss relic, OrbCoreShove launch, and gore gib burst at EXACT contact socket!
                            let mut victim_score = 180u64;
                            let mut victim_xp = 24u32;
                            let mut was_boss = false;
                            let mut was_elite = false;
                            let mut v_kind = victim_kind;

                            if let Ok((
                                _,
                                _,
                                _,
                                mut v_vel,
                                mut v_enemy,
                                mut v_fric,
                                mut v_grav,
                                _,
                                boss_opt,
                                _,
                                _,
                            )) = enemy_q.get_mut(victim_ent)
                            {
                                victim_score = v_enemy.score_value;
                                victim_xp = v_enemy.xp_value;
                                was_boss = v_enemy.kind.is_boss();
                                was_elite = v_enemy.elite;
                                v_kind = v_enemy.kind;

                                let mut boss_survived_riposte = false;
                                if let Some(mut boss) = boss_opt {
                                    if boss.is_lethal_executable() {
                                        boss.current = 0.0;
                                        boss.dying = true;
                                        if !boss.relic_dropped {
                                            boss.relic_dropped = true;
                                            out.spawn_relics.write(SpawnRelicPedestalRequest {
                                                position: p.active_gk.victim_pos,
                                            });
                                        }
                                    } else {
                                        // Stagger Weak-Point Riposte (non-lethal above 18% HP!):
                                        // Deals a rewarding chunk of HP, restores player armor/HP, and resets stagger!
                                        let _riposte_dmg = boss.apply_riposte_break();
                                        boss_survived_riposte = true;
                                        v_enemy.being_glory_killed = false;
                                        v_enemy.glory_ready_timer = 0.0;
                                        v_enemy.stagger_timer = 0.75;
                                        if let Some(layers) = p.telemetry.saved_victim_layers {
                                            commands.entity(victim_ent).insert(layers);
                                        }
                                        let shove_dir =
                                            (aim_forward + Vec3::Y * 0.08).normalize_or_zero();
                                        v_vel.0 = shove_dir * 16.0;
                                        out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                        p.hud_feedback.push_style_event(
                                            "+WEAKPOINT RIPOSTE!",
                                            StyleFeedAccent::Gold,
                                        );
                                    }
                                }

                                if kind == GloryKillKind::OrbCoreShove {
                                    // Restore full enemy collision layers & rocket Volatile Orb as a living grenade!
                                    v_enemy.being_glory_killed = false;
                                    v_enemy.glory_ready_timer = 0.0;
                                    if let Some(layers) = p.telemetry.saved_victim_layers {
                                        commands.entity(victim_ent).insert(layers);
                                    }
                                    let shove_dir =
                                        (aim_forward + Vec3::Y * 0.08).normalize_or_zero();
                                    v_vel.0 = shove_dir * ORB_CORE_SHOVE_SPEED;
                                    launch_enemy_state(
                                        &mut v_enemy,
                                        &mut v_fric,
                                        &mut v_grav,
                                        v_vel.0,
                                        &p.upgrades,
                                        2,
                                        true,
                                    );
                                    v_enemy.critical_fuse = 0.90;
                                    v_grav.0 = 0.35;
                                    out.sfx.write(PlaySfx::pitched(
                                        SfxKind::OverdriveSlam,
                                        1.22,
                                        0.85,
                                    ));
                                }

                                let is_lethal_boss_kill = was_boss && !boss_survived_riposte;
                                if boss_survived_riposte {
                                    // Skip lethal kill counting when boss survived the riposte
                                    was_boss = false;
                                }
                                let _ = is_lethal_boss_kill;
                            }

                            let h_cfg = crate::balance::HealingBalance::default();
                            p.stats.glory_kills += 1;
                            if was_elite {
                                p.stats.elites_slain += 1;
                            }
                            if v_kind == EnemyKind::Splitter {
                                p.stats.splitters_slain += 1;
                            } else if v_kind == EnemyKind::Phaser {
                                p.stats.phasers_slain += 1;
                            }

                            if was_boss {
                                p.stats.bosses_defeated += 1;
                                out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                out.shockwaves.write(SpawnShockwave {
                                    origin: contact_pos,
                                    max_radius: 11.0,
                                    duration: 0.45,
                                    style: ShockwaveStyle::BossPhase,
                                });
                            }

                            let oc_heal_mult = SelectedOverclock::heal_mult(p.stats.overclock_tier);
                            // Kinetic Armor recovery rewards executing Heavies, Elites, and Bosses!
                            let is_heavy_or_boss = was_boss
                                || was_elite
                                || matches!(
                                    v_kind,
                                    EnemyKind::Brute
                                        | EnemyKind::Shieldbearer
                                        | EnemyKind::Splitter
                                        | EnemyKind::Bombardier
                                )
                                || v_kind.is_boss();
                            player_hp.add_armor(if is_heavy_or_boss {
                                h_cfg.glory_kill_heavy_armor
                            } else {
                                h_cfg.glory_kill_light_armor
                            });

                            if player.character == CharacterId::Reaper {
                                player.blood_frenzy_timer = 4.0;
                                player_hp.heal_with_source(
                                    h_cfg.reaper_glory_kill_instant_hp * oc_heal_mult,
                                    true,
                                );
                            }
                            if p.upgrades.has(UpgradeId::VampiricOverclock) {
                                player_hp.heal_with_source(
                                    h_cfg.vampiric_glory_kill_hp * oc_heal_mult,
                                    true,
                                );
                            }
                            if p.upgrades.has(UpgradeId::BloodContract) {
                                player_hp.heal_with_source(
                                    h_cfg.blood_contract_glory_kill_hp * oc_heal_mult,
                                    true,
                                );
                            }
                            if p.upgrades.has(UpgradeId::ExecutionerRush) {
                                player.blood_frenzy_timer = player.blood_frenzy_timer.max(3.2);
                                if player.dash_charges < player.max_dash_charges {
                                    player.dash_charges =
                                        (player.dash_charges + 1).min(player.max_dash_charges);
                                }
                            }
                            if p.upgrades.has(UpgradeId::BloodEngine) && player.ability_cooldown > 0.0
                            {
                                player.ability_cooldown =
                                    (player.ability_cooldown * 0.65).max(0.0);
                            }
                            let mh_stacks = p.upgrades.count(UpgradeId::MercilessHarvest);
                            if mh_stacks > 0 {
                                let bonus_hp = crate::balance::diminishing_stack_sum(
                                    mh_stacks,
                                    h_cfg.merciless_harvest_hp_per_stack,
                                    0.72,
                                );
                                player_hp.heal_with_source(bonus_hp * oc_heal_mult, true);
                            }
                            if p.upgrades.has(UpgradeId::SanguineBurst) {
                                out.blasts.write(RadialBlastMessage {
                                    origin: contact_pos,
                                    radius: 7.2
                                        + p.upgrades.count(UpgradeId::SanguineBurst) as f32 * 1.1,
                                    speed: 38.0 * p.upgrades.power_mult(),
                                    launches_brutes: false,
                                    style: ShockwaveStyle::BloodMist,
                                    play_explosion_sfx: false,
                                    chain_depth: 1,
                                    source: BlastSource::Aftershock,
                                    is_overdrive: false,
                                });
                            }

                            let run_id = p.stats.run_id;
                            if let Some(assets) = p.assets.as_deref() {
                                spawn_gore_gib_burst(
                                    &mut commands,
                                    assets,
                                    &mut p.debris_pool,
                                    contact_pos,
                                    aim_forward * 16.0,
                                    kind.gib_indices(),
                                    run_id,
                                );
                                let shard_origin = player_pos.0.lerp(contact_pos, 0.55);
                                for _ in 0..h_cfg.glory_kill_shard_count {
                                    spawn_pickup_shard(
                                        &mut commands,
                                        assets,
                                        shard_origin,
                                        PickupKind::GloryHealth(
                                            h_cfg.glory_kill_shard_hp * oc_heal_mult,
                                        ),
                                        run_id,
                                    );
                                }
                                let xp_bonus_mult = 1.0
                                    + crate::balance::diminishing_stack_sum(mh_stacks, 0.35, 0.70);
                                let xp_amt = ((victim_xp as f32) * xp_bonus_mult).round() as u32;
                                spawn_pickup_shard(
                                    &mut commands,
                                    assets,
                                    shard_origin,
                                    PickupKind::Xp(xp_amt.max(1)),
                                    run_id,
                                );
                                let scrap_mult: f32 = if p.upgrades.has(UpgradeId::BloodContract) {
                                    1.45
                                } else {
                                    1.0
                                };
                                let base_scrap: f32 = if was_boss {
                                    28.0
                                } else if was_elite {
                                    14.0
                                } else {
                                    8.0
                                } + (mh_stacks as f32) * 3.0;
                                let scrap_amt = (base_scrap * scrap_mult).round() as u32;
                                spawn_pickup_shard(
                                    &mut commands,
                                    assets,
                                    shard_origin,
                                    PickupKind::Scrap(scrap_amt),
                                    run_id,
                                );
                            }

                            let od_gain = if p.upgrades.has(UpgradeId::BloodEngine) {
                                3
                            } else if p.upgrades.has(UpgradeId::VampiricOverclock) {
                                3
                            } else {
                                2
                            };
                            p.combat.add_overdrive_charge(od_gain);
                            let style_mult = if p.upgrades.has(UpgradeId::ReaperHarvest) {
                                1.35
                            } else {
                                1.0
                            };
                            p.stats.add_style(
                                (if was_boss { 320.0 } else { 160.0 }) * style_mult,
                            );
                            let non_lethal_boss_riposte =
                                v_kind.is_boss() && !was_boss;
                            if kind != GloryKillKind::OrbCoreShove && !non_lethal_boss_riposte {
                                p.stats.register_kill(victim_score + 120, 2);
                                out.quest_events
                                    .write(QuestEvent::ChainReached(p.stats.chain_kills));
                            } else {
                                p.stats.award_bonus_score(250);
                            }
                            out.quest_events.write(QuestEvent::GloryKill);
                            out.combat_lights.write(SpawnCombatLight {
                                origin: p.active_gk.victim_pos + Vec3::Y * 1.1,
                                color: Color::srgb(1.0, 0.14, 0.10),
                                intensity: if was_boss { 760_000.0 } else { 420_000.0 },
                                range: if was_boss { 26.0 } else { 18.0 },
                                duration: 0.28,
                            });
                            out.decals.write(SpawnDecal {
                                origin: p.active_gk.victim_pos,
                                radius: if was_boss { 2.4 } else { 1.35 },
                                kind: DecalKind::Blood,
                            });
                        }
                    }
                }
            }

            // Transition to Release once execution clip reaches release window (manifest release timestamp or final 12%)
            let release_start = p
                .active_gk
                .staged_release_time
                .unwrap_or_else(|| (p.active_gk.anim_duration - RELEASE_SECS).max(p.active_gk.impact_time + 0.08));
            if p.active_gk.impact_fired && p.active_gk.anim_elapsed >= release_start {
                p.active_gk.phase = GloryKillPhase::Release;
                p.active_gk.phase_timer = 0.0;

                // Convert dead non-Orb victim seamlessly into a live Avian 3D Ragdoll Corpse!
                // If a Boss survived a non-lethal Weak-Point Riposte (> 18% HP), keep it alive in combat!
                if kind != GloryKillKind::OrbCoreShove
                    && let Ok((_, _, _, _, defeated, _, _, _, boss_opt, _, children_opt)) =
                        enemy_q.get(victim_ent)
                    && boss_opt.is_none_or(|b| b.dying || b.current <= 0.0)
                {
                    // Hide/despawn gameplay highlight rings on the dead corpse
                    if let Some(kids) = children_opt {
                        for &kid in kids {
                            if aura_child_q.contains(kid)
                                && let Ok(nm) = name_q.get(kid)
                                && matches!(
                                    nm.as_str(),
                                    "EliteAura" | "BruteTelegraph" | "GloryReadyAura"
                                )
                            {
                                commands.entity(kid).try_despawn();
                            }
                        }
                    }

                    let release_vel = p.active_gk.frame.local_dir_to_world(choreo.release_impulse)
                        + p.active_gk.preserved_exit_vel;
                    let release_ang = p.active_gk.frame.local_dir_to_world(choreo.release_spin);

                    let bounty = (p.stats.endless_mode && !defeated.elite && !defeated.reanimated
                        && crate::roadmap::parasite::can_reanimate(victim_kind))
                        .then_some((defeated.score_value, defeated.xp_value));
                    release_corpse(
                        &mut commands, &mut p.debris_pool, victim_ent, victim_kind,
                        (release_vel, release_ang), bounty,
                    );
                    out.sfx.write(PlaySfx::pitched(SfxKind::Dash, 0.78, 0.45));
                }
            }
        }

        // --------------------------------------------------------------------
        // PHASE 5: RELEASE (Hands shove away, IK smoothly blends out)
        // --------------------------------------------------------------------
        GloryKillPhase::Release => {
            p.active_gk.phase_timer += dt;
            p.active_gk.anim_elapsed += dt;
            let u = (p.active_gk.phase_timer / RELEASE_SECS).clamp(0.0, 1.0);
            p.active_gk.ik_weight = (1.0 - u).clamp(0.0, 1.0);
            p.active_gk.fov_blend = (1.0 - u * 0.45).clamp(0.0, 1.0);
            p.active_gk.camera_offset_local *= (1.0 - dt * 14.0).max(0.0);
            p.active_gk.camera_euler_offset *= (1.0 - dt * 14.0).max(0.0);

            player_pos.0 = p.active_gk.target_pos;
            player.yaw = p.active_gk.target_yaw;
            player.pitch = p.active_gk.target_pitch;

            if p.active_gk.phase_timer >= RELEASE_SECS {
                p.active_gk.phase = GloryKillPhase::Recovery;
                p.active_gk.phase_timer = 0.0;
                p.active_gk.ik_weight = 0.0;
                out.vm_anim.write(ViewmodelAnimRequest::Idle);
            }
        }

        // --------------------------------------------------------------------
        // PHASE 6: RECOVERY (Smooth blend back to full player control + momentum)
        // --------------------------------------------------------------------
        GloryKillPhase::Recovery => {
            p.active_gk.phase_timer += dt;
            let u = (p.active_gk.phase_timer / RECOVERY_SECS).clamp(0.0, 1.0);
            p.active_gk.fov_blend = (0.55 * (1.0 - u)).clamp(0.0, 1.0);
            p.active_gk.ik_weight = 0.0;
            p.active_gk.camera_offset_local = Vec3::ZERO;
            p.active_gk.camera_euler_offset = Vec3::ZERO;

            if p.active_gk.phase_timer >= RECOVERY_SECS {
                let exit_vel = if p.active_gk.frame.is_airborne {
                    p.active_gk.preserved_exit_vel + Vec3::Y * 3.8
                } else {
                    p.active_gk.preserved_exit_vel
                };
                cleanup_and_abort_glory_kill(
                    &mut commands,
                    &mut p.active_gk,
                    &mut p.telemetry,
                    player_ent,
                    &mut player,
                    &mut player_hp,
                    &mut player_grav,
                    &mut out,
                    None,
                );
                out.vm_anim.write(ViewmodelAnimRequest::Recovery);
                player_vel.0 = exit_vel;
            }
        }

        GloryKillPhase::Inactive => {
            p.active_gk.active = false;
        }
    }
}

// ============================================================================
// Synchronized Animation Clock, Hit-Stop Animation Freeze & Viewmodel FOV Sync
// ============================================================================

fn sync_glory_kill_animations_and_hitstop(
    active_gk: Res<ActiveGloryKill>,
    hit_stop: Res<HitStopState>,
    mut telemetry: ResMut<GloryKillRuntimeTelemetry>,
    vm_q: Query<&BoundAnimationPlayer, With<ViewmodelRig>>,
    enemy_q: Query<&BoundAnimationPlayer, With<Enemy>>,
    mut anim_q: Query<&mut AnimationPlayer>,
) {
    let should_freeze = active_gk.active
        && active_gk.phase == GloryKillPhase::Execution
        && hit_stop.remaining > 0.0;

    if !active_gk.active {
        if telemetry.clips_paused_for_hitstop {
            if let Ok(vm_bound) = vm_q.single()
                && let Ok(mut ap) = anim_q.get_mut(vm_bound.player_entity)
            {
                ap.resume_all();
            }
            telemetry.clips_paused_for_hitstop = false;
        }
        return;
    }

    let vm_ap_ent = vm_q.single().ok().map(|b| (b.player_entity, b.current_clip));
    let vic_ap_ent = active_gk
        .victim
        .and_then(|v| enemy_q.get(v).ok())
        .map(|b| (b.player_entity, b.current_clip));

    // Pause/resume BOTH viewmodel and victim animations in lockstep during hit-stop!
    if should_freeze != telemetry.clips_paused_for_hitstop {
        for opt in [vm_ap_ent, vic_ap_ent] {
            if let Some((ent, _)) = opt
                && let Ok(mut ap) = anim_q.get_mut(ent)
            {
                if should_freeze {
                    ap.pause_all();
                } else {
                    ap.resume_all();
                }
            }
        }
        telemetry.clips_paused_for_hitstop = should_freeze;
    }

    // Enforce tight master timeline sync between viewmodel & victim clips during Execution
    if active_gk.phase == GloryKillPhase::Execution && !should_freeze {
        let master_t = active_gk.anim_elapsed;
        for opt in [vm_ap_ent, vic_ap_ent] {
            if let Some((ent, Some(clip_idx))) = opt
                && let Ok(mut ap) = anim_q.get_mut(ent)
                && let Some(active_anim) = ap.animation_mut(clip_idx)
                && (active_anim.elapsed() - master_t).abs() > 0.028
            {
                active_anim.seek_to(master_t);
            }
        }
    }
}

/// Smoothly matches `ViewmodelCamera` FOV to `PlayerCamera` FOV during Glory Kills so that
/// 3D world-space enemy sockets and 3D viewmodel hands project to the EXACT same screen pixels!
fn sync_viewmodel_camera_fov(
    active_gk: Res<ActiveGloryKill>,
    main_cam_q: Query<&Projection, (With<PlayerCamera>, Without<ViewmodelCamera>)>,
    mut vm_cam_q: Query<&mut Projection, With<ViewmodelCamera>>,
) {
    let Ok(mut vm_proj) = vm_cam_q.single_mut() else {
        return;
    };
    let main_fov = main_cam_q
        .single()
        .ok()
        .and_then(|p| match p {
            Projection::Perspective(persp) => Some(persp.fov),
            _ => None,
        })
        .unwrap_or(VIEWMODEL_FOV_DEG.to_radians());

    let base_vm_fov = VIEWMODEL_FOV_DEG.to_radians();
    let blend = if active_gk.active {
        active_gk.fov_blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let target_fov = base_vm_fov + (main_fov - base_vm_fov) * blend;

    if let Projection::Perspective(ref mut persp) = *vm_proj {
        persp.fov = target_fov;
    }
}

// ============================================================================
// PostUpdate Procedural Enemy Bone Reactions (Runs AFTER Animation, BEFORE IK!)
// ============================================================================

fn apply_glory_kill_enemy_bone_reactions(
    time: Res<Time>,
    active_gk: Res<ActiveGloryKill>,
    enemy_q: Query<(&Enemy, &EnemyBoneCache)>,
    mut tf_q: Query<&mut Transform>,
) {
    if !active_gk.active {
        return;
    }
    if !matches!(
        active_gk.phase,
        GloryKillPhase::Contact | GloryKillPhase::Execution
    ) {
        return;
    }
    let Some(victim_ent) = active_gk.victim else {
        return;
    };
    let Ok((enemy, cache)) = enemy_q.get(victim_ent) else {
        return;
    };

    let choreo = choreography_for_context(active_gk.variant, active_gk.approach_sector);
    let react = &choreo.enemy_reaction;
    let t_sec = time.elapsed_secs();

    let (torso_euler, head_euler, wrench_strength, tremor) = match active_gk.phase {
        GloryKillPhase::Contact => {
            let u = (active_gk.phase_timer / CONTACT_MAX_SECS).clamp(0.0, 1.0);
            (
                react.strain_torso_euler * (0.28 * u),
                react.strain_head_euler * (0.35 * u),
                0.25 * u,
                react.resistance_tremor * 0.45 * u,
            )
        }
        GloryKillPhase::Execution => {
            let norm = active_gk.normalized_exec_time();
            let impact_norm = (active_gk.impact_time / active_gk.anim_duration.max(0.01))
                .clamp(0.25, 0.85);
            if norm < impact_norm {
                let s = (norm / impact_norm).clamp(0.0, 1.0);
                let curve = s * s;
                // Escalating physical resistance & tremble right before the break!
                (
                    react.strain_torso_euler * curve,
                    react.strain_head_euler * curve,
                    curve * 0.75,
                    react.resistance_tremor * (0.4 + 0.85 * s),
                )
            } else {
                let post = ((norm - impact_norm) / (1.0 - impact_norm).max(0.05)).clamp(0.0, 1.0);
                let punch = (1.0 - post * 0.35).clamp(0.0, 1.0);
                let blended_torso = react.strain_torso_euler.lerp(react.impact_torso_euler, (post * 5.0).min(1.0));
                let blended_head = react.strain_head_euler.lerp(react.impact_head_euler, (post * 6.0).min(1.0));
                (
                    blended_torso * punch,
                    blended_head * punch,
                    1.0,
                    react.resistance_tremor * 0.15 * (1.0 - post),
                )
            }
        }
        _ => return,
    };

    let shudder = Vec3::new(
        (t_sec * 58.0).sin() * tremor,
        (t_sec * 47.0).cos() * tremor * 1.2,
        (t_sec * 63.0).sin() * tremor * 0.8,
    );

    let apply_additive_euler = |bone_name: &str, euler: Vec3, tf_q: &mut Query<&mut Transform>| {
        if let Some(info) = cache.bones.get(bone_name)
            && let Ok(mut tf) = tf_q.get_mut(info.entity)
        {
            let delta = Quat::from_euler(EulerRot::YXZ, euler.y, euler.x, euler.z);
            tf.rotation *= delta;
        }
    };

    // Dial down redundant additive procedural bone deformation when an authored synchronized
    // `rc_gk_*` victim clip is actively driving the rig so we enhance impact without double-bending.
    let reaction_scale = if active_gk.staged_execution.is_some() {
        0.25
    } else {
        1.0
    };

    apply_additive_euler(
        primary_torso_bone(enemy.kind),
        (torso_euler + shudder * 0.55) * reaction_scale,
        &mut tf_q,
    );
    apply_additive_euler(
        primary_head_bone(enemy.kind),
        (head_euler + shudder) * reaction_scale,
        &mut tf_q,
    );

    if let Some(w_bone) = react.wrench_bone
        && wrench_strength > 0.01
    {
        apply_additive_euler(
            w_bone,
            react.wrench_euler * wrench_strength * reaction_scale,
            &mut tf_q,
        );
    }
}

// ============================================================================
// PostUpdate Two-Bone Analytical Hand IK (Runs AFTER Bone Reactions, BEFORE Propagate)
// ============================================================================

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn apply_glory_kill_hand_ik(
    active_gk: Res<ActiveGloryKill>,
    mut telemetry: ResMut<GloryKillRuntimeTelemetry>,
    cam_q: Query<Entity, With<PlayerCamera>>,
    vm_q: Query<(Entity, &ViewmodelArmCache), With<ViewmodelRig>>,
    enemy_q: Query<(&Enemy, Option<&EnemyBoneCache>)>,
    mut tf_q: Query<&mut Transform>,
    parent_q: Query<&ChildOf>,
) {
    if !active_gk.active || active_gk.ik_weight <= 0.005 {
        return;
    }
    let Some(victim_ent) = active_gk.victim else {
        return;
    };
    let Ok((enemy, bone_cache)) = enemy_q.get(victim_ent) else {
        return;
    };
    let Ok(cam_ent) = cam_q.single() else {
        return;
    };
    let Ok((_, arm_cache)) = vm_q.single() else {
        return;
    };

    // Read-only lens via temporary queries? We already hold `&mut Transform`, so compute world transforms
    // directly with a helper closure using `&tf_q`!
    let world_tf_of = |ent: Entity, tfs: &Query<&mut Transform>| -> Option<GlobalTransform> {
        let mut chain = [Transform::IDENTITY; 16];
        let mut len = 0usize;
        let mut curr = ent;
        loop {
            if len >= chain.len() {
                break;
            }
            let Ok(tf) = tfs.get(curr) else {
                return None;
            };
            chain[len] = *tf;
            len += 1;
            if let Ok(p) = parent_q.get(curr) {
                curr = p.parent();
            } else {
                break;
            }
        }
        let mut accum = GlobalTransform::IDENTITY;
        for i in (0..len).rev() {
            accum = accum * chain[i];
        }
        Some(accum)
    };

    let Some(cam_world) = world_tf_of(cam_ent, &tf_q) else {
        return;
    };
    let Some(view_root_world) = world_tf_of(arm_cache.view_root, &tf_q) else {
        return;
    };
    let Some(victim_world) = world_tf_of(victim_ent, &tf_q) else {
        return;
    };

    let (_, victim_rot, victim_world_pos) = victim_world.to_scale_rotation_translation();
    let cam_inv = cam_world.affine().inverse();
    let view_root_inv = view_root_world.affine().inverse();
    let (_, view_root_rot, _) = view_root_world.to_scale_rotation_translation();

    let choreo = choreography_for_context(active_gk.variant, active_gk.approach_sector);
    let env = enemy_body_envelope(enemy.kind, active_gk.victim_scale.max(0.8));
    let ellipsoid_center_world = victim_world_pos + victim_rot * Vec3::new(0.0, env.ellipsoid_center_y, 0.0);

    let norm_t = active_gk.normalized_exec_time();
    let impact_norm = (active_gk.impact_time / active_gk.anim_duration.max(0.01)).clamp(0.25, 0.85);

    // Resolve live world socket position, outward normal, and anatomical surface radius
    let resolve_socket = |socket: EnemySocketKind, tfs: &Query<&mut Transform>| -> (Vec3, Vec3, f32, bool) {
        let anchor = enemy_socket_anchor(enemy.kind, socket);
        if let Some(cache) = bone_cache {
            // 1. Prefer live exported `SOCKET_*` child node on milestone GLBs
            if let Some(sock_info) = cache.bones.get(socket.node_name())
                && let Some(sw) = world_tf_of(sock_info.entity, tfs)
            {
                let (_, s_rot, s_pos) = sw.to_scale_rotation_translation();
                let rot_in_owner = victim_rot.inverse() * s_rot;
                let live_delta = rot_in_owner * sock_info.rest_rot_in_owner.inverse();
                let world_delta = victim_rot * live_delta;
                let wn = (world_delta * anchor.outward_normal).normalize_or_zero();
                return (
                    s_pos,
                    if wn.length_squared() > 0.5 { wn } else { Vec3::NEG_Z },
                    anchor.surface_radius * cache.visual_scale,
                    true,
                );
            }
            // 2. Fallback to parent bone + canonical local offset
            let bone_info = cache.bones.get(anchor.bone_name).or_else(|| {
                anchor
                    .fallback_bones
                    .iter()
                    .find_map(|name| cache.bones.get(*name))
            });
            if let Some(info) = bone_info
                && let Some(bw) = world_tf_of(info.entity, tfs)
            {
                let (_, b_rot, b_pos) = bw.to_scale_rotation_translation();
                let rot_in_owner = victim_rot.inverse() * b_rot;
                let live_delta = rot_in_owner * info.rest_rot_in_owner.inverse();
                let world_delta = victim_rot * live_delta;
                let wp = b_pos + world_delta * (anchor.local_offset * cache.visual_scale);
                let wn = (world_delta * anchor.outward_normal).normalize_or_zero();
                return (
                    wp,
                    if wn.length_squared() > 0.5 { wn } else { Vec3::NEG_Z },
                    anchor.surface_radius * cache.visual_scale,
                    false,
                );
            }
        }
        (
            victim_world_pos + Vec3::Y * env.aim_y_offset,
            (victim_rot * anchor.outward_normal).normalize_or_zero(),
            anchor.surface_radius,
            false,
        )
    };

    // Solve both left (`side_sign = -1.0`) and right (`side_sign = +1.0`) arms!
    let sides: [(bool, f32, ArmChainCache, HandChoreography); 2] = [
        (true, -1.0, arm_cache.left, choreo.left_hand),
        (false, 1.0, arm_cache.right, choreo.right_hand),
    ];

    // Keep runtime IK active as contact/anti-clip refinement even during staged `rc_gk_*` pairs
    let staged_ik_scale = if active_gk.staged_execution.is_some() {
        0.65
    } else {
        1.0
    };

    for (is_left, side_sign, chain, hand_choreo) in sides {
        let blend = (active_gk.ik_weight * hand_choreo.ik_strength * staged_ik_scale).clamp(0.0, 1.0);
        if blend <= 0.005 {
            continue;
        }

        let (socket_world, socket_normal, socket_radius, _used_node) =
            resolve_socket(hand_choreo.socket, &tf_q);

        // Compute phase-appropriate hand trajectory offset in shared execution frame
        let (phase_offset_local, allow_penetration) = match active_gk.phase {
            GloryKillPhase::Approach | GloryKillPhase::Alignment => {
                // Start slightly pulled back and outside body so hands sweep in cleanly onto the enemy
                (
                    hand_choreo.grab_offset + Vec3::new(side_sign * 0.14, -0.06, -0.18),
                    false,
                )
            }
            GloryKillPhase::Contact => {
                let u = (active_gk.phase_timer / (CONTACT_MAX_SECS * 0.72)).clamp(0.0, 1.0);
                let s = u * u * (3.0 - 2.0 * u);
                let start = hand_choreo.grab_offset + Vec3::new(side_sign * 0.12, -0.04, -0.14);
                (start.lerp(hand_choreo.grab_offset, s), false)
            }
            GloryKillPhase::Execution => {
                if norm_t < impact_norm {
                    let s = (norm_t / impact_norm).clamp(0.0, 1.0);
                    let ease = s * s * (3.0 - 2.0 * s);
                    (
                        hand_choreo.grab_offset.lerp(hand_choreo.strain_offset, ease),
                        false,
                    )
                } else {
                    let post =
                        ((norm_t - impact_norm) / (1.0 - impact_norm).max(0.05)).clamp(0.0, 1.0);
                    let snap = (post * 4.5).min(1.0);
                    let at_impact = hand_choreo
                        .strain_offset
                        .lerp(hand_choreo.impact_offset, snap);
                    let toward_release = at_impact.lerp(hand_choreo.release_offset, post * post);
                    (toward_release, hand_choreo.allow_impact_penetration)
                }
            }
            GloryKillPhase::Release => (hand_choreo.release_offset, false),
            _ => (Vec3::ZERO, false),
        };

        // Target palm/fist contact point in world space (outside surface normal scaled to socket anatomy!)
        let base_clearance = (FIST_SURFACE_CLEARANCE + socket_radius * 0.15).clamp(0.075, 0.14);
        let surface_push = if allow_penetration {
            base_clearance * 0.25
        } else {
            base_clearance
        };
        let mut contact_target_world = socket_world
            + socket_normal * surface_push
            + active_gk.frame.local_dir_to_world(phase_offset_local);

        // Anti-clipping ellipsoid pushout so hands wrap around torso/head instead of phasing inside
        if !allow_penetration {
            contact_target_world = push_out_of_ellipsoid(
                contact_target_world,
                ellipsoid_center_world,
                env.ellipsoid_radii,
                0.04,
            );
        }

        // Convert contact target into view_root local space (same coordinate space as `shoulder_L/R`)
        let contact_in_cam = cam_inv.transform_point3(contact_target_world);
        // Clamp Z so hand never pulls behind camera near plane
        let contact_in_cam_clamped = Vec3::new(
            contact_in_cam.x.clamp(-0.95, 0.95),
            contact_in_cam.y.clamp(-0.75, 0.75),
            contact_in_cam.z.clamp(-1.85, -0.22),
        );
        let contact_world_clamped = cam_world.transform_point(contact_in_cam_clamped);
        let contact_in_vr = view_root_inv.transform_point3(contact_world_clamped);

        // Wrist target sits `FIST_TIP_OFFSET` back from the fist contact point along the arm approach vector
        let rest_shoulder_vr = chain.shoulder_rest_local.translation;
        let reach_dir_vr = (contact_in_vr - rest_shoulder_vr).normalize_or_zero();
        let wrist_target_vr = contact_in_vr - reach_dir_vr * FIST_TIP_OFFSET;

        // Smooth shoulder protraction so arms reach enemy contact surfaces naturally with bent elbows
        let max_reach = chain.upper_len + chain.lower_len;
        let solved_shoulder_vr = protract_shoulder(
            rest_shoulder_vr,
            wrist_target_vr,
            max_reach,
            MAX_SHOULDER_PROTRACTION,
        );

        // Anatomical pole vector in view_root space (elbow flares outward & downward in camera space)
        let pole_cam = Vec3::new(side_sign * 0.65, -0.58, -0.28);
        let pole_world = cam_world.transform_point(pole_cam);
        let pole_vr = view_root_inv.transform_point3(pole_world);

        let (elbow_vr, solved_wrist_vr) = solve_two_bone_ik(
            solved_shoulder_vr,
            wrist_target_vr,
            pole_vr,
            chain.upper_len,
            chain.lower_len,
        );

        // Compute rest-roll-preserving swing rotations along each bone's +Y axis so authored
        // Blender gauntlet/claw/hammer/shield armor rolls stay 100% upright across all 9 viewmodels!
        let upper_dir_vr = (elbow_vr - solved_shoulder_vr).normalize_or_zero();
        let lower_dir_vr = (solved_wrist_vr - elbow_vr).normalize_or_zero();
        let grip_dir_world = (contact_world_clamped - view_root_world.transform_point(solved_wrist_vr))
            .normalize_or_zero();
        let grip_dir_vr = (view_root_rot.inverse() * grip_dir_world).normalize_or_zero();
        let wrist_dir_vr = if grip_dir_vr.length_squared() > 0.5 {
            grip_dir_vr
        } else {
            lower_dir_vr
        };

        let (shoulder_rot_vr, elbow_local_rot, wrist_local_rot) = solve_arm_chain_rotations(
            chain.shoulder_rest_local.rotation,
            chain.elbow_rest_local.rotation,
            chain.wrist_rest_local.rotation,
            upper_dir_vr,
            lower_dir_vr,
            wrist_dir_vr,
            side_sign,
        );

        // Blend IK cleanly over the animated clip transforms!
        if let Ok(mut s_tf) = tf_q.get_mut(chain.shoulder) {
            s_tf.translation = s_tf.translation.lerp(solved_shoulder_vr, blend);
            s_tf.rotation = s_tf.rotation.slerp(shoulder_rot_vr, blend);
        }
        if let Ok(mut e_tf) = tf_q.get_mut(chain.elbow) {
            e_tf.rotation = e_tf.rotation.slerp(elbow_local_rot, blend);
        }
        if let Ok(mut w_tf) = tf_q.get_mut(chain.wrist) {
            w_tf.rotation = w_tf.rotation.slerp(wrist_local_rot, blend);
        }

        // Record world-space IK telemetry & exact hand-to-target contact error!
        let shoulder_w = view_root_world.transform_point(solved_shoulder_vr);
        let elbow_w = view_root_world.transform_point(elbow_vr);
        let wrist_w = view_root_world.transform_point(solved_wrist_vr);
        let fist_tip_w = wrist_w + (view_root_rot * lower_dir_vr) * FIST_TIP_OFFSET;
        let err = fist_tip_w.distance(contact_target_world);

        if is_left {
            telemetry.left_target_world = Some(contact_target_world);
            telemetry.left_shoulder_world = Some(shoulder_w);
            telemetry.left_elbow_world = Some(elbow_w);
            telemetry.left_wrist_world = Some(wrist_w);
            telemetry.left_hand_error = err;
        } else {
            telemetry.right_target_world = Some(contact_target_world);
            telemetry.right_shoulder_world = Some(shoulder_w);
            telemetry.right_elbow_world = Some(elbow_w);
            telemetry.right_wrist_world = Some(wrist_w);
            telemetry.right_hand_error = err;
        }
    }
}

// ============================================================================
// Ragdoll Corpse Transition & Physics Cleanup System
// ============================================================================

fn update_glory_kill_ragdolls(
    time: Res<Time>,
    assets: Option<Res<GameAssets>>,
    mut ragdoll_q: Query<(
        &mut GloryKillRagdoll,
        &Position,
        &LinearVelocity,
        Option<&mut BoundAnimationPlayer>,
    ), Without<crate::roadmap::parasite::ReservedBody>>,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    mut sparks: MessageWriter<SpawnSparks>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let Some(assets) = assets else {
        return;
    };
    let dt = time.delta_secs();

    for (mut rag, pos, vel, bound_opt) in &mut ragdoll_q {
        rag.age += dt;
        let speed = vel.0.length();
        let delta_v = (rag.prev_speed - speed).max(0.0);
        rag.prev_speed = speed;

        let Some(mut bound) = bound_opt else {
            continue;
        };

        // Pick ragdoll tumble or wall-splat clip on high-velocity impact with floor/walls
        let hit_hard = !rag.splat_played && rag.age > 0.08 && delta_v > 6.5;
        if hit_hard {
            rag.splat_played = true;
            sparks.write(SpawnSparks::blood(pos.0, Vec3::Y * 4.5, 8));
            sfx.write(PlaySfx::pitched(SfxKind::HeavyStrike, 0.60, 0.42));
        }

        let target_clip = if rag.splat_played {
            match rag.kind {
                EnemyKind::Swarmer => assets.swarmer_clips.ragdoll_wall_splat,
                EnemyKind::Brute => assets.brute_clips.ragdoll_wall_splat,
                EnemyKind::VolatileOrb => assets.orb_clips.ragdoll_wall_splat,
                EnemyKind::Stalker => assets.stalker_clips.ragdoll_wall_splat,
                EnemyKind::Shieldbearer => assets.shieldbearer_clips.ragdoll_wall_splat,
                EnemyKind::Bombardier => assets.mortar_clips.ragdoll_wall_splat,
                EnemyKind::SiphonWeaver => assets.siphon_clips.ragdoll_wall_splat,
                EnemyKind::Splitter => assets.splitter_clips.ragdoll_wall_splat,
                EnemyKind::Phaser => assets.phaser_clips.ragdoll_wall_splat,
                EnemyKind::IronWarden => assets.boss_warden_clips.death,
                EnemyKind::RicochetOverlord => assets.boss_overlord_clips.death,
                EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.death,
                EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.death,
            }
        } else {
            match rag.kind {
                EnemyKind::Swarmer => assets.swarmer_clips.ragdoll_tumble,
                EnemyKind::Brute => assets.brute_clips.ragdoll_tumble,
                EnemyKind::VolatileOrb => assets.orb_clips.ragdoll_tumble,
                EnemyKind::Stalker => assets.stalker_clips.ragdoll_tumble,
                EnemyKind::Shieldbearer => assets.shieldbearer_clips.ragdoll_tumble,
                EnemyKind::Bombardier => assets.mortar_clips.ragdoll_tumble,
                EnemyKind::SiphonWeaver => assets.siphon_clips.ragdoll_tumble,
                EnemyKind::Splitter => assets.splitter_clips.ragdoll_tumble,
                EnemyKind::Phaser => assets.phaser_clips.ragdoll_tumble,
                EnemyKind::IronWarden => assets.boss_warden_clips.death,
                EnemyKind::RicochetOverlord => assets.boss_overlord_clips.death,
                EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.death,
                EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.death,
            }
        };

        if bound.current_clip != Some(target_clip)
            && let Ok((mut ap, mut tr)) = anim_q.get_mut(bound.player_entity)
        {
            ap.resume_all();
            let active = tr.play(&mut ap, target_clip, Duration::from_millis(60));
            if !rag.splat_played && !rag.kind.is_boss() {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }
}

// ============================================================================
// Debug Visualization (Toggle via F4 or GloryKillDebugConfig Resource)
// ============================================================================

fn toggle_glory_kill_debug(
    keys: Res<ButtonInput<KeyCode>>,
    mut debug_cfg: ResMut<GloryKillDebugConfig>,
) {
    if keys.just_pressed(KeyCode::F4) {
        debug_cfg.enabled = !debug_cfg.enabled;
        info!(
            "Glory Kill debug visualization: {}",
            if debug_cfg.enabled { "ENABLED (F4)" } else { "DISABLED" }
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glory_kill_debug_gizmos(
    debug_cfg: Res<GloryKillDebugConfig>,
    active_gk: Res<ActiveGloryKill>,
    telemetry: Res<GloryKillRuntimeTelemetry>,
    mut gizmos: Gizmos,
    player_q: Query<&GlobalTransform, With<Player>>,
    enemy_q: Query<(Entity, &Enemy, Option<&EnemyBoneCache>)>,
    tf_q: Query<&Transform>,
    parent_q: Query<&ChildOf>,
) {
    if !debug_cfg.enabled {
        return;
    }

    // 1. Draw attachment sockets on active victim & nearby Glory-Ready enemies
    if debug_cfg.draw_sockets {
        const ALL_DEBUG_SOCKETS: [EnemySocketKind; 9] = [
            EnemySocketKind::HeadCrown,
            EnemySocketKind::HeadLeftTemple,
            EnemySocketKind::HeadRightTemple,
            EnemySocketKind::JawFront,
            EnemySocketKind::NeckBack,
            EnemySocketKind::CoreFront,
            EnemySocketKind::SpineMid,
            EnemySocketKind::ShoulderLeft,
            EnemySocketKind::ShoulderRight,
        ];
        for (ent, enemy, cache) in &enemy_q {
            let is_victim = active_gk.victim == Some(ent);
            if !is_victim && enemy.glory_ready_timer <= 0.0 {
                continue;
            }
            for &sock in &ALL_DEBUG_SOCKETS {
                if let Some((pos, normal)) =
                    resolve_enemy_socket_world(ent, enemy.kind, sock, cache, &tf_q, &parent_q)
                {
                    let col = if is_victim {
                        Color::srgb(1.0, 0.85, 0.15)
                    } else {
                        Color::srgba(0.95, 0.55, 0.15, 0.7)
                    };
                    gizmos.sphere(Isometry3d::from_translation(pos), 0.04, col);
                    gizmos.line(pos, pos + normal * 0.16, col);
                }
            }
        }
    }

    // 2. Draw tested spatial alignment candidates (Green = valid, Red = blocked wall/ledge)
    if debug_cfg.draw_candidates {
        for cand in &telemetry.tested_candidates {
            let col = if cand.accepted {
                Color::srgb(0.2, 0.95, 0.35)
            } else {
                Color::srgb(0.95, 0.2, 0.2)
            };
            gizmos.sphere(Isometry3d::from_translation(cand.pos), 0.07, col);
        }
    }

    if !active_gk.active {
        return;
    }

    // 3. Draw Shared Execution Coordinate Frame, resolved positions & alignment error vector
    if debug_cfg.draw_alignment_frame {
        let f = &active_gk.frame;
        gizmos.line(f.origin, f.origin + f.right * 0.65, Color::srgb(1.0, 0.2, 0.2));
        gizmos.line(f.origin, f.origin + f.up * 0.65, Color::srgb(0.2, 1.0, 0.2));
        gizmos.line(f.origin, f.origin + f.forward * 0.65, Color::srgb(0.2, 0.55, 1.0));

        // Player resolved execution position & footprint
        let p_foot = Vec3::new(f.player_target_pos.x, f.ground_y + 0.04, f.player_target_pos.z);
        gizmos.circle(
            Isometry3d::new(p_foot, Quat::from_rotation_arc(Vec3::Z, f.up)),
            PLAYER_CAPSULE_RADIUS,
            Color::srgb(0.15, 1.0, 0.55),
        );
        gizmos.sphere(
            Isometry3d::from_translation(f.player_target_pos),
            0.09,
            Color::srgb(0.15, 1.0, 0.55),
        );

        // Alignment error vector from live player position to target execution position
        if let Ok(p_tf) = player_q.single() {
            let err_col = if telemetry.position_error < 0.08 {
                Color::srgb(0.2, 1.0, 0.4)
            } else {
                Color::srgb(1.0, 0.45, 0.1)
            };
            gizmos.line(p_tf.translation(), f.player_target_pos, err_col);
        }
    }

    // 4. Draw live 2-bone IK arm chains + hand-to-target contact error lines
    if debug_cfg.draw_ik_chains {
        let draw_arm = |s: Option<Vec3>,
                        e: Option<Vec3>,
                        w: Option<Vec3>,
                        t: Option<Vec3>,
                        col: Color,
                        giz: &mut Gizmos| {
            if let (Some(sp), Some(ep), Some(wp)) = (s, e, w) {
                giz.line(sp, ep, col);
                giz.line(ep, wp, col);
                giz.sphere(Isometry3d::from_translation(ep), 0.035, col);
                giz.sphere(Isometry3d::from_translation(wp), 0.045, col);
                if let Some(tp) = t {
                    giz.sphere(Isometry3d::from_translation(tp), 0.055, Color::WHITE);
                    giz.line(wp, tp, Color::srgb(1.0, 0.9, 0.1));
                }
            }
        };

        draw_arm(
            telemetry.left_shoulder_world,
            telemetry.left_elbow_world,
            telemetry.left_wrist_world,
            telemetry.left_target_world,
            Color::srgb(0.15, 0.95, 1.0),
            &mut gizmos,
        );
        draw_arm(
            telemetry.right_shoulder_world,
            telemetry.right_elbow_world,
            telemetry.right_wrist_world,
            telemetry.right_target_world,
            Color::srgb(1.0, 0.25, 0.85),
            &mut gizmos,
        );

        if let Some(imp) = telemetry.last_impact_world {
            gizmos.sphere(
                Isometry3d::from_translation(imp),
                0.11,
                Color::srgb(1.0, 0.15, 0.15),
            );
        }
    }
}

// ============================================================================
// Unit Tests (IK Accuracy, Anti-Clipping, Variant Selection, Approach Math)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_bone_ik_reaches_exact_interior_target_and_preserves_bone_lengths() {
        let shoulder = Vec3::new(-0.245, -0.29, -0.045);
        let l1 = 0.2055;
        let l2 = 0.2285;
        let target = shoulder + Vec3::new(0.06, 0.10, -0.34);
        let pole = Vec3::new(-0.65, -0.58, -0.28);

        let (elbow, wrist) = solve_two_bone_ik(shoulder, target, pole, l1, l2);
        assert!(elbow.is_finite() && wrist.is_finite());
        assert!((wrist - target).length() < 1e-4, "wrist missed reachable target");
        assert!(
            ((elbow - shoulder).length() - l1).abs() < 1e-4,
            "upper arm length changed"
        );
        assert!(
            ((wrist - elbow).length() - l2).abs() < 1e-4,
            "forearm length changed"
        );
        // Elbow should bend toward the pole vector side
        let dir = (target - shoulder).normalize();
        let pole_side = (pole - shoulder) - dir * (pole - shoulder).dot(dir);
        let elbow_side = (elbow - shoulder) - dir * (elbow - shoulder).dot(dir);
        assert!(elbow_side.dot(pole_side) > 0.0, "elbow bent opposite to pole");
    }

    #[test]
    fn two_bone_ik_clamps_unreachable_and_degenerate_targets_without_nan() {
        let shoulder = Vec3::ZERO;
        let (e_far, w_far) = solve_two_bone_ik(shoulder, Vec3::new(0.0, 0.0, -5.0), Vec3::NEG_Y, 0.20, 0.22);
        assert!(e_far.is_finite() && w_far.is_finite());
        assert!((w_far.length() - 0.42 * 0.988).abs() < 1e-3);

        let (e_zero, w_zero) = solve_two_bone_ik(shoulder, Vec3::ZERO, Vec3::ZERO, 0.20, 0.22);
        assert!(e_zero.is_finite() && w_zero.is_finite());
    }

    #[test]
    fn shoulder_protraction_enables_close_range_contact_without_stretching() {
        let rest = Vec3::new(-0.245, -0.29, -0.045);
        let target = Vec3::new(-0.12, -0.04, -0.68);
        let l1 = 0.2055;
        let l2 = 0.2285;
        let protracted = protract_shoulder(rest, target, l1 + l2, MAX_SHOULDER_PROTRACTION);
        let (elbow, wrist) = solve_two_bone_ik(protracted, target, Vec3::new(-0.6, -0.5, -0.3), l1, l2);
        assert!((wrist - target).length() < 1e-3, "hand should reach exact target after protraction");
        assert!(((elbow - protracted).length() - l1).abs() < 1e-4);
        assert!(((wrist - elbow).length() - l2).abs() < 1e-4);
        assert!((protracted - rest).length() <= MAX_SHOULDER_PROTRACTION + 1e-4);
    }

    #[test]
    fn ellipsoid_pushout_prevents_hand_clipping_inside_enemy_body() {
        let center = Vec3::new(0.0, 1.0, 0.0);
        let radii = Vec3::new(0.4, 0.6, 0.3);
        let inside = Vec3::new(0.1, 1.05, -0.05);
        let pushed = push_out_of_ellipsoid(inside, center, radii, 0.05);
        let rel = pushed - center;
        let norm_sq = (rel.x / 0.45).powi(2) + (rel.y / 0.65).powi(2) + (rel.z / 0.35).powi(2);
        assert!(norm_sq >= 0.999, "pushed point must lie on/outside ellipsoid");

        let outside = Vec3::new(1.5, 1.0, 0.0);
        assert_eq!(push_out_of_ellipsoid(outside, center, radii, 0.05), outside);
    }

    #[test]
    fn approach_sector_detects_front_rear_sides_and_above() {
        let victim_pos = Vec3::ZERO;
        // Enemy facing -Z (identity rotation)
        let rot = Quat::IDENTITY;
        assert_eq!(
            compute_approach_sector(Vec3::new(0.0, 0.0, -2.0), victim_pos, rot, 1.0),
            ApproachSector::Front
        );
        assert_eq!(
            compute_approach_sector(Vec3::new(0.0, 0.0, 2.0), victim_pos, rot, 1.0),
            ApproachSector::Rear
        );
        assert_eq!(
            compute_approach_sector(Vec3::new(-2.0, 0.0, 0.0), victim_pos, rot, 1.0),
            ApproachSector::LeftSide
        );
        assert_eq!(
            compute_approach_sector(Vec3::new(2.0, 0.0, 0.0), victim_pos, rot, 1.0),
            ApproachSector::RightSide
        );
        assert_eq!(
            compute_approach_sector(Vec3::new(0.0, 2.5, -1.0), victim_pos, rot, 1.0),
            ApproachSector::Above
        );
    }

    #[test]
    fn variant_selection_respects_sector_domain_and_avoids_repetition() {
        let mut recent = VecDeque::new();
        // Rear approach on grounded Swarmer picks RearSpineSnap
        let v_rear = select_execution_variant(
            EnemyKind::Swarmer,
            ApproachSector::Rear,
            ExecutionDomain::Grounded,
            PlayerMoveContext::Standing,
            &recent,
            0,
        );
        assert_eq!(v_rear, ExecutionVariantId::RearSpineSnap);

        // Airborne Swarmer NEVER selects a grounded-only variant!
        let v_air = select_execution_variant(
            EnemyKind::Swarmer,
            ApproachSector::Front,
            ExecutionDomain::Airborne,
            PlayerMoveContext::Airborne,
            &recent,
            0,
        );
        assert_ne!(choreography_for_variant(v_air).domain, ExecutionDomain::Grounded);

        // Front approach on Brute avoids repeating the just-played variant
        let first = select_execution_variant(
            EnemyKind::Brute,
            ApproachSector::Front,
            ExecutionDomain::Grounded,
            PlayerMoveContext::Standing,
            &recent,
            0,
        );
        recent.push_back((EnemyKind::Brute, first));
        let second = select_execution_variant(
            EnemyKind::Brute,
            ApproachSector::Front,
            ExecutionDomain::Grounded,
            PlayerMoveContext::Standing,
            &recent,
            1,
        );
        assert_ne!(first, second, "anti-repetition should pick an alternative Brute front finisher");
    }

    #[test]
    fn hermite_approach_endpoints_and_continuity() {
        let p0 = Vec3::new(0.0, 1.0, 4.0);
        let p1 = Vec3::new(0.0, 1.0, 1.0);
        let v0 = Vec3::new(0.0, 0.0, -18.0);
        assert!((hermite_approach(p0, v0, p1, 0.15, 0.0) - p0).length() < 1e-5);
        assert!((hermite_approach(p0, v0, p1, 0.15, 1.0) - p1).length() < 1e-5);
        let mid = hermite_approach(p0, v0, p1, 0.15, 0.5);
        assert!(mid.is_finite());
        assert!(mid.z < p0.z && mid.z > p1.z - 0.5);
    }

    #[test]
    fn all_enemies_have_valid_candidates_and_choreography() {
        let all_kinds = [
            EnemyKind::Swarmer,
            EnemyKind::Brute,
            EnemyKind::VolatileOrb,
            EnemyKind::Stalker,
            EnemyKind::Shieldbearer,
            EnemyKind::Bombardier,
            EnemyKind::SiphonWeaver,
            EnemyKind::Splitter,
            EnemyKind::Phaser,
            EnemyKind::IronWarden,
            EnemyKind::RicochetOverlord,
            EnemyKind::CryoArchon,
            EnemyKind::ApexColossus,
        ];
        for kind in all_kinds {
            let cands = candidate_variants_for_enemy(kind);
            assert!(!cands.is_empty(), "{kind:?} has no execution variants");
            for &v in cands {
                let ch = choreography_for_variant(v);
                assert_eq!(ch.variant, v);
                assert!(!ch.events.is_empty(), "{v:?} has no animation events");
                assert!(
                    ch.events.iter().any(|e| e.kind == ExecutionEventKind::LethalImpact),
                    "{v:?} missing LethalImpact event"
                );
            }
        }
    }

    #[test]
    fn arm_chain_rotations_align_bone_y_axes_to_solved_ik_segments() {
        let s_rest = Quat::from_xyzw(0.0, 0.5264, 0.1155, 0.8423).normalize();
        let e_rest = Quat::from_xyzw(0.0073, 0.8251, 0.1694, 0.5389).normalize();
        let w_rest = Quat::from_xyzw(0.1168, 0.0, 0.0, 0.9932).normalize();

        let upper_dir = Vec3::new(0.25, 0.72, -0.64).normalize();
        let lower_dir = Vec3::new(-0.15, 0.94, -0.30).normalize();
        let wrist_dir = Vec3::new(-0.05, 0.98, -0.18).normalize();

        let (s_rot, e_local, w_local) =
            solve_arm_chain_rotations(s_rest, e_rest, w_rest, upper_dir, lower_dir, wrist_dir, -1.0);
        let e_rot = s_rot * e_local;
        let w_rot = e_rot * w_local;

        assert!(((s_rot * Vec3::Y) - upper_dir).length() < 1e-4);
        assert!(((e_rot * Vec3::Y) - lower_dir).length() < 1e-4);
        assert!(((w_rot * Vec3::Y) - wrist_dir).length() < 1e-4);
    }

    #[test]
    fn right_flank_context_mirrors_side_takedown_cleanly() {
        let left_ch = choreography_for_context(
            ExecutionVariantId::BruteSideArmBreaker,
            ApproachSector::LeftSide,
        );
        let right_ch = choreography_for_context(
            ExecutionVariantId::BruteSideArmBreaker,
            ApproachSector::RightSide,
        );
        assert!((left_ch.victim_yaw_offset + right_ch.victim_yaw_offset).abs() < 1e-5);
        assert_eq!(left_ch.left_hand.socket, EnemySocketKind::ShoulderLeft);
        assert_eq!(right_ch.left_hand.socket, EnemySocketKind::ShoulderRight);
        assert_eq!(left_ch.right_hand.socket, EnemySocketKind::ElbowLeft);
        assert_eq!(right_ch.right_hand.socket, EnemySocketKind::ElbowRight);
        assert_eq!(left_ch.enemy_reaction.wrench_bone, Some("shoulder_L"));
        assert_eq!(right_ch.enemy_reaction.wrench_bone, Some("shoulder_R"));
    }

    #[test]
    fn socket_anchors_exist_and_have_valid_unit_normals_for_all_enemies() {
        let all_kinds = [
            EnemyKind::Swarmer,
            EnemyKind::Brute,
            EnemyKind::VolatileOrb,
            EnemyKind::Stalker,
            EnemyKind::Shieldbearer,
            EnemyKind::Bombardier,
            EnemyKind::SiphonWeaver,
            EnemyKind::Splitter,
            EnemyKind::Phaser,
            EnemyKind::IronWarden,
            EnemyKind::RicochetOverlord,
            EnemyKind::CryoArchon,
            EnemyKind::ApexColossus,
        ];
        let all_sockets = [
            EnemySocketKind::HeadCrown,
            EnemySocketKind::HeadLeftTemple,
            EnemySocketKind::HeadRightTemple,
            EnemySocketKind::JawFront,
            EnemySocketKind::NeckBack,
            EnemySocketKind::TorsoChest,
            EnemySocketKind::TorsoBack,
            EnemySocketKind::CoreFront,
            EnemySocketKind::ShoulderLeft,
            EnemySocketKind::ShoulderRight,
            EnemySocketKind::ElbowLeft,
            EnemySocketKind::ElbowRight,
            EnemySocketKind::SpineMid,
            EnemySocketKind::WeaponArm,
        ];
        for kind in all_kinds {
            for sock in all_sockets {
                let a = enemy_socket_anchor(kind, sock);
                assert!(!a.bone_name.is_empty());
                assert!(a.outward_normal.is_finite());
                assert!((a.outward_normal.length() - 1.0).abs() < 1e-3);
                assert!(a.surface_radius > 0.0);
                assert!(sock.node_name().starts_with("SOCKET_"));
            }
        }
    }

    #[test]
    fn staged_execution_slots_cover_all_14_manifest_pairs() {
        let pairs = [
            (EnemyKind::Swarmer, ExecutionVariantId::FrontJawRip, 0usize, 0u8),
            (EnemyKind::Swarmer, ExecutionVariantId::RearSpineSnap, 1, 1),
            (EnemyKind::Brute, ExecutionVariantId::BruteFrontCoreExcision, 2, 0),
            (EnemyKind::VolatileOrb, ExecutionVariantId::OrbCoreShove, 3, 0),
            (EnemyKind::Stalker, ExecutionVariantId::StalkerFrontRip, 4, 0),
            (EnemyKind::Shieldbearer, ExecutionVariantId::ShieldbearerFrontBreach, 5, 0),
            (EnemyKind::Bombardier, ExecutionVariantId::MortarFrontTurretCrush, 6, 0),
            (EnemyKind::SiphonWeaver, ExecutionVariantId::SiphonAirborneCoreRip, 7, 0),
            (EnemyKind::Splitter, ExecutionVariantId::SplitterFrontShellCrack, 8, 0),
            (EnemyKind::Phaser, ExecutionVariantId::PhaserFrontVisorShatter, 9, 0),
            (EnemyKind::IronWarden, ExecutionVariantId::BossFrontCoreExecution, 10, 0),
            (EnemyKind::RicochetOverlord, ExecutionVariantId::BossAirborneExecution, 11, 0),
            (EnemyKind::CryoArchon, ExecutionVariantId::BossAirborneExecution, 12, 0),
            (EnemyKind::ApexColossus, ExecutionVariantId::BossFrontCoreExecution, 13, 0),
        ];
        for (kind, variant, expected_idx, expected_slot) in pairs {
            let (idx, slot, name) = staged_execution_slot(kind, variant)
                .unwrap_or_else(|| panic!("Missing staged slot for {kind:?}/{variant:?}"));
            assert_eq!(idx, expected_idx);
            assert_eq!(slot, expected_slot);
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn all_glory_kill_ecs_systems_initialize_without_b0001_conflicts() {
        let mut world = World::new();
        bevy::ecs::system::IntoSystem::into_system(drive_glory_kill_execution).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(cache_enemy_skeletons).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(cache_viewmodel_arm_rig).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(sync_glory_kill_animations_and_hitstop).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(sync_viewmodel_camera_fov).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(update_glory_kill_ragdolls).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(apply_glory_kill_enemy_bone_reactions).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(apply_glory_kill_hand_ik).initialize(&mut world);
        bevy::ecs::system::IntoSystem::into_system(draw_glory_kill_debug_gizmos).initialize(&mut world);
    }
}
