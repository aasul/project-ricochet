use crate::{
    arena::{
        ARENA_HALF_SIZE, ArenaArchetype, ArenaLayout, ArenaTerminal, AuthoredColliderDebug,
        GravityWellHazard, LaserPylonHazard, MapSeed,
    },
    assets::{AssetAuditStats, BoundAnimationPlayer, GameAssets, RigAnimationBinding},
    audio::{GameAudio, MusicAssets},
    combat::{
        ActiveGloryKill, ActivePinStruggle, CombatState, Debris, DebrisPool, GloryKillKind,
        MAX_DEBRIS, PinClipKind, PinPhase, StartPinDownRequest, launch_enemy_state,
        spawn_debris_burst,
    },
    enemies::{BossHealth, Enemy, EnemyKind, WaveDirector, spawn_enemy},
    glory_kill::EnemyBoneCache,
    milestone::MilestoneRegistry,
    player::{Player, PlayerHealth, PlayerInputBuffer, ViewmodelRig},
    quests::{
        BiomePortal, BloodShrine, CursedContractShrine, ForgePurchaseAction, ForgeTerminal,
        Lootbox, LootboxReward, QuestEvent, QuestKind, QuestTracker, RelicPedestal,
        SpawnActSanctuaryRequest, spawn_blood_shrine, spawn_lootbox, spawn_relic_pedestal,
    },
    save::{CodexMilestoneId, MetaUpgradeId, PlayerRecords},
    state::{
        AdvanceActRequest, ArenaEntity, BiomeAct, ChallengeId, CharacterId, GameState,
        GauntletModId, HitStopState, MutatorKind, RunMutators, RunStats, SelectedCharacter,
        StartRunRequest, daily_seed_u64,
    },
    upgrades::{ActiveUpgrades, PendingUpgradeDraft, UPGRADE_COUNT, UpgradeId},
    vertical::{FormationSupportGraph, FpPkClip, VerticalRegistry},
    vertical_enemies::{EnemyLodVisual, EnemyVerticalState, VerticalEnemyTelemetry},
    vertical_player::{ContactViewmodelRig, ParkourMode, PlayerParkourState},
    vfx::{DecalKind, DecalPool, SpawnCombatLight, SpawnDecal},
};
use avian3d::prelude::*;
use bevy::{
    app::AppExit,
    audio::AudioSource,
    ecs::system::SystemParam,
    prelude::*,
    render::view::window::screenshot::{Screenshot, save_to_disk},
    world_serialization::WorldAssetRoot,
};

fn maybe_capture_shot(commands: &mut Commands, name: &str) {
    if let Ok(dir) = std::env::var("RICOCHET_CAPTURE_DIR")
        && !dir.is_empty()
    {
        let _ = std::fs::create_dir_all(&dir);
        let path = std::path::PathBuf::from(dir).join(format!("{name}.png"));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
}

#[derive(Resource, Reflect, Default, Debug, Clone)]
#[reflect(Resource)]
pub struct VerifyReport {
    pub active: bool,
    pub completed: bool,
    pub gate1_assets_audio: Option<bool>,
    pub gate2_anti_tunneling: Option<bool>,
    pub gate3_domino_chain: Option<bool>,
    pub gate4_debris_cap: Option<bool>,
    pub gate5_upgrade_effects: Option<bool>,
    pub gate6_pause_teardown: Option<bool>,
    pub gate7_stress_150: Option<bool>,
    pub gate8_lootbox_quest: Option<bool>,
    pub gate9_glory_kill_gibs: Option<bool>,
    pub gate10_roguelike_expansion: Option<bool>,
    pub gate11_megamaps_drop_synergies: Option<bool>,
    pub gate12_pin_down_struggle: Option<bool>,
    pub gate13_smooth_traversal: Option<bool>,
    pub gate14_expansion_roster_codex: Option<bool>,
    pub gate15_new_enemies_bosses: Option<bool>,
    pub gate16_acts_forge_hazards: Option<bool>,
    pub gate17_milestone_overhaul: Option<bool>,
    pub gate18_vertical_combat: Option<bool>,
    pub stress_mean_ms: f32,
    pub stress_p99_ms: f32,
    pub summary_lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerifyStage {
    WaitForMainMenu,
    StartInitialRun,
    Gate1SpawnActors,
    Gate1Check,
    Gate2Setup,
    Gate2Monitor,
    Gate3Setup,
    Gate3Fire,
    Gate3Monitor,
    Gate4Run,
    Gate5Run,
    Gate6TriggerHitStopPause,
    Gate6WaitPaused,
    Gate6Resume,
    Gate6CheckUnpausedAndGameOver,
    Gate6RestartRun,
    Gate6VerifyTeardown,
    Gate7Setup,
    Gate7Monitor,
    Gate8SetupLootbox,
    Gate8PunchLootbox,
    Gate8VerifyLootboxAndQuest,
    Gate8VerifyQuestAndRestart,
    Gate8VerifyTeardown,
    Gate9Setup,
    Gate9TriggerSwarmer,
    Gate9MonitorSwarmer,
    Gate9TriggerBrute,
    Gate9MonitorBrute,
    Gate9VerifyTeardown,
    Gate10StartAsReaper,
    Gate10SpawnExpansionActors,
    Gate10VerifySystemsAndBoss,
    Gate10WaitBossDrop,
    Gate10VerifyTeardown,
    Gate11StartSecondRun,
    Gate11SetupAirborneAndSynergies,
    Gate11MonitorAirborneDrop,
    Gate12Setup,
    Gate12TriggerGore,
    Gate12MonitorGore,
    Gate12TriggerSmash,
    Gate12MonitorSmash,
    Gate12VerifyTeardown,
    Gate13FlatWalkSetup,
    Gate13FlatWalkMonitor,
    Gate13RampWalkSetup,
    Gate13RampWalkMonitor,
    Gate14Setup,
    Gate14Verify,
    Gate15Setup,
    Gate15TriggerSplitterGk,
    Gate15MonitorSplitterGk,
    Gate15TriggerPhaserGk,
    Gate15MonitorPhaserGk,
    Gate15VerifyBossesAndTeardown,
    Gate16SpawnSanctuaryAndForge,
    Gate16VerifySanctuaryAndAdvanceAct2,
    Gate16VerifyAct2AndAdvanceAct3,
    Gate16VerifyAct3,
    Gate17Setup,
    Gate17CheckAnimAndSocket,
    Gate17MonitorStagedGk,
    Gate17VerifyTeardown,
    Gate18Setup,
    Gate18VerifyParkourAndFormations,
    Gate18VerifyCollapseAndTeardown,
    Done,
}

#[derive(Resource)]
struct VerifyRunner {
    stage: VerifyStage,
    frames_in_stage: u32,
    elapsed_in_stage: f32,
    gate2_target: Option<Entity>,
    gate2_max_abs_x: f32,
    gate2_max_abs_z: f32,
    gate2_any_nan: bool,
    gate2_start_kills: u32,
    gate3_start_kills: u32,
    gate_lane_origin: Vec3,
    gate4_bursts_done: u32,
    gate4_peak_debris: usize,
    gate6_prev_run_id: u32,
    gate6_resume_ok: bool,
    gate7_frame_ms: Vec<f32>,
    gate7_any_nan: bool,
    gate8_lootbox: Option<Entity>,
    gate8_anim_bound_ok: bool,
    gate8_opened_on_punch: bool,
    gate8_score_before_quest: u64,
    gate8_lootboxes_before_quest: u32,
    gate8_quest_reward_ok: bool,
    gate8_prev_run_id: u32,
    gate9_swarmer: Option<Entity>,
    gate9_brute: Option<Entity>,
    gate9_vm_clip_ok: bool,
    gate9_victim_clip_ok: bool,
    gate9_brute_clip_ok: bool,
    gate9_gibs_spawned: usize,
    gate9_peak_debris: usize,
    gate9_rewards_ok: bool,
    gate9_victims_despawned: bool,
    gate9_prev_run_id: u32,
    gate10_spawned_actors: Vec<Entity>,
    gate10_warden: Option<Entity>,
    gate10_anims_ok: bool,
    gate10_synergy_reroll_ok: bool,
    gate10_mutator_ok: bool,
    gate10_boss_phase2_ok: bool,
    gate10_boss_glory_ok: bool,
    gate10_relic_drop_ok: bool,
    gate10_prev_run_id: u32,
    gate11_prev_run_id: u32,
    gate11_prev_seed: u64,
    gate11_prev_fp: (u64, ArenaArchetype, Vec3, Vec3),
    gate11_seed_layout_ok: bool,
    gate11_teardown_ok: bool,
    gate11_synergies_ok: bool,
    gate11_airborne_target: Option<Entity>,
    gate11_drop_cleared_bounces: bool,
    gate11_drop_downward_ok: bool,
    gate11_any_nan: bool,
    gate12_clips_bound_ok: bool,
    gate12_enemy_rigs: Vec<Entity>,
    gate12_rigs_bound_ok: bool,
    gate12_swarmer: Option<Entity>,
    gate12_brute: Option<Entity>,
    gate12_start_kills: u32,
    gate12_start_style: f32,
    gate12_loop_clip_ok: bool,
    gate12_gore_clip_ok: bool,
    gate12_gore_ok: bool,
    gate12_smash_clip_ok: bool,
    gate12_smash_ok: bool,
    gate12_prev_run_id: u32,
    gate13_flat_start: Vec3,
    gate13_flat_crossed_seam: bool,
    gate13_flat_min_speed: f32,
    gate13_flat_speed_sum: f32,
    gate13_flat_speed_samples: u32,
    gate13_flat_backward_snaps: u32,
    gate13_flat_prev_tf: Option<Vec3>,
    gate13_flat_ok: bool,
    gate13_ramp_start: Vec3,
    gate13_ramp_dir: Vec3,
    gate13_ramp_run: f32,
    gate13_ramp_top_y: f32,
    gate13_ramp_max_y: f32,
    gate13_ramp_min_speed: f32,
    gate13_ramp_backward_snaps: u32,
    gate13_ramp_prev_tf: Option<Vec3>,
    gate13_any_nan: bool,
    // Gate 14
    gate14_vm_entities: Vec<Entity>,
    // Gate 15
    gate15_splitter: Option<Entity>,
    gate15_phaser: Option<Entity>,
    gate15_cryo_archon: Option<Entity>,
    gate15_apex_colossus: Option<Entity>,
    gate15_splitter_clip_ok: bool,
    gate15_phaser_clip_ok: bool,
    gate15_bosses_p2_ok: bool,
    gate15_bosses_bound_ok: bool,
    gate15_relics_before: usize,
    gate15_prev_run_id: u32,
    // Gate 16
    gate16_sanctuary_bound_ok: bool,
    gate16_forge_ok: bool,
    gate16_act1_run_id: u32,
    gate16_act2_ok: bool,
    gate16_act2_run_id: u32,
    // Gate 17
    gate17_maps_ok: bool,
    gate17_live_world_ok: bool,
    gate17_rc_anims_ok: bool,
    gate17_sockets_ok: bool,
    gate17_staged_gk_ok: bool,
    gate17_vfx_ok: bool,
    gate17_swarmer: Option<Entity>,
    gate17_brute: Option<Entity>,
    gate17_prev_run_id: u32,
    // Gate 18 (Vertical Combat & Parkour)
    gate18_maps4_ok: bool,
    gate18_contact_glove_ok: bool,
    gate18_parkour_events_ok: bool,
    gate18_support_socket_ok: bool,
    gate18_formation_ok: bool,
    gate18_collapse_ok: bool,
    gate18_lod_swap_ok: bool,
    gate18_brute: Option<Entity>,
    gate18_swarmer: Option<Entity>,
    gate18_distant_swarmer: Option<Entity>,
    gate18_prev_run_id: u32,
}

impl Default for VerifyRunner {
    fn default() -> Self {
        Self {
            stage: VerifyStage::WaitForMainMenu,
            frames_in_stage: 0,
            elapsed_in_stage: 0.0,
            gate2_target: None,
            gate2_max_abs_x: 0.0,
            gate2_max_abs_z: 0.0,
            gate2_any_nan: false,
            gate2_start_kills: 0,
            gate3_start_kills: 0,
            gate_lane_origin: Vec3::ZERO,
            gate4_bursts_done: 0,
            gate4_peak_debris: 0,
            gate6_prev_run_id: 0,
            gate6_resume_ok: false,
            gate7_frame_ms: Vec::with_capacity(512),
            gate7_any_nan: false,
            gate8_lootbox: None,
            gate8_anim_bound_ok: false,
            gate8_opened_on_punch: false,
            gate8_score_before_quest: 0,
            gate8_lootboxes_before_quest: 0,
            gate8_quest_reward_ok: false,
            gate8_prev_run_id: 0,
            gate9_swarmer: None,
            gate9_brute: None,
            gate9_vm_clip_ok: false,
            gate9_victim_clip_ok: false,
            gate9_brute_clip_ok: false,
            gate9_gibs_spawned: 0,
            gate9_peak_debris: 0,
            gate9_rewards_ok: false,
            gate9_victims_despawned: false,
            gate9_prev_run_id: 0,
            gate10_spawned_actors: Vec::new(),
            gate10_warden: None,
            gate10_anims_ok: false,
            gate10_synergy_reroll_ok: false,
            gate10_mutator_ok: false,
            gate10_boss_phase2_ok: false,
            gate10_boss_glory_ok: false,
            gate10_relic_drop_ok: false,
            gate10_prev_run_id: 0,
            gate11_prev_run_id: 0,
            gate11_prev_seed: 0,
            gate11_prev_fp: (0, ArenaArchetype::SunkenFoundry, Vec3::ZERO, Vec3::ZERO),
            gate11_seed_layout_ok: false,
            gate11_teardown_ok: false,
            gate11_synergies_ok: false,
            gate11_airborne_target: None,
            gate11_drop_cleared_bounces: false,
            gate11_drop_downward_ok: false,
            gate11_any_nan: false,
            gate12_clips_bound_ok: false,
            gate12_enemy_rigs: Vec::new(),
            gate12_rigs_bound_ok: false,
            gate12_swarmer: None,
            gate12_brute: None,
            gate12_start_kills: 0,
            gate12_start_style: 0.0,
            gate12_loop_clip_ok: false,
            gate12_gore_clip_ok: false,
            gate12_gore_ok: false,
            gate12_smash_clip_ok: false,
            gate12_smash_ok: false,
            gate12_prev_run_id: 0,
            gate13_flat_start: Vec3::ZERO,
            gate13_flat_crossed_seam: false,
            gate13_flat_min_speed: f32::MAX,
            gate13_flat_speed_sum: 0.0,
            gate13_flat_speed_samples: 0,
            gate13_flat_backward_snaps: 0,
            gate13_flat_prev_tf: None,
            gate13_flat_ok: false,
            gate13_ramp_start: Vec3::ZERO,
            gate13_ramp_dir: Vec3::NEG_Z,
            gate13_ramp_run: 0.0,
            gate13_ramp_top_y: 0.0,
            gate13_ramp_max_y: f32::MIN,
            gate13_ramp_min_speed: f32::MAX,
            gate13_ramp_backward_snaps: 0,
            gate13_ramp_prev_tf: None,
            gate13_any_nan: false,
            gate14_vm_entities: Vec::new(),
            gate15_splitter: None,
            gate15_phaser: None,
            gate15_cryo_archon: None,
            gate15_apex_colossus: None,
            gate15_splitter_clip_ok: false,
            gate15_phaser_clip_ok: false,
            gate15_bosses_p2_ok: false,
            gate15_bosses_bound_ok: false,
            gate15_relics_before: 0,
            gate15_prev_run_id: 0,
            gate16_sanctuary_bound_ok: false,
            gate16_forge_ok: false,
            gate16_act1_run_id: 0,
            gate16_act2_ok: false,
            gate16_act2_run_id: 0,
            gate17_maps_ok: false,
            gate17_live_world_ok: false,
            gate17_rc_anims_ok: false,
            gate17_sockets_ok: false,
            gate17_staged_gk_ok: false,
            gate17_vfx_ok: false,
            gate17_swarmer: None,
            gate17_brute: None,
            gate17_prev_run_id: 0,
            gate18_maps4_ok: false,
            gate18_contact_glove_ok: false,
            gate18_parkour_events_ok: false,
            gate18_support_socket_ok: false,
            gate18_formation_ok: false,
            gate18_collapse_ok: false,
            gate18_lod_swap_ok: false,
            gate18_brute: None,
            gate18_swarmer: None,
            gate18_distant_swarmer: None,
            gate18_prev_run_id: 0,
        }
    }
}

pub struct VerifyPlugin {
    pub auto_run: bool,
}

impl Plugin for VerifyPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<VerifyReport>()
            .insert_resource(VerifyReport {
                active: self.auto_run,
                ..default()
            })
            .init_resource::<VerifyRunner>()
            .add_systems(Update, drive_verification_suite);
    }
}

#[derive(SystemParam)]
struct VerifyResources<'w> {
    state: Res<'w, State<GameState>>,
    next_state: ResMut<'w, NextState<GameState>>,
    real_time: Res<'w, Time<Real>>,
    physics_time: ResMut<'w, Time<Physics>>,
    assets: Option<Res<'w, GameAssets>>,
    audit: Res<'w, AssetAuditStats>,
    audio: Option<Res<'w, GameAudio>>,
    music_assets: Option<Res<'w, MusicAssets>>,
    audio_sources: Res<'w, Assets<AudioSource>>,
    map_seed: Res<'w, MapSeed>,
    layout: Res<'w, ArenaLayout>,
    stats: ResMut<'w, RunStats>,
    combat: ResMut<'w, CombatState>,
    active_gk: Res<'w, ActiveGloryKill>,
    active_pin: ResMut<'w, ActivePinStruggle>,
    director: ResMut<'w, WaveDirector>,
    quests: ResMut<'w, QuestTracker>,
    upgrades: ResMut<'w, ActiveUpgrades>,
    draft: ResMut<'w, PendingUpgradeDraft>,
    selected_char: ResMut<'w, SelectedCharacter>,
    mutators: ResMut<'w, RunMutators>,
    hit_stop: ResMut<'w, HitStopState>,
    debris_pool: ResMut<'w, DebrisPool>,
    decal_pool: Res<'w, DecalPool>,
    milestone: Res<'w, MilestoneRegistry>,
    vertical: Res<'w, VerticalRegistry>,
    formation_graph: ResMut<'w, FormationSupportGraph>,
    vert_enemy_tel: Res<'w, VerticalEnemyTelemetry>,
    input_buf: ResMut<'w, PlayerInputBuffer>,
    keys: ResMut<'w, ButtonInput<KeyCode>>,
    quest_writer: MessageWriter<'w, QuestEvent>,
    pin_writer: MessageWriter<'w, StartPinDownRequest>,
    start_writer: MessageWriter<'w, StartRunRequest>,
    sanctuary_writer: MessageWriter<'w, SpawnActSanctuaryRequest>,
    forge_writer: MessageWriter<'w, ForgePurchaseAction>,
    advance_act_writer: MessageWriter<'w, AdvanceActRequest>,
    decal_writer: MessageWriter<'w, SpawnDecal>,
    combat_light_writer: MessageWriter<'w, SpawnCombatLight>,
    exit_writer: MessageWriter<'w, AppExit>,
}

#[derive(SystemParam)]
struct VerifyWorldQueries<'w, 's> {
    names: Query<'w, 's, &'static Name>,
    lootbox_q: Query<'w, 's, (Entity, &'static Lootbox, Option<&'static BoundAnimationPlayer>)>,
    shrine_q: Query<'w, 's, (Entity, &'static BloodShrine, Option<&'static BoundAnimationPlayer>)>,
    relic_q: Query<'w, 's, (Entity, &'static RelicPedestal, Option<&'static BoundAnimationPlayer>)>,
    forge_q: Query<'w, 's, (Entity, Option<&'static BoundAnimationPlayer>), With<ForgeTerminal>>,
    portal_q: Query<'w, 's, (Entity, Option<&'static BoundAnimationPlayer>), With<BiomePortal>>,
    cursed_q: Query<'w, 's, (Entity, Option<&'static BoundAnimationPlayer>), With<CursedContractShrine>>,
    laser_q: Query<'w, 's, Option<&'static BoundAnimationPlayer>, With<LaserPylonHazard>>,
    grav_well_q: Query<'w, 's, Option<&'static BoundAnimationPlayer>, With<GravityWellHazard>>,
    authored_col_q: Query<'w, 's, &'static AuthoredColliderDebug>,
    terminal_q: Query<'w, 's, &'static ArenaTerminal>,
    bone_cache_q: Query<'w, 's, &'static EnemyBoneCache>,
    parkour_q: Query<'w, 's, &'static mut PlayerParkourState, With<Player>>,
    contact_vm_q: Query<
        'w,
        's,
        (&'static Visibility, Option<&'static BoundAnimationPlayer>),
        With<ContactViewmodelRig>,
    >,
    enemy_vert_q: Query<'w, 's, &'static EnemyVerticalState, With<Enemy>>,
    enemy_lod_q: Query<'w, 's, &'static Visibility, With<EnemyLodVisual>>,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn drive_verification_suite(
    mut commands: Commands,
    mut report: ResMut<VerifyReport>,
    mut runner: ResMut<VerifyRunner>,
    mut r: VerifyResources,
    mut player_q: Query<
        (
            &mut Position,
            &mut Transform,
            &mut Player,
            &mut PlayerHealth,
            &mut LinearVelocity,
        ),
        Without<Enemy>,
    >,
    mut enemy_q: Query<
        (
            Entity,
            &Transform,
            &mut LinearVelocity,
            &mut Enemy,
            &mut Friction,
            &mut GravityScale,
            Option<&BoundAnimationPlayer>,
        ),
        Without<Player>,
    >,
    vm_q: Query<&BoundAnimationPlayer, With<ViewmodelRig>>,
    mut wq: VerifyWorldQueries,
    mut boss_q: Query<&mut BossHealth>,
    bound_q: Query<&BoundAnimationPlayer>,
    debris_q: Query<(Entity, &Name), With<Debris>>,
    arena_q: Query<(Entity, &ArenaEntity)>,
    all_tf_q: Query<&Transform, Without<Player>>,
) {
    let lootbox_q = &wq.lootbox_q;
    let shrine_q = &wq.shrine_q;
    let relic_q = &wq.relic_q;
    let forge_q = &wq.forge_q;
    let portal_q = &wq.portal_q;
    let cursed_q = &wq.cursed_q;
    let laser_q = &wq.laser_q;
    let grav_well_q = &wq.grav_well_q;
    if !report.active || report.completed {
        return;
    }

    let dt = r.real_time.delta_secs();
    runner.frames_in_stage += 1;
    runner.elapsed_in_stage += dt;

    let advance = |runner: &mut VerifyRunner, next: VerifyStage| {
        runner.stage = next;
        runner.frames_in_stage = 0;
        runner.elapsed_in_stage = 0.0;
    };

    match runner.stage {
        VerifyStage::WaitForMainMenu => {
            if *r.state.get() == GameState::MainMenu && r.assets.is_some() {
                if runner.frames_in_stage == 4 {
                    maybe_capture_shot(&mut commands, "01_main_menu_sink_works");
                }
                if runner.frames_in_stage >= 6 {
                    advance(&mut runner, VerifyStage::StartInitialRun);
                }
            }
        }

        VerifyStage::StartInitialRun => {
            r.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
            advance(&mut runner, VerifyStage::Gate1SpawnActors);
        }

        VerifyStage::Gate1SpawnActors => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                let base = r.layout.pick_clear_north_lane(12.0);
                let gpos = |dx: f32, dz: f32| {
                    let x = base.x + dx;
                    let z = base.z + dz;
                    Vec3::new(x, r.layout.ground_y_at(x, z), z)
                };
                spawn_enemy(&mut commands, assets, EnemyKind::Swarmer, false, gpos(-3.0, -3.0), rid);
                spawn_enemy(&mut commands, assets, EnemyKind::Brute, true, gpos(0.0, -5.0), rid);
                spawn_enemy(&mut commands, assets, EnemyKind::VolatileOrb, false, gpos(3.0, -3.0), rid);
                spawn_lootbox(
                    &mut commands,
                    assets,
                    gpos(6.0, -3.0),
                    LootboxReward::OverdriveFountain,
                    rid,
                );
            }
            advance(&mut runner, VerifyStage::Gate1Check);
        }

        VerifyStage::Gate1Check => {
            if runner.frames_in_stage == 12 {
                maybe_capture_shot(&mut commands, "02_act1_gameplay_dual_sump");
            }
            if runner.frames_in_stage < 18 {
                return;
            }
            let expected_glbs = if r.audit.vertical_enabled {
                crate::assets::TOTAL_EXPECTED_GLBS_WITH_VERTICAL
            } else {
                crate::assets::TOTAL_EXPECTED_GLBS
            };
            let vertical_assets_ok = !r.audit.vertical_enabled
                || (r.audit.pk_clips_bound >= 1232
                    && r.audit.vertical_maps_loaded == 4
                    && r.audit.vertical_lods_loaded == 4
                    && r.audit.contact_gauntlet_loaded);
            let glbs_ok = r.audit.glbs_expected == expected_glbs
                && r.audit.glbs_loaded == r.audit.glbs_expected
                && r.audit.glbs_failed == 0
                && r.audit.clip_fallback_warnings == 0
                && r.audit.rc_clips_bound >= 477
                && r.audit.staged_exec_clips_bound >= 140
                && r.audit.authored_maps_loaded == 4
                && vertical_assets_ok;
            let anims_ok =
                r.audit.unbound_animation_errors == 0 && r.audit.bound_animation_players >= 5;
            let sfx_pack_ok = r.audit.sfx_expected >= 67
                && r.audit.sfx_loaded == r.audit.sfx_expected
                && r.audit.sfx_failed == 0;
            let mut audio_ok = false;
            let mut valid_wavs = 0usize;
            let mut expected_wavs = 0usize;
            if let Some(audio) = r.audio.as_deref() {
                let handles = audio.all_handles();
                expected_wavs = handles.len();
                for h in handles {
                    if let Some(src) = r.audio_sources.get(h)
                        && src.bytes.len() > 44
                        && &src.bytes[0..4] == b"RIFF"
                        && &src.bytes[8..12] == b"WAVE"
                    {
                        valid_wavs += 1;
                    }
                }
                audio_ok = sfx_pack_ok && expected_wavs >= 69 && valid_wavs == expected_wavs;
            }
            let mut music_ok = false;
            let mut valid_music = 0usize;
            let mut expected_music = 0usize;
            if let Some(music) = r.music_assets.as_deref() {
                let handles = music.all_handles();
                expected_music = handles.len();
                for h in handles {
                    if let Some(src) = r.audio_sources.get(h)
                        && src.bytes.len() > 64
                    {
                        valid_music += 1;
                    }
                }
                music_ok = expected_music == 7 && valid_music == 7 && r.audit.music_failed == 0;
            }
            let pass = glbs_ok && anims_ok && audio_ok && music_ok;
            report.gate1_assets_audio = Some(pass);
            let msg = format!(
                "GATE 1 (Asset & Audio Integrity): {} | GLBs={}/{} failed={} fallbacks={} pk_clips={} vmaps={} lods={} | BoundAnimPlayers={} unbound_err={} | SFXPack={}/{} ValidWAVs={}/{} | MusicTracks={}/{}",
                if pass { "PASS" } else { "FAIL" },
                r.audit.glbs_loaded,
                r.audit.glbs_expected,
                r.audit.glbs_failed,
                r.audit.clip_fallback_warnings,
                r.audit.pk_clips_bound,
                r.audit.vertical_maps_loaded,
                r.audit.vertical_lods_loaded,
                r.audit.bound_animation_players,
                r.audit.unbound_animation_errors,
                r.audit.sfx_loaded,
                r.audit.sfx_expected,
                valid_wavs,
                expected_wavs,
                valid_music,
                expected_music
            );
            info!("{msg}");
            report.summary_lines.push(msg);

            for (e, _, _, _, _, _, _) in &enemy_q {
                commands.entity(e).try_despawn();
            }
            for (e, _, _) in lootbox_q {
                commands.entity(e).try_despawn();
            }
            advance(&mut runner, VerifyStage::Gate2Setup);
        }

        VerifyStage::Gate2Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            if let Some(assets) = r.assets.as_deref() {
                // Spawn Swarmer near North wall (-Z = -80m) above local terrain and launch straight North at max velocity!
                let gx = 10.0f32;
                let gz = -(ARENA_HALF_SIZE - 6.5);
                let gy = r.layout.ground_y_at(gx, gz).max(r.layout.ground_y_at(gx, -(ARENA_HALF_SIZE - 2.0))) + 0.3;
                let target = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Swarmer,
                    false,
                    Vec3::new(gx, gy, gz),
                    r.stats.run_id,
                );
                runner.gate2_target = Some(target);
                runner.gate2_max_abs_x = 0.0;
                runner.gate2_max_abs_z = 0.0;
                runner.gate2_any_nan = false;
                runner.gate2_start_kills = r.stats.kills;
                advance(&mut runner, VerifyStage::Gate2Monitor);
            }
        }

        VerifyStage::Gate2Monitor => {
            if runner.frames_in_stage == 2
                && let Some(target) = runner.gate2_target
                    && let Ok((_, _, mut vel, mut enemy, mut fric, mut grav, _)) =
                        enemy_q.get_mut(target)
                    {
                        vel.0 = Vec3::new(0.0, 2.0, -68.0);
                        launch_enemy_state(
                            &mut enemy,
                            &mut fric,
                            &mut grav,
                            vel.0,
                            &r.upgrades,
                            1,
                            false,
                        );
                        enemy.launch_grace = 0.0;
                    }

            let mut target_alive = false;
            for (e, tf, _, _, _, _, _) in &enemy_q {
                if !tf.translation.is_finite() {
                    runner.gate2_any_nan = true;
                } else {
                    runner.gate2_max_abs_x = runner.gate2_max_abs_x.max(tf.translation.x.abs());
                    runner.gate2_max_abs_z = runner.gate2_max_abs_z.max(tf.translation.z.abs());
                }
                if Some(e) == runner.gate2_target {
                    target_alive = true;
                }
            }

            let shattered = !target_alive && r.stats.kills > runner.gate2_start_kills;
            if (runner.frames_in_stage > 4 && shattered) || runner.elapsed_in_stage >= 1.5 {
                let bound_limit = ARENA_HALF_SIZE + 1.0;
                let bounds_ok =
                    runner.gate2_max_abs_x <= bound_limit && runner.gate2_max_abs_z <= bound_limit;
                let pass = shattered && bounds_ok && !runner.gate2_any_nan;
                report.gate2_anti_tunneling = Some(pass);
                let msg = format!(
                    "GATE 2 (Anti-Tunneling): {} | shattered={} max_|x|={:.2} max_|z|={:.2} any_nan={}",
                    if pass { "PASS" } else { "FAIL" },
                    shattered,
                    runner.gate2_max_abs_x,
                    runner.gate2_max_abs_z,
                    runner.gate2_any_nan
                );
                info!("{msg}");
                report.summary_lines.push(msg);

                for (e, _, _, _, _, _, _) in &enemy_q {
                    commands.entity(e).try_despawn();
                }
                advance(&mut runner, VerifyStage::Gate3Setup);
            }
        }

        VerifyStage::Gate3Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.stats.chain_kills = 0;
            r.stats.chain_timer = 0.0;
            r.stats.max_chain = 0;
            r.combat.punch_cooldown = 0.0;
            runner.gate3_start_kills = r.stats.kills;

            // Pick a guaranteed clear flat North lane on the generated 160m procedural map
            let lane = r.layout.pick_clear_north_lane(16.0);
            runner.gate_lane_origin = lane;
            if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
            }
            if let Some(assets) = r.assets.as_deref() {
                for i in 0..6 {
                    let z = lane.z - 2.7 - (i as f32) * 1.9;
                    spawn_enemy(
                        &mut commands,
                        assets,
                        EnemyKind::Swarmer,
                        false,
                        Vec3::new(lane.x, lane.y, z),
                        r.stats.run_id,
                    );
                }
            }
            advance(&mut runner, VerifyStage::Gate3Fire);
        }

        VerifyStage::Gate3Fire => {
            let lane = runner.gate_lane_origin;
            if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
            }
            if runner.frames_in_stage >= 4 {
                r.input_buf.primary_fire_pressed = true;
                advance(&mut runner, VerifyStage::Gate3Monitor);
            }
        }

        VerifyStage::Gate3Monitor => {
            let kills_gained = r.stats.kills.saturating_sub(runner.gate3_start_kills);
            if (kills_gained >= 3 && r.stats.max_chain >= 3 && runner.elapsed_in_stage >= 0.9)
                || runner.elapsed_in_stage >= 2.2
            {
                let pass = kills_gained >= 3 && r.stats.max_chain >= 3;
                report.gate3_domino_chain = Some(pass);
                let msg = format!(
                    "GATE 3 (Domino Chain Propagation): {} | chain_kills_gained={} RunStats.max_chain={}",
                    if pass { "PASS" } else { "FAIL" },
                    kills_gained,
                    r.stats.max_chain
                );
                info!("{msg}");
                report.summary_lines.push(msg);

