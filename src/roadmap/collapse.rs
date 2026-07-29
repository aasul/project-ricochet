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

fn spawn_layout(
    commands: &mut Commands,
    stage: &CollapseStage,
    layout: &mut ArenaLayout,
    origin: Vec3,
    run_id: u32,
) -> Entity {
    let room = stage.room.spawn(commands, origin, run_id);
    let deck = stage
        .deck
        .spawn(commands, origin + stage.deck_origin, run_id);
    let anchor = commands
        .spawn((
            GrappleAnchor,
            Transform::from_translation(stage.grapple),
            ChildOf(deck),
        ))
        .id();
    commands.entity(deck).insert(CollapseDeck {
        remaining_bearings: stage.piers.len(),
        anchor,
        room,
    });
    for &point in &stage.piers {
        let pier = stage.intact.spawn(commands, origin + point, run_id);
        commands
            .entity(pier)
            .insert(CollapsePier { deck, integrity: 2 });
    }
    for route in stage.routes.iter().filter(|route| !route.required) {
        layout.nav_lanes.push(NavLaneSpec {
            id: COLLAPSE_LANE.to_string(),
            kind: "roadmap_optional".to_string(),
            waypoints: route
                .waypoints
                .iter()
                .map(|&point| origin + point)
                .collect(),
            width: route.min_width_m,
        });
    }
    deck
}

#[expect(clippy::too_many_arguments)]
fn damage_supports(
    mut commands: Commands,
    stage: Res<CollapseStage>,
    mut layout: ResMut<ArenaLayout>,
    mut strikes: MessageReader<StructureStrike>,
    mut blasts: MessageReader<RadialBlastMessage>,
    mut piers: Query<(Entity, &Position, &Children, &mut CollapsePier)>,
    mut decks: Query<(&mut CollapseDeck, &Position, &Children, &ArenaEntity)>,
    mut players: Query<&mut Player>,
    spatial: SpatialQuery,
) {
    let strikes: Vec<_> = strikes.read().collect();
    let blasts: Vec<_> = blasts.read().collect();
    if strikes.is_empty() && blasts.is_empty() {
        return;
    }
    for (entity, position, children, mut pier) in &mut piers {
        if pier.integrity == 0 {
            continue;
        }
        let target = position.0 + stage.hit_center;
        let filter =
            SpatialQueryFilter::from_excluded_entities([entity]).with_mask(GameLayer::Arena);
        let strike_damage = strikes
            .iter()
            .filter_map(|strike| {
                let to = target - strike.origin;
                let distance = to.length();
                let direction = Dir3::new(to).ok()?;
                (distance <= strike.range
                    && strike.forward.dot(*direction) >= strike.cone_cos
                    && spatial
                        .cast_ray(strike.origin, direction, distance, true, &filter)
                        .is_none())
                .then_some(strike.force)
            })
            .max()
            .unwrap_or(0);
        let blasted = blasts.iter().any(|blast| {
            blast.origin.distance_squared(target) <= blast.radius.powi(2) && blast.speed >= 30.0
        });
        let damage = strike_damage.max(u8::from(blasted));
        if damage == 0 {
            continue;
        }
        pier.integrity = pier.integrity.saturating_sub(damage);
        let next = if pier.integrity == 0 {
            &stage.failed
        } else {
            &stage.damaged
        };
        for child in children.iter() {
            commands.entity(child).try_despawn();
        }
        commands.entity(entity).insert(next.collider.clone());
        commands
            .entity(entity)
            .with_child((WorldAssetRoot(next.scene.clone()), Transform::IDENTITY));
        if pier.integrity != 0 {
            continue;
        }
        let Ok((mut deck, position, children, arena)) = decks.get_mut(pier.deck) else {
            continue;
        };
        if deck.remaining_bearings == stage.piers.len() {
            layout.nav_lanes.retain(|lane| lane.id != COLLAPSE_LANE);
            commands.entity(deck.anchor).try_despawn();
            for mut player in &mut players {
                if player.grapple_target == Some(deck.anchor) {
                    player.grapple_target = None;
                    player.grapple_active = false;
                    player.grapple_timer = 0.0;
                }
            }
        }
        deck.remaining_bearings -= 1;
        if deck.remaining_bearings == 0 {
            let (mass, center) = if let Some(hinge) = &stage.hinge {
                release_hinged(
                    &mut commands,
                    hinge,
                    &stage,
                    pier.deck,
                    &deck,
                    position.0,
                    children,
                    arena.run_id,
                )
            } else {
                (stage.mass, stage.center_of_mass)
            };
            commands.entity(pier.deck).insert((
                RigidBody::Dynamic,
                NoAutoMass,
                Mass(mass),
                NoAutoCenterOfMass,
                CenterOfMass(center),
                TransformInterpolation,
                LinearVelocity(if stage.hinge.is_some() {
                    Vec3::ZERO
                } else {
                    Vec3::NEG_Z * 1.2
                }),
                AngularVelocity(if stage.hinge.is_some() {
                    Vec3::ZERO
                } else {
                    Vec3::X * 0.26
                }),
                LinearDamping(1.2),
                AngularDamping(1.6),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn release_hinged(
    commands: &mut Commands,
    hinge: &Hinge,
    stage: &CollapseStage,
    entity: Entity,
    deck: &CollapseDeck,
    position: Vec3,
    children: &Children,
    run_id: u32,
) -> (f32, Vec3) {
    let (angle, mass, center) = if let Some(split) = &hinge.split {
        for child in children.iter().filter(|&child| child != deck.anchor) {
            commands.entity(child).try_despawn();
        }
        commands
            .entity(entity)
            .insert(split.retained.collider.clone())
            .with_child((
                WorldAssetRoot(split.retained.scene.clone()),
                Transform::IDENTITY,
            ));
        let chunk = split
            .outboard
            .spawn(commands, position + split.offset, run_id);
        commands.entity(chunk).insert((
            RigidBody::Dynamic,
            LinearVelocity(Vec3::new(0.15, 0.0, -0.35)),
            AngularVelocity(hinge.axis * 0.65),
            TransformInterpolation,
        ));
        (13.0_f32, split.mass, split.center)
    } else {
        (57.0_f32, stage.mass, stage.center_of_mass)
    };
    commands.spawn((
        ArenaEntity { run_id },
        RevoluteJoint::new(deck.room, entity)
            .with_hinge_axis(hinge.axis)
            .with_local_anchor1(stage.deck_origin + hinge.point)
            .with_local_anchor2(hinge.point)
            .with_angle_limits(0.0, angle.to_radians()),
    ));
    (mass, center)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        roadmap::tests::{engine_app, until},
        state::{CharacterId, GauntletModId},
    };
    use bevy::ecs::system::RunSystemOnce;

    fn exercise_layout(id: &'static str, supports: usize) {
        let mut app = engine_app();
        app.insert_resource(RoadmapManifest::load("assets"))
            .insert_resource(RequestedLayout(id, false))
            .init_resource::<ArenaLayout>()
            .add_message::<StructureStrike>()
            .add_systems(Startup, load_layout)
            .add_systems(
                FixedUpdate,
                damage_supports.run_if(resource_exists::<CollapseStage>),
            );
        app.finish();
        app.cleanup();
        app.update();
        assert!(
            app.world().contains_resource::<CollapseStage>(),
            "collapse manifest did not load"
        );
        until(&mut app, |world| {
            world
                .get_resource::<CollapseStage>()
                .is_some_and(|stage| stage.ready(world.resource::<AssetServer>()))
        });
        let deck = app
            .world_mut()
            .run_system_once(
                |mut commands: Commands,
                 stage: Res<CollapseStage>,
                 mut layout: ResMut<ArenaLayout>| {
                    layout.nav_lanes.clear();
                    spawn_layout(&mut commands, &stage, &mut layout, Vec3::ZERO, 1)
                },
            )
            .unwrap();
        let anchor = app.world().get::<CollapseDeck>(deck).unwrap().anchor;
        let mut player = Player::for_character(CharacterId::Vanguard, GauntletModId::Standard);
        player.grapple_active = true;
        player.grapple_target = Some(anchor);
        let player = app.world_mut().spawn(player).id();
        for _ in 0..5 {
            app.update();
        }
        let initial = app.world().get::<Position>(deck).unwrap().0;
        assert_eq!(
            app.world()
                .get::<CollapseDeck>(deck)
                .unwrap()
                .remaining_bearings,
            supports
        );
        assert_eq!(
            app.world().resource::<ArenaLayout>().nav_lanes.len(),
            usize::from(supports == 2)
        );

        let first_x = if supports == 2 { -1.92 } else { 0.0 };
        let shield = app
            .world_mut()
            .spawn((
                Transform::from_xyz(first_x, 1.56, 1.65),
                RigidBody::Static,
                Collider::cuboid(1.5, 2.8, 0.2),
                CollisionLayers::new(GameLayer::Arena, GameLayer::Arena),
            ))
            .id();
        for _ in 0..4 {
            app.update();
        }
        let strike = |x, force| StructureStrike {
            origin: Vec3::new(x, 1.55, 2.6),
            forward: Vec3::NEG_Z,
            range: 4.0,
            cone_cos: 0.8,
            force,
        };
        app.world_mut().write_message(strike(first_x, 2));
        app.update();
        assert_eq!(
            app.world()
                .get::<CollapseDeck>(deck)
                .unwrap()
                .remaining_bearings,
            supports
        );
        assert!(app.world_mut().despawn(shield));
        for _ in 0..4 {
            app.update();
        }
        app.world_mut().write_message(strike(first_x, 1));
        app.update();
        assert_eq!(
            app.world()
                .get::<CollapseDeck>(deck)
                .unwrap()
                .remaining_bearings,
            supports
        );
        assert!(app.world().get::<Player>(player).unwrap().grapple_active);

        app.world_mut().write_message(strike(first_x, 1));
        app.update();
        assert_eq!(
            app.world()
                .get::<CollapseDeck>(deck)
                .unwrap()
                .remaining_bearings,
            supports - 1
        );
        assert!(app.world().resource::<ArenaLayout>().nav_lanes.is_empty());
        assert!(!app.world().entities().contains(anchor));
        assert!(!app.world().get::<Player>(player).unwrap().grapple_active);
        if supports == 2 {
            assert_eq!(
                *app.world().get::<RigidBody>(deck).unwrap(),
                RigidBody::Static
            );
            app.world_mut().write_message(strike(first_x, 2));
            app.update();
            assert_eq!(
                app.world()
                    .get::<CollapseDeck>(deck)
                    .unwrap()
                    .remaining_bearings,
                1
            );
            app.world_mut().write_message(strike(1.92, 2));
            app.update();
        }
        assert_eq!(
            *app.world().get::<RigidBody>(deck).unwrap(),
            RigidBody::Dynamic
        );
        for _ in 0..100 {
            app.update();
        }
        let settled = app.world().get::<Position>(deck).unwrap().0;
        assert!(
            settled.is_finite() && settled.y < initial.y - 2.0 && settled.y > -0.2,
            "deck moved from {initial} to {settled}"
        );
        app.world_mut()
            .run_system_once(|stage: Res<CollapseStage>, spatial: SpatialQuery| {
                let capsule = Collider::capsule(0.38, 0.95);
                let filter = SpatialQueryFilter::default().with_mask(GameLayer::Arena);
                for route in stage.routes.iter().filter(|route| route.required) {
                    for segment in route.waypoints.windows(2) {
                        let distance = segment[0].distance(segment[1]);
                        let direction = Dir3::new(segment[1] - segment[0]).unwrap();
                        for lateral in [-0.86, 0.0, 0.86] {
                            let origin = segment[0] + Vec3::Y + Vec3::Z * lateral;
                            let hit = spatial.cast_shape(
                                &capsule,
                                origin,
                                Quat::IDENTITY,
                                direction,
                                &ShapeCastConfig::from_max_distance(distance),
                                &filter,
                            );
                            assert!(hit.is_none(), "blocked bypass at {origin}, hit {hit:?}");
                        }
                    }
                }
            })
            .unwrap();
    }

    #[test]
    fn detached_bridge_releases_only_after_both_bearings_fail() {
        exercise_layout("roadmap_bridge_collapse", 2);
    }

    #[test]
    fn machinery_skid_drops_without_blocking_grade_routes() {
        exercise_layout("roadmap_machinery_collapse", 1);
    }

    #[test]
    fn casting_bay_retains_hinge_during_full_and_partial_collapse() {
        for split in [false, true] {
            let mut app = engine_app();
            app.insert_resource(RoadmapManifest::load("assets"))
                .insert_resource(RequestedLayout("roadmap_casting_bay", split))
                .init_resource::<ArenaLayout>()
                .add_message::<StructureStrike>()
                .add_systems(Startup, load_layout)
                .add_systems(
                    FixedUpdate,
                    damage_supports.run_if(resource_exists::<CollapseStage>),
                );
            app.finish();
            app.cleanup();
            until(&mut app, |world| {
                world
                    .get_resource::<CollapseStage>()
                    .is_some_and(|stage| stage.ready(world.resource::<AssetServer>()))
            });
            let deck = app
                .world_mut()
                .run_system_once(
                    |mut commands: Commands,
                     stage: Res<CollapseStage>,
                     mut layout: ResMut<ArenaLayout>| {
                        spawn_layout(&mut commands, &stage, &mut layout, Vec3::ZERO, 1)
                    },
                )
                .unwrap();
            for _ in 0..4 {
                app.update();
            }
            let pivot = app.world().get::<Position>(deck).unwrap().0;
            let hit = app.world().resource::<CollapseStage>().piers[0]
                + app.world().resource::<CollapseStage>().hit_center;
            app.world_mut().write_message(StructureStrike {
                origin: hit + Vec3::Z * 2.0,
                forward: Vec3::NEG_Z,
                range: 3.0,
                cone_cos: 0.8,
                force: 2,
            });
            for _ in 0..120 {
                app.update();
            }
            let world = app.world_mut();
            let lift = (world.get::<Rotation>(deck).unwrap().0 * Vec3::X).y;
            let error = world.get::<Position>(deck).unwrap().0.distance(pivot);
            assert!(
                error < 0.06 && lift < -0.12,
                "split={split}, hinge error={error}, tip lift={lift}"
            );
            assert_eq!(world.query::<&RevoluteJoint>().iter(world).count(), 1);
            let dynamic = world
                .query::<&RigidBody>()
                .iter(world)
                .filter(|body| **body == RigidBody::Dynamic)
                .count();
            assert_eq!(dynamic, 1 + usize::from(split));
            assert!(
                !world
                    .resource::<ArenaLayout>()
                    .nav_lanes
                    .iter()
                    .any(|lane| lane.id == COLLAPSE_LANE)
            );
        }
    }
}
