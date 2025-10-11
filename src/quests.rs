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

