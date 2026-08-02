use crate::{
    arena::ExplosiveBarrel,
    state::{ArenaEntity, GameLayer, GameState, SimSet},
};
use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    prelude::*,
    world_serialization::{WorldAsset, WorldAssetRoot},
};
use serde::Deserialize;
use std::{path::Path, time::Duration};

pub mod collapse;
pub mod modules;
pub mod parasite;
pub mod symbiote;

pub struct RoadmapPlugin {
    pub manifest: RoadmapManifest,
}

impl Plugin for RoadmapPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.manifest.clone())
            .add_systems(Startup, load_containers)
            .add_systems(
                Update,
                (prepare_containers, animate_container_warning)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(FixedUpdate, expire_fragments.in_set(SimSet::Cleanup))
            .add_plugins((symbiote::SymbiotePlugin, parasite::ParasitePlugin));
    }
}

#[derive(Clone, Default, Resource, Deserialize)]
pub struct RoadmapManifest {
    assets: Vec<RoadmapAsset>,
}

impl RoadmapManifest {
    pub fn load(assets_dir: &str) -> Self {
        let path = Path::new(assets_dir).join("roadmap/manifest.json");
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                warn!("Invalid roadmap manifest at {}: {error}", path.display());
                Self::default()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                warn!(
                    "Cannot read roadmap manifest at {}: {error}",
                    path.display()
                );
                Self::default()
            }
        }
    }

    fn get(&self, id: &str) -> Option<&RoadmapAsset> {
        self.assets.iter().find(|asset| asset.id == id)
    }
}

#[derive(Clone, Deserialize)]
struct RoadmapAsset {
    id: String,
    file: String,
    collision: Vec<Proxy>,
    sockets: Vec<Socket>,
    #[serde(default)]
    detached: Vec<String>,
    #[serde(default)]
    warning_beacon: Option<String>,
    #[serde(default)]
    pulse_hz: Option<PulseRate>,
    #[serde(default)]
    instances: Vec<collapse::Instance>,
    #[serde(default, deserialize_with = "collapse::assembly_bearings")]
    supports: Vec<collapse::Bearing>,
    #[serde(default)]
    routes: Vec<collapse::Route>,
    #[serde(default)]
    mass_kg: Option<f32>,
    #[serde(default)]
    center_of_mass: Option<Vec3>,
    #[serde(default)]
    retained_deck: Option<String>,
    #[serde(default)]
    split_origin: Option<Vec3>,
    #[serde(default)]
    ports: Vec<modules::Port>,
    #[serde(default)]
    footprint_m: Option<Vec2>,
    #[serde(default)]
    ceiling_clearance_m: Option<f32>,
    #[serde(default)]
    spawn_regions: Vec<modules::SpawnRegion>,
    #[serde(default)]
    clips: Vec<symbiote::ClipMetadata>,
    #[cfg(feature = "dev")]
    #[serde(default)]
    host_contact_profiles: Vec<symbiote::verify::ContactProfile>,
}

impl RoadmapAsset {
    fn socket(&self, id: &str) -> Option<Vec3> {
        self.sockets
            .iter()
            .find(|socket| socket.id == id)
            .map(|socket| socket.position)
    }

    fn scene(&self, server: &AssetServer) -> Handle<WorldAsset> {
        server.load(GltfAssetLabel::Scene(0).from_asset(format!("roadmap/{}", self.file)))
    }
}

#[derive(Clone, Deserialize)]
struct Proxy {
    position: Vec3,
    size_m: Vec3,
    #[serde(default)]
    role: String,
}

#[derive(Clone, Deserialize)]
struct Socket {
    id: String,
    position: Vec3,
    #[serde(default)]
    normal: Option<Vec3>,
}

#[derive(Component)]
pub struct LegacyBarrelVisual;

#[derive(Component)]
pub struct ReactiveContainer {
    kind: usize,
    normal: Entity,
    damaged: Entity,
    warning: Entity,
    pulse: PulseRate,
}

#[derive(Clone, Copy, Deserialize)]
struct PulseRate {
    critical: f32,
    imminent: f32,
}

struct ContainerScenes {
    normal: Handle<WorldAsset>,
    damaged: Handle<WorldAsset>,
    warning: Handle<WorldAsset>,
    ruptured: Handle<WorldAsset>,
    fragment: Handle<WorldAsset>,
    mount: Transform,
    leak: Vec3,
    fragment_center: Vec3,
    ruptured_proxy: Proxy,
    fragment_proxy: Proxy,
    pulse: PulseRate,
}

#[derive(Resource)]
pub struct ReactiveContainers(Vec<ContainerScenes>);

fn load_containers(
    mut commands: Commands,
    manifest: Res<RoadmapManifest>,
    server: Res<AssetServer>,
) {
    let containers: Option<Vec<_>> = ["barrel", "pressure_tank", "chemical_cask"]
        .iter()
        .map(|kind| {
            let normal = manifest.get(&format!("reactive_{kind}_normal"))?;
            let damaged = manifest.get(&format!("reactive_{kind}_damaged"))?;
            let ruptured = manifest.get(&format!("reactive_{kind}_ruptured"))?;
            let fragment = manifest.get(ruptured.detached.first()?)?;
            let warning = manifest.get(normal.warning_beacon.as_deref()?)?;
            let size = normal.collision.first()?.size_m;
            if !size.is_finite() || size.min_element() <= 0.0 {
                return None;
            }
            // Fit the new presentation to the established barrel body and floor origin.
            let mount =
                Transform::from_xyz(0.0, -0.60, 0.0).with_scale(Vec3::new(0.76, 1.2, 0.76) / size);
            Some(ContainerScenes {
                normal: normal.scene(&server),
                damaged: damaged.scene(&server),
                warning: warning.scene(&server),
                ruptured: ruptured.scene(&server),
                fragment: fragment.scene(&server),
                mount,
                leak: mount.transform_point(damaged.socket("leak_origin")?),
                fragment_center: mount.transform_point(normal.socket("fragment_center")?),
                ruptured_proxy: ruptured.collision.first()?.clone(),
                fragment_proxy: fragment.collision.first()?.clone(),
                pulse: warning.pulse_hz?,
            })
        })
        .collect();
    if let Some(containers) = containers {
        commands.insert_resource(ReactiveContainers(containers));
    }
}

fn prepare_containers(
    mut commands: Commands,
    server: Res<AssetServer>,
    containers: Option<Res<ReactiveContainers>>,
    barrels: Query<(Entity, &ExplosiveBarrel, &Children), Without<ReactiveContainer>>,
    legacy: Query<(), With<LegacyBarrelVisual>>,
) {
    let Some(containers) = containers else {
        return;
    };
    for (entity, barrel, children) in &barrels {
        let Some(slot) = barrel.spawner_index else {
            continue;
        };
        let kind = slot % containers.0.len();
        let scenes = &containers.0[kind];
        if ![
            &scenes.normal,
            &scenes.damaged,
            &scenes.ruptured,
            &scenes.fragment,
            &scenes.warning,
        ]
        .into_iter()
        .all(|scene| server.is_loaded_with_dependencies(scene.id()))
        {
            continue;
        }
        for child in children.iter().filter(|child| legacy.contains(*child)) {
            commands.entity(child).insert(Visibility::Hidden);
        }
        let normal = commands
            .spawn((
                WorldAssetRoot(scenes.normal.clone()),
                scenes.mount,
                Visibility::Inherited,
                ChildOf(entity),
            ))
            .id();
        let damaged = commands
            .spawn((
                WorldAssetRoot(scenes.damaged.clone()),
                scenes.mount,
                Visibility::Hidden,
                ChildOf(entity),
            ))
            .id();
        let warning = commands
            .spawn((
                WorldAssetRoot(scenes.warning.clone()),
                Transform::from_translation(scenes.leak - Vec3::Z * 0.045),
                Visibility::Hidden,
                ChildOf(entity),
            ))
            .id();
        commands.entity(entity).insert(ReactiveContainer {
            kind,
            normal,
            damaged,
            warning,
            pulse: scenes.pulse,
        });
    }
}

fn warning_scale(armed: bool, speed: f32, time: f32, pulse: PulseRate) -> Option<f32> {
    if !armed {
        return None;
    }
    let hz = if speed >= 18.0 {
        pulse.imminent
    } else if speed >= 8.0 {
        pulse.critical
    } else {
        0.0
    };
    Some(0.85 + 0.28 * (std::f32::consts::TAU * hz * time).sin())
}

fn animate_container_warning(
    time: Res<Time>,
    barrels: Query<(&ExplosiveBarrel, &LinearVelocity, &ReactiveContainer)>,
    mut visuals: Query<(&mut Visibility, &mut Transform)>,
) {
    for (barrel, velocity, container) in &barrels {
        let warning = warning_scale(
            barrel.armed,
            velocity.length(),
            time.elapsed_secs(),
            container.pulse,
        );
        for (visual, visible) in [
            (container.normal, warning.is_none()),
            (container.damaged, warning.is_some()),
            (container.warning, warning.is_some()),
        ] {
            if let Ok((mut visibility, mut transform)) = visuals.get_mut(visual) {
                let next = if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                visibility.set_if_neq(next);
                if visual == container.warning
                    && let Some(scale) = warning
                {
                    transform.scale = Vec3::splat(scale);
                }
            }
        }
    }
}

#[derive(Component)]
struct FragmentLifetime(Timer);

pub fn spawn_container_rupture(
    commands: &mut Commands,
    containers: &ReactiveContainers,
    container: &ReactiveContainer,
    position: Vec3,
    rotation: Quat,
    velocity: Vec3,
    run_id: u32,
) {
    let scenes = &containers.0[container.kind];
    for (scene, proxy, visual, launch) in [
        (
            &scenes.ruptured,
            &scenes.ruptured_proxy,
            scenes.mount,
            velocity.clamp_length_max(6.0) * 0.5,
        ),
        (
            &scenes.fragment,
            &scenes.fragment_proxy,
            Transform::from_translation(scenes.fragment_center).with_scale(scenes.mount.scale),
            velocity.clamp_length_max(10.0) * 0.8 + Vec3::Y * 3.0,
        ),
    ] {
        let size = proxy.size_m * visual.scale;
        let center = visual.transform_point(proxy.position);
        commands
            .spawn((
                Name::new("ReactiveContainerFragment"),
                ArenaEntity { run_id },
                FragmentLifetime(Timer::new(Duration::from_secs(4), TimerMode::Once)),
                RigidBody::Dynamic,
                TransformInterpolation,
                Visibility::Inherited,
                Transform::from_translation(position + rotation * center).with_rotation(rotation),
                Collider::cuboid(size.x, size.y, size.z),
                CollisionLayers::new(GameLayer::Debris, GameLayer::Arena),
                LinearVelocity(launch),
                AngularVelocity(rotation * Vec3::new(2.0, 1.0, -1.0)),
            ))
            .with_child((
                WorldAssetRoot(scene.clone()),
                Transform {
                    translation: visual.translation - center,
                    ..visual
                },
            ));
    }
}

fn expire_fragments(
    mut commands: Commands,
    time: Res<Time>,
    mut fragments: Query<(Entity, &mut FragmentLifetime)>,
) {
    for (entity, mut lifetime) in &mut fragments {
        if lifetime.0.tick(time.delta()).is_finished() {
            commands.entity(entity).try_despawn();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        arena::{BARREL_RESPAWN_SECS, BarrelRespawnSchedule},
        audio::PlaySfx,
        combat::{BlastSource, DebrisPool, RadialBlastMessage, add_barrel_scenario_systems},
        quests::QuestEvent,
        state::RunStats,
        upgrades::ActiveUpgrades,
        vfx::{SpawnCombatLight, SpawnDecal, SpawnShockwave, SpawnSparks, TriggerHitFlash},
    };
    use bevy::{
        animation::AnimationPlugin, asset::AssetPlugin, gltf::GltfPlugin, image::ImagePlugin,
        mesh::MeshPlugin, scene::ScenePlugin, state::app::StatesPlugin, time::TimeUpdateStrategy,
        world_serialization::WorldSerializationPlugin,
    };
    use std::time::Instant;

    pub(crate) fn engine_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                ..default()
            },
            TransformPlugin,
            StatesPlugin,
            ScenePlugin,
            WorldSerializationPlugin,
            ImagePlugin::default(),
            MeshPlugin,
            AnimationPlugin,
            GltfPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<StandardMaterial>()
        .insert_state(GameState::Playing)
        .init_resource::<RunStats>()
        .add_message::<RadialBlastMessage>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        app
    }

    pub(super) fn until(app: &mut App, condition: impl Fn(&World) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            app.update();
            if condition(app.world()) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "engine scenario did not reach its expected state"
            );
            std::thread::sleep(Duration::from_millis(8));
        }
    }

    #[derive(Resource, Default)]
    struct RecordedBlasts(Vec<RadialBlastMessage>);

    fn record_blasts(
        mut input: MessageReader<RadialBlastMessage>,
        mut recorded: ResMut<RecordedBlasts>,
    ) {
        recorded.0.extend(input.read().copied());
    }

    #[test]
    fn reactive_containers_warn_and_cascade_once_on_real_impacts() {
        let mut app = engine_app();
        app.add_plugins(RoadmapPlugin {
            manifest: RoadmapManifest::load("assets"),
        })
        .insert_resource(BarrelRespawnSchedule {
            timers: vec![None; 3],
        })
        .init_resource::<DebrisPool>()
        .init_resource::<RecordedBlasts>()
        .init_resource::<ActiveUpgrades>()
        .add_message::<PlaySfx>()
        .add_message::<SpawnShockwave>()
        .add_message::<SpawnSparks>()
        .add_message::<TriggerHitFlash>()
        .add_message::<SpawnDecal>()
        .add_message::<SpawnCombatLight>()
        .add_message::<QuestEvent>()
        .add_systems(PostUpdate, record_blasts);
        add_barrel_scenario_systems(&mut app);
        for (position, size) in [
            (Vec3::new(0.0, -0.25, 0.0), Vec3::new(16.0, 0.5, 14.0)),
            (Vec3::new(5.0, 1.5, 0.0), Vec3::new(0.8, 3.0, 14.0)),
            (Vec3::new(-5.0, 1.5, 0.0), Vec3::new(0.8, 3.0, 14.0)),
            (Vec3::new(0.0, 1.5, -6.7), Vec3::new(11.0, 3.0, 0.6)),
            (Vec3::new(0.0, 1.5, 6.7), Vec3::new(11.0, 3.0, 0.6)),
        ] {
            app.world_mut().spawn((
                Transform::from_translation(position),
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                CollisionLayers::new(GameLayer::Arena, [GameLayer::Hazard, GameLayer::Debris]),
            ));
        }
        let barrels = [-3.0, 0.0, 3.0].map(|z| {
            let idx = ((z + 3.0) / 3.0) as usize;
            app.world_mut()
                .spawn((
                    Transform::from_xyz(0.0, 0.62, z),
                    Visibility::Inherited,
                    ExplosiveBarrel {
                        spawner_index: Some(idx),
                        prev_velocity: Vec3::ZERO,
                        armed: false,
                        detonated: false,
                    },
                    RigidBody::Dynamic,
                    Collider::cylinder(0.38, 1.2),
                    CollisionLayers::new(GameLayer::Hazard, GameLayer::Arena),
                    SweptCcd::default(),
                ))
                .with_child((
                    LegacyBarrelVisual,
                    Transform::IDENTITY,
                    Visibility::Inherited,
                ))
                .id()
        });
        app.finish();
        app.cleanup();
        app.update();
        assert!(
            app.world().contains_resource::<ReactiveContainers>(),
            "container manifest did not load"
        );
        until(&mut app, |world| {
            barrels
                .iter()
                .all(|&barrel| world.get::<ReactiveContainer>(barrel).is_some())
        });
        for (index, barrel) in barrels.into_iter().enumerate() {
            let world = app.world_mut();
            let container = world.get::<ReactiveContainer>(barrel).unwrap();
            assert_eq!(container.kind, index);
            assert_eq!(
                *world.get::<Visibility>(container.warning).unwrap(),
                Visibility::Hidden
            );
        }
        for _ in 0..8 {
            app.update();
        }
        assert!(app.world().resource::<RecordedBlasts>().0.is_empty());

        let primary = barrels[1];
        {
            let world = app.world_mut();
            let velocity = Vec3::X * 22.0;
            let mut state = world.get_mut::<ExplosiveBarrel>(primary).unwrap();
            state.armed = true;
            state.prev_velocity = velocity;
            world.get_mut::<LinearVelocity>(primary).unwrap().0 = velocity;
        }
        app.update();
        {
            let world = app.world();
            let container = world.get::<ReactiveContainer>(primary).unwrap();
            assert_eq!(
                *world.get::<Visibility>(container.normal).unwrap(),
                Visibility::Hidden
            );
            assert_eq!(
                *world.get::<Visibility>(container.damaged).unwrap(),
                Visibility::Inherited
            );
            assert_eq!(
                *world.get::<Visibility>(container.warning).unwrap(),
                Visibility::Inherited
            );
        }
        until(&mut app, |world| !world.entities().contains(primary));
        assert_eq!(app.world().resource::<RecordedBlasts>().0.len(), 1);
        until(&mut app, |world| {
            barrels
                .iter()
                .all(|&barrel| !world.entities().contains(barrel))
        });
        let world = app.world_mut();
        let mut fragments =
            world.query_filtered::<(&RigidBody, &Position), With<FragmentLifetime>>();
        assert_eq!(fragments.iter(world).count(), 6);
        assert!(
            fragments
                .iter(world)
                .all(|(body, p)| *body == RigidBody::Dynamic && p.is_finite())
        );
        assert_eq!(
            world.resource::<BarrelRespawnSchedule>().timers,
            vec![Some(BARREL_RESPAWN_SECS); 3]
        );
        assert_eq!(world.resource::<RecordedBlasts>().0.len(), 3);
        assert!(
            world
                .resource::<RecordedBlasts>()
                .0
                .iter()
                .all(|blast| blast.source == BlastSource::Barrel
                    && blast.chain_depth == 2
                    && blast.speed == 52.0
                    && blast.radius == 11.0)
        );
        for _ in 0..285 {
            app.update();
        }
        assert_eq!(fragments.iter(app.world()).count(), 0);
        assert_eq!(app.world().resource::<RecordedBlasts>().0.len(), 3);
    }
}
