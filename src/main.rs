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

