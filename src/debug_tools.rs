use crate::{
    anim::{EnemyAnimController, PlayerAnimMachine},
    arena::{ArenaLayout, ArenaTerminal, AuthoredColliderDebug, RicochetSurfaceKind},
    assets::BoundAnimationPlayer,
    combat::DebrisPool,
    enemies::Enemy,
    player::Player,
    state::GameState,
    vertical::{FormationSupportGraph, SurfaceShape},
    vertical_enemies::VerticalEnemyTelemetry,
    vertical_player::PlayerParkourState,
    vfx::{DecalPool, VfxParticlePool},
};
use avian3d::prelude::*;
use bevy::{
    prelude::*,
    render::view::window::screenshot::{Screenshot, save_to_disk},
};

/// Development-only debugging and validation overlay (`#[cfg(feature = "dev")]`).
/// Completely omitted from release builds.
///
/// Hotkeys (while playing):
/// - `F5`: Toggle authored map collision geometry wireframes (cyan=ricochet, yellow=guard, green=trimesh)
/// - `F6`: Toggle tactical markers (spawns, encounter zones, grapple anchors, terminals, portal socket)
/// - `F7`: Toggle enemy navigation routes, ramp waypoints, and solid obstacle footprints
/// - `F8`: Toggle live performance & entity telemetry HUD (frame ms, FPS, entity/enemy/debris/decal counts)
/// - `F9`: Capture a PNG screenshot of the primary window into `dev_captures/`
#[derive(Resource, Default, Debug)]
pub struct DevDebugState {
    pub show_colliders: bool,
    pub show_markers: bool,
    pub show_navigation: bool,
    pub show_perf_hud: bool,
    pub smooth_frame_ms: f32,
    pub screenshot_counter: u32,
}

#[derive(Component)]
struct DevPerfHudRoot;

#[derive(Component)]
struct DevPerfHudText;

pub struct DevDebugToolsPlugin;

impl Plugin for DevDebugToolsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DevDebugState>()
            .add_systems(Startup, setup_dev_perf_hud)
            .add_systems(
                Update,
                (
                    toggle_dev_debug_hotkeys,
                    draw_collider_debug_gizmos,
                    draw_marker_debug_gizmos,
                    draw_navigation_debug_gizmos,
                    update_dev_perf_hud,
                )
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

fn setup_dev_perf_hud(mut commands: Commands) {
    commands
        .spawn((
            Name::new("DevPerfHudRoot"),
            DevPerfHudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                bottom: Val::Px(12.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.78)),
            Visibility::Hidden,
            GlobalZIndex(900),
        ))
        .with_children(|p| {
            p.spawn((
                DevPerfHudText,
                Text::new("DEV TELEMETRY [F5:COL F6:MRK F7:NAV F8:PERF F4:GK]"),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(Color::srgb(0.65, 0.96, 0.85)),
            ));
        });
}

fn toggle_dev_debug_hotkeys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut dbg: ResMut<DevDebugState>,
    mut hud_q: Query<&mut Visibility, With<DevPerfHudRoot>>,
) {
    if keys.just_pressed(KeyCode::F5) {
        dbg.show_colliders = !dbg.show_colliders;
        info!("[DEV DEBUG] Collider wireframes: {}", dbg.show_colliders);
    }
    if keys.just_pressed(KeyCode::F6) {
        dbg.show_markers = !dbg.show_markers;
        info!("[DEV DEBUG] Map tactical markers: {}", dbg.show_markers);
    }
    if keys.just_pressed(KeyCode::F7) {
        dbg.show_navigation = !dbg.show_navigation;
        info!("[DEV DEBUG] Navigation & obstacle debug: {}", dbg.show_navigation);
    }
    if keys.just_pressed(KeyCode::F8) {
        dbg.show_perf_hud = !dbg.show_perf_hud;
        if let Ok(mut vis) = hud_q.single_mut() {
            *vis = if dbg.show_perf_hud {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
        info!("[DEV DEBUG] Perf telemetry HUD: {}", dbg.show_perf_hud);
    }
    if keys.just_pressed(KeyCode::F9) {
        dbg.screenshot_counter += 1;
        let _ = std::fs::create_dir_all("dev_captures");
        let path = format!("dev_captures/shot_{:03}.png", dbg.screenshot_counter);
        info!("[DEV DEBUG] Capturing screenshot -> {path}");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
}

fn draw_collider_debug_gizmos(
    dbg: Res<DevDebugState>,
    mut gizmos: Gizmos,
    q: Query<(&Transform, &AuthoredColliderDebug)>,
) {
    if !dbg.show_colliders {
        return;
    }
    for (tf, col) in &q {
        let color = if col.is_trimesh {
            Color::srgba(0.25, 0.95, 0.35, 0.85)
        } else {
            match col.kind {
                RicochetSurfaceKind::Ricochet => Color::srgba(0.18, 0.82, 1.0, 0.75),
                RicochetSurfaceKind::Guard => Color::srgba(1.0, 0.82, 0.16, 0.85),
            }
        };
        let scaled = Transform {
            translation: tf.translation,
            rotation: tf.rotation,
            scale: col.size,
        };
        gizmos.cube(scaled, color);
    }
}

