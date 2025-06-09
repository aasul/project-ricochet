use crate::{
    arena::ArenaLayout,
    enemies::{BossHealth, Enemy, EnemyKind, WaveDirector},
    player::Player,
    save::UserSettings,
    state::{BiomeAct, GameState, RunStats},
};
use bevy::{
    audio::{AudioSink, AudioSource, PlaybackSettings, SpatialScale, Volume},
    prelude::*,
};
use std::{
    f32::consts::{PI, TAU},
    sync::Arc,
    time::Duration,
};

const SAMPLE_RATE: u32 = 44_100;
pub const SFX_COUNT: usize = 30;
/// Hard cap on simultaneous SFX `AudioSink` voices to prevent Rodio/ALSA/PipeWire mixer starvation & dropouts.
const MAX_ACTIVE_SFX_VOICES: usize = 16;

#[derive(Component)]
struct ActiveSfxVoice {
    age: f32,
    priority: u8,
}

fn sfx_cooldown_secs(kind: SfxKind) -> f32 {
    match kind {
        SfxKind::Shatter => 0.040,
        SfxKind::Pickup | SfxKind::HeavyStrike | SfxKind::UiClick | SfxKind::UiHover => 0.045,
        SfxKind::Parry | SfxKind::Explosion | SfxKind::OverdriveSlam => 0.065,
        SfxKind::SpawnTelegraph | SfxKind::PhaseBlink | SfxKind::GloryReadyPing => 0.080,
        _ => 0.050,
    }
}

fn sfx_priority(kind: SfxKind) -> u8 {
    match kind {
        SfxKind::PlayerHurt
        | SfxKind::GlorySnap
        | SfxKind::BossRoar
        | SfxKind::LevelUp
        | SfxKind::Parry
        | SfxKind::OverdriveSlam => 3,
        SfxKind::Shatter
        | SfxKind::Explosion
        | SfxKind::HeavyStrike
        | SfxKind::Dash
        | SfxKind::Grapple
        | SfxKind::AbilitySpecial
        | SfxKind::QuestComplete
        | SfxKind::LootboxOpen
        | SfxKind::RelicClaim
        | SfxKind::ForgeHammer
        | SfxKind::PortalActivate => 2,
        _ => 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SfxKind {
    HeavyStrike = 0,
    OverdriveSlam = 1,
    Parry = 2,
    Shatter = 3,
    Dash = 4,
    Grapple = 5,
    Explosion = 6,
    BruteTelegraph = 7,
    SpawnTelegraph = 8,
    JumpPad = 9,
    Pickup = 10,
    PlayerHurt = 11,
    LowHpPulse = 12,
    LevelUp = 13,
    LootboxDrop = 14,
    LootboxOpen = 15,
    QuestComplete = 16,
    UiClick = 17,
    GlorySnap = 18,
    GloryReadyPing = 19,
    BossRoar = 20,
    ShrineActivate = 21,
    RelicClaim = 22,
    ShieldBlock = 23,
    AbilitySpecial = 24,
    UiHover = 25,
    ForgeHammer = 26,
    PortalActivate = 27,
    PhaseBlink = 28,
    Footstep = 29,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct PlaySfx {
    pub kind: SfxKind,
    pub pitch: f32,
    pub volume_scale: f32,
    pub world_pos: Option<Vec3>,
}

impl PlaySfx {
    pub fn simple(kind: SfxKind) -> Self {
        Self {
            kind,
            pitch: 1.0,
            volume_scale: 1.0,
            world_pos: None,
        }
    }

    pub fn pitched(kind: SfxKind, pitch: f32, volume_scale: f32) -> Self {
        Self {
            kind,
            pitch: pitch.clamp(0.45, 2.2),
            volume_scale: volume_scale.clamp(0.05, 1.5),
            world_pos: None,
        }
    }

    #[allow(dead_code)]
    pub fn spatial(kind: SfxKind, world_pos: Vec3, pitch: f32, volume_scale: f32) -> Self {
        Self {
            kind,
            pitch: pitch.clamp(0.45, 2.2),
            volume_scale: volume_scale.clamp(0.05, 1.5),
            world_pos: Some(world_pos),
        }
    }
}

#[derive(Component)]
struct AmbientBedPlayer {
    act: BiomeAct,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MusicTrackId {
    VisceralCore = 0,
    FleshtearerArray = 1,
    TitanCascade = 2,
    NecroticOverload = 3,
    VoidSynchronization = 4,
    BonegrinderGrid = 5,
    GoreDrenchedReactor = 6,
}

impl MusicTrackId {
    pub const ALL: [MusicTrackId; 7] = [
        MusicTrackId::VisceralCore,
        MusicTrackId::FleshtearerArray,
        MusicTrackId::TitanCascade,
        MusicTrackId::NecroticOverload,
        MusicTrackId::VoidSynchronization,
        MusicTrackId::BonegrinderGrid,
        MusicTrackId::GoreDrenchedReactor,
    ];

    pub const COMBAT_ROTATION: [MusicTrackId; 4] = [
        MusicTrackId::VisceralCore,
        MusicTrackId::FleshtearerArray,
        MusicTrackId::NecroticOverload,
        MusicTrackId::BonegrinderGrid,
    ];

    pub fn asset_path(self) -> &'static str {
        match self {
            Self::VisceralCore => "music/01 - Visceral Core.ogg",
            Self::FleshtearerArray => "music/02 - Fleshtearer Array.ogg",
            Self::TitanCascade => "music/03 - Titan Cascade.ogg",
            Self::NecroticOverload => "music/04 - Necrotic Overload.ogg",
            Self::VoidSynchronization => "music/05 - Void Synchronization.ogg",
            Self::BonegrinderGrid => "music/06 - Bonegrinder Grid.ogg",
            Self::GoreDrenchedReactor => "music/07 - Gore-Drenched Reactor.ogg",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::VisceralCore => "VISCERAL CORE",
            Self::FleshtearerArray => "FLESHTEARER ARRAY",
            Self::TitanCascade => "TITAN CASCADE",
            Self::NecroticOverload => "NECROTIC OVERLOAD",
            Self::VoidSynchronization => "VOID SYNCHRONIZATION",
            Self::BonegrinderGrid => "BONEGRINDER GRID",
            Self::GoreDrenchedReactor => "GORE-DRENCHED REACTOR",
        }
    }

    /// Timestamp (seconds) where the heavy high-energy metal drop kicks in for each track.
    pub fn heavy_drop_secs(self) -> f32 {
        match self {
            Self::VisceralCore => 24.0,
            Self::FleshtearerArray => 28.0,
            Self::TitanCascade => 26.0,
            Self::NecroticOverload => 25.0,
            Self::VoidSynchronization => 0.0,
            Self::BonegrinderGrid => 26.0,
            Self::GoreDrenchedReactor => 22.0,
        }
    }
}

#[derive(Resource)]
pub struct MusicAssets {
    pub handles: [Handle<AudioSource>; 7],
}

impl MusicAssets {
    pub fn handle(&self, id: MusicTrackId) -> Handle<AudioSource> {
        self.handles[id as usize].clone()
    }

    pub fn all_handles(&self) -> [&Handle<AudioSource>; 7] {
        [
            &self.handles[0],
            &self.handles[1],
            &self.handles[2],
            &self.handles[3],
            &self.handles[4],
            &self.handles[5],
            &self.handles[6],
        ]
    }
}

#[derive(Component)]
struct MusicTrackPlayer {
    track: MusicTrackId,
    fade: f32,
    fading_out: bool,
    pending_seek_secs: Option<f32>,
    last_volume: f32,
    spawn_age: f32,
}

#[derive(Resource, Debug)]
pub struct MusicController {
    pub current_track: Option<MusicTrackId>,
    pub last_combat_wave: u32,
    pub last_combat_track: Option<MusicTrackId>,
    pub combat_rotation_idx: usize,
    pub combat_intensity: f32,
    pub duck_factor: f32,
    pub impact_duck_timer: f32,
    pub now_playing_text: String,
    pub now_playing_timer: f32,
    skip_seek_once: bool,
}

