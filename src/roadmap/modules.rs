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

