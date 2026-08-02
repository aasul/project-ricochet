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

fn eligible(enemy: &Enemy) -> bool {
    matches!(enemy.kind, EnemyKind::Brute | EnemyKind::Stalker)
        && !enemy.elite
        && !enemy.launched
        && enemy.stagger_timer <= 0.0
        && enemy.glory_ready_timer <= 0.0
        && !enemy.being_glory_killed
        && !enemy.pinning_player
}

#[derive(SystemParam)]
pub(crate) struct Encounter<'w, 's> {
    model: Option<Res<'w, SymbioteModel>>,
    stats: Res<'w, RunStats>,
    showcase: Res<'w, ShowcaseState>,
    player: Query<'w, 's, &'static Position, With<Player>>,
    hosts: Query<
        'w,
        's,
        (
            Entity,
            &'static Enemy,
            &'static Position,
            &'static Rotation,
            &'static EnemyBoneCache,
        ),
    >,
    graph: Res<'w, FormationSupportGraph>,
    sockets: Query<'w, 's, &'static GlobalTransform>,
    active: Query<'w, 's, (), With<Symbiote>>,
    spatial: SpatialQuery<'w, 's>,
}

pub(crate) fn spawn_for_wave(
    mut commands: Commands,
    encounter: Encounter,
    mut director: ResMut<WaveDirector>,
    mut last_wave: Local<Option<(u32, u32)>>,
) {
    let Some(model) = encounter.model else { return };
    let run = (encounter.stats.run_id, director.wave);
    let cost = WaveDirector::threat_cost(EnemyKind::Swarmer, false);
    if !encounter.stats.endless_mode
        || director.wave < 9
        || director.is_boss_wave(encounter.stats.challenge)
        || director.paused_spawning
        || director.awaiting_act_portal
        || director.remaining_to_spawn < 2
        || director.budget_remaining < cost + 1.0
        || *last_wave == Some(run)
        || encounter.showcase.is_showcase_active()
        || !encounter.active.is_empty()
    {
        return;
    }
    let Ok(player) = encounter.player.single() else {
        return;
    };
    let mask = SpatialQueryFilter::default().with_mask(GameLayer::Arena);
    let candidate = encounter
        .hosts
        .iter()
        .filter_map(|(entity, enemy, position, rotation, cache)| {
            if !eligible(enemy)
                || encounter.graph.is_supporting(entity)
                || encounter.graph.support_of(entity).is_some()
            {
                return None;
            }
            let distance = position.0.distance_squared(player.0);
            if !(8.0f32.powi(2)..=22.0f32.powi(2)).contains(&distance) {
                return None;
            }
            let socket = cache.bones.get(HOST_SOCKET)?.entity;
            encounter.sockets.get(socket).ok()?;
            let back = rotation.0 * Vec3::Z;
            let point = position.0 + back * 2.5 + Vec3::Y;
            let floor = encounter
                .spatial
                .cast_ray(point, Dir3::NEG_Y, 4.0, true, &mask)?;
            if floor.normal.y < 0.8 {
                return None;
            }
            let start = point - Vec3::Y * (floor.distance - 0.04);
            encounter
                .spatial
                .shape_intersections(&model.collider, start, Quat::IDENTITY, &mask)
                .is_empty()
                .then_some((distance, entity, socket, enemy.kind, start))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    if let Some((_, entity, socket, kind, start)) = candidate {
        spawn(&mut commands, &model, entity, socket, kind, start, run.0);
        *last_wave = Some(run);
        director.budget_remaining -= cost;
    }
}

fn sweep_clear(spatial: &SpatialQuery, shape: &Collider, start: Vec3, end: Vec3) -> bool {
    let delta = end - start;
    let Ok(direction) = Dir3::new(delta) else {
        return true;
    };
    spatial
        .cast_shape(
            shape,
            start,
            Quat::IDENTITY,
            direction,
            &ShapeCastConfig::from_max_distance(delta.length()),
            &SpatialQueryFilter::default().with_mask(GameLayer::Arena),
        )
        .is_none()
}

#[derive(SystemParam)]
pub(crate) struct Contacts<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    graph: Res<'w, FormationSupportGraph>,
    sockets: Query<'w, 's, &'static GlobalTransform>,
    hosts: Query<
        'w,
        's,
        (
            &'static mut Enemy,
            &'static LinearVelocity,
            &'static EnemyBoneCache,
        ),
    >,
    strikes: MessageReader<'w, 's, StructureStrike>,
    blasts: MessageReader<'w, 's, RadialBlastMessage>,
}

pub(crate) fn advance(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    model: Option<Res<SymbioteModel>>,
    mut contacts: Contacts,
    mut actors: Query<(
        Entity,
        &mut Symbiote,
        &mut Transform,
        Option<&BoundAnimationPlayer>,
    )>,
) {
    let Some(model) = model else { return };
    if actors.is_empty() {
        contacts.strikes.clear();
        contacts.blasts.clear();
        return;
    }
    let strikes: Vec<_> = contacts.strikes.read().collect();
    let blasts: Vec<_> = contacts.blasts.read().copied().collect();
    let arena = SpatialQueryFilter::default().with_mask(GameLayer::Arena);
    let dt = if physics.is_paused() {
        0.0
    } else {
        time.delta_secs()
    };
    let shape = &model.collider;
    for (entity, mut actor, mut transform, bound) in &mut actors {
        if bound.is_none() {
            continue;
        }
        actor.clock += dt;
        if actor.phase == Phase::Released {
            if actor.clock >= model.release.length + 0.5 {
                commands.entity(entity).try_despawn();
            }
            continue;
        }

        let host = contacts.hosts.get_mut(actor.host).ok();
        let socket = contacts.sockets.get(actor.socket).copied().ok();
        let use_host = host.as_ref().is_some_and(|(enemy, _, cache)| {
            eligible(enemy)
                && cache
                    .bones
                    .get(HOST_SOCKET)
                    .is_some_and(|bone| bone.entity == actor.socket)
                && !contacts.graph.is_supporting(actor.host)
                && contacts.graph.support_of(actor.host).is_none()
        });
        let center = transform.transform_point(model.body.position);
        let gate = SpatialQueryFilter::from_excluded_entities([actor.host])
            .with_mask([GameLayer::Arena, GameLayer::Enemy]);
        let struck = strikes.iter().any(|hit| {
            let offset = center - hit.origin;
            Dir3::new(offset).is_ok_and(|dir| {
                offset.length() <= hit.range
                    && hit.forward.dot(*dir) >= hit.cone_cos
                    // The host capsule is larger than its torso mesh. Use the
                    // exposed side of the mount to block strikes from the front.
                    && (actor.phase == Phase::Approach
                        || dir.dot(transform.rotation * Vec3::Y) <= -0.1)
                    && contacts
                        .spatial
                        .cast_ray(hit.origin, dir, offset.length(), true, &gate)
                        .is_none()
            })
        }) || blasts.iter().any(|blast| {
            blast.speed >= 30.0 && blast.origin.distance_squared(center) <= blast.radius.powi(2)
        });

        if use_host
            && !struck
            && let Some(socket) = socket
            && (actor.phase == Phase::Approach || {
                let pose = actor.attached_pose(socket, &model);
                sweep_clear(
                    &contacts.spatial,
                    shape,
                    transform.translation,
                    pose.translation,
                ) && contacts
                    .spatial
                    .shape_intersections(shape, pose.translation, pose.rotation, &arena)
                    .is_empty()
            })
            && let Some((mut enemy, _, _)) = host
        {
            let clips = model.host(actor.kind);
            let mount = socket.transform_point(-model.mount);
            let position = transform.translation;
            match actor.phase {
                Phase::Approach if actor.clock < 3.0 => {
                    let difference = mount - position;
                    let flat = difference.with_y(0.0);
                    if flat.length_squared() < 0.70f32.powi(2)
                        && difference.y.abs() < 2.7
                        && sweep_clear(&contacts.spatial, shape, position, mount)
                    {
                        actor.phase = Phase::Attach(*transform);
                        actor.clock = 0.0;
                    } else {
                        let dir = flat.normalize_or_zero();
                        let step = position + dir * (6.5 * dt).min(flat.length());
                        if let Some(floor) = contacts.spatial.cast_ray(
                            step + Vec3::Y * 0.25,
                            Dir3::NEG_Y,
                            0.7,
                            true,
                            &arena,
                        ) {
                            let next = step + Vec3::Y * (0.29 - floor.distance);
                            if floor.normal.y >= 0.8
                                && sweep_clear(&contacts.spatial, shape, position, next)
                            {
                                transform.translation = next;
                                if flat.length_squared() > 0.01 {
                                    transform.rotation = Quat::from_rotation_y(dir.x.atan2(dir.z));
                                }
                            }
                        }
                    }
                    continue;
                }
                Phase::Attach(_) => {
                    if actor.clock >= clips.attach.length {
                        actor.phase = Phase::Strengthen;
                        actor.clock = 0.0;
                    }
                    continue;
                }
                Phase::Strengthen => {
                    if actor.clock >= clips.boost && enemy.symbiote.is_none() {
                        enemy.symbiote = Some(entity);
                    }
                    if actor.clock >= clips.strengthen.length {
                        actor.phase = Phase::Hold;
                        actor.clock = 0.0;
                    }
                    continue;
                }
                Phase::Hold if actor.clock < LEASE => continue,
                _ => (),
            }
        }

        let mut momentum = Vec3::ZERO;
        if let Ok((mut enemy, velocity, _)) = contacts.hosts.get_mut(actor.host) {
            if enemy.symbiote == Some(entity) {
                enemy.symbiote = None;
            }
            momentum = velocity.0.clamp_length_max(14.0);
        }
        commands.entity(entity).insert((
            RigidBody::Dynamic,
            Position(transform.translation),
            Rotation(transform.rotation),
            shape.clone(),
            CollisionLayers::new(GameLayer::Debris, GameLayer::Arena),
            Mass(0.9),
            LinearVelocity(momentum + transform.rotation * Vec3::Y * 3.6 + Vec3::Y * 2.2),
            AngularVelocity(transform.rotation * Vec3::X * 4.0),
            Restitution::new(0.26),
            Friction::new(0.4),
        ));
        debug!(
            "Symbiote {entity} released from {:?} | struck={struck} host_valid={use_host}",
            actor.phase
        );
        actor.phase = Phase::Released;
        actor.clock = 0.0;
    }
}

fn sync_clips(
    model: Option<Res<SymbioteModel>>,
    mut actors: Query<(&Symbiote, &mut BoundAnimationPlayer)>,
    mut animation_players: Query<&mut AnimationPlayer>,
) {
    let Some(model) = model else { return };
    for (actor, mut bound) in &mut actors {
        let clips = model.host(actor.kind);
        let (clip, looping) = match actor.phase {
            Phase::Approach => (model.approach, true),
            Phase::Attach(_) => (clips.attach, false),
            Phase::Strengthen => (clips.strengthen, false),
            Phase::Hold => (clips.hold, true),
            Phase::Released => (model.release, false),
        };
        if let Ok(mut animator) = animation_players.get_mut(bound.player_entity) {
            if bound.current_clip != Some(clip.node) {
                animator.stop_all().start(clip.node).pause();
                bound.current_clip = Some(clip.node);
            }
            if let Some(animation) = animator.animation_mut(clip.node) {
                let clock = if looping {
                    actor.clock % clip.length
                } else {
                    actor.clock.min(clip.length)
                };
                animation.pause().set_seek_time(clock);
            }
        }
    }
}

fn sync_mount(
    model: Option<Res<SymbioteModel>>,
    mut poses: ParamSet<(TransformHelper, Query<&mut Transform, With<Symbiote>>)>,
    actors: Query<(Entity, &Symbiote)>,
) {
    let Some(model) = model else { return };
    for (entity, actor) in &actors {
        if matches!(
            actor.phase,
            Phase::Attach(_) | Phase::Strengthen | Phase::Hold
        ) {
            let socket = poses.p0().compute_global_transform(actor.socket).ok();
            if let Some(socket) = socket
                && let Ok(mut transform) = poses.p1().get_mut(entity)
            {
                *transform = actor.attached_pose(socket, &model);
            }
        }
    }
}
