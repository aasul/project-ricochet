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

pub fn spawn_run_shrines(
    commands: &mut Commands,
    assets: &GameAssets,
    layout: &ArenaLayout,
    run_id: u32,
) {
    for &pos in &layout.shrine_spawns {
        spawn_blood_shrine(commands, assets, pos, run_id);
    }
}

pub fn spawn_relic_pedestal(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("RelicPedestal"),
            ArenaEntity { run_id },
            RelicPedestal {
                phase: RelicPedestalPhase::Hovering,
                timer: 0.0,
                claimed: false,
                reward_granted: false,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();

    let visual = commands
        .spawn((
            Name::new("RelicPedestalRig"),
            WorldAssetRoot(assets.relic_pedestal_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.relic_pedestal_graph.clone()),
                initial_clip: Some(assets.relic_pedestal_clips.idle_hover),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(entity),
            },
        ))
        .id();

    let beacon = commands
        .spawn((
            Name::new("RelicBeacon"),
            RelicBeacon,
            Mesh3d(assets.beacon_beam_mesh.clone()),
            MeshMaterial3d(assets.relic_gold_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 19.0, 0.0).with_scale(Vec3::new(0.85, 1.0, 0.85)),
        ))
        .id();

    let light = commands
        .spawn((
            Name::new("RelicLight"),
            RelicBeacon,
            PointLight {
                color: Color::srgb(1.0, 0.82, 0.25),
                intensity: 140_000.0,
                range: 18.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 2.0, 0.0),
        ))
        .id();

    commands
        .entity(entity)
        .add_children(&[visual, beacon, light]);
    entity
}

#[allow(clippy::too_many_arguments)]
fn handle_spawn_relic_pedestals(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    stats: Res<RunStats>,
    mut reader: MessageReader<SpawnRelicPedestalRequest>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut hud_feedback: ResMut<HudFeedbackState>,
) {
    let Some(assets) = assets else {
        reader.clear();
        return;
    };
    for req in reader.read() {
        let pos = Vec3::new(
            req.position.x,
            layout.ground_y_at(req.position.x, req.position.z),
            req.position.z,
        );
        spawn_relic_pedestal(&mut commands, &assets, pos, stats.run_id);
        sfx.write(PlaySfx::simple(SfxKind::RelicClaim));
        shockwaves.write(SpawnShockwave {
            origin: pos + Vec3::Y * 0.4,
            max_radius: 7.0,
            duration: 0.48,
            style: ShockwaveStyle::GoldRelic,
        });
        hud_feedback.lootbox_banner_timer = 3.2;
        hud_feedback.lootbox_banner_text =
            "BOSS DEFEATED  •  RELIC PEDESTAL MANIFESTED!".into();
    }
}

pub fn spawn_forge_terminal(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("ForgeTerminal"),
            ArenaEntity { run_id },
            ForgeTerminal {
                phase: ForgePhase::Active,
                timer: 0.0,
                uses_remaining: 4,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();

    let visual = commands
        .spawn((
            Name::new("ForgeTerminalRig"),
            WorldAssetRoot(assets.forge_terminal_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.forge_terminal_graph.clone()),
                initial_clip: Some(assets.forge_terminal_clips.idle_active),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(entity),
            },
        ))
        .id();

    let beacon = commands
        .spawn((
            Name::new("ForgeBeacon"),
            ForgeBeacon,
            Mesh3d(assets.beacon_beam_mesh.clone()),
            MeshMaterial3d(assets.forge_beacon_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 19.0, 0.0).with_scale(Vec3::new(0.85, 1.0, 0.85)),
        ))
        .id();

    let light = commands
        .spawn((
            Name::new("ForgeLight"),
            ForgeBeacon,
            PointLight {
                color: Color::srgb(1.0, 0.56, 0.14),
                intensity: 150_000.0,
                range: 18.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 2.2, 0.0),
        ))
        .id();

    commands
        .entity(entity)
        .add_children(&[visual, beacon, light]);
    entity
}

pub fn spawn_biome_portal(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    target_act: BiomeAct,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("BiomePortal"),
            ArenaEntity { run_id },
            BiomePortal {
                phase: PortalPhase::Activating,
                timer: 1.08, // 26 frames @ 24fps
                target_act,
                entered: false,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();

    let visual = commands
        .spawn((
            Name::new("BiomePortalRig"),
            WorldAssetRoot(assets.biome_portal_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.biome_portal_graph.clone()),
                initial_clip: Some(assets.biome_portal_clips.activate),
                loop_initial: false,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(entity),
            },
        ))
        .id();

    let beacon = commands
        .spawn((
            Name::new("PortalBeacon"),
            PortalBeacon,
            Mesh3d(assets.beacon_beam_mesh.clone()),
            MeshMaterial3d(assets.portal_beacon_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 19.0, 0.0).with_scale(Vec3::new(1.15, 1.0, 1.15)),
        ))
        .id();

    let light = commands
        .spawn((
            Name::new("PortalLight"),
            PortalBeacon,
            PointLight {
                color: Color::srgb(0.28, 0.86, 1.0),
                intensity: 185_000.0,
                range: 24.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 2.6, 0.0),
        ))
        .id();

    commands
        .entity(entity)
        .add_children(&[visual, beacon, light]);
    entity
}

pub fn spawn_cursed_contract_shrine(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("CursedContractShrine"),
            ArenaEntity { run_id },
            CursedContractShrine {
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
            Name::new("CursedContractShrineRig"),
            WorldAssetRoot(assets.cursed_contract_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.cursed_contract_graph.clone()),
                initial_clip: Some(assets.cursed_contract_clips.idle_active),
                loop_initial: true,
                render_layer: None,
                disable_shadows: false,
                owner_entity: Some(entity),
            },
        ))
        .id();

    let beacon = commands
        .spawn((
            Name::new("CursedShrineBeacon"),
            CursedShrineBeacon,
            Mesh3d(assets.beacon_beam_mesh.clone()),
            MeshMaterial3d(assets.cursed_shrine_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 19.0, 0.0).with_scale(Vec3::new(0.75, 1.0, 0.75)),
        ))
        .id();

    let light = commands
        .spawn((
            Name::new("CursedShrineLight"),
            CursedShrineBeacon,
            PointLight {
                color: Color::srgb(0.84, 0.22, 1.0),
                intensity: 135_000.0,
                range: 17.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 2.0, 0.0),
        ))
        .id();

    commands
        .entity(entity)
        .add_children(&[visual, beacon, light]);
    entity
}

#[allow(clippy::too_many_arguments)]
fn handle_spawn_act_sanctuary(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    stats: Res<RunStats>,
    mut reader: MessageReader<SpawnActSanctuaryRequest>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    existing_portal_q: Query<(), With<BiomePortal>>,
) {
    let Some(assets) = assets else {
        reader.clear();
        return;
    };
    for req in reader.read() {
        if !existing_portal_q.is_empty() {
            continue;
        }
        let lim = ARENA_HALF_SIZE - 12.0;
        let (portal_pos, forge_pos, shrine_pos) = if let Some(authored_portal) =
            req.center.is_none().then_some(layout.portal_socket).flatten()
        {
            let portal_pos = authored_portal;
            let inward_z = if authored_portal.z > 0.0 { -7.5 } else { 7.5 };
            let f_x = (authored_portal.x - 8.5).clamp(-lim, lim);
            let f_z = (authored_portal.z + inward_z).clamp(-lim, lim);
            let s_x = (authored_portal.x + 8.5).clamp(-lim, lim);
            let s_z = (authored_portal.z + inward_z).clamp(-lim, lim);
            (
                portal_pos,
                Vec3::new(f_x, layout.ground_y_at(f_x, f_z), f_z),
                Vec3::new(s_x, layout.ground_y_at(s_x, s_z), s_z),
            )
        } else {
            let center = req.center.unwrap_or(Vec3::ZERO);
            let p_x = center.x.clamp(-lim, lim);
            let p_z = (center.z - 6.5).clamp(-lim, lim);
            let f_x = (center.x - 8.5).clamp(-lim, lim);
            let f_z = (center.z + 2.0).clamp(-lim, lim);
            let s_x = (center.x + 8.5).clamp(-lim, lim);
            let s_z = (center.z + 2.0).clamp(-lim, lim);
            (
                Vec3::new(p_x, layout.ground_y_at(p_x, p_z), p_z),
                Vec3::new(f_x, layout.ground_y_at(f_x, f_z), f_z),
                Vec3::new(s_x, layout.ground_y_at(s_x, s_z), s_z),
            )
        };

        spawn_biome_portal(&mut commands, &assets, portal_pos, req.target_act, stats.run_id);
        spawn_forge_terminal(&mut commands, &assets, forge_pos, stats.run_id);
        spawn_cursed_contract_shrine(&mut commands, &assets, shrine_pos, stats.run_id);

        sfx.write(PlaySfx::simple(SfxKind::PortalActivate));
        shockwaves.write(SpawnShockwave {
            origin: portal_pos + Vec3::Y * 1.2,
            max_radius: 12.0,
            duration: 0.65,
            style: ShockwaveStyle::Cryo,
        });
        hud_feedback.lootbox_banner_timer = 4.5;
        hud_feedback.lootbox_banner_text = format!(
            "ACT SANCTUARY OPEN  •  FORGE + CURSED CONTRACT + PORTAL TO {}",
            req.target_act.label()
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_forge_purchases(
    mut reader: MessageReader<ForgePurchaseAction>,
    mut stats: ResMut<RunStats>,
    mut upgrades: ResMut<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut combat: ResMut<CombatState>,
    mut next_state: ResMut<NextState<GameState>>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    mut player_q: Query<(&mut Player, &mut PlayerHealth)>,
    mut forge_q: Query<&mut ForgeTerminal>,
) {
    let discount_mult = records.forge_cost_mult();
    for action in reader.read() {
        let cost = action.cost_with_discount(discount_mult);
        if stats.scrap_cells < cost {
            sfx.write(PlaySfx::simple(SfxKind::UiClick));
            hud_feedback.lootbox_banner_timer = 2.0;
            hud_feedback.lootbox_banner_text =
                format!("NEED {} SCRAP CELLS (HAVE {})", cost, stats.scrap_cells);
            continue;
        }

        let mut purchase_ok = true;
        match *action {
            ForgePurchaseAction::UpgradeOwnedCard => {
                let upgraded = if let Ok((mut pl, mut hp)) = player_q.single_mut() {
                    upgrades
                        .upgrade_random_owned(Some(&mut pl), Some(&mut hp))
                        .or_else(|| {
                            upgrades.apply(
                                crate::upgrades::UpgradeId::DominoMultiplier,
                                Some(&mut pl),
                                Some(&mut hp),
                            );
                            Some(crate::upgrades::UpgradeId::DominoMultiplier)
                        })
                } else {
                    upgrades.upgrade_random_owned(None, None).or_else(|| {
                        upgrades.apply(crate::upgrades::UpgradeId::DominoMultiplier, None, None);
                        Some(crate::upgrades::UpgradeId::DominoMultiplier)
                    })
                };
                if let Some(upgraded) = upgraded {
                    hud_feedback.lootbox_banner_timer = 2.8;
                    hud_feedback.lootbox_banner_text =
                        format!("FORGE OVERCLOCKED: {}!", upgraded.name());
                } else {
                    purchase_ok = false;
                }
            }
            ForgePurchaseAction::HullRepair => {
                if stats.challenge == Some(ChallengeId::BloodOath)
                    || stats.challenge == Some(ChallengeId::GlassBlitz)
                {
                    purchase_ok = false;
                    hud_feedback.lootbox_banner_timer = 2.4;
                    hud_feedback.lootbox_banner_text =
                        "CHALLENGE RESTRICTION: HULL REPAIR DISABLED!".into();
                } else if let Ok((_, mut hp)) = player_q.single_mut() {
                    let heal = (hp.max * 0.45 * crate::state::SelectedOverclock::heal_mult(stats.overclock_tier)).max(15.0);
                    hp.heal(heal);
                    hud_feedback.lootbox_banner_timer = 2.4;
                    hud_feedback.lootbox_banner_text =
                        format!("FORGE HULL REPAIR: +{:.0} HP!", heal);
                } else {
                    purchase_ok = false;
                }
            }
            ForgePurchaseAction::BuyCursedRelic => {
                draft.roll_relics_with_records(&upgrades, Some(&records), "FORGE RELIC VAULT");
                next_state.set(GameState::LevelUp);
                hud_feedback.lootbox_banner_timer = 2.6;
                hud_feedback.lootbox_banner_text = "FORGE RELIC VAULT UNSEALED!".into();
            }
            ForgePurchaseAction::RefillRerollsOverdrive => {
                combat.fill_overdrive();
                draft.rerolls_remaining = draft.rerolls_remaining.saturating_add(2);
                draft.banishes_remaining = draft.banishes_remaining.saturating_add(1);
                hud_feedback.lootbox_banner_timer = 2.6;
                hud_feedback.lootbox_banner_text =
                    "OVERDRIVE FULL + 2 REROLLS + 1 BANISH!".into();
            }
        }

        if purchase_ok {
            stats.scrap_cells = stats.scrap_cells.saturating_sub(cost);
            stats.forge_uses += 1;
            sfx.write(PlaySfx::simple(SfxKind::ForgeHammer));
            for mut ft in &mut forge_q {
                ft.phase = ForgePhase::Hammering;
                ft.timer = 0.85;
                ft.uses_remaining = ft.uses_remaining.saturating_sub(1);
            }
        }
    }
}

#[derive(SystemParam)]
struct WorldInteractParams<'w> {
    assets: Option<Res<'w, GameAssets>>,
    layout: Res<'w, ArenaLayout>,
    buf: ResMut<'w, PlayerInputBuffer>,
    upgrades: Res<'w, ActiveUpgrades>,
    records: Res<'w, PlayerRecords>,
    stats: ResMut<'w, RunStats>,
    draft: ResMut<'w, PendingUpgradeDraft>,
    next_state: ResMut<'w, NextState<GameState>>,
    hud_feedback: ResMut<'w, HudFeedbackState>,
    open_writer: MessageWriter<'w, OpenLootboxRequest>,
    claim_relic_writer: MessageWriter<'w, ClaimRelicPedestalRequest>,
    lootbox_writer: MessageWriter<'w, SpawnLootboxRequest>,
    advance_act_writer: MessageWriter<'w, AdvanceActRequest>,
    sfx: MessageWriter<'w, PlaySfx>,
    shockwaves: MessageWriter<'w, SpawnShockwave>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn check_player_world_interacts(
    mut commands: Commands,
    mut p: WorldInteractParams,
    mut player_q: Query<(&Position, &Player, &mut PlayerHealth)>,
    lootbox_q: Query<(Entity, &Transform, &Lootbox), Without<Player>>,
    mut shrine_q: Query<
        (Entity, &Transform, &mut BloodShrine, Option<&Children>),
        (Without<Player>, Without<Lootbox>),
    >,
    shrine_beacon_q: Query<(), With<ShrineBeacon>>,
    relic_q: Query<
        (Entity, &Transform, &RelicPedestal),
        (Without<Player>, Without<Lootbox>, Without<BloodShrine>),
    >,
    forge_q: Query<
        (Entity, &Transform, &ForgeTerminal),
        (
            Without<Player>,
            Without<Lootbox>,
            Without<BloodShrine>,
            Without<RelicPedestal>,
        ),
    >,
    mut portal_q: Query<
        (Entity, &Transform, &mut BiomePortal),
        (
            Without<Player>,
            Without<Lootbox>,
            Without<BloodShrine>,
            Without<RelicPedestal>,
            Without<ForgeTerminal>,
        ),
    >,
    mut cursed_q: Query<
        (
            Entity,
            &Transform,
            &mut CursedContractShrine,
            Option<&Children>,
        ),
        (
            Without<Player>,
            Without<Lootbox>,
            Without<BloodShrine>,
            Without<RelicPedestal>,
            Without<ForgeTerminal>,
            Without<BiomePortal>,
        ),
    >,
    cursed_beacon_q: Query<(), With<CursedShrineBeacon>>,
) {
    let Ok((player_pos, player, mut player_hp)) = player_q.single_mut() else {
        p.hud_feedback.nearby_lootbox = false;
        p.hud_feedback.nearby_shrine = false;
        p.hud_feedback.nearby_relic = false;
        p.hud_feedback.nearby_forge = false;
        p.hud_feedback.nearby_portal = false;
        p.hud_feedback.nearby_cursed_shrine = false;
        return;
    };
    if player.pin_active || player.glory_kill_active {
        p.hud_feedback.nearby_lootbox = false;
        p.hud_feedback.nearby_shrine = false;
        p.hud_feedback.nearby_relic = false;
        p.hud_feedback.nearby_forge = false;
        p.hud_feedback.nearby_portal = false;
        p.hud_feedback.nearby_cursed_shrine = false;
        return;
    }
    let p_pos = player_pos.0;

    let mut closest_lb: Option<(Entity, f32)> = None;
    for (e, tf, lb) in &lootbox_q {
        if lb.opened {
            continue;
        }
        let d = tf.translation.distance(p_pos);
        if d <= 4.5 && closest_lb.map(|(_, bd)| d < bd).unwrap_or(true) {
            closest_lb = Some((e, d));
        }
    }

    let mut closest_relic: Option<(Entity, f32)> = None;
    for (e, tf, rp) in &relic_q {
        if rp.claimed {
            continue;
        }
        let d = tf.translation.distance(p_pos);
        if d <= 4.8 && closest_relic.map(|(_, bd)| d < bd).unwrap_or(true) {
            closest_relic = Some((e, d));
        }
    }

    let mut closest_shrine: Option<(Entity, f32)> = None;
    for (e, tf, sh, _) in &shrine_q {
        if sh.used {
            continue;
        }
        let d = tf.translation.distance(p_pos);
        if d <= 5.0 && closest_shrine.map(|(_, bd)| d < bd).unwrap_or(true) {
            closest_shrine = Some((e, d));
        }
    }

    let mut closest_forge: Option<(Entity, f32)> = None;
    for (e, tf, ft) in &forge_q {
        if ft.phase == ForgePhase::Depleted {
            continue;
        }
        let d = tf.translation.distance(p_pos);
        if d <= 5.2 && closest_forge.map(|(_, bd)| d < bd).unwrap_or(true) {
            closest_forge = Some((e, d));
        }
    }

    let mut closest_portal: Option<(Entity, f32)> = None;
    for (e, tf, bp) in &portal_q {
        if bp.entered || bp.phase == PortalPhase::Dormant {
            continue;
        }
        let d = tf.translation.distance(p_pos);
        if d <= 5.6 && closest_portal.map(|(_, bd)| d < bd).unwrap_or(true) {
            closest_portal = Some((e, d));
        }
    }

    let mut closest_cursed: Option<(Entity, f32)> = None;
    for (e, tf, cs, _) in &cursed_q {
        if cs.used {
            continue;
        }
        let d = tf.translation.distance(p_pos);
        if d <= 5.0 && closest_cursed.map(|(_, bd)| d < bd).unwrap_or(true) {
            closest_cursed = Some((e, d));
        }
    }

    p.hud_feedback.nearby_lootbox = closest_lb.is_some();
    p.hud_feedback.nearby_relic = closest_relic.is_some();
    p.hud_feedback.nearby_shrine = closest_shrine.is_some();
    p.hud_feedback.nearby_forge = closest_forge.is_some();
    p.hud_feedback.nearby_portal = closest_portal.is_some();
    p.hud_feedback.nearby_cursed_shrine = closest_cursed.is_some();

    // [G] Elite Ambush option at Blood Altar: spawns Elites + drops 2 Supply Caches!
    if p.buf.shrine_alt_pressed {
        p.buf.shrine_alt_pressed = false;
        if let Some((sh_e, _)) = closest_shrine
            && let Ok((_, sh_tf, mut sh, kids)) = shrine_q.get_mut(sh_e)
                && !sh.used {
                    sh.used = true;
                    sh.phase = ShrinePhase::Activating;
                    sh.timer = 1.58;
                    if let Some(kids) = kids {
                        for &c in kids {
                            if shrine_beacon_q.contains(c) {
                                commands.entity(c).try_despawn();
                            }
                        }
                    }
                    let origin = sh_tf.translation;
                    if let Some(assets) = p.assets.as_deref() {
                        let offsets = [
                            Vec3::new(-7.0, 0.0, 0.0),
                            Vec3::new(7.0, 0.0, 0.0),
                            Vec3::new(0.0, 0.0, -7.0),
                            Vec3::new(0.0, 0.0, 7.0),
                        ];
                        let kinds = [
                            (EnemyKind::Brute, true),
                            (EnemyKind::Shieldbearer, false),
                            (EnemyKind::Stalker, false),
                            (EnemyKind::Stalker, false),
                        ];
                        let clamp_lim = ARENA_HALF_SIZE - 8.0;
                        for (off, (k, el)) in offsets.into_iter().zip(kinds) {
                            let sp = origin + off;
                            let cx = sp.x.clamp(-clamp_lim, clamp_lim);
                            let cz = sp.z.clamp(-clamp_lim, clamp_lim);
                            let gp = Vec3::new(cx, p.layout.ground_y_at(cx, cz), cz);
                            spawn_enemy_telegraph(&mut commands, assets, k, el, gp, p.stats.run_id);
                        }
                    }
                    p.lootbox_writer.write(SpawnLootboxRequest {
                        position: Some(origin + Vec3::new(-3.2, 0.0, 0.0)),
                        reward: Some(LootboxReward::UpgradeDraft),
                    });
                    p.lootbox_writer.write(SpawnLootboxRequest {
                        position: Some(origin + Vec3::new(3.2, 0.0, 0.0)),
                        reward: Some(LootboxReward::OverdriveFountain),
                    });
                    p.sfx.write(PlaySfx::simple(SfxKind::ShrineActivate));
                    p.sfx.write(PlaySfx::simple(SfxKind::BossRoar));
                    p.shockwaves.write(SpawnShockwave {
                        origin: origin + Vec3::Y * 0.4,
                        max_radius: 9.0,
                        duration: 0.45,
                        style: ShockwaveStyle::BloodMist,
                    });
                    p.hud_feedback.lootbox_banner_timer = 3.2;
                    p.hud_feedback.lootbox_banner_text =
                        "BLOOD ALTAR AMBUSH  •  ELITES INBOUND + DOUBLE CACHE!".into();
                }
    }

    if p.buf.interact_pressed {
        p.buf.interact_pressed = false;
        if let Some((e, _)) = closest_relic {
            p.claim_relic_writer
                .write(ClaimRelicPedestalRequest { entity: e });
        } else if let Some((e, _)) = closest_lb {
            p.open_writer.write(OpenLootboxRequest { entity: e });
        } else if closest_forge.is_some() {
            p.sfx.write(PlaySfx::simple(SfxKind::UiClick));
            p.next_state.set(GameState::Forge);
        } else if let Some((portal_e, _)) = closest_portal {
            if let Ok((_, _, mut bp)) = portal_q.get_mut(portal_e)
                && !bp.entered
            {
                bp.entered = true;
                p.sfx.write(PlaySfx::simple(SfxKind::PortalActivate));
                p.advance_act_writer.write(AdvanceActRequest {
                    target_act: bp.target_act,
                });
            }
        } else if let Some((cs_e, _)) = closest_cursed {
            let can_pay_scrap = p.stats.scrap_cells >= 25;
            let can_pay_hp = player_hp.current > 25.0;
            if !can_pay_scrap && !can_pay_hp {
                p.hud_feedback.lootbox_banner_timer = 2.4;
                p.hud_feedback.lootbox_banner_text =
                    "CURSED CONTRACT REQUIRES 25 SCRAP OR >25 HP!".into();
                return;
            }
            if let Ok((_, cs_tf, mut cs, kids)) = cursed_q.get_mut(cs_e)
                && !cs.used
            {
                if can_pay_scrap {
                    p.stats.scrap_cells -= 25;
                } else {
                    player_hp.current = (player_hp.current - 25.0).max(1.0);
                    player_hp.damage_flash = 0.75;
                }
                cs.used = true;
                cs.phase = ShrinePhase::Activating;
                cs.timer = 1.4;
                if let Some(kids) = kids {
                    for &c in kids {
                        if cursed_beacon_q.contains(c) {
                            commands.entity(c).try_despawn();
                        }
                    }
                }
                if let Some(assets) = p.assets.as_deref() {
                    let pos = cs_tf.translation + Vec3::Y * 0.9;
                    for _ in 0..3 {
                        spawn_pickup_shard(
                            &mut commands,
                            assets,
                            pos,
                            PickupKind::Scrap(12),
                            p.stats.run_id,
                        );
                    }
                }
                p.sfx.write(PlaySfx::simple(SfxKind::ShrineActivate));
                p.shockwaves.write(SpawnShockwave {
                    origin: cs_tf.translation + Vec3::Y * 0.5,
                    max_radius: 9.0,
                    duration: 0.48,
                    style: ShockwaveStyle::Overdrive,
                });
                p.draft.roll_relics_with_records(
                    &p.upgrades,
                    Some(&p.records),
                    "CURSED CONTRACT PACT",
                );
                p.next_state.set(GameState::LevelUp);
            }
        } else if let Some((sh_e, _)) = closest_shrine {
            if player_hp.current <= 30.0 {
                p.hud_feedback.lootbox_banner_timer = 2.4;
                p.hud_feedback.lootbox_banner_text =
                    "NEED >30 HP FOR BLOOD SACRIFICE  •  USE [G] FOR ELITE AMBUSH".into();
                return;
            }
            if let Ok((_, sh_tf, mut sh, kids)) = shrine_q.get_mut(sh_e)
                && !sh.used
            {
                player_hp.current = (player_hp.current - 30.0).max(1.0);
                player_hp.damage_flash = 0.75;
                sh.used = true;
                sh.phase = ShrinePhase::Activating;
                sh.timer = 1.58;
                if let Some(kids) = kids {
                    for &c in kids {
                        if shrine_beacon_q.contains(c) {
                            commands.entity(c).try_despawn();
                        }
                    }
                }
                p.sfx.write(PlaySfx::simple(SfxKind::ShrineActivate));
                p.shockwaves.write(SpawnShockwave {
                    origin: sh_tf.translation + Vec3::Y * 0.4,
                    max_radius: 8.5,
                    duration: 0.45,
                    style: ShockwaveStyle::BloodMist,
                });
                p.draft.roll_relics_with_records(
                    &p.upgrades,
                    Some(&p.records),
                    "BLOOD ALTAR OFFERING",
                );
                p.next_state.set(GameState::LevelUp);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_claim_relic_pedestals(
    mut commands: Commands,
    mut reader: MessageReader<ClaimRelicPedestalRequest>,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mut stats: ResMut<RunStats>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut next_state: ResMut<NextState<GameState>>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut sparks: MessageWriter<SpawnSparks>,
    mut pedestal_q: Query<(&Transform, &mut RelicPedestal, Option<&Children>)>,
    beacon_q: Query<(), With<RelicBeacon>>,
) {
    for req in reader.read() {
        let Ok((tf, mut rp, children)) = pedestal_q.get_mut(req.entity) else {
            continue;
        };
        if rp.claimed {
            continue;
        }
        rp.claimed = true;
        rp.phase = RelicPedestalPhase::Claiming;
        rp.timer = 1.33;
        rp.reward_granted = true;

        if let Some(kids) = children {
            for &c in kids {
                if beacon_q.contains(c) {
                    commands.entity(c).try_despawn();
                }
            }
        }

        let pos = tf.translation + Vec3::Y * 0.9;
        stats.award_bonus_score(500);
        stats.add_style(140.0);
        sfx.write(PlaySfx::simple(SfxKind::RelicClaim));
        shockwaves.write(SpawnShockwave {
            origin: pos,
            max_radius: 8.0,
            duration: 0.45,
            style: ShockwaveStyle::GoldRelic,
        });
        sparks.write(SpawnSparks::metal(pos, Vec3::Y * 14.0, 18));
        hud_feedback.lootbox_banner_timer = 2.6;
        hud_feedback.lootbox_banner_text = "RELIC VAULT OPENED  •  CHOOSE YOUR CURSED RELIC!".into();

        draft.roll_relics_with_records(&upgrades, Some(&records), "BOSS RELIC VAULT");
        next_state.set(GameState::LevelUp);
    }
}

fn update_shrines_and_pedestals(
    time: Res<Time>,
    mut commands: Commands,
    mut shrine_q: Query<&mut BloodShrine>,
    mut pedestal_q: Query<(Entity, &mut RelicPedestal)>,
    mut cursed_q: Query<&mut CursedContractShrine>,
    mut forge_q: Query<&mut ForgeTerminal>,
    mut portal_q: Query<&mut BiomePortal>,
) {
    let dt = time.delta_secs();
    for mut sh in &mut shrine_q {
        if sh.phase == ShrinePhase::Activating {
            sh.timer -= dt;
            if sh.timer <= 0.0 {
                sh.phase = ShrinePhase::Depleted;
                sh.timer = 0.0;
            }
        }
    }
    for mut cs in &mut cursed_q {
        if cs.phase == ShrinePhase::Activating {
            cs.timer -= dt;
            if cs.timer <= 0.0 {
                cs.phase = ShrinePhase::Depleted;
                cs.timer = 0.0;
            }
        }
    }
    for mut ft in &mut forge_q {
        if ft.phase == ForgePhase::Hammering {
            ft.timer -= dt;
            if ft.timer <= 0.0 {
                ft.phase = if ft.uses_remaining == 0 {
                    ForgePhase::Depleted
                } else {
                    ForgePhase::Active
                };
                ft.timer = 0.0;
            }
        }
    }
    for mut bp in &mut portal_q {
        if bp.phase == PortalPhase::Activating {
            bp.timer -= dt;
            if bp.timer <= 0.0 {
                bp.phase = PortalPhase::Open;
                bp.timer = 0.0;
            }
        }
    }
    for (e, mut rp) in &mut pedestal_q {
        match rp.phase {
            RelicPedestalPhase::Hovering => {}
            RelicPedestalPhase::Claiming => {
                rp.timer -= dt;
                if rp.timer <= 0.0 {
                    rp.phase = RelicPedestalPhase::Claimed;
                    rp.timer = 4.0;
                }
            }
            RelicPedestalPhase::Claimed => {
                rp.timer -= dt;
                if rp.timer <= 0.0 {
                    commands.entity(e).try_despawn();
                }
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_sanctuary_animations(
    assets: Option<Res<GameAssets>>,
    mut forge_q: Query<
        (&ForgeTerminal, &mut BoundAnimationPlayer),
        (Without<BiomePortal>, Without<CursedContractShrine>),
    >,
    mut portal_q: Query<
        (&BiomePortal, &mut BoundAnimationPlayer),
        (Without<ForgeTerminal>, Without<CursedContractShrine>),
    >,
    mut cursed_q: Query<
        (&CursedContractShrine, &mut BoundAnimationPlayer),
        (Without<ForgeTerminal>, Without<BiomePortal>),
    >,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (ft, mut bound) in &mut forge_q {
        let (target_clip, looping) = match ft.phase {
            ForgePhase::Active => (assets.forge_terminal_clips.idle_active, true),
            ForgePhase::Hammering => (assets.forge_terminal_clips.forge_hammer, false),
            ForgePhase::Depleted => (assets.forge_terminal_clips.idle_depleted, true),
        };
        if bound.current_clip == Some(target_clip) {
            continue;
        }
        if let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) {
            let active = transitions.play(&mut anim_player, target_clip, Duration::from_millis(80));
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }
    for (bp, mut bound) in &mut portal_q {
        let (target_clip, looping) = match bp.phase {
            PortalPhase::Dormant => (assets.biome_portal_clips.idle_dormant, true),
            PortalPhase::Activating => (assets.biome_portal_clips.activate, false),
            PortalPhase::Open => (assets.biome_portal_clips.idle_open, true),
        };
        if bound.current_clip == Some(target_clip) {
            continue;
        }
        if let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) {
            let active = transitions.play(&mut anim_player, target_clip, Duration::from_millis(90));
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }
    for (cs, mut bound) in &mut cursed_q {
        let (target_clip, looping) = match cs.phase {
            ShrinePhase::Active => (assets.cursed_contract_clips.idle_active, true),
            ShrinePhase::Activating => (assets.cursed_contract_clips.activate, false),
            ShrinePhase::Depleted => (assets.cursed_contract_clips.idle_depleted, true),
        };
        if bound.current_clip == Some(target_clip) {
            continue;
        }
        if let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) {
            let active = transitions.play(&mut anim_player, target_clip, Duration::from_millis(80));
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }
}

fn sync_shrine_and_pedestal_animations(
    assets: Option<Res<GameAssets>>,
    mut shrine_q: Query<(&BloodShrine, &mut BoundAnimationPlayer), Without<RelicPedestal>>,
    mut pedestal_q: Query<(&RelicPedestal, &mut BoundAnimationPlayer), Without<BloodShrine>>,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (sh, mut bound) in &mut shrine_q {
        let (target_clip, looping) = match sh.phase {
            ShrinePhase::Active => (assets.shrine_clips.idle_active, true),
            ShrinePhase::Activating => (assets.shrine_clips.activate, false),
            ShrinePhase::Depleted => (assets.shrine_clips.idle_depleted, true),
        };
        if bound.current_clip == Some(target_clip) {
            continue;
        }
        if let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) {
            let active = transitions.play(&mut anim_player, target_clip, Duration::from_millis(80));
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }

    for (rp, mut bound) in &mut pedestal_q {
        let (target_clip, looping) = match rp.phase {
            RelicPedestalPhase::Hovering => (assets.relic_pedestal_clips.idle_hover, true),
            RelicPedestalPhase::Claiming | RelicPedestalPhase::Claimed => {
                (assets.relic_pedestal_clips.claim, false)
            }
        };
        if bound.current_clip == Some(target_clip) {
            continue;
        }
        if let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) {
            let active = transitions.play(&mut anim_player, target_clip, Duration::from_millis(80));
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_open_lootboxes(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    mut reader: MessageReader<OpenLootboxRequest>,
    mut stats: ResMut<RunStats>,
    mut combat: ResMut<CombatState>,
    mut tracker: ResMut<QuestTracker>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    mut sfx: MessageWriter<PlaySfx>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut sparks: MessageWriter<SpawnSparks>,
    mut lootbox_q: Query<(&Transform, &mut Lootbox, Option<&Children>)>,
    beacon_q: Query<(), With<LootboxBeacon>>,
) {
    let Some(assets) = assets else {
        reader.clear();
        return;
    };

    for req in reader.read() {
        let Ok((tf, mut lb, children)) = lootbox_q.get_mut(req.entity) else {
            continue;
        };
        if lb.opened {
            continue;
        }
        lb.opened = true;
        lb.phase = LootboxPhase::Opening;
        lb.timer = 0.95; // 24 frames @ 24fps = 1.0s
        tracker.lootboxes_opened += 1;

        // Despawn the sky-beacon beam once opened
        if let Some(kids) = children {
            for &child in kids {
                if beacon_q.contains(child) {
                    commands.entity(child).try_despawn();
                }
            }
        }

        let pos = tf.translation + Vec3::Y * 0.7;
        stats.add_style(110.0);
        stats.award_bonus_score(350);

        sfx.write(PlaySfx::simple(SfxKind::LootboxOpen));
        shockwaves.write(SpawnShockwave {
            origin: pos,
            max_radius: 7.5,
            duration: 0.45,
            style: ShockwaveStyle::Lootbox,
        });
        sparks.write(SpawnSparks::metal(pos, Vec3::Y * 14.0, 18));

        // Fountain reward bursts immediately; UpgradeDraft opens cleanly right after the lid snaps open!
        match lb.reward {
            LootboxReward::OverdriveFountain => {
                lb.reward_granted = true;
                combat.fill_overdrive();
                for _ in 0..4 {
                    spawn_pickup_shard(&mut commands, &assets, pos, PickupKind::Health(16.0), stats.run_id);
                }
                for _ in 0..5 {
                    spawn_pickup_shard(&mut commands, &assets, pos, PickupKind::Xp(22), stats.run_id);
                }
                hud_feedback.lootbox_banner_timer = 2.6;
                hud_feedback.lootbox_banner_text =
                    "CACHE OPENED  •  OVERDRIVE CHARGED + VITALS FOUNTAIN!".into();
            }
            LootboxReward::UpgradeDraft => {
                // Burst 2 bonus health shards immediately too, then open the free upgrade draft after lid pops!
                for _ in 0..2 {
                    spawn_pickup_shard(&mut commands, &assets, pos, PickupKind::Health(14.0), stats.run_id);
                }
                hud_feedback.lootbox_banner_timer = 2.2;
                hud_feedback.lootbox_banner_text =
                    "CACHE OPENED  •  FREE KINETIC AUGMENT DRAFT!".into();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_lootboxes(
    time: Res<Time>,
    mut commands: Commands,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut next_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<PlaySfx>,
    mut q: Query<(Entity, &mut Lootbox)>,
) {
    let dt = time.delta_secs();
    for (entity, mut lb) in &mut q {
        match lb.phase {
            LootboxPhase::Dropping => {
                lb.timer -= dt;
                if lb.timer <= 0.0 {
                    lb.phase = LootboxPhase::Closed;
                    lb.timer = 0.0;
                }
            }
            LootboxPhase::Closed => {}
            LootboxPhase::Opening => {
                lb.timer -= dt;
                if !lb.reward_granted && lb.reward == LootboxReward::UpgradeDraft && lb.timer <= 0.55 {
                    lb.reward_granted = true;
                    draft.roll_with_records(&upgrades, Some(&records));
                    sfx.write(PlaySfx::simple(SfxKind::LevelUp));
                    next_state.set(GameState::LevelUp);
                }
                if lb.timer <= 0.0 {
                    lb.phase = LootboxPhase::Open;
                    lb.timer = 14.0; // Linger open for visual flair, then clean up
                }
            }
            LootboxPhase::Open => {
                lb.timer -= dt;
                if lb.timer <= 0.0 {
                    commands.entity(entity).try_despawn();
                }
            }
        }
    }
}

fn sync_lootbox_animations(
    assets: Option<Res<GameAssets>>,
    mut q: Query<(&Lootbox, &mut BoundAnimationPlayer)>,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (lb, mut bound) in &mut q {
        let (target_clip, looping) = match lb.phase {
            LootboxPhase::Dropping => (assets.lootbox_clips.spawn_drop, false),
            LootboxPhase::Closed => (assets.lootbox_clips.idle_closed, true),
            LootboxPhase::Opening => (assets.lootbox_clips.open, false),
            LootboxPhase::Open => (assets.lootbox_clips.idle_open, true),
        };
        if bound.current_clip == Some(target_clip) {
            continue;
        }
        if let Ok((mut anim_player, mut transitions)) = anim_q.get_mut(bound.player_entity) {
            let active = transitions.play(&mut anim_player, target_clip, Duration::from_millis(80));
            if looping {
                active.repeat();
            }
            bound.current_clip = Some(target_clip);
        }
    }
}

fn pulse_lootbox_beacons(
    time: Res<Time>,
    mut q: Query<&mut Transform, (With<LootboxBeacon>, With<Mesh3d>)>,
) {
    let t = time.elapsed_secs();
    let s = 0.85 + (t * 4.2).sin() * 0.20;
    for mut tf in &mut q {
        tf.scale = Vec3::new(s, 1.0, s);
    }
}

#[allow(clippy::too_many_arguments)]
fn process_quest_events(
    time: Res<Time>,
    mut reader: MessageReader<QuestEvent>,
    mut tracker: ResMut<QuestTracker>,
    mut stats: ResMut<RunStats>,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut next_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<PlaySfx>,
    mut spawn_lootbox_writer: MessageWriter<SpawnLootboxRequest>,
) {
    let dt = time.delta_secs();
    if tracker.completion_banner_timer > 0.0 {
        tracker.completion_banner_timer = (tracker.completion_banner_timer - dt).max(0.0);
    }

    let mut leveled_up = false;

    for ev in reader.read() {
        let updated = match (tracker.active, *ev) {
            (QuestKind::Impaler, QuestEvent::SpikeImpale) => {
                tracker.progress += 1;
                true
            }
            (QuestKind::ChainReaction, QuestEvent::ChainReached(chain)) => {
                if chain > tracker.progress {
                    tracker.progress = chain;
                    true
                } else {
                    false
                }
            }
            (QuestKind::Demolitionist, QuestEvent::BarrelDetonatedHit) => {
                tracker.progress += 1;
                true
            }
            (QuestKind::Skybreaker, QuestEvent::MeteorSlamLaunched(count)) => {
                if count > tracker.progress {
                    tracker.progress = count;
                    true
                } else {
                    false
                }
            }
            (QuestKind::Bullfighter, QuestEvent::BruteLaunched) => {
                tracker.progress += 1;
                true
            }
            (QuestKind::Airborne, QuestEvent::AirborneKill) => {
                tracker.progress += 1;
                true
            }
            (QuestKind::Executioner, QuestEvent::GloryKill) => {
                tracker.progress += 1;
                true
            }
            _ => false,
        };

        if updated && tracker.progress >= tracker.target() {
            let completed = tracker.active;
            tracker.completed_count += 1;
            tracker.last_completed_title = completed.title().into();
            tracker.completion_banner_timer = 3.0;
            stats.quests_completed += 1;
            stats.award_bonus_score(completed.score_reward());
            stats.add_style(135.0);
            if stats.add_xp(45) {
                leveled_up = true;
            }

            sfx.write(PlaySfx::simple(SfxKind::QuestComplete));
            spawn_lootbox_writer.write(SpawnLootboxRequest {
                position: None,
                reward: None,
            });

            // Auto-cycle cleanly to next contract
            tracker.active = QuestKind::ALL[tracker.next_index % QuestKind::ALL.len()];
            tracker.next_index = (tracker.next_index + 1) % QuestKind::ALL.len();
            tracker.progress = 0;
        }
    }

    if leveled_up {
        draft.roll_with_records(&upgrades, Some(&records));
        sfx.write(PlaySfx::simple(SfxKind::LevelUp));
        next_state.set(GameState::LevelUp);
    }
}
