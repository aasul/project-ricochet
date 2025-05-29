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

