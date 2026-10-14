//! Comprehensive, reproducible performance benchmarking & profiling harness (`--bench`).
//!
//! Activated strictly when `--bench` is passed on the command line (zero runtime overhead during
//! normal gameplay). Measures frame timing percentiles, 1%/0.1% lows, CPU vs GPU frame times,
//! Vulkan render-pass timings & pipeline statistics, Avian 3D physics breakdown, ECS schedule
//! breakdown, animation & transform costs, entity/mesh/triangle/light counts, heap allocations
//! per frame (with `--features perf_alloc`), RAM (`VmRSS`/`VmHWM`), GPU VRAM (Linux DRM sysfs),
//! startup & asset loading times, map transition latency, and shader compilation stutters.

use crate::{
    arena::{ArenaLayout, spawn_single_barrel},
    assets::{AssetAuditStats, GameAssets, StaticMeshTriCount},
    combat::{
        BenchSeedOverride, BlastSource, Debris, DebrisPool, MAX_DEBRIS, RadialBlastMessage,
        launch_enemy_state, spawn_debris_burst, spawn_gore_gib_burst,
    },
    enemies::{Enemy, EnemyKind, WaveDirector, spawn_enemy},
    glory_kill::{ActiveGloryKill, GloryKillRagdoll},
    player::{ActionInput, Player, PlayerHealth, PlayerInputBuffer},
    save::{BenchSettingsGuard, GraphicsQuality, UserSettings},
    state::{
        AdvanceActRequest, ArenaEntity, BiomeAct, GameLayer, GameState, RunStats, SimSet,
        StartRunRequest,
    },
    upgrades::ActiveUpgrades,
    vfx::{
        DecalKind, DecalPool, EnvironmentalDecal, ShockwaveStyle, SpawnCombatLight, SpawnDecal,
        SpawnShockwave, SpawnSparks, VfxParticle, VfxParticlePool,
    },
};
use avian3d::{
    collision::CollisionDiagnostics,
    dynamics::solver::SolverDiagnostics,
    prelude::*,
    spatial_query::SpatialQueryDiagnostics,
};
use bevy::{
    app::{AnimationSystems, AppExit},
    camera::visibility::ViewVisibility,
    diagnostic::{DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin},
    ecs::system::SystemParam,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::{
        diagnostic::RenderDiagnosticsPlugin,
        view::window::screenshot::{Screenshot, save_to_disk},
    },
    window::{PresentMode, PrimaryWindow},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    time::Instant,
};

#[derive(Clone, Debug)]
pub struct BenchLaunchConfig {
    pub enabled: bool,
    pub filter: Option<String>,
    pub out_path: PathBuf,
    pub shots_dir: Option<PathBuf>,
    pub quality: GraphicsQuality,
    pub resolution: (u32, u32),
    pub startup_instant: Instant,
}

impl BenchLaunchConfig {
    pub fn from_args(args: &[String], resolution: (u32, u32), startup_instant: Instant) -> Self {
        let mut enabled = false;
        let mut filter = None;
        let mut out_path = PathBuf::from("benchmarks/latest.json");
        let mut shots_dir = None;
        let mut quality = GraphicsQuality::High;

        let mut i = 1;
        while i < args.len() {
            let a = args[i].as_str();
            if a == "--bench" {
                enabled = true;
            } else if let Some(val) = a.strip_prefix("--bench=") {
                enabled = true;
                if val != "all" && !val.is_empty() {
                    filter = Some(val.to_string());
                }
            } else if a == "--bench-out" {
                if let Some(next) = args.get(i + 1) {
                    out_path = PathBuf::from(next);
                    i += 1;
                }
            } else if let Some(val) = a.strip_prefix("--bench-out=") {
                out_path = PathBuf::from(val);
            } else if a == "--bench-shots" {
                if let Some(next) = args.get(i + 1) {
                    shots_dir = Some(PathBuf::from(next));
                    i += 1;
                }
            } else if let Some(val) = a.strip_prefix("--bench-shots=") {
                shots_dir = Some(PathBuf::from(val));
            } else if let Some(val) = a.strip_prefix("--bench-quality=") {
                quality = match val.to_ascii_lowercase().as_str() {
                    "low" => GraphicsQuality::Low,
                    "medium" | "med" => GraphicsQuality::Medium,
                    "ultra" => GraphicsQuality::Ultra,
                    _ => GraphicsQuality::High,
                };
            }
            i += 1;
        }

        Self {
            enabled,
            filter,
            out_path,
            shots_dir,
            quality,
            resolution,
            startup_instant,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScenarioId {
    EmptyTraversal,
    NormalCombat,
    LargeEncounter,
    MaxGore,
    MultiRagdolls,
    RepeatedGloryKills,
    HighSpeedGrapple,
    PhysicsChainReaction,
    MapSunkenFoundry,
    MapTwinCraterYard,
    MapSkybridgeCitadel,
    MapPillarColosseum,
    ExtendedRestarts,
}

impl ScenarioId {
    const ALL: [ScenarioId; 13] = [
        Self::EmptyTraversal,
        Self::NormalCombat,
        Self::LargeEncounter,
        Self::MaxGore,
        Self::MultiRagdolls,
        Self::RepeatedGloryKills,
        Self::HighSpeedGrapple,
        Self::PhysicsChainReaction,
        Self::MapSunkenFoundry,
        Self::MapTwinCraterYard,
        Self::MapSkybridgeCitadel,
        Self::MapPillarColosseum,
        Self::ExtendedRestarts,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::EmptyTraversal => "01_empty_traversal",
            Self::NormalCombat => "02_normal_combat",
            Self::LargeEncounter => "03_large_encounter",
            Self::MaxGore => "04_max_gore",
            Self::MultiRagdolls => "05_multi_ragdolls",
            Self::RepeatedGloryKills => "06_repeated_glory_kills",
            Self::HighSpeedGrapple => "07_high_speed_grapple",
            Self::PhysicsChainReaction => "08_physics_chain_reaction",
            Self::MapSunkenFoundry => "09a_map_sunken_foundry",
            Self::MapTwinCraterYard => "09b_map_twin_crater_yard",
            Self::MapSkybridgeCitadel => "09c_map_skybridge_citadel",
            Self::MapPillarColosseum => "09d_map_pillar_colosseum",
            Self::ExtendedRestarts => "10_extended_restarts",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::EmptyTraversal => "Empty Environment Traversal (Act I Sunken Foundry)",
            Self::NormalCombat => "Normal Combat (18 Mixed Enemies)",
            Self::LargeEncounter => "Large Enemy Encounter (150 Active Enemies)",
            Self::MaxGore => "Maximum Realistic Gore (150 Gibs + 64 Decals + 160 Sparks)",
            Self::MultiRagdolls => "Multiple Simultaneous Ragdolls (24 Ragdolls + 16 Launched)",
            Self::RepeatedGloryKills => "Repeated Synchronized Glory Kills",
            Self::HighSpeedGrapple => "High-Speed Grappling & Traversal (Act II Skybridge)",
            Self::PhysicsChainReaction => "Large Physics Chain Reaction (48 Enemies + 12 Barrels)",
            Self::MapSunkenFoundry => "Most Expensive Scene: Act I Sunken Foundry (36 Enemies)",
            Self::MapTwinCraterYard => "Most Expensive Scene: Act I Twin-Crater Yard (36 Enemies)",
            Self::MapSkybridgeCitadel => "Most Expensive Scene: Act II Skybridge Citadel (36 Enemies)",
            Self::MapPillarColosseum => "Most Expensive Scene: Act III Pillar Colosseum (36 Enemies)",
            Self::ExtendedRestarts => "Extended Gameplay & Repeated Run Restarts (6 Runs + 3 Acts)",
        }
    }

    fn target_duration_secs(self) -> f32 {
        match self {
            Self::RepeatedGloryKills => 5.5,
            Self::ExtendedRestarts => 8.0,
            Self::MapSunkenFoundry
            | Self::MapTwinCraterYard
            | Self::MapSkybridgeCitadel
            | Self::MapPillarColosseum => 3.5,
            _ => 4.2,
        }
    }
}

/// Bookend timers for measuring exact CPU phase & ECS schedule durations per frame.
#[derive(Resource, Default)]
struct ScheduleTimers {
    frame_start: Option<Instant>,
    update_start: Option<Instant>,
    post_update_start: Option<Instant>,
    anim_start: Option<Instant>,
    transform_start: Option<Instant>,
    sim_input_start: Option<Instant>,
    sim_move_start: Option<Instant>,
    sim_combat_start: Option<Instant>,
    sim_ai_start: Option<Instant>,
    sim_kinetic_start: Option<Instant>,
    sim_cleanup_start: Option<Instant>,

    // Accumulated milliseconds for the current rendered frame
    last_cpu_main_ms: f64,
    last_update_ms: f64,
    last_post_update_ms: f64,
    last_anim_ms: f64,
    last_transform_ms: f64,
    acc_sim_input_ms: f64,
    acc_sim_move_ms: f64,
    acc_sim_combat_ms: f64,
    acc_sim_ai_ms: f64,
    acc_sim_kinetic_ms: f64,
    acc_sim_cleanup_ms: f64,
    fixed_ticks_this_frame: u32,
}

#[derive(Resource, Default)]
struct MeshTriCache {
    by_id: HashMap<AssetId<Mesh>, u64>,
}

impl MeshTriCache {
    fn tris_for(&mut self, handle: &Handle<Mesh>, meshes: &Assets<Mesh>) -> u64 {
        let id = handle.id();
        if let Some(&cached) = self.by_id.get(&id) {
            return cached;
        }
        let tris = meshes
            .get(id)
            .map(|m| match m.indices() {
                Some(Indices::U16(v)) => (v.len() / 3) as u64,
                Some(Indices::U32(v)) => (v.len() / 3) as u64,
                None => (m.count_vertices() / 3) as u64,
            })
            .unwrap_or(0);
        self.by_id.insert(id, tris);
        tris
    }
}

#[derive(Default, Clone)]
struct ScenarioAccumulator {
    frame_ms: Vec<f64>,
    warmup_max_ms: f64,
    stutter_gt_20ms: u32,
    stutter_gt_50ms: u32,
    cpu_main_ms: Vec<f64>,
    update_ms: Vec<f64>,
    post_update_ms: Vec<f64>,
    anim_ms: Vec<f64>,
    transform_ms: Vec<f64>,
    sim_input_ms: Vec<f64>,
    sim_move_ms: Vec<f64>,
    sim_combat_ms: Vec<f64>,
    sim_ai_ms: Vec<f64>,
    sim_kinetic_ms: Vec<f64>,
    sim_cleanup_ms: Vec<f64>,
    phys_broad_ms: Vec<f64>,
    phys_narrow_ms: Vec<f64>,
    phys_solver_ms: Vec<f64>,
    phys_ccd_ms: Vec<f64>,
    phys_contacts: Vec<f64>,
    phys_constraints: Vec<f64>,
    gpu_total_ms: Vec<f64>,
    render_cpu_total_ms: Vec<f64>,
    render_pass_gpu_ms: BTreeMap<String, Vec<f64>>,
    render_pass_cpu_ms: BTreeMap<String, Vec<f64>>,
    gpu_primitives: Vec<f64>,
    gpu_vert_invocations: Vec<f64>,
    gpu_frag_invocations: Vec<f64>,
    total_entities: Vec<f64>,
    visible_meshes: Vec<f64>,
    shadow_caster_meshes: Vec<f64>,
    total_meshes: Vec<f64>,
    visible_triangles: Vec<f64>,
    point_lights: Vec<f64>,
    enemies: Vec<f64>,
    debris: Vec<f64>,
    decals: Vec<f64>,
    vfx_particles: Vec<f64>,
    ragdolls: Vec<f64>,
    allocs_per_frame: Vec<f64>,
    alloc_bytes_per_frame: Vec<f64>,
    rss_mb_samples: Vec<f64>,
    vram_mb_samples: Vec<f64>,
    start_proc_cpu_ticks: Option<(u64, u64, Instant)>,
    map_transition_ms: f64,
    extra_notes: Vec<String>,
    nan_count: u32,
}

#[derive(Serialize, Clone, Debug)]
struct RenderPassReport {
    mean_gpu_ms: f64,
    p95_gpu_ms: f64,
    mean_cpu_ms: f64,
}

#[derive(Serialize, Clone, Debug)]
struct ScenarioReport {
    id: String,
    label: String,
    frames: usize,
    duration_secs: f64,
    avg_fps: f64,
    low_1pct_fps: f64,
    low_0_1pct_fps: f64,
    mean_frame_ms: f64,
    median_frame_ms: f64,
    p95_frame_ms: f64,
    p99_frame_ms: f64,
    p99_9_frame_ms: f64,
    max_frame_ms: f64,
    warmup_max_ms: f64,
    stutter_frames_gt_20ms: u32,
    stutter_frames_gt_50ms: u32,
    map_transition_ms: f64,
    mean_cpu_main_ms: f64,
    p95_cpu_main_ms: f64,
    mean_gpu_ms: f64,
    p95_gpu_ms: f64,
    mean_render_cpu_ms: f64,
    main_thread_util_pct: f64,
    process_cpu_util_pct: f64,
    ecs_breakdown_ms: BTreeMap<String, f64>,
    physics_breakdown: PhysicsReport,
    render_stats: RenderStatsReport,
    render_passes: BTreeMap<String, RenderPassReport>,
    memory: MemoryReport,
    nan_count: u32,
    notes: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
struct PhysicsReport {
    mean_broad_phase_ms: f64,
    mean_narrow_phase_ms: f64,
    mean_solver_ms: f64,
    mean_swept_ccd_ms: f64,
    mean_total_physics_ms: f64,
    mean_contacts: f64,
    mean_contact_constraints: f64,
}

#[derive(Serialize, Clone, Debug)]
struct RenderStatsReport {
    mean_total_entities: f64,
    mean_total_meshes: f64,
    mean_visible_meshes: f64,
    mean_shadow_caster_meshes: f64,
    mean_visible_triangles: f64,
    mean_gpu_primitives: f64,
    mean_gpu_vert_invocations: f64,
    mean_gpu_frag_invocations: f64,
    mean_point_lights: f64,
    mean_enemies: f64,
    mean_debris: f64,
    mean_decals: f64,
    mean_vfx_particles: f64,
    mean_ragdolls: f64,
}

#[derive(Serialize, Clone, Debug)]
struct MemoryReport {
    alloc_tracking_enabled: bool,
    mean_allocs_per_frame: f64,
    mean_alloc_kb_per_frame: f64,
    mean_rss_mb: f64,
    peak_rss_mb: f64,
    mean_vram_mb: f64,
    peak_vram_mb: f64,
    vram_delta_mb: f64,
}

#[derive(Serialize, Clone, Debug)]
struct BenchmarkSuiteReport {
    timestamp_unix: u64,
    profile: String,
    quality: String,
    resolution: [u32; 2],
    alloc_tracking: bool,
    startup_to_main_menu_ms: f64,
    initial_rss_mb: f64,
    initial_vram_mb: f64,
    final_rss_mb: f64,
    peak_hwm_mb: f64,
    final_vram_mb: f64,
    assets_loaded_glbs: usize,
    scenarios: Vec<ScenarioReport>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BenchPhase {
    WaitMenu,
    StartScenario,
    WaitMapReady,
    SetupScenario,
    Warmup,
    Measure,
    Done,
}

#[derive(Resource)]
struct BenchRunner {
    cfg: BenchLaunchConfig,
    queue: Vec<ScenarioId>,
    current_idx: usize,
    phase: BenchPhase,
    phase_frames: u32,
    phase_elapsed: f32,
    action_accum: f32,
    gk_count_done: u32,
    gk_shot_taken: bool,
    restart_cycle: u32,
    restart_rss_start: f64,
    restart_vram_start: f64,
    restart_transition_times_ms: Vec<f64>,
    restart_leaked_entities: usize,
    prev_run_id: u32,
    transition_start: Option<Instant>,
    startup_to_main_menu_ms: f64,
    initial_rss_mb: f64,
    initial_vram_mb: f64,
    acc: ScenarioAccumulator,
    reports: Vec<ScenarioReport>,
    screenshot_taken_this_scenario: bool,
    exited: bool,
}

pub struct BenchPlugin {
    pub config: BenchLaunchConfig,
}

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        let queue: Vec<ScenarioId> = ScenarioId::ALL
            .iter()
            .copied()
            .filter(|s| {
                self.config
                    .filter
                    .as_deref()
                    .map(|f| s.key().contains(f))
                    .unwrap_or(true)
            })
            .collect();

        let initial_rss = read_proc_rss_mb();
        let initial_vram = read_drm_vram_used_mb();

        app.add_plugins((
            FrameTimeDiagnosticsPlugin::default(),
            EntityCountDiagnosticsPlugin::default(),
            RenderDiagnosticsPlugin,
        ))
        .insert_resource(BenchSettingsGuard)
        .insert_resource(BenchSeedOverride(None))
        .init_resource::<ScheduleTimers>()
        .init_resource::<MeshTriCache>()
        .insert_resource(BenchRunner {
            cfg: self.config.clone(),
            queue,
            current_idx: 0,
            phase: BenchPhase::WaitMenu,
            phase_frames: 0,
            phase_elapsed: 0.0,
            action_accum: 0.0,
            gk_count_done: 0,
            gk_shot_taken: false,
            restart_cycle: 0,
            restart_rss_start: 0.0,
            restart_vram_start: 0.0,
            restart_transition_times_ms: Vec::new(),
            restart_leaked_entities: 0,
            prev_run_id: 0,
            transition_start: None,
            startup_to_main_menu_ms: 0.0,
            initial_rss_mb: initial_rss,
            initial_vram_mb: initial_vram,
            acc: ScenarioAccumulator::default(),
            reports: Vec::new(),
            screenshot_taken_this_scenario: false,
            exited: false,
        })
        // Frame & schedule bookend timers
        .add_systems(First, timer_frame_start)
        .add_systems(PreUpdate, timer_update_begin)
        .add_systems(
            PostUpdate,
            (
                timer_post_update_begin.before(AnimationSystems),
                timer_anim_begin.before(AnimationSystems),
                timer_anim_end.after(AnimationSystems),
                timer_transform_begin.before(TransformSystems::Propagate),
                timer_transform_end.after(TransformSystems::Propagate),
                timer_post_update_end.after(TransformSystems::Propagate),
            ),
        )
        .add_systems(
            FixedUpdate,
            (
                timer_sim_input_start.before(SimSet::Input),
                timer_sim_input_end.after(SimSet::Input).before(SimSet::Movement),
                timer_sim_move_start.before(SimSet::Movement),
                timer_sim_move_end.after(SimSet::Movement).before(SimSet::Combat),
                timer_sim_combat_start.before(SimSet::Combat),
                timer_sim_combat_end.after(SimSet::Combat).before(SimSet::Ai),
                timer_sim_ai_start.before(SimSet::Ai),
                timer_sim_ai_end.after(SimSet::Ai).before(SimSet::KineticDamage),
                timer_sim_kinetic_start.before(SimSet::KineticDamage),
                timer_sim_kinetic_end
                    .after(SimSet::KineticDamage)
                    .before(SimSet::Cleanup),
                timer_sim_cleanup_start.before(SimSet::Cleanup),
                timer_sim_cleanup_end.after(SimSet::Cleanup),
            ),
        )
        .add_systems(Last, (timer_frame_end, drive_benchmark_suite).chain());
    }
}

// ============================================================================
// Schedule Bookend Timers
// ============================================================================

fn timer_frame_start(mut t: ResMut<ScheduleTimers>) {
    t.frame_start = Some(Instant::now());
    t.acc_sim_input_ms = 0.0;
    t.acc_sim_move_ms = 0.0;
    t.acc_sim_combat_ms = 0.0;
    t.acc_sim_ai_ms = 0.0;
    t.acc_sim_kinetic_ms = 0.0;
    t.acc_sim_cleanup_ms = 0.0;
    t.fixed_ticks_this_frame = 0;
}

fn timer_update_begin(mut t: ResMut<ScheduleTimers>) {
    t.update_start = Some(Instant::now());
}

fn timer_post_update_begin(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.update_start.take() {
        t.last_update_ms = s.elapsed().as_secs_f64() * 1000.0;
    }
    t.post_update_start = Some(Instant::now());
}

fn timer_anim_begin(mut t: ResMut<ScheduleTimers>) {
    t.anim_start = Some(Instant::now());
}

fn timer_anim_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.anim_start.take() {
        t.last_anim_ms = s.elapsed().as_secs_f64() * 1000.0;
    }
}

fn timer_transform_begin(mut t: ResMut<ScheduleTimers>) {
    t.transform_start = Some(Instant::now());
}

fn timer_transform_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.transform_start.take() {
        t.last_transform_ms = s.elapsed().as_secs_f64() * 1000.0;
    }
}

fn timer_post_update_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.post_update_start.take() {
        t.last_post_update_ms = s.elapsed().as_secs_f64() * 1000.0;
    }
}

fn timer_sim_input_start(mut t: ResMut<ScheduleTimers>) {
    t.sim_input_start = Some(Instant::now());
    t.fixed_ticks_this_frame += 1;
}
fn timer_sim_input_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.sim_input_start.take() {
        t.acc_sim_input_ms += s.elapsed().as_secs_f64() * 1000.0;
    }
}
fn timer_sim_move_start(mut t: ResMut<ScheduleTimers>) {
    t.sim_move_start = Some(Instant::now());
}
fn timer_sim_move_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.sim_move_start.take() {
        t.acc_sim_move_ms += s.elapsed().as_secs_f64() * 1000.0;
    }
}
fn timer_sim_combat_start(mut t: ResMut<ScheduleTimers>) {
    t.sim_combat_start = Some(Instant::now());
}
fn timer_sim_combat_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.sim_combat_start.take() {
        t.acc_sim_combat_ms += s.elapsed().as_secs_f64() * 1000.0;
    }
}
fn timer_sim_ai_start(mut t: ResMut<ScheduleTimers>) {
    t.sim_ai_start = Some(Instant::now());
}
fn timer_sim_ai_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.sim_ai_start.take() {
        t.acc_sim_ai_ms += s.elapsed().as_secs_f64() * 1000.0;
    }
}
fn timer_sim_kinetic_start(mut t: ResMut<ScheduleTimers>) {
    t.sim_kinetic_start = Some(Instant::now());
}
fn timer_sim_kinetic_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.sim_kinetic_start.take() {
        t.acc_sim_kinetic_ms += s.elapsed().as_secs_f64() * 1000.0;
    }
}
fn timer_sim_cleanup_start(mut t: ResMut<ScheduleTimers>) {
    t.sim_cleanup_start = Some(Instant::now());
}
fn timer_sim_cleanup_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.sim_cleanup_start.take() {
        t.acc_sim_cleanup_ms += s.elapsed().as_secs_f64() * 1000.0;
    }
}

fn timer_frame_end(mut t: ResMut<ScheduleTimers>) {
    if let Some(s) = t.frame_start.take() {
        t.last_cpu_main_ms = s.elapsed().as_secs_f64() * 1000.0;
    }
}

// ============================================================================
// OS / Hardware Telemetry Readers (Linux)
// ============================================================================

fn read_proc_rss_mb() -> f64 {
    read_proc_status_kb("VmRSS:") / 1024.0
}

fn read_proc_hwm_mb() -> f64 {
    read_proc_status_kb("VmHWM:") / 1024.0
}

fn read_proc_status_kb(key: &str) -> f64 {
    let Ok(text) = std::fs::read_to_string("/proc/self/status") else {
        return 0.0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key)
            && let Some(num) = rest.split_whitespace().next()
            && let Ok(kb) = num.parse::<f64>()
        {
            return kb;
        }
    }
    0.0
}

fn read_drm_vram_used_mb() -> f64 {
    for card in 0..4 {
        let path = format!("/sys/class/drm/card{card}/device/mem_info_vram_used");
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(bytes) = text.trim().parse::<u64>()
        {
            return bytes as f64 / (1024.0 * 1024.0);
        }
    }
    0.0
}

/// Returns `(main_thread_cpu_ticks, total_process_cpu_ticks)` in Linux clock ticks (typically 100 Hz).
fn read_cpu_ticks() -> (u64, u64) {
    let proc_ticks = parse_stat_ticks("/proc/self/stat");
    let pid = std::process::id();
    let main_tid_path = format!("/proc/self/task/{pid}/stat");
    let main_ticks = parse_stat_ticks(&main_tid_path);
    (main_ticks, proc_ticks)
}

fn parse_stat_ticks(path: &str) -> u64 {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return 0;
    };
    let Some(rparen) = raw.rfind(')') else {
        return 0;
    };
    let fields: Vec<&str> = raw[rparen + 2..].split_whitespace().collect();
    // After `comm`, index 11 = utime, 12 = stime
    let utime = fields.get(11).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let stime = fields.get(12).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    utime + stime
}

fn find_seed_for_act1(base: u64, want_sunken_foundry: bool) -> u64 {
    let mut s = base;
    loop {
        if fastrand::Rng::with_seed(s).bool() == want_sunken_foundry {
            return s;
        }
        s = s.wrapping_add(1);
    }
}

// ============================================================================
// SystemParam Bundles
// ============================================================================

#[derive(SystemParam)]
struct BenchResources<'w> {
    time: Res<'w, Time<Real>>,
    game_state: Res<'w, State<GameState>>,
    assets: Option<Res<'w, GameAssets>>,
    audit: Res<'w, AssetAuditStats>,
    meshes: Res<'w, Assets<Mesh>>,
    layout: Res<'w, ArenaLayout>,
    stats: Res<'w, RunStats>,
    director: ResMut<'w, WaveDirector>,
    settings: ResMut<'w, UserSettings>,
    seed_override: ResMut<'w, BenchSeedOverride>,
    action_input: ResMut<'w, ActionInput>,
    input_buf: ResMut<'w, PlayerInputBuffer>,
    debris_pool: ResMut<'w, DebrisPool>,
    decal_pool: Res<'w, DecalPool>,
    vfx_pool: Res<'w, VfxParticlePool>,
    active_gk: Res<'w, ActiveGloryKill>,
    upgrades: Res<'w, ActiveUpgrades>,
    timers: Res<'w, ScheduleTimers>,
    tri_cache: ResMut<'w, MeshTriCache>,
    diagnostics: Res<'w, DiagnosticsStore>,
    coll_diag: Option<Res<'w, CollisionDiagnostics>>,
    solver_diag: Option<Res<'w, SolverDiagnostics>>,
    _spatial_diag: Option<Res<'w, SpatialQueryDiagnostics>>,
}

#[derive(SystemParam)]
struct BenchWriters<'w> {
    start_run: MessageWriter<'w, StartRunRequest>,
    advance_act: MessageWriter<'w, AdvanceActRequest>,
    sparks: MessageWriter<'w, SpawnSparks>,
    decals: MessageWriter<'w, SpawnDecal>,
    shockwaves: MessageWriter<'w, SpawnShockwave>,
    combat_lights: MessageWriter<'w, SpawnCombatLight>,
    blasts: MessageWriter<'w, RadialBlastMessage>,
    exit: MessageWriter<'w, AppExit>,
}

#[allow(clippy::type_complexity)]
#[derive(SystemParam)]
struct BenchQueries<'w, 's> {
    window_q: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    player_q: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Player,
            &'static mut Position,
            &'static mut LinearVelocity,
            &'static mut PlayerHealth,
        ),
        Without<Enemy>,
    >,
    enemy_q: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Enemy,
            &'static mut Position,
            &'static mut LinearVelocity,
            &'static mut Friction,
            &'static mut GravityScale,
        ),
    >,
    all_entities_q: Query<'w, 's, Entity>,
    arena_entities_q: Query<'w, 's, &'static ArenaEntity>,
    mesh_q: Query<
        'w,
        's,
        (
            &'static Mesh3d,
            Option<&'static ViewVisibility>,
            Option<&'static NotShadowCaster>,
            Option<&'static StaticMeshTriCount>,
        ),
    >,
    point_light_q: Query<'w, 's, (), With<PointLight>>,
    debris_q: Query<'w, 's, (), With<Debris>>,
    decal_q: Query<'w, 's, &'static EnvironmentalDecal>,
    vfx_q: Query<'w, 's, &'static VfxParticle>,
    ragdoll_q: Query<'w, 's, (), With<GloryKillRagdoll>>,
    tf_nan_q: Query<'w, 's, &'static GlobalTransform>,
}

// ============================================================================
// Main Benchmark State Machine
// ============================================================================

fn drive_benchmark_suite(
    mut commands: Commands,
    mut runner: ResMut<BenchRunner>,
    mut r: BenchResources,
    mut w: BenchWriters,
    mut q: BenchQueries,
) {
    if runner.exited {
        return;
    }

    let dt_real = r.time.delta_secs();
    let frame_ms = (dt_real as f64) * 1000.0;
    let (alloc_count, alloc_bytes) = crate::perf_alloc::take_delta();

    // Enforce benchmark window & quality overrides without mutating user save
    if r.settings.vsync || r.settings.graphics_quality != runner.cfg.quality {
        r.settings.vsync = false;
        r.settings.apply_quality_preset(runner.cfg.quality);
    }
    if let Ok(mut win) = q.window_q.single_mut()
        && win.present_mode != PresentMode::AutoNoVsync
    {
        win.present_mode = PresentMode::AutoNoVsync;
    }

    match runner.phase {
        BenchPhase::WaitMenu => {
            if *r.game_state.get() == GameState::MainMenu && r.assets.is_some() {
                runner.startup_to_main_menu_ms =
                    runner.cfg.startup_instant.elapsed().as_secs_f64() * 1000.0;
                runner.initial_rss_mb = read_proc_rss_mb();
                runner.initial_vram_mb = read_drm_vram_used_mb();
                info!(
                    "[BENCH] Assets ready in {:.1} ms (GLBs={}/{}, RSS={:.1} MB, VRAM={:.1} MB). Running {} scenarios...",
                    runner.startup_to_main_menu_ms,
                    r.audit.glbs_loaded,
                    r.audit.glbs_expected,
                    runner.initial_rss_mb,
                    runner.initial_vram_mb,
                    runner.queue.len()
                );
                if runner.queue.is_empty() {
                    runner.phase = BenchPhase::Done;
                } else {
                    runner.phase = BenchPhase::StartScenario;
                }
            }
        }

        BenchPhase::StartScenario => {
            if runner.current_idx >= runner.queue.len() {
                runner.phase = BenchPhase::Done;
                return;
            }
            let scenario = runner.queue[runner.current_idx];
            info!("[BENCH] === Starting {} ({}) ===", scenario.key(), scenario.label());
            runner.acc = ScenarioAccumulator::default();
            runner.phase_frames = 0;
            runner.phase_elapsed = 0.0;
            runner.action_accum = 0.0;
            runner.gk_count_done = 0;
            runner.gk_shot_taken = false;
            runner.screenshot_taken_this_scenario = false;
            runner.restart_cycle = 0;
            runner.restart_transition_times_ms.clear();
            runner.restart_leaked_entities = 0;
            runner.prev_run_id = r.stats.run_id;

            // Choose deterministic seed per scenario
            let seed = match scenario {
                ScenarioId::MapTwinCraterYard => find_seed_for_act1(0xB34C_0902, false),
                ScenarioId::MapSkybridgeCitadel | ScenarioId::HighSpeedGrapple => 0xB34C_0701,
                ScenarioId::MapPillarColosseum => 0xB34C_0904,
                _ => find_seed_for_act1(0xB34C_0001 + runner.current_idx as u64 * 17, true),
            };
            r.seed_override.0 = Some(seed);
            r.action_input.reset_all();
            r.action_input.external_control = true;

            runner.transition_start = Some(Instant::now());
            w.start_run.write(StartRunRequest {
                endless_continue: false,
            });
            runner.phase = BenchPhase::WaitMapReady;
        }

        BenchPhase::WaitMapReady => {
            runner.phase_frames += 1;
            let scenario = runner.queue[runner.current_idx];
            let needs_act = match scenario {
                ScenarioId::HighSpeedGrapple | ScenarioId::MapSkybridgeCitadel => {
                    Some(BiomeAct::Act2CryoVault)
                }
                ScenarioId::MapPillarColosseum => Some(BiomeAct::Act3ReactorCore),
                _ => None,
            };

            // Once Act 1 is active, transition to Act 2 or Act 3 if scenario targets it
            if *r.game_state.get() == GameState::Playing
                && r.stats.run_id != runner.prev_run_id
                && runner.phase_frames >= 3
            {
                if let Some(target_act) = needs_act
                    && r.layout.act != target_act
                {
                    runner.prev_run_id = r.stats.run_id;
                    runner.phase_frames = 0;
                    runner.transition_start = Some(Instant::now());
                    w.advance_act.write(AdvanceActRequest { target_act });
                    return;
                }
                if let Some(ts) = runner.transition_start.take() {
                    runner.acc.map_transition_ms = ts.elapsed().as_secs_f64() * 1000.0;
                }
                runner.phase = BenchPhase::SetupScenario;
                runner.phase_frames = 0;
            }
        }

        BenchPhase::SetupScenario => {
            let scenario = runner.queue[runner.current_idx];
            let Some(assets) = r.assets.as_deref() else {
                return;
            };
            let run_id = r.stats.run_id;

            // Suppress random WaveDirector spawns during controlled scenarios
            r.director.spawn_timer = 9999.0;
            r.director.remaining_to_spawn = 0;

            // Keep player invulnerable during benchmarks so runs never abort to GameOver
            if let Ok((_, mut player, mut ppos, mut pvel, mut hp)) = q.player_q.single_mut() {
                hp.max = 10_000.0;
                hp.current = 10_000.0;
                pvel.0 = Vec3::ZERO;
                let (spawn_p, yaw, pitch) = scenario_camera_pose(scenario, &r.layout);
                ppos.0 = spawn_p;
                player.yaw = yaw;
                player.pitch = pitch;
                r.action_input.target_yaw_pitch = Some(Vec2::new(yaw, pitch));
            }

            // Deterministic scenario entity setup
            let mut rng = fastrand::Rng::with_seed(0x5EED_0000 + runner.current_idx as u64);
            match scenario {
                ScenarioId::EmptyTraversal => {}
                ScenarioId::NormalCombat => {
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 18, 16.0, &mut rng);
                }
                ScenarioId::LargeEncounter => {
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 150, 38.0, &mut rng);
                }
                ScenarioId::MaxGore => {
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 12, 18.0, &mut rng);
                    // Fill debris pool to MAX_DEBRIS with gore gibs + debris
                    let mut spawned = 0usize;
                    while spawned < MAX_DEBRIS {
                        let angle = rng.f32() * std::f32::consts::TAU;
                        let dist = 4.0 + rng.f32() * 20.0;
                        let x = angle.cos() * dist;
                        let z = angle.sin() * dist;
                        let y = r.layout.ground_y_at(x, z) + 1.2;
                        spawn_gore_gib_burst(
                            &mut commands,
                            assets,
                            &mut r.debris_pool,
                            Vec3::new(x, y, z),
                            Vec3::new(0.0, 2.0, -4.0),
                            &[0, 1, 2, 3, 4, 5],
                            run_id,
                        );
                        spawned += 8;
                    }
                    // Fill decals to cap
                    let max_decals = runner.cfg.quality.max_decals();
                    for i in 0..max_decals {
                        let angle = (i as f32 / max_decals.max(1) as f32) * std::f32::consts::TAU;
                        let dist = 3.0 + (i % 7) as f32 * 3.0;
                        let x = angle.cos() * dist;
                        let z = angle.sin() * dist;
                        let y = r.layout.ground_y_at(x, z) + 0.5;
                        w.decals.write(SpawnDecal {
                            origin: Vec3::new(x, y, z),
                            radius: 1.4,
                            kind: if i % 3 == 0 {
                                DecalKind::Scorch
                            } else {
                                DecalKind::Blood
                            },
                        });
                    }
                }
                ScenarioId::MultiRagdolls => {
                    // 24 simultaneous active ragdoll corpses + 16 launched tumbling enemies
                    let kinds = [
                        EnemyKind::Swarmer,
                        EnemyKind::Brute,
                        EnemyKind::Stalker,
                        EnemyKind::Shieldbearer,
                        EnemyKind::Splitter,
                        EnemyKind::Phaser,
                    ];
                    for i in 0..24 {
                        let angle = (i as f32 / 24.0) * std::f32::consts::TAU;
                        let dist = 8.0 + (i % 4) as f32 * 4.5;
                        let x = angle.cos() * dist;
                        let z = angle.sin() * dist - 6.0;
                        let y = r.layout.ground_y_at(x, z);
                        let kind = kinds[i % kinds.len()];
                        let ent = spawn_enemy(&mut commands, assets, kind, false, Vec3::new(x, y, z), run_id);
                        let vel = Vec3::new(angle.cos() * 18.0, 11.0 + (i % 3) as f32 * 4.0, angle.sin() * 18.0);
                        let ang = Vec3::new(8.0, -6.0, 10.0);
                        commands
                            .entity(ent)
                            .remove::<Enemy>()
                            .insert((
                                GloryKillRagdoll {
                                    kind,
                                    splat_played: false,
                                    prev_speed: vel.length(),
                                    age: 0.0,
                                },
                                Debris { lifetime: 12.0 },
                                LockedAxes::new(),
                                LinearVelocity(vel),
                                AngularVelocity(ang),
                                GravityScale(2.7),
                                Friction::new(0.62),
                                Restitution::new(0.32),
                                LinearDamping(0.30),
                                AngularDamping(0.42),
                                CollisionLayers::new(GameLayer::Debris, [GameLayer::Arena]),
                            ));
                        r.debris_pool.entities.push_back(ent);
                    }
                    // Plus 16 live enemies we will launch on warmup frame 2
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 16, 16.0, &mut rng);
                }
                ScenarioId::RepeatedGloryKills => {
                    // Place 4 glory-ready enemies in a clean row directly in front of player
                    let kinds = [
                        EnemyKind::Swarmer,
                        EnemyKind::Brute,
                        EnemyKind::Stalker,
                        EnemyKind::Splitter,
                    ];
                    for (idx, kind) in kinds.iter().enumerate() {
                        let x = (idx as f32 - 1.5) * 2.8;
                        let z = 14.0 - (idx as f32) * 0.8;
                        let y = r.layout.ground_y_at(x, z);
                        spawn_enemy(&mut commands, assets, *kind, false, Vec3::new(x, y, z), run_id);
                    }
                }
                ScenarioId::HighSpeedGrapple => {
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 16, 26.0, &mut rng);
                }
                ScenarioId::PhysicsChainReaction => {
                    // Dense cluster of 48 enemies + 12 explosive barrels centered at (0, y, -4)
                    for i in 0..48 {
                        let ring = (i / 12) as f32;
                        let a = ((i % 12) as f32 / 12.0) * std::f32::consts::TAU + ring * 0.25;
                        let rad = 3.2 + ring * 2.6;
                        let x = a.cos() * rad;
                        let z = -4.0 + a.sin() * rad;
                        let y = r.layout.ground_y_at(x, z);
                        let kind = match i % 6 {
                            0 => EnemyKind::VolatileOrb,
                            1 => EnemyKind::Brute,
                            2 => EnemyKind::Stalker,
                            3 => EnemyKind::Splitter,
                            _ => EnemyKind::Swarmer,
                        };
                        spawn_enemy(&mut commands, assets, kind, i % 9 == 0, Vec3::new(x, y, z), run_id);
                    }
                    for i in 0..12 {
                        let a = (i as f32 / 12.0) * std::f32::consts::TAU;
                        let x = a.cos() * 5.0;
                        let z = -4.0 + a.sin() * 5.0;
                        let y = r.layout.ground_y_at(x, z);
                        spawn_single_barrel(
                            &mut commands,
                            assets,
                            None,
                            Vec3::new(x, y, z),
                            run_id,
                            false,
                        );
                    }
                }
                ScenarioId::MapSunkenFoundry
                | ScenarioId::MapTwinCraterYard
                | ScenarioId::MapSkybridgeCitadel
                | ScenarioId::MapPillarColosseum => {
                    // Deterministic 36-enemy battlefield visible from the overlook vantage
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 36, 30.0, &mut rng);
                }
                ScenarioId::ExtendedRestarts => {
                    runner.restart_rss_start = read_proc_rss_mb();
                    runner.restart_vram_start = read_drm_vram_used_mb();
                    spawn_ring_enemies(&mut commands, assets, &r.layout, run_id, 24, 24.0, &mut rng);
                }
            }

            runner.phase = BenchPhase::Warmup;
            runner.phase_frames = 0;
            runner.phase_elapsed = 0.0;
        }

        BenchPhase::Warmup => {
            runner.phase_frames += 1;
            runner.phase_elapsed += dt_real;
            if frame_ms > runner.acc.warmup_max_ms {
                runner.acc.warmup_max_ms = frame_ms;
            }
            let scenario = runner.queue[runner.current_idx];

            // Keep static overlook scenes locked at exact pose for clean screenshot capture
            if is_map_overlook(scenario)
                && let Ok((_, mut player, mut ppos, mut pvel, _)) = q.player_q.single_mut()
            {
                let (spawn_p, yaw, pitch) = scenario_camera_pose(scenario, &r.layout);
                ppos.0 = spawn_p;
                pvel.0 = Vec3::ZERO;
                player.yaw = yaw;
                player.pitch = pitch;
                r.action_input.move_axis = Vec2::ZERO;
                r.action_input.target_yaw_pitch = Some(Vec2::new(yaw, pitch));
            }

            // Launch live enemies in MultiRagdolls once scene instances are bound
            if scenario == ScenarioId::MultiRagdolls && runner.phase_frames == 8 {
                for (idx, (_, mut enemy, pos, mut vel, mut fric, mut grav)) in
                    q.enemy_q.iter_mut().enumerate()
                {
                    let a = (idx as f32 / 16.0) * std::f32::consts::TAU;
                    let launch_v = Vec3::new(a.cos() * 32.0, 12.0, a.sin() * 32.0);
                    vel.0 = launch_v;
                    launch_enemy_state(
                        &mut enemy,
                        &mut fric,
                        &mut grav,
                        launch_v,
                        &r.upgrades,
                        3,
                        true,
                    );
                    let _ = pos;
                }
            }

            // Mark enemies glory-ready in RepeatedGloryKills
            if scenario == ScenarioId::RepeatedGloryKills && runner.phase_frames == 8 {
                for (_, mut enemy, _, _, _, _) in &mut q.enemy_q {
                    enemy.enter_glory_ready(20.0);
                }
            }

            // Trigger chain reaction blast on frame 12 of warmup so we capture both spike & sustained chaos
            if scenario == ScenarioId::PhysicsChainReaction && runner.phase_frames == 12 {
                w.blasts.write(RadialBlastMessage {
                    origin: Vec3::new(0.0, r.layout.ground_y_at(0.0, -4.0) + 1.0, -4.0),
                    radius: 14.0,
                    speed: 58.0,
                    launches_brutes: true,
                    style: ShockwaveStyle::Overdrive,
                    play_explosion_sfx: false,
                    chain_depth: 1,
                    source: BlastSource::MeteorSlam,
                    is_overdrive: true,
                });
            }

            // Capture deterministic reference screenshot at end of warmup for overlook maps
            if is_map_overlook(scenario)
                && runner.phase_frames == 18
                && !runner.screenshot_taken_this_scenario
            {
                runner.screenshot_taken_this_scenario = true;
                if let Some(dir) = &runner.cfg.shots_dir {
                    let _ = std::fs::create_dir_all(dir);
                    let path = dir.join(format!("{}.png", scenario.key()));
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(path));
                }
            }

            if runner.phase_frames >= 25 {
                let (m_ticks, p_ticks) = read_cpu_ticks();
                runner.acc.start_proc_cpu_ticks = Some((m_ticks, p_ticks, Instant::now()));
                runner.phase = BenchPhase::Measure;
                runner.phase_frames = 0;
                runner.phase_elapsed = 0.0;
            }
        }

        BenchPhase::Measure => {
            runner.phase_frames += 1;
            runner.phase_elapsed += dt_real;
            runner.action_accum += dt_real;
            let scenario = runner.queue[runner.current_idx];

            // Prevent wave director from spawning unexpected waves
            r.director.spawn_timer = 9999.0;
            r.director.remaining_to_spawn = 0;

            // Keep player alive
            if let Ok((_, _, _, _, mut hp)) = q.player_q.single_mut() {
                hp.current = hp.max;
            }

            // Drive deterministic scripted inputs per scenario
            drive_scenario_workload(
                scenario,
                &mut runner,
                &mut commands,
                &mut r,
                &mut w,
                &mut q,
                dt_real,
            );

            // Record full per-frame telemetry sample
            record_frame_sample(
                &mut runner.acc,
                frame_ms,
                alloc_count,
                alloc_bytes,
                &mut r,
                &q,
            );

            let done = match scenario {
                ScenarioId::ExtendedRestarts => runner.restart_cycle >= 6 && runner.phase_frames >= 45,
                _ => runner.phase_elapsed >= scenario.target_duration_secs() && runner.phase_frames >= 60,
            };

            if done {
                if scenario == ScenarioId::ExtendedRestarts {
                    let rss_end = read_proc_rss_mb();
                    let vram_end = read_drm_vram_used_mb();
                    let mean_trans = mean(&runner.restart_transition_times_ms);
                    let rss_start = runner.restart_rss_start;
                    let vram_start = runner.restart_vram_start;
                    let leaked = runner.restart_leaked_entities;
                    runner.acc.map_transition_ms = mean_trans;
                    runner.acc.extra_notes.push(format!(
                        "6 restarts + 3 acts: rss {:.1}->{:.1} MB (delta {:+.1} MB), vram {:.1}->{:.1} MB (delta {:+.1} MB), mean_transition={:.1}ms, leaked_entities={}",
                        rss_start,
                        rss_end,
                        rss_end - rss_start,
                        vram_start,
                        vram_end,
                        vram_end - vram_start,
                        mean_trans,
                        leaked,
                    ));
                }

                let rep = finalize_scenario_report(
                    scenario,
                    &runner.acc,
                    runner.initial_vram_mb,
                );
                info!(
                    "[BENCH] DONE {:26} | {:6.1} FPS | med {:5.2}ms p95 {:5.2}ms p99 {:5.2}ms max {:6.2}ms | 1% {:5.1} FPS | CPU {:5.2}ms GPU {:5.2}ms | visMesh {:4.0} tris {:7.0} | allocs {:6.0}/f | RSS {:5.0}MB VRAM {:5.0}MB",
                    rep.id,
                    rep.avg_fps,
                    rep.median_frame_ms,
                    rep.p95_frame_ms,
                    rep.p99_frame_ms,
                    rep.max_frame_ms,
                    rep.low_1pct_fps,
                    rep.mean_cpu_main_ms,
                    rep.mean_gpu_ms,
                    rep.render_stats.mean_visible_meshes,
                    rep.render_stats.mean_visible_triangles,
                    rep.memory.mean_allocs_per_frame,
                    rep.memory.mean_rss_mb,
                    rep.memory.mean_vram_mb,
                );
                runner.reports.push(rep);
                runner.current_idx += 1;
                if runner.current_idx >= runner.queue.len() {
                    runner.phase = BenchPhase::Done;
                } else {
                    runner.phase = BenchPhase::StartScenario;
                }
            }
        }

        BenchPhase::Done => {
            runner.exited = true;
            r.action_input.reset_all();
            r.seed_override.0 = None;

            let profile_name = if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            };
            let unix_now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            let suite = BenchmarkSuiteReport {
                timestamp_unix: unix_now,
                profile: profile_name.to_string(),
                quality: runner.cfg.quality.label().to_string(),
                resolution: [runner.cfg.resolution.0, runner.cfg.resolution.1],
                alloc_tracking: crate::perf_alloc::ENABLED,
                startup_to_main_menu_ms: runner.startup_to_main_menu_ms,
                initial_rss_mb: runner.initial_rss_mb,
                initial_vram_mb: runner.initial_vram_mb,
                final_rss_mb: read_proc_rss_mb(),
                peak_hwm_mb: read_proc_hwm_mb(),
                final_vram_mb: read_drm_vram_used_mb(),
                assets_loaded_glbs: r.audit.glbs_loaded,
                scenarios: runner.reports.clone(),
            };

            if let Some(parent) = runner.cfg.out_path.parent()
                && !parent.as_os_str().is_empty()
            {
                let _ = std::fs::create_dir_all(parent);
            }
            match serde_json::to_string_pretty(&suite) {
                Ok(json) => {
                    if let Err(err) = std::fs::write(&runner.cfg.out_path, json) {
                        error!("[BENCH] Failed to write {}: {err}", runner.cfg.out_path.display());
                    } else {
                        info!(
                            "[BENCH] Saved complete benchmark report to {}",
                            runner.cfg.out_path.display()
                        );
                    }
                }
                Err(err) => error!("[BENCH] JSON serialization failed: {err}"),
            }

            w.exit.write(AppExit::Success);
        }
    }
}

