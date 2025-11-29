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

fn capture_player_inputs(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cursor_q: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut action: ResMut<ActionInput>,
) {
    if action.external_control {
        return;
    }

    let mut move_axis = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        move_axis.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        move_axis.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        move_axis.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        move_axis.x -= 1.0;
    }
    action.move_axis = move_axis;
    action.target_yaw_pitch = None;
    action.camera_shake_scale = 1.0;

    let mut locked = true;
    if let Ok(mut cursor) = cursor_q.single_mut()
        && cursor.grab_mode == CursorGrabMode::None
    {
        locked = false;
        if mouse.just_pressed(MouseButton::Left) {
            cursor.visible = false;
            cursor.grab_mode = CursorGrabMode::Locked;
            return;
        }
    }

    if keys.just_pressed(KeyCode::Space) {
        action.jump = true;
    }
    if keys.just_pressed(KeyCode::ShiftLeft) || keys.just_pressed(KeyCode::ShiftRight) {
        action.dash = true;
    }
    if keys.just_pressed(KeyCode::ControlLeft) || keys.just_pressed(KeyCode::KeyC) {
        action.slam = true;
    }
    if keys.just_pressed(KeyCode::KeyE) {
        action.interact = true;
        action.finisher = true;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        action.shrine_alt = true;
    }
    if keys.just_pressed(KeyCode::KeyQ) {
        action.signature = true;
    }
    if keys.just_pressed(KeyCode::KeyF) {
        action.finisher = true;
    }
    if locked && mouse.just_pressed(MouseButton::Left) {
        action.strike = true;
    }
    if locked && mouse.just_pressed(MouseButton::Right) {
        action.grapple = true;
    }
    if mouse.just_released(MouseButton::Right) {
        action.grapple_release = true;
    }
}

fn mouse_look(
    motion: Res<AccumulatedMouseMotion>,
    settings: Res<UserSettings>,
    cursor_q: Query<&CursorOptions, With<PrimaryWindow>>,
    mut action: ResMut<ActionInput>,
    mut player_q: Query<&mut Player>,
    mut cam_q: Query<&mut CameraFeel, With<PlayerCamera>>,
) {
    let Ok(mut player) = player_q.single_mut() else {
        return;
    };
    if player.glory_kill_active || player.pin_active {
        action.look_delta = Vec2::ZERO;
        return;
    }

    if action.external_control {
        let prev_yaw = player.yaw;
        let prev_pitch = player.pitch;
        if let Some(target) = action.target_yaw_pitch {
            player.yaw = target.x;
            player.pitch = target.y.clamp(-1.48, 1.48);
        } else if action.look_delta != Vec2::ZERO {
            player.yaw += action.look_delta.x;
            player.pitch = (player.pitch + action.look_delta.y).clamp(-1.48, 1.48);
            action.look_delta = Vec2::ZERO;
        }
        let dyaw = player.yaw - prev_yaw;
        let dpitch = player.pitch - prev_pitch;
        if let Ok(mut feel) = cam_q.single_mut() {
            feel.sway.x = (feel.sway.x + dyaw * 0.22).clamp(-0.035, 0.035);
            feel.sway.y = (feel.sway.y - dpitch * 0.18).clamp(-0.025, 0.025);
        }
        return;
    }

    if let Ok(cursor) = cursor_q.single()
        && cursor.grab_mode == CursorGrabMode::None
    {
        return;
    }
    if motion.delta == Vec2::ZERO {
        return;
    }

    let dyaw = -motion.delta.x * settings.mouse_sensitivity;
    let dpitch = -motion.delta.y * settings.mouse_sensitivity;
    action.look_delta = Vec2::new(dyaw, dpitch);

    // Never mutate the Player physics entity's Transform here — yaw & pitch are applied directly
    // to the child PlayerCamera in `update_camera_feel`, keeping `TransformInterpolation` 100% pure!
    player.yaw += dyaw;
    player.pitch = (player.pitch + dpitch).clamp(-1.48, 1.48);

    if let Ok(mut feel) = cam_q.single_mut() {
        feel.sway.x = (feel.sway.x - motion.delta.x * 0.00055).clamp(-0.045, 0.045);
        feel.sway.y = (feel.sway.y + motion.delta.y * 0.00045).clamp(-0.035, 0.035);
    }
}

fn sync_action_input_to_buffer(
    mut action: ResMut<ActionInput>,
    mut buf: ResMut<PlayerInputBuffer>,
) {
    if action.jump {
        buf.jump_pressed = true;
    }
    if action.dash {
        buf.dash_pressed = true;
    }
    if action.slam {
        buf.slam_pressed = true;
    }
    if action.interact {
        buf.interact_pressed = true;
    }
    if action.shrine_alt {
        buf.shrine_alt_pressed = true;
    }
    if action.signature {
        buf.ability_pressed = true;
    }
    if action.finisher {
        buf.glory_kill_pressed = true;
    }
    if action.strike || action.parry {
        buf.primary_fire_pressed = true;
    }
    if action.grapple {
        buf.secondary_fire_pressed = true;
    }
    if action.grapple_release {
        buf.secondary_fire_released = true;
    }
    action.clear_edges();
}

#[allow(clippy::too_many_arguments)]
fn process_dash_and_jump_inputs(
    time: Res<Time>,
    action: Res<ActionInput>,
    mut buf: ResMut<PlayerInputBuffer>,
    mut player_q: Query<(&mut Player, &Position)>,
    mut sfx: MessageWriter<PlaySfx>,
    mut cam_impulses: MessageWriter<CameraImpulse>,
    mut dashed_writer: MessageWriter<PlayerDashed>,
    mut vm_anim: MessageWriter<ViewmodelAnimRequest>,
) {
    let Ok((mut player, pos)) = player_q.single_mut() else {
        return;
    };
    let dt = time.delta_secs();

    if player.dash_charges < player.max_dash_charges {
        player.dash_recharge_timer += dt;
        if player.dash_recharge_timer >= player.dash_cooldown {
            player.dash_recharge_timer = 0.0;
            player.dash_charges += 1;
        }
    } else {
        player.dash_recharge_timer = 0.0;
    }

    if player.wall_kick_cooldown > 0.0 {
        player.wall_kick_cooldown = (player.wall_kick_cooldown - dt).max(0.0);
    }
    if player.jump_pad_cooldown > 0.0 {
        player.jump_pad_cooldown = (player.jump_pad_cooldown - dt).max(0.0);
    }
    if player.grapple_cooldown > 0.0 {
        player.grapple_cooldown = (player.grapple_cooldown - dt).max(0.0);
    }
    if player.ability_cooldown > 0.0 {
        player.ability_cooldown = (player.ability_cooldown - dt).max(0.0);
    }
    if player.blood_frenzy_timer > 0.0 {
        player.blood_frenzy_timer = (player.blood_frenzy_timer - dt).max(0.0);
    }
    if player.fortify_timer > 0.0 {
        player.fortify_timer = (player.fortify_timer - dt).max(0.0);
    }
    if player.kinetic_charge_timer > 0.0 {
        player.kinetic_charge_timer = (player.kinetic_charge_timer - dt).max(0.0);
    }

    if player.glory_kill_active || player.pin_active {
        buf.jump_pressed = false;
        buf.dash_pressed = false;
        return;
    }

    if buf.jump_pressed {
        player.jump_buffer_timer = JUMP_BUFFER_TIME;
        buf.jump_pressed = false;
    } else if player.jump_buffer_timer > 0.0 {
        player.jump_buffer_timer = (player.jump_buffer_timer - dt).max(0.0);
    }

    if buf.dash_pressed {
        buf.dash_pressed = false;
        if player.dash_charges > 0 && player.dash_active_timer <= 0.0 {
            let yaw_rot = Quat::from_rotation_y(player.yaw);
            let fwd = yaw_rot * Vec3::NEG_Z;
            let right = yaw_rot * Vec3::X;
            let mut dir = fwd * action.move_axis.y + right * action.move_axis.x;
            dir.y = 0.0;
            player.dash_dir = dir.normalize_or_zero();
            if player.dash_dir == Vec3::ZERO {
                player.dash_dir = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
            }
            player.dash_charges -= 1;
            player.dash_active_timer = DASH_DURATION;
            player.kinetic_charge_timer = 2.6;
            player.slam_active = false;
            player.grapple_active = false;
            player.grapple_target = None;

            sfx.write(PlaySfx::simple(SfxKind::Dash));
            dashed_writer.write(PlayerDashed {
                origin: pos.0,
                dir: player.dash_dir,
            });
            // Select directional dash viewmodel clip matched to dash vector in camera basis
            let fwd_dot = player.dash_dir.dot(Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero());
            let right_dot =
                player.dash_dir.dot(Vec3::new(right.x, 0.0, right.z).normalize_or_zero());
            let dash_req = if right_dot.abs() > fwd_dot.abs() {
                if right_dot >= 0.0 {
                    ViewmodelAnimRequest::DashRight
                } else {
                    ViewmodelAnimRequest::DashLeft
                }
            } else if fwd_dot >= 0.0 {
                ViewmodelAnimRequest::DashForward
            } else {
                ViewmodelAnimRequest::DashBack
            };
            vm_anim.write(dash_req);
            cam_impulses.write(CameraImpulse {
                recoil_pitch: -0.025,
                recoil_roll: -right_dot * 0.032,
                landing_dip: 0.0,
                trauma: 0.14,
            });
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn player_movement(
    action: Res<ActionInput>,
    time: Res<Time>,
    spatial_query: SpatialQuery,
    layout: Res<ArenaLayout>,
    wave_event: Res<ActiveWaveEvent>,
    mutators: Res<RunMutators>,
    upgrades: Res<ActiveUpgrades>,
    mut stats: ResMut<RunStats>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut player_q: Query<(
        Entity,
        &mut Player,
        Option<&PlayerParkourState>,
        &Position,
        &mut LinearVelocity,
        &mut GravityScale,
    )>,
    mut sfx: MessageWriter<PlaySfx>,
    mut cam_impulses: MessageWriter<CameraImpulse>,
    mut ground_probe: Local<Option<Collider>>,
) {
    let Ok((entity, mut player, parkour_opt, pos, mut velocity, mut gravity)) =
        player_q.single_mut()
    else {
        return;
    };
    let dt = time.delta_secs();

    // Locked during synced Glory Kill or Pin-Down struggle/counter
    if player.glory_kill_active || player.pin_active {
        velocity.0 = Vec3::ZERO;
        gravity.0 = 0.0;
        player.prev_vertical_speed = 0.0;
        return;
    }

    // Active parkour state (climb, pillar, mantle, vault, wall-run, slide) owns physics velocity
    if parkour_opt.map(|p| p.owns_movement()).unwrap_or(false) {
        player.prev_vertical_speed = velocity.y;
        return;
    }

    // Dynamic Low-G Surge, Permanent Low-G mutator, Gravity Inverter relic, or Low-G Skybridge challenge
    let low_g = wave_event.is_low_g()
        || mutators.permanent_low_g
        || upgrades.has(UpgradeId::GravityInverter)
        || stats.challenge == Some(ChallengeId::LowGSkybridge);
    let target_grav = if low_g { 1.50 } else { 2.85 };
    if (gravity.0 - target_grav).abs() > 0.01 {
        gravity.0 = target_grav;
    }

    // Grounded check filtered strictly to GameLayer::Arena using a zero-alloc cached sphere cast
    // (radius 0.40 < capsule radius 0.45 so side walls never trigger false hits) + ray fallback.
    let probe = ground_probe.get_or_insert_with(|| Collider::sphere(0.40));
    let filter = SpatialQueryFilter::from_excluded_entities([entity]).with_mask(GameLayer::Arena);
    let shape_cfg = ShapeCastConfig::from_max_distance(0.75);
    let shape_hit = spatial_query
        .cast_shape(probe, pos.0, Quat::IDENTITY, Dir3::NEG_Y, &shape_cfg, &filter)
        .filter(|h| h.normal1.y > 0.55);
    let (grounded, ground_normal) = if let Some(hit) = shape_hit {
        (true, hit.normal1)
    } else if let Some(ray_hit) = spatial_query.cast_ray(pos.0, Dir3::NEG_Y, 1.22, true, &filter) {
        if ray_hit.normal.y > 0.55 {
            (true, ray_hit.normal)
        } else {
            (false, Vec3::Y)
        }
    } else {
        (false, Vec3::Y)
    };

    // Landing dip impulse when hitting ground from significant fall speed
    if grounded && !player.was_grounded && player.prev_vertical_speed < -7.5 {
        let impact = ((-player.prev_vertical_speed - 6.0) * 0.022).clamp(0.05, 0.35);
        cam_impulses.write(CameraImpulse {
            recoil_pitch: -impact * 0.15,
            recoil_roll: 0.0,
            landing_dip: -impact,
            trauma: (impact * 0.6).min(0.35),
        });
    }

    player.was_grounded = grounded;
    player.grounded = grounded;
    if grounded {
        player.coyote_timer = COYOTE_TIME;
    } else {
        player.coyote_timer = (player.coyote_timer - dt).max(0.0);
    }

    // Reward aerial & high-velocity play in the Style Rank meter
    let horiz_speed = Vec2::new(velocity.x, velocity.z).length();
    if stats.style_points > 10.0 {
        if !grounded {
            stats.add_style(14.0 * dt);
        }
        if horiz_speed > 20.0 {
            stats.add_style(10.0 * dt);
        }
    }

    // Active Meteor Slam dive
    if player.slam_active {
        velocity.x *= 0.85;
        velocity.z *= 0.85;
        velocity.y = -SLAM_DOWN_SPEED;
        player.prev_vertical_speed = velocity.y;
        return;
    }

    // Active Kinetic Grapple pull
    if player.grapple_active {
        player.grapple_timer -= dt;
        let to_anchor = player.grapple_anchor_pos - pos.0;
        let dist = to_anchor.length();
        if dist > 0.1 {
            velocity.0 = (to_anchor / dist) * GRAPPLE_PULL_SPEED;
        }
        player.prev_vertical_speed = velocity.y;
        return;
    }

    // Active directional Dash
    if player.dash_active_timer > 0.0 {
        player.dash_active_timer = (player.dash_active_timer - dt).max(0.0);
        let dash_spd = DASH_SPEED * upgrades.dash_speed_mult();
        velocity.x = player.dash_dir.x * dash_spd;
        velocity.z = player.dash_dir.z * dash_spd;
        velocity.y = 0.0;
        player.prev_vertical_speed = 0.0;
        return;
    }

    // Zero-inertia DOOM ground movement + strong responsive air control
    // Compute facing basis directly from `player.yaw` (immune to physics TransformInterpolation lag)
    let fwd = player.horizontal_forward();
    let right = player.horizontal_right();
    let mut wish_dir = fwd * action.move_axis.y + right * action.move_axis.x;
    wish_dir.y = 0.0;
    let frenzy_mult = if player.blood_frenzy_timer > 0.0 { 1.35 } else { 1.0 };
    let glass_mult = if stats.challenge == Some(ChallengeId::GlassBlitz) {
        1.35
    } else {
        1.0
    };
    let move_speed = MOVE_SPEED * frenzy_mult * glass_mult * upgrades.move_speed_mult();
    let wish_vel = wish_dir.normalize_or_zero() * move_speed;

    let on_ice = grounded && layout.is_on_ice(pos.0.x, pos.0.z);
    let accel = if on_ice {
        42.0
    } else if grounded {
        GROUND_ACCEL
    } else {
        AIR_ACCEL
    };
    let current_horiz = Vec3::new(velocity.x, 0.0, velocity.z);
    let delta = wish_vel - current_horiz;
    let max_step = accel * dt;
    let new_horiz = if delta.length() <= max_step {
        wish_vel
    } else {
        current_horiz + delta.normalize_or_zero() * max_step
    };
    velocity.x = new_horiz.x;
    velocity.z = new_horiz.z;

    // Smooth ramp traversal: project horizontal velocity cleanly onto the slope plane (both uphill
    // and downhill) so heavy gravity (2.85x) never drags uphill or bounces downhill!
    if grounded && ground_normal.y < 0.995 && ground_normal.y > 0.55 {
        if wish_vel.length_squared() > 0.25 {
            let slope_y =
                -(new_horiz.x * ground_normal.x + new_horiz.z * ground_normal.z) / ground_normal.y;
            if slope_y > 0.0 && velocity.y < slope_y {
                velocity.y = slope_y.min(12.5);
            } else if slope_y < 0.0 && velocity.y > slope_y && player.jump_buffer_timer <= 0.0 {
                velocity.y = slope_y.max(-10.0);
            }
        } else if velocity.y < 0.0 {
            // Prevent sliding backward down a ramp when standing still
            velocity.y = 0.0;
        }
    }

    // Coyote time + Jump input buffer + Airborne Wall-Kick off perimeter walls!
    if player.jump_buffer_timer > 0.0 && player.coyote_timer > 0.0 {
        velocity.y = if low_g {
            JUMP_VELOCITY * 1.15
        } else {
            JUMP_VELOCITY
        };
        player.jump_buffer_timer = 0.0;
        player.coyote_timer = 0.0;
        player.grounded = false;
    } else if player.jump_buffer_timer > 0.0
        && !player.grounded
        && player.wall_kick_cooldown <= 0.0
    {
        // Detect adjacency to perimeter walls (or nearby vertical arena walls via raycast)
        let wall_margin = 2.4f32;
        let mut wall_normal = Vec3::ZERO;
        if pos.0.x >= ARENA_HALF_SIZE - wall_margin {
            wall_normal.x = -1.0;
        } else if pos.0.x <= -(ARENA_HALF_SIZE - wall_margin) {
            wall_normal.x = 1.0;
        }
        if pos.0.z >= ARENA_HALF_SIZE - wall_margin {
            wall_normal.z = -1.0;
        } else if pos.0.z <= -(ARENA_HALF_SIZE - wall_margin) {
            wall_normal.z = 1.0;
        }
        if wall_normal == Vec3::ZERO {
            for dir in [Dir3::X, Dir3::NEG_X, Dir3::Z, Dir3::NEG_Z] {
                if let Some(hit) = spatial_query.cast_ray(pos.0, dir, 1.55, true, &filter)
                    && hit.normal.y.abs() < 0.35 {
                        wall_normal += Vec3::new(hit.normal.x, 0.0, hit.normal.z);
                    }
            }
        }
        wall_normal = wall_normal.normalize_or_zero();
        if wall_normal.length_squared() > 0.5 {
            let kick_dir = (wall_normal + wish_dir.normalize_or_zero() * 0.45).normalize_or_zero();
            velocity.x = kick_dir.x * 24.5;
            velocity.z = kick_dir.z * 24.5;
            velocity.y = if low_g {
                JUMP_VELOCITY * 1.38
            } else {
                JUMP_VELOCITY * 1.24
            };
            player.jump_buffer_timer = 0.0;
            player.wall_kick_cooldown = 0.32;
            player.slam_active = false;
            player.slam_start_y = pos.0.y;

            let side_roll = right.dot(wall_normal) * 0.055;
            sfx.write(PlaySfx::pitched(SfxKind::JumpPad, 1.28, 0.72));
            sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.38, 0.55));
            cam_impulses.write(CameraImpulse {
                recoil_pitch: 0.045,
                recoil_roll: side_roll,
                landing_dip: -0.06,
                trauma: 0.16,
            });
            stats.add_style(35.0);
            hud_feedback.push_style_event("+WALL KICK", StyleFeedAccent::Cyan);
        }
    }

    player.prev_vertical_speed = velocity.y;
}

/// Emergency anti-tunneling bounds guard operating strictly on Avian `Position`.
/// Only writes `Position` when truly out-of-bounds or non-finite, and never snaps `y` to
/// `ground_y_at` during normal traversal over deck seams, pit rims, ramps, or catwalks.
fn clamp_player_bounds_system(
    layout: Res<ArenaLayout>,
    mut player_q: Query<(&mut Position, &mut LinearVelocity), With<Player>>,
) {
    let Ok((mut pos, mut vel)) = player_q.single_mut() else {
        return;
    };
    let p = pos.0;
    if !p.is_finite() {
        pos.0 = layout.player_spawn + Vec3::Y * 1.4;
        vel.0 = Vec3::ZERO;
        return;
    }
    let limit = ARENA_HALF_SIZE - 0.65;
    let emergency_min_y = layout.min_floor_y() - 0.5;
    let out_x = p.x.abs() > limit;
    let out_z = p.z.abs() > limit;
    let fell_through = p.y < emergency_min_y;
    if out_x || out_z || fell_through {
        let mut fixed = p;
        if out_x {
            fixed.x = fixed.x.clamp(-limit, limit);
            vel.x = 0.0;
        }
        if out_z {
            fixed.z = fixed.z.clamp(-limit, limit);
            vel.z = 0.0;
        }
        if fell_through {
            fixed.y = layout.ground_y_at(fixed.x, fixed.z) + 1.15;
            vel.y = vel.y.max(0.0);
        }
        pos.0 = fixed;
    }
}

fn check_jump_pads(
    wave_event: Res<ActiveWaveEvent>,
    stats: Res<RunStats>,
    pad_q: Query<(&Transform, &JumpPad), Without<Player>>,
    mut player_q: Query<(&Position, &mut Player, &mut LinearVelocity)>,
    mut sfx: MessageWriter<PlaySfx>,
    mut cam_impulses: MessageWriter<CameraImpulse>,
) {
    let Ok((player_pos, mut player, mut vel)) = player_q.single_mut() else {
        return;
    };
    if player.jump_pad_cooldown > 0.0 || player.glory_kill_active || player.pin_active {
        return;
    }

    let boost_mult = if wave_event.is_overcharged_pads() {
        1.42
    } else if stats.challenge == Some(ChallengeId::LowGSkybridge) {
        1.50
    } else {
        1.0
    };

    for (pad_tf, pad) in &pad_q {
        let horiz_dist = Vec2::new(
            player_pos.0.x - pad_tf.translation.x,
            player_pos.0.z - pad_tf.translation.z,
        )
        .length();
        let vert_diff = (player_pos.0.y - pad_tf.translation.y).abs();
        if horiz_dist <= pad.radius && vert_diff <= 1.7 {
            vel.y = pad.launch_velocity * boost_mult;
            player.grounded = false;
            player.coyote_timer = 0.0;
            player.slam_active = false;
            player.jump_pad_cooldown = 0.45;
            sfx.write(PlaySfx::pitched(
                SfxKind::JumpPad,
                if wave_event.is_overcharged_pads() { 1.18 } else { 1.0 },
                1.0,
            ));
            cam_impulses.write(CameraImpulse {
                recoil_pitch: 0.055,
                recoil_roll: 0.0,
                landing_dip: -0.14,
                trauma: 0.2,
            });
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn tick_player_health(
    time: Res<Time>,
    records: Res<PlayerRecords>,
    mut stats: ResMut<RunStats>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut q: Query<(&Position, &mut PlayerHealth)>,
    mut sfx: MessageWriter<PlaySfx>,
    mut blasts: MessageWriter<RadialBlastMessage>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Ok((pos, mut hp)) = q.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    hp.invuln_timer = (hp.invuln_timer - dt).max(0.0);
    hp.damage_flash = (hp.damage_flash - dt * 2.6).max(0.0);
    hp.heal_flash = (hp.heal_flash - dt * 2.4).max(0.0);
    hp.mirror_plating_cd = (hp.mirror_plating_cd - dt).max(0.0);
    hp.juggernaut_heal_cd = (hp.juggernaut_heal_cd - dt).max(0.0);
    if hp.recent_heal_pool > 0.0 {
        let heal_cfg = crate::balance::HealingBalance::default();
        let decay_rate = (hp.max * heal_cfg.heal_dr_threshold_fraction)
            / heal_cfg.heal_dr_window_secs.max(1.0);
        hp.recent_heal_pool = (hp.recent_heal_pool - decay_rate * dt).max(0.0);
    }

    if hp.current <= 0.0 {
        if records.has_second_wind()
            && !stats.second_wind_used
            && stats.challenge != Some(ChallengeId::GlassBlitz)
        {
            let meta = crate::balance::PermanentMetaBalance::default();
            stats.second_wind_used = true;
            hp.current = (hp.max * meta.second_wind_hp_fraction).max(20.0);
            hp.add_armor(meta.second_wind_armor);
            hp.invuln_timer = meta.second_wind_iframes_secs;
            hp.heal_flash = 1.0;
            sfx.write(PlaySfx::simple(SfxKind::AbilitySpecial));
            blasts.write(RadialBlastMessage {
                origin: pos.0,
                radius: 9.5,
                speed: 36.0,
                launches_brutes: false,
                style: ShockwaveStyle::GoldRelic,
                play_explosion_sfx: true,
                chain_depth: 1,
                source: BlastSource::Aftershock,
                is_overdrive: false,
            });
            hud_feedback.lootbox_banner_timer = 3.0;
            hud_feedback.lootbox_banner_text =
                "SECOND WIND PROTOCOL  •  20% HP + 15 ARMOR RESTORED!".into();
            hud_feedback.push_style_event("+SECOND WIND", StyleFeedAccent::Gold);
            return;
        }
        next_state.set(GameState::GameOver);
        return;
    }

    if hp.current <= hp.max * 0.28 {
        hp.low_hp_pulse_timer -= dt;
        if hp.low_hp_pulse_timer <= 0.0 {
            hp.low_hp_pulse_timer = 1.15;
            sfx.write(PlaySfx::pitched(SfxKind::LowHpPulse, 1.0, 0.55));
        }
    } else {
        hp.low_hp_pulse_timer = 0.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn update_camera_feel(
    time: Res<Time>,
    action: Res<ActionInput>,
    settings: Res<UserSettings>,
    active_gk: Res<ActiveGloryKill>,
    mut impulses: MessageReader<CameraImpulse>,
    player_q: Query<(&Player, Option<&PlayerParkourState>, &LinearVelocity), Without<PlayerCamera>>,
    mut cam_q: Query<(&mut Transform, &mut Projection, &mut CameraFeel), With<PlayerCamera>>,
    mut rig_q: Query<&mut Transform, (With<ViewmodelRig>, Without<PlayerCamera>)>,
) {
    let Ok((player, parkour_opt, vel)) = player_q.single() else {
        return;
    };
    let Ok((mut cam_tf, mut projection, mut feel)) = cam_q.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    let shake_scale = if action.camera_shake_scale > 0.0 {
        action.camera_shake_scale
    } else {
        1.0
    };

    for imp in impulses.read() {
        feel.recoil_pitch_vel += imp.recoil_pitch * 18.0 * shake_scale;
        feel.recoil_roll_vel += imp.recoil_roll * 18.0 * shake_scale;
        feel.landing_dip_vel += imp.landing_dip * 14.0 * shake_scale;
        feel.trauma = (feel.trauma + imp.trauma * shake_scale).min(1.0);
    }

    let feel = &mut *feel;
    let spring_step = |val: &mut f32, v: &mut f32, k: f32, d: f32| {
        let accel = -k * (*val) - d * (*v);
        *v += accel * dt;
        *val += *v * dt;
    };
    spring_step(&mut feel.landing_dip, &mut feel.landing_dip_vel, 180.0, 18.0);
    spring_step(&mut feel.recoil_pitch, &mut feel.recoil_pitch_vel, 220.0, 20.0);
    spring_step(&mut feel.recoil_roll, &mut feel.recoil_roll_vel, 200.0, 19.0);
    feel.trauma = (feel.trauma - dt * 2.2).max(0.0);

    let speed = Vec2::new(vel.x, vel.z).length();
    let boost = if player.pin_active {
        -7.0
    } else if player.glory_kill_active && active_gk.active {
        let choreo = choreography_for_variant(active_gk.variant);
        choreo.camera.fov_zoom_delta * active_gk.fov_blend.clamp(0.0, 1.0)
    } else if player.glory_kill_active {
        -6.0
    } else if player.is_dashing() || player.grapple_active {
        11.0
    } else if player.slam_active {
        7.5
    } else {
        ((speed - MOVE_SPEED).max(0.0) * 0.25).min(6.0)
    };
    let target_fov = (settings.base_fov_deg + boost).clamp(85.0, 134.0);
    feel.current_fov_deg += (target_fov - feel.current_fov_deg) * (dt * 14.0).min(1.0);
    if let Projection::Perspective(ref mut persp) = *projection {
        persp.fov = feel.current_fov_deg.to_radians();
    }

    let parkour_roll = parkour_opt.map(|p| p.camera_roll_rad).unwrap_or(0.0);
    let parkour_eye_y = parkour_opt.map(|p| p.camera_eye_offset_y).unwrap_or(0.0);
    let target_roll = if player.glory_kill_active || player.pin_active {
        0.0
    } else {
        (-action.move_axis.x).clamp(-1.0, 1.0) * 2.2f32.to_radians() + parkour_roll
    };
    feel.current_roll += (target_roll - feel.current_roll) * (dt * 12.0).min(1.0);

    let shake_mag = feel.trauma * feel.trauma * 0.028;
    let t = time.elapsed_secs();
    let shake_pitch = (t * 53.0).sin() * shake_mag;
    let shake_roll = (t * 47.0).cos() * shake_mag * 1.4;

    let gk_euler = if player.glory_kill_active && active_gk.active {
        active_gk.camera_euler_offset
    } else {
        Vec3::ZERO
    };
    let cam_rot = Quat::from_euler(
        EulerRot::YXZ,
        player.yaw + gk_euler.y,
        (player.pitch + gk_euler.x + feel.recoil_pitch + shake_pitch).clamp(-1.52, 1.52),
        feel.current_roll + gk_euler.z + feel.recoil_roll + shake_roll,
    );
    let gk_pos_offset = if player.glory_kill_active && active_gk.active {
        cam_rot * active_gk.camera_offset_local
    } else {
        Vec3::ZERO
    };
    cam_tf.translation = Vec3::new(
        0.0,
        EYE_HEIGHT + parkour_eye_y + feel.landing_dip.clamp(-0.35, 0.2),
        0.0,
    ) + gk_pos_offset;
    cam_tf.rotation = cam_rot;

    if player.glory_kill_active || player.pin_active {
        feel.sway = Vec2::ZERO;
    } else {
        feel.sway *= (1.0 - dt * 10.0).max(0.0);
    }
    if player.grounded && speed > 1.5 {
        feel.bob_phase += dt * (speed * 0.62);
    } else {
        feel.bob_phase += dt * 1.5;
    }
    let bob_amp = if player.grounded {
        (speed / MOVE_SPEED).min(1.0) * 0.018
    } else {
        0.004
    };
    let bob_x = feel.bob_phase.cos() * bob_amp;
    let bob_y = (feel.bob_phase * 2.0).sin().abs() * bob_amp - (vel.y * 0.0025).clamp(-0.04, 0.04);

    if let Ok(mut rig_tf) = rig_q.single_mut() {
        if player.glory_kill_active || player.pin_active {
            rig_tf.translation = Vec3::ZERO;
            rig_tf.rotation = Quat::from_rotation_y(PI);
        } else {
            // Subtle, restrained procedural weapon inertia, grapple tension, and recoil kick
            // that enhance responsiveness without ever degrading crosshair aiming stability.
            let grapple_tension_z = if player.grapple_active { 0.042 } else { 0.0 };
            let dash_lean_z = if player.is_dashing() { -0.028 } else { 0.0 };
            let slam_lift_y = if player.slam_active { 0.024 } else { 0.0 };
            let recoil_z = (feel.recoil_pitch * 0.18).clamp(-0.035, 0.045);
            rig_tf.translation = Vec3::new(
                feel.sway.x + bob_x,
                feel.sway.y + bob_y + feel.landing_dip * 0.12 + slam_lift_y,
                grapple_tension_z + dash_lean_z + recoil_z,
            );
            rig_tf.rotation = Quat::from_rotation_y(PI)
                * Quat::from_rotation_z(-feel.sway.x * 1.45 - feel.current_roll * 0.35)
                * Quat::from_rotation_x((feel.recoil_pitch * 0.45).clamp(-0.08, 0.08));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn drive_viewmodel_animations(
    time: Res<Time>,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    hit_stop: Res<HitStopState>,
    active_pin: Res<ActivePinStruggle>,
    active_gk: Res<ActiveGloryKill>,
    mut requests: MessageReader<ViewmodelAnimRequest>,
    player_q: Query<(
        &Player,
        Option<&PlayerParkourState>,
        &PlayerHealth,
        &Position,
        &LinearVelocity,
    )>,
    mut rig_q: Query<(
        &mut ViewmodelRig,
        &mut PlayerAnimMachine,
        &mut BoundAnimationPlayer,
    )>,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    mut sfx: MessageWriter<PlaySfx>,
    mut was_pin_paused: Local<bool>,
) {
    let Some(assets) = assets else {
        requests.clear();
        return;
    };
    let Ok((mut rig, mut machine, mut bound)) = rig_q.single_mut() else {
        requests.clear();
        return;
    };
    let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) else {
        requests.clear();
        return;
    };

    let dt = time.delta_secs();
    let clips = assets.viewmodel_clips(rig.character, rig.gauntlet_mod);
    machine.cursor.advance(dt, hit_stop.remaining > 0.0);
    if machine.combo_window > 0.0 {
        machine.combo_window = (machine.combo_window - dt).max(0.0);
        if machine.combo_window <= 0.0 {
            machine.combo_count = 0;
        }
    }

    // Pick highest-priority request emitted this frame so high-priority combat reactions
    // (Parry, GloryKill, PinClip) are never overwritten by a same-frame Punch or Dash!
    let request_priority = |req: ViewmodelAnimRequest| -> AnimPriority {
        match req {
            ViewmodelAnimRequest::Idle => AnimPriority::Locomotion,
            ViewmodelAnimRequest::Recovery => AnimPriority::Turn,
            ViewmodelAnimRequest::HurtLeft | ViewmodelAnimRequest::HurtRight => {
                AnimPriority::Flinch
            }
            ViewmodelAnimRequest::PunchLeft
            | ViewmodelAnimRequest::PunchRight
            | ViewmodelAnimRequest::PunchCombo
            | ViewmodelAnimRequest::DashLeft
            | ViewmodelAnimRequest::DashRight
            | ViewmodelAnimRequest::DashForward
            | ViewmodelAnimRequest::DashBack
            | ViewmodelAnimRequest::GrappleFire
            | ViewmodelAnimRequest::GrappleRelease => AnimPriority::Action,
            ViewmodelAnimRequest::ParryLeft | ViewmodelAnimRequest::ParryRight => {
                AnimPriority::Stagger
            }
            ViewmodelAnimRequest::ParkourCombat(pk_c) => {
                if pk_c == FpPkClip::AirParry {
                    AnimPriority::Stagger
                } else {
                    AnimPriority::Action
                }
            }
            ViewmodelAnimRequest::SlamDown | ViewmodelAnimRequest::AbilitySpecial => {
                AnimPriority::Special
            }
            ViewmodelAnimRequest::GloryKill(_)
            | ViewmodelAnimRequest::StagedGloryKill(_, _)
            | ViewmodelAnimRequest::PinClip(_) => AnimPriority::Execution,
        }
    };

    let mut chosen_req: Option<ViewmodelAnimRequest> = None;
    let mut chosen_prio = AnimPriority::Locomotion;
    for req in requests.read() {
        let pr = request_priority(*req);
        if chosen_req.is_none() || pr >= chosen_prio {
            chosen_req = Some(*req);
            chosen_prio = pr;
        }
    }

    // Detect automatic state-driven events (damage flinch, grapple release, heavy/light landing)
    // when no explicit combat request was sent.
    if chosen_req.is_none() && !active_gk.active && !active_pin.active {
        if let Ok((player, _pk_opt, hp, _pos, _vel)) = player_q.single() {
            // Damage reaction clip on fresh hit
            if hp.damage_flash > 0.85
                && machine.last_damage_flash <= 0.85
                && machine.active_priority <= AnimPriority::Flinch
            {
                chosen_req = Some(if hp.damage_dir_rad >= 0.0 {
                    ViewmodelAnimRequest::HurtRight
                } else {
                    ViewmodelAnimRequest::HurtLeft
                });
                chosen_prio = AnimPriority::Flinch;
            }
            // Grapple release transition
            if machine.was_grapple_active && !player.grapple_active && machine.action_timer <= 0.05
            {
                chosen_req = Some(ViewmodelAnimRequest::GrappleRelease);
                chosen_prio = AnimPriority::Action;
            }
            // Landing reaction (light or heavy) on touchdown
            if player.grounded
                && !machine.was_grounded
                && player.prev_vertical_speed < -6.5
                && machine.active_priority <= AnimPriority::Turn
            {
                let heavy = player.prev_vertical_speed < -16.0;
                let (clip, dur) = if heavy {
                    (clips.rc.land_heavy, 0.34)
                } else {
                    (clips.rc.land_light, 0.24)
                };
                if *was_pin_paused {
                    anim_player.resume_all();
                    *was_pin_paused = false;
                }
                anim_player.stop(clip);
                transitions.play(&mut anim_player, clip, Duration::from_millis(35));
                bound.current_clip = Some(clip);
                rig.action_timer = dur;
                machine.action_timer = dur;
                machine.active_priority = AnimPriority::Turn;
                machine.cursor.reset();
                // Surface-aware landing thud
                let on_ice = layout.is_on_ice(_pos.0.x, _pos.0.z);
                let pitch = if on_ice {
                    1.32
                } else if heavy {
                    0.68
                } else {
                    0.92
                };
                sfx.write(PlaySfx::pitched(
                    SfxKind::Dash,
                    pitch,
                    if heavy { 0.48 } else { 0.28 },
                ));
            }
            machine.was_grapple_active = player.grapple_active;
            machine.was_grounded = player.grounded;
            machine.last_damage_flash = hp.damage_flash;
        }
    } else if let Ok((player, _pk_opt, hp, _, _)) = player_q.single() {
        machine.was_grapple_active = player.grapple_active;
        machine.was_grounded = player.grounded;
        machine.last_damage_flash = hp.damage_flash;
    }

    if let Some(mut req) = chosen_req {
        // Upgrade 3rd rapid punch within combo window to `rc_punch_combo`!
        if matches!(
            req,
            ViewmodelAnimRequest::PunchLeft | ViewmodelAnimRequest::PunchRight
        ) {
            if machine.combo_window > 0.0 && machine.combo_count >= 2 {
                req = ViewmodelAnimRequest::PunchCombo;
                machine.combo_count = 0;
                machine.combo_window = 0.0;
            } else {
                machine.combo_count = machine.combo_count.saturating_add(1);
                machine.combo_window = 0.62;
            }
        }

        let (clip, dur, looping, blend_ms, speed) = match req {
            ViewmodelAnimRequest::PunchLeft => (clips.rc.punch_l, 0.36, false, 35, 1.15),
            ViewmodelAnimRequest::PunchRight => (clips.rc.punch_r, 0.36, false, 35, 1.15),
            ViewmodelAnimRequest::PunchCombo => (clips.rc.punch_combo, 0.52, false, 35, 1.35),
            ViewmodelAnimRequest::ParryLeft => (clips.rc.parry_l, 0.36, false, 25, 1.15),
            ViewmodelAnimRequest::ParryRight => (clips.rc.parry_r, 0.36, false, 25, 1.15),
            ViewmodelAnimRequest::DashLeft => (clips.rc.dash_l, 0.24, false, 25, 1.35),
            ViewmodelAnimRequest::DashRight => (clips.rc.dash_r, 0.24, false, 25, 1.35),
            ViewmodelAnimRequest::DashForward => (clips.rc.dash_forward, 0.24, false, 25, 1.35),
            ViewmodelAnimRequest::DashBack => (clips.rc.dash_back, 0.24, false, 25, 1.35),
            ViewmodelAnimRequest::SlamDown => (clips.rc.meteor_slam, 0.78, false, 30, 1.10),
            ViewmodelAnimRequest::GrappleFire => (clips.rc.grapple_deploy, 0.34, false, 30, 1.25),
            ViewmodelAnimRequest::GrappleRelease => {
                (clips.rc.grapple_release, 0.32, false, 40, 1.15)
            }
            ViewmodelAnimRequest::HurtLeft => (clips.rc.hurt_l, 0.30, false, 30, 1.2),
            ViewmodelAnimRequest::HurtRight => (clips.rc.hurt_r, 0.30, false, 30, 1.2),
            ViewmodelAnimRequest::Recovery => (clips.rc.recovery, 0.34, false, 45, 1.1),
            ViewmodelAnimRequest::AbilitySpecial => (clips.ability_special, 0.88, false, 35, 1.0),
            ViewmodelAnimRequest::GloryKill(gk) => {
                (gk.gauntlet_clip(clips), gk.duration_secs(), false, 25, 1.0)
            }
            ViewmodelAnimRequest::StagedGloryKill(idx, clip_dur) => {
                let c = clips.rc.staged_executions[idx.min(13)];
                (c, clip_dur, false, 25, 1.0)
            }
            ViewmodelAnimRequest::PinClip(pin) => {
                (pin.gauntlet_clip(clips), 0.0, pin.is_looping(), 25, 1.0)
            }
            ViewmodelAnimRequest::ParkourCombat(pk_c) => {
                if let Some(pk_nodes) = clips.rc.pk {
                    let dur = match pk_c {
                        FpPkClip::AirParry => 0.34,
                        FpPkClip::ElevatedGloryEntry | FpPkClip::AirGloryEntry => 0.24,
                        _ => 0.36,
                    };
                    (pk_nodes.get(pk_c), dur, false, 30, 1.15)
                } else {
                    (clips.rc.punch_l, 0.34, false, 35, 1.15)
                }
            }
            ViewmodelAnimRequest::Idle => (clips.rc.breathe, 0.0, true, 85, 1.0),
        };
        if *was_pin_paused {
            anim_player.resume_all();
            *was_pin_paused = false;
        }
        // Force clean replay from t=0 on repeated identical non-looping clips
        if !looping && bound.current_clip == Some(clip) {
            anim_player.stop(clip);
        }
        let active = transitions.play(&mut anim_player, clip, Duration::from_millis(blend_ms));
        active.set_speed(speed);
        if looping {
            active.repeat();
        }
        bound.current_clip = Some(clip);
        rig.action_timer = dur;
        machine.action_timer = dur;
        machine.active_priority = chosen_prio;
        machine.trigger_gen = machine.trigger_gen.wrapping_add(1);
        machine.last_played_gen = machine.trigger_gen;
        machine.cursor.reset();
    } else if !active_gk.active && !active_pin.active {
        if machine.action_timer > 0.0 {
            machine.action_timer = (machine.action_timer - dt).max(0.0);
            rig.action_timer = machine.action_timer;
            if machine.action_timer <= 0.0 {
                machine.active_priority = AnimPriority::Locomotion;
            }
        }

        // Continuous first-person locomotion / parkour state machine when no higher-priority action holds the rig
        if machine.action_timer <= 0.0
            && let Ok((player, parkour_opt, _hp, pos, vel)) = player_q.single()
        {
            if let Some(pk_clips) = clips.rc.pk
                && let Some(pk_state) = parkour_opt
                && let Some((pk_clip, pk_speed, pk_loop)) = pk_state.desired_pk_clip()
            {
                let target_clip = pk_clips.get(pk_clip);
                if bound.current_clip != Some(target_clip) {
                    if *was_pin_paused {
                        anim_player.resume_all();
                        *was_pin_paused = false;
                    }
                    if !pk_loop {
                        anim_player.stop(target_clip);
                    }
                    let active = transitions.play(
                        &mut anim_player,
                        target_clip,
                        Duration::from_millis(45),
                    );
                    active.set_speed(pk_speed);
                    if pk_loop {
                        active.repeat();
                    }
                    bound.current_clip = Some(target_clip);
                } else if let Some(active) = anim_player.animation_mut(target_clip) {
                    active.set_speed(pk_speed);
                }
            } else {
            let fwd = player.horizontal_forward();
            let right = player.horizontal_right();
            let horiz_vel = Vec3::new(vel.x, 0.0, vel.z);
            let horiz_speed = horiz_vel.length();
            let fwd_speed = horiz_vel.dot(fwd);
            let right_speed = horiz_vel.dot(right);

            let (target_clip, target_speed, blend_ms) = if player.grapple_active {
                if let Some(pk_clips) = clips.rc.pk
                    && !player.grounded
                {
                    (pk_clips.get(FpPkClip::GrappleAir), 1.12, 50)
                } else {
                    (clips.rc.grapple_pull, 1.15, 50)
                }
            } else if !player.grounded {
                if let Some(pk_clips) = clips.rc.pk
                    && horiz_speed > MOVE_SPEED * 1.12
                    && vel.y > -8.0
                {
                    (pk_clips.get(FpPkClip::AirSpeed), 1.0, 55)
                } else if vel.y > 2.5 {
                    (clips.rc.jump, 1.0, 55)
                } else {
                    (clips.rc.fall, 1.0, 75)
                }
            } else if horiz_speed < 1.2 {
                (clips.rc.breathe, 1.0, 110)
            } else if fwd_speed < -2.5 && fwd_speed.abs() >= right_speed.abs() * 0.75 {
                (
                    clips.rc.backpedal,
                    (horiz_speed / MOVE_SPEED).clamp(0.75, 1.35),
                    85,
                )
            } else if right_speed.abs() > fwd_speed.abs() * 0.85 && right_speed.abs() > 2.5 {
                let c = if right_speed > 0.0 {
                    clips.rc.strafe_r
                } else {
                    clips.rc.strafe_l
                };
                (c, (horiz_speed / MOVE_SPEED).clamp(0.75, 1.35), 80)
            } else if horiz_speed > 17.5 || player.blood_frenzy_timer > 0.0 {
                (
                    clips.rc.sprint,
                    (horiz_speed / MOVE_SPEED).clamp(0.85, 1.45),
                    80,
                )
            } else {
                (
                    clips.rc.walk,
                    (horiz_speed / (MOVE_SPEED * 0.65)).clamp(0.75, 1.35),
                    90,
                )
            };

            if bound.current_clip != Some(target_clip) {
                if *was_pin_paused {
                    anim_player.resume_all();
                    *was_pin_paused = false;
                }
                let active = transitions.play(
                    &mut anim_player,
                    target_clip,
                    Duration::from_millis(blend_ms),
                );
                active.set_speed(target_speed).repeat();
                bound.current_clip = Some(target_clip);
            } else if let Some(active) = anim_player.animation_mut(target_clip) {
                active.set_speed(target_speed);
            }

            // Surface-dependent procedural footstep cadence during grounded movement
            if player.grounded && horiz_speed > 3.5 && !player.is_dashing() {
                machine.footstep_phase += dt * (horiz_speed * 0.24).clamp(1.6, 4.2);
                if machine.footstep_phase >= 1.0 {
                    machine.footstep_phase -= 1.0;
                    let on_ice = layout.is_on_ice(pos.0.x, pos.0.z);
                    let in_pit = pos.0.y < -0.5;
                    let pitch = if on_ice {
                        1.48 + fastrand::f32() * 0.14
                    } else if in_pit {
                        0.66 + fastrand::f32() * 0.10
                    } else {
                        0.96 + fastrand::f32() * 0.12
                    };
                    sfx.write(PlaySfx::pitched(SfxKind::Footstep, pitch, 0.22));
                }
            }
            }
        }
    }

    let should_pause = active_pin.active && active_pin.hold_paused;
    if should_pause != *was_pin_paused {
        if should_pause {
            anim_player.pause_all();
        } else {
            anim_player.resume_all();
        }
        *was_pin_paused = should_pause;
    }
}
