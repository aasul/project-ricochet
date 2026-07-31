use super::{RoadmapAsset, RoadmapManifest, WorldAsset, WorldAssetRoot};
use crate::{
    arena::{ArenaLayout, GrappleAnchor, NavLaneSpec},
    state::{ArenaEntity, GameLayer, RunStats, SimSet},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::Deserialize;
use std::path::Path;

const CAPSULE_RADIUS: f32 = 0.45;
const CAPSULE_HEIGHT: f32 = 1.0;
const FLOOR_STEP: f32 = 0.025;
const ENTRY_LENGTH: f32 = 3.0;
const PLAYER_HALF_HEIGHT: f32 = CAPSULE_RADIUS + CAPSULE_HEIGHT * 0.5;

#[derive(Clone, Deserialize)]
pub(super) struct Port {
    id: String,
    origin: Vec3,
    forward: Vec3,
    profile: String,
    width_m: f32,
    height_m: f32,
}

impl Port {
    fn matches(&self, other: &Self) -> bool {
        self.profile == other.profile
            && self.forward.dot(other.forward) < -0.999
            && (self.width_m - other.width_m).abs() < 0.001
            && (self.height_m - other.height_m).abs() < 0.001
            && self.width_m >= 2.0 * CAPSULE_RADIUS
            && self.height_m >= CAPSULE_HEIGHT + 2.0 * CAPSULE_RADIUS
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct SpawnRegion {
    id: String,
    size_m: Vec3,
}

#[derive(Clone, Deserialize)]
struct Recipe {
    id: String,
    base_arena: String,
    modules: Vec<String>,
}

#[derive(Resource, Deserialize, Clone)]
struct Recipes {
    configurations: Vec<Recipe>,
}

pub struct ModulePlugin(Option<Recipes>, bool);

impl ModulePlugin {
    pub fn from_args(args: &[String], assets_dir: &str) -> Self {
        if !args.iter().any(|arg| arg == "--roadmap-modules") {
            return Self(None, false);
        }
        let path = Path::new(assets_dir).join("roadmap/map_variants.json");
        let recipes = std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|error| error.to_string()));
        match recipes {
            Ok(recipes) => Self(Some(recipes), args.iter().any(|arg| arg == "--verify")),
            Err(error) => {
                warn!(
                    "Cannot load optional room recipes from {}: {error}",
                    path.display()
                );
                Self(None, false)
            }
        }
    }
}

impl Plugin for ModulePlugin {
    fn build(&self, app: &mut App) {
        if let Some(recipes) = &self.0 {
            app.insert_resource(recipes.clone())
                .init_resource::<ModuleLayouts>()
                .add_systems(Startup, load_layouts)
                .add_systems(FixedUpdate, place_modules.in_set(SimSet::Cleanup));
            if self.1 {
                app.add_systems(FixedUpdate, audit_installed_route.in_set(SimSet::Cleanup));
            }
        }
    }
}

#[derive(Resource, Default)]
struct ModuleLayouts(Vec<ModuleLayout>);

struct ModuleLayout {
    recipe: Recipe,
    rooms: Vec<Room>,
    entry: Vec3,
    end: Vec3,
}

struct Room {
    scene: Handle<WorldAsset>,
    collider: Collider,
    offset: Vec3,
    size: Vec3,
    grapple: Option<Vec3>,
    spawn_points: Vec<Vec3>,
}

fn player_center(point: Vec3) -> Vec3 {
    point + Vec3::Y * (PLAYER_HALF_HEIGHT + 0.06)
}

impl ModuleLayout {
    fn load(recipe: &Recipe, manifest: &RoadmapManifest, server: &AssetServer) -> Option<Self> {
        let assets: Vec<_> = recipe
            .modules
            .iter()
            .map(|id| manifest.get(id))
            .collect::<Option<_>>()?;
        let south = |asset: &RoadmapAsset| {
            asset
                .ports
                .iter()
                .find(|port| port.id == "port_south")
                .cloned()
        };
        let mut rooms = Vec::new();
        let mut offset = Vec3::ZERO;
        let mut previous: Option<(Vec3, Port)> = None;
        let entry_port = south(assets.first()?)?;
        let entry = entry_port.origin + entry_port.forward * ENTRY_LENGTH;
        for (index, asset) in assets.iter().enumerate() {
            let inlet = south(asset)?;
            if let Some((point, outlet)) = previous.take() {
                if !outlet.matches(&inlet) {
                    return None;
                }
                offset = point - inlet.origin;
            }
            let final_room = index + 1 == assets.len();
            let exit = if final_room {
                Vec3::ZERO
            } else {
                let outlet = asset.ports.iter().find(|port| port.id == "port_north")?;
                previous = Some((offset + outlet.origin, outlet.clone()));
                outlet.origin
            };

            let solids: Vec<_> = asset
                .collision
                .iter()
                .filter(|proxy| proxy.role == "solid")
                .collect();
            let route_min = player_center(inlet.origin.min(exit))
                - Vec3::new(CAPSULE_RADIUS, PLAYER_HALF_HEIGHT, CAPSULE_RADIUS);
            let route_max = player_center(inlet.origin.max(exit))
                + Vec3::new(CAPSULE_RADIUS, PLAYER_HALF_HEIGHT, CAPSULE_RADIUS);
            let overlaps = |min: Vec3, max: Vec3| {
                solids.iter().any(|proxy| {
                    let half = proxy.size_m * 0.5;
                    (min.cmplt(proxy.position + half)).all()
                        && (max.cmpgt(proxy.position - half)).all()
                })
            };
            if solids.is_empty() || overlaps(route_min, route_max) {
                return None;
            }
            let mut spawn_points = Vec::new();
            for region in &asset.spawn_regions {
                let foot = asset.socket(&region.id)?;
                let half = Vec3::new(region.size_m.x, 0.0, region.size_m.z) * 0.5;
                if overlaps(foot - half, foot + half + Vec3::Y * region.size_m.y) {
                    return None;
                }
                spawn_points.push(foot);
            }
            let footprint = asset.footprint_m?;
            rooms.push(Room {
                scene: asset.scene(server),
                collider: Collider::compound(
                    solids
                        .iter()
                        .map(|proxy| {
                            (
                                proxy.position,
                                Quat::IDENTITY,
                                Collider::cuboid(proxy.size_m.x, proxy.size_m.y, proxy.size_m.z),
                            )
                        })
                        .collect(),
                ),
                offset,
                size: Vec3::new(footprint.x, asset.ceiling_clearance_m?, footprint.y),
                grapple: asset.socket("grapple_high"),
                spawn_points,
            });
        }
        Some(Self {
            recipe: recipe.clone(),
            rooms,
            entry,
            end: offset,
        })
    }

    fn clear(
        &self,
        layout: &ArenaLayout,
        spatial: &SpatialQuery,
        origin: Vec3,
        rotation: Quat,
    ) -> bool {
        let world = |point| origin + rotation * point;
        let static_filter =
            SpatialQueryFilter::default().with_mask([GameLayer::Arena, GameLayer::Hazard]);
        let filter = SpatialQueryFilter::default().with_mask([
            GameLayer::Arena,
            GameLayer::Hazard,
            GameLayer::Player,
            GameLayer::Enemy,
        ]);
        let capsule = Collider::capsule(CAPSULE_RADIUS, CAPSULE_HEIGHT);
        let path = rotation * (self.end - self.entry);
        let Ok(direction) = Dir3::new(path) else {
            return false;
        };
        if spatial
            .cast_shape(
                &capsule,
                player_center(world(self.entry)),
                Quat::IDENTITY,
                direction,
                &ShapeCastConfig::from_max_distance(path.length()),
                &filter,
            )
            .is_some()
        {
            return false;
        }
        let grounded = |point: Vec3| {
            spatial
                .cast_ray(
                    point + Vec3::Y * 0.15,
                    Dir3::NEG_Y,
                    0.26,
                    true,
                    &static_filter,
                )
                .is_some_and(|hit| {
                    hit.normal.y >= 0.98 && (hit.distance - 0.15 - FLOOR_STEP).abs() <= 0.045
                })
        };
        if !grounded(world(self.entry)) {
            return false;
        }
        self.rooms.iter().all(|room| {
            let center = world(room.offset);
            let half = room.size * 0.5;
            let world_half =
                (rotation * Vec3::X).abs().xz() * half.x + (rotation * Vec3::Z).abs().xz() * half.z;
            let footprint =
                Collider::cuboid(room.size.x + 0.08, room.size.y + 0.08, room.size.z + 0.08);
            if !spatial
                .shape_intersections(
                    &footprint,
                    center + Vec3::Y * (half.y + 0.045),
                    rotation,
                    &filter,
                )
                .is_empty()
            {
                return false;
            }
            if ![(0., 0.), (-1., -1.), (-1., 1.), (1., -1.), (1., 1.)]
                .iter()
                .all(|&(x, z)| {
                    grounded(world(
                        room.offset + Vec3::new(x * (half.x - 0.1), 0.0, z * (half.z - 0.1)),
                    ))
                })
            {
                return false;
            }
            let c = center.xz();
            if std::iter::once(layout.player_spawn)
                .chain(layout.encounter_zones.iter().map(|zone| zone.position))
                .chain(layout.portal_socket)
                .chain(layout.terminals.iter().map(|terminal| terminal.position))
                .chain(layout.authored_map.iter().flat_map(|map| {
                    map.spawns
                        .iter()
                        .map(|spawn| Vec3::from_array(spawn.position))
                }))
                .any(|point| ((point.xz() - c).abs().cmple(world_half + Vec2::splat(3.0))).all())
            {
                return false;
            }
            !layout.nav_lanes.iter().any(|lane| {
                let padded = world_half + Vec2::splat(lane.width * 0.5);
                lane.waypoints.windows(2).any(|segment| {
                    let (a, b) = (segment[0].xz(), segment[1].xz());
                    a.min(b).cmple(c + padded).all() && a.max(b).cmpge(c - padded).all()
                })
            })
        })
    }
}

fn load_layouts(
    recipes: Res<Recipes>,
    manifest: Res<RoadmapManifest>,
    server: Res<AssetServer>,
    mut layouts: ResMut<ModuleLayouts>,
) {
    for recipe in &recipes.configurations {
        if let Some(layout) = ModuleLayout::load(recipe, &manifest, &server) {
            layouts.0.push(layout);
        } else {
            warn!(
                "Invalid room, port, or local clearance in roadmap recipe {}",
                recipe.id
            );
        }
    }
}

#[derive(Component)]
struct OptionalRoom {
    spawn_points: Vec<Vec3>,
}

#[expect(clippy::too_many_arguments)]
fn place_modules(
    mut commands: Commands,
    layouts: Res<ModuleLayouts>,
    server: Res<AssetServer>,
    stats: Res<RunStats>,
    mut layout: ResMut<ArenaLayout>,
    spatial: SpatialQuery,
    existing: Query<(), With<OptionalRoom>>,
    mut last_attempt: Local<Option<(u32, u64)>>,
) {
    let run = (stats.run_id, layout.seed);
    if *last_attempt == Some(run) || !existing.is_empty() {
        return;
    }
    let Some(map) = &layout.authored_map else {
        return;
    };
    let Some(stage) = layouts
        .0
        .iter()
        .find(|stage| stage.recipe.base_arena == map.id)
    else {
        return;
    };
    if !stage
        .rooms
        .iter()
        .all(|room| server.is_loaded_with_dependencies(&room.scene))
    {
        return;
    }
    *last_attempt = Some(run);
    let mut rng = fastrand::Rng::with_seed(layout.seed);
    let mut candidates: Vec<_> = (-8..=8)
        .flat_map(|x| (-8..=8).map(move |z| (x, z)))
        .collect();
    rng.shuffle(&mut candidates);
    let yaw = rng.u32(0..4);
    let placement = candidates.into_iter().find_map(|(x, z)| {
        let (x, z) = (x as f32 * 8.0, z as f32 * 8.0);
        let origin = Vec3::new(x, layout.ground_y_at(x, z) + FLOOR_STEP, z);
        (0..4).find_map(|turn| {
            let rotation =
                Quat::from_rotation_y(((yaw + turn) % 4) as f32 * std::f32::consts::FRAC_PI_2);
            stage
                .clear(&layout, &spatial, origin, rotation)
                .then_some((origin, rotation))
        })
    });
    let Some((origin, rotation)) = placement else {
        warn!(
            "Roadmap module recipe {} has no clear placement",
            stage.recipe.id
        );
        return;
    };
    for room in &stage.rooms {
        let mut entity = commands.spawn((
            OptionalRoom {
                spawn_points: room.spawn_points.clone(),
            },
            ArenaEntity {
                run_id: stats.run_id,
            },
            Transform::from_translation(origin + rotation * room.offset).with_rotation(rotation),
            Visibility::Inherited,
            RigidBody::Static,
            room.collider.clone(),
            Friction::new(0.55),
            CollisionLayers::new(
                GameLayer::Arena,
                [
                    GameLayer::Player,
                    GameLayer::Enemy,
                    GameLayer::Hazard,
                    GameLayer::Debris,
                    GameLayer::Arena,
                ],
            ),
        ));
        entity.with_child((WorldAssetRoot(room.scene.clone()), Transform::IDENTITY));
        if let Some(grapple) = room.grapple {
            entity.with_child((GrappleAnchor, Transform::from_translation(grapple)));
        }
    }
    layout.nav_lanes.push(NavLaneSpec {
        id: stage.recipe.id.clone(),
        kind: "roadmap_optional".into(),
        waypoints: [stage.entry, stage.end]
            .map(|point| origin + rotation * point)
            .to_vec(),
        width: 3.0,
    });
    info!(
        "Roadmap module recipe {} installed at {origin}",
        stage.recipe.id
    );
}

fn audit_installed_route(
    stats: Res<RunStats>,
    layout: Res<ArenaLayout>,
    rooms: Query<(&OptionalRoom, &Position, &Rotation), With<ColliderAabb>>,
    spatial: SpatialQuery,
    mut last_run: Local<Option<u32>>,
) {
    if *last_run == Some(stats.run_id) || rooms.is_empty() {
        return;
    }
    let Some(route) = layout.nav_lanes.iter().find(|lane| {
        lane.kind == "roadmap_optional" && lane.waypoints.len() == 2 && lane.width == 3.0
    }) else {
        return;
    };
    *last_run = Some(stats.run_id);
    let capsule = Collider::capsule(CAPSULE_RADIUS, CAPSULE_HEIGHT);
    let filter = SpatialQueryFilter::default().with_mask([GameLayer::Arena, GameLayer::Hazard]);
    let path = route.waypoints[1] - route.waypoints[0];
    let route_clear = Dir3::new(path).is_ok_and(|direction| {
        spatial
            .cast_shape(
                &capsule,
                player_center(route.waypoints[0]),
                Quat::IDENTITY,
                direction,
                &ShapeCastConfig::from_max_distance(path.length()),
                &filter,
            )
            .is_none()
    });
    let spawn_clear = rooms.iter().all(|(room, position, rotation)| {
        room.spawn_points.iter().all(|point| {
            spatial
                .shape_intersections(
                    &capsule,
                    player_center(position.0 + rotation.0 * *point),
                    Quat::IDENTITY,
                    &filter,
                )
                .is_empty()
        })
    });
    info!(
        "Roadmap module clearance {} | route_clear={route_clear} spawn_clear={spawn_clear}",
        route.id
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roadmap::tests::{engine_app, until};
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn optional_modules_reject_a_blocked_approach_and_keep_required_lanes() {
        let mut app = engine_app();
        let maps = crate::milestone::MilestoneRegistry::load_from_assets_dir("assets");
        let map = maps
            .maps_by_archetype
            .values()
            .find(|map| map.id == "sunken_foundry")
            .unwrap();
        let mut layout = ArenaLayout {
            authored_map: Some(map.clone()),
            player_spawn: Vec3::new(50.0, 0.0, 50.0),
            nav_lanes: Vec::new(),
            encounter_zones: Vec::new(),
            sunken_zones: Vec::new(),
            raised_zones: Vec::new(),
            terminals: Vec::new(),
            portal_socket: None,
            ..default()
        };
        layout.nav_lanes.push(NavLaneSpec {
            id: "required".into(),
            kind: "lane".into(),
            waypoints: vec![Vec3::new(-32.0, 0.0, -16.0), Vec3::new(-12.0, 0.0, -16.0)],
            width: 3.0,
        });
        let recipes = ModulePlugin::from_args(&["--roadmap-modules".into()], "assets")
            .0
            .unwrap();
        app.insert_resource(RoadmapManifest::load("assets"))
            .insert_resource(layout)
            .insert_resource(recipes)
            .init_resource::<RunStats>()
            .init_resource::<ModuleLayouts>()
            .add_systems(Startup, load_layouts);
        let floor_layers = CollisionLayers::new(GameLayer::Arena, GameLayer::Player);
        app.world_mut().spawn((
            Transform::from_xyz(0.0, -0.5, 0.0),
            RigidBody::Static,
            Collider::cuboid(160.0, 1.0, 160.0),
            floor_layers,
        ));
        app.finish();
        app.cleanup();
        app.update();
        assert_eq!(app.world().resource::<ModuleLayouts>().0.len(), 4);
        let blocker = app
            .world_mut()
            .spawn((
                Transform::from_xyz(28.0, 1.0, 6.0),
                RigidBody::Static,
                Collider::cuboid(2.0, 2.0, 1.0),
                floor_layers,
            ))
            .id();
        for _ in 0..4 {
            app.update();
        }
        let check = |app: &mut App, x| {
            app.world_mut()
                .run_system_once(
                    move |layouts: Res<ModuleLayouts>,
                          layout: Res<ArenaLayout>,
                          spatial: SpatialQuery| {
                        layouts.0[0].clear(
                            &layout,
                            &spatial,
                            Vec3::new(x, FLOOR_STEP, 0.0),
                            Quat::IDENTITY,
                        )
                    },
                )
                .unwrap()
        };
        assert!(!check(&mut app, 28.0), "entry sweep missed the blocker");
        assert!(
            !check(&mut app, -22.0),
            "a room would block the required lane"
        );
        assert!(app.world_mut().despawn(blocker));
        for _ in 0..4 {
            app.update();
        }
        assert!(check(&mut app, 28.0));
        until(&mut app, |world| {
            let server = world.resource::<AssetServer>();
            world.resource::<ModuleLayouts>().0[0]
                .rooms
                .iter()
                .all(|room| server.is_loaded_with_dependencies(&room.scene))
        });
        app.world_mut().run_system_once(place_modules).unwrap();
        for _ in 0..4 {
            app.update();
        }
        app.world_mut()
            .run_system_once(
                |layout: Res<ArenaLayout>,
                 spatial: SpatialQuery,
                 rooms: Query<(), With<OptionalRoom>>| {
                    assert_eq!(rooms.iter().count(), 3);
                    assert_eq!(layout.nav_lanes[0].id, "required");
                    let route = &layout.nav_lanes[1];
                    let path = route.waypoints[1] - route.waypoints[0];
                    let hit = spatial.cast_shape(
                        &Collider::capsule(CAPSULE_RADIUS, CAPSULE_HEIGHT),
                        player_center(route.waypoints[0]),
                        Quat::IDENTITY,
                        Dir3::new(path).unwrap(),
                        &ShapeCastConfig::from_max_distance(path.length()),
                        &SpatialQueryFilter::default().with_mask(GameLayer::Arena),
                    );
                    assert!(hit.is_none(), "installed route blocked at {hit:?}");
                },
            )
            .unwrap();
    }
}
