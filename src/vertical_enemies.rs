use crate::{
    arena::ArenaLayout,
    enemies::{Enemy, EnemyKind},
    glory_kill::EnemyBoneCache,
    player::Player,
    save::UserSettings,
    state::{GameLayer, GameState, RunStats, SimSet},
    vertical::{EnemyPkClip, FormationSupportGraph, VerticalRegistry},
};
use avian3d::prelude::*;
use bevy::prelude::*;

/// High-level vertical traversal / formation state for an enemy actor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum EnemyVerticalMode {
    #[default]
    Ground,
    ElevatedPursuit,
    Supporting,
    StackClimbing,
    UpperAttacker,
    Collapsing,
    Recovering,
}

/// Per-enemy vertical pursuit, directed formation support, collapse, and LOD state.
#[derive(Component, Debug)]
pub struct EnemyVerticalState {
    pub mode: EnemyVerticalMode,
    pub active_clip: Option<EnemyPkClip>,
    pub state_timer: f32,
    pub phase_duration: f32,
    pub reserved_support: Option<Entity>,
    pub reserved_socket: String,
    pub reserved_gen: u32,
    pub support_filter_active: bool,
    pub collapse_height: f32,
    pub target_zone_idx: Option<usize>,
    pub lod_active: bool,
    pub cooldown: f32,
}

impl Default for EnemyVerticalState {
    fn default() -> Self {
        Self {
            mode: EnemyVerticalMode::Ground,
            active_clip: None,
            state_timer: 0.0,
            phase_duration: 0.0,
            reserved_support: None,
            reserved_socket: String::new(),
            reserved_gen: 0,
            support_filter_active: false,
            collapse_height: 0.0,
            target_zone_idx: None,
            lod_active: false,
            cooldown: 0.0,
        }
    }
}

impl EnemyVerticalState {
    #[inline]
    pub fn owns_ai_motion(&self) -> bool {
        matches!(
            self.mode,
            EnemyVerticalMode::Supporting
                | EnemyVerticalMode::StackClimbing
                | EnemyVerticalMode::UpperAttacker
                | EnemyVerticalMode::Collapsing
                | EnemyVerticalMode::Recovering
        )
    }
}

/// Marker on an enemy's full skeletal visual child (`WorldAssetRoot`).
#[derive(Component)]
pub struct EnemyFullVisual;

/// Marker on an enemy's single-draw-call distant LOD child (`actors/lod/*.glb`).
#[derive(Component)]
pub struct EnemyLodVisual;

/// Tracks telemetry for vertical enemy formations, collapses, and LOD swaps.
#[derive(Resource, Default, Debug)]
pub struct VerticalEnemyTelemetry {
    pub last_run_id: u32,
    pub formations_formed: u32,
    pub collapses_triggered: u32,
    pub ragdoll_handoffs: u32,
    pub active_lod_swaps: usize,
}

pub struct VerticalEnemiesPlugin;

impl Plugin for VerticalEnemiesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<EnemyVerticalMode>()
            .init_resource::<FormationSupportGraph>()
            .init_resource::<VerticalEnemyTelemetry>()
            .add_systems(
                FixedUpdate,
                (
                    sync_formation_graph_lifecycle,
                    update_enemy_vertical_pursuit_and_formations,
                )
                    .chain()
                    .in_set(SimSet::Ai)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Update,
                update_enemy_distant_lods.run_if(in_state(GameState::Playing)),
            );
    }
}

/// Clears `FormationSupportGraph` on run resets/act transitions and cascades collapses
/// whenever a supporting enemy is despawned, staggered, launched, or glory-killed.
#[allow(clippy::type_complexity)]
fn sync_formation_graph_lifecycle(
    mut commands: Commands,
    stats: Res<RunStats>,
    mut graph: ResMut<FormationSupportGraph>,
    mut telemetry: ResMut<VerticalEnemyTelemetry>,
    mut enemy_q: Query<(
        Entity,
        &mut Enemy,
        &mut EnemyVerticalState,
        &Position,
        &mut LinearVelocity,
    )>,
) {
    if telemetry.last_run_id != stats.run_id {
        graph.clear();
        telemetry.last_run_id = stats.run_id;
        return;
    }

    // Collect invalid/interrupted support entities (despawned, launched, staggered, glory-killed, dead)
    let mut broken_supports: Vec<Entity> = Vec::new();
    let active_supports: Vec<Entity> = graph
        .iter_reservations()
        .map(|r| r.support)
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();

    for sup in active_supports {
        let broken = match enemy_q.get(sup) {
            Ok((_, enemy, vstate, _, _)) => {
                enemy.launched
                    || enemy.stagger_timer > 0.0
                    || enemy.being_glory_killed
                    || enemy.pinning_player
                    || enemy.glory_ready_timer > 0.0
                    || vstate.mode == EnemyVerticalMode::Collapsing
            }
            Err(_) => true,
        };
        if broken {
            broken_supports.push(sup);
        }
    }

    for broken_sup in broken_supports {
        let cascaded = graph.release_support_and_cascade(broken_sup);
        if !cascaded.is_empty() {
            telemetry.collapses_triggered = telemetry.collapses_triggered.saturating_add(1);
        }
        for (climber_ent, layer_depth) in cascaded {
            if let Ok((_, mut c_enemy, mut c_vstate, c_pos, mut c_vel)) =
                enemy_q.get_mut(climber_ent)
            {
                restore_normal_enemy_collision(&mut commands, climber_ent, &mut c_vstate);
                c_vstate.reserved_support = None;
                c_vstate.reserved_socket.clear();
                c_vstate.mode = EnemyVerticalMode::Collapsing;
                c_vstate.state_timer = 0.0;
                c_vstate.collapse_height = c_pos.0.y;
                c_vstate.cooldown = 2.4;

                let high_fall = c_pos.0.y > 2.6 || layer_depth >= 2;
                c_vstate.phase_duration = if high_fall { 0.55 } else { 0.42 };
                c_vstate.active_clip = Some(if high_fall {
                    EnemyPkClip::CollapseRagdoll
                } else {
                    EnemyPkClip::CollapseFull
                });

                // Outward scatter + ragdoll handoff for high drops / multi-layer collapses
                let scatter_angle = (climber_ent.index_u32() as f32) * 2.13;
                let scatter = Vec3::new(scatter_angle.cos(), 0.0, scatter_angle.sin()) * 4.5;
                c_vel.0 = Vec3::new(scatter.x, if high_fall { 2.8 } else { 1.2 }, scatter.z);
                if high_fall {
                    c_enemy.launched = true;
                    c_enemy.launched_timer = 0.0;
                    telemetry.ragdoll_handoffs = telemetry.ragdoll_handoffs.saturating_add(1);
                }
            }
        }
    }

    // Also prune any climber that was despawned or interrupted while holding a reservation
    let stale_climbers: Vec<Entity> = graph
        .iter_reservations()
        .filter_map(|r| match enemy_q.get(r.climber) {
            Ok((_, e, _, _, _))
                if !e.launched
                    && !e.being_glory_killed
                    && !e.pinning_player
                    && e.stagger_timer <= 0.0 =>
            {
                None
            }
            _ => Some(r.climber),
        })
        .collect();
    for c in stale_climbers {
        graph.release_climber(c);
        if let Ok((_, _, mut vs, _, _)) = enemy_q.get_mut(c) {
            restore_normal_enemy_collision(&mut commands, c, &mut vs);
            vs.reserved_support = None;
            vs.reserved_socket.clear();
            if vs.mode == EnemyVerticalMode::StackClimbing
                || vs.mode == EnemyVerticalMode::UpperAttacker
            {
                vs.mode = EnemyVerticalMode::Ground;
                vs.active_clip = None;
            }
        }
    }
}

fn normal_enemy_collision_layers() -> CollisionLayers {
    CollisionLayers::new(
        GameLayer::Enemy,
        [
            GameLayer::Arena,
            GameLayer::Player,
            GameLayer::Enemy,
            GameLayer::Hazard,
            GameLayer::Debris,
        ],
    )
}

fn support_pair_collision_layers() -> CollisionLayers {
    // Keep Arena, Player, Hazard, and Debris collisions 100% live; only relax Enemy-Enemy
    // capsule overlap while stacked on a live PK_Support_* socket.
    CollisionLayers::new(
        GameLayer::Enemy,
        [
            GameLayer::Arena,
            GameLayer::Player,
            GameLayer::Hazard,
            GameLayer::Debris,
        ],
    )
}

fn restore_normal_enemy_collision(
    commands: &mut Commands,
    entity: Entity,
    vstate: &mut EnemyVerticalState,
) {
    if vstate.support_filter_active {
        commands
            .entity(entity)
            .try_insert(normal_enemy_collision_layers());
        vstate.support_filter_active = false;
    }
}

fn engage_support_pair_collision_filter(
    commands: &mut Commands,
    entity: Entity,
    vstate: &mut EnemyVerticalState,
) {
    if !vstate.support_filter_active {
        commands
            .entity(entity)
            .try_insert(support_pair_collision_layers());
        vstate.support_filter_active = true;
    }
}

/// Resolves live world position of a support enemy's `PK_Support_*` socket from `EnemyBoneCache`
/// or manifest fallback dimensions.
pub fn resolve_live_support_socket_world(
    support_pos: Vec3,
    support_rot: Quat,
    support_kind: EnemyKind,
    socket_id: &str,
    bone_cache: Option<&EnemyBoneCache>,
    gtf_q: &Query<&GlobalTransform>,
    reg: &VerticalRegistry,
) -> Vec3 {
    if let Some(cache) = bone_cache
        && let Some(info) = cache.bones.get(socket_id)
        && let Ok(gtf) = gtf_q.get(info.entity)
    {
        let p = gtf.translation();
        if p.is_finite() {
            return p;
        }
    }
    // Manifest socket offset fallback
    if let Some(sock) = reg
        .enemy_sockets(support_kind)
        .iter()
        .find(|s| s.id == socket_id)
    {
        let base_h = match support_kind {
            EnemyKind::Brute => 1.55,
            EnemyKind::Shieldbearer => 1.35,
            EnemyKind::Stalker => 1.10,
            EnemyKind::Swarmer => 0.85,
            _ => 1.0,
        };
        let local = Vec3::from_array(sock.translation) + Vec3::Y * base_h;
        return support_pos + support_rot * local;
    }
    support_pos + Vec3::Y * 1.4
}

const PREFERRED_SUPPORT_SOCKETS: [&str; 4] = [
    "PK_Support_UpperBack",
    "PK_Support_Shoulder_L",
    "PK_Support_Shoulder_R",
    "PK_Support_LowerBack",
];

/// Drives enemy vertical pursuit, directed support bracing, multi-actor stack climbing,
/// upper elevated attacks, and nonlethal collapse recovery.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_enemy_vertical_pursuit_and_formations(
    mut commands: Commands,
    time: Res<Time>,
    layout: Res<ArenaLayout>,
    reg: Res<VerticalRegistry>,
    mut graph: ResMut<FormationSupportGraph>,
    mut telemetry: ResMut<VerticalEnemyTelemetry>,
    player_q: Query<&Position, (With<Player>, Without<Enemy>)>,
    gtf_q: Query<&GlobalTransform>,
    mut enemy_q: Query<
        (
            Entity,
            &mut Enemy,
            &mut EnemyVerticalState,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            Option<&EnemyBoneCache>,
        ),
        Without<Player>,
    >,
) {
    if !reg.is_available() {
        return;
    }
    let Ok(player_pos) = player_q.single() else {
        return;
    };
    let dt = time.delta_secs();
    let player_elevated = player_pos.0.y > 2.0;

    // Snapshot candidate supports (entity, kind, pos, rot, can_support, is_supporting_or_bracing)
    let mut support_candidates: Vec<(Entity, EnemyKind, Vec3, Quat, bool)> = Vec::new();
    for (ent, enemy, vstate, pos, rot, _, _) in enemy_q.iter() {
        if enemy.launched
            || enemy.being_glory_killed
            || enemy.pinning_player
            || enemy.stagger_timer > 0.0
            || enemy.glory_ready_timer > 0.0
        {
            continue;
        }
        if reg.can_support_formation(enemy.kind)
            && matches!(
                vstate.mode,
                EnemyVerticalMode::Ground
                    | EnemyVerticalMode::ElevatedPursuit
                    | EnemyVerticalMode::Supporting
            )
        {
            support_candidates.push((
                ent,
                enemy.kind,
                pos.0,
                rot.0,
                vstate.mode == EnemyVerticalMode::Supporting,
            ));
        }
    }

