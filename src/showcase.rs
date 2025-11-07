use crate::{
    upgrades::SelectUpgradeMessage,
    arena::{
        ARENA_HALF_SIZE, ActiveWaveEvent, ArenaGltfResources, ArenaLayout, BarrelRespawnSchedule,
        ExplosiveBarrel, MapSeed, spawn_all_run_barrels, spawn_arena, spawn_single_barrel,
    },
    assets::GameAssets,
    audio::{PlaySfx, SfxKind},
    combat::{
        ActiveGloryKill, ActivePinStruggle, CombatState, DebrisPool, GLORY_KILL_RANGE,
        OVERDRIVE_PUNCH_RANGE, PUNCH_RANGE,
    },
    enemies::{Enemy, EnemyKind, WaveDirector, spawn_enemy, spawn_enemy_with_options},
    player::{
        ActionInput, CameraFeel, EYE_HEIGHT, Player, PlayerCamera, PlayerHealth,
        PlayerInputBuffer, spawn_player_entity,
    },
    quests::QuestTracker,
    save::{PlayerRecords, UserSettings},
    state::{
        ArenaEntity, BiomeAct, CharacterId, Difficulty, GameLayer, GameState, GauntletModId,
        HitStopState, RunMutators, RunStats, SelectedChallenge, SelectedCharacter,
        SelectedDifficulty, SelectedGauntletMod, SelectedOverclock, SimSet,
    },
    upgrades::{ActiveUpgrades, PendingUpgradeDraft, UpgradeId},
    vfx::{DecalPool, HudFeedbackState, VfxParticlePool},
};
use avian3d::prelude::*;
use bevy::{
    app::AppExit,
    ecs::system::SystemParam,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

/// Locked deterministic seed for Act I — Industrial Foundry showcase staging.
pub const SHOWCASE_SEED: u64 = 0x5249_434F_5348_0001;
pub const SHOWCASE_DURATION_SECS: f32 = 30.0;
pub const SHOWCASE_READY_SECS: f32 = 0.50;

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShowcaseMode {
    #[default]
    Off,
    Live,
    Director,
}

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShowcaseHudMode {
    #[default]
    Normal,
    CleanTrailer,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShowcaseLaunchConfig {
    pub auto_mode: ShowcaseMode,
    pub clean_hud: bool,
    pub no_hud: bool,
    pub instant_start: bool,
    pub exit_on_complete: bool,
}

impl ShowcaseLaunchConfig {
    pub fn from_args(args: &[String]) -> Self {
        let mut cfg = Self::default();
        let mut i = 1;
        while i < args.len() {
            let arg = args[i].as_str();
            if arg == "--showcase" {
                if let Some(next) = args.get(i + 1) {
                    cfg.auto_mode = match next.as_str() {
                        "live" => ShowcaseMode::Live,
                        "director" => ShowcaseMode::Director,
                        _ => ShowcaseMode::Off,
                    };
                    i += 1;
                }
            } else if let Some(val) = arg.strip_prefix("--showcase=") {
                cfg.auto_mode = match val {
                    "live" => ShowcaseMode::Live,
                    "director" => ShowcaseMode::Director,
                    _ => ShowcaseMode::Off,
                };
            } else if arg == "--clean-hud" {
                cfg.clean_hud = true;
            } else if arg == "--no-hud" {
                cfg.no_hud = true;
            } else if arg == "--instant" {
                cfg.instant_start = true;
            } else if arg == "--exit-on-complete" {
                cfg.exit_on_complete = true;
            }
            i += 1;
        }
        cfg
    }
}

/// Reflected BRP-observable state for the 30-second Showcase Mode.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct ShowcaseState {
    pub mode: ShowcaseMode,
    pub hud_mode: ShowcaseHudMode,
    pub active: bool,
    pub recording_active: bool,
    pub completed: bool,
    pub ready_countdown: f32,
    pub elapsed_secs: f32,
    pub beat: u8,
    pub kills: u32,
    pub max_chain: u32,
    pub player_deaths: u32,
    pub nan_transforms: u32,
    pub stall_recoveries: u32,
    pub frame_count: u32,
    pub mean_frame_ms: f32,
    pub post_banner_timer: f32,
    pub post_banner_text: String,
    pub instant_start: bool,
    pub exit_on_complete: bool,
    pending_auto_mode: ShowcaseMode,
    frame_time_sum_ms: f32,
    beat1_spawned: bool,
    beat2_spawned: bool,
    beat3_spawned: bool,
    beat4_spawned: bool,
    beat4_surge_spawned: bool,
    exit_delay_timer: f32,
}

impl Default for ShowcaseState {
    fn default() -> Self {
        Self {
            mode: ShowcaseMode::Off,
            hud_mode: ShowcaseHudMode::Normal,
            active: false,
            recording_active: false,
            completed: false,
            ready_countdown: 0.0,
            elapsed_secs: 0.0,
            beat: 0,
            kills: 0,
            max_chain: 0,
            player_deaths: 0,
            nan_transforms: 0,
            stall_recoveries: 0,
            frame_count: 0,
            mean_frame_ms: 0.0,
            post_banner_timer: 0.0,
            post_banner_text: String::new(),
            instant_start: false,
            exit_on_complete: false,
            pending_auto_mode: ShowcaseMode::Off,
            frame_time_sum_ms: 0.0,
            beat1_spawned: false,
            beat2_spawned: false,
            beat3_spawned: false,
            beat4_spawned: false,
            beat4_surge_spawned: false,
            exit_delay_timer: 0.0,
        }
    }
}

impl ShowcaseState {
    pub fn is_showcase_active(&self) -> bool {
        self.active && self.mode != ShowcaseMode::Off
    }

    pub fn is_director_active(&self) -> bool {
        self.active && self.mode == ShowcaseMode::Director
    }

    pub fn is_clean_hud(&self) -> bool {
        matches!(
            self.hud_mode,
            ShowcaseHudMode::CleanTrailer | ShowcaseHudMode::Hidden
        )
    }

    pub fn is_no_hud(&self) -> bool {
        self.hud_mode == ShowcaseHudMode::Hidden
    }
}

/// Reflected BRP-observable state for the spring-smoothed Automated Director.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct DirectorState {
    pub yaw: f32,
    pub pitch: f32,
    pub yaw_vel: f32,
    pub pitch_vel: f32,
    pub target_pos: Vec3,
    pub has_target: bool,
    pub target_entity_bits: u64,
    pub strafe_sign: f32,
    pub strafe_flip_timer: f32,
    pub stall_anchor: Vec3,
    pub stall_timer: f32,
    pub glory_kills_triggered: u32,
    pub signature_used_beat3: bool,
    pub signature_used_beat4: bool,
    pub grapple_cd: f32,
    pub dash_cd: f32,
    pub strike_cd: f32,
    pub micro_sway_phase: f32,
    pub sweep_bias: f32,
}

impl Default for DirectorState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            yaw_vel: 0.0,
            pitch_vel: 0.0,
            target_pos: Vec3::ZERO,
            has_target: false,
            target_entity_bits: 0,
            strafe_sign: 1.0,
            strafe_flip_timer: 1.4,
            stall_anchor: Vec3::ZERO,
            stall_timer: 0.0,
            glory_kills_triggered: 0,
            signature_used_beat3: false,
            signature_used_beat4: false,
            grapple_cd: 0.0,
            dash_cd: 0.0,
            strike_cd: 0.0,
            micro_sway_phase: 0.0,
            sweep_bias: 0.0,
        }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct StartShowcaseRequest {
    pub mode: ShowcaseMode,
    /// Stage the arena but wait for F9 before starting the take (CLI live launch).
    pub armed: bool,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct ExitShowcaseRequest;

pub struct ShowcasePlugin {
    pub launch: ShowcaseLaunchConfig,
}

impl Plugin for ShowcasePlugin {
    fn build(&self, app: &mut App) {
        let initial_hud = if self.launch.no_hud {
            ShowcaseHudMode::Hidden
        } else if self.launch.clean_hud || self.launch.auto_mode != ShowcaseMode::Off {
            ShowcaseHudMode::CleanTrailer
        } else {
            ShowcaseHudMode::Normal
        };

        let initial_state = ShowcaseState {
            hud_mode: initial_hud,
            instant_start: self.launch.instant_start,
            exit_on_complete: self.launch.exit_on_complete,
            pending_auto_mode: self.launch.auto_mode,
            ..default()
        };

        app.register_type::<ShowcaseMode>()
            .register_type::<ShowcaseHudMode>()
            .register_type::<ShowcaseState>()
            .register_type::<DirectorState>()
            .insert_resource(initial_state)
            .init_resource::<DirectorState>()
            .add_message::<StartShowcaseRequest>()
            .add_message::<ExitShowcaseRequest>()
            .add_systems(
                Update,
                (
                    auto_launch_showcase_from_cli,
                    handle_showcase_hotkeys,
                    handle_start_showcase_request,
                    handle_exit_showcase_request,
                    tick_showcase_clock_and_telemetry,
                    showcase_auto_exit,
                    drive_showcase_director,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                showcase_auto_pick_upgrade.run_if(in_state(GameState::LevelUp)),
            )
            .add_systems(
                FixedUpdate,
                drive_showcase_beats.in_set(SimSet::Ai),
            );
    }
}

fn auto_launch_showcase_from_cli(
    game_state: Res<State<GameState>>,
    assets: Option<Res<GameAssets>>,
    mut showcase: ResMut<ShowcaseState>,
    mut start_writer: MessageWriter<StartShowcaseRequest>,
) {
    if showcase.pending_auto_mode == ShowcaseMode::Off {
        return;
    }
    if *game_state.get() == GameState::MainMenu && assets.is_some() {
        let mode = showcase.pending_auto_mode;
        showcase.pending_auto_mode = ShowcaseMode::Off;
        start_writer.write(StartShowcaseRequest {
            mode,
            armed: mode == ShowcaseMode::Live,
        });
    }
}

fn handle_showcase_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    game_state: Res<State<GameState>>,
    mut showcase: ResMut<ShowcaseState>,
    mut start_writer: MessageWriter<StartShowcaseRequest>,
    mut exit_writer: MessageWriter<ExitShowcaseRequest>,
) {
    if *game_state.get() == GameState::Loading {
        return;
    }

    // F11: Cycle Clean Trailer HUD -> Normal -> Hidden
    if keys.just_pressed(KeyCode::F11) {
        showcase.hud_mode = match showcase.hud_mode {
            ShowcaseHudMode::Normal => ShowcaseHudMode::CleanTrailer,
            ShowcaseHudMode::CleanTrailer => ShowcaseHudMode::Hidden,
            ShowcaseHudMode::Hidden => ShowcaseHudMode::Normal,
        };
    }

    // F9: 1-Key Live Play Take (start / stop-cut / instant retry)
    if keys.just_pressed(KeyCode::F9) {
        if showcase.active && showcase.mode == ShowcaseMode::Live && showcase.recording_active {
            showcase.recording_active = false;
            showcase.completed = true;
            showcase.post_banner_timer = 3.2;
            showcase.post_banner_text = format!(
                "TAKE CUT AT {:.1}s  •  {} KILLS  •  PRESS F9 FOR INSTANT RETRY",
                showcase.elapsed_secs, showcase.kills
            );
        } else {
            start_writer.write(StartShowcaseRequest {
                mode: ShowcaseMode::Live,
                armed: false,
            });
        }
    }

    // F10: Automated Director toggle
    if keys.just_pressed(KeyCode::F10) {
        if showcase.active && showcase.mode == ShowcaseMode::Director {
            exit_writer.write(ExitShowcaseRequest);
        } else {
            start_writer.write(StartShowcaseRequest {
                mode: ShowcaseMode::Director,
                armed: false,
            });
        }
    }

    // Escape during active Showcase exits cleanly back to MainMenu
    if showcase.active && keys.just_pressed(KeyCode::Escape) {
        exit_writer.write(ExitShowcaseRequest);
    }
}

#[derive(SystemParam)]
struct ShowcaseResetParams<'w> {
    difficulty: ResMut<'w, SelectedDifficulty>,
    selected_char: ResMut<'w, SelectedCharacter>,
    selected_mod: ResMut<'w, SelectedGauntletMod>,
    selected_oc: ResMut<'w, SelectedOverclock>,
    selected_challenge: ResMut<'w, SelectedChallenge>,
    mutators: ResMut<'w, RunMutators>,
    records: Res<'w, PlayerRecords>,
    stats: ResMut<'w, RunStats>,
    map_seed: ResMut<'w, MapSeed>,
    layout: ResMut<'w, ArenaLayout>,
    director: ResMut<'w, WaveDirector>,
    wave_event: ResMut<'w, ActiveWaveEvent>,
    quests: ResMut<'w, QuestTracker>,
    upgrades: ResMut<'w, ActiveUpgrades>,
    draft: ResMut<'w, PendingUpgradeDraft>,
    combat: ResMut<'w, CombatState>,
    active_gk: ResMut<'w, ActiveGloryKill>,
    active_pin: ResMut<'w, ActivePinStruggle>,
    debris_pool: ResMut<'w, DebrisPool>,
    vfx_pool: ResMut<'w, VfxParticlePool>,
    decal_pool: ResMut<'w, DecalPool>,
    hud_feedback: ResMut<'w, HudFeedbackState>,
    barrel_sched: ResMut<'w, BarrelRespawnSchedule>,
    hit_stop: ResMut<'w, HitStopState>,
    physics_time: ResMut<'w, Time<Physics>>,
    action_input: ResMut<'w, ActionInput>,
    input_buf: ResMut<'w, PlayerInputBuffer>,
}

#[allow(clippy::too_many_arguments)]
fn handle_start_showcase_request(
    mut commands: Commands,
    mut reader: MessageReader<StartShowcaseRequest>,
    assets: Option<Res<GameAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    arena_gltf: ArenaGltfResources,
    settings: Res<UserSettings>,
    mut p: ShowcaseResetParams,
    mut showcase: ResMut<ShowcaseState>,
    mut dir_state: ResMut<DirectorState>,
    mut next_state: ResMut<NextState<GameState>>,
    mut cursor_q: Query<&mut CursorOptions, With<PrimaryWindow>>,
    arena_entities: Query<Entity, With<ArenaEntity>>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let mut latest: Option<StartShowcaseRequest> = None;
    for req in reader.read() {
        latest = Some(*req);
    }
    let Some(req) = latest else {
        return;
    };
    if req.mode == ShowcaseMode::Off {
        return;
    }
    let Some(assets) = assets else {
        return;
    };

    // 1. Clean teardown of all existing ArenaEntity instances
    for e in &arena_entities {
        commands.entity(e).try_despawn();
    }

    // 2. Lock Act I Industrial Foundry + Vanguard showcase profile
    p.difficulty.0 = Difficulty::Standard;
    p.selected_char.0 = CharacterId::Vanguard;
    p.selected_mod.0 = GauntletModId::Standard;
    p.selected_oc.0 = 0;
    p.selected_challenge.0 = None;
    *p.mutators = RunMutators::default();

    p.stats.reset_for_new_run(
        Difficulty::Standard,
        CharacterId::Vanguard,
        GauntletModId::Standard,
        0,
        None,
        &p.mutators,
        p.records.combo_decay_slow_mult(),
    );
    p.stats.act = BiomeAct::Act1Foundry;
    p.director.reset_for_challenge(None);
    p.wave_event.reset();
    p.quests.reset_for_new_run();
    p.upgrades.reset();
    p.upgrades.relic_attunement_mult = 1.0;
    p.draft.reset_for_new_run_with_meta(0, 0, 3);
    p.combat
        .reset_with_requirement(p.records.overdrive_kills_required());
    p.active_gk.reset();
    p.active_pin.reset();
    p.debris_pool.entities.clear();
    p.vfx_pool.entities.clear();
    p.decal_pool.entities.clear();
    *p.hud_feedback = HudFeedbackState::default();
    p.action_input.reset_all();
    *p.input_buf = PlayerInputBuffer::default();
    p.hit_stop.remaining = 0.0;
    p.physics_time.unpause();

    // 3. Apply visually explosive showcase build + 80% starting Overdrive
    p.upgrades.apply(UpgradeId::SuperElasticity, None, None);
    p.upgrades.apply(UpgradeId::SuperElasticity, None, None);
    p.upgrades.apply(UpgradeId::DominoMultiplier, None, None);
    p.upgrades.apply(UpgradeId::DominoMultiplier, None, None);
    p.upgrades.apply(UpgradeId::KineticAftershock, None, None);
    p.upgrades.apply(UpgradeId::OverweightDash, None, None);
    p.upgrades.apply(UpgradeId::BloodSiphon, None, None);
    let req_kills = p.combat.overdrive_required.max(3);
    p.combat.overdrive_kills = ((req_kills as f32) * 0.80).round() as u32;
    if p.combat.overdrive_kills >= req_kills {
        p.combat.overdrive_kills = req_kills - 1;
    }
    p.combat.overdrive_ready = false;

    // 4. Generate deterministic Industrial Foundry layout & spawn arena + barrels + player
    let run_id = p.stats.run_id;
    p.map_seed.0 = SHOWCASE_SEED;
    let new_layout = ArenaLayout::generate_for_act_with_registries(
        SHOWCASE_SEED,
        BiomeAct::Act1Foundry,
        Some(&arena_gltf.registry),
        Some(&arena_gltf.vertical),
    );
    *p.layout = new_layout;

    spawn_arena(
        &mut commands,
        &assets,
        &mut meshes,
        &arena_gltf.gltfs,
        &arena_gltf.gltf_nodes,
        &arena_gltf.gltf_meshes,
        &p.layout,
        run_id,
    );
    spawn_player_entity(
        &mut commands,
        &assets,
        &settings,
        &p.layout,
        CharacterId::Vanguard,
        GauntletModId::Standard,
        &p.records,
        Some((140.0, 140.0)),
        run_id,
    );
    spawn_all_run_barrels(&mut commands, &assets, &p.layout, &mut p.barrel_sched, run_id);

    // 5. Compute initial facing toward center so Beat 1 is framed immediately
    let spawn_pos = p.layout.player_spawn + Vec3::Y * 1.4;
    let to_center = Vec3::new(-spawn_pos.x, 0.0, -spawn_pos.z).normalize_or_zero();
    let init_yaw = if to_center.length_squared() > 0.01 {
        (-to_center.x).atan2(-to_center.z)
    } else {
        0.0
    };

    // 6. Initialize ShowcaseState & DirectorState
    showcase.mode = req.mode;
    if showcase.hud_mode == ShowcaseHudMode::Normal {
        showcase.hud_mode = ShowcaseHudMode::CleanTrailer;
    }
    showcase.active = true;
    showcase.completed = false;
    showcase.elapsed_secs = 0.0;
    showcase.beat = 1;
    showcase.kills = 0;
    showcase.max_chain = 0;
    showcase.player_deaths = 0;
    showcase.nan_transforms = 0;
    showcase.stall_recoveries = 0;
    showcase.frame_count = 0;
    showcase.frame_time_sum_ms = 0.0;
    showcase.mean_frame_ms = 0.0;
    showcase.post_banner_timer = 0.0;
    showcase.post_banner_text.clear();
    showcase.beat1_spawned = false;
    showcase.beat2_spawned = false;
    showcase.beat3_spawned = false;
    showcase.beat4_spawned = false;
    showcase.beat4_surge_spawned = false;
    showcase.exit_delay_timer = 0.0;

    if req.armed {
        showcase.ready_countdown = 0.0;
        showcase.recording_active = false;
    } else if showcase.instant_start {
        showcase.ready_countdown = 0.0;
        showcase.recording_active = true;
    } else {
        showcase.ready_countdown = SHOWCASE_READY_SECS;
        showcase.recording_active = false;
    }

    *dir_state = DirectorState {
        yaw: init_yaw,
        pitch: -0.05,
        stall_anchor: spawn_pos,
        ..default()
    };

    if req.mode == ShowcaseMode::Director {
        p.action_input.external_control = true;
        p.action_input.camera_shake_scale = 0.45;
    } else {
        p.action_input.external_control = false;
        p.action_input.camera_shake_scale = 1.0;
    }

    if let Ok(mut cursor) = cursor_q.single_mut() {
        cursor.visible = false;
        cursor.grab_mode = CursorGrabMode::Locked;
    }

    sfx.write(PlaySfx::pitched(SfxKind::UiClick, 1.15, 0.75));
    next_state.set(GameState::Playing);
}

#[allow(clippy::too_many_arguments)]
fn handle_exit_showcase_request(
    mut commands: Commands,
    mut reader: MessageReader<ExitShowcaseRequest>,
    mut showcase: ResMut<ShowcaseState>,
    mut dir_state: ResMut<DirectorState>,
    mut action_input: ResMut<ActionInput>,
    mut input_buf: ResMut<PlayerInputBuffer>,
    mut hit_stop: ResMut<HitStopState>,
    mut physics_time: ResMut<Time<Physics>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut cursor_q: Query<&mut CursorOptions, With<PrimaryWindow>>,
    arena_entities: Query<Entity, With<ArenaEntity>>,
) {
    let mut should_exit = false;
    for _ in reader.read() {
        should_exit = true;
    }
    if !should_exit {
        return;
    }

    for e in &arena_entities {
        commands.entity(e).try_despawn();
    }

    showcase.active = false;
    showcase.recording_active = false;
    showcase.mode = ShowcaseMode::Off;
    showcase.hud_mode = ShowcaseHudMode::Normal;
    showcase.ready_countdown = 0.0;
    showcase.post_banner_timer = 0.0;
    showcase.post_banner_text.clear();

    *dir_state = DirectorState::default();
    action_input.reset_all();
    *input_buf = PlayerInputBuffer::default();
    hit_stop.remaining = 0.0;
    physics_time.unpause();

    if let Ok(mut cursor) = cursor_q.single_mut() {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }

    next_state.set(GameState::MainMenu);
}

#[allow(clippy::too_many_arguments)]
fn tick_showcase_clock_and_telemetry(
    real_time: Res<Time<Real>>,
    game_state: Res<State<GameState>>,
    stats: Res<RunStats>,
    mut showcase: ResMut<ShowcaseState>,
    player_q: Query<(&Transform, &PlayerHealth), With<Player>>,
    enemy_tf_q: Query<&Transform, With<Enemy>>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let dt = real_time.delta_secs();
    if showcase.post_banner_timer > 0.0 {
        showcase.post_banner_timer = (showcase.post_banner_timer - dt).max(0.0);
    }

    if !showcase.active || showcase.mode == ShowcaseMode::Off {
        return;
    }

    if *game_state.get() == GameState::GameOver {
        showcase.player_deaths = showcase.player_deaths.saturating_add(1);
        showcase.recording_active = false;
        return;
    }
    if *game_state.get() != GameState::Playing {
        return;
    }

    // 1. Ready beat before flipping recording_active = true
    if showcase.ready_countdown > 0.0 {
        showcase.ready_countdown = (showcase.ready_countdown - dt).max(0.0);
        if showcase.ready_countdown <= 0.0 && !showcase.completed {
            showcase.recording_active = true;
            sfx.write(PlaySfx::pitched(SfxKind::SpawnTelegraph, 1.12, 0.72));
        }
        return;
    }

    if showcase.completed {
        return;
    }

    if !showcase.recording_active {
        return;
    }

    // 3. Telemetry accumulation (zero heap allocations)
    let frame_ms = (dt * 1000.0).min(100.0);
    showcase.frame_count = showcase.frame_count.saturating_add(1);
    showcase.frame_time_sum_ms += frame_ms;
    showcase.mean_frame_ms = showcase.frame_time_sum_ms / (showcase.frame_count.max(1) as f32);
    showcase.kills = stats.kills;
    showcase.max_chain = stats.max_chain;

    if let Ok((p_tf, _)) = player_q.single()
        && (!p_tf.translation.is_finite() || !p_tf.rotation.is_finite())
    {
        showcase.nan_transforms = showcase.nan_transforms.saturating_add(1);
    }
    for e_tf in &enemy_tf_q {
        if !e_tf.translation.is_finite() || !e_tf.rotation.is_finite() {
            showcase.nan_transforms = showcase.nan_transforms.saturating_add(1);
        }
    }

    // 4. Advance 30-second beat clock
    showcase.elapsed_secs += dt;
    showcase.beat = if showcase.elapsed_secs < 6.0 {
        1
    } else if showcase.elapsed_secs < 14.0 {
        2
    } else if showcase.elapsed_secs < 22.0 {
        3
    } else {
        4
    };

    if showcase.elapsed_secs >= SHOWCASE_DURATION_SECS {
        showcase.elapsed_secs = SHOWCASE_DURATION_SECS;
        showcase.recording_active = false;
        showcase.completed = true;
        showcase.post_banner_timer = 4.0;
        showcase.post_banner_text = format!(
            "SHOWCASE COMPLETE (30.0s)  •  {} KILLS  •  x{} MAX CHAIN  •  F9 RETRY / ESC EXIT",
            showcase.kills, showcase.max_chain
        );
        sfx.write(PlaySfx::pitched(SfxKind::UiClick, 0.92, 0.65));
    }
}

/// Showcase takes must never stall on the module draft: auto-install the first offered augment.
fn showcase_auto_pick_upgrade(
    showcase: Res<ShowcaseState>,
    mut writer: MessageWriter<SelectUpgradeMessage>,
) {
    if showcase.is_showcase_active() {
        writer.write(SelectUpgradeMessage { index: 0 });
    }
}

/// Headless auto-exit: after completion, tear down cleanly, then quit the app.
fn showcase_auto_exit(
    real_time: Res<Time<Real>>,
    mut showcase: ResMut<ShowcaseState>,
    mut exit_writer: MessageWriter<ExitShowcaseRequest>,
    mut app_exit: MessageWriter<AppExit>,
) {
    if !showcase.completed || !showcase.exit_on_complete {
        return;
    }
    let before = showcase.exit_delay_timer;
    showcase.exit_delay_timer += real_time.delta_secs();
    if before < 0.45 && showcase.exit_delay_timer >= 0.45 {
        exit_writer.write(ExitShowcaseRequest);
    }
    if showcase.exit_delay_timer >= 1.2 {
        app_exit.write(AppExit::Success);
    }
}

fn clamp_arena_xz(p: Vec3, layout: &ArenaLayout) -> Vec3 {
    let lim = ARENA_HALF_SIZE - 3.2;
    let x = p.x.clamp(-lim, lim);
    let z = p.z.clamp(-lim, lim);
    Vec3::new(x, layout.ground_y_at(x, z), z)
}

/// Deterministic 4-beat 30-second enemy & barrel choreography.
#[allow(clippy::too_many_arguments)]
fn drive_showcase_beats(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    stats: Res<RunStats>,
    mut showcase: ResMut<ShowcaseState>,
    player_q: Query<(&Position, &Player)>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    if !showcase.active || showcase.completed || !showcase.recording_active {
        return;
    }
    let Some(assets) = assets else {
        return;
    };
    let Ok((player_pos, player)) = player_q.single() else {
        return;
    };
    let run_id = stats.run_id;
    let t = showcase.elapsed_secs;

    // -------------------------------------------------------------------------
    // BEAT 1 (0.0s - 6.0s): Immediate Kinetic Hook
    // 10 Swarmers directly ahead framed against a Spike Pillar & Explosive Barrel
    // -------------------------------------------------------------------------
    if !showcase.beat1_spawned {
        showcase.beat1_spawned = true;
        let fwd = player.horizontal_forward();
        let right = player.horizontal_right();
        let cluster_center = clamp_arena_xz(player_pos.0 + fwd * 8.5, &layout);

        // Place an explosive barrel right inside the pack for an instant chain detonation
        let barrel_pos = clamp_arena_xz(cluster_center + fwd * 1.4, &layout);
        spawn_single_barrel(&mut commands, &assets, None, barrel_pos, run_id, true);

        const OFFSETS_B1: [(f32, f32); 10] = [
            (0.0, -1.6),
            (-1.3, -1.0),
            (1.3, -1.0),
            (-2.2, 0.2),
            (0.0, 0.2),
            (2.2, 0.2),
            (-1.5, 1.5),
            (1.5, 1.5),
            (-0.7, 2.6),
            (0.8, 2.6),
        ];
        for (ox, oz) in OFFSETS_B1 {
            let p = clamp_arena_xz(cluster_center + right * ox + fwd * oz, &layout);
            spawn_enemy(&mut commands, &assets, EnemyKind::Swarmer, false, p, run_id);
        }
    }

    // -------------------------------------------------------------------------
    // BEAT 2 (6.0s - 14.0s): Verticality & Grapple Flow
    // Volatile Orb + 12 Swarmers near a jump pad & elevated platform
    // -------------------------------------------------------------------------
    if t >= 6.0 && !showcase.beat2_spawned {
        showcase.beat2_spawned = true;
        let pad_pos = layout
            .jump_pads
            .iter()
            .copied()
            .min_by(|a, b| {
                a.distance_squared(player_pos.0)
                    .total_cmp(&b.distance_squared(player_pos.0))
            })
            .unwrap_or(Vec3::new(0.0, layout.ground_y_at(0.0, 0.0), 0.0));

        // Hovering Volatile Orb above/near the jump pad for crisp Grapple -> Slam setup
        let orb_pos = clamp_arena_xz(pad_pos + Vec3::new(3.5, 0.0, 2.5), &layout);
        spawn_enemy(
            &mut commands,
            &assets,
            EnemyKind::VolatileOrb,
            false,
            orb_pos,
            run_id,
        );

        let barrel_pos = clamp_arena_xz(pad_pos + Vec3::new(-2.5, 0.0, 3.0), &layout);
        spawn_single_barrel(&mut commands, &assets, None, barrel_pos, run_id, true);

        for i in 0..12 {
            let angle = (i as f32 / 12.0) * std::f32::consts::TAU;
            let radius = if i % 2 == 0 { 4.2 } else { 6.8 };
            let offset = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
            let p = clamp_arena_xz(pad_pos + offset, &layout);
            spawn_enemy(&mut commands, &assets, EnemyKind::Swarmer, false, p, run_id);
        }
        sfx.write(PlaySfx::pitched(SfxKind::SpawnTelegraph, 1.05, 0.65));
    }

    // -------------------------------------------------------------------------
    // BEAT 3 (14.0s - 22.0s): Heavy Power & Brutality
    // 2 Brutes + Shieldbearer + 14 Swarmers in a bowling lane
    // -------------------------------------------------------------------------
    if t >= 14.0 && !showcase.beat3_spawned {
        showcase.beat3_spawned = true;
        let fwd = player.horizontal_forward();
        let right = player.horizontal_right();
        let lane_center = clamp_arena_xz(player_pos.0 + fwd * 10.5, &layout);

        // Two Brutes up front to bowl through the Swarmer pack
        let b1 = clamp_arena_xz(lane_center - right * 2.2 - fwd * 1.5, &layout);
        let b2 = clamp_arena_xz(lane_center + right * 2.2 - fwd * 1.5, &layout);
        spawn_enemy(&mut commands, &assets, EnemyKind::Brute, false, b1, run_id);
        spawn_enemy(&mut commands, &assets, EnemyKind::Brute, false, b2, run_id);

        let sb = clamp_arena_xz(lane_center + fwd * 1.8, &layout);
        spawn_enemy(
            &mut commands,
            &assets,
            EnemyKind::Shieldbearer,
            false,
            sb,
            run_id,
        );

        let barrel_pos = clamp_arena_xz(lane_center + fwd * 3.8, &layout);
        spawn_single_barrel(&mut commands, &assets, None, barrel_pos, run_id, true);

        for i in 0..14 {
            let row = (i / 5) as f32;
            let col = (i % 5) as f32 - 2.0;
            let p = clamp_arena_xz(
                lane_center + right * (col * 1.9) + fwd * (1.2 + row * 2.0),
                &layout,
            );
            spawn_enemy(&mut commands, &assets, EnemyKind::Swarmer, false, p, run_id);
        }
        sfx.write(PlaySfx::pitched(SfxKind::SpawnTelegraph, 0.94, 0.72));
    }

    // -------------------------------------------------------------------------
    // BEAT 4 (22.0s - 30.0s): Controlled Overstimulation Climax
    // The Iron Warden + 20 Swarmers + 3 fresh barrels inside the pinball dome
    // -------------------------------------------------------------------------
    if t >= 22.0 && !showcase.beat4_spawned {
        showcase.beat4_spawned = true;
        let dome_center = clamp_arena_xz(Vec3::ZERO, &layout);

        // Spawn The Iron Warden (tuned HP for high-impact 8s climax readability)
        spawn_enemy_with_options(
            &mut commands,
            &assets,
            EnemyKind::IronWarden,
            false,
            None,
            0.65,
            0.55,
            dome_center,
            run_id,
        );

        // 3 fresh barrels around the dome perimeter
        for i in 0..3 {
            let ang = (i as f32 / 3.0) * std::f32::consts::TAU + 0.4;
            let bp = clamp_arena_xz(
                dome_center + Vec3::new(ang.cos() * 6.0, 0.0, ang.sin() * 6.0),
                &layout,
            );
            spawn_single_barrel(&mut commands, &assets, None, bp, run_id, true);
        }

        // 20 Swarmers ringing the pinball dome
        for i in 0..20 {
            let ang = (i as f32 / 20.0) * std::f32::consts::TAU;
            let r = if i % 2 == 0 { 5.2 } else { 8.4 };
            let p = clamp_arena_xz(
                dome_center + Vec3::new(ang.cos() * r, 0.0, ang.sin() * r),
                &layout,
            );
            spawn_enemy(&mut commands, &assets, EnemyKind::Swarmer, false, p, run_id);
        }
        sfx.write(PlaySfx::simple(SfxKind::BossRoar));
    }

    // Mid-Beat-4 extra barrel & Swarmer reinforcement at 25.5s so carnage peaks at 28.5s
    if t >= 25.5 && !showcase.beat4_surge_spawned {
        showcase.beat4_surge_spawned = true;
        let fwd = player.horizontal_forward();
        let surge_center = clamp_arena_xz(player_pos.0 + fwd * 8.0, &layout);
        spawn_single_barrel(&mut commands, &assets, None, surge_center, run_id, true);
        for i in 0..6 {
            let ang = (i as f32 / 6.0) * std::f32::consts::TAU;
            let p = clamp_arena_xz(
                surge_center + Vec3::new(ang.cos() * 3.0, 0.0, ang.sin() * 3.0),
                &layout,
            );
            spawn_enemy(&mut commands, &assets, EnemyKind::Swarmer, false, p, run_id);
        }
    }
}

#[inline]
fn shortest_angle_diff(target: f32, current: f32) -> f32 {
    let diff = target - current;
    diff.sin().atan2(diff.cos())
}

/// Critically damped second-order spring aim controller + beat-aware tactical utility AI.
/// Zero heap allocations per frame.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn drive_showcase_director(
    time: Res<Time>,
    game_state: Res<State<GameState>>,
    spatial_query: SpatialQuery,
    layout: Res<ArenaLayout>,
    combat: Res<CombatState>,
    mut showcase: ResMut<ShowcaseState>,
    mut dir: ResMut<DirectorState>,
    mut action: ResMut<ActionInput>,
    player_q: Query<
        (Entity, &Position, &LinearVelocity, &Player, &PlayerHealth),
        Without<Enemy>,
    >,
    enemy_q: Query<(Entity, &Position, &LinearVelocity, &Enemy), Without<Player>>,
    barrel_q: Query<&Position, (With<ExplosiveBarrel>, Without<Player>, Without<Enemy>)>,
    cam_q: Query<&CameraFeel, With<PlayerCamera>>,
) {
    if !showcase.is_director_active() || *game_state.get() != GameState::Playing {
        return;
    }
    let Ok((player_entity, player_pos, player_vel, player, player_hp)) = player_q.single() else {
        return;
    };

    let dt = time.delta_secs().clamp(0.001, 0.05);
    action.external_control = true;
    action.camera_shake_scale = 0.45;
    let _ = cam_q;

    // Wait cleanly during the 0.5s ready beat
    if showcase.ready_countdown > 0.0 || showcase.completed {
        action.move_axis = Vec2::ZERO;
        action.target_yaw_pitch = Some(Vec2::new(dir.yaw, dir.pitch));
        return;
    }

    // If pinned down by an enemy, immediately mash escape
    if player.pin_active {
        action.finisher = true;
        action.interact = true;
        action.strike = true;
        action.move_axis = Vec2::ZERO;
        return;
    }

    // During Glory Kill synced animation, keep spring synchronized with camera
    if player.glory_kill_active {
        dir.yaw = player.yaw;
        dir.pitch = player.pitch;
        dir.yaw_vel = 0.0;
        dir.pitch_vel = 0.0;
        action.move_axis = Vec2::ZERO;
        return;
    }

    // Tick AI cooldowns
    dir.grapple_cd = (dir.grapple_cd - dt).max(0.0);
    dir.dash_cd = (dir.dash_cd - dt).max(0.0);
    dir.strike_cd = (dir.strike_cd - dt).max(0.0);
    dir.strafe_flip_timer -= dt;
    if dir.strafe_flip_timer <= 0.0 {
        dir.strafe_sign = -dir.strafe_sign;
        dir.strafe_flip_timer = 1.65;
    }
    dir.micro_sway_phase += dt * 2.1;
    dir.sweep_bias *= (1.0 - dt * 5.0).max(0.0);

    // -------------------------------------------------------------------------
    // 1. Collect up to 64 enemy positions & 16 barrel positions on the stack (zero alloc)
    // -------------------------------------------------------------------------
    const MAX_TRACKED_ENEMIES: usize = 64;
    const MAX_TRACKED_BARRELS: usize = 16;
    let mut enemy_positions = [Vec3::ZERO; MAX_TRACKED_ENEMIES];
    let mut enemy_count = 0usize;
    for (_, e_pos, _, e) in &enemy_q {
        if !e.being_glory_killed && enemy_count < MAX_TRACKED_ENEMIES {
            enemy_positions[enemy_count] = e_pos.0;
            enemy_count += 1;
        }
    }

    let mut barrel_positions = [Vec3::ZERO; MAX_TRACKED_BARRELS];
    let mut barrel_count = 0usize;
    for b_pos in &barrel_q {
        if barrel_count < MAX_TRACKED_BARRELS {
            barrel_positions[barrel_count] = b_pos.0;
            barrel_count += 1;
        }
    }

