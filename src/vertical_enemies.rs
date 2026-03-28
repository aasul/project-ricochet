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

    // Pre-resolve live support socket world positions for existing climbers so we don't alias queries
    let mut socket_targets: Vec<(Entity, Vec3, Vec3)> = Vec::new();
    for res in graph.iter_reservations() {
        if let Ok((_, sup_e, _, sup_pos, sup_rot, _, bone_cache)) = enemy_q.get(res.support) {
            let world_sock = resolve_live_support_socket_world(
                sup_pos.0,
                sup_rot.0,
                sup_e.kind,
                &res.socket_id,
                bone_cache,
                &gtf_q,
                &reg,
            );
            socket_targets.push((res.climber, world_sock, sup_pos.0));
        }
    }

    for (ent, mut enemy, mut vstate, mut pos, mut rot, mut vel, _) in enemy_q.iter_mut() {
        if vstate.cooldown > 0.0 {
            vstate.cooldown = (vstate.cooldown - dt).max(0.0);
        }

        // Skip while dead/launched/glory-killed/pinning
        if enemy.being_glory_killed || enemy.pinning_player || enemy.stagger_timer > 0.0 {
            restore_normal_enemy_collision(&mut commands, ent, &mut vstate);
            if vstate.mode != EnemyVerticalMode::Ground {
                vstate.mode = EnemyVerticalMode::Ground;
                vstate.active_clip = None;
            }
            continue;
        }

        let to_player = player_pos.0 - pos.0;
        let horiz_dist = Vec2::new(to_player.x, to_player.z).length();
        let height_gap = player_pos.0.y - pos.0.y;

        match vstate.mode {
            EnemyVerticalMode::Collapsing => {
                vstate.state_timer += dt;
                restore_normal_enemy_collision(&mut commands, ent, &mut vstate);
                let floor_y = layout.ground_y_at(pos.0.x, pos.0.z);
                if pos.0.y <= floor_y + 1.15 && vstate.state_timer > 0.20 {
                    // Transition from nonlethal fall into recovery pose
                    vstate.mode = EnemyVerticalMode::Recovering;
                    vstate.state_timer = 0.0;
                    vstate.phase_duration = reg.enemy_clip_duration(enemy.kind, EnemyPkClip::CollapseRecover).min(0.65);
                    vstate.active_clip = Some(EnemyPkClip::CollapseRecover);
                    enemy.launched = false;
                } else if vstate.state_timer >= 1.6 {
                    vstate.mode = EnemyVerticalMode::Ground;
                    vstate.active_clip = None;
                }
                continue;
            }
            EnemyVerticalMode::Recovering => {
                vstate.state_timer += dt;
                vel.x *= (1.0 - dt * 8.0).max(0.0);
                vel.z *= (1.0 - dt * 8.0).max(0.0);
                if vstate.state_timer >= vstate.phase_duration {
                    vstate.mode = EnemyVerticalMode::Ground;
                    vstate.active_clip = None;
                }
                continue;
            }
            EnemyVerticalMode::Supporting => {
                vstate.state_timer += dt;
                let has_climbers = graph.is_supporting(ent);
                // Brace firmly in place while supporting climbers or awaiting a climber near stacking zone
                vel.x *= (1.0 - dt * 10.0).max(0.0);
                vel.z *= (1.0 - dt * 10.0).max(0.0);
                vstate.active_clip = Some(if has_climbers {
                    if vstate.state_timer < 0.35 {
                        EnemyPkClip::SupportLoad
                    } else {
                        EnemyPkClip::SupportHold
                    }
                } else if vstate.state_timer < 0.4 {
                    EnemyPkClip::BraceWall
                } else {
                    EnemyPkClip::SupportCrouch
                });

                // Leave brace if player drops back to grade or no climber arrives for 4.5s
                if (!player_elevated && !has_climbers) || (!has_climbers && vstate.state_timer > 4.5)
                {
                    vstate.mode = EnemyVerticalMode::Ground;
                    vstate.active_clip = None;
                    vstate.cooldown = 1.8;
                }
                continue;
            }
            EnemyVerticalMode::StackClimbing => {
                vstate.state_timer += dt;
                let Some((_, sock_world, _sup_pos)) =
                    socket_targets.iter().find(|(c, _, _)| *c == ent).copied()
                else {
                    graph.release_climber(ent);
                    restore_normal_enemy_collision(&mut commands, ent, &mut vstate);
                    vstate.mode = EnemyVerticalMode::Ground;
                    vstate.active_clip = None;
                    continue;
                };

                engage_support_pair_collision_filter(&mut commands, ent, &mut vstate);

                // Phase progression: approach -> grab/place_hands -> step_on/pull -> over_shoulders -> upper/exit
                let target_pt = sock_world + Vec3::Y * 0.55;
                let delta = target_pt - pos.0;
                let dist = delta.length();
                let climb_speed = match enemy.kind {
                    EnemyKind::Swarmer => 8.5,
                    EnemyKind::Stalker => 7.5,
                    _ => 5.4,
                };
                if dist > 0.15 {
                    let step = (delta / dist) * climb_speed;
                    vel.0 = step;
                } else {
                    vel.0 = Vec3::ZERO;
                }

                let t = vstate.state_timer;
                vstate.active_clip = Some(if t < 0.22 {
                    EnemyPkClip::StackGrab
                } else if t < 0.45 {
                    EnemyPkClip::StackPlaceHands
                } else if t < 0.72 {
                    EnemyPkClip::StackStepOn
                } else if t < 1.05 {
                    EnemyPkClip::StackPull
                } else {
                    EnemyPkClip::StackOverShoulders
                });

                // Face player horizontally while climbing
                let horiz_to_p = Vec3::new(to_player.x, 0.0, to_player.z).normalize_or_zero();
                if horiz_to_p.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-horiz_to_p.x).atan2(-horiz_to_p.z));
                }

                if t >= 1.22 || dist < 0.45 && t > 0.85 {
                    // Promote to UpperAttacker (or platform top-out if near stacking zone support top)
                    vstate.mode = EnemyVerticalMode::UpperAttacker;
                    vstate.state_timer = 0.0;
                    vstate.phase_duration = 1.1;
                    vstate.active_clip = Some(EnemyPkClip::UpperBalance);
                }
                continue;
            }
            EnemyVerticalMode::UpperAttacker => {
                vstate.state_timer += dt;
                let sock_world_opt = socket_targets
                    .iter()
                    .find(|(c, _, _)| *c == ent)
                    .map(|(_, s, _)| *s);

                if let Some(sock_world) = sock_world_opt {
                    let perch = sock_world + Vec3::Y * 0.85;
                    vel.0 = (perch - pos.0) * 6.5;
                }

                let horiz_to_p = Vec3::new(to_player.x, 0.0, to_player.z).normalize_or_zero();
                if horiz_to_p.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-horiz_to_p.x).atan2(-horiz_to_p.z));
                }

                // Exit onto elevated platform or lunge toward player!
                if vstate.state_timer < 0.35 {
                    vstate.active_clip = Some(EnemyPkClip::UpperBalance);
                } else if vstate.state_timer < 0.72 {
                    vstate.active_clip = Some(if horiz_dist < 4.5 {
                        EnemyPkClip::UpperAttack
                    } else {
                        EnemyPkClip::UpperReach
                    });
                } else {
                    // Leap off the support toward elevated ledge/player!
                    graph.release_climber(ent);
                    restore_normal_enemy_collision(&mut commands, ent, &mut vstate);
                    vstate.reserved_support = None;
                    vstate.reserved_socket.clear();

                    let launch_target = vstate
                        .target_zone_idx
                        .and_then(|idx| layout.stacking_zones.get(idx))
                        .map(|z| z.support_top_center + Vec3::Y * 0.9)
                        .unwrap_or(player_pos.0);
                    let to_t = (launch_target - pos.0).with_y(0.0).normalize_or_zero();
                    vel.x = to_t.x * 11.0;
                    vel.z = to_t.z * 11.0;
                    vel.y = 9.8;
                    pos.0.y += 0.12;
                    vstate.mode = EnemyVerticalMode::ElevatedPursuit;
                    vstate.state_timer = 0.0;
                    vstate.phase_duration = 0.65;
                    vstate.cooldown = 3.0;
                    vstate.active_clip = Some(EnemyPkClip::UpperJump);
                }
                continue;
            }
            EnemyVerticalMode::ElevatedPursuit => {
                vstate.state_timer += dt;
                if !player_elevated || height_gap < 0.8 || vstate.state_timer > 2.2 {
                    vstate.mode = EnemyVerticalMode::Ground;
                    vstate.active_clip = None;
                    continue;
                }
                // Show archetype-appropriate elevated pursuit / look-up / attack-above clip
                if horiz_dist < 5.5 {
                    vstate.active_clip = Some(if enemy.kind.is_hovering_vertical() {
                        EnemyPkClip::AttackAbove
                    } else {
                        EnemyPkClip::ReachUp
                    });
                } else {
                    vstate.active_clip = Some(EnemyPkClip::ElevatedApproach);
                }
            }
            EnemyVerticalMode::Ground => {
                vstate.active_clip = None;
            }
        }

        // ---------------------------------------------------------------------
        // ENTRY INTO VERTICAL PURSUIT / SUPPORT / STACKING WHEN PLAYER IS ELEVATED
        // ---------------------------------------------------------------------
        if !player_elevated || height_gap < 1.5 || vstate.cooldown > 0.0 || enemy.launched {
            continue;
        }

        // Check proximity to an authored vertical stacking zone
        let nearest_zone = layout
            .stacking_zones
            .iter()
            .enumerate()
            .map(|(idx, z)| (idx, pos.0.distance(z.stacking_center)))
            .min_by(|a, b| a.1.total_cmp(&b.1));

        // 1. Heavy support archetypes (`Brute`, `Shieldbearer`) brace near stacking zones
        if reg.can_support_formation(enemy.kind)
            && matches!(enemy.kind, EnemyKind::Brute | EnemyKind::Shieldbearer)
            && let Some((zidx, zdist)) = nearest_zone
            && zdist < 6.5
            && !graph.is_supporting(ent)
        {
            vstate.mode = EnemyVerticalMode::Supporting;
            vstate.state_timer = 0.0;
            vstate.target_zone_idx = Some(zidx);
            vstate.active_clip = Some(EnemyPkClip::BraceWall);
            continue;
        }

        // 2. Formation climbers (`Swarmer`, `Stalker`, or `Brute` onto another `Brute`) reserve a nearby support!
        if reg.can_climb_formation(enemy.kind) && horiz_dist < 22.0 {
            let mut best_sup: Option<(Entity, EnemyKind, f32)> = None;
            for &(sup_ent, sup_kind, sup_pos, _, sup_bracing) in &support_candidates {
                if sup_ent == ent {
                    continue;
                }
                // Follow archetype pairing preferences from INTEGRATION.md
                let pair_ok = match enemy.kind {
                    EnemyKind::Swarmer => matches!(
                        sup_kind,
                        EnemyKind::Brute | EnemyKind::Shieldbearer | EnemyKind::Stalker
                    ),
                    EnemyKind::Stalker => {
                        matches!(sup_kind, EnemyKind::Brute | EnemyKind::Shieldbearer)
                    }
                    EnemyKind::Brute => matches!(sup_kind, EnemyKind::Brute),
                    _ => false,
                };
                if !pair_ok {
                    continue;
                }
                let d = pos.0.distance(sup_pos);
                if d > 5.2 {
                    continue;
                }
                let score = d - if sup_bracing { 2.0 } else { 0.0 };
                if best_sup.map(|(_, _, s)| score < s).unwrap_or(true) {
                    best_sup = Some((sup_ent, sup_kind, score));
                }
            }

            if let Some((sup_ent, sup_kind, _)) = best_sup {
                let mut reserved = None;
                for &sock in &PREFERRED_SUPPORT_SOCKETS {
                    if let Some(res) = graph.try_reserve(ent, sup_ent, sup_kind, sock) {
                        reserved = Some(res);
                        break;
                    }
                }
                if let Some(res) = reserved {
                    vstate.mode = EnemyVerticalMode::StackClimbing;
                    vstate.state_timer = 0.0;
                    vstate.reserved_support = Some(res.support);
                    vstate.reserved_socket = res.socket_id;
                    vstate.reserved_gen = res.generation;
                    vstate.target_zone_idx = nearest_zone.map(|(i, _)| i);
                    vstate.active_clip = Some(EnemyPkClip::StackApproach);
                    telemetry.formations_formed = telemetry.formations_formed.saturating_add(1);
                    continue;
                }
            }
        }

        // 3. Non-formation / hover / general elevated pursuit awareness
        if horiz_dist < 18.0 && vstate.mode == EnemyVerticalMode::Ground {
            vstate.mode = EnemyVerticalMode::ElevatedPursuit;
            vstate.state_timer = 0.0;
            vstate.active_clip = Some(if horiz_dist < 7.0 {
                EnemyPkClip::LookUp
            } else {
                EnemyPkClip::ElevatedApproach
            });
        }
    }
}

trait EnemyKindVerticalExt {
    fn is_hovering_vertical(&self) -> bool;
}

impl EnemyKindVerticalExt for EnemyKind {
    fn is_hovering_vertical(&self) -> bool {
        matches!(
            self,
            EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver | EnemyKind::CryoArchon
        )
    }
}

/// Swaps distant `Swarmer`, `Brute`, `Stalker`, and `Shieldbearer` enemies to their single-draw-call
/// LOD mesh (`actors/lod/*.glb`) beyond `distant_anim_throttle_m * 0.85` with hysteresis, while
/// keeping the single live rig entity and full close-up animation graph available at all levels.
#[allow(clippy::type_complexity)]
fn update_enemy_distant_lods(
    settings: Res<UserSettings>,
    mut telemetry: ResMut<VerticalEnemyTelemetry>,
    player_q: Query<&Position, With<Player>>,
    mut enemy_q: Query<(&Enemy, &Position, &mut EnemyVerticalState, &Children)>,
    mut full_vis_q: Query<&mut Visibility, (With<EnemyFullVisual>, Without<EnemyLodVisual>)>,
    mut lod_vis_q: Query<&mut Visibility, (With<EnemyLodVisual>, Without<EnemyFullVisual>)>,
) {
    let Ok(player_pos) = player_q.single() else {
        return;
    };
    let swap_out_dist = (settings.graphics_quality.distant_anim_throttle_m() * 0.82).max(24.0);
    let swap_in_dist = (swap_out_dist - 4.0).max(18.0);
    let swap_out_sq = swap_out_dist * swap_out_dist;
    let swap_in_sq = swap_in_dist * swap_in_dist;

    let mut active_lods = 0usize;
    for (enemy, pos, mut vstate, children) in &mut enemy_q {
        let mut lod_child = None;
        let mut full_child = None;
        for &c in children {
            if lod_vis_q.contains(c) {
                lod_child = Some(c);
            } else if full_vis_q.contains(c) {
                full_child = Some(c);
            }
        }
        let (Some(full_e), Some(lod_e)) = (full_child, lod_child) else {
            continue;
        };

        let is_priority = enemy.being_glory_killed
            || enemy.pinning_player
            || enemy.glory_ready_timer > 0.0
            || enemy.launched
            || matches!(
                vstate.mode,
                EnemyVerticalMode::StackClimbing
                    | EnemyVerticalMode::UpperAttacker
                    | EnemyVerticalMode::Collapsing
            );

        let dist_sq = pos.0.distance_squared(player_pos.0);
        let want_lod = if is_priority {
            false
        } else if vstate.lod_active {
            dist_sq > swap_in_sq
        } else {
            dist_sq > swap_out_sq
        };

        if want_lod != vstate.lod_active {
            vstate.lod_active = want_lod;
            if let Ok(mut fv) = full_vis_q.get_mut(full_e) {
                *fv = if want_lod {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
            if let Ok(mut lv) = lod_vis_q.get_mut(lod_e) {
                *lv = if want_lod {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
        if vstate.lod_active {
            active_lods += 1;
        }
    }
    telemetry.active_lod_swaps = active_lods;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_collision_filter_preserves_world_and_player_layers() {
        let support_layers = support_pair_collision_layers();
        assert!(support_layers.filters.has_all(GameLayer::Arena));
        assert!(support_layers.filters.has_all(GameLayer::Player));
        assert!(support_layers.filters.has_all(GameLayer::Hazard));
        assert!(!support_layers.filters.has_all(GameLayer::Enemy));

        let normal_layers = normal_enemy_collision_layers();
        assert!(normal_layers.filters.has_all(GameLayer::Enemy));
        assert!(normal_layers.filters.has_all(GameLayer::Arena));
    }
}
