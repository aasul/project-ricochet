use avian3d::prelude::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(PhysicsLayer, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameLayer {
    #[default]
    Arena,
    Player,
    Enemy,
    Debris,
    Hazard,
    Pickup,
}

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum GameState {
    #[default]
    Loading,
    MainMenu,
    Playing,
    LevelUp,
    Forge,
    Paused,
    GameOver,
    Victory,
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum SimSet {
    Input,
    Movement,
    Combat,
    Ai,
    KineticDamage,
    Cleanup,
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BiomeAct {
    #[default]
    Act1Foundry = 0,
    Act2CryoVault = 1,
    Act3ReactorCore = 2,
}

impl BiomeAct {
    pub fn label(self) -> &'static str {
        match self {
            Self::Act1Foundry => "ACT I  INDUSTRIAL FOUNDRY",
            Self::Act2CryoVault => "ACT II  CRYO SKYBRIDGE VAULT",
            Self::Act3ReactorCore => "ACT III  REACTOR CORE COLOSSEUM",
        }
    }

    pub fn next(self) -> Option<BiomeAct> {
        match self {
            Self::Act1Foundry => Some(Self::Act2CryoVault),
            Self::Act2CryoVault => Some(Self::Act3ReactorCore),
            Self::Act3ReactorCore => None,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Difficulty {
    #[default]
    Standard,
    Brutal,
    Hyper,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Standard, Difficulty::Brutal, Difficulty::Hyper];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Standard => "STANDARD",
            Difficulty::Brutal => "BRUTAL",
            Difficulty::Hyper => "HYPER",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Difficulty::Standard => "1.0x SCORE  •  BALANCED THREAT",
            Difficulty::Brutal => "1.5x SCORE  •  FASTER, RELENTLESS HORDE",
            Difficulty::Hyper => "2.25x SCORE  •  OVERCLOCKED CARNAGE",
        }
    }

    pub fn enemy_speed_mult(self) -> f32 {
        let cfg = crate::balance::EnemyArchetypeBalance::default();
        match self {
            Difficulty::Standard => cfg.difficulty_speed_mult[0],
            Difficulty::Brutal => cfg.difficulty_speed_mult[1],
            Difficulty::Hyper => cfg.difficulty_speed_mult[2],
        }
    }

    pub fn aggression_mult(self) -> f32 {
        let cfg = crate::balance::EnemyArchetypeBalance::default();
        match self {
            Difficulty::Standard => cfg.difficulty_aggro_mult[0],
            Difficulty::Brutal => cfg.difficulty_aggro_mult[1],
            Difficulty::Hyper => cfg.difficulty_aggro_mult[2],
        }
    }

    pub fn damage_mult(self) -> f32 {
        let cfg = crate::balance::EnemyArchetypeBalance::default();
        match self {
            Difficulty::Standard => cfg.difficulty_damage_mult[0],
            Difficulty::Brutal => cfg.difficulty_damage_mult[1],
            Difficulty::Hyper => cfg.difficulty_damage_mult[2],
        }
    }

    pub fn score_mult(self) -> f32 {
        match self {
            Difficulty::Standard => 1.0,
            Difficulty::Brutal => 1.5,
            Difficulty::Hyper => 2.25,
        }
    }

    pub fn spawn_rate_mult(self) -> f32 {
        match self {
            Difficulty::Standard => 1.0,
            Difficulty::Brutal => 1.18,
            Difficulty::Hyper => 1.36,
        }
    }
}

#[derive(Resource, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Resource)]
pub struct SelectedDifficulty(pub Difficulty);

pub const MAX_OVERCLOCK_TIER: u8 = 10;

/// Overclock Ladder (Tier 0..=10) adding real escalating gameplay modifiers.
#[derive(Resource, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Resource)]
pub struct SelectedOverclock(pub u8);

impl SelectedOverclock {
    pub fn tier_name(tier: u8) -> &'static str {
        match tier {
            0 => "OC-0 BASELINE",
            1 => "OC-1 ARMORED ELITES",
            2 => "OC-2 RAPID BOSS PHASES",
            3 => "OC-3 HYPER HAZARDS",
            4 => "OC-4 MED-BAY SHORTAGE",
            5 => "OC-5 TWIN MINI-BOSSES",
            6 => "OC-6 HORDE SURGE",
            7 => "OC-7 RELENTLESS AGGRO",
            8 => "OC-8 BOSS SHIELD OVERLOAD",
            9 => "OC-9 BLOOD TAX",
            _ => "OC-10 APEX PROTOCOL",
        }
    }

    pub fn tier_desc(tier: u8) -> &'static str {
        match tier {
            #[cfg(feature = "public_slice")]
            0 => "Standard Act I run. Clear to unlock Overclock Tier 1.",
            #[cfg(not(feature = "public_slice"))]
            0 => "Standard 3-Act run. Clear to unlock Overclock Tier 1.",
            1 => "+15% Elite frequency & +8% enemy speed.",
            2 => "Bosses shift to Phase II at 55% HP & -15% attack CDs.",
            3 => "Arena hazards cycle 25% faster + extra Cryo Mines & Pistons.",
            4 => "-25% non-Glory Kill healing efficiency.",
            5 => "Act I Mini-Boss deploys Twin Iron Wardens.",
            6 => "+22% wave size & faster reinforcement cadence.",
            7 => "+22% enemy aggression & +16% incoming damage.",
            8 => "+30% Boss HP & reinforced stagger resistance.",
            9 => "-35% healing, +25% enemy speed, more Affix Elites.",
            _ => "APEX FINAL PHASE: +45% Boss HP, elite escorts, 2.5x Cores!",
        }
    }

    pub fn enemy_speed_mult(tier: u8) -> f32 {
        1.0 + (tier.min(10) as f32) * 0.032 + if tier >= 9 { 0.08 } else { 0.0 }
    }

    pub fn aggression_mult(tier: u8) -> f32 {
        1.0 + (tier.min(10) as f32) * 0.035 + if tier >= 7 { 0.12 } else { 0.0 }
    }

    pub fn damage_mult(tier: u8) -> f32 {
        1.0 + (tier.min(10) as f32) * 0.04 + if tier >= 7 { 0.10 } else { 0.0 }
    }

    pub fn boss_hp_mult(tier: u8) -> f32 {
        let mut m = 1.0 + (tier.min(10) as f32) * 0.07;
        if tier >= 8 {
            m += 0.22;
        }
        if tier >= 10 {
            m += 0.25;
        }
        m
    }

    pub fn heal_mult(tier: u8) -> f32 {
        if tier >= 9 {
            0.65
        } else if tier >= 4 {
            0.75
        } else {
            1.0
        }
    }

    pub fn hazard_rate_mult(tier: u8) -> f32 {
        if tier >= 3 {
            1.25 + ((tier.saturating_sub(3)) as f32) * 0.05
        } else {
            1.0
        }
    }

    pub fn extra_elite_chance(tier: u8) -> f32 {
        if tier == 0 {
            0.0
        } else {
            (0.10 + (tier as f32) * 0.045).min(0.55)
        }
    }

    pub fn boss_p2_threshold(tier: u8) -> f32 {
        if tier >= 2 { 0.58 } else { 0.50 }
    }

    pub fn twin_mini_bosses(tier: u8) -> bool {
        tier >= 5
    }

    pub fn apex_final_phase(tier: u8) -> bool {
        tier >= 10
    }

    pub fn score_mult(tier: u8) -> f32 {
        1.0 + (tier.min(10) as f32) * 0.20
    }

    pub fn core_mult(tier: u8) -> f32 {
        1.0 + (tier.min(10) as f32) * 0.15
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterId {
    #[default]
    Vanguard = 0,
    Reaper = 1,
    Volt = 2,
    Colossus = 3,
    Bastion = 4,
    Vulcan = 5,
}

impl CharacterId {
    pub const ALL: [CharacterId; 6] = [
        CharacterId::Vanguard,
        CharacterId::Reaper,
        CharacterId::Volt,
        CharacterId::Colossus,
        CharacterId::Bastion,
        CharacterId::Vulcan,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Vanguard => "VANGUARD",
            Self::Reaper => "REAPER",
            Self::Volt => "VOLT",
            Self::Colossus => "COLOSSUS",
            Self::Bastion => "BASTION",
            Self::Vulcan => "VULCAN",
        }
    }

    pub fn role_tag(self) -> &'static str {
        match self {
            Self::Vanguard => "BALANCED STRIKER",
            Self::Reaper => "BLOOD EXECUTIONER",
            Self::Volt => "ARC GRAPPLER",
            Self::Colossus => "HEAVY JUGGERNAUT",
            Self::Bastion => "AEGIS COUNTER-BRAWLER",
            Self::Vulcan => "THERMAL PILEBUNKER",
        }
    }

    pub fn stats_summary(self) -> &'static str {
        match self {
            Self::Vanguard => "120 HP  •  2 DASHES  •  KINETIC NOVA [Q]",
            Self::Reaper => "105 HP  •  +35% GK RANGE  •  BLOOD FRENZY & +12 GK HEAL",
            Self::Volt => "110 HP  •  3 DASHES  •  -30% GRAPPLE CD  •  ARC CHAIN",
            Self::Colossus => "155 HP  •  +18% KNOCKBACK/SLAM  •  GUARD BREAKER",
            Self::Bastion => "145 HP  •  WIDE PARRY BUCKLER  •  AEGIS ARMOR + FORTIFY [Q]",
            Self::Vulcan => "125 HP  •  ARMOR-PIERCING STAKES  •  MELTDOWN BARRAGE [Q]",
        }
    }

    pub fn ability_name(self) -> &'static str {
        match self {
            Self::Vanguard => "KINETIC NOVA",
            Self::Reaper => "BLOOD REND",
            Self::Volt => "ARC SURGE",
            Self::Colossus => "TITAN QUAKE",
            Self::Bastion => "AEGIS SHOCKWAVE",
            Self::Vulcan => "MELTDOWN BARRAGE",
        }
    }

    pub fn ability_cooldown(self) -> f32 {
        match self {
            Self::Vanguard => 8.0,
            Self::Reaper => 8.5,
            Self::Volt => 7.0,
            Self::Colossus => 9.5,
            Self::Bastion => 7.5,
            Self::Vulcan => 8.5,
        }
    }

    pub fn base_hp(self) -> f32 {
        match self {
            Self::Vanguard => 120.0,
            Self::Reaper => 105.0,
            Self::Volt => 110.0,
            Self::Colossus => 155.0,
            Self::Bastion => 145.0,
            Self::Vulcan => 125.0,
        }
    }

    pub fn base_dash_charges(self) -> u8 {
        match self {
            Self::Volt => 3,
            _ => 2,
        }
    }

    pub fn glory_range_mult(self) -> f32 {
        match self {
            Self::Reaper => 1.35,
            _ => 1.0,
        }
    }

    pub fn grapple_cd_mult(self) -> f32 {
        match self {
            Self::Volt => 0.70,
            _ => 1.0,
        }
    }

    pub fn knockback_mult(self) -> f32 {
        match self {
            Self::Colossus => 1.18,
            Self::Vulcan => 1.12,
            Self::Bastion => 1.08,
            _ => 1.0,
        }
    }

    /// Additive knockback power bonus fed into `BalanceConfig::compute_power_mult`.
    pub fn power_bonus(self) -> f32 {
        (self.knockback_mult() - 1.0).max(0.0)
    }

    /// Additive Boss damage bonus fed into `BalanceConfig::compute_boss_damage_mult`.
    pub fn boss_damage_bonus(self) -> f32 {
        match self {
            Self::Vulcan => 0.16,
            Self::Colossus => 0.08,
            Self::Bastion => 0.04,
            _ => 0.0,
        }
    }

    pub fn slam_radius_mult(self) -> f32 {
        match self {
            Self::Colossus => 1.22,
            Self::Bastion => 1.12,
            _ => 1.0,
        }
    }

    /// Rebalanced Kinetic Core unlock costs for 12–18h full progression curve.
    pub fn unlock_cost(self) -> u64 {
        match self {
            Self::Vanguard => 0,
            Self::Reaper => 450,
            Self::Volt => 650,
            Self::Colossus => 850,
            Self::Bastion => 1100,
            Self::Vulcan => 1400,
        }
    }
}

#[derive(Resource, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Resource)]
pub struct SelectedCharacter(pub CharacterId);

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GauntletModId {
    #[default]
    Standard = 0,
    PilebunkerLances = 1,
    GravityPalms = 2,
    ArcKnuckles = 3,
}

impl GauntletModId {
    pub const ALL: [GauntletModId; 4] = [
        GauntletModId::Standard,
        GauntletModId::PilebunkerLances,
        GauntletModId::GravityPalms,
        GauntletModId::ArcKnuckles,
    ];

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Standard => "NATIVE",
            Self::PilebunkerLances => "LANCES",
            Self::GravityPalms => "GRAVITY",
            Self::ArcKnuckles => "ARC",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Standard => "Operative's standard kinetic gauntlets with balanced strike cone.",
            Self::PilebunkerLances => {
                "Piercing 7.0m stake thrust: shatters shields, +16% velocity & +15% Boss pierce."
            }
            Self::GravityPalms => {
                "Wide 1.40x repulsion cone that pulls mid-range foes inward on alt-fire pulse."
            }
            Self::ArcKnuckles => {
                "Primary strikes arc chain-lightning to 2 nearby foes, staggering into Glory-Ready."
            }
        }
    }

    /// Additive Boss damage bonus fed into `BalanceConfig::compute_boss_damage_mult`.
    pub fn boss_damage_bonus(self) -> f32 {
        match self {
            Self::PilebunkerLances => 0.15,
            _ => 0.0,
        }
    }
}

#[derive(Resource, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Resource)]
pub struct SelectedGauntletMod(pub GauntletModId);

#[derive(Reflect, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChallengeId {
    PinballOnly = 0,
    BossRush = 1,
    GlassBlitz = 2,
    ParryMaster = 3,
    LowGSkybridge = 4,
    BloodOath = 5,
    OverclockGauntlet = 6,
    DailySeeded = 7,
}

impl ChallengeId {
    pub const ALL: &[Self] = &[
        ChallengeId::PinballOnly,
        #[cfg(not(feature = "public_slice"))]
        ChallengeId::BossRush,
        ChallengeId::GlassBlitz,
        ChallengeId::ParryMaster,
        #[cfg(not(feature = "public_slice"))]
        ChallengeId::LowGSkybridge,
        ChallengeId::BloodOath,
        ChallengeId::OverclockGauntlet,
        ChallengeId::DailySeeded,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::PinballOnly => "PINBALL ONLY",
            Self::BossRush => "BOSS RUSH",
            Self::GlassBlitz => "GLASS BLITZ (1 HP)",
            Self::ParryMaster => "PARRY MASTER",
            Self::LowGSkybridge => "LOW-G SKYBRIDGE MARATHON",
            Self::BloodOath => "NO-HEAL BLOOD OATH",
            Self::OverclockGauntlet => "OVERCLOCK GAUNTLET",
            Self::DailySeeded => "DAILY SEEDED RUN",
        }
    }

    pub fn rules(self) -> &'static str {
        match self {
            Self::PinballOnly => {
                "Start with Super-Elasticity x3 & Pinball Nova. Double bumpers; wall-slams & dominoes deal 2x Boss damage."
            }
            Self::BossRush => {
                "4 back-to-back Boss duels (Warden -> Cryo Archon -> Overlord -> Apex Dreadnought) with Forge breaks!"
            }
            Self::GlassBlitz => {
                "1 Max HP + Glass Cannon active. +35% speed, -35% dash CD, 3.0x Score & +450 Core bounty."
            }
            Self::ParryMaster => {
                "Start with Aegis Counter & Mirror Plating. +40% enemy aggro; parries obliterate foes & deal 2.5x Boss damage."
            }
            Self::LowGSkybridge => {
                "Permanent Low-G on Cryo Skybridge Vault with +50% Jump Pad thrust & Meteor Slam radius."
            }
            Self::BloodOath => {
                "Glory Kills are your ONLY healing. Vampiric Overclock active & +50% Glory Kill lunge range."
            }
            #[cfg(feature = "public_slice")]
            Self::OverclockGauntlet => {
                "Clear Act I with forced Overclock Tier 10 (+800 Core bounty)."
            }
            #[cfg(not(feature = "public_slice"))]
            Self::OverclockGauntlet => {
                "Forced Overclock Tier 10 ruleset across all 3 Acts. Ultimate skill test (+800 Core bounty)."
            }
            Self::DailySeeded => {
                "Deterministic daily calendar seed shared across all players today. Compete for daily high score!"
            }
        }
    }

    pub fn core_reward(self) -> u64 {
        match self {
            Self::PinballOnly => 320,
            Self::BossRush => 480,
            Self::GlassBlitz => 520,
            Self::ParryMaster => 380,
            Self::LowGSkybridge => 340,
            Self::BloodOath => 420,
            Self::OverclockGauntlet => 800,
            Self::DailySeeded => 300,
        }
    }
}

#[derive(Resource, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Resource)]
pub struct SelectedChallenge(pub Option<ChallengeId>);

/// Deterministic daily seed derived from UTC epoch day (same seed all day).
pub fn daily_seed_u64() -> u64 {
    let day = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(20_000);
    let mut x = day.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5249_434F_4348_4554;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)).max(1)
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MutatorKind {
    PermanentLowG,
    GloryKillsOnlyHealing,
    VolatileSwarm,
    DoubleBosses,
}

impl MutatorKind {
    pub const ALL: [MutatorKind; 4] = [
        MutatorKind::PermanentLowG,
        MutatorKind::GloryKillsOnlyHealing,
        MutatorKind::VolatileSwarm,
        MutatorKind::DoubleBosses,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PermanentLowG => "LOW-G ARENA",
            Self::GloryKillsOnlyHealing => "BLOOD OATH",
            Self::VolatileSwarm => "VOLATILE SWARM",
            Self::DoubleBosses => "TWIN WARDENS",
        }
    }

    pub fn score_bonus(self) -> f32 {
        match self {
            Self::PermanentLowG => 0.25,
            Self::GloryKillsOnlyHealing => 0.35,
            Self::VolatileSwarm => 0.35,
            Self::DoubleBosses => 0.50,
        }
    }

    pub fn core_bonus(self) -> f32 {
        match self {
            Self::PermanentLowG => 0.20,
            Self::GloryKillsOnlyHealing => 0.35,
            Self::VolatileSwarm => 0.30,
            Self::DoubleBosses => 0.50,
        }
    }
}

#[derive(Resource, Reflect, Default, Clone, Copy, Debug)]
#[reflect(Resource)]
pub struct RunMutators {
    pub permanent_low_g: bool,
    pub glory_kills_only_healing: bool,
    pub volatile_swarm: bool,
    pub double_bosses: bool,
}

impl RunMutators {
    pub fn is_enabled(&self, kind: MutatorKind) -> bool {
        match kind {
            MutatorKind::PermanentLowG => self.permanent_low_g,
            MutatorKind::GloryKillsOnlyHealing => self.glory_kills_only_healing,
            MutatorKind::VolatileSwarm => self.volatile_swarm,
            MutatorKind::DoubleBosses => self.double_bosses,
        }
    }

    pub fn toggle(&mut self, kind: MutatorKind) {
        match kind {
            MutatorKind::PermanentLowG => self.permanent_low_g = !self.permanent_low_g,
            MutatorKind::GloryKillsOnlyHealing => {
                self.glory_kills_only_healing = !self.glory_kills_only_healing
            }
            MutatorKind::VolatileSwarm => self.volatile_swarm = !self.volatile_swarm,
            MutatorKind::DoubleBosses => self.double_bosses = !self.double_bosses,
        }
    }

    pub fn active_count(&self) -> u32 {
        MutatorKind::ALL
            .iter()
            .filter(|&&m| self.is_enabled(m))
            .count() as u32
    }

    pub fn score_multiplier(&self) -> f32 {
        1.0 + MutatorKind::ALL
            .iter()
            .filter(|&&m| self.is_enabled(m))
            .map(|m| m.score_bonus())
            .sum::<f32>()
    }

    pub fn core_multiplier(&self) -> f32 {
        1.0 + MutatorKind::ALL
            .iter()
            .filter(|&&m| self.is_enabled(m))
            .map(|m| m.core_bonus())
            .sum::<f32>()
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StyleRank {
    D = 0,
    C = 1,
    B = 2,
    A = 3,
    S = 4,
    SS = 5,
    Ricochet = 6,
}

impl StyleRank {
    pub fn from_points(points: f32) -> Self {
        if points >= 980.0 {
            Self::Ricochet
        } else if points >= 740.0 {
            Self::SS
        } else if points >= 520.0 {
            Self::S
        } else if points >= 340.0 {
            Self::A
        } else if points >= 200.0 {
            Self::B
        } else if points >= 90.0 {
            Self::C
        } else {
            Self::D
        }
    }

    pub fn from_index(idx: u8) -> Self {
        match idx {
            0 => Self::D,
            1 => Self::C,
            2 => Self::B,
            3 => Self::A,
            4 => Self::S,
            5 => Self::SS,
            _ => Self::Ricochet,
        }
    }

    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::D => "D",
            Self::C => "C",
            Self::B => "B",
            Self::A => "A",
            Self::S => "S",
            Self::SS => "SS",
            Self::Ricochet => "RICOCHET",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::D => "DORMANT",
            Self::C => "CHARGING",
            Self::B => "BALLISTIC",
            Self::A => "APEX",
            Self::S => "SHATTERSTORM",
            Self::SS => "SUPERSONIC",
            Self::Ricochet => "RICOCHET GOD",
        }
    }

    pub fn score_multiplier(self) -> f32 {
        match self {
            Self::D => 1.0,
            Self::C => 1.25,
            Self::B => 1.5,
            Self::A => 2.0,
            Self::S => 2.5,
            Self::SS => 3.25,
            Self::Ricochet => 4.5,
        }
    }

    pub fn bounds(self) -> (f32, f32) {
        match self {
            Self::D => (0.0, 90.0),
            Self::C => (90.0, 200.0),
            Self::B => (200.0, 340.0),
            Self::A => (340.0, 520.0),
            Self::S => (520.0, 740.0),
            Self::SS => (740.0, 980.0),
            Self::Ricochet => (980.0, 1200.0),
        }
    }

    pub fn decay_per_sec(self) -> f32 {
        match self {
            Self::D => 10.0,
            Self::C => 16.0,
            Self::B => 24.0,
            Self::A => 34.0,
            Self::S => 46.0,
            Self::SS => 60.0,
            Self::Ricochet => 78.0,
        }
    }

    pub fn color(self) -> Color {
        match self {
            Self::D => Color::srgb(0.541, 0.565, 0.604),
            Self::C => Color::srgb(0.957, 0.957, 0.941),
            Self::B => Color::srgb(0.980, 0.800, 0.560),
            Self::A => Color::srgb(1.0, 0.478, 0.094),
            Self::S => Color::srgb(1.0, 0.824, 0.298),
            Self::SS => Color::srgb(1.0, 0.200, 0.165),
            Self::Ricochet => Color::srgb(1.0, 0.824, 0.298),
        }
    }
}

/// Marker on all run-scoped entities (player, enemies, debris, barrels, pickups, lootboxes, VFX, hazards, portals).
/// Guarantees zero leaked entities across restarts, act transitions, and menu transitions.
#[derive(Component, Reflect, Debug, Clone, Copy)]
#[reflect(Component)]
pub struct ArenaEntity {
    pub run_id: u32,
}

/// Request a clean start or restart of a combat run from any state.
#[derive(Message, Debug, Clone, Copy)]
pub struct StartRunRequest {
    pub endless_continue: bool,
}

/// Request a clean biome transition to the next Act via the Act Portal.
#[derive(Message, Debug, Clone, Copy)]
pub struct AdvanceActRequest {
    pub target_act: BiomeAct,
}

#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct RunStats {
    pub run_id: u32,
    pub difficulty: Difficulty,
    pub character: CharacterId,
    pub gauntlet_mod: GauntletModId,
    pub overclock_tier: u8,
    pub challenge: Option<ChallengeId>,
    pub act: BiomeAct,
    pub act_loop: u32,
    pub scrap_cells: u32,
    pub scrap_collected_total: u32,
    pub forge_uses: u32,
    pub elites_slain: u32,
    pub glory_kills: u32,
    pub pin_breaks: u32,
    pub splitters_slain: u32,
    pub phasers_slain: u32,
    pub acts_cleared_this_run: u8,
    pub second_wind_used: bool,
    pub combo_decay_slow_mult: f32,
    pub shatter_health_drop_cd: f32,
    pub surge_refund_cd: f32,
    pub last_surge_chain_tier: u32,
    pub shatters_since_harvest: u32,
    pub score: u64,
    pub kills: u32,
    pub parries: u32,
    pub quests_completed: u32,
    pub bosses_defeated: u32,
    pub cores_earned: u64,
    pub mutator_score_mult: f32,
    pub mutator_core_mult: f32,
    pub relic_score_mult: f32,
    pub chain_kills: u32,
    pub chain_timer: f32,
    pub max_chain: u32,
    pub style_points: f32,
    pub best_style_rank: u8,
    pub elapsed_secs: f32,
    pub wave: u32,
    pub endless_mode: bool,
    pub level: u32,
    pub xp: u32,
    pub xp_to_next: u32,
    pub new_best_score: bool,
    pub new_best_chain: bool,
    pub new_best_time: bool,
    pub newly_unlocked_milestones: Vec<String>,
}

impl Default for RunStats {
    fn default() -> Self {
        Self {
            run_id: 0,
            difficulty: Difficulty::Standard,
            character: CharacterId::Vanguard,
            gauntlet_mod: GauntletModId::Standard,
            overclock_tier: 0,
            challenge: None,
            act: BiomeAct::Act1Foundry,
            act_loop: 0,
            scrap_cells: 0,
            scrap_collected_total: 0,
            forge_uses: 0,
            elites_slain: 0,
            glory_kills: 0,
            pin_breaks: 0,
            splitters_slain: 0,
            phasers_slain: 0,
            acts_cleared_this_run: 0,
            second_wind_used: false,
            combo_decay_slow_mult: 1.0,
            shatter_health_drop_cd: 0.0,
            surge_refund_cd: 0.0,
            last_surge_chain_tier: 0,
            shatters_since_harvest: 0,
            score: 0,
            kills: 0,
            parries: 0,
            quests_completed: 0,
            bosses_defeated: 0,
            cores_earned: 0,
            mutator_score_mult: 1.0,
            mutator_core_mult: 1.0,
            relic_score_mult: 1.0,
            chain_kills: 0,
            chain_timer: 0.0,
            max_chain: 0,
            style_points: 0.0,
            best_style_rank: 0,
            elapsed_secs: 0.0,
            wave: 1,
            endless_mode: false,
            level: 1,
            xp: 0,
            xp_to_next: 100,
            new_best_score: false,
            new_best_chain: false,
            new_best_time: false,
            newly_unlocked_milestones: Vec::new(),
        }
    }
}

impl RunStats {
    #[allow(clippy::too_many_arguments)]
    pub fn reset_for_new_run(
        &mut self,
        difficulty: Difficulty,
        character: CharacterId,
        gauntlet_mod: GauntletModId,
        overclock_tier: u8,
        challenge: Option<ChallengeId>,
        mutators: &RunMutators,
        combo_decay_slow_mult: f32,
    ) {
        self.run_id = self.run_id.wrapping_add(1).max(1);
        self.difficulty = difficulty;
        self.character = character;
        self.gauntlet_mod = gauntlet_mod;
        self.overclock_tier = if challenge == Some(ChallengeId::OverclockGauntlet) {
            MAX_OVERCLOCK_TIER
        } else {
            overclock_tier.min(MAX_OVERCLOCK_TIER)
        };
        self.challenge = challenge;
        self.act = if challenge == Some(ChallengeId::LowGSkybridge) {
            BiomeAct::Act2CryoVault
        } else {
            BiomeAct::Act1Foundry
        };
        self.act_loop = 0;
        self.scrap_cells = 0;
        self.scrap_collected_total = 0;
        self.forge_uses = 0;
        self.elites_slain = 0;
        self.glory_kills = 0;
        self.pin_breaks = 0;
        self.splitters_slain = 0;
        self.phasers_slain = 0;
        self.acts_cleared_this_run = 0;
        self.second_wind_used = false;
        self.combo_decay_slow_mult = combo_decay_slow_mult.clamp(0.75, 1.0);
        self.shatter_health_drop_cd = 0.0;
        self.surge_refund_cd = 0.0;
        self.last_surge_chain_tier = 0;
        self.shatters_since_harvest = 0;
        self.score = 0;
        self.kills = 0;
        self.parries = 0;
        self.quests_completed = 0;
        self.bosses_defeated = 0;
        self.cores_earned = 0;
        self.mutator_score_mult = mutators.score_multiplier()
            * SelectedOverclock::score_mult(self.overclock_tier)
            * if challenge == Some(ChallengeId::GlassBlitz) {
                2.0
            } else {
                1.0
            };
        self.mutator_core_mult =
            mutators.core_multiplier() * SelectedOverclock::core_mult(self.overclock_tier);
        self.relic_score_mult = 1.0;
        self.chain_kills = 0;
        self.chain_timer = 0.0;
        self.max_chain = 0;
        self.style_points = 0.0;
        self.best_style_rank = 0;
        self.elapsed_secs = 0.0;
        self.wave = 1;
        self.endless_mode = false;
        self.level = 1;
        self.xp = 0;
        self.xp_to_next = 100;
        self.new_best_score = false;
        self.new_best_chain = false;
        self.new_best_time = false;
        self.newly_unlocked_milestones.clear();
    }

    pub fn style_rank(&self) -> StyleRank {
        StyleRank::from_points(self.style_points)
    }

    pub fn style_rank_progress(&self) -> f32 {
        let rank = self.style_rank();
        let (lo, hi) = rank.bounds();
        ((self.style_points - lo) / (hi - lo).max(1.0)).clamp(0.0, 1.0)
    }

    pub fn add_style(&mut self, delta: f32) {
        self.style_points = (self.style_points + delta).clamp(0.0, 1200.0);
        let rank_idx = self.style_rank().index();
        if rank_idx > self.best_style_rank {
            self.best_style_rank = rank_idx;
        }
    }

    pub fn penalize_style_on_hit(&mut self) {
        self.style_points = (self.style_points - 180.0).max(0.0);
    }

    pub fn style_callout(&self) -> &'static str {
        match self.chain_kills {
            0..=1 => "",
            2..=4 => "RICOCHET!",
            5..=9 => "OVERKILL!",
            10..=14 => "KINETIC GOD!",
            15..=19 => "UNSTOPPABLE!",
            20..=24 => "DOPAMINE OVERLOAD!",
            _ => "REALITY SHATTERED!",
        }
    }

    pub fn register_kill(&mut self, base_score: u64, chain_depth: u32) -> u64 {
        self.kills += 1;
        let bump = chain_depth.max(1);
        if self.chain_timer > 0.0 {
            self.chain_kills = self.chain_kills.saturating_add(1).max(bump);
        } else {
            self.chain_kills = bump;
        }
        let base_chain_window = if self.chain_kills >= 5 { 3.6 } else { 3.0 };
        self.chain_timer = base_chain_window / self.combo_decay_slow_mult.max(0.45);
        if self.chain_kills > self.max_chain {
            self.max_chain = self.chain_kills;
        }

        self.add_style(36.0 + (chain_depth.saturating_sub(1) as f32) * 24.0);
        let mult = self.style_rank().score_multiplier()
            * self.difficulty.score_mult()
            * self.mutator_score_mult
            * self.relic_score_mult;
        let gained = ((base_score as f32)
            * mult
            * (1.0 + (chain_depth.saturating_sub(1) as f32) * 0.25))
            .round() as u64;
        self.score = self.score.saturating_add(gained);
        gained
    }

    pub fn award_bonus_score(&mut self, base_score: u64) -> u64 {
        let gained = ((base_score as f32)
            * self.difficulty.score_mult()
            * self.mutator_score_mult
            * self.relic_score_mult)
            .round() as u64;
        self.score = self.score.saturating_add(gained);
        gained
    }

    /// Adds XP and returns true if a level-up threshold was crossed.
    pub fn add_xp(&mut self, amount: u32) -> bool {
        self.xp = self.xp.saturating_add(amount);
        if self.xp >= self.xp_to_next {
            self.xp -= self.xp_to_next;
            self.level += 1;
            self.xp_to_next = ((self.xp_to_next as f32) * 1.28) as u32 + 45;
            true
        } else {
            false
        }
    }
}

/// Physics-only impact freeze timer driven strictly by `Time<Real>` and guarded against pause deadlocks.
#[derive(Resource, Reflect, Default, Debug)]
#[reflect(Resource)]
pub struct HitStopState {
    pub remaining: f32,
}

impl HitStopState {
    pub fn trigger(&mut self, duration: f32, physics_time: &mut Time<Physics>) {
        let clamped = duration.clamp(0.0, 0.12);
        if clamped > self.remaining {
            self.remaining = clamped;
        }
        if self.remaining > 0.0 {
            physics_time.pause();
        }
    }
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>()
            .register_type::<GameState>()
            .register_type::<BiomeAct>()
            .register_type::<Difficulty>()
            .register_type::<SelectedDifficulty>()
            .register_type::<SelectedOverclock>()
            .register_type::<CharacterId>()
            .register_type::<SelectedCharacter>()
            .register_type::<GauntletModId>()
            .register_type::<SelectedGauntletMod>()
            .register_type::<ChallengeId>()
            .register_type::<SelectedChallenge>()
            .register_type::<MutatorKind>()
            .register_type::<RunMutators>()
            .register_type::<StyleRank>()
            .register_type::<ArenaEntity>()
            .register_type::<RunStats>()
            .register_type::<HitStopState>()
            .init_resource::<SelectedDifficulty>()
            .init_resource::<SelectedOverclock>()
            .init_resource::<SelectedCharacter>()
            .init_resource::<SelectedGauntletMod>()
            .init_resource::<SelectedChallenge>()
            .init_resource::<RunMutators>()
            .init_resource::<RunStats>()
            .init_resource::<HitStopState>()
            .add_message::<StartRunRequest>()
            .add_message::<AdvanceActRequest>()
            .configure_sets(
                FixedUpdate,
                (
                    SimSet::Input,
                    SimSet::Movement,
                    SimSet::Combat,
                    SimSet::Ai,
                    SimSet::KineticDamage,
                    SimSet::Cleanup,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnEnter(GameState::Loading), pause_physics_and_clear_hitstop)
            .add_systems(
                OnEnter(GameState::MainMenu),
                (pause_physics_and_clear_hitstop, despawn_all_arena_entities),
            )
            .add_systems(OnEnter(GameState::Paused), pause_physics_and_clear_hitstop)
            .add_systems(OnEnter(GameState::LevelUp), pause_physics_and_clear_hitstop)
            .add_systems(OnEnter(GameState::Forge), pause_physics_and_clear_hitstop)
            .add_systems(OnEnter(GameState::GameOver), pause_physics_and_clear_hitstop)
            .add_systems(OnEnter(GameState::Victory), pause_physics_and_clear_hitstop)
            .add_systems(OnEnter(GameState::Playing), resume_physics_cleanly)
            .add_systems(Update, tick_hit_stop.run_if(in_state(GameState::Playing)))
            .add_systems(FixedUpdate, tick_run_timers.in_set(SimSet::Cleanup));
    }
}

pub fn pause_physics_and_clear_hitstop(
    mut hit_stop: ResMut<HitStopState>,
    mut physics_time: ResMut<Time<Physics>>,
) {
    hit_stop.remaining = 0.0;
    physics_time.pause();
}

pub fn resume_physics_cleanly(
    mut hit_stop: ResMut<HitStopState>,
    mut physics_time: ResMut<Time<Physics>>,
) {
    hit_stop.remaining = 0.0;
    physics_time.unpause();
}

pub fn despawn_all_arena_entities(
    mut commands: Commands,
    q: Query<Entity, With<ArenaEntity>>,
) {
    for entity in &q {
        commands.entity(entity).try_despawn();
    }
}

fn tick_hit_stop(
    real_time: Res<Time<Real>>,
    mut hit_stop: ResMut<HitStopState>,
    mut physics_time: ResMut<Time<Physics>>,
) {
    if hit_stop.remaining > 0.0 {
        hit_stop.remaining -= real_time.delta_secs();
        if hit_stop.remaining <= 0.0 {
            hit_stop.remaining = 0.0;
            physics_time.unpause();
        }
    } else if physics_time.is_paused() {
        physics_time.unpause();
    }
}

fn tick_run_timers(time: Res<Time>, mut stats: ResMut<RunStats>) {
    let dt = time.delta_secs();
    stats.elapsed_secs += dt;
    if stats.shatter_health_drop_cd > 0.0 {
        stats.shatter_health_drop_cd = (stats.shatter_health_drop_cd - dt).max(0.0);
    }
    if stats.surge_refund_cd > 0.0 {
        stats.surge_refund_cd = (stats.surge_refund_cd - dt).max(0.0);
    }
    if stats.chain_timer > 0.0 {
        stats.chain_timer = (stats.chain_timer - dt).max(0.0);
        if stats.chain_timer == 0.0 {
            stats.chain_kills = 0;
            stats.last_surge_chain_tier = 0;
        }
    }
    if stats.style_points > 0.0 {
        let decay = stats.style_rank().decay_per_sec() * stats.combo_decay_slow_mult;
        stats.style_points = (stats.style_points - decay * dt).max(0.0);
    }
}
