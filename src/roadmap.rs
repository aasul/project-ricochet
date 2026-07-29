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

