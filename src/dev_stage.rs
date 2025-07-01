use avian3d::prelude::*;
use bevy::{input::InputSystems, prelude::*, text::FontSize};

use crate::{
    arena::{ArenaLayout, BarrelRespawnFlash},
    assets::GameAssets,
    combat::{Debris, DebrisPool, PendingImplosion, RadialBlastMessage, StartPinDownRequest},
    enemies::{
        Enemy, EnemyAnimState, EnemyKind, MortarShell, MortarTelegraphRing, SiphonTetherBeam,
        SpawnTelegraph, WaveDirector, spawn_enemy,
    },
    player::{Player, PlayerCamera, PlayerHealth},
    showcase::ShowcaseState,
    state::{
        ChallengeId, GameLayer, GameState, RunStats, SelectedChallenge, SimSet, StartRunRequest,
    },
    upgrades::{ActiveUpgrades, UpgradeId},
    vfx::{
        HitFlashState, ShockwaveRing, SpawnShockwave, SpawnSparks, TriggerHitFlash, VfxParticle,
        VfxParticlePool,
    },
};

const ARCHETYPES: [EnemyKind; 13] = [
    EnemyKind::Swarmer,
    EnemyKind::Brute,
    EnemyKind::VolatileOrb,
    EnemyKind::Stalker,
    EnemyKind::Shieldbearer,
    EnemyKind::Bombardier,
    EnemyKind::SiphonWeaver,
    EnemyKind::Splitter,
    EnemyKind::Phaser,
    EnemyKind::IronWarden,
    EnemyKind::CryoArchon,
    EnemyKind::RicochetOverlord,
    EnemyKind::ApexColossus,
];

const PRESETS: [(KeyCode, u32); 3] = [(KeyCode::F5, 1), (KeyCode::F6, 20), (KeyCode::F7, 40)];

use UpgradeId::{
    DominoMultiplier, FrictionlessAvalanche, KineticAftershock, OverclockedThrusters, PinballNova,
    SonicBoom, SuperElasticity, ZeroFriction,
};

const RICOCHET_LOADOUT: [UpgradeId; 5] = [
    SuperElasticity,
    KineticAftershock,
    PinballNova,
    SuperElasticity,
    DominoMultiplier,
];
const ENDLESS_LOADOUT: [UpgradeId; 5] = [
    SuperElasticity,
    ZeroFriction,
    FrictionlessAvalanche,
    OverclockedThrusters,
    SonicBoom,
];

#[derive(Resource, Default)]
struct Stage {
    archetype: usize,
    god_mode: bool,
    frozen: bool,
    overlay: bool,
    staged_run: bool,
    preset: Option<WavePreset>,
    summary_run_id: Option<u32>,
    protected_hp: Option<(Entity, f32)>,
    holding: bool,
    held: Vec<(Entity, f32, EnemyAnimState)>,
}

struct WavePreset {
    wave: u32,
    previous_player: Option<Entity>,
    challenge: Option<ChallengeId>,
}

#[derive(Component, Default)]
struct StageOverlay {
    next_sample: f64,
}

type WavePopulation = Or<(With<Enemy>, With<SpawnTelegraph>)>;

pub(crate) struct DevStagePlugin;

impl Plugin for DevStagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stage>()
            .add_observer(hold_new_enemy)
            .add_systems(OnEnter(GameState::MainMenu), leave_stage)
            .add_systems(
                OnTransition {
                    exited: GameState::Playing,
                    entered: GameState::GameOver,
                },
                skip_staged_records,
            )
            .add_systems(
                OnTransition {
                    exited: GameState::Playing,
                    entered: GameState::Victory,
                },
                skip_staged_records,
            )
            .add_systems(PreUpdate, stage_hotkeys.after(InputSystems))
            .add_systems(
                FixedUpdate,
                (
                    (apply_preset, protect_player).chain().before(SimSet::Input),
                    hold_idle_enemies
                        .after(SimSet::Combat)
                        .before(SimSet::Ai)
                        .run_if(ai_frozen),
                    release_idle_enemies
                        .after(SimSet::Ai)
                        .before(SimSet::KineticDamage)
                        .run_if(ai_frozen),
                    protect_player.after(SimSet::Combat).before(SimSet::Ai),
                )
                    .run_if(in_state(GameState::Playing))
                    .run_if(showcase_inactive),
            )
            .add_systems(
                PostUpdate,
                (
                    spawn_requested_enemies.after(TransformSystems::Propagate),
                    update_overlay,
                )
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                Last,
                (
                    protect_player.run_if(showcase_inactive),
                    restore_summary_run_id,
                ),
            );
    }
}

fn showcase_inactive(showcase: Res<ShowcaseState>) -> bool {
    !showcase.is_showcase_active()
}

fn leave_stage(
    mut stage: ResMut<Stage>,
    mut challenge: ResMut<SelectedChallenge>,
    mut commands: Commands,
    overlay: Query<Entity, With<StageOverlay>>,
) {
    if let Some(preset) = stage.preset.take() {
        challenge.0 = preset.challenge;
    }
    *stage = Stage::default();
    for entity in &overlay {
        commands.entity(entity).try_despawn();
    }
}

fn stage_hotkeys(world: &mut World) {
    let state = *world.resource::<State<GameState>>().get();
    if state == GameState::Loading || world.resource::<ShowcaseState>().is_showcase_active() {
        return;
    }
    let keys = world.resource::<ButtonInput<KeyCode>>();
    if let Some((_, wave)) = PRESETS.into_iter().find(|&(key, _)| keys.just_pressed(key)) {
        let previous_player = world
            .query_filtered::<Entity, With<Player>>()
            .single(world)
            .ok();
        let challenge = world.resource_mut::<Stage>().preset.take().map_or_else(
            || world.resource_mut::<SelectedChallenge>().0.take(),
            |preset| preset.challenge,
        );
        let mut stage = world.resource_mut::<Stage>();
        stage.preset = Some(WavePreset {
            wave,
            previous_player,
            challenge,
        });
        stage.staged_run = true;
        clear_queued_effects(world);
        world.write_message(StartRunRequest {
            endless_continue: false,
        });
        return;
    }
    if state != GameState::Playing {
        return;
    }

    let (cycle, god, freeze, clear, overlay) = (
        keys.just_pressed(KeyCode::Numpad0),
        keys.just_pressed(KeyCode::F8),
        keys.just_pressed(KeyCode::F1),
        keys.just_pressed(KeyCode::F2),
        keys.just_pressed(KeyCode::F3),
    );
    if cycle || god || freeze || clear || overlay {
        let mut stage = world.resource_mut::<Stage>();
        if cycle {
            stage.archetype = (stage.archetype + 1) % ARCHETYPES.len();
            info!("Stage enemy: {:?}", ARCHETYPES[stage.archetype]);
        }
        if god {
            stage.god_mode = !stage.god_mode;
            info!("Stage god mode: {}", stage.god_mode);
        }
        if freeze {
            stage.frozen = !stage.frozen;
            info!("Stage AI freeze: {}", stage.frozen);
        }
        if overlay {
            stage.overlay = !stage.overlay;
            info!("Stage overlay: {}", stage.overlay);
        }
        stage.staged_run |= god || freeze || clear;
    }
    if clear {
        clear_scene(world);
    }
}

fn apply_preset(
    mut stage: ResMut<Stage>,
    mut stats: ResMut<RunStats>,
    mut director: ResMut<WaveDirector>,
    mut selection: ResMut<SelectedChallenge>,
    mut upgrades: ResMut<ActiveUpgrades>,
    mut player: Query<(Entity, &mut Player, &mut PlayerHealth)>,
) {
    let Some(preset) = &stage.preset else {
        return;
    };
    let Ok((entity, mut player, mut health)) = player.single_mut() else {
        return;
    };
    if preset.previous_player == Some(entity) {
        return;
    }
    let preset = stage.preset.take().unwrap();
    selection.0 = preset.challenge;
    if preset.wave > 1 {
        stats.wave = preset.wave;
        stats.endless_mode = true;
        director.configure_wave_for_mode(preset.wave, None);
        director.spawn_timer = 0.0;
        let extra = if preset.wave == 40 {
            ENDLESS_LOADOUT.as_slice()
        } else {
            &[]
        };
        for &id in RICOCHET_LOADOUT.iter().chain(extra) {
            upgrades.apply(id, Some(&mut player), Some(&mut health));
            let xp = stats.xp_to_next;
            stats.add_xp(xp);
        }
    }
    info!("Stage Wave {} ready", preset.wave);
}

fn protect_player(
    mut stage: ResMut<Stage>,
    mut player: Query<(Entity, &mut PlayerHealth), With<Player>>,
) {
    let Ok((entity, mut health)) = player.single_mut() else {
        return;
    };
    if stage.god_mode {
        // Direct HP costs bypass damage i-frames. Restore those at the simulation boundaries.
        if let Some((_, previous)) = stage.protected_hp.filter(|(player, _)| *player == entity)
            && health.current < previous.min(health.max)
        {
            health.current = previous.min(health.max);
            health.damage_flash = 0.0;
        }
        health.invuln_timer = f32::INFINITY;
        stage.protected_hp = Some((entity, health.current));
    } else if stage.protected_hp.take().is_some() && health.invuln_timer == f32::INFINITY {
        health.invuln_timer = 0.0;
    }
}

fn ai_frozen(stage: Res<Stage>) -> bool {
    stage.frozen
}

fn hold_idle_enemies(
    mut stage: ResMut<Stage>,
    mut enemies: Query<(Entity, &mut Enemy, &mut LinearVelocity)>,
) {
    stage.holding = true;
    for (entity, mut enemy, mut velocity) in &mut enemies {
        if enemy.launched || enemy.pinning_player || enemy.being_glory_killed {
            continue;
        }
        velocity.x = 0.0;
        velocity.z = 0.0;
        if enemy.kind.is_hovering() {
            velocity.y = 0.0;
        }
        hold_enemy(&mut stage, entity, &mut enemy);
    }
}

fn hold_new_enemy(add: On<Add<Enemy>>, mut stage: ResMut<Stage>, mut enemies: Query<&mut Enemy>) {
    if stage.holding
        && let Ok(mut enemy) = enemies.get_mut(add.entity)
    {
        hold_enemy(&mut stage, add.entity, &mut enemy);
    }
}

fn hold_enemy(stage: &mut Stage, entity: Entity, enemy: &mut Enemy) {
    // Use the AI's stagger branch for this tick. Its launch timers and boss lifecycle still run.
    if enemy.stagger_timer != f32::INFINITY {
        stage
            .held
            .push((entity, enemy.stagger_timer, enemy.anim_state));
        enemy.stagger_timer = f32::INFINITY;
    }
}

fn release_idle_enemies(
    mut stage: ResMut<Stage>,
    mut enemies: Query<(&mut Enemy, &mut LinearVelocity)>,
) {
    stage.holding = false;
    for (entity, stagger, animation) in stage.held.drain(..) {
        if let Ok((mut enemy, mut velocity)) = enemies.get_mut(entity)
            && enemy.stagger_timer == f32::INFINITY
        {
            enemy.stagger_timer = stagger;
            if enemy.kind.is_hovering() && !enemy.launched {
                velocity.y = 0.0;
            }
            if enemy.glory_ready_timer <= 0.0
                && !enemy.launched
                && matches!(
                    enemy.anim_state,
                    EnemyAnimState::Stagger | EnemyAnimState::GloryReady
                )
            {
                enemy.anim_state = animation;
            }
        }
    }
}

fn clear_scene(world: &mut World) {
    let mut transient = world.query_filtered::<Entity, Or<(
        With<Enemy>,
        With<SpawnTelegraph>,
        With<MortarShell>,
        With<MortarTelegraphRing>,
        With<SiphonTetherBeam>,
        With<Debris>,
        With<PendingImplosion>,
        With<VfxParticle>,
        With<ShockwaveRing>,
        With<BarrelRespawnFlash>,
    )>>();
    let removed: Vec<_> = transient.iter(world).collect();
    for entity in removed {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }

    let mut flashes = world.query::<(Entity, &mut HitFlashState)>();
    let saved: Vec<_> = flashes
        .iter_mut(world)
        .map(|(entity, mut flash)| (entity, std::mem::take(&mut flash.saved)))
        .collect();
    for (entity, materials) in saved {
        world.entity_mut(entity).remove::<HitFlashState>();
        for (mesh, original) in materials {
            if let Some(mut material) = world.get_mut::<MeshMaterial3d<StandardMaterial>>(mesh) {
                material.0 = original;
            }
        }
    }

    world.resource_mut::<DebrisPool>().entities.clear();
    world.resource_mut::<VfxParticlePool>().entities.clear();
    clear_queued_effects(world);
    world.resource_mut::<WaveDirector>().paused_spawning = true;
    info!("Stage arena cleared. Wave spawning paused until F5–F7.");
}

fn clear_queued_effects(world: &mut World) {
    world.resource_mut::<Messages<RadialBlastMessage>>().clear();
    world
        .resource_mut::<Messages<StartPinDownRequest>>()
        .clear();
    world.resource_mut::<Messages<SpawnSparks>>().clear();
    world.resource_mut::<Messages<SpawnShockwave>>().clear();
    world.resource_mut::<Messages<TriggerHitFlash>>().clear();
}

#[allow(clippy::too_many_arguments)]
fn spawn_requested_enemies(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut stage: ResMut<Stage>,
    stats: Res<RunStats>,
    director: Res<WaveDirector>,
    layout: Res<ArenaLayout>,
    assets: Res<GameAssets>,
    showcase: Res<ShowcaseState>,
    physics: SpatialQuery,
    camera: Query<&GlobalTransform, With<PlayerCamera>>,
    player: Query<&Position, With<Player>>,
    active: Query<Entity, WavePopulation>,
) {
    if showcase.is_showcase_active()
        || keys.just_pressed(KeyCode::F2)
        || PRESETS.iter().any(|&(key, _)| keys.just_pressed(key))
    {
        return;
    }
    let count = if keys.just_pressed(KeyCode::Numpad3) {
        18
    } else if keys.just_pressed(KeyCode::Numpad2) {
        6
    } else if keys.just_pressed(KeyCode::Numpad1) {
        1
    } else {
        return;
    };
    let (Ok(camera), Ok(player)) = (camera.single(), player.single()) else {
        return;
    };
    let kind = ARCHETYPES[stage.archetype];
    let capacity = director.active_cap.saturating_sub(active.iter().count());
    let target = count.min(capacity);
    let arena = SpatialQueryFilter::from_mask(GameLayer::Arena);
    let radius = if kind.is_boss() { 1.4 } else { 1.0 };
    let height = if kind.is_boss() || kind.is_hovering() {
        5.5
    } else {
        3.0
    };
    let clearance = Collider::capsule(radius, height - 2.0 * radius);
    let solid = SpatialQueryFilter::from_mask([
        GameLayer::Arena,
        GameLayer::Player,
        GameLayer::Enemy,
        GameLayer::Hazard,
    ]);

    let mut positions = Vec::with_capacity(target);
    let crosshair = if count == 18 {
        None
    } else {
        let origin = camera.translation();
        let aim = camera.forward();
        physics
            .cast_ray(origin, aim, 180.0, true, &arena)
            .filter(|hit| hit.normal.y >= 0.65)
            .map(|hit| origin + aim * hit.distance)
    };
    let attempts = if count == 18 { count * 12 } else { count };
    for i in 0..attempts {
        if positions.len() == target {
            break;
        }
        let ground = if count == 18 {
            let point = layout.pick_safe_spawn_point(player.0);
            if !layout.is_tactical_clear(point.x, point.z, radius) {
                continue;
            }
            nearby_floor(&physics, &arena, point)
        } else if let Some(center) = crosshair {
            if i == 0 {
                Some(center)
            } else {
                let angle = (i - 1) as f32 * std::f32::consts::TAU / 5.0;
                let offset = Vec3::new(angle.cos(), 0.0, angle.sin()) * (2.0 * radius + 0.65);
                nearby_floor(&physics, &arena, center + offset)
            }
        } else {
            break;
        };
        if let Some(ground) = ground
            && positions
                .iter()
                .all(|p: &Vec3| p.xz().distance_squared(ground.xz()) >= (2.0 * radius).powi(2))
            && physics
                .shape_intersections(
                    &clearance,
                    ground + Vec3::Y * (height * 0.5 + 0.2),
                    Quat::IDENTITY,
                    &solid,
                )
                .is_empty()
        {
            positions.push(ground);
        }
    }
    for &pos in &positions {
        spawn_enemy(
            &mut commands,
            &assets,
            kind,
            false,
            pos + Vec3::Y * 0.2,
            stats.run_id,
        );
    }
    stage.staged_run |= !positions.is_empty();
    info!(
        "Stage spawned {}/{} {:?} (available wave slots: {})",
        positions.len(),
        count,
        kind,
        capacity
    );
}

fn nearby_floor(physics: &SpatialQuery, arena: &SpatialQueryFilter, point: Vec3) -> Option<Vec3> {
    let origin = point + Vec3::Y * 1.25;
    let hit = physics.cast_ray(origin, Dir3::NEG_Y, 2.75, true, arena)?;
    (hit.normal.y >= 0.65).then(|| origin - Vec3::Y * hit.distance)
}

fn update_overlay(
    mut commands: Commands,
    stage: Res<Stage>,
    time: Res<Time<Real>>,
    showcase: Res<ShowcaseState>,
    bodies: Query<&RigidBody, Without<Sleeping>>,
    camera: Query<Entity, With<PlayerCamera>>,
    mut overlay: Query<(Entity, &UiTargetCamera, &mut Text, &mut StageOverlay)>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let visible = stage.overlay && !showcase.is_showcase_active();
    if let Ok((entity, target, mut text, mut overlay)) = overlay.single_mut() {
        if !visible || target.0 != camera {
            commands.entity(entity).try_despawn();
        } else if time.elapsed_secs_f64() >= overlay.next_sample {
            overlay.next_sample = time.elapsed_secs_f64() + 0.2;
            let active = bodies.iter().filter(|body| body.is_dynamic()).count();
            text.0 = format!(
                "{:.1} ms  •  {} active bodies",
                time.delta_secs() * 1000.0,
                active
            );
        }
    } else if visible {
        commands.spawn((
            StageOverlay::default(),
            UiTargetCamera(camera),
            Text::new(""),
            TextFont::from_font_size(FontSize::VMin(2.1)),
            TextLayout::new(Justify::Center, LineBreak::NoWrap),
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Vh(3.0),
                left: Val::Percent(50.0),
                width: Val::VMin(56.25),
                overflow: Overflow::clip(),
                ..default()
            },
            UiTransform::from_translation(Val2::percent(-50.0, 0.0)),
        ));
    }
}

fn skip_staged_records(mut stage: ResMut<Stage>, mut stats: ResMut<RunStats>) {
    if stage.staged_run {
        // SavePlugin treats a zero run ID as a summary without a record to commit.
        stage.summary_run_id = Some(std::mem::take(&mut stats.run_id));
    }
}

fn restore_summary_run_id(mut stage: ResMut<Stage>, mut stats: ResMut<RunStats>) {
    if let Some(run_id) = stage.summary_run_id.take()
        && stats.run_id == 0
    {
        stats.run_id = run_id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::PlayerRecords;

    #[test]
    fn preset_waits_for_the_new_player_and_applies_a_legal_loadout() {
        let mut app = App::new();
        app.add_plugins((bevy::state::app::StatesPlugin, DevStagePlugin))
            .insert_state(GameState::Playing)
            .configure_sets(
                FixedUpdate,
                (
                    SimSet::Input,
                    SimSet::Combat,
                    SimSet::Ai,
                    SimSet::KineticDamage,
                )
                    .chain(),
            )
            .init_resource::<ShowcaseState>()
            .init_resource::<RunStats>()
            .init_resource::<WaveDirector>()
            .init_resource::<ActiveUpgrades>()
            .init_resource::<SelectedChallenge>();
        let world = app.world_mut();
        let old_player = world
            .spawn((Player::default(), PlayerHealth::default()))
            .id();
        world.resource_mut::<Stage>().preset = Some(WavePreset {
            wave: 40,
            previous_player: Some(old_player),
            challenge: None,
        });
        world.run_schedule(FixedUpdate);
        assert_eq!(world.resource::<WaveDirector>().wave, 1);

        world.despawn(old_player);
        world.spawn((Player::default(), PlayerHealth::default()));
        world.run_schedule(FixedUpdate);

        assert_eq!(world.resource::<WaveDirector>().wave, 40);
        assert_eq!(world.resource::<RunStats>().wave, 40);
        assert_eq!(world.resource::<RunStats>().level, 11);
        assert!(world.resource::<RunStats>().endless_mode);

        let mut legal = ActiveUpgrades::default();
        for &id in RICOCHET_LOADOUT.iter().chain(&ENDLESS_LOADOUT) {
            assert!(id.is_unlocked(&PlayerRecords::default()));
            assert!(legal.count(id) < id.max_stacks());
            if id.synergy_parents().is_some() {
                assert!(legal.is_synergy_unlocked(id));
            }
            legal.apply(id, None, None);
        }
        let actual = world.resource::<ActiveUpgrades>();
        for id in [
            SuperElasticity,
            PinballNova,
            FrictionlessAvalanche,
            SonicBoom,
        ] {
            assert_eq!(actual.count(id), legal.count(id));
        }
    }
}
