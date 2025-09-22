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

