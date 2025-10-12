//! Development-only combat balance telemetry overlay (`F10` HUD / `F11` JSON dump) and
//! deterministic balance simulation & regression test suite (`--balance-sim` / `cargo test`).
//!
//! Completely omitted from non-dev release builds (`#[cfg(any(test, feature = "dev"))]`).

use crate::{
    balance::BalanceConfig,
    enemies::{BossHealth, Enemy, EnemyKind, WaveDirector},
    player::{Player, PlayerHealth},
    save::{MetaUpgradeId, PlayerRecords},
    state::{CharacterId, GameState, GauntletModId, RunStats},
    upgrades::{ActiveUpgrades, UpgradeId},
};
use bevy::prelude::*;
use serde::Serialize;

/// Live combat balance metrics tracked during dev playtesting.
#[derive(Resource, Default, Debug, Clone, Serialize)]
pub struct BalanceTelemetry {
    pub show_hud: bool,
    pub tracked_run_id: u32,
    pub tracked_wave: u32,
    pub wave_start_secs: f32,
    pub last_wave_duration_secs: f32,
    pub prev_player_hp: f32,
    pub prev_player_armor: f32,
    pub prev_kills: u32,
    pub prev_glory_kills: u32,
    pub prev_parries: u32,
    pub prev_boss_hp_sum: f32,
    pub boss_fight_active: bool,
    pub boss_fight_start_secs: f32,
    pub last_boss_ttk_secs: f32,
    pub wave_damage_taken: f32,
    pub wave_healing_gained: f32,
    pub total_damage_taken: f32,
    pub total_healing_gained: f32,
    pub total_boss_damage_dealt: f32,
    pub total_boss_fight_secs: f32,
    pub player_deaths: u32,
    pub ability_uses_signature: u32,
    pub ability_uses_dash: u32,
    pub prev_ability_cd: f32,
    pub prev_dash_charges: u8,
    pub wave_history: Vec<WaveTelemetrySample>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WaveTelemetrySample {
    pub wave: u32,
    pub duration_secs: f32,
    pub kills: u32,
    pub glory_kills: u32,
    pub damage_taken: f32,
    pub healing_gained: f32,
    pub threat_budget: f32,
}

#[derive(Component)]
struct BalanceHudRoot;

#[derive(Component)]
struct BalanceHudText;

#[cfg(feature = "dev")]
pub struct BalanceTelemetryPlugin;

#[cfg(feature = "dev")]
impl Plugin for BalanceTelemetryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BalanceTelemetry>()
            .add_systems(Startup, setup_balance_hud)
            .add_systems(
                Update,
                (
                    toggle_balance_hud_hotkeys,
                    record_balance_telemetry,
                    update_balance_hud_text,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnEnter(GameState::GameOver), record_player_death);
    }
}

/// Automated live-engine playtest harness (`--playtest-balance`) that runs the real Bevy + Avian3D
/// simulation with `ActionInput` combat AI across early, boss, mid-run elite, and Wave 20 endless
/// scenarios to measure real physics/AI combat balance (distinct from pure math simulations).
#[cfg(feature = "dev")]
pub struct BalancePlaytestPlugin {
    pub enabled: bool,
}

#[cfg(feature = "dev")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaytestStage {
    WaitMenu,
    Scenario1Start,
    Scenario1Run,
    Scenario2Start,
    Scenario2Run,
    Scenario3Start,
    Scenario3Run,
    Scenario4Start,
    Scenario4Run,
    Finish,
}

#[cfg(feature = "dev")]
#[derive(Debug, Clone, Serialize)]
pub struct LivePlaytestScenarioResult {
    pub name: String,
    pub wave: u32,
    pub duration_secs: f32,
    pub kills: u32,
    pub glory_kills: u32,
    pub parries: u32,
    pub damage_taken: f32,
    pub healing_gained: f32,
    pub final_hp: f32,
    pub max_hp: f32,
    pub final_armor: f32,
    pub boss_start_hp: f32,
    pub boss_end_hp: f32,
    pub boss_phases_reached: u8,
    pub boss_defeated: bool,
    pub player_died: bool,
    pub notes: String,
}

#[cfg(feature = "dev")]
#[derive(Resource)]
struct LivePlaytestRunner {
    stage: PlaytestStage,
    elapsed: f32,
    frames: u32,
    boss_start_hp: f32,
    boss_max_phase: u8,
    boss_died: bool,
    player_died_in_scenario: bool,
    results: Vec<LivePlaytestScenarioResult>,
}

#[cfg(feature = "dev")]
impl Default for LivePlaytestRunner {
    fn default() -> Self {
        Self {
            stage: PlaytestStage::WaitMenu,
            elapsed: 0.0,
            frames: 0,
            boss_start_hp: 0.0,
            boss_max_phase: 1,
            boss_died: false,
            player_died_in_scenario: false,
            results: Vec::new(),
        }
    }
}

#[cfg(feature = "dev")]
impl Plugin for BalancePlaytestPlugin {
    fn build(&self, app: &mut App) {
        if !self.enabled {
            return;
        }
        app.init_resource::<LivePlaytestRunner>()
            .add_systems(Update, drive_live_balance_playtest);
    }
}

#[cfg(feature = "dev")]
#[derive(bevy::ecs::system::SystemParam)]
struct PlaytestParams<'w> {
    time: Res<'w, Time>,
    state: Res<'w, State<GameState>>,
    next_state: ResMut<'w, NextState<GameState>>,
    runner: ResMut<'w, LivePlaytestRunner>,
    action: ResMut<'w, crate::player::ActionInput>,
    start_writer: MessageWriter<'w, crate::state::StartRunRequest>,
    select_char: ResMut<'w, crate::state::SelectedCharacter>,
    select_mod: ResMut<'w, crate::state::SelectedGauntletMod>,
    records: ResMut<'w, PlayerRecords>,
    upgrades: ResMut<'w, ActiveUpgrades>,
    director: ResMut<'w, WaveDirector>,
    stats: ResMut<'w, RunStats>,
    tel: Res<'w, BalanceTelemetry>,
    assets: Option<Res<'w, crate::assets::GameAssets>>,
    layout: Res<'w, crate::arena::ArenaLayout>,
}

#[cfg(feature = "dev")]
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn drive_live_balance_playtest(
    mut p: PlaytestParams,
    mut commands: Commands,
    mut player_q: Query<(&avian3d::prelude::Position, &mut Player, &mut PlayerHealth)>,
    enemy_q: Query<(Entity, &avian3d::prelude::Position, &Enemy, Option<&BossHealth>)>,
    mut exit: MessageWriter<bevy::app::AppExit>,
) {
    let dt = p.time.delta_secs().min(0.05);
    p.runner.elapsed += dt;
    p.runner.frames += 1;

    // Auto-pick first upgrade if level-up pauses the playtest
    if *p.state.get() == GameState::LevelUp {
        p.next_state.set(GameState::Playing);
        return;
    }

    if *p.state.get() == GameState::GameOver
        && matches!(
            p.runner.stage,
            PlaytestStage::Scenario1Run
                | PlaytestStage::Scenario2Run
                | PlaytestStage::Scenario3Run
                | PlaytestStage::Scenario4Run
        )
    {
        p.runner.player_died_in_scenario = true;
    }

    // Helper: simple aggressive DOOM-style AI pilot using real ActionInput
    let pilot_combat = |action: &mut crate::player::ActionInput,
                        p_pos: Vec3,
                        enemies: &[(Vec3, bool, bool, bool)],
                        elapsed: f32| {
        action.external_control = true;
        action.camera_shake_scale = 0.0;
        let mut best: Option<(Vec3, f32, bool, bool, bool)> = None;
        for &(ep, is_gk, is_parry, is_boss) in enemies {
            let d = p_pos.distance(ep);
            if best.map(|b| d < b.1).unwrap_or(true) {
                best = Some((ep, d, is_gk, is_parry, is_boss));
            }
        }
        if let Some((ep, dist, is_gk, is_parry, is_boss)) = best {
            let to = ep - p_pos;
            let yaw = (-to.x).atan2(-to.z);
            let horiz = Vec2::new(to.x, to.z).length().max(0.01);
            let pitch = (to.y / horiz).atan().clamp(-0.6, 0.5);
            action.target_yaw_pitch = Some(Vec2::new(yaw, pitch));
            let strafe = if ((elapsed * 1.4) as i32) % 2 == 0 {
                0.75
            } else {
                -0.75
            };
            action.move_axis = Vec2::new(strafe, if dist > 3.8 { 1.0 } else { 0.25 });
            let tick = (elapsed * 10.0) as u32;
            let realistic_parry_window = (tick % 7) < 3; // ~43% parry reaction rate (not 100% frame-1 bot)
            let strike_cadence = (tick % 4) == 0; // ~0.40s human-paced melee cadence
            if is_gk && dist <= 5.8 {
                action.finisher = true;
            } else if is_parry && dist <= 6.0 && realistic_parry_window {
                action.strike = true;
            } else if dist <= if is_boss { 6.0 } else { 4.8 } && strike_cadence {
                action.strike = true;
            } else if dist > 14.0 && ((elapsed * 2.0) as u32).is_multiple_of(3) {
                action.grapple = true;
            }
            if ((elapsed * 10.0) as u32).is_multiple_of(22) {
                action.dash = true;
            }
            if dist <= 10.5 && ((elapsed * 10.0) as u32).is_multiple_of(29) {
                action.signature = true;
            }
        } else {
            action.move_axis = Vec2::new(0.4, 0.6);
        }
    };

    let finish_stage = |runner: &mut LivePlaytestRunner, next: PlaytestStage| {
        runner.stage = next;
        runner.elapsed = 0.0;
        runner.frames = 0;
        runner.boss_start_hp = 0.0;
        runner.boss_max_phase = 1;
        runner.boss_died = false;
        runner.player_died_in_scenario = false;
    };

    match p.runner.stage {
        PlaytestStage::WaitMenu => {
            if *p.state.get() == GameState::MainMenu && p.assets.is_some() {
                finish_stage(&mut p.runner, PlaytestStage::Scenario1Start);
            }
        }
        PlaytestStage::Scenario1Start => {
            *p.records = make_profile_with_fraction(0.0);
            p.select_char.0 = CharacterId::Vanguard;
            p.select_mod.0 = GauntletModId::Standard;
            p.start_writer.write(crate::state::StartRunRequest {
                endless_continue: false,
            });
            finish_stage(&mut p.runner, PlaytestStage::Scenario1Run);
        }
        PlaytestStage::Scenario1Run => {
            if *p.state.get() == GameState::Playing && p.runner.frames > 10 {
                let enemies: Vec<(Vec3, bool, bool, bool)> = enemy_q
                    .iter()
                    .map(|(_, pos, e, _)| {
                        (
                            pos.0,
                            e.glory_ready_timer > 0.0,
                            e.is_parryable(),
                            e.kind.is_boss(),
                        )
                    })
                    .collect();
                if let Ok((p_pos, _, _)) = player_q.single() {
                    pilot_combat(&mut p.action, p_pos.0, &enemies, p.runner.elapsed);
                }
            }
            let done = p.runner.player_died_in_scenario
                || p.runner.elapsed >= 16.0
                || (p.stats.wave >= 2 && p.runner.elapsed >= 4.0);
            if done {
                let (hp, max_hp, armor) = player_q
                    .single()
                    .map(|(_, _, h)| (h.current, h.max, h.armor))
                    .unwrap_or((0.0, 120.0, 0.0));
                let res = LivePlaytestScenarioResult {
                    name: "Live S1: Early Wave 1-2 (Fresh Profile, Vanguard)".into(),
                    wave: p.stats.wave,
                    duration_secs: (p.runner.elapsed * 10.0).round() / 10.0,
                    kills: p.stats.kills,
                    glory_kills: p.stats.glory_kills,
                    parries: p.stats.parries,
                    damage_taken: (p.tel.total_damage_taken * 10.0).round() / 10.0,
                    healing_gained: (p.tel.total_healing_gained * 10.0).round() / 10.0,
                    final_hp: hp.round(),
                    max_hp: max_hp.round(),
                    final_armor: armor.round(),
                    boss_start_hp: 0.0,
                    boss_end_hp: 0.0,
                    boss_phases_reached: 0,
                    boss_defeated: false,
                    player_died: p.runner.player_died_in_scenario,
                    notes: "Real Avian3D physics + Wave 1 threat-budget squad".into(),
                };
                p.runner.results.push(res);
                finish_stage(&mut p.runner, PlaytestStage::Scenario2Start);
            }
        }
        PlaytestStage::Scenario2Start => {
            *p.records = make_profile_with_fraction(0.0);
            p.select_char.0 = CharacterId::Vanguard;
            p.select_mod.0 = GauntletModId::Standard;
            p.start_writer.write(crate::state::StartRunRequest {
                endless_continue: false,
            });
            finish_stage(&mut p.runner, PlaytestStage::Scenario2Run);
        }
        PlaytestStage::Scenario2Run => {
            if *p.state.get() == GameState::Playing && p.runner.frames == 8 {
                p.director.paused_spawning = true;
                p.director.remaining_to_spawn = 0;
                p.stats.wave = 4;
                p.upgrades.apply(UpgradeId::AegisCounter, None, None);
                p.upgrades.apply(UpgradeId::KineticCharge, None, None);
                if let Some(assets) = p.assets.as_deref() {
                    let bp = p.layout.pick_encounter_spawn_point("boss", Vec3::ZERO);
                    crate::enemies::spawn_enemy_with_options(
                        &mut commands,
                        assets,
                        EnemyKind::IronWarden,
                        false,
                        None,
                        1.0,
                        0.50,
                        bp,
                        p.stats.run_id,
                    );
                }
            }
            if *p.state.get() == GameState::Playing && p.runner.frames > 12 {
                let mut cur_boss_hp = 0.0f32;
                let mut boss_alive = false;
                for (_, _, _, b_opt) in &enemy_q {
                    if let Some(b) = b_opt {
                        if p.runner.boss_start_hp <= 0.0 {
                            p.runner.boss_start_hp = b.max;
                        }
                        p.runner.boss_max_phase = p.runner.boss_max_phase.max(b.phase);
                        if !b.dying && b.current > 0.0 {
                            boss_alive = true;
                            cur_boss_hp = b.current;
                        }
                    }
                }
                if p.runner.boss_start_hp > 0.0 && !boss_alive {
                    p.runner.boss_died = true;
                }
                let enemies: Vec<(Vec3, bool, bool, bool)> = enemy_q
                    .iter()
                    .map(|(_, pos, e, _)| {
                        (
                            pos.0,
                            e.glory_ready_timer > 0.0,
                            e.is_parryable(),
                            e.kind.is_boss(),
                        )
                    })
                    .collect();
                if let Ok((p_pos, _, _)) = player_q.single() {
                    pilot_combat(&mut p.action, p_pos.0, &enemies, p.runner.elapsed);
                }
                let done = p.runner.player_died_in_scenario
                    || p.runner.boss_died
                    || p.runner.elapsed >= 26.0;
                if done {
                    let (hp, max_hp, armor) = player_q
                        .single()
                        .map(|(_, _, h)| (h.current, h.max, h.armor))
                        .unwrap_or((0.0, 120.0, 0.0));
                    let res = LivePlaytestScenarioResult {
                        name: "Live S2: Act I Boss Iron Warden (Fresh, 2 upgrades)".into(),
                        wave: 4,
                        duration_secs: (p.runner.elapsed * 10.0).round() / 10.0,
                        kills: p.stats.kills,
                        glory_kills: p.stats.glory_kills,
                        parries: p.stats.parries,
                        damage_taken: (p.tel.total_damage_taken * 10.0).round() / 10.0,
                        healing_gained: (p.tel.total_healing_gained * 10.0).round() / 10.0,
                        final_hp: hp.round(),
                        max_hp: max_hp.round(),
                        final_armor: armor.round(),
                        boss_start_hp: p.runner.boss_start_hp.round(),
                        boss_end_hp: cur_boss_hp.round(),
                        boss_phases_reached: p.runner.boss_max_phase,
                        boss_defeated: p.runner.boss_died,
                        player_died: p.runner.player_died_in_scenario,
                        notes: "Live boss duel verifying durability, phases & non-3-hit survival".into(),
                    };
                    p.runner.results.push(res);
                    finish_stage(&mut p.runner, PlaytestStage::Scenario3Start);
                }
            }
        }
        PlaytestStage::Scenario3Start => {
            *p.records = make_profile_with_fraction(0.5);
            p.select_char.0 = CharacterId::Bastion;
            p.select_mod.0 = GauntletModId::Standard;
            p.start_writer.write(crate::state::StartRunRequest {
                endless_continue: false,
            });
            finish_stage(&mut p.runner, PlaytestStage::Scenario3Run);
        }
        PlaytestStage::Scenario3Run => {
            if *p.state.get() == GameState::Playing && p.runner.frames == 8 {
                p.director.configure_wave_for_mode(7, None);
                p.stats.wave = 7;
                if let Ok((_, mut pl, mut hp)) = player_q.single_mut() {
                    p.upgrades.apply(UpgradeId::MirrorPlating, Some(&mut pl), Some(&mut hp));
                    p.upgrades.apply(UpgradeId::AegisCounter, Some(&mut pl), Some(&mut hp));
                    p.upgrades.apply(UpgradeId::SuperElasticity, Some(&mut pl), Some(&mut hp));
                    p.upgrades.apply(UpgradeId::OverclockedThrusters, Some(&mut pl), Some(&mut hp));
                    p.upgrades.apply(UpgradeId::BloodSiphon, Some(&mut pl), Some(&mut hp));
                }
            }
            if *p.state.get() == GameState::Playing && p.runner.frames > 12 {
                let enemies: Vec<(Vec3, bool, bool, bool)> = enemy_q
                    .iter()
                    .map(|(_, pos, e, _)| {
                        (
                            pos.0,
                            e.glory_ready_timer > 0.0,
                            e.is_parryable(),
                            e.kind.is_boss(),
                        )
                    })
                    .collect();
                if let Ok((p_pos, _, _)) = player_q.single() {
                    pilot_combat(&mut p.action, p_pos.0, &enemies, p.runner.elapsed);
                }
            }
            if p.runner.player_died_in_scenario || p.runner.elapsed >= 16.0 {
                let (hp, max_hp, armor) = player_q
                    .single()
                    .map(|(_, _, h)| (h.current, h.max, h.armor))
                    .unwrap_or((0.0, 155.0, 0.0));
                let res = LivePlaytestScenarioResult {
                    name: "Live S3: Mid-Run Wave 7 Elites (Partial Armory, Bastion)".into(),
                    wave: 7,
                    duration_secs: (p.runner.elapsed * 10.0).round() / 10.0,
                    kills: p.stats.kills,
                    glory_kills: p.stats.glory_kills,
                    parries: p.stats.parries,
                    damage_taken: (p.tel.total_damage_taken * 10.0).round() / 10.0,
                    healing_gained: (p.tel.total_healing_gained * 10.0).round() / 10.0,
                    final_hp: hp.round(),
                    max_hp: max_hp.round(),
                    final_armor: armor.round(),
                    boss_start_hp: 0.0,
                    boss_end_hp: 0.0,
                    boss_phases_reached: 0,
                    boss_defeated: false,
                    player_died: p.runner.player_died_in_scenario,
                    notes: "Live mid-run wave with elites, plates, armor & healing DR".into(),
                };
                p.runner.results.push(res);
                finish_stage(&mut p.runner, PlaytestStage::Scenario4Start);
            }
        }
        PlaytestStage::Scenario4Start => {
            *p.records = make_profile_with_fraction(1.0);
            p.records.unlocked_characters = CharacterId::ALL.to_vec();
            p.records.unlocked_milestones = crate::save::CodexMilestoneId::ALL.to_vec();
            p.select_char.0 = CharacterId::Vulcan;
            p.select_mod.0 = GauntletModId::PilebunkerLances;
            p.start_writer.write(crate::state::StartRunRequest {
                endless_continue: false,
            });
            finish_stage(&mut p.runner, PlaytestStage::Scenario4Run);
        }
        PlaytestStage::Scenario4Run => {
            if *p.state.get() == GameState::Playing && p.runner.frames == 8 {
                p.stats.endless_mode = true;
                p.stats.act_loop = 1;
                p.stats.wave = 20;
                p.director.configure_wave_for_mode(20, None);
                if let Ok((_, mut pl, mut hp)) = player_q.single_mut() {
                    for id in [
                        UpgradeId::GlassCannon,
                        UpgradeId::TitanShackles,
                        UpgradeId::BerserkerEngine,
                        UpgradeId::RicochetAccelerator,
                        UpgradeId::SuperElasticity,
                        UpgradeId::KineticAftershock,
                        UpgradeId::PinballNova,
                        UpgradeId::AegisCounter,
                        UpgradeId::MirrorPlating,
                        UpgradeId::OverclockedThrusters,
                    ] {
                        p.upgrades.apply(id, Some(&mut pl), Some(&mut hp));
                    }
                }
            }
            if *p.state.get() == GameState::Playing && p.runner.frames > 14 {
                let mut cur_boss_hp = 0.0f32;
                let mut boss_alive = false;
                for (_, _, _, b_opt) in &enemy_q {
                    if let Some(b) = b_opt {
                        if p.runner.boss_start_hp <= 0.0 {
                            p.runner.boss_start_hp = b.max;
                        }
                        p.runner.boss_max_phase = p.runner.boss_max_phase.max(b.phase);
                        if !b.dying && b.current > 0.0 {
                            boss_alive = true;
                            cur_boss_hp = b.current;
                        }
                    }
                }
                if p.runner.boss_start_hp > 0.0 && !boss_alive {
                    p.runner.boss_died = true;
                }
                let enemies: Vec<(Vec3, bool, bool, bool)> = enemy_q
                    .iter()
                    .map(|(_, pos, e, _)| {
                        (
                            pos.0,
                            e.glory_ready_timer > 0.0,
                            e.is_parryable(),
                            e.kind.is_boss(),
                        )
                    })
                    .collect();
                if let Ok((p_pos, _, _)) = player_q.single() {
                    pilot_combat(&mut p.action, p_pos.0, &enemies, p.runner.elapsed);
                }
                if p.runner.player_died_in_scenario || p.runner.boss_died || p.runner.elapsed >= 18.0 {
                    let (hp, max_hp, armor) = player_q
                        .single()
                        .map(|(_, _, h)| (h.current, h.max, h.armor))
                        .unwrap_or((0.0, 120.0, 0.0));
                    let res = LivePlaytestScenarioResult {
                        name: "Live S4: Endless W20 Boss + Horde (Maxed + Extreme Vulcan)".into(),
                        wave: 20,
                        duration_secs: (p.runner.elapsed * 10.0).round() / 10.0,
                        kills: p.stats.kills,
                        glory_kills: p.stats.glory_kills,
                        parries: p.stats.parries,
                        damage_taken: (p.tel.total_damage_taken * 10.0).round() / 10.0,
                        healing_gained: (p.tel.total_healing_gained * 10.0).round() / 10.0,
                        final_hp: hp.round(),
                        max_hp: max_hp.round(),
                        final_armor: armor.round(),
                        boss_start_hp: p.runner.boss_start_hp.round(),
                        boss_end_hp: cur_boss_hp.round(),
                        boss_phases_reached: p.runner.boss_max_phase,
                        boss_defeated: p.runner.boss_died,
                        player_died: p.runner.player_died_in_scenario,
                        notes: "Extreme build vs Endless W20 Boss + scaled elite squad".into(),
                    };
                    p.runner.results.push(res);
                    finish_stage(&mut p.runner, PlaytestStage::Finish);
                }
            }
        }
        PlaytestStage::Finish => {
            p.action.external_control = false;
            println!("=== LIVE ENGINE PLAYTEST REPORT (ACTUAL BEVY + AVIAN3D GAMEPLAY) ===");
            for r in &p.runner.results {
                println!(
                    "  {:56} | {:4.1}s | Kills:{:2} GK:{:2} Parry:{:2} | DmgTaken:{:5.1} Heal:{:5.1} | HP:{:3.0}/{:3.0} +{:.0}A | Boss:{:.0}->{:.0} (P{}, dead={}) | Died:{}",
                    r.name,
                    r.duration_secs,
                    r.kills,
                    r.glory_kills,
                    r.parries,
                    r.damage_taken,
                    r.healing_gained,
                    r.final_hp,
                    r.max_hp,
                    r.final_armor,
                    r.boss_start_hp,
                    r.boss_end_hp,
                    r.boss_phases_reached,
                    r.boss_defeated,
                    r.player_died
                );
            }
            if let Ok(json) = serde_json::to_string_pretty(&p.runner.results) {
                let _ = std::fs::create_dir_all("dev_captures");
                let _ = std::fs::write("dev_captures/live_playtest_report.json", json);
            }
            exit.write(bevy::app::AppExit::Success);
        }
    }
}

#[cfg(feature = "dev")]
fn setup_balance_hud(mut commands: Commands) {
    commands
        .spawn((
            Name::new("DevBalanceHudRoot"),
            BalanceHudRoot,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                bottom: Val::Px(12.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.05, 0.84)),
            Visibility::Hidden,
            GlobalZIndex(905),
        ))
        .with_children(|p| {
            p.spawn((
                BalanceHudText,
                Text::new("BALANCE TELEMETRY [F10:TOGGLE F11:DUMP JSON]"),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.86, 0.45)),
            ));
        });
}

#[cfg(feature = "dev")]
fn toggle_balance_hud_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut tel: ResMut<BalanceTelemetry>,
    mut hud_q: Query<&mut Visibility, With<BalanceHudRoot>>,
) {
    if keys.just_pressed(KeyCode::F10) {
        tel.show_hud = !tel.show_hud;
        if let Ok(mut vis) = hud_q.single_mut() {
            *vis = if tel.show_hud {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
        info!("[BALANCE HUD] Visible: {}", tel.show_hud);
    }
    if keys.just_pressed(KeyCode::F11) {
        let _ = std::fs::create_dir_all("dev_captures");
        let path = "dev_captures/balance_telemetry.json";
        if let Ok(json) = serde_json::to_string_pretty(&*tel) {
            let _ = std::fs::write(path, json);
            info!("[BALANCE HUD] Exported telemetry snapshot -> {path}");
        }
    }
}

#[cfg(feature = "dev")]
fn record_player_death(mut tel: ResMut<BalanceTelemetry>) {
    tel.player_deaths = tel.player_deaths.saturating_add(1);
}

#[cfg(feature = "dev")]
#[allow(clippy::too_many_arguments)]
fn record_balance_telemetry(
    time: Res<Time>,
    stats: Res<RunStats>,
    director: Res<WaveDirector>,
    mut tel: ResMut<BalanceTelemetry>,
    player_q: Query<(&Player, &PlayerHealth)>,
    boss_q: Query<&BossHealth>,
) {
    let dt = time.delta_secs();
    let Ok((player, hp)) = player_q.single() else {
        return;
    };

    if tel.tracked_run_id != stats.run_id {
        let show = tel.show_hud;
        let deaths = tel.player_deaths;
        *tel = BalanceTelemetry {
            show_hud: show,
            tracked_run_id: stats.run_id,
            tracked_wave: stats.wave,
            wave_start_secs: stats.elapsed_secs,
            prev_player_hp: hp.current,
            prev_player_armor: hp.armor,
            prev_dash_charges: player.dash_charges,
            player_deaths: deaths,
            ..Default::default()
        };
    }

    // Track wave completion boundary
    if stats.wave != tel.tracked_wave {
        let dur = (stats.elapsed_secs - tel.wave_start_secs).max(0.0);
        tel.last_wave_duration_secs = dur;
        let sample = WaveTelemetrySample {
            wave: tel.tracked_wave,
            duration_secs: dur,
            kills: stats.kills.saturating_sub(tel.prev_kills),
            glory_kills: stats.glory_kills.saturating_sub(tel.prev_glory_kills),
            damage_taken: tel.wave_damage_taken,
            healing_gained: tel.wave_healing_gained,
            threat_budget: director.wave_threat_budget,
        };
        tel.wave_history.push(sample);
        tel.tracked_wave = stats.wave;
        tel.wave_start_secs = stats.elapsed_secs;
        tel.prev_kills = stats.kills;
        tel.prev_glory_kills = stats.glory_kills;
        tel.wave_damage_taken = 0.0;
        tel.wave_healing_gained = 0.0;
    }

    // Track HP/Armor damage taken & healing gained
    let prev_total = tel.prev_player_hp + tel.prev_player_armor;
    let cur_total = hp.current + hp.armor;
    if cur_total < prev_total - 0.1 {
        let loss = prev_total - cur_total;
        tel.wave_damage_taken += loss;
        tel.total_damage_taken += loss;
    }
    if hp.current > tel.prev_player_hp + 0.1 {
        let gain = hp.current - tel.prev_player_hp;
        tel.wave_healing_gained += gain;
        tel.total_healing_gained += gain;
    }
    tel.prev_player_hp = hp.current;
    tel.prev_player_armor = hp.armor;

    // Ability usage tracking
    if player.ability_cooldown > tel.prev_ability_cd + 0.5 {
        tel.ability_uses_signature = tel.ability_uses_signature.saturating_add(1);
    }
    tel.prev_ability_cd = player.ability_cooldown;
    if player.dash_charges < tel.prev_dash_charges {
        tel.ability_uses_dash = tel.ability_uses_dash.saturating_add(1);
    }
    tel.prev_dash_charges = player.dash_charges;
    tel.prev_parries = stats.parries;

    // Boss TTK & DPS tracking
    let boss_hp_sum: f32 = boss_q.iter().filter(|b| !b.dying).map(|b| b.current).sum();
    if boss_hp_sum > 0.0 {
        if !tel.boss_fight_active {
            tel.boss_fight_active = true;
            tel.boss_fight_start_secs = stats.elapsed_secs;
            tel.prev_boss_hp_sum = boss_hp_sum;
        } else {
            tel.total_boss_fight_secs += dt;
            if boss_hp_sum < tel.prev_boss_hp_sum {
                tel.total_boss_damage_dealt += tel.prev_boss_hp_sum - boss_hp_sum;
            }
            tel.prev_boss_hp_sum = boss_hp_sum;
        }
    } else if tel.boss_fight_active {
        tel.boss_fight_active = false;
        tel.last_boss_ttk_secs = (stats.elapsed_secs - tel.boss_fight_start_secs).max(0.0);
        tel.prev_boss_hp_sum = 0.0;
    }
}

#[cfg(feature = "dev")]
#[allow(clippy::too_many_arguments)]
fn update_balance_hud_text(
    tel: Res<BalanceTelemetry>,
    stats: Res<RunStats>,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    director: Res<WaveDirector>,
    cfg: Res<BalanceConfig>,
    player_q: Query<(&Player, &PlayerHealth)>,
    enemy_q: Query<&Enemy>,
    mut text_q: Query<&mut Text, With<BalanceHudText>>,
) {
    if !tel.show_hud {
        return;
    }
    let Ok(mut txt) = text_q.single_mut() else {
        return;
    };
    let (ehp, pwr, boss_m, dash_cd) = player_q
        .single()
        .map(|(p, hp)| {
            let dr = if p.fortify_timer > 0.0 {
                cfg.player.bastion_fortify_dr
            } else {
                0.0
            };
            let eff_hp = (hp.current + hp.armor) / (1.0 - dr).max(0.5);
            (
                eff_hp,
                upgrades.power_mult_for_char(p.character),
                upgrades.boss_damage_mult_full(p.character, p.gauntlet_mod, 0.0),
                p.dash_cooldown,
            )
        })
        .unwrap_or((0.0, 1.0, 1.0, 1.15));

    let boss_dps = if tel.total_boss_fight_secs > 0.5 {
        tel.total_boss_damage_dealt / tel.total_boss_fight_secs
    } else {
        0.0
    };
    let gk_pct = if stats.kills > 0 {
        (stats.glory_kills as f32 / stats.kills as f32) * 100.0
    } else {
        0.0
    };
    let avg_enemy_ttk = if stats.kills > 0 {
        stats.elapsed_secs / stats.kills as f32
    } else {
        0.0
    };
    let live_elites = enemy_q.iter().filter(|e| e.elite).count();
    let meta_adv = compute_meta_advantage_summary(&records).composite_advantage_pct;

    txt.0 = format!(
        "BALANCE TELEMETRY [F10:HUD F11:JSON]\n\
         W{} | Budget:{:.0}/{:.0} | Live:{} (Elites:{}) | WaveDmg:{:.2}x\n\
         EHP:{:.0} | Pwr:{:.2}x | BossMult:{:.2}x | DashCD:{:.2}s | MetaAdv:+{:.1}%\n\
         Wave DmgTaken:{:.0} | Heal:{:.0} | GK:{:.0}% | AvgTTK:{:.2}s\n\
         Boss DPS:{:.1} | LastBossTTK:{:.1}s | Q:{} Dash:{} Deaths:{}",
        stats.wave,
        director.wave_threat_budget - director.budget_remaining,
        director.wave_threat_budget,
        enemy_q.iter().count(),
        live_elites,
        cfg.wave_damage_mult(stats.wave),
        ehp,
        pwr,
        boss_m,
        dash_cd,
        meta_adv,
        tel.wave_damage_taken,
        tel.wave_healing_gained,
        gk_pct,
        avg_enemy_ttk,
        boss_dps,
        tel.last_boss_ttk_secs,
        tel.ability_uses_signature,
        tel.ability_uses_dash,
        tel.player_deaths,
    );
}

// ---------------------------------------------------------------------------
// DETERMINISTIC BALANCE SIMULATION & BEFORE/AFTER REPORTING
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct MetaAdvantageSummary {
    pub label: String,
    pub max_hp_vanguard: f32,
    pub second_wind_ehp_bonus: f32,
    pub ehp_advantage_pct: f32,
    pub overdrive_rate_advantage_pct: f32,
    pub relic_attunement_mult: f32,
    pub hazard_mastery_mult: f32,
    pub rerolls: u8,
    pub banishes: u8,
    pub card_slots: usize,
    pub composite_advantage_pct: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct BossSimResult {
    pub scenario: String,
    pub boss_name: String,
    pub boss_hp: f32,
    pub legacy_boss_hp: f32,
    pub legacy_hits_to_kill: u32,
    pub legacy_ttk_secs: f32,
    pub new_hits_to_kill: u32,
    pub new_ttk_secs: f32,
    pub new_boss_mult: f32,
    pub legacy_boss_mult: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct EndlessWaveSimRow {
    pub wave: u32,
    pub threat_budget: f32,
    pub active_cap: usize,
    pub enemy_dmg_mult: f32,
    pub enemy_speed_mult: f32,
    pub enemy_aggro_mult: f32,
    pub elite_chance_pct: f32,
    pub boss_hp_scaled: f32,
    pub expected_player_power: f32,
    pub threat_to_power_ratio: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct BalanceSimReport {
    pub meta_profiles_after: Vec<MetaAdvantageSummary>,
    pub legacy_maxed_ehp_advantage_pct: f32,
    pub legacy_maxed_composite_advantage_pct: f32,
    pub boss_scenarios: Vec<BossSimResult>,
    pub endless_curve: Vec<EndlessWaveSimRow>,
    pub healing_per_wave_legacy: f32,
    pub healing_per_wave_after: f32,
}

pub fn make_profile_with_fraction(fraction: f32) -> PlayerRecords {
    let mut r = PlayerRecords::default();
    for id in MetaUpgradeId::ALL {
        let target = ((id.max_rank() as f32) * fraction).round() as u8;
        r.meta_ranks[id as usize] = target.min(id.max_rank());
    }
    r.normalize();
    r
}

/// Computes the unconditional baseline combat advantage of a profile over a fresh profile.
pub fn compute_meta_advantage_summary(records: &PlayerRecords) -> MetaAdvantageSummary {
    let cfg = BalanceConfig::default();
    let fresh_hp = CharacterId::Vanguard.base_hp();
    let hp = fresh_hp + records.bonus_max_hp();
    let sw_bonus = if records.has_second_wind() {
        hp * cfg.meta.second_wind_hp_fraction + cfg.meta.second_wind_armor
    } else {
        0.0
    };
    let ehp = hp + sw_bonus * 0.50; // Second Wind triggers once per entire run, weighted as 0.5x per-wave EHP
    let ehp_adv = ((ehp / fresh_hp) - 1.0) * 100.0;

    let fresh_od = cfg.player.base_overdrive_kills as f32;
    let cur_od = records.overdrive_kills_required() as f32;
    let od_adv = ((fresh_od / cur_od) - 1.0) * 100.0;

    let hazard_m = records.hazard_mastery_mult();
    let relic_m = records.relic_attunement_mult();
    // Weighted unconditional combat advantage (EHP 50%, Overdrive cadence 25%, Hazard/Relic 25%)
    let composite = ehp_adv * 0.50 + od_adv * 0.25 + ((hazard_m - 1.0) * 100.0) * 0.125
        + ((relic_m - 1.0) * 100.0) * 0.125;

    let label = if records.total_meta_ranks() == 0 {
        "Fresh Profile".into()
    } else if records.total_meta_ranks() >= 40 {
        "Maxed Armory".into()
    } else {
        format!("Partial Armory ({} ranks)", records.total_meta_ranks())
    };

    MetaAdvantageSummary {
        label,
        max_hp_vanguard: hp,
        second_wind_ehp_bonus: sw_bonus,
        ehp_advantage_pct: (ehp_adv * 10.0).round() / 10.0,
        overdrive_rate_advantage_pct: (od_adv * 10.0).round() / 10.0,
        relic_attunement_mult: relic_m,
        hazard_mastery_mult: hazard_m,
        rerolls: records.starting_rerolls(),
        banishes: records.starting_banishes(),
        card_slots: records.draft_card_slots(),
        composite_advantage_pct: (composite * 10.0).round() / 10.0,
    }
}

/// Deterministic boss duel simulation comparing legacy (pre-overhaul) vs new balanced pipeline.
/// Models a realistic skilled combat rotation: melee strikes, parries, wall-slams, `[Q]` signatures,
/// and Weak-Point Ripostes / final lethal execution.
fn simulate_boss_scenario(
    scenario: &str,
    boss_kind: EnemyKind,
    wave: u32,
    character: CharacterId,
    gauntlet_mod: GauntletModId,
    upgrades: &ActiveUpgrades,
    legacy_relic_att: f32,
    legacy_boss_hp: f32,
) -> BossSimResult {
    let cfg = BalanceConfig::default();

    // --- LEGACY (PRE-OVERHAUL) SIMULATION ---
    let mut leg_pwr = 1.0f32;
    if upgrades.has(UpgradeId::GlassCannon) {
        leg_pwr *= 1.0 + 0.55 * legacy_relic_att;
    }
    if upgrades.has(UpgradeId::TitanShackles) {
        leg_pwr *= 1.0 + 0.80 * legacy_relic_att;
    }
    let mut leg_boss_m = leg_pwr;
    if upgrades.has(UpgradeId::BerserkerEngine) {
        leg_boss_m *= 1.40;
    }
    let leg_char_kb = match character {
        CharacterId::Colossus => 1.35,
        CharacterId::Vulcan => 1.25,
        CharacterId::Bastion => 1.15,
        _ => 1.0,
    };
    let leg_vulcan = if character == CharacterId::Vulcan { 1.35 } else { 1.0 };
    let leg_lance = if gauntlet_mod == GauntletModId::PilebunkerLances { 1.30 } else { 1.0 };
    let leg_total_mult = leg_boss_m * leg_char_kb * leg_vulcan * leg_lance;

    let mut leg_hp = legacy_boss_hp;
    let mut leg_stagger = 0.0f32;
    let mut leg_hits = 0u32;
    let mut leg_time = 0.0f32;
    // Rotation: Parry+WallSlam, Q Signature, Strike, Strike, repeat (1.5s average cadence)
    while leg_hp > 0.0 && leg_hits < 100 {
        let step = leg_hits % 4;
        leg_hits += 1;
        leg_time += 1.45;
        match step {
            0 => {
                // Parry + wall slam
                leg_hp -= 82.0 * leg_total_mult + 110.0 * leg_pwr;
                leg_stagger += 38.0 + 45.0;
            }
            1 => {
                // [Q] Signature (Vulcan previously dealt 105*mult + 3*62*pwr!)
                if character == CharacterId::Vulcan {
                    leg_hp -= 105.0 * leg_boss_m + 3.0 * 62.0 * leg_pwr;
                    leg_stagger += 36.0 + 3.0 * 26.0;
                } else {
                    leg_hp -= 65.0 * leg_pwr;
                    leg_stagger += 30.0;
                }
            }
            _ => {
                // Standard / staggered punch
                leg_hp -= 48.0 * leg_total_mult;
                leg_stagger += 12.0;
            }
        }
        // Legacy exploit: 100 stagger OR <=15% HP triggered instant lethal Glory Kill!
        if leg_stagger >= 100.0 || leg_hp <= legacy_boss_hp * 0.15 {
            leg_time += 1.1;
            break;
        }
    }

    // --- NEW (OVERHAULED) SIMULATION ---
    let boss_hp_mult = cfg.wave_boss_hp_mult(wave, (wave.saturating_sub(1)) / 12);
    let mut boss = BossHealth::for_kind_scaled(boss_kind, boss_hp_mult, 0.50);
    let new_boss_mult = upgrades.boss_damage_mult_full(character, gauntlet_mod, 0.0);
    let parry_boss_mult = upgrades.boss_damage_mult_full(
        character,
        gauntlet_mod,
        upgrades.aegis_boss_parry_bonus(),
    );
    let mut new_hits = 0u32;
    let mut new_time = 0.0f32;
    let mut q_cd = 0.0f32;
    let mut wall_cd = 0.0f32;
    let mut step_idx = 0u32;

    while boss.current > 0.0 && new_hits < 120 {
        let dt_action = 1.65f32; // Realistic action cadence with boss attacks, dodging & repositioning
        new_time += dt_action;
        q_cd = (q_cd - dt_action).max(0.0);
        wall_cd = (wall_cd - dt_action).max(0.0);
        boss.stagger_resist_timer = (boss.stagger_resist_timer - dt_action).max(0.0);
        boss.blast_damage_icd = (boss.blast_damage_icd - dt_action).max(0.0);
        boss.wall_slam_icd = (boss.wall_slam_icd - dt_action).max(0.0);

        if boss.is_lethal_executable() {
            boss.current = 0.0;
            new_time += 1.15;
            break;
        }

        // If weak-point exposed, execute a non-lethal Riposte Break!
        if boss.weakpoint_exposed_timer > 0.0 {
            let _ = boss.apply_riposte_break();
            new_hits += 1;
            new_time += 0.9;
            continue;
        }

        new_hits += 1;
        let phase_mod = step_idx % 5;
        step_idx += 1;

        match phase_mod {
            0 => {
                // Skilled Parry (+ wall slam if off ICD)
                let _ = boss.apply_damage(cfg.bosses.parry_base_dmg * parry_boss_mult);
                let _ = boss.add_stagger(cfg.bosses.parry_stagger);
                if wall_cd <= 0.0 {
                    wall_cd = cfg.bosses.wall_slam_icd_secs;
                    let _ = boss.apply_damage(
                        cfg.bosses.wall_slam_base_dmg
                            * upgrades.boss_damage_mult()
                            * upgrades.bounce_damage_mult(),
                    );
                    let _ = boss.add_stagger(cfg.bosses.wall_slam_stagger);
                }
            }
            2 if q_cd <= 0.0 => {
                // Signature [Q] (with boss blast ICD — no 3x Vulcan double-dip)
                q_cd = character
                    .ability_cooldown()
                    .max(cfg.player.min_ability_cooldown_secs);
                let sig_dmg = match character {
                    CharacterId::Vulcan => 68.0,
                    CharacterId::Colossus => 58.0,
                    CharacterId::Bastion => 48.0,
                    CharacterId::Reaper => 44.0,
                    CharacterId::Volt => 42.0,
                    CharacterId::Vanguard => 36.0,
                };
                let _ = boss.apply_damage(sig_dmg * new_boss_mult);
                let _ = boss.add_stagger(24.0);
            }
            3 => {
                // Meteor Slam / Barrel blast
                let _ = boss.apply_damage(cfg.bosses.meteor_slam_blast_dmg * upgrades.boss_damage_mult());
                let _ = boss.add_stagger(cfg.bosses.meteor_slam_stagger);
            }
            _ => {
                // Standard melee punch
                let _ = boss.apply_damage(cfg.bosses.punch_base_dmg * new_boss_mult);
                let _ = boss.add_stagger(cfg.bosses.punch_stagger);
            }
        }
    }

    BossSimResult {
        scenario: scenario.into(),
        boss_name: boss.name,
        boss_hp: boss.max,
        legacy_boss_hp,
        legacy_hits_to_kill: leg_hits,
        legacy_ttk_secs: (leg_time * 10.0).round() / 10.0,
        new_hits_to_kill: new_hits,
        new_ttk_secs: (new_time * 10.0).round() / 10.0,
        new_boss_mult: (new_boss_mult * 100.0).round() / 100.0,
        legacy_boss_mult: (leg_total_mult * 100.0).round() / 100.0,
    }
}

/// Runs the complete deterministic balance simulation across profiles, bosses, endless waves, and healing.
pub fn run_deterministic_balance_sim() -> BalanceSimReport {
    let cfg = BalanceConfig::default();

    let fresh = make_profile_with_fraction(0.0);
    let partial = make_profile_with_fraction(0.5);
    let maxed = make_profile_with_fraction(1.0);

    let meta_profiles_after = vec![
        compute_meta_advantage_summary(&fresh),
        compute_meta_advantage_summary(&partial),
        compute_meta_advantage_summary(&maxed),
    ];

    // Legacy maxed baseline reference: +50 HP + 45% SecondWind -> 246.5 EHP vs 120 (+105.4% EHP),
    // Overdrive 8->6 (+33.3%), Hazard +100%, RelicAttunement +60% -> ~+115% composite!
    let legacy_maxed_ehp_advantage_pct = 105.4;
    let legacy_maxed_composite_advantage_pct = 115.0;

    // 1. Fresh Act I build vs Iron Warden
    let fresh_up = ActiveUpgrades::default();
    let s1 = simulate_boss_scenario(
        "Fresh Act I (Vanguard, 0 upgrades)",
        EnemyKind::IronWarden,
        4,
        CharacterId::Vanguard,
        GauntletModId::Standard,
        &fresh_up,
        1.0,
        420.0,
    );

    // 2. Mid-Run Act II build vs Cryo Archon
    let mut mid_up = ActiveUpgrades::default();
    mid_up.relic_attunement_mult = partial.relic_attunement_mult();
    mid_up.apply(UpgradeId::SuperElasticity, None, None);
    mid_up.apply(UpgradeId::RicochetAccelerator, None, None);
    mid_up.apply(UpgradeId::AegisCounter, None, None);
    mid_up.apply(UpgradeId::KineticCharge, None, None);
    mid_up.apply(UpgradeId::SeismicTremor, None, None);
    let s2 = simulate_boss_scenario(
        "Mid-Run Act II (Colossus, 5 upgrades)",
        EnemyKind::CryoArchon,
        8,
        CharacterId::Colossus,
        GauntletModId::Standard,
        &mid_up,
        1.30,
        580.0,
    );

    // 3. Optimized Late-Run Act III build vs Apex Dreadnought
    let mut late_up = ActiveUpgrades::default();
    late_up.relic_attunement_mult = maxed.relic_attunement_mult();
    late_up.apply(UpgradeId::SuperElasticity, None, None);
    late_up.apply(UpgradeId::RicochetAccelerator, None, None);
    late_up.apply(UpgradeId::RicochetAccelerator, None, None);
    late_up.apply(UpgradeId::HyperRicochet, None, None);
    late_up.apply(UpgradeId::AegisCounter, None, None);
    late_up.apply(UpgradeId::AegisCounter, None, None);
    late_up.apply(UpgradeId::GlassCannon, None, None);
    let s3 = simulate_boss_scenario(
        "Optimized Late-Run Act III (Vanguard + GlassCannon)",
        EnemyKind::ApexColossus,
        12,
        CharacterId::Vanguard,
        GauntletModId::PilebunkerLances,
        &late_up,
        1.60,
        780.0,
    );

    // 4. Deliberately Extreme Abuse Build vs Endless Wave 20 Apex Dreadnought
    let mut ext_up = ActiveUpgrades::default();
    ext_up.relic_attunement_mult = maxed.relic_attunement_mult();
    ext_up.apply(UpgradeId::GlassCannon, None, None);
    ext_up.apply(UpgradeId::TitanShackles, None, None);
    ext_up.apply(UpgradeId::BerserkerEngine, None, None);
    ext_up.apply(UpgradeId::RicochetAccelerator, None, None);
    ext_up.apply(UpgradeId::RicochetAccelerator, None, None);
    ext_up.apply(UpgradeId::RicochetAccelerator, None, None);
    ext_up.apply(UpgradeId::AegisCounter, None, None);
    ext_up.apply(UpgradeId::AegisCounter, None, None);
    let s4 = simulate_boss_scenario(
        "Extreme Build (Vulcan + Lances + 3 Offense Relics)",
        EnemyKind::ApexColossus,
        20,
        CharacterId::Vulcan,
        GauntletModId::PilebunkerLances,
        &ext_up,
        1.60,
        780.0 * 1.25,
    );

    // Endless Wave Scaling Curve (Waves 1, 4, 8, 12, 16, 20, 24, 28, 30)
    let sample_waves = [1u32, 4, 8, 12, 16, 20, 24, 28, 30];
    let mut endless_curve = Vec::new();
    for &w in &sample_waves {
        let is_boss = w.is_multiple_of(4);
        let budget = cfg.wave_threat_budget(w, is_boss);
        let dmg_m = cfg.wave_damage_mult(w);
        let spd_m = cfg.wave_speed_mult(w);
        let agg_m = cfg.wave_aggro_mult(w);
        let elite_pct = cfg.wave_elite_chance(w) * 100.0;
        let boss_hp =
            (cfg.bosses.apex_colossus_hp * cfg.wave_boss_hp_mult(w, (w - 1) / 12)).round();
        // Representative player power progression (1.0 at W1 -> soft-capped ~2.35 at W30)
        let raw_player_power = 1.0 + ((w - 1) as f32) * 0.085;
        let expected_player_power = crate::balance::soft_cap_mult(
            raw_player_power,
            cfg.scaling.boss_damage_mult_knee,
            cfg.scaling.boss_damage_mult_cap,
        );
        let composite_threat = (budget / 16.0).powf(0.55) * dmg_m * (1.0 + elite_pct / 200.0);
        endless_curve.push(EndlessWaveSimRow {
            wave: w,
            threat_budget: (budget * 10.0).round() / 10.0,
            active_cap: cfg.wave_active_cap(w),
            enemy_dmg_mult: (dmg_m * 100.0).round() / 100.0,
            enemy_speed_mult: (spd_m * 100.0).round() / 100.0,
            enemy_aggro_mult: (agg_m * 100.0).round() / 100.0,
            elite_chance_pct: (elite_pct * 10.0).round() / 10.0,
            boss_hp_scaled: boss_hp,
            expected_player_power: (expected_player_power * 100.0).round() / 100.0,
            threat_to_power_ratio: ((composite_threat / expected_player_power) * 100.0).round()
                / 100.0,
        });
    }

    // Healing economy simulation for a 30-kill mid-game wave (4 Glory Kills, 22 chain shatters, 3 Brutes, 2 Parries, 4 CrimsonJuggernaut dashes)
    // Legacy: 4*30 (GK shards) + 22*14 (x3+ chain shards) + 3*18 (Brutes) + 4*16 (Juggernaut 2 enemies/dash) = 546 HP!
    let healing_per_wave_legacy = 4.0 * 30.0 + 22.0 * 14.0 + 3.0 * 18.0 + 4.0 * 16.0;
    // After: simulate PlayerHealth with combat healing DR across a 35s wave
    let mut sim_hp = PlayerHealth {
        current: 45.0,
        max: 136.0,
        ..Default::default()
    };
    let mut total_healed_after = 0.0f32;
    // 4 Glory Kills (2x8 HP each), 3 throttled heavy shatter drops (10 HP), 2 MirrorPlating parries (8 HP), 4 CrimsonJuggernaut dashes (4 HP)
    for event_idx in 0..13 {
        // Periodic chip damage so player isn't sitting at full HP
        sim_hp.current = (sim_hp.current - 12.0).max(20.0);
        // Decay recent heal pool by ~2.5s between events
        let decay = (sim_hp.max * cfg.healing.heal_dr_threshold_fraction)
            / cfg.healing.heal_dr_window_secs
            * 2.5;
        sim_hp.recent_heal_pool = (sim_hp.recent_heal_pool - decay).max(0.0);
        let gained = match event_idx % 4 {
            0 => sim_hp.heal_with_source(16.0, true),  // Glory Kill (2x8)
            1 => sim_hp.heal_with_source(10.0, false), // Throttled heavy shatter shard
            2 => sim_hp.heal_with_source(8.0, false),  // Mirror Plating parry
            _ => sim_hp.heal_with_source(4.0, false),  // Crimson Juggernaut dash (1/ICD)
        };
        total_healed_after += gained;
    }

    BalanceSimReport {
        meta_profiles_after,
        legacy_maxed_ehp_advantage_pct,
        legacy_maxed_composite_advantage_pct,
        boss_scenarios: vec![s1, s2, s3, s4],
        endless_curve,
        healing_per_wave_legacy,
        healing_per_wave_after: (total_healed_after * 10.0).round() / 10.0,
    }
}

pub fn print_balance_sim_report(report: &BalanceSimReport) {
    println!("=== PROJECT RICOCHET — DETERMINISTIC BALANCE SIMULATION REPORT ===");
    println!(
        "\n[1] PERMANENT ARMORY ADVANTAGE (Legacy Maxed: +{:.1}% EHP / +{:.1}% Composite)",
        report.legacy_maxed_ehp_advantage_pct, report.legacy_maxed_composite_advantage_pct
    );
    for p in &report.meta_profiles_after {
        println!(
            "  {:26} | HP:{:5.1} (+SW {:4.1}) | EHP:+{:4.1}% | OD:+{:4.1}% | Relic:{:.2}x | Haz:{:.2}x | Opt:{}/{}/{} | Composite:+{:4.1}%",
            p.label,
            p.max_hp_vanguard,
            p.second_wind_ehp_bonus,
            p.ehp_advantage_pct,
            p.overdrive_rate_advantage_pct,
            p.relic_attunement_mult,
            p.hazard_mastery_mult,
            p.rerolls,
            p.banishes,
            p.card_slots,
            p.composite_advantage_pct
        );
    }

    println!("\n[2] BOSS ENCOUNTER TTK & HITS-TO-KILL (BEFORE vs AFTER)");
    for b in &report.boss_scenarios {
        println!(
            "  {:52} | {:20} | BEFORE: {:4.0}HP {:2}hits {:4.1}s ({:.2}x) -> AFTER: {:4.0}HP {:2}hits {:4.1}s ({:.2}x)",
            b.scenario,
            b.boss_name,
            b.legacy_boss_hp,
            b.legacy_hits_to_kill,
            b.legacy_ttk_secs,
            b.legacy_boss_mult,
            b.boss_hp,
            b.new_hits_to_kill,
            b.new_ttk_secs,
            b.new_boss_mult
        );
    }

    println!("\n[3] ENDLESS PROGRESSION CURVE (Waves 1..=30)");
    for row in &report.endless_curve {
        println!(
            "  W{:02} | Budget:{:6.1} | Cap:{:2} | Dmg:{:.2}x | Spd:{:.2}x | Aggro:{:.2}x | Elite:{:4.1}% | BossHP:{:5.0} | PlrPwr:{:.2}x | Threat/Pwr:{:.2}",
            row.wave,
            row.threat_budget,
            row.active_cap,
            row.enemy_dmg_mult,
            row.enemy_speed_mult,
            row.enemy_aggro_mult,
            row.elite_chance_pct,
            row.boss_hp_scaled,
            row.expected_player_power,
            row.threat_to_power_ratio
        );
    }

    println!(
        "\n[4] WAVE HEALING ECONOMY (30-kill wave): BEFORE {:.1} HP -> AFTER {:.1} HP",
        report.healing_per_wave_legacy, report.healing_per_wave_after
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;

    #[test]
    fn test_permanent_meta_advantage_within_target_band() {
        let maxed = make_profile_with_fraction(1.0);
        let summary = compute_meta_advantage_summary(&maxed);
        assert!(
            summary.composite_advantage_pct >= 18.0 && summary.composite_advantage_pct <= 32.0,
            "Maxed permanent Armory unconditional advantage should be ~20-30%, got +{:.1}%",
            summary.composite_advantage_pct
        );
        assert!(
            summary.ehp_advantage_pct <= 35.0,
            "Maxed EHP advantage must not trivialize runs, got +{:.1}%",
            summary.ehp_advantage_pct
        );
    }

    #[test]
    fn test_boss_not_defeated_in_three_attacks_even_on_extreme_build() {
        let report = run_deterministic_balance_sim();
        print_balance_sim_report(&report);
        for b in &report.boss_scenarios {
            assert!(
                b.new_hits_to_kill >= 8,
                "Boss '{}' in '{}' died in only {} attacks (target >= 8)",
                b.boss_name,
                b.scenario,
                b.new_hits_to_kill
            );
            assert!(
                b.new_ttk_secs >= 15.0,
                "Boss '{}' in '{}' TTK was only {:.1}s (target >= 15s)",
                b.boss_name,
                b.scenario,
                b.new_ttk_secs
            );
        }
        // Extreme optimized build should still be noticeably faster than a fresh Act I build
        let fresh_mult = report.boss_scenarios[0].new_boss_mult;
        let extreme_mult = report.boss_scenarios[3].new_boss_mult;
        assert!(
            extreme_mult >= fresh_mult * 1.75 && extreme_mult <= 2.65,
            "Extreme build mult ({extreme_mult:.2}x) should feel dramatically stronger than fresh ({fresh_mult:.2}x) without exceeding 2.65x cap"
        );
    }

    #[test]
    fn test_boss_stagger_riposte_does_not_oneshot_above_threshold() {
        let mut boss = BossHealth::for_kind_scaled(EnemyKind::IronWarden, 1.0, 0.50);
        let initial_max = boss.stagger_max;
        let broken = boss.add_stagger(initial_max);
        assert!(broken);
        assert!(boss.weakpoint_exposed_timer > 0.0);
        assert!(
            boss.stagger_max > initial_max,
            "Stagger capacity must escalate after each break"
        );
        assert!(!boss.is_lethal_executable());
        let dealt = boss.apply_riposte_break();
        assert!(dealt > 0.0);
        assert!(
            boss.current > boss.max * 0.70,
            "Riposte at full HP should chunk ~14% HP, not kill boss (remaining: {:.1}/{:.1})",
            boss.current,
            boss.max
        );
        assert!(boss.stagger_resist_timer > 0.0);
    }

    #[test]
    fn test_endless_difficulty_monotonically_increases() {
        let report = run_deterministic_balance_sim();
        for pair in report.endless_curve.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            assert!(
                b.enemy_dmg_mult >= a.enemy_dmg_mult,
                "Wave {} dmg ({}) < Wave {} dmg ({})",
                b.wave,
                b.enemy_dmg_mult,
                a.wave,
                a.enemy_dmg_mult
            );
            assert!(
                b.boss_hp_scaled >= a.boss_hp_scaled,
                "Wave {} boss HP ({}) < Wave {} ({})",
                b.wave,
                b.boss_hp_scaled,
                a.wave,
                a.boss_hp_scaled
            );
        }
        let w12 = report.endless_curve.iter().find(|r| r.wave == 12).unwrap();
        let w30 = report.endless_curve.iter().find(|r| r.wave == 30).unwrap();
        assert!(
            w30.threat_to_power_ratio > w12.threat_to_power_ratio,
            "Endless W30 threat/power ratio ({}) must exceed W12 ({}) so late endless gets harder",
            w30.threat_to_power_ratio,
            w12.threat_to_power_ratio
        );
    }

    #[test]
    fn test_cooldown_floors_and_soft_caps_enforced() {
        let cfg = BalanceConfig::default();
        let mut player = Player::for_character(CharacterId::Volt, GauntletModId::Standard);
        let mut hp = PlayerHealth::default();
        let mut up = ActiveUpgrades::default();
        for _ in 0..4 {
            up.apply(UpgradeId::OverclockedThrusters, Some(&mut player), Some(&mut hp));
            up.apply(UpgradeId::MagneticTether, Some(&mut player), Some(&mut hp));
            up.apply(UpgradeId::SlipstreamBoost, Some(&mut player), Some(&mut hp));
            up.apply(UpgradeId::DominoMultiplier, Some(&mut player), Some(&mut hp));
        }
        up.apply(UpgradeId::KineticOverload, Some(&mut player), Some(&mut hp));
        up.apply(UpgradeId::GlassCannon, Some(&mut player), Some(&mut hp));
        up.apply(UpgradeId::TitanShackles, Some(&mut player), Some(&mut hp));
        up.apply(UpgradeId::BerserkerEngine, Some(&mut player), Some(&mut hp));
        up.apply(UpgradeId::FrictionlessAvalanche, Some(&mut player), Some(&mut hp));
        up.apply(UpgradeId::PhantomVelocity, Some(&mut player), Some(&mut hp));

        assert!(player.dash_cooldown >= cfg.player.min_dash_cooldown_secs);
        assert!(player.grapple_cd_mult >= cfg.player.min_grapple_cd_mult);
        assert!(player.ability_max_cooldown >= cfg.player.min_ability_cooldown_secs);
        assert!(up.move_speed_mult() <= cfg.player.max_move_speed_mult);
        assert!(up.domino_velocity_mult(20) <= cfg.scaling.max_domino_velocity_mult);
        assert!(up.power_mult_for_char(CharacterId::Colossus) <= cfg.scaling.power_mult_cap);
        assert!(
            up.boss_damage_mult_full(CharacterId::Vulcan, GauntletModId::PilebunkerLances, 0.5)
                <= cfg.scaling.boss_damage_mult_cap
        );
    }

    #[test]
    fn test_save_migration_preserves_progress_and_fairly_refunds_excess_ranks() {
        // Legacy v1 maxed save (balance_schema_version omitted -> defaults to 0)
        let legacy_json = r#"{
            "best_score": 185000,
            "max_chain": 16,
            "best_time_secs": 940.0,
            "total_kills": 2400,
            "runs_completed": 11,
            "best_style_rank": 6,
            "kinetic_cores": 500,
            "unlocked_characters": ["Reaper", "Volt", "Vulcan"],
            "meta_max_hp": 5,
            "meta_starting_rerolls": 4,
            "meta_core_gain": 5,
            "meta_glory_window": 4,
            "meta_ranks": [5, 4, 5, 4, 4, 1, 4, 5, 4, 1, 4, 2, 4, 3],
            "bosses_defeated": 18,
            "highest_overclock_unlocked": 7
        }"#;
        let mut records: PlayerRecords = serde_json::from_str(legacy_json).expect("valid v1 save");
        records.normalize();

        assert_eq!(records.balance_schema_version, crate::balance::BALANCE_SCHEMA_VERSION);
        assert_eq!(records.meta_rank(MetaUpgradeId::StartingReroll), 3);
        assert_eq!(records.meta_rank(MetaUpgradeId::StartingBanishes), 3);
        assert_eq!(records.meta_rank(MetaUpgradeId::MaxHp), 5);
        assert_eq!(records.best_score, 185_000);
        assert_eq!(records.highest_overclock_unlocked, 7);
        assert!(records.is_character_unlocked(CharacterId::Vulcan));

        let expected_refund = MetaUpgradeId::StartingReroll.legacy_v1_cost_for_rank(3)
            + MetaUpgradeId::StartingBanishes.legacy_v1_cost_for_rank(3);
        assert_eq!(records.last_migration_refund, expected_refund);
        assert_eq!(records.kinetic_cores, 500 + expected_refund);

        // Idempotency check: normalizing again must NOT refund twice
        records.normalize();
        assert_eq!(records.kinetic_cores, 500 + expected_refund);
    }

    #[test]
    fn test_armor_absorbs_partial_damage_and_healing_dr_throttles_spam() {
        let mut hp = PlayerHealth {
            current: 100.0,
            max: 120.0,
            ..Default::default()
        };
        hp.add_armor(20.0);
        assert!(hp.apply_damage(20.0, 0.0));
        // 65% of 20 = 13 absorbed by armor, 7 hits HP -> HP=93, Armor=7
        assert!((hp.armor - 7.0).abs() < 0.05);
        assert!((hp.current - 93.0).abs() < 0.05);

        // Spamming non-GK healing should trigger diminishing returns after threshold
        let mut hp2 = PlayerHealth {
            current: 10.0,
            max: 120.0,
            ..Default::default()
        };
        let first = hp2.heal_with_source(60.0, false);
        let second = hp2.heal_with_source(60.0, false);
        assert!(
            second < first,
            "Combat healing DR must reduce rapid repeated non-GK healing (first={first}, second={second})"
        );
    }
}
