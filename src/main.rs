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

