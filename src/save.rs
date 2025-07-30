use crate::state::{
    ChallengeId, CharacterId, GameState, GauntletModId, MAX_OVERCLOCK_TIER, MutatorKind, RunStats,
};
use bevy::{
    prelude::*,
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[cfg(all(target_os = "windows", feature = "public_slice"))]
const APP_DIR: &str = "project-ricochet-act1";
#[cfg(not(all(target_os = "windows", feature = "public_slice")))]
const APP_DIR: &str = "project-ricochet";

fn default_ambience_volume() -> f32 {
    0.55
}

fn default_music_volume() -> f32 {
    0.65
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphicsQuality {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl GraphicsQuality {
    #[allow(dead_code)]
    pub fn shadow_map_size(self) -> usize {
        match self {
            Self::Low => 1024,
            Self::Medium => 1024,
            Self::High => 2048,
            Self::Ultra => 2048,
        }
    }

    pub fn bloom_intensity(self) -> f32 {
        match self {
            Self::Low => 0.08,
            Self::Medium => 0.14,
            Self::High => 0.17,
            Self::Ultra => 0.21,
        }
    }

    pub fn max_decals(self) -> usize {
        match self {
            Self::Low => 24,
            Self::Medium => 48,
            Self::High => 64,
            Self::Ultra => 96,
        }
    }

    pub fn max_ambient_motes(self) -> usize {
        match self {
            Self::Low => 0,
            Self::Medium => 28,
            Self::High => 44,
            Self::Ultra => 68,
        }
    }

    pub fn max_combat_lights(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 4,
            Self::High => 6,
            Self::Ultra => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Ultra => "ULTRA",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub fn distant_anim_throttle_m(self) -> f32 {
        match self {
            Self::Low => 28.0,
            Self::Medium => 38.0,
            Self::High => 48.0,
            Self::Ultra => 65.0,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_render_scale() -> u8 {
    100
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShadowQuality {
    Off,
    Low,
    Medium,
    #[default]
    High,
}

impl ShadowQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Low => "LOW (512)",
            Self::Medium => "MEDIUM (1024)",
            Self::High => "HIGH (2048)",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Off => Self::Low,
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Off,
        }
    }

    pub fn map_size(self) -> usize {
        match self {
            Self::Off | Self::Low => 512,
            Self::Medium => 1024,
            Self::High => 2048,
        }
    }

    pub fn cascade_config(self) -> (usize, f32, f32) {
        match self {
            Self::Off | Self::Low => (1, 14.0, 42.0),
            Self::Medium => (2, 16.0, 64.0),
            Self::High => (3, 18.0, 85.0),
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AntiAliasingMode {
    #[default]
    Off,
    Fxaa,
}

impl AntiAliasingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Fxaa => "FXAA",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Off => Self::Fxaa,
            Self::Fxaa => Self::Off,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticleDensity {
    Low,
    Medium,
    #[default]
    High,
}

impl ParticleDensity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW (35%)",
            Self::Medium => "MEDIUM (65%)",
            Self::High => "HIGH (100%)",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn scale(self) -> f32 {
        match self {
            Self::Low => 0.35,
            Self::Medium => 0.65,
            Self::High => 1.0,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LightingQuality {
    Low,
    Medium,
    #[default]
    High,
}

impl LightingQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn max_combat_lights(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 4,
            Self::High => 6,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureQuality {
    Low,
    Medium,
    #[default]
    High,
}

impl TextureQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW (1x)",
            Self::Medium => "MEDIUM (4x)",
            Self::High => "HIGH (8x)",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn anisotropy(self) -> u16 {
        match self {
            Self::Low => 1,
            Self::Medium => 4,
            Self::High => 8,
        }
    }
}

#[derive(Resource, Reflect, Serialize, Deserialize, Clone, Debug)]
#[reflect(Resource)]
pub struct UserSettings {
    pub mouse_sensitivity: f32,
    pub base_fov_deg: f32,
    pub master_volume: f32,
    pub sfx_volume: f32,
    #[serde(default = "default_ambience_volume")]
    pub ambience_volume: f32,
    #[serde(default = "default_music_volume")]
    pub music_volume: f32,
    pub borderless_fullscreen: bool,
    pub vsync: bool,
    #[serde(default)]
    pub graphics_quality: GraphicsQuality,
    #[serde(default)]
    pub shadow_quality: ShadowQuality,
    #[serde(default = "default_true")]
    pub bloom_enabled: bool,
    #[serde(default = "default_true")]
    pub atmospheric_fog: bool,
    #[serde(default)]
    pub anti_aliasing: AntiAliasingMode,
    #[serde(default)]
    pub particle_density: ParticleDensity,
    #[serde(default)]
    pub lighting_quality: LightingQuality,
    #[serde(default)]
    pub texture_quality: TextureQuality,
    #[serde(default = "default_render_scale")]
    pub render_scale_pct: u8,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.0022,
            base_fov_deg: 102.0,
            master_volume: 0.85,
            sfx_volume: 0.90,
            ambience_volume: 0.55,
            music_volume: 0.65,
            borderless_fullscreen: false,
            vsync: true,
            graphics_quality: GraphicsQuality::High,
            shadow_quality: ShadowQuality::High,
            bloom_enabled: true,
            atmospheric_fog: true,
            anti_aliasing: AntiAliasingMode::Off,
            particle_density: ParticleDensity::High,
            lighting_quality: LightingQuality::High,
            texture_quality: TextureQuality::High,
            render_scale_pct: 100,
        }
    }
}

impl UserSettings {
    pub fn apply_quality_preset(&mut self, preset: GraphicsQuality) {
        self.graphics_quality = preset;
        match preset {
            GraphicsQuality::Low => {
                self.shadow_quality = ShadowQuality::Low;
                self.bloom_enabled = false;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Off;
                self.particle_density = ParticleDensity::Low;
                self.lighting_quality = LightingQuality::Low;
                self.texture_quality = TextureQuality::Low;
            }
            GraphicsQuality::Medium => {
                self.shadow_quality = ShadowQuality::Medium;
                self.bloom_enabled = true;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Off;
                self.particle_density = ParticleDensity::Medium;
                self.lighting_quality = LightingQuality::Medium;
                self.texture_quality = TextureQuality::Medium;
            }
            GraphicsQuality::High => {
                self.shadow_quality = ShadowQuality::High;
                self.bloom_enabled = true;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Off;
                self.particle_density = ParticleDensity::High;
                self.lighting_quality = LightingQuality::High;
                self.texture_quality = TextureQuality::High;
            }
            GraphicsQuality::Ultra => {
                self.shadow_quality = ShadowQuality::High;
                self.bloom_enabled = true;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Fxaa;
                self.particle_density = ParticleDensity::High;
                self.lighting_quality = LightingQuality::High;
                self.texture_quality = TextureQuality::High;
            }
        }
    }

    pub fn effective_max_decals(&self) -> usize {
        ((self.graphics_quality.max_decals() as f32) * self.particle_density.scale()).round()
            as usize
    }

    pub fn effective_max_ambient_motes(&self) -> usize {
        ((self.graphics_quality.max_ambient_motes() as f32) * self.particle_density.scale()).round()
            as usize
    }

    pub fn effective_max_combat_lights(&self) -> usize {
        self.graphics_quality
            .max_combat_lights()
            .min(self.lighting_quality.max_combat_lights())
            .max(1)
    }

    pub fn effective_max_vfx_particles(&self) -> usize {
        ((crate::vfx::MAX_VFX_PARTICLES as f32) * self.particle_density.scale())
            .round()
            .max(32.0) as usize
    }

    pub fn cycle_render_scale(&mut self) {
        self.render_scale_pct = match self.render_scale_pct {
            100 => 85,
            85 => 75,
            75 => 67,
            67 => 50,
            _ => 100,
        };
    }

    pub fn clamp_valid(&mut self) {
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(0.0005, 0.0080);
        self.base_fov_deg = self.base_fov_deg.clamp(85.0, 120.0);
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.sfx_volume = self.sfx_volume.clamp(0.0, 1.0);
        self.ambience_volume = self.ambience_volume.clamp(0.0, 1.0);
        self.music_volume = self.music_volume.clamp(0.0, 1.0);
        if !matches!(self.render_scale_pct, 50 | 67 | 75 | 85 | 100) {
            self.render_scale_pct = 100;
        }
    }

    pub fn effective_sfx_volume(&self) -> f32 {
        (self.master_volume * self.sfx_volume).clamp(0.0, 1.0)
    }

    pub fn effective_ambience_volume(&self) -> f32 {
        (self.master_volume * self.ambience_volume * 0.22).clamp(0.0, 0.35)
    }

    pub fn effective_music_volume(&self) -> f32 {
        (self.master_volume * self.music_volume * 0.72).clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// 14 PERMANENT ARMORY META-UPGRADES (12–18h PROGRESSION CURVE)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaUpgradeId {
    MaxHp = 0,
    StartingReroll = 1,
    CoreGain = 2,
    GloryWindow = 3,
    StartingBanishes = 4,
    ExtraDraftSlot = 5,
    ForgeDiscount = 6,
    EliteCoreBounty = 7,
    ComboDecaySlow = 8,
    SecondWind = 9,
    HazardMastery = 10,
    OverdriveEfficiency = 11,
    RelicAttunement = 12,
    PinEscapeBoost = 13,
}

impl MetaUpgradeId {
    pub const COUNT: usize = 14;
    pub const ALL: [MetaUpgradeId; 14] = [
        MetaUpgradeId::MaxHp,
        MetaUpgradeId::StartingReroll,
        MetaUpgradeId::CoreGain,
        MetaUpgradeId::GloryWindow,
        MetaUpgradeId::StartingBanishes,
        MetaUpgradeId::ExtraDraftSlot,
        MetaUpgradeId::ForgeDiscount,
        MetaUpgradeId::EliteCoreBounty,
        MetaUpgradeId::ComboDecaySlow,
        MetaUpgradeId::SecondWind,
        MetaUpgradeId::HazardMastery,
        MetaUpgradeId::OverdriveEfficiency,
        MetaUpgradeId::RelicAttunement,
        MetaUpgradeId::PinEscapeBoost,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::MaxHp => "REINFORCED CHASSIS",
            Self::StartingReroll => "TACTICAL REROLLS",
            Self::CoreGain => "CORE HARVESTER",
            Self::GloryWindow => "EXECUTION SENSOR",
            Self::StartingBanishes => "PROTOCOL BANISH",
            Self::ExtraDraftSlot => "EXPANDED DRAFT MATRIX",
            Self::ForgeDiscount => "FORGE SALVAGE REBATE",
            Self::EliteCoreBounty => "ELITE CORE BOUNTY",
            Self::ComboDecaySlow => "MOMENTUM CAPACITOR",
            Self::SecondWind => "SECOND WIND PROTOCOL",
            Self::HazardMastery => "HAZARD MASTERY",
            Self::OverdriveEfficiency => "OVERDRIVE CAPACITORS",
            Self::RelicAttunement => "RELIC ATTUNEMENT",
            Self::PinEscapeBoost => "HYDRAULIC ESCAPE",
        }
    }

    pub fn bonus_desc(self) -> &'static str {
        match self {
            Self::MaxHp => "+4/4/3/3/2 Max HP (up to +16 HP, diminishing)",
            Self::StartingReroll => "+1 Draft Reroll per rank (base 1 -> 4 max)",
            Self::CoreGain => "+10% Kinetic Core payout per rank",
            Self::GloryWindow => "+0.20s -> +0.64s Glory-Ready window (diminishing)",
            Self::StartingBanishes => "+1 Banish charge per rank (base 1 -> 4 max)",
            Self::ExtraDraftSlot => "+1 Card choice in every Upgrade Draft (3 -> 4)",
            Self::ForgeDiscount => "-6/5/5/4% Mid-Run Forge prices (up to -20%)",
            Self::EliteCoreBounty => "+5 Kinetic Cores per Elite slain per rank",
            Self::ComboDecaySlow => "-6/5/5/4% Chain/Style decay (up to -20%)",
            Self::SecondWind => "1x Lethal Save per run: 20% HP + 15 Armor + pulse",
            Self::HazardMastery => "+7/6/5/4% Bumper & Hazard force (up to +22%)",
            Self::OverdriveEfficiency => "-1 Kill needed for Overdrive (10 -> 8)",
            Self::RelicAttunement => "+5/4/3/3% Relic & Synergy scaling (up to +15%)",
            Self::PinEscapeBoost => "+10/8/7% Pin-Down struggle mash (up to +25%)",
        }
    }

    pub fn max_rank(self) -> u8 {
        let meta = crate::balance::PermanentMetaBalance::default();
        match self {
            Self::MaxHp => 5,
            Self::StartingReroll => meta.max_reroll_ranks,
            Self::CoreGain => 5,
            Self::GloryWindow => 4,
            Self::StartingBanishes => meta.max_banish_ranks,
            Self::ExtraDraftSlot => 1,
            Self::ForgeDiscount => 4,
            Self::EliteCoreBounty => 5,
            Self::ComboDecaySlow => 4,
            Self::SecondWind => 1,
            Self::HazardMastery => 4,
            Self::OverdriveEfficiency => 2,
            Self::RelicAttunement => 4,
            Self::PinEscapeBoost => 3,
        }
    }

    /// Legacy v1 cost curve preserved solely for fair Kinetic Core refunds during save migration.
    pub fn legacy_v1_cost_for_rank(self, rank_index: u8) -> u64 {
        let r = rank_index as u64;
        match self {
            Self::MaxHp => 110 + r * 140 + r * r * 55,
            Self::StartingReroll => 160 + r * 180 + r * r * 70,
            Self::CoreGain => 150 + r * 170 + r * r * 65,
            Self::GloryWindow => 130 + r * 150 + r * r * 60,
            Self::StartingBanishes => 140 + r * 165 + r * r * 60,
            Self::ExtraDraftSlot => 2200,
            Self::ForgeDiscount => 180 + r * 190 + r * r * 75,
            Self::EliteCoreBounty => 170 + r * 175 + r * r * 70,
            Self::ComboDecaySlow => 160 + r * 180 + r * r * 65,
            Self::SecondWind => 1900,
            Self::HazardMastery => 145 + r * 165 + r * r * 60,
            Self::OverdriveEfficiency => 850 + r * 1150,
            Self::RelicAttunement => 220 + r * 230 + r * r * 95,
            Self::PinEscapeBoost => 150 + r * 195 + r * r * 80,
        }
    }

    /// Rebalanced exponential-linear cost curves for long-term build-option progression.
    pub fn cost_for_rank(self, current_rank: u8) -> u64 {
        self.legacy_v1_cost_for_rank(current_rank)
    }
}

// ---------------------------------------------------------------------------
// 40 CODEX MILESTONES / ACHIEVEMENT UNLOCK WALL
// ---------------------------------------------------------------------------

#[derive(Reflect, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodexMilestoneId {
    // Combat & Kill milestones
    FirstShatters = 0,
    CenturySlayer = 1,
    FoundryReaper = 2,
    DominoChain6 = 3,
    DominoChain12 = 4,
    StyleRankA = 5,
    StyleRankS = 6,
    StyleRankRicochet = 7,
    // Parry & Execution milestones
    ParryApprentice = 8,
    ParryVirtuoso = 9,
    ParryLegend = 10,
    Executioner10 = 11,
    Executioner35 = 12,
    PinBreakSurvivor = 13,
    PinBreakMaster = 14,
    // Enemy & Elite milestones
    EliteHunter = 15,
    EliteBane = 16,
    SplitterShatterer = 17,
    PhaserHunter = 18,
    // Act & Boss milestones (unlock Gauntlet Mods + top Relics!)
    WardenSlayer = 19,
    CryoArchonBreaker = 20,
    ApexColossusBane = 21,
    BossHunter5 = 22,
    BossHunter15 = 23,
    // Economy & Forge milestones
    ScrapCollector = 24,
    ScrapMagnate = 25,
    ForgeApprentice = 26,
    ForgeMaster = 27,
    ArmoryInvestor = 28,
    // Overclock Ladder milestones
    OverclockTier1 = 29,
    OverclockTier3 = 30,
    OverclockTier5 = 31,
    OverclockTier8 = 32,
    OverclockTier10 = 33,
    // Challenge & Roster milestones
    ChallengeInitiate = 34,
    ChallengeVeteran = 35,
    ChallengeConqueror = 36,
    FullRosterUnlock = 37,
    HighScore50k = 38,
    HighScore200k = 39,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodexCategory {
    Upgrades,
    Relics,
    ModsAndMutators,
    Mastery,
}

impl CodexMilestoneId {
    pub const COUNT: usize = 40;
    pub const ALL: [CodexMilestoneId; 40] = [
        Self::FirstShatters,
        Self::CenturySlayer,
        Self::FoundryReaper,
        Self::DominoChain6,
        Self::DominoChain12,
        Self::StyleRankA,
        Self::StyleRankS,
        Self::StyleRankRicochet,
        Self::ParryApprentice,
        Self::ParryVirtuoso,
        Self::ParryLegend,
        Self::Executioner10,
        Self::Executioner35,
        Self::PinBreakSurvivor,
        Self::PinBreakMaster,
        Self::EliteHunter,
        Self::EliteBane,
        Self::SplitterShatterer,
        Self::PhaserHunter,
        Self::WardenSlayer,
        Self::CryoArchonBreaker,
        Self::ApexColossusBane,
        Self::BossHunter5,
        Self::BossHunter15,
        Self::ScrapCollector,
        Self::ScrapMagnate,
        Self::ForgeApprentice,
        Self::ForgeMaster,
        Self::ArmoryInvestor,
        Self::OverclockTier1,
        Self::OverclockTier3,
        Self::OverclockTier5,
        Self::OverclockTier8,
        Self::OverclockTier10,
        Self::ChallengeInitiate,
        Self::ChallengeVeteran,
        Self::ChallengeConqueror,
        Self::FullRosterUnlock,
        Self::HighScore50k,
        Self::HighScore200k,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::FirstShatters => "FIRST SHATTERS",
            Self::CenturySlayer => "CENTURY SLAYER",
            Self::FoundryReaper => "FOUNDRY REAPER",
            Self::DominoChain6 => "DOMINO MAESTRO",
            Self::DominoChain12 => "APOCALYPSE CHAIN",
            Self::StyleRankA => "APEX VELOCITY",
            Self::StyleRankS => "SHATTERSTORM",
            Self::StyleRankRicochet => "RICOCHET GOD",
            Self::ParryApprentice => "IRON PARRY",
            Self::ParryVirtuoso => "COUNTER VIRTUOSO",
            Self::ParryLegend => "AEGIS LEGEND",
            Self::Executioner10 => "EXECUTIONER",
            Self::Executioner35 => "FOUNDRY BUTCHER",
            Self::PinBreakSurvivor => "PIN-BREAK SURVIVOR",
            Self::PinBreakMaster => "HYDRAULIC BREAKER",
            Self::EliteHunter => "ELITE HUNTER",
            Self::EliteBane => "ELITE BANE",
            Self::SplitterShatterer => "SPLITTER SHATTERER",
            Self::PhaserHunter => "BLINK HUNTER",
            Self::WardenSlayer => "WARDEN SLAYER",
            Self::CryoArchonBreaker => "ARCHON BREAKER",
            Self::ApexColossusBane => "DREADNOUGHT BANE",
            Self::BossHunter5 => "TITAN HUNTER",
            Self::BossHunter15 => "BOSS ANNIHILATOR",
            Self::ScrapCollector => "SCRAP SCAVENGER",
            Self::ScrapMagnate => "SCRAP BARON",
            Self::ForgeApprentice => "FORGE ARTISAN",
            Self::ForgeMaster => "MASTER SMITH",
            Self::ArmoryInvestor => "ARMORY ARCHITECT",
            Self::OverclockTier1 => "OVERCLOCK INITIATE",
            Self::OverclockTier3 => "OVERCLOCK SURGE",
            Self::OverclockTier5 => "TWIN TITAN CLEAR",
            Self::OverclockTier8 => "OVERLOAD VETERAN",
            Self::OverclockTier10 => "APEX OVERCLOCK",
            Self::ChallengeInitiate => "TRIAL INITIATE",
            Self::ChallengeVeteran => "TRIAL VETERAN",
            Self::ChallengeConqueror => "TRIAL CONQUEROR",
            Self::FullRosterUnlock => "FULL SQUADRON",
            Self::HighScore50k => "BALLISTIC SCORE",
            Self::HighScore200k => "SUPERSONIC SCORE",
        }
    }

    pub fn condition_desc(self) -> &'static str {
        match self {
            Self::FirstShatters => "Shatter 25 enemies total",
            Self::CenturySlayer => "Shatter 150 enemies total",
            Self::FoundryReaper => "Shatter 600 enemies total",
            Self::DominoChain6 => "Reach a x6 Domino Chain in a run",
            Self::DominoChain12 => "Reach a x12 Domino Chain in a run",
            Self::StyleRankA => "Reach Style Rank A in combat",
            Self::StyleRankS => "Reach Style Rank S in combat",
            Self::StyleRankRicochet => "Reach Style Rank RICOCHET",
            Self::ParryApprentice => "Land 5 Parries total",
            Self::ParryVirtuoso => "Land 20 Parries total",
            Self::ParryLegend => "Land 50 Parries total",
            Self::Executioner10 => "Perform 10 Glory Kills total",
            Self::Executioner35 => "Perform 35 Glory Kills total",
            Self::PinBreakSurvivor => "Break free from 3 Pin-Downs",
            Self::PinBreakMaster => "Break free from 10 Pin-Downs",
            Self::EliteHunter => "Slay 10 Elite enemies total",
            Self::EliteBane => "Slay 40 Elite enemies total",
            Self::SplitterShatterer => "Slay 12 Splitters total",
            Self::PhaserHunter => "Slay 12 Phasers total",
            Self::WardenSlayer => "Clear Act I (Defeat Iron Warden)",
            Self::CryoArchonBreaker => "Clear Act II (Defeat Cryo Archon)",
            Self::ApexColossusBane => "Clear Act III (Defeat Apex Dreadnought)",
            Self::BossHunter5 => "Defeat 5 Bosses total",
            Self::BossHunter15 => "Defeat 15 Bosses total",
            Self::ScrapCollector => "Collect 80 Scrap Cells total",
            Self::ScrapMagnate => "Collect 350 Scrap Cells total",
            Self::ForgeApprentice => "Use the Mid-Run Forge 3 times",
            Self::ForgeMaster => "Use the Mid-Run Forge 12 times",
            Self::ArmoryInvestor => "Purchase 10 Armory Meta-Ranks",
            Self::OverclockTier1 => "Clear a run on Overclock Tier 1+",
            Self::OverclockTier3 => "Clear a run on Overclock Tier 3+",
            Self::OverclockTier5 => "Clear a run on Overclock Tier 5+",
            Self::OverclockTier8 => "Clear a run on Overclock Tier 8+",
            Self::OverclockTier10 => "Clear a run on Overclock Tier 10",
            Self::ChallengeInitiate => "Complete 1 Challenge Run",
            Self::ChallengeVeteran => "Complete 4 Challenge Runs",
            Self::ChallengeConqueror => "Complete all Challenge Runs",
            Self::FullRosterUnlock => "Unlock all 6 Operative Rigs",
            Self::HighScore50k => "Score 50,000+ in a single run",
            Self::HighScore200k => "Score 200,000+ in a single run",
        }
    }

    pub fn reward_label(self) -> &'static str {
        match self {
            Self::FirstShatters => "AUGMENT: Ricochet Accelerator",
            Self::CenturySlayer => "AUGMENT: Seismic Tremor",
            Self::FoundryReaper => "SYNERGY: Hyper Ricochet",
            Self::DominoChain6 => "AUGMENT: Crater Quake",
            Self::DominoChain12 => "SYNERGY: Tectonic Cataclysm",
            Self::StyleRankA => "AUGMENT: Slipstream Boost",
            Self::StyleRankS => "SYNERGY: Phantom Velocity",
            Self::StyleRankRicochet => "RELIC: Berserker Engine",
            Self::ParryApprentice => "AUGMENT: Aegis Counter",
            Self::ParryVirtuoso => "AUGMENT: Mirror Plating",
            Self::ParryLegend => "SYNERGY: Aegis Tempest",
            Self::Executioner10 => "AUGMENT: Executioner Rush",
            Self::Executioner35 => "SYNERGY: Blood Engine",
            Self::PinBreakSurvivor => "AUGMENT: Kinetic Charge",
            Self::PinBreakMaster => "RELIC: Titan Shackles",
            Self::EliteHunter => "AUGMENT: Sanguine Burst",
            Self::EliteBane => "RELIC: Overclocked Core",
            Self::SplitterShatterer => "AUGMENT: Vortex Pull",
            Self::PhaserHunter => "SYNERGY: Event Horizon",
            Self::WardenSlayer => "MOD: Pilebunker Lances",
            Self::CryoArchonBreaker => "MOD: Gravity Palms",
            Self::ApexColossusBane => "MOD: Arc Knuckles",
            Self::BossHunter5 => "MUTATOR: Twin Wardens",
            Self::BossHunter15 => "RELIC: Shatter Curse",
            Self::ScrapCollector => "AUGMENT: Merciless Harvest",
            Self::ScrapMagnate => "SYNERGY: Reaper Harvest",
            Self::ForgeApprentice => "AUGMENT: Magnetic Tether",
            Self::ForgeMaster => "SYNERGY: Orbital Hook",
            Self::ArmoryInvestor => "AUGMENT: Skyhook Momentum",
            Self::OverclockTier1 => "AUGMENT: Riposte Overcharge",
            Self::OverclockTier3 => "AUGMENT: Deflector Field",
            Self::OverclockTier5 => "SYNERGY: Reflector Nova",
            Self::OverclockTier8 => "RELIC: Gravity Inverter",
            Self::OverclockTier10 => "RELIC: Blood Contract + APEX BADGE",
            Self::ChallengeInitiate => "MUTATOR: Volatile Swarm",
            Self::ChallengeVeteran => "BONUS: +400 Kinetic Cores",
            Self::ChallengeConqueror => "TITLE: GRANDMASTER CHALLENGER",
            Self::FullRosterUnlock => "BONUS: +600 Kinetic Cores",
            Self::HighScore50k => "MUTATOR: Blood Oath",
            Self::HighScore200k => "BONUS: +500 Kinetic Cores",
        }
    }

    pub fn category(self) -> CodexCategory {
        match self {
            Self::FirstShatters
            | Self::CenturySlayer
            | Self::FoundryReaper
            | Self::DominoChain6
            | Self::DominoChain12
            | Self::StyleRankA
            | Self::StyleRankS
            | Self::ParryApprentice
            | Self::ParryVirtuoso
            | Self::ParryLegend
            | Self::Executioner10
            | Self::Executioner35
            | Self::PinBreakSurvivor
            | Self::EliteHunter
            | Self::SplitterShatterer
            | Self::PhaserHunter
            | Self::ScrapCollector
            | Self::ScrapMagnate
            | Self::ForgeApprentice
            | Self::ForgeMaster
            | Self::ArmoryInvestor
            | Self::OverclockTier1
            | Self::OverclockTier3
            | Self::OverclockTier5 => CodexCategory::Upgrades,

            Self::StyleRankRicochet
            | Self::PinBreakMaster
            | Self::EliteBane
            | Self::BossHunter15
            | Self::OverclockTier8
            | Self::OverclockTier10 => CodexCategory::Relics,

            Self::WardenSlayer
            | Self::CryoArchonBreaker
            | Self::ApexColossusBane
            | Self::BossHunter5
            | Self::ChallengeInitiate
            | Self::HighScore50k => CodexCategory::ModsAndMutators,

            Self::ChallengeVeteran
            | Self::ChallengeConqueror
            | Self::FullRosterUnlock
            | Self::HighScore200k => CodexCategory::Mastery,
        }
    }

    pub fn core_bonus(self) -> u64 {
        match self {
            Self::ChallengeVeteran => 400,
            Self::FullRosterUnlock => 600,
            Self::HighScore200k => 500,
            Self::OverclockTier10 => 500,
            Self::ChallengeConqueror => 800,
            _ => 45,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug)]
pub struct CharacterRecord {
    pub best_score: u64,
    pub highest_wave: u32,
    /// Highest Overclock tier cleared with this character (-1 = none, 0..=10 = OC tier).
    #[serde(default = "default_neg_one")]
    pub highest_overclock_cleared: i8,
}

fn default_neg_one() -> i8 {
    -1
}

#[derive(Resource, Reflect, Serialize, Deserialize, Clone, Debug)]
#[reflect(Resource)]
pub struct PlayerRecords {
    pub best_score: u64,
    pub max_chain: u32,
    pub best_time_secs: f32,
    pub total_kills: u64,
    pub runs_completed: u32,
    #[serde(default)]
    pub best_style_rank: u8,
    #[serde(default)]
    pub kinetic_cores: u64,
    #[serde(default)]
    pub unlocked_characters: Vec<CharacterId>,
    // Legacy meta fields kept for backward-compatible JSON migration
    #[serde(default)]
    pub meta_max_hp: u8,
    #[serde(default)]
    pub meta_starting_rerolls: u8,
    #[serde(default)]
    pub meta_core_gain: u8,
    #[serde(default)]
    pub meta_glory_window: u8,
    /// Full 14-node Armory ranks (indexed by `MetaUpgradeId as usize`).
    #[serde(default)]
    pub meta_ranks: Vec<u8>,
    #[serde(default)]
    pub bosses_defeated: u32,
    /// Per-character records (length 6, indexed by `CharacterId as usize`).
    #[serde(default)]
    pub char_records: Vec<CharacterRecord>,
    /// Highest Overclock Tier unlocked (0..=10). Clearing Tier N unlocks N+1.
    #[serde(default)]
    pub highest_overclock_unlocked: u8,
    /// Lifetime stats for Codex milestone tracking
    #[serde(default)]
    pub total_parries: u64,
    #[serde(default)]
    pub total_glory_kills: u64,
    #[serde(default)]
    pub total_pin_breaks: u64,
    #[serde(default)]
    pub total_elites_slain: u64,
    #[serde(default)]
    pub total_splitters_slain: u64,
    #[serde(default)]
    pub total_phasers_slain: u64,
    #[serde(default)]
    pub total_scrap_collected: u64,
    #[serde(default)]
    pub total_forge_uses: u64,
    #[serde(default)]
    pub act1_clears: u32,
    #[serde(default)]
    pub act2_clears: u32,
    #[serde(default)]
    pub act3_clears: u32,
    #[serde(default)]
    pub unlocked_milestones: Vec<CodexMilestoneId>,
    #[serde(default)]
    pub completed_challenges: Vec<ChallengeId>,
    /// Balance & progression schema version for non-destructive save migration and refunds.
    #[serde(default)]
    pub balance_schema_version: u32,
    /// Total Kinetic Cores fairly refunded during the most recent balance schema migration.
    #[serde(default)]
    pub last_migration_refund: u64,
}

impl Default for PlayerRecords {
    fn default() -> Self {
        let mut r = Self {
            best_score: 0,
            max_chain: 0,
            best_time_secs: 0.0,
            total_kills: 0,
            runs_completed: 0,
            best_style_rank: 0,
            kinetic_cores: 0,
            unlocked_characters: Vec::new(),
            meta_max_hp: 0,
            meta_starting_rerolls: 0,
            meta_core_gain: 0,
            meta_glory_window: 0,
            meta_ranks: vec![0; MetaUpgradeId::COUNT],
            bosses_defeated: 0,
            char_records: vec![
                CharacterRecord {
                    best_score: 0,
                    highest_wave: 0,
                    highest_overclock_cleared: -1,
                };
                CharacterId::ALL.len()
            ],
            highest_overclock_unlocked: 0,
            total_parries: 0,
            total_glory_kills: 0,
            total_pin_breaks: 0,
            total_elites_slain: 0,
            total_splitters_slain: 0,
            total_phasers_slain: 0,
            total_scrap_collected: 0,
            total_forge_uses: 0,
            act1_clears: 0,
            act2_clears: 0,
            act3_clears: 0,
            unlocked_milestones: Vec::new(),
            completed_challenges: Vec::new(),
            balance_schema_version: crate::balance::BALANCE_SCHEMA_VERSION,
            last_migration_refund: 0,
        };
        r.normalize();
        r
    }
}

impl PlayerRecords {
    /// Normalizes legacy fields, enforces updated meta-rank caps, and performs a fair Kinetic Core
    /// refund for any excess ranks purchased under older save schemas without erasing progression.
    pub fn normalize(&mut self) {
        if self.meta_ranks.len() < MetaUpgradeId::COUNT {
            self.meta_ranks.resize(MetaUpgradeId::COUNT, 0);
        }
        // Migrate legacy 4 fields if newer vector slots are 0
        self.meta_ranks[0] = self.meta_ranks[0].max(self.meta_max_hp);
        self.meta_ranks[1] = self.meta_ranks[1].max(self.meta_starting_rerolls);
        self.meta_ranks[2] = self.meta_ranks[2].max(self.meta_core_gain);
        self.meta_ranks[3] = self.meta_ranks[3].max(self.meta_glory_window);

        if self.balance_schema_version < crate::balance::BALANCE_SCHEMA_VERSION {
            let mut refunded: u64 = 0;
            for id in MetaUpgradeId::ALL {
                let idx = id as usize;
                let max_r = id.max_rank();
                if self.meta_ranks[idx] > max_r {
                    for r in max_r..self.meta_ranks[idx] {
                        refunded = refunded.saturating_add(id.legacy_v1_cost_for_rank(r));
                    }
                    self.meta_ranks[idx] = max_r;
                }
            }
            if refunded > 0 {
                self.kinetic_cores = self.kinetic_cores.saturating_add(refunded);
                self.last_migration_refund = refunded;
            }
            self.balance_schema_version = crate::balance::BALANCE_SCHEMA_VERSION;
        } else {
            for id in MetaUpgradeId::ALL {
                let idx = id as usize;
                self.meta_ranks[idx] = self.meta_ranks[idx].min(id.max_rank());
            }
        }

        // Keep legacy mirrored fields synchronized
        self.meta_max_hp = self.meta_ranks[0];
        self.meta_starting_rerolls = self.meta_ranks[1];
        self.meta_core_gain = self.meta_ranks[2];
        self.meta_glory_window = self.meta_ranks[3];

        if self.char_records.len() < CharacterId::ALL.len() {
            self.char_records.resize(
                CharacterId::ALL.len(),
                CharacterRecord {
                    best_score: 0,
                    highest_wave: 0,
                    highest_overclock_cleared: -1,
                },
            );
        }
        self.highest_overclock_unlocked = self.highest_overclock_unlocked.min(MAX_OVERCLOCK_TIER);
    }

    pub fn character_record(&self, ch: CharacterId) -> CharacterRecord {
        self.char_records
            .get(ch as usize)
            .copied()
            .unwrap_or(CharacterRecord {
                best_score: 0,
                highest_wave: 0,
                highest_overclock_cleared: -1,
            })
    }

    #[cfg(feature = "dev")]
    pub fn character_record_mut(&mut self, ch: CharacterId) -> &mut CharacterRecord {
        self.normalize();
        &mut self.char_records[ch as usize]
    }

    pub fn unlocked_milestone_count(&self) -> usize {
        self.unlocked_milestones.len()
    }

    pub fn completed_challenge_count(&self) -> usize {
        ChallengeId::ALL
            .iter()
            .filter(|ch| self.is_challenge_completed(**ch))
            .count()
    }

    #[cfg(feature = "dev")]
    pub fn mark_challenge_completed(&mut self, c: ChallengeId) {
        if !self.completed_challenges.contains(&c) {
            self.completed_challenges.push(c);
        }
    }

    pub fn is_gauntlet_mod_unlocked(&self, m: GauntletModId) -> bool {
        self.is_mod_unlocked(m)
    }

    pub fn is_character_unlocked(&self, ch: CharacterId) -> bool {
        ch == CharacterId::Vanguard || self.unlocked_characters.contains(&ch)
    }

    pub fn unlock_character(&mut self, ch: CharacterId) -> bool {
        if self.is_character_unlocked(ch) {
            return false;
        }
        let cost = ch.unlock_cost();
        if self.kinetic_cores < cost {
            return false;
        }
        self.kinetic_cores -= cost;
        self.unlocked_characters.push(ch);
        self.evaluate_milestones(None);
        save_records(self);
        true
    }

    pub fn is_milestone_unlocked(&self, id: CodexMilestoneId) -> bool {
        self.unlocked_milestones.contains(&id)
    }

    pub fn is_mod_unlocked(&self, m: GauntletModId) -> bool {
        match m {
            GauntletModId::Standard => true,
            GauntletModId::PilebunkerLances => {
                self.is_milestone_unlocked(CodexMilestoneId::WardenSlayer)
            }
            GauntletModId::GravityPalms => {
                self.is_milestone_unlocked(CodexMilestoneId::CryoArchonBreaker)
            }
            GauntletModId::ArcKnuckles => {
                self.is_milestone_unlocked(CodexMilestoneId::ApexColossusBane)
            }
        }
    }

    pub fn is_mutator_unlocked(&self, m: MutatorKind) -> bool {
        match m {
            MutatorKind::PermanentLowG => true,
            MutatorKind::GloryKillsOnlyHealing => {
                self.is_milestone_unlocked(CodexMilestoneId::HighScore50k)
            }
            MutatorKind::VolatileSwarm => {
                self.is_milestone_unlocked(CodexMilestoneId::ChallengeInitiate)
            }
            MutatorKind::DoubleBosses => self.is_milestone_unlocked(CodexMilestoneId::BossHunter5),
        }
    }

    pub fn is_challenge_completed(&self, c: ChallengeId) -> bool {
        self.completed_challenges.contains(&c)
    }

    pub fn meta_rank(&self, id: MetaUpgradeId) -> u8 {
        self.meta_ranks.get(id as usize).copied().unwrap_or(0)
    }

    pub fn total_meta_ranks(&self) -> u32 {
        self.meta_ranks.iter().map(|&r| r as u32).sum()
    }

    pub fn buy_meta_upgrade(&mut self, id: MetaUpgradeId) -> bool {
        self.normalize();
        let rank = self.meta_rank(id);
        if rank >= id.max_rank() {
            return false;
        }
        let cost = id.cost_for_rank(rank);
        if self.kinetic_cores < cost {
            return false;
        }
        self.kinetic_cores -= cost;
        self.meta_ranks[id as usize] += 1;
        // Mirror legacy fields
        self.meta_max_hp = self.meta_ranks[0];
        self.meta_starting_rerolls = self.meta_ranks[1];
        self.meta_core_gain = self.meta_ranks[2];
        self.meta_glory_window = self.meta_ranks[3];
        self.evaluate_milestones(None);
        save_records(self);
        true
    }

    pub fn bonus_max_hp(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        crate::balance::sum_rank_table(&meta.max_hp_per_rank, self.meta_rank(MetaUpgradeId::MaxHp))
    }

    pub fn starting_rerolls(&self) -> u8 {
        let meta = crate::balance::PermanentMetaBalance::default();
        meta.base_rerolls
            .saturating_add(self.meta_rank(MetaUpgradeId::StartingReroll).min(meta.max_reroll_ranks))
    }

    pub fn starting_banishes(&self) -> u8 {
        let meta = crate::balance::PermanentMetaBalance::default();
        meta.base_banishes
            .saturating_add(self.meta_rank(MetaUpgradeId::StartingBanishes).min(meta.max_banish_ranks))
    }

    pub fn draft_card_slots(&self) -> usize {
        3 + self.meta_rank(MetaUpgradeId::ExtraDraftSlot).min(1) as usize
    }

    pub fn core_gain_mult(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        1.0 + self.meta_rank(MetaUpgradeId::CoreGain) as f32 * meta.core_gain_per_rank
    }

    pub fn bonus_glory_window_secs(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        crate::balance::sum_rank_table(
            &meta.glory_window_per_rank,
            self.meta_rank(MetaUpgradeId::GloryWindow),
        )
    }

    pub fn forge_cost_mult(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        let disc = crate::balance::sum_rank_table(
            &meta.forge_discount_per_rank,
            self.meta_rank(MetaUpgradeId::ForgeDiscount),
        );
        (1.0 - disc).clamp(0.75, 1.0)
    }

    pub fn elite_core_bounty(&self) -> u64 {
        self.meta_rank(MetaUpgradeId::EliteCoreBounty) as u64 * 5
    }

    pub fn combo_decay_slow_mult(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        let slow = crate::balance::sum_rank_table(
            &meta.combo_decay_slow_per_rank,
            self.meta_rank(MetaUpgradeId::ComboDecaySlow),
        );
        (1.0 - slow).clamp(0.75, 1.0)
    }

    pub fn has_second_wind(&self) -> bool {
        self.meta_rank(MetaUpgradeId::SecondWind) > 0
    }

    pub fn hazard_mastery_mult(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        1.0 + crate::balance::sum_rank_table(
            &meta.hazard_mastery_per_rank,
            self.meta_rank(MetaUpgradeId::HazardMastery),
        )
    }

    pub fn overdrive_kills_required(&self) -> u32 {
        let p = crate::balance::PlayerBalance::default();
        p.base_overdrive_kills
            .saturating_sub(self.meta_rank(MetaUpgradeId::OverdriveEfficiency) as u32)
            .max(p.min_overdrive_kills)
    }

    pub fn relic_attunement_mult(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        1.0 + crate::balance::sum_rank_table(
            &meta.relic_attunement_per_rank,
            self.meta_rank(MetaUpgradeId::RelicAttunement),
        )
    }

    pub fn pin_escape_boost_mult(&self) -> f32 {
        let meta = crate::balance::PermanentMetaBalance::default();
        1.0 + crate::balance::sum_rank_table(
            &meta.pin_escape_per_rank,
            self.meta_rank(MetaUpgradeId::PinEscapeBoost),
        )
    }

    /// Evaluates all 40 Codex milestones against current lifetime & run stats.
    /// Returns list of newly unlocked milestone titles.
    pub fn evaluate_milestones(&mut self, run_opt: Option<&RunStats>) -> Vec<String> {
        let mut newly = Vec::new();
        let all_chars_unlocked = CharacterId::ALL
            .iter()
            .all(|&c| self.is_character_unlocked(c));
        let highest_oc_cleared = self
            .char_records
            .iter()
            .map(|r| r.highest_overclock_cleared)
            .max()
            .unwrap_or(-1);
        let run_score = run_opt.map(|s| s.score).unwrap_or(0).max(self.best_score);

        for m in CodexMilestoneId::ALL {
            if self.unlocked_milestones.contains(&m) {
                continue;
            }
            let met = match m {
                CodexMilestoneId::FirstShatters => self.total_kills >= 25,
                CodexMilestoneId::CenturySlayer => self.total_kills >= 150,
                CodexMilestoneId::FoundryReaper => self.total_kills >= 600,
                CodexMilestoneId::DominoChain6 => self.max_chain >= 6,
                CodexMilestoneId::DominoChain12 => self.max_chain >= 12,
                CodexMilestoneId::StyleRankA => self.best_style_rank >= 3,
                CodexMilestoneId::StyleRankS => self.best_style_rank >= 4,
                CodexMilestoneId::StyleRankRicochet => self.best_style_rank >= 6,
                CodexMilestoneId::ParryApprentice => self.total_parries >= 5,
                CodexMilestoneId::ParryVirtuoso => self.total_parries >= 20,
                CodexMilestoneId::ParryLegend => self.total_parries >= 50,
                CodexMilestoneId::Executioner10 => self.total_glory_kills >= 10,
                CodexMilestoneId::Executioner35 => self.total_glory_kills >= 35,
                CodexMilestoneId::PinBreakSurvivor => self.total_pin_breaks >= 3,
                CodexMilestoneId::PinBreakMaster => self.total_pin_breaks >= 10,
                CodexMilestoneId::EliteHunter => self.total_elites_slain >= 10,
                CodexMilestoneId::EliteBane => self.total_elites_slain >= 40,
                CodexMilestoneId::SplitterShatterer => self.total_splitters_slain >= 12,
                CodexMilestoneId::PhaserHunter => self.total_phasers_slain >= 12,
                CodexMilestoneId::WardenSlayer => self.act1_clears >= 1,
                CodexMilestoneId::CryoArchonBreaker => self.act2_clears >= 1,
                CodexMilestoneId::ApexColossusBane => self.act3_clears >= 1,
                CodexMilestoneId::BossHunter5 => self.bosses_defeated >= 5,
                CodexMilestoneId::BossHunter15 => self.bosses_defeated >= 15,
                CodexMilestoneId::ScrapCollector => self.total_scrap_collected >= 80,
                CodexMilestoneId::ScrapMagnate => self.total_scrap_collected >= 350,
                CodexMilestoneId::ForgeApprentice => self.total_forge_uses >= 3,
                CodexMilestoneId::ForgeMaster => self.total_forge_uses >= 12,
                CodexMilestoneId::ArmoryInvestor => self.total_meta_ranks() >= 10,
                CodexMilestoneId::OverclockTier1 => highest_oc_cleared >= 1,
                CodexMilestoneId::OverclockTier3 => highest_oc_cleared >= 3,
                CodexMilestoneId::OverclockTier5 => highest_oc_cleared >= 5,
                CodexMilestoneId::OverclockTier8 => highest_oc_cleared >= 8,
                CodexMilestoneId::OverclockTier10 => highest_oc_cleared >= 10,
                CodexMilestoneId::ChallengeInitiate => !self.completed_challenges.is_empty(),
                CodexMilestoneId::ChallengeVeteran => self.completed_challenges.len() >= 4,
                CodexMilestoneId::ChallengeConqueror => {
                    self.completed_challenge_count() == ChallengeId::ALL.len()
                }
                CodexMilestoneId::FullRosterUnlock => all_chars_unlocked,
                CodexMilestoneId::HighScore50k => run_score >= 50_000,
                CodexMilestoneId::HighScore200k => run_score >= 200_000,
            };
            if met {
                self.unlocked_milestones.push(m);
                self.kinetic_cores = self.kinetic_cores.saturating_add(m.core_bonus());
                newly.push(format!("{} -> {}", m.title(), m.reward_label()));
            }
        }
        newly
    }
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let mut settings = load_settings();
        settings.clamp_valid();
        let records = load_records();

        app.register_type::<UserSettings>()
            .register_type::<ShadowQuality>()
            .register_type::<AntiAliasingMode>()
            .register_type::<ParticleDensity>()
            .register_type::<LightingQuality>()
            .register_type::<TextureQuality>()
            .register_type::<CharacterRecord>()
            .register_type::<CodexMilestoneId>()
            .register_type::<PlayerRecords>()
            .init_resource::<ScaledRenderState>()
            .insert_resource(settings)
            .insert_resource(records)
            .add_systems(Startup, apply_window_settings)
            .add_systems(
                Update,
                (
                    apply_and_persist_settings.run_if(resource_changed::<UserSettings>),
                    sync_render_scale_target,
                ),
            )
            .add_systems(OnEnter(GameState::GameOver), commit_run_records)
            .add_systems(OnEnter(GameState::Victory), commit_run_records);
    }
}

#[cfg(target_os = "windows")]
fn windows_save_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .filter(|path| !path.is_empty())
                .map(|path| PathBuf::from(path).join("AppData").join("Local"))
        })
        .unwrap_or_else(std::env::temp_dir)
        .join(APP_DIR)
}

fn config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    return windows_save_dir().join("settings.json");

    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(target_os = "windows"))]
    base.join(APP_DIR).join("settings.json")
}

fn data_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    return windows_save_dir().join("records.json");

    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(target_os = "windows"))]
    base.join(APP_DIR).join("records.json")
}

pub fn load_settings() -> UserSettings {
    let path = config_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<UserSettings>(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &UserSettings) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}

pub fn load_records() -> PlayerRecords {
    let path = data_path();
    let mut r = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<PlayerRecords>(&s).ok())
        .unwrap_or_default();
    r.normalize();
    r
}

pub fn save_records(records: &PlayerRecords) {
    let path = data_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(records) {
        let _ = fs::write(path, json);
    }
}

fn apply_window_settings(
    settings: Res<UserSettings>,
    mut window_q: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut window) = window_q.single_mut() else {
        return;
    };
    let target_mode = if settings.borderless_fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    if window.mode != target_mode {
        window.mode = target_mode;
    }
    let target_present = if settings.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    if window.present_mode != target_present {
        window.present_mode = target_present;
    }
}

/// Tracks the optional offscreen scaled 3D render target when `render_scale_pct < 100`.
/// At native 100% scale, no offscreen target or blit camera is allocated (zero overhead).
#[derive(Resource, Default)]
struct ScaledRenderState {
    image: Option<Handle<Image>>,
    size: UVec2,
}

#[derive(Component)]
struct RenderScaleBlitCamera;

#[derive(Component)]
struct RenderScaleBlitNode;

/// When inserted by `--bench`, suppresses writing benchmark overrides back to the user's save file.
#[derive(Resource, Default)]
pub struct BenchSettingsGuard;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn apply_and_persist_settings(
    mut commands: Commands,
    mut settings: ResMut<UserSettings>,
    bench_guard: Option<Res<BenchSettingsGuard>>,
    layout: Option<Res<crate::arena::ArenaLayout>>,
    mut window_q: Query<&mut Window, With<PrimaryWindow>>,
    mut shadow_map: Option<ResMut<bevy::light::DirectionalLightShadowMap>>,
    mut sun_q: Query<
        (&mut DirectionalLight, &mut bevy::light::CascadeShadowConfig),
        With<crate::arena::ArenaSunLightMarker>,
    >,
    mut cam_q: Query<
        (
            Entity,
            Option<&mut bevy::post_process::bloom::Bloom>,
            Has<bevy::anti_alias::fxaa::Fxaa>,
            Has<bevy::pbr::DistanceFog>,
        ),
        With<crate::player::PlayerCamera>,
    >,
    mut images: ResMut<Assets<Image>>,
) {
    settings.bypass_change_detection().clamp_valid();
    if let Ok(mut window) = window_q.single_mut() {
        let target_mode = if settings.borderless_fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        if window.mode != target_mode {
            window.mode = target_mode;
        }
        let target_present = if settings.vsync {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        };
        if window.present_mode != target_present {
            window.present_mode = target_present;
        }
    }

    let target_shadow = settings.shadow_quality.map_size();
    if let Some(ref mut sm) = shadow_map
        && sm.size != target_shadow
    {
        sm.size = target_shadow;
    }

    let shadows_on = settings.shadow_quality != ShadowQuality::Off;
    let (num_cascades, first_far, max_dist) = settings.shadow_quality.cascade_config();
    for (mut sun, mut cascade_cfg) in &mut sun_q {
        if sun.shadow_maps_enabled != shadows_on {
            sun.shadow_maps_enabled = shadows_on;
        }
        let desired = bevy::light::CascadeShadowConfigBuilder {
            num_cascades,
            first_cascade_far_bound: first_far,
            maximum_distance: max_dist,
            ..default()
        }
        .build();
        if cascade_cfg.bounds != desired.bounds {
            *cascade_cfg = desired;
        }
    }

    let target_bloom = settings.graphics_quality.bloom_intensity();
    for (cam_ent, bloom_opt, has_fxaa, has_fog) in &mut cam_q {
        if settings.bloom_enabled {
            if let Some(mut bloom) = bloom_opt {
                bloom.intensity = target_bloom;
            } else {
                commands.entity(cam_ent).try_insert(bevy::post_process::bloom::Bloom {
                    intensity: target_bloom,
                    low_frequency_boost: 0.45,
                    low_frequency_boost_curvature: 0.85,
                    ..bevy::post_process::bloom::Bloom::NATURAL
                });
            }
        } else if bloom_opt.is_some() {
            commands
                .entity(cam_ent)
                .try_remove::<bevy::post_process::bloom::Bloom>();
        }

        let want_fxaa = settings.anti_aliasing == AntiAliasingMode::Fxaa;
        if want_fxaa && !has_fxaa {
            commands
                .entity(cam_ent)
                .try_insert(bevy::anti_alias::fxaa::Fxaa::default());
        } else if !want_fxaa && has_fxaa {
            commands
                .entity(cam_ent)
                .try_remove::<bevy::anti_alias::fxaa::Fxaa>();
        }

        if settings.atmospheric_fog && !has_fog {
            let color = layout
                .as_ref()
                .map(|l| l.biome_fog_color())
                .unwrap_or_else(|| Color::srgb(0.036, 0.028, 0.030));
            commands.entity(cam_ent).try_insert(bevy::pbr::DistanceFog {
                color,
                falloff: bevy::pbr::FogFalloff::Linear {
                    start: 72.0,
                    end: 225.0,
                },
                ..default()
            });
        } else if !settings.atmospheric_fog && has_fog {
            commands
                .entity(cam_ent)
                .try_remove::<bevy::pbr::DistanceFog>();
        }
    }

    let target_aniso = settings.texture_quality.anisotropy();
    for (_, img) in images.iter_mut() {
        if let bevy::image::ImageSampler::Descriptor(ref mut desc) = img.sampler
            && desc.mag_filter == bevy::image::ImageFilterMode::Linear
            && desc.anisotropy_clamp != target_aniso
        {
            desc.anisotropy_clamp = target_aniso;
        }
    }

    if bench_guard.is_none() {
        save_settings(&settings);
    }
}

/// Manages internal 3D render-resolution scaling when `UserSettings::render_scale_pct < 100`.
/// At native 100% scale, returns immediately on a single branch with zero runtime or VRAM cost.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_render_scale_target(
    mut commands: Commands,
    settings: Res<UserSettings>,
    mut scaled: ResMut<ScaledRenderState>,
    mut images: ResMut<Assets<Image>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    mut player_cam_q: Query<
        (Entity, &mut Camera, Option<&bevy::camera::RenderTarget>),
        (
            With<crate::player::PlayerCamera>,
            Without<crate::player::ViewmodelCamera>,
        ),
    >,
    mut vm_cam_q: Query<
        (Entity, &mut Camera, Option<&bevy::camera::RenderTarget>),
        (
            With<crate::player::ViewmodelCamera>,
            Without<crate::player::PlayerCamera>,
        ),
    >,
    blit_cam_q: Query<Entity, With<RenderScaleBlitCamera>>,
    mut blit_node_q: Query<(Entity, &mut ImageNode), With<RenderScaleBlitNode>>,
) {
    let pct = settings.render_scale_pct;
    let has_player_cam = !player_cam_q.is_empty();
    let want_scaled = pct < 100 && has_player_cam;

    if !want_scaled {
        if scaled.image.is_none() && blit_cam_q.is_empty() && blit_node_q.is_empty() {
            return;
        }
        for (ent, mut cam, rt) in &mut player_cam_q {
            if cam.order != 0 {
                cam.order = 0;
            }
            if rt.is_some_and(|r| r.as_image().is_some()) {
                commands
                    .entity(ent)
                    .try_insert(bevy::camera::RenderTarget::default());
            }
        }
        for (ent, mut cam, rt) in &mut vm_cam_q {
            if cam.order != 1 {
                cam.order = 1;
            }
            if rt.is_some_and(|r| r.as_image().is_some()) {
                commands
                    .entity(ent)
                    .try_insert(bevy::camera::RenderTarget::default());
            }
        }
        for ent in &blit_cam_q {
            commands.entity(ent).try_despawn();
        }
        for (ent, _) in &blit_node_q {
            commands.entity(ent).try_despawn();
        }
        scaled.image = None;
        scaled.size = UVec2::ZERO;
        return;
    }

    let Ok(window) = window_q.single() else {
        return;
    };
    let phys_w = window.physical_width().max(320);
    let phys_h = window.physical_height().max(180);
    let target_size = UVec2::new(
        ((phys_w * pct as u32) / 100).max(320),
        ((phys_h * pct as u32) / 100).max(180),
    );

    let handle = if scaled.size == target_size
        && let Some(ref existing) = scaled.image
    {
        existing.clone()
    } else {
        use bevy::render::render_resource::{
            Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
        };
        let mut img = Image {
            texture_descriptor: TextureDescriptor {
                label: Some("scaled_3d_render_target"),
                size: Extent3d {
                    width: target_size.x,
                    height: target_size.y,
                    depth_or_array_layers: 1,
                },
                dimension: TextureDimension::D2,
                format: TextureFormat::Bgra8UnormSrgb,
                mip_level_count: 1,
                sample_count: 1,
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_DST
                    | TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
            sampler: bevy::image::ImageSampler::linear(),
            ..default()
        };
        img.resize(Extent3d {
            width: target_size.x,
            height: target_size.y,
            depth_or_array_layers: 1,
        });
        let h = images.add(img);
        scaled.image = Some(h.clone());
        scaled.size = target_size;
        h
    };

    for (ent, mut cam, rt) in &mut player_cam_q {
        if cam.order != -2 {
            cam.order = -2;
        }
        if rt.and_then(|r| r.as_image()) != Some(&handle) {
            commands
                .entity(ent)
                .try_insert(bevy::camera::RenderTarget::Image(handle.clone().into()));
        }
    }
    for (ent, mut cam, rt) in &mut vm_cam_q {
        if cam.order != -1 {
            cam.order = -1;
        }
        if rt.and_then(|r| r.as_image()) != Some(&handle) {
            commands
                .entity(ent)
                .try_insert(bevy::camera::RenderTarget::Image(handle.clone().into()));
        }
    }

    if blit_cam_q.is_empty() {
        commands.spawn((
            Name::new("RenderScaleBlitCamera"),
            RenderScaleBlitCamera,
            Camera2d,
            Camera {
                order: 10,
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                ..default()
            },
            IsDefaultUiCamera,
        ));
    }

    if let Ok((_, mut node_img)) = blit_node_q.single_mut() {
        if node_img.image != handle {
            node_img.image = handle;
        }
    } else {
        commands.spawn((
            Name::new("RenderScaleBlitNode"),
            RenderScaleBlitNode,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            ImageNode::new(handle),
            GlobalZIndex(-1000),
            Pickable::IGNORE,
        ));
    }
}

fn commit_run_records(
    state: Res<State<GameState>>,
    mut stats: ResMut<RunStats>,
    mut records: ResMut<PlayerRecords>,
) {
    if stats.run_id == 0 {
        return;
    }
    records.normalize();
    stats.new_best_score = false;
    stats.new_best_chain = false;
    stats.new_best_time = false;

    if stats.score > records.best_score {
        records.best_score = stats.score;
        stats.new_best_score = true;
    }
    if stats.max_chain > records.max_chain {
        records.max_chain = stats.max_chain;
        stats.new_best_chain = true;
    }
    if stats.elapsed_secs > records.best_time_secs {
        records.best_time_secs = stats.elapsed_secs;
        stats.new_best_time = true;
    }
    if stats.best_style_rank > records.best_style_rank {
        records.best_style_rank = stats.best_style_rank;
    }

    let is_victory = *state.get() == GameState::Victory;

    if let Some(ch_rec) = records.char_records.get_mut(stats.character as usize) {
        if stats.score > ch_rec.best_score {
            ch_rec.best_score = stats.score;
        }
        if stats.wave > ch_rec.highest_wave {
            ch_rec.highest_wave = stats.wave;
        }
        if is_victory && (stats.overclock_tier as i8) > ch_rec.highest_overclock_cleared {
            ch_rec.highest_overclock_cleared = stats.overclock_tier as i8;
        }
    }

    records.total_kills = records.total_kills.saturating_add(stats.kills as u64);
    records.bosses_defeated = records.bosses_defeated.saturating_add(stats.bosses_defeated);
    records.total_parries = records.total_parries.saturating_add(stats.parries as u64);
    records.total_glory_kills = records
        .total_glory_kills
        .saturating_add(stats.glory_kills as u64);
    records.total_pin_breaks = records
        .total_pin_breaks
        .saturating_add(stats.pin_breaks as u64);
    records.total_elites_slain = records
        .total_elites_slain
        .saturating_add(stats.elites_slain as u64);
    records.total_splitters_slain = records
        .total_splitters_slain
        .saturating_add(stats.splitters_slain as u64);
    records.total_phasers_slain = records
        .total_phasers_slain
        .saturating_add(stats.phasers_slain as u64);
    records.total_scrap_collected = records
        .total_scrap_collected
        .saturating_add(stats.scrap_collected_total as u64);
    records.total_forge_uses = records
        .total_forge_uses
        .saturating_add(stats.forge_uses as u64);

    if stats.acts_cleared_this_run >= 1 && (!cfg!(feature = "public_slice") || !stats.endless_mode)
    {
        records.act1_clears = records.act1_clears.saturating_add(1);
    }
    if stats.acts_cleared_this_run >= 2 {
        records.act2_clears = records.act2_clears.saturating_add(1);
    }

    let mut challenge_bonus = 0u64;
    let victory_bonus = if is_victory {
        records.runs_completed = records.runs_completed.saturating_add(1);
        #[cfg(not(feature = "public_slice"))]
        {
            records.act3_clears = records.act3_clears.saturating_add(1);
        }
        // Unlock next Overclock tier (clearing Tier N unlocks N+1, up to 10)
        if stats.overclock_tier >= records.highest_overclock_unlocked
            && records.highest_overclock_unlocked < MAX_OVERCLOCK_TIER
        {
            records.highest_overclock_unlocked =
                (stats.overclock_tier + 1).min(MAX_OVERCLOCK_TIER);
        }
        if let Some(ch) = stats.challenge
            && !records.completed_challenges.contains(&ch)
        {
            records.completed_challenges.push(ch);
            challenge_bonus = ch.core_reward();
        }
        95u64
    } else {
        0u64
    };

    // Rebalanced Kinetic Core payout (~140–380 Cores per full run, scaling with Overclock & Heat)
    let elite_bounty = (stats.elites_slain as u64) * records.elite_core_bounty();
    let base_cores = (stats.score / 550)
        + (stats.wave as u64 * 12)
        + (stats.bosses_defeated as u64 * 40)
        + elite_bounty
        + victory_bonus;
    let total_mult = stats.difficulty.score_mult().sqrt()
        * stats.mutator_core_mult
        * records.core_gain_mult();
    let earned = (((base_cores as f32) * total_mult).round() as u64).saturating_add(challenge_bonus);
    stats.cores_earned = earned;
    records.kinetic_cores = records.kinetic_cores.saturating_add(earned);

    // Evaluate 40 Codex milestones & record newly unlocked notifications
    let newly = records.evaluate_milestones(Some(&stats));
    stats.newly_unlocked_milestones = newly;

    save_records(&records);
}
