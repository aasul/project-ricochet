#![cfg_attr(
    all(
        target_os = "windows",
        not(any(feature = "dev", feature = "dev_stage"))
    ),
    windows_subsystem = "windows"
)]

mod anim;
mod arena;
mod assets;
mod audio;
mod balance;
#[cfg(any(test, feature = "dev"))]
mod balance_sim;
mod bench;
mod combat;
#[cfg(feature = "dev")]
mod debug_tools;
#[cfg(feature = "dev_stage")]
mod dev_stage;
mod enemies;
mod glory_kill;
mod milestone;
mod perf_alloc;
mod player;
mod quests;
mod roadmap;
mod save;
mod showcase;
mod state;
mod ui;
mod ui_assets;
mod upgrades;
#[cfg(feature = "dev")]
mod verify;
mod vertical;
mod vertical_enemies;
mod vertical_player;
mod vfx;

use avian3d::prelude::*;
#[cfg(feature = "dev")]
use bevy::remote::{RemotePlugin, http::RemoteHttpPlugin};
use bevy::{
    asset::AssetPlugin,
    prelude::*,
    window::{MonitorSelection, WindowMode, WindowResolution},
};

fn resolve_assets_dir() -> String {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let candidate = dir.join("assets");
        if cfg!(all(
            target_os = "windows",
            not(any(feature = "dev", feature = "dev_stage"))
        )) || candidate.is_dir()
        {
            return candidate.to_string_lossy().into_owned();
        }
    }
    "assets".into()
}

fn parse_resolution(args: &[String]) -> (u32, u32) {
    let mut i = 1;
    while i < args.len() {
        let val = if args[i] == "--resolution" {
            args.get(i + 1).map(String::as_str)
        } else {
            args[i].strip_prefix("--resolution=")
        };
        if let Some(spec) = val
            && let Some((w_str, h_str)) = spec.split_once('x').or_else(|| spec.split_once('X'))
            && let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>())
            && w >= 640
            && h >= 480
        {
            return (w, h);
        }
        i += 1;
    }
    (1600, 900)
}

fn main() -> AppExit {
    let startup_instant = std::time::Instant::now();
    let args: Vec<String> = std::env::args().collect();
    #[cfg(feature = "dev")]
    if args.iter().any(|a| a == "--balance-sim") {
        let report = balance_sim::run_deterministic_balance_sim();
        balance_sim::print_balance_sim_report(&report);
        if let Ok(json) = serde_json::to_string_pretty(&report) {
            let _ = std::fs::create_dir_all("dev_captures");
            let _ = std::fs::write("dev_captures/balance_sim_report.json", json);
        }
        return AppExit::Success;
    }
    #[cfg(feature = "dev")]
    let verify_mode = args.iter().any(|a| a == "--verify");
    #[cfg(feature = "dev")]
    let playtest_balance_mode = args.iter().any(|a| a == "--playtest-balance");
    let (win_w, win_h) = parse_resolution(&args);
    let fullscreen = args.iter().any(|a| a == "--fullscreen");
    let showcase_cfg = showcase::ShowcaseLaunchConfig::from_args(&args);
    let bench_cfg = bench::BenchLaunchConfig::from_args(&args, (win_w, win_h), startup_instant);

    let assets_dir = resolve_assets_dir();
    let milestone_registry = milestone::MilestoneRegistry::load_from_assets_dir(&assets_dir);
    let vertical_registry = vertical::VerticalRegistry::load_from_assets_dir(&assets_dir);
    let roadmap_manifest = roadmap::RoadmapManifest::load(&assets_dir);
    let roadmap_modules = roadmap::modules::ModulePlugin::from_args(&args, &assets_dir);

    let mut app = App::new();

    app.insert_resource(milestone_registry);
    app.insert_resource(vertical_registry);

    app.add_plugins((
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(AssetPlugin {
                file_path: assets_dir,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "PROJECT RICOCHET".into(),
                    resolution: WindowResolution::new(win_w, win_h),
                    mode: if fullscreen {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                    } else {
                        WindowMode::Windowed
                    },
                    ..default()
                }),
                ..default()
            }),
        PhysicsPlugins::default(),
        roadmap::RoadmapPlugin {
            manifest: roadmap_manifest,
        },
    ));
    app.add_plugins(roadmap::collapse::CollapsePlugin::from_args(&args));
    app.add_plugins(roadmap_modules);

    #[cfg(feature = "dev")]
    app.add_plugins((
        RemotePlugin::default(),
        RemoteHttpPlugin::default(),
        debug_tools::DevDebugToolsPlugin,
        balance_sim::BalanceTelemetryPlugin,
        balance_sim::BalancePlaytestPlugin {
            enabled: playtest_balance_mode,
        },
        verify::VerifyPlugin {
            auto_run: verify_mode,
        },
    ));
    #[cfg(feature = "dev")]
    if args.iter().any(|arg| arg == "--verify-symbiote") {
        app.add_plugins(roadmap::symbiote::verify::SymbioteVerification);
    }
    #[cfg(feature = "dev")]
    if args.iter().any(|arg| arg == "--verify-parasite") {
        app.add_plugins(roadmap::parasite::verify::ParasiteVerification);
    }

    app.add_plugins((
        balance::BalancePlugin,
        state::StatePlugin,
        save::SavePlugin,
        assets::GameAssetsPlugin,
        audio::GameAudioPlugin,
        arena::ArenaPlugin,
        player::PlayerPlugin,
        vertical_player::VerticalPlayerPlugin,
        upgrades::UpgradesPlugin,
        quests::QuestsPlugin,
        vfx::VfxPlugin,
    ));
    app.add_plugins((
        enemies::EnemiesPlugin,
        vertical_enemies::VerticalEnemiesPlugin,
        glory_kill::GloryKillPlugin,
        combat::CombatPlugin,
        ui::UiPlugin,
        showcase::ShowcasePlugin {
            launch: showcase_cfg,
        },
    ));

    #[cfg(feature = "dev_stage")]
    app.add_plugins(dev_stage::DevStagePlugin);

    if bench_cfg.enabled {
        app.add_plugins(bench::BenchPlugin { config: bench_cfg });
    }

    app.run()
}
