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

    if director.intermission_timer > 0.0 {
        director.intermission_timer -= dt;
        if director.intermission_timer <= 0.0 {
            let next_wave = director.wave + 1;
            director.configure_wave_for_mode(next_wave, stats.challenge);
            stats.wave = next_wave;
            sfx.write(PlaySfx::pitched(SfxKind::BruteTelegraph, 1.32, 0.48));

            if next_wave.is_multiple_of(2) {
                lootbox_writer.write(SpawnLootboxRequest {
                    position: None,
                    reward: None,
                });
            }

            let trigger_event = matches!(next_wave, 2 | 6 | 10)
                || (next_wave > 12 && next_wave % 2 == 1);
            if trigger_event {
                let events = [
                    WaveEventKind::LowGSurge,
                    WaveEventKind::BarrelRain,
                    WaveEventKind::OverchargedPads,
                    WaveEventKind::EliteHunt,
                ];
                let ev = events[wave_event.cycle_index % events.len()];
                wave_event.cycle_index += 1;
                wave_event.current = Some(ev);
                wave_event.announce_timer = 4.2;
                if ev == WaveEventKind::BarrelRain {
                    spawn_barrel_rain(&mut commands, &assets, &layout, stats.run_id);
                }
            } else {
                wave_event.current = None;
            }
        }
        return;
    }

    if director.remaining_to_spawn == 0 {
        if active_count == 0 {
            #[cfg(feature = "public_slice")]
            {
                if !stats.endless_mode && director.wave >= director.total_waves {
                    stats.acts_cleared_this_run = 1;
                    next_state.set(GameState::Victory);
                    return;
                }
                if stats.endless_mode {
                    director.intermission_timer = 0.9;
                    return;
                }
            }

            if stats.challenge == Some(ChallengeId::BossRush) {
                if director.wave >= director.total_waves {
                    next_state.set(GameState::Victory);
                } else if director.wave == 1 {
                    director.awaiting_act_portal = true;
                    sanctuary_writer.write(SpawnActSanctuaryRequest {
                        target_act: BiomeAct::Act2CryoVault,
                        center: None,
                    });
                } else if director.wave == 2 {
                    director.awaiting_act_portal = true;
                    sanctuary_writer.write(SpawnActSanctuaryRequest {
                        target_act: BiomeAct::Act3ReactorCore,
                        center: None,
                    });
                } else {
                    director.intermission_timer = if director.wave >= 8 || stats.endless_mode {
                        0.9
                    } else {
                        2.4
                    };
                }
                return;
            }

            // Standard 3-Act structure: Act I (W1-4) -> Sanctuary -> Act II (W5-8) -> Sanctuary -> Act III (W9-12)
            let is_act_end = director.wave > 0 && director.wave.is_multiple_of(4);
            if is_act_end {
                if !stats.endless_mode && director.wave >= director.total_waves {
                    stats.acts_cleared_this_run = stats.acts_cleared_this_run.max(3);
                    next_state.set(GameState::Victory);
                } else {
                    director.awaiting_act_portal = true;
                    let next_act = stats.act.next().unwrap_or(BiomeAct::Act1Foundry);
                    sanctuary_writer.write(SpawnActSanctuaryRequest {
                        target_act: next_act,
                        center: None,
                    });
                }
            } else {
                director.intermission_timer = if director.wave >= 8 || stats.endless_mode {
                    0.9
                } else {
                    2.4
                };
            }
        }
        return;
    }

    if active_count >= director.active_cap {
        return;
    }

    director.spawn_timer -= dt;
    if director.spawn_timer <= 0.0 {
        director.spawn_timer =
            director.spawn_interval(stats.difficulty.spawn_rate_mult(), stats.endless_mode);

        let raw_batch = if director.wave >= 12 || stats.endless_mode {
            5usize
        } else if director.wave >= 10 {
            4usize
        } else if director.wave >= 8 {
            3usize
        } else if director.wave >= 5 {
            2usize
        } else {
            1usize
        };
        let batch = raw_batch.min(director.remaining_to_spawn as usize);

        let extra_elite = SelectedOverclock::extra_elite_chance(stats.overclock_tier);
        let mut spawned_this_tick = 0usize;
        for _ in 0..batch {
            if active_count + spawned_this_tick >= director.active_cap
                || director.remaining_to_spawn == 0
                || director.budget_remaining <= 0.1
            {
                break;
            }
            let (kind, mut elite) = director.pick_enemy_kind(
                stats.act,
                stats.endless_mode,
                wave_event.is_elite_hunt(),
                mutators.volatile_swarm,
                extra_elite,
            );
            let mut cost = WaveDirector::threat_cost(kind, elite);
            if elite && cost > director.budget_remaining + 1.5 && director.wave_total_spawned >= 2 {
                elite = false;
                cost = WaveDirector::threat_cost(kind, false);
            }
            let pos = if fastrand::f32() < 0.48 && !layout.encounter_zones.is_empty() {
                let role = match kind {
                    EnemyKind::Brute | EnemyKind::Shieldbearer | EnemyKind::Splitter => "heavy",
                    EnemyKind::Bombardier | EnemyKind::SiphonWeaver | EnemyKind::VolatileOrb => {
                        "ranged"
                    }
                    _ => "light",
                };
                layout.pick_encounter_spawn_point(role, player_pos.0)
            } else {
                layout.pick_action_spawn_point(player_pos.0)
            };
            spawn_enemy_telegraph(&mut commands, &assets, kind, elite, pos, stats.run_id);
            director.budget_remaining = (director.budget_remaining - cost).max(0.0);
            director.wave_total_spawned = director.wave_total_spawned.saturating_add(1);
            if WaveDirector::is_fodder(kind) {
                director.wave_fodder_spawned = director.wave_fodder_spawned.saturating_add(1);
            }
            if director.budget_remaining <= 0.5 {
                director.remaining_to_spawn = 0;
            } else {
                director.remaining_to_spawn = director.remaining_to_spawn.saturating_sub(1).max(1);
            }
            spawned_this_tick += 1;
        }
        if spawned_this_tick > 0 {
            sfx.write(PlaySfx::pitched(SfxKind::SpawnTelegraph, 1.0, 0.42));
        }
    }
}

fn tick_spawn_telegraphs(
    time: Res<Time>,
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    stats: Res<RunStats>,
    mut q: Query<(Entity, &mut SpawnTelegraph, &mut Transform)>,
) {
    let Some(assets) = assets else {
        return;
    };
    let dt = time.delta_secs();
    let cfg = crate::balance::BalanceConfig::default();
    let boss_hp_mult = SelectedOverclock::boss_hp_mult(stats.overclock_tier)
        * cfg.wave_boss_hp_mult(stats.wave, stats.act_loop);
    let boss_p2 = SelectedOverclock::boss_p2_threshold(stats.overclock_tier);
    for (entity, mut tele, mut tf) in &mut q {
        tele.timer -= dt;
        let u = (1.0 - tele.timer / tele.max_timer).clamp(0.0, 1.0);
        let base_r = match tele.kind {
            EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => 3.2,
            EnemyKind::Brute => if tele.elite { 2.0 } else { 1.7 },
            EnemyKind::Shieldbearer | EnemyKind::Bombardier | EnemyKind::Splitter => 1.45,
            EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver | EnemyKind::Phaser => 1.25,
            EnemyKind::Swarmer | EnemyKind::Stalker => 1.05,
        };
        let scale = base_r * (0.35 + u * 0.85);
        tf.scale = Vec3::new(scale, 0.3 + (1.0 - u) * 0.8, scale);
        tf.rotate_y(dt * 5.0);

        if tele.timer <= 0.0 {
            let kind = tele.kind;
            let elite = tele.elite;
            let pos = tele.ground_pos;
            let run_id = tele.run_id;
            let affix = if elite && !kind.is_boss() {
                Some(EliteAffix::pick_for_kind(kind, stats.wave))
            } else {
                None
            };
            commands.entity(entity).try_despawn();
            let spawned = spawn_enemy_with_options(
                &mut commands,
                &assets,
                kind,
                elite,
                affix,
                boss_hp_mult,
                boss_p2,
                pos,
                run_id,
            );
            // Periodic Endless complexity escalation: Wave 16+ heavy vanguard units gain +1 Kinetic Plate (max 2)
            if stats.wave >= 16
                && matches!(kind, EnemyKind::Shieldbearer | EnemyKind::Splitter)
                && !elite
            {
                commands.entity(spawned).entry::<Enemy>().and_modify(|mut e| {
                    e.armor_plates = (e.armor_plates + 1).min(2);
                    e.max_armor_plates = e.max_armor_plates.max(e.armor_plates);
                });
            }
        }
    }
}

fn spike_avoidance_steer(layout: &ArenaLayout, pos: Vec3, radius: f32) -> Vec3 {
    let mut avoid = Vec3::ZERO;
    for &sp in &layout.spike_pillars {
        let diff = Vec3::new(pos.x - sp.x, 0.0, pos.z - sp.z);
        let dist = diff.length();
        if dist > 0.01 && dist < radius {
            let weight = ((radius - dist) / radius).powf(1.5) * 2.4;
            avoid += (diff / dist) * weight;
        }
    }
    for p in &layout.pillars {
        let r = p.width * 0.5 + 1.85;
        let diff = Vec3::new(pos.x - p.base_pos.x, 0.0, pos.z - p.base_pos.z);
        let dist = diff.length();
        if dist > 0.01 && dist < r {
            let weight = ((r - dist) / r) * 2.6;
            avoid += (diff / dist) * weight;
        }
    }
    // Avoid authored solid architecture footprints (press columns, reactor core, cryo pods, supports)
    for obs in &layout.solid_obstacles {
        if let Some(push) = obs.push_out_vector(pos.x, pos.z, 1.85) {
            let dir = push.normalize_or_zero();
            let weight = (push.length() * 1.45).clamp(0.4, 2.8);
            avoid += Vec3::new(dir.x, 0.0, dir.y) * weight;
        }
    }
    avoid
}

/// Steers grounded enemies smoothly out of sunken pits via pit ramps, up raised-platform ramps
/// when the player holds high ground, and tangentially around vertical bastion walls.
fn terrain_nav_steer(
    layout: &ArenaLayout,
    pos: Vec3,
    player_pos: Vec3,
    default_seek: Vec3,
    flank_sign: f32,
) -> Vec3 {
    // 1. If inside a sunken pit while the player is up on the main deck, route toward the nearest pit ramp!
    let in_pit = layout
        .sunken_zones
        .iter()
        .any(|sz| sz.contains_inset(pos.x, pos.z, -0.5) && pos.y < sz.y + 1.5);
    if in_pit && player_pos.y > -0.35 {
        let mut best_ramp: Option<(Vec3, Vec3, f32)> = None;
        for r in &layout.ramps {
            if r.low_pt.y < -0.5 && r.high_pt.y > -0.4 {
                let d_low = Vec2::new(pos.x - r.low_pt.x, pos.z - r.low_pt.z).length();
                let d_mid = Vec2::new(pos.x - r.mid_top.x, pos.z - r.mid_top.z).length();
                let score = d_low.min(d_mid)
                    + Vec2::new(player_pos.x - r.high_pt.x, player_pos.z - r.high_pt.z).length()
                        * 0.25;
                if best_ramp.map(|b| score < b.2).unwrap_or(true) {
                    best_ramp = Some((r.low_pt, r.high_pt, score));
                }
            }
        }
        if let Some((low_pt, high_pt, _)) = best_ramp {
            let to_low = Vec3::new(low_pt.x - pos.x, 0.0, low_pt.z - pos.z);
            if to_low.length_squared() > 12.0 {
                return to_low.normalize_or_zero();
            } else {
                return Vec3::new(high_pt.x - pos.x, 0.0, high_pt.z - pos.z).normalize_or_zero();
            }
        }
    }

    // 2. If the player is up on a RaisedPlatform or Overhead Balcony/Bridge and enemy is below,
    // route toward that elevated platform's authored ramp!
    let player_elevated = layout
        .raised_zones
        .iter()
        .chain(layout.overhead_zones.iter())
        .find(|rz| rz.contains_inset(player_pos.x, player_pos.z, -0.8) && player_pos.y >= rz.y - 0.5);
    if let Some(rz) = player_elevated
        && pos.y + 0.9 < rz.y {
            let mut best_ramp: Option<(Vec3, Vec3, f32)> = None;
            for r in &layout.ramps {
                if r.high_pt.y >= rz.y - 0.6
                    && rz.contains_inset(r.high_pt.x, r.high_pt.z, -2.5)
                {
                    let d_low = Vec2::new(pos.x - r.low_pt.x, pos.z - r.low_pt.z).length();
                    let d_mid = Vec2::new(pos.x - r.mid_top.x, pos.z - r.mid_top.z).length();
                    let score = d_low.min(d_mid);
                    if best_ramp.map(|b| score < b.2).unwrap_or(true) {
                        best_ramp = Some((r.low_pt, r.high_pt, score));
                    }
                }
            }
            if let Some((low_pt, high_pt, _)) = best_ramp {
                let to_low = Vec3::new(low_pt.x - pos.x, 0.0, low_pt.z - pos.z);
                if to_low.length_squared() > 14.0 {
                    return to_low.normalize_or_zero();
                } else {
                    return Vec3::new(high_pt.x - pos.x, 0.0, high_pt.z - pos.z).normalize_or_zero();
                }
            }
        }

    // 3. If approaching a vertical RaisedPlatform wall from below (and NOT already climbing a ramp),
    // slide tangentially around the wall so enemies never get pinned nose-first into a bastion/dais!
    let on_ramp = layout
        .ramps
        .iter()
        .any(|r| r.footprint.contains_inset(pos.x, pos.z, -1.2));
    if !on_ramp {
        let mut wall_slide = Vec3::ZERO;
        let pad = 2.1f32;
        for rz in &layout.raised_zones {
            if pos.y + 0.45 >= rz.y {
                continue;
            }
            let cx = pos.x.clamp(rz.min_x, rz.max_x);
            let cz = pos.z.clamp(rz.min_z, rz.max_z);
            let diff = Vec3::new(pos.x - cx, 0.0, pos.z - cz);
            let dist = diff.length();
            if dist > 0.001 && dist < pad {
                let out_n = diff / dist;
                let into = -default_seek.dot(out_n);
                if into > 0.15 {
                    let tang = Vec3::new(-out_n.z * flank_sign, 0.0, out_n.x * flank_sign);
                    wall_slide += out_n * (1.2 + into) + tang * 2.2;
                }
            }
        }
        if wall_slide.length_squared() > 0.01 {
            return (default_seek * 0.45 + wall_slide).normalize_or_zero();
        }
    }

    default_seek
}

/// Gives grounded enemies climbing up a ramp smooth upward velocity matching the ramp incline
/// so heavy gravity never stalls them on pit or bastion slopes.
#[inline]
fn apply_enemy_ramp_climb_assist(layout: &ArenaLayout, pos: Vec3, vel: &mut LinearVelocity) {
    for r in &layout.ramps {
        if !r.footprint.contains_inset(pos.x, pos.z, -0.4) {
            continue;
        }
        let horiz = Vec2::new(r.high_pt.x - r.low_pt.x, r.high_pt.z - r.low_pt.z);
        let run = horiz.length();
        let rise = r.high_pt.y - r.low_pt.y;
        if run > 0.2 && rise > 0.1 {
            let dir = horiz / run;
            let along = vel.x * dir.x + vel.z * dir.y;
            if along > 0.5 && pos.y <= r.high_pt.y + 1.5 {
                let slope_y = (along * (rise / run)).min(9.0);
                if vel.y < slope_y {
                    vel.y = slope_y;
                }
            }
        }
        break;
    }
}

const AI_GRID_DIM: usize = 64;
const AI_GRID_CELL_SIZE: f32 = 2.6;
const AI_GRID_ORIGIN: f32 = -(AI_GRID_DIM as f32) * AI_GRID_CELL_SIZE * 0.5;

#[derive(Default)]
struct EnemyAiScratch {
    cells: Vec<Vec<(Entity, Vec2)>>,
    dirty_cells: Vec<usize>,
    weavers: Vec<(Entity, Vec3)>,
    ranged_allies: Vec<(Entity, Vec3)>,
    support_pulses: Vec<(Entity, Vec3)>,
    non_weavers: Vec<(Entity, Vec3)>,
    buffed_entities: HashSet<Entity>,
}

impl EnemyAiScratch {
    #[inline]
    fn ensure_init(&mut self) {
        if self.cells.is_empty() {
            self.cells.resize_with(AI_GRID_DIM * AI_GRID_DIM, Vec::new);
        }
    }

    #[inline]
    fn cell_coord(v: f32) -> usize {
        ((v - AI_GRID_ORIGIN) / AI_GRID_CELL_SIZE)
            .floor()
            .clamp(0.0, (AI_GRID_DIM - 1) as f32) as usize
    }

    #[inline]
    fn cell_idx(cx: usize, cz: usize) -> usize {
        cz * AI_GRID_DIM + cx
    }
}

#[derive(SystemParam)]
struct EnemyAiParams<'w> {
    time: Res<'w, Time>,
    assets: Option<Res<'w, GameAssets>>,
    layout: Res<'w, ArenaLayout>,
    wave_event: Res<'w, ActiveWaveEvent>,
    mutators: Res<'w, RunMutators>,
    upgrades: Res<'w, ActiveUpgrades>,
    active_pin: Res<'w, ActivePinStruggle>,
    stats: ResMut<'w, RunStats>,
}

#[derive(SystemParam)]
struct EnemyAiOutputs<'w> {
    sfx: MessageWriter<'w, PlaySfx>,
    cam_impulses: MessageWriter<'w, CameraImpulse>,
    shockwaves: MessageWriter<'w, SpawnShockwave>,
    blasts: MessageWriter<'w, RadialBlastMessage>,
    pin_requests: MessageWriter<'w, StartPinDownRequest>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn enemy_ai_steering(
    mut commands: Commands,
    mut p: EnemyAiParams,
    mut out: EnemyAiOutputs,
    mut player_q: Query<(&Position, &mut LinearVelocity, &Player, &mut PlayerHealth), Without<Enemy>>,
    mut enemy_q: Query<(
        Entity,
        &mut Enemy,
        Option<&EnemyVerticalState>,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut GravityScale,
    )>,
    mut telegraph_q: Query<&mut Visibility, (With<BruteTelegraphRing>, Without<GloryReadyAura>)>,
    mut glory_aura_q: Query<&mut Visibility, (With<GloryReadyAura>, Without<BruteTelegraphRing>)>,
    symbiotes: Query<(), With<crate::roadmap::symbiote::Symbiote>>,
    mut scratch: Local<EnemyAiScratch>,
) {
    let Ok((player_pos_comp, mut player_vel, player, mut player_hp)) = player_q.single_mut() else {
        return;
    };
    let dt = p.time.delta_secs();
    let player_pos = player_pos_comp.0;
    let player_forward = player.horizontal_forward();
    let player_right = player.horizontal_right();

    let diff = p.stats.difficulty;
    let oc = p.stats.overclock_tier;
    let cfg = crate::balance::BalanceConfig::default();
    let wave_speed_mult = cfg.wave_speed_mult(p.stats.wave);
    let wave_aggro_mult = cfg.wave_aggro_mult(p.stats.wave);
    let wave_dmg_mult = cfg.wave_damage_mult(p.stats.wave);
    let base_speed_mult = (diff.enemy_speed_mult()
        * SelectedOverclock::enemy_speed_mult(oc)
        * p.upgrades.enemy_speed_mult()
        * wave_speed_mult)
        .min(1.85);
    let base_aggro_mult = (diff.aggression_mult()
        * SelectedOverclock::aggression_mult(oc)
        * wave_aggro_mult)
        .min(2.15);
    let fortify_dr = if player.fortify_timer > 0.0 {
        cfg.player.bastion_fortify_dr
    } else {
        0.0
    };
    let fortify_dmg_mult =
        crate::balance::effective_dr_mult(fortify_dr, cfg.player.max_damage_resistance);
    let base_dmg_mult = diff.damage_mult()
        * SelectedOverclock::damage_mult(oc)
        * wave_dmg_mult
        * p.upgrades.incoming_damage_mult()
        * fortify_dmg_mult;
    let player_horiz_vel = Vec3::new(player_vel.x, 0.0, player_vel.z);
    let lead_secs = cfg.enemies.predictive_aim_lead_secs;
    let min_windup = cfg.enemies.min_telegraph_windup_secs;
    let offscreen_grace = cfg.enemies.offscreen_windup_grace_secs;
    let max_melee_slots = cfg.enemies.max_concurrent_melee_attackers;
    let low_g = p.wave_event.is_low_g()
        || p.mutators.permanent_low_g
        || p.stats.challenge == Some(ChallengeId::LowGSkybridge);
    let volatile_blood = p.upgrades.has(UpgradeId::VolatileBlood);
    let run_id = p.stats.run_id;
    let layout = &*p.layout;
    let assets = &p.assets;
    let active_pin = &*p.active_pin;
    let stats = &mut *p.stats;
    let sfx = &mut out.sfx;
    let cam_impulses = &mut out.cam_impulses;
    let shockwaves = &mut out.shockwaves;
    let blasts = &mut out.blasts;
    let pin_requests = &mut out.pin_requests;

    // Flat O(1) spatial grid + active Siphon Weavers + Ranged allies (zero per-tick allocations)
    scratch.ensure_init();
    let EnemyAiScratch {
        cells,
        dirty_cells,
        weavers,
        ranged_allies,
        support_pulses,
        non_weavers,
        buffed_entities,
    } = &mut *scratch;
    for &idx in dirty_cells.iter() {
        cells[idx].clear();
    }
    dirty_cells.clear();
    weavers.clear();
    ranged_allies.clear();
    support_pulses.clear();
    non_weavers.clear();
    buffed_entities.clear();

    let mut total_active_enemies = 0usize;
    let mut active_melee_attackers = 0usize;
    for (e, enemy, _vstate, pos, _, _, _) in &enemy_q {
        total_active_enemies += 1;
        if enemy.lunge_windup_timer > 0.0
            || enemy.lunge_timer > 0.0
            || enemy.charge_timer > 0.0
            || enemy.windup_timer > 0.0
        {
            if !matches!(enemy.kind, EnemyKind::Bombardier | EnemyKind::SiphonWeaver)
                && !enemy.kind.is_boss()
            {
                active_melee_attackers += 1;
            }
        }
        let p = Vec2::new(pos.0.x, pos.0.z);
        let cx = EnemyAiScratch::cell_coord(p.x);
        let cz = EnemyAiScratch::cell_coord(p.y);
        let idx = EnemyAiScratch::cell_idx(cx, cz);
        if cells[idx].is_empty() {
            dirty_cells.push(idx);
        }
        cells[idx].push((e, p));
        if enemy.kind == EnemyKind::SiphonWeaver
            && !enemy.launched
            && !enemy.being_glory_killed
            && !enemy.pinning_player
            && enemy.glory_ready_timer <= 0.0
        {
            weavers.push((e, pos.0));
            ranged_allies.push((e, pos.0));
        } else if !enemy.being_glory_killed && !enemy.pinning_player {
            if enemy.kind == EnemyKind::Bombardier && !enemy.launched {
                ranged_allies.push((e, pos.0));
            }
            if enemy.affix == EliteAffix::SupportAegis
                && !enemy.launched
                && enemy.glory_ready_timer <= 0.0
                && enemy.support_pulse_timer <= dt
            {
                support_pulses.push((e, pos.0));
            }
            if enemy.kind != EnemyKind::SiphonWeaver {
                non_weavers.push((e, pos.0));
            }
        }
    }

    // Determine which allies are tethered by Siphon Weavers or pulsed by SupportAegis Elites
    for &(_, w_pos) in weavers.iter() {
        let mut best: Option<(Entity, f32)> = None;
        for &(ally, a_pos) in non_weavers.iter() {
            let d = w_pos.distance(a_pos);
            if d <= 22.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((ally, d));
            }
        }
        if let Some((ally, _)) = best {
            buffed_entities.insert(ally);
        }
    }
    for &(sup_e, s_pos) in support_pulses.iter() {
        let mut pulsed = 0usize;
        for &(ally, a_pos) in non_weavers.iter() {
            if ally == sup_e || pulsed >= 3 {
                continue;
            }
            if s_pos.distance(a_pos) <= cfg.elites.support_aegis_radius_m {
                buffed_entities.insert(ally);
                pulsed += 1;
            }
        }
    }

    let mut player_took_hit = false;
    let mut pin_requested_this_tick = false;
    let pin_globally_eligible = !active_pin.active
        && active_pin.cooldown <= 0.0
        && !player.pin_active
        && !player.glory_kill_active
        && !player.is_dashing()
        && player_hp.invuln_timer <= 0.0
        && player_hp.current > player_hp.max * 0.25;

    for (entity, mut enemy, vstate_opt, mut pos, mut rot, mut vel, mut gravity) in &mut enemy_q {
        if enemy.symbiote.is_some_and(|source| !symbiotes.contains(source)) {
            enemy.symbiote = None;
        }
        let support_mult = if enemy.symbiote.is_some() { 1.15 } else { 1.0 };
        let dmg_mult = base_dmg_mult * support_mult;
        enemy.attack_cooldown = (enemy.attack_cooldown - dt).max(0.0);
        enemy.bounce_cooldown = (enemy.bounce_cooldown - dt).max(0.0);
        if enemy.blink_cooldown > 0.0 {
            enemy.blink_cooldown = (enemy.blink_cooldown - dt).max(0.0);
        }
        if enemy.launch_grace > 0.0 {
            enemy.launch_grace = (enemy.launch_grace - dt).max(0.0);
        }
        if enemy.wall_splat_timer > 0.0 {
            enemy.wall_splat_timer = (enemy.wall_splat_timer - dt).max(0.0);
        }
        if enemy.stagger_immunity_timer > 0.0 {
            enemy.stagger_immunity_timer = (enemy.stagger_immunity_timer - dt).max(0.0);
        }
        if enemy.affix == EliteAffix::SupportAegis && !enemy.launched && enemy.glory_ready_timer <= 0.0
        {
            enemy.support_pulse_timer -= dt;
            if enemy.support_pulse_timer <= 0.0 {
                enemy.support_pulse_timer = cfg.elites.support_aegis_interval_secs;
                shockwaves.write(SpawnShockwave {
                    origin: pos.0 + Vec3::Y * 0.4,
                    max_radius: cfg.elites.support_aegis_radius_m * 0.75,
                    duration: 0.36,
                    style: ShockwaveStyle::VioletSiphon,
                });
            }
        }
        if enemy.affix == EliteAffix::Regenerating
            && !enemy.launched
            && enemy.glory_ready_timer <= 0.0
            && enemy.stagger_timer <= 0.0
            && enemy.armor_plates < enemy.max_armor_plates
        {
            enemy.plate_regen_timer += dt;
            if enemy.plate_regen_timer >= cfg.elites.regenerating_plate_interval_secs {
                enemy.plate_regen_timer = 0.0;
                enemy.armor_plates = (enemy.armor_plates + 1).min(enemy.max_armor_plates);
                shockwaves.write(SpawnShockwave {
                    origin: pos.0 + Vec3::Y * 0.4,
                    max_radius: 2.6,
                    duration: 0.28,
                    style: ShockwaveStyle::Lootbox,
                });
            }
        } else {
            enemy.plate_regen_timer = 0.0;
        }
        if buffed_entities.contains(&entity) {
            enemy.siphon_buff_timer = enemy.siphon_buff_timer.max(1.8);
        } else if enemy.siphon_buff_timer > 0.0 {
            enemy.siphon_buff_timer = (enemy.siphon_buff_timer - dt).max(0.0);
        }

        let frenzied_speed = if enemy.affix == EliteAffix::Frenzied {
            cfg.elites.frenzied_speed_mult
        } else {
            1.0
        };
        let aggro_mult = if enemy.affix == EliteAffix::Frenzied {
            base_aggro_mult * cfg.elites.frenzied_aggro_mult
        } else {
            base_aggro_mult
        };
        let speed_mult = base_speed_mult
            * support_mult
            * frenzied_speed
            * if enemy.siphon_buff_timer > 0.0 { 1.24 } else { 1.0 };

        let cur_pos = pos.0;
        let to_player_dist = (player_pos - cur_pos).length();
        let show_glory_aura = enemy.is_glory_executable(to_player_dist);

        if let Some(tele_ent) = enemy.telegraph_entity
            && let Ok(mut vis) = telegraph_q.get_mut(tele_ent)
        {
            let target = if !enemy.being_glory_killed
                && (enemy.windup_timer > 0.0 || enemy.charge_timer > 0.0)
            {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *vis != target {
                *vis = target;
            }
        }
        if let Some(aura_ent) = enemy.glory_aura_entity
            && let Ok(mut vis) = glory_aura_q.get_mut(aura_ent)
        {
            let target = if show_glory_aura {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *vis != target {
                *vis = target;
            }
        }

        // Bosses are steered by `boss_ai_and_lifecycle`
        if enemy.kind.is_boss() {
            continue;
        }

        if enemy.being_glory_killed || enemy.pinning_player {
            vel.0 = Vec3::ZERO;
            gravity.0 = 0.0;
            continue;
        }

        if enemy.pending_wall_shatter > 0.0 {
            vel.0 = Vec3::ZERO;
            gravity.0 = 0.0;
            enemy.anim_state = EnemyAnimState::RagdollWallSplat;
            continue;
        }

        // Active vertical support bracing, stack climbing, upper attack, or collapse owns enemy motion
        if vstate_opt.map(|v| v.owns_ai_motion()).unwrap_or(false) {
            continue;
        }

        if enemy.launched {
            enemy.anim_state = if enemy.wall_splat_timer > 0.0 {
                EnemyAnimState::RagdollWallSplat
            } else {
                EnemyAnimState::RagdollTumble
            };
            continue;
        }

        // Restore normal gravity once not launched (including 0.0 hover gravity for VolatileOrb & SiphonWeaver!)
        if enemy.kind.is_hovering() {
            gravity.0 = 0.0;
        } else {
            let base_g = enemy.kind.default_gravity_scale();
            gravity.0 = if low_g { base_g * 0.55 } else { base_g };
        }

        if enemy.glory_ready_timer > 0.0 {
            let prev = enemy.glory_ready_timer;
            enemy.glory_ready_timer = (enemy.glory_ready_timer - dt).max(0.0);
            enemy.stagger_timer = (enemy.stagger_timer - dt).max(0.0);
            enemy.anim_state = EnemyAnimState::GloryReady;
            vel.x *= (1.0 - dt * 6.5).max(0.0);
            vel.z *= (1.0 - dt * 6.5).max(0.0);
            if prev > 0.0 && enemy.glory_ready_timer <= 0.0 {
                if enemy.affix == EliteAffix::Juggernaut {
                    enemy.stagger_immunity_timer = cfg.elites.juggernaut_stagger_immunity_secs;
                } else if enemy.elite || enemy.kind == EnemyKind::Brute {
                    enemy.stagger_immunity_timer = cfg.enemies.heavy_stagger_immunity_secs;
                }
            }
            continue;
        }

        if enemy.stagger_timer > 0.0 {
            let prev = enemy.stagger_timer;
            enemy.stagger_timer = (enemy.stagger_timer - dt).max(0.0);
            enemy.anim_state = EnemyAnimState::Stagger;
            vel.x *= (1.0 - dt * 5.0).max(0.0);
            vel.z *= (1.0 - dt * 5.0).max(0.0);
            if prev > 0.0 && enemy.stagger_timer <= 0.0 {
                if enemy.affix == EliteAffix::Juggernaut {
                    enemy.stagger_immunity_timer = cfg.elites.juggernaut_stagger_immunity_secs;
                } else if enemy.elite || enemy.kind == EnemyKind::Brute {
                    enemy.stagger_immunity_timer = cfg.enemies.heavy_stagger_immunity_secs * 0.75;
                }
            }
            continue;
        }

        let to_player = player_pos - cur_pos;
        let to_player_horiz = Vec3::new(to_player.x, 0.0, to_player.z);
        let horiz_dist = to_player_horiz.length();
        let raw_seek_dir = if horiz_dist > 0.05 {
            to_player_horiz / horiz_dist
        } else {
            Vec3::NEG_Z
        };
        let offscreen_to_player = (-raw_seek_dir).dot(player_forward) < 0.05;
        let windup_awareness_bonus = if offscreen_to_player {
            offscreen_grace
        } else {
            0.0
        };
        let predicted_offset = (player_horiz_vel * lead_secs).clamp_length_max(7.5);
        let predicted_dir = Vec3::new(
            (player_pos.x + predicted_offset.x) - cur_pos.x,
            0.0,
            (player_pos.z + predicted_offset.z) - cur_pos.z,
        )
        .normalize_or_zero();
        let lead_dir = if predicted_dir.length_squared() > 0.01 {
            predicted_dir
        } else {
            raw_seek_dir
        };
        let seek_dir = if enemy.kind.is_hovering() {
            raw_seek_dir
        } else {
            terrain_nav_steer(layout, cur_pos, player_pos, raw_seek_dir, enemy.flank_sign)
        };

        // Elite Affix passive behaviors (Magnetic pull + PhaseBlink flank)
        if enemy.affix == EliteAffix::Magnetic
            && horiz_dist > 3.0
            && horiz_dist < 11.5
            && !player.is_dashing()
            && !player.pin_active
        {
            let pull_dir = -raw_seek_dir;
            let pull_strength = ((11.5 - horiz_dist) / 11.5) * 9.5 * dt;
            player_vel.x += pull_dir.x * pull_strength;
            player_vel.z += pull_dir.z * pull_strength;
        }
        if enemy.affix == EliteAffix::PhaseBlink
            && enemy.kind != EnemyKind::Phaser
            && enemy.blink_cooldown <= 0.0
            && horiz_dist > 7.0
            && horiz_dist < 24.0
            && !player.pin_active
        {
            enemy.blink_cooldown = 4.6 / aggro_mult;
            let lim = ARENA_HALF_SIZE - 5.0;
            let flank = Quat::from_rotation_y(enemy.flank_sign * 1.15) * (-player_forward);
            let tx = (player_pos.x + flank.x * 5.2).clamp(-lim, lim);
            let tz = (player_pos.z + flank.z * 5.2).clamp(-lim, lim);
            let ty = layout.ground_y_at(tx, tz) + if enemy.kind.is_hovering() { 2.2 } else { 1.05 };
            shockwaves.write(SpawnShockwave {
                origin: cur_pos,
                max_radius: 3.2,
                duration: 0.25,
                style: ShockwaveStyle::Overdrive,
            });
            pos.0 = Vec3::new(tx, ty, tz);
            vel.0 = Vec3::ZERO;
            sfx.write(PlaySfx::simple(SfxKind::PhaseBlink));
            continue;
        }

        // Aggressive Straggler Phase-Warp: whenever <=10 enemies remain and one is >38m away for >=1.2s,
        // immediately warp it into a 14m-24m flanking ring around the player so momentum never stalls!
        if total_active_enemies <= 10 && horiz_dist > 38.0 && !player.pin_active {
            enemy.far_straggler_timer += dt;
            if enemy.far_straggler_timer >= 1.2 {
                let flank_pt = layout.pick_flanking_ring_point(player_pos, 14.0, 24.0);
                let y_off = if enemy.kind.is_hovering() { 2.4 } else { 1.15 };
                let new_pos = Vec3::new(flank_pt.x, flank_pt.y + y_off, flank_pt.z);
                pos.0 = new_pos;
                vel.0 = Vec3::ZERO;
                enemy.stuck_timer = 0.0;
                enemy.far_straggler_timer = 0.0;
                enemy.last_progress_pos = new_pos;
                shockwaves.write(SpawnShockwave {
                    origin: flank_pt + Vec3::Y * 0.25,
                    max_radius: 3.6,
                    duration: 0.30,
                    style: ShockwaveStyle::Normal,
                });
                sfx.write(PlaySfx::pitched(SfxKind::PhaseBlink, 1.15, 0.38));
                continue;
            }
        } else {
            enemy.far_straggler_timer = 0.0;
        }

        // Stuck detection & auto-recovery for pursuing enemies (never permanently trapped behind ledges/ramps/corners)
        let actively_pursuing = !player.pin_active
            && enemy.windup_timer <= 0.0
            && enemy.attack_strike_timer <= 0.0
            && enemy.lunge_windup_timer <= 0.0
            && enemy.lunge_timer <= 0.0
            && enemy.charge_timer <= 0.0
            && horiz_dist > 3.2;
        if actively_pursuing {
            let moved_sq = Vec2::new(
                cur_pos.x - enemy.last_progress_pos.x,
                cur_pos.z - enemy.last_progress_pos.z,
            )
            .length_squared();
            if moved_sq >= 1.44 {
                enemy.stuck_timer = 0.0;
                enemy.last_progress_pos = cur_pos;
            } else {
                let prev_stuck = enemy.stuck_timer;
                enemy.stuck_timer += dt;
                // Stage 1 (1.3s): crisp vault hop + flip flank side to escape corners/ledges
                if !enemy.kind.is_hovering() && prev_stuck < 1.3 && enemy.stuck_timer >= 1.3 {
                    vel.y = vel.y.max(11.5);
                    enemy.flank_sign = -enemy.flank_sign;
                }
                // Stage 2 (3.4s): clean portal-redeploy into flanking combat ring!
                if enemy.stuck_timer >= 3.4 {
                    let safe_pt = layout.pick_flanking_ring_point(player_pos, 14.0, 24.0);
                    let y_off = if enemy.kind.is_hovering() { 2.4 } else { 1.15 };
                    let new_pos = Vec3::new(safe_pt.x, safe_pt.y + y_off, safe_pt.z);
                    pos.0 = new_pos;
                    vel.0 = Vec3::ZERO;
                    enemy.stuck_timer = 0.0;
                    enemy.far_straggler_timer = 0.0;
                    enemy.last_progress_pos = new_pos;
                    shockwaves.write(SpawnShockwave {
                        origin: safe_pt + Vec3::Y * 0.25,
                        max_radius: 3.4,
                        duration: 0.30,
                        style: ShockwaveStyle::Normal,
                    });
                    continue;
                }
            }
        } else {
            enemy.stuck_timer = 0.0;
            enemy.last_progress_pos = cur_pos;
        }

        let pos2 = Vec2::new(cur_pos.x, cur_pos.z);
        let cx = EnemyAiScratch::cell_coord(pos2.x);
        let cz = EnemyAiScratch::cell_coord(pos2.y);
        let sep_radius = if matches!(enemy.kind, EnemyKind::Brute | EnemyKind::Shieldbearer) {
            2.5
        } else {
            1.5
        };
        let sep_r2 = sep_radius * sep_radius;
        let mut sep = Vec2::ZERO;
        let min_x = cx.saturating_sub(1);
        let max_x = (cx + 1).min(AI_GRID_DIM - 1);
        let min_z = cz.saturating_sub(1);
        let max_z = (cz + 1).min(AI_GRID_DIM - 1);
        for gx in min_x..=max_x {
            for gz in min_z..=max_z {
                let bucket = &cells[EnemyAiScratch::cell_idx(gx, gz)];
                for &(other_e, other_p) in bucket {
                    if other_e == entity {
                        continue;
                    }
                    let diff_v = pos2 - other_p;
                    let d2 = diff_v.length_squared();
                    if d2 > 0.0001 && d2 < sep_r2 {
                        let d = d2.sqrt();
                        sep += (diff_v / d) * ((sep_radius - d) / sep_radius);
                    }
                }
            }
        }
        let sep3 = Vec3::new(sep.x, 0.0, sep.y);

        match enemy.kind {
            EnemyKind::Swarmer => {
                if enemy.lunge_windup_timer > 0.0 {
                    enemy.lunge_windup_timer -= dt;
                    vel.x *= (1.0 - dt * 10.0).max(0.0);
                    vel.z *= (1.0 - dt * 10.0).max(0.0);
                    enemy.lunge_dir = seek_dir;
                    enemy.anim_state = EnemyAnimState::Stagger;
                    rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));

                    if enemy.lunge_windup_timer <= 0.0 {
                        enemy.lunge_timer = 0.30;
                        let leap_speed = 23.5 * speed_mult;
                        vel.x = enemy.lunge_dir.x * leap_speed;
                        vel.z = enemy.lunge_dir.z * leap_speed;
                        vel.y = 5.2;
                        sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.45, 0.36));
                    }
                    continue;
                }

                if enemy.lunge_timer > 0.0 {
                    enemy.lunge_timer -= dt;
                    let leap_speed = 22.0 * speed_mult;
                    vel.x = enemy.lunge_dir.x * leap_speed;
                    vel.z = enemy.lunge_dir.z * leap_speed;
                    enemy.anim_state = EnemyAnimState::Flail;

                    if horiz_dist < 1.85
                        && to_player.y.abs() < 2.0
                        && !player.is_dashing()
                        && !player.pin_active
                    {
                        enemy.lunge_timer = 0.0;
                        enemy.attack_cooldown = 1.05 / aggro_mult;
                        if pin_globally_eligible
                            && !pin_requested_this_tick
                            && fastrand::f32() < 0.18
                        {
                            pin_requested_this_tick = true;
                            pin_requests.write(StartPinDownRequest {
                                attacker: entity,
                                attacker_kind: enemy.kind,
                            });
                            continue;
                        }
                        let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                        if player_hp.apply_damage(cfg.enemies.swarmer_dmg * dmg_mult, rel) {
                            player_took_hit = true;
                            if enemy.affix == EliteAffix::Vampiric {
                                enemy.siphon_buff_timer = 2.5;
                                enemy.armor_plates = (enemy.armor_plates + 1).min(enemy.max_armor_plates);
                            }
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                            cam_impulses.write(CameraImpulse {
                                recoil_pitch: 0.055,
                                recoil_roll: 0.055,
                                landing_dip: -0.10,
                                trauma: 0.42,
                            });
                        }
                    }
                    continue;
                }

                let flank_weight = ((horiz_dist - 3.8) / 10.0).clamp(0.0, 1.0);
                let flank_angle = enemy.flank_sign * 0.48 * flank_weight;
                let flanked_seek = Quat::from_rotation_y(flank_angle) * seek_dir;
                let avoid = spike_avoidance_steer(layout, cur_pos, 3.6);
                let steer = (flanked_seek + sep3 * 1.2 + avoid).normalize_or_zero();
                let speed = 12.8 * speed_mult;
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                enemy.anim_state = EnemyAnimState::Move;

                if steer.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-steer.x).atan2(-steer.z));
                }

                if (2.5..=5.4).contains(&horiz_dist)
                    && to_player.y.abs() < 2.4
                    && enemy.attack_cooldown <= 0.0
                    && active_melee_attackers < max_melee_slots
                    && !player.pin_active
                {
                    active_melee_attackers += 1;
                    enemy.lunge_windup_timer =
                        ((0.30 / aggro_mult).max(min_windup) + windup_awareness_bonus).min(0.48);
                    enemy.attack_cooldown = 1.55 / aggro_mult;
                    enemy.lunge_dir = lead_dir;
                } else if horiz_dist < 1.75
                    && to_player.y.abs() < 1.8
                    && enemy.attack_cooldown <= 0.0
                    && !player.is_dashing()
                    && !player.pin_active
                {
                    enemy.attack_cooldown = 0.85 / aggro_mult;
                    if pin_globally_eligible && !pin_requested_this_tick && fastrand::f32() < 0.18 {
                        pin_requested_this_tick = true;
                        pin_requests.write(StartPinDownRequest {
                            attacker: entity,
                            attacker_kind: enemy.kind,
                        });
                        continue;
                    }
                    let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                    if player_hp.apply_damage(cfg.enemies.swarmer_dmg * dmg_mult, rel) {
                        player_took_hit = true;
                        if enemy.affix == EliteAffix::Vampiric {
                            enemy.siphon_buff_timer = 2.5;
                            enemy.armor_plates = (enemy.armor_plates + 1).min(enemy.max_armor_plates);
                        }
                        stats.penalize_style_on_hit();
                        sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                        cam_impulses.write(CameraImpulse {
                            recoil_pitch: 0.045,
                            recoil_roll: 0.045,
                            landing_dip: -0.09,
                            trauma: 0.38,
                        });
                    }
                }
            }
            EnemyKind::Stalker => {
                // Fast flanking mantis hunter (15.5 m/s) with telegraphed long-range parryable pounce!
                if enemy.lunge_windup_timer > 0.0 {
                    enemy.lunge_windup_timer -= dt;
                    vel.x *= (1.0 - dt * 11.0).max(0.0);
                    vel.z *= (1.0 - dt * 11.0).max(0.0);
                    // Track predictive lead early in windup, then commit cleanly in final 0.18s for fair dodge/parry!
                    if enemy.lunge_windup_timer > 0.18 {
                        enemy.lunge_dir = lead_dir;
                    }
                    enemy.anim_state = EnemyAnimState::AttackWindup;
                    rot.0 = Quat::from_rotation_y((-enemy.lunge_dir.x).atan2(-enemy.lunge_dir.z));

                    if enemy.lunge_windup_timer <= 0.0 {
                        enemy.lunge_timer = 0.38;
                        let pounce_speed = 31.0 * speed_mult;
                        vel.x = enemy.lunge_dir.x * pounce_speed;
                        vel.z = enemy.lunge_dir.z * pounce_speed;
                        vel.y = 6.2;
                        sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.75, 0.55));
                    }
                    continue;
                }

                if enemy.lunge_timer > 0.0 {
                    enemy.lunge_timer -= dt;
                    let pounce_speed = 29.0 * speed_mult;
                    vel.x = enemy.lunge_dir.x * pounce_speed;
                    vel.z = enemy.lunge_dir.z * pounce_speed;
                    enemy.anim_state = EnemyAnimState::AttackStrike;

                    if horiz_dist < 2.05
                        && to_player.y.abs() < 2.2
                        && !player.is_dashing()
                        && !player.pin_active
                    {
                        enemy.lunge_timer = 0.0;
                        enemy.attack_cooldown = 1.25 / aggro_mult;
                        if pin_globally_eligible
                            && !pin_requested_this_tick
                            && fastrand::f32() < 0.18
                        {
                            pin_requested_this_tick = true;
                            pin_requests.write(StartPinDownRequest {
                                attacker: entity,
                                attacker_kind: enemy.kind,
                            });
                            continue;
                        }
                        let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                        if player_hp.apply_damage(cfg.enemies.stalker_pounce_dmg * dmg_mult, rel) {
                            player_took_hit = true;
                            if enemy.affix == EliteAffix::Vampiric {
                                enemy.siphon_buff_timer = 2.5;
                                enemy.armor_plates = (enemy.armor_plates + 1).min(enemy.max_armor_plates);
                            }
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                            cam_impulses.write(CameraImpulse {
                                recoil_pitch: 0.065,
                                recoil_roll: 0.07,
                                landing_dip: -0.11,
                                trauma: 0.48,
                            });
                        }
                    }
                    continue;
                }

                let flank_weight = ((horiz_dist - 4.0) / 9.0).clamp(0.0, 1.0);
                let flank_angle = enemy.flank_sign * 0.68 * flank_weight;
                let flanked_seek = Quat::from_rotation_y(flank_angle) * seek_dir;
                let avoid = spike_avoidance_steer(layout, cur_pos, 3.8);
                let steer = (flanked_seek + sep3 * 1.1 + avoid).normalize_or_zero();
                let speed = 15.5 * speed_mult;
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                enemy.anim_state = EnemyAnimState::Move;

                if steer.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-steer.x).atan2(-steer.z));
                }

                // Long-range 9.5m telegraphed predictive pounce!
                if (4.2..=9.8).contains(&horiz_dist)
                    && to_player.y.abs() < 3.0
                    && enemy.attack_cooldown <= 0.0
                    && active_melee_attackers < max_melee_slots
                    && !player.pin_active
                {
                    active_melee_attackers += 1;
                    enemy.lunge_windup_timer =
                        ((0.48 / aggro_mult.sqrt()).clamp(0.32, 0.50) + windup_awareness_bonus)
                            .min(0.62);
                    enemy.attack_cooldown = 1.9 / aggro_mult;
                    enemy.lunge_dir = lead_dir;
                    sfx.write(PlaySfx::pitched(SfxKind::BruteTelegraph, 1.95, 0.46));
                } else if horiz_dist < 1.85
                    && to_player.y.abs() < 1.9
                    && enemy.attack_cooldown <= 0.0
                    && !player.is_dashing()
                    && !player.pin_active
                {
                    enemy.attack_cooldown = 0.85 / aggro_mult;
                    if pin_globally_eligible && !pin_requested_this_tick && fastrand::f32() < 0.18 {
                        pin_requested_this_tick = true;
                        pin_requests.write(StartPinDownRequest {
                            attacker: entity,
                            attacker_kind: enemy.kind,
                        });
                        continue;
                    }
                    let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                    if player_hp.apply_damage(16.0 * dmg_mult, rel) {
                        player_took_hit = true;
                        stats.penalize_style_on_hit();
                        sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                    }
                }
            }
            EnemyKind::Shieldbearer => {
                // Armored phalanx: marches steadily facing the player, telegraphs parryable shield bash
                if enemy.windup_timer > 0.0 {
                    enemy.windup_timer -= dt;
                    vel.x *= (1.0 - dt * 9.0).max(0.0);
                    vel.z *= (1.0 - dt * 9.0).max(0.0);
                    enemy.charge_dir = seek_dir;
                    enemy.anim_state = EnemyAnimState::AttackWindup;
                    rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));
                    if enemy.windup_timer <= 0.0 {
                        enemy.attack_strike_timer = 0.34;
                        vel.x = enemy.charge_dir.x * 18.0 * speed_mult;
                        vel.z = enemy.charge_dir.z * 18.0 * speed_mult;
                        sfx.write(PlaySfx::pitched(SfxKind::ShieldBlock, 0.82, 0.72));
                    }
                    continue;
                }
                if enemy.attack_strike_timer > 0.0 {
                    enemy.attack_strike_timer -= dt;
                    enemy.anim_state = EnemyAnimState::AttackStrike;
                    if horiz_dist < 2.25
                        && to_player.y.abs() < 2.1
                        && !player.is_dashing()
                        && !player.pin_active
                    {
                        enemy.attack_strike_timer = 0.0;
                        enemy.attack_cooldown = 1.4 / aggro_mult;
                        if pin_globally_eligible
                            && !pin_requested_this_tick
                            && fastrand::f32() < 0.18
                        {
                            pin_requested_this_tick = true;
                            pin_requests.write(StartPinDownRequest {
                                attacker: entity,
                                attacker_kind: enemy.kind,
                            });
                            continue;
                        }
                        let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                        if player_hp.apply_damage(22.0 * dmg_mult, rel) {
                            player_took_hit = true;
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                            cam_impulses.write(CameraImpulse {
                                recoil_pitch: 0.08,
                                recoil_roll: 0.07,
                                landing_dip: -0.15,
                                trauma: 0.55,
                            });
                        }
                    }
                    continue;
                }

                let avoid = spike_avoidance_steer(layout, cur_pos, 4.0);
                // Coordinated defense: Shieldbearers actively step between the player and nearby Bombardiers/SiphonWeavers!
                let mut guard_steer = seek_dir;
                if enemy.shield_intact && horiz_dist > 5.5 && horiz_dist < 22.0 {
                    let mut best_ally: Option<(Vec3, f32)> = None;
                    for &(ally_e, ally_pos) in ranged_allies.iter() {
                        if ally_e == entity {
                            continue;
                        }
                        let d = cur_pos.distance(ally_pos);
                        if d < 12.0 && best_ally.map(|(_, bd)| d < bd).unwrap_or(true) {
                            best_ally = Some((ally_pos, d));
                        }
                    }
                    if let Some((ally_pos, _)) = best_ally {
                        let screen_pt = ally_pos.lerp(player_pos, 0.38);
                        let to_screen = Vec3::new(screen_pt.x - cur_pos.x, 0.0, screen_pt.z - cur_pos.z);
                        if to_screen.length_squared() > 2.25 {
                            guard_steer = (seek_dir * 0.45 + to_screen.normalize_or_zero() * 0.55)
                                .normalize_or_zero();
                        }
                    }
                }
                let steer = (guard_steer + sep3 * 0.75 + avoid).normalize_or_zero();
                let walk_speed = if enemy.shield_intact { 7.4 } else { 9.2 } * speed_mult;
                vel.x = steer.x * walk_speed;
                vel.z = steer.z * walk_speed;
                apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                enemy.anim_state = EnemyAnimState::Move;
                // Always face player while shield is intact so flanking works intuitively!
                let face = if enemy.shield_intact { seek_dir } else { steer };
                if face.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-face.x).atan2(-face.z));
                }

                if horiz_dist < 4.6
                    && to_player.y.abs() < 2.4
                    && enemy.attack_cooldown <= 0.0
                    && !player.pin_active
                {
                    enemy.windup_timer = (0.62 / aggro_mult.sqrt()).clamp(0.42, 0.65);
                    enemy.attack_cooldown = 2.0 / aggro_mult;
                }
            }
            EnemyKind::Bombardier => {
                // Keeps 18-28m range, plants tripod (`attack_windup`), fires glowing mortar shells!
                if enemy.windup_timer > 0.0 {
                    enemy.windup_timer -= dt;
                    vel.x *= (1.0 - dt * 10.0).max(0.0);
                    vel.z *= (1.0 - dt * 10.0).max(0.0);
                    enemy.anim_state = EnemyAnimState::AttackWindup;
                    rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));
                    if enemy.windup_timer <= 0.0 {
                        enemy.attack_strike_timer = 0.50;
                        enemy.attack_cooldown = (2.65 / aggro_mult).clamp(1.45, 2.85);
                        if let Some(assets) = assets.as_deref() {
                            // Predictive mortar lead (capped so changing direction/dashing cleanly dodges!)
                            let mortar_lead = (player_horiz_vel * 0.52).clamp_length_max(8.0);
                            let aim_x = (player_pos.x + mortar_lead.x + (fastrand::f32() - 0.5) * 1.8)
                                .clamp(-ARENA_HALF_SIZE + 4.0, ARENA_HALF_SIZE - 4.0);
                            let aim_z = (player_pos.z + mortar_lead.z + (fastrand::f32() - 0.5) * 1.8)
                                .clamp(-ARENA_HALF_SIZE + 4.0, ARENA_HALF_SIZE - 4.0);
                            let target_ground =
                                Vec3::new(aim_x, layout.ground_y_at(aim_x, aim_z), aim_z);
                            spawn_mortar_shell(
                                &mut commands,
                                assets,
                                cur_pos + Vec3::Y * 1.15,
                                target_ground,
                                1.18,
                                cfg.enemies.bombardier_mortar_dmg * dmg_mult,
                                4.5,
                                run_id,
                            );
                        }
                        sfx.write(PlaySfx::pitched(SfxKind::Explosion, 1.55, 0.52));
                    }
                    continue;
                }

                if enemy.attack_strike_timer > 0.0 {
                    enemy.attack_strike_timer -= dt;
                    vel.x *= (1.0 - dt * 8.0).max(0.0);
                    vel.z *= (1.0 - dt * 8.0).max(0.0);
                    enemy.anim_state = EnemyAnimState::AttackStrike;
                    continue;
                }

                let desired_dir = if horiz_dist < 12.0 && total_active_enemies > 3 {
                    -seek_dir
                } else if horiz_dist > 24.0 || total_active_enemies <= 3 {
                    seek_dir
                } else {
                    Quat::from_rotation_y(enemy.flank_sign * 1.45) * seek_dir
                };
                let avoid = spike_avoidance_steer(layout, cur_pos, 3.8);
                let steer = (desired_dir + sep3 * 0.9 + avoid).normalize_or_zero();
                let speed = 6.8 * speed_mult;
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                enemy.anim_state = if (14.0..=28.0).contains(&horiz_dist) {
                    EnemyAnimState::Idle
                } else {
                    EnemyAnimState::Move
                };
                rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));

                if horiz_dist < 2.35
                    && to_player.y.abs() < 2.1
                    && enemy.attack_cooldown <= 0.0
                    && !player.is_dashing()
                    && !player.pin_active
                {
                    enemy.attack_cooldown = 1.8 / aggro_mult;
                    if pin_globally_eligible && !pin_requested_this_tick && fastrand::f32() < 0.18 {
                        pin_requested_this_tick = true;
                        pin_requests.write(StartPinDownRequest {
                            attacker: entity,
                            attacker_kind: enemy.kind,
                        });
                        continue;
                    }
                    let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                    if player_hp.apply_damage(16.0 * dmg_mult, rel) {
                        player_took_hit = true;
                        stats.penalize_style_on_hit();
                        sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                        cam_impulses.write(CameraImpulse {
                            recoil_pitch: 0.06,
                            recoil_roll: 0.05,
                            landing_dip: -0.10,
                            trauma: 0.42,
                        });
                    }
                } else if (10.0..=38.0).contains(&horiz_dist)
                    && enemy.attack_cooldown <= 0.0
                    && !player.pin_active
                {
                    enemy.windup_timer = 0.85;
                    sfx.write(PlaySfx::pitched(SfxKind::SpawnTelegraph, 0.78, 0.55));
                }
            }
            EnemyKind::SiphonWeaver => {
                // Hovering support drone: orbits near allies / mid-range and channels violet buff tether
                let target_y = layout.ground_y_at(cur_pos.x, cur_pos.z) + 2.85;
                let desired_dir = if horiz_dist < 10.0 && total_active_enemies > 3 {
                    -seek_dir
                } else if horiz_dist > 20.0 || total_active_enemies <= 3 {
                    seek_dir
                } else {
                    Quat::from_rotation_y(enemy.flank_sign * 1.55) * seek_dir
                };
                let steer = (desired_dir + sep3 * 1.2).normalize_or_zero();
                let speed = 9.2 * speed_mult;
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                vel.y = (target_y - cur_pos.y) * 3.5;
                enemy.anim_state = EnemyAnimState::Move;
                rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));

                // Close-range defensive siphon latch when player rushes the weaver
                if horiz_dist < 2.55
                    && to_player.y.abs() < 2.5
                    && enemy.attack_cooldown <= 0.0
                    && !player.is_dashing()
                    && !player.pin_active
                {
                    enemy.attack_cooldown = 1.6 / aggro_mult;
                    if pin_globally_eligible && !pin_requested_this_tick && fastrand::f32() < 0.18 {
                        pin_requested_this_tick = true;
                        pin_requests.write(StartPinDownRequest {
                            attacker: entity,
                            attacker_kind: enemy.kind,
                        });
                        continue;
                    }
                    let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                    if player_hp.apply_damage(12.0 * dmg_mult, rel) {
                        player_took_hit = true;
                        stats.penalize_style_on_hit();
                        sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                    }
                }
            }
            EnemyKind::Brute => {
                if enemy.windup_timer > 0.0 {
                    enemy.windup_timer -= dt;
                    vel.x *= (1.0 - dt * 8.0).max(0.0);
                    vel.z *= (1.0 - dt * 8.0).max(0.0);
                    enemy.anim_state = EnemyAnimState::Windup;

                    if enemy.windup_timer > 0.18 {
                        enemy.charge_dir = lead_dir;
                    }
                    rot.0 = Quat::from_rotation_y((-enemy.charge_dir.x).atan2(-enemy.charge_dir.z));

                    if enemy.windup_timer <= 0.0 {
                        enemy.charge_timer = if enemy.elite { 0.72 } else { 0.60 };
                        sfx.write(PlaySfx::pitched(SfxKind::Dash, 0.55, 0.85));
                    }
                } else if enemy.charge_timer > 0.0 {
                    enemy.charge_timer -= dt;
                    let charge_speed = (if enemy.elite { 24.0 } else { 20.5 }) * speed_mult;
                    vel.x = enemy.charge_dir.x * charge_speed;
                    vel.z = enemy.charge_dir.z * charge_speed;
                    enemy.anim_state = EnemyAnimState::Move;

                    let mut charge_ended = enemy.charge_timer <= 0.0;

                    if horiz_dist < 2.25
                        && to_player.y.abs() < 2.5
                        && enemy.attack_cooldown <= 0.0
                        && !player.pin_active
                    {
                        enemy.attack_cooldown = 1.0 / aggro_mult;
                        enemy.charge_timer = 0.0;
                        if pin_globally_eligible
                            && !pin_requested_this_tick
                            && fastrand::f32() < 0.18
                        {
                            pin_requested_this_tick = true;
                            pin_requests.write(StartPinDownRequest {
                                attacker: entity,
                                attacker_kind: enemy.kind,
                            });
                            continue;
                        }
                        charge_ended = true;
                        let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                        let dmg = (if enemy.elite {
                            cfg.enemies.brute_elite_charge_dmg
                        } else {
                            cfg.enemies.brute_charge_dmg
                        }) * dmg_mult;
                        if player_hp.apply_damage(dmg, rel) {
                            player_took_hit = true;
                            if enemy.affix == EliteAffix::Vampiric {
                                enemy.siphon_buff_timer = 2.5;
                                enemy.armor_plates = (enemy.armor_plates + 1).min(enemy.max_armor_plates);
                            }
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                            cam_impulses.write(CameraImpulse {
                                recoil_pitch: 0.09,
                                recoil_roll: 0.09,
                                landing_dip: -0.18,
                                trauma: 0.62,
                            });
                        }
                    }

                    if charge_ended {
                        let slam_pos = Vec3::new(cur_pos.x, cur_pos.y - 0.9, cur_pos.z);
                        shockwaves.write(SpawnShockwave {
                            origin: slam_pos,
                            max_radius: if enemy.elite { 6.6 } else { 5.4 },
                            duration: 0.34,
                            style: ShockwaveStyle::Overdrive,
                        });
                        sfx.write(PlaySfx::pitched(SfxKind::OverdriveSlam, 0.82, 0.68));
                        if horiz_dist < 5.2
                            && to_player.y.abs() < 2.1
                            && player.grounded
                            && !player.pin_active
                        {
                            let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                            if player_hp.apply_damage(20.0 * dmg_mult, rel) {
                                player_took_hit = true;
                                stats.penalize_style_on_hit();
                                sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                                cam_impulses.write(CameraImpulse {
                                    recoil_pitch: 0.07,
                                    recoil_roll: 0.05,
                                    landing_dip: -0.15,
                                    trauma: 0.52,
                                });
                            }
                        }
                    }
                } else {
                    let walk_speed = (if enemy.elite { 7.6 } else { 6.2 }) * speed_mult;
                    let avoid = spike_avoidance_steer(layout, cur_pos, 4.4);
                    let steer = (seek_dir + sep3 * 0.65 + avoid).normalize_or_zero();
                    vel.x = steer.x * walk_speed;
                    vel.z = steer.z * walk_speed;
                    apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                    enemy.anim_state = EnemyAnimState::Move;
                    if steer.length_squared() > 0.01 {
                        rot.0 = Quat::from_rotation_y((-steer.x).atan2(-steer.z));
                    }

                    if horiz_dist < 15.5
                        && enemy.attack_cooldown <= 0.0
                        && active_melee_attackers < max_melee_slots
                        && !player.pin_active
                    {
                        active_melee_attackers += 1;
                        enemy.windup_timer = (((if enemy.elite { 0.56 } else { 0.68 })
                            / aggro_mult.sqrt())
                            .max(0.38)
                            + windup_awareness_bonus)
                            .min(0.78);
                        enemy.attack_cooldown = 2.1 / aggro_mult;
                        enemy.charge_dir = lead_dir;
                        sfx.write(PlaySfx::pitched(
                            SfxKind::BruteTelegraph,
                            if enemy.elite { 0.85 } else { 1.0 },
                            0.78,
                        ));
                    }
                }
            }
            EnemyKind::VolatileOrb => {
                let speed = 10.5 * speed_mult;
                let avoid = spike_avoidance_steer(layout, cur_pos, 3.0);
                let steer = (seek_dir + sep3 * 1.0 + avoid).normalize_or_zero();
                let target_y = (player_pos.y + 0.6).clamp(1.2, 6.2);
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                vel.y = (target_y - cur_pos.y) * 3.8;

                if steer.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-steer.x).atan2(-steer.z));
                }

                if enemy.critical_fuse > 0.0 {
                    enemy.anim_state = EnemyAnimState::Critical;
                    enemy.critical_fuse = (enemy.critical_fuse - dt).max(0.0001);
                    if horiz_dist < 2.25
                        && to_player.y.abs() < 2.2
                        && enemy.attack_cooldown <= 0.0
                        && !player.pin_active
                    {
                        enemy.attack_cooldown = 0.9;
                        if pin_globally_eligible
                            && !pin_requested_this_tick
                            && fastrand::f32() < 0.18
                        {
                            pin_requested_this_tick = true;
                            enemy.critical_fuse = 0.0;
                            pin_requests.write(StartPinDownRequest {
                                attacker: entity,
                                attacker_kind: enemy.kind,
                            });
                            continue;
                        }
                    }
                } else if horiz_dist < 3.8 && to_player.y.abs() < 2.8 && !player.pin_active {
                    enemy.critical_fuse = (0.58 / aggro_mult.sqrt()).clamp(0.38, 0.62);
                    enemy.anim_state = EnemyAnimState::Critical;
                    sfx.write(PlaySfx::pitched(SfxKind::BruteTelegraph, 1.75, 0.55));
                    sfx.write(PlaySfx::pitched(SfxKind::GloryReadyPing, 1.15, 0.50));
                } else {
                    enemy.anim_state = EnemyAnimState::Move;
                }
            }
            EnemyKind::Splitter => {
                // Armored bi-pod rusher: telegraphed parryable forward ram; splits into 2 Swarmers if shattered without Glory Kill!
                if enemy.windup_timer > 0.0 {
                    enemy.windup_timer -= dt;
                    vel.x *= (1.0 - dt * 10.0).max(0.0);
                    vel.z *= (1.0 - dt * 10.0).max(0.0);
                    enemy.charge_dir = seek_dir;
                    enemy.anim_state = EnemyAnimState::AttackWindup;
                    rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));
                    if enemy.windup_timer <= 0.0 {
                        enemy.attack_strike_timer = 0.36;
                        let rush = 22.0 * speed_mult;
                        vel.x = enemy.charge_dir.x * rush;
                        vel.z = enemy.charge_dir.z * rush;
                        sfx.write(PlaySfx::pitched(SfxKind::Dash, 0.92, 0.55));
                    }
                    continue;
                }
                if enemy.attack_strike_timer > 0.0 {
                    enemy.attack_strike_timer -= dt;
                    enemy.anim_state = EnemyAnimState::AttackStrike;
                    if horiz_dist < 2.2
                        && to_player.y.abs() < 2.1
                        && !player.is_dashing()
                        && !player.pin_active
                    {
                        enemy.attack_strike_timer = 0.0;
                        enemy.attack_cooldown = 1.45 / aggro_mult;
                        let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                        if player_hp.apply_damage(18.0 * dmg_mult, rel) {
                            player_took_hit = true;
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                            cam_impulses.write(CameraImpulse {
                                recoil_pitch: 0.06,
                                recoil_roll: 0.05,
                                landing_dip: -0.11,
                                trauma: 0.45,
                            });
                            if enemy.affix == EliteAffix::Vampiric {
                                enemy.siphon_buff_timer = 2.0;
                            }
                        }
                    }
                    continue;
                }

                let avoid = spike_avoidance_steer(layout, cur_pos, 3.8);
                let steer = (seek_dir + sep3 * 0.95 + avoid).normalize_or_zero();
                let speed = 10.4 * speed_mult;
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                enemy.anim_state = EnemyAnimState::Move;
                if steer.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-steer.x).atan2(-steer.z));
                }
                if horiz_dist < 6.2
                    && to_player.y.abs() < 2.5
                    && enemy.attack_cooldown <= 0.0
                    && !player.pin_active
                {
                    enemy.windup_timer = (0.50 / aggro_mult.sqrt()).clamp(0.32, 0.52);
                    enemy.attack_cooldown = 1.9 / aggro_mult;
                    sfx.write(PlaySfx::pitched(SfxKind::BruteTelegraph, 1.35, 0.48));
                }
            }
            EnemyKind::Phaser => {
                // Void assassin: telegraphs & phase-blinks behind the player into a parryable slash!
                if enemy.windup_timer > 0.0 {
                    enemy.windup_timer -= dt;
                    vel.x *= (1.0 - dt * 11.0).max(0.0);
                    vel.z *= (1.0 - dt * 11.0).max(0.0);
                    enemy.charge_dir = seek_dir;
                    enemy.anim_state = EnemyAnimState::AttackWindup;
                    rot.0 = Quat::from_rotation_y((-seek_dir.x).atan2(-seek_dir.z));
                    if enemy.windup_timer <= 0.0 {
                        enemy.attack_strike_timer = 0.30;
                        let dash_spd = 26.0 * speed_mult;
                        vel.x = enemy.charge_dir.x * dash_spd;
                        vel.z = enemy.charge_dir.z * dash_spd;
                        sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.65, 0.55));
                    }
                    continue;
                }
                if enemy.attack_strike_timer > 0.0 {
                    enemy.attack_strike_timer -= dt;
                    enemy.anim_state = EnemyAnimState::AttackStrike;
                    if horiz_dist < 2.3
                        && to_player.y.abs() < 2.2
                        && !player.is_dashing()
                        && !player.pin_active
                    {
                        enemy.attack_strike_timer = 0.0;
                        enemy.attack_cooldown = 1.5 / aggro_mult;
                    let rel = compute_damage_angle(-seek_dir, player_forward, player_right);
                    if player_hp.apply_damage(cfg.enemies.phaser_slash_dmg * dmg_mult, rel) {
                        player_took_hit = true;
                        if enemy.affix == EliteAffix::Vampiric {
                            enemy.siphon_buff_timer = 2.5;
                            enemy.armor_plates = (enemy.armor_plates + 1).min(enemy.max_armor_plates);
                        }
                        stats.penalize_style_on_hit();
                        sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                        cam_impulses.write(CameraImpulse {
                            recoil_pitch: 0.07,
                            recoil_roll: 0.07,
                            landing_dip: -0.10,
                            trauma: 0.48,
                        });
                    }
                    }
                    continue;
                }

                // Teleport behind player when at mid-range!
                if enemy.blink_cooldown <= 0.0
                    && (5.8..=26.0).contains(&horiz_dist)
                    && !player.pin_active
                {
                    enemy.blink_cooldown = (4.2 / aggro_mult).clamp(2.4, 4.5);
                    let lim = ARENA_HALF_SIZE - 5.0;
                    let behind = (-player_forward + player_right * (enemy.flank_sign * 0.35))
                        .normalize_or_zero();
                    let tx = (player_pos.x + behind.x * 3.8).clamp(-lim, lim);
                    let tz = (player_pos.z + behind.z * 3.8).clamp(-lim, lim);
                    let ty = layout.ground_y_at(tx, tz) + 0.96;
                    shockwaves.write(SpawnShockwave {
                        origin: cur_pos,
                        max_radius: 3.4,
                        duration: 0.28,
                        style: ShockwaveStyle::Overdrive,
                    });
                    pos.0 = Vec3::new(tx, ty, tz);
                    vel.0 = Vec3::ZERO;
                    let face = Vec3::new(player_pos.x - tx, 0.0, player_pos.z - tz)
                        .normalize_or_zero();
                    rot.0 = Quat::from_rotation_y((-face.x).atan2(-face.z));
                    // Teleport to readable flank behind player with clear windup (never zero-notice offscreen hit)
                    enemy.windup_timer =
                        ((0.52 / aggro_mult.sqrt()).clamp(0.38, 0.56) + offscreen_grace).min(0.70);
                    enemy.attack_cooldown = 1.8 / aggro_mult;
                    sfx.write(PlaySfx::simple(SfxKind::PhaseBlink));
                    shockwaves.write(SpawnShockwave {
                        origin: Vec3::new(tx, ty, tz),
                        max_radius: 4.0,
                        duration: 0.30,
                        style: ShockwaveStyle::Cryo,
                    });
                    continue;
                }

                let flank = Quat::from_rotation_y(enemy.flank_sign * 0.72) * seek_dir;
                let avoid = spike_avoidance_steer(layout, cur_pos, 3.6);
                let steer = (flank + sep3 * 1.1 + avoid).normalize_or_zero();
                let speed = 13.6 * speed_mult;
                vel.x = steer.x * speed;
                vel.z = steer.z * speed;
                apply_enemy_ramp_climb_assist(layout, cur_pos, &mut vel);
                enemy.anim_state = EnemyAnimState::Move;
                if steer.length_squared() > 0.01 {
                    rot.0 = Quat::from_rotation_y((-steer.x).atan2(-steer.z));
                }
                if horiz_dist < 3.6 && enemy.attack_cooldown <= 0.0 && !player.pin_active {
                    enemy.windup_timer = (0.45 / aggro_mult.sqrt()).clamp(0.30, 0.48);
                    enemy.attack_cooldown = 1.6 / aggro_mult;
                }
            }
            EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => {}
        }
    }

    // Volatile Blood Cursed Relic: taking damage triggers a massive retaliation radial blast!
    if player_took_hit && volatile_blood {
        blasts.write(RadialBlastMessage {
            origin: player_pos,
            radius: 9.5,
            speed: 52.0,
            launches_brutes: true,
            style: ShockwaveStyle::BloodMist,
            play_explosion_sfx: true,
            chain_depth: 1,
            source: BlastSource::VolatileOrb,
            is_overdrive: false,
        });
    }
}

/// Multi-phase Boss AI (Iron Warden & Ricochet Overlord):
/// - Phase 1 -> Phase 2 transition at 50% HP (`phase_transition` + radial shockwave + `BossRoar`)
/// - Telegraphed `windup_slam` & `windup_barrage` patterns
/// - Enters `stagger_glory_ready` at <= 15% HP for `gk_boss_finisher`
/// - Drops a guaranteed `RelicPedestal` on defeat!
#[allow(clippy::too_many_arguments)]
fn boss_ai_and_lifecycle(
    time: Res<Time>,
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mut stats: ResMut<RunStats>,
    mut player_q: Query<(&Position, &LinearVelocity, &Player, &mut PlayerHealth), Without<Enemy>>,
    mut boss_q: Query<(
        Entity,
        &mut Enemy,
        &mut BossHealth,
        &Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut GravityScale,
    )>,
    mut sfx: MessageWriter<PlaySfx>,
    mut cam_impulses: MessageWriter<CameraImpulse>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut sparks: MessageWriter<SpawnSparks>,
    mut relic_writer: MessageWriter<SpawnRelicPedestalRequest>,
) {
    let Ok((player_pos_comp, player_vel, player, mut player_hp)) = player_q.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    let cfg = crate::balance::BalanceConfig::default();
    let player_pos = player_pos_comp.0;
    let player_horiz_vel = Vec3::new(player_vel.x, 0.0, player_vel.z);
    let player_forward = player.horizontal_forward();
    let player_right = player.horizontal_right();
    let fortify_dr = if player.fortify_timer > 0.0 {
        cfg.player.bastion_fortify_dr
    } else {
        0.0
    };
    let fortify_dmg_mult =
        crate::balance::effective_dr_mult(fortify_dr, cfg.player.max_damage_resistance);
    let dmg_mult = stats.difficulty.damage_mult()
        * SelectedOverclock::damage_mult(stats.overclock_tier)
        * cfg.wave_damage_mult(stats.wave)
        * upgrades.incoming_damage_mult()
        * fortify_dmg_mult;
    let apex_oc = SelectedOverclock::apex_final_phase(stats.overclock_tier);
    let run_id = stats.run_id;

    for (entity, mut enemy, mut boss, pos_comp, mut rot, mut vel, mut gravity) in &mut boss_q {
        let cur_pos = pos_comp.0;
        if enemy.being_glory_killed {
            vel.0 = Vec3::ZERO;
            continue;
        }

        // Death animation -> despawn & guarantee Relic Pedestal drop
        if boss.dying {
            vel.0 = Vec3::ZERO;
            enemy.anim_state = EnemyAnimState::BossDeath;
            boss.death_timer -= dt;
            if boss.death_timer <= 0.0 {
                if !boss.relic_dropped {
                    boss.relic_dropped = true;
                    let drop_pos = Vec3::new(
                        cur_pos.x,
                        layout.ground_y_at(cur_pos.x, cur_pos.z),
                        cur_pos.z,
                    );
                    relic_writer.write(SpawnRelicPedestalRequest { position: drop_pos });
                }
                commands.entity(entity).try_despawn();
            }
            continue;
        }

        // Handle 0 HP kill (if defeated via blasts/wall-slams instead of Glory Kill)
        if boss.current <= 0.0 {
            boss.dying = true;
            boss.death_timer = 1.65;
            enemy.anim_state = EnemyAnimState::BossDeath;
            stats.bosses_defeated += 1;
            stats.register_kill(enemy.score_value, 3);
            sfx.write(PlaySfx::simple(SfxKind::BossRoar));
            shockwaves.write(SpawnShockwave {
                origin: cur_pos,
                max_radius: 13.0,
                duration: 0.55,
                style: ShockwaveStyle::BossPhase,
            });
            sparks.write(SpawnSparks::blood(cur_pos, Vec3::Y * 14.0, 20));
            if !boss.relic_dropped {
                boss.relic_dropped = true;
                let drop_pos = Vec3::new(
                    cur_pos.x,
                    layout.ground_y_at(cur_pos.x, cur_pos.z),
                    cur_pos.z,
                );
                relic_writer.write(SpawnRelicPedestalRequest { position: drop_pos });
            }
            continue;
        }

        // Tick boss stagger resistance, weak-point expose, and damage ICD timers
        if boss.stagger_resist_timer > 0.0 {
            boss.stagger_resist_timer = (boss.stagger_resist_timer - dt).max(0.0);
        }
        if boss.blast_damage_icd > 0.0 {
            boss.blast_damage_icd = (boss.blast_damage_icd - dt).max(0.0);
        }
        if boss.wall_slam_icd > 0.0 {
            boss.wall_slam_icd = (boss.wall_slam_icd - dt).max(0.0);
        }
        if boss.weakpoint_exposed_timer > 0.0 {
            boss.weakpoint_exposed_timer = (boss.weakpoint_exposed_timer - dt).max(0.0);
            if boss.weakpoint_exposed_timer <= 0.0 && !boss.is_lethal_executable() {
                boss.stagger = 0.0;
                boss.stagger_resist_timer = cfg.bosses.post_stagger_resist_secs;
                enemy.glory_ready_timer = 0.0;
            }
        }

        // At <= 18% HP, automatically keep Boss in lethal Glory-Ready state for dramatic gk_boss_finisher!
        if boss.is_lethal_executable() && enemy.glory_ready_timer <= 0.0 && !enemy.launched {
            boss.stagger = boss.stagger_max;
            if enemy.enter_glory_ready(8.0 + records.bonus_glory_window_secs()) {
                sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
            }
        } else if boss.weakpoint_exposed_timer <= 0.0
            && enemy.glory_ready_timer <= 0.0
            && enemy.stagger_timer <= 0.0
            && boss.stagger > 0.0
        {
            boss.stagger = (boss.stagger - 4.5 * dt).max(0.0);
        }

        // Phase 2 / Phase 3 transition animation + radial shockwave (+ tactical Phase 3 escort call-in)
        if boss.phase_transition_timer > 0.0 {
            let prev = boss.phase_transition_timer;
            boss.phase_transition_timer = (boss.phase_transition_timer - dt).max(0.0);
            vel.x *= (1.0 - dt * 8.0).max(0.0);
            vel.z *= (1.0 - dt * 8.0).max(0.0);
            enemy.anim_state = EnemyAnimState::BossPhaseTransition;
            let trigger_t = if boss.phase >= 3 { 1.0 } else { 1.70 };
            if prev > trigger_t && boss.phase_transition_timer <= trigger_t {
                sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                shockwaves.write(SpawnShockwave {
                    origin: cur_pos,
                    max_radius: 14.0,
                    duration: 0.55,
                    style: ShockwaveStyle::BossPhase,
                });
                cam_impulses.write(CameraImpulse {
                    recoil_pitch: 0.09,
                    recoil_roll: 0.0,
                    landing_dip: -0.22,
                    trauma: 0.72,
                });
                if boss.phase >= 3 && !boss.escort_called_p3 {
                    boss.escort_called_p3 = true;
                    if let Some(assets) = assets.as_deref() {
                        let escort_kinds = if stats.wave >= 12 || apex_oc {
                            [EnemyKind::Stalker, EnemyKind::Phaser, EnemyKind::Swarmer]
                        } else {
                            [EnemyKind::Swarmer, EnemyKind::Stalker, EnemyKind::Swarmer]
                        };
                        for k in escort_kinds {
                            let pt = layout.pick_flanking_ring_point(player_pos, 15.0, 24.0);
                            spawn_enemy_telegraph(&mut commands, assets, k, false, pt, run_id);
                        }
                    }
                }
            }
            continue;
        }

        if enemy.launched {
            enemy.anim_state = EnemyAnimState::RagdollTumble;
            continue;
        }

        // Restore normal gravity once not launched (especially 0.0 hover gravity for RicochetOverlord & CryoArchon!)
        gravity.0 = enemy.kind.default_gravity_scale();

        // Hovering bosses float smoothly above arena ground
        if matches!(
            enemy.kind,
            EnemyKind::RicochetOverlord | EnemyKind::CryoArchon
        ) {
            let hover_h = if enemy.kind == EnemyKind::CryoArchon {
                2.6
            } else {
                2.4
            };
            let target_y = layout.ground_y_at(cur_pos.x, cur_pos.z) + hover_h;
            vel.y = (target_y - cur_pos.y) * 3.5;
        }

        if enemy.glory_ready_timer > 0.0 {
            enemy.glory_ready_timer = (enemy.glory_ready_timer - dt).max(0.0);
            enemy.anim_state = EnemyAnimState::GloryReady;
            vel.x *= (1.0 - dt * 6.0).max(0.0);
            vel.z *= (1.0 - dt * 6.0).max(0.0);
            continue;
        }

        if enemy.stagger_timer > 0.0 {
            enemy.stagger_timer = (enemy.stagger_timer - dt).max(0.0);
            enemy.anim_state = EnemyAnimState::GloryReady;
            vel.x *= (1.0 - dt * 5.0).max(0.0);
            vel.z *= (1.0 - dt * 5.0).max(0.0);
            continue;
        }

        let to_player = player_pos - cur_pos;
        let to_horiz = Vec3::new(to_player.x, 0.0, to_player.z);
        let horiz_dist = to_horiz.length();
        let raw_seek = if horiz_dist > 0.05 {
            to_horiz / horiz_dist
        } else {
            Vec3::NEG_Z
        };
        let seek_dir = if enemy.kind.is_hovering() {
            raw_seek
        } else {
            terrain_nav_steer(&layout, cur_pos, player_pos, raw_seek, enemy.flank_sign)
        };
        rot.0 = Quat::from_rotation_y((-raw_seek.x).atan2(-raw_seek.z));

        let phase_speed = match boss.phase {
            3.. => 1.38,
            2 => 1.22,
            _ => 1.0,
        };
        let oc_cd_mult = if stats.overclock_tier >= 2 { 0.88 } else { 1.0 };

        // Active Boss Attack Patterns
        match boss.attack_kind {
            BossAttackKind::Slam => {
                boss.attack_timer -= dt;
                enemy.windup_timer = boss.attack_timer.max(0.0);
                let slam_advance = if boss.phase >= 3 { 7.6 } else { 5.8 };
                vel.x = seek_dir.x * slam_advance * phase_speed;
                vel.z = seek_dir.z * slam_advance * phase_speed;
                if !enemy.kind.is_hovering() {
                    apply_enemy_ramp_climb_assist(&layout, cur_pos, &mut vel);
                }
                enemy.anim_state = EnemyAnimState::BossWindupSlam;
                if boss.attack_timer <= 0.0 {
                    boss.attack_kind = BossAttackKind::None;
                    let base_cd = match boss.phase {
                        3.. => 1.25,
                        2 => 1.55,
                        _ => 2.15,
                    };
                    enemy.attack_cooldown = base_cd * oc_cd_mult;
                    let slam_radius = match enemy.kind {
                        EnemyKind::ApexColossus => match boss.phase {
                            3.. => 14.6,
                            2 => 13.4,
                            _ => 11.0,
                        },
                        EnemyKind::CryoArchon => match boss.phase {
                            3.. => 13.0,
                            2 => 12.0,
                            _ => 9.8,
                        },
                        _ => match boss.phase {
                            3.. => 12.6,
                            2 => 11.5,
                            _ => 9.4,
                        },
                    };
                    let slam_style = if enemy.kind == EnemyKind::CryoArchon {
                        ShockwaveStyle::Cryo
                    } else {
                        ShockwaveStyle::BossPhase
                    };
                    shockwaves.write(SpawnShockwave {
                        origin: Vec3::new(
                            cur_pos.x,
                            layout.ground_y_at(cur_pos.x, cur_pos.z) + 0.25,
                            cur_pos.z,
                        ),
                        max_radius: slam_radius,
                        duration: 0.44,
                        style: slam_style,
                    });
                    sfx.write(PlaySfx::pitched(SfxKind::OverdriveSlam, 0.68, 0.95));
                    cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.08,
                        recoil_roll: 0.0,
                        landing_dip: -0.20,
                        trauma: 0.58,
                    });
                    // Cryo Archon Phase 2+ leaves a Cryo Mine near the impact ring!
                    if enemy.kind == EnemyKind::CryoArchon
                        && boss.phase >= 2
                        && let Some(assets) = assets.as_deref()
                    {
                        let mx = (cur_pos.x + raw_seek.x * 5.0)
                            .clamp(-ARENA_HALF_SIZE + 8.0, ARENA_HALF_SIZE - 8.0);
                        let mz = (cur_pos.z + raw_seek.z * 5.0)
                            .clamp(-ARENA_HALF_SIZE + 8.0, ARENA_HALF_SIZE - 8.0);
                        let mp = Vec3::new(mx, layout.ground_y_at(mx, mz), mz);
                        spawn_cryo_mine(&mut commands, assets, mp, run_id);
                    }
                    if horiz_dist <= slam_radius
                        && to_player.y.abs() < 3.2
                        && !player.is_dashing()
                        && !player.pin_active
                    {
                        let rel = compute_damage_angle(-raw_seek, player_forward, player_right);
                        let base_dmg = if enemy.kind == EnemyKind::ApexColossus {
                            cfg.bosses.apex_slam_dmg
                        } else {
                            cfg.bosses.boss_slam_dmg
                        };
                        if player_hp.apply_damage(base_dmg * dmg_mult, rel) {
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                        }
                    }
                }
                continue;
            }
            BossAttackKind::Barrage => {
                boss.attack_timer -= dt;
                enemy.windup_timer = boss.attack_timer.max(0.0);
                vel.x *= (1.0 - dt * 6.0).max(0.0);
                vel.z *= (1.0 - dt * 6.0).max(0.0);
                enemy.anim_state = EnemyAnimState::BossWindupBarrage;

                if boss.barrage_shots > 0 {
                    boss.barrage_shot_cd -= dt;
                    if boss.barrage_shot_cd <= 0.0 {
                        boss.barrage_shots -= 1;
                        boss.barrage_shot_cd = if boss.phase >= 3 { 0.20 } else { 0.24 };
                        if let Some(assets) = assets.as_deref() {
                            let lead = (player_horiz_vel * 0.45).clamp_length_max(7.0);
                            let spread = Vec3::new(
                                (fastrand::f32() - 0.5) * 5.4,
                                0.0,
                                (fastrand::f32() - 0.5) * 5.4,
                            );
                            let tp = player_pos + lead + spread;
                            let cx = tp.x.clamp(-ARENA_HALF_SIZE + 4.0, ARENA_HALF_SIZE - 4.0);
                            let cz = tp.z.clamp(-ARENA_HALF_SIZE + 4.0, ARENA_HALF_SIZE - 4.0);
                            let target_ground = Vec3::new(cx, layout.ground_y_at(cx, cz), cz);
                            spawn_mortar_shell(
                                &mut commands,
                                assets,
                                cur_pos + Vec3::Y * 1.4,
                                target_ground,
                                1.12,
                                cfg.bosses.boss_barrage_dmg * dmg_mult,
                                4.3,
                                run_id,
                            );
                        }
                        sfx.write(PlaySfx::pitched(SfxKind::Explosion, 1.4, 0.45));
                    }
                }

                if boss.attack_timer <= 0.0 {
                    boss.attack_kind = BossAttackKind::None;
                    let base_cd = match boss.phase {
                        3.. => 1.45,
                        2 => 1.75,
                        _ => 2.45,
                    };
                    enemy.attack_cooldown = base_cd * oc_cd_mult;
                }
                continue;
            }
            BossAttackKind::None => {}
        }

        // Pursuit & pattern selection
        let move_speed = match enemy.kind {
            EnemyKind::RicochetOverlord => 9.2,
            EnemyKind::CryoArchon => 9.8,
            EnemyKind::ApexColossus => 7.2,
            _ => 7.6,
        } * phase_speed;
        let avoid = spike_avoidance_steer(&layout, cur_pos, 4.8);
        let steer = (seek_dir + avoid).normalize_or_zero();
        vel.x = steer.x * move_speed;
        vel.z = steer.z * move_speed;
        if !enemy.kind.is_hovering() {
            apply_enemy_ramp_climb_assist(&layout, cur_pos, &mut vel);
        }
        enemy.anim_state = if boss.phase >= 2 && horiz_dist > 26.0 {
            EnemyAnimState::BossIdlePhase2
        } else {
            EnemyAnimState::Move
        };

        if enemy.attack_cooldown <= 0.0 {
            if horiz_dist < 13.5 {
                boss.attack_kind = BossAttackKind::Slam;
                boss.attack_timer = match boss.phase {
                    3.. => 0.88,
                    2 => 1.02,
                    _ => 1.25,
                };
                sfx.write(PlaySfx::pitched(SfxKind::BruteTelegraph, 0.72, 0.85));
            } else {
                boss.attack_kind = BossAttackKind::Barrage;
                boss.attack_timer = if boss.phase >= 3 { 1.35 } else { 1.45 };
                let base_shots: u8 = match enemy.kind {
                    EnemyKind::ApexColossus => match boss.phase {
                        3.. => 7,
                        2 => 6,
                        _ => 4,
                    },
                    EnemyKind::CryoArchon => match boss.phase {
                        3.. => 6,
                        2 => 5,
                        _ => 3,
                    },
                    _ => match boss.phase {
                        3.. => 6,
                        2 => 5,
                        _ => 3,
                    },
                };
                boss.barrage_shots = if apex_oc && boss.phase >= 2 {
                    base_shots + 2
                } else {
                    base_shots
                };
                boss.barrage_shot_cd = if boss.phase >= 3 { 0.20 } else { 0.24 };
                sfx.write(PlaySfx::pitched(SfxKind::BossRoar, 1.15, 0.65));
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_mortar_shells(
    time: Res<Time>,
    mut commands: Commands,
    layout: Res<ArenaLayout>,
    upgrades: Res<ActiveUpgrades>,
    mut stats: ResMut<RunStats>,
    mut player_q: Query<(&Position, &Player, &mut PlayerHealth)>,
    mut boss_q: Query<(Entity, &Position, &mut Enemy, &mut BossHealth)>,
    mut shell_q: Query<(Entity, &mut MortarShell, &mut Transform), (Without<Player>, Without<Enemy>, Without<MortarTelegraphRing>)>,
    mut ring_q: Query<(Entity, &mut MortarTelegraphRing, &mut Transform), (Without<MortarShell>, Without<Player>, Without<Enemy>)>,
    mut blasts: MessageWriter<RadialBlastMessage>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut cam_impulses: MessageWriter<CameraImpulse>,
) {
    let dt = time.delta_secs();
    let cfg = crate::balance::BalanceConfig::default();
    let grav = 22.0f32;

    for (ring_e, mut ring, mut tf) in &mut ring_q {
        if !shell_q.contains(ring.shell) {
            commands.entity(ring_e).try_despawn();
            continue;
        }
        ring.timer = (ring.timer - dt).max(0.0);
        let pulse = 0.88 + (time.elapsed_secs() * 14.0).sin() * 0.14;
        let s = ring.max_radius * pulse * 0.92;
        tf.scale = Vec3::new(s, 0.22, s);
        tf.rotate_y(dt * 3.5);
    }

    let mut p_opt = player_q.single_mut().ok();

    for (entity, mut shell, mut tf) in &mut shell_q {
        shell.lifetime -= dt;
        shell.velocity.y -= grav * dt;
        tf.translation += shell.velocity * dt;

        let floor_y = layout.ground_y_at(tf.translation.x, tf.translation.z);
        let mut detonated = tf.translation.y <= floor_y + 0.35
            || shell.lifetime <= 0.0
            || tf.translation.x.abs() >= ARENA_HALF_SIZE - 0.5
            || tf.translation.z.abs() >= ARENA_HALF_SIZE - 0.5;

        // Reflected mortar shells deal strong, controlled direct hit damage & stagger to Bosses
        // without double-dipping both direct hit and radial blast on the same frame!
        if shell.reflected && !detonated {
            for (_, b_pos, mut b_enemy, mut b_hp) in &mut boss_q {
                if b_pos.0.distance(tf.translation) <= 2.8 {
                    detonated = true;
                    let deflector_mult = upgrades.deflector_mortar_boss_mult();
                    let dmg = cfg.bosses.reflected_mortar_dmg
                        * deflector_mult
                        * upgrades.boss_damage_mult();
                    let (p2, gk) = b_hp.apply_damage(dmg);
                    let staggered = b_hp.add_stagger(cfg.bosses.reflected_mortar_stagger);
                    // Prevent the detonation radial blast from double-hitting the same boss immediately
                    b_hp.blast_damage_icd = b_hp.blast_damage_icd.max(cfg.bosses.blast_damage_icd_secs);
                    if p2 {
                        sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                    }
                    if gk && b_enemy.enter_glory_ready(8.0) {
                        sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    } else if staggered && b_enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs) {
                        sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }
                    break;
                }
            }
        }

        if detonated {
            let pos = tf.translation;
            if let Some(te) = shell.telegraph_entity {
                commands.entity(te).try_despawn();
            }
            commands.entity(entity).try_despawn();

            if shell.reflected {
                let rad_mult = upgrades.deflector_mortar_radius_mult();
                blasts.write(RadialBlastMessage {
                    origin: pos,
                    radius: shell.blast_radius * 1.45 * rad_mult,
                    speed: 50.0,
                    launches_brutes: true,
                    style: ShockwaveStyle::Parry,
                    play_explosion_sfx: true,
                    chain_depth: 2,
                    source: BlastSource::VolatileOrb,
                    is_overdrive: false,
                });
            } else {
                shockwaves.write(SpawnShockwave {
                    origin: Vec3::new(pos.x, floor_y + 0.25, pos.z),
                    max_radius: shell.blast_radius,
                    duration: 0.35,
                    style: ShockwaveStyle::Explosion,
                });
                sfx.write(PlaySfx::pitched(SfxKind::Explosion, 1.15, 0.72));

                if let Some((ppos, player, ref mut hp)) = p_opt {
                    let dist = ppos.0.distance(pos);
                    if dist <= shell.blast_radius && !player.is_dashing() && !player.pin_active {
                        let rel = compute_damage_angle(
                            (pos - ppos.0).normalize_or_zero(),
                            player.horizontal_forward(),
                            player.horizontal_right(),
                        );
                        if hp.apply_damage(shell.damage, rel) {
                            stats.penalize_style_on_hit();
                            sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                            cam_impulses.write(CameraImpulse {
                                recoil_pitch: 0.08,
                                recoil_roll: 0.06,
                                landing_dip: -0.14,
                                trauma: 0.54,
                            });
                        }
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct SiphonTetherScratch {
    weavers: Vec<(Entity, Vec3)>,
    allies: Vec<(Entity, Vec3)>,
    existing_for_weaver: HashMap<Entity, Entity>,
}

fn update_siphon_tethers(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    stats: Res<RunStats>,
    enemy_q: Query<(Entity, &Transform, &Enemy)>,
    mut beam_q: Query<(Entity, &SiphonTetherBeam, &mut Transform, &mut Visibility), Without<Enemy>>,
    mut scratch: Local<SiphonTetherScratch>,
) {
    let Some(assets) = assets else {
        return;
    };

    let SiphonTetherScratch {
        weavers,
        allies,
        existing_for_weaver,
    } = &mut *scratch;
    weavers.clear();
    allies.clear();
    existing_for_weaver.clear();

    for (e, tf, enemy) in &enemy_q {
        if enemy.being_glory_killed || enemy.pinning_player {
            continue;
        }
        if enemy.kind == EnemyKind::SiphonWeaver {
            if !enemy.launched && enemy.glory_ready_timer <= 0.0 {
                weavers.push((e, tf.translation));
            }
        } else {
            allies.push((e, tf.translation));
        }
    }

    if weavers.is_empty() && beam_q.is_empty() {
        return;
    }

    for (beam_e, beam, _, mut vis) in &mut beam_q {
        if !enemy_q.contains(beam.weaver) {
            commands.entity(beam_e).try_despawn();
        } else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            existing_for_weaver.insert(beam.weaver, beam_e);
        }
    }

    for &(weaver, w_pos) in weavers.iter() {
        let mut best: Option<(Vec3, f32)> = None;
        for &(_, a_pos) in allies.iter() {
            let d = w_pos.distance(a_pos);
            if d <= 22.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((a_pos, d));
            }
        }
        let Some((target_pos, _)) = best else {
            continue;
        };

        let diff = target_pos - w_pos;
        let len = diff.length().max(0.1);
        let mid = (w_pos + target_pos) * 0.5;
        let rot = Quat::from_rotation_arc(Vec3::Y, diff / len);

        if let Some(&beam_e) = existing_for_weaver.get(&weaver) {
            if let Ok((_, _, mut tf, mut vis)) = beam_q.get_mut(beam_e) {
                tf.translation = mid;
                tf.rotation = rot;
                tf.scale = Vec3::new(1.3, len, 1.3);
                if *vis != Visibility::Visible {
                    *vis = Visibility::Visible;
                }
            }
        } else {
            commands.spawn((
                Name::new("SiphonTetherBeam"),
                ArenaEntity {
                    run_id: stats.run_id,
                },
                SiphonTetherBeam { weaver },
                Mesh3d(assets.tether_mesh.clone()),
                MeshMaterial3d(assets.siphon_tether_mat.clone()),
                NotShadowCaster,
                Transform::from_translation(mid)
                    .with_rotation(rot)
                    .with_scale(Vec3::new(1.3, len, 1.3)),
            ));
        }
    }
}

pub fn compute_damage_angle(from_enemy_dir: Vec3, player_forward: Vec3, player_right: Vec3) -> f32 {
    let f = Vec3::new(player_forward.x, 0.0, player_forward.z).normalize_or_zero();
    let r = Vec3::new(player_right.x, 0.0, player_right.z).normalize_or_zero();
    let d = Vec3::new(from_enemy_dir.x, 0.0, from_enemy_dir.z).normalize_or_zero();
    d.dot(r).atan2(d.dot(f))
}

/// Smooths AI-requested yaw rotations with enemy-class inertia (heavy Brutes/Bosses turn with
/// weight; agile Swarmers/Stalkers/Phasers snap quickly) and records signed angular velocity
/// so `sync_enemy_animations` can drive `rc_turn_l` / `rc_turn_r` without jerky 180-degree snaps.
fn smooth_enemy_facing(
    time: Res<Time>,
    mut q: Query<(&Enemy, &mut Rotation, &mut EnemyAnimController)>,
) {
    let dt = time.delta_secs();
    for (enemy, mut rot, mut ctrl) in &mut q {
        if ctrl.hit_react_timer > 0.0 {
            ctrl.hit_react_timer = (ctrl.hit_react_timer - dt).max(0.0);
        }
        if ctrl.attack_recover_timer > 0.0 {
            ctrl.attack_recover_timer = (ctrl.attack_recover_timer - dt).max(0.0);
        }

        let desired_yaw = yaw_from_quat(rot.0);
        if enemy.being_glory_killed || enemy.pinning_player || !ctrl.yaw_initialized {
            ctrl.current_yaw = desired_yaw;
            ctrl.yaw_initialized = true;
            ctrl.angular_vel = 0.0;
            continue;
        }
        if enemy.launched {
            ctrl.current_yaw = desired_yaw;
            ctrl.angular_vel = 0.0;
            continue;
        }

        let max_turn_rate = match enemy.kind {
            EnemyKind::Swarmer | EnemyKind::Stalker | EnemyKind::Phaser => 12.5,
            EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver => 9.5,
            EnemyKind::Shieldbearer | EnemyKind::Bombardier | EnemyKind::Splitter => 7.2,
            EnemyKind::Brute => 5.8,
            EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => 4.8,
        };
        let (smoothed_yaw, ang_vel) =
            smooth_yaw_toward(ctrl.current_yaw, desired_yaw, max_turn_rate, dt);
        ctrl.current_yaw = smoothed_yaw;
        ctrl.angular_vel = ang_vel;
        rot.0 = Quat::from_rotation_y(smoothed_yaw);
    }
}

#[derive(Component, Clone)]
pub struct PausedAnimGraph(pub Handle<AnimationGraph>);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_enemy_animations(
    mut commands: Commands,
    time: Res<Time>,
    assets: Option<Res<GameAssets>>,
    settings: Res<UserSettings>,
    active_pin: Res<ActivePinStruggle>,
    cam_q: Query<(&GlobalTransform, &Projection), With<crate::player::PlayerCamera>>,
    player_q: Query<&Position, With<Player>>,
    mut enemy_q: Query<(
        &Enemy,
        Option<&EnemyVerticalState>,
        &Position,
        &LinearVelocity,
        &mut EnemyAnimController,
        &mut BoundAnimationPlayer,
    )>,
    mut anim_q: Query<(
        &mut AnimationPlayer,
        &mut AnimationTransitions,
        Option<&AnimationGraphHandle>,
        Option<&PausedAnimGraph>,
    )>,
    mut any_pin_paused: Local<bool>,
) {
    let Some(assets) = assets else {
        return;
    };
    let dt = time.delta_secs();
    let player_pos = player_q.single().ok().map(|p| p.0);
    let cam_info = cam_q.single().ok().map(|(gtf, proj)| {
        let half_fov = match proj {
            Projection::Perspective(p) => p.fov * 0.5,
            _ => 0.9,
        };
        // Conservative horizontal+margin frustum cone with hysteresis so enemies near screen edges never pop
        let cos_cull = (half_fov * 1.58)
            .min(std::f32::consts::FRAC_PI_2 - 0.04)
            .cos();
        let cos_wake = (half_fov * 1.48)
            .min(std::f32::consts::FRAC_PI_2 - 0.06)
            .cos();
        (gtf.translation(), gtf.forward().as_vec3(), cos_cull, cos_wake)
    });
    let throttle_dist = settings.graphics_quality.distant_anim_throttle_m();
    let throttle_dist_sq = throttle_dist * throttle_dist;
    let check_pause_sync = active_pin.active || *any_pin_paused;
    let mut still_paused = false;

    for (enemy, vstate_opt, pos, vel, mut ctrl, mut bound) in &mut enemy_q {
        let should_pause = enemy.pinning_player && active_pin.active && active_pin.hold_paused;
        if should_pause {
            still_paused = true;
        }

        // Priority actors (glory kills, pin-downs, bosses, close combat) always keep 100% full-rate anims
        let is_priority = enemy.being_glory_killed
            || enemy.pinning_player
            || enemy.kind.is_boss()
            || enemy.glory_ready_timer > 0.0
            || matches!(
                enemy.anim_state,
                EnemyAnimState::GloryKillVictim(_)
                    | EnemyAnimState::StagedGloryKillVictim(_)
                    | EnemyAnimState::PinAction(_)
                    | EnemyAnimState::BossDeath
            );

        let dist_sq = player_pos
            .map(|pp| pos.0.distance_squared(pp))
            .unwrap_or(0.0);

        let Ok((mut anim_player, mut transitions, graph_opt, paused_graph_opt)) =
            anim_q.get_mut(bound.player_entity)
        else {
            continue;
        };

        // 1. TRUE zero-cost offscreen frustum culling: detach AnimationGraphHandle for enemies
        // strictly outside the camera view cone (> 16m away) so Bevy's `advance_animations`,
        // `animate_targets`, AND `TransformSystems::Propagate` skip all 18 bone curves & matrices!
        if !is_priority
            && let Some((cpos, cfwd, cos_cull, cos_wake)) = cam_info
        {
            let to_e = pos.0 - cpos;
            let dist = to_e.length();
            let dot = to_e.dot(cfwd);
            let is_detached = paused_graph_opt.is_some();

            if !is_detached && dist > 16.0 && dot < dist * cos_cull - 3.5 {
                if let Some(gh) = graph_opt {
                    commands
                        .entity(bound.player_entity)
                        .try_remove::<AnimationGraphHandle>()
                        .try_insert(PausedAnimGraph(gh.0.clone()));
                }
                continue;
            } else if is_detached {
                // Keep detached until inside the wider wake cone or within 14m
                if dist > 14.0 && dot < dist * cos_wake - 2.5 {
                    continue;
                }
                if let Some(pg) = paused_graph_opt {
                    commands
                        .entity(bound.player_entity)
                        .try_remove::<PausedAnimGraph>()
                        .try_insert(AnimationGraphHandle(pg.0.clone()));
                }
            }
        } else if let Some(pg) = paused_graph_opt {
            commands
                .entity(bound.player_entity)
                .try_remove::<PausedAnimGraph>()
                .try_insert(AnimationGraphHandle(pg.0.clone()));
        }

        // Distance-based state-machine clip-switch throttling beyond full radius
        if !is_priority && dist_sq > throttle_dist_sq {
            ctrl.throttle_accum += dt;
            if ctrl.throttle_accum < 0.066 {
                continue;
            }
            ctrl.throttle_accum = 0.0;
        } else {
            ctrl.throttle_accum = 0.0;
        }

        let rc = assets.enemy_rc_clips(enemy.kind);
        let horiz_speed = Vec2::new(vel.x, vel.z).length();
        let ref_walk_speed = match enemy.kind {
            EnemyKind::Brute | EnemyKind::IronWarden | EnemyKind::ApexColossus => 0.50,
            EnemyKind::Swarmer | EnemyKind::Stalker | EnemyKind::Phaser => 0.42,
            _ => 0.46,
        };
        let ref_run_speed = match enemy.kind {
            EnemyKind::Brute | EnemyKind::IronWarden | EnemyKind::ApexColossus => 1.35,
            EnemyKind::Swarmer | EnemyKind::Stalker | EnemyKind::Phaser => 1.16,
            _ => 1.24,
        };
        let walk_run_threshold = match enemy.kind {
            EnemyKind::Brute
            | EnemyKind::Shieldbearer
            | EnemyKind::Bombardier
            | EnemyKind::IronWarden
            | EnemyKind::ApexColossus => 6.8,
            _ => 7.6,
        };

        let (target_clip, looping, blend_ms, playback_speed) = match enemy.anim_state {
            // Preserve 100% of Pin-Down & Glory-Kill exact clip bindings for Gates 9, 12, 15
            EnemyAnimState::PinAction(pin_clip) => {
                let clip = pin_clip
                    .enemy_clip(&assets)
                    .unwrap_or(assets.swarmer_clips.stagger);
                (clip, pin_clip.is_looping(), 25u64, 1.0f32)
            }
            EnemyAnimState::GloryKillVictim(gk) => {
                (gk.victim_clip(&assets, enemy.kind), false, 30u64, 1.0f32)
            }
            EnemyAnimState::StagedGloryKillVictim(slot) => {
                let clip = if slot == 1 {
                    rc.staged_gk_secondary.or(rc.staged_gk_primary)
                } else {
                    rc.staged_gk_primary
                }
                .unwrap_or(rc.glory_ready);
                (clip, false, 25u64, 1.0f32)
            }
            EnemyAnimState::BossDeath => (rc.death, false, 45u64, 1.0f32),
            EnemyAnimState::RagdollEntry => (rc.ragdoll_entry, false, 35u64, 1.0f32),
            EnemyAnimState::GloryReady => (rc.glory_ready, true, 75u64, 1.0f32),
            EnemyAnimState::RagdollTumble => {
                if !enemy.kind.is_hovering() && vel.y.abs() > 4.2 {
                    (rc.airborne, true, 55u64, 1.0f32)
                } else {
                    (rc.knockback, true, 55u64, 1.0f32)
                }
            }
            EnemyAnimState::RagdollWallSplat => (rc.ragdoll_entry, false, 30u64, 1.0f32),
            EnemyAnimState::BossPhaseTransition => {
                let c = match enemy.kind {
                    EnemyKind::IronWarden => assets.boss_warden_clips.phase_transition,
                    EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.phase_transition,
                    EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.phase_transition,
                    _ => assets.boss_overlord_clips.phase_transition,
                };
                (c, false, 60u64, 1.0f32)
            }
            EnemyAnimState::BossWindupSlam => {
                let c = match enemy.kind {
                    EnemyKind::IronWarden => assets.boss_warden_clips.windup_slam,
                    EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.windup_slam,
                    EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.windup_slam,
                    _ => assets.boss_overlord_clips.windup_slam,
                };
                (c, false, 65u64, 1.0f32)
            }
            EnemyAnimState::BossWindupBarrage => {
                let c = match enemy.kind {
                    EnemyKind::IronWarden => assets.boss_warden_clips.windup_barrage,
                    EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.windup_barrage,
                    EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.windup_barrage,
                    _ => assets.boss_overlord_clips.windup_barrage,
                };
                (c, false, 65u64, 1.0f32)
            }
            EnemyAnimState::Critical => (assets.orb_clips.pulse_critical, true, 70u64, 1.15f32),
            EnemyAnimState::Windup | EnemyAnimState::AttackWindup => {
                (rc.attack_windup, false, 60u64, 1.05f32)
            }
            EnemyAnimState::AttackStrike | EnemyAnimState::Flail => {
                (rc.attack_strike, false, 40u64, 1.15f32)
            }
            EnemyAnimState::AttackRecovery => (rc.attack_recover, false, 60u64, 1.0f32),
            EnemyAnimState::Stagger => (rc.heavy_stagger, false, 55u64, 1.0f32),
            // Locomotion & Idle states: vertical pursuit/formation pk_* clips take priority over generic walk/idle
            EnemyAnimState::Idle | EnemyAnimState::Move | EnemyAnimState::BossIdlePhase2 => {
                if ctrl.hit_react_timer > 0.0 {
                    let hit_clip = match ctrl.hit_react_dir {
                        HitReactionDir::Front => rc.hit_front,
                        HitReactionDir::Back => rc.hit_back,
                        HitReactionDir::Left => rc.hit_l,
                        HitReactionDir::Right => rc.hit_r,
                    };
                    (hit_clip, false, 35u64, 1.15f32)
                } else if let Some(vstate) = vstate_opt
                    && let Some(pk_clip) = vstate.active_clip
                    && let Some(pk_nodes) = rc.pk
                    && let Some(node) = pk_nodes.get(pk_clip)
                {
                    (node, pk_clip.is_looping(), 55u64, 1.0f32)
                } else if ctrl.attack_recover_timer > 0.0 {
                    (rc.attack_recover, false, 60u64, 1.0f32)
                } else if horiz_speed >= walk_run_threshold {
                    let spd = locomotion_playback_speed(horiz_speed, ref_run_speed, 0.85, 2.25);
                    (rc.run, true, 80u64, spd)
                } else if horiz_speed >= 0.75 {
                    let spd = locomotion_playback_speed(horiz_speed, ref_walk_speed, 0.75, 1.95);
                    (rc.walk, true, 90u64, spd)
                } else if ctrl.angular_vel.abs() > 1.1 {
                    let turn_clip = if ctrl.angular_vel > 0.0 {
                        rc.turn_l
                    } else {
                        rc.turn_r
                    };
                    (turn_clip, true, 75u64, 1.0f32)
                } else if enemy.anim_state == EnemyAnimState::BossIdlePhase2 && enemy.kind.is_boss()
                {
                    let c = match enemy.kind {
                        EnemyKind::IronWarden => assets.boss_warden_clips.idle_phase_2,
                        EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.idle_phase_2,
                        EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.idle_phase_2,
                        _ => assets.boss_overlord_clips.idle_phase_2,
                    };
                    (c, true, 100u64, 1.0f32)
                } else {
                    (rc.idle, true, 105u64, 1.0f32)
                }
            }
        };

        let force_replay = !looping && ctrl.replay_gen != ctrl.last_played_gen;
        let needs_clip = bound.current_clip != Some(target_clip) || force_replay;

        if needs_clip {
            anim_player.resume_all();
            if !looping && bound.current_clip == Some(target_clip) {
                anim_player.stop(target_clip);
            }
            let active = transitions.play(
                &mut anim_player,
                target_clip,
                Duration::from_millis(blend_ms),
            );
            active.set_speed(playback_speed);
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
            ctrl.last_played_gen = ctrl.replay_gen;
        } else if looping
            && let Some(active) = anim_player.animation_mut(target_clip)
        {
            active.set_speed(playback_speed);
        }
        if check_pause_sync {
            if should_pause {
                anim_player.pause_all();
            } else {
                anim_player.resume_all();
            }
        }
    }
    *any_pin_paused = still_paused;
}

fn pulse_glory_ready_auras(
    time: Res<Time>,
    assets: Option<Res<GameAssets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&GloryReadyAura, &Visibility, &mut Transform)>,
) {
    let mut any_visible = false;
    let t = time.elapsed_secs();
    let wave = (t * 9.5).sin() * 0.5 + 0.5;
    let dt = time.delta_secs();
    let scale_pulse = 0.92 + wave * 0.22;

    for (aura, vis, mut tf) in &mut q {
        if *vis == Visibility::Hidden {
            continue;
        }
        any_visible = true;
        let s = aura.base_scale * scale_pulse;
        tf.scale = Vec3::new(s, 0.42 + wave * 0.24, s);
        tf.rotate_y(dt * 4.5);
    }

    if !any_visible {
        return;
    }

    if let Some(assets) = assets
        && let Some(mut mat) = materials.get_mut(&assets.glory_glow_mat) {
            let orange = Vec3::new(7.4, 2.3, 0.25);
            let cyan = Vec3::new(0.45, 5.8, 7.6);
            let col = orange.lerp(cyan, wave);
            mat.emissive = LinearRgba::rgb(col.x, col.y, col.z);
            mat.base_color = Color::srgba(
                1.0 - wave * 0.72,
                0.46 + wave * 0.48,
                0.08 + wave * 0.90,
                0.88,
            );
        }
}
