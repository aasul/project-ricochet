use super::{RoadmapAsset, RoadmapManifest, WorldAsset, WorldAssetRoot};
use crate::{
    arena::{ArenaLayout, GrappleAnchor, NavLaneSpec},
    combat::RadialBlastMessage,
    player::Player,
    state::{ArenaEntity, GameLayer, RunStats, SimSet},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::Deserialize;

const COLLAPSE_LANE: &str = "roadmap_upper_bridge";

pub struct CollapsePlugin(Option<RequestedLayout>);

impl CollapsePlugin {
    pub fn from_args(args: &[String]) -> Self {
        Self(args.iter().find_map(|arg| match arg.as_str() {
            "--roadmap-collapse=bridge" => Some(RequestedLayout("roadmap_bridge_collapse", false)),
            "--roadmap-collapse=machinery" => {
                Some(RequestedLayout("roadmap_machinery_collapse", false))
            }
            "--roadmap-collapse=hinged" => Some(RequestedLayout("roadmap_casting_bay", false)),
            "--roadmap-collapse=partial" => Some(RequestedLayout("roadmap_casting_bay", true)),
            _ => None,
        }))
    }
}

impl Plugin for CollapsePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<StructureStrike>();
        if let Some(layout) = self.0 {
            app.insert_resource(layout)
                .add_systems(Startup, load_layout)
                .add_systems(
                    FixedUpdate,
                    (place_layout, damage_supports)
                        .chain()
                        .in_set(SimSet::Cleanup)
                        .run_if(resource_exists::<CollapseStage>),
                );
        }
    }
}

#[derive(Message)]
pub struct StructureStrike {
    pub origin: Vec3,
    pub forward: Vec3,
    pub range: f32,
    pub cone_cos: f32,
    pub force: u8,
}

#[derive(Clone, Deserialize)]
pub(super) struct Instance {
    id: String,
    asset: String,
    origin: Vec3,
}

#[derive(Clone, Deserialize)]
pub(super) struct Bearing {
    provider: String,
    dependent: String,
    socket: String,
    bearing: String,
}

pub(super) fn assembly_bearings<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Bearing>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    match value {
        serde_json::Value::Null | serde_json::Value::String(_) => Ok(Vec::new()),
        value => serde_json::from_value(value).map_err(serde::de::Error::custom),
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct Route {
    required: bool,
    waypoints: Vec<Vec3>,
    #[serde(default = "default_route_width")]
    min_width_m: f32,
}

fn default_route_width() -> f32 {
    1.6
}

#[derive(Clone, Copy, Resource)]
struct RequestedLayout(&'static str, bool);

struct Part {
    scene: Handle<WorldAsset>,
    collider: Collider,
}

impl Part {
    fn load(asset: &RoadmapAsset, server: &AssetServer) -> Option<Self> {
        if asset.collision.is_empty()
            || asset.collision.iter().any(|proxy| {
                !proxy.position.is_finite()
                    || !proxy.size_m.is_finite()
                    || proxy.size_m.min_element() <= 0.0
            })
        {
            return None;
        }
        Some(Self {
            scene: asset.scene(server),
            collider: Collider::compound(
                asset
                    .collision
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
        })
    }

    fn spawn(&self, commands: &mut Commands, position: Vec3, run_id: u32) -> Entity {
        commands
            .spawn((
                ArenaEntity { run_id },
                RigidBody::Static,
                Transform::from_translation(position),
                Visibility::Inherited,
                self.collider.clone(),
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
            ))
            .with_child((WorldAssetRoot(self.scene.clone()), Transform::IDENTITY))
            .id()
    }
}

#[derive(Resource)]
struct CollapseStage {
    room: Part,
    deck: Part,
    deck_origin: Vec3,
    grapple: Vec3,
    mass: f32,
    center_of_mass: Vec3,
    intact: Part,
    damaged: Part,
    failed: Part,
    hit_center: Vec3,
    piers: Vec<Vec3>,
    routes: Vec<Route>,
    depth: f32,
    hinge: Option<Hinge>,
}

struct Hinge {
    point: Vec3,
    axis: Vec3,
    split: Option<DeckSplit>,
}

struct DeckSplit {
    retained: Part,
    mass: f32,
    center: Vec3,
    outboard: Part,
    offset: Vec3,
}

impl CollapseStage {
    fn load(
        manifest: &RoadmapManifest,
        request: RequestedLayout,
        server: &AssetServer,
    ) -> Option<Self> {
        let room = manifest.get(request.0)?;
        let deck_id = &room.supports.first()?.dependent;
        let deck_instance = room
            .instances
            .iter()
            .find(|instance| instance.id == *deck_id)?;
        let deck = manifest.get(&deck_instance.asset)?;
        let intact = manifest.get("foundry_concrete_pier_intact")?;
        let damaged = manifest.get("foundry_concrete_pier_heavy_damage")?;
        let failed = manifest.get("foundry_concrete_pier_failure")?;
        let piers: Option<Vec<_>> = room
            .supports
            .iter()
            .map(|link| {
                if link.dependent != deck_instance.id {
                    return None;
                }
                let provider = room
                    .instances
                    .iter()
                    .find(|instance| instance.id == link.provider)?;
                let bearing = deck_instance.origin + deck.socket(&link.bearing)?;
                let contact = provider.origin + intact.socket(&link.socket)?;
                (provider.asset == intact.id && bearing.distance(contact) < 0.001)
                    .then_some(provider.origin)
            })
            .collect();
        let piers = piers.filter(|piers| !piers.is_empty() && piers.len() <= 2)?;
        let hinge =
            if let Some(socket) = deck.sockets.iter().find(|socket| socket.id == "hinge_axis") {
                let split = if request.1 {
                    let retained = manifest.get(deck.retained_deck.as_deref()?)?;
                    let outboard = manifest.get(deck.detached.first()?)?;
                    Some(DeckSplit {
                        retained: Part::load(retained, server)?,
                        mass: retained.mass_kg?,
                        center: retained.center_of_mass?,
                        outboard: Part::load(outboard, server)?,
                        offset: deck.split_origin?,
                    })
                } else {
                    None
                };
                Some(Hinge {
                    point: socket.position,
                    axis: socket.normal?,
                    split,
                })
            } else {
                None
            };
        Some(Self {
            room: Part::load(room, server)?,
            deck: Part::load(deck, server)?,
            deck_origin: deck_instance.origin,
            grapple: deck
                .socket("grapple_edge")
                .or_else(|| deck.socket("grapple_end"))?,
            mass: deck
                .mass_kg
                .filter(|mass| mass.is_finite() && *mass > 0.0)?,
            center_of_mass: deck.center_of_mass?,
            intact: Part::load(intact, server)?,
            damaged: Part::load(damaged, server)?,
            failed: Part::load(failed, server)?,
            hit_center: intact.socket("damage_core")?,
            piers,
            routes: room.routes.clone(),
            depth: room.collision.first()?.size_m.z,
            hinge,
        })
    }

    fn ready(&self, server: &AssetServer) -> bool {
        [
            &self.room,
            &self.deck,
            &self.intact,
            &self.damaged,
            &self.failed,
        ]
        .iter()
        .all(|part| server.is_loaded_with_dependencies(part.scene.id()))
            && self
                .hinge
                .as_ref()
                .and_then(|hinge| hinge.split.as_ref())
                .is_none_or(|split| {
                    server.is_loaded_with_dependencies(split.retained.scene.id())
                        && server.is_loaded_with_dependencies(split.outboard.scene.id())
                })
    }
}

fn load_layout(
    mut commands: Commands,
    manifest: Res<RoadmapManifest>,
    request: Res<RequestedLayout>,
    server: Res<AssetServer>,
) {
    if let Some(stage) = CollapseStage::load(&manifest, *request, &server) {
        commands.insert_resource(stage);
    } else {
        warn!(
            "Roadmap collapse assembly {} is missing or invalid",
            request.0
        );
    }
}

#[derive(Component)]
struct CollapseDeck {
    remaining_bearings: usize,
    anchor: Entity,
    room: Entity,
}

#[derive(Component)]
struct CollapsePier {
    deck: Entity,
    integrity: u8,
}

fn footprint_clear(layout: &ArenaLayout, spatial: &SpatialQuery, origin: Vec3, depth: f32) -> bool {
    let filter = SpatialQueryFilter::default().with_mask([GameLayer::Arena, GameLayer::Hazard]);
    let footprint = Collider::cuboid(16.2, 5.6, depth + 0.2);
    if !spatial
        .shape_intersections(
            &footprint,
            origin + Vec3::Y * 2.825,
            Quat::IDENTITY,
            &filter,
        )
        .is_empty()
    {
        return false;
    }
    let z_edge = depth * 0.5 - 0.2;
    for (x, z) in [
        (-7.8, -z_edge),
        (-7.8, z_edge),
        (7.8, -z_edge),
        (7.8, z_edge),
        (0.0, 0.0),
    ] {
        let sample = origin + Vec3::new(x, 0.13, z);
        let Some(hit) = spatial.cast_ray(sample, Dir3::NEG_Y, 0.21, true, &filter) else {
            return false;
        };
        if hit.normal.y < 0.98 || hit.distance < 0.11 {
            return false;
        }
    }
    let center = Vec2::new(origin.x, origin.z);
    !layout.nav_lanes.iter().any(|lane| {
        let half = Vec2::new(8.1, depth * 0.5 + 0.1) + Vec2::splat(lane.width * 0.5);
        lane.waypoints.windows(2).any(|segment| {
            let [a, b] = [segment[0].xz(), segment[1].xz()];
            (a.min(b).cmple(center + half)).all() && (a.max(b).cmpge(center - half)).all()
        })
    })
}

#[expect(clippy::too_many_arguments)]
fn place_layout(
    mut commands: Commands,
    stage: Res<CollapseStage>,
    server: Res<AssetServer>,
    stats: Res<RunStats>,
    mut layout: ResMut<ArenaLayout>,
    spatial: SpatialQuery,
    existing: Query<(), With<CollapseDeck>>,
    mut last_attempt: Local<Option<(u32, u64, crate::state::BiomeAct)>>,
) {
    let run = (stats.run_id, layout.seed, layout.act);
    if !existing.is_empty() || *last_attempt == Some(run) || !stage.ready(&server) {
        return;
    }
    *last_attempt = Some(run);
    for offset in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y, Vec2::ONE, -Vec2::ONE] {
        let point = layout.player_spawn.xz() + offset * 20.0;
        let origin = Vec3::new(
            point.x,
            layout.ground_y_at(point.x, point.y) + 0.025,
            point.y,
        );
        if footprint_clear(&layout, &spatial, origin, stage.depth) {
            spawn_layout(&mut commands, &stage, &mut layout, origin, stats.run_id);
            info!("Roadmap collapse layout installed at {origin}");
            return;
        }
    }
    warn!("Roadmap collapse layout has no clear placement in this arena");
}

