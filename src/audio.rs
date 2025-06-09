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

impl Default for MusicController {
    fn default() -> Self {
        Self {
            current_track: None,
            last_combat_wave: 0,
            last_combat_track: None,
            combat_rotation_idx: 0,
            combat_intensity: 0.0,
            duck_factor: 1.0,
            impact_duck_timer: 0.0,
            now_playing_text: String::new(),
            now_playing_timer: 0.0,
            skip_seek_once: false,
        }
    }
}

/// Curated real pixel-combat SFX pools loaded from `assets/sfx/` via `AssetServer`,
/// plus procedural fallbacks only for low-HP heartbeat and industrial ambient bed.
#[derive(Resource)]
pub struct GameAudio {
    pub pools: [Vec<Handle<AudioSource>>; SFX_COUNT],
    pub ambient_bed: Handle<AudioSource>,
    pub ambient_cryo: Handle<AudioSource>,
    pub ambient_reactor: Handle<AudioSource>,
    pub pack_handles: Vec<Handle<AudioSource>>,
}

impl GameAudio {
    pub fn ambient_for_act(&self, act: BiomeAct) -> Handle<AudioSource> {
        match act {
            BiomeAct::Act1Foundry => self.ambient_bed.clone(),
            BiomeAct::Act2CryoVault => self.ambient_cryo.clone(),
            BiomeAct::Act3ReactorCore => self.ambient_reactor.clone(),
        }
    }
    /// Picks a random variation from the multi-variation pool for `kind`.
    pub fn pick_handle(&self, kind: SfxKind) -> Handle<AudioSource> {
        let pool = &self.pools[kind as usize];
        if pool.len() <= 1 {
            pool[0].clone()
        } else {
            pool[fastrand::usize(0..pool.len())].clone()
        }
    }

    pub fn pack_handles(&self) -> &[Handle<AudioSource>] {
        &self.pack_handles
    }

    #[allow(dead_code)]
    pub fn all_handles(&self) -> Vec<&Handle<AudioSource>> {
        let mut out = Vec::with_capacity(self.pack_handles.len() + 2);
        for pool in &self.pools {
            for h in pool {
                out.push(h);
            }
        }
        out.push(&self.ambient_bed);
        out.push(&self.ambient_cryo);
        out.push(&self.ambient_reactor);
        out
    }
}

pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<MusicTrackId>()
            .init_resource::<MusicController>()
            .add_message::<PlaySfx>()
            .add_systems(Startup, (load_sfx_pack_and_fallbacks, preload_music_tracks))
            .add_systems(OnEnter(GameState::Playing), ensure_ambient_bed_playing)
            .add_systems(OnExit(GameState::Playing), stop_ambient_bed)
            .add_systems(
                Update,
                (
                    dispatch_sfx,
                    sync_ambient_bed_volume,
                    update_music_controller,
                ),
            );
    }
}

fn preload_music_tracks(mut commands: Commands, asset_server: Res<AssetServer>) {
    let handles = std::array::from_fn(|i| {
        asset_server.load::<AudioSource>(MusicTrackId::ALL[i].asset_path())
    });
    commands.insert_resource(MusicAssets { handles });
}

fn load_sfx_pack_and_fallbacks(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    let mut pack_handles: Vec<Handle<AudioSource>> = Vec::with_capacity(67);
    let mut load_pool = |paths: &[&'static str]| -> Vec<Handle<AudioSource>> {
        paths
            .iter()
            .map(|&p| {
                let h = asset_server.load::<AudioSource>(p);
                pack_handles.push(h.clone());
                h
            })
            .collect()
    };

    let mut add_proc_wav = |samples: Vec<f32>| -> Handle<AudioSource> {
        let wav = encode_wav_pcm16(&samples);
        sources.add(AudioSource {
            bytes: Arc::from(wav),
        })
    };

    let mut pools: [Vec<Handle<AudioSource>>; SFX_COUNT] = std::array::from_fn(|_| Vec::new());

    pools[SfxKind::HeavyStrike as usize] = load_pool(&[
        "sfx/punch_01.wav",
        "sfx/punch_02.wav",
        "sfx/punch_03.wav",
        "sfx/punch_04.wav",
    ]);
    pools[SfxKind::OverdriveSlam as usize] =
        load_pool(&["sfx/slam_01.wav", "sfx/slam_02.wav", "sfx/slam_03.wav"]);
    pools[SfxKind::Parry as usize] =
        load_pool(&["sfx/parry_01.wav", "sfx/parry_02.wav", "sfx/parry_03.wav"]);
    pools[SfxKind::Shatter as usize] = load_pool(&[
        "sfx/shatter_01.wav",
        "sfx/shatter_02.wav",
        "sfx/shatter_03.wav",
        "sfx/shatter_04.wav",
    ]);
    pools[SfxKind::Dash as usize] =
        load_pool(&["sfx/dash_01.wav", "sfx/dash_02.wav", "sfx/dash_03.wav"]);
    pools[SfxKind::Grapple as usize] = load_pool(&["sfx/grapple_01.wav", "sfx/grapple_02.wav"]);
    pools[SfxKind::Explosion as usize] = load_pool(&[
        "sfx/explosion_01.wav",
        "sfx/explosion_02.wav",
        "sfx/explosion_03.wav",
    ]);
    pools[SfxKind::BruteTelegraph as usize] =
        load_pool(&["sfx/brute_telegraph_01.wav", "sfx/brute_telegraph_02.wav"]);
    pools[SfxKind::SpawnTelegraph as usize] = load_pool(&["sfx/spawn_01.wav", "sfx/spawn_02.wav"]);
    pools[SfxKind::JumpPad as usize] = load_pool(&["sfx/jumppad_01.wav", "sfx/jumppad_02.wav"]);
    pools[SfxKind::Pickup as usize] = load_pool(&[
        "sfx/pickup_01.wav",
        "sfx/pickup_02.wav",
        "sfx/pickup_03.wav",
    ]);
    pools[SfxKind::PlayerHurt as usize] =
        load_pool(&["sfx/hurt_01.wav", "sfx/hurt_02.wav", "sfx/hurt_03.wav"]);
    // Procedural fallback: warm heartbeat pulse not present in pixel combat pack
    pools[SfxKind::LowHpPulse as usize] = vec![add_proc_wav(gen_low_hp_pulse())];
    pools[SfxKind::LevelUp as usize] = load_pool(&["sfx/levelup_01.wav", "sfx/levelup_02.wav"]);
    pools[SfxKind::LootboxDrop as usize] =
        load_pool(&["sfx/lootbox_drop_01.wav", "sfx/lootbox_drop_02.wav"]);
    pools[SfxKind::LootboxOpen as usize] =
        load_pool(&["sfx/lootbox_open_01.wav", "sfx/lootbox_open_02.wav"]);
    pools[SfxKind::QuestComplete as usize] = load_pool(&["sfx/quest_01.wav", "sfx/quest_02.wav"]);
    pools[SfxKind::UiClick as usize] = load_pool(&["sfx/ui_click_01.wav", "sfx/ui_click_02.wav"]);
    pools[SfxKind::GlorySnap as usize] =
        load_pool(&["sfx/glory_01.wav", "sfx/glory_02.wav", "sfx/glory_03.wav"]);
    pools[SfxKind::GloryReadyPing as usize] =
        load_pool(&["sfx/glory_ping_01.wav", "sfx/glory_ping_02.wav"]);
    pools[SfxKind::BossRoar as usize] =
        load_pool(&["sfx/boss_roar_01.wav", "sfx/boss_roar_02.wav"]);
    pools[SfxKind::ShrineActivate as usize] =
        load_pool(&["sfx/shrine_01.wav", "sfx/shrine_02.wav"]);
    pools[SfxKind::RelicClaim as usize] = load_pool(&["sfx/relic_01.wav", "sfx/relic_02.wav"]);
    pools[SfxKind::ShieldBlock as usize] =
        load_pool(&["sfx/shield_block_01.wav", "sfx/shield_block_02.wav"]);
    pools[SfxKind::AbilitySpecial as usize] =
        load_pool(&["sfx/ability_01.wav", "sfx/ability_02.wav"]);
    pools[SfxKind::UiHover as usize] = load_pool(&["sfx/ui_hover_01.wav", "sfx/ui_hover_02.wav"]);
    pools[SfxKind::ForgeHammer as usize] = load_pool(&["sfx/forge_01.wav", "sfx/forge_02.wav"]);
    pools[SfxKind::PortalActivate as usize] =
        load_pool(&["sfx/portal_01.wav", "sfx/portal_02.wav"]);
    pools[SfxKind::PhaseBlink as usize] = load_pool(&["sfx/blink_01.wav", "sfx/blink_02.wav"]);
    pools[SfxKind::Footstep as usize] = vec![add_proc_wav(gen_industrial_footstep())];

    let ambient_bed = add_proc_wav(gen_ambient_bed());
    let ambient_cryo = add_proc_wav(gen_cryo_ambient_bed());
    let ambient_reactor = add_proc_wav(gen_reactor_ambient_bed());

    commands.insert_resource(GameAudio {
        pools,
        ambient_bed,
        ambient_cryo,
        ambient_reactor,
        pack_handles,
    });
}

fn ensure_ambient_bed_playing(
    mut commands: Commands,
    audio: Option<Res<GameAudio>>,
    layout: Res<ArenaLayout>,
    settings: Res<UserSettings>,
    existing: Query<(Entity, &AmbientBedPlayer)>,
) {
    let Some(audio) = audio else {
        return;
    };
    let target_act = layout.act;
    let mut already_matching = false;
    for (e, bed) in &existing {
        if bed.act == target_act && !already_matching {
            already_matching = true;
        } else {
            commands.entity(e).try_despawn();
        }
    }
    if already_matching {
        return;
    }
    let vol = settings.effective_ambience_volume();
    commands.spawn((
        Name::new("AmbientBedAudio"),
        AmbientBedPlayer { act: target_act },
        AudioPlayer::new(audio.ambient_for_act(target_act)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(vol)),
    ));
}

