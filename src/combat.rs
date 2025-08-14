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

