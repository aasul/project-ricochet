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

