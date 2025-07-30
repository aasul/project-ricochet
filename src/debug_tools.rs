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

fn draw_marker_debug_gizmos(
    dbg: Res<DevDebugState>,
    layout: Res<ArenaLayout>,
    mut gizmos: Gizmos,
    term_q: Query<(&Transform, &ArenaTerminal)>,
) {
    if !dbg.show_markers {
        return;
    }
    // Player spawn
    gizmos.sphere(
        Isometry3d::from_translation(layout.player_spawn + Vec3::Y * 0.9),
        0.7,
        Color::srgb(0.2, 1.0, 0.35),
    );
    // Encounter zones color-coded by role
    for enc in &layout.encounter_zones {
        let col = match enc.role.as_str() {
            "boss" => Color::srgb(1.0, 0.14, 0.25),
            "heavy" => Color::srgb(1.0, 0.56, 0.10),
            "ranged" => Color::srgb(0.75, 0.32, 1.0),
            _ => Color::srgb(0.28, 0.88, 1.0),
        };
        gizmos.circle(
            Isometry3d::new(
                enc.position + Vec3::Y * 0.2,
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            ),
            2.2,
            col,
        );
        gizmos.line(enc.position, enc.position + Vec3::Y * 3.5, col);
    }
    // Grapple anchors
    for &gr in &layout.grapple_anchors {
        gizmos.sphere(
            Isometry3d::from_translation(gr),
            0.95,
            Color::srgb(0.15, 0.95, 1.0),
        );
    }
    // Vertical combat surfaces, ledges, stacking zones & PK_Grapple_Transfer
    if let Some(gt) = layout.vertical_grapple_transfer {
        gizmos.sphere(Isometry3d::from_translation(gt), 1.2, Color::srgb(1.0, 0.25, 0.95));
    }
    for surf in &layout.climb_surfaces {
        match surf.shape {
            SurfaceShape::Cylinder {
                origin,
                radius_m,
                min_y,
                max_y,
                ..
            } => {
                for y in [min_y, (min_y + max_y) * 0.5, max_y] {
                    gizmos.circle(
                        Isometry3d::new(
                            Vec3::new(origin.x, y, origin.z),
                            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                        ),
                        radius_m + 0.05,
                        Color::srgb(1.0, 0.45, 0.9),
                    );
                }
            }
            SurfaceShape::Planar {
                center,
                normal,
                tangent_u,
                half_width,
                min_y,
                max_y,
            } => {
                let col = if surf.allows_wall_run {
                    Color::srgb(0.25, 0.95, 1.0)
                } else {
                    Color::srgb(0.95, 0.4, 0.85)
                };
                let bl = Vec3::new(center.x - tangent_u.x * half_width, min_y, center.z - tangent_u.z * half_width);
                let br = Vec3::new(center.x + tangent_u.x * half_width, min_y, center.z + tangent_u.z * half_width);
                let tr = Vec3::new(br.x, max_y, br.z);
                let tl = Vec3::new(bl.x, max_y, bl.z);
                gizmos.line(bl, br, col);
                gizmos.line(br, tr, col);
                gizmos.line(tr, tl, col);
                gizmos.line(tl, bl, col);
                gizmos.line(center, center + normal * 0.8, col);
            }
        }
    }
    for ledge in &layout.ledges {
        let col = if ledge.can_vault {
            Color::srgb(1.0, 0.92, 0.2)
        } else {
            Color::srgb(0.35, 1.0, 0.65)
        };
        gizmos.line(ledge.edge_a, ledge.edge_b, col);
        gizmos.sphere(Isometry3d::from_translation(ledge.mantle_target), 0.22, col);
    }
    for sz in &layout.stacking_zones {
        gizmos.cube(
            Transform::from_translation(sz.stacking_center).with_scale(sz.stacking_size),
            Color::srgba(1.0, 0.55, 0.15, 0.8),
        );
    }
    // Portal socket
    if let Some(ps) = layout.portal_socket {
        gizmos.circle(
            Isometry3d::new(
                ps + Vec3::Y * 0.25,
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            ),
            3.2,
            Color::srgb(0.45, 1.0, 0.95),
        );
    }
    // Interactive terminals
    for (tf, term) in &term_q {
        let col = if term.cooldown <= 0.0 {
            Color::srgb(0.2, 1.0, 0.65)
        } else {
            Color::srgb(0.95, 0.3, 0.2)
        };
        gizmos.sphere(Isometry3d::from_translation(tf.translation), 0.55, col);
    }
}

fn draw_navigation_debug_gizmos(
    dbg: Res<DevDebugState>,
    layout: Res<ArenaLayout>,
    formation_graph: Res<FormationSupportGraph>,
    mut gizmos: Gizmos,
    enemy_q: Query<(Entity, &Position, &Rotation, &LinearVelocity, &Enemy, &EnemyAnimController)>,
) {
    if !dbg.show_navigation {
        return;
    }
    // Authored ramps
    for r in &layout.ramps {
        gizmos.line(
            r.low_pt + Vec3::Y * 0.3,
            r.high_pt + Vec3::Y * 0.3,
            Color::srgb(0.25, 1.0, 0.45),
        );
    }
    // Authored tactical nav lanes
    for lane in &layout.nav_lanes {
        let col = if lane.kind == "grapple_and_jump" {
            Color::srgb(0.95, 0.35, 1.0)
        } else {
            Color::srgb(0.35, 0.78, 1.0)
        };
        for pair in lane.waypoints.windows(2) {
            gizmos.line(pair[0] + Vec3::Y * 0.35, pair[1] + Vec3::Y * 0.35, col);
        }
    }
    // Solid obstacle footprints
    for obs in &layout.solid_obstacles {
        let tf = Transform::from_xyz(obs.center.x, 1.1, obs.center.y)
            .with_rotation(Quat::from_rotation_y(obs.yaw))
            .with_scale(Vec3::new(obs.half_extents.x * 2.0, 2.2, obs.half_extents.y * 2.0));
        gizmos.cube(tf, Color::srgba(1.0, 0.35, 0.2, 0.5));
    }
    // Live enemy facing & velocity vectors + directed support formation edges
    for (_ent, pos, rot, vel, _enemy, _ctrl) in &enemy_q {
        let fwd = rot.0 * Vec3::NEG_Z;
        gizmos.line(pos.0, pos.0 + fwd * 2.0, Color::srgb(1.0, 0.9, 0.2));
        gizmos.line(pos.0, pos.0 + vel.0 * 0.25, Color::srgb(0.2, 1.0, 0.85));
    }
    for res in formation_graph.iter_reservations() {
        if let (Ok((_, c_pos, _, _, _, _)), Ok((_, s_pos, _, _, _, _))) =
            (enemy_q.get(res.climber), enemy_q.get(res.support))
        {
            gizmos.line(
                c_pos.0 + Vec3::Y * 0.4,
                s_pos.0 + Vec3::Y * 0.8,
                Color::srgb(1.0, 0.45, 0.1),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_dev_perf_hud(
    time: Res<Time<Real>>,
    mut dbg: ResMut<DevDebugState>,
    layout: Res<ArenaLayout>,
    debris: Res<DebrisPool>,
    vfx: Res<VfxParticlePool>,
    decals: Res<DecalPool>,
    formation_graph: Res<FormationSupportGraph>,
    vert_enemy_tel: Res<VerticalEnemyTelemetry>,
    all_entities: Query<Entity>,
    enemy_q: Query<(), With<Enemy>>,
    player_q: Query<(&Position, &LinearVelocity, Option<&PlayerParkourState>), With<Player>>,
    vm_q: Query<(&PlayerAnimMachine, Option<&BoundAnimationPlayer>)>,
    mut text_q: Query<&mut Text, With<DevPerfHudText>>,
) {
    let dt_ms = time.delta_secs() * 1000.0;
    if dbg.smooth_frame_ms <= 0.01 {
        dbg.smooth_frame_ms = dt_ms;
    } else {
        dbg.smooth_frame_ms = dbg.smooth_frame_ms * 0.92 + dt_ms * 0.08;
    }
    if !dbg.show_perf_hud {
        return;
    }
    let Ok(mut txt) = text_q.single_mut() else {
        return;
    };
    let fps = if dbg.smooth_frame_ms > 0.01 {
        1000.0 / dbg.smooth_frame_ms
    } else {
        0.0
    };
    let map_name = layout
        .authored_map
        .as_ref()
        .map(|m| m.title.as_str())
        .unwrap_or("PROCEDURAL");
    let (p_speed, p_y, pk_mode, contact_on) = player_q
        .single()
        .map(|(p, v, pk)| {
            (
                Vec2::new(v.x, v.z).length(),
                p.0.y,
                pk.map(|s| format!("{:?}", s.mode)).unwrap_or_else(|| "None".into()),
                pk.map(|s| s.contact_gauntlets_active).unwrap_or(false),
            )
        })
        .unwrap_or((0.0, 0.0, "None".into(), false));
    let vm_prio = vm_q
        .single()
        .map(|(m, _)| format!("{:?}", m.active_priority))
        .unwrap_or_else(|_| "None".into());
    txt.0 = format!(
        "MAP: {map_name} ({:?}) | {:.2}ms ({:.0} FPS)\nENTITIES: {} | ENEMIES: {} | DEBRIS: {} | VFX: {} | DECALS: {}\nPLAYER: spd={:.1}m/s y={:.2}m | PK: {pk_mode} (contact={contact_on}) | VM: {vm_prio} | FORM_EDGES: {} | LODS: {} | [F4:GK F5:COL F6:MRK F7:NAV F8:HUD]",
        layout.archetype,
        dbg.smooth_frame_ms,
        fps,
        all_entities.iter().count(),
        enemy_q.iter().count(),
        debris.entities.len(),
        vfx.entities.len(),
        decals.entities.len(),
        p_speed,
        p_y,
        formation_graph.active_edge_count(),
        vert_enemy_tel.active_lod_swaps,
    );
}
