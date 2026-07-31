use super::{RoadmapManifest, WorldAsset, WorldAssetRoot, collapse::StructureStrike};
use crate::{
    anim::EnemyAnimController,
    assets::{BoundAnimationPlayer, GameAssets, RigAnimationBinding},
    combat::{Debris, DebrisPool, RadialBlastMessage, SettledDebris},
    enemies::{Enemy, EnemyKind, WaveDirector, attach_enemy_cues},
    glory_kill::{ActiveGloryKill, EnemyBoneCache, GloryKillRagdoll, release_corpse},
    player::Player,
    showcase::ShowcaseState,
    state::{ArenaEntity, GameLayer, GameState, RunStats},
    vertical_enemies::EnemyVerticalState,
};
use avian3d::prelude::*;
use bevy::{
    animation::graph::AnimationNodeIndex,
    app::AnimationSystems,
    ecs::{query::QueryData, system::SystemParam},
    gltf::Gltf,
    prelude::*,
    transform::helper::TransformHelper,
};
use std::time::Duration;

#[cfg(feature = "dev")]
pub mod verify;

const ASSET: &str = "evolution_parasite";
const MARKER: &str = "parasite_host_marker";
const SOCKET: &str = "PK_Support_UpperBack";

pub(super) struct ParasitePlugin;

impl Plugin for ParasitePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                queue,
                prepare.run_if(resource_exists::<Pending>),
                sync_clips,
            )
                .chain()
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            PostUpdate,
            sync_mount
                .after(AnimationSystems)
                .before(TransformSystems::Propagate)
                .run_if(in_state(GameState::Playing)),
        );
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) struct CorpseBounty(pub (u64, u32));

#[derive(Component)]
pub(crate) struct ReservedBody;

pub(crate) fn can_reanimate(kind: EnemyKind) -> bool {
    matches!(
        kind,
        EnemyKind::Swarmer | EnemyKind::Brute | EnemyKind::Shieldbearer
    )
}

#[derive(Resource)]
struct Pending(Handle<Gltf>);

#[derive(Clone, Copy)]
struct Clip(AnimationNodeIndex, f32);

struct Fit {
    attach: Clip,
    grip: f32,
    reanimate: Clip,
    rise: f32,
    control: f32,
    hold: Clip,
}

#[derive(Resource)]
pub(crate) struct Model {
    scene: Handle<WorldAsset>,
    marker: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    shape: Collider,
    center: Vec3,
    mount: Vec3,
    approach: Clip,
    interrupted: Clip,
    release: Clip,
    fits: [Fit; 3],
}

impl Model {
    fn fit(&self, kind: EnemyKind) -> &Fit {
        &self.fits[match kind {
            EnemyKind::Brute => 0,
            EnemyKind::Shieldbearer => 1,
            _ => 2,
        }]
    }
}

fn queue(
    mut commands: Commands,
    manifest: Res<RoadmapManifest>,
    server: Res<AssetServer>,
    stats: Res<RunStats>,
    mut queued: Local<bool>,
) {
    if stats.endless_mode && !*queued {
        *queued = true;
        if let Some(asset) = manifest.get(ASSET) {
            commands.insert_resource(Pending(server.load(format!("roadmap/{}", asset.file))));
        }
    }
}

fn prepare(
    mut commands: Commands,
    pending: Res<Pending>,
    manifest: Res<RoadmapManifest>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let Some(gltf) = gltfs.get(&pending.0) else {
        return;
    };
    let model = (|| {
        let asset = manifest.get(ASSET)?;
        let mut graph = AnimationGraph::new();
        let mut bind = |name: &str| {
            let metadata = asset.clips.iter().find(|m| m.id == name)?;
            let handle = gltf.named_animations.get(name)?.clone();
            let node = graph.add_clip(handle, 1.0, graph.root);
            Some((Clip(node, metadata.duration_s), &metadata.events))
        };
        let approach = bind("parasite_approach")?.0;
        let interrupted = bind("parasite_reanimation_interrupted")?.0;
        let release = bind("parasite_forced_separation")?.0;
        let mut fit = |host| {
            let (attach, start) = bind(&format!("parasite_{host}_attach"))?;
            let (reanimate, rise) = bind(&format!("parasite_{host}_reanimate"))?;
            Some(Fit {
                attach,
                grip: *start.get("grip")?,
                reanimate,
                rise: *rise.get("reanimation_start")?,
                control: *rise.get("host_controls_live")?,
                hold: bind(&format!("parasite_{host}_attached_idle"))?.0,
            })
        };
        let fits = [fit("brute")?, fit("enemy_shieldbearer")?, fit("swarmer")?];
        let body = asset.collision.first()?;
        let size = body.size_m;
        Some(Model {
            scene: gltf.scenes.first()?.clone(),
            marker: manifest.get(MARKER)?.scene(&server),
            graph: graphs.add(graph),
            shape: Collider::compound(vec![(
                body.position,
                Quat::IDENTITY,
                Collider::cuboid(size.x, size.y, size.z),
            )]),
            center: body.position,
            mount: asset.socket("host_mount")?,
            approach,
            interrupted,
            release,
            fits,
        })
    })();
    if let Some(model) = model {
        commands.insert_resource(model);
    } else {
        warn!("Parasite cannot spawn: missing model, host profile or reanimation cues");
    }
    commands.remove_resource::<Pending>();
}

#[derive(Component)]
pub(crate) struct Parasite {
    host: Entity,
    socket: Entity,
    kind: EnemyKind,
    phase: Phase,
    clock: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Approach,
    Mount(Transform),
    Rise {
        from: Transform,
        upright: Transform,
        animating: bool,
    },
    Control(Entity),
    Released {
        interrupted: bool,
    },
}

impl Parasite {
    fn pose(&self, socket: GlobalTransform, model: &Model) -> Transform {
        let mut mounted = socket.compute_transform();
        mounted.translation = socket.transform_point(-model.mount);
        if let Phase::Mount(entry) = self.phase {
            let blend = smooth(self.clock / model.fit(self.kind).grip);
            return blend_pose(entry, mounted, blend);
        }
        mounted
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn blend_pose(from: Transform, to: Transform, t: f32) -> Transform {
    Transform {
        translation: from.translation.lerp(to.translation, t),
        rotation: from.rotation.slerp(to.rotation, t),
        scale: from.scale.lerp(to.scale, t),
    }
}

#[derive(QueryData)]
struct Corpse {
    entity: Entity,
    ragdoll: &'static GloryKillRagdoll,
    bounty: &'static CorpseBounty,
    position: &'static Position,
    rotation: &'static Rotation,
    velocity: &'static LinearVelocity,
    spin: &'static AngularVelocity,
    collider: &'static Collider,
    cache: &'static EnemyBoneCache,
    binding: &'static BoundAnimationPlayer,
}

#[derive(SystemParam)]
pub(crate) struct Hosts<'w, 's> {
    corpses: Query<'w, 's, Corpse>,
    living: Query<'w, 's, (&'static Enemy, &'static Position, &'static LinearVelocity)>,
    sockets: Query<'w, 's, &'static GlobalTransform>,
    player: Query<'w, 's, &'static Position, With<Player>>,
    showcase: Res<'w, ShowcaseState>,
    active_kill: Res<'w, ActiveGloryKill>,
    director: ResMut<'w, WaveDirector>,
    stats: Res<'w, RunStats>,
    debris: ResMut<'w, DebrisPool>,
}

#[derive(SystemParam)]
pub(crate) struct Contacts<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    strikes: MessageReader<'w, 's, StructureStrike>,
    blasts: MessageReader<'w, 's, RadialBlastMessage>,
    animations: Query<
        'w,
        's,
        (
            &'static mut AnimationPlayer,
            &'static mut AnimationTransitions,
        ),
    >,
}

fn position_cast(
    spatial: &SpatialQuery,
    shape: &Collider,
    from: Vec3,
    to: Vec3,
    rotation: Quat,
    filter: &SpatialQueryFilter,
) -> bool {
    let step = to - from;
    Dir3::new(step).ok().is_none_or(|dir| {
        spatial
            .cast_shape(
                shape,
                from,
                rotation,
                dir,
                &ShapeCastConfig::from_max_distance(step.length()),
                filter,
            )
            .is_none()
    })
}

fn spawn(
    commands: &mut Commands,
    model: &Model,
    hosts: &mut Hosts,
    spatial: &SpatialQuery,
    last_wave: &mut Option<(u32, u32)>,
) {
    let director = &hosts.director;
    let run = (hosts.stats.run_id, director.wave);
    if !hosts.stats.endless_mode
        || director.wave < 10
        || director.is_boss_wave(hosts.stats.challenge)
        || director.paused_spawning
        || director.awaiting_act_portal
        || director.remaining_to_spawn < 2
        || *last_wave == Some(run)
        || hosts.showcase.is_showcase_active()
        || hosts.living.iter().count() >= director.active_cap
    {
        return;
    }
    let Ok(player) = hosts.player.single() else {
        return;
    };
    let arena = SpatialQueryFilter::default().with_mask(GameLayer::Arena);
    let candidate = hosts
        .corpses
        .iter()
        .filter_map(|corpse| {
            let cost = WaveDirector::threat_cost(corpse.ragdoll.kind, false);
            let distance = player.0.distance_squared(corpse.position.0);
            if director.budget_remaining < cost + 0.5
                || !(2.0f32.powi(2)..=20.0f32.powi(2)).contains(&distance)
                || corpse.ragdoll.age < 1.35
                || corpse.velocity.0.length_squared() > 4.0
                || corpse.spin.0.length_squared() > 6.25
                || hosts.active_kill.victim == Some(corpse.entity)
            {
                return None;
            }
            let socket = corpse.cache.bones.get(SOCKET)?.entity;
            let mount = hosts
                .sockets
                .get(socket)
                .ok()?
                .transform_point(-model.mount);
            let away = (mount - player.0).with_y(0.0).normalize_or_zero();
            let point = mount + away * 1.8 + Vec3::Y;
            let floor = spatial.cast_ray(point, Dir3::NEG_Y, 4.0, true, &arena)?;
            if floor.normal.y < 0.8 {
                return None;
            }
            let start = point - Vec3::Y * (floor.distance - 0.04);
            if !spatial
                .shape_intersections(&model.shape, start, Quat::IDENTITY, &arena)
                .is_empty()
            {
                return None;
            }
            Some((
                distance,
                corpse.entity,
                socket,
                corpse.ragdoll.kind,
                start,
                cost,
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    if let Some((_, host, socket, kind, position, cost)) = candidate {
        commands.spawn((
            Name::new("Parasite"),
            Parasite {
                host,
                socket,
                kind,
                phase: Phase::Approach,
                clock: 0.0,
            },
            ArenaEntity { run_id: run.0 },
            Transform::from_translation(position),
            Visibility::Inherited,
            WorldAssetRoot(model.scene.clone()),
            RigAnimationBinding {
                graph: Some(model.graph.clone()),
                initial_clip: Some(model.approach.0),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: None,
            },
        ));
        hosts.director.budget_remaining -= cost;
        *last_wave = Some(run);
    }
}

