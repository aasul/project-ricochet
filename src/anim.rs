use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Priority tiers for animation state machine transitions & interruption rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Reflect)]
pub enum AnimPriority {
    #[default]
    Locomotion = 0,
    Turn = 1,
    Flinch = 2,
    Action = 3,
    Stagger = 4,
    Special = 5,
    Execution = 6,
    Death = 7,
}

/// Named animation event marker evaluated via threshold crossing `(prev_time, curr_time]`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimEventMarker {
    GroundContact,
    Impact,
    ImpactLeft,
    ImpactRight,
    Parry,
    Launch,
    Release,
    Activate,
    RagdollHandoff,
}

/// Cursor tracking clip playback time so threshold-crossing events fire exactly once even
/// across variable frame steps and pause cleanly during hit-stop.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimEventCursor {
    pub prev_time: f32,
    pub curr_time: f32,
    pub generation: u32,
}

impl AnimEventCursor {
    pub fn reset(&mut self) {
        self.prev_time = -0.001;
        self.curr_time = -0.0005;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn advance(&mut self, dt: f32, paused: bool) {
        if paused || dt <= 0.0 {
            self.prev_time = self.curr_time;
            return;
        }
        if self.curr_time < 0.0 {
            self.prev_time = -0.0005;
            self.curr_time = dt;
        } else {
            self.prev_time = self.curr_time;
            self.curr_time += dt;
        }
    }

    /// Returns `true` on the single step where playback crosses `event_time`.
    #[allow(dead_code)]
    pub fn crossed(&self, event_time: f32) -> bool {
        self.prev_time < event_time && self.curr_time >= event_time
    }
}

/// Computes velocity-matched locomotion playback speed using the manifest's authored
/// `reference_speed_mps`, clamped to natural visual limits to eliminate foot-sliding.
#[inline]
pub fn locomotion_playback_speed(
    actual_speed_mps: f32,
    reference_speed_mps: f32,
    min_rate: f32,
    max_rate: f32,
) -> f32 {
    if reference_speed_mps <= 0.05 || !actual_speed_mps.is_finite() {
        return 1.0;
    }
    // Authored reference speeds in the manifest reflect stride-cycle displacement at rest scale;
    // scale smoothly with actual world speed while staying crisp and readable.
    let raw = actual_speed_mps / (reference_speed_mps * 4.2).max(1.0);
    raw.clamp(min_rate, max_rate)
}

/// Normalizes an angle difference to `[-PI, PI]`.
#[inline]
pub fn wrap_angle_delta(delta: f32) -> f32 {
    let mut d = (delta + PI).rem_euclid(TAU) - PI;
    if d < -PI {
        d += TAU;
    }
    d
}

/// Smoothly rotates `current_yaw` toward `target_yaw` at up to `max_turn_rate_rad_s`,
/// returning `(new_yaw, angular_velocity_rad_s)` so turn animations (`rc_turn_l`/`rc_turn_r`)
/// trigger cleanly without instantaneous 180-degree snaps.
#[inline]
pub fn smooth_yaw_toward(
    current_yaw: f32,
    target_yaw: f32,
    max_turn_rate_rad_s: f32,
    dt: f32,
) -> (f32, f32) {
    if dt <= 1e-5 {
        return (current_yaw, 0.0);
    }
    let delta = wrap_angle_delta(target_yaw - current_yaw);
    let max_step = max_turn_rate_rad_s * dt;
    let step = delta.clamp(-max_step, max_step);
    let new_yaw = current_yaw + step;
    (new_yaw, step / dt)
}

/// Extracts yaw angle in radians from a rotation quaternion (assuming game `-Z` forward, `+Y` up).
#[inline]
pub fn yaw_from_quat(rot: Quat) -> f32 {
    let fwd = rot * Vec3::NEG_Z;
    (-fwd.x).atan2(-fwd.z)
}

/// Tracks active first-person viewmodel animation state, priority, combo chain, and footsteps.
#[derive(Component, Debug)]
pub struct PlayerAnimMachine {
    pub active_priority: AnimPriority,
    pub action_timer: f32,
    pub combo_count: u8,
    pub combo_window: f32,
    pub was_grapple_active: bool,
    pub was_grounded: bool,
    pub last_damage_flash: f32,
    pub footstep_phase: f32,
    pub trigger_gen: u32,
    pub last_played_gen: u32,
    pub cursor: AnimEventCursor,
}

impl Default for PlayerAnimMachine {
    fn default() -> Self {
        Self {
            active_priority: AnimPriority::Locomotion,
            action_timer: 0.0,
            combo_count: 0,
            combo_window: 0.0,
            was_grapple_active: false,
            was_grounded: true,
            last_damage_flash: 0.0,
            footstep_phase: 0.0,
            trigger_gen: 0,
            last_played_gen: 0,
            cursor: AnimEventCursor::default(),
        }
    }
}

/// Tracks per-enemy animation smoothing, directional hit reactions, attack recovery,
/// turn detection, and non-looping clip replay generations.
#[derive(Component, Debug)]
pub struct EnemyAnimController {
    pub current_yaw: f32,
    pub yaw_initialized: bool,
    pub angular_vel: f32,
    pub hit_react_timer: f32,
    pub hit_react_dir: HitReactionDir,
    pub attack_recover_timer: f32,
    pub replay_gen: u32,
    pub last_played_gen: u32,
    pub throttle_accum: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum HitReactionDir {
    #[default]
    Front,
    Back,
    Left,
    Right,
}

impl Default for EnemyAnimController {
    fn default() -> Self {
        Self {
            current_yaw: 0.0,
            yaw_initialized: false,
            angular_vel: 0.0,
            hit_react_timer: 0.0,
            hit_react_dir: HitReactionDir::Front,
            attack_recover_timer: 0.0,
            replay_gen: 0,
            last_played_gen: 0,
            throttle_accum: 0.0,
        }
    }
}

impl EnemyAnimController {
    pub fn trigger_hit_reaction(&mut self, incoming_dir: Vec3, enemy_forward: Vec3, duration: f32) {
        let fwd = Vec3::new(enemy_forward.x, 0.0, enemy_forward.z).normalize_or_zero();
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        let inc = Vec3::new(incoming_dir.x, 0.0, incoming_dir.z).normalize_or_zero();
        let f_dot = fwd.dot(inc);
        let r_dot = right.dot(inc);
        self.hit_react_dir = if f_dot.abs() >= r_dot.abs() {
            // incoming_dir is travel direction of the blow; hitting from front means inc points opposite fwd
            if f_dot < 0.0 {
                HitReactionDir::Front
            } else {
                HitReactionDir::Back
            }
        } else if r_dot > 0.0 {
            HitReactionDir::Left
        } else {
            HitReactionDir::Right
        };
        self.hit_react_timer = duration;
        self.replay_gen = self.replay_gen.wrapping_add(1);
    }

    #[allow(dead_code)]
    pub fn bump_replay(&mut self) {
        self.replay_gen = self.replay_gen.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_cursor_crosses_once_and_respects_hitstop() {
        let mut cursor = AnimEventCursor::default();
        cursor.reset();
        cursor.advance(0.10, false);
        assert!(!cursor.crossed(0.166));
        cursor.advance(0.10, true); // hit-stop paused
        assert!(!cursor.crossed(0.166));
        cursor.advance(0.10, false); // crosses 0.166 (0.10 -> 0.20)
        assert!(cursor.crossed(0.166));
        cursor.advance(0.05, false); // 0.20 -> 0.25 must not refire
        assert!(!cursor.crossed(0.166));
    }

    #[test]
    fn smooth_yaw_takes_shortest_arc_across_pi_boundary() {
        let start = PI - 0.1;
        let target = -PI + 0.1;
        let (next, ang_vel) = smooth_yaw_toward(start, target, 10.0, 0.016);
        assert!(ang_vel > 0.0, "must rotate positively across +PI/-PI seam");
        assert!((next - start).abs() <= 0.17);
    }

    #[test]
    fn locomotion_speed_scales_and_clamps_without_nan() {
        let slow = locomotion_playback_speed(0.5, 0.4, 0.65, 2.2);
        let fast = locomotion_playback_speed(22.0, 1.16, 0.65, 2.2);
        let nan_safe = locomotion_playback_speed(f32::NAN, 1.0, 0.65, 2.2);
        assert!(slow >= 0.65 && slow <= 2.2);
        assert!(fast > slow && fast <= 2.2);
        assert_eq!(nan_safe, 1.0);
    }
}
