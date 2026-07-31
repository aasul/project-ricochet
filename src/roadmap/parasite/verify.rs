use super::*;
use crate::{
    arena::ArenaLayout, enemies::spawn_enemy, player::PlayerInputBuffer, state::StartRunRequest,
};

pub struct ParasiteVerification;

impl Plugin for ParasiteVerification {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::MainMenu), begin)
            .add_systems(Update, verify.run_if(in_state(GameState::Playing)));
    }
}

fn begin(mut start: MessageWriter<StartRunRequest>) {
    start.write(StartRunRequest {
        endless_continue: false,
    });
}

#[derive(Debug, Clone, Copy)]
enum Case {
    Swarmer,
    Brute,
    Shieldbearer,
    Interrupted,
    Blocked,
}

impl Case {
    fn kind(self) -> EnemyKind {
        match self {
            Self::Brute => EnemyKind::Brute,
            Self::Shieldbearer => EnemyKind::Shieldbearer,
            _ => EnemyKind::Swarmer,
        }
    }
}

const CASES: [Case; 5] = [
    Case::Swarmer,
    Case::Brute,
    Case::Shieldbearer,
    Case::Interrupted,
    Case::Blocked,
];
const WAVES: [u32; 5] = [10, 11, 13, 14, 15];

#[derive(Default)]
struct Scenario {
    case: usize,
    started: f64,
    lane: Vec3,
    host: Option<Entity>,
    body_ready: bool,
    execution_started: bool,
    approached: bool,
    latched_pose: Option<(Vec3, Quat)>,
    controlled_center: Option<Vec3>,
    contact_logged: bool,
    intervention: Option<f64>,
    release_center: Option<Vec3>,
    blocker: Option<Entity>,
    setup_frames: u16,
}

#[derive(SystemParam)]
#[expect(clippy::type_complexity)]
struct World<'w, 's> {
    time: Res<'w, Time<Real>>,
    stats: ResMut<'w, RunStats>,
    director: ResMut<'w, WaveDirector>,
    pool: Res<'w, DebrisPool>,
    layout: Res<'w, ArenaLayout>,
    assets: Res<'w, GameAssets>,
    manifest: Res<'w, RoadmapManifest>,
    model: Option<Res<'w, Model>>,
    active: Res<'w, ActiveGloryKill>,
    spatial: SpatialQuery<'w, 's>,
    input: ResMut<'w, PlayerInputBuffer>,
    player: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Player,
            &'static Position,
            &'static mut Transform,
            &'static mut LinearVelocity,
        ),
        (Without<Enemy>, Without<GloryKillRagdoll>, Without<Parasite>),
    >,
    enemies: Query<
        'w,
        's,
        (
            &'static mut Enemy,
            &'static Position,
            &'static mut LinearVelocity,
        ),
        (
            Without<Player>,
            Without<GloryKillRagdoll>,
            Without<Parasite>,
        ),
    >,
    corpses: Query<
        'w,
        's,
        (
            &'static Position,
            &'static Rotation,
            &'static mut Transform,
            &'static mut LinearVelocity,
            &'static mut AngularVelocity,
            &'static Collider,
            &'static GloryKillRagdoll,
            &'static EnemyBoneCache,
            Has<CorpseBounty>,
            Has<ReservedBody>,
        ),
        (
            With<GloryKillRagdoll>,
            Without<Player>,
            Without<Enemy>,
            Without<Parasite>,
        ),
    >,
    actors: Query<
        'w,
        's,
        (
            Entity,
            &'static Parasite,
            &'static Transform,
            Option<&'static RigidBody>,
        ),
        Without<Player>,
    >,
    meshes: Query<'w, 's, &'static GlobalTransform>,
    names: Query<'w, 's, &'static Name>,
    children: Query<'w, 's, &'static Children>,
    strikes: MessageWriter<'w, StructureStrike>,
    exit: MessageWriter<'w, AppExit>,
}

fn verify(mut commands: Commands, mut world: World, mut scenario: Local<Scenario>) {
    let Some(&case) = CASES.get(scenario.case) else {
        info!("PARASITE VERIFICATION PASS ({} scenarios)", CASES.len());
        world.exit.write(AppExit::Success);
        return;
    };
    let now = world.time.elapsed_secs_f64();
    if scenario.host.is_none() {
        let lane = world.layout.pick_clear_north_lane(12.0);
        let host = spawn_enemy(
            &mut commands,
            &world.assets,
            case.kind(),
            false,
            lane + Vec3::NEG_Z * 3.2,
            world.stats.run_id,
        );
        world.stats.endless_mode = true;
        world.stats.xp_to_next = u32::MAX;
        world.director.wave = WAVES[scenario.case];
        world.stats.wave = world.director.wave;
        world.director.remaining_to_spawn = 5;
        world.director.budget_remaining = 30.0;
        world.director.spawn_timer = 1000.;
        world.director.boss_spawned_this_wave = true;
        world.director.paused_spawning = true;
        scenario.lane = lane;
        scenario.host = Some(host);
        scenario.started = now;
        return;
    }
    let host = scenario.host.unwrap();
    assert!(
        now - scenario.started < 25.,
        "{case:?}: timed out after approach={} defeat={} control={} intervention={:?}",
        scenario.approached,
        scenario.body_ready,
        scenario.controlled_center.is_some(),
        scenario.intervention
    );

    if !scenario.execution_started {
        if world.active.victim == Some(host) || world.corpses.get(host).is_ok() {
            scenario.execution_started = true;
            return;
        }
        let Ok((mut enemy, target, mut enemy_velocity)) = world.enemies.get_mut(host) else {
            return;
        };
        enemy.glory_ready_timer = 12.0;
        enemy.attack_cooldown = 12.0;
        enemy_velocity.0 = Vec3::ZERO;

        let attempt = usize::from(scenario.setup_frames / 18);
        let direction = [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X][attempt % 4];
        if let Ok((entity, mut player, _, mut transform, mut velocity)) = world.player.single_mut()
        {
            let at = target.0.with_y(scenario.lane.y + 0.98) + direction * 2.4;
            transform.translation = at;
            player.yaw = direction.x.atan2(direction.z);
            player.pitch = ((target.0.y - at.y - crate::player::EYE_HEIGHT) / 2.4).atan();
            velocity.0 = Vec3::ZERO;
            commands.entity(entity).insert(Position(at));
        }
        scenario.setup_frames += 1;
        if scenario.setup_frames % 18 == 12 {
            world.input.glory_kill_pressed = true;
        }
        return;
    }
    if !scenario.body_ready {
        if world.active.active {
            return;
        }
        if let Ok((
            _,
            rotation,
            mut transform,
            mut velocity,
            mut spin,
            shape,
            ragdoll,
            cache,
            bounty,
            _,
        )) = world.corpses.get_mut(host)
        {
            if ragdoll.age < 1.36 {
                return;
            }
            assert!(bounty && world.pool.entities.contains(&host));
            // Seat the released body with an exposed dorsal socket in its actual ragdoll pose.
            let socket = world.meshes.get(cache.bones[SOCKET].entity).unwrap();
            let normal = socket.compute_transform().rotation * Vec3::Y;
            let facing = Quat::from_rotation_arc(normal.normalize(), Vec3::Y) * rotation.0;
            let half = -shape.aabb(Vec3::ZERO, facing, 0.).min.y;
            let position = scenario.lane + Vec3::new(0.0, half + 0.035, -4.0);
            transform.translation = position;
            transform.rotation = facing;
            commands
                .entity(host)
                .insert((Position(position), Rotation(facing)));
            velocity.0 = Vec3::ZERO;
            spin.0 = Vec3::ZERO;
            scenario.body_ready = true;
            world.director.paused_spawning = false;
            info!(
                "{case:?}: player execution released the original entity as an eligible Avian corpse"
            );
        }
        return;
    }
    let Some((entity, actor, transform, body)) = world
        .actors
        .iter()
        .find(|(_, actor, _, _)| actor.host == host)
    else {
        return;
    };
    let model = world.model.as_ref().unwrap();
    if !scenario.approached {
        assert!(
            (30.0
                - WaveDirector::threat_cost(case.kind(), false)
                - world.director.budget_remaining)
                .abs()
                < 0.001
        );
        scenario.approached = true;
    }
    if let Phase::Released { .. } = actor.phase {
        assert_eq!(body, Some(&RigidBody::Dynamic));
        let (_, _, _, _, _, _, _, _, _, reserved) = world.corpses.get(host).unwrap();
        assert!(!reserved && world.pool.entities.contains(&host));
        assert!(world.enemies.get(host).is_err());
        assert!(scenario.intervention.is_some_and(|at| now - at < 0.8));
        if let Some(previous) = scenario.release_center {
            if previous.distance(transform.translation) > 0.1 {
                info!(
                    "{case:?}: release restored an uncontrolled corpse, parasite moved independently"
                );
                for entity in [Some(host), Some(entity), scenario.blocker]
                    .into_iter()
                    .flatten()
                {
                    commands.entity(entity).try_despawn();
                }
                *scenario = Scenario {
                    case: scenario.case + 1,
                    ..default()
                };
            }
        } else {
            scenario.release_center = Some(transform.translation);
        }
        return;
    }
    if let Some(at) = scenario.intervention {
        assert!(
            now - at < 0.6,
            "{case:?}: interruption left the parasite in {:?}",
            actor.phase
        );
        if !matches!(case, Case::Blocked) {
            strike(
                &mut world.strikes,
                &world.spatial,
                host,
                model.center,
                transform,
            );
        }
        return;
    }
    let fit = model.fit(actor.kind);
    if matches!(actor.phase, Phase::Mount(_)) && scenario.latched_pose.is_none() {
        let (position, rotation, ..) = world.corpses.get(host).unwrap();
        scenario.latched_pose = Some((position.0, rotation.0));
    }
    if let Phase::Rise { upright, .. } = actor.phase {
        let (position, rotation, _, _, _, shape, _, _, _, reserved) =
            world.corpses.get(host).unwrap();
        assert!(reserved && world.enemies.get(host).is_err());
        if actor.clock < fit.rise {
            let (latched, facing) = scenario.latched_pose.unwrap();
            assert!(
                position.0.distance(latched) < 0.025 && rotation.0.angle_between(facing) < 0.025,
                "{case:?}: corpse changed pose before reanimation start"
            );
        }
        if !scenario.contact_logged {
            let gap = check_pads(&world, entity, actor);
            info!("{case:?}: six live clamp targets, max pad gap {gap:.4} m before control");
            scenario.contact_logged = true;
        }
        if matches!(case, Case::Blocked) {
            let top = shape.aabb(Vec3::ZERO, upright.rotation, 0.).max.y;
            scenario.blocker = Some(
                commands
                    .spawn((
                        RigidBody::Static,
                        Collider::cuboid(1.4, 0.25, 1.4),
                        CollisionLayers::new(GameLayer::Arena, GameLayer::Debris),
                        Transform::from_translation(upright.translation + Vec3::Y * (top - 0.05)),
                    ))
                    .id(),
            );
            scenario.intervention = Some(now);
            info!("{case:?}: solid obstruction added above the defeated body");
        }
        if matches!(case, Case::Interrupted)
            && strike(
                &mut world.strikes,
                &world.spatial,
                host,
                model.center,
                transform,
            )
        {
            scenario.intervention = Some(now);
            info!("{case:?}: struck the exposed creature before the host control cue");
        }
    }
    if matches!(actor.phase, Phase::Control(_)) {
        assert!(
            scenario.contact_logged,
            "{case:?}: skipped the corpse attachment"
        );
        let Ok((enemy, position, _)) = world.enemies.get_mut(host) else {
            return;
        };
        assert!(actor.clock >= fit.control);
        assert!(enemy.reanimated && enemy.armor_plates == 0 && !enemy.shield_intact);
        assert!(world.corpses.get(host).is_err() && !world.pool.entities.contains(&host));
        if let Some(initial) = scenario.controlled_center {
            if position.0.xz().distance(initial.xz()) > 0.25
                && actor.clock >= fit.reanimate.1
                && strike(
                    &mut world.strikes,
                    &world.spatial,
                    host,
                    model.center,
                    transform,
                )
            {
                scenario.intervention = Some(now);
                let gap = check_pads(&world, entity, actor);
                info!(
                    "{case:?}: same entity entered stock AI after control cue and took steps, max moving pad gap {gap:.4} m"
                );
            }
        } else {
            scenario.controlled_center = Some(position.0);
            info!(
                "{case:?}: control began at {:.3} s for cue {:.3} s",
                actor.clock, fit.control
            );
        }
    }
}

fn strike(
    writer: &mut MessageWriter<StructureStrike>,
    spatial: &SpatialQuery,
    host: Entity,
    center: Vec3,
    transform: &Transform,
) -> bool {
    let center = transform.transform_point(center);
    let away = transform.rotation * Vec3::Y;
    let side = transform.rotation * Vec3::X;
    let filter = SpatialQueryFilter::from_excluded_entities([host])
        .with_mask([GameLayer::Arena, GameLayer::Enemy]);
    for offset in [away, away + Vec3::Y, away + side * 0.7, away - side * 0.7] {
        let Ok(direction) = Dir3::new(-offset) else {
            continue;
        };
        let origin = center - *direction * 1.4;
        if direction.dot(away) <= -0.2
            && spatial
                .cast_ray(origin, direction, 1.4, true, &filter)
                .is_none()
        {
            writer.write(StructureStrike {
                origin,
                forward: *direction,
                range: 4.8,
                cone_cos: 0.58,
                force: 1,
            });
            return true;
        }
    }
    false
}

fn check_pads(world: &World, entity: Entity, actor: &Parasite) -> f32 {
    let host = match actor.kind {
        EnemyKind::Brute => "brute",
        EnemyKind::Shieldbearer => "enemy_shieldbearer",
        _ => "swarmer",
    };
    let fit = world
        .manifest
        .get(ASSET)
        .unwrap()
        .host_contact_profiles
        .iter()
        .find(|profile| profile.host == host)
        .unwrap();
    let mount = world.meshes.get(actor.socket).unwrap();
    let mut gap = 0.0f32;
    for (index, offset) in fit.contact_points_in_mount_m.iter().enumerate() {
        let id = format!("clamp_pad_{index}");
        let joint = world
            .children
            .iter_descendants(entity)
            .find(|&e| world.names.get(e).is_ok_and(|name| name.as_str() == id))
            .unwrap();
        gap = gap.max(
            world
                .meshes
                .get(joint)
                .unwrap()
                .translation()
                .distance(mount.transform_point(*offset)),
        );
    }
    assert!(gap < 0.05, "{host}: animated pad gap {gap} m");
    gap
}
