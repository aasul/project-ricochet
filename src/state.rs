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

