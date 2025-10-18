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

