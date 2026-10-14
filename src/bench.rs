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

