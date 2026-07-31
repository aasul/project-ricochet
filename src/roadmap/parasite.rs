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

fn upright_pose(corpse: &CorpseItem, spatial: &SpatialQuery) -> Option<Transform> {
    let point = corpse.position.0 + Vec3::Y * 0.4;
    let floor = spatial.cast_ray(
        point,
        Dir3::NEG_Y,
        2.3,
        true,
        &SpatialQueryFilter::default().with_mask(GameLayer::Arena),
    )?;
    let facing = (corpse.rotation.0 * Vec3::NEG_Z).with_y(0.0);
    let yaw = (-facing.x).atan2(-facing.z);
    let rotation = Quat::from_rotation_y(yaw);
    let extent = -corpse.collider.aabb(Vec3::ZERO, rotation, 0.0).min.y;
    (floor.normal.y >= 0.85).then_some(
        Transform::from_translation(point + Vec3::Y * (extent + 0.02 - floor.distance))
            .with_rotation(rotation),
    )
}

fn rise_pose(
    corpse: &CorpseItem,
    from: Transform,
    upright: Transform,
    fraction: f32,
    spatial: &SpatialQuery,
) -> Option<Transform> {
    let mut pose = blend_pose(from, upright, smooth(fraction));
    let aabb = corpse.collider.aabb(Vec3::ZERO, pose.rotation, 0.0);
    let floor_y = upright.translation.y
        + corpse
            .collider
            .aabb(Vec3::ZERO, upright.rotation, 0.0)
            .min
            .y;
    pose.translation.y = pose.translation.y.max(floor_y - aabb.min.y);
    let mut start = corpse.position.0;
    start.y = start.y.max(floor_y - aabb.min.y);
    let filter = SpatialQueryFilter::from_excluded_entities([corpse.entity]).with_mask([
        GameLayer::Arena,
        GameLayer::Hazard,
        GameLayer::Player,
        GameLayer::Enemy,
    ]);
    if !spatial
        .shape_intersections(
            corpse.collider,
            upright.translation,
            upright.rotation,
            &filter,
        )
        .is_empty()
    {
        return None;
    }
    (position_cast(
        spatial,
        corpse.collider,
        start,
        pose.translation,
        pose.rotation,
        &filter,
    ) && spatial
        .shape_intersections(corpse.collider, pose.translation, pose.rotation, &filter)
        .is_empty())
    .then_some(pose)
}

fn rise_animation(
    commands: &mut Commands,
    corpse: &CorpseItem,
    assets: &GameAssets,
    duration: f32,
    animations: &mut Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let (graph, idle) = match corpse.ragdoll.kind {
        EnemyKind::Brute => (&assets.brute_graph, assets.brute_clips.rc.idle),
        EnemyKind::Shieldbearer => (
            &assets.shieldbearer_graph,
            assets.shieldbearer_clips.rc.idle,
        ),
        _ => (&assets.swarmer_graph, assets.swarmer_clips.rc.idle),
    };
    let player = corpse.binding.player_entity;
    commands
        .entity(player)
        .try_insert(AnimationGraphHandle(graph.clone()));
    if let Ok((mut animator, mut transitions)) = animations.get_mut(player) {
        transitions
            .play(&mut animator, idle, Duration::from_secs_f32(duration))
            .repeat();
    }
    commands
        .entity(corpse.entity)
        .try_insert(BoundAnimationPlayer {
            player_entity: player,
            current_clip: Some(idle),
        });
}

fn restore_host(
    commands: &mut Commands,
    hosts: &mut Hosts,
    assets: &GameAssets,
    host: Entity,
    pose: Transform,
) -> bool {
    let Ok(corpse) = hosts.corpses.get(host) else {
        return false;
    };
    if hosts.living.iter().count() >= hosts.director.active_cap {
        return false;
    }
    commands
        .entity(host)
        .remove::<(
            CorpseBounty,
            ReservedBody,
            Debris,
            GloryKillRagdoll,
            SettledDebris,
            Sleeping,
        )>()
        .insert((
            Enemy::reanimated(corpse.ragdoll.kind, pose.translation, corpse.bounty.0),
            EnemyAnimController::default(),
            EnemyVerticalState::default(),
            RigidBody::Dynamic,
            Position(pose.translation),
            Rotation(pose.rotation),
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
            LockedAxes::ROTATION_LOCKED,
            GravityScale(if corpse.ragdoll.kind == EnemyKind::Swarmer {
                2.2
            } else {
                2.4
            }),
            CollisionLayers::new(
                GameLayer::Enemy,
                [
                    GameLayer::Arena,
                    GameLayer::Player,
                    GameLayer::Enemy,
                    GameLayer::Hazard,
                ],
            ),
            Restitution::new(0.42),
            Friction::new(0.32),
            LinearDamping(0.15),
        ))
        .insert(AngularDamping::default());
    hosts.debris.entities.retain(|&entity| entity != host);
    attach_enemy_cues(commands, assets, host, corpse.ragdoll.kind, false);
    true
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn advance(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    assets: Option<Res<GameAssets>>,
    model: Option<Res<Model>>,
    mut hosts: Hosts,
    mut contacts: Contacts,
    mut actors: Query<(
        Entity,
        &mut Parasite,
        &mut Transform,
        Has<BoundAnimationPlayer>,
    )>,
    mut last_wave: Local<Option<(u32, u32)>>,
) {
    let (Some(model), Some(assets)) = (model, assets) else {
        return;
    };
    if actors.is_empty() {
        contacts.strikes.clear();
        contacts.blasts.clear();
        spawn(
            &mut commands,
            &model,
            &mut hosts,
            &contacts.spatial,
            &mut last_wave,
        );
        return;
    }
    let strikes: Vec<_> = contacts.strikes.read().collect();
    let blasts: Vec<_> = contacts.blasts.read().copied().collect();
    let dt = if physics.is_paused() {
        0.0
    } else {
        time.delta_secs()
    };
    let arena = SpatialQueryFilter::default().with_mask(GameLayer::Arena);
    for (entity, mut actor, mut transform, bound) in &mut actors {
        if !bound {
            continue;
        }
        let prior = actor.clock;
        actor.clock += dt;
        let fit = model.fit(actor.kind);
        if let Phase::Released { interrupted } = actor.phase {
            if actor.clock
                >= (if interrupted {
                    model.interrupted.1
                } else {
                    model.release.1
                }) + 0.65
            {
                commands.entity(entity).try_despawn();
            }
            continue;
        }
        let socket = hosts.sockets.get(actor.socket).copied().ok();
        let center = transform.transform_point(model.center);
        let ray = SpatialQueryFilter::from_excluded_entities([actor.host])
            .with_mask([GameLayer::Arena, GameLayer::Enemy]);
        let struck = strikes.iter().any(|hit| {
            let step = center - hit.origin;
            Dir3::new(step).is_ok_and(|dir| {
                step.length() <= hit.range
                    && hit.forward.dot(*dir) >= hit.cone_cos
                    && (actor.phase == Phase::Approach
                        || dir.dot(transform.rotation * Vec3::Y) < -0.1)
                    && contacts
                        .spatial
                        .cast_ray(hit.origin, dir, step.length(), true, &ray)
                        .is_none()
            })
        });
        let blasted = blasts.iter().any(|blast| {
            blast.speed >= 30.0 && blast.origin.distance_squared(center) <= blast.radius.powi(2)
        });

        let mut interrupted = true;
        if let Phase::Control(marker) = actor.phase {
            interrupted = false;
            let active = hosts
                .living
                .get(actor.host)
                .ok()
                .filter(|(host, _, _)| host.reanimated && !host.being_glory_killed);
            if !struck && !blasted && socket.is_some() && active.is_some() {
                continue;
            }
            commands.entity(marker).try_despawn();
            if let Some((enemy, _, velocity)) = active {
                for cue in [enemy.telegraph_entity, enemy.glory_aura_entity]
                    .into_iter()
                    .flatten()
                {
                    commands.entity(cue).try_despawn();
                }
                release_corpse(
                    &mut commands,
                    &mut hosts.debris,
                    actor.host,
                    actor.kind,
                    (velocity.0, Vec3::X * 2.0),
                    None,
                );
            }
        } else if !struck
            && !blasted
            && let Some(socket) = socket
            && let Ok(corpse) = hosts.corpses.get(actor.host)
        {
            let mount = socket.transform_point(-model.mount);
            let pose = actor.pose(socket, &model);
            match actor.phase {
                Phase::Approach if actor.clock < 2.75 => {
                    let flat = (mount - transform.translation).with_y(0.0);
                    if flat.length_squared() <= 0.55f32.powi(2)
                        && position_cast(
                            &contacts.spatial,
                            &model.shape,
                            transform.translation,
                            mount,
                            transform.rotation,
                            &arena,
                        )
                        && contacts
                            .spatial
                            .shape_intersections(&model.shape, mount, pose.rotation, &arena)
                            .is_empty()
                        && let Some(upright) = upright_pose(&corpse, &contacts.spatial)
                        && rise_pose(
                            &corpse,
                            Transform::from_translation(corpse.position.0)
                                .with_rotation(corpse.rotation.0),
                            upright,
                            1.0,
                            &contacts.spatial,
                        )
                        .is_some()
                    {
                        commands
                            .entity(actor.host)
                            .remove::<(Sleeping, SettledDebris)>()
                            .insert((
                                ReservedBody,
                                RigidBody::Kinematic,
                                LinearVelocity::ZERO,
                                AngularVelocity::ZERO,
                            ));
                        if let Ok((mut animator, _)) =
                            contacts.animations.get_mut(corpse.binding.player_entity)
                        {
                            animator.pause_all();
                        }
                        actor.phase = Phase::Mount(*transform);
                        actor.clock = 0.0;
                    } else {
                        let dir = flat.normalize_or_zero();
                        let step = transform.translation + dir * (5.0 * dt).min(flat.length());
                        if let Some(floor) = contacts.spatial.cast_ray(
                            step + Vec3::Y * 0.24,
                            Dir3::NEG_Y,
                            0.64,
                            true,
                            &arena,
                        ) {
                            let next = step + Vec3::Y * (0.28 - floor.distance);
                            if floor.normal.y >= 0.8
                                && position_cast(
                                    &contacts.spatial,
                                    &model.shape,
                                    transform.translation,
                                    next,
                                    Quat::IDENTITY,
                                    &arena,
                                )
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
                Phase::Mount(_)
                    if position_cast(
                        &contacts.spatial,
                        &model.shape,
                        transform.translation,
                        pose.translation,
                        pose.rotation,
                        &arena,
                    ) && contacts
                        .spatial
                        .shape_intersections(&model.shape, pose.translation, pose.rotation, &arena)
                        .is_empty() =>
                {
                    if actor.clock < fit.attach.1 {
                        continue;
                    }
                    if let Some(upright) = upright_pose(&corpse, &contacts.spatial) {
                        actor.phase = Phase::Rise {
                            from: Transform::from_translation(corpse.position.0)
                                .with_rotation(corpse.rotation.0),
                            upright,
                            animating: false,
                        };
                        actor.clock = 0.0;
                        continue;
                    }
                }
                Phase::Rise {
                    from,
                    upright,
                    animating,
                } => {
                    if actor.clock < fit.rise {
                        continue;
                    }
                    let fraction = (actor.clock - fit.rise) / (fit.control - fit.rise);
                    if let Some(pose) =
                        rise_pose(&corpse, from, upright, fraction, &contacts.spatial)
                    {
                        if !animating && prior < fit.rise {
                            rise_animation(
                                &mut commands,
                                &corpse,
                                &assets,
                                fit.control - fit.rise,
                                &mut contacts.animations,
                            );
                            actor.phase = Phase::Rise {
                                from,
                                upright,
                                animating: true,
                            };
                        }
                        commands
                            .entity(actor.host)
                            .insert((Position(pose.translation), Rotation(pose.rotation)));
                        if actor.clock < fit.control {
                            continue;
                        }
                        if restore_host(&mut commands, &mut hosts, &assets, actor.host, pose) {
                            let marker = commands
                                .spawn((
                                    WorldAssetRoot(model.marker.clone()),
                                    Transform::IDENTITY,
                                    ChildOf(actor.socket),
                                ))
                                .id();
                            actor.phase = Phase::Control(marker);
                            continue;
                        }
                    }
                }
                _ => (),
            }
        }
        if matches!(actor.phase, Phase::Mount(_) | Phase::Rise { .. })
            && let Ok(corpse) = hosts.corpses.get(actor.host)
        {
            commands
                .entity(actor.host)
                .remove::<ReservedBody>()
                .insert((
                    RigidBody::Dynamic,
                    LinearVelocity(Vec3::Y * 0.5),
                    AngularVelocity(Vec3::X * 2.0),
                ));
            if let Ok((mut animator, _)) = contacts.animations.get_mut(corpse.binding.player_entity)
            {
                animator.resume_all();
            }
        }
        commands.entity(entity).insert((
            RigidBody::Dynamic,
            Position(transform.translation),
            Rotation(transform.rotation),
            model.shape.clone(),
            CollisionLayers::new(GameLayer::Debris, GameLayer::Arena),
            LinearVelocity(transform.rotation * Vec3::Y * 3.2 + Vec3::Y * 2.0),
            AngularVelocity(transform.rotation * Vec3::X * 3.5),
            Restitution::new(0.25),
        ));
        debug!(
            "Parasite {entity} released from {:?}, struck={struck}, blast={blasted}",
            actor.phase
        );
        actor.phase = Phase::Released { interrupted };
        actor.clock = 0.0;
    }
}

fn sync_clips(
    model: Option<Res<Model>>,
    mut actors: Query<(&Parasite, &mut BoundAnimationPlayer)>,
    mut animators: Query<&mut AnimationPlayer>,
) {
    let Some(model) = model else { return };
    for (actor, mut binding) in &mut actors {
        let fit = model.fit(actor.kind);
        let (clip, elapsed, looping) = match actor.phase {
            Phase::Approach => (model.approach, actor.clock, true),
            Phase::Mount(_) => (fit.attach, actor.clock, false),
            Phase::Rise { .. } => (fit.reanimate, actor.clock, false),
            Phase::Control(_) if actor.clock < fit.reanimate.1 => {
                (fit.reanimate, actor.clock, false)
            }
            Phase::Control(_) => (fit.hold, actor.clock - fit.reanimate.1, true),
            Phase::Released { interrupted: true } => (model.interrupted, actor.clock, false),
            Phase::Released { interrupted: false } => (model.release, actor.clock, false),
        };
        if let Ok(mut player) = animators.get_mut(binding.player_entity) {
            if binding.current_clip != Some(clip.0) {
                player.stop_all().start(clip.0).pause();
                binding.current_clip = Some(clip.0);
            }
            if let Some(active) = player.animation_mut(clip.0) {
                let clock = if looping {
                    elapsed % clip.1
                } else {
                    elapsed.min(clip.1)
                };
                active.pause().set_seek_time(clock);
            }
        }
    }
}

fn sync_mount(
    model: Option<Res<Model>>,
    actors: Query<(Entity, &Parasite)>,
    mut transforms: ParamSet<(TransformHelper, Query<&mut Transform, With<Parasite>>)>,
) {
    let Some(model) = model else { return };
    for (entity, actor) in &actors {
        if matches!(
            actor.phase,
            Phase::Mount(_) | Phase::Rise { .. } | Phase::Control(_)
        ) {
            let socket = transforms.p0().compute_global_transform(actor.socket).ok();
            if let Some(socket) = socket
                && let Ok(mut transform) = transforms.p1().get_mut(entity)
            {
                *transform = actor.pose(socket, &model);
            }
        }
    }
}
