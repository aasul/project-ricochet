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

fn stop_ambient_bed(mut commands: Commands, q: Query<Entity, With<AmbientBedPlayer>>) {
    for e in &q {
        commands.entity(e).try_despawn();
    }
}

fn sync_ambient_bed_volume(
    mut commands: Commands,
    audio: Option<Res<GameAudio>>,
    layout: Res<ArenaLayout>,
    settings: Res<UserSettings>,
    state: Res<State<GameState>>,
    mut q: Query<(Entity, &AmbientBedPlayer, &mut AudioSink)>,
) {
    let vol = settings.effective_ambience_volume();
    let mut needs_swap = false;
    for (e, bed, mut sink) in &mut q {
        if *state.get() == GameState::Playing && bed.act != layout.act {
            commands.entity(e).try_despawn();
            needs_swap = true;
            continue;
        }
        if sink.is_paused() {
            sink.play();
        }
        if settings.is_changed() {
            sink.set_volume(Volume::Linear(vol));
        }
    }
    if needs_swap && let Some(audio) = audio {
        commands.spawn((
            Name::new("AmbientBedAudio"),
            AmbientBedPlayer { act: layout.act },
            AudioPlayer::new(audio.ambient_for_act(layout.act)),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(vol)),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch_sfx(
    mut commands: Commands,
    real_time: Res<Time<Real>>,
    mut reader: MessageReader<PlaySfx>,
    audio: Option<Res<GameAudio>>,
    settings: Res<UserSettings>,
    mut music: ResMut<MusicController>,
    mut active_voices_q: Query<(Entity, &mut ActiveSfxVoice, Option<&AudioSink>)>,
    mut cooldowns: Local<[f32; SFX_COUNT]>,
) {
    let dt = real_time.delta_secs().min(0.1);
    for cd in cooldowns.iter_mut() {
        if *cd > 0.0 {
            *cd = (*cd - dt).max(0.0);
        }
    }

    // Track live SFX voices and sweep any finished/stale entities so the mixer never accumulates voices
    let mut live_count = 0usize;
    let mut steal_candidate: Option<(Entity, u8, f32)> = None;
    for (entity, mut voice, sink_opt) in &mut active_voices_q {
        voice.age += dt;
        let finished = sink_opt.is_some_and(|s| s.empty()) || voice.age > 3.5;
        if finished {
            commands.entity(entity).try_despawn();
            continue;
        }
        live_count += 1;
        let better_victim = match steal_candidate {
            None => true,
            Some((_, best_prio, best_age)) => {
                voice.priority < best_prio
                    || (voice.priority == best_prio && voice.age > best_age)
            }
        };
        if better_victim {
            steal_candidate = Some((entity, voice.priority, voice.age));
        }
    }

    let Some(audio) = audio else {
        reader.clear();
        return;
    };

    let base_vol = settings.effective_sfx_volume();
    let mut played_counts = [0u8; SFX_COUNT];
    let mut total_played = 0u8;
    for ev in reader.read() {
        // Duck soundtrack cleanly on dramatic finishers, boss roars, level-ups, and heavy impacts
        match ev.kind {
            SfxKind::GlorySnap | SfxKind::BossRoar | SfxKind::LevelUp | SfxKind::PortalActivate => {
                music.impact_duck_timer = music.impact_duck_timer.max(0.85);
            }
            SfxKind::OverdriveSlam | SfxKind::Parry | SfxKind::Explosion | SfxKind::ForgeHammer => {
                music.impact_duck_timer = music.impact_duck_timer.max(0.32);
            }
            _ => {}
        }

        if base_vol <= 0.001 {
            continue;
        }
        let slot = ev.kind as usize;
        if slot >= SFX_COUNT
            || played_counts[slot] >= 1
            || total_played >= 4
            || cooldowns[slot] > 0.0
        {
            continue;
        }

        let prio = sfx_priority(ev.kind);
        if live_count >= MAX_ACTIVE_SFX_VOICES {
            if let Some((victim_e, victim_prio, _)) = steal_candidate
                && prio > victim_prio
            {
                commands.entity(victim_e).try_despawn();
                steal_candidate = None;
                live_count = live_count.saturating_sub(1);
            } else {
                continue;
            }
        }

        played_counts[slot] += 1;
        total_played += 1;
        live_count += 1;
        cooldowns[slot] = sfx_cooldown_secs(ev.kind);

        // Subtle organic pitch & volume jitter per trigger across multi-variation pools
        let pitch_jitter = match ev.kind {
            SfxKind::Shatter => 0.92 + fastrand::f32() * 0.16,
            SfxKind::HeavyStrike | SfxKind::GlorySnap | SfxKind::Explosion => {
                0.95 + fastrand::f32() * 0.10
            }
            SfxKind::Pickup | SfxKind::Dash | SfxKind::Parry | SfxKind::PhaseBlink => {
                0.96 + fastrand::f32() * 0.08
            }
            SfxKind::UiHover | SfxKind::UiClick => 0.98 + fastrand::f32() * 0.04,
            _ => 0.97 + fastrand::f32() * 0.06,
        };
        let vol_jitter = 0.94 + fastrand::f32() * 0.10;
        let kind_trim = match ev.kind {
            SfxKind::UiHover => 0.34,
            SfxKind::UiClick => 0.58,
            SfxKind::Pickup => 0.65,
            _ => 0.86,
        };
        // Dynamic voice-density headroom trim prevents master bus clipping / PipeWire limiter dropouts
        let density_trim = if live_count > 5 {
            1.0 / (1.0 + (live_count - 5) as f32 * 0.08)
        } else {
            1.0
        };
        let pitch = (ev.pitch * pitch_jitter).clamp(0.45, 2.25);
        let vol =
            (base_vol * ev.volume_scale * kind_trim * vol_jitter * density_trim).clamp(0.0, 0.85);
        let mut playback = PlaybackSettings::DESPAWN
            .with_speed(pitch)
            .with_volume(Volume::Linear(vol));
        if let Some(world_pos) = ev.world_pos {
            playback = playback
                .with_spatial(true)
                .with_spatial_scale(SpatialScale::new(1.0 / 18.0));
            commands.spawn((
                ActiveSfxVoice {
                    age: 0.0,
                    priority: prio,
                },
                AudioPlayer::new(audio.pick_handle(ev.kind)),
                playback,
                Transform::from_translation(world_pos),
            ));
        } else {
            commands.spawn((
                ActiveSfxVoice {
                    age: 0.0,
                    priority: prio,
                },
                AudioPlayer::new(audio.pick_handle(ev.kind)),
                playback,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_music_controller(
    mut commands: Commands,
    real_time: Res<Time<Real>>,
    state: Res<State<GameState>>,
    settings: Res<UserSettings>,
    director: Res<WaveDirector>,
    stats: Res<RunStats>,
    music_assets: Option<Res<MusicAssets>>,
    mut controller: ResMut<MusicController>,
    player_q: Query<&Transform, With<Player>>,
    enemy_q: Query<(&Transform, &Enemy, Option<&BossHealth>)>,
    mut track_q: Query<(Entity, &mut MusicTrackPlayer, Option<&mut AudioSink>)>,
) {
    let Some(music_assets) = music_assets else {
        return;
    };
    let dt = real_time.delta_secs().min(0.1);
    let game_state = *state.get();

    if controller.now_playing_timer > 0.0 {
        controller.now_playing_timer = (controller.now_playing_timer - dt).max(0.0);
    }
    if controller.impact_duck_timer > 0.0 {
        controller.impact_duck_timer = (controller.impact_duck_timer - dt).max(0.0);
    }

    if game_state == GameState::Loading {
        return;
    }

    let player_pos = player_q.single().map(|tf| tf.translation).ok();
    let mut nearby_enemies = 0usize;
    let mut active_final_boss = false;
    let mut active_mid_boss = false;
    for (tf, enemy, boss_opt) in &enemy_q {
        if let Some(boss) = boss_opt
            && !boss.dying
        {
            if matches!(
                enemy.kind,
                EnemyKind::RicochetOverlord | EnemyKind::ApexColossus
            ) {
                active_final_boss = true;
            } else if matches!(enemy.kind, EnemyKind::IronWarden | EnemyKind::CryoArchon) {
                active_mid_boss = true;
            }
        }
        if let Some(pp) = player_pos
            && tf.translation.distance(pp) <= 28.0
        {
            nearby_enemies += 1;
        }
    }

    let raw_intensity = if game_state == GameState::Playing {
        let enemy_heat = (nearby_enemies as f32 / 6.0).clamp(0.0, 1.0);
        let chain_heat = if stats.chain_kills >= 2 { 0.45 } else { 0.0 };
        let style_heat = (stats.style_points / 450.0).clamp(0.0, 0.45);
        let boss_heat = if active_final_boss || active_mid_boss {
            0.75
        } else {
            0.0
        };
        (enemy_heat + chain_heat + style_heat + boss_heat).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let intensity_rate = if raw_intensity > controller.combat_intensity {
        3.5
    } else {
        0.45
    };
    controller.combat_intensity +=
        (raw_intensity - controller.combat_intensity) * (dt * intensity_rate).min(1.0);

    let active_combat_rot_finished = track_q.iter().any(|(_, player, sink_opt)| {
        !player.fading_out
            && Some(player.track) == controller.current_track
            && MusicTrackId::COMBAT_ROTATION.contains(&player.track)
            && sink_opt.as_ref().is_some_and(|s| s.empty())
    });

    let desired_track = match game_state {
        GameState::MainMenu | GameState::GameOver | GameState::Victory => {
            controller.last_combat_wave = 0;
            controller.last_combat_track = None;
            MusicTrackId::VoidSynchronization
        }
        GameState::Playing | GameState::Paused | GameState::LevelUp | GameState::Forge => {
            let wave = director.wave.max(1);
            controller.last_combat_wave = wave;
            if active_final_boss {
                MusicTrackId::GoreDrenchedReactor
            } else if active_mid_boss {
                MusicTrackId::TitanCascade
            } else {
                if controller.last_combat_track.is_none() || active_combat_rot_finished {
                    let rot = MusicTrackId::COMBAT_ROTATION;
                    let mut candidate = rot[controller.combat_rotation_idx % rot.len()];
                    controller.combat_rotation_idx =
                        (controller.combat_rotation_idx + 1) % rot.len();
                    if Some(candidate) == controller.last_combat_track {
                        candidate = rot[controller.combat_rotation_idx % rot.len()];
                        controller.combat_rotation_idx =
                            (controller.combat_rotation_idx + 1) % rot.len();
                    }
                    controller.last_combat_track = Some(candidate);
                }
                controller
                    .last_combat_track
                    .unwrap_or(MusicTrackId::VisceralCore)
            }
        }
        GameState::Loading => return,
    };

    // Self-heal check: ensure there is ALWAYS a healthy, non-empty, non-fading sink for `desired_track`
    let has_healthy_desired = track_q.iter().any(|(_, player, sink_opt)| {
        !player.fading_out
            && player.track == desired_track
            && sink_opt.as_ref().is_none_or(|s| !s.empty())
    });

    if controller.current_track != Some(desired_track)
        || active_combat_rot_finished
        || !has_healthy_desired
    {
        let track_changed = controller.current_track != Some(desired_track);
        controller.current_track = Some(desired_track);
        if track_changed || active_combat_rot_finished {
            controller.now_playing_text = format!("NOW PLAYING // {}", desired_track.display_name());
            controller.now_playing_timer = 4.4;
        }

        let mut already_playing = false;
        for (_, mut player, sink_opt) in &mut track_q {
            let still_alive = sink_opt.as_ref().is_none_or(|s| !s.empty());
            if player.track == desired_track && !already_playing && still_alive {
                player.fading_out = false;
                already_playing = true;
            } else {
                player.fading_out = true;
            }
        }

        if !already_playing {
            let is_combat_rot = MusicTrackId::COMBAT_ROTATION.contains(&desired_track);
            let playback = if is_combat_rot {
                PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0))
            } else {
                PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))
            };
            let drop_offset = if controller.skip_seek_once {
                controller.skip_seek_once = false;
                None
            } else if desired_track != MusicTrackId::VoidSynchronization {
                Some(desired_track.heavy_drop_secs())
            } else {
                None
            };
            commands.spawn((
                Name::new(format!("MusicTrack_{}", desired_track.display_name())),
                MusicTrackPlayer {
                    track: desired_track,
                    fade: 0.0,
                    fading_out: false,
                    pending_seek_secs: drop_offset,
                    last_volume: -1.0,
                    spawn_age: 0.0,
                },
                AudioPlayer::new(music_assets.handle(desired_track)),
                playback,
            ));
        }
    }

    let target_duck = if matches!(
        game_state,
        GameState::Paused | GameState::LevelUp | GameState::Forge
    ) || controller.impact_duck_timer > 0.0
    {
        0.35
    } else if matches!(game_state, GameState::GameOver | GameState::Victory) {
        0.58
    } else {
        0.86 + controller.combat_intensity * 0.14
    };
    let duck_speed = if target_duck < controller.duck_factor {
        9.0
    } else {
        3.2
    };
    controller.duck_factor += (target_duck - controller.duck_factor) * (dt * duck_speed).min(1.0);

    let base_music_vol = (settings.effective_music_volume() * controller.duck_factor).clamp(0.0, 0.85);
    let fade_rate = 1.0 / 1.35;

    for (entity, mut player, sink_opt) in &mut track_q {
        player.spawn_age += dt;
        if let Some(mut sink) = sink_opt {
            if let Some(seek_secs) = player.pending_seek_secs.take() {
                if seek_secs > 0.1
                    && (sink.try_seek(Duration::from_secs_f32(seek_secs)).is_err() || sink.empty())
                {
                    // Vorbis seek failed or emptied the sink: respawn cleanly from 0:00 next frame
                    controller.skip_seek_once = true;
                    commands.entity(entity).try_despawn();
                    continue;
                }
                player.fade = 0.0;
            }

            if player.fading_out {
                player.fade = (player.fade - dt * fade_rate).max(0.0);
                if player.fade <= 0.001 || sink.empty() {
                    commands.entity(entity).try_despawn();
                    continue;
                }
            } else {
                if sink.is_paused() {
                    sink.play();
                }
                player.fade = (player.fade + dt * fade_rate).min(1.0);
            }

            let target_vol = (base_music_vol * player.fade).clamp(0.0, 0.85);
            if (target_vol - player.last_volume).abs() > 0.002 {
                sink.set_volume(Volume::Linear(target_vol));
                player.last_volume = target_vol;
            }
        } else if player.fading_out {
            player.fade = (player.fade - dt * fade_rate).max(0.0);
            if player.fade <= 0.001 {
                commands.entity(entity).try_despawn();
            }
        } else if player.spawn_age > 4.0 {
            // Sink failed to attach after 4s: despawn so the self-healer respawns it cleanly
            commands.entity(entity).try_despawn();
        }
    }
}

fn encode_wav_pcm16(samples: &[f32]) -> Vec<u8> {
    let num_samples = samples.len() as u32;
    let data_bytes = num_samples * 2;
    let riff_size = 36 + data_bytes;

    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    buf.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let v = (clamped * 32767.0) as i16;
        buf.extend_from_slice(&v.to_le_bytes());
    }
    buf
}

struct Svf {
    ic1eq: f32,
    ic2eq: f32,
}

impl Svf {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn process(&mut self, v0: f32, cutoff_hz: f32, q: f32) -> (f32, f32, f32) {
        let fc = cutoff_hz.clamp(28.0, SAMPLE_RATE as f32 * 0.43);
        let g = (PI * fc / SAMPLE_RATE as f32).tan();
        let k = 1.0 / q.clamp(0.5, 16.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let bp = v1;
        let hp = v0 - k * v1 - v2;
        (lp, bp, hp)
    }
}

fn lcg_noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*seed >> 8) as f32 / 8_388_608.0) - 1.0
}

fn soft_sat(x: f32) -> f32 {
    x.tanh()
}

fn declick_fade(i: usize, total: usize, fade_in: usize, fade_out: usize) -> f32 {
    let fi = if fade_in > 0 && i < fade_in {
        i as f32 / fade_in as f32
    } else {
        1.0
    };
    let fo = if fade_out > 0 && i + fade_out >= total {
        (total.saturating_sub(i)) as f32 / fade_out as f32
    } else {
        1.0
    };
    fi * fo
}

/// Low HP Pulse: warm muted double heartbeat (procedural fallback).
fn gen_low_hp_pulse() -> Vec<f32> {
    let dur = 0.36;
    let n = (dur * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut svf = Svf::new();
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let b1 = (TAU * 56.0 * t).sin() * (-t * 22.0).exp();
        let b2 = if t > 0.14 {
            let t2 = t - 0.14;
            (TAU * 46.0 * t2).sin() * (-t2 * 24.0).exp() * 0.68
        } else {
            0.0
        };
        let (lp, _, _) = svf.process(b1 + b2, 160.0, 0.8);
        out.push(lp * 0.65 * declick_fade(i, n, 24, 300));
    }
    out
}

/// Subtle Ambient Bed: seamless 4.0s warm low-pass filtered industrial room-tone drone.
fn gen_ambient_bed() -> Vec<f32> {
    let dur = 4.0f32;
    let n = (dur * SAMPLE_RATE as f32) as usize;
    let mut raw_air = vec![0.0f32; n];
    let mut seed = 0x414D_B1E7u32;
    let mut svf = Svf::new();

    for _ in 0..4096 {
        let _ = svf.process(lcg_noise(&mut seed), 175.0, 0.75);
    }
    for s in &mut raw_air {
        let (lp, _, _) = svf.process(lcg_noise(&mut seed), 175.0, 0.75);
        *s = lp;
    }

    let xf = (0.25 * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let lfo = 0.85 + 0.15 * (TAU * 0.25 * t).sin();
        let drone = ((TAU * 55.0 * t).sin() * 0.42 + (TAU * 110.0 * t).sin() * 0.14) * lfo;

        let air = if i < xf {
            let w = i as f32 / xf as f32;
            raw_air[i] * w + raw_air[n - xf + i] * (1.0 - w)
        } else {
            raw_air[i]
        };

        out.push(soft_sat((drone + air * 0.65) * 0.62));
    }
    out
}

/// Crisp metallic boot footstep used with surface-dependent pitch modulation (grade/ice/pit).
fn gen_industrial_footstep() -> Vec<f32> {
    let dur = 0.095f32;
    let n = (dur * SAMPLE_RATE as f32) as usize;
    let mut seed = 0xF007_57E9u32;
    let mut svf = Svf::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let thump = (TAU * (115.0 - t * 480.0).max(50.0) * t).sin() * (-t * 44.0).exp();
        let (_, bp, _) = svf.process(lcg_noise(&mut seed), 920.0, 1.4);
        let scrape = bp * (-t * 58.0).exp() * 0.55;
        out.push(soft_sat((thump * 0.65 + scrape) * 0.72) * declick_fade(i, n, 12, 120));
    }
    out
}

/// Act II Cryo Vault: frigid ventilation draft + cold chiller harmonic hum (4.0s seamless loop).
fn gen_cryo_ambient_bed() -> Vec<f32> {
    let dur = 4.0f32;
    let n = (dur * SAMPLE_RATE as f32) as usize;
    let mut raw_air = vec![0.0f32; n];
    let mut seed = 0xC270_A121u32;
    let mut svf = Svf::new();
    for _ in 0..4096 {
        let _ = svf.process(lcg_noise(&mut seed), 480.0, 1.2);
    }
    for s in &mut raw_air {
        let (_, bp, _) = svf.process(lcg_noise(&mut seed), 480.0, 1.2);
        *s = bp;
    }
    let xf = (0.25 * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let lfo = 0.80 + 0.20 * (TAU * 0.25 * t).sin();
        let chiller = ((TAU * 73.4 * t).sin() * 0.28 + (TAU * 146.8 * t).sin() * 0.08) * lfo;
        let air = if i < xf {
            let w = i as f32 / xf as f32;
            raw_air[i] * w + raw_air[n - xf + i] * (1.0 - w)
        } else {
            raw_air[i]
        };
        out.push(soft_sat((chiller + air * 0.72) * 0.58));
    }
    out
}

/// Act III Reactor Core: deep resonant plasma column hum + subtle electrical modulation (4.0s loop).
fn gen_reactor_ambient_bed() -> Vec<f32> {
    let dur = 4.0f32;
    let n = (dur * SAMPLE_RATE as f32) as usize;
    let mut raw_hum = vec![0.0f32; n];
    let mut seed = 0x9EAC_7091u32;
    let mut svf = Svf::new();
    for _ in 0..4096 {
        let _ = svf.process(lcg_noise(&mut seed), 240.0, 1.0);
    }
    for s in &mut raw_hum {
        let (lp, _, _) = svf.process(lcg_noise(&mut seed), 240.0, 1.0);
        *s = lp;
    }
    let xf = (0.25 * SAMPLE_RATE as f32) as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let pulse = 0.78 + 0.22 * (TAU * 0.5 * t).sin();
        let core = ((TAU * 60.0 * t).sin() * 0.36
            + (TAU * 120.0 * t).sin() * 0.18
            + (TAU * 180.0 * t).sin() * 0.07)
            * pulse;
        let air = if i < xf {
            let w = i as f32 / xf as f32;
            raw_hum[i] * w + raw_hum[n - xf + i] * (1.0 - w)
        } else {
            raw_hum[i]
        };
        out.push(soft_sat((core + air * 0.50) * 0.60));
    }
    out
}
