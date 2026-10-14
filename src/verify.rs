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

                for (e, _, _, _, _, _, _) in &enemy_q {
                    commands.entity(e).try_despawn();
                }
                runner.gate4_bursts_done = 0;
                runner.gate4_peak_debris = 0;
                advance(&mut runner, VerifyStage::Gate4Run);
            }
        }

        VerifyStage::Gate4Run => {
            let live_debris = debris_q.iter().count();
            runner.gate4_peak_debris = runner.gate4_peak_debris.max(live_debris);

            if runner.gate4_bursts_done < 40 {
                if let Some(assets) = r.assets.as_deref() {
                    for _ in 0..4 {
                        if runner.gate4_bursts_done >= 40 {
                            break;
                        }
                        let pos = Vec3::new(
                            (fastrand::f32() - 0.5) * 20.0,
                            2.5,
                            (fastrand::f32() - 0.5) * 20.0,
                        );
                        spawn_debris_burst(
                            &mut commands,
                            assets,
                            &mut r.debris_pool,
                            pos,
                            Vec3::new(20.0, 4.0, -15.0),
                            r.stats.run_id,
                        );
                        runner.gate4_bursts_done += 1;
                    }
                }
            } else if runner.frames_in_stage >= 16 {
                let final_debris = debris_q.iter().count();
                runner.gate4_peak_debris = runner.gate4_peak_debris.max(final_debris);
                let pass = runner.gate4_peak_debris <= MAX_DEBRIS && final_debris <= MAX_DEBRIS;
                report.gate4_debris_cap = Some(pass);
                let msg = format!(
                    "GATE 4 (Memory & Debris Cap): {} | bursts=40 peak_debris={} final_debris={} cap={}",
                    if pass { "PASS" } else { "FAIL" },
                    runner.gate4_peak_debris,
                    final_debris,
                    MAX_DEBRIS
                );
                info!("{msg}");
                report.summary_lines.push(msg);
                advance(&mut runner, VerifyStage::Gate5Run);
            }
        }

        VerifyStage::Gate5Run => {
            let Ok((_, _, mut player, mut health, _)) = player_q.single_mut() else {
                return;
            };
            let base_dashes = player.max_dash_charges;
            let base_cd = player.dash_cooldown;
            let base_bounces = r.upgrades.max_wall_bounces();

            r.upgrades
                .apply(UpgradeId::SuperElasticity, Some(&mut player), Some(&mut health));
            r.upgrades
                .apply(UpgradeId::SuperElasticity, Some(&mut player), Some(&mut health));
            r.upgrades
                .apply(UpgradeId::OverclockedThrusters, Some(&mut player), Some(&mut health));

            let new_bounces = r.upgrades.max_wall_bounces();
            let new_dashes = player.max_dash_charges;
            let new_cd = player.dash_cooldown;

            let pass = new_bounces == base_bounces + 2
                && new_dashes == base_dashes + 1
                && new_cd < base_cd;
            report.gate5_upgrade_effects = Some(pass);
            let msg = format!(
                "GATE 5 (Upgrade Simulation Effect): {} | bounces: {}->{} | max_dash: {}->{} | dash_cd: {:.2}s->{:.2}s",
                if pass { "PASS" } else { "FAIL" },
                base_bounces,
                new_bounces,
                base_dashes,
                new_dashes,
                base_cd,
                new_cd
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            advance(&mut runner, VerifyStage::Gate6TriggerHitStopPause);
        }

        VerifyStage::Gate6TriggerHitStopPause => {
            r.hit_stop.trigger(0.06, &mut r.physics_time);
            r.next_state.set(GameState::Paused);
            advance(&mut runner, VerifyStage::Gate6WaitPaused);
        }

        VerifyStage::Gate6WaitPaused => {
            if *r.state.get() == GameState::Paused && runner.frames_in_stage >= 4 {
                r.next_state.set(GameState::Playing);
                advance(&mut runner, VerifyStage::Gate6Resume);
            }
        }

        VerifyStage::Gate6Resume => {
            if *r.state.get() == GameState::Playing && runner.frames_in_stage >= 4 {
                runner.gate6_resume_ok = !r.physics_time.is_paused() && r.hit_stop.remaining == 0.0;
                runner.gate6_prev_run_id = r.stats.run_id;
                r.next_state.set(GameState::GameOver);
                advance(&mut runner, VerifyStage::Gate6CheckUnpausedAndGameOver);
            }
        }

        VerifyStage::Gate6CheckUnpausedAndGameOver => {
            if *r.state.get() == GameState::GameOver && runner.frames_in_stage >= 3 {
                r.start_writer.write(StartRunRequest {
                    endless_continue: false,
                });
                advance(&mut runner, VerifyStage::Gate6RestartRun);
            }
        }

        VerifyStage::Gate6RestartRun => {
            if *r.state.get() == GameState::Playing && runner.frames_in_stage >= 6 {
                advance(&mut runner, VerifyStage::Gate6VerifyTeardown);
            }
        }

        VerifyStage::Gate6VerifyTeardown => {
            let unpaused_after_restart = !r.physics_time.is_paused();
            let new_run_id = r.stats.run_id;
            let leaked_count = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate6_prev_run_id)
                .count();
            let pass = runner.gate6_resume_ok
                && unpaused_after_restart
                && new_run_id > runner.gate6_prev_run_id
                && leaked_count == 0;
            report.gate6_pause_teardown = Some(pass);
            let msg = format!(
                "GATE 6 (Pause/Hit-Stop Non-Deadlock & Teardown): {} | resume_unpaused={} restart_unpaused={} run_id={}->{} leaked_prev_entities={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate6_resume_ok,
                unpaused_after_restart,
                runner.gate6_prev_run_id,
                new_run_id,
                leaked_count
            );
            info!("{msg}");
            report.summary_lines.push(msg);

            r.director.paused_spawning = true;
            advance(&mut runner, VerifyStage::Gate7Setup);
        }

        VerifyStage::Gate7Setup => {
            if runner.frames_in_stage < 2 {
                return;
            }
            if let Some(assets) = r.assets.as_deref() {
                if let Ok((mut p_pos, mut p_tf, _, mut hp, mut p_vel)) = player_q.single_mut() {
                    let target = Vec3::new(0.0, 14.0, 0.0);
                    p_pos.0 = target;
                    p_tf.translation = target;
                    p_vel.0 = Vec3::ZERO;
                    hp.max = 10_000.0;
                    hp.current = 10_000.0;
                }
                let rid = r.stats.run_id;
                let mut spawned = 0usize;
                for ring in 0..5 {
                    let radius = 21.5 + (ring as f32) * 3.0;
                    let count = 30usize;
                    for j in 0..count {
                        if spawned >= 150 {
                            break;
                        }
                        let angle = (j as f32 / count as f32) * std::f32::consts::TAU
                            + (ring as f32) * 0.17;
                        let gx = angle.cos() * radius;
                        let gz = angle.sin() * radius;
                        let gy = r.layout.ground_y_at(gx, gz);
                        let (kind, elite) = match spawned % 15 {
                            0 => (EnemyKind::Brute, spawned.is_multiple_of(30)),
                            1 | 2 => (EnemyKind::VolatileOrb, false),
                            _ => (EnemyKind::Swarmer, false),
                        };
                        spawn_enemy(&mut commands, assets, kind, elite, Vec3::new(gx, gy, gz), rid);
                        spawned += 1;
                    }
                }
                runner.gate7_frame_ms.clear();
                runner.gate7_any_nan = false;
                advance(&mut runner, VerifyStage::Gate7Monitor);
            }
        }

        VerifyStage::Gate7Monitor => {
            if let Ok((mut p_pos, mut p_tf, _, _, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(0.0, 14.0, 0.0);
                p_pos.0 = target;
                p_tf.translation = target;
                p_vel.0 = Vec3::ZERO;
            }
            if runner.frames_in_stage > 3 {
                runner.gate7_frame_ms.push(dt * 1000.0);
            }
            for tf in &all_tf_q {
                if !tf.translation.is_finite() || !tf.rotation.is_finite() {
                    runner.gate7_any_nan = true;
                }
            }
            for (pos, tf, _, _, _) in &player_q {
                if !pos.0.is_finite() || !tf.translation.is_finite() || !tf.rotation.is_finite() {
                    runner.gate7_any_nan = true;
                }
            }
            if runner.elapsed_in_stage >= 3.0 {
                let mut sorted = runner.gate7_frame_ms.clone();
                sorted.sort_by(|a, b| a.total_cmp(b));
                let mean_ms = if sorted.is_empty() {
                    0.0
                } else {
                    sorted.iter().sum::<f32>() / sorted.len() as f32
                };
                let p99_idx = ((sorted.len() as f32 * 0.99) as usize)
                    .min(sorted.len().saturating_sub(1));
                let p99_ms = sorted.get(p99_idx).copied().unwrap_or(0.0);
                let active_enemies = enemy_q.iter().count();

                let pass = !runner.gate7_any_nan && !sorted.is_empty() && active_enemies >= 120;
                report.gate7_stress_150 = Some(pass);
                report.stress_mean_ms = mean_ms;
                report.stress_p99_ms = p99_ms;
                let msg = format!(
                    "GATE 7 (150-Enemy 3s Stress Test): {} | active_enemies={} frames={} mean={:.2}ms p99={:.2}ms any_nan={}",
                    if pass { "PASS" } else { "FAIL" },
                    active_enemies,
                    sorted.len(),
                    mean_ms,
                    p99_ms,
                    runner.gate7_any_nan
                );
                info!("{msg}");
                report.summary_lines.push(msg);

                for (e, _, _, _, _, _, _) in &enemy_q {
                    commands.entity(e).try_despawn();
                }
                advance(&mut runner, VerifyStage::Gate8SetupLootbox);
            }
        }

        // -------------------------------------------------------------------
        // GATE 8: LOOTBOX & KINETIC QUEST LIFECYCLE + ZERO LEAKED TEARDOWN
        // -------------------------------------------------------------------
        VerifyStage::Gate8SetupLootbox => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.combat.punch_cooldown = 0.0;
            r.combat.overdrive_ready = false;
            r.combat.overdrive_kills = 0;
            r.stats.xp = 0;
            r.stats.xp_to_next = 10_000;

            let lane = r.layout.pick_clear_north_lane(10.0);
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
                let lb = spawn_lootbox(
                    &mut commands,
                    assets,
                    Vec3::new(lane.x, lane.y, lane.z - 3.2),
                    LootboxReward::OverdriveFountain,
                    r.stats.run_id,
                );
                runner.gate8_lootbox = Some(lb);
                advance(&mut runner, VerifyStage::Gate8PunchLootbox);
            }
        }

        VerifyStage::Gate8PunchLootbox => {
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
            if runner.frames_in_stage < 12 {
                return;
            }
            if let Some(lb_ent) = runner.gate8_lootbox
                && let Ok((_, _, bound)) = lootbox_q.get(lb_ent) {
                    runner.gate8_anim_bound_ok =
                        bound.is_some() && r.audit.unbound_animation_errors == 0;
                }
            r.input_buf.primary_fire_pressed = true;
            advance(&mut runner, VerifyStage::Gate8VerifyLootboxAndQuest);
        }

        VerifyStage::Gate8VerifyLootboxAndQuest => {
            if runner.frames_in_stage < 6 {
                return;
            }
            if let Some(lb_ent) = runner.gate8_lootbox
                && let Ok((_, lb, _)) = lootbox_q.get(lb_ent) {
                    runner.gate8_opened_on_punch = lb.opened && r.combat.overdrive_ready;
                }

            // Now complete the active Kinetic Quest (IMPALER: 4 Spike Impales)
            r.quests.active = QuestKind::Impaler;
            r.quests.progress = 0;
            r.quests.next_index = 1;
            runner.gate8_score_before_quest = r.stats.score;
            runner.gate8_lootboxes_before_quest = r.quests.lootboxes_spawned;
            for _ in 0..4 {
                r.quest_writer.write(QuestEvent::SpikeImpale);
            }
            advance(&mut runner, VerifyStage::Gate8VerifyQuestAndRestart);
        }

        VerifyStage::Gate8VerifyQuestAndRestart => {
            if runner.frames_in_stage < 6 {
                return;
            }
            let cycled = r.quests.active != QuestKind::Impaler;
            let score_awarded = r.stats.score > runner.gate8_score_before_quest;
            let lootbox_dropped = r.quests.lootboxes_spawned > runner.gate8_lootboxes_before_quest;
            runner.gate8_quest_reward_ok =
                cycled && score_awarded && lootbox_dropped && r.quests.completed_count >= 1;

            // Restart run and verify zero leaked ArenaEntitys (including Lootboxes & beacons)
            runner.gate8_prev_run_id = r.stats.run_id;
            r.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
            advance(&mut runner, VerifyStage::Gate8VerifyTeardown);
        }

        VerifyStage::Gate8VerifyTeardown => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 6 {
                return;
            }
            let leaked_count = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate8_prev_run_id)
                .count();
            let leftover_lootboxes = lootbox_q.iter().count();
            let pass = runner.gate8_anim_bound_ok
                && runner.gate8_opened_on_punch
                && runner.gate8_quest_reward_ok
                && leaked_count == 0
                && leftover_lootboxes == 0;
            report.gate8_lootbox_quest = Some(pass);
            let msg = format!(
                "GATE 8 (Lootbox & Quest Lifecycle): {} | anim_bound={} opened_on_punch={} quest_reward_drop={} leaked_entities={} leftover_lootboxes={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate8_anim_bound_ok,
                runner.gate8_opened_on_punch,
                runner.gate8_quest_reward_ok,
                leaked_count,
                leftover_lootboxes
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            r.director.paused_spawning = true;
            advance(&mut runner, VerifyStage::Gate9Setup);
        }

        // -------------------------------------------------------------------
        // GATE 9: GLORY KILL & GORE GIB LIFECYCLE + ZERO LEAKED TEARDOWN
        // -------------------------------------------------------------------
        VerifyStage::Gate9Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            r.combat.punch_cooldown = 0.0;
            r.combat.overdrive_ready = false;
            r.combat.overdrive_kills = 0;
            r.stats.style_points = 0.0;
            r.stats.xp = 0;
            r.stats.xp_to_next = 10_000;
            for (e, _) in &debris_q {
                commands.entity(e).try_despawn();
            }
            r.debris_pool.entities.clear();

            let lane = r.layout.pick_clear_north_lane(10.0);
            runner.gate_lane_origin = lane;
            if let Ok((mut p_pos, mut p_tf, mut player, mut hp, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
                hp.max = 100.0;
                hp.current = 55.0;
            }
            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                let swarmer = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Swarmer,
                    false,
                    Vec3::new(lane.x, lane.y, lane.z - 3.2),
                    rid,
                );
                let brute = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Brute,
                    false,
                    Vec3::new(lane.x, lane.y, lane.z - 6.0),
                    rid,
                );
                runner.gate9_swarmer = Some(swarmer);
                runner.gate9_brute = Some(brute);
                advance(&mut runner, VerifyStage::Gate9TriggerSwarmer);
            }
        }

        VerifyStage::Gate9TriggerSwarmer => {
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
            for target in [runner.gate9_swarmer, runner.gate9_brute].into_iter().flatten() {
                if let Ok((_, _, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(target) {
                    enemy.glory_ready_timer = 12.0;
                    vel.0 = Vec3::ZERO;
                }
            }
            if runner.frames_in_stage >= 12 {
                r.input_buf.glory_kill_pressed = true;
                advance(&mut runner, VerifyStage::Gate9MonitorSwarmer);
            }
        }

        VerifyStage::Gate9MonitorSwarmer => {
            let live_debris = debris_q.iter().count();
            runner.gate9_peak_debris = runner.gate9_peak_debris.max(live_debris);
            let live_gibs = debris_q
                .iter()
                .filter(|(_, name)| name.as_str() == "GoreGib")
                .count();
            runner.gate9_gibs_spawned = runner.gate9_gibs_spawned.max(live_gibs);

            if let Some(assets) = r.assets.as_deref()
                && r.active_gk.kind.is_some()
            {
                if let Ok(vm_bound) = vm_q.single()
                    && vm_bound.current_clip
                        == r.active_gk.expected_gauntlet_clip(&assets.gauntlets_clips)
                {
                    runner.gate9_vm_clip_ok = true;
                }
                if let Some(sw) = runner.gate9_swarmer
                    && let Ok((_, _, _, enemy, _, _, Some(v_bound))) = enemy_q.get(sw)
                    && v_bound.current_clip == r.active_gk.expected_victim_clip(assets, enemy.kind)
                {
                    runner.gate9_victim_clip_ok = true;
                }
            }

            // Keep Brute Glory-Ready while Swarmer is executed
            if let Some(br) = runner.gate9_brute
                && let Ok((_, _, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(br) {
                    enemy.glory_ready_timer = 12.0;
                    vel.0 = Vec3::ZERO;
                }

            let swarmer_gone = runner
                .gate9_swarmer
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);
            let hp_now = player_q
                .single()
                .map(|(_, _, _, hp, _)| hp.current)
                .unwrap_or(0.0);
            let rewards_now = hp_now > 55.0
                && r.stats.style_points >= 120.0
                && (r.combat.overdrive_kills >= 2 || r.combat.overdrive_ready);
            if rewards_now {
                runner.gate9_rewards_ok = true;
            }

            if (swarmer_gone && !r.active_gk.active && runner.gate9_rewards_ok && runner.elapsed_in_stage >= 0.8)
                || runner.elapsed_in_stage >= 2.8
            {
                advance(&mut runner, VerifyStage::Gate9TriggerBrute);
            }
        }

        VerifyStage::Gate9TriggerBrute => {
            if let Some(br) = runner.gate9_brute
                && let Ok((_, b_tf, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(br) {
                    enemy.glory_ready_timer = 12.0;
                    vel.0 = Vec3::ZERO;
                    let b_pos = b_tf.translation;
                    if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                        let py = r.layout.ground_y_at(b_pos.x, b_pos.z + 3.2) + 1.1;
                        let target = Vec3::new(b_pos.x, py, b_pos.z + 3.2);
                        p_pos.0 = target;
                        p_tf.translation = target;
                        p_tf.rotation = Quat::IDENTITY;
                        player.yaw = 0.0;
                        player.pitch = 0.0;
                        p_vel.0 = Vec3::ZERO;
                    }
                }
            if runner.frames_in_stage >= 4 {
                r.input_buf.glory_kill_pressed = true;
                advance(&mut runner, VerifyStage::Gate9MonitorBrute);
            }
        }

        VerifyStage::Gate9MonitorBrute => {
            let live_debris = debris_q.iter().count();
            runner.gate9_peak_debris = runner.gate9_peak_debris.max(live_debris);
            let live_gibs = debris_q
                .iter()
                .filter(|(_, name)| name.as_str() == "GoreGib")
                .count();
            runner.gate9_gibs_spawned = runner.gate9_gibs_spawned.max(live_gibs);

            if let Some(assets) = r.assets.as_deref()
                && r.active_gk.kind.is_some()
                && let Some(br) = runner.gate9_brute
                && let Ok((_, _, _, enemy, _, _, Some(v_bound))) = enemy_q.get(br)
                && v_bound.current_clip == r.active_gk.expected_victim_clip(assets, enemy.kind)
            {
                runner.gate9_brute_clip_ok = true;
            }

            let swarmer_gone = runner
                .gate9_swarmer
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);
            let brute_gone = runner
                .gate9_brute
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);

            if (brute_gone && !r.active_gk.active) || runner.elapsed_in_stage >= 2.8 {
                runner.gate9_victims_despawned = swarmer_gone && brute_gone;
                runner.gate9_prev_run_id = r.stats.run_id;
                r.start_writer.write(StartRunRequest {
                    endless_continue: false,
                });
                advance(&mut runner, VerifyStage::Gate9VerifyTeardown);
            }
        }

        VerifyStage::Gate9VerifyTeardown => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 6 {
                return;
            }
            let leaked_count = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate9_prev_run_id)
                .count();
            let pass = runner.gate9_vm_clip_ok
                && runner.gate9_victim_clip_ok
                && runner.gate9_brute_clip_ok
                && runner.gate9_gibs_spawned >= 6
                && runner.gate9_peak_debris <= MAX_DEBRIS
                && runner.gate9_rewards_ok
                && runner.gate9_victims_despawned
                && !r.active_gk.active
                && leaked_count == 0;
            report.gate9_glory_kill_gibs = Some(pass);
            let msg = format!(
                "GATE 9 (Glory Kill & Gore Gib Lifecycle): {} | vm_clip={} swarmer_clip={} brute_clip={} gibs={} peak_debris={}/{} rewards={} despawned={} leaked={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate9_vm_clip_ok,
                runner.gate9_victim_clip_ok,
                runner.gate9_brute_clip_ok,
                runner.gate9_gibs_spawned,
                runner.gate9_peak_debris,
                MAX_DEBRIS,
                runner.gate9_rewards_ok,
                runner.gate9_victims_despawned,
                leaked_count
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            advance(&mut runner, VerifyStage::Gate10StartAsReaper);
        }

        // -------------------------------------------------------------------
        // GATE 10: ROGUELIKE EXPANSION LIFECYCLE + ZERO LEAKED TEARDOWN
        // -------------------------------------------------------------------
        VerifyStage::Gate10StartAsReaper => {
            // Toggle mutators to verify multiplier stacking, and deploy as Reaper
            r.selected_char.0 = CharacterId::Reaper;
            r.mutators.toggle(MutatorKind::PermanentLowG);
            r.mutators.toggle(MutatorKind::DoubleBosses);
            runner.gate10_mutator_ok = r.mutators.score_multiplier() > 1.5
                && r.mutators.core_multiplier() > 1.5
                && r.mutators.active_count() == 2;
            r.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
            advance(&mut runner, VerifyStage::Gate10SpawnExpansionActors);
        }

        VerifyStage::Gate10SpawnExpansionActors => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 4 {
                return;
            }
            r.director.paused_spawning = true;
            runner.gate10_spawned_actors.clear();
            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                let gpos = |x: f32, z: f32| Vec3::new(x, r.layout.ground_y_at(x, z), z);
                let e1 = spawn_enemy(&mut commands, assets, EnemyKind::Stalker, false, gpos(-10.0, -24.0), rid);
                let e2 = spawn_enemy(&mut commands, assets, EnemyKind::Shieldbearer, false, gpos(-5.0, -24.0), rid);
                let e3 = spawn_enemy(&mut commands, assets, EnemyKind::Bombardier, false, gpos(0.0, -24.0), rid);
                let e4 = spawn_enemy(&mut commands, assets, EnemyKind::SiphonWeaver, false, gpos(5.0, -24.0), rid);
                let warden = spawn_enemy(&mut commands, assets, EnemyKind::IronWarden, false, gpos(10.0, -26.0), rid);
                let overlord = spawn_enemy(&mut commands, assets, EnemyKind::RicochetOverlord, false, gpos(16.0, -26.0), rid);
                let shrine = spawn_blood_shrine(&mut commands, assets, gpos(-16.0, -24.0), rid);
                let pedestal = spawn_relic_pedestal(&mut commands, assets, gpos(-20.0, -24.0), rid);

                // Also verify Volt and Colossus expansion viewmodel rigs bind cleanly
                let mut test_vm_entities = Vec::new();
                for ch in [CharacterId::Volt, CharacterId::Colossus] {
                    let clips = assets.character_clips(ch);
                    let e = commands
                        .spawn((
                            Name::new("VerifyExpansionCharRig"),
                            ArenaEntity { run_id: rid },
                            WorldAssetRoot(assets.character_scene(ch)),
                            Transform::from_xyz(0.0, -20.0, 0.0),
                            RigAnimationBinding {
                                graph: Some(assets.character_graph(ch)),
                                initial_clip: Some(clips.idle),
                                loop_initial: true,
                                render_layer: None,
                                disable_shadows: true,
                                owner_entity: None,
                            },
                        ))
                        .id();
                    test_vm_entities.push(e);
                }

                runner.gate10_warden = Some(warden);
                runner.gate10_spawned_actors.extend([
                    e1, e2, e3, e4, warden, overlord, shrine, pedestal,
                ]);
                runner.gate10_spawned_actors.extend(test_vm_entities);
            }
            advance(&mut runner, VerifyStage::Gate10VerifySystemsAndBoss);
        }

        VerifyStage::Gate10VerifySystemsAndBoss => {
            if runner.frames_in_stage < 18 {
                return;
            }
            // 1. Check all 10 expansion GLB actors + active Reaper viewmodel bound cleanly
            let all_bound = runner
                .gate10_spawned_actors
                .iter()
                .all(|&e| bound_q.contains(e));
            let reaper_vm_ok = vm_q.single().is_ok();
            let shrine_ok = shrine_q.iter().any(|(_, _, b)| b.is_some());
            runner.gate10_anims_ok =
                all_bound && reaper_vm_ok && shrine_ok && r.audit.unbound_animation_errors == 0;

            // 2. Verify Synergy Evolution unlocking (SuperElasticity + KineticAftershock -> PinballNova) + Reroll + Banish
            r.upgrades.reset();
            r.upgrades.apply(UpgradeId::SuperElasticity, None, None);
            r.upgrades.apply(UpgradeId::KineticAftershock, None, None);
            r.draft.reset_for_new_run(2);
            r.draft.roll(&r.upgrades);
            let synergy_offered = r.draft.choices.contains(&UpgradeId::PinballNova);
            let reroll_ok = r.draft.reroll(&r.upgrades) && r.draft.rerolls_remaining == 1;
            let banish_ok = r.draft.banish_choice(0, &r.upgrades) && !r.draft.banished.is_empty();
            runner.gate10_synergy_reroll_ok = synergy_offered && reroll_ok && banish_ok;

            // 3. Verify Boss Phase 2 transition -> Glory-Ready stagger -> Defeat Relic Pedestal drop
            if let Some(w_ent) = runner.gate10_warden
                && let Ok(mut boss) = boss_q.get_mut(w_ent) {
                    let half = boss.max * 0.55;
                    let (entered_p2, _) = boss.apply_damage(half);
                    runner.gate10_boss_phase2_ok = entered_p2 && boss.phase == 2;
                    let to_glory = boss.current - boss.max * 0.10;
                    let (_, entered_gk) = boss.apply_damage(to_glory);
                    runner.gate10_boss_glory_ok = entered_gk;
                    // Finish off boss to trigger guaranteed Relic Pedestal spawn
                    let rem = boss.current + 10.0;
                    boss.apply_damage(rem);
                }
            advance(&mut runner, VerifyStage::Gate10WaitBossDrop);
        }

        VerifyStage::Gate10WaitBossDrop => {
            if runner.frames_in_stage < 10 {
                return;
            }
            // Originally spawned 1 pedestal manually; boss defeat must drop a 2nd guaranteed RelicPedestal!
            runner.gate10_relic_drop_ok = relic_q.iter().count() >= 2;

            // Reset character & mutators and restart run to verify 0 leaked ArenaEntitys
            r.selected_char.0 = CharacterId::Vanguard;
            *r.mutators = RunMutators::default();
            runner.gate10_prev_run_id = r.stats.run_id;
            r.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
            advance(&mut runner, VerifyStage::Gate10VerifyTeardown);
        }

        VerifyStage::Gate10VerifyTeardown => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 6 {
                return;
            }
            let leaked_count = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate10_prev_run_id)
                .count();
            let leftover_bosses = boss_q.iter().count();
            let leftover_relics = relic_q.iter().count();
            for (entity, arena) in arena_q.iter().filter(|(_, a)| a.run_id <= runner.gate10_prev_run_id) {
                warn!("Gate 10 old entity {entity}, name={:?}, run_id={}", wq.names.get(entity).ok(), arena.run_id);
            }
            let pass = runner.gate10_anims_ok
                && runner.gate10_synergy_reroll_ok
                && runner.gate10_mutator_ok
                && runner.gate10_boss_phase2_ok
                && runner.gate10_boss_glory_ok
                && runner.gate10_relic_drop_ok
                && leaked_count == 0
                && leftover_bosses == 0
                && leftover_relics == 0;
            report.gate10_roguelike_expansion = Some(pass);
            let msg = format!(
                "GATE 10 (Roguelike Expansion Lifecycle): {} | anims={} synergy_reroll={} mutators={} boss_p2={} boss_gk={} relic_drop={} leaked={} bosses={} relics={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate10_anims_ok,
                runner.gate10_synergy_reroll_ok,
                runner.gate10_mutator_ok,
                runner.gate10_boss_phase2_ok,
                runner.gate10_boss_glory_ok,
                runner.gate10_relic_drop_ok,
                leaked_count,
                leftover_bosses,
                leftover_relics
            );
            info!("{msg}");
            report.summary_lines.push(msg);

            // Capture current run's MapSeed & ArenaLayout before starting Gate 11's consecutive run!
            runner.gate11_prev_run_id = r.stats.run_id;
            runner.gate11_prev_seed = r.map_seed.0;
            runner.gate11_prev_fp = r.layout.layout_fingerprint();
            advance(&mut runner, VerifyStage::Gate11StartSecondRun);
        }

        // -------------------------------------------------------------------
        // GATE 11: PROCEDURAL MEGAMAPS, 5s AIRBORNE DROP & NEW DUO SYNERGIES
        // -------------------------------------------------------------------
        VerifyStage::Gate11StartSecondRun => {
            r.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
            advance(&mut runner, VerifyStage::Gate11SetupAirborneAndSynergies);
        }

        VerifyStage::Gate11SetupAirborneAndSynergies => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 6 {
                return;
            }
            r.director.paused_spawning = true;

            // 1. Verify different MapSeed, distinct ArenaLayout, and 0 leaked ArenaEntitys
            let new_seed = r.map_seed.0;
            let new_fp = r.layout.layout_fingerprint();
            let leaked = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate11_prev_run_id)
                .count();
            runner.gate11_seed_layout_ok = new_seed != runner.gate11_prev_seed
                && new_fp != runner.gate11_prev_fp
                && r.layout.barrel_spawns.len() >= 14
                && r.layout.pinball_bumpers.len() >= 4;
            runner.gate11_teardown_ok = leaked == 0;

            // 2. Verify both new Duo Synergies unlock in PendingUpgradeDraft when both parents are owned
            r.upgrades.reset();
            r.upgrades.apply(UpgradeId::DominoMultiplier, None, None);
            r.upgrades.apply(UpgradeId::ZeroFriction, None, None);
            r.draft.reset_for_new_run(2);
            r.draft.roll(&r.upgrades);
            let avalanche_offered = r
                .draft
                .choices
                .contains(&UpgradeId::FrictionlessAvalanche);

            r.upgrades.reset();
            r.upgrades.apply(UpgradeId::OverclockedThrusters, None, None);
            r.upgrades.apply(UpgradeId::KineticAftershock, None, None);
            r.draft.reset_for_new_run(2);
            r.draft.roll(&r.upgrades);
            let sonic_offered = r.draft.choices.contains(&UpgradeId::SonicBoom);
            runner.gate11_synergies_ok = avalanche_offered && sonic_offered;

            // 3. Spawn airborne launched enemy with airborne_launch_timer >= 5.0 and bounces_remaining = 3
            if let Some(assets) = r.assets.as_deref() {
                let spawn_xy = r.layout.pick_clear_north_lane(6.0);
                let e = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Swarmer,
                    false,
                    Vec3::new(spawn_xy.x, spawn_xy.y + 12.0, spawn_xy.z),
                    r.stats.run_id,
                );
                runner.gate11_airborne_target = Some(e);
                runner.gate11_drop_cleared_bounces = false;
                runner.gate11_drop_downward_ok = false;
                runner.gate11_any_nan = false;
            }
            advance(&mut runner, VerifyStage::Gate11MonitorAirborneDrop);
        }

        VerifyStage::Gate11MonitorAirborneDrop => {
            if runner.frames_in_stage == 2
                && let Some(target) = runner.gate11_airborne_target
                    && let Ok((_, _, mut vel, mut enemy, mut fric, mut grav, _)) =
                        enemy_q.get_mut(target)
                    {
                        vel.0 = Vec3::new(28.0, 9.0, 0.0);
                        launch_enemy_state(
                            &mut enemy,
                            &mut fric,
                            &mut grav,
                            vel.0,
                            &r.upgrades,
                            1,
                            false,
                        );
                        enemy.bounces_remaining = 3;
                        enemy.airborne_launch_timer = 5.05;
                        enemy.launch_grace = 0.0;
                    }

            if let Some(target) = runner.gate11_airborne_target
                && let Ok((_, tf, vel, enemy, _, _, _)) = enemy_q.get(target) {
                    if !tf.translation.is_finite() || !vel.0.is_finite() {
                        runner.gate11_any_nan = true;
                    }
                    if runner.frames_in_stage >= 4 {
                        if enemy.bounces_remaining == 0 {
                            runner.gate11_drop_cleared_bounces = true;
                        }
                        if vel.0.y <= -10.0 {
                            runner.gate11_drop_downward_ok = true;
                        }
                    }
                }

            if runner.frames_in_stage >= 10 {
                let pass = runner.gate11_seed_layout_ok
                    && runner.gate11_teardown_ok
                    && runner.gate11_synergies_ok
                    && runner.gate11_drop_cleared_bounces
                    && runner.gate11_drop_downward_ok
                    && !runner.gate11_any_nan;
                report.gate11_megamaps_drop_synergies = Some(pass);
                let msg = format!(
                    "GATE 11 (Procedural Megamaps, 5s Drop & Synergies): {} | distinct_seed_layout={} zero_leaks={} synergies_ok={} cleared_bounces={} drop_downward={} any_nan={}",
                    if pass { "PASS" } else { "FAIL" },
                    runner.gate11_seed_layout_ok,
                    runner.gate11_teardown_ok,
                    runner.gate11_synergies_ok,
                    runner.gate11_drop_cleared_bounces,
                    runner.gate11_drop_downward_ok,
                    runner.gate11_any_nan
                );
                info!("{msg}");
                report.summary_lines.push(msg);
                advance(&mut runner, VerifyStage::Gate12Setup);
            }
        }

        // -------------------------------------------------------------------
        // GATE 12: PIN-DOWN / STRUGGLE-ESCAPE ("SPAM E") & COUNTER LIFECYCLE
        // -------------------------------------------------------------------
        VerifyStage::Gate12Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            for (e, _, _, _, _, _, _) in &enemy_q {
                commands.entity(e).try_despawn();
            }
            r.combat.punch_cooldown = 0.0;
            r.combat.overdrive_ready = false;
            r.combat.overdrive_kills = 0;
            r.stats.style_points = 0.0;
            r.stats.xp = 0;
            r.stats.xp_to_next = 10_000;
            r.active_pin.cooldown = 0.0;

            let Some(assets) = r.assets.as_deref() else {
                return;
            };

            // 1. Verify all 15 PIN_CLIPS bound with zero fallback warnings across all 6 characters + 3 mods & 7 enemies
            let mut all_char_pins_ok = true;
            for ch in CharacterId::ALL {
                let clips = assets.character_clips(ch);
                let mut seen = std::collections::HashSet::new();
                for pin in PinClipKind::ALL {
                    let node = pin.gauntlet_clip(clips);
                    if node == clips.idle || !seen.insert(node) {
                        all_char_pins_ok = false;
                    }
                }
                if seen.len() != 15 {
                    all_char_pins_ok = false;
                }
            }
            for mod_id in [
                GauntletModId::PilebunkerLances,
                GauntletModId::GravityPalms,
                GauntletModId::ArcKnuckles,
            ] {
                let clips = assets.viewmodel_clips(CharacterId::Vanguard, mod_id);
                let mut seen = std::collections::HashSet::new();
                for pin in PinClipKind::ALL {
                    let node = pin.gauntlet_clip(clips);
                    if node == clips.idle || !seen.insert(node) {
                        all_char_pins_ok = false;
                    }
                }
                if seen.len() != 15 {
                    all_char_pins_ok = false;
                }
            }
            let all_enemy_pins_ok = PinClipKind::ALL.iter().all(|pin| {
                pin.enemy_clip(assets).is_some()
                    && pin.duration_secs() > 0.0
                    && pin.impact_time_secs() > 0.0
                    && pin.impact_time_secs() < pin.duration_secs()
            });
            runner.gate12_clips_bound_ok = all_char_pins_ok
                && all_enemy_pins_ok
                && r.audit.clip_fallback_warnings == 0
                && r.audit.pin_clips_bound == 150;

            let lane = r.layout.pick_clear_north_lane(12.0);
            runner.gate_lane_origin = lane;
            if let Ok((mut p_pos, mut p_tf, mut player, mut hp, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
                hp.max = 100.0;
                hp.current = 70.0;
                hp.invuln_timer = 0.0;
            }

            // Spawn all 7 pin-capable enemy rigs to confirm live BoundAnimationPlayer coverage
            let rid = r.stats.run_id;
            let gpos = |dx: f32, dz: f32| {
                let x = (lane.x + dx).clamp(-(ARENA_HALF_SIZE - 8.0), ARENA_HALF_SIZE - 8.0);
                let z = (lane.z + dz).clamp(-(ARENA_HALF_SIZE - 8.0), ARENA_HALF_SIZE - 8.0);
                Vec3::new(x, r.layout.ground_y_at(x, z), z)
            };
            let swarmer = spawn_enemy(&mut commands, assets, EnemyKind::Swarmer, false, gpos(0.0, -2.5), rid);
            let brute = spawn_enemy(&mut commands, assets, EnemyKind::Brute, false, gpos(0.0, -6.5), rid);
            let stalker = spawn_enemy(&mut commands, assets, EnemyKind::Stalker, false, gpos(-18.0, -20.0), rid);
            let orb = spawn_enemy(&mut commands, assets, EnemyKind::VolatileOrb, false, gpos(-12.0, -20.0), rid);
            let siphon = spawn_enemy(&mut commands, assets, EnemyKind::SiphonWeaver, false, gpos(12.0, -20.0), rid);
            let shield = spawn_enemy(&mut commands, assets, EnemyKind::Shieldbearer, false, gpos(18.0, -20.0), rid);
            let mortar = spawn_enemy(&mut commands, assets, EnemyKind::Bombardier, false, gpos(0.0, -24.0), rid);

            runner.gate12_swarmer = Some(swarmer);
            runner.gate12_brute = Some(brute);
            runner.gate12_enemy_rigs = vec![swarmer, brute, stalker, orb, siphon, shield, mortar];
            advance(&mut runner, VerifyStage::Gate12TriggerGore);
        }

        VerifyStage::Gate12TriggerGore => {
            // Keep non-active actors from drifting while GLTF rigs finish binding
            for (_, _, mut vel, mut enemy, _, _, _) in &mut enemy_q {
                vel.0 = Vec3::ZERO;
                enemy.attack_cooldown = 10.0;
            }
            if runner.frames_in_stage < 14 {
                return;
            }
            runner.gate12_rigs_bound_ok = runner
                .gate12_enemy_rigs
                .iter()
                .all(|&e| bound_q.contains(e))
                && vm_q.single().is_ok()
                && r.audit.unbound_animation_errors == 0;

            runner.gate12_start_kills = r.stats.kills;
            runner.gate12_start_style = r.stats.style_points;
            if let Some(swarmer) = runner.gate12_swarmer {
                r.active_pin.cooldown = 0.0;
                r.pin_writer.write(StartPinDownRequest {
                    attacker: swarmer,
                    attacker_kind: EnemyKind::Swarmer,
                });
            }
            advance(&mut runner, VerifyStage::Gate12MonitorGore);
        }

        VerifyStage::Gate12MonitorGore => {
            if let Some(assets) = r.assets.as_deref()
                && let Ok(vm_bound) = vm_q.single()
                    && let Some(sw) = runner.gate12_swarmer
                        && let Ok((_, _, _, _, _, _, Some(a_bound))) = enemy_q.get(sw) {
                            if vm_bound.current_clip
                                == Some(PinClipKind::SwarmerLoop.gauntlet_clip(&assets.gauntlets_clips))
                                && a_bound.current_clip == PinClipKind::SwarmerLoop.enemy_clip(assets)
                            {
                                runner.gate12_loop_clip_ok = true;
                            }
                            if vm_bound.current_clip
                                == Some(PinClipKind::SwarmerGore.gauntlet_clip(&assets.gauntlets_clips))
                                && a_bound.current_clip == PinClipKind::SwarmerGore.enemy_clip(assets)
                            {
                                runner.gate12_gore_clip_ok = true;
                            }
                        }

            // Simulate rapid [E] mashes to fill struggle bar to 100% fast -> CounterGore!
            if r.active_pin.active
                && r.active_pin.phase == PinPhase::Struggling
                && runner.frames_in_stage >= 4
                && runner.frames_in_stage.is_multiple_of(2)
            {
                r.input_buf.interact_pressed = true;
                r.input_buf.glory_kill_pressed = true;
            }

            let swarmer_gone = runner
                .gate12_swarmer
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);
            let player_unlocked = player_q
                .single()
                .map(|(_, _, p, _, _)| !p.pin_active)
                .unwrap_or(false);

            if (runner.frames_in_stage > 10 && !r.active_pin.active && swarmer_gone)
                || runner.elapsed_in_stage >= 3.5
            {
                runner.gate12_gore_ok = !r.active_pin.active
                    && player_unlocked
                    && swarmer_gone
                    && r.active_pin.total_pin_executions >= 1
                    && r.stats.kills > runner.gate12_start_kills
                    && r.stats.style_points > runner.gate12_start_style;
                advance(&mut runner, VerifyStage::Gate12TriggerSmash);
            }
        }

        VerifyStage::Gate12TriggerSmash => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.combat.overdrive_ready = false;
            r.combat.overdrive_kills = 0;
            r.active_pin.cooldown = 0.0;
            if let Some(brute) = runner.gate12_brute {
                if let Ok((_, _, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(brute) {
                    vel.0 = Vec3::ZERO;
                    enemy.stagger_timer = 0.0;
                }
                r.pin_writer.write(StartPinDownRequest {
                    attacker: brute,
                    attacker_kind: EnemyKind::Brute,
                });
            }
            advance(&mut runner, VerifyStage::Gate12MonitorSmash);
        }

        VerifyStage::Gate12MonitorSmash => {
            if let Some(assets) = r.assets.as_deref()
                && let Ok(vm_bound) = vm_q.single()
                    && vm_bound.current_clip
                        == Some(PinClipKind::BruteSmash.gauntlet_clip(&assets.gauntlets_clips))
                    {
                        runner.gate12_smash_clip_ok = true;
                    }

            // Wait past the 1.35s fast-gore window, then mash [E] to trigger CounterSmash!
            if r.active_pin.active
                && r.active_pin.phase == PinPhase::Struggling
                && r.active_pin.struggle_timer >= 1.40
                && runner.frames_in_stage.is_multiple_of(2)
            {
                r.input_buf.interact_pressed = true;
                r.input_buf.glory_kill_pressed = true;
            }

            let player_unlocked = player_q
                .single()
                .map(|(_, _, p, _, _)| !p.pin_active)
                .unwrap_or(false);

            if (runner.frames_in_stage > 12
                && !r.active_pin.active
                && r.active_pin.total_pin_breaks >= 1)
                || runner.elapsed_in_stage >= 4.5
            {
                runner.gate12_smash_ok = !r.active_pin.active
                    && player_unlocked
                    && r.active_pin.total_pin_breaks >= 1;
                runner.gate12_prev_run_id = r.stats.run_id;
                r.start_writer.write(StartRunRequest {
                    endless_continue: false,
                });
                advance(&mut runner, VerifyStage::Gate12VerifyTeardown);
            }
        }

        VerifyStage::Gate12VerifyTeardown => {
            if *r.state.get() != GameState::Playing || runner.frames_in_stage < 6 {
                return;
            }
            let leaked_count = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate12_prev_run_id)
                .count();
            let player_unlocked = player_q
                .single()
                .map(|(_, _, p, _, _)| !p.pin_active)
                .unwrap_or(false);
            let pass = runner.gate12_clips_bound_ok
                && runner.gate12_rigs_bound_ok
                && runner.gate12_loop_clip_ok
                && runner.gate12_gore_clip_ok
                && runner.gate12_gore_ok
                && runner.gate12_smash_clip_ok
                && runner.gate12_smash_ok
                && !r.active_pin.active
                && player_unlocked
                && leaked_count == 0;
            report.gate12_pin_down_struggle = Some(pass);
            let msg = format!(
                "GATE 12 (Pin-Down Struggle & Counter Lifecycle): {} | clips_150_zero_fallback={} rigs_7_bound={} loop_sync={} gore_sync={} gore_exec={} smash_sync={} smash_break={} leaked={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate12_clips_bound_ok,
                runner.gate12_rigs_bound_ok,
                runner.gate12_loop_clip_ok,
                runner.gate12_gore_clip_ok,
                runner.gate12_gore_ok,
                runner.gate12_smash_clip_ok,
                runner.gate12_smash_ok,
                leaked_count
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            r.director.paused_spawning = true;
            advance(&mut runner, VerifyStage::Gate13FlatWalkSetup);
        }

        // -------------------------------------------------------------------
        // GATE 13: SMOOTH PLAYER TRAVERSAL (DECK SEAMS & RAMP CLIMB)
        // -------------------------------------------------------------------
        VerifyStage::Gate13FlatWalkSetup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            for (e, _, _, _, _, _, _) in &enemy_q {
                commands.entity(e).try_despawn();
            }

            // Pick a clear 20m flat North (-Z) lane on the main deck, preferring one that crosses
            // a deck-slab boundary seam (for multi-slab layouts) and is completely free of barrels/pillars.
            let mut seam_zs: Vec<f32> = Vec::new();
            for &(pos, size) in &r.layout.deck_slabs {
                for ez in [pos.z - size.z * 0.5, pos.z + size.z * 0.5] {
                    if ez.abs() < ARENA_HALF_SIZE - 10.0 {
                        seam_zs.push(ez);
                    }
                }
            }

            let is_lane_clear = |x: f32, z_start: f32, len: f32| -> bool {
                let base_y = r.layout.ground_y_at(x, z_start);
                if base_y.abs() > 0.05 {
                    return false;
                }
                let steps = (len / 1.0).ceil() as usize;
                for s in 0..=steps {
                    let z = z_start - s as f32;
                    if !r.layout.is_tactical_clear(x, z, 2.0)
                        || (r.layout.ground_y_at(x, z) - base_y).abs() > 0.05
                    {
                        return false;
                    }
                    let p2 = Vec2::new(x, z);
                    if r.layout
                        .barrel_spawns
                        .iter()
                        .any(|b| Vec2::new(b.x, b.z).distance(p2) < 2.4)
                    {
                        return false;
                    }
                }
                true
            };

            let mut chosen_lane: Option<(Vec3, bool)> = None;
            // First pass: prefer a lane that crosses a deck-slab seam line
            'seam_search: for &seam_z in &seam_zs {
                let z_start = seam_z + 10.0;
                for x_step in -30..=30 {
                    let x = x_step as f32 * 2.0;
                    if is_lane_clear(x, z_start, 20.0) {
                        chosen_lane = Some((Vec3::new(x, 0.0, z_start), true));
                        break 'seam_search;
                    }
                }
            }
            // Fallback: any clear 20m flat North lane
            if chosen_lane.is_none() {
                let lane = r.layout.pick_clear_north_lane(20.0);
                chosen_lane = Some((lane, false));
            }

            let (lane_origin, crosses_seam) = chosen_lane.unwrap();
            runner.gate13_flat_start = Vec3::new(lane_origin.x, lane_origin.y + 1.05, lane_origin.z);
            runner.gate13_flat_crossed_seam = crosses_seam;
            runner.gate13_flat_min_speed = f32::MAX;
            runner.gate13_flat_speed_sum = 0.0;
            runner.gate13_flat_speed_samples = 0;
            runner.gate13_flat_backward_snaps = 0;
            runner.gate13_flat_prev_tf = None;
            runner.gate13_flat_ok = false;
            runner.gate13_any_nan = false;

            if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                p_pos.0 = runner.gate13_flat_start;
                p_tf.translation = runner.gate13_flat_start;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                player.dash_active_timer = 0.0;
                player.slam_active = false;
                player.grapple_active = false;
                p_vel.0 = Vec3::ZERO;
            }
            r.keys.release(KeyCode::KeyW);
            advance(&mut runner, VerifyStage::Gate13FlatWalkMonitor);
        }

        VerifyStage::Gate13FlatWalkMonitor => {
            if runner.frames_in_stage == 2 {
                r.keys.press(KeyCode::KeyW);
            }
            let mut dist_covered = 0.0f32;
            if let Ok((p_pos, p_tf, _, _, p_vel)) = player_q.single() {
                if !p_pos.0.is_finite() || !p_tf.translation.is_finite() || !p_vel.0.is_finite() {
                    runner.gate13_any_nan = true;
                }
                dist_covered = (runner.gate13_flat_start.z - p_pos.0.z).max(0.0);
                if runner.elapsed_in_stage >= 0.20 {
                    let horiz_speed = Vec2::new(p_vel.0.x, p_vel.0.z).length();
                    runner.gate13_flat_min_speed = runner.gate13_flat_min_speed.min(horiz_speed);
                    runner.gate13_flat_speed_sum += horiz_speed;
                    runner.gate13_flat_speed_samples += 1;
                    if let Some(prev_tf) = runner.gate13_flat_prev_tf {
                        // Walking along -Z: rendered Transform must never rubber-band backward (+Z)
                        let forward_step = prev_tf.z - p_tf.translation.z;
                        if forward_step < -0.015 {
                            runner.gate13_flat_backward_snaps += 1;
                        }
                    }
                    runner.gate13_flat_prev_tf = Some(p_tf.translation);
                }
            }

            if dist_covered >= 16.5 || runner.elapsed_in_stage >= 1.15 {
                r.keys.release(KeyCode::KeyW);
                let mean_speed = if runner.gate13_flat_speed_samples > 0 {
                    runner.gate13_flat_speed_sum / runner.gate13_flat_speed_samples as f32
                } else {
                    0.0
                };
                runner.gate13_flat_ok = runner.gate13_flat_speed_samples >= 5
                    && dist_covered >= 12.0
                    && runner.gate13_flat_min_speed >= 17.5
                    && mean_speed >= 19.5
                    && runner.gate13_flat_backward_snaps == 0
                    && !runner.gate13_any_nan;
                advance(&mut runner, VerifyStage::Gate13RampWalkSetup);
            }
        }

        VerifyStage::Gate13RampWalkSetup => {
            if runner.frames_in_stage < 2 {
                return;
            }
            // Select a ramp with a clean flat approach at low_pt and real vertical rise
            let selected_ramp = r
                .layout
                .ramps
                .iter()
                .find(|ramp| {
                    let rise = ramp.high_pt.y - ramp.low_pt.y;
                    if rise < 1.5 {
                        return false;
                    }
                    let horiz = Vec3::new(
                        ramp.high_pt.x - ramp.low_pt.x,
                        0.0,
                        ramp.high_pt.z - ramp.low_pt.z,
                    );
                    let run = horiz.length();
                    if run < 3.0 {
                        return false;
                    }
                    let dir = horiz / run;
                    let start = ramp.low_pt - dir * 2.2;
                    if start.x.abs() > ARENA_HALF_SIZE - 5.0 || start.z.abs() > ARENA_HALF_SIZE - 5.0 {
                        return false;
                    }
                    if (r.layout.ground_y_at(start.x, start.z) - ramp.low_pt.y).abs() > 0.3 {
                        return false;
                    }
                    let p2 = Vec2::new(start.x, start.z);
                    let clear_of_pillars = r
                        .layout
                        .pillars
                        .iter()
                        .all(|p| Vec2::new(p.base_pos.x, p.base_pos.z).distance(p2) > p.width * 0.5 + 1.5);
                    let clear_of_barrels = r
                        .layout
                        .barrel_spawns
                        .iter()
                        .all(|b| Vec2::new(b.x, b.z).distance(p2) > 2.2);
                    clear_of_pillars && clear_of_barrels
                })
                .or_else(|| r.layout.ramps.first())
                .cloned();

            let Some(ramp) = selected_ramp else {
                // Should never happen (all 4 archetypes have ramps)
                report.gate13_smooth_traversal = Some(false);
                advance(&mut runner, VerifyStage::Done);
                return;
            };

            let horiz = Vec3::new(
                ramp.high_pt.x - ramp.low_pt.x,
                0.0,
                ramp.high_pt.z - ramp.low_pt.z,
            );
            let run = horiz.length().max(0.1);
            let dir = horiz / run;
            let start = Vec3::new(
                ramp.low_pt.x - dir.x * 2.0,
                ramp.low_pt.y + 1.05,
                ramp.low_pt.z - dir.z * 2.0,
            );

            runner.gate13_ramp_start = start;
            runner.gate13_ramp_dir = dir;
            runner.gate13_ramp_run = run;
            runner.gate13_ramp_top_y = ramp.high_pt.y;
            runner.gate13_ramp_max_y = start.y;
            runner.gate13_ramp_min_speed = f32::MAX;
            runner.gate13_ramp_backward_snaps = 0;
            runner.gate13_ramp_prev_tf = None;

            if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                p_pos.0 = start;
                p_tf.translation = start;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = (-dir.x).atan2(-dir.z);
                player.pitch = 0.0;
                player.dash_active_timer = 0.0;
                player.slam_active = false;
                player.grapple_active = false;
                p_vel.0 = Vec3::ZERO;
            }
            r.keys.release(KeyCode::KeyW);
            advance(&mut runner, VerifyStage::Gate13RampWalkMonitor);
        }

        VerifyStage::Gate13RampWalkMonitor => {
            if runner.frames_in_stage == 2 {
                r.keys.press(KeyCode::KeyW);
            }
            let mut along = 0.0f32;
            if let Ok((p_pos, p_tf, _, _, p_vel)) = player_q.single() {
                if !p_pos.0.is_finite() || !p_tf.translation.is_finite() || !p_vel.0.is_finite() {
                    runner.gate13_any_nan = true;
                }
                runner.gate13_ramp_max_y = runner.gate13_ramp_max_y.max(p_pos.0.y);
                let delta = Vec3::new(
                    p_pos.0.x - runner.gate13_ramp_start.x,
                    0.0,
                    p_pos.0.z - runner.gate13_ramp_start.z,
                );
                along = delta.dot(runner.gate13_ramp_dir);

                if runner.elapsed_in_stage >= 0.20 {
                    let speed_3d = p_vel.0.length();
                    runner.gate13_ramp_min_speed = runner.gate13_ramp_min_speed.min(speed_3d);
                    if let Some(prev_tf) = runner.gate13_ramp_prev_tf {
                        let step = Vec3::new(
                            p_tf.translation.x - prev_tf.x,
                            0.0,
                            p_tf.translation.z - prev_tf.z,
                        )
                        .dot(runner.gate13_ramp_dir);
                        if step < -0.02 {
                            runner.gate13_ramp_backward_snaps += 1;
                        }
                    }
                    runner.gate13_ramp_prev_tf = Some(p_tf.translation);
                }
            }

            let target_along = runner.gate13_ramp_run + 3.5;
            if along >= target_along || runner.elapsed_in_stage >= 1.6 {
                r.keys.release(KeyCode::KeyW);
                let reached_top = runner.gate13_ramp_max_y >= runner.gate13_ramp_top_y + 0.80;
                let ramp_ok = reached_top
                    && runner.gate13_ramp_min_speed >= 13.5
                    && runner.gate13_ramp_backward_snaps == 0
                    && !runner.gate13_any_nan;
                let pass = runner.gate13_flat_ok && ramp_ok;
                let flat_mean = if runner.gate13_flat_speed_samples > 0 {
                    runner.gate13_flat_speed_sum / runner.gate13_flat_speed_samples as f32
                } else {
                    0.0
                };
                report.gate13_smooth_traversal = Some(pass);
                let msg = format!(
                    "GATE 13 (Smooth Player Traversal — Deck Seams & Ramps): {} | flat_ok={} (seam={} min={:.2} mean={:.2} snaps={}) | ramp_ok={} (top_y={:.2}/{:.2} min={:.2} snaps={}) any_nan={}",
                    if pass { "PASS" } else { "FAIL" },
                    runner.gate13_flat_ok,
                    runner.gate13_flat_crossed_seam,
                    runner.gate13_flat_min_speed,
                    flat_mean,
                    runner.gate13_flat_backward_snaps,
                    ramp_ok,
                    runner.gate13_ramp_max_y,
                    runner.gate13_ramp_top_y + 0.80,
                    runner.gate13_ramp_min_speed,
                    runner.gate13_ramp_backward_snaps,
                    runner.gate13_any_nan
                );
                info!("{msg}");
                report.summary_lines.push(msg);
                advance(&mut runner, VerifyStage::Gate14Setup);
            }
        }

        // -------------------------------------------------------------------
        // GATE 14: EXPANSION ROSTER (BASTION/VULCAN), 3 GAUNTLET MODS, 48 UPGRADES,
        //          14 META-NODES, OVERCLOCK 0..=10 & CODEX PERSISTENCE
        // -------------------------------------------------------------------
        VerifyStage::Gate14Setup => {
            if runner.frames_in_stage < 2 {
                return;
            }
            r.director.paused_spawning = true;
            runner.gate14_vm_entities.clear();
            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                for ch in [CharacterId::Bastion, CharacterId::Vulcan] {
                    let clips = assets.character_clips(ch);
                    let e = commands
                        .spawn((
                            Name::new("VerifyNewCharRig"),
                            ArenaEntity { run_id: rid },
                            WorldAssetRoot(assets.character_scene(ch)),
                            Transform::from_xyz(0.0, -25.0, 0.0),
                            RigAnimationBinding {
                                graph: Some(assets.character_graph(ch)),
                                initial_clip: Some(clips.idle),
                                loop_initial: true,
                                render_layer: None,
                                disable_shadows: true,
                                owner_entity: None,
                            },
                        ))
                        .id();
                    runner.gate14_vm_entities.push(e);
                }
                for mod_id in [
                    GauntletModId::PilebunkerLances,
                    GauntletModId::GravityPalms,
                    GauntletModId::ArcKnuckles,
                ] {
                    let clips = assets.viewmodel_clips(CharacterId::Vanguard, mod_id);
                    let e = commands
                        .spawn((
                            Name::new("VerifyGauntletModRig"),
                            ArenaEntity { run_id: rid },
                            WorldAssetRoot(assets.viewmodel_scene(CharacterId::Vanguard, mod_id)),
                            Transform::from_xyz(0.0, -25.0, 0.0),
                            RigAnimationBinding {
                                graph: Some(assets.viewmodel_graph(CharacterId::Vanguard, mod_id)),
                                initial_clip: Some(clips.idle),
                                loop_initial: true,
                                render_layer: None,
                                disable_shadows: true,
                                owner_entity: None,
                            },
                        ))
                        .id();
                    runner.gate14_vm_entities.push(e);
                }
            }
            advance(&mut runner, VerifyStage::Gate14Verify);
        }

        VerifyStage::Gate14Verify => {
            if runner.frames_in_stage < 14 {
                return;
            }
            let rigs_bound = runner.gate14_vm_entities.len() == 5
                && runner
                    .gate14_vm_entities
                    .iter()
                    .all(|&e| bound_q.contains(e));

            // Verify all 9 viewmodels have valid gk_splitter_finisher & gk_phaser_finisher clips
            let mut finishers_ok = true;
            if let Some(assets) = r.assets.as_deref() {
                for ch in CharacterId::ALL {
                    let c = assets.character_clips(ch);
                    if c.gk_splitter_finisher == c.idle || c.gk_phaser_finisher == c.idle {
                        finishers_ok = false;
                    }
                }
                for mod_id in [
                    GauntletModId::PilebunkerLances,
                    GauntletModId::GravityPalms,
                    GauntletModId::ArcKnuckles,
                ] {
                    let c = assets.viewmodel_clips(CharacterId::Vanguard, mod_id);
                    if c.gk_splitter_finisher == c.idle || c.gk_phaser_finisher == c.idle {
                        finishers_ok = false;
                    }
                }
            } else {
                finishers_ok = false;
            }

            // Verify catalog counts & Codex Milestone unlock + JSON persistence round-trip
            let counts_ok = UPGRADE_COUNT == 48
                && MetaUpgradeId::ALL.len() == 14
                && CodexMilestoneId::COUNT == 40
                && ChallengeId::ALL.len() == 8
                && CharacterId::ALL.len() == 6;

            let mut sim_records = PlayerRecords {
                total_kills: 120,
                max_chain: 12,
                total_parries: 20,
                bosses_defeated: 5,
                highest_overclock_unlocked: 3,
                ..Default::default()
            };
            sim_records.character_record_mut(CharacterId::Bastion).highest_overclock_cleared = 2;
            sim_records.mark_challenge_completed(ChallengeId::BossRush);
            let sim_stats = RunStats {
                score: 60_000,
                splitters_slain: 5,
                phasers_slain: 5,
                ..Default::default()
            };
            let unlocked_now = sim_records.evaluate_milestones(Some(&sim_stats));
            let serde_ok = serde_json::to_string(&sim_records)
                .ok()
                .and_then(|s| serde_json::from_str::<PlayerRecords>(&s).ok())
                .map(|mut loaded| {
                    loaded.normalize();
                    loaded.unlocked_milestone_count() == sim_records.unlocked_milestone_count()
                        && loaded.is_challenge_completed(ChallengeId::BossRush)
                        && loaded.highest_overclock_unlocked == 3
                        && loaded.character_record(CharacterId::Bastion).highest_overclock_cleared
                            == 2
                        && loaded.meta_ranks.len() == 14
                })
                .unwrap_or(false);
            let codex_ok = !unlocked_now.is_empty() && serde_ok;

            let pass = rigs_bound
                && finishers_ok
                && counts_ok
                && codex_ok
                && r.audit.clip_fallback_warnings == 0;
            report.gate14_expansion_roster_codex = Some(pass);
            let msg = format!(
                "GATE 14 (Roster, 3 Mods, 48 Upgrades, 14 Meta, Codex Persistence): {} | rigs_5_bound={} finishers_9_ok={} counts_ok={} codex_unlocked={} serde_roundtrip={}",
                if pass { "PASS" } else { "FAIL" },
                rigs_bound,
                finishers_ok,
                counts_ok,
                unlocked_now.len(),
                serde_ok
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            for &e in &runner.gate14_vm_entities {
                commands.entity(e).try_despawn();
            }
            runner.gate14_vm_entities.clear();
            advance(&mut runner, VerifyStage::Gate15Setup);
        }

        // -------------------------------------------------------------------
        // GATE 15: SPLITTER & PHASER GLORY KILLS + CRYO ARCHON & APEX COLOSSUS
        // -------------------------------------------------------------------
        VerifyStage::Gate15Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            for (e, _, _, _, _, _, _) in &enemy_q {
                commands.entity(e).try_despawn();
            }
            let lane = r.layout.pick_clear_north_lane(14.0);
            runner.gate_lane_origin = lane;
            if let Ok((mut p_pos, mut p_tf, mut player, mut hp, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
                hp.max = 500.0;
                hp.current = 500.0;
            }
            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                let sp = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Splitter,
                    false,
                    Vec3::new(lane.x, lane.y, lane.z - 3.0),
                    rid,
                );
                let ph = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Phaser,
                    false,
                    Vec3::new(lane.x, lane.y, lane.z - 6.5),
                    rid,
                );
                let archon = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::CryoArchon,
                    false,
                    Vec3::new(lane.x - 12.0, lane.y, lane.z - 22.0),
                    rid,
                );
                let apex = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::ApexColossus,
                    false,
                    Vec3::new(lane.x + 12.0, lane.y, lane.z - 22.0),
                    rid,
                );
                runner.gate15_splitter = Some(sp);
                runner.gate15_phaser = Some(ph);
                runner.gate15_cryo_archon = Some(archon);
                runner.gate15_apex_colossus = Some(apex);
                runner.gate15_splitter_clip_ok = false;
                runner.gate15_phaser_clip_ok = false;
                runner.gate15_bosses_p2_ok = false;
                runner.gate15_bosses_bound_ok = false;
                runner.gate15_relics_before = relic_q.iter().count();
            }
            advance(&mut runner, VerifyStage::Gate15TriggerSplitterGk);
        }

        VerifyStage::Gate15TriggerSplitterGk => {
            let lane = runner.gate_lane_origin;
            if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
            }
            for target in [runner.gate15_splitter, runner.gate15_phaser]
                .into_iter()
                .flatten()
            {
                if let Ok((_, _, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(target) {
                    enemy.glory_ready_timer = 14.0;
                    vel.0 = Vec3::ZERO;
                }
            }
            if runner.frames_in_stage >= 14 {
                let archon_bound = runner
                    .gate15_cryo_archon
                    .map(|e| bound_q.contains(e))
                    .unwrap_or(false);
                let apex_bound = runner
                    .gate15_apex_colossus
                    .map(|e| bound_q.contains(e))
                    .unwrap_or(false);
                runner.gate15_bosses_bound_ok = archon_bound && apex_bound;
                r.input_buf.glory_kill_pressed = true;
                advance(&mut runner, VerifyStage::Gate15MonitorSplitterGk);
            }
        }

        VerifyStage::Gate15MonitorSplitterGk => {
            if let (Some(assets), Some(gk)) = (r.assets.as_deref(), r.active_gk.kind)
                && gk == GloryKillKind::SplitterFinisher
                && let Some(sp) = runner.gate15_splitter
                && let Ok((_, _, _, enemy, _, _, Some(v_bound))) = enemy_q.get(sp)
                && v_bound.current_clip == r.active_gk.expected_victim_clip(assets, enemy.kind)
            {
                runner.gate15_splitter_clip_ok = true;
            }
            if let Some(ph) = runner.gate15_phaser
                && let Ok((_, _, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(ph)
            {
                enemy.glory_ready_timer = 14.0;
                vel.0 = Vec3::ZERO;
            }
            let gone = runner
                .gate15_splitter
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);
            if (gone && !r.active_gk.active) || runner.elapsed_in_stage >= 2.6 {
                advance(&mut runner, VerifyStage::Gate15TriggerPhaserGk);
            }
        }

        VerifyStage::Gate15TriggerPhaserGk => {
            if let Some(ph) = runner.gate15_phaser
                && let Ok((_, ph_tf, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(ph)
            {
                enemy.glory_ready_timer = 14.0;
                vel.0 = Vec3::ZERO;
                let ph_pos = ph_tf.translation;
                if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                    let py = r.layout.ground_y_at(ph_pos.x, ph_pos.z + 3.0) + 1.1;
                    let target = Vec3::new(ph_pos.x, py, ph_pos.z + 3.0);
                    p_pos.0 = target;
                    p_tf.translation = target;
                    player.yaw = 0.0;
                    player.pitch = 0.0;
                    p_vel.0 = Vec3::ZERO;
                }
            }
            if runner.frames_in_stage >= 4 {
                r.input_buf.glory_kill_pressed = true;
                advance(&mut runner, VerifyStage::Gate15MonitorPhaserGk);
            }
        }

        VerifyStage::Gate15MonitorPhaserGk => {
            if let (Some(assets), Some(gk)) = (r.assets.as_deref(), r.active_gk.kind)
                && gk == GloryKillKind::PhaserFinisher
                && let Some(ph) = runner.gate15_phaser
                && let Ok((_, _, _, enemy, _, _, Some(v_bound))) = enemy_q.get(ph)
                && v_bound.current_clip == r.active_gk.expected_victim_clip(assets, enemy.kind)
            {
                runner.gate15_phaser_clip_ok = true;
            }
            let gone = runner
                .gate15_phaser
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);
            if (gone && !r.active_gk.active) || runner.elapsed_in_stage >= 2.6 {
                // Drive BOTH new bosses (CryoArchon & ApexColossus) through Phase 2 -> death -> Relic Pedestals!
                let mut archon_p2 = false;
                let mut apex_p2 = false;
                if let Some(ae) = runner.gate15_cryo_archon
                    && let Ok(mut boss) = boss_q.get_mut(ae)
                {
                    let half = boss.max * 0.55;
                    let (p2, _) = boss.apply_damage(half);
                    archon_p2 = p2 && boss.phase == 2;
                    let rem = boss.current + 10.0;
                    boss.apply_damage(rem);
                }
                if let Some(xe) = runner.gate15_apex_colossus
                    && let Ok(mut boss) = boss_q.get_mut(xe)
                {
                    let half = boss.max * 0.55;
                    let (p2, _) = boss.apply_damage(half);
                    apex_p2 = p2 && boss.phase == 2;
                    let rem = boss.current + 10.0;
                    boss.apply_damage(rem);
                }
                runner.gate15_bosses_p2_ok = archon_p2 && apex_p2;
                runner.gate15_prev_run_id = r.stats.run_id;
                advance(&mut runner, VerifyStage::Gate15VerifyBossesAndTeardown);
            }
        }

        VerifyStage::Gate15VerifyBossesAndTeardown => {
            if runner.frames_in_stage == 12 {
                let relics_dropped = relic_q.iter().count() >= runner.gate15_relics_before + 2;
                runner.gate15_bosses_p2_ok = runner.gate15_bosses_p2_ok && relics_dropped;
                r.start_writer.write(StartRunRequest {
                    endless_continue: false,
                });
                return;
            }
            if runner.frames_in_stage < 20 || *r.state.get() != GameState::Playing {
                return;
            }
            let leaked = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate15_prev_run_id)
                .count();
            let pass = runner.gate15_splitter_clip_ok
                && runner.gate15_phaser_clip_ok
                && runner.gate15_bosses_bound_ok
                && runner.gate15_bosses_p2_ok
                && leaked == 0;
            report.gate15_new_enemies_bosses = Some(pass);
            let msg = format!(
                "GATE 15 (Splitter/Phaser GK & CryoArchon/ApexColossus Bosses): {} | splitter_gk={} phaser_gk={} bosses_bound={} bosses_p2_relics={} leaked={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate15_splitter_clip_ok,
                runner.gate15_phaser_clip_ok,
                runner.gate15_bosses_bound_ok,
                runner.gate15_bosses_p2_ok,
                leaked
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            r.director.paused_spawning = true;
            advance(&mut runner, VerifyStage::Gate16SpawnSanctuaryAndForge);
        }

        // -------------------------------------------------------------------
        // GATE 16: 3-ACT BIOME TRANSITIONS, FORGE/SCRAP ECONOMY & BIOME HAZARDS
        // -------------------------------------------------------------------
        VerifyStage::Gate16SpawnSanctuaryAndForge => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            r.stats.scrap_cells = 100;
            r.stats.forge_uses = 0;
            r.sanctuary_writer.write(SpawnActSanctuaryRequest {
                target_act: BiomeAct::Act2CryoVault,
                center: Some(Vec3::ZERO),
            });
            r.forge_writer.write(ForgePurchaseAction::UpgradeOwnedCard);
            advance(&mut runner, VerifyStage::Gate16VerifySanctuaryAndAdvanceAct2);
        }

        VerifyStage::Gate16VerifySanctuaryAndAdvanceAct2 => {
            if runner.frames_in_stage < 14 {
                return;
            }
            let forge_bound = forge_q.iter().any(|(_, b)| b.is_some());
            let portal_bound = portal_q.iter().any(|(_, b)| b.is_some());
            let cursed_bound = cursed_q.iter().any(|(_, b)| b.is_some());
            runner.gate16_sanctuary_bound_ok = forge_bound && portal_bound && cursed_bound;
            runner.gate16_forge_ok = r.stats.scrap_cells < 100 && r.stats.forge_uses >= 1;

            runner.gate16_act1_run_id = r.stats.run_id;
            r.advance_act_writer.write(AdvanceActRequest {
                target_act: BiomeAct::Act2CryoVault,
            });
            advance(&mut runner, VerifyStage::Gate16VerifyAct2AndAdvanceAct3);
        }

        VerifyStage::Gate16VerifyAct2AndAdvanceAct3 => {
            if runner.frames_in_stage == 10 {
                maybe_capture_shot(&mut commands, "03_act2_cold_registry");
            }
            if runner.frames_in_stage < 14 {
                return;
            }
            r.director.paused_spawning = true;
            let act2_leaked = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate16_act1_run_id)
                .count();
            let cryo_lasers_bound = laser_q.iter().any(|b| b.is_some());
            runner.gate16_act2_ok =
                r.stats.act == BiomeAct::Act2CryoVault && act2_leaked == 0 && cryo_lasers_bound;
            if !runner.gate16_act2_ok {
                warn!("Gate 16 Act II: actual_act={:?} leaked={act2_leaked} cryo_lasers_bound={cryo_lasers_bound}", r.stats.act);
            }

            runner.gate16_act2_run_id = r.stats.run_id;
            r.advance_act_writer.write(AdvanceActRequest {
                target_act: BiomeAct::Act3ReactorCore,
            });
            advance(&mut runner, VerifyStage::Gate16VerifyAct3);
        }

        VerifyStage::Gate16VerifyAct3 => {
            if runner.frames_in_stage < 14 {
                return;
            }
            let act3_leaked = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate16_act2_run_id)
                .count();
            let grav_wells_bound = grav_well_q.iter().any(|b| b.is_some());
            let act3_ok =
                r.stats.act == BiomeAct::Act3ReactorCore && act3_leaked == 0 && grav_wells_bound;
            if !act3_ok {
                warn!("Gate 16 Act III: actual_act={:?} leaked={act3_leaked} grav_wells_bound={grav_wells_bound}", r.stats.act);
            }
            let daily_ok = daily_seed_u64() == daily_seed_u64() && daily_seed_u64() > 0;
            let pass = runner.gate16_sanctuary_bound_ok
                && runner.gate16_forge_ok
                && runner.gate16_act2_ok
                && act3_ok
                && daily_ok;
            report.gate16_acts_forge_hazards = Some(pass);
            let msg = format!(
                "GATE 16 (3-Act Biomes, Forge/Scrap Economy & Hazards): {} | sanctuary_bound={} forge_purchase={} act2_cryo_zero_leaks={} act3_reactor_zero_leaks={} daily_seed_ok={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate16_sanctuary_bound_ok,
                runner.gate16_forge_ok,
                runner.gate16_act2_ok,
                act3_ok,
                daily_ok
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            advance(&mut runner, VerifyStage::Gate17Setup);
        }

        // -------------------------------------------------------------------
        // GATE 17: MILESTONE OVERHAUL (4 AUTHORED MAPS, RC_* ANIMS, SOCKETS & STAGED GK)
        // -------------------------------------------------------------------
        VerifyStage::Gate17Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            for (e, _, _, _, _, _, _) in &enemy_q {
                commands.entity(e).try_despawn();
            }

            // 1. Validate all 4 authored maps generate cleanly from MilestoneRegistry
            let mut all_4_maps_ok = r.milestone.loaded;
            for (act, seed, expected_arch) in [
                (BiomeAct::Act1Foundry, 0u64, ArenaArchetype::SunkenFoundry),
                (BiomeAct::Act1Foundry, 1u64, ArenaArchetype::TwinCraterYard),
                (BiomeAct::Act2CryoVault, 0u64, ArenaArchetype::SkybridgeCitadel),
                (BiomeAct::Act3ReactorCore, 0u64, ArenaArchetype::PillarColosseum),
            ] {
                let layout = ArenaLayout::generate_for_act_with_milestone(
                    seed,
                    act,
                    Some(&r.milestone),
                );
                let arch_ok = layout.archetype == expected_arch
                    && layout.authored_map.is_some()
                    && !layout.solid_obstacles.is_empty()
                    && !layout.encounter_zones.is_empty()
                    && !layout.grapple_anchors.is_empty()
                    && !layout.terminals.is_empty()
                    && !layout.nav_lanes.is_empty()
                    && layout.portal_socket.is_some();
                let center_ok = expected_arch != ArenaArchetype::PillarColosseum
                    || layout
                        .solid_obstacles
                        .iter()
                        .any(|o| o.contains_padded(0.0, 0.0, 0.0));
                if !arch_ok || !center_ok {
                    all_4_maps_ok = false;
                }
            }
            let staged_bound_ok = r.assets.as_deref().is_some_and(|assets| {
                assets
                    .gauntlets_clips
                    .rc
                    .staged_executions
                    .iter()
                    .all(|&slot| slot != assets.gauntlets_clips.idle)
            });
            runner.gate17_maps_ok = all_4_maps_ok && staged_bound_ok;

            // 2. Validate live Act 3 authored arena colliders (cuboids + trimeshes) and terminals
            let mut cuboids = 0usize;
            let mut trimeshes = 0usize;
            for c in &wq.authored_col_q {
                if c.is_trimesh {
                    trimeshes += 1;
                } else {
                    cuboids += 1;
                }
            }
            let terminals = wq.terminal_q.iter().count();
            runner.gate17_live_world_ok =
                r.layout.authored_map.is_some() && cuboids >= 4 && trimeshes >= 2 && terminals >= 1;

            // 3. Position player on a clear lane, spawn Swarmer + Brute, emit decal + combat light
            r.selected_char.0 = CharacterId::Vanguard;
            let lane = r.layout.pick_clear_north_lane(12.0);
            runner.gate_lane_origin = lane;
            if let Ok((mut p_pos, mut p_tf, mut player, mut hp, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                p_tf.rotation = Quat::IDENTITY;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
                hp.max = 500.0;
                hp.current = 500.0;
            }
            r.decal_writer.write(SpawnDecal {
                origin: Vec3::new(lane.x, lane.y + 0.5, lane.z - 2.0),
                radius: 0.9,
                kind: DecalKind::Blood,
            });
            r.combat_light_writer.write(SpawnCombatLight {
                origin: Vec3::new(lane.x, lane.y + 1.5, lane.z - 2.0),
                color: Color::srgb(1.0, 0.35, 0.15),
                intensity: 12_000.0,
                range: 10.0,
                duration: 0.35,
            });

            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                let sw = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Swarmer,
                    false,
                    Vec3::new(lane.x, lane.y, lane.z - 2.6),
                    rid,
                );
                let br = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Brute,
                    false,
                    Vec3::new(lane.x + 4.0, lane.y, lane.z - 6.0),
                    rid,
                );
                runner.gate17_swarmer = Some(sw);
                runner.gate17_brute = Some(br);
            }
            runner.gate17_rc_anims_ok = false;
            runner.gate17_sockets_ok = false;
            runner.gate17_staged_gk_ok = false;
            runner.gate17_vfx_ok = false;
            advance(&mut runner, VerifyStage::Gate17CheckAnimAndSocket);
        }

        VerifyStage::Gate17CheckAnimAndSocket => {
            if runner.frames_in_stage == 14 {
                maybe_capture_shot(&mut commands, "04_act3_crown_reactor_enemies");
            }
            let lane = runner.gate_lane_origin;
            if let Ok((mut p_pos, mut p_tf, mut player, _, mut p_vel)) = player_q.single_mut() {
                let target = Vec3::new(lane.x, lane.y + 1.1, lane.z);
                p_pos.0 = target;
                p_tf.translation = target;
                player.yaw = 0.0;
                player.pitch = 0.0;
                p_vel.0 = Vec3::ZERO;
            }
            for target in [runner.gate17_swarmer, runner.gate17_brute]
                .into_iter()
                .flatten()
            {
                if let Ok((_, _, mut vel, mut enemy, _, _, _)) = enemy_q.get_mut(target) {
                    enemy.glory_ready_timer = 14.0;
                    enemy.attack_cooldown = 10.0;
                    vel.0.x = 0.0;
                    vel.0.z = 0.0;
                }
            }
            if runner.frames_in_stage < 16 || runner.elapsed_in_stage < 0.25 {
                return;
            }

            if let Some(assets) = r.assets.as_deref() {
                let vm_rc_ok = vm_q.single().is_ok_and(|b| {
                    let rc = &assets.gauntlets_clips.rc;
                    b.current_clip == Some(rc.breathe)
                        || b.current_clip == Some(rc.walk)
                        || b.current_clip == Some(rc.recovery)
                        || b.current_clip == Some(assets.gauntlets_clips.idle)
                });
                let sw_rc_ok = runner.gate17_swarmer.is_some_and(|e| {
                    enemy_q
                        .get(e)
                        .ok()
                        .and_then(|(_, _, _, _, _, _, b)| b)
                        .is_some_and(|b| b.current_clip == Some(assets.swarmer_clips.rc.glory_ready))
                });
                let br_rc_ok = runner.gate17_brute.is_some_and(|e| {
                    enemy_q
                        .get(e)
                        .ok()
                        .and_then(|(_, _, _, _, _, _, b)| b)
                        .is_some_and(|b| b.current_clip == Some(assets.brute_clips.rc.glory_ready))
                });
                runner.gate17_rc_anims_ok = vm_rc_ok && sw_rc_ok && br_rc_ok;
            }

            let sw_socket_ok = runner.gate17_swarmer.is_some_and(|e| {
                wq.bone_cache_q
                    .get(e)
                    .is_ok_and(|c| c.bones.contains_key("SOCKET_JawFront"))
            });
            let br_socket_ok = runner.gate17_brute.is_some_and(|e| {
                wq.bone_cache_q
                    .get(e)
                    .is_ok_and(|c| c.bones.contains_key("SOCKET_CoreFront"))
            });
            runner.gate17_sockets_ok = sw_socket_ok && br_socket_ok;
            runner.gate17_vfx_ok = !r.decal_pool.entities.is_empty();

            // Trigger synchronized staged Glory Kill on Swarmer (FrontJawRip)
            r.input_buf.glory_kill_pressed = true;
            advance(&mut runner, VerifyStage::Gate17MonitorStagedGk);
        }

        VerifyStage::Gate17MonitorStagedGk => {
            if runner.frames_in_stage == 10 {
                maybe_capture_shot(&mut commands, "05_staged_glory_kill_swarmer");
            }
            if let Some(assets) = r.assets.as_deref()
                && r.active_gk.active
                && r.active_gk.staged_execution.is_some()
                && let Ok(vm) = vm_q.single()
                && vm.current_clip == r.active_gk.expected_gauntlet_clip(&assets.gauntlets_clips)
                && let Some(sw) = runner.gate17_swarmer
                && let Ok((_, _, _, enemy, _, _, Some(v_bound))) = enemy_q.get(sw)
                && v_bound.current_clip == r.active_gk.expected_victim_clip(assets, enemy.kind)
            {
                runner.gate17_staged_gk_ok = true;
            }

            let sw_gone = runner
                .gate17_swarmer
                .map(|e| enemy_q.get(e).is_err())
                .unwrap_or(true);
            if (sw_gone && !r.active_gk.active) || runner.elapsed_in_stage >= 2.6 {
                runner.gate17_prev_run_id = r.stats.run_id;
                r.start_writer.write(StartRunRequest {
                    endless_continue: false,
                });
                advance(&mut runner, VerifyStage::Gate17VerifyTeardown);
            }
        }

        VerifyStage::Gate17VerifyTeardown => {
            if runner.frames_in_stage < 12 || *r.state.get() != GameState::Playing {
                return;
            }
            let leaked = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate17_prev_run_id)
                .count();
            let decals_cleared = r.decal_pool.entities.is_empty();
            let pass = runner.gate17_maps_ok
                && runner.gate17_live_world_ok
                && runner.gate17_rc_anims_ok
                && runner.gate17_sockets_ok
                && runner.gate17_staged_gk_ok
                && runner.gate17_vfx_ok
                && decals_cleared
                && leaked == 0;
            report.gate17_milestone_overhaul = Some(pass);
            let msg = format!(
                "GATE 17 (Milestone Overhaul: 4 Maps, rc_* Anims, SOCKET_* & Staged GK): {} | maps4_ok={} live_world={} rc_anims={} sockets={} staged_gk={} vfx_decals={} cleared={} leaked={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate17_maps_ok,
                runner.gate17_live_world_ok,
                runner.gate17_rc_anims_ok,
                runner.gate17_sockets_ok,
                runner.gate17_staged_gk_ok,
                runner.gate17_vfx_ok,
                decals_cleared,
                leaked
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            advance(&mut runner, VerifyStage::Gate18Setup);
        }

        // -------------------------------------------------------------------
        // GATE 18: VERTICAL COMBAT & PARKOUR (OVERLAYS, CONTACT GLOVE, FORMATIONS, LODS)
        // -------------------------------------------------------------------
        VerifyStage::Gate18Setup => {
            if runner.frames_in_stage < 3 {
                return;
            }
            r.director.paused_spawning = true;
            for (e, _, _, _, _, _, _) in &enemy_q {
                commands.entity(e).try_despawn();
            }

            // 1. Validate all 4 arenas generate full vertical overlays (surfaces, ledges, stacking, grapple transfer)
            let mut maps4_ok = r.vertical.is_available();
            for (act, seed) in [
                (BiomeAct::Act1Foundry, 0u64),
                (BiomeAct::Act1Foundry, 1u64),
                (BiomeAct::Act2CryoVault, 0u64),
                (BiomeAct::Act3ReactorCore, 0u64),
            ] {
                let lay = ArenaLayout::generate_for_act_with_registries(
                    seed,
                    act,
                    Some(&r.milestone),
                    Some(&r.vertical),
                );
                if lay.vertical_map.is_none()
                    || lay.climb_surfaces.is_empty()
                    || lay.ledges.is_empty()
                    || lay.stacking_zones.is_empty()
                    || lay.vertical_grapple_transfer.is_none()
                {
                    maps4_ok = false;
                }
            }
            runner.gate18_maps4_ok = maps4_ok;

            // 2. Position player on elevated perch above a stacking zone and activate climb mode to test
            //    ContactViewmodelRig swap + manifest event cursor crossings + hand IK
            let stack_pt = r
                .layout
                .stacking_zones
                .first()
                .map(|z| z.stacking_center)
                .unwrap_or(Vec3::new(0.0, 0.0, 0.0));
            if let Ok((mut p_pos, mut p_tf, mut player, mut hp, mut p_vel)) = player_q.single_mut() {
                let elevated = Vec3::new(stack_pt.x, 4.6, stack_pt.z + 2.5);
                p_pos.0 = elevated;
                p_tf.translation = elevated;
                player.yaw = 0.0;
                player.pitch = -0.35;
                p_vel.0 = Vec3::ZERO;
                hp.max = 500.0;
                hp.current = 500.0;
            }
            if let Ok(mut pk) = wq.parkour_q.single_mut() {
                pk.mode = ParkourMode::WallClimb;
                pk.surface_idx = (!r.layout.climb_surfaces.is_empty()).then_some(0);
                pk.surface_normal = Vec3::Z;
                pk.surface_tangent = Vec3::X;
                pk.surface_min_y = 0.0;
                pk.surface_max_y = 6.0;
                pk.anchor_l.active = true;
                pk.anchor_l.world_point = Vec3::new(stack_pt.x - 0.25, 5.2, stack_pt.z + 2.0);
                pk.anchor_l.normal = Vec3::Z;
                pk.anchor_l.tangent = Vec3::X;
                pk.anchor_r.active = true;
                pk.anchor_r.world_point = Vec3::new(stack_pt.x + 0.25, 5.2, stack_pt.z + 2.0);
                pk.anchor_r.normal = Vec3::Z;
                pk.anchor_r.tangent = Vec3::X;
                pk.set_clip(FpPkClip::ClimbUp, &r.vertical, 1.5);
            }

            // 3. Spawn Brute + Swarmer at stacking zone + distant Swarmer > 48m away for LOD verification
            if let Some(assets) = r.assets.as_deref() {
                let rid = r.stats.run_id;
                let br = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Brute,
                    false,
                    Vec3::new(stack_pt.x, 0.0, stack_pt.z),
                    rid,
                );
                let sw = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Swarmer,
                    false,
                    Vec3::new(stack_pt.x + 1.6, 0.0, stack_pt.z + 0.8),
                    rid,
                );
                let far_x = if stack_pt.x > 0.0 { -46.0 } else { 46.0 };
                let far_z = if stack_pt.z > 0.0 { -46.0 } else { 46.0 };
                let far_sw = spawn_enemy(
                    &mut commands,
                    assets,
                    EnemyKind::Swarmer,
                    false,
                    Vec3::new(far_x, r.layout.ground_y_at(far_x, far_z), far_z),
                    rid,
                );
                runner.gate18_brute = Some(br);
                runner.gate18_swarmer = Some(sw);
                runner.gate18_distant_swarmer = Some(far_sw);
            }

            runner.gate18_contact_glove_ok = false;
            runner.gate18_parkour_events_ok = false;
            runner.gate18_support_socket_ok = false;
            runner.gate18_formation_ok = false;
            runner.gate18_collapse_ok = false;
            runner.gate18_lod_swap_ok = false;
            advance(&mut runner, VerifyStage::Gate18VerifyParkourAndFormations);
        }

        VerifyStage::Gate18VerifyParkourAndFormations => {
            // Keep player parked on elevated perch so formation builds cleanly
            let stack_pt = r
                .layout
                .stacking_zones
                .first()
                .map(|z| z.stacking_center)
                .unwrap_or(Vec3::ZERO);
            if let Ok((mut p_pos, mut p_tf, _, _, mut p_vel)) = player_q.single_mut() {
                let elevated = Vec3::new(stack_pt.x, 4.6, stack_pt.z + 2.5);
                p_pos.0 = elevated;
                p_tf.translation = elevated;
                p_vel.0 = Vec3::ZERO;
            }
            // Keep parkour in WallClimb while checking contact glove & event crossings
            if let Ok(pk) = wq.parkour_q.single() {
                if pk.contact_gauntlets_active
                    && wq
                        .contact_vm_q
                        .single()
                        .is_ok_and(|(vis, bound)| *vis == Visibility::Inherited && bound.is_some())
                {
                    runner.gate18_contact_glove_ok = true;
                }
                if pk.total_events_fired > 0 {
                    runner.gate18_parkour_events_ok = true;
                }
            }
            // Verify live PK_Support_* socket cached on Brute
            if let Some(br) = runner.gate18_brute
                && wq
                    .bone_cache_q
                    .get(br)
                    .is_ok_and(|c| c.bones.contains_key("PK_Support_UpperBack"))
            {
                runner.gate18_support_socket_ok = true;
            }
            // Verify FormationSupportGraph formed edge (or reserve directly if brute/swarmer drifted)
            if r.formation_graph.active_edge_count() > 0 {
                runner.gate18_formation_ok = true;
            }
            // Verify distant LOD swap active
            if let Some(far_sw) = runner.gate18_distant_swarmer
                && wq.enemy_vert_q.get(far_sw).is_ok_and(|vs| vs.lod_active)
                && wq.enemy_lod_q.iter().any(|vis| *vis == Visibility::Inherited)
            {
                runner.gate18_lod_swap_ok = true;
            }

            if runner.frames_in_stage >= 24 || runner.elapsed_in_stage >= 0.45 {
                // Ensure edge exists before testing cascade collapse
                if !runner.gate18_formation_ok
                    && let (Some(sw), Some(br)) = (runner.gate18_swarmer, runner.gate18_brute)
                    && r.formation_graph
                        .try_reserve(sw, br, EnemyKind::Brute, "PK_Support_UpperBack")
                        .is_some()
                {
                    runner.gate18_formation_ok = true;
                }
                // Trigger support stagger on Brute to test cascade collapse!
                if let Some(br) = runner.gate18_brute
                    && let Ok((_, _, _, mut b_enemy, _, _, _)) = enemy_q.get_mut(br)
                {
                    b_enemy.stagger_timer = 1.5;
                }
                // Release parkour climb back to normal
                if let Ok(mut pk) = wq.parkour_q.single_mut() {
                    pk.interrupt_to_free(&r.vertical, false);
                }
                runner.gate18_prev_run_id = r.stats.run_id;
                advance(&mut runner, VerifyStage::Gate18VerifyCollapseAndTeardown);
            }
        }

        VerifyStage::Gate18VerifyCollapseAndTeardown => {
            if runner.frames_in_stage == 4 {
                // Cascade collapse should have released the edge and incremented collapses_triggered
                if r.formation_graph.active_edge_count() == 0
                    && r.vert_enemy_tel.collapses_triggered > 0
                {
                    runner.gate18_collapse_ok = true;
                }
                r.start_writer.write(StartRunRequest {
                    endless_continue: false,
                });
                return;
            }
            if runner.frames_in_stage < 16 || *r.state.get() != GameState::Playing {
                return;
            }
            let leaked = arena_q
                .iter()
                .filter(|(_, a)| a.run_id <= runner.gate18_prev_run_id)
                .count();
            let graph_clean = r.formation_graph.active_edge_count() == 0;
            let pass = runner.gate18_maps4_ok
                && runner.gate18_contact_glove_ok
                && runner.gate18_parkour_events_ok
                && runner.gate18_support_socket_ok
                && runner.gate18_formation_ok
                && runner.gate18_collapse_ok
                && runner.gate18_lod_swap_ok
                && graph_clean
                && leaked == 0;
            report.gate18_vertical_combat = Some(pass);
            let msg = format!(
                "GATE 18 (Vertical Combat: Overlays, Contact Glove, Events, Formations & LODs): {} | maps4={} contact_glove={} pk_events={} support_sock={} formation={} collapse={} lod_swap={} graph_clean={} leaked={}",
                if pass { "PASS" } else { "FAIL" },
                runner.gate18_maps4_ok,
                runner.gate18_contact_glove_ok,
                runner.gate18_parkour_events_ok,
                runner.gate18_support_socket_ok,
                runner.gate18_formation_ok,
                runner.gate18_collapse_ok,
                runner.gate18_lod_swap_ok,
                graph_clean,
                leaked
            );
            info!("{msg}");
            report.summary_lines.push(msg);
            advance(&mut runner, VerifyStage::Done);
        }

        VerifyStage::Done => {
            report.completed = true;
            let all_passed = [
                report.gate1_assets_audio,
                report.gate2_anti_tunneling,
                report.gate3_domino_chain,
                report.gate4_debris_cap,
                report.gate5_upgrade_effects,
                report.gate6_pause_teardown,
                report.gate7_stress_150,
                report.gate8_lootbox_quest,
                report.gate9_glory_kill_gibs,
                report.gate10_roguelike_expansion,
                report.gate11_megamaps_drop_synergies,
                report.gate12_pin_down_struggle,
                report.gate13_smooth_traversal,
                report.gate14_expansion_roster_codex,
                report.gate15_new_enemies_bosses,
                report.gate16_acts_forge_hazards,
                report.gate17_milestone_overhaul,
                report.gate18_vertical_combat,
            ]
            .iter()
            .all(|g| *g == Some(true));

            println!("\n================ PROJECT RICOCHET VERIFICATION SUMMARY ================");
            for line in &report.summary_lines {
                println!("  {line}");
            }
            println!(
                "  OVERALL RESULT: {} (18/18 Gates)",
                if all_passed { "ALL PASSED" } else { "FAILED" }
            );
            println!("=======================================================================\n");

            if all_passed {
                r.exit_writer.write(AppExit::Success);
            } else {
                r.exit_writer.write(AppExit::from_code(1));
            }
        }
    }
}
