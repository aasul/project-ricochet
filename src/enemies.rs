use crate::{
    anim::{
        EnemyAnimController, HitReactionDir, locomotion_playback_speed, smooth_yaw_toward,
        yaw_from_quat,
    },
    arena::{
        ARENA_HALF_SIZE, ActiveWaveEvent, ArenaLayout, WaveEventKind, spawn_barrel_rain,
        spawn_cryo_mine,
    },
    assets::{BoundAnimationPlayer, GameAssets, RigAnimationBinding},
    audio::{PlaySfx, SfxKind},
    combat::{
        ActivePinStruggle, BlastSource, GloryKillKind, PinClipKind, RadialBlastMessage,
        StartPinDownRequest,
    },
    player::{CameraImpulse, Player, PlayerHealth},
    quests::{SpawnActSanctuaryRequest, SpawnLootboxRequest, SpawnRelicPedestalRequest},
    save::{PlayerRecords, UserSettings},
    showcase::ShowcaseState,
    state::{
        ArenaEntity, BiomeAct, ChallengeId, GameLayer, GameState, RunMutators, RunStats,
        SelectedOverclock, SimSet,
    },
    upgrades::{ActiveUpgrades, UpgradeId},
    vertical_enemies::{EnemyFullVisual, EnemyLodVisual, EnemyVerticalState},
    vfx::{ShockwaveStyle, SpawnShockwave, SpawnSparks},
};
use avian3d::prelude::*;
use bevy::{
    ecs::system::SystemParam, light::NotShadowCaster, prelude::*,
    world_serialization::WorldAssetRoot,
};
use std::{
    collections::{HashMap, HashSet},
    f32::consts::PI,
    time::Duration,
};

pub const MAX_ENEMY_SPEED: f32 = 76.0;
pub const MAX_ENEMY_ANGULAR_SPEED: f32 = 18.0;
pub const SPAWN_TELEGRAPH_SECS: f32 = 0.60;

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnemyKind {
    Swarmer,
    Brute,
    VolatileOrb,
    Stalker,
    Shieldbearer,
    Bombardier,
    SiphonWeaver,
    Splitter,
    Phaser,
    IronWarden,
    RicochetOverlord,
    CryoArchon,
    ApexColossus,
}

impl EnemyKind {
    pub fn is_boss(self) -> bool {
        matches!(
            self,
            Self::IronWarden | Self::RicochetOverlord | Self::CryoArchon | Self::ApexColossus
        )
    }

    pub fn is_hovering(self) -> bool {
        matches!(
            self,
            Self::VolatileOrb | Self::SiphonWeaver | Self::RicochetOverlord | Self::CryoArchon
        )
    }

    pub fn default_gravity_scale(self) -> f32 {
        match self {
            Self::VolatileOrb | Self::SiphonWeaver | Self::RicochetOverlord | Self::CryoArchon => {
                0.0
            }
            Self::IronWarden | Self::ApexColossus => 2.6,
            Self::Brute | Self::Shieldbearer | Self::Bombardier | Self::Splitter => 2.4,
            Self::Swarmer | Self::Stalker | Self::Phaser => 2.2,
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum EliteAffix {
    #[default]
    None,
    Vampiric,
    Splitter,
    Magnetic,
    Juggernaut,
    Volatile,
    PhaseBlink,
    Armored,
    Frenzied,
    Shielded,
    Regenerating,
    SupportAegis,
}

impl EliteAffix {
    #[allow(dead_code)]
    pub const ALL: [EliteAffix; 11] = [
        EliteAffix::Vampiric,
        EliteAffix::Splitter,
        EliteAffix::Magnetic,
        EliteAffix::Juggernaut,
        EliteAffix::Volatile,
        EliteAffix::PhaseBlink,
        EliteAffix::Armored,
        EliteAffix::Frenzied,
        EliteAffix::Shielded,
        EliteAffix::Regenerating,
        EliteAffix::SupportAegis,
    ];

    #[allow(dead_code)]
    pub fn random() -> Self {
        Self::ALL[fastrand::usize(0..Self::ALL.len())]
    }

    /// Selects a mechanically appropriate, non-redundant, fair elite modifier for the enemy kind
    /// and current wave progression (avoiding redundant or frustrating stacks like Shielded Shieldbearers).
    pub fn pick_for_kind(kind: EnemyKind, wave: u32) -> Self {
        let mut pool: Vec<EliteAffix> = vec![
            Self::Armored,
            Self::Frenzied,
            Self::Volatile,
            Self::Vampiric,
            Self::Magnetic,
        ];
        if wave >= 3 {
            pool.push(Self::Juggernaut);
            if kind != EnemyKind::Shieldbearer {
                pool.push(Self::Shielded);
            }
        }
        if wave >= 5 {
            if kind != EnemyKind::Splitter {
                pool.push(Self::Splitter);
            }
            if kind != EnemyKind::Phaser {
                pool.push(Self::PhaseBlink);
            }
            pool.push(Self::Regenerating);
            if !matches!(kind, EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver) {
                pool.push(Self::SupportAegis);
            }
        }
        pool[fastrand::usize(0..pool.len())]
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyAnimState {
    Idle,
    Move,
    Windup,
    AttackWindup,
    AttackStrike,
    AttackRecovery,
    Stagger,
    Flail,
    Critical,
    GloryReady,
    RagdollTumble,
    RagdollWallSplat,
    RagdollEntry,
    GloryKillVictim(GloryKillKind),
    StagedGloryKillVictim(u8),
    PinAction(PinClipKind),
    BossWindupSlam,
    BossWindupBarrage,
    BossPhaseTransition,
    BossIdlePhase2,
    BossDeath,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossAttackKind {
    None,
    Slam,
    Barrage,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct BossHealth {
    pub name: String,
    pub current: f32,
    pub max: f32,
    pub stagger: f32,
    pub stagger_max: f32,
    pub base_stagger_max: f32,
    pub stagger_breaks: u32,
    pub stagger_resist_timer: f32,
    pub weakpoint_exposed_timer: f32,
    pub blast_damage_icd: f32,
    pub wall_slam_icd: f32,
    pub phase: u8,
    pub p2_threshold: f32,
    pub phase_transition_timer: f32,
    pub escort_called_p3: bool,
    pub attack_kind: BossAttackKind,
    pub attack_timer: f32,
    pub barrage_shots: u8,
    pub barrage_shot_cd: f32,
    pub death_timer: f32,
    pub dying: bool,
    pub relic_dropped: bool,
}

impl BossHealth {
    pub fn for_kind_scaled(kind: EnemyKind, difficulty_mult: f32, p2_threshold: f32) -> Self {
        let cfg = crate::balance::BossBalance::default();
        let (name, base_hp) = match kind {
            EnemyKind::IronWarden => ("THE IRON WARDEN", cfg.iron_warden_hp),
            EnemyKind::CryoArchon => ("THE CRYO ARCHON", cfg.cryo_archon_hp),
            EnemyKind::ApexColossus => ("THE APEX DREADNOUGHT", cfg.apex_colossus_hp),
            _ => ("THE RICOCHET OVERLORD", cfg.ricochet_overlord_hp),
        };
        let max = (base_hp * difficulty_mult).round();
        Self {
            name: name.into(),
            current: max,
            max,
            stagger: 0.0,
            stagger_max: cfg.base_stagger_max,
            base_stagger_max: cfg.base_stagger_max,
            stagger_breaks: 0,
            stagger_resist_timer: 0.0,
            weakpoint_exposed_timer: 0.0,
            blast_damage_icd: 0.0,
            wall_slam_icd: 0.0,
            phase: 1,
            p2_threshold: p2_threshold.clamp(0.40, 0.70),
            phase_transition_timer: 0.0,
            escort_called_p3: false,
            attack_kind: BossAttackKind::None,
            attack_timer: 0.0,
            barrage_shots: 0,
            barrage_shot_cd: 0.0,
            death_timer: 0.0,
            dying: false,
            relic_dropped: false,
        }
    }

    /// True only when the Boss is below the lethal execution threshold (<= 18% HP).
    pub fn is_lethal_executable(&self) -> bool {
        let cfg = crate::balance::BossBalance::default();
        !self.dying && self.current > 0.0 && self.ratio() <= cfg.execute_hp_threshold
    }

    /// Applies damage to the boss (amplified during Weak-Point Expose).
    /// Returns `(entered_new_phase, entered_glory_threshold)`.
    pub fn apply_damage(&mut self, amount: f32) -> (bool, bool) {
        if self.dying || amount <= 0.0 {
            return (false, false);
        }
        let cfg = crate::balance::BossBalance::default();
        let eff_amount = if self.weakpoint_exposed_timer > 0.0 {
            amount * cfg.stagger_weakpoint_damage_mult
        } else {
            amount
        };
        let prev_ratio = self.current / self.max.max(1.0);
        self.current = (self.current - eff_amount).max(0.0);
        let new_ratio = self.current / self.max.max(1.0);

        let mut entered_phase = false;
        if self.phase == 1 && new_ratio <= self.p2_threshold && self.current > 0.0 {
            self.phase = 2;
            self.phase_transition_timer = 1.85;
            self.attack_kind = BossAttackKind::None;
            self.attack_timer = 0.0;
            self.barrage_shots = 0;
            entered_phase = true;
        } else if self.phase == 2 && new_ratio <= cfg.phase3_hp_threshold && self.current > 0.0 {
            self.phase = 3;
            self.phase_transition_timer = 1.15;
            self.attack_kind = BossAttackKind::None;
            self.attack_timer = 0.0;
            self.barrage_shots = 0;
            entered_phase = true;
        }
        let exec_thresh = cfg.execute_hp_threshold;
        let entered_glory = prev_ratio > exec_thresh && new_ratio <= exec_thresh && self.current > 0.0;
        if new_ratio <= exec_thresh && self.current > 0.0 {
            self.stagger = self.stagger_max;
        }
        (entered_phase, entered_glory)
    }

    /// Adds stagger buildup with post-stagger resistance and progressive break escalation so bosses
    /// cannot be permanently stun-locked or trivially one-shot from stagger alone.
    /// Returns `true` when the stagger threshold is newly broken.
    pub fn add_stagger(&mut self, amount: f32) -> bool {
        if self.dying || amount <= 0.0 || self.weakpoint_exposed_timer > 0.0 {
            return false;
        }
        let cfg = crate::balance::BossBalance::default();
        let eff = if self.stagger_resist_timer > 0.0 {
            amount * 0.50
        } else {
            amount
        };
        let was_full = self.stagger >= self.stagger_max;
        self.stagger = (self.stagger + eff).clamp(0.0, self.stagger_max);
        let newly_broken = !was_full && self.stagger >= self.stagger_max;
        if newly_broken && !self.is_lethal_executable() {
            self.weakpoint_exposed_timer = cfg.stagger_expose_secs;
            self.stagger_breaks = self.stagger_breaks.saturating_add(1);
            let esc = (1.0 + (self.stagger_breaks as f32) * cfg.stagger_escalation_per_break)
                .min(cfg.max_stagger_escalation_mult);
            self.stagger_max = (self.base_stagger_max * esc).round();
        }
        newly_broken
    }

    /// Resolves a non-lethal Riposte Weak-Point Break when the player presses `[E]/[F]` on a
    /// staggered boss above the lethal execute threshold. Returns damage dealt.
    pub fn apply_riposte_break(&mut self) -> f32 {
        let cfg = crate::balance::BossBalance::default();
        let dmg = (self.max * cfg.riposte_hp_fraction).round();
        self.weakpoint_exposed_timer = 0.0;
        self.stagger = 0.0;
        self.stagger_resist_timer = cfg.post_stagger_resist_secs;
        // Never kill from a riposte above threshold; leave at least 1 HP so lethal execution finishes it.
        let before = self.current;
        let _ = self.apply_damage(dmg);
        if self.current <= 0.0 && before > self.max * cfg.execute_hp_threshold {
            self.current = (self.max * 0.12).max(1.0);
        }
        (before - self.current).max(0.0)
    }

    pub fn ratio(&self) -> f32 {
        (self.current / self.max.max(1.0)).clamp(0.0, 1.0)
    }

    pub fn stagger_ratio(&self) -> f32 {
        (self.stagger / self.stagger_max.max(1.0)).clamp(0.0, 1.0)
    }
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub symbiote: Option<Entity>,
    pub reanimated: bool,
    pub elite: bool,
    pub affix: EliteAffix,
    pub blink_cooldown: f32,
    pub launched: bool,
    pub launched_by_overdrive: bool,
    pub launched_timer: f32,
    pub airborne_launch_timer: f32,
    pub airborne_dunked: bool,
    pub parried: bool,
    pub launch_grace: f32,
    pub bounces_remaining: u8,
    pub bounces_taken: u8,
    pub bounce_cooldown: f32,
    pub chain_depth: u32,
    pub prev_velocity: Vec3,
    pub stagger_timer: f32,
    pub glory_ready_timer: f32,
    pub being_glory_killed: bool,
    pub pinning_player: bool,
    pub wall_splat_timer: f32,
    pub pending_wall_shatter: f32,
    pub pending_wall_vel: Vec3,
    pub attack_cooldown: f32,
    pub windup_timer: f32,
    pub attack_strike_timer: f32,
    pub charge_timer: f32,
    pub charge_dir: Vec3,
    pub flank_sign: f32,
    pub lunge_windup_timer: f32,
    pub lunge_timer: f32,
    pub lunge_dir: Vec3,
    pub critical_fuse: f32,
    pub shield_intact: bool,
    pub shield_hp: f32,
    pub siphon_buff_timer: f32,
    /// Kinetic Armor Plates on heavies & elites (cracked by wall slams; bypassed by Glory Kills, Parries, Overdrive, Dunks).
    pub armor_plates: u8,
    pub max_armor_plates: u8,
    /// Timer for `EliteAffix::Regenerating` plate recovery when unpressured.
    pub plate_regen_timer: f32,
    /// Brief stagger immunity after recovering from stagger/glory-ready on heavy/elite units.
    pub stagger_immunity_timer: f32,
    /// Cooldown for `EliteAffix::SupportAegis` protective pulse.
    pub support_pulse_timer: f32,
    pub anim_state: EnemyAnimState,
    pub stuck_timer: f32,
    pub far_straggler_timer: f32,
    pub last_progress_pos: Vec3,
    pub score_value: u64,
    pub xp_value: u32,
    /// Cached direct child entity handles to avoid per-tick `Children` traversal in AI loop.
    pub telegraph_entity: Option<Entity>,
    pub glory_aura_entity: Option<Entity>,
}

impl Enemy {
    fn for_spawn(
        kind: EnemyKind,
        elite: bool,
        affix: EliteAffix,
        max_armor_plates: u8,
        has_initial_shield: bool,
        position: Vec3,
        (score_value, xp_value): (u64, u32),
    ) -> Self {
        Self {
            kind,
            symbiote: None,
            reanimated: false,
            elite,
            affix,
            blink_cooldown: if kind == EnemyKind::Phaser || affix == EliteAffix::PhaseBlink
            {
                2.2
            } else {
                0.0
            },
            launched: false,
            launched_by_overdrive: false,
            launched_timer: 0.0,
            airborne_launch_timer: 0.0,
            airborne_dunked: false,
            parried: false,
            launch_grace: 0.0,
            bounces_remaining: 0,
            bounces_taken: 0,
            bounce_cooldown: 0.0,
            chain_depth: 0,
            prev_velocity: Vec3::ZERO,
            stagger_timer: 0.0,
            glory_ready_timer: 0.0,
            being_glory_killed: false,
            pinning_player: false,
            wall_splat_timer: 0.0,
            pending_wall_shatter: 0.0,
            pending_wall_vel: Vec3::ZERO,
            attack_cooldown: if kind.is_boss() { 1.4 } else { 0.65 },
            windup_timer: 0.0,
            attack_strike_timer: 0.0,
            charge_timer: 0.0,
            charge_dir: Vec3::NEG_Z,
            flank_sign: if fastrand::bool() { 1.0 } else { -1.0 },
            lunge_windup_timer: 0.0,
            lunge_timer: 0.0,
            lunge_dir: Vec3::NEG_Z,
            critical_fuse: 0.0,
            shield_intact: has_initial_shield,
            shield_hp: if has_initial_shield { 2.0 } else { 0.0 },
            siphon_buff_timer: 0.0,
            armor_plates: max_armor_plates,
            max_armor_plates,
            plate_regen_timer: 0.0,
            stagger_immunity_timer: 0.0,
            support_pulse_timer: if affix == EliteAffix::SupportAegis { 2.5 } else { 0.0 },
            anim_state: EnemyAnimState::Move,
            stuck_timer: 0.0,
            far_straggler_timer: 0.0,
            last_progress_pos: position,
            score_value,
            xp_value,
            telegraph_entity: None,
            glory_aura_entity: None,
        }
    }

    pub(crate) fn reanimated(kind: EnemyKind, position: Vec3, bounty: (u64, u32)) -> Self {
        Self {
            reanimated: true,
            ..Self::for_spawn(kind, false, EliteAffix::None, 0, false, position, bounty)
        }
    }

    pub fn is_parryable(&self) -> bool {
        if self.being_glory_killed || self.pinning_player || self.glory_ready_timer > 0.0 {
            return false;
        }
        match self.kind {
            EnemyKind::Swarmer => self.lunge_timer > 0.0 || self.lunge_windup_timer > 0.0,
            EnemyKind::Brute => {
                self.charge_timer > 0.0 || (self.windup_timer > 0.0 && self.windup_timer <= 0.34)
            }
            EnemyKind::VolatileOrb => self.critical_fuse > 0.0,
            EnemyKind::Stalker => self.lunge_timer > 0.0 || self.lunge_windup_timer > 0.0,
            EnemyKind::Shieldbearer => self.windup_timer > 0.0 || self.attack_strike_timer > 0.0,
            EnemyKind::Bombardier => self.windup_timer > 0.0 && self.windup_timer <= 0.45,
            EnemyKind::SiphonWeaver => false,
            EnemyKind::Splitter | EnemyKind::Phaser => {
                self.windup_timer > 0.0 || self.attack_strike_timer > 0.0
            }
            EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => self.windup_timer > 0.0 && self.windup_timer <= 0.48,
        }
    }

    pub fn is_glory_executable(&self, dist_to_player: f32) -> bool {
        if self.being_glory_killed || self.pinning_player || self.pending_wall_shatter > 0.0 {
            return false;
        }
        if self.glory_ready_timer > 0.0 {
            return true;
        }
        self.kind == EnemyKind::VolatileOrb && self.critical_fuse > 0.0 && dist_to_player <= 4.5
    }

    /// Enters Glory-Ready stagger state. Returns `true` if newly staggered (to trigger audio cue once).
    pub fn enter_glory_ready(&mut self, duration: f32) -> bool {
        if self.being_glory_killed || self.pinning_player || self.pending_wall_shatter > 0.0 {
            return false;
        }
        if !self.kind.is_boss() && self.stagger_immunity_timer > 0.0 && self.glory_ready_timer <= 0.0
        {
            return false;
        }
        let was_ready = self.glory_ready_timer > 0.0;
        self.glory_ready_timer = self.glory_ready_timer.max(duration);
        self.windup_timer = 0.0;
        self.attack_strike_timer = 0.0;
        self.charge_timer = 0.0;
        self.lunge_windup_timer = 0.0;
        self.lunge_timer = 0.0;
        !was_ready
    }
}

#[derive(Component)]
pub struct BruteTelegraphRing;

#[derive(Component)]
pub struct GloryReadyAura {
    pub base_scale: f32,
}

#[derive(Component)]
pub struct MortarShell {
    pub velocity: Vec3,
    pub reflected: bool,
    pub lifetime: f32,
    pub damage: f32,
    pub blast_radius: f32,
    pub telegraph_entity: Option<Entity>,
}

#[derive(Component)]
pub struct MortarTelegraphRing {
    pub shell: Entity,
    pub max_radius: f32,
    pub timer: f32,
}

#[derive(Component)]
pub struct SiphonTetherBeam {
    pub weaver: Entity,
}

/// 0.6s glowing ground portal ring that telegraphs enemy materialization cleanly.
#[derive(Component)]
pub struct SpawnTelegraph {
    pub kind: EnemyKind,
    pub elite: bool,
    pub ground_pos: Vec3,
    pub timer: f32,
    pub max_timer: f32,
    pub run_id: u32,
}

#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct WaveDirector {
    pub wave: u32,
    pub total_waves: u32,
    pub remaining_to_spawn: u32,
    pub wave_threat_budget: f32,
    pub budget_remaining: f32,
    pub encounter_archetype: u8,
    pub wave_fodder_spawned: u32,
    pub wave_total_spawned: u32,
    pub spawn_timer: f32,
    pub intermission_timer: f32,
    pub active_cap: usize,
    pub banner_timer: f32,
    pub boss_spawned_this_wave: bool,
    pub paused_spawning: bool,
    pub awaiting_act_portal: bool,
}

impl Default for WaveDirector {
    fn default() -> Self {
        let cfg = crate::balance::BalanceConfig::default();
        let budget = cfg.wave_threat_budget(1, false);
        Self {
            wave: 1,
            total_waves: if cfg!(feature = "public_slice") {
                4
            } else {
                12
            },
            remaining_to_spawn: 12,
            wave_threat_budget: budget,
            budget_remaining: budget,
            encounter_archetype: 0,
            wave_fodder_spawned: 0,
            wave_total_spawned: 0,
            spawn_timer: 0.4,
            intermission_timer: 0.0,
            active_cap: cfg.wave_active_cap(1),
            banner_timer: 2.6,
            boss_spawned_this_wave: false,
            paused_spawning: false,
            awaiting_act_portal: false,
        }
    }
}

impl WaveDirector {
    pub fn reset_for_challenge(&mut self, challenge: Option<ChallengeId>) {
        *self = Self::default();
        if challenge == Some(ChallengeId::BossRush) {
            self.total_waves = 4;
            self.configure_wave_for_mode(1, Some(ChallengeId::BossRush));
        } else {
            self.configure_wave_for_mode(1, challenge);
        }
    }

    pub fn threat_cost(kind: EnemyKind, elite: bool) -> f32 {
        let cfg = crate::balance::BalanceConfig::default();
        let base = match kind {
            EnemyKind::Swarmer => cfg.director.cost_swarmer,
            EnemyKind::VolatileOrb => cfg.director.cost_volatile_orb,
            EnemyKind::Stalker => cfg.director.cost_stalker,
            EnemyKind::Splitter => cfg.director.cost_splitter,
            EnemyKind::Shieldbearer => cfg.director.cost_shieldbearer,
            EnemyKind::Bombardier => cfg.director.cost_bombardier,
            EnemyKind::Phaser => cfg.director.cost_phaser,
            EnemyKind::SiphonWeaver => cfg.director.cost_siphon_weaver,
            EnemyKind::Brute => cfg.director.cost_brute,
            EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => 20.0,
        };
        if elite && !kind.is_boss() {
            base * cfg.elites.elite_threat_cost_mult
        } else {
            base
        }
    }

    pub fn is_fodder(kind: EnemyKind) -> bool {
        matches!(
            kind,
            EnemyKind::Swarmer | EnemyKind::Stalker | EnemyKind::VolatileOrb
        )
    }

    pub fn configure_wave_for_mode(&mut self, wave: u32, challenge: Option<ChallengeId>) {
        let cfg = crate::balance::BalanceConfig::default();
        self.wave = wave;
        self.awaiting_act_portal = false;
        self.wave_fodder_spawned = 0;
        self.wave_total_spawned = 0;
        self.encounter_archetype = ((wave.wrapping_mul(5).wrapping_add(1)) % 6) as u8;
        if challenge == Some(ChallengeId::BossRush) {
            let count = 6 + wave * 2;
            self.remaining_to_spawn = count;
            self.wave_threat_budget = (count as f32) * 2.2;
            self.budget_remaining = self.wave_threat_budget;
            self.active_cap = 26;
            self.spawn_timer = 0.5;
            self.intermission_timer = 0.0;
            self.banner_timer = 3.0;
            self.boss_spawned_this_wave = false;
            return;
        }
        let boss_wave = self.is_boss_wave(challenge);
        let budget = cfg.wave_threat_budget(wave, boss_wave);
        self.wave_threat_budget = budget;
        self.budget_remaining = budget;
        // Estimated headcount displayed in HUD; decremented as budget is spent so remaining_to_spawn reaches 0 cleanly
        let avg_cost = (1.35 + (wave.min(20) as f32) * 0.095).min(3.4);
        self.remaining_to_spawn = (budget / avg_cost).round().max(8.0) as u32;
        self.active_cap = cfg.wave_active_cap(wave);
        self.spawn_timer = if wave >= 8 { 0.25 } else { 0.42 };
        self.intermission_timer = 0.0;
        self.banner_timer = 2.8;
        self.boss_spawned_this_wave = false;
    }

    pub fn is_boss_wave(&self, challenge: Option<ChallengeId>) -> bool {
        if challenge == Some(ChallengeId::BossRush) {
            self.wave >= 1
        } else {
            self.wave > 0 && self.wave.is_multiple_of(4)
        }
    }

    pub fn boss_kind_for_wave(&self, act: BiomeAct, act_loop: u32, challenge: Option<ChallengeId>) -> EnemyKind {
        if challenge == Some(ChallengeId::BossRush) {
            return match self.wave {
                1 => EnemyKind::IronWarden,
                2 => EnemyKind::CryoArchon,
                3 => EnemyKind::RicochetOverlord,
                _ => EnemyKind::ApexColossus,
            };
        }
        match act {
            BiomeAct::Act1Foundry => EnemyKind::IronWarden,
            BiomeAct::Act2CryoVault => EnemyKind::CryoArchon,
            BiomeAct::Act3ReactorCore => {
                if act_loop % 2 == 1 {
                    EnemyKind::RicochetOverlord
                } else {
                    EnemyKind::ApexColossus
                }
            }
        }
    }

    fn spawn_interval(&self, rate_mult: f32, endless_mode: bool) -> f32 {
        let floor = if self.wave >= 10 || endless_mode {
            0.10
        } else {
            0.14
        };
        let base = (0.78 - (self.wave as f32) * 0.062).clamp(floor, 0.78);
        (base / rate_mult).clamp(floor, 0.85)
    }

    fn pick_enemy_kind(
        &self,
        act: BiomeAct,
        endless_mode: bool,
        elite_hunt: bool,
        volatile_swarm: bool,
        extra_elite_chance: f32,
    ) -> (EnemyKind, bool) {
        let cfg = crate::balance::BalanceConfig::default();
        let roll = fastrand::u32(0..100);
        let base_elite_chance = cfg.wave_elite_chance(self.wave)
            + extra_elite_chance * 0.55
            + if elite_hunt { 0.18 } else { 0.0 };
        let capped_elite_chance = base_elite_chance.min(cfg.endless.max_elite_chance);
        let want_elite = self.wave >= 2 && fastrand::f32() < capped_elite_chance;

        // Guarantee minimum fodder fraction so players always have Glory Kill & ricochet fuel
        let fodder_ratio = if self.wave_total_spawned > 0 {
            self.wave_fodder_spawned as f32 / self.wave_total_spawned as f32
        } else {
            1.0
        };
        if self.wave_total_spawned >= 3 && fodder_ratio < cfg.director.min_fodder_fraction {
            let fodder = if roll < 50 {
                EnemyKind::Swarmer
            } else if roll < 80 {
                EnemyKind::Stalker
            } else {
                EnemyKind::VolatileOrb
            };
            return (fodder, want_elite && roll < 25);
        }

        if volatile_swarm && roll < 24 {
            return (EnemyKind::VolatileOrb, want_elite && roll < 10);
        }

        // Wave 10+ / Endless: tactical encounter archetypes combining complementary roles
        if self.wave >= 10 || endless_mode {
            let kind = match self.encounter_archetype {
                // 0: Phalanx & Artillery (Shieldbearers screening Bombardiers + Swarmers)
                0 => match roll {
                    0..=21 => EnemyKind::Shieldbearer,
                    22..=41 => EnemyKind::Bombardier,
                    42..=57 => EnemyKind::Brute,
                    58..=73 => EnemyKind::Stalker,
                    74..=87 => EnemyKind::Swarmer,
                    _ => EnemyKind::SiphonWeaver,
                },
                // 1: Assassin Flanking (Phasers + Stalkers + Volatile Orbs)
                1 => match roll {
                    0..=26 => EnemyKind::Phaser,
                    27..=50 => EnemyKind::Stalker,
                    51..=66 => EnemyKind::VolatileOrb,
                    67..=80 => EnemyKind::Splitter,
                    81..=91 => EnemyKind::Swarmer,
                    _ => EnemyKind::SiphonWeaver,
                },
                // 2: Siphon Vanguard (Siphon Weavers buffing Brutes & Splitters)
                2 => match roll {
                    0..=19 => EnemyKind::SiphonWeaver,
                    20..=39 => EnemyKind::Brute,
                    40..=59 => EnemyKind::Splitter,
                    60..=75 => EnemyKind::Shieldbearer,
                    76..=89 => EnemyKind::Swarmer,
                    _ => EnemyKind::Stalker,
                },
                // 3: Volatile Demolition (Orbs + Bombardiers + Splitters)
                3 => match roll {
                    0..=25 => EnemyKind::VolatileOrb,
                    26..=45 => EnemyKind::Bombardier,
                    46..=65 => EnemyKind::Splitter,
                    66..=81 => EnemyKind::Stalker,
                    82..=92 => EnemyKind::Swarmer,
                    _ => EnemyKind::Brute,
                },
                // 4: Heavy Siege (Brutes + Shieldbearers + Phasers + Bombardiers)
                4 => match roll {
                    0..=22 => EnemyKind::Brute,
                    23..=42 => EnemyKind::Shieldbearer,
                    43..=58 => EnemyKind::Phaser,
                    59..=74 => EnemyKind::Bombardier,
                    75..=88 => EnemyKind::Swarmer,
                    _ => EnemyKind::SiphonWeaver,
                },
                // 5: Combined Arms Skirmish
                _ => match roll {
                    0..=16 => EnemyKind::Phaser,
                    17..=32 => EnemyKind::Splitter,
                    33..=48 => EnemyKind::Stalker,
                    49..=62 => EnemyKind::VolatileOrb,
                    63..=74 => EnemyKind::Brute,
                    75..=84 => EnemyKind::SiphonWeaver,
                    85..=92 => EnemyKind::Shieldbearer,
                    _ => EnemyKind::Bombardier,
                },
            };
            let elite = want_elite && !matches!(kind, EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver);
            return (kind, elite);
        }
        match act {
            BiomeAct::Act1Foundry => match self.wave % 4 {
                1 => (
                    if roll < 18 {
                        EnemyKind::Stalker
                    } else {
                        EnemyKind::Swarmer
                    },
                    false,
                ),
                2 => {
                    if roll < 18 {
                        (EnemyKind::VolatileOrb, false)
                    } else if roll < 42 {
                        (EnemyKind::Stalker, want_elite)
                    } else if roll < 54 {
                        (EnemyKind::Splitter, want_elite)
                    } else {
                        (EnemyKind::Swarmer, false)
                    }
                }
                3 => {
                    if roll < 15 {
                        (EnemyKind::Brute, want_elite)
                    } else if roll < 30 {
                        (EnemyKind::Shieldbearer, want_elite)
                    } else if roll < 44 {
                        (EnemyKind::Splitter, want_elite)
                    } else if roll < 60 {
                        (EnemyKind::Stalker, false)
                    } else if roll < 74 {
                        (EnemyKind::VolatileOrb, false)
                    } else {
                        (EnemyKind::Swarmer, false)
                    }
                }
                _ => {
                    if roll < 15 {
                        (EnemyKind::Brute, want_elite)
                    } else if roll < 29 {
                        (EnemyKind::Shieldbearer, want_elite)
                    } else if roll < 43 {
                        (EnemyKind::Bombardier, false)
                    } else if roll < 57 {
                        (EnemyKind::Splitter, want_elite)
                    } else if roll < 75 {
                        (EnemyKind::Stalker, false)
                    } else {
                        (EnemyKind::Swarmer, false)
                    }
                }
            },
            BiomeAct::Act2CryoVault => {
                if roll < 15 {
                    (EnemyKind::Phaser, want_elite)
                } else if roll < 29 {
                    (EnemyKind::Splitter, want_elite)
                } else if roll < 41 {
                    (EnemyKind::SiphonWeaver, false)
                } else if roll < 53 {
                    (EnemyKind::Shieldbearer, want_elite)
                } else if roll < 65 {
                    (EnemyKind::Bombardier, want_elite)
                } else if roll < 77 {
                    (EnemyKind::Brute, want_elite)
                } else if roll < 89 {
                    (EnemyKind::Stalker, false)
                } else {
                    (EnemyKind::VolatileOrb, false)
                }
            }
            BiomeAct::Act3ReactorCore => {
                if roll < 16 {
                    (EnemyKind::Phaser, want_elite)
                } else if roll < 31 {
                    (EnemyKind::Splitter, want_elite)
                } else if roll < 43 {
                    (EnemyKind::SiphonWeaver, false)
                } else if roll < 55 {
                    (EnemyKind::Bombardier, want_elite)
                } else if roll < 67 {
                    (EnemyKind::Shieldbearer, want_elite)
                } else if roll < 79 {
                    (EnemyKind::Brute, want_elite || roll < 72)
                } else if roll < 90 {
                    (EnemyKind::Stalker, want_elite)
                } else {
                    (EnemyKind::VolatileOrb, false)
                }
            }
        }
    }
}

pub struct EnemiesPlugin;

impl Plugin for EnemiesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<EnemyKind>()
            .register_type::<EliteAffix>()
            .register_type::<EnemyAnimState>()
            .register_type::<BossAttackKind>()
            .register_type::<BossHealth>()
            .register_type::<Enemy>()
            .register_type::<WaveDirector>()
            .init_resource::<WaveDirector>()
            .add_systems(
                FixedUpdate,
                (
                    crate::roadmap::symbiote::spawn_for_wave,
                    crate::roadmap::symbiote::advance,
                    crate::roadmap::parasite::advance,
                    wave_director_system,
                    tick_spawn_telegraphs,
                    enemy_ai_steering,
                    boss_ai_and_lifecycle,
                    smooth_enemy_facing,
                    update_mortar_shells,
                )
                    .chain()
                    .in_set(SimSet::Ai),
            )
            .add_systems(
                Update,
                (
                    sync_enemy_animations,
                    pulse_glory_ready_auras,
                    update_siphon_tethers,
                )
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

pub fn spawn_enemy_telegraph(
    commands: &mut Commands,
    assets: &GameAssets,
    kind: EnemyKind,
    elite: bool,
    ground_pos: Vec3,
    run_id: u32,
) {
    let radius_scale = match kind {
        EnemyKind::IronWarden
        | EnemyKind::RicochetOverlord
        | EnemyKind::CryoArchon
        | EnemyKind::ApexColossus => 3.2,
        EnemyKind::Brute => if elite { 2.0 } else { 1.7 },
        EnemyKind::Shieldbearer | EnemyKind::Bombardier | EnemyKind::Splitter => 1.45,
        EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver | EnemyKind::Phaser => 1.25,
        EnemyKind::Swarmer | EnemyKind::Stalker => 1.05,
    };
    commands.spawn((
        Name::new("SpawnTelegraph"),
        ArenaEntity { run_id },
        SpawnTelegraph {
            kind,
            elite,
            ground_pos,
            timer: SPAWN_TELEGRAPH_SECS,
            max_timer: SPAWN_TELEGRAPH_SECS,
            run_id,
        },
        Mesh3d(assets.aura_ring_mesh.clone()),
        MeshMaterial3d(if kind.is_boss() {
            assets.boss_shield_mat.clone()
        } else {
            assets.spawn_portal_mat.clone()
        }),
        NotShadowCaster,
        Transform::from_xyz(ground_pos.x, ground_pos.y + 0.14, ground_pos.z)
            .with_scale(Vec3::new(radius_scale * 0.25, 0.35, radius_scale * 0.25)),
    ));
}

pub fn spawn_enemy(
    commands: &mut Commands,
    assets: &GameAssets,
    kind: EnemyKind,
    elite: bool,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    spawn_enemy_with_options(commands, assets, kind, elite, None, 1.0, 0.50, ground_pos, run_id)
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_enemy_with_options(
    commands: &mut Commands,
    assets: &GameAssets,
    kind: EnemyKind,
    elite: bool,
    forced_affix: Option<EliteAffix>,
    boss_hp_mult: f32,
    boss_p2_threshold: f32,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    let affix = if kind.is_boss() || !elite {
        EliteAffix::None
    } else {
        forced_affix.unwrap_or_else(|| EliteAffix::pick_for_kind(kind, 6))
    };
    let (
        name,
        y_center,
        visual_y_offset,
        collider,
        base_mass,
        gravity,
        scene,
        graph,
        init_clip,
        base_score_value,
        base_xp_value,
        scale,
    ) = match kind {
        EnemyKind::Swarmer => (
            "Swarmer",
            0.64,
            -0.62,
            Collider::capsule(0.35, 0.54),
            1.0,
            2.2,
            assets.swarmer_scene.clone(),
            assets.swarmer_graph.clone(),
            assets.swarmer_clips.run,
            100u64,
            18u32,
            if elite { 1.14 } else { 1.0 },
        ),
        EnemyKind::Brute => (
            if elite { "EliteBrute" } else { "Brute" },
            if elite { 1.38 } else { 1.22 },
            if elite { -1.38 } else { -1.20 },
            Collider::capsule(
                if elite { 0.82 } else { 0.72 },
                if elite { 1.10 } else { 0.96 },
            ),
            if elite { 7.5 } else { 6.2 },
            2.4,
            assets.brute_scene.clone(),
            assets.brute_graph.clone(),
            assets.brute_clips.walk,
            if elite { 480 } else { 300 },
            if elite { 68 } else { 44 },
            if elite { 1.15 } else { 1.0 },
        ),
        EnemyKind::VolatileOrb => (
            "VolatileOrb",
            2.15,
            -0.54,
            Collider::sphere(0.55),
            1.2,
            0.0,
            assets.orb_scene.clone(),
            assets.orb_graph.clone(),
            assets.orb_clips.hover_idle,
            190,
            30,
            if elite { 1.15 } else { 1.0 },
        ),
        EnemyKind::Stalker => (
            "Stalker",
            0.88,
            -0.86,
            Collider::capsule(0.40, 0.76),
            1.35,
            2.2,
            assets.stalker_scene.clone(),
            assets.stalker_graph.clone(),
            assets.stalker_clips.r#move,
            175,
            26,
            if elite { 1.14 } else { 1.0 },
        ),
        EnemyKind::Shieldbearer => (
            "Shieldbearer",
            1.05,
            -1.02,
            Collider::capsule(0.56, 0.90),
            3.6,
            2.4,
            assets.shieldbearer_scene.clone(),
            assets.shieldbearer_graph.clone(),
            assets.shieldbearer_clips.r#move,
            260,
            38,
            if elite { 1.12 } else { 1.0 },
        ),
        EnemyKind::Bombardier => (
            "Bombardier",
            0.96,
            -0.94,
            Collider::capsule(0.54, 0.78),
            2.8,
            2.4,
            assets.mortar_scene.clone(),
            assets.mortar_graph.clone(),
            assets.mortar_clips.r#move,
            240,
            36,
            if elite { 1.12 } else { 1.0 },
        ),
        EnemyKind::SiphonWeaver => (
            "SiphonWeaver",
            2.55,
            -1.15,
            Collider::sphere(0.58),
            1.4,
            0.0,
            assets.siphon_scene.clone(),
            assets.siphon_graph.clone(),
            assets.siphon_clips.r#move,
            250,
            40,
            1.0,
        ),
        EnemyKind::Splitter => (
            "Splitter",
            0.88,
            -0.85,
            Collider::capsule(0.50, 0.72),
            2.6,
            2.4,
            assets.splitter_scene.clone(),
            assets.splitter_graph.clone(),
            assets.splitter_clips.r#move,
            265,
            40,
            if elite { 1.14 } else { 1.0 },
        ),
        EnemyKind::Phaser => (
            "Phaser",
            0.94,
            -0.92,
            Collider::capsule(0.42, 0.95),
            1.5,
            2.2,
            assets.phaser_scene.clone(),
            assets.phaser_graph.clone(),
            assets.phaser_clips.r#move,
            285,
            42,
            if elite { 1.12 } else { 1.0 },
        ),
        EnemyKind::IronWarden => (
            "IronWarden",
            1.75,
            -1.72,
            Collider::capsule(1.05, 1.35),
            14.0,
            2.6,
            assets.boss_warden_scene.clone(),
            assets.boss_warden_graph.clone(),
            assets.boss_warden_clips.r#move,
            1800,
            140,
            1.0,
        ),
        EnemyKind::RicochetOverlord => (
            "RicochetOverlord",
            2.10,
            -1.95,
            Collider::capsule(1.18, 1.50),
            16.0,
            0.0,
            assets.boss_overlord_scene.clone(),
            assets.boss_overlord_graph.clone(),
            assets.boss_overlord_clips.r#move,
            3200,
            220,
            1.0,
        ),
        EnemyKind::CryoArchon => (
            "CryoArchon",
            2.20,
            -2.05,
            Collider::capsule(1.12, 1.45),
            15.0,
            0.0,
            assets.boss_cryo_archon_scene.clone(),
            assets.boss_cryo_archon_graph.clone(),
            assets.boss_cryo_archon_clips.r#move,
            2600,
            190,
            1.0,
        ),
        EnemyKind::ApexColossus => (
            "ApexColossus",
            2.25,
            -2.20,
            Collider::capsule(1.32, 1.85),
            18.0,
            2.6,
            assets.boss_apex_colossus_scene.clone(),
            assets.boss_apex_colossus_graph.clone(),
            assets.boss_apex_colossus_clips.r#move,
            3800,
            260,
            1.0,
        ),
    };

    let mass = if affix == EliteAffix::Juggernaut || affix == EliteAffix::Armored {
        base_mass * 1.5
    } else {
        base_mass
    };
    let e_cfg = crate::balance::EnemyArchetypeBalance::default();
    let el_cfg = crate::balance::EliteBalance::default();
    let max_armor_plates: u8 = if kind.is_boss() {
        0
    } else {
        let base_p = if kind == EnemyKind::Brute {
            e_cfg.brute_base_plates
        } else {
            0
        };
        let elite_p = if elite { el_cfg.base_elite_plates } else { 0 };
        let affix_p = if affix == EliteAffix::Armored {
            el_cfg.armored_extra_plates
        } else {
            0
        };
        (base_p + elite_p + affix_p).min(2)
    };
    let has_initial_shield = kind == EnemyKind::Shieldbearer || affix == EliteAffix::Shielded;
    let score_value = if elite && !kind.is_boss() {
        base_score_value + 140
    } else {
        base_score_value
    };
    let xp_value = if elite && !kind.is_boss() {
        base_xp_value + 22
    } else {
        base_xp_value
    };

    // Keep grounded non-Brute elite feet flush with the floor when their visual rig is scaled up
    let (y_center, visual_y_offset) = if elite && !kind.is_boss() && !kind.is_hovering() && kind != EnemyKind::Brute {
        (y_center * scale, visual_y_offset * scale)
    } else {
        (y_center, visual_y_offset)
    };

    let enemy_entity = commands
        .spawn((
            (
                Name::new(name),
                ArenaEntity { run_id },
                EnemyAnimController::default(),
                EnemyVerticalState::default(),
                Enemy::for_spawn(
                    kind, elite, affix, max_armor_plates, has_initial_shield,
                    Vec3::new(ground_pos.x, ground_pos.y + y_center, ground_pos.z),
                    (score_value, xp_value),
                ),
                Transform::from_xyz(ground_pos.x, ground_pos.y + y_center, ground_pos.z),
                Visibility::default(),
                TransformInterpolation,
            ),
            (
                RigidBody::Dynamic,
                collider,
                Mass(mass),
                LockedAxes::ROTATION_LOCKED,
                GravityScale(gravity),
                // Linear SweptCcd with CcdFilter toggled in-place by `sync_enemy_swept_ccd` (zero archetype moves!)
                SweptCcd {
                    filter: CcdFilter::NONE,
                    mode: SweepMode::Linear,
                    threshold: 0.75,
                },
                MaxLinearSpeed(MAX_ENEMY_SPEED),
                MaxAngularSpeed(MAX_ENEMY_ANGULAR_SPEED),
                Restitution::new(0.42),
                Friction::new(0.32),
                LinearDamping(0.15),
                CollisionEventsEnabled,
                CollisionLayers::new(
                    GameLayer::Enemy,
                    [
                        GameLayer::Arena,
                        GameLayer::Player,
                        GameLayer::Enemy,
                        GameLayer::Hazard,
                    ],
                ),
            ),
        ))
        .id();

    if kind.is_boss() {
        commands.entity(enemy_entity).insert(
            BossHealth::for_kind_scaled(kind, boss_hp_mult, boss_p2_threshold),
        );
    }

    let visual = commands
        .spawn((
            EnemyFullVisual,
            WorldAssetRoot(scene),
            Transform::from_xyz(0.0, visual_y_offset, 0.0)
                .with_rotation(Quat::from_rotation_y(PI))
                .with_scale(Vec3::splat(scale)),
            RigAnimationBinding {
                graph: Some(graph),
                initial_clip: Some(init_clip),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(enemy_entity),
            },
        ))
        .id();
    commands.entity(enemy_entity).add_child(visual);

    // Companion single-draw-call distant LOD visual (`vertical/actors/lod/*.glb`) toggled by distance
    if let Some(lod) = assets.enemy_lod_mesh(kind) {
        let lod_ent = commands
            .spawn((
                Name::new("EnemyLodVisual"),
                EnemyLodVisual,
                Mesh3d(lod.mesh.clone()),
                MeshMaterial3d(lod.material.clone()),
                Transform::from_xyz(0.0, visual_y_offset, 0.0)
                    .with_rotation(Quat::from_rotation_y(PI))
                    .with_scale(Vec3::splat(scale)),
                Visibility::Hidden,
            ))
            .id();
        commands.entity(enemy_entity).add_child(lod_ent);
    }

    if elite || kind.is_boss() {
        let aura_scale = if kind.is_boss() { 2.35 } else { 1.35 };
        let aura_mat = if kind.is_boss() {
            assets.boss_shield_mat.clone()
        } else {
            match affix {
                EliteAffix::Vampiric => assets.affix_vampiric_mat.clone(),
                EliteAffix::Splitter => assets.affix_splitter_mat.clone(),
                EliteAffix::Magnetic => assets.affix_magnetic_mat.clone(),
                EliteAffix::Juggernaut => assets.affix_juggernaut_mat.clone(),
                EliteAffix::Volatile => assets.affix_volatile_mat.clone(),
                EliteAffix::PhaseBlink => assets.affix_phase_mat.clone(),
                EliteAffix::Armored => assets.affix_armored_mat.clone(),
                EliteAffix::Frenzied => assets.affix_frenzied_mat.clone(),
                EliteAffix::Shielded => assets.affix_shielded_mat.clone(),
                EliteAffix::Regenerating => assets.affix_regenerating_mat.clone(),
                EliteAffix::SupportAegis => assets.affix_support_mat.clone(),
                EliteAffix::None => assets.elite_aura_mat.clone(),
            }
        };
        let aura = commands
            .spawn((
                Name::new("EliteAura"),
                Mesh3d(assets.aura_ring_mesh.clone()),
                MeshMaterial3d(aura_mat),
                NotShadowCaster,
                Transform::from_xyz(0.0, visual_y_offset + 0.25, 0.0)
                    .with_scale(Vec3::new(aura_scale, 0.32, aura_scale)),
            ))
            .id();
        commands.entity(enemy_entity).add_child(aura);
    }

    attach_enemy_cues(commands, assets, enemy_entity, kind, elite);
    enemy_entity
}

pub(crate) fn attach_enemy_cues(
    commands: &mut Commands,
    assets: &GameAssets,
    enemy_entity: Entity,
    kind: EnemyKind,
    elite: bool,
) {
    let mut telegraph_ent: Option<Entity> = None;
    if matches!(
        kind,
        EnemyKind::Brute
            | EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus
    ) {
        let tele_scale = if kind.is_boss() { 2.45 } else { 1.45 };
        let telegraph = commands
            .spawn((
                Name::new("BruteTelegraph"),
                BruteTelegraphRing,
                Mesh3d(assets.aura_ring_mesh.clone()),
                MeshMaterial3d(assets.brute_telegraph_mat.clone()),
                NotShadowCaster,
                Transform::from_xyz(0.0, 0.15, 0.0)
                    .with_scale(Vec3::new(tele_scale, 0.48, tele_scale)),
                Visibility::Hidden,
            ))
            .id();
        commands.entity(enemy_entity).add_child(telegraph);
        telegraph_ent = Some(telegraph);
    }

    // Pulsing orange/cyan Glory-Ready stagger highlight ring
    let glory_scale = match kind {
        EnemyKind::IronWarden
        | EnemyKind::RicochetOverlord
        | EnemyKind::CryoArchon
        | EnemyKind::ApexColossus => 2.30,
        EnemyKind::Brute => if elite { 1.55 } else { 1.35 },
        EnemyKind::Shieldbearer | EnemyKind::Bombardier | EnemyKind::Splitter => 1.15,
        EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver | EnemyKind::Phaser => 0.95,
        EnemyKind::Swarmer | EnemyKind::Stalker => 0.82,
    };
    let glory_y = match kind {
        EnemyKind::IronWarden
        | EnemyKind::RicochetOverlord
        | EnemyKind::CryoArchon
        | EnemyKind::ApexColossus => 0.38,
        EnemyKind::Brute => 0.26,
        EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver => 0.0,
        _ => 0.14,
    };
    let glory_aura = commands
        .spawn((
            Name::new("GloryReadyAura"),
            GloryReadyAura {
                base_scale: glory_scale,
            },
            Mesh3d(assets.aura_ring_mesh.clone()),
            MeshMaterial3d(assets.glory_glow_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, glory_y, 0.0)
                .with_scale(Vec3::new(glory_scale, 0.48, glory_scale)),
            Visibility::Hidden,
        ))
        .id();
    commands.entity(enemy_entity).add_child(glory_aura);
    commands
        .entity(enemy_entity)
        .entry::<Enemy>()
        .and_modify(move |mut e| {
            e.telegraph_entity = telegraph_ent;
            e.glory_aura_entity = Some(glory_aura);
        });
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_mortar_shell(
    commands: &mut Commands,
    assets: &GameAssets,
    origin: Vec3,
    target_pos: Vec3,
    flight_time: f32,
    damage: f32,
    blast_radius: f32,
    run_id: u32,
) -> Entity {
    let t = flight_time.clamp(0.55, 1.85);
    let grav = 22.0f32;
    let dx = target_pos.x - origin.x;
    let dz = target_pos.z - origin.z;
    let dy = target_pos.y - origin.y;
    let vel = Vec3::new(dx / t, (dy + 0.5 * grav * t * t) / t, dz / t);

    let shell_entity = commands
        .spawn((
            Name::new("MortarShell"),
            ArenaEntity { run_id },
            MortarShell {
                velocity: vel,
                reflected: false,
                lifetime: t + 1.5,
                damage,
                blast_radius,
                telegraph_entity: None,
            },
            Mesh3d(assets.mortar_shell_mesh.clone()),
            MeshMaterial3d(assets.mortar_shell_mat.clone()),
            NotShadowCaster,
            Transform::from_translation(origin),
        ))
        .id();

    let ring = commands
        .spawn((
            Name::new("MortarTelegraphRing"),
            ArenaEntity { run_id },
            MortarTelegraphRing {
                shell: shell_entity,
                max_radius: blast_radius,
                timer: t,
            },
            Mesh3d(assets.aura_ring_mesh.clone()),
            MeshMaterial3d(assets.mortar_telegraph_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(target_pos.x, target_pos.y + 0.14, target_pos.z)
                .with_scale(Vec3::new(blast_radius * 0.35, 0.22, blast_radius * 0.35)),
        ))
        .id();

    commands.entity(shell_entity).insert(MortarShell {
        velocity: vel,
        reflected: false,
        lifetime: t + 1.5,
        damage,
        blast_radius,
        telegraph_entity: Some(ring),
    });

    shell_entity
}

#[allow(clippy::too_many_arguments)]
fn wave_director_system(
    time: Res<Time>,
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    mutators: Res<RunMutators>,
    showcase: Res<ShowcaseState>,
    mut director: ResMut<WaveDirector>,
    mut wave_event: ResMut<ActiveWaveEvent>,
    mut stats: ResMut<RunStats>,
    mut next_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<PlaySfx>,
    mut lootbox_writer: MessageWriter<SpawnLootboxRequest>,
    mut sanctuary_writer: MessageWriter<SpawnActSanctuaryRequest>,
    player_q: Query<&Position, With<Player>>,
    enemy_q: Query<Entity, With<Enemy>>,
    telegraph_q: Query<Entity, With<SpawnTelegraph>>,
) {
    let dt = time.delta_secs();
    if director.banner_timer > 0.0 {
        director.banner_timer = (director.banner_timer - dt).max(0.0);
    }

    if showcase.is_showcase_active() || director.paused_spawning || director.awaiting_act_portal {
        return;
    }

    let Some(assets) = assets else {
        return;
    };
    let Ok(player_pos) = player_q.single() else {
        return;
    };

    // Spawn Act Boss on Wave 4 / 8 / 12 (or every wave in Boss Rush!)
    if !director.boss_spawned_this_wave && director.is_boss_wave(stats.challenge) {
        director.boss_spawned_this_wave = true;
        let primary_boss =
            director.boss_kind_for_wave(stats.act, stats.act_loop, stats.challenge);
        let boss_pos = layout.pick_encounter_spawn_point("boss", player_pos.0);
        spawn_enemy_telegraph(
            &mut commands,
            &assets,
            primary_boss,
            false,
            boss_pos,
            stats.run_id,
        );

        let twin_warden = stats.act == BiomeAct::Act1Foundry
            && SelectedOverclock::twin_mini_bosses(stats.overclock_tier)
            && stats.challenge != Some(ChallengeId::BossRush);
        if mutators.double_bosses || twin_warden {
            let second_boss = EnemyKind::IronWarden;
            let pos2 = layout.pick_safe_spawn_point(player_pos.0);
            spawn_enemy_telegraph(
                &mut commands,
                &assets,
                second_boss,
                false,
                pos2,
                stats.run_id,
            );
        }
        sfx.write(PlaySfx::simple(SfxKind::BossRoar));
    }

    let active_count = enemy_q.iter().count() + telegraph_q.iter().count();

