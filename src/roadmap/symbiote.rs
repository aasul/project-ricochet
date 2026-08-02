use super::{Proxy, RoadmapManifest, WorldAsset, WorldAssetRoot, collapse::StructureStrike};
use crate::{
    assets::{BoundAnimationPlayer, RigAnimationBinding},
    combat::RadialBlastMessage,
    enemies::{Enemy, EnemyKind, WaveDirector},
    glory_kill::EnemyBoneCache,
    player::Player,
    showcase::ShowcaseState,
    state::{ArenaEntity, GameLayer, GameState, RunStats},
    vertical::FormationSupportGraph,
};
use avian3d::prelude::*;
use bevy::{
    animation::graph::AnimationNodeIndex, app::AnimationSystems, ecs::system::SystemParam,
    gltf::Gltf, prelude::*, transform::helper::TransformHelper,
};
use serde::Deserialize;
use std::collections::HashMap;

#[cfg(feature = "dev")]
pub mod verify;

const ASSET: &str = "evolution_symbiote";
const HOST_SOCKET: &str = "PK_Support_UpperBack";
const LEASE: f32 = 8.0;

pub(super) struct SymbiotePlugin;

impl Plugin for SymbiotePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, queue_model.run_if(in_state(GameState::Playing)))
            .add_systems(
                Update,
                prepare_model.run_if(resource_exists::<PendingModel>),
            )
            .add_systems(Update, sync_clips.run_if(in_state(GameState::Playing)))
            .add_systems(
                PostUpdate,
                sync_mount
                    .after(AnimationSystems)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Clone, Deserialize)]
pub(super) struct ClipMetadata {
    pub(super) id: String,
    pub(super) duration_s: f32,
    pub(super) events: HashMap<String, f32>,
}

#[derive(Resource)]
struct PendingModel(Handle<Gltf>);

#[derive(Clone, Copy)]
struct Clip {
    node: AnimationNodeIndex,
    length: f32,
}

struct HostClips {
    attach: Clip,
    grip: f32,
    strengthen: Clip,
    boost: f32,
    hold: Clip,
}

#[derive(Resource)]
pub(crate) struct SymbioteModel {
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    mount: Vec3,
    body: Proxy,
    collider: Collider,
    approach: Clip,
    brute: HostClips,
    stalker: HostClips,
    release: Clip,
}

impl SymbioteModel {
    fn host(&self, kind: EnemyKind) -> &HostClips {
        if kind == EnemyKind::Brute {
            &self.brute
        } else {
            &self.stalker
        }
    }
}

fn queue_model(
    mut commands: Commands,
    manifest: Res<RoadmapManifest>,
    server: Res<AssetServer>,
    stats: Res<RunStats>,
    mut queued: Local<bool>,
) {
    if !stats.endless_mode || *queued {
        return;
    }
    *queued = true;
    if let Some(asset) = manifest.get(ASSET) {
        commands.insert_resource(PendingModel(server.load(format!("roadmap/{}", asset.file))));
    }
}

fn prepare_model(
    mut commands: Commands,
    pending: Res<PendingModel>,
    gltfs: Res<Assets<Gltf>>,
    manifest: Res<RoadmapManifest>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let Some(gltf) = gltfs.get(&pending.0) else {
        return;
    };
    let Some(asset) = manifest.get(ASSET) else {
        return;
    };
    let model = (|| {
        let mut graph = AnimationGraph::new();
        let mut clip = |name: &str| {
            let metadata = asset.clips.iter().find(|clip| clip.id == name)?;
            let handle = gltf.named_animations.get(name)?.clone();
            Some((
                Clip {
                    node: graph.add_clip(handle, 1.0, graph.root),
                    length: metadata.duration_s,
                },
                &metadata.events,
            ))
        };
        let approach = clip("symbiote_approach")?.0;
        let release = clip("symbiote_forced_separation")?.0;
        let mut profile = |host: &str| {
            let (attach, attach_events) = clip(&format!("symbiote_{host}_attach"))?;
            let hold = clip(&format!("symbiote_{host}_attached_idle"))?.0;
            let (strengthen, strengthen_events) =
                clip(&format!("symbiote_{host}_strengthen_host"))?;
            Some(HostClips {
                attach,
                grip: *attach_events.get("grip")?,
                strengthen,
                boost: *strengthen_events.get("host_boost")?,
                hold,
            })
        };
        let brute = profile("brute")?;
        let stalker = profile("enemy_stalker")?;
        let body = asset.collision.first()?.clone();
        let size = body.size_m;
        let collider = Collider::compound(vec![(
            body.position,
            Quat::IDENTITY,
            Collider::cuboid(size.x, size.y, size.z),
        )]);
        Some(SymbioteModel {
            scene: gltf.scenes.first()?.clone(),
            graph: graphs.add(graph),
            mount: asset.socket("host_mount")?,
            body,
            collider,
            approach,
            brute,
            stalker,
            release,
        })
    })();
    if let Some(model) = model {
        commands.insert_resource(model);
    } else {
        warn!("Symbiote cannot spawn: missing scene, fitted clips, collider or event metadata");
    }
    commands.remove_resource::<PendingModel>();
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Approach,
    Attach(Transform),
    Strengthen,
    Hold,
    Released,
}

#[derive(Component)]
pub(crate) struct Symbiote {
    host: Entity,
    socket: Entity,
    kind: EnemyKind,
    phase: Phase,
    clock: f32,
}

impl Symbiote {
    fn attached_pose(&self, socket: GlobalTransform, model: &SymbioteModel) -> Transform {
        let mut mount = socket.compute_transform();
        mount.translation = socket.transform_point(-model.mount);
        if let Phase::Attach(entry) = self.phase {
            let t = (self.clock / model.host(self.kind).grip).clamp(0.0, 1.0);
            let blend = t * t * (3.0 - 2.0 * t);
            mount.translation = entry.translation.lerp(mount.translation, blend);
            mount.rotation = entry.rotation.slerp(mount.rotation, blend);
            mount.scale = entry.scale.lerp(mount.scale, blend);
        }
        mount
    }
}

fn spawn(
    commands: &mut Commands,
    model: &SymbioteModel,
    host: Entity,
    socket: Entity,
    kind: EnemyKind,
    position: Vec3,
    run_id: u32,
) -> Entity {
    commands
        .spawn((
            Name::new("Symbiote"),
            Symbiote {
                host,
                socket,
                kind,
                phase: Phase::Approach,
                clock: 0.0,
            },
            ArenaEntity { run_id },
            Transform::from_translation(position),
            Visibility::Inherited,
            WorldAssetRoot(model.scene.clone()),
            RigAnimationBinding {
                graph: Some(model.graph.clone()),
                initial_clip: Some(model.approach.node),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: None,
            },
        ))
        .id()
}

