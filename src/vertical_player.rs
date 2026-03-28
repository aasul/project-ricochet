use crate::{
    anim::AnimEventCursor,
    arena::ArenaLayout,
    assets::{BoundAnimationPlayer, GameAssets},
    audio::{PlaySfx, SfxKind},
    glory_kill::ActiveGloryKill,
    player::{
        ActionInput, CameraImpulse, EYE_HEIGHT, JUMP_VELOCITY, MOVE_SPEED, Player, PlayerCamera,
        PlayerHealth, PlayerInputBuffer, ViewmodelRig,
    },
    state::{GameLayer, GameState, HitStopState, RunStats, SimSet},
    vertical::{
        FpPkClip, SurfaceHit, VerticalRegistry, construct_palm_frame, crossed_events_with_wrap,
        evaluate_hand_phase, find_best_climb_surface, find_best_ledge, find_best_wall_run_surface,
        project_onto_surface,
    },
    vfx::{HudFeedbackState, StyleFeedAccent},
};
use avian3d::prelude::*;
use bevy::{app::AnimationSystems, prelude::*};
use std::{collections::HashMap, f32::consts::PI, time::Duration};

/// Separate side enum so armed side, wall side, and contact side remain distinct values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum TraversalSide {
    #[default]
    None,
    Left,
    Right,
    Both,
}

/// Active player vertical traversal / parkour mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum ParkourMode {
    #[default]
    None,
    WallClimb,
    PillarClimb,
    Mantle,
    Vault,
    WallRun,
    Slide,
    Recovery,
}

/// Persistent surface-local hand anchor captured on grip.
#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceHandAnchor {
    pub active: bool,
    pub world_point: Vec3,
    pub normal: Vec3,
    pub tangent: Vec3,
    pub wrist_to_contact_m: f32,
    pub finger_curl_rad: f32,
    pub ik_weight: f32,
}

/// Component attached to the Player entity owning all vertical parkour traversal state.
#[derive(Component, Debug)]
pub struct PlayerParkourState {
    pub mode: ParkourMode,
    pub active_clip: Option<FpPkClip>,
    pub clip_speed: f32,
    pub clip_duration: f32,
    pub clip_looping: bool,
    pub clip_cursor: AnimEventCursor,
    pub state_timer: f32,
    pub state_duration: f32,
    pub cooldown: f32,
    /// Separate side tracking as specified in INTEGRATION.md.
    #[allow(dead_code)]
    pub armed_side: TraversalSide,
    pub wall_side: TraversalSide,
    pub contact_side: TraversalSide,
    /// Current surface / ledge / cylinder tracking.
    pub surface_idx: Option<usize>,
    pub surface_normal: Vec3,
    pub surface_tangent: Vec3,
    pub is_cylinder: bool,
    pub cylinder_origin: Vec3,
    pub cylinder_radius: f32,
    pub cylinder_angle: f32,
    pub surface_min_y: f32,
    pub surface_max_y: f32,
    /// Mantle / vault interpolation endpoints.
    pub start_pos: Vec3,
    pub target_pos: Vec3,
    pub lip_pos: Vec3,
    /// Wall run / slide movement direction and speed.
    pub travel_dir: Vec3,
    pub travel_speed: f32,
    /// Camera eye offset (e.g. slide dip) & roll target (e.g. wall run tilt).
    pub camera_eye_offset_y: f32,
    pub camera_roll_rad: f32,
    /// One-shot traversal combat or recovery clip override timer.
    pub combat_clip_override: Option<FpPkClip>,
    pub combat_clip_timer: f32,
    /// Runtime hand anchors & IK weights.
    pub anchor_l: SurfaceHandAnchor,
    pub anchor_r: SurfaceHandAnchor,
    /// True when the articulated contact gauntlets are currently displayed.
    pub contact_gauntlets_active: bool,
    /// Telemetry counters for verification & debugging.
    pub total_climbs: u32,
    pub total_mantles: u32,
    pub total_vaults: u32,
    pub total_wall_runs: u32,
    pub total_slides: u32,
    pub total_events_fired: u32,
    pub last_event_name: String,
    pub was_damaged_flash: f32,
}

impl Default for PlayerParkourState {
    fn default() -> Self {
        Self {
            mode: ParkourMode::None,
            active_clip: None,
            clip_speed: 1.0,
            clip_duration: 0.5,
            clip_looping: false,
            clip_cursor: AnimEventCursor::default(),
            state_timer: 0.0,
            state_duration: 0.0,
            cooldown: 0.0,
            armed_side: TraversalSide::Right,
            wall_side: TraversalSide::None,
            contact_side: TraversalSide::None,
            surface_idx: None,
            surface_normal: Vec3::Z,
            surface_tangent: Vec3::X,
            is_cylinder: false,
            cylinder_origin: Vec3::ZERO,
            cylinder_radius: 0.84,
            cylinder_angle: 0.0,
            surface_min_y: 0.0,
            surface_max_y: 4.0,
            start_pos: Vec3::ZERO,
            target_pos: Vec3::ZERO,
            lip_pos: Vec3::ZERO,
            travel_dir: Vec3::NEG_Z,
            travel_speed: 0.0,
            camera_eye_offset_y: 0.0,
            camera_roll_rad: 0.0,
            combat_clip_override: None,
            combat_clip_timer: 0.0,
            anchor_l: SurfaceHandAnchor::default(),
            anchor_r: SurfaceHandAnchor::default(),
            contact_gauntlets_active: false,
            total_climbs: 0,
            total_mantles: 0,
            total_vaults: 0,
            total_wall_runs: 0,
            total_slides: 0,
            total_events_fired: 0,
            last_event_name: String::new(),
            was_damaged_flash: 0.0,
        }
    }
}

impl PlayerParkourState {
    /// Returns true while parkour owns player capsule velocity & gravity.
    #[inline]
    pub fn owns_movement(&self) -> bool {
        matches!(
            self.mode,
            ParkourMode::WallClimb
                | ParkourMode::PillarClimb
                | ParkourMode::Mantle
                | ParkourMode::Vault
                | ParkourMode::WallRun
                | ParkourMode::Slide
        )
    }

    #[inline]
    pub fn is_climbing(&self) -> bool {
        matches!(self.mode, ParkourMode::WallClimb | ParkourMode::PillarClimb)
    }

    /// Returns true when the articulated contact gauntlets should be visible instead of the
    /// rigid stock gauntlets (only on surface-contact traversal clips, never during combat/GK).
    #[inline]
    pub fn wants_contact_gauntlets(&self) -> bool {
        if self.combat_clip_override.is_some() {
            return false;
        }
        matches!(
            self.mode,
            ParkourMode::WallClimb
                | ParkourMode::PillarClimb
                | ParkourMode::Mantle
                | ParkourMode::Vault
                | ParkourMode::WallRun
        ) && self
            .active_clip
            .map(FpPkClip::is_surface_contact)
            .unwrap_or(false)
    }

    pub fn desired_pk_clip(&self) -> Option<(FpPkClip, f32, bool)> {
        if let Some(c) = self.combat_clip_override {
            return Some((c, 1.12, false));
        }
        self.active_clip
            .map(|c| (c, self.clip_speed, self.clip_looping))
    }

    pub fn set_clip(&mut self, clip: FpPkClip, reg: &VerticalRegistry, speed: f32) {
        if self.active_clip != Some(clip) {
            self.active_clip = Some(clip);
            self.clip_duration = reg.fp_clip_duration(clip);
            self.clip_looping = reg
                .fp_clip(clip)
                .map(|c| c.r#loop)
                .unwrap_or_else(|| clip.is_looping());
            self.clip_cursor.reset();
        }
        self.clip_speed = speed.clamp(0.55, 1.85);
    }

    pub fn trigger_combat_clip(&mut self, clip: FpPkClip, reg: &VerticalRegistry) {
        self.combat_clip_override = Some(clip);
        self.combat_clip_timer = (reg.fp_clip_duration(clip) / 1.12).clamp(0.24, 0.72);
        self.clip_cursor.reset();
        self.clear_contact_anchors();
    }

    pub fn clear_contact_anchors(&mut self) {
        self.anchor_l.active = false;
        self.anchor_l.ik_weight = 0.0;
        self.anchor_r.active = false;
        self.anchor_r.ik_weight = 0.0;
    }

    pub fn interrupt_to_free(&mut self, reg: &VerticalRegistry, play_interrupt: bool) {
        self.mode = if play_interrupt {
            ParkourMode::Recovery
        } else {
            ParkourMode::None
        };
        self.state_timer = 0.0;
        self.state_duration = if play_interrupt { 0.28 } else { 0.0 };
        self.cooldown = 0.22;
        self.surface_idx = None;
        self.wall_side = TraversalSide::None;
        self.contact_side = TraversalSide::None;
        self.clear_contact_anchors();
        if play_interrupt {
            self.set_clip(FpPkClip::TraversalInterrupt, reg, 1.15);
        } else {
            self.active_clip = None;
        }
    }
}

/// Marker component for the traversal-only articulated contact gauntlets sibling entity
/// (`vertical/actors/player_gauntlets_contact.glb`).
#[derive(Component, Debug)]
pub struct ContactViewmodelRig {
    pub current_clip: Option<FpPkClip>,
}

/// Cached arm & articulated finger bones for runtime parkour hand IK.
#[derive(Component, Default, Debug)]
pub struct ParkourRigBoneCache {
    pub shoulder_l: Option<(Entity, Vec3, Quat)>,
    pub elbow_l: Option<(Entity, Vec3, Quat)>,
    pub wrist_l: Option<(Entity, Vec3, Quat)>,
    pub shoulder_r: Option<(Entity, Vec3, Quat)>,
    pub elbow_r: Option<(Entity, Vec3, Quat)>,
    pub wrist_r: Option<(Entity, Vec3, Quat)>,
    pub fingers_l: Vec<(Entity, Quat)>,
    pub fingers_r: Vec<(Entity, Quat)>,
}

pub struct VerticalPlayerPlugin;

impl Plugin for VerticalPlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ParkourMode>()
            .register_type::<TraversalSide>()
            .add_systems(
                FixedUpdate,
                player_parkour_movement
                    .in_set(SimSet::Movement)
                    .before(crate::player::player_movement)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                (
                    cache_parkour_rig_bones,
                    sync_contact_gauntlet_visibility_and_anim,
                    process_parkour_clip_events,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                PostUpdate,
                apply_parkour_runtime_hand_ik
                    .after(AnimationSystems)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

/// Evaluates contextual vertical parkour state transitions & physics ownership in `FixedUpdate`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn player_parkour_movement(
    time: Res<Time>,
    action: Res<ActionInput>,
    mut input_buf: ResMut<PlayerInputBuffer>,
    layout: Res<ArenaLayout>,
    reg: Res<VerticalRegistry>,
    spatial_query: SpatialQuery,
    mut stats: ResMut<RunStats>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    mut cam_impulses: MessageWriter<CameraImpulse>,
    mut player_q: Query<(
        Entity,
        &mut Player,
        &PlayerHealth,
        &mut PlayerParkourState,
        &Position,
        &mut LinearVelocity,
        &mut GravityScale,
    )>,
) {
    let Ok((entity, mut player, hp, mut pk, pos, mut vel, mut gravity)) = player_q.single_mut()
    else {
        return;
    };
    let dt = time.delta_secs();

    if pk.cooldown > 0.0 {
        pk.cooldown = (pk.cooldown - dt).max(0.0);
    }
    if pk.combat_clip_timer > 0.0 {
        pk.combat_clip_timer = (pk.combat_clip_timer - dt).max(0.0);
        if pk.combat_clip_timer <= 0.0 {
            pk.combat_clip_override = None;
        }
    }

    // Immediate clean yield during Glory Kill or Pin-Down
    if player.glory_kill_active || player.pin_active {
        if pk.mode != ParkourMode::None {
            pk.interrupt_to_free(&reg, false);
        }
        pk.camera_eye_offset_y = 0.0;
        pk.camera_roll_rad = 0.0;
        pk.was_damaged_flash = hp.damage_flash;
        return;
    }

    // Combat damage interruption while climbing/hanging breaks contact cleanly with recovery clip
    let fresh_hit = hp.damage_flash > 0.85 && pk.was_damaged_flash <= 0.85;
    pk.was_damaged_flash = hp.damage_flash;
    if fresh_hit && matches!(pk.mode, ParkourMode::WallClimb | ParkourMode::PillarClimb) {
        pk.interrupt_to_free(&reg, true);
        vel.0 = pk.surface_normal * 4.5 + Vec3::Y * 2.0;
        return;
    }

    // Active dash cancels wall-run/climb into traversal-combat dash clip
    if player.is_dashing() {
        if pk.is_climbing() {
            pk.interrupt_to_free(&reg, false);
            pk.trigger_combat_clip(FpPkClip::ClimbToDash, &reg);
        } else if pk.mode == ParkourMode::WallRun {
            pk.interrupt_to_free(&reg, false);
            pk.trigger_combat_clip(FpPkClip::WallRunToDash, &reg);
        } else if pk.mode != ParkourMode::None {
            pk.interrupt_to_free(&reg, false);
        }
        return;
    }

    // Active Meteor Slam cancels climb/wall-run into traversal slam transition
    if player.slam_active {
        if pk.is_climbing() {
            pk.interrupt_to_free(&reg, false);
            pk.trigger_combat_clip(FpPkClip::ClimbToMeteor, &reg);
        } else if pk.mode == ParkourMode::WallRun {
            pk.interrupt_to_free(&reg, false);
            pk.trigger_combat_clip(FpPkClip::WallRunToMeteor, &reg);
        } else if pk.mode != ParkourMode::None {
            pk.interrupt_to_free(&reg, false);
        }
        return;
    }

    // Grapple arrival near a climb surface or ledge auto-transitions into climb or mantle!
    if player.grapple_active {
        if pk.mode == ParkourMode::WallRun {
            pk.interrupt_to_free(&reg, false);
            pk.trigger_combat_clip(FpPkClip::WallRunToGrapple, &reg);
        } else if pk.is_climbing() {
            pk.interrupt_to_free(&reg, false);
            pk.trigger_combat_clip(FpPkClip::GrappleHang, &reg);
        }
        let dist_to_anchor = pos.0.distance(player.grapple_anchor_pos);
        if dist_to_anchor < 2.2 {
            let fwd = player.horizontal_forward();
            if let Some(ledge) = find_best_ledge(&layout.ledges, pos.0, fwd, 2.2) {
                player.grapple_active = false;
                player.grapple_target = None;
                begin_mantle(&mut pk, pos.0, &ledge, FpPkClip::GrappleToMantle, &reg);
                sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.18, 0.45));
                stats.add_style(25.0);
                return;
            } else if let Some(hit) = find_best_climb_surface(&layout.climb_surfaces, pos.0, fwd, 1.9)
            {
                player.grapple_active = false;
                player.grapple_target = None;
                begin_climb(&mut pk, pos.0, &hit, true, &reg);
                pk.set_clip(FpPkClip::GrappleToClimb, &reg, 1.0);
                sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.15, 0.42));
                return;
            }
        }
        return;
    }

    let fwd = player.horizontal_forward();
    let right = player.horizontal_right();
    let horiz_speed = Vec2::new(vel.x, vel.z).length();
    let filter = SpatialQueryFilter::from_excluded_entities([entity]).with_mask(GameLayer::Arena);

    // -------------------------------------------------------------------------
    // 1. UPDATE ACTIVE PARKOUR STATES
    // -------------------------------------------------------------------------
    match pk.mode {
        ParkourMode::Recovery => {
            pk.state_timer += dt;
            pk.camera_eye_offset_y *= (1.0 - dt * 12.0).max(0.0);
            pk.camera_roll_rad *= (1.0 - dt * 12.0).max(0.0);
            if pk.state_timer >= pk.state_duration {
                pk.mode = ParkourMode::None;
                pk.active_clip = None;
            }
            return;
        }
        ParkourMode::Mantle | ParkourMode::Vault => {
            gravity.0 = 0.0;
            player.grounded = false;
            pk.state_timer += dt;
            let raw_t = (pk.state_timer / pk.state_duration.max(0.18)).clamp(0.0, 1.0);
            // Smoothstep curve: hands plant first (0..0.30), body lifts over lip (0.30..0.75), lands cleanly (0.75..1.0)
            let smooth = raw_t * raw_t * (3.0 - 2.0 * raw_t);
            let new_pos = if pk.mode == ParkourMode::Mantle {
                if raw_t < 0.45 {
                    let u = (raw_t / 0.45).clamp(0.0, 1.0);
                    let lift_target = Vec3::new(
                        pk.start_pos.x.lerp(pk.lip_pos.x, 0.35),
                        pk.start_pos.y.lerp(pk.target_pos.y + 0.12, u * u * (3.0 - 2.0 * u)),
                        pk.start_pos.z.lerp(pk.lip_pos.z, 0.35),
                    );
                    pk.start_pos.lerp(lift_target, u)
                } else {
                    let u = ((raw_t - 0.45) / 0.55).clamp(0.0, 1.0);
                    let mid = Vec3::new(
                        pk.start_pos.x.lerp(pk.lip_pos.x, 0.35),
                        pk.target_pos.y + 0.12,
                        pk.start_pos.z.lerp(pk.lip_pos.z, 0.35),
                    );
                    mid.lerp(pk.target_pos, u * u * (3.0 - 2.0 * u))
                }
            } else {
                // Vault: smooth ballistic arc clearing obstacle height
                let arc_y = (raw_t * PI).sin() * 0.55;
                pk.start_pos.lerp(pk.target_pos, smooth) + Vec3::Y * arc_y
            };
            vel.0 = ((new_pos - pos.0) / dt.max(0.001)).clamp_length_max(32.0);
            pk.camera_eye_offset_y = -0.14 * (raw_t * PI).sin();
            pk.camera_roll_rad *= (1.0 - dt * 10.0).max(0.0);

            let lip_pos = pk.lip_pos;
            let s_norm = pk.surface_normal;
            let s_tan = pk.surface_tangent;
            update_hand_anchors_from_surface(&mut pk, lip_pos, s_norm, s_tan);

            if raw_t >= 1.0 {
                let was_vault = pk.mode == ParkourMode::Vault;
                let exit_speed = pk.travel_speed.clamp(7.0, MOVE_SPEED * 1.15);
                let exit_dir = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
                vel.0 = exit_dir * exit_speed + Vec3::Y * if was_vault { 2.2 } else { 0.4 };
                pk.mode = ParkourMode::None;
                pk.cooldown = 0.22;
                pk.clear_contact_anchors();
                pk.set_clip(
                    if was_vault {
                        FpPkClip::VaultToLand
                    } else {
                        FpPkClip::LandToSprint
                    },
                    &reg,
                    1.0,
                );
                pk.mode = ParkourMode::Recovery;
                pk.state_timer = 0.0;
                pk.state_duration = 0.22;
                sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.06, 0.36));
            }
            return;
        }
        ParkourMode::WallClimb | ParkourMode::PillarClimb => {
            gravity.0 = 0.0;
            player.grounded = false;
            player.coyote_timer = 0.0;
            pk.state_timer += dt;

            // Jump/Launch off surface (Space) or Crouch/Slam drop (Ctrl)
            if input_buf.slam_pressed {
                input_buf.slam_pressed = false;
                pk.interrupt_to_free(&reg, false);
                pk.trigger_combat_clip(FpPkClip::ClimbToMeteor, &reg);
                player.slam_active = true;
                player.slam_start_y = pos.0.y;
                vel.0 = pk.surface_normal * 6.0 - Vec3::Y * 22.0;
                return;
            }
            if player.jump_buffer_timer > 0.0 {
                player.jump_buffer_timer = 0.0;
                // If near the top of the climbable surface, top-out onto the ledge!
                let near_top = pos.0.y >= pk.surface_max_y - 1.15;
                if near_top
                    && let Some(ledge) = find_best_ledge(&layout.ledges, pos.0, -pk.surface_normal, 2.4)
                {
                    let clip = if pk.mode == ParkourMode::PillarClimb {
                        FpPkClip::PillarTopOut
                    } else {
                        FpPkClip::HangToMantle
                    };
                    begin_mantle(&mut pk, pos.0, &ledge, clip, &reg);
                    sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.14, 0.42));
                    stats.add_style(20.0);
                    return;
                }
                // Otherwise launch away from the wall / pillar!
                let away = (pk.surface_normal * 0.78 + fwd * 0.52).normalize_or_zero();
                let is_pillar = pk.mode == ParkourMode::PillarClimb;
                pk.interrupt_to_free(&reg, false);
                pk.mode = ParkourMode::Recovery;
                pk.state_timer = 0.0;
                pk.state_duration = 0.30;
                pk.set_clip(
                    if is_pillar {
                        FpPkClip::PillarLaunch
                    } else if action.move_axis.y < -0.2 {
                        FpPkClip::WallJumpBackward
                    } else {
                        FpPkClip::JumpAway
                    },
                    &reg,
                    1.05,
                );
                vel.x = away.x * 16.5;
                vel.z = away.z * 16.5;
                vel.y = JUMP_VELOCITY * 1.18;
                sfx.write(PlaySfx::pitched(SfxKind::JumpPad, 1.25, 0.55));
                cam_impulses.write(CameraImpulse {
                    recoil_pitch: 0.04,
                    recoil_roll: 0.0,
                    landing_dip: -0.05,
                    trauma: 0.12,
                });
                stats.add_style(18.0);
                return;
            }

            // Climb motion owned by gameplay, projected onto the surface
            let climb_v = action.move_axis.y * 4.6;
            let climb_h = action.move_axis.x * 3.8;
            let mut next_pos = pos.0;

