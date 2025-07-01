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

