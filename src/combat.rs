use crate::{
    arena::{
        ARENA_HALF_SIZE, ActiveWaveEvent, ArenaGltfResources, ArenaLayout, BARREL_RESPAWN_SECS,
        BarrelRespawnSchedule, ExplosiveBarrel, GrappleAnchor, MapSeed, PinballBumper, SpikePillar,
        spawn_all_run_barrels, spawn_arena,
    },
    assets::{GameAssets, GauntletClips, RigAnimationBinding},
    audio::{PlaySfx, SfxKind},
    enemies::{
        BossHealth, EliteAffix, Enemy, EnemyAnimState, EnemyKind, MortarShell, WaveDirector,
        compute_damage_angle, spawn_enemy,
    },
    player::{
        CameraImpulse, EYE_HEIGHT, Player, PlayerCamera, PlayerDashed, PlayerHealth,
        PlayerInputBuffer, ViewmodelAnimRequest, spawn_player_entity,
    },
    quests::{
        ClaimRelicPedestalRequest, Lootbox, OpenLootboxRequest, QuestEvent, QuestTracker,
        RelicPedestal, SpawnRelicPedestalRequest, spawn_run_shrines,
    },
    save::{PlayerRecords, UserSettings},
    state::{
        AdvanceActRequest, ArenaEntity, BiomeAct, ChallengeId, CharacterId, GameLayer, GameState,
        GauntletModId, HitStopState, RunMutators, RunStats, SelectedChallenge, SelectedCharacter,
        SelectedDifficulty, SelectedGauntletMod, SelectedOverclock, SimSet, StartRunRequest,
        daily_seed_u64,
    },
    upgrades::{ActiveUpgrades, PendingUpgradeDraft, PickupKind, UpgradeId, spawn_pickup_shard},
    vfx::{
        DecalKind, DecalPool, HudFeedbackState, ShockwaveStyle, SpawnCombatLight, SpawnDecal,
        SpawnShockwave, SpawnSparks, StyleFeedAccent, TriggerHitFlash, VfxParticlePool,
    },
};
use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*, world_serialization::WorldAssetRoot};
use std::collections::{HashSet, VecDeque};

pub const PUNCH_RANGE: f32 = 4.8;
pub const OVERDRIVE_PUNCH_RANGE: f32 = 8.4;
pub const PUNCH_CONE_COS: f32 = 0.58;
pub const BASE_PUNCH_SPEED: f32 = 52.0;
pub const OVERDRIVE_PUNCH_SPEED: f32 = 66.0;
pub const PUNCH_UPWARD_LIFT: f32 = 6.0;
pub const PUNCH_COOLDOWN: f32 = 0.24;
pub const HIT_STOP_NORMAL: f32 = 0.032;
pub const HIT_STOP_PARRY: f32 = 0.055;
pub const HIT_STOP_OVERDRIVE: f32 = 0.05;
pub const HIT_STOP_GLORY_KILL: f32 = 0.06;
pub const HIT_STOP_CHAIN_MILESTONE: f32 = 0.025;
pub const LETHAL_DELTA_V: f32 = 15.0;
#[allow(dead_code)]
pub const TERMINAL_WALL_SHATTER_SPEED: f32 = 68.0;
pub const MAX_LAUNCH_PING_PONG_SECS: f32 = 2.5;
pub const RICOCHET_HOMING_RANGE: f32 = 28.0;
pub const AUTO_FINISH_LAUNCH_SECS: f32 = 2.2;
pub const AUTO_FINISH_DIST: f32 = 28.0;
pub const OVERDRIVE_KILLS_REQUIRED: u32 = 10;
pub const GRAPPLE_MAX_RANGE: f32 = 48.0;
pub const GRAPPLE_COOLDOWN: f32 = 1.10;
pub const MAX_DEBRIS: usize = 150;

pub const GLORY_KILL_RANGE: f32 = 6.2;
pub const GLORY_KILL_ORB_RANGE: f32 = 5.0;
pub const GLORY_KILL_CONE_COS: f32 = 0.68;
pub const GLORY_KILL_POST_IFRAMES: f32 = 0.30;
pub const GLORY_READY_BRUTE_SECS: f32 = 4.5;
pub const GLORY_READY_SWARMER_SECS: f32 = 3.8;
pub const ORB_CORE_SHOVE_SPEED: f32 = 64.0;

pub const PIN_STRUGGLE_DECAY_PER_SEC: f32 = 0.14;
pub const PIN_STRUGGLE_MASH_BOOST: f32 = 0.22;
pub const PIN_STRUGGLE_TIMEOUT_SECS: f32 = 3.2;
pub const PIN_FAST_GORE_SECS: f32 = 1.35;
pub const PIN_POST_IFRAMES: f32 = 0.48;
pub const PIN_GLOBAL_COOLDOWN: f32 = 10.0;
pub const PIN_COUNTER_SMASH_SPEED: f32 = 54.0;

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PinClipKind {
    SwarmerLoop,
    SwarmerSmash,
    SwarmerGore,
    StalkerLoop,
    StalkerSmash,
    StalkerGore,
    BruteLoop,
    BruteSmash,
    BruteGore,
    OrbLoop,
    OrbGore,
    SiphonLoop,
    SiphonGore,
    ShieldCrushCounter,
    MortarPressCounter,
}

impl PinClipKind {
    #[cfg(feature = "dev")]
    pub const ALL: [PinClipKind; 15] = [
        Self::SwarmerLoop,
        Self::SwarmerSmash,
        Self::SwarmerGore,
        Self::StalkerLoop,
        Self::StalkerSmash,
        Self::StalkerGore,
        Self::BruteLoop,
        Self::BruteSmash,
        Self::BruteGore,
        Self::OrbLoop,
        Self::OrbGore,
        Self::SiphonLoop,
        Self::SiphonGore,
        Self::ShieldCrushCounter,
        Self::MortarPressCounter,
    ];

    pub fn duration_secs(self) -> f32 {
        match self {
            Self::SwarmerLoop => 20.0 / 24.0,
            Self::SwarmerSmash => 30.0 / 24.0,
            Self::SwarmerGore => 34.0 / 24.0,
            Self::StalkerLoop => 18.0 / 24.0,
            Self::StalkerSmash => 29.0 / 24.0,
            Self::StalkerGore => 36.0 / 24.0,
            Self::BruteLoop => 28.0 / 24.0,
            Self::BruteSmash => 36.0 / 24.0,
            Self::BruteGore => 40.0 / 24.0,
            Self::OrbLoop => 1.0,
            Self::OrbGore => 32.0 / 24.0,
            Self::SiphonLoop => 32.0 / 24.0,
            Self::SiphonGore => 37.0 / 24.0,
            Self::ShieldCrushCounter => 44.0 / 24.0,
            Self::MortarPressCounter => 48.0 / 24.0,
        }
    }

    pub fn impact_time_secs(self) -> f32 {
        match self {
            Self::SwarmerLoop => 6.0 / 24.0,
            Self::SwarmerSmash => 13.0 / 24.0,
            Self::SwarmerGore => 18.0 / 24.0,
            Self::StalkerLoop => 5.0 / 24.0,
            Self::StalkerSmash => 12.0 / 24.0,
            Self::StalkerGore => 20.0 / 24.0,
            Self::BruteLoop => 9.0 / 24.0,
            Self::BruteSmash => 17.0 / 24.0,
            Self::BruteGore => 22.0 / 24.0,
            Self::OrbLoop => 8.0 / 24.0,
            Self::OrbGore => 17.0 / 24.0,
            Self::SiphonLoop => 12.0 / 24.0,
            Self::SiphonGore => 21.0 / 24.0,
            Self::ShieldCrushCounter => 29.0 / 24.0,
            Self::MortarPressCounter => 31.0 / 24.0,
        }
    }

    /// Hold pose cue for combined one-shot pin clips (Shieldbearer frame 18, Bombardier frame 20).
    pub fn hold_time_secs(self) -> Option<f32> {
        match self {
            Self::ShieldCrushCounter => Some(18.0 / 24.0),
            Self::MortarPressCounter => Some(20.0 / 24.0),
            _ => None,
        }
    }

    pub fn is_looping(self) -> bool {
        matches!(
            self,
            Self::SwarmerLoop
                | Self::StalkerLoop
                | Self::BruteLoop
                | Self::OrbLoop
                | Self::SiphonLoop
        )
    }

    pub fn gauntlet_clip(self, clips: &GauntletClips) -> AnimationNodeIndex {
        match self {
            Self::SwarmerLoop => clips.pin_swarmer_loop,
            Self::SwarmerSmash => clips.pin_swarmer_smash,
            Self::SwarmerGore => clips.pin_swarmer_gore,
            Self::StalkerLoop => clips.pin_stalker_loop,
            Self::StalkerSmash => clips.pin_stalker_smash,
            Self::StalkerGore => clips.pin_stalker_gore,
            Self::BruteLoop => clips.pin_brute_loop,
            Self::BruteSmash => clips.pin_brute_smash,
            Self::BruteGore => clips.pin_brute_gore,
            Self::OrbLoop => clips.pin_orb_loop,
            Self::OrbGore => clips.pin_orb_gore,
            Self::SiphonLoop => clips.pin_siphon_loop,
            Self::SiphonGore => clips.pin_siphon_gore,
            Self::ShieldCrushCounter => clips.pin_shield_crush_counter,
            Self::MortarPressCounter => clips.pin_mortar_press_counter,
        }
    }

    pub fn enemy_clip(self, assets: &GameAssets) -> Option<AnimationNodeIndex> {
        match self {
            Self::SwarmerLoop => Some(assets.swarmer_clips.pin_swarmer_loop),
            Self::SwarmerSmash => Some(assets.swarmer_clips.pin_swarmer_smash),
            Self::SwarmerGore => Some(assets.swarmer_clips.pin_swarmer_gore),
            Self::StalkerLoop => assets.stalker_clips.pin_loop,
            Self::StalkerSmash => assets.stalker_clips.pin_smash,
            Self::StalkerGore => assets.stalker_clips.pin_gore,
            Self::BruteLoop => Some(assets.brute_clips.pin_brute_loop),
            Self::BruteSmash => Some(assets.brute_clips.pin_brute_smash),
            Self::BruteGore => Some(assets.brute_clips.pin_brute_gore),
            Self::OrbLoop => Some(assets.orb_clips.pin_orb_loop),
            Self::OrbGore => Some(assets.orb_clips.pin_orb_gore),
            Self::SiphonLoop => assets.siphon_clips.pin_loop,
            Self::SiphonGore => assets.siphon_clips.pin_gore,
            Self::ShieldCrushCounter => assets.shieldbearer_clips.pin_counter,
            Self::MortarPressCounter => assets.mortar_clips.pin_counter,
        }
    }

    pub fn initial_for_enemy(kind: EnemyKind) -> Option<Self> {
        match kind {
            EnemyKind::Swarmer => Some(Self::SwarmerLoop),
            EnemyKind::Stalker => Some(Self::StalkerLoop),
            EnemyKind::Brute => Some(Self::BruteLoop),
            EnemyKind::VolatileOrb => Some(Self::OrbLoop),
            EnemyKind::SiphonWeaver => Some(Self::SiphonLoop),
            EnemyKind::Shieldbearer => Some(Self::ShieldCrushCounter),
            EnemyKind::Bombardier => Some(Self::MortarPressCounter),
            EnemyKind::Splitter
            | EnemyKind::Phaser
            | EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => None,
        }
    }

    pub fn smash_for_enemy(kind: EnemyKind) -> Option<Self> {
        match kind {
            EnemyKind::Swarmer => Some(Self::SwarmerSmash),
            EnemyKind::Stalker => Some(Self::StalkerSmash),
            EnemyKind::Brute => Some(Self::BruteSmash),
            _ => None,
        }
    }

    pub fn gore_for_enemy(kind: EnemyKind) -> Option<Self> {
        match kind {
            EnemyKind::Swarmer => Some(Self::SwarmerGore),
            EnemyKind::Stalker => Some(Self::StalkerGore),
            EnemyKind::Brute => Some(Self::BruteGore),
            EnemyKind::VolatileOrb => Some(Self::OrbGore),
            EnemyKind::SiphonWeaver => Some(Self::SiphonGore),
            _ => None,
        }
    }

    pub fn gib_indices(self) -> &'static [usize] {
        match self {
            Self::SwarmerGore | Self::SwarmerSmash | Self::SwarmerLoop => &[0, 3, 4],
            Self::StalkerGore | Self::StalkerSmash | Self::StalkerLoop => &[0, 2, 4],
            Self::BruteGore | Self::BruteSmash | Self::BruteLoop => &[0, 1, 3, 5],
            Self::OrbGore | Self::OrbLoop => &[5, 4],
            Self::SiphonGore | Self::SiphonLoop => &[5, 3, 4],
            Self::ShieldCrushCounter => &[1, 2, 4, 5],
            Self::MortarPressCounter => &[5, 1, 4],
        }
    }
}

#[derive(Reflect, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinPhase {
    #[default]
    Struggling,
    CounterSmash,
    CounterGore,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct StartPinDownRequest {
    pub attacker: Entity,
    pub attacker_kind: EnemyKind,
}

#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct ActivePinStruggle {
    pub active: bool,
    pub attacker: Option<Entity>,
    pub attacker_kind: EnemyKind,
    pub phase: PinPhase,
    pub active_clip: Option<PinClipKind>,
    pub struggle_progress: f32,
    pub struggle_timer: f32,
    pub tick_damage_timer: f32,
    pub anim_elapsed: f32,
    pub anim_duration: f32,
    pub impact_time: f32,
    pub impact_fired: bool,
    pub hold_paused: bool,
    pub cooldown: f32,
    pub lock_timer: f32,
    pub start_yaw: f32,
    pub start_pitch: f32,
    pub target_yaw: f32,
    pub target_pitch: f32,
    pub player_anchor_pos: Vec3,
    pub attacker_pos: Vec3,
    pub attacker_face_yaw: f32,
    pub gore_bias_pressed: bool,
    pub mash_kick_sign: f32,
    pub total_pin_breaks: u32,
    pub total_pin_executions: u32,
}

impl Default for ActivePinStruggle {
    fn default() -> Self {
        Self {
            active: false,
            attacker: None,
            attacker_kind: EnemyKind::Swarmer,
            phase: PinPhase::Struggling,
            active_clip: None,
            struggle_progress: 0.0,
            struggle_timer: 0.0,
            tick_damage_timer: 0.0,
            anim_elapsed: 0.0,
            anim_duration: 0.0,
            impact_time: 0.0,
            impact_fired: false,
            hold_paused: false,
            cooldown: 0.0,
            lock_timer: 0.0,
            start_yaw: 0.0,
            start_pitch: 0.0,
            target_yaw: 0.0,
            target_pitch: 0.0,
            player_anchor_pos: Vec3::ZERO,
            attacker_pos: Vec3::ZERO,
            attacker_face_yaw: 0.0,
            gore_bias_pressed: false,
            mash_kick_sign: 1.0,
            total_pin_breaks: 0,
            total_pin_executions: 0,
        }
    }
}

impl ActivePinStruggle {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GloryKillKind {
    SwarmerJawRip,
    SwarmerSpineSnap,
    SwarmerPistonCurb,
    SwarmerArmBeatdown,
    SwarmerClapCrush,
    BruteHelmCrusher,
    BruteArmBreaker,
    BruteCoreExcision,
    BruteUppercutDecap,
    OrbCoreShove,
    StalkerFinisher,
    ShieldbearerFinisher,
    MortarFinisher,
    SiphonFinisher,
    SplitterFinisher,
    PhaserFinisher,
    BossFinisher,
}

impl GloryKillKind {
    pub fn gauntlet_clip(self, clips: &GauntletClips) -> AnimationNodeIndex {
        match self {
            Self::SwarmerJawRip => clips.gk_swarmer_jaw_rip,
            Self::SwarmerSpineSnap => clips.gk_swarmer_spine_snap,
            Self::SwarmerPistonCurb => clips.gk_swarmer_piston_curb,
            Self::SwarmerArmBeatdown => clips.gk_swarmer_arm_beatdown,
            Self::SwarmerClapCrush => clips.gk_swarmer_clap_crush,
            Self::BruteHelmCrusher => clips.gk_brute_helm_crusher,
            Self::BruteArmBreaker => clips.gk_brute_arm_breaker,
            Self::BruteCoreExcision => clips.gk_brute_core_excision,
            Self::BruteUppercutDecap => clips.gk_brute_uppercut_decap,
            Self::OrbCoreShove => clips.gk_orb_core_shove,
            Self::StalkerFinisher => clips.gk_stalker_finisher,
            Self::ShieldbearerFinisher => clips.gk_shieldbearer_finisher,
            Self::MortarFinisher => clips.gk_mortar_finisher,
            Self::SiphonFinisher => clips.gk_siphon_finisher,
            Self::SplitterFinisher => clips.gk_splitter_finisher,
            Self::PhaserFinisher => clips.gk_phaser_finisher,
            Self::BossFinisher => clips.gk_boss_finisher,
        }
    }

    pub fn victim_clip(self, assets: &GameAssets, enemy_kind: EnemyKind) -> AnimationNodeIndex {
        match self {
            Self::SwarmerJawRip => assets.swarmer_clips.gk_swarmer_jaw_rip,
            Self::SwarmerSpineSnap => assets.swarmer_clips.gk_swarmer_spine_snap,
            Self::SwarmerPistonCurb => assets.swarmer_clips.gk_swarmer_piston_curb,
            Self::SwarmerArmBeatdown => assets.swarmer_clips.gk_swarmer_arm_beatdown,
            Self::SwarmerClapCrush => assets.swarmer_clips.gk_swarmer_clap_crush,
            Self::BruteHelmCrusher => assets.brute_clips.gk_brute_helm_crusher,
            Self::BruteArmBreaker => assets.brute_clips.gk_brute_arm_breaker,
            Self::BruteCoreExcision => assets.brute_clips.gk_brute_core_excision,
            Self::BruteUppercutDecap => assets.brute_clips.gk_brute_uppercut_decap,
            Self::OrbCoreShove => assets.orb_clips.gk_orb_core_shove,
            Self::StalkerFinisher => assets.stalker_clips.gk_finisher,
            Self::ShieldbearerFinisher => assets.shieldbearer_clips.gk_finisher,
            Self::MortarFinisher => assets.mortar_clips.gk_finisher,
            Self::SiphonFinisher => assets.siphon_clips.gk_finisher,
            Self::SplitterFinisher => assets.splitter_clips.gk_finisher,
            Self::PhaserFinisher => assets.phaser_clips.gk_finisher,
            Self::BossFinisher => match enemy_kind {
                EnemyKind::RicochetOverlord => assets.boss_overlord_clips.gk_boss_finisher,
                EnemyKind::CryoArchon => assets.boss_cryo_archon_clips.gk_boss_finisher,
                EnemyKind::ApexColossus => assets.boss_apex_colossus_clips.gk_boss_finisher,
                _ => assets.boss_warden_clips.gk_boss_finisher,
            },
        }
    }

    pub fn duration_secs(self) -> f32 {
        match self {
            Self::SwarmerJawRip => 0.83,
            Self::SwarmerSpineSnap => 0.92,
            Self::SwarmerPistonCurb => 0.83,
            Self::SwarmerArmBeatdown => 1.00,
            Self::SwarmerClapCrush => 0.75,
            Self::BruteHelmCrusher => 1.08,
            Self::BruteArmBreaker => 1.08,
            Self::BruteCoreExcision => 1.15,
            Self::BruteUppercutDecap => 1.00,
            Self::OrbCoreShove => 0.79,
            Self::StalkerFinisher => 20.0 / 24.0,
            Self::ShieldbearerFinisher => 26.0 / 24.0,
            Self::MortarFinisher => 1.0,
            Self::SiphonFinisher => 19.0 / 24.0,
            Self::SplitterFinisher => 22.0 / 24.0,
            Self::PhaserFinisher => 20.0 / 24.0,
            Self::BossFinisher => 28.0 / 24.0,
        }
    }

    pub fn impact_time_secs(self) -> f32 {
        match self {
            Self::SwarmerJawRip => 0.46,
            Self::SwarmerSpineSnap => 0.50,
            Self::SwarmerPistonCurb => 0.46,
            Self::SwarmerArmBeatdown => 0.625,
            Self::SwarmerClapCrush => 0.42,
            Self::BruteHelmCrusher => 0.625,
            Self::BruteArmBreaker => 0.625,
            Self::BruteCoreExcision => 0.67,
            Self::BruteUppercutDecap => 0.54,
            Self::OrbCoreShove => 0.46,
            Self::StalkerFinisher => 11.0 / 24.0,
            Self::ShieldbearerFinisher => 15.0 / 24.0,
            Self::MortarFinisher => 13.0 / 24.0,
            Self::SiphonFinisher => 11.0 / 24.0,
            Self::SplitterFinisher => 12.0 / 24.0,
            Self::PhaserFinisher => 11.0 / 24.0,
            Self::BossFinisher => 16.0 / 24.0,
        }
    }

    /// Indices into `GameAssets::gib_scenes` `[skull_split, ribcage, severed_arm, spinal_cord, viscera_chunk, hydraulic_heart]`.
    pub fn gib_indices(self) -> &'static [usize] {
        match self {
            Self::SwarmerJawRip => &[0, 4, 3],
            Self::SwarmerSpineSnap => &[3, 1, 4],
            Self::SwarmerPistonCurb => &[0, 1, 4],
            Self::SwarmerArmBeatdown => &[2, 0, 4],
            Self::SwarmerClapCrush => &[0, 1, 5],
            Self::BruteHelmCrusher => &[0, 1, 3, 4],
            Self::BruteArmBreaker => &[2, 4, 1],
            Self::BruteCoreExcision => &[5, 1, 4, 3],
            Self::BruteUppercutDecap => &[0, 3, 4, 5],
            Self::OrbCoreShove => &[5, 4],
            Self::StalkerFinisher => &[0, 2, 4],
            Self::ShieldbearerFinisher => &[1, 2, 4, 5],
            Self::MortarFinisher => &[5, 1, 4],
            Self::SiphonFinisher => &[5, 3, 4],
            Self::SplitterFinisher => &[1, 3, 4, 5],
            Self::PhaserFinisher => &[0, 2, 4, 5],
            Self::BossFinisher => &[0, 1, 2, 3, 4, 5],
        }
    }
}

pub use crate::glory_kill::ActiveGloryKill;
use crate::glory_kill::{GloryKillRuntimeTelemetry, drive_glory_kill_execution};

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct Debris {
    pub lifetime: f32,
}

#[derive(Component)]
pub struct PendingImplosion {
    pub origin: Vec3,
    pub radius: f32,
    pub blast_speed: f32,
    pub timer: f32,
    pub from_meteor_slam: bool,
    pub event_horizon: bool,
}

#[derive(Resource, Reflect, Debug)]
#[reflect(Resource)]
pub struct CombatState {
    pub punch_cooldown: f32,
    pub next_left_punch: bool,
    pub overdrive_kills: u32,
    pub overdrive_required: u32,
    pub overdrive_ready: bool,
}

impl Default for CombatState {
    fn default() -> Self {
        Self {
            punch_cooldown: 0.0,
            next_left_punch: false,
            overdrive_kills: 0,
            overdrive_required: OVERDRIVE_KILLS_REQUIRED,
            overdrive_ready: false,
        }
    }
}

impl CombatState {
    pub fn reset_with_requirement(&mut self, req: u32) {
        let p_cfg = crate::balance::PlayerBalance::default();
        *self = Self::default();
        self.overdrive_required = req.clamp(p_cfg.min_overdrive_kills, p_cfg.base_overdrive_kills);
    }

    /// Chain kills x4+ count double toward Overdrive charge!
    pub fn add_kill(&mut self, chain_kills: u32) {
        if self.overdrive_ready {
            return;
        }
        let req = self.overdrive_required.max(4);
        let credit = if chain_kills >= 4 { 2 } else { 1 };
        self.overdrive_kills = (self.overdrive_kills + credit).min(req);
        if self.overdrive_kills >= req {
            self.overdrive_ready = true;
        }
    }

    pub fn add_overdrive_charge(&mut self, amount: u32) {
        if self.overdrive_ready {
            return;
        }
        let req = self.overdrive_required.max(3);
        self.overdrive_kills = (self.overdrive_kills + amount).min(req);
        if self.overdrive_kills >= req {
            self.overdrive_ready = true;
        }
    }

    pub fn fill_overdrive(&mut self) {
        self.overdrive_kills = self.overdrive_required.max(3);
        self.overdrive_ready = true;
    }

    pub fn charge_ratio(&self) -> f32 {
        (self.overdrive_kills as f32 / self.overdrive_required.max(3) as f32).clamp(0.0, 1.0)
    }
}

#[derive(Resource, Default)]
pub struct DebrisPool {
    pub entities: VecDeque<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlastSource {
    MeteorSlam,
    Barrel,
    VolatileOrb,
    Aftershock,
    Grapple,
    Implosion,
    Signature,
}

/// Internal message for radial kinetic explosions (barrels, volatile orbs, slam, aftershock, grapple).
#[derive(Message, Debug, Clone, Copy)]
pub struct RadialBlastMessage {
    pub origin: Vec3,
    pub radius: f32,
    pub speed: f32,
    pub launches_brutes: bool,
    pub style: ShockwaveStyle,
    pub play_explosion_sfx: bool,
    pub chain_depth: u32,
    pub source: BlastSource,
    pub is_overdrive: bool,
}

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Debris>()
            .register_type::<CombatState>()
            .register_type::<GloryKillKind>()
            .register_type::<PinClipKind>()
            .register_type::<PinPhase>()
            .register_type::<ActivePinStruggle>()
            .init_resource::<CombatState>()
            .init_resource::<ActivePinStruggle>()
            .init_resource::<DebrisPool>()
            .add_message::<RadialBlastMessage>()
            .add_message::<StartPinDownRequest>()
            .add_systems(
                Update,
                (handle_start_run_requests, handle_advance_act_requests),
            )
            .add_systems(
                FixedUpdate,
                (
                    (
                        update_grapple_preview,
                        drive_pin_down_struggle,
                        drive_glory_kill_execution,
                        process_combat_abilities,
                        handle_sonic_boom_dashes,
                        dash_plow_enemies,
                        process_pending_implosions,
                    )
                        .chain()
                        .in_set(SimSet::Combat),
                    (
                        resolve_radial_blasts,
                        domino_and_hazard_collisions,
                        check_barrel_impacts,
                        check_kinetic_shatter_and_explosions,
                    )
                        .chain()
                        .in_set(SimSet::KineticDamage),
                    (
                        enforce_arena_bounds_and_nan_guard,
                        sync_enemy_swept_ccd,
                        tick_debris_lifetime,
                    )
                        .in_set(SimSet::Cleanup),
                ),
            );
    }
}

#[derive(SystemParam)]
struct RunResetParams<'w> {
    difficulty: Res<'w, SelectedDifficulty>,
    selected_char: Res<'w, SelectedCharacter>,
    selected_mod: Res<'w, SelectedGauntletMod>,
    selected_oc: Res<'w, SelectedOverclock>,
    selected_challenge: Res<'w, SelectedChallenge>,
    mutators: Res<'w, RunMutators>,
    records: Res<'w, PlayerRecords>,
    map_seed: ResMut<'w, MapSeed>,
    layout: ResMut<'w, ArenaLayout>,
    stats: ResMut<'w, RunStats>,
    director: ResMut<'w, WaveDirector>,
    wave_event: ResMut<'w, ActiveWaveEvent>,
    quests: ResMut<'w, QuestTracker>,
    upgrades: ResMut<'w, ActiveUpgrades>,
    draft: ResMut<'w, PendingUpgradeDraft>,
    combat: ResMut<'w, CombatState>,
    active_gk: ResMut<'w, ActiveGloryKill>,
    gk_telemetry: ResMut<'w, GloryKillRuntimeTelemetry>,
    active_pin: ResMut<'w, ActivePinStruggle>,
    debris_pool: ResMut<'w, DebrisPool>,
    vfx_pool: ResMut<'w, VfxParticlePool>,
    decal_pool: ResMut<'w, DecalPool>,
    hud_feedback: ResMut<'w, HudFeedbackState>,
    barrel_sched: ResMut<'w, BarrelRespawnSchedule>,
    hit_stop: ResMut<'w, HitStopState>,
    physics_time: ResMut<'w, Time<Physics>>,
    input_buf: ResMut<'w, PlayerInputBuffer>,
}

#[derive(SystemParam)]
pub(crate) struct CombatOutputs<'w> {
    pub(crate) structure_hits: MessageWriter<'w, crate::roadmap::collapse::StructureStrike>,
    pub(crate) sfx: MessageWriter<'w, PlaySfx>,
    pub(crate) vm_anim: MessageWriter<'w, ViewmodelAnimRequest>,
    pub(crate) cam_impulses: MessageWriter<'w, CameraImpulse>,
    pub(crate) shockwaves: MessageWriter<'w, SpawnShockwave>,
    pub(crate) sparks: MessageWriter<'w, SpawnSparks>,
    pub(crate) flashes: MessageWriter<'w, TriggerHitFlash>,
    pub(crate) decals: MessageWriter<'w, SpawnDecal>,
    pub(crate) combat_lights: MessageWriter<'w, SpawnCombatLight>,
    pub(crate) blasts: MessageWriter<'w, RadialBlastMessage>,
    pub(crate) quest_events: MessageWriter<'w, QuestEvent>,
    pub(crate) open_lootboxes: MessageWriter<'w, OpenLootboxRequest>,
    pub(crate) claim_relics: MessageWriter<'w, ClaimRelicPedestalRequest>,
    pub(crate) spawn_relics: MessageWriter<'w, SpawnRelicPedestalRequest>,
}

#[derive(SystemParam)]
struct ShatterOutputs<'w> {
    sfx: MessageWriter<'w, PlaySfx>,
    sparks: MessageWriter<'w, SpawnSparks>,
    shockwaves: MessageWriter<'w, SpawnShockwave>,
    flashes: MessageWriter<'w, TriggerHitFlash>,
    blasts: MessageWriter<'w, RadialBlastMessage>,
    cam_impulses: MessageWriter<'w, CameraImpulse>,
    quest_events: MessageWriter<'w, QuestEvent>,
    hit_stop: ResMut<'w, HitStopState>,
    physics_time: ResMut<'w, Time<Physics>>,
}

/// Optional deterministic seed override used by the automated benchmark harness.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct BenchSeedOverride(pub Option<u64>);

#[allow(clippy::too_many_arguments)]
fn handle_start_run_requests(
    mut commands: Commands,
    mut reader: MessageReader<StartRunRequest>,
    assets: Option<Res<GameAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    arena_gltf: ArenaGltfResources,
    settings: Res<UserSettings>,
    seed_override: Option<Res<BenchSeedOverride>>,
    mut p: RunResetParams,
    mut next_state: ResMut<NextState<GameState>>,
    arena_entities: Query<Entity, With<ArenaEntity>>,
) {
    let mut latest: Option<StartRunRequest> = None;
    for req in reader.read() {
        latest = Some(*req);
    }
    let Some(req) = latest else {
        return;
    };

    if req.endless_continue {
        p.stats.endless_mode = true;
        let next_wave = p.director.wave + 1;
        p.director.configure_wave_for_mode(next_wave, p.stats.challenge);
        p.stats.wave = next_wave;
        p.hit_stop.remaining = 0.0;
        p.physics_time.unpause();
        next_state.set(GameState::Playing);
        return;
    }

    let Some(assets) = assets else {
        return;
    };

    // Clean teardown: zero leaked ArenaEntity entities from any previous run
    for e in &arena_entities {
        commands.entity(e).try_despawn();
    }

    let challenge = p
        .selected_challenge
        .0
        .filter(|ch| ChallengeId::ALL.contains(ch));
    let oc_tier = if challenge == Some(ChallengeId::OverclockGauntlet) {
        10u8
    } else {
        p.selected_oc.0
    };
    let gauntlet_mod = if p.records.is_gauntlet_mod_unlocked(p.selected_mod.0) {
        p.selected_mod.0
    } else {
        GauntletModId::Standard
    };

    p.stats.reset_for_new_run(
        p.difficulty.0,
        p.selected_char.0,
        gauntlet_mod,
        oc_tier,
        challenge,
        &p.mutators,
        p.records.combo_decay_slow_mult(),
    );
    p.director.reset_for_challenge(challenge);
    p.wave_event.reset();
    p.quests.reset_for_new_run();
    p.upgrades.reset();
    p.upgrades.relic_attunement_mult = p.records.relic_attunement_mult();
    p.draft.reset_for_new_run_with_meta(
        p.records.starting_rerolls(),
        p.records.starting_banishes(),
        p.records.draft_card_slots(),
    );
    p.combat
        .reset_with_requirement(p.records.overdrive_kills_required());
    p.active_gk.reset();
    p.gk_telemetry.clear_active_frame();
    p.gk_telemetry.recent_history.clear();
    p.active_pin.reset();
    p.debris_pool.entities.clear();
    p.vfx_pool.entities.clear();
    p.decal_pool.entities.clear();
    *p.hud_feedback = HudFeedbackState::default();
    *p.input_buf = PlayerInputBuffer::default();
    p.hit_stop.remaining = 0.0;
    p.physics_time.unpause();

    // Handcrafted Challenge Run starting loadout rules
    let mut starting_hp_override: Option<(f32, f32)> = None;
    if let Some(ch) = challenge {
        match ch {
            ChallengeId::PinballOnly => {
                p.upgrades.apply(UpgradeId::SuperElasticity, None, None);
                p.upgrades.apply(UpgradeId::SuperElasticity, None, None);
                p.upgrades.apply(UpgradeId::SuperElasticity, None, None);
                p.upgrades.apply(UpgradeId::PinballNova, None, None);
            }
            ChallengeId::GlassBlitz => {
                p.upgrades.apply(UpgradeId::GlassCannon, None, None);
                starting_hp_override = Some((1.0, 1.0));
            }
            ChallengeId::ParryMaster => {
                p.upgrades.apply(UpgradeId::AegisCounter, None, None);
                p.upgrades.apply(UpgradeId::MirrorPlating, None, None);
            }
            ChallengeId::BloodOath => {
                p.upgrades.apply(UpgradeId::VampiricOverclock, None, None);
            }
            ChallengeId::BossRush => {
                p.stats.scrap_cells = 60;
            }
            ChallengeId::LowGSkybridge
            | ChallengeId::OverclockGauntlet
            | ChallengeId::DailySeeded => {}
        }
    }

    let run_id = p.stats.run_id;
    let seed = if let Some(forced) = seed_override.and_then(|s| s.0) {
        p.map_seed.0 = forced;
        forced
    } else if challenge == Some(ChallengeId::DailySeeded) {
        p.map_seed.0 = daily_seed_u64();
        p.map_seed.0
    } else {
        p.map_seed.roll_next()
    };
    let start_act = if challenge == Some(ChallengeId::LowGSkybridge) {
        BiomeAct::Act2CryoVault
    } else {
        BiomeAct::Act1Foundry
    };
    p.stats.act = start_act;
    let new_layout = ArenaLayout::generate_for_act_with_registries(
        seed,
        start_act,
        Some(&arena_gltf.registry),
        Some(&arena_gltf.vertical),
    );
    *p.layout = new_layout;

    spawn_arena(
        &mut commands,
        &assets,
        &mut meshes,
        &arena_gltf.gltfs,
        &arena_gltf.gltf_nodes,
        &arena_gltf.gltf_meshes,
        &p.layout,
        run_id,
    );
    spawn_player_entity(
        &mut commands,
        &assets,
        &settings,
        &p.layout,
        p.selected_char.0,
        gauntlet_mod,
        &p.records,
        starting_hp_override,
        run_id,
    );
    spawn_all_run_barrels(
        &mut commands,
        &assets,
        &p.layout,
        &mut p.barrel_sched,
        run_id,
    );
    spawn_run_shrines(&mut commands, &assets, &p.layout, run_id);

    next_state.set(GameState::Playing);
}

/// Cleanly transitions to the next Act Biome (Act I -> Act II Cryo Skybridge -> Act III Reactor Core)
/// with 100% `ArenaEntity` teardown (0 leaked entities) while preserving player HP, upgrades, and Scrap!
#[allow(clippy::too_many_arguments)]
fn handle_advance_act_requests(
    mut commands: Commands,
    mut reader: MessageReader<AdvanceActRequest>,
    assets: Option<Res<GameAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    arena_gltf: ArenaGltfResources,
    settings: Res<UserSettings>,
    seed_override: Option<Res<BenchSeedOverride>>,
    mut p: RunResetParams,
    mut next_state: ResMut<NextState<GameState>>,
    player_hp_q: Query<&PlayerHealth, With<Player>>,
    arena_entities: Query<Entity, With<ArenaEntity>>,
) {
    let mut latest: Option<AdvanceActRequest> = None;
    for req in reader.read() {
        latest = Some(*req);
    }
    let Some(req) = latest else {
        return;
    };
    let Some(assets) = assets else {
        return;
    };

    let preserved_hp = player_hp_q.single().ok().map(|hp| (hp.current, hp.max));

    // Full ArenaEntity teardown (0 leaked entities across Act biome transitions!)
    for e in &arena_entities {
        commands.entity(e).try_despawn();
    }

    p.stats.run_id = p.stats.run_id.wrapping_add(1).max(1);
    p.stats.acts_cleared_this_run += 1;
    if req.target_act == BiomeAct::Act1Foundry {
        p.stats.act_loop += 1;
    }
    p.stats.act = req.target_act;

    let next_wave = p.director.wave + 1;
    p.director.configure_wave_for_mode(next_wave, p.stats.challenge);
    p.stats.wave = next_wave;

    p.wave_event.reset();
    p.active_gk.reset();
    p.gk_telemetry.clear_active_frame();
    p.gk_telemetry.recent_history.clear();
    p.active_pin.reset();
    p.debris_pool.entities.clear();
    p.vfx_pool.entities.clear();
    p.decal_pool.entities.clear();
    *p.input_buf = PlayerInputBuffer::default();
    p.hud_feedback.nearby_forge = false;
    p.hud_feedback.nearby_portal = false;
    p.hud_feedback.nearby_cursed_shrine = false;
    p.hud_feedback.nearby_lootbox = false;
    p.hud_feedback.nearby_relic = false;
    p.hud_feedback.nearby_shrine = false;
    p.hud_feedback.lootbox_banner_timer = 3.8;
    p.hud_feedback.lootbox_banner_text = format!(
        "ENTERING {}  •  WAVE {}",
        req.target_act.label(),
        next_wave
    );
    p.hit_stop.remaining = 0.0;
    p.physics_time.unpause();

    let run_id = p.stats.run_id;
    let seed = if let Some(forced) = seed_override.and_then(|s| s.0) {
        p.map_seed.0 = forced;
        forced
    } else {
        p.map_seed.roll_next()
    };
    let new_layout = ArenaLayout::generate_for_act_with_registries(
        seed,
        req.target_act,
        Some(&arena_gltf.registry),
        Some(&arena_gltf.vertical),
    );
    *p.layout = new_layout;

    spawn_arena(
        &mut commands,
        &assets,
        &mut meshes,
        &arena_gltf.gltfs,
        &arena_gltf.gltf_nodes,
        &arena_gltf.gltf_meshes,
        &p.layout,
        run_id,
    );
    spawn_player_entity(
        &mut commands,
        &assets,
        &settings,
        &p.layout,
        p.stats.character,
        p.stats.gauntlet_mod,
        &p.records,
        preserved_hp,
        run_id,
    );
    spawn_all_run_barrels(
        &mut commands,
        &assets,
        &p.layout,
        &mut p.barrel_sched,
        run_id,
    );
    spawn_run_shrines(&mut commands, &assets, &p.layout, run_id);

    next_state.set(GameState::Playing);
}

fn find_grapple_target(
    origin: Vec3,
    forward: Vec3,
    enemy_q: &Query<(Entity, &GlobalTransform, &Enemy)>,
    anchor_q: &Query<(Entity, &GlobalTransform), With<GrappleAnchor>>,
) -> Option<(Entity, Vec3)> {
    let mut best: Option<(Entity, Vec3, f32)> = None;
    let min_cos = 0.88;

    for (e, tf, _) in enemy_q.iter() {
        let pos = tf.translation();
        let to = pos - origin;
        let dist = to.length();
        if dist < 2.2 || dist > GRAPPLE_MAX_RANGE {
            continue;
        }
        let dot = forward.dot(to / dist);
        if dot >= min_cos {
            let score = dot * 2.0 - (dist / GRAPPLE_MAX_RANGE) * 0.45;
            if best.map(|b| score > b.2).unwrap_or(true) {
                best = Some((e, pos, score));
            }
        }
    }

    for (e, tf) in anchor_q.iter() {
        let pos = tf.translation() + Vec3::Y * 0.8;
        let to = pos - origin;
        let dist = to.length();
        if dist < 3.0 || dist > GRAPPLE_MAX_RANGE {
            continue;
        }
        let dot = forward.dot(to / dist);
        if dot >= min_cos {
            let score = dot * 1.9 - (dist / GRAPPLE_MAX_RANGE) * 0.5;
            if best.map(|b| score > b.2).unwrap_or(true) {
                best = Some((e, pos, score));
            }
        }
    }

    best.map(|(e, p, _)| (e, p))
}

fn find_glory_kill_target(
    origin: Vec3,
    forward: Vec3,
    range_mult: f32,
    player_ent: Option<Entity>,
    spatial_query: &SpatialQuery,
    enemy_q: &Query<(Entity, &GlobalTransform, &Enemy)>,
) -> Option<(Entity, Vec3, EnemyKind)> {
    let mut best: Option<(Entity, Vec3, EnemyKind, f32)> = None;
    for (e, tf, enemy) in enemy_q.iter() {
        let pos = tf.translation();
        let to = pos - origin;
        let dist = to.length();
        let base_range = if enemy.kind == EnemyKind::VolatileOrb {
            GLORY_KILL_ORB_RANGE
        } else if enemy.kind.is_boss() {
            GLORY_KILL_RANGE + 2.2
        } else {
            GLORY_KILL_RANGE
        };
        let max_range = base_range * range_mult;
        if dist < 0.05 || dist > max_range {
            continue;
        }
        if !enemy.is_glory_executable(dist) {
            continue;
        }
        let dot = forward.dot(to / dist);
        if dot >= GLORY_KILL_CONE_COS {
            if dist > 1.2
                && let Ok(dir) = Dir3::new(to / dist)
            {
                let filter = if let Some(pe) = player_ent {
                    SpatialQueryFilter::from_excluded_entities([pe, e]).with_mask(GameLayer::Arena)
                } else {
                    SpatialQueryFilter::from_excluded_entities([e]).with_mask(GameLayer::Arena)
                };
                if spatial_query
                    .cast_ray(origin, dir, dist - 0.55, true, &filter)
                    .is_some()
                {
                    continue;
                }
            }
            let score = dot * 2.2 - (dist / max_range.max(1.0)) * 0.6;
            if best.map(|b| score > b.3).unwrap_or(true) {
                best = Some((e, pos, enemy.kind, score));
            }
        }
    }
    best.map(|(e, p, k, _)| (e, p, k))
}

#[allow(clippy::too_many_arguments)]
fn update_grapple_preview(
    spatial_query: SpatialQuery,
    active_gk: Res<ActiveGloryKill>,
    active_pin: Res<ActivePinStruggle>,
    player_q: Query<(Entity, &Player)>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    enemy_q: Query<(Entity, &GlobalTransform, &Enemy)>,
    anchor_q: Query<(Entity, &GlobalTransform), With<GrappleAnchor>>,
    mut hud_feedback: ResMut<HudFeedbackState>,
) {
    let Ok(cam_tf) = cam_q.single() else {
        hud_feedback.grapple_locked = false;
        hud_feedback.glory_target_in_sight = false;
        return;
    };
    let origin = cam_tf.translation();
    let forward = cam_tf.forward().as_vec3();
    let (player_ent, range_mult) = player_q
        .single()
        .map(|(e, p)| (Some(e), p.glory_range_mult))
        .unwrap_or((None, 1.0));

    if active_gk.active || active_pin.active {
        hud_feedback.grapple_locked = false;
        hud_feedback.glory_target_in_sight = false;
        return;
    }

    let target = find_grapple_target(origin, forward, &enemy_q, &anchor_q);
    hud_feedback.grapple_locked = target.is_some();
    hud_feedback.glory_target_in_sight =
        find_glory_kill_target(origin, forward, range_mult, player_ent, &spatial_query, &enemy_q)
            .is_some();
}

#[derive(SystemParam)]
struct PinStruggleParams<'w> {
    time: Res<'w, Time>,
    assets: Option<Res<'w, GameAssets>>,
    layout: Res<'w, ArenaLayout>,
    upgrades: Res<'w, ActiveUpgrades>,
    records: Res<'w, PlayerRecords>,
    buf: ResMut<'w, PlayerInputBuffer>,
    combat: ResMut<'w, CombatState>,
    stats: ResMut<'w, RunStats>,
    hit_stop: ResMut<'w, HitStopState>,
    physics_time: ResMut<'w, Time<Physics>>,
    debris_pool: ResMut<'w, DebrisPool>,
    hud_feedback: ResMut<'w, HudFeedbackState>,
    active_gk: Res<'w, ActiveGloryKill>,
    active_pin: ResMut<'w, ActivePinStruggle>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn drive_pin_down_struggle(
    mut commands: Commands,
    mut p: PinStruggleParams,
    mut pin_requests: MessageReader<StartPinDownRequest>,
    mut out: CombatOutputs,
    mut player_q: Query<
        (
            &mut Position,
            &mut Player,
            &mut PlayerHealth,
            &mut LinearVelocity,
            &mut GravityScale,
        ),
        Without<Enemy>,
    >,
    mut enemy_q: Query<
        (
            Entity,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut Enemy,
            &mut Friction,
            &mut GravityScale,
        ),
        Without<Player>,
    >,
) {
    let dt = p.time.delta_secs();
    if !p.active_pin.active && p.active_pin.cooldown > 0.0 {
        p.active_pin.cooldown = (p.active_pin.cooldown - dt).max(0.0);
    }

    let Ok((mut player_pos, mut player, mut player_hp, mut player_vel, mut player_grav)) =
        player_q.single_mut()
    else {
        pin_requests.clear();
        return;
    };

    // 1. Accept a new Pin-Down trigger if idle and not in a Glory Kill
    if !p.active_pin.active {
        let mut chosen: Option<StartPinDownRequest> = None;
        for req in pin_requests.read() {
            if chosen.is_none() {
                chosen = Some(*req);
            }
        }
        let Some(req) = chosen else {
            return;
        };
        if p.active_gk.active || player.glory_kill_active || p.active_pin.cooldown > 0.0 {
            return;
        }
        let Some(initial_clip) = PinClipKind::initial_for_enemy(req.attacker_kind) else {
            return;
        };

        let attacker_snapshot = enemy_q
            .get(req.attacker)
            .ok()
            .map(|(_, pos, _, _, enemy, _, _)| (pos.0, enemy.kind, enemy.being_glory_killed));
        let Some((raw_attacker_pos, actual_kind, being_gk)) = attacker_snapshot else {
            return;
        };
        if being_gk || actual_kind != req.attacker_kind {
            return;
        }

        let limit = ARENA_HALF_SIZE - 1.6;
        let px = player_pos.0.x.clamp(-limit, limit);
        let pz = player_pos.0.z.clamp(-limit, limit);
        let py = player_pos.0.y.max(p.layout.ground_y_at(px, pz) + 0.98);
        let player_anchor_pos = Vec3::new(px, py, pz);

        let to_att_horiz = Vec3::new(
            raw_attacker_pos.x - player_anchor_pos.x,
            0.0,
            raw_attacker_pos.z - player_anchor_pos.z,
        );
        let dir_to_attacker = if to_att_horiz.length_squared() > 0.001 {
            to_att_horiz.normalize()
        } else {
            let fwd = player.horizontal_forward();
            if fwd == Vec3::ZERO { Vec3::NEG_Z } else { fwd }
        };

        let stage_dist = match actual_kind {
            EnemyKind::Brute | EnemyKind::Shieldbearer | EnemyKind::Bombardier => 1.48,
            _ => 1.24,
        };
        let ax = (player_anchor_pos.x + dir_to_attacker.x * stage_dist).clamp(-limit, limit);
        let az = (player_anchor_pos.z + dir_to_attacker.z * stage_dist).clamp(-limit, limit);
        // Preserve elevated surface height (catwalks, ramps, platforms) instead of dropping to y=0
        let surface_y = (player_anchor_pos.y - 0.95).max(p.layout.ground_y_at(ax, az));
        let ay = match actual_kind {
            EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver => {
                (player_anchor_pos.y + 0.55).max(surface_y + 1.4)
            }
            EnemyKind::Brute => surface_y + 1.22,
            EnemyKind::Shieldbearer => surface_y + 1.05,
            EnemyKind::Bombardier => surface_y + 0.96,
            EnemyKind::Stalker => surface_y + 0.88,
            _ => surface_y + 0.64,
        };
        let attacker_pos = Vec3::new(ax, ay, az);
        let attacker_face_yaw = dir_to_attacker.x.atan2(dir_to_attacker.z);

        let aim_y_offset = match actual_kind {
            EnemyKind::Brute | EnemyKind::Shieldbearer => 0.42,
            EnemyKind::Bombardier => 0.30,
            EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver => 0.0,
            _ => 0.16,
        };
        let eye_pos = player_anchor_pos + Vec3::Y * EYE_HEIGHT;
        let aim_point = attacker_pos + Vec3::Y * aim_y_offset;
        let look_vec = (aim_point - eye_pos).normalize_or_zero();
        let target_yaw = (-look_vec.x).atan2(-look_vec.z);
        let horiz_len = Vec2::new(look_vec.x, look_vec.z).length().max(0.001);
        let target_pitch = look_vec.y.atan2(horiz_len).clamp(-0.92, 0.92);

        // Gently push nearby non-pinning enemies back with a brief grace window
        for (other_e, other_pos, _, mut other_vel, mut other_enemy, _, _) in &mut enemy_q {
            if other_e == req.attacker || other_enemy.being_glory_killed {
                continue;
            }
            let away = other_pos.0 - player_anchor_pos;
            let horiz = Vec3::new(away.x, 0.0, away.z);
            let dist = horiz.length();
            if dist < 8.5 {
                let push_dir = if dist > 0.05 {
                    horiz / dist
                } else {
                    -dir_to_attacker
                };
                other_vel.0 = push_dir * 12.0 + Vec3::Y * 2.5;
                other_enemy.stagger_timer = other_enemy.stagger_timer.max(0.95);
                other_enemy.attack_cooldown = other_enemy.attack_cooldown.max(1.6);
                other_enemy.windup_timer = 0.0;
                other_enemy.charge_timer = 0.0;
                other_enemy.lunge_windup_timer = 0.0;
                other_enemy.lunge_timer = 0.0;
            }
        }

        // Lock attacker into synced pin animation
        if let Ok((_, mut a_pos, mut a_rot, mut a_vel, mut a_enemy, _, mut a_grav)) =
            enemy_q.get_mut(req.attacker)
        {
            a_enemy.pinning_player = true;
            a_enemy.launched = false;
            a_enemy.glory_ready_timer = 0.0;
            a_enemy.stagger_timer = 0.0;
            a_enemy.windup_timer = 0.0;
            a_enemy.attack_strike_timer = 0.0;
            a_enemy.charge_timer = 0.0;
            a_enemy.lunge_windup_timer = 0.0;
            a_enemy.lunge_timer = 0.0;
            a_enemy.critical_fuse = 0.0;
            a_enemy.anim_state = EnemyAnimState::PinAction(initial_clip);
            a_pos.0 = attacker_pos;
            a_rot.0 = Quat::from_rotation_y(attacker_face_yaw);
            a_vel.0 = Vec3::ZERO;
            a_grav.0 = 0.0;
        }

        // Lock player into Pin-Down struggle
        player.pin_active = true;
        player.dash_active_timer = 0.0;
        player.slam_active = false;
        player.grapple_active = false;
        player.grapple_target = None;
        player_pos.0 = player_anchor_pos;
        player_vel.0 = Vec3::ZERO;
        player_grav.0 = 0.0;

        p.active_pin.active = true;
        p.active_pin.attacker = Some(req.attacker);
        p.active_pin.attacker_kind = actual_kind;
        p.active_pin.phase = PinPhase::Struggling;
        p.active_pin.active_clip = Some(initial_clip);
        p.active_pin.struggle_progress = 0.0;
        p.active_pin.struggle_timer = 0.0;
        p.active_pin.tick_damage_timer = initial_clip.impact_time_secs();
        p.active_pin.anim_elapsed = 0.0;
        p.active_pin.anim_duration = initial_clip.duration_secs();
        p.active_pin.impact_time = initial_clip.impact_time_secs();
        p.active_pin.impact_fired = false;
        p.active_pin.hold_paused = false;
        p.active_pin.lock_timer = 0.0;
        p.active_pin.start_yaw = player.yaw;
        p.active_pin.start_pitch = player.pitch;
        p.active_pin.target_yaw = target_yaw;
        p.active_pin.target_pitch = target_pitch;
        p.active_pin.player_anchor_pos = player_anchor_pos;
        p.active_pin.attacker_pos = attacker_pos;
        p.active_pin.attacker_face_yaw = attacker_face_yaw;
        p.active_pin.gore_bias_pressed = false;
        p.active_pin.mash_kick_sign = 1.0;

        // Consume any latched inputs from the grab frame
        p.buf.interact_pressed = false;
        p.buf.glory_kill_pressed = false;
        p.buf.primary_fire_pressed = false;
        p.buf.secondary_fire_pressed = false;
        p.buf.secondary_fire_released = false;
        p.buf.slam_pressed = false;
        p.buf.ability_pressed = false;
        p.buf.shrine_alt_pressed = false;

        out.vm_anim.write(ViewmodelAnimRequest::PinClip(initial_clip));
        out.sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
        out.cam_impulses.write(CameraImpulse {
            recoil_pitch: 0.065,
            recoil_roll: 0.055,
            landing_dip: -0.14,
            trauma: 0.45,
        });
        return;
    }

    // Drain any stray pin requests while already pinned
    pin_requests.clear();

    let Some(attacker_ent) = p.active_pin.attacker else {
        player.pin_active = false;
        player_grav.0 = 2.85;
        p.active_pin.active = false;
        p.active_pin.active_clip = None;
        p.active_pin.hold_paused = false;
        p.active_pin.cooldown = PIN_GLOBAL_COOLDOWN;
        out.vm_anim.write(ViewmodelAnimRequest::Idle);
        return;
    };

    // Guard against attacker disappearing mid-struggle/mid-gore (CounterSmash frees attacker on impact!)
    let attacker_can_be_gone =
        p.active_pin.phase == PinPhase::CounterSmash && p.active_pin.impact_fired;
    if !attacker_can_be_gone && enemy_q.get(attacker_ent).is_err() {
        player.pin_active = false;
        player_grav.0 = 2.85;
        player_hp.invuln_timer = player_hp.invuln_timer.max(PIN_POST_IFRAMES);
        p.active_pin.active = false;
        p.active_pin.attacker = None;
        p.active_pin.active_clip = None;
        p.active_pin.hold_paused = false;
        p.active_pin.cooldown = PIN_GLOBAL_COOLDOWN;
        out.vm_anim.write(ViewmodelAnimRequest::Idle);
        return;
    }

    // Smooth camera lock onto attacker (applied via PlayerCamera yaw/pitch — never fights physics Rotation)
    p.active_pin.lock_timer = (p.active_pin.lock_timer + dt).min(0.12);
    let u = (p.active_pin.lock_timer / 0.12).clamp(0.0, 1.0);
    let s = u * u * (3.0 - 2.0 * u);
    player.yaw = lerp_angle_shortest(p.active_pin.start_yaw, p.active_pin.target_yaw, s);
    player.pitch =
        p.active_pin.start_pitch + (p.active_pin.target_pitch - p.active_pin.start_pitch) * s;
    player_pos.0 = p.active_pin.player_anchor_pos;
    player.pin_active = true;
    player_vel.0 = Vec3::ZERO;
    player_grav.0 = 0.0;

    // Keep attacker pinned in sync (until CounterSmash launches it at impact_frame)
    let keep_attacker_locked =
        !(p.active_pin.phase == PinPhase::CounterSmash && p.active_pin.impact_fired);
    if keep_attacker_locked
        && let Ok((_, mut a_pos, mut a_rot, mut a_vel, mut a_enemy, _, mut a_grav)) =
            enemy_q.get_mut(attacker_ent)
        {
            a_pos.0 = p.active_pin.attacker_pos;
            a_rot.0 = Quat::from_rotation_y(p.active_pin.attacker_face_yaw);
            a_vel.0 = Vec3::ZERO;
            a_grav.0 = 0.0;
            a_enemy.pinning_player = true;
            if let Some(clip) = p.active_pin.active_clip {
                a_enemy.anim_state = EnemyAnimState::PinAction(clip);
            }
        }

    match p.active_pin.phase {
        PinPhase::Struggling => {
            // Track Gore bias inputs (LMB or F) and E mash inputs
            let f_only = p.buf.glory_kill_pressed && !p.buf.interact_pressed;
            if p.buf.primary_fire_pressed || f_only {
                p.active_pin.gore_bias_pressed = true;
            }
            let mashed_e = p.buf.interact_pressed || p.buf.glory_kill_pressed;

            // Consume all combat/interact inputs while struggling
            p.buf.interact_pressed = false;
            p.buf.glory_kill_pressed = false;
            p.buf.primary_fire_pressed = false;
            p.buf.secondary_fire_pressed = false;
            p.buf.secondary_fire_released = false;
            p.buf.slam_pressed = false;
            p.buf.ability_pressed = false;
            p.buf.shrine_alt_pressed = false;

            p.active_pin.struggle_timer += dt;
            if !p.active_pin.hold_paused {
                p.active_pin.anim_elapsed += dt;
            }

            // Pause combined one-shot clips (Shieldbearer @ 18f, Bombardier @ 20f) on their hold pose
            if let Some(clip) = p.active_pin.active_clip
                && let Some(hold_t) = clip.hold_time_secs()
                    && p.active_pin.anim_elapsed >= hold_t && !p.active_pin.hold_paused {
                        p.active_pin.anim_elapsed = hold_t;
                        p.active_pin.hold_paused = true;
                    }

            // Slow decay while struggling
            p.active_pin.struggle_progress =
                (p.active_pin.struggle_progress - PIN_STRUGGLE_DECAY_PER_SEC * dt).clamp(0.0, 1.0);

            // E press boosts struggle meter with crisp strike SFX + camera kick
            if mashed_e {
                let mash_boost = PIN_STRUGGLE_MASH_BOOST * p.records.pin_escape_boost_mult();
                p.active_pin.struggle_progress =
                    (p.active_pin.struggle_progress + mash_boost).clamp(0.0, 1.0);
                let sign = p.active_pin.mash_kick_sign;
                p.active_pin.mash_kick_sign = -sign;
                out.sfx.write(PlaySfx::pitched(
                    SfxKind::HeavyStrike,
                    1.05 + p.active_pin.struggle_progress * 0.45,
                    0.76,
                ));
                out.cam_impulses.write(CameraImpulse {
                    recoil_pitch: 0.032,
                    recoil_roll: 0.028 * sign,
                    landing_dip: -0.03,
                    trauma: 0.22,
                });
                p.hud_feedback.crosshair_bloom = 0.55;
            }

            // Periodic light chip damage synced to the attacker's hit_frame beat
            p.active_pin.tick_damage_timer -= dt;
            if p.active_pin.tick_damage_timer <= 0.0 {
                let beat_period = p
                    .active_pin
                    .active_clip
                    .map(|c| {
                        if c.is_looping() {
                            c.duration_secs()
                        } else {
                            0.85
                        }
                    })
                    .unwrap_or(0.85);
                p.active_pin.tick_damage_timer = beat_period;

                let chip_dmg = 5.0 * p.stats.difficulty.damage_mult();
                player_hp.current = (player_hp.current - chip_dmg).max(1.0);
                player_hp.damage_flash = 0.65;
                player_hp.damage_dir_rad = 0.0;
                out.sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                out.cam_impulses.write(CameraImpulse {
                    recoil_pitch: -0.04,
                    recoil_roll: 0.045 * p.active_pin.mash_kick_sign,
                    landing_dip: -0.07,
                    trauma: 0.34,
                });
            }

            // Breakout achieved at 100%!
            if p.active_pin.struggle_progress >= 1.0 {
                let kind = p.active_pin.attacker_kind;
                let prefer_gore = p.active_pin.struggle_timer < PIN_FAST_GORE_SECS
                    || p.combat.overdrive_ready
                    || player.character == CharacterId::Reaper
                    || p.active_pin.gore_bias_pressed;

                match kind {
                    EnemyKind::Swarmer | EnemyKind::Stalker | EnemyKind::Brute => {
                        let (next_phase, next_clip) = if prefer_gore {
                            (
                                PinPhase::CounterGore,
                                PinClipKind::gore_for_enemy(kind).unwrap(),
                            )
                        } else {
                            (
                                PinPhase::CounterSmash,
                                PinClipKind::smash_for_enemy(kind).unwrap(),
                            )
                        };
                        p.active_pin.phase = next_phase;
                        p.active_pin.active_clip = Some(next_clip);
                        p.active_pin.anim_elapsed = 0.0;
                        p.active_pin.anim_duration = next_clip.duration_secs();
                        p.active_pin.impact_time = next_clip.impact_time_secs();
                        p.active_pin.impact_fired = false;
                        p.active_pin.hold_paused = false;

                        if let Ok((_, _, _, _, mut a_enemy, _, _)) = enemy_q.get_mut(attacker_ent) {
                            a_enemy.anim_state = EnemyAnimState::PinAction(next_clip);
                        }
                        out.vm_anim.write(ViewmodelAnimRequest::PinClip(next_clip));
                    }
                    EnemyKind::VolatileOrb | EnemyKind::SiphonWeaver => {
                        let next_clip = PinClipKind::gore_for_enemy(kind).unwrap();
                        p.active_pin.phase = PinPhase::CounterGore;
                        p.active_pin.active_clip = Some(next_clip);
                        p.active_pin.anim_elapsed = 0.0;
                        p.active_pin.anim_duration = next_clip.duration_secs();
                        p.active_pin.impact_time = next_clip.impact_time_secs();
                        p.active_pin.impact_fired = false;
                        p.active_pin.hold_paused = false;

                        if let Ok((_, _, _, _, mut a_enemy, _, _)) = enemy_q.get_mut(attacker_ent) {
                            a_enemy.anim_state = EnemyAnimState::PinAction(next_clip);
                        }
                        out.vm_anim.write(ViewmodelAnimRequest::PinClip(next_clip));
                    }
                    EnemyKind::Shieldbearer | EnemyKind::Bombardier => {
                        // Resume combined one-shot clip seamlessly from its hold pose into counter impact!
                        p.active_pin.phase = if prefer_gore {
                            PinPhase::CounterGore
                        } else {
                            PinPhase::CounterSmash
                        };
                        p.active_pin.hold_paused = false;
                        p.active_pin.impact_fired = false;
                    }
                    EnemyKind::Splitter
                    | EnemyKind::Phaser
                    | EnemyKind::IronWarden
                    | EnemyKind::RicochetOverlord
                    | EnemyKind::CryoArchon
                    | EnemyKind::ApexColossus => {}
                }

                let rem = (p.active_pin.anim_duration - p.active_pin.anim_elapsed).max(0.2);
                player_hp.invuln_timer = player_hp.invuln_timer.max(rem + PIN_POST_IFRAMES);
                return;
            }

            // Struggle timeout (3.2s): final shove hit and clean release (never soft-lock!)
            if p.active_pin.struggle_timer >= PIN_STRUGGLE_TIMEOUT_SECS {
                let away_from_attacker = Vec3::new(
                    p.active_pin.player_anchor_pos.x - p.active_pin.attacker_pos.x,
                    0.0,
                    p.active_pin.player_anchor_pos.z - p.active_pin.attacker_pos.z,
                )
                .normalize_or_zero();

                let shove_dmg = 14.0 * p.stats.difficulty.damage_mult();
                player_hp.invuln_timer = 0.0;
                if player_hp.apply_damage(shove_dmg, 0.0) {
                    p.stats.penalize_style_on_hit();
                    out.sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: -0.09,
                        recoil_roll: 0.08,
                        landing_dip: -0.18,
                        trauma: 0.65,
                    });
                }
                player_hp.invuln_timer = player_hp.invuln_timer.max(PIN_POST_IFRAMES);

                if let Ok((_, _, _, mut a_vel, mut a_enemy, _, mut a_grav)) =
                    enemy_q.get_mut(attacker_ent)
                {
                    a_enemy.pinning_player = false;
                    a_enemy.attack_cooldown = 1.65;
                    a_enemy.anim_state = EnemyAnimState::Move;
                    a_grav.0 = a_enemy.kind.default_gravity_scale();
                    a_vel.0 = -away_from_attacker * 6.0;
                }

                player.pin_active = false;
                player_grav.0 = 2.85;
                player_vel.0 = away_from_attacker * 14.0 + Vec3::Y * 4.5;
                out.vm_anim.write(ViewmodelAnimRequest::Idle);

                p.active_pin.active = false;
                p.active_pin.attacker = None;
                p.active_pin.active_clip = None;
                p.active_pin.hold_paused = false;
                p.active_pin.cooldown = PIN_GLOBAL_COOLDOWN;
            }
        }

        PinPhase::CounterSmash | PinPhase::CounterGore => {
            // Drain combat inputs during counter follow-through
            p.buf.interact_pressed = false;
            p.buf.glory_kill_pressed = false;
            p.buf.primary_fire_pressed = false;
            p.buf.secondary_fire_pressed = false;
            p.buf.secondary_fire_released = false;
            p.buf.slam_pressed = false;
            p.buf.ability_pressed = false;
            p.buf.shrine_alt_pressed = false;

            p.active_pin.anim_elapsed += dt;
            player_hp.invuln_timer = player_hp.invuln_timer.max(PIN_POST_IFRAMES);

            // Trigger Impact Frame!
            if !p.active_pin.impact_fired && p.active_pin.anim_elapsed >= p.active_pin.impact_time {
                p.active_pin.impact_fired = true;

                let impact_pos = p.active_pin.attacker_pos + Vec3::Y * 0.25;
                let aim_forward = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0)
                    * Vec3::NEG_Z;

                if p.active_pin.phase == PinPhase::CounterSmash {
                    p.active_pin.total_pin_breaks += 1;
                    p.stats.pin_breaks += 1;

                    if let Ok((_, _, _, mut a_vel, mut a_enemy, mut a_fric, mut a_grav)) =
                        enemy_q.get_mut(attacker_ent)
                    {
                        a_enemy.pinning_player = false;
                        a_enemy.shield_intact = false;
                        a_enemy.shield_hp = 0.0;
                        let launch_dir = (aim_forward + Vec3::Y * 0.16).normalize_or_zero();
                        a_vel.0 = launch_dir * PIN_COUNTER_SMASH_SPEED;
                        launch_enemy_state(
                            &mut a_enemy,
                            &mut a_fric,
                            &mut a_grav,
                            a_vel.0,
                            &p.upgrades,
                            1,
                            false,
                        );
                    }

                    p.hit_stop.trigger(HIT_STOP_OVERDRIVE, &mut p.physics_time);
                    out.sfx.write(PlaySfx::simple(SfxKind::OverdriveSlam));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.095,
                        recoil_roll: 0.055,
                        landing_dip: -0.11,
                        trauma: 0.68,
                    });
                    out.blasts.write(RadialBlastMessage {
                        origin: impact_pos,
                        radius: 7.8,
                        speed: 44.0,
                        launches_brutes: true,
                        style: ShockwaveStyle::Overdrive,
                        play_explosion_sfx: false,
                        chain_depth: 1,
                        source: BlastSource::Aftershock,
                        is_overdrive: false,
                    });
                    out.sparks.write(SpawnSparks::metal(
                        impact_pos,
                        aim_forward * 18.0,
                        16,
                    ));
                    out.flashes.write(TriggerHitFlash {
                        entity: attacker_ent,
                        duration: 0.14,
                    });

                    p.stats.add_style(120.0);
                    p.stats.award_bonus_score(180);
                    p.hud_feedback.crosshair_bloom = 1.0;
                    p.hud_feedback.hit_marker_timer = 0.24;
                    p.hud_feedback.hit_marker_kill = false;
                    p.hud_feedback.pin_callout_timer = 1.25;
                    p.hud_feedback.pin_callout_text = "PIN BREAK!".into();
                    p.hud_feedback
                        .push_style_event("+PIN BREAK", StyleFeedAccent::Cyan);
                } else {
                    // CounterGore Execution!
                    p.active_pin.total_pin_executions += 1;
                    p.stats.pin_breaks += 1;
                    p.stats.glory_kills += 1;

                    let (victim_score, victim_xp) = enemy_q
                        .get(attacker_ent)
                        .map(|(_, _, _, _, e, _, _)| (e.score_value, e.xp_value))
                        .unwrap_or((180, 24));

                    p.hit_stop.trigger(HIT_STOP_GLORY_KILL, &mut p.physics_time);
                    out.sfx.write(PlaySfx::simple(SfxKind::GlorySnap));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.11,
                        recoil_roll: 0.07,
                        landing_dip: -0.14,
                        trauma: 0.82,
                    });
                    out.shockwaves.write(SpawnShockwave {
                        origin: impact_pos,
                        max_radius: 4.8,
                        duration: 0.30,
                        style: ShockwaveStyle::BloodMist,
                    });
                    out.sparks.write(SpawnSparks::blood(
                        impact_pos,
                        aim_forward * 15.0,
                        20,
                    ));
                    out.flashes.write(TriggerHitFlash {
                        entity: attacker_ent,
                        duration: 0.14,
                    });

                    let h_cfg = crate::balance::HealingBalance::default();
                    player_hp.add_armor(6.0);
                    if player.character == CharacterId::Reaper {
                        player.blood_frenzy_timer = 4.0;
                        player_hp.heal_with_source(h_cfg.reaper_glory_kill_instant_hp, true);
                    }
                    if p.upgrades.has(UpgradeId::VampiricOverclock) {
                        player_hp.heal_with_source(h_cfg.vampiric_glory_kill_hp, true);
                    }
                    if p.upgrades.has(UpgradeId::ExecutionerRush) {
                        player.blood_frenzy_timer = player.blood_frenzy_timer.max(3.2);
                        if player.dash_charges < player.max_dash_charges {
                            player.dash_charges =
                                (player.dash_charges + 1).min(player.max_dash_charges);
                        }
                    }

                    let run_id = p.stats.run_id;
                    let gib_indices = p
                        .active_pin
                        .active_clip
                        .map(|c| c.gib_indices())
                        .unwrap_or(&[0, 1, 4]);
                    if let Some(assets) = p.assets.as_deref() {
                        spawn_gore_gib_burst(
                            &mut commands,
                            assets,
                            &mut p.debris_pool,
                            impact_pos,
                            aim_forward * 16.0,
                            gib_indices,
                            run_id,
                        );
                        let shard_origin = player_pos.0.lerp(impact_pos, 0.55);
                        for _ in 0..h_cfg.glory_kill_shard_count {
                            spawn_pickup_shard(
                                &mut commands,
                                assets,
                                shard_origin,
                                PickupKind::GloryHealth(h_cfg.glory_kill_shard_hp),
                                run_id,
                            );
                        }
                        spawn_pickup_shard(
                            &mut commands,
                            assets,
                            shard_origin,
                            PickupKind::Xp(victim_xp),
                            run_id,
                        );
                    }

                    let od_gain = if p.upgrades.has(UpgradeId::VampiricOverclock) {
                        4
                    } else if p.upgrades.has(UpgradeId::BloodEngine) {
                        3
                    } else {
                        2
                    };
                    p.combat.add_overdrive_charge(od_gain);
                    p.stats.add_style(180.0);
                    p.stats.register_kill(victim_score + 150, 2);
                    out.quest_events
                        .write(QuestEvent::ChainReached(p.stats.chain_kills));
                    out.quest_events.write(QuestEvent::GloryKill);

                    p.hud_feedback.crosshair_bloom = 1.0;
                    p.hud_feedback.hit_marker_timer = 0.28;
                    p.hud_feedback.hit_marker_kill = true;
                    p.hud_feedback.glory_splatter_timer = 0.58;
                    p.hud_feedback.pin_callout_timer = 1.40;
                    p.hud_feedback.pin_callout_text = "COUNTER EXECUTION!".into();
                    p.hud_feedback
                        .push_style_event("+COUNTER EXECUTION", StyleFeedAccent::Crimson);
                }
            }

            // Clip Completion: despawn on CounterGore and unlock player cleanly with 0.8s i-frames
            if p.active_pin.anim_elapsed >= p.active_pin.anim_duration {
                if p.active_pin.phase == PinPhase::CounterGore {
                    commands.entity(attacker_ent).try_despawn();
                } else if let Ok((_, _, _, _, mut a_enemy, _, _)) = enemy_q.get_mut(attacker_ent) {
                    a_enemy.pinning_player = false;
                }

                player.pin_active = false;
                player_grav.0 = 2.85;
                player_hp.invuln_timer = player_hp.invuln_timer.max(PIN_POST_IFRAMES);
                out.vm_anim.write(ViewmodelAnimRequest::Idle);

                p.active_pin.active = false;
                p.active_pin.attacker = None;
                p.active_pin.active_clip = None;
                p.active_pin.hold_paused = false;
                p.active_pin.cooldown = PIN_GLOBAL_COOLDOWN;
            }
        }
    }
}

fn lerp_angle_shortest(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a) % std::f32::consts::TAU;
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    } else if diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t
}

#[derive(SystemParam)]
struct AbilityParams<'w> {
    time: Res<'w, Time>,
    layout: Res<'w, ArenaLayout>,
    buf: ResMut<'w, PlayerInputBuffer>,
    combat: ResMut<'w, CombatState>,
    upgrades: Res<'w, ActiveUpgrades>,
    records: Res<'w, PlayerRecords>,
    stats: ResMut<'w, RunStats>,
    hit_stop: ResMut<'w, HitStopState>,
    physics_time: ResMut<'w, Time<Physics>>,
    hud_feedback: ResMut<'w, HudFeedbackState>,
}

#[derive(SystemParam)]
struct GrappleSupportContacts<'w, 's> {
    graph: Res<'w, crate::vertical::FormationSupportGraph>,
    caches: Query<'w, 's, &'static crate::glory_kill::EnemyBoneCache>,
    transforms: Query<'w, 's, &'static GlobalTransform>,
    spatial: SpatialQuery<'w, 's>,
}

impl GrappleSupportContacts<'_, '_> {
    fn point(&self, edge: &crate::vertical::SupportReservation, origin: Vec3) -> Option<Vec3> {
        let socket = self
            .caches
            .get(edge.support)
            .ok()?
            .bones
            .get(&edge.socket_id)?;
        let point = self.transforms.get(socket.entity).ok()?.translation();
        let offset = point - origin;
        let direction = Dir3::new(offset).ok()?;
        let filter = SpatialQueryFilter::default().with_mask(GameLayer::Arena);
        self.spatial
            .cast_ray(origin, direction, offset.length(), true, &filter)
            .is_none()
            .then_some(point)
    }

    fn live(
        &self,
        climber: Entity,
        generation: u32,
        target: Option<Entity>,
        origin: Vec3,
    ) -> Option<(Entity, Vec3)> {
        let edge = self.graph.support_of(climber)?;
        if edge.generation != generation || target != Some(edge.support) {
            return None;
        }
        Some((edge.support, self.point(edge, origin)?))
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn process_combat_abilities(
    mut commands: Commands,
    mut p: AbilityParams,
    mut out: CombatOutputs,
    mut player_q: Query<(
        &Position,
        &mut Player,
        Option<&mut crate::vertical_player::PlayerParkourState>,
        &mut PlayerHealth,
        &mut LinearVelocity,
    )>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    mut enemy_q: Query<
        (
            Entity,
            &Position,
            &Rotation,
            &mut LinearVelocity,
            &mut Enemy,
            &mut Friction,
            &mut GravityScale,
            Option<&mut BossHealth>,
        ),
        (Without<Player>, Without<ExplosiveBarrel>),
    >,
    mut barrel_q: Query<
        (&Position, &mut LinearVelocity, &mut ExplosiveBarrel),
        (Without<Player>, Without<Enemy>),
    >,
    mut mortar_q: Query<(&GlobalTransform, &mut MortarShell)>,
    lootbox_q: Query<(Entity, &GlobalTransform, &Lootbox)>,
    relic_q: Query<(Entity, &GlobalTransform, &RelicPedestal)>,
    anchor_q: Query<(Entity, &GlobalTransform), With<GrappleAnchor>>,
    support_contacts: GrappleSupportContacts,
) {
    let dt = p.time.delta_secs();
    let cfg = crate::balance::BalanceConfig::default();
    if p.combat.punch_cooldown > 0.0 {
        p.combat.punch_cooldown = (p.combat.punch_cooldown - dt).max(0.0);
    }

    let Ok((player_pos, mut player, mut parkour_opt, mut player_hp, mut player_vel)) =
        player_q.single_mut()
    else {
        return;
    };
    if player.glory_kill_active || player.pin_active {
        return;
    }
    let Ok(cam_tf) = cam_q.single() else {
        return;
    };

    let origin = cam_tf.translation();
    let forward = cam_tf.forward().as_vec3();
    let bonus_gk_win = p.records.bonus_glory_window_secs()
        + if player.character == CharacterId::Reaper {
            1.1
        } else {
            0.0
        };
    let power_mult = p.upgrades.power_mult_for_char(player.character);
    let sig_boss_mult = p
        .upgrades
        .boss_damage_mult_full(player.character, player.gauntlet_mod, 0.0);

    // 0. [Q] Character Signature Ability
    if p.buf.ability_pressed {
        p.buf.ability_pressed = false;
        if player.ability_cooldown <= 0.0 {
            player.ability_cooldown = player
                .ability_max_cooldown
                .max(cfg.player.min_ability_cooldown_secs);
            out.vm_anim.write(ViewmodelAnimRequest::AbilitySpecial);
            out.sfx.write(PlaySfx::simple(SfxKind::AbilitySpecial));
            p.hud_feedback.crosshair_bloom = 1.0;

            match player.character {
                CharacterId::Vanguard => {
                    // KINETIC NOVA: omnidirectional knockback blast + mortar deflection
                    out.blasts.write(RadialBlastMessage {
                        origin: player_pos.0,
                        radius: 10.5,
                        speed: 50.0 * power_mult,
                        launches_brutes: true,
                        style: ShockwaveStyle::Parry,
                        play_explosion_sfx: false,
                        chain_depth: 1,
                        source: BlastSource::Signature,
                        is_overdrive: true,
                    });
                    for (m_tf, mut shell) in &mut mortar_q {
                        if !shell.reflected && m_tf.translation().distance(origin) <= 12.0 {
                            shell.reflected = true;
                            shell.velocity =
                                (m_tf.translation() - origin).normalize_or_zero() * 48.0
                                    + Vec3::Y * 6.0;
                            shell.lifetime = 3.0;
                        }
                    }
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.07,
                        recoil_roll: 0.0,
                        landing_dip: -0.14,
                        trauma: 0.55,
                    });
                }
                CharacterId::Reaper => {
                    // BLOOD REND: wide forward crimson slash forcing targets into Glory-Ready + Blood Frenzy
                    player.blood_frenzy_timer = 4.5;
                    out.shockwaves.write(SpawnShockwave {
                        origin: origin + forward * 3.0,
                        max_radius: 9.5,
                        duration: 0.34,
                        style: ShockwaveStyle::BloodMist,
                    });
                    for (e, e_pos, _, mut vel, mut enemy, _, _, boss_opt) in &mut enemy_q {
                        let to = e_pos.0 - origin;
                        let dist = to.length();
                        if dist <= 10.5 && dist > 0.05 && forward.dot(to / dist) >= 0.35 {
                            enemy.shield_intact = false;
                            if let Some(mut boss) = boss_opt {
                                let (p2, gk) = boss.apply_damage(44.0 * sig_boss_mult);
                                let stag = boss.add_stagger(18.0);
                                if gk && enemy.enter_glory_ready(8.0 + bonus_gk_win) {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                } else if stag
                                    && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                                {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                }
                                if p2 {
                                    out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                }
                            }
                            if !enemy.kind.is_boss()
                                && enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win)
                            {
                                out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                            }
                            vel.0 = (to / dist) * 14.0 + Vec3::Y * 3.0;
                            out.flashes.write(TriggerHitFlash {
                                entity: e,
                                duration: 0.14,
                            });
                            out.sparks.write(SpawnSparks::blood(e_pos.0, forward * 12.0, 10));
                        }
                    }
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.06,
                        recoil_roll: -0.06,
                        landing_dip: -0.08,
                        trauma: 0.45,
                    });
                }
                CharacterId::Volt => {
                    // ARC SURGE: chain-lightning stagger across up to 6 enemies + refills 2 dash charges
                    player.dash_charges =
                        (player.dash_charges.saturating_add(2)).min(player.max_dash_charges);
                    out.shockwaves.write(SpawnShockwave {
                        origin: player_pos.0,
                        max_radius: 13.0,
                        duration: 0.36,
                        style: ShockwaveStyle::VoltLightning,
                    });
                    let mut chained = 0usize;
                    for (e, e_pos, _, mut vel, mut enemy, _, _, boss_opt) in &mut enemy_q {
                        if chained >= 6 {
                            break;
                        }
                        if e_pos.0.distance(player_pos.0) <= 13.5 {
                            chained += 1;
                            enemy.shield_intact = false;
                            if let Some(mut boss) = boss_opt {
                                let (p2, gk) = boss.apply_damage(42.0 * sig_boss_mult);
                                let stag = boss.add_stagger(20.0);
                                if gk && enemy.enter_glory_ready(8.0 + bonus_gk_win) {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                } else if stag
                                    && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                                {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                }
                                if p2 {
                                    out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                }
                            } else if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win)
                            {
                                out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                            }
                            vel.0 = Vec3::Y * 7.5;
                            out.flashes.write(TriggerHitFlash {
                                entity: e,
                                duration: 0.16,
                            });
                            out.sparks.write(SpawnSparks::metal(e_pos.0, Vec3::Y * 14.0, 10));
                        }
                    }
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.04,
                        recoil_roll: 0.04,
                        landing_dip: 0.0,
                        trauma: 0.42,
                    });
                }
                CharacterId::Colossus => {
                    // TITAN QUAKE: 13m tremor shattering shields & dealing controlled boss damage (ICD prevents double-dip)
                    for (e, e_pos, _, _, mut enemy, _, _, boss_opt) in &mut enemy_q {
                        if e_pos.0.distance(player_pos.0) <= 13.5 {
                            enemy.shield_intact = false;
                            if let Some(mut boss) = boss_opt {
                                let (p2, gk) = boss.apply_damage(58.0 * sig_boss_mult);
                                let stag = boss.add_stagger(26.0);
                                boss.blast_damage_icd =
                                    boss.blast_damage_icd.max(cfg.bosses.blast_damage_icd_secs);
                                if gk && enemy.enter_glory_ready(8.0 + bonus_gk_win) {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                } else if stag
                                    && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                                {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                }
                                if p2 {
                                    out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                }
                            }
                            out.flashes.write(TriggerHitFlash {
                                entity: e,
                                duration: 0.14,
                            });
                        }
                    }
                    out.blasts.write(RadialBlastMessage {
                        origin: player_pos.0,
                        radius: 13.0,
                        speed: 54.0 * power_mult,
                        launches_brutes: true,
                        style: ShockwaveStyle::Overdrive,
                        play_explosion_sfx: true,
                        chain_depth: 1,
                        source: BlastSource::Signature,
                        is_overdrive: true,
                    });
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: -0.12,
                        recoil_roll: 0.0,
                        landing_dip: -0.30,
                        trauma: 0.75,
                    });
                }
                CharacterId::Bastion => {
                    // AEGIS SHOCKWAVE: 3.0s Fortify (-35% incoming dmg) + +22 Armor, reflects mortars, staggers foes
                    player.fortify_timer = 3.0;
                    player_hp.add_armor(cfg.player.bastion_fortify_armor);
                    for (m_tf, mut shell) in &mut mortar_q {
                        if !shell.reflected && m_tf.translation().distance(origin) <= 15.0 {
                            shell.reflected = true;
                            shell.velocity =
                                (m_tf.translation() - origin).normalize_or_zero() * 54.0
                                    + Vec3::Y * 5.0;
                            shell.lifetime = 3.0;
                            p.stats.parries += 1;
                            p.hud_feedback
                                .push_style_event("+AEGIS REFLECT", StyleFeedAccent::Cyan);
                        }
                    }
                    for (e, e_pos, _, mut vel, mut enemy, _, _, boss_opt) in &mut enemy_q {
                        let d = e_pos.0.distance(player_pos.0);
                        if d <= 11.5 {
                            enemy.shield_intact = false;
                            if let Some(mut boss) = boss_opt {
                                let (p2, gk) = boss.apply_damage(48.0 * sig_boss_mult);
                                let stag = boss.add_stagger(28.0);
                                if gk && enemy.enter_glory_ready(8.0 + bonus_gk_win) {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                } else if stag
                                    && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                                {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                }
                                if p2 {
                                    out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                }
                            } else if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win)
                            {
                                out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                            }
                            let away = (e_pos.0 - player_pos.0).normalize_or_zero();
                            vel.0 = away * 18.0 + Vec3::Y * 4.5;
                            out.flashes.write(TriggerHitFlash {
                                entity: e,
                                duration: 0.14,
                            });
                        }
                    }
                    out.shockwaves.write(SpawnShockwave {
                        origin: player_pos.0 + Vec3::Y * 0.4,
                        max_radius: 12.0,
                        duration: 0.42,
                        style: ShockwaveStyle::Parry,
                    });
                    out.sfx.write(PlaySfx::simple(SfxKind::Parry));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.06,
                        recoil_roll: 0.0,
                        landing_dip: -0.15,
                        trauma: 0.56,
                    });
                }
                CharacterId::Vulcan => {
                    // MELTDOWN BARRAGE: 3 forward thermal pilebunker blasts piercing shields (Boss ICD prevents 3x double-dip!)
                    let horiz_fwd = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
                    let blast_dir = if horiz_fwd == Vec3::ZERO {
                        Vec3::NEG_Z
                    } else {
                        horiz_fwd
                    };
                    for step in [3.5f32, 7.5, 11.5] {
                        let b_pos = player_pos.0 + blast_dir * step;
                        out.blasts.write(RadialBlastMessage {
                            origin: b_pos,
                            radius: 5.8,
                            speed: 52.0 * power_mult,
                            launches_brutes: true,
                            style: ShockwaveStyle::Explosion,
                            play_explosion_sfx: step < 4.0,
                            chain_depth: 1,
                            source: BlastSource::Signature,
                            is_overdrive: true,
                        });
                    }
                    for (e, e_pos, _, _, mut enemy, _, _, boss_opt) in &mut enemy_q {
                        let to = e_pos.0 - origin;
                        let dist = to.length();
                        if dist <= 14.5 && dist > 0.05 && forward.dot(to / dist) >= 0.55 {
                            enemy.shield_intact = false;
                            if let Some(mut boss) = boss_opt {
                                let (p2, gk) = boss.apply_damage(68.0 * sig_boss_mult);
                                let stag = boss.add_stagger(24.0);
                                boss.blast_damage_icd =
                                    boss.blast_damage_icd.max(cfg.bosses.blast_damage_icd_secs);
                                if gk && enemy.enter_glory_ready(8.0 + bonus_gk_win) {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                } else if stag
                                    && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                                {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                }
                                if p2 {
                                    out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                                }
                            }
                            out.flashes.write(TriggerHitFlash {
                                entity: e,
                                duration: 0.16,
                            });
                        }
                    }
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.11,
                        recoil_roll: 0.0,
                        landing_dip: -0.22,
                        trauma: 0.72,
                    });
                }
            }
        }
    }

    // 1. Meteor Slam trigger & landing detonation
    if p.buf.slam_pressed {
        p.buf.slam_pressed = false;
        if !player.grounded && !player.slam_active {
            player.slam_active = true;
            player.slam_start_y = player_pos.0.y;
            player.grapple_active = false;
            player.grapple_target = None;
            out.vm_anim.write(ViewmodelAnimRequest::SlamDown);
            out.sfx.write(PlaySfx::pitched(SfxKind::Dash, 0.72, 0.8));
        }
    }

    if player.slam_active && player.grounded {
        player.slam_active = false;
        let drop_height = (player.slam_start_y - player_pos.0.y).clamp(0.0, 26.0);
        let radius =
            (8.2 + drop_height * 0.45) * player.slam_radius_mult * p.upgrades.slam_radius_mult();
        let speed = (44.0 + drop_height * 1.1) * power_mult * p.upgrades.slam_speed_mult();
        let slam_origin = Vec3::new(
            player_pos.0.x,
            player_pos.0.y - 0.65,
            player_pos.0.z,
        );

        out.sfx.write(PlaySfx::simple(SfxKind::OverdriveSlam));
        out.cam_impulses.write(CameraImpulse {
            recoil_pitch: -0.11,
            recoil_roll: 0.0,
            landing_dip: -0.28,
            trauma: 0.68,
        });
        p.hud_feedback.crosshair_bloom = 1.0;

        let impl_stacks = p.upgrades.count(UpgradeId::ImplosionSlam);
        if impl_stacks > 0 || p.upgrades.has(UpgradeId::TectonicCataclysm) {
            let eh = p.upgrades.has(UpgradeId::EventHorizon);
            commands.spawn((
                Name::new("PendingImplosion"),
                ArenaEntity {
                    run_id: p.stats.run_id,
                },
                PendingImplosion {
                    origin: slam_origin,
                    radius: (radius + impl_stacks as f32 * 1.5) * if eh { 1.35 } else { 1.0 },
                    blast_speed: speed + 5.0,
                    timer: 0.35,
                    from_meteor_slam: true,
                    event_horizon: eh,
                },
            ));
            out.shockwaves.write(SpawnShockwave {
                origin: slam_origin + Vec3::Y * 0.2,
                max_radius: radius * 0.7,
                duration: 0.32,
                style: ShockwaveStyle::Normal,
            });
        } else {
            out.blasts.write(RadialBlastMessage {
                origin: slam_origin,
                radius,
                speed,
                launches_brutes: true,
                style: ShockwaveStyle::Overdrive,
                play_explosion_sfx: false,
                chain_depth: 1,
                source: BlastSource::MeteorSlam,
                is_overdrive: false,
            });
        }
        // CraterQuake: secondary delayed ring shockwave!
        if p.upgrades.has(UpgradeId::CraterQuake) {
            out.blasts.write(RadialBlastMessage {
                origin: slam_origin,
                radius: radius * 1.25,
                speed: speed * 0.85,
                launches_brutes: true,
                style: ShockwaveStyle::Explosion,
                play_explosion_sfx: false,
                chain_depth: 2,
                source: BlastSource::Aftershock,
                is_overdrive: false,
            });
        }
        p.hit_stop.trigger(HIT_STOP_NORMAL, &mut p.physics_time);
    }

    // 2. Kinetic Grapple (RMB)
    if p.buf.secondary_fire_released {
        p.buf.secondary_fire_released = false;
        if player.grapple_active {
            player.grapple_active = false;
            player.grapple_target = None;
            player.grapple_support = None;
            player_vel.0 *= 0.85;
        }
    }

    if p.buf.secondary_fire_pressed {
        p.buf.secondary_fire_pressed = false;
        let max_grapple_r = GRAPPLE_MAX_RANGE + p.upgrades.grapple_range_bonus();
        if !player.grapple_active && player.grapple_cooldown <= 0.0 {
            let mut best: Option<(Entity, Vec3, f32)> = None;
            for (e, e_pos, _, _, _, _, _, _) in &enemy_q {
                let pos = e_pos.0;
                let to = pos - origin;
                let dist = to.length();
                if dist < 2.2 || dist > max_grapple_r {
                    continue;
                }
                let dot = forward.dot(to / dist);
                if dot >= 0.88 {
                    let score = dot * 2.0 - (dist / max_grapple_r) * 0.45;
                    if best.map(|b| score > b.2).unwrap_or(true) {
                        best = Some((e, pos, score));
                    }
                }
            }
            for (e, tf) in &anchor_q {
                let pos = tf.translation() + Vec3::Y * 0.8;
                let to = pos - origin;
                let dist = to.length();
                if dist < 3.0 || dist > max_grapple_r {
                    continue;
                }
                let dot = forward.dot(to / dist);
                if dot >= 0.88 {
                    let score = dot * 1.9 - (dist / max_grapple_r) * 0.5;
                    if best.map(|b| score > b.2).unwrap_or(true) {
                        best = Some((e, pos, score));
                    }
                }
            }

            // A reserved contact is only eligible if the animated socket is in reach and visible.
            let mut support = None;
            for edge in support_contacts.graph.iter_reservations() {
                let Ok((_, _, _, _, enemy, _, _, _)) = enemy_q.get(edge.support) else {
                    continue;
                };
                if enemy.launched || enemy.being_glory_killed || enemy.pinning_player {
                    continue;
                }
                let Some(point) = support_contacts.point(edge, origin) else {
                    continue;
                };
                let offset = point - origin;
                let dist = offset.length();
                if !(2.2..=max_grapple_r).contains(&dist) {
                    continue;
                }
                let dot = forward.dot(offset / dist);
                let score = dot * 2.0 - (dist / max_grapple_r) * 0.45;
                if dot >= 0.88 && best.is_none_or(|best| score > best.2) {
                    best = Some((edge.support, point, score));
                    support = Some((edge.climber, edge.generation));
                }
            }

            if let Some((target_ent, anchor_pos, _)) = best {
                player.grapple_active = true;
                player.grapple_target = Some(target_ent);
                player.grapple_support = support;
                player.grapple_anchor_pos = anchor_pos;
                player.grapple_timer = 1.25;
                player.grapple_cooldown = GRAPPLE_COOLDOWN * player.grapple_cd_mult;
                player.slam_active = false;
                out.vm_anim.write(ViewmodelAnimRequest::GrappleFire);
                out.sfx.write(PlaySfx::simple(SfxKind::Grapple));
                out.cam_impulses.write(CameraImpulse {
                    recoil_pitch: 0.035,
                    recoil_roll: -0.025,
                    landing_dip: 0.0,
                    trauma: 0.16,
                });
            } else if player.gauntlet_mod == GauntletModId::GravityPalms {
                // GRAVITY PALMS Alt-Fire: cone gravity pull wave yanking mid-range foes into punch range!
                player.grapple_cooldown = 0.75;
                out.vm_anim.write(ViewmodelAnimRequest::GrappleFire);
                out.sfx.write(PlaySfx::pitched(SfxKind::Grapple, 0.82, 0.85));
                out.shockwaves.write(SpawnShockwave {
                    origin: origin + forward * 4.0,
                    max_radius: 7.5,
                    duration: 0.30,
                    style: ShockwaveStyle::VioletSiphon,
                });
                let pull_pt = origin + forward * 3.0;
                for (e, e_pos, _, mut vel, mut enemy, _, _, _) in &mut enemy_q {
                    if enemy.kind.is_boss() || enemy.being_glory_killed || enemy.pinning_player {
                        continue;
                    }
                    let to = e_pos.0 - origin;
                    let dist = to.length();
                    if (3.5..=16.0).contains(&dist) && forward.dot(to / dist) >= 0.45 {
                        let pull_dir = (pull_pt - e_pos.0).normalize_or_zero();
                        vel.0 = pull_dir * 26.0 + Vec3::Y * 4.0;
                        enemy.stagger_timer = enemy.stagger_timer.max(0.55);
                        out.flashes.write(TriggerHitFlash {
                            entity: e,
                            duration: 0.10,
                        });
                    }
                }
            }
        }
    }

    if player.grapple_active
        && let Some((climber, generation)) = player.grapple_support
    {
        let live = support_contacts.live(climber, generation, player.grapple_target, origin);
        if let Some((target, point)) = live
            && let Ok((_, _, _, mut velocity, mut enemy, mut friction, mut gravity, _)) =
                enemy_q.get_mut(target)
            && !enemy.launched
            && !enemy.being_glory_killed
            && !enemy.pinning_player
        {
            player.grapple_anchor_pos = point;
            // The ordinary grapple pulls the player until the tether is under tension.
            if player.grapple_timer <= 1.03
                || (player.grapple_timer <= 1.15 && point.distance(player_pos.0) <= 3.5)
            {
                let pull = (player_pos.0 - point).with_y(0.0).normalize_or_zero();
                velocity.0 = pull * 21.0 + Vec3::Y * 2.5;
                launch_enemy_state(
                    &mut enemy,
                    &mut friction,
                    &mut gravity,
                    velocity.0,
                    &p.upgrades,
                    1,
                    false,
                );
                player.grapple_active = false;
                player.grapple_target = None;
                player.grapple_support = None;
                player_vel.0 *= 0.85;
            }
        } else {
            player.grapple_active = false;
            player.grapple_target = None;
            player.grapple_support = None;
            player_vel.0 *= 0.85;
        }
    }

    // Track moving grapple target and check arrival.
    if player.grapple_active && player.grapple_support.is_none() {
        let mut target_is_enemy = false;
        let grappled_ent = player.grapple_target;
        if let Some(target_ent) = grappled_ent
            && let Ok((_, e_pos, _, _, _, _, _, _)) = enemy_q.get(target_ent)
        {
            player.grapple_anchor_pos = e_pos.0;
            target_is_enemy = true;
        }
        let dist = player.grapple_anchor_pos.distance(player_pos.0);
        if dist <= 2.6 || player.grapple_timer <= 0.0 {
            let arrived = dist <= 2.9;
            let impact_pos = player.grapple_anchor_pos;
            player.grapple_active = false;
            player.grapple_target = None;
            player_vel.y = player_vel.y.max(7.0);

            // SkyhookMomentum / OrbitalHook: Grapple arrival restores +1 Dash charge & boosts lift!
            if arrived
                && (p.upgrades.has(UpgradeId::SkyhookMomentum)
                    || p.upgrades.has(UpgradeId::OrbitalHook))
            {
                if player.dash_charges < player.max_dash_charges {
                    player.dash_charges =
                        (player.dash_charges + 1).min(player.max_dash_charges);
                }
            }
            // OrbitalHook: Grappling an enemy slams them downward into a crater shockwave!
            if arrived && target_is_enemy && p.upgrades.has(UpgradeId::OrbitalHook) {
                if let Some(te) = grappled_ent
                    && let Ok((_, _, _, mut e_vel, mut e_comp, mut e_fric, mut e_grav, _)) =
                        enemy_q.get_mut(te)
                    && !e_comp.kind.is_boss()
                {
                    e_vel.0 = Vec3::NEG_Y * 54.0;
                    launch_enemy_state(
                        &mut e_comp,
                        &mut e_fric,
                        &mut e_grav,
                        e_vel.0,
                        &p.upgrades,
                        2,
                        false,
                    );
                    e_comp.airborne_dunked = true;
                }
                out.blasts.write(RadialBlastMessage {
                    origin: impact_pos,
                    radius: 7.5,
                    speed: 44.0 * power_mult,
                    launches_brutes: true,
                    style: ShockwaveStyle::Overdrive,
                    play_explosion_sfx: true,
                    chain_depth: 1,
                    source: BlastSource::Grapple,
                    is_overdrive: false,
                });
            }

            // Volt passive: grappling an enemy triggers a chain-lightning stagger shockwave!
            if arrived && target_is_enemy && player.character == CharacterId::Volt {
                out.shockwaves.write(SpawnShockwave {
                    origin: impact_pos,
                    max_radius: 8.0,
                    duration: 0.30,
                    style: ShockwaveStyle::VoltLightning,
                });
                out.sfx.write(PlaySfx::pitched(SfxKind::Parry, 1.35, 0.72));
                for (e, e_pos, _, mut vel, mut enemy, _, _, boss_opt) in &mut enemy_q {
                    if e_pos.0.distance(impact_pos) <= 8.0 {
                        enemy.shield_intact = false;
                        if let Some(mut boss) = boss_opt {
                            let (p2, _) = boss.apply_damage(26.0 * sig_boss_mult);
                            if p2 {
                                out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                            }
                        } else if enemy.enter_glory_ready(GLORY_READY_SWARMER_SECS + bonus_gk_win) {
                            out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                        }
                        vel.0.y = vel.0.y.max(4.5);
                        out.flashes.write(TriggerHitFlash {
                            entity: e,
                            duration: 0.12,
                        });
                    }
                }
            }

            // Singularity Tether / Event Horizon / Vortex Pull / Grapple Detonator on arrival!
            let skyhook_boost = if p.upgrades.has(UpgradeId::SkyhookMomentum)
                || p.upgrades.has(UpgradeId::OrbitalHook)
            {
                10.5
            } else {
                7.0
            };
            player_vel.y = player_vel.y.max(skyhook_boost);

            if arrived
                && (p.upgrades.has(UpgradeId::SingularityTether)
                    || p.upgrades.has(UpgradeId::EventHorizon)
                    || p.upgrades.has(UpgradeId::VortexPull))
            {
                let eh = p.upgrades.has(UpgradeId::EventHorizon);
                let v_rad = (8.5 + p.upgrades.count(UpgradeId::VortexPull) as f32 * 1.4)
                    * if eh { 1.35 } else { 1.0 };
                commands.spawn((
                    Name::new("PendingImplosion"),
                    ArenaEntity {
                        run_id: p.stats.run_id,
                    },
                    PendingImplosion {
                        origin: impact_pos,
                        radius: v_rad,
                        blast_speed: 48.0 * power_mult,
                        timer: 0.32,
                        from_meteor_slam: false,
                        event_horizon: eh,
                    },
                ));
                out.shockwaves.write(SpawnShockwave {
                    origin: impact_pos,
                    max_radius: v_rad * 0.72,
                    duration: 0.30,
                    style: ShockwaveStyle::VioletSiphon,
                });
            } else if arrived && p.upgrades.has(UpgradeId::GrappleDetonator) {
                let gd = p.upgrades.count(UpgradeId::GrappleDetonator) as f32;
                out.blasts.write(RadialBlastMessage {
                    origin: impact_pos,
                    radius: 6.2 + gd * 1.3,
                    speed: (42.0 + gd * 4.0) * power_mult,
                    launches_brutes: true,
                    style: ShockwaveStyle::Overdrive,
                    play_explosion_sfx: true,
                    chain_depth: 1,
                    source: BlastSource::Grapple,
                    is_overdrive: false,
                });
            }
        }
    }

    // 3. Heavy Strike / Overdrive Strike / Parry-Deflect (LMB) + 3 Gauntlet Loadout Mods!
    if p.buf.primary_fire_pressed {
        p.buf.primary_fire_pressed = false;
        if p.combat.punch_cooldown <= 0.0 {
            let is_overdrive = p.combat.overdrive_ready;
            let mod_range_bonus = match player.gauntlet_mod {
                GauntletModId::PilebunkerLances => 2.2,
                GauntletModId::GravityPalms => 1.0,
                GauntletModId::ArcKnuckles => 0.5,
                GauntletModId::Standard => 0.0,
            };
            let range = if is_overdrive {
                OVERDRIVE_PUNCH_RANGE + mod_range_bonus
            } else {
                PUNCH_RANGE + mod_range_bonus
            };
            let mod_speed_mult = match player.gauntlet_mod {
                GauntletModId::PilebunkerLances => 1.16,
                GauntletModId::GravityPalms => 1.05,
                _ => 1.0,
            };
            let has_kinetic_charge_buff = player.kinetic_charge_timer > 0.0
                && (p.upgrades.has(UpgradeId::KineticCharge)
                    || p.upgrades.has(UpgradeId::PhantomVelocity));
            let kinetic_charge_bonus = if has_kinetic_charge_buff {
                player.kinetic_charge_timer = 0.0;
                1.0 + p.upgrades.kinetic_charge_speed_bonus()
            } else {
                1.0
            };
            let kinetic_charge_boss_bonus = if has_kinetic_charge_buff {
                p.upgrades.kinetic_charge_boss_bonus()
            } else {
                0.0
            };
            let base_speed = (if is_overdrive {
                OVERDRIVE_PUNCH_SPEED
            } else {
                BASE_PUNCH_SPEED
            }) * mod_speed_mult
                * kinetic_charge_bonus;
            let base_cone = match player.gauntlet_mod {
                GauntletModId::PilebunkerLances => 0.72,
                GauntletModId::GravityPalms => 0.36,
                _ => PUNCH_CONE_COS,
            };
            let bastion_cone_bonus = if player.character == CharacterId::Bastion
                || p.upgrades.has(UpgradeId::AegisCounter)
            {
                0.12
            } else {
                0.0
            };
            let cone_cos = if is_overdrive {
                0.34
            } else {
                (base_cone - bastion_cone_bonus).max(0.26)
            };

            if player.grapple_active {
                player.grapple_active = false;
                player.grapple_target = None;
                player.grapple_support = None;
            }

            let left = p.combat.next_left_punch;
            p.combat.next_left_punch = !p.combat.next_left_punch;
            p.combat.punch_cooldown =
                (PUNCH_COOLDOWN * p.upgrades.punch_cd_mult()).max(cfg.player.min_punch_cooldown_secs);

            let strike_req = if let Some(ref mut pk) = parkour_opt {
                match pk.mode {
                    crate::vertical_player::ParkourMode::Slide => {
                        pk.mode = crate::vertical_player::ParkourMode::None;
                        pk.active_clip = None;
                        pk.cooldown = 0.25;
                        ViewmodelAnimRequest::ParkourCombat(crate::vertical::FpPkClip::SlideToAttack)
                    }
                    crate::vertical_player::ParkourMode::PillarClimb => {
                        pk.mode = crate::vertical_player::ParkourMode::None;
                        pk.active_clip = None;
                        pk.clear_contact_anchors();
                        pk.cooldown = 0.25;
                        player_vel.0 = forward * 16.0 + Vec3::Y * 5.0;
                        ViewmodelAnimRequest::ParkourCombat(
                            crate::vertical::FpPkClip::PillarLaunchAttack,
                        )
                    }
                    crate::vertical_player::ParkourMode::WallClimb => {
                        ViewmodelAnimRequest::ParkourCombat(
                            crate::vertical::FpPkClip::HangGuardRight,
                        )
                    }
                    crate::vertical_player::ParkourMode::WallRun => {
                        ViewmodelAnimRequest::ParkourCombat(
                            crate::vertical::FpPkClip::WallJumpMelee,
                        )
                    }
                    _ if !player.grounded => ViewmodelAnimRequest::ParkourCombat(if left {
                        crate::vertical::FpPkClip::AirMeleeLeft
                    } else {
                        crate::vertical::FpPkClip::AirMeleeRight
                    }),
                    _ => {
                        if left {
                            ViewmodelAnimRequest::PunchLeft
                        } else {
                            ViewmodelAnimRequest::PunchRight
                        }
                    }
                }
            } else if left {
                ViewmodelAnimRequest::PunchLeft
            } else {
                ViewmodelAnimRequest::PunchRight
            };
            out.vm_anim.write(strike_req);
            p.hud_feedback.crosshair_bloom = if is_overdrive { 1.0 } else { 0.65 };

            let forward_speed = player_vel.0.dot(forward).max(0.0);
            let mut hit_any = false;
            let mut parried_any = false;
            let mut first_hit_pos = origin + forward * 2.2;

            // Parry incoming Mortar Shells right back at enemies/bosses!
            for (m_tf, mut shell) in &mut mortar_q {
                if shell.reflected {
                    continue;
                }
                let to_m = m_tf.translation() - origin;
                let dist = to_m.length();
                if dist <= range + 1.8 && dist > 0.01 && forward.dot(to_m / dist) >= 0.45 {
                    shell.reflected = true;
                    shell.velocity = (forward + Vec3::Y * 0.12).normalize_or_zero() * 52.0;
                    shell.lifetime = 3.0;
                    hit_any = true;
                    parried_any = true;
                    first_hit_pos = m_tf.translation();
                    p.stats.parries += 1;
                    p.stats.add_style(140.0);
                    p.hud_feedback
                        .push_style_event("+MORTAR REFLECT", StyleFeedAccent::Cyan);
                }
            }

            for (entity, target_pos_comp, target_rot, mut vel, mut enemy, mut friction, mut gravity, boss_opt) in
                &mut enemy_q
            {
                let target_pos = target_pos_comp.0;
                let to_target = target_pos - origin;
                let dist = to_target.length();
                let eff_range = if enemy.kind.is_boss() {
                    range + 1.4
                } else {
                    range
                };
                if dist > eff_range || dist < 0.001 {
                    continue;
                }
                let dir = to_target / dist;
                if forward.dot(dir) < cone_cos {
                    continue;
                }

                if !hit_any {
                    first_hit_pos = target_pos;
                }
                hit_any = true;

                let is_parry = enemy.is_parryable();
                if is_parry {
                    parried_any = true;
                    p.stats.parries += 1;
                    p.stats.add_style(120.0);
                    p.hud_feedback
                        .push_style_event("+PARRY", StyleFeedAccent::Cyan);
                    enemy.parried = true;
                }

                // Shieldbearer & Shielded Elite frontal guard: blocks standard frontal punches unless flanked, parried, Overdrive, or shield-piercing!
                let has_frontal_guard = (enemy.kind == EnemyKind::Shieldbearer
                    || enemy.affix == EliteAffix::Shielded)
                    && enemy.shield_intact;
                if has_frontal_guard && !is_overdrive && !is_parry {
                    let enemy_forward = target_rot.0 * Vec3::NEG_Z;
                    let from_enemy_to_player = -dir;
                    let frontal = enemy_forward.dot(from_enemy_to_player) > 0.35;
                    if frontal {
                        let pierces_shields = player.character == CharacterId::Colossus
                            || player.character == CharacterId::Vulcan
                            || player.gauntlet_mod == GauntletModId::PilebunkerLances
                            || p.upgrades.has(UpgradeId::TitanShackles);
                        if pierces_shields {
                            enemy.shield_intact = false;
                            enemy.shield_hp = 0.0;
                            p.stats.add_style(75.0);
                            p.hud_feedback
                                .push_style_event("+SHIELD SHATTER", StyleFeedAccent::Gold);
                            out.sfx.write(PlaySfx::simple(SfxKind::ShieldBlock));
                            if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win) {
                                out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                            }
                        } else {
                            enemy.shield_hp -= 1.0;
                            out.sfx.write(PlaySfx::simple(SfxKind::ShieldBlock));
                            out.sparks.write(SpawnSparks::metal(
                                target_pos,
                                -forward * 14.0,
                                12,
                            ));
                            if enemy.shield_hp <= 0.0 {
                                enemy.shield_intact = false;
                                p.stats.add_style(75.0);
                                p.hud_feedback
                                    .push_style_event("+SHIELD SHATTER", StyleFeedAccent::Gold);
                                if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win) {
                                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                                }
                            }
                            vel.0 = forward * 6.0;
                            continue;
                        }
                    } else {
                        enemy.shield_intact = false;
                        enemy.shield_hp = 0.0;
                        p.stats.add_style(60.0);
                        p.hud_feedback
                            .push_style_event("+SHIELD SHATTER", StyleFeedAccent::Gold);
                    }
                } else if has_frontal_guard {
                    enemy.shield_intact = false;
                    enemy.shield_hp = 0.0;
                    p.stats.add_style(75.0);
                    p.hud_feedback
                        .push_style_event("+SHIELD SHATTER", StyleFeedAccent::Gold);
                    if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win) {
                        out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }
                }

                out.flashes.write(TriggerHitFlash {
                    entity,
                    duration: if is_parry { 0.14 } else { 0.09 },
                });
                out.sparks.write(SpawnSparks::metal(
                    target_pos,
                    forward * if is_parry { 18.0 } else { 12.0 },
                    if is_parry || is_overdrive { 14 } else { 7 },
                ));

                // Bosses take controlled HP damage & escalating stagger from punches/parries/overdrive!
                if let Some(mut boss) = boss_opt {
                    let mut situational = kinetic_charge_boss_bonus;
                    if is_parry {
                        situational += p.upgrades.aegis_boss_parry_bonus();
                    }
                    if !player.grounded && p.upgrades.has(UpgradeId::GravityInverter) {
                        situational += 0.22;
                    }
                    let total_boss_mult = p.upgrades.boss_damage_mult_full(
                        player.character,
                        player.gauntlet_mod,
                        situational,
                    );
                    let base_boss_dmg = if is_parry {
                        cfg.bosses.parry_base_dmg
                    } else if is_overdrive {
                        cfg.bosses.overdrive_base_dmg
                    } else if enemy.stagger_timer > 0.0 {
                        cfg.bosses.punch_staggered_dmg
                    } else {
                        cfg.bosses.punch_base_dmg
                    };
                    let boss_dmg = base_boss_dmg * total_boss_mult;
                    let stagger_gain = if is_parry {
                        cfg.bosses.parry_stagger
                    } else if is_overdrive {
                        cfg.bosses.overdrive_stagger
                    } else {
                        cfg.bosses.punch_stagger
                    };
                    let (entered_p2, entered_gk) = boss.apply_damage(boss_dmg);
                    let staggered = boss.add_stagger(stagger_gain);
                    if entered_p2 {
                        out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                    }
                    if entered_gk && enemy.enter_glory_ready(8.0 + bonus_gk_win) {
                        out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    } else if staggered
                        && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                    {
                        out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                        p.hud_feedback
                            .push_style_event("WEAKPOINT EXPOSED!", StyleFeedAccent::Gold);
                    }
                    if is_parry || is_overdrive {
                        enemy.stagger_timer = if boss.stagger_resist_timer > 0.0 {
                            0.65
                        } else {
                            1.05
                        };
                        let launch_dir = (forward + Vec3::Y * 0.14).normalize_or_zero();
                        vel.0 = launch_dir * (36.0 * power_mult).min(52.0) + Vec3::Y * 3.5;
                        launch_enemy_state(
                            &mut enemy,
                            &mut friction,
                            &mut gravity,
                            vel.0,
                            &p.upgrades,
                            1,
                            is_overdrive,
                        );
                    } else {
                        vel.0 = forward * 7.5;
                    }
                    continue;
                }

                // Mid-Air Dunk / Spike: punching an already-airborne launched enemy while looking downward or airborne!
                let enemy_airborne = enemy.launched
                    && target_pos.y > p.layout.ground_y_at(target_pos.x, target_pos.z) + 1.4;
                if enemy_airborne && (!player.grounded || forward.y < -0.22) {
                    let horiz_fwd = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
                    vel.0 = horiz_fwd * 12.0 + Vec3::NEG_Y * 64.0;
                    let dunk_chain = enemy.chain_depth.saturating_add(1).max(2);
                    launch_enemy_state(
                        &mut enemy,
                        &mut friction,
                        &mut gravity,
                        vel.0,
                        &p.upgrades,
                        dunk_chain,
                        is_overdrive,
                    );
                    enemy.bounces_remaining = 0;
                    enemy.launch_grace = 0.0;
                    enemy.airborne_dunked = true;
                    gravity.0 = 5.5;
                    p.stats.add_style(115.0);
                    p.stats.award_bonus_score(240);
                    p.hud_feedback
                        .push_style_event("+AIR DUNK", StyleFeedAccent::Amber);
                    out.sfx.write(PlaySfx::pitched(SfxKind::OverdriveSlam, 1.25, 0.90));
                    out.shockwaves.write(SpawnShockwave {
                        origin: target_pos,
                        max_radius: 4.5,
                        duration: 0.24,
                        style: ShockwaveStyle::Overdrive,
                    });
                    continue;
                }

                // Brutes & Juggernaut Elites resist standard Heavy Strikes UNLESS Overdrive OR Parried!
                let is_heavy_resister = enemy.kind == EnemyKind::Brute
                    || enemy.affix == EliteAffix::Juggernaut;
                if is_heavy_resister && !is_overdrive && !is_parry {
                    enemy.stagger_timer = if player.character == CharacterId::Colossus
                        || player.character == CharacterId::Vulcan
                    {
                        1.05
                    } else {
                        0.62
                    };
                    if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win) {
                        out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }
                    vel.0 = forward * (11.0 * power_mult) + Vec3::Y * 2.5;
                    enemy.prev_velocity = vel.0;
                    continue;
                }

                if enemy.kind == EnemyKind::Brute && is_parry
                    && enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS + bonus_gk_win) {
                        out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }

                let launch_dir = (forward + Vec3::Y * 0.14).normalize_or_zero();
                let parry_mult = if is_parry {
                    1.28 * p.upgrades.aegis_parry_kb_mult()
                } else {
                    1.0
                };
                let air_mult = if !player.grounded && p.upgrades.has(UpgradeId::GravityInverter) {
                    1.22
                } else {
                    1.0
                };
                let siphon_damp = if enemy.siphon_buff_timer > 0.0 { 0.72 } else { 1.0 };
                let total_speed = ((base_speed + forward_speed * 0.65)
                    * parry_mult
                    * air_mult
                    * power_mult
                    * siphon_damp)
                    .min(75.0);
                vel.0 = launch_dir * total_speed + Vec3::Y * PUNCH_UPWARD_LIFT;

                let was_brute = enemy.kind == EnemyKind::Brute;
                launch_enemy_state(
                    &mut enemy,
                    &mut friction,
                    &mut gravity,
                    vel.0,
                    &p.upgrades,
                    1,
                    is_overdrive,
                );
                if is_parry && enemy.kind == EnemyKind::VolatileOrb {
                    enemy.critical_fuse = 1.15;
                }
                if was_brute {
                    out.quest_events.write(QuestEvent::BruteLaunched);
                }
            }

            // Punching Explosive Barrels rockets them forward as lethal missiles!
            for (barrel_pos, mut b_vel, mut barrel) in &mut barrel_q {
                let to_b = barrel_pos.0 - origin;
                let dist = to_b.length();
                if dist <= range && dist > 0.001 && forward.dot(to_b / dist) >= cone_cos {
                    let launch_dir = (forward + Vec3::Y * 0.16).normalize_or_zero();
                    b_vel.0 = launch_dir * (base_speed * 0.92 + forward_speed * 0.5);
                    barrel.armed = true;
                    barrel.prev_velocity = b_vel.0;
                    hit_any = true;
                    first_hit_pos = barrel_pos.0;
                }
            }
            out.structure_hits.write(crate::roadmap::collapse::StructureStrike {
                origin,
                forward,
                range,
                cone_cos,
                force: if is_overdrive { 2 } else { 1 },
            });

            // Punching a closed Map Lootbox pops it open!
            for (lb_ent, lb_tf, lb) in &lootbox_q {
                if lb.opened {
                    continue;
                }
                let center = lb_tf.translation() + Vec3::Y * 0.5;
                let to_lb = center - origin;
                let dist = to_lb.length();
                if dist <= range + 0.9 && dist > 0.001 && forward.dot(to_lb / dist) >= cone_cos * 0.82 {
                    out.open_lootboxes.write(OpenLootboxRequest { entity: lb_ent });
                    hit_any = true;
                    first_hit_pos = center;
                }
            }

            // Punching an unclaimed Relic Pedestal opens the Relic Vault!
            for (rp_ent, rp_tf, rp) in &relic_q {
                if rp.claimed {
                    continue;
                }
                let center = rp_tf.translation() + Vec3::Y * 0.8;
                let to_rp = center - origin;
                let dist = to_rp.length();
                if dist <= range + 1.0 && dist > 0.001 && forward.dot(to_rp / dist) >= cone_cos * 0.82 {
                    out.claim_relics.write(ClaimRelicPedestalRequest { entity: rp_ent });
                    hit_any = true;
                    first_hit_pos = center;
                }
            }

            if hit_any {
                p.hud_feedback.hit_marker_timer = 0.18;
                p.hud_feedback.hit_marker_kill = false;

                // ARC KNUCKLES Mod: chain-lightning stun up to 2 nearby enemies into Glory-Ready!
                if player.gauntlet_mod == GauntletModId::ArcKnuckles {
                    let mut arced = 0usize;
                    for (e, e_pos, _, mut vel, mut enemy, _, _, _) in &mut enemy_q {
                        if arced >= 2 || enemy.kind.is_boss() || enemy.launched {
                            continue;
                        }
                        if e_pos.0.distance(first_hit_pos) <= 7.2 {
                            arced += 1;
                            if enemy.enter_glory_ready(GLORY_READY_SWARMER_SECS + bonus_gk_win) {
                                out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                            }
                            vel.0.y = vel.0.y.max(3.5);
                            out.flashes.write(TriggerHitFlash {
                                entity: e,
                                duration: 0.12,
                            });
                        }
                    }
                    if arced > 0 {
                        out.shockwaves.write(SpawnShockwave {
                            origin: first_hit_pos,
                            max_radius: 7.0,
                            duration: 0.26,
                            style: ShockwaveStyle::VoltLightning,
                        });
                    }
                }

                if parried_any {
                    p.hud_feedback.parry_flash_timer = 0.48;
                    out.sfx.write(PlaySfx::simple(SfxKind::Parry));
                    out.vm_anim.write(if !player.grounded {
                        ViewmodelAnimRequest::ParkourCombat(crate::vertical::FpPkClip::AirParry)
                    } else if left {
                        ViewmodelAnimRequest::ParryLeft
                    } else {
                        ViewmodelAnimRequest::ParryRight
                    });
                    out.combat_lights.write(SpawnCombatLight {
                        origin: first_hit_pos + Vec3::Y * 0.4,
                        color: Color::srgb(0.32, 0.94, 1.0),
                        intensity: 520_000.0,
                        range: 18.0,
                        duration: 0.22,
                    });
                    // MirrorPlating: Parry restores +8 HP & +10 Kinetic Armor (1s ICD) + 6m parry ring!
                    if p.upgrades.has(UpgradeId::MirrorPlating)
                        && player_hp.mirror_plating_cd <= 0.0
                    {
                        player_hp.mirror_plating_cd = cfg.healing.mirror_plating_icd_secs;
                        player_hp.heal_with_source(cfg.healing.mirror_plating_parry_hp, false);
                        player_hp.add_armor(cfg.healing.mirror_plating_parry_armor);
                        out.blasts.write(RadialBlastMessage {
                            origin: first_hit_pos,
                            radius: 6.0,
                            speed: 34.0 * power_mult,
                            launches_brutes: false,
                            style: ShockwaveStyle::Parry,
                            play_explosion_sfx: false,
                            chain_depth: 1,
                            source: BlastSource::Aftershock,
                            is_overdrive: false,
                        });
                    }
                    // RiposteOvercharge: +2 Overdrive & +100 Style on Parry
                    if p.upgrades.has(UpgradeId::RiposteOvercharge) {
                        p.combat.add_overdrive_charge(2);
                        p.stats.add_style(100.0);
                    }
                    // ReflectorNova: +50% Overdrive charge + empowered parry blast
                    if p.upgrades.has(UpgradeId::ReflectorNova) {
                        let half_od = (p.combat.overdrive_required / 2).max(3);
                        p.combat.add_overdrive_charge(half_od);
                        out.blasts.write(RadialBlastMessage {
                            origin: first_hit_pos,
                            radius: 8.5,
                            speed: 44.0 * power_mult,
                            launches_brutes: true,
                            style: ShockwaveStyle::Parry,
                            play_explosion_sfx: false,
                            chain_depth: 1,
                            source: BlastSource::Aftershock,
                            is_overdrive: false,
                        });
                    }
                    // AegisTempest: 9.5m shockwave, +12 Armor & auto-reflect nearby mortars
                    if p.upgrades.has(UpgradeId::AegisTempest) {
                        player_hp.add_armor(12.0);
                        for (m_tf, mut shell) in &mut mortar_q {
                            if !shell.reflected && m_tf.translation().distance(origin) <= 12.0 {
                                shell.reflected = true;
                                shell.velocity =
                                    (m_tf.translation() - origin).normalize_or_zero() * 52.0
                                        + Vec3::Y * 5.0;
                                shell.lifetime = 3.0;
                            }
                        }
                        out.blasts.write(RadialBlastMessage {
                            origin: first_hit_pos,
                            radius: 9.5,
                            speed: 46.0 * power_mult,
                            launches_brutes: true,
                            style: ShockwaveStyle::Parry,
                            play_explosion_sfx: false,
                            chain_depth: 1,
                            source: BlastSource::Aftershock,
                            is_overdrive: false,
                        });
                    }
                    out.shockwaves.write(SpawnShockwave {
                        origin: first_hit_pos,
                        max_radius: 4.5,
                        duration: 0.24,
                        style: ShockwaveStyle::Parry,
                    });
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.08,
                        recoil_roll: if left { -0.055 } else { 0.055 },
                        landing_dip: -0.08,
                        trauma: 0.50,
                    });
                    p.hit_stop.trigger(HIT_STOP_PARRY, &mut p.physics_time);
                }

                if is_overdrive {
                    p.combat.overdrive_ready = false;
                    p.combat.overdrive_kills = 0;
                    out.sfx.write(PlaySfx::simple(SfxKind::OverdriveSlam));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.095,
                        recoil_roll: if left { -0.06 } else { 0.06 },
                        landing_dip: -0.10,
                        trauma: 0.62,
                    });
                    let impl_stacks = p.upgrades.count(UpgradeId::ImplosionSlam);
                    if impl_stacks > 0 {
                        let eh = p.upgrades.has(UpgradeId::EventHorizon);
                        commands.spawn((
                            Name::new("PendingImplosion"),
                            ArenaEntity {
                                run_id: p.stats.run_id,
                            },
                            PendingImplosion {
                                origin: first_hit_pos,
                                radius: (8.5 + impl_stacks as f32 * 1.6)
                                    * if eh { 1.35 } else { 1.0 },
                                blast_speed: 50.0,
                                timer: 0.35,
                                from_meteor_slam: false,
                                event_horizon: eh,
                            },
                        ));
                    } else {
                        out.shockwaves.write(SpawnShockwave {
                            origin: first_hit_pos,
                            max_radius: 7.5,
                            duration: 0.34,
                            style: ShockwaveStyle::Overdrive,
                        });
                    }
                    p.hit_stop.trigger(HIT_STOP_OVERDRIVE, &mut p.physics_time);
                } else if !parried_any {
                    out.sfx.write(PlaySfx::simple(SfxKind::HeavyStrike));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.055,
                        recoil_roll: if left { -0.038 } else { 0.038 },
                        landing_dip: 0.0,
                        trauma: 0.30,
                    });
                    out.shockwaves.write(SpawnShockwave {
                        origin: first_hit_pos,
                        max_radius: 2.6,
                        duration: 0.18,
                        style: ShockwaveStyle::Normal,
                    });
                    p.hit_stop.trigger(HIT_STOP_NORMAL, &mut p.physics_time);
                }
            } else {
                // Whiff swing — BerserkerEngine cursed downside: whiffs cost 2 HP (down to 10 HP floor)!
                if p.upgrades.has(UpgradeId::BerserkerEngine) && player_hp.current > 10.0 {
                    player_hp.current = (player_hp.current - cfg.scaling.berserker_whiff_hp_cost)
                        .max(10.0);
                    player_hp.damage_flash = (player_hp.damage_flash + 0.35).min(0.65);
                }
                out.sfx.write(PlaySfx::pitched(SfxKind::Dash, 1.38, 0.38));
                out.cam_impulses.write(CameraImpulse {
                    recoil_pitch: 0.02,
                    recoil_roll: if left { -0.02 } else { 0.02 },
                    landing_dip: 0.0,
                    trauma: 0.06,
                });
            }
        }
    }
}

#[cfg(test)]
mod support_grapple_tests {
    use super::*;
    use crate::{
        glory_kill::{CachedBoneInfo, EnemyBoneCache},
        vertical::FormationSupportGraph,
    };
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn moving_grapple_socket_rejects_occlusion_and_stale_support() {
        let mut app = crate::roadmap::tests::engine_app();
        app.init_resource::<FormationSupportGraph>();
        app.finish();
        app.cleanup();
        let socket = app
            .world_mut()
            .spawn(Transform::from_xyz(0.0, 2.0, -7.0))
            .id();
        let support = app
            .world_mut()
            .spawn(EnemyBoneCache {
                bones: [(
                    "PK_Support_UpperBack".into(),
                    CachedBoneInfo {
                        entity: socket,
                        rest_rot_in_owner: Quat::IDENTITY,
                    },
                )]
                .into(),
                ..default()
            })
            .id();
        let climber = app.world_mut().spawn_empty().id();
        let reserve = |app: &mut App| {
            app.world_mut()
                .resource_mut::<FormationSupportGraph>()
                .try_reserve(climber, support, EnemyKind::Brute, "PK_Support_UpperBack")
                .unwrap()
                .generation
        };
        let generation = reserve(&mut app);
        let query = |app: &mut App, generation| {
            app.world_mut()
                .run_system_once(move |contacts: GrappleSupportContacts| {
                    contacts.live(climber, generation, Some(support), Vec3::Y * 2.0)
                })
                .unwrap()
        };
        app.update();
        assert_eq!(
            query(&mut app, generation),
            Some((support, Vec3::new(0.0, 2.0, -7.0)))
        );
        app.world_mut()
            .get_mut::<Transform>(socket)
            .unwrap()
            .translation
            .x = 0.5;
        app.update();
        assert_eq!(
            query(&mut app, generation),
            Some((support, Vec3::new(0.5, 2.0, -7.0)))
        );
        let blocker = app
            .world_mut()
            .spawn((
                RigidBody::Static,
                Collider::cuboid(2.0, 5.0, 0.2),
                CollisionLayers::new(GameLayer::Arena, GameLayer::Player),
                Transform::from_xyz(0.0, 2.0, -3.0),
            ))
            .id();
        for _ in 0..4 {
            app.update();
        }
        assert!(query(&mut app, generation).is_none());
        assert_eq!(
            app.world()
                .resource::<FormationSupportGraph>()
                .active_edge_count(),
            1
        );
        assert!(app.world_mut().despawn(blocker));
        let new_generation = reserve(&mut app);
        for _ in 0..4 {
            app.update();
        }
        assert!(query(&mut app, generation).is_none());
        assert!(query(&mut app, new_generation).is_some());
    }
}

pub fn launch_enemy_state(
    enemy: &mut Enemy,
    friction: &mut Friction,
    gravity: &mut GravityScale,
    launch_vel: Vec3,
    upgrades: &ActiveUpgrades,
    chain_depth: u32,
    is_overdrive: bool,
) {
    enemy.launched = true;
    enemy.launched_timer = 0.0;
    enemy.airborne_launch_timer = 0.0;
    enemy.airborne_dunked = false;
    if is_overdrive {
        enemy.launched_by_overdrive = true;
    }
    enemy.launch_grace = 0.045;
    enemy.bounces_remaining = upgrades.effective_wall_bounces();
    enemy.bounces_taken = 0;
    enemy.chain_depth = enemy.chain_depth.max(chain_depth);
    enemy.prev_velocity = launch_vel;
    enemy.windup_timer = 0.0;
    enemy.charge_timer = 0.0;
    enemy.lunge_windup_timer = 0.0;
    enemy.lunge_timer = 0.0;

    if enemy.kind == EnemyKind::VolatileOrb {
        enemy.critical_fuse = 0.9;
        gravity.0 = 0.9;
    }

    if upgrades.has(UpgradeId::ZeroFriction) {
        friction.dynamic_coefficient = 0.01;
        friction.static_coefficient = 0.01;
    }
}

/// Sonic Boom Synergy (Overclocked Thrusters + Kinetic Aftershock), Phantom Velocity, + Kinetic Charge:
/// Dashing arms Kinetic Charge, resets punch cooldown with Phantom Velocity, and detonates a shockwave with Sonic Boom!
fn handle_sonic_boom_dashes(
    mut reader: MessageReader<PlayerDashed>,
    upgrades: Res<ActiveUpgrades>,
    mut combat: ResMut<CombatState>,
    mut stats: ResMut<RunStats>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut player_q: Query<&mut Player>,
    mut blasts: MessageWriter<RadialBlastMessage>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let has_kc = upgrades.has(UpgradeId::KineticCharge) || upgrades.has(UpgradeId::PhantomVelocity);
    let has_pv = upgrades.has(UpgradeId::PhantomVelocity);
    let has_sb = upgrades.has(UpgradeId::SonicBoom);
    if !has_kc && !has_sb && !has_pv {
        reader.clear();
        return;
    }
    for dash in reader.read() {
        if has_kc && let Ok(mut pl) = player_q.single_mut() {
            pl.kinetic_charge_timer = 2.6;
        }
        if has_pv {
            combat.punch_cooldown = 0.0;
        }
        if has_sb {
            let behind = dash.origin - dash.dir.normalize_or_zero() * 1.4;
            blasts.write(RadialBlastMessage {
                origin: behind,
                radius: 6.0,
                speed: 44.0 * upgrades.power_mult(),
                launches_brutes: true,
                style: ShockwaveStyle::Parry,
                play_explosion_sfx: false,
                chain_depth: 1,
                source: BlastSource::Aftershock,
                is_overdrive: false,
            });
            sfx.write(PlaySfx::pitched(SfxKind::OverdriveSlam, 1.45, 0.72));
            stats.add_style(55.0);
            hud_feedback.push_style_event("+SONIC BOOM", StyleFeedAccent::Cyan);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn dash_plow_enemies(
    upgrades: Res<ActiveUpgrades>,
    mutators: Res<RunMutators>,
    mut player_q: Query<(&Position, &Player, &mut PlayerHealth)>,
    mut enemy_q: Query<
        (
            Entity,
            &Position,
            &mut LinearVelocity,
            &mut Enemy,
            &mut Friction,
            &mut GravityScale,
        ),
        Without<Player>,
    >,
    mut flashes: MessageWriter<TriggerHitFlash>,
    mut sparks: MessageWriter<SpawnSparks>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let Ok((player_pos, player, mut player_hp)) = player_q.single_mut() else {
        return;
    };
    if !player.is_dashing() {
        return;
    }

    let p_pos = player_pos.0;
    let dash_dir = player.dash_dir.normalize_or_zero();
    let juggernaut = upgrades.has(UpgradeId::CrimsonJuggernaut);
    let ow_stacks = upgrades.count(UpgradeId::OverweightDash);
    let overweight = ow_stacks > 0 || juggernaut;
    let hit_radius = if juggernaut {
        2.75
    } else if overweight {
        2.35
    } else {
        1.7
    };

    for (entity, e_pos, mut vel, mut enemy, mut friction, mut gravity) in &mut enemy_q {
        if enemy.launched || enemy.being_glory_killed || enemy.pinning_player || enemy.kind.is_boss() {
            continue;
        }
        let diff = e_pos.0 - p_pos;
        let horiz = Vec3::new(diff.x, 0.0, diff.z);
        if horiz.length() > hit_radius || diff.y.abs() > 2.0 {
            continue;
        }

        let push_dir = (dash_dir + horiz.normalize_or_zero() * 0.45 + Vec3::Y * 0.2)
            .normalize_or_zero();

        if juggernaut {
            let broke_shield = enemy.shield_intact;
            enemy.shield_intact = false;
            enemy.shield_hp = 0.0;
            let h_cfg = crate::balance::HealingBalance::default();
            if broke_shield {
                player_hp.add_armor(6.0);
            }
            if !mutators.glory_kills_only_healing && player_hp.juggernaut_heal_cd <= 0.0 {
                player_hp.juggernaut_heal_cd = h_cfg.crimson_juggernaut_icd_secs;
                player_hp.heal_with_source(h_cfg.crimson_juggernaut_dash_hp, false);
            }
        }

        match enemy.kind {
            EnemyKind::Swarmer
            | EnemyKind::VolatileOrb
            | EnemyKind::Stalker
            | EnemyKind::Bombardier
            | EnemyKind::SiphonWeaver
            | EnemyKind::Splitter
            | EnemyKind::Phaser => {
                if overweight {
                    let speed = 42.0 + ow_stacks as f32 * 5.0;
                    vel.0 = push_dir * speed + Vec3::Y * 5.0;
                    launch_enemy_state(
                        &mut enemy,
                        &mut friction,
                        &mut gravity,
                        vel.0,
                        &upgrades,
                        1,
                        false,
                    );
                    flashes.write(TriggerHitFlash {
                        entity,
                        duration: 0.09,
                    });
                    sparks.write(SpawnSparks::metal(
                        e_pos.0,
                        dash_dir * 14.0,
                        8,
                    ));
                    sfx.write(PlaySfx::pitched(SfxKind::HeavyStrike, 1.25, 0.6));
                } else {
                    vel.0 = push_dir * 16.0 + Vec3::Y * 3.0;
                    enemy.stagger_timer = 0.35;
                    if enemy.enter_glory_ready(GLORY_READY_SWARMER_SECS) {
                        sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }
                }
            }
            EnemyKind::Brute | EnemyKind::Shieldbearer => {
                if juggernaut {
                    let speed = 48.0;
                    vel.0 = push_dir * speed + Vec3::Y * 6.0;
                    launch_enemy_state(
                        &mut enemy,
                        &mut friction,
                        &mut gravity,
                        vel.0,
                        &upgrades,
                        1,
                        false,
                    );
                    flashes.write(TriggerHitFlash {
                        entity,
                        duration: 0.12,
                    });
                    sparks.write(SpawnSparks::blood(e_pos.0, dash_dir * 16.0, 10));
                    sfx.write(PlaySfx::simple(SfxKind::OverdriveSlam));
                } else if overweight {
                    enemy.shield_intact = false;
                    enemy.stagger_timer = 0.75;
                    enemy.windup_timer = 0.0;
                    enemy.charge_timer = 0.0;
                    vel.0 = push_dir * 13.0;
                    flashes.write(TriggerHitFlash {
                        entity,
                        duration: 0.09,
                    });
                }
            }
            EnemyKind::IronWarden
            | EnemyKind::RicochetOverlord
            | EnemyKind::CryoArchon
            | EnemyKind::ApexColossus => {}
        }
    }
}

fn process_pending_implosions(
    time: Res<Time>,
    mut commands: Commands,
    mut impl_q: Query<(Entity, &mut PendingImplosion)>,
    mut enemy_q: Query<(&Position, &mut LinearVelocity, &mut Enemy, Option<&mut BossHealth>)>,
    mut blasts: MessageWriter<RadialBlastMessage>,
) {
    let dt = time.delta_secs();
    for (entity, mut imp) in &mut impl_q {
        imp.timer -= dt;
        for (pos, mut vel, mut enemy, boss_opt) in &mut enemy_q {
            if enemy.being_glory_killed || enemy.pinning_player {
                continue;
            }
            let to_center = imp.origin - pos.0;
            let dist = to_center.length();
            if dist > 0.6 && dist <= imp.radius {
                if !enemy.kind.is_boss() {
                    let pull = (to_center / dist) * 28.0;
                    vel.x = pull.x;
                    vel.z = pull.z;
                    vel.y = (pull.y + 3.0).clamp(-8.0, 12.0);
                }
                if imp.event_horizon && imp.timer <= 0.0 {
                    if let Some(mut boss) = boss_opt {
                        let _ = boss.add_stagger(24.0);
                    } else if enemy.kind == EnemyKind::Brute {
                        let _ = enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS);
                    }
                }
            }
        }
        if imp.timer <= 0.0 {
            blasts.write(RadialBlastMessage {
                origin: imp.origin,
                radius: imp.radius,
                speed: imp.blast_speed,
                launches_brutes: true,
                style: ShockwaveStyle::Overdrive,
                play_explosion_sfx: true,
                chain_depth: 1,
                source: if imp.from_meteor_slam {
                    BlastSource::MeteorSlam
                } else {
                    BlastSource::Implosion
                },
                is_overdrive: !imp.from_meteor_slam,
            });
            commands.entity(entity).try_despawn();
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn resolve_radial_blasts(
    mut commands: Commands,
    mut reader: MessageReader<RadialBlastMessage>,
    upgrades: Res<ActiveUpgrades>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut sparks: MessageWriter<SpawnSparks>,
    mut flashes: MessageWriter<TriggerHitFlash>,
    mut decals: MessageWriter<SpawnDecal>,
    mut combat_lights: MessageWriter<SpawnCombatLight>,
    mut quest_events: MessageWriter<QuestEvent>,
    mut enemy_q: Query<
        (
            Entity,
            &Position,
            &mut LinearVelocity,
            &mut Enemy,
            &mut Friction,
            &mut GravityScale,
            Option<&mut BossHealth>,
        ),
        (Without<ExplosiveBarrel>, Without<SettledDebris>),
    >,
    mut barrel_q: Query<
        (&Position, &mut LinearVelocity, &mut ExplosiveBarrel),
        Without<SettledDebris>,
    >,
    mut settled_debris_q: Query<
        (Entity, &Position, &mut LinearVelocity, &mut AngularVelocity),
        With<SettledDebris>,
    >,
) {
    for blast in reader.read() {
        shockwaves.write(SpawnShockwave {
            origin: blast.origin + Vec3::Y * 0.25,
            max_radius: blast.radius,
            duration: 0.36,
            style: blast.style,
        });
        sparks.write(SpawnSparks::metal(
            blast.origin + Vec3::Y * 0.4,
            Vec3::Y * 10.0,
            14,
        ));
        let (light_col, spawn_scorch) = match blast.style {
            ShockwaveStyle::Explosion | ShockwaveStyle::Overdrive => {
                (Color::srgb(1.0, 0.42, 0.10), true)
            }
            ShockwaveStyle::Parry | ShockwaveStyle::VoltLightning | ShockwaveStyle::Cryo => {
                (Color::srgb(0.30, 0.88, 1.0), false)
            }
            ShockwaveStyle::BloodMist => (Color::srgb(0.95, 0.10, 0.12), false),
            ShockwaveStyle::VioletSiphon | ShockwaveStyle::BossPhase => {
                (Color::srgb(0.76, 0.24, 1.0), false)
            }
            _ => (Color::srgb(1.0, 0.64, 0.22), true),
        };
        combat_lights.write(SpawnCombatLight {
            origin: blast.origin + Vec3::Y * 1.1,
            color: light_col,
            intensity: (blast.radius * 52_000.0).clamp(240_000.0, 820_000.0),
            range: (blast.radius * 2.2).clamp(14.0, 34.0),
            duration: 0.24,
        });
        if spawn_scorch {
            decals.write(SpawnDecal {
                origin: blast.origin,
                radius: (blast.radius * 0.32).clamp(1.2, 3.6),
                kind: DecalKind::Scorch,
            });
        }
        if blast.play_explosion_sfx {
            sfx.write(PlaySfx::simple(SfxKind::Explosion));
        }

        let mut enemies_launched = 0u32;

        for (entity, pos, mut vel, mut enemy, mut friction, mut gravity, boss_opt) in &mut enemy_q {
            if enemy.being_glory_killed || enemy.pinning_player {
                continue;
            }
            let diff = pos.0 - blast.origin;
            let dist = diff.length();
            if dist > blast.radius || dist < 0.001 {
                continue;
            }

            // Bosses take controlled blast damage & stagger (gated by blast_damage_icd so mob explosions cannot delete a boss!)
            if let Some(mut boss) = boss_opt {
                let cfg = crate::balance::BalanceConfig::default();
                if boss.blast_damage_icd <= 0.0 {
                    let (dmg, stag) = match blast.source {
                        BlastSource::Barrel | BlastSource::VolatileOrb => {
                            (cfg.bosses.barrel_orb_blast_dmg, cfg.bosses.barrel_orb_stagger)
                        }
                        BlastSource::MeteorSlam | BlastSource::Implosion => {
                            (cfg.bosses.meteor_slam_blast_dmg, cfg.bosses.meteor_slam_stagger)
                        }
                        BlastSource::Signature => (36.0, 14.0),
                        _ => (cfg.bosses.minor_blast_dmg, cfg.bosses.minor_blast_stagger),
                    };
                    boss.blast_damage_icd = cfg.bosses.blast_damage_icd_secs;
                    let (p2, gk) = boss.apply_damage(dmg * upgrades.boss_damage_mult());
                    let staggered = boss.add_stagger(stag);
                    if p2 {
                        sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                    }
                    if gk && enemy.enter_glory_ready(8.0) {
                        sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    } else if staggered && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs) {
                        sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }
                    flashes.write(TriggerHitFlash {
                        entity,
                        duration: 0.12,
                    });
                }
                continue;
            }

            // Radial blasts shatter Shieldbearer guards!
            if enemy.kind == EnemyKind::Shieldbearer {
                enemy.shield_intact = false;
                enemy.shield_hp = 0.0;
            }

            if enemy.kind == EnemyKind::Brute && !blast.launches_brutes {
                enemy.stagger_timer = 0.6;
                if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS) {
                    sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                }
                continue;
            }
            // Grazing outer shockwave staggers light enemies into Glory-Ready!
            if matches!(enemy.kind, EnemyKind::Swarmer | EnemyKind::Stalker)
                && dist >= blast.radius * 0.72
                && blast.source != BlastSource::MeteorSlam
            {
                let horiz = Vec3::new(diff.x, 0.0, diff.z).normalize_or_zero();
                vel.0 = horiz * 12.0 + Vec3::Y * 2.5;
                if enemy.enter_glory_ready(GLORY_READY_SWARMER_SECS) {
                    sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                }
                flashes.write(TriggerHitFlash {
                    entity,
                    duration: 0.08,
                });
                continue;
            }
            let falloff = (1.0 - (dist / blast.radius) * 0.4).clamp(0.55, 1.0);
            let horiz = Vec3::new(diff.x, 0.0, diff.z).normalize_or_zero();
            let dir = (horiz + Vec3::Y * 0.32).normalize_or_zero();
            vel.0 = dir * (blast.speed * falloff);
            let is_brute = enemy.kind == EnemyKind::Brute;
            launch_enemy_state(
                &mut enemy,
                &mut friction,
                &mut gravity,
                vel.0,
                &upgrades,
                blast.chain_depth,
                blast.is_overdrive,
            );
            enemies_launched += 1;
            if is_brute {
                quest_events.write(QuestEvent::BruteLaunched);
            }
            flashes.write(TriggerHitFlash {
                entity,
                duration: 0.09,
            });
        }

        if blast.source == BlastSource::MeteorSlam && enemies_launched > 0 {
            quest_events.write(QuestEvent::MeteorSlamLaunched(enemies_launched));
        }
        if blast.source == BlastSource::Barrel && enemies_launched > 0 {
            quest_events.write(QuestEvent::BarrelDetonatedHit);
        }

        for (pos, mut vel, mut barrel) in &mut barrel_q {
            if barrel.detonated {
                continue;
            }
            let diff = pos.0 - blast.origin;
            let dist = diff.length();
            if dist > 0.2 && dist <= blast.radius {
                let dir = (diff / dist + Vec3::Y * 0.25).normalize_or_zero();
                vel.0 = dir * (blast.speed * 0.85);
                barrel.armed = true;
                barrel.prev_velocity = vel.0;
            }
        }

        // Restore full dynamic physics on any settled corpses/gore gibs caught inside a blast!
        let r_sq = blast.radius * blast.radius;
        for (debris_ent, pos, mut vel, mut ang) in &mut settled_debris_q {
            let diff = pos.0 - blast.origin;
            let dist_sq = diff.length_squared();
            if dist_sq <= r_sq {
                let dist = dist_sq.sqrt().max(0.25);
                let falloff = (1.0 - (dist / blast.radius) * 0.5).clamp(0.4, 1.0);
                let dir = (diff / dist + Vec3::Y * 0.55).normalize_or_zero();
                vel.0 = dir * (blast.speed * 0.45 * falloff);
                ang.0 = Vec3::new(9.0, -7.0, 11.0) * falloff;
                commands
                    .entity(debris_ent)
                    .try_remove::<(Sleeping, SettledDebris)>();
            }
        }
    }
}

#[derive(Default)]
struct DominoScratch {
    spike_victims: HashSet<Entity>,
    collision_pairs: Vec<(Entity, Entity)>,
    launched_snapshot: Vec<(Entity, Vec3, Vec3, u32, EnemyKind, bool)>,
    domino_transfers: Vec<(Entity, Vec3, u32, bool, bool)>,
    instant_shatter_victims: HashSet<Entity>,
    all_instant: Vec<(Entity, bool)>,
}

/// Handles enemy-to-enemy domino velocity propagation, launched-Brute bowling ball kills,
/// and SpikePillar lethal shatters (ONLY for launched/pushed enemies — never free walking suicides!).
#[allow(clippy::too_many_arguments)]
fn domino_and_hazard_collisions(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    upgrades: Res<ActiveUpgrades>,
    mut stats: ResMut<RunStats>,
    mut combat: ResMut<CombatState>,
    mut debris_pool: ResMut<DebrisPool>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut collision_events: MessageReader<CollisionStart>,
    mut out: ShatterOutputs,
    spike_q: Query<&Transform, With<SpikePillar>>,
    mut player_q: Query<(&Position, &mut Player, &mut PlayerHealth)>,
    mut enemy_q: Query<(
        Entity,
        &Position,
        &mut LinearVelocity,
        &mut Enemy,
        &mut Friction,
        &mut GravityScale,
    )>,
    mut scratch: Local<DominoScratch>,
) {
    let DominoScratch {
        spike_victims,
        collision_pairs,
        launched_snapshot,
        domino_transfers,
        instant_shatter_victims,
        all_instant,
    } = &mut *scratch;
    spike_victims.clear();
    collision_pairs.clear();
    launched_snapshot.clear();
    domino_transfers.clear();
    instant_shatter_victims.clear();
    all_instant.clear();

    for event in collision_events.read() {
        let a = event.collider1;
        let b = event.collider2;
        if spike_q.contains(a) && enemy_q.contains(b) {
            if let Ok((_, _, _, enemy, _, _)) = enemy_q.get(b)
                && enemy.launched && !enemy.kind.is_boss() {
                    spike_victims.insert(b);
                }
        } else if spike_q.contains(b) && enemy_q.contains(a) {
            if let Ok((_, _, _, enemy, _, _)) = enemy_q.get(a)
                && enemy.launched && !enemy.kind.is_boss() {
                    spike_victims.insert(a);
                }
        } else if enemy_q.contains(a) && enemy_q.contains(b) {
            collision_pairs.push((a, b));
        }
    }

    for (e, pos, vel, enemy, _, _) in &enemy_q {
        if enemy.launched && vel.0.length_squared() >= 196.0 {
            launched_snapshot.push((
                e,
                pos.0,
                vel.0,
                enemy.chain_depth,
                enemy.kind,
                enemy.launched_by_overdrive,
            ));
        }
        // Check tight proximity to SpikePillars ONLY for launched enemies
        if enemy.launched && !enemy.kind.is_boss() {
            for spike_tf in &spike_q {
                let d = Vec2::new(
                    pos.0.x - spike_tf.translation.x,
                    pos.0.z - spike_tf.translation.z,
                )
                .length();
                if d < 1.25 && (pos.0.y - spike_tf.translation.y).abs() < 2.3 {
                    spike_victims.insert(e);
                }
            }
        }
    }

    if launched_snapshot.is_empty() && collision_pairs.is_empty() && spike_victims.is_empty() {
        return;
    }

    for &(attacker, a_pos, a_vel, a_chain, a_kind, a_od) in launched_snapshot.iter() {
        let hit_r = if a_kind == EnemyKind::Brute { 2.15 } else { 1.48 };
        for (target, t_pos, t_vel, t_enemy, _, _) in &enemy_q {
            if target == attacker
                || spike_victims.contains(&target)
                || t_enemy.being_glory_killed
                || t_enemy.pinning_player
            {
                continue;
            }
            if t_enemy.launched && t_vel.0.length_squared() > 256.0 {
                continue;
            }
            let diff = t_pos.0 - a_pos;
            if diff.length_squared() <= hit_r * hit_r {
                let next_chain = a_chain.saturating_add(1);
                if a_kind == EnemyKind::Brute && t_enemy.kind == EnemyKind::Swarmer {
                    instant_shatter_victims.insert(target);
                } else {
                    let mult = upgrades.domino_velocity_mult(next_chain);
                    let transfer_dir =
                        (a_vel.normalize_or_zero() * 0.72 + diff.normalize_or_zero() * 0.28)
                            .normalize_or_zero();
                    let speed = (a_vel.length() * 0.94 * mult).clamp(28.0, 74.0);
                    let transfer_vel = transfer_dir * speed + Vec3::Y * 4.5;
                    domino_transfers.push((
                        target,
                        transfer_vel,
                        next_chain,
                        a_kind == EnemyKind::Brute,
                        a_od,
                    ));
                }
            }
        }
    }

    for &(a, b) in collision_pairs.iter() {
        let Ok([(_, pos_a, vel_a, e_a, _, _), (_, pos_b, vel_b, e_b, _, _)]) =
            enemy_q.get_many([a, b])
        else {
            continue;
        };
        if e_a.launched && !e_b.launched && vel_a.0.length_squared() >= 196.0 {
            let next_chain = e_a.chain_depth.saturating_add(1);
            let mult = upgrades.domino_velocity_mult(next_chain);
            let dir = (vel_a.0.normalize_or_zero()
                + (pos_b.0 - pos_a.0).normalize_or_zero() * 0.3)
                .normalize_or_zero();
            let speed = (vel_a.0.length() * 0.95 * mult).clamp(28.0, 74.0);
            domino_transfers.push((
                b,
                dir * speed + Vec3::Y * 4.0,
                next_chain,
                e_a.kind == EnemyKind::Brute,
                e_a.launched_by_overdrive,
            ));
        } else if e_b.launched && !e_a.launched && vel_b.0.length_squared() >= 196.0 {
            let next_chain = e_b.chain_depth.saturating_add(1);
            let mult = upgrades.domino_velocity_mult(next_chain);
            let dir = (vel_b.0.normalize_or_zero()
                + (pos_a.0 - pos_b.0).normalize_or_zero() * 0.3)
                .normalize_or_zero();
            let speed = (vel_b.0.length() * 0.95 * mult).clamp(28.0, 74.0);
            domino_transfers.push((
                a,
                dir * speed + Vec3::Y * 4.0,
                next_chain,
                e_b.kind == EnemyKind::Brute,
                e_b.launched_by_overdrive,
            ));
        }
    }

    for &(target, new_vel, next_chain, from_brute, from_od) in domino_transfers.iter() {
        if let Ok((e, pos, mut vel, mut enemy, mut friction, mut gravity)) = enemy_q.get_mut(target) {
            if enemy.being_glory_killed || enemy.pinning_player || enemy.kind.is_boss() {
                continue;
            }
            if enemy.kind == EnemyKind::Brute && !from_brute && new_vel.length() < 52.0 {
                enemy.stagger_timer = 0.55;
                if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS) {
                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                }
                vel.0 = new_vel * 0.35;
                continue;
            }
            let is_brute = enemy.kind == EnemyKind::Brute;
            vel.0 = new_vel;
            launch_enemy_state(
                &mut enemy,
                &mut friction,
                &mut gravity,
                vel.0,
                &upgrades,
                next_chain,
                from_od,
            );
            if is_brute {
                out.quest_events.write(QuestEvent::BruteLaunched);
            }
            out.flashes.write(TriggerHitFlash {
                entity: e,
                duration: 0.08,
            });
            out.sparks.write(SpawnSparks::metal(
                pos.0,
                new_vel * 0.2,
                6,
            ));
            out.sfx.write(PlaySfx::pitched(
                SfxKind::HeavyStrike,
                (1.0 + next_chain as f32 * 0.07).min(1.85),
                0.55,
            ));
        }
    }

    if spike_victims.is_empty() && instant_shatter_victims.is_empty() {
        return;
    }

    for &e in spike_victims.iter() {
        all_instant.push((e, true));
    }
    for &e in instant_shatter_victims.iter() {
        if !spike_victims.contains(&e) {
            all_instant.push((e, false));
        }
    }
    all_instant.sort_unstable_by_key(|(e, _)| *e);
    all_instant.dedup_by_key(|(e, _)| *e);

    if let Some(assets) = assets {
        let mut p_opt = player_q.single_mut().ok();
        for &(victim, was_spike) in all_instant.iter() {
            if let Ok((e, pos, vel, enemy, _, _)) = enemy_q.get(victim) {
                if was_spike {
                    stats.add_style(65.0);
                    hud_feedback.push_style_event("+SPIKE IMPALE", StyleFeedAccent::Crimson);
                    out.quest_events.write(QuestEvent::SpikeImpale);
                }
                let player_ctx = p_opt
                    .as_mut()
                    .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                shatter_enemy(
                    &mut commands,
                    &assets,
                    &upgrades,
                    &mut stats,
                    &mut combat,
                    &mut debris_pool,
                    &mut hud_feedback,
                    player_ctx,
                    &mut out.sfx,
                    &mut out.sparks,
                    &mut out.shockwaves,
                    &mut out.blasts,
                    &mut out.cam_impulses,
                    &mut out.quest_events,
                    &mut out.hit_stop,
                    &mut out.physics_time,
                    e,
                    pos.0,
                    vel.0,
                    enemy,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn check_barrel_impacts(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    reactive_containers: Option<Res<crate::roadmap::ReactiveContainers>>,
    mut debris_pool: ResMut<DebrisPool>,
    mut barrel_sched: ResMut<BarrelRespawnSchedule>,
    stats: Res<RunStats>,
    mut blasts: MessageWriter<RadialBlastMessage>,
    mut barrel_q: Query<(
        Entity,
        &Position,
        &Rotation,
        &LinearVelocity,
        &mut ExplosiveBarrel,
        Option<&crate::roadmap::ReactiveContainer>,
    )>,
) {
    if assets.is_none() && reactive_containers.is_none() {
        return;
    }
    for (entity, b_pos, rotation, vel, mut barrel, reactive) in &mut barrel_q {
        if barrel.detonated {
            continue;
        }
        let delta_v = (barrel.prev_velocity - vel.0).length();
        let high_speed_hit = (barrel.armed && delta_v >= 11.0) || delta_v >= 19.0;
        if high_speed_hit {
            barrel.detonated = true;
            if let Some(slot) = barrel
                .spawner_index
                .and_then(|idx| barrel_sched.timers.get_mut(idx))
            {
                *slot = Some(BARREL_RESPAWN_SECS);
            }
            commands.entity(entity).try_despawn();
            if let (Some(containers), Some(reactive)) = (reactive_containers.as_deref(), reactive) {
                crate::roadmap::spawn_container_rupture(
                    &mut commands,
                    containers,
                    reactive,
                    b_pos.0,
                    rotation.0,
                    barrel.prev_velocity,
                    stats.run_id,
                );
            } else if let Some(assets) = assets.as_deref() {
                spawn_debris_burst(
                    &mut commands,
                    assets,
                    &mut debris_pool,
                    b_pos.0,
                    barrel.prev_velocity,
                    stats.run_id,
                );
            }
            blasts.write(RadialBlastMessage {
                origin: b_pos.0,
                radius: 11.0,
                speed: 52.0,
                launches_brutes: true,
                style: ShockwaveStyle::Explosion,
                play_explosion_sfx: true,
                chain_depth: 2,
                source: BlastSource::Barrel,
                is_overdrive: false,
            });
            continue;
        }
        barrel.prev_velocity = vel.0;
    }
}

#[cfg(test)]
pub(crate) fn add_barrel_scenario_systems(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        (resolve_radial_blasts, check_barrel_impacts).chain(),
    );
}

#[derive(SystemParam)]
struct ShatterCheckRes<'w> {
    time: Res<'w, Time>,
    assets: Option<Res<'w, GameAssets>>,
    layout: Res<'w, ArenaLayout>,
    director: Res<'w, WaveDirector>,
    upgrades: Res<'w, ActiveUpgrades>,
    records: Res<'w, PlayerRecords>,
    stats: ResMut<'w, RunStats>,
    combat: ResMut<'w, CombatState>,
    debris_pool: ResMut<'w, DebrisPool>,
    hud_feedback: ResMut<'w, HudFeedbackState>,
}

#[derive(Default)]
struct ShatterScratch {
    live_enemies: Vec<(Entity, Vec3)>,
}

/// Blends a reflected bounce direction toward the nearest live enemy within `max_range`
/// so pinballing enemies aggressively seek and chain-detonate packs instead of flying into corners.
fn steer_toward_nearest_enemy(
    origin: Vec3,
    base_dir: Vec3,
    self_entity: Entity,
    live_enemies: &[(Entity, Vec3)],
    max_range: f32,
    blend: f32,
) -> Vec3 {
    let max_range_sq = max_range * max_range;
    let mut best_dist_sq = max_range_sq;
    let mut best_pos: Option<Vec3> = None;
    for &(other, other_pos) in live_enemies {
        if other == self_entity {
            continue;
        }
        let d_sq = (other_pos - origin).length_squared();
        if d_sq > 0.25 && d_sq < best_dist_sq {
            best_dist_sq = d_sq;
            best_pos = Some(other_pos);
        }
    }
    let Some(target_pos) = best_pos else {
        return base_dir;
    };
    let diff = target_pos - origin;
    let to_target = Vec3::new(diff.x, diff.y.clamp(-2.5, 2.5), diff.z).normalize_or_zero();
    if to_target.length_squared() < 0.01 {
        return base_dir;
    }
    let b = blend.clamp(0.0, 0.92);
    let steered = (base_dir * (1.0 - b) + to_target * b).normalize_or_zero();
    if steered.length_squared() > 0.01 {
        steered
    } else {
        base_dir
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn check_kinetic_shatter_and_explosions(
    mut commands: Commands,
    mut r: ShatterCheckRes,
    mut out: ShatterOutputs,
    mut player_q: Query<(&Position, &mut Player, &mut PlayerHealth)>,
    mut bumper_q: Query<
        (&Transform, &mut PinballBumper),
        (Without<Enemy>, Without<ExplosiveBarrel>, Without<Player>),
    >,
    mut enemy_q: Query<
        (
            Entity,
            &Position,
            &mut LinearVelocity,
            &mut GravityScale,
            &mut Enemy,
            Option<&mut BossHealth>,
        ),
        Without<ExplosiveBarrel>,
    >,
    mut scratch: Local<ShatterScratch>,
) {
    let Some(assets) = r.assets.as_deref() else {
        return;
    };
    let time = &*r.time;
    let layout = &*r.layout;
    let director = &*r.director;
    let upgrades = &*r.upgrades;
    let records = &*r.records;
    let stats = &mut *r.stats;
    let combat = &mut *r.combat;
    let debris_pool = &mut *r.debris_pool;
    let hud_feedback = &mut *r.hud_feedback;
    let mut p_opt = player_q.single_mut().ok();

    // Reuse a live enemy snapshot when steering rebounds.
    let dt = time.delta_secs();
    scratch.live_enemies.clear();
    for (entity, e_pos, _, _, enemy, _) in &enemy_q {
        if !enemy.being_glory_killed
            && !enemy.pinning_player
            && enemy.pending_wall_shatter <= 0.0
        {
            scratch.live_enemies.push((entity, e_pos.0));
        }
    }
    let total_live_enemies = scratch.live_enemies.len();
    let homing_blend = upgrades.ricochet_homing_blend();
    let pinball_radius_mult = upgrades.pinball_shockwave_radius_mult();
    let excess_bounces = upgrades.excess_wall_bounces();

    for (entity, e_pos, mut vel, mut gravity, mut enemy, boss_opt) in &mut enemy_q {
        if enemy.being_glory_killed || enemy.pinning_player {
            enemy.launched_timer = 0.0;
            enemy.airborne_launch_timer = 0.0;
            enemy.bounces_taken = 0;
            continue;
        }

        let pos = e_pos.0;
        let floor_y = layout.ground_y_at(pos.x, pos.z);
        let is_airborne = pos.y > floor_y + 1.4;

        // Track launched & airborne launch timers
        if enemy.launched {
            enemy.launched_timer += dt;
            if is_airborne {
                enemy.airborne_launch_timer += dt;
            } else {
                enemy.airborne_launch_timer = 0.0;
            }
        } else {
            enemy.launched_timer = 0.0;
            enemy.airborne_launch_timer = 0.0;
            enemy.bounces_taken = 0;
        }

        // Complete pending brief wall-splat squash -> shatter!
        if enemy.pending_wall_shatter > 0.0 {
            enemy.pending_wall_shatter -= dt;
            vel.0 = Vec3::ZERO;
            if enemy.pending_wall_shatter <= 0.0 {
                let impact_vel = enemy.pending_wall_vel;
                let player_ctx = p_opt
                    .as_mut()
                    .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                shatter_enemy(
                    &mut commands,
                    assets,
                    upgrades,
                    stats,
                    combat,
                    debris_pool,
                    hud_feedback,
                    player_ctx,
                    &mut out.sfx,
                    &mut out.sparks,
                    &mut out.shockwaves,
                    &mut out.blasts,
                    &mut out.cam_impulses,
                    &mut out.quest_events,
                    &mut out.hit_stop,
                    &mut out.physics_time,
                    entity,
                    pos,
                    impact_vel,
                    &enemy,
                );
            }
            continue;
        }

        if enemy.kind == EnemyKind::VolatileOrb
            && enemy.critical_fuse > 0.0
            && enemy.critical_fuse <= 0.02
        {
            let player_ctx = p_opt
                .as_mut()
                .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
            shatter_enemy(
                &mut commands,
                assets,
                upgrades,
                stats,
                combat,
                debris_pool,
                hud_feedback,
                player_ctx,
                &mut out.sfx,
                &mut out.sparks,
                &mut out.shockwaves,
                &mut out.blasts,
                &mut out.cam_impulses,
                &mut out.quest_events,
                &mut out.hit_stop,
                &mut out.physics_time,
                entity,
                pos,
                enemy.prev_velocity,
                &enemy,
            );
            continue;
        }

        if enemy.launched {
            // 5-Second Airborne Ragdoll Drop Fix: clear remaining wall bounces and firmly drop the enemy!
            if enemy.airborne_launch_timer >= 5.0 {
                enemy.bounces_remaining = 0;
                vel.x *= 0.45;
                vel.z *= 0.45;
                if vel.y > 0.0 {
                    vel.y = 0.0;
                }
                vel.y = vel.y.min(-18.0);
                gravity.0 = gravity.0.max(5.5);
                enemy.prev_velocity = vel.0;
                continue;
            }

            // Frictionless Avalanche Synergy: accelerate launched enemies slightly while sliding across the floor!
            if upgrades.has(UpgradeId::FrictionlessAvalanche) && !is_airborne {
                let horiz = Vec3::new(vel.x, 0.0, vel.z);
                let hs = horiz.length();
                if hs > 6.0 && hs < 74.0 {
                    let boosted = (hs * (1.0 + 0.85 * dt)).min(74.0);
                    let dir = horiz / hs;
                    vel.x = dir.x * boosted;
                    vel.z = dir.z * boosted;
                }
            }

            // Mid-Air Dunk crater shatter on floor impact!
            if enemy.airborne_dunked
                && (!is_airborne
                    || pos.y <= floor_y + 1.45
                    || (enemy.prev_velocity - vel.0).length() >= LETHAL_DELTA_V)
            {
                let impact_pos = Vec3::new(pos.x, floor_y + 0.25, pos.z);
                out.blasts.write(RadialBlastMessage {
                    origin: impact_pos,
                    radius: 8.5,
                    speed: 48.0 * upgrades.power_mult(),
                    launches_brutes: true,
                    style: ShockwaveStyle::Overdrive,
                    play_explosion_sfx: true,
                    chain_depth: enemy.chain_depth.max(2),
                    source: BlastSource::MeteorSlam,
                    is_overdrive: enemy.launched_by_overdrive,
                });
                let impact_vel = enemy.prev_velocity;
                let player_ctx = p_opt
                    .as_mut()
                    .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                shatter_enemy(
                    &mut commands,
                    assets,
                    upgrades,
                    stats,
                    combat,
                    debris_pool,
                    hud_feedback,
                    player_ctx,
                    &mut out.sfx,
                    &mut out.sparks,
                    &mut out.shockwaves,
                    &mut out.blasts,
                    &mut out.cam_impulses,
                    &mut out.quest_events,
                    &mut out.hit_stop,
                    &mut out.physics_time,
                    entity,
                    impact_pos,
                    impact_vel,
                    &enemy,
                );
                continue;
            }

            // Auto-Finish Stragglers: never force the player to chase distant bouncing stragglers across the 160m arena!
            if !enemy.kind.is_boss() {
                let dist_to_player = p_opt
                    .as_ref()
                    .map(|(ppos, _, _)| pos.distance(ppos.0))
                    .unwrap_or(0.0);
                let is_last_wave_straggler =
                    director.remaining_to_spawn == 0 && total_live_enemies <= 4;
                let auto_finish_far = enemy.launched_timer >= AUTO_FINISH_LAUNCH_SECS
                    && dist_to_player > AUTO_FINISH_DIST;
                let auto_finish_last = is_last_wave_straggler
                    && enemy.bounces_taken >= 1
                    && enemy.bounce_cooldown <= 0.0;
                if auto_finish_far || auto_finish_last {
                    out.shockwaves.write(SpawnShockwave {
                        origin: pos,
                        max_radius: 7.5 * pinball_radius_mult,
                        duration: 0.30,
                        style: ShockwaveStyle::GoldRelic,
                    });
                    out.sparks.write(SpawnSparks::metal(pos, Vec3::Y * 14.0, 14));
                    let impact_vel = if enemy.prev_velocity.length_squared() > 1.0 {
                        enemy.prev_velocity
                    } else {
                        vel.0
                    };
                    let player_ctx = p_opt
                        .as_mut()
                        .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                    shatter_enemy(
                        &mut commands,
                        assets,
                        upgrades,
                        stats,
                        combat,
                        debris_pool,
                        hud_feedback,
                        player_ctx,
                        &mut out.sfx,
                        &mut out.sparks,
                        &mut out.shockwaves,
                        &mut out.blasts,
                        &mut out.cam_impulses,
                        &mut out.quest_events,
                        &mut out.hit_stop,
                        &mut out.physics_time,
                        entity,
                        pos,
                        impact_vel,
                        &enemy,
                    );
                    continue;
                }
            }

            // Arena Pinball Bumpers: rebound with aggressive enemy homing, or Supernova Shatter once bounce cap is hit!
            if enemy.bounce_cooldown <= 0.0
                && !enemy.kind.is_boss()
                && enemy.airborne_launch_timer < 5.0
            {
                let mut hit_bumper = false;
                let mut bumper_supernova = false;
                for (b_tf, mut bumper) in &mut bumper_q {
                    let diff = Vec3::new(
                        pos.x - b_tf.translation.x,
                        0.0,
                        pos.z - b_tf.translation.z,
                    );
                    let dist = diff.length();
                    if dist <= bumper.radius + 0.75
                        && (pos.y - b_tf.translation.y).abs() <= 2.4
                    {
                        hit_bumper = true;
                        bumper.pulse_timer = 0.35;
                        if enemy.bounces_taken >= ActiveUpgrades::MAX_EFFECTIVE_WALL_BOUNCES
                            || enemy.launched_timer >= MAX_LAUNCH_PING_PONG_SECS
                        {
                            bumper_supernova = true;
                            break;
                        }
                        let raw_out_dir = if dist > 0.05 {
                            diff / dist
                        } else {
                            Vec3::new(-vel.x, 0.0, -vel.z).normalize_or_zero()
                        };
                        let out_dir = steer_toward_nearest_enemy(
                            pos,
                            raw_out_dir,
                            entity,
                            &scratch.live_enemies,
                            RICOCHET_HOMING_RANGE,
                            homing_blend,
                        );
                        let cur_speed = vel.0.length().max(enemy.prev_velocity.length());
                        let new_speed = (cur_speed
                            * bumper.boost_mult
                            * records.hazard_mastery_mult())
                        .clamp(38.0, 76.0);
                        let lift = if enemy.airborne_launch_timer < 2.5 {
                            3.0
                        } else {
                            0.0
                        };
                        vel.0 = out_dir * new_speed + Vec3::Y * lift;
                        enemy.prev_velocity = vel.0;
                        enemy.bounce_cooldown = 0.24;
                        enemy.bounces_taken = enemy.bounces_taken.saturating_add(1);
                        enemy.chain_depth = enemy.chain_depth.saturating_add(1);

                        out.sfx.write(PlaySfx::pitched(SfxKind::Parry, 1.50, 0.80));
                        out.sparks.write(SpawnSparks::metal(b_tf.translation, out_dir * 16.0, 12));
                        out.shockwaves.write(SpawnShockwave {
                            origin: b_tf.translation + Vec3::Y * 0.2,
                            max_radius: 5.2 * pinball_radius_mult,
                            duration: 0.26,
                            style: ShockwaveStyle::Parry,
                        });
                        if excess_bounces > 0
                            || upgrades.has(UpgradeId::PinballNova)
                            || upgrades.has(UpgradeId::HyperRicochet)
                        {
                            out.blasts.write(RadialBlastMessage {
                                origin: b_tf.translation + Vec3::Y * 0.3,
                                radius: 7.5 * pinball_radius_mult,
                                speed: 46.0 * upgrades.bounce_damage_mult(),
                                launches_brutes: true,
                                style: ShockwaveStyle::GoldRelic,
                                play_explosion_sfx: false,
                                chain_depth: enemy.chain_depth,
                                source: BlastSource::Aftershock,
                                is_overdrive: enemy.launched_by_overdrive,
                            });
                        }
                        stats.add_style(95.0);
                        stats.award_bonus_score(180);
                        hud_feedback.push_style_event("+PINBALL", StyleFeedAccent::Cyan);
                        break;
                    }
                }
                if bumper_supernova {
                    let supernova_r = 10.5 * pinball_radius_mult;
                    out.blasts.write(RadialBlastMessage {
                        origin: pos,
                        radius: supernova_r,
                        speed: 56.0 * upgrades.bounce_damage_mult(),
                        launches_brutes: true,
                        style: ShockwaveStyle::GoldRelic,
                        play_explosion_sfx: true,
                        chain_depth: enemy.chain_depth.saturating_add(1),
                        source: BlastSource::Aftershock,
                        is_overdrive: enemy.launched_by_overdrive,
                    });
                    out.shockwaves.write(SpawnShockwave {
                        origin: pos,
                        max_radius: supernova_r * 1.15,
                        duration: 0.34,
                        style: ShockwaveStyle::Explosion,
                    });
                    out.sparks.write(SpawnSparks::metal(pos, -enemy.prev_velocity * 0.35, 16));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.032,
                        recoil_roll: (fastrand::f32() - 0.5) * 0.04,
                        landing_dip: -0.05,
                        trauma: 0.34,
                    });
                    hud_feedback.push_style_event("+SUPERNOVA!", StyleFeedAccent::Gold);
                    let impact_vel = enemy.prev_velocity;
                    let player_ctx = p_opt
                        .as_mut()
                        .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                    shatter_enemy(
                        &mut commands,
                        assets,
                        upgrades,
                        stats,
                        combat,
                        debris_pool,
                        hud_feedback,
                        player_ctx,
                        &mut out.sfx,
                        &mut out.sparks,
                        &mut out.shockwaves,
                        &mut out.blasts,
                        &mut out.cam_impulses,
                        &mut out.quest_events,
                        &mut out.hit_stop,
                        &mut out.physics_time,
                        entity,
                        pos,
                        impact_vel,
                        &enemy,
                    );
                    continue;
                }
                if hit_bumper {
                    continue;
                }
            }

            let delta_v = (enemy.prev_velocity - vel.0).length();
            let near_wall = pos.x.abs() >= ARENA_HALF_SIZE - 1.1
                || pos.z.abs() >= ARENA_HALF_SIZE - 1.1;

            if enemy.launch_grace <= 0.0
                && (delta_v >= LETHAL_DELTA_V || (near_wall && enemy.prev_velocity.length() >= 22.0))
            {
                // Boss wall slam deals controlled chunk damage & stagger (with ICD to prevent bounce loops!)
                if let Some(mut boss) = boss_opt {
                    let cfg = crate::balance::BalanceConfig::default();
                    if boss.wall_slam_icd <= 0.0 {
                        boss.wall_slam_icd = cfg.bosses.wall_slam_icd_secs;
                        let dmg = cfg.bosses.wall_slam_base_dmg
                            * upgrades.boss_damage_mult()
                            * upgrades.bounce_damage_mult();
                        let (p2, gk) = boss.apply_damage(dmg);
                        let staggered = boss.add_stagger(cfg.bosses.wall_slam_stagger);
                        if p2 {
                            out.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                        }
                        if gk && enemy.enter_glory_ready(8.0) {
                            out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                        } else if staggered
                            && enemy.enter_glory_ready(cfg.bosses.stagger_expose_secs)
                        {
                            out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                        }
                    }
                    enemy.launched = false;
                    enemy.launched_timer = 0.0;
                    enemy.airborne_launch_timer = 0.0;
                    enemy.bounces_taken = 0;
                    enemy.stagger_timer = 0.85;
                    gravity.0 = enemy.kind.default_gravity_scale();
                    vel.0 = Vec3::ZERO;
                    out.sparks.write(SpawnSparks::blood(pos, Vec3::Y * 12.0, 14));
                    out.sfx.write(PlaySfx::simple(SfxKind::OverdriveSlam));
                    continue;
                }

                // Kinetic Armor Plate resilience on heavies & elites:
                // First wall slam cracks a plate instead of 1-tapping elites; Parries, Overdrive,
                // Air Dunks, and x3+ ricochet chains crack 2 plates at once!
                let b_cfg = crate::balance::BalanceConfig::default();
                let required_dv = if enemy.affix == EliteAffix::Armored {
                    b_cfg.enemies.armored_plate_delta_v
                } else {
                    b_cfg.enemies.lethal_delta_v
                };
                if enemy.armor_plates > 0 && (delta_v >= required_dv || near_wall) {
                    let plate_break: u8 = if enemy.parried
                        || enemy.launched_by_overdrive
                        || enemy.airborne_dunked
                        || enemy.chain_depth >= 3
                    {
                        2
                    } else {
                        1
                    };
                    enemy.armor_plates = enemy.armor_plates.saturating_sub(plate_break);
                    enemy.plate_regen_timer = 0.0;
                    if enemy.armor_plates > 0 {
                        // Plate cracked but enemy survives: rebound gently & stagger briefly
                        enemy.launched = false;
                        enemy.launched_timer = 0.0;
                        enemy.airborne_launch_timer = 0.0;
                        enemy.bounces_taken = 0;
                        enemy.stagger_timer = 0.65;
                        enemy.wall_splat_timer = 0.22;
                        gravity.0 = enemy.kind.default_gravity_scale();
                        let rebound_dir =
                            -Vec3::new(enemy.prev_velocity.x, 0.0, enemy.prev_velocity.z)
                                .normalize_or_zero();
                        vel.0 = rebound_dir * 8.5 + Vec3::Y * 3.0;
                        out.sparks.write(SpawnSparks::metal(pos, rebound_dir * 14.0, 14));
                        out.sfx.write(PlaySfx::simple(SfxKind::ShieldBlock));
                        out.flashes.write(TriggerHitFlash {
                            entity,
                            duration: 0.14,
                        });
                        stats.add_style(55.0);
                        hud_feedback.push_style_event("+ARMOR CRACK", StyleFeedAccent::Amber);
                        continue;
                    } else {
                        // Final plate shattered! Put elite/heavy into Glory-Ready if normal hit (or shatter immediately on parry/overdrive!)
                        let instant_shatter = enemy.parried
                            || enemy.launched_by_overdrive
                            || enemy.airborne_dunked
                            || enemy.chain_depth >= 3;
                        if !instant_shatter {
                            enemy.launched = false;
                            enemy.launched_timer = 0.0;
                            enemy.airborne_launch_timer = 0.0;
                            enemy.bounces_taken = 0;
                            enemy.wall_splat_timer = 0.25;
                            gravity.0 = enemy.kind.default_gravity_scale();
                            let rebound_dir =
                                -Vec3::new(enemy.prev_velocity.x, 0.0, enemy.prev_velocity.z)
                                    .normalize_or_zero();
                            vel.0 = rebound_dir * 7.5 + Vec3::Y * 2.5;
                            if enemy.enter_glory_ready(
                                GLORY_READY_BRUTE_SECS + records.bonus_glory_window_secs(),
                            ) {
                                out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                            }
                            out.sparks.write(SpawnSparks::metal(pos, rebound_dir * 16.0, 16));
                            out.sfx.write(PlaySfx::simple(SfxKind::ShieldBlock));
                            stats.add_style(75.0);
                            hud_feedback
                                .push_style_event("+ARMOR SHATTERED!", StyleFeedAccent::Gold);
                            continue;
                        }
                    }
                }

                let force_supernova = enemy.bounces_taken >= ActiveUpgrades::MAX_EFFECTIVE_WALL_BOUNCES
                    || enemy.launched_timer >= MAX_LAUNCH_PING_PONG_SECS
                    || (enemy.bounces_taken >= 2 && enemy.bounces_remaining == 0);

                if !force_supernova
                    && enemy.bounces_remaining > 0
                    && enemy.bounce_cooldown <= 0.0
                    && enemy.kind != EnemyKind::VolatileOrb
                {
                    enemy.bounces_remaining -= 1;
                    enemy.bounces_taken = enemy.bounces_taken.saturating_add(1);
                    enemy.bounce_cooldown = 0.12;
                    enemy.wall_splat_timer = 0.22;
                    if enemy.kind == EnemyKind::Brute
                        && enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS)
                    {
                        out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                    }

                    // Use perimeter wall normal ONLY when actually colliding near outer walls;
                    // for interior pillars, presses, partitions, and balconies, reflect along the
                    // real physics impulse delta normal so ricochets bounce accurately off all geometry!
                    let impulse_normal = {
                        let d = vel.0 - enemy.prev_velocity;
                        Vec3::new(d.x, 0.0, d.z).normalize_or_zero()
                    };
                    let normal = if near_wall && pos.x.abs() >= ARENA_HALF_SIZE - 1.1 {
                        Vec3::new(-pos.x.signum(), 0.0, 0.0)
                    } else if near_wall && pos.z.abs() >= ARENA_HALF_SIZE - 1.1 {
                        Vec3::new(0.0, 0.0, -pos.z.signum())
                    } else if impulse_normal.length_squared() > 0.25 {
                        impulse_normal
                    } else {
                        -Vec3::new(enemy.prev_velocity.x, 0.0, enemy.prev_velocity.z)
                            .normalize_or_zero()
                    };
                    let incoming = enemy.prev_velocity;
                    let reflected = incoming - 2.0 * incoming.dot(normal) * normal;
                    let base_reflected_dir = reflected.normalize_or_zero();
                    let homed_dir = steer_toward_nearest_enemy(
                        pos,
                        base_reflected_dir,
                        entity,
                        &scratch.live_enemies,
                        RICOCHET_HOMING_RANGE,
                        homing_blend,
                    );
                    let new_speed = (incoming.length() * 1.15 * upgrades.bounce_damage_mult())
                        .clamp(32.0, 76.0);
                    // Stop adding upward +3.0 lift once airborne_launch_timer >= 2.5s
                    let lift = if enemy.airborne_launch_timer < 2.5 {
                        3.0
                    } else {
                        0.0
                    };
                    vel.0 = homed_dir * new_speed + Vec3::Y * lift;
                    if enemy.airborne_launch_timer >= 2.5 && vel.y > 0.0 {
                        vel.y = 0.0;
                    }
                    enemy.prev_velocity = vel.0;
                    enemy.chain_depth = enemy.chain_depth.saturating_add(1);

                    out.sparks.write(SpawnSparks::metal(
                        pos,
                        normal * 12.0,
                        12,
                    ));
                    out.sfx.write(PlaySfx::pitched(SfxKind::HeavyStrike, 1.45, 0.72));

                    // Pinball Nova / Hyper Ricochet / excess bounce stacks (>3): unleash a screen-clearing shockwave!
                    if upgrades.has(UpgradeId::PinballNova)
                        || upgrades.has(UpgradeId::HyperRicochet)
                        || excess_bounces > 0
                    {
                        let base_r = if upgrades.has(UpgradeId::HyperRicochet) {
                            9.5
                        } else if upgrades.has(UpgradeId::PinballNova) {
                            7.5
                        } else {
                            6.5
                        };
                        let r = base_r * pinball_radius_mult;
                        out.blasts.write(RadialBlastMessage {
                            origin: pos,
                            radius: r,
                            speed: 44.0 * upgrades.bounce_damage_mult(),
                            launches_brutes: true,
                            style: ShockwaveStyle::GoldRelic,
                            play_explosion_sfx: excess_bounces > 0,
                            chain_depth: enemy.chain_depth,
                            source: BlastSource::Aftershock,
                            is_overdrive: enemy.launched_by_overdrive,
                        });
                    }
                    continue;
                }

                // Instant Supernova Shatter when bounce cap (3), ping-pong cap (2.5s), terminal speed (>68m/s),
                // or high-chain final bounce (chain_depth >= 4) hits a wall!
                if force_supernova {
                    let supernova_r = 10.5 * pinball_radius_mult;
                    out.blasts.write(RadialBlastMessage {
                        origin: pos,
                        radius: supernova_r,
                        speed: 56.0 * upgrades.bounce_damage_mult(),
                        launches_brutes: true,
                        style: ShockwaveStyle::GoldRelic,
                        play_explosion_sfx: true,
                        chain_depth: enemy.chain_depth.saturating_add(1),
                        source: BlastSource::Aftershock,
                        is_overdrive: enemy.launched_by_overdrive,
                    });
                    out.shockwaves.write(SpawnShockwave {
                        origin: pos,
                        max_radius: supernova_r * 1.15,
                        duration: 0.34,
                        style: ShockwaveStyle::Explosion,
                    });
                    out.sparks.write(SpawnSparks::metal(
                        pos,
                        -enemy.prev_velocity * 0.35,
                        16,
                    ));
                    out.cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.032,
                        recoil_roll: (fastrand::f32() - 0.5) * 0.04,
                        landing_dip: -0.05,
                        trauma: 0.34,
                    });
                    hud_feedback.push_style_event("+SUPERNOVA!", StyleFeedAccent::Gold);
                    let impact_vel = enemy.prev_velocity;
                    let player_ctx = p_opt
                        .as_mut()
                        .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                    shatter_enemy(
                        &mut commands,
                        assets,
                        upgrades,
                        stats,
                        combat,
                        debris_pool,
                        hud_feedback,
                        player_ctx,
                        &mut out.sfx,
                        &mut out.sparks,
                        &mut out.shockwaves,
                        &mut out.blasts,
                        &mut out.cam_impulses,
                        &mut out.quest_events,
                        &mut out.hit_stop,
                        &mut out.physics_time,
                        entity,
                        pos,
                        impact_vel,
                        &enemy,
                    );
                } else if enemy.kind == EnemyKind::VolatileOrb {
                    let impact_vel = enemy.prev_velocity;
                    let player_ctx = p_opt
                        .as_mut()
                        .map(|(ppos, p, php)| (ppos.0, &mut **p, &mut **php));
                    shatter_enemy(
                        &mut commands,
                        assets,
                        upgrades,
                        stats,
                        combat,
                        debris_pool,
                        hud_feedback,
                        player_ctx,
                        &mut out.sfx,
                        &mut out.sparks,
                        &mut out.shockwaves,
                        &mut out.blasts,
                        &mut out.cam_impulses,
                        &mut out.quest_events,
                        &mut out.hit_stop,
                        &mut out.physics_time,
                        entity,
                        pos,
                        impact_vel,
                        &enemy,
                    );
                } else {
                    enemy.pending_wall_shatter = 0.055;
                    enemy.pending_wall_vel = enemy.prev_velocity;
                    enemy.launched = false;
                    enemy.launched_timer = 0.0;
                    enemy.airborne_launch_timer = 0.0;
                    enemy.bounces_taken = 0;
                    enemy.anim_state = EnemyAnimState::RagdollWallSplat;
                    vel.0 = Vec3::ZERO;
                    out.sparks.write(SpawnSparks::blood(
                        pos,
                        -enemy.pending_wall_vel * 0.25,
                        8,
                    ));
                }
                continue;
            }

            // Non-lethal wall bump puts heavy enemies into Glory-Ready stagger
            if enemy.launch_grace <= 0.0 && (8.0..LETHAL_DELTA_V).contains(&delta_v) {
                enemy.wall_splat_timer = 0.20;
                if matches!(enemy.kind, EnemyKind::Brute | EnemyKind::Shieldbearer)
                    && enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS)
                {
                    out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                }
            }

            let stop_thresh = if upgrades.has(UpgradeId::ZeroFriction) {
                2.2
            } else {
                4.5
            };
            if enemy.launch_grace <= 0.0 && vel.0.length() < stop_thresh {
                enemy.launched = false;
                enemy.launched_by_overdrive = false;
                enemy.launched_timer = 0.0;
                enemy.airborne_launch_timer = 0.0;
                enemy.airborne_dunked = false;
                enemy.bounces_taken = 0;
                enemy.chain_depth = 0;
                gravity.0 = enemy.kind.default_gravity_scale();
                match enemy.kind {
                    EnemyKind::Swarmer
                    | EnemyKind::Stalker
                    | EnemyKind::Bombardier
                    | EnemyKind::SiphonWeaver
                    | EnemyKind::Splitter
                    | EnemyKind::Phaser => {
                        if enemy.enter_glory_ready(GLORY_READY_SWARMER_SECS) {
                            out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                        }
                    }
                    EnemyKind::Brute | EnemyKind::Shieldbearer => {
                        if enemy.enter_glory_ready(GLORY_READY_BRUTE_SECS) {
                            out.sfx.write(PlaySfx::simple(SfxKind::GloryReadyPing));
                        }
                    }
                    EnemyKind::VolatileOrb
                    | EnemyKind::IronWarden
                    | EnemyKind::RicochetOverlord
                    | EnemyKind::CryoArchon
                    | EnemyKind::ApexColossus => {}
                }
            }
        }

        enemy.prev_velocity = vel.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn shatter_enemy(
    commands: &mut Commands,
    assets: &GameAssets,
    upgrades: &ActiveUpgrades,
    stats: &mut RunStats,
    combat: &mut CombatState,
    debris_pool: &mut DebrisPool,
    hud_feedback: &mut HudFeedbackState,
    player_ctx: Option<(Vec3, &mut Player, &mut PlayerHealth)>,
    sfx: &mut MessageWriter<PlaySfx>,
    sparks: &mut MessageWriter<SpawnSparks>,
    shockwaves: &mut MessageWriter<SpawnShockwave>,
    blasts: &mut MessageWriter<RadialBlastMessage>,
    cam_impulses: &mut MessageWriter<CameraImpulse>,
    quest_events: &mut MessageWriter<QuestEvent>,
    hit_stop: &mut HitStopState,
    physics_time: &mut Time<Physics>,
    entity: Entity,
    pos: Vec3,
    impact_vel: Vec3,
    enemy: &Enemy,
) {
    commands.entity(entity).try_despawn();

    let run_id = stats.run_id;
    let chain_depth = enemy.chain_depth.max(1);
    let score_boosted = ((enemy.score_value as f32) * upgrades.score_mult()).round() as u64;
    let prev_chain = stats.chain_kills;
    stats.register_kill(score_boosted, chain_depth);
    let new_chain = stats.chain_kills;
    let crossed_milestone = new_chain >= 5 && (new_chain / 5 > prev_chain / 5);

    if enemy.elite {
        stats.elites_slain += 1;
    }
    if enemy.kind == EnemyKind::Splitter {
        stats.splitters_slain += 1;
    } else if enemy.kind == EnemyKind::Phaser {
        stats.phasers_slain += 1;
    }
    let cfg = crate::balance::BalanceConfig::default();
    combat.add_kill(new_chain);
    if upgrades.has(UpgradeId::VampiricOverclock) {
        combat.add_overdrive_charge(1);
    }
    if upgrades.has(UpgradeId::OverclockedCore) && new_chain.is_multiple_of(2) {
        combat.add_overdrive_charge(1);
    }

    // Splitter enemy (or Elite Splitter affix) splits into 2 fast Swarmers on non-Glory-Kill shatter!
    if enemy.kind == EnemyKind::Splitter || enemy.affix == EliteAffix::Splitter {
        let lim = ARENA_HALF_SIZE - 4.0;
        for sign in [-1.4f32, 1.4] {
            let sp = Vec3::new(
                (pos.x + sign).clamp(-lim, lim),
                (pos.y - 0.5).max(0.0),
                (pos.z + sign * 0.5).clamp(-lim, lim),
            );
            spawn_enemy(commands, assets, EnemyKind::Swarmer, false, sp, run_id);
        }
        hud_feedback.push_style_event("SPLITTER MITOSIS!", StyleFeedAccent::Amber);
    }

    quest_events.write(QuestEvent::ChainReached(new_chain));

    hud_feedback.hit_marker_timer = 0.22;
    hud_feedback.hit_marker_kill = true;

    // Airborne kill quest, throttled Surge Refund (every 5 chain kills), ReaperHarvest, + Volatile splash damage
    let mut player_hp_ratio = 1.0f32;
    if let Some((player_pos, player, hp)) = player_ctx {
        let player_fwd = player.horizontal_forward();
        let player_right = player.horizontal_right();
        let grounded = player.grounded;
        let dashing = player.is_dashing();
        player_hp_ratio = (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0);

        // ReaperHarvest: every 5th shatter heals +10 HP, +8 Armor, and bursts bonus Scrap Cells!
        if upgrades.has(UpgradeId::ReaperHarvest) {
            stats.shatters_since_harvest = stats.shatters_since_harvest.saturating_add(1);
            if stats.shatters_since_harvest >= 5 {
                stats.shatters_since_harvest = 0;
                hp.heal_with_source(10.0, false);
                hp.add_armor(8.0);
                spawn_pickup_shard(commands, assets, pos, PickupKind::Scrap(6), run_id);
                hud_feedback.push_style_event("+REAPER HARVEST", StyleFeedAccent::Crimson);
            }
        }

        // Controlled Surge Refund: triggers ONCE per 5 chain kills (x5, x10, x15...) with 1.25s ICD
        let surge_tier = new_chain / cfg.player.surge_refund_chain_step.max(1);
        if surge_tier > stats.last_surge_chain_tier && stats.surge_refund_cd <= 0.0 {
            stats.last_surge_chain_tier = surge_tier;
            stats.surge_refund_cd = cfg.player.surge_refund_icd_secs;
            if player.dash_charges < player.max_dash_charges {
                player.dash_charges = (player.dash_charges + 1).min(player.max_dash_charges);
                if player.dash_charges >= player.max_dash_charges {
                    player.dash_recharge_timer = 0.0;
                }
            }
            if player.ability_cooldown > 0.0 {
                player.ability_cooldown =
                    (player.ability_cooldown - cfg.player.surge_refund_ability_cd_secs).max(0.0);
            }
            hud_feedback.crosshair_bloom = (hud_feedback.crosshair_bloom + 0.35).min(1.0);
            hud_feedback.push_style_event("+SURGE REFUND", StyleFeedAccent::Cyan);
        }

        if !grounded {
            stats.add_style(30.0);
            quest_events.write(QuestEvent::AirborneKill);
        }

        let volatile_hazard =
            enemy.kind == EnemyKind::VolatileOrb || enemy.affix == EliteAffix::Volatile;
        if volatile_hazard && !dashing {
            let to_orb = pos - player_pos;
            let dist = to_orb.length();
            let blast_r = if enemy.kind == EnemyKind::VolatileOrb {
                6.2
            } else {
                5.2
            };
            if dist <= blast_r {
                let rel = compute_damage_angle(
                    to_orb.normalize_or_zero(),
                    player_fwd,
                    player_right,
                );
                let base_splash = if enemy.kind == EnemyKind::VolatileOrb {
                    cfg.enemies.volatile_orb_splash_dmg
                } else {
                    18.0
                };
                let splash_dmg = base_splash
                    * stats.difficulty.damage_mult()
                    * SelectedOverclock::damage_mult(stats.overclock_tier)
                    * cfg.wave_damage_mult(stats.wave)
                    * upgrades.incoming_damage_mult();
                if hp.apply_damage(splash_dmg, rel) {
                    stats.penalize_style_on_hit();
                    sfx.write(PlaySfx::simple(SfxKind::PlayerHurt));
                    cam_impulses.write(CameraImpulse {
                        recoil_pitch: 0.085,
                        recoil_roll: 0.075,
                        landing_dip: -0.14,
                        trauma: 0.60,
                    });
                }
            }
        }
    }

    // Chain-combo pitch-escalated shatter audio (additional ±8% jitter applied inside audio.rs)
    let pitch = (1.0 + (new_chain.saturating_sub(1) as f32) * 0.05).min(1.95);
    sfx.write(PlaySfx::pitched(SfxKind::Shatter, pitch, 0.85));

    // Escalating Chain-Kill Frenzy: every 5th chain kill (x5, x10, x15, x20, x25+) triggers
    // crisp micro-hitstop, harmonic Parry+Shatter layer, camera punch, shockwave, and escalating HUD callout!
    if crossed_milestone {
        let tier_u32 = (new_chain / 5).min(6);
        let tier = tier_u32 as f32;
        hit_stop.trigger(HIT_STOP_CHAIN_MILESTONE, physics_time);
        sfx.write(PlaySfx::pitched(
            SfxKind::Parry,
            (1.15 + tier * 0.14).min(2.1),
            0.92,
        ));
        sfx.write(PlaySfx::pitched(
            SfxKind::Shatter,
            (1.28 + tier * 0.14).min(2.15),
            0.95,
        ));
        let punch = (1.0 + tier * 0.18).min(1.85);
        cam_impulses.write(CameraImpulse {
            recoil_pitch: 0.030 * punch,
            recoil_roll: (if tier_u32.is_multiple_of(2) {
                0.032
            } else {
                -0.032
            }) * punch,
            landing_dip: -0.055 * punch,
            trauma: (0.26 * punch).min(0.55),
        });
        let burst_style = if tier_u32 % 2 == 1 {
            ShockwaveStyle::GoldRelic
        } else {
            ShockwaveStyle::Explosion
        };
        shockwaves.write(SpawnShockwave {
            origin: pos,
            max_radius: (7.5 + tier * 1.4).min(15.0),
            duration: 0.32,
            style: burst_style,
        });
        hud_feedback.crosshair_bloom = 1.0;
        hud_feedback.chain_callout_timer = 1.15;
        hud_feedback.chain_callout_tier = tier_u32.min(5) as u8;
        let (callout_label, callout_accent) = match tier_u32 {
            1 => ("OVERKILL!", StyleFeedAccent::Amber),
            2 => ("KINETIC GOD!", StyleFeedAccent::Gold),
            3 => ("UNSTOPPABLE!", StyleFeedAccent::Cyan),
            4 => ("DOPAMINE OVERLOAD!", StyleFeedAccent::Crimson),
            _ => ("REALITY SHATTERED!", StyleFeedAccent::Gold),
        };
        hud_feedback.push_style_event(callout_label, callout_accent);
    }

    spawn_debris_burst_for_act(
        commands,
        assets,
        debris_pool,
        pos,
        impact_vel,
        stats.act,
        run_id,
    );
    // Mix in 2-3 visceral gore gibs + arterial blood droplets on lethal shatters (capped in DebrisPool)
    spawn_gore_gib_burst_count(
        commands,
        assets,
        debris_pool,
        pos,
        impact_vel,
        &[0, 4, 1],
        3,
        run_id,
    );

    // Intensified SpawnSparks bursts & shockwave intensity on x4+ domino shatters (strictly capped in VfxParticlePool)
    let domino_frenzy = new_chain >= 4 || chain_depth >= 4;
    let metal_sparks = if domino_frenzy {
        (10 + (new_chain as usize / 3)).min(18)
    } else {
        6
    };
    let blood_sparks = if domino_frenzy {
        (12 + (new_chain as usize / 3)).min(20)
    } else {
        8
    };
    sparks.write(SpawnSparks::metal(pos, -impact_vel * 0.35, metal_sparks));
    sparks.write(SpawnSparks::blood(pos, -impact_vel * 0.30, blood_sparks));
    if domino_frenzy && !crossed_milestone {
        let ring_style = if new_chain >= 10 {
            ShockwaveStyle::GoldRelic
        } else if new_chain >= 7 {
            ShockwaveStyle::Overdrive
        } else {
            ShockwaveStyle::Parry
        };
        shockwaves.write(SpawnShockwave {
            origin: pos,
            max_radius: 4.6 + (new_chain.min(20) as f32) * 0.28,
            duration: 0.24,
            style: ring_style,
        });
    }

    // Drop magnetized XP shard always
    spawn_pickup_shard(commands, assets, pos, PickupKind::Xp(enemy.xp_value), run_id);

    // Drop Scrap Cells for the Between-Act Mid-Run Forge economy!
    let drop_scrap_amt: u32 = if enemy.elite {
        12
    } else if matches!(
        enemy.kind,
        EnemyKind::Brute
            | EnemyKind::Shieldbearer
            | EnemyKind::Splitter
            | EnemyKind::Phaser
            | EnemyKind::Bombardier
            | EnemyKind::SiphonWeaver
    ) {
        6
    } else if fastrand::f32() < 0.38 {
        4
    } else {
        0
    };
    if drop_scrap_amt > 0 {
        let scrap_mult = if upgrades.has(UpgradeId::BloodContract) {
            1.45
        } else {
            1.0
        };
        let amt = (drop_scrap_amt as f32 * scrap_mult).round() as u32;
        spawn_pickup_shard(commands, assets, pos, PickupKind::Scrap(amt.max(1)), run_id);
    }

    // Push-forward healing economy:
    // Glory Kills are the primary sustain engine. Shatters only drop throttled Health Shards
    // on Brute/Elite shatters or low-HP Overdrive/x5+ chain shatters (never flooding the arena!).
    let heavy_or_elite = enemy.kind == EnemyKind::Brute || enemy.elite;
    let low_hp_chain = player_hp_ratio < cfg.healing.low_hp_shatter_drop_threshold
        && (stats.chain_kills >= 5 || enemy.launched_by_overdrive);
    if stats.shatter_health_drop_cd <= 0.0 && (heavy_or_elite || low_hp_chain) {
        stats.shatter_health_drop_cd = cfg.healing.shatter_health_drop_icd_secs;
        let heal_mult = SelectedOverclock::heal_mult(stats.overclock_tier);
        let heal_amt = cfg.healing.heavy_shatter_shard_hp * heal_mult;
        spawn_pickup_shard(commands, assets, pos, PickupKind::Health(heal_amt), run_id);
    }

    // Controlled recursive chain blasts: strictly capped at `max_aftershock_chain_depth` (depth 3)
    // with smooth decay per recursion step so chain explosions feel great without infinite screen clears!
    let can_chain_blast = chain_depth < cfg.scaling.max_aftershock_chain_depth;
    let depth_decay = cfg
        .scaling
        .aftershock_depth_decay
        .powi(chain_depth.saturating_sub(1) as i32);
    let innate_volatile =
        enemy.kind == EnemyKind::VolatileOrb || enemy.affix == EliteAffix::Volatile;
    let relic_volatile = can_chain_blast
        && ((upgrades.has(UpgradeId::ShatterCurse) && chain_depth <= 2)
            || (upgrades.has(UpgradeId::VolatileBlood)
                && chain_depth <= 2
                && fastrand::f32() < 0.30));
    let aftershock_stacks = upgrades.count(UpgradeId::KineticAftershock);
    if innate_volatile || relic_volatile {
        let base_r = if innate_volatile { 9.5 } else { 7.2 };
        let base_s = if innate_volatile { 50.0 } else { 42.0 };
        blasts.write(RadialBlastMessage {
            origin: pos,
            radius: base_r * depth_decay.max(0.55),
            speed: base_s * depth_decay.max(0.60),
            launches_brutes: innate_volatile || chain_depth <= 1,
            style: ShockwaveStyle::Explosion,
            play_explosion_sfx: true,
            chain_depth: chain_depth.saturating_add(1),
            source: if innate_volatile {
                BlastSource::VolatileOrb
            } else {
                BlastSource::Aftershock
            },
            is_overdrive: enemy.launched_by_overdrive,
        });
    } else if aftershock_stacks > 0 && can_chain_blast {
        let stack_r = crate::balance::diminishing_stack_sum(aftershock_stacks, 1.2, 0.72);
        let stack_s = crate::balance::diminishing_stack_sum(aftershock_stacks, 4.5, 0.72);
        blasts.write(RadialBlastMessage {
            origin: pos,
            radius: (4.6 + stack_r) * depth_decay.max(0.55),
            speed: (34.0 + stack_s) * depth_decay.max(0.60),
            launches_brutes: aftershock_stacks >= 2 && chain_depth <= 1,
            style: ShockwaveStyle::Normal,
            play_explosion_sfx: false,
            chain_depth: chain_depth.saturating_add(1),
            source: BlastSource::Aftershock,
            is_overdrive: enemy.launched_by_overdrive,
        });
    }
}

pub fn spawn_debris_burst(
    commands: &mut Commands,
    assets: &GameAssets,
    debris_pool: &mut DebrisPool,
    origin: Vec3,
    impact_vel: Vec3,
    run_id: u32,
) {
    spawn_debris_burst_for_act(
        commands,
        assets,
        debris_pool,
        origin,
        impact_vel,
        BiomeAct::Act1Foundry,
        run_id,
    );
}

pub fn spawn_debris_burst_for_act(
    commands: &mut Commands,
    assets: &GameAssets,
    debris_pool: &mut DebrisPool,
    origin: Vec3,
    impact_vel: Vec3,
    act: BiomeAct,
    run_id: u32,
) {
    let count = 6 + fastrand::usize(0..3);
    for i in 0..count {
        while debris_pool.entities.len() >= MAX_DEBRIS {
            if let Some(oldest) = debris_pool.entities.pop_front() {
                commands.entity(oldest).try_despawn();
            }
        }

        let direct_mesh = if act == BiomeAct::Act2CryoVault && i % 2 == 0 {
            assets.cryo_debris_mesh.clone()
        } else if act == BiomeAct::Act3ReactorCore && i % 2 == 0 {
            assets.reactor_debris_mesh.clone()
        } else {
            assets.debris_meshes[i % assets.debris_meshes.len()].clone()
        };
        let offset = Vec3::new(
            (fastrand::f32() - 0.5) * 0.85,
            (fastrand::f32() - 0.25) * 0.85,
            (fastrand::f32() - 0.5) * 0.85,
        );
        let scatter = offset.normalize_or_zero() * (7.0 + fastrand::f32() * 7.0)
            - impact_vel * 0.22
            + Vec3::Y * (3.5 + fastrand::f32() * 4.0);
        let ang = Vec3::new(
            (fastrand::f32() - 0.5) * 20.0,
            (fastrand::f32() - 0.5) * 20.0,
            (fastrand::f32() - 0.5) * 20.0,
        );

        let id = if let (Some(mesh), Some(mat)) = (direct_mesh, assets.atlas_material.clone()) {
            commands
                .spawn((
                    (
                        Name::new("Debris"),
                        ArenaEntity { run_id },
                        Debris { lifetime: 7.5 },
                        Mesh3d(mesh),
                        MeshMaterial3d(mat),
                        bevy::light::NotShadowCaster,
                        Transform::from_translation(origin + offset),
                        TransformInterpolation,
                    ),
                    (
                        RigidBody::Dynamic,
                        Collider::cuboid(0.24, 0.20, 0.24),
                        LinearVelocity(scatter),
                        AngularVelocity(ang),
                        MaxLinearSpeed(45.0),
                        MaxAngularSpeed(24.0),
                        Restitution::new(0.45),
                        Friction::new(0.45),
                        CollisionLayers::new(GameLayer::Debris, [GameLayer::Arena]),
                    ),
                ))
                .id()
        } else {
            let scene = if act == BiomeAct::Act2CryoVault && i % 2 == 0 {
                assets.cryo_debris_scene.clone()
            } else if act == BiomeAct::Act3ReactorCore && i % 2 == 0 {
                assets.reactor_debris_scene.clone()
            } else {
                assets.debris_scenes[i % assets.debris_scenes.len()].clone()
            };
            commands
                .spawn((
                    (
                        Name::new("Debris"),
                        ArenaEntity { run_id },
                        Debris { lifetime: 7.5 },
                        WorldAssetRoot(scene),
                        RigAnimationBinding {
                            graph: None,
                            initial_clip: None,
                            loop_initial: false,
                            render_layer: None,
                            disable_shadows: true,
                            owner_entity: None,
                        },
                        Transform::from_translation(origin + offset),
                        TransformInterpolation,
                    ),
                    (
                        RigidBody::Dynamic,
                        Collider::cuboid(0.24, 0.20, 0.24),
                        LinearVelocity(scatter),
                        AngularVelocity(ang),
                        MaxLinearSpeed(45.0),
                        MaxAngularSpeed(24.0),
                        Restitution::new(0.45),
                        Friction::new(0.45),
                        CollisionLayers::new(GameLayer::Debris, [GameLayer::Arena]),
                    ),
                ))
                .id()
        };

        debris_pool.entities.push_back(id);
    }
}

/// Bursts 6–10 gore gibs (`gib_*.glb`) into the capped `DebrisPool` (`MAX_DEBRIS`).
pub fn spawn_gore_gib_burst(
    commands: &mut Commands,
    assets: &GameAssets,
    debris_pool: &mut DebrisPool,
    origin: Vec3,
    impact_vel: Vec3,
    preferred_indices: &[usize],
    run_id: u32,
) {
    let count = 6 + fastrand::usize(0..5); // 6..=10 gore gibs
    spawn_gore_gib_burst_count(
        commands,
        assets,
        debris_pool,
        origin,
        impact_vel,
        preferred_indices,
        count,
        run_id,
    );
}

#[allow(clippy::too_many_arguments)]
fn spawn_gore_gib_burst_count(
    commands: &mut Commands,
    assets: &GameAssets,
    debris_pool: &mut DebrisPool,
    origin: Vec3,
    impact_vel: Vec3,
    preferred_indices: &[usize],
    count: usize,
    run_id: u32,
) {
    for i in 0..count {
        while debris_pool.entities.len() >= MAX_DEBRIS {
            if let Some(oldest) = debris_pool.entities.pop_front() {
                commands.entity(oldest).try_despawn();
            }
        }

        let gib_idx = if i < preferred_indices.len() {
            preferred_indices[i] % assets.gib_scenes.len()
        } else {
            fastrand::usize(0..assets.gib_scenes.len())
        };
        let offset = Vec3::new(
            (fastrand::f32() - 0.5) * 0.75,
            (fastrand::f32() - 0.2) * 0.75,
            (fastrand::f32() - 0.5) * 0.75,
        );
        let scatter = offset.normalize_or_zero() * (8.5 + fastrand::f32() * 8.5)
            + impact_vel * 0.28
            + Vec3::Y * (4.5 + fastrand::f32() * 5.0);
        let ang = Vec3::new(
            (fastrand::f32() - 0.5) * 22.0,
            (fastrand::f32() - 0.5) * 22.0,
            (fastrand::f32() - 0.5) * 22.0,
        );

        let id = if let (Some(mesh), Some(mat)) = (
            assets.gib_meshes[gib_idx].clone(),
            assets.atlas_material.clone(),
        ) {
            commands
                .spawn((
                    (
                        Name::new("GoreGib"),
                        ArenaEntity { run_id },
                        Debris { lifetime: 9.0 },
                        Mesh3d(mesh),
                        MeshMaterial3d(mat),
                        bevy::light::NotShadowCaster,
                        Transform::from_translation(origin + offset),
                        TransformInterpolation,
                    ),
                    (
                        RigidBody::Dynamic,
                        Collider::cuboid(0.18, 0.16, 0.18),
                        LinearVelocity(scatter),
                        AngularVelocity(ang),
                        MaxLinearSpeed(45.0),
                        MaxAngularSpeed(24.0),
                        Restitution::new(0.38),
                        Friction::new(0.55),
                        CollisionLayers::new(GameLayer::Debris, [GameLayer::Arena]),
                    ),
                ))
                .id()
        } else {
            let scene = assets.gib_scenes[gib_idx].clone();
            commands
                .spawn((
                    (
                        Name::new("GoreGib"),
                        ArenaEntity { run_id },
                        Debris { lifetime: 9.0 },
                        WorldAssetRoot(scene),
                        RigAnimationBinding {
                            graph: None,
                            initial_clip: None,
                            loop_initial: false,
                            render_layer: None,
                            disable_shadows: true,
                            owner_entity: None,
                        },
                        Transform::from_translation(origin + offset),
                        TransformInterpolation,
                    ),
                    (
                        RigidBody::Dynamic,
                        Collider::cuboid(0.18, 0.16, 0.18),
                        LinearVelocity(scatter),
                        AngularVelocity(ang),
                        MaxLinearSpeed(45.0),
                        MaxAngularSpeed(24.0),
                        Restitution::new(0.38),
                        Friction::new(0.55),
                        CollisionLayers::new(GameLayer::Debris, [GameLayer::Arena]),
                    ),
                ))
                .id()
        };

        debris_pool.entities.push_back(id);
    }
}

#[derive(Component)]
pub(crate) struct SettledDebris;

/// Selectively enables `SweptCcd` in-place via `CcdFilter` (zero archetype moves!) ONLY for
/// launched or high-velocity enemies (> 16 m/s), using `SweepMode::Linear` since enemy rotation
/// is locked. Preserves 100% anti-tunneling with zero CCD cost on walking crowds.
fn sync_enemy_swept_ccd(mut q: Query<(&Enemy, &LinearVelocity, &mut SweptCcd)>) {
    for (enemy, vel, mut ccd) in &mut q {
        let speed_sq = vel.0.length_squared();
        let needs_ccd = enemy.launched || speed_sq > 256.0;
        if needs_ccd {
            if ccd.filter != CcdFilter::DEFAULT {
                ccd.filter = CcdFilter::DEFAULT;
            }
        } else if speed_sq < 144.0 && ccd.filter != CcdFilter::NONE {
            ccd.filter = CcdFilter::NONE;
        }
    }
}

#[allow(clippy::type_complexity)]
fn tick_debris_lifetime(
    time: Res<Time>,
    mut commands: Commands,
    mut debris_pool: ResMut<DebrisPool>,
    mut q: Query<(
        Entity,
        &mut Debris,
        Option<&mut LinearVelocity>,
        Option<&mut AngularVelocity>,
        Has<SettledDebris>,
        Option<&crate::glory_kill::GloryKillRagdoll>,
        Option<&crate::assets::BoundAnimationPlayer>,
        Has<crate::roadmap::parasite::ReservedBody>,
    )>,
    anim_graph_q: Query<&AnimationGraphHandle>,
) {
    let dt = time.delta_secs();
    let mut removed = false;
    for (entity, mut d, lin_opt, ang_opt, settled, rag_opt, bound_opt, reserved) in &mut q {
        if reserved {
            continue;
        }
        d.lifetime -= dt;
        if d.lifetime <= 0.0 {
            commands.entity(entity).try_despawn();
            removed = true;
            continue;
        }
        // Put settled debris, gore gibs, and ragdoll corpses to sleep so Avian skips solver
        // work and detach AnimationGraphHandle on settled corpses so Bevy skips bone evaluation
        // AND Transform propagation while preserving exact settled poses!
        if !settled
            && let (Some(mut lin), Some(mut ang)) = (lin_opt, ang_opt)
        {
            let ready_to_sleep = rag_opt
                .map(|r| r.age > 1.35)
                .unwrap_or(d.lifetime < 6.5);
            if ready_to_sleep
                && lin.0.length_squared() < 0.25
                && ang.0.length_squared() < 0.50
            {
                lin.0 = Vec3::ZERO;
                ang.0 = Vec3::ZERO;
                commands.entity(entity).try_insert((Sleeping, SettledDebris));
                if rag_opt.is_some()
                    && let Some(bound) = bound_opt
                    && anim_graph_q.contains(bound.player_entity)
                {
                    commands
                        .entity(bound.player_entity)
                        .try_remove::<AnimationGraphHandle>();
                }
            }
        }
    }
    if removed {
        debris_pool.entities.retain(|e| q.contains(*e));
    }
}

/// Guarantees zero NaN physics positions/velocities and zero out-of-bounds tunneling across all dynamic entities.
/// Operates strictly on Avian `Position` and `LinearVelocity` — never writes `Transform` in `FixedUpdate`!
fn enforce_arena_bounds_and_nan_guard(
    layout: Res<ArenaLayout>,
    mut q: Query<(&mut Position, &mut LinearVelocity), With<RigidBody>>,
) {
    let max_coord = ARENA_HALF_SIZE + 0.2;
    let floor_min = layout.min_floor_y();
    let min_y = floor_min - 1.5;
    for (mut pos, mut vel) in &mut q {
        if !vel.0.is_finite() {
            vel.0 = Vec3::ZERO;
        }
        let p = pos.0;
        if !p.is_finite() {
            pos.0 = Vec3::new(0.0, layout.ground_y_at(0.0, 0.0) + 2.0, 0.0);
            vel.0 = Vec3::ZERO;
            continue;
        }
        let out_x = p.x.abs() > max_coord;
        let out_z = p.z.abs() > max_coord;
        let out_y = p.y < min_y || p.y > 52.0;
        if out_x || out_z || out_y {
            let mut fixed = p;
            if out_x {
                fixed.x = fixed.x.clamp(-max_coord, max_coord);
                vel.x = -vel.x * 0.4;
            }
            if out_z {
                fixed.z = fixed.z.clamp(-max_coord, max_coord);
                vel.z = -vel.z * 0.4;
            }
            if out_y {
                fixed.y = fixed.y.clamp(floor_min + 1.0, 48.0);
                vel.y = 0.0;
            }
            pos.0 = fixed;
        }
    }
}
