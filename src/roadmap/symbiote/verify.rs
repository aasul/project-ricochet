use super::*;
use crate::{arena::ArenaLayout, assets::GameAssets, enemies::spawn_enemy, state::StartRunRequest};
use bevy::ecs::system::SystemParam;

pub struct SymbioteVerification;

#[derive(Clone, Deserialize)]
pub(crate) struct ContactProfile {
    pub(crate) host: String,
    pub(crate) contact_points_in_mount_m: Vec<Vec3>,
}

impl Plugin for SymbioteVerification {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::MainMenu), begin)
            .add_systems(Update, observe.run_if(in_state(GameState::Playing)));
    }
}

fn begin(mut start: MessageWriter<StartRunRequest>) {
    start.write(StartRunRequest {
        endless_continue: false,
    });
}

#[derive(Clone, Copy, Debug)]
enum Case {
    Brute,
    Stalker,
    Occluded,
    Interrupted,
    HostRemoved,
}

impl Case {
    fn kind(self) -> EnemyKind {
        if matches!(self, Self::Brute | Self::HostRemoved) {
            EnemyKind::Brute
        } else {
            EnemyKind::Stalker
        }
    }
}

const CASES: [Case; 5] = [
    Case::Brute,
    Case::Stalker,
    Case::Occluded,
    Case::Interrupted,
    Case::HostRemoved,
];

#[derive(Default)]
struct Scenario {
    case: usize,
    host: Option<Entity>,
    actor: Option<Entity>,
    wall: Option<Entity>,
    before: Option<Vec3>,
    attack_at: Option<f64>,
    released_at: Option<Vec3>,
    started: f64,
}

#[derive(SystemParam)]
#[expect(clippy::type_complexity)]
struct World<'w, 's> {
    time: Res<'w, Time<Real>>,
    layout: Res<'w, ArenaLayout>,
    assets: Res<'w, GameAssets>,
    manifest: Res<'w, RoadmapManifest>,
    model: Option<Res<'w, SymbioteModel>>,
    stats: ResMut<'w, RunStats>,
    director: ResMut<'w, WaveDirector>,
    player: Query<
        'w,
        's,
        (&'static mut Position, &'static mut Transform),
        (With<Player>, Without<Enemy>, Without<Symbiote>),
    >,
    hosts: Query<
        'w,
        's,
        (
            &'static mut Enemy,
            &'static mut Position,
            &'static mut Transform,
        ),
        (Without<Player>, Without<Symbiote>),
    >,
    actors: Query<
        'w,
        's,
        (
            Entity,
            &'static Symbiote,
            &'static Transform,
            Option<&'static RigidBody>,
        ),
    >,
    poses: Query<'w, 's, &'static GlobalTransform>,
    names: Query<'w, 's, &'static Name>,
    children: Query<'w, 's, &'static Children>,
    strikes: MessageWriter<'w, StructureStrike>,
    exit: MessageWriter<'w, AppExit>,
}

fn observe(mut commands: Commands, mut world: World, mut scenario: Local<Scenario>) {
    let Some(&case) = CASES.get(scenario.case) else {
        info!("SYMBIOTE VERIFICATION PASS ({} scenarios)", CASES.len());
        world.exit.write(AppExit::Success);
        return;
    };
    let now = world.time.elapsed_secs_f64();
    if scenario.host.is_none() {
        if !world.actors.is_empty() {
            return;
        }
        let floor = world.layout.pick_clear_north_lane(18.);
        let Ok((mut player_position, mut player_transform)) = world.player.single_mut() else {
            return;
        };
        player_position.0 = floor + Vec3::new(0., 1.15, -13.);
        player_transform.translation = player_position.0;
        let run_id = world.stats.run_id;
        let host = spawn_enemy(
            &mut commands,
            &world.assets,
            case.kind(),
            false,
            floor,
            run_id,
        );
        commands.entity(host).insert(RigidBody::Static);
        world.stats.endless_mode = true;
        world.director.wave = [9, 10, 11, 13, 14][scenario.case];
        world.stats.wave = world.director.wave;
        world.director.spawn_timer = 1000.;
        world.director.remaining_to_spawn = 5;
        world.director.budget_remaining = 10.;
        world.director.boss_spawned_this_wave = true;
        world.director.paused_spawning = false;
        scenario.host = Some(host);
        scenario.started = now;
        return;
    }
    assert!(
        now - scenario.started < 12.,
        "{case:?}: verification timed out, actor={:?}",
        scenario.actor
    );
    let host = scenario.host.unwrap();
    let mut host_components = world.hosts.get_mut(host).ok();
    if let Some((enemy, _, _)) = &mut host_components {
        enemy.attack_cooldown = 99.;
    }
    let Some((entity, actor, pose, body)) = world
        .actors
        .iter()
        .find(|(_, actor, _, _)| actor.host == host)
    else {
        return;
    };
    let model = world.model.as_ref().unwrap();
    if scenario.actor.is_none() {
        assert!(
            (world.director.budget_remaining
                - (10. - WaveDirector::threat_cost(EnemyKind::Swarmer, false)))
            .abs()
                < 0.001
        );
        info!("{case:?}: normal wave entry spent Symbiote threat");
        scenario.actor = Some(entity);
    }
    if actor.phase == Phase::Released {
        assert_eq!(body, Some(&RigidBody::Dynamic));
        assert!(
            host_components
                .as_ref()
                .is_none_or(|(enemy, _, _)| enemy.symbiote.is_none())
        );
        if let Some(previous) = scenario.released_at {
            if previous.distance(pose.translation) > 0.1 {
                assert!(
                    scenario.attack_at.is_some_and(|time| now - time < 0.75),
                    "{case:?}: release did not follow the interruption"
                );
                info!("{case:?}: unboosted host and independent Avian release moved past 0.10 m");
                let next = scenario.case + 1;
                commands.entity(host).try_despawn();
                commands.entity(entity).try_despawn();
                if let Some(wall) = scenario.wall {
                    commands.entity(wall).try_despawn();
                }
                *scenario = Scenario {
                    case: next,
                    ..default()
                };
            }
        } else {
            scenario.released_at = Some(pose.translation);
        }
        return;
    }
    let Some((mut enemy, mut host_position, mut host_transform)) = host_components else {
        return;
    };
    if let Phase::Attach(_) = actor.phase {
        assert!(
            enemy.symbiote.is_none(),
            "{case:?}: boosted during attachment"
        );
        if matches!(case, Case::Interrupted) && scenario.attack_at.is_none() {
            enemy.stagger_timer = 1.;
            scenario.attack_at = Some(now);
            info!("{case:?}: interrupted before grip and boost");
        }
        if matches!(case, Case::Occluded) && scenario.attack_at.is_none() {
            let target = world.poses.get(actor.socket).unwrap().translation();
            let middle = (target + pose.translation) * 0.5;
            scenario.wall = Some(
                commands
                    .spawn((
                        RigidBody::Static,
                        Collider::cuboid(0.7, 0.4, 0.7),
                        CollisionLayers::new(GameLayer::Arena, GameLayer::Debris),
                        Transform::from_translation(middle),
                    ))
                    .id(),
            );
            scenario.attack_at = Some(now);
            info!("{case:?}: placed physical obstruction across the attaching path");
        }
    }
    if let Some(attack_at) = scenario.attack_at {
        assert!(
            now - attack_at < 0.65,
            "{case:?}: intervention left the actor in {:?}",
            actor.phase
        );
        return;
    }
    if actor.phase != Phase::Hold {
        return;
    }
    assert_eq!(
        enemy.symbiote,
        Some(entity),
        "{case:?}: missing cue-controlled host boost"
    );
    let socket = world.poses.get(actor.socket).unwrap();
    let mount_error = pose
        .transform_point(model.mount)
        .distance(socket.translation());
    assert!(
        mount_error < 0.045,
        "{case:?}: live socket error {mount_error}"
    );
    let host_id = if actor.kind == EnemyKind::Brute {
        "brute"
    } else {
        "enemy_stalker"
    };
    let profile = world
        .manifest
        .get(ASSET)
        .unwrap()
        .host_contact_profiles
        .iter()
        .find(|profile| profile.host == host_id)
        .unwrap();
    let mut max_gap = 0.0f32;
    for (index, local) in profile.contact_points_in_mount_m.iter().enumerate() {
        let id = format!("clamp_pad_{index}");
        let pad = world
            .children
            .iter_descendants(entity)
            .find(|&child| world.names.get(child).is_ok_and(|name| name.as_str() == id))
            .unwrap();
        let gap = world
            .poses
            .get(pad)
            .unwrap()
            .translation()
            .distance(socket.transform_point(*local));
        max_gap = max_gap.max(gap);
    }
    assert!(max_gap < 0.045, "{case:?}: live pad gap {max_gap} m");
    if let Some(previous) = scenario.before {
        if previous.distance(socket.translation()) > 0.15 {
            let center = pose.transform_point(model.body.position);
            let away = pose.rotation * Vec3::Y;
            if matches!(case, Case::HostRemoved) {
                commands.entity(host).try_despawn();
            } else {
                world.strikes.write(StructureStrike {
                    origin: center + away * 2.0,
                    forward: -away,
                    range: 4.8,
                    cone_cos: 0.58,
                    force: 1,
                });
            }
            scenario.attack_at = Some(now);
            info!(
                "{case:?}: four clamps fitted, mount error {mount_error:.4} m, max pad gap {max_gap:.4} m, boost active on moving host"
            );
        }
    } else {
        scenario.before = Some(socket.translation());
        host_position.0.x += 0.4;
        host_transform.translation.x += 0.4;
    }
}
