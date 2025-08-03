use crate::{
    anim::{AnimPriority, PlayerAnimMachine},
    arena::{ARENA_HALF_SIZE, ActiveWaveEvent, ArenaLayout, JumpPad},
    assets::{BoundAnimationPlayer, GameAssets, RigAnimationBinding},
    audio::{PlaySfx, SfxKind},
    combat::{ActivePinStruggle, BlastSource, GloryKillKind, PinClipKind, RadialBlastMessage},
    glory_kill::{ActiveGloryKill, choreography_for_variant},
    save::{PlayerRecords, UserSettings},
    state::{
        ArenaEntity, ChallengeId, CharacterId, GameLayer, GameState, GauntletModId, HitStopState,
        RunMutators, RunStats, SimSet,
    },
    upgrades::{ActiveUpgrades, UpgradeId},
    vertical::FpPkClip,
    vertical_player::{ContactViewmodelRig, PlayerParkourState},
    vfx::{HudFeedbackState, ShockwaveStyle, StyleFeedAccent},
};
use avian3d::prelude::*;
use bevy::{
    camera::{ClearColorConfig, Hdr, visibility::RenderLayers},
    input::mouse::AccumulatedMouseMotion,
    pbr::{DistanceFog, FogFalloff},
    post_process::bloom::Bloom,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
    world_serialization::WorldAssetRoot,
};
use std::{f32::consts::PI, time::Duration};

pub const MOVE_SPEED: f32 = 21.0;
pub const GROUND_ACCEL: f32 = 210.0;
pub const AIR_ACCEL: f32 = 115.0;
pub const JUMP_VELOCITY: f32 = 12.2;
pub const COYOTE_TIME: f32 = 0.14;
pub const JUMP_BUFFER_TIME: f32 = 0.14;
pub const DASH_SPEED: f32 = 46.0;
pub const DASH_DURATION: f32 = 0.14;
pub const BASE_DASH_COOLDOWN: f32 = 1.15;
pub const SLAM_DOWN_SPEED: f32 = 48.0;
pub const GRAPPLE_PULL_SPEED: f32 = 52.0;
pub const EYE_HEIGHT: f32 = 0.78;
pub const VIEWMODEL_FOV_DEG: f32 = 72.0;
#[allow(dead_code)]
pub const PLAYER_IFRAMES: f32 = 0.36;

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct Player {
    pub character: CharacterId,
    pub gauntlet_mod: GauntletModId,
    pub yaw: f32,
    pub pitch: f32,
    pub dash_charges: u8,
    pub max_dash_charges: u8,
    pub dash_recharge_timer: f32,
    pub dash_cooldown: f32,
    pub dash_active_timer: f32,
    pub dash_dir: Vec3,
    pub coyote_timer: f32,
    pub jump_buffer_timer: f32,
    pub wall_kick_cooldown: f32,
    pub grounded: bool,
    pub was_grounded: bool,
    pub prev_vertical_speed: f32,
    pub slam_active: bool,
    pub slam_start_y: f32,
    pub grapple_active: bool,
    pub grapple_target: Option<Entity>,
    pub grapple_support: Option<(Entity, u32)>,
    pub grapple_anchor_pos: Vec3,
    pub grapple_timer: f32,
    pub grapple_cooldown: f32,
    pub grapple_cd_mult: f32,
    pub jump_pad_cooldown: f32,
    pub glory_kill_active: bool,
    pub pin_active: bool,
    pub ability_cooldown: f32,
    pub ability_max_cooldown: f32,
    pub blood_frenzy_timer: f32,
    pub fortify_timer: f32,
    pub kinetic_charge_timer: f32,
    pub knockback_mult: f32,
    pub slam_radius_mult: f32,
    pub glory_range_mult: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self::for_character(CharacterId::Vanguard, GauntletModId::Standard)
    }
}

impl Player {
    pub fn for_character(character: CharacterId, gauntlet_mod: GauntletModId) -> Self {
        let dashes = character.base_dash_charges();
        Self {
            character,
            gauntlet_mod,
            yaw: 0.0,
            pitch: 0.0,
            dash_charges: dashes,
            max_dash_charges: dashes,
            dash_recharge_timer: 0.0,
            dash_cooldown: BASE_DASH_COOLDOWN,
            dash_active_timer: 0.0,
            dash_dir: Vec3::ZERO,
            coyote_timer: 0.0,
            jump_buffer_timer: 0.0,
            wall_kick_cooldown: 0.0,
            grounded: false,
            was_grounded: false,
            prev_vertical_speed: 0.0,
            slam_active: false,
            slam_start_y: 0.0,
            grapple_active: false,
            grapple_target: None,
            grapple_support: None,
            grapple_anchor_pos: Vec3::ZERO,
            grapple_timer: 0.0,
            grapple_cooldown: 0.0,
            grapple_cd_mult: character.grapple_cd_mult(),
            jump_pad_cooldown: 0.0,
            glory_kill_active: false,
            pin_active: false,
            ability_cooldown: 0.0,
            ability_max_cooldown: character.ability_cooldown(),
            blood_frenzy_timer: 0.0,
            fortify_timer: 0.0,
            kinetic_charge_timer: 0.0,
            knockback_mult: character.knockback_mult(),
            slam_radius_mult: character.slam_radius_mult(),
            glory_range_mult: character.glory_range_mult(),
        }
    }

    pub fn is_dashing(&self) -> bool {
        self.dash_active_timer > 0.0
    }

    #[inline]
    pub fn horizontal_forward(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }

    #[inline]
    pub fn horizontal_right(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::X
    }
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct PlayerHealth {
    pub current: f32,
    pub max: f32,
    /// Kinetic Armor plating that absorbs a portion of incoming damage before HP.
    pub armor: f32,
    pub max_armor: f32,
    /// Rolling recent combat healing accumulator for diminishing returns against heal loops.
    pub recent_heal_pool: f32,
    /// Internal cooldown for Mirror Plating parry healing/armor procs.
    pub mirror_plating_cd: f32,
    /// Internal cooldown for Crimson Juggernaut dash healing procs.
    pub juggernaut_heal_cd: f32,
    pub invuln_timer: f32,
    pub damage_flash: f32,
    pub heal_flash: f32,
    pub damage_dir_rad: f32,
    pub low_hp_pulse_timer: f32,
}

impl Default for PlayerHealth {
    fn default() -> Self {
        let cfg = crate::balance::PlayerBalance::default();
        Self {
            current: 100.0,
            max: 100.0,
            armor: 0.0,
            max_armor: cfg.max_armor,
            recent_heal_pool: 0.0,
            mirror_plating_cd: 0.0,
            juggernaut_heal_cd: 0.0,
            invuln_timer: 0.0,
            damage_flash: 0.0,
            heal_flash: 0.0,
            damage_dir_rad: 0.0,
            low_hp_pulse_timer: 0.0,
        }
    }
}

impl PlayerHealth {
    pub fn add_armor(&mut self, amount: f32) {
        if amount <= 0.0 || self.max_armor <= 0.0 {
            return;
        }
        self.armor = (self.armor + amount).min(self.max_armor);
        self.heal_flash = (self.heal_flash + 0.25).min(1.0);
    }

    pub fn heal(&mut self, amount: f32) {
        let _ = self.heal_with_source(amount, false);
    }

    /// Applies healing with rolling-window diminishing returns so aggressive Glory Kills remain
    /// strong while repetitive sustain loops cannot grant effective immortality.
    pub fn heal_with_source(&mut self, amount: f32, is_glory_kill: bool) -> f32 {
        if amount <= 0.0 {
            return 0.0;
        }
        let cfg = crate::balance::HealingBalance::default();
        let threshold = (self.max * cfg.heal_dr_threshold_fraction).max(20.0);
        let efficiency = if self.recent_heal_pool <= threshold {
            1.0
        } else {
            let excess_ratio = ((self.recent_heal_pool - threshold) / threshold).clamp(0.0, 1.0);
            let floor = if is_glory_kill {
                cfg.heal_dr_gk_floor
            } else {
                cfg.heal_dr_non_gk_floor
            };
            1.0 - excess_ratio * (1.0 - floor)
        };
        let eff_amount = amount * efficiency;
        let prev = self.current;
        self.current = (self.current + eff_amount).min(self.max);
        let gained = (self.current - prev).max(0.0);
        if gained > 0.0 {
            self.recent_heal_pool += gained;
            self.heal_flash = (self.heal_flash + 0.45).min(1.0);
        }
        gained
    }

    /// Applies incoming damage, absorbing up to `armor_absorb_fraction` into Kinetic Armor first.
    pub fn apply_damage(&mut self, amount: f32, relative_angle: f32) -> bool {
        if self.invuln_timer > 0.0 || amount <= 0.0 {
            return false;
        }
        let cfg = crate::balance::PlayerBalance::default();
        let mut remaining = amount;
        if self.armor > 0.0 {
            let absorb = (remaining * cfg.armor_absorb_fraction).min(self.armor);
            self.armor = (self.armor - absorb).max(0.0);
            remaining = (remaining - absorb).max(0.0);
        }
        self.current = (self.current - remaining).max(0.0);
        self.invuln_timer = cfg.base_iframes_secs;
        self.damage_flash = 1.0;
        self.damage_dir_rad = relative_angle;
        true
    }
}

#[derive(Component)]
pub struct PlayerCamera;

#[derive(Component)]
pub struct ViewmodelCamera;

#[derive(Component)]
pub struct ViewmodelRig {
    pub character: CharacterId,
    pub gauntlet_mod: GauntletModId,
    pub action_timer: f32,
}

#[derive(Component, Debug)]
pub struct CameraFeel {
    pub current_fov_deg: f32,
    pub current_roll: f32,
    pub landing_dip: f32,
    pub landing_dip_vel: f32,
    pub recoil_pitch: f32,
    pub recoil_pitch_vel: f32,
    pub recoil_roll: f32,
    pub recoil_roll_vel: f32,
    pub trauma: f32,
    pub bob_phase: f32,
    pub sway: Vec2,
}

impl Default for CameraFeel {
    fn default() -> Self {
        Self {
            current_fov_deg: 102.0,
            current_roll: 0.0,
            landing_dip: 0.0,
            landing_dip_vel: 0.0,
            recoil_pitch: 0.0,
            recoil_pitch_vel: 0.0,
            recoil_roll: 0.0,
            recoil_roll_vel: 0.0,
            trauma: 0.0,
            bob_phase: 0.0,
            sway: Vec2::ZERO,
        }
    }
}

#[allow(dead_code)]
#[derive(Message, Debug, Clone, Copy)]
pub enum ViewmodelAnimRequest {
    PunchLeft,
    PunchRight,
    PunchCombo,
    ParryLeft,
    ParryRight,
    DashLeft,
    DashRight,
    DashForward,
    DashBack,
    SlamDown,
    GrappleFire,
    GrappleRelease,
    HurtLeft,
    HurtRight,
    Recovery,
    AbilitySpecial,
    GloryKill(GloryKillKind),
    StagedGloryKill(usize, f32),
    PinClip(PinClipKind),
    ParkourCombat(FpPkClip),
    Idle,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct CameraImpulse {
    pub recoil_pitch: f32,
    pub recoil_roll: f32,
    pub landing_dip: f32,
    pub trauma: f32,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct PlayerDashed {
    pub origin: Vec3,
    pub dir: Vec3,
}

/// Unified action input resource consumed identically in `FixedUpdate` by both human players
/// and the Automated Showcase Director.
#[derive(Resource, Reflect, Default, Debug, Clone)]
#[reflect(Resource)]
pub struct ActionInput {
    /// Horizontal movement intent: x = right (+1) / left (-1), y = forward (+1) / backward (-1).
    pub move_axis: Vec2,
    /// Relative angular look delta (yaw, pitch) in radians for this frame.
    pub look_delta: Vec2,
    /// Optional absolute target (yaw, pitch) in radians (driven by spring-smoothed Director).
    pub target_yaw_pitch: Option<Vec2>,
    /// When true, an automated controller (Showcase Director) owns `ActionInput`, suppressing
    /// raw keyboard/mouse overwrites.
    pub external_control: bool,
    /// Camera recoil/trauma damping multiplier (1.0 = normal, <1.0 = smoother trailer capture).
    pub camera_shake_scale: f32,
    pub strike: bool,
    pub grapple: bool,
    pub grapple_release: bool,
    pub dash: bool,
    pub slam: bool,
    pub jump: bool,
    pub signature: bool,
    pub parry: bool,
    pub finisher: bool,
    pub interact: bool,
    pub shrine_alt: bool,
}

impl ActionInput {
    pub fn clear_edges(&mut self) {
        self.look_delta = Vec2::ZERO;
        self.strike = false;
        self.grapple = false;
        self.grapple_release = false;
        self.dash = false;
        self.slam = false;
        self.jump = false;
        self.signature = false;
        self.parry = false;
        self.finisher = false;
        self.interact = false;
        self.shrine_alt = false;
    }

    pub fn reset_all(&mut self) {
        *self = Self {
            camera_shake_scale: 1.0,
            ..Default::default()
        };
    }
}

/// Captures edge-triggered inputs in `Update` and drains them deterministically in `FixedUpdate`.
#[derive(Resource, Default)]
pub struct PlayerInputBuffer {
    pub jump_pressed: bool,
    pub dash_pressed: bool,
    pub slam_pressed: bool,
    pub interact_pressed: bool,
    pub shrine_alt_pressed: bool,
    pub ability_pressed: bool,
    pub glory_kill_pressed: bool,
    pub primary_fire_pressed: bool,
    pub secondary_fire_pressed: bool,
    pub secondary_fire_released: bool,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Player>()
            .register_type::<PlayerHealth>()
            .register_type::<ActionInput>()
            .insert_resource(ActionInput {
                camera_shake_scale: 1.0,
                ..default()
            })
            .init_resource::<PlayerInputBuffer>()
            .add_message::<ViewmodelAnimRequest>()
            .add_message::<CameraImpulse>()
            .add_message::<PlayerDashed>()
            .add_systems(OnEnter(GameState::Playing), grab_cursor_on_play)
            .add_systems(OnEnter(GameState::Paused), release_cursor)
            .add_systems(OnEnter(GameState::LevelUp), release_cursor)
            .add_systems(OnEnter(GameState::Forge), release_cursor)
            .add_systems(OnEnter(GameState::GameOver), release_cursor)
            .add_systems(OnEnter(GameState::Victory), release_cursor)
            .add_systems(OnEnter(GameState::MainMenu), release_cursor)
            .add_systems(
                Update,
                (
                    capture_player_inputs,
                    mouse_look,
                    update_camera_feel,
                    drive_viewmodel_animations,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                FixedUpdate,
                (
                    sync_action_input_to_buffer.in_set(SimSet::Input),
                    process_dash_and_jump_inputs
                        .in_set(SimSet::Input)
                        .after(sync_action_input_to_buffer),
                    player_movement.in_set(SimSet::Movement),
                    clamp_player_bounds_system
                        .in_set(SimSet::Movement)
                        .after(player_movement),
                    check_jump_pads
                        .in_set(SimSet::Movement)
                        .after(clamp_player_bounds_system),
                    tick_player_health.in_set(SimSet::Cleanup),
                ),
            );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_player_entity(
    commands: &mut Commands,
    assets: &GameAssets,
    settings: &UserSettings,
    layout: &ArenaLayout,
    character: CharacterId,
    gauntlet_mod: GauntletModId,
    records: &PlayerRecords,
    preserved_hp: Option<(f32, f32)>,
    run_id: u32,
) -> Entity {
    let default_max_hp = character.base_hp() + records.bonus_max_hp();
    let (cur_hp, max_hp) = preserved_hp.unwrap_or((default_max_hp, default_max_hp));
    let spawn_pos = layout.player_spawn + Vec3::Y * 1.4;
    let to_center = Vec3::new(-spawn_pos.x, 0.0, -spawn_pos.z).normalize_or_zero();
    let init_yaw = if let Some(authored_yaw) = layout.player_spawn_yaw {
        authored_yaw
    } else if to_center.length_squared() > 0.01 {
        (-to_center.x).atan2(-to_center.z)
    } else {
        0.0
    };
    let mut player_comp = Player::for_character(character, gauntlet_mod);
    player_comp.yaw = init_yaw;
    let player_entity = commands
        .spawn((
            (
                Name::new("Player"),
                ArenaEntity { run_id },
                player_comp,
                PlayerParkourState::default(),
                PlayerHealth {
                    current: cur_hp.min(max_hp),
                    max: max_hp,
                    ..default()
                },
                Transform::from_translation(spawn_pos),
                Position(spawn_pos),
                Rotation::IDENTITY,
                Visibility::default(),
                TransformInterpolation,
            ),
            (
                RigidBody::Dynamic,
                Collider::capsule(0.45, 1.0),
                Mass(18.0),
                Dominance(10),
                LockedAxes::ROTATION_LOCKED,
                Friction::ZERO.with_combine_rule(CoefficientCombine::Min),
                Restitution::ZERO.with_combine_rule(CoefficientCombine::Min),
                GravityScale(2.85),
                MaxLinearSpeed(60.0),
                MaxAngularSpeed(10.0),
                CollisionEventsEnabled,
                CollisionLayers::new(
                    GameLayer::Player,
                    [GameLayer::Arena, GameLayer::Enemy, GameLayer::Hazard],
                ),
            ),
        ))
        .id();

    let cam_entity = commands
        .spawn((
            Name::new("PlayerCamera"),
            PlayerCamera,
            bevy::audio::SpatialListener::new(0.45),
            CameraFeel {
                current_fov_deg: settings.base_fov_deg,
                ..default()
            },
            Camera3d::default(),
            Msaa::Off,
            Camera {
                order: 0,
                is_active: true,
                ..default()
            },
            RenderLayers::layer(0),
            Hdr,
            Projection::from(PerspectiveProjection {
                fov: settings.base_fov_deg.to_radians(),
                near: 0.18,
                ..default()
            }),
            Transform::from_xyz(0.0, EYE_HEIGHT, 0.0)
                .with_rotation(Quat::from_rotation_y(init_yaw)),
        ))
        .id();

    if settings.atmospheric_fog {
        commands.entity(cam_entity).insert(DistanceFog {
            color: layout.biome_fog_color(),
            falloff: FogFalloff::Linear {
                start: 95.0,
                end: 250.0,
            },
            ..default()
        });
    }
    if settings.bloom_enabled {
        commands.entity(cam_entity).insert(Bloom {
            intensity: settings.graphics_quality.bloom_intensity(),
            low_frequency_boost: 0.45,
            low_frequency_boost_curvature: 0.85,
            ..Bloom::NATURAL
        });
    }
    if settings.anti_aliasing == crate::save::AntiAliasingMode::Fxaa {
        commands
            .entity(cam_entity)
            .insert(bevy::anti_alias::fxaa::Fxaa::default());
    }

    let vm_cam = commands
        .spawn((
            Name::new("ViewmodelCamera"),
            ViewmodelCamera,
            Camera3d::default(),
            Msaa::Off,
            Camera {
                order: 1,
                clear_color: ClearColorConfig::None,
                is_active: true,
                ..default()
            },
            RenderLayers::layer(1),
            Hdr,
            Projection::from(PerspectiveProjection {
                fov: VIEWMODEL_FOV_DEG.to_radians(),
                near: 0.03,
                far: 15.0,
                ..default()
            }),
            Transform::IDENTITY,
        ))
        .id();

    let clips = assets.viewmodel_clips(character, gauntlet_mod);
    let vm_rig = commands
        .spawn((
            Name::new("PlayerViewmodelRig"),
            ViewmodelRig {
                character,
                gauntlet_mod,
                action_timer: 0.0,
            },
            PlayerAnimMachine::default(),
            WorldAssetRoot(assets.viewmodel_scene(character, gauntlet_mod)),
            Transform::from_rotation(Quat::from_rotation_y(PI)),
            Visibility::default(),
        ))
        .id();

    commands.entity(vm_rig).insert(RigAnimationBinding {
        graph: Some(assets.viewmodel_graph(character, gauntlet_mod)),
        initial_clip: Some(clips.rc.breathe),
        loop_initial: true,
        render_layer: Some(1),
        disable_shadows: true,
        owner_entity: Some(vm_rig),
    });

    commands.entity(cam_entity).add_children(&[vm_cam, vm_rig]);

    // Optional articulated traversal-only viewmodel for stock Vanguard gauntlets (`player_gauntlets_contact.glb`).
    // Trades visibility cleanly at traversal state boundaries while preserving combat/execution on `vm_rig`.
    if character == CharacterId::Vanguard
        && gauntlet_mod == GauntletModId::Standard
        && let (Some(c_scene), Some(c_graph), Some(c_clips)) = (
            assets.contact_gauntlets_scene.clone(),
            assets.contact_gauntlets_graph.clone(),
            assets.contact_gauntlets_clips,
        )
    {
        let contact_rig = commands
            .spawn((
                Name::new("PlayerContactViewmodelRig"),
                ContactViewmodelRig { current_clip: None },
                WorldAssetRoot(c_scene),
                Transform::from_rotation(Quat::from_rotation_y(PI)),
                Visibility::Hidden,
            ))
            .id();
        commands.entity(contact_rig).insert(RigAnimationBinding {
            graph: Some(c_graph),
            initial_clip: Some(c_clips.get(FpPkClip::ClimbUp)),
            loop_initial: true,
            render_layer: Some(1),
            disable_shadows: true,
            owner_entity: Some(contact_rig),
        });
        commands.entity(cam_entity).add_child(contact_rig);
    }

    commands.entity(player_entity).add_child(cam_entity);

    player_entity
}

fn grab_cursor_on_play(mut cursor_q: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_q.single_mut() {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
    }
}

fn release_cursor(mut cursor_q: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_q.single_mut() {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
}

