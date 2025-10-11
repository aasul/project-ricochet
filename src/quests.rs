use crate::{
    arena::{ARENA_HALF_SIZE, ArenaLayout},
    assets::{BoundAnimationPlayer, GameAssets, RigAnimationBinding},
    audio::{PlaySfx, SfxKind},
    combat::CombatState,
    enemies::{EnemyKind, spawn_enemy_telegraph},
    player::{Player, PlayerHealth, PlayerInputBuffer},
    save::PlayerRecords,
    state::{AdvanceActRequest, ArenaEntity, BiomeAct, ChallengeId, GameState, RunStats, SimSet},
    upgrades::{ActiveUpgrades, PendingUpgradeDraft, PickupKind, spawn_pickup_shard},
    vfx::{HudFeedbackState, ShockwaveStyle, SpawnShockwave, SpawnSparks},
};
use avian3d::prelude::Position;
use bevy::{
    ecs::system::SystemParam, light::NotShadowCaster, prelude::*,
    world_serialization::WorldAssetRoot,
};
use std::time::Duration;

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootboxReward {
    UpgradeDraft,
    OverdriveFountain,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LootboxPhase {
    Dropping,
    Closed,
    Opening,
    Open,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct Lootbox {
    pub phase: LootboxPhase,
    pub timer: f32,
    pub reward: LootboxReward,
    pub opened: bool,
    pub reward_granted: bool,
}

#[derive(Component)]
pub struct LootboxBeacon;

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnLootboxRequest {
    pub position: Option<Vec3>,
    pub reward: Option<LootboxReward>,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShrinePhase {
    Active,
    Activating,
    Depleted,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct BloodShrine {
    pub phase: ShrinePhase,
    pub timer: f32,
    pub used: bool,
}

#[derive(Component)]
pub struct ShrineBeacon;

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelicPedestalPhase {
    Hovering,
    Claiming,
    Claimed,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct RelicPedestal {
    pub phase: RelicPedestalPhase,
    pub timer: f32,
    pub claimed: bool,
    pub reward_granted: bool,
}

#[derive(Component)]
pub struct RelicBeacon;

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnRelicPedestalRequest {
    pub position: Vec3,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct ClaimRelicPedestalRequest {
    pub entity: Entity,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct OpenLootboxRequest {
    pub entity: Entity,
}

// ---------------------------------------------------------------------------
// BETWEEN-ACT SANCTUARY: MID-RUN FORGE, BIOME PORTAL & CURSED CONTRACT SHRINE
// ---------------------------------------------------------------------------

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForgePhase {
    Active,
    Hammering,
    Depleted,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct ForgeTerminal {
    pub phase: ForgePhase,
    pub timer: f32,
    pub uses_remaining: u8,
}

#[derive(Component)]
pub struct ForgeBeacon;

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalPhase {
    Dormant,
    Activating,
    Open,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct BiomePortal {
    pub phase: PortalPhase,
    pub timer: f32,
    pub target_act: BiomeAct,
    pub entered: bool,
}

#[derive(Component)]
pub struct PortalBeacon;

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct CursedContractShrine {
    pub phase: ShrinePhase,
    pub timer: f32,
    pub used: bool,
}

#[derive(Component)]
pub struct CursedShrineBeacon;

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnActSanctuaryRequest {
    pub target_act: BiomeAct,
    pub center: Option<Vec3>,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgePurchaseAction {
    UpgradeOwnedCard,
    HullRepair,
    BuyCursedRelic,
    RefillRerollsOverdrive,
}

impl ForgePurchaseAction {
    pub fn base_cost(self) -> u32 {
        match self {
            Self::UpgradeOwnedCard => 35,
            Self::HullRepair => 25,
            Self::BuyCursedRelic => 55,
            Self::RefillRerollsOverdrive => 28,
        }
    }

    pub fn cost_with_discount(self, discount_mult: f32) -> u32 {
        ((self.base_cost() as f32 * discount_mult).round() as u32).max(10)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::UpgradeOwnedCard => "OVERCLOCK AUGMENT (+1 STACK)",
            Self::HullRepair => "NANITE HULL REPAIR (+45% HP)",
            Self::BuyCursedRelic => "FORGE CURSED RELIC VAULT",
            Self::RefillRerollsOverdrive => "RECHARGE OVERDRIVE + 2 REROLLS",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::UpgradeOwnedCard => "Amplify a random equipped upgrade (+1 stack), or install a new base augment.",
            Self::HullRepair => "Restores 45% Max HP immediately (blocked by Blood Oath / Glass Blitz).",
            Self::BuyCursedRelic => "Manifests a guaranteed Cursed Relic Draft immediately.",
            Self::RefillRerollsOverdrive => "Fills Overdrive to 100%, grants +2 Rerolls and +1 Banish.",
        }
    }
}

// ---------------------------------------------------------------------------
// IN-RUN KINETIC QUESTS / BOUNTIES
// ---------------------------------------------------------------------------

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestKind {
    Impaler,
    ChainReaction,
    Demolitionist,
    Skybreaker,
    Bullfighter,
    Airborne,
    Executioner,
}

impl QuestKind {
    pub const ALL: [QuestKind; 7] = [
        QuestKind::Impaler,
        QuestKind::ChainReaction,
        QuestKind::Demolitionist,
        QuestKind::Skybreaker,
        QuestKind::Bullfighter,
        QuestKind::Airborne,
        QuestKind::Executioner,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Impaler => "IMPALER",
            Self::ChainReaction => "CHAIN REACTION",
            Self::Demolitionist => "DEMOLITIONIST",
            Self::Skybreaker => "SKYBREAKER",
            Self::Bullfighter => "BULLFIGHTER",
            Self::Airborne => "AIRBORNE",
            Self::Executioner => "EXECUTIONER",
        }
    }

    pub fn objective(self) -> &'static str {
        match self {
            Self::Impaler => "Shatter 4 enemies on Spike Pillars",
            Self::ChainReaction => "Reach a x6 Domino Chain combo",
            Self::Demolitionist => "Detonate 2 Barrels into enemies",
            Self::Skybreaker => "Launch 6 enemies in 1 Meteor Slam",
            Self::Bullfighter => "Launch 2 Brutes into walls or crowds",
            Self::Airborne => "Score 4 kills while mid-air",
            Self::Executioner => "Perform 3 Glory Kills",
        }
    }

    pub fn target(self) -> u32 {
        match self {
            Self::Impaler => 4,
            Self::ChainReaction => 6,
            Self::Demolitionist => 2,
            Self::Skybreaker => 6,
            Self::Bullfighter => 2,
            Self::Airborne => 4,
            Self::Executioner => 3,
        }
    }

    pub fn score_reward(self) -> u64 {
        match self {
            Self::Impaler => 750,
            Self::ChainReaction => 900,
            Self::Demolitionist => 700,
            Self::Skybreaker => 850,
            Self::Bullfighter => 900,
            Self::Airborne => 800,
            Self::Executioner => 950,
        }
    }
}

#[derive(Message, Debug, Clone, Copy)]
pub enum QuestEvent {
    SpikeImpale,
    ChainReached(u32),
    BarrelDetonatedHit,
    MeteorSlamLaunched(u32),
    BruteLaunched,
    AirborneKill,
    GloryKill,
}

#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct QuestTracker {
    pub active: QuestKind,
    pub progress: u32,
    pub completed_count: u32,
    pub next_index: usize,
    pub completion_banner_timer: f32,
    pub last_completed_title: String,
    pub lootboxes_spawned: u32,
    pub lootboxes_opened: u32,
}

impl Default for QuestTracker {
    fn default() -> Self {
        Self {
            active: QuestKind::Impaler,
            progress: 0,
            completed_count: 0,
            next_index: 1,
            completion_banner_timer: 0.0,
            last_completed_title: String::new(),
            lootboxes_spawned: 0,
            lootboxes_opened: 0,
        }
    }
}

impl QuestTracker {
    pub fn reset_for_new_run(&mut self) {
        let start = fastrand::usize(0..QuestKind::ALL.len());
        self.active = QuestKind::ALL[start];
        self.progress = 0;
        self.completed_count = 0;
        self.next_index = (start + 1) % QuestKind::ALL.len();
        self.completion_banner_timer = 0.0;
        self.last_completed_title.clear();
        self.lootboxes_spawned = 0;
        self.lootboxes_opened = 0;
    }

    pub fn target(&self) -> u32 {
        self.active.target()
    }

    pub fn ratio(&self) -> f32 {
        (self.progress as f32 / self.target().max(1) as f32).clamp(0.0, 1.0)
    }
}

pub struct QuestsPlugin;

impl Plugin for QuestsPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<LootboxReward>()
            .register_type::<LootboxPhase>()
            .register_type::<Lootbox>()
            .register_type::<ShrinePhase>()
            .register_type::<BloodShrine>()
            .register_type::<RelicPedestalPhase>()
            .register_type::<RelicPedestal>()
            .register_type::<ForgePhase>()
            .register_type::<ForgeTerminal>()
            .register_type::<PortalPhase>()
            .register_type::<BiomePortal>()
            .register_type::<CursedContractShrine>()
            .register_type::<QuestKind>()
            .register_type::<QuestTracker>()
            .init_resource::<QuestTracker>()
            .add_message::<SpawnLootboxRequest>()
            .add_message::<OpenLootboxRequest>()
            .add_message::<SpawnRelicPedestalRequest>()
            .add_message::<ClaimRelicPedestalRequest>()
            .add_message::<SpawnActSanctuaryRequest>()
            .add_message::<ForgePurchaseAction>()
            .add_message::<QuestEvent>()
            .add_systems(
                FixedUpdate,
                (
                    process_quest_events,
                    handle_spawn_lootboxes,
                    handle_spawn_relic_pedestals,
                    handle_spawn_act_sanctuary,
                    check_player_world_interacts,
                    handle_open_lootboxes,
                    handle_claim_relic_pedestals,
                    update_lootboxes,
                    update_shrines_and_pedestals,
                )
                    .chain()
                    .in_set(SimSet::Cleanup),
            )
            .add_systems(
                Update,
                (
                    sync_lootbox_animations,
                    sync_shrine_and_pedestal_animations,
                    sync_sanctuary_animations,
                    pulse_lootbox_beacons,
                )
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(Update, handle_forge_purchases);
    }
}

pub fn spawn_lootbox(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    reward: LootboxReward,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("Lootbox"),
            ArenaEntity { run_id },
            Lootbox {
                phase: LootboxPhase::Dropping,
                timer: 0.78, // 18 frames @ 24fps = 0.75s
                reward,
                opened: false,
                reward_granted: false,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();

    let visual = commands
        .spawn((
            Name::new("LootboxRig"),
            WorldAssetRoot(assets.lootbox_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.lootbox_graph.clone()),
                initial_clip: Some(assets.lootbox_clips.spawn_drop),
                loop_initial: false,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(entity),
            },
        ))
        .id();

    // Tall vertical emissive sky-beacon beam visible across the entire 100m arena
    let beacon = commands
        .spawn((
            Name::new("LootboxBeacon"),
            LootboxBeacon,
            Mesh3d(assets.beacon_beam_mesh.clone()),
            MeshMaterial3d(assets.lootbox_beacon_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 19.0, 0.0),
        ))
        .id();

    let light = commands
        .spawn((
            Name::new("LootboxLight"),
            LootboxBeacon,
            PointLight {
                color: Color::srgb(0.25, 1.0, 0.58),
                intensity: 110_000.0,
                range: 16.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 1.8, 0.0),
        ))
        .id();

    commands
        .entity(entity)
        .add_children(&[visual, beacon, light]);
    entity
}

#[allow(clippy::too_many_arguments)]
fn handle_spawn_lootboxes(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    stats: Res<RunStats>,
    mut tracker: ResMut<QuestTracker>,
    mut reader: MessageReader<SpawnLootboxRequest>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    existing_q: Query<&Transform, With<Lootbox>>,
) {
    let Some(assets) = assets else {
        reader.clear();
        return;
    };

    for req in reader.read() {
        let pos = req.position.unwrap_or_else(|| {
            let drops = &layout.lootbox_drops;
            if drops.is_empty() {
                return Vec3::new(0.0, layout.ground_y_at(0.0, 0.0), 0.0);
            }
            // Pick a drop point not already occupied by another lootbox
            let mut best = drops[tracker.lootboxes_spawned as usize % drops.len()];
            for attempt in 0..drops.len() {
                let candidate = drops[(tracker.lootboxes_spawned as usize + attempt) % drops.len()];
                let occupied = existing_q
                    .iter()
                    .any(|tf| tf.translation.distance(candidate) < 4.5);
                if !occupied {
                    best = candidate;
                    break;
                }
            }
            best
        });

        let reward = req.reward.unwrap_or_else(|| {
            if tracker.lootboxes_spawned.is_multiple_of(2) {
                LootboxReward::OverdriveFountain
            } else {
                LootboxReward::UpgradeDraft
            }
        });

        spawn_lootbox(&mut commands, &assets, pos, reward, stats.run_id);
        tracker.lootboxes_spawned += 1;

        sfx.write(PlaySfx::simple(SfxKind::LootboxDrop));
        shockwaves.write(SpawnShockwave {
            origin: pos + Vec3::Y * 0.3,
            max_radius: 5.5,
            duration: 0.42,
            style: ShockwaveStyle::Lootbox,
        });
        hud_feedback.lootbox_banner_timer = 2.6;
        hud_feedback.lootbox_banner_text = "SUPPLY CACHE DROPPED  •  FOLLOW THE BEACON".into();
    }
}

pub fn spawn_blood_shrine(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("BloodShrine"),
            ArenaEntity { run_id },
            BloodShrine {
                phase: ShrinePhase::Active,
                timer: 0.0,
                used: false,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();

    let visual = commands
        .spawn((
            Name::new("BloodShrineRig"),
            WorldAssetRoot(assets.shrine_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.shrine_graph.clone()),
                initial_clip: Some(assets.shrine_clips.idle_active),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(entity),
            },
        ))
        .id();

    let beacon = commands
        .spawn((
            Name::new("ShrineBeacon"),
            ShrineBeacon,
            Mesh3d(assets.beacon_beam_mesh.clone()),
            MeshMaterial3d(assets.shrine_glow_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 19.0, 0.0).with_scale(Vec3::new(0.7, 1.0, 0.7)),
        ))
        .id();

    let light = commands
        .spawn((
            Name::new("ShrineLight"),
            ShrineBeacon,
            PointLight {
                color: Color::srgb(0.95, 0.14, 0.24),
                intensity: 115_000.0,
                range: 16.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 1.9, 0.0),
        ))
        .id();

    commands
        .entity(entity)
        .add_children(&[visual, beacon, light]);
    entity
}

