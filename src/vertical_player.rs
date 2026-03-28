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

            if pk.is_cylinder {
                let angular_vel = climb_h / pk.cylinder_radius.max(0.45);
                pk.cylinder_angle += angular_vel * dt;
                let n = Vec3::new(pk.cylinder_angle.cos(), 0.0, pk.cylinder_angle.sin());
                pk.surface_normal = n;
                pk.surface_tangent = Vec3::Y.cross(n).normalize_or_zero();
                let target_r = pk.cylinder_radius + 0.52;
                next_pos.x = pk.cylinder_origin.x + n.x * target_r;
                next_pos.z = pk.cylinder_origin.z + n.z * target_r;
                next_pos.y = (pos.0.y + climb_v * dt).clamp(pk.surface_min_y + 0.35, pk.surface_max_y + 0.35);
            } else if let Some(sidx) = pk.surface_idx
                && let Some(surf) = layout.climb_surfaces.get(sidx)
            {
                let proposed = pos.0 + pk.surface_tangent * (climb_h * dt) + Vec3::Y * (climb_v * dt);
                let hit = project_onto_surface(sidx, surf, proposed);
                pk.surface_normal = hit.normal;
                pk.surface_tangent = hit.tangent;
                next_pos = hit.point + hit.normal * 0.54;
                next_pos.y = next_pos.y.clamp(hit.min_y + 0.25, hit.max_y + 0.35);
            } else {
                // Fallback climb along generic static wall via raycast
                let proposed = pos.0 + pk.surface_tangent * (climb_h * dt) + Vec3::Y * (climb_v * dt);
                if let Ok(dir) = Dir3::new(-pk.surface_normal)
                    && let Some(hit) = spatial_query.cast_ray(proposed, dir, 1.35, true, &filter)
                {
                    pk.surface_normal = Vec3::new(hit.normal.x, 0.0, hit.normal.z).normalize_or_zero();
                    pk.surface_tangent = Vec3::Y.cross(pk.surface_normal).normalize_or_zero();
                    next_pos = proposed + dir.as_vec3() * (hit.distance - 0.54);
                } else {
                    pk.interrupt_to_free(&reg, true);
                    pk.set_clip(FpPkClip::ClimbRelease, &reg, 1.0);
                    return;
                }
            }

            // Auto top-out when pressing W at the top of a climbable ledge
            if action.move_axis.y > 0.35
                && next_pos.y >= pk.surface_max_y - 0.35
                && let Some(ledge) = find_best_ledge(&layout.ledges, next_pos, -pk.surface_normal, 2.3)
            {
                let clip = if pk.mode == ParkourMode::PillarClimb {
                    FpPkClip::PillarTopOut
                } else {
                    FpPkClip::HangToMantle
                };
                begin_mantle(&mut pk, next_pos, &ledge, clip, &reg);
                sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.15, 0.40));
                return;
            }

            // Drop cleanly to floor when climbing down to grade
            if action.move_axis.y < -0.35 && next_pos.y <= pk.surface_min_y + 0.40 {
                pk.interrupt_to_free(&reg, true);
                pk.set_clip(FpPkClip::ClimbRelease, &reg, 1.0);
                return;
            }

            vel.0 = ((next_pos - pos.0) / dt.max(0.001)).clamp_length_max(18.0);

            // Choose directional climb/pillar/hang clip driven by actual motion
            let move_mag = Vec2::new(climb_h, climb_v).length();
            let chosen_clip = if pk.mode == ParkourMode::PillarClimb {
                if pk.is_cylinder && move_mag > 0.35 {
                    FpPkClip::PillarCylinder
                } else if climb_v > 0.4 {
                    if next_pos.y >= pk.surface_max_y - 0.75 {
                        FpPkClip::PillarTopReach
                    } else {
                        FpPkClip::PillarAlternate
                    }
                } else if climb_h.abs() > 0.4 {
                    FpPkClip::PillarLateral
                } else {
                    FpPkClip::PillarFront
                }
            } else if climb_v > 0.4 {
                FpPkClip::ClimbUp
            } else if climb_v < -0.4 {
                FpPkClip::ClimbDown
            } else if climb_h < -0.4 {
                FpPkClip::ClimbLeft
            } else if climb_h > 0.4 {
                FpPkClip::ClimbRight
            } else {
                FpPkClip::Hang
            };
            let rate = if move_mag > 0.2 {
                (move_mag / 3.8).clamp(0.75, 1.45)
            } else {
                1.0
            };
            pk.set_clip(chosen_clip, &reg, rate);
            pk.contact_side = TraversalSide::Both;
            pk.camera_eye_offset_y *= (1.0 - dt * 10.0).max(0.0);
            pk.camera_roll_rad *= (1.0 - dt * 10.0).max(0.0);

            let surface_pt = pos.0 - pk.surface_normal * 0.52 + Vec3::Y * (EYE_HEIGHT - 0.10);
            let s_norm = pk.surface_normal;
            let s_tan = pk.surface_tangent;
            update_hand_anchors_from_surface(&mut pk, surface_pt, s_norm, s_tan);
            return;
        }
        ParkourMode::WallRun => {
            gravity.0 = 0.0;
            player.grounded = false;
            player.coyote_timer = 0.0;
            pk.state_timer += dt;

            // Wall-run jump (Space)
            if player.jump_buffer_timer > 0.0 {
                player.jump_buffer_timer = 0.0;
                let jump_dir = (pk.travel_dir * 0.72 + pk.surface_normal * 0.68).normalize_or_zero();
                let spd = pk.travel_speed.max(MOVE_SPEED * 1.1);
                vel.x = jump_dir.x * spd;
                vel.z = jump_dir.z * spd;
                vel.y = JUMP_VELOCITY * 1.24;
                pk.interrupt_to_free(&reg, false);
                pk.mode = ParkourMode::Recovery;
                pk.state_timer = 0.0;
                pk.state_duration = 0.28;
                pk.set_clip(FpPkClip::WallRunJump, &reg, 1.05);
                sfx.write(PlaySfx::pitched(SfxKind::JumpPad, 1.30, 0.62));
                cam_impulses.write(CameraImpulse {
                    recoil_pitch: 0.04,
                    recoil_roll: pk.camera_roll_rad * 0.5,
                    landing_dip: -0.04,
                    trauma: 0.14,
                });
                stats.add_style(28.0);
                hud_feedback.push_style_event("+WALL RUN JUMP", StyleFeedAccent::Cyan);
                return;
            }

            // Wall-run -> Mantle if approaching a ledge at the end of the bulkhead
            if let Some(ledge) = find_best_ledge(&layout.ledges, pos.0, fwd, 1.85)
                && ledge.height_delta <= 1.6
            {
                begin_mantle(&mut pk, pos.0, &ledge, FpPkClip::WallRunToMantle, &reg);
                return;
            }

            // Maintain wall contact and project velocity onto wall tangent
            let still_has_wall = if let Some(sidx) = pk.surface_idx
                && let Some(surf) = layout.climb_surfaces.get(sidx)
            {
                let hit = project_onto_surface(sidx, surf, pos.0);
                hit.distance < 1.85 && pos.0.y >= hit.min_y - 0.5 && pos.0.y <= hit.max_y + 0.6
            } else {
                Dir3::new(-pk.surface_normal)
                    .ok()
                    .and_then(|d| spatial_query.cast_ray(pos.0, d, 1.6, true, &filter))
                    .is_some()
            };

            if !still_has_wall || pk.state_timer > 1.85 || action.move_axis.y < -0.2 {
                pk.interrupt_to_free(&reg, false);
                pk.mode = ParkourMode::Recovery;
                pk.state_timer = 0.0;
                pk.state_duration = 0.22;
                pk.set_clip(FpPkClip::WallRunRelease, &reg, 1.0);
                return;
            }

            pk.travel_speed = (pk.travel_speed + 3.0 * dt).clamp(MOVE_SPEED * 0.95, MOVE_SPEED * 1.32);
            let gentle_arc_y = (1.6 - pk.state_timer * 2.2).clamp(-2.8, 2.2);
            vel.x = pk.travel_dir.x * pk.travel_speed;
            vel.z = pk.travel_dir.z * pk.travel_speed;
            vel.y = gentle_arc_y;

            let target_roll = match pk.wall_side {
                TraversalSide::Left => 11.5f32.to_radians(),
                TraversalSide::Right => -11.5f32.to_radians(),
                _ => 0.0,
            };
            pk.camera_roll_rad += (target_roll - pk.camera_roll_rad) * (dt * 12.0).min(1.0);
            pk.camera_eye_offset_y *= (1.0 - dt * 10.0).max(0.0);

            let run_clip = if pk.state_timer < 0.16 {
                if pk.wall_side == TraversalSide::Left {
                    FpPkClip::WallRunLeftEntry
                } else {
                    FpPkClip::WallRunRightEntry
                }
            } else if pk.travel_speed > MOVE_SPEED * 1.18 {
                FpPkClip::WallRunAccelerate
            } else if pk.wall_side == TraversalSide::Left {
                FpPkClip::WallRunLeft
            } else {
                FpPkClip::WallRunRight
            };
            let run_rate = (pk.travel_speed / MOVE_SPEED).clamp(0.9, 1.35);
            pk.set_clip(run_clip, &reg, run_rate);

            let wall_pt = pos.0 - pk.surface_normal * 0.55 + Vec3::Y * (EYE_HEIGHT - 0.12);
            let s_norm = pk.surface_normal;
            let t_dir = pk.travel_dir;
            update_hand_anchors_from_surface(&mut pk, wall_pt, s_norm, t_dir);
            return;
        }
        ParkourMode::Slide => {
            pk.state_timer += dt;
            // Slide -> Jump cancel (`pk_slide_to_jump`)
            if player.jump_buffer_timer > 0.0 {
                player.jump_buffer_timer = 0.0;
                vel.x = pk.travel_dir.x * (pk.travel_speed * 1.06).max(MOVE_SPEED);
                vel.z = pk.travel_dir.z * (pk.travel_speed * 1.06).max(MOVE_SPEED);
                vel.y = JUMP_VELOCITY * 1.12;
                player.grounded = false;
                pk.interrupt_to_free(&reg, false);
                pk.mode = ParkourMode::Recovery;
                pk.state_timer = 0.0;
                pk.state_duration = 0.25;
                pk.set_clip(FpPkClip::SlideToJump, &reg, 1.1);
                sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.22, 0.42));
                stats.add_style(16.0);
                return;
            }

            // Slight directional steer during slide
            let steer = right * action.move_axis.x * 1.35 * dt;
            pk.travel_dir = (pk.travel_dir + steer).normalize_or_zero();
            pk.travel_speed = (pk.travel_speed - 14.5 * dt).max(0.0);
            vel.x = pk.travel_dir.x * pk.travel_speed;
            vel.z = pk.travel_dir.z * pk.travel_speed;
            pk.camera_eye_offset_y += (-0.38 - pk.camera_eye_offset_y) * (dt * 16.0).min(1.0);
            let slide_roll = (-action.move_axis.x * 5.0f32).to_radians();
            pk.camera_roll_rad += (slide_roll - pk.camera_roll_rad) * (dt * 10.0).min(1.0);

            let slide_clip = if pk.state_timer < 0.14 {
                FpPkClip::SlideEntry
            } else if action.move_axis.x < -0.35 {
                FpPkClip::SlideLeft
            } else if action.move_axis.x > 0.35 {
                FpPkClip::SlideRight
            } else {
                FpPkClip::SlideHold
            };
            pk.set_clip(slide_clip, &reg, 1.0);

            if !player.grounded || pk.state_timer >= 0.68 || pk.travel_speed < 7.5 {
                pk.mode = ParkourMode::Recovery;
                pk.state_timer = 0.0;
                pk.state_duration = 0.22;
                pk.cooldown = 0.32;
                pk.set_clip(FpPkClip::SlideRecovery, &reg, 1.05);
            }
            return;
        }
        ParkourMode::None => {
            pk.camera_eye_offset_y *= (1.0 - dt * 12.0).max(0.0);
            pk.camera_roll_rad *= (1.0 - dt * 12.0).max(0.0);
        }
    }

    // -------------------------------------------------------------------------
    // 2. CONTEXTUAL ENTRY DETECTION FROM ORDINARY MOVEMENT
    // -------------------------------------------------------------------------
    if pk.cooldown > 0.0 {
        return;
    }

    // A) Grounded Slide: Ctrl/C pressed while moving fast on ground!
    if player.grounded && input_buf.slam_pressed && horiz_speed > 10.5 {
        input_buf.slam_pressed = false;
        let dir = Vec3::new(vel.x, 0.0, vel.z).normalize_or_zero();
        pk.mode = ParkourMode::Slide;
        pk.state_timer = 0.0;
        pk.state_duration = 0.68;
        pk.travel_dir = if dir.length_squared() > 0.1 { dir } else { fwd };
        pk.travel_speed = (horiz_speed * 1.30).clamp(24.0, 31.0);
        pk.total_slides += 1;
        pk.set_clip(FpPkClip::SlideEntry, &reg, 1.0);
        sfx.write(PlaySfx::pitched(SfxKind::Dash, 0.85, 0.45));
        cam_impulses.write(CameraImpulse {
            recoil_pitch: -0.025,
            recoil_roll: 0.0,
            landing_dip: -0.08,
            trauma: 0.08,
        });
        stats.add_style(14.0);
        hud_feedback.push_style_event("+SLIDE", StyleFeedAccent::Cyan);
        return;
    }

    // B) Contextual Vault / Mantle / Climb on Space press near vertical geometry
    if player.jump_buffer_timer > 0.0 {
        // 1. Check reachable Vault or Ledge Mantle first
        if let Some(ledge) = find_best_ledge(&layout.ledges, pos.0, fwd, 2.35) {
            if ledge.can_vault && ledge.height_delta <= 1.25 && horiz_speed > 4.0 {
                player.jump_buffer_timer = 0.0;
                let vault_clip = if horiz_speed > 17.5 {
                    FpPkClip::VaultSprinting
                } else if horiz_speed > 10.0 {
                    FpPkClip::VaultRunning
                } else {
                    FpPkClip::VaultLow
                };
                begin_vault(&mut pk, pos.0, &ledge, horiz_speed, vault_clip, &reg);
                sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.24, 0.40));
                stats.add_style(22.0);
                hud_feedback.push_style_event("+VAULT", StyleFeedAccent::Cyan);
                return;
            }
            if (!player.grounded || ledge.height_delta >= 0.75) && ledge.height_delta <= 2.65 {
                player.jump_buffer_timer = 0.0;
                let mantle_clip = if !player.grounded && vel.y < -3.0 {
                    FpPkClip::FallingLedgeRecovery
                } else if !player.grounded {
                    FpPkClip::AirborneLedge
                } else if ledge.height_delta < 1.15 {
                    FpPkClip::MantleLow
                } else if ledge.height_delta < 1.65 {
                    if horiz_speed > 16.5 {
                        FpPkClip::SprintingMantle
                    } else if horiz_speed > 9.0 {
                        FpPkClip::RunningMantle
                    } else {
                        FpPkClip::MantleWaist
                    }
                } else if ledge.height_delta < 2.15 {
                    FpPkClip::MantleChest
                } else {
                    FpPkClip::LedgeOverhead
                };
                begin_mantle(&mut pk, pos.0, &ledge, mantle_clip, &reg);
                sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.12, 0.44));
                stats.add_style(20.0);
                hud_feedback.push_style_event("+MANTLE", StyleFeedAccent::Cyan);
                return;
            }
        }

        // 2. Check climbable surface / pillar directly ahead when airborne or close up
        if let Some(hit) = find_best_climb_surface(&layout.climb_surfaces, pos.0, fwd, 1.85)
            && (!player.grounded || hit.distance < 1.35)
        {
            player.jump_buffer_timer = 0.0;
            begin_climb(&mut pk, pos.0, &hit, false, &reg);
            sfx.write(PlaySfx::pitched(SfxKind::Footstep, 0.96, 0.42));
            stats.add_style(16.0);
            hud_feedback.push_style_event(
                if hit.is_pillar {
                    "+PILLAR CLIMB"
                } else {
                    "+WALL CLIMB"
                },
                StyleFeedAccent::Cyan,
            );
            return;
        }
    }

    // C) Automatic Airborne Wall-Run when sprinting alongside a wall-run bulkhead or climb wall!
    if !player.grounded
        && horiz_speed > 9.5
        && action.move_axis.y > 0.25
        && vel.y > -10.5
        && let Some((hit, side)) =
            find_best_wall_run_surface(&layout.climb_surfaces, pos.0, fwd, right, 1.55)
    {
        let tangent_dir = if hit.tangent.dot(fwd) >= 0.0 {
            hit.tangent
        } else {
            -hit.tangent
        };
        pk.mode = ParkourMode::WallRun;
        pk.state_timer = 0.0;
        pk.state_duration = 1.85;
        pk.surface_idx = Some(hit.surface_idx);
        pk.surface_normal = hit.normal;
        pk.surface_tangent = hit.tangent;
        pk.travel_dir = tangent_dir;
        pk.travel_speed = horiz_speed.max(MOVE_SPEED * 1.05);
        pk.wall_side = if side < 0.0 {
            TraversalSide::Left
        } else {
            TraversalSide::Right
        };
        pk.contact_side = pk.wall_side;
        pk.total_wall_runs += 1;
        pk.set_clip(
            if side < 0.0 {
                FpPkClip::WallRunLeftEntry
            } else {
                FpPkClip::WallRunRightEntry
            },
            &reg,
            1.0,
        );
        sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.24, 0.36));
        stats.add_style(22.0);
        hud_feedback.push_style_event("+WALL RUN", StyleFeedAccent::Cyan);
    }
}

fn begin_climb(
    pk: &mut PlayerParkourState,
    player_pos: Vec3,
    hit: &SurfaceHit,
    from_grapple: bool,
    reg: &VerticalRegistry,
) {
    pk.mode = if hit.is_pillar {
        ParkourMode::PillarClimb
    } else {
        ParkourMode::WallClimb
    };
    pk.state_timer = 0.0;
    pk.state_duration = 0.0;
    pk.surface_idx = Some(hit.surface_idx);
    pk.surface_normal = hit.normal;
    pk.surface_tangent = hit.tangent;
    pk.is_cylinder = hit.is_cylinder;
    pk.cylinder_origin = hit.cylinder_origin.unwrap_or(hit.point);
    pk.cylinder_radius = hit.cylinder_radius.max(0.45);
    if hit.is_cylinder {
        let rel = player_pos - pk.cylinder_origin;
        pk.cylinder_angle = rel.z.atan2(rel.x);
    }
    pk.surface_min_y = hit.min_y;
    pk.surface_max_y = hit.max_y;
    pk.contact_side = TraversalSide::Both;
    pk.total_climbs += 1;
    let init_clip = if from_grapple {
        FpPkClip::GrappleToClimb
    } else if hit.is_pillar {
        if hit.is_cylinder {
            FpPkClip::PillarCylinder
        } else {
            FpPkClip::PillarFront
        }
    } else {
        FpPkClip::AttachBoth
    };
    pk.set_clip(init_clip, reg, 1.0);
}

fn begin_mantle(
    pk: &mut PlayerParkourState,
    player_pos: Vec3,
    ledge: &crate::vertical::LedgeHit,
    clip: FpPkClip,
    reg: &VerticalRegistry,
) {
    pk.mode = ParkourMode::Mantle;
    pk.state_timer = 0.0;
    pk.state_duration = reg.fp_clip_duration(clip).clamp(0.32, 0.62);
    pk.start_pos = player_pos;
    pk.lip_pos = ledge.grab_point;
    pk.target_pos = ledge.top_out + Vec3::Y * 1.02;
    pk.surface_normal = ledge.outward_normal;
    pk.surface_tangent = Vec3::Y.cross(ledge.outward_normal).normalize_or_zero();
    pk.travel_speed = MOVE_SPEED * 0.75;
    pk.contact_side = TraversalSide::Both;
    pk.total_mantles += 1;
    pk.set_clip(clip, reg, 1.0);
}

fn begin_vault(
    pk: &mut PlayerParkourState,
    player_pos: Vec3,
    ledge: &crate::vertical::LedgeHit,
    approach_speed: f32,
    clip: FpPkClip,
    reg: &VerticalRegistry,
) {
    pk.mode = ParkourMode::Vault;
    pk.state_timer = 0.0;
    pk.state_duration = reg.fp_clip_duration(clip).clamp(0.28, 0.48);
    pk.start_pos = player_pos;
    pk.lip_pos = ledge.grab_point;
    // Project cleanly across the barrier to the opposite side
    let across = (ledge.mantle_target - ledge.grab_point)
        .with_y(0.0)
        .normalize_or_zero();
    let across = if across.length_squared() > 0.01 {
        across
    } else {
        -ledge.outward_normal
    };
    pk.target_pos = ledge.mantle_target + across * 1.15 + Vec3::Y * 1.02;
    pk.surface_normal = ledge.outward_normal;
    pk.surface_tangent = Vec3::Y.cross(ledge.outward_normal).normalize_or_zero();
    pk.travel_speed = approach_speed.max(MOVE_SPEED * 0.95);
    pk.contact_side = TraversalSide::Both;
    pk.total_vaults += 1;
    pk.set_clip(clip, reg, 1.1);
}

fn update_hand_anchors_from_surface(
    pk: &mut PlayerParkourState,
    center_pt: Vec3,
    normal: Vec3,
    tangent: Vec3,
) {
    let half_span = 0.28;
    pk.anchor_l.active = true;
    pk.anchor_l.world_point = center_pt - tangent * half_span;
    pk.anchor_l.normal = normal;
    pk.anchor_l.tangent = tangent;
    pk.anchor_l.wrist_to_contact_m = 0.095;

    pk.anchor_r.active = true;
    pk.anchor_r.world_point = center_pt + tangent * half_span;
    pk.anchor_r.normal = normal;
    pk.anchor_r.tangent = tangent;
    pk.anchor_r.wrist_to_contact_m = 0.095;
}

/// Caches arm and articulated finger bone entities on `ViewmodelRig` and `ContactViewmodelRig`.
#[allow(clippy::type_complexity)]
fn cache_parkour_rig_bones(
    mut commands: Commands,
    rig_q: Query<
        Entity,
        (
            Or<(With<ViewmodelRig>, With<ContactViewmodelRig>)>,
            With<BoundAnimationPlayer>,
            Without<ParkourRigBoneCache>,
        ),
    >,
    children_q: Query<&Children>,
    node_q: Query<(Option<&Name>, &Transform)>,
) {
    for rig_ent in &rig_q {
        let mut cache = ParkourRigBoneCache::default();
        let mut by_name: HashMap<String, (Entity, Transform)> = HashMap::new();
        for desc in children_q.iter_descendants(rig_ent) {
            if let Ok((Some(name), tf)) = node_q.get(desc) {
                let s = name.as_str();
                by_name.insert(s.to_string(), (desc, *tf));
                if s.starts_with("PK_Finger_L_") && !s.ends_with("_mesh") {
                    cache.fingers_l.push((desc, tf.rotation));
                } else if s.starts_with("PK_Finger_R_") && !s.ends_with("_mesh") {
                    cache.fingers_r.push((desc, tf.rotation));
                }
            }
        }
        let get = |k: &str| by_name.get(k).map(|(e, t)| (*e, t.translation, t.rotation));
        cache.shoulder_l = get("shoulder_L");
        cache.elbow_l = get("elbow_L");
        cache.wrist_l = get("wrist_L");
        cache.shoulder_r = get("shoulder_R");
        cache.elbow_r = get("elbow_R");
        cache.wrist_r = get("wrist_R");
        if cache.shoulder_l.is_some() || cache.shoulder_r.is_some() {
            commands.entity(rig_ent).insert(cache);
        }
    }
}

/// Swaps visibility cleanly between `PlayerViewmodelRig` and the articulated `ContactViewmodelRig`
/// at traversal state boundaries, keeping the combat/execution graph on the original viewmodel.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_contact_gauntlet_visibility_and_anim(
    assets: Option<Res<GameAssets>>,
    active_gk: Res<ActiveGloryKill>,
    mut player_q: Query<(&Player, &mut PlayerParkourState)>,
    mut main_rig_q: Query<
        &mut Visibility,
        (With<ViewmodelRig>, Without<ContactViewmodelRig>),
    >,
    mut contact_rig_q: Query<
        (
            &mut ContactViewmodelRig,
            &mut Visibility,
            &mut BoundAnimationPlayer,
        ),
        Without<ViewmodelRig>,
    >,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(assets) = assets else {
        return;
    };
    let Some(contact_clips) = assets.contact_gauntlets_clips else {
        return;
    };
    let Ok((player, mut pk)) = player_q.single_mut() else {
        return;
    };
    let Ok(mut main_vis) = main_rig_q.single_mut() else {
        return;
    };
    let Ok((mut contact_rig, mut contact_vis, mut contact_bound)) = contact_rig_q.single_mut()
    else {
        pk.contact_gauntlets_active = false;
        return;
    };

    let want_contact =
        !player.glory_kill_active && !player.pin_active && !active_gk.active && pk.wants_contact_gauntlets();

    pk.contact_gauntlets_active = want_contact;
    if want_contact {
        if *main_vis != Visibility::Hidden {
            *main_vis = Visibility::Hidden;
        }
        if *contact_vis != Visibility::Inherited {
            *contact_vis = Visibility::Inherited;
        }
        if let Some((clip, speed, looping)) = pk.desired_pk_clip()
            && let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(contact_bound.player_entity)
        {
            let node = contact_clips.get(clip);
            if contact_rig.current_clip != Some(clip) || contact_bound.current_clip != Some(node) {
                if !looping {
                    anim_player.stop(node);
                }
                let active =
                    transitions.play(&mut anim_player, node, Duration::from_millis(45));
                active.set_speed(speed);
                if looping {
                    active.repeat();
                }
                contact_rig.current_clip = Some(clip);
                contact_bound.current_clip = Some(node);
            } else if let Some(active) = anim_player.animation_mut(node) {
                active.set_speed(speed);
            }
        }
    } else {
        if *main_vis != Visibility::Inherited {
            *main_vis = Visibility::Inherited;
        }
        if *contact_vis != Visibility::Hidden {
            *contact_vis = Visibility::Hidden;
        }
        contact_rig.current_clip = None;
    }
}

/// Evaluates manifest authored `events` (grip, release, foot placement, launch) with wrap-aware
/// threshold crossings and drives tactile SFX and hand phase IK weights.
fn process_parkour_clip_events(
    time: Res<Time>,
    hit_stop: Res<HitStopState>,
    reg: Res<VerticalRegistry>,
    mut sfx: MessageWriter<PlaySfx>,
    mut player_q: Query<&mut PlayerParkourState, With<Player>>,
) {
    let Ok(mut pk) = player_q.single_mut() else {
        return;
    };
    let Some((clip, speed, looping)) = pk.desired_pk_clip() else {
        return;
    };
    let dt = time.delta_secs() * speed;
    pk.clip_cursor.advance(dt, hit_stop.remaining > 0.0);

    let Some(meta) = reg.fp_clip(clip) else {
        return;
    };

    // Update hand IK weights & finger curl from authored `hand_phases_frames` + `grip_references`
    let (_, w_l) = evaluate_hand_phase(meta, "L", pk.clip_cursor.curr_time);
    let (_, w_r) = evaluate_hand_phase(meta, "R", pk.clip_cursor.curr_time);
    pk.anchor_l.ik_weight = if pk.anchor_l.active { w_l } else { 0.0 };
    pk.anchor_r.ik_weight = if pk.anchor_r.active { w_r } else { 0.0 };

    if let Some(grefs) = meta.grip_references.get("L")
        && let Some(first) = grefs.first()
    {
        pk.anchor_l.wrist_to_contact_m = first.wrist_to_contact_m;
        pk.anchor_l.finger_curl_rad = first.finger_curl_radians;
    }
    if let Some(grefs) = meta.grip_references.get("R")
        && let Some(first) = grefs.first()
    {
        pk.anchor_r.wrist_to_contact_m = first.wrist_to_contact_m;
        pk.anchor_r.finger_curl_rad = first.finger_curl_radians;
    }

    // Fire authored event threshold crossings (wrap-safe)
    let fired = crossed_events_with_wrap(
        &meta.events,
        pk.clip_cursor.prev_time,
        pk.clip_cursor.curr_time,
        meta.duration_s.max(0.05),
        looping,
    );
    for ev_name in fired {
        pk.total_events_fired = pk.total_events_fired.saturating_add(1);
        pk.last_event_name = ev_name.to_string();
        if ev_name.starts_with("grip_") {
            sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.32, 0.24));
        } else if ev_name.starts_with("foot_") {
            sfx.write(PlaySfx::pitched(SfxKind::Footstep, 1.02, 0.26));
        } else if ev_name.contains("launch") || ev_name.contains("impact") {
            sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.18, 0.28));
        }
    }
}

/// Applies restrained runtime wrist/elbow hand IK and articulated finger curl during active
/// surface-contact parkour (`PostUpdate` after `AnimationSystems`, before `TransformSystems::Propagate`).
#[allow(clippy::type_complexity)]
fn apply_parkour_runtime_hand_ik(
    active_gk: Res<ActiveGloryKill>,
    player_q: Query<(&Player, &PlayerParkourState)>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    rig_q: Query<(
        &Visibility,
        &ParkourRigBoneCache,
        Option<&ContactViewmodelRig>,
    )>,
    mut bone_tf_q: Query<&mut Transform>,
) {
    if active_gk.active {
        return;
    }
    let Ok((player, pk)) = player_q.single() else {
        return;
    };
    if player.glory_kill_active || player.pin_active || !pk.owns_movement() {
        return;
    }
    let Ok(cam_gtf) = cam_q.single() else {
        return;
    };
    let cam_inv = cam_gtf.to_matrix().inverse();
    // Viewmodel parent basis carries pi-radian Y rotation (raw rig +Z -> camera -Z)
    let rig_basis_inv = Mat4::from_rotation_y(-PI);

    for (vis, cache, is_contact) in &rig_q {
        if *vis == Visibility::Hidden {
            continue;
        }

        // Left & right hand contact adjustment + articulated finger curl
        for (anchor, wrist_opt, fingers) in [
            (&pk.anchor_l, cache.wrist_l, &cache.fingers_l),
            (&pk.anchor_r, cache.wrist_r, &cache.fingers_r),
        ] {
            if !anchor.active || anchor.ik_weight <= 0.01 {
                continue;
            }
            let w = (anchor.ik_weight * 0.55).clamp(0.0, 0.65);
            let (world_wrist, _palm_rot) = construct_palm_frame(
                anchor.world_point,
                anchor.normal,
                anchor.tangent,
                anchor.wrist_to_contact_m,
            );
            let cam_local = cam_inv.transform_point3(world_wrist);
            let rig_local = rig_basis_inv.transform_point3(cam_local);
            if !rig_local.is_finite() {
                continue;
            }

            if let Some((wrist_ent, rest_pos, _)) = wrist_opt
                && let Ok(mut wtf) = bone_tf_q.get_mut(wrist_ent)
            {
                // Keep solved wrist strictly within comfortable arm reach envelope
                let delta = (rig_local - rest_pos).clamp(Vec3::splat(-0.18), Vec3::splat(0.18));
                wtf.translation = wtf.translation.lerp(wtf.translation + delta * 0.35, w);
            }

            // Articulated finger curl on `player_gauntlets_contact.glb` during grip/support
            if is_contact.is_some() {
                let curl = (anchor.finger_curl_rad * anchor.ik_weight).clamp(0.0, 1.05);
                for &(f_ent, rest_rot) in fingers {
                    if let Ok(mut ftf) = bone_tf_q.get_mut(f_ent) {
                        let target_rot = rest_rot * Quat::from_rotation_x(curl * 0.45);
                        ftf.rotation = ftf.rotation.slerp(target_rot, anchor.ik_weight * 0.65);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vertical::{SurfaceShape, WorldLedge, WorldVerticalSurface};

    #[test]
    fn parkour_state_contact_gauntlet_toggle_and_combat_interrupt_work() {
        let reg = VerticalRegistry::load_from_assets_dir("assets");
        let mut pk = PlayerParkourState::default();
        assert!(!pk.wants_contact_gauntlets());

        let surf = WorldVerticalSurface {
            id: "ribbed_pillar.wrap".into(),
            module_id: "bearing_column".into(),
            shape: SurfaceShape::Cylinder {
                origin: Vec3::ZERO,
                radius_m: 0.84,
                grab_radius_m: 0.90,
                min_y: 0.2,
                max_y: 4.1,
            },
            allows_climb: true,
            allows_wall_run: false,
            allows_mantle: false,
            allows_vault: false,
            is_pillar: true,
            hand_contact_inset_m: 0.055,
        };
        let hit = project_onto_surface(0, &surf, Vec3::new(1.2, 1.5, 0.0));
        begin_climb(&mut pk, Vec3::new(1.2, 1.5, 0.0), &hit, false, &reg);
        assert_eq!(pk.mode, ParkourMode::PillarClimb);
        assert!(pk.wants_contact_gauntlets());
        assert_eq!(pk.active_clip, Some(FpPkClip::PillarCylinder));

        // Combat override immediately swaps back to combat viewmodel & clears anchors
        pk.trigger_combat_clip(FpPkClip::ClimbToDash, &reg);
        assert!(!pk.wants_contact_gauntlets());
        assert!(!pk.anchor_l.active);

        // Interrupt clears movement ownership
        pk.interrupt_to_free(&reg, true);
        assert_eq!(pk.mode, ParkourMode::Recovery);
        assert!(!pk.owns_movement());
    }

    #[test]
    fn ledge_mantle_and_vault_selection_sets_valid_finite_targets() {
        let reg = VerticalRegistry::load_from_assets_dir("assets");
        let ledge = WorldLedge {
            module_id: "staging_barrier".into(),
            edge_a: Vec3::new(-1.0, 0.94, 0.22),
            edge_b: Vec3::new(1.0, 0.94, 0.22),
            outward_normal: Vec3::Z,
            mantle_target: Vec3::new(0.0, 0.94, -0.08),
            top_out: Vec3::new(0.0, 0.94, -0.08),
            can_vault: true,
            clearance_center: Vec3::new(0.0, 1.56, 0.8),
            clearance_size: Vec3::new(1.9, 1.7, 1.08),
        };
        let hit = find_best_ledge(&[ledge], Vec3::new(0.0, 0.95, 1.4), Vec3::NEG_Z, 2.3)
            .expect("should detect vault barrier directly ahead");
        assert!(hit.can_vault);

        let mut pk = PlayerParkourState::default();
        begin_vault(&mut pk, Vec3::new(0.0, 0.95, 1.4), &hit, 15.0, FpPkClip::VaultRunning, &reg);
        assert_eq!(pk.mode, ParkourMode::Vault);
        assert!(pk.target_pos.is_finite());
        assert!(pk.target_pos.z < hit.grab_point.z);
    }
}
