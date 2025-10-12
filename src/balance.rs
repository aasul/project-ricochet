//! Centralized, data-driven combat balance and difficulty configuration for Project Ricochet.
//!
//! All major combat, upgrade stacking, permanent progression, enemy archetype, elite modifier,
//! boss durability, healing/armor survivability, encounter budget, and endless scaling parameters
//! live here with documented defaults and pure mathematical helpers shared by both live gameplay
//! systems and deterministic balance simulations.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Current permanent progression save schema version.
/// Version 2 introduces diminishing-returns Armory ranks, capped reroll/banish ranks, and fair
/// Kinetic Core refunds when migrating pre-overhaul saves.
pub const BALANCE_SCHEMA_VERSION: u32 = 2;

/// Master balance configuration resource inserted at startup.
/// Can be inspected, serialized, or overridden in tests and dev balance simulations.
#[derive(Resource, Reflect, Serialize, Deserialize, Clone, Debug)]
#[reflect(Resource)]
pub struct BalanceConfig {
    pub player: PlayerBalance,
    pub scaling: PowerScalingBalance,
    pub meta: PermanentMetaBalance,
    pub healing: HealingBalance,
    pub enemies: EnemyArchetypeBalance,
    pub elites: EliteBalance,
    pub bosses: BossBalance,
    pub director: EncounterDirectorBalance,
    pub endless: EndlessScalingBalance,
}

impl Default for BalanceConfig {
    fn default() -> Self {
        Self {
            player: PlayerBalance::default(),
            scaling: PowerScalingBalance::default(),
            meta: PermanentMetaBalance::default(),
            healing: HealingBalance::default(),
            enemies: EnemyArchetypeBalance::default(),
            elites: EliteBalance::default(),
            bosses: BossBalance::default(),
            director: EncounterDirectorBalance::default(),
            endless: EndlessScalingBalance::default(),
        }
    }
}

/// Core player survivability, movement, cooldown floor, and armor parameters.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct PlayerBalance {
    /// Post-hit invulnerability frames (seconds). Short enough that swarming punishes poor
    /// positioning while preventing same-frame multi-hit instant deaths.
    pub base_iframes_secs: f32,
    /// Brief recovery i-frames after finishing a Glory Kill animation.
    pub glory_kill_post_iframes_secs: f32,
    /// Brief recovery i-frames after escaping or finishing a Pin-Down struggle.
    pub pin_post_iframes_secs: f32,
    /// Hard minimum dash recharge cooldown regardless of cooldown-reduction upgrades.
    pub min_dash_cooldown_secs: f32,
    /// Hard minimum punch cooldown regardless of Berserker Engine or haste effects.
    pub min_punch_cooldown_secs: f32,
    /// Hard minimum multiplier applied to grapple cooldown.
    pub min_grapple_cd_mult: f32,
    /// Hard minimum `[Q]` signature ability cooldown in seconds.
    pub min_ability_cooldown_secs: f32,
    /// Hard cap on player movement speed multiplier so movement stays controllable.
    pub max_move_speed_mult: f32,
    /// Hard cap on dash burst velocity multiplier.
    pub max_dash_speed_mult: f32,
    /// Maximum Kinetic Armor buffer that absorbs incoming hits before HP.
    pub max_armor: f32,
    /// Fraction of an incoming hit absorbed by Kinetic Armor while armor > 0.
    pub armor_absorb_fraction: f32,
    /// Maximum total damage resistance allowed from Fortify and defensive effects (0.50 = 50% DR).
    pub max_damage_resistance: f32,
    /// Damage reduction granted by Bastion's Fortify buff (0.35 = 35% DR).
    pub bastion_fortify_dr: f32,
    /// Kinetic Armor granted when Bastion activates Aegis Shockwave `[Q]`.
    pub bastion_fortify_armor: f32,
    /// Base kills required to charge Overdrive before permanent meta reduction.
    pub base_overdrive_kills: u32,
    /// Absolute minimum kills required to charge Overdrive.
    pub min_overdrive_kills: u32,
    /// Chain kill interval for Surge Refund (+1 dash, -1.0s Q CD) instead of every kill at x8+.
    pub surge_refund_chain_step: u32,
    /// Minimum cooldown between Surge Refund triggers (seconds).
    pub surge_refund_icd_secs: f32,
    /// Signature cooldown refund per Surge Refund trigger (seconds).
    pub surge_refund_ability_cd_secs: f32,
}

impl Default for PlayerBalance {
    fn default() -> Self {
        Self {
            base_iframes_secs: 0.36,
            glory_kill_post_iframes_secs: 0.30,
            pin_post_iframes_secs: 0.48,
            min_dash_cooldown_secs: 0.65,
            min_punch_cooldown_secs: 0.19,
            min_grapple_cd_mult: 0.50,
            min_ability_cooldown_secs: 4.5,
            max_move_speed_mult: 1.48,
            max_dash_speed_mult: 1.38,
            max_armor: 60.0,
            armor_absorb_fraction: 0.65,
            max_damage_resistance: 0.50,
            bastion_fortify_dr: 0.35,
            bastion_fortify_armor: 22.0,
            base_overdrive_kills: 10,
            min_overdrive_kills: 6,
            surge_refund_chain_step: 5,
            surge_refund_icd_secs: 1.25,
            surge_refund_ability_cd_secs: 1.0,
        }
    }
}

/// Controls additive categories, soft caps, diminishing returns, and chain reaction limits so
/// builds become dramatically stronger without exponential boss one-shots or infinite blast loops.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct PowerScalingBalance {
    /// Soft-cap knee for total knockback/force power multiplier (1.0 = baseline).
    pub power_mult_knee: f32,
    /// Asymptotic hard cap for total knockback/force power multiplier.
    pub power_mult_cap: f32,
    /// Soft-cap knee for total boss damage multiplier (1.0 = baseline).
    pub boss_damage_mult_knee: f32,
    /// Asymptotic hard cap for total boss damage multiplier.
    pub boss_damage_mult_cap: f32,
    /// Maximum velocity multiplier transferable through domino enemy-to-enemy collisions.
    pub max_domino_velocity_mult: f32,
    /// Maximum chain depth counted for DominoMultiplier velocity bonus.
    pub max_domino_chain_counted: u32,
    /// Maximum recursive depth allowed for shatter/aftershock radial blasts (prevents infinite loops).
    pub max_aftershock_chain_depth: u32,
    /// Radius/speed attenuation factor applied per aftershock recursion depth > 1.
    pub aftershock_depth_decay: f32,
    /// Maximum slam radius multiplier from upgrades.
    pub max_slam_radius_mult: f32,
    /// Maximum slam launch speed multiplier from upgrades.
    pub max_slam_speed_mult: f32,
    /// Maximum wall-bounce damage/velocity multiplier from Ricochet Accelerator.
    pub max_bounce_damage_mult: f32,
    /// Maximum pickup magnet radius (meters) with Blood Siphon stacks.
    pub max_magnet_radius_m: f32,
    /// Glass Cannon additive offense bonus (before soft cap).
    pub glass_cannon_power_bonus: f32,
    /// Titan Shackles additive knockback/power bonus (before soft cap).
    pub titan_shackles_power_bonus: f32,
    /// Berserker Engine additive boss damage bonus (before soft cap).
    pub berserker_boss_bonus: f32,
    /// Berserker Engine HP penalty on whiffed melee strikes (stops at 10 HP).
    pub berserker_whiff_hp_cost: f32,
}

impl Default for PowerScalingBalance {
    fn default() -> Self {
        Self {
            power_mult_knee: 1.65,
            power_mult_cap: 2.25,
            boss_damage_mult_knee: 1.85,
            boss_damage_mult_cap: 2.65,
            max_domino_velocity_mult: 1.80,
            max_domino_chain_counted: 5,
            max_aftershock_chain_depth: 3,
            aftershock_depth_decay: 0.70,
            max_slam_radius_mult: 1.85,
            max_slam_speed_mult: 1.65,
            max_bounce_damage_mult: 1.65,
            max_magnet_radius_m: 32.0,
            glass_cannon_power_bonus: 0.38,
            titan_shackles_power_bonus: 0.42,
            berserker_boss_bonus: 0.28,
            berserker_whiff_hp_cost: 2.0,
        }
    }
}

/// Diminishing-returns tables for all 14 permanent Armory meta-upgrades.
/// Calibrated so a fully maxed profile has ~20–30% unconditional baseline combat advantage over
/// a fresh profile while strongly expanding build options, rerolls, banishes, and economy.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct PermanentMetaBalance {
    /// Diminishing Max HP per rank (5 ranks -> total +16 HP, ~+13.3% on Vanguard).
    pub max_hp_per_rank: [f32; 5],
    /// Base starting rerolls on a fresh profile.
    pub base_rerolls: u8,
    /// Max ranks for StartingReroll (base 1 + 3 = 4 max rerolls).
    pub max_reroll_ranks: u8,
    /// Base starting banishes on a fresh profile.
    pub base_banishes: u8,
    /// Max ranks for StartingBanishes (base 1 + 3 = 4 max banishes).
    pub max_banish_ranks: u8,
    /// Core payout bonus per rank (meta economy only, no direct combat power).
    pub core_gain_per_rank: f32,
    /// Diminishing Glory-Ready window extension per rank (total +0.64s).
    pub glory_window_per_rank: [f32; 4],
    /// Diminishing Forge scrap discount per rank (total -20% max).
    pub forge_discount_per_rank: [f32; 4],
    /// Diminishing combo/style decay reduction per rank (total -20% max).
    pub combo_decay_slow_per_rank: [f32; 4],
    /// Second Wind emergency revive HP fraction of Max HP (once per run, 0.20 = 20% HP).
    pub second_wind_hp_fraction: f32,
    /// Second Wind emergency armor burst granted on lethal trigger.
    pub second_wind_armor: f32,
    /// Second Wind invulnerability duration (seconds).
    pub second_wind_iframes_secs: f32,
    /// Diminishing Hazard Mastery force bonus per rank (total +22%).
    pub hazard_mastery_per_rank: [f32; 4],
    /// Diminishing Relic Attunement secondary scaling bonus per rank (total +15%).
    pub relic_attunement_per_rank: [f32; 4],
    /// Diminishing Pin-Down escape mash boost per rank (total +25%).
    pub pin_escape_per_rank: [f32; 3],
}

impl Default for PermanentMetaBalance {
    fn default() -> Self {
        Self {
            max_hp_per_rank: [4.0, 4.0, 3.0, 3.0, 2.0],
            base_rerolls: 1,
            max_reroll_ranks: 3,
            base_banishes: 1,
            max_banish_ranks: 3,
            core_gain_per_rank: 0.10,
            glory_window_per_rank: [0.20, 0.18, 0.14, 0.12],
            forge_discount_per_rank: [0.06, 0.05, 0.05, 0.04],
            combo_decay_slow_per_rank: [0.06, 0.05, 0.05, 0.04],
            second_wind_hp_fraction: 0.20,
            second_wind_armor: 15.0,
            second_wind_iframes_secs: 1.0,
            hazard_mastery_per_rank: [0.07, 0.06, 0.05, 0.04],
            relic_attunement_per_rank: [0.05, 0.04, 0.03, 0.03],
            pin_escape_per_rank: [0.10, 0.08, 0.07],
        }
    }
}

/// Controls Glory Kill recovery, shatter shard throttling, armor generation, and combat heal DR.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct HealingBalance {
    /// Base health shards spawned per Glory Kill (2 x 8.0 = 16 HP).
    pub glory_kill_shard_count: usize,
    /// HP value per Glory Kill health shard.
    pub glory_kill_shard_hp: f32,
    /// Kinetic Armor restored on executing an Elite, Heavy, or Boss enemy.
    pub glory_kill_heavy_armor: f32,
    /// Kinetic Armor restored on executing a light enemy.
    pub glory_kill_light_armor: f32,
    /// Instant bonus HP restored by Reaper's Blood Executioner passive on Glory Kill.
    pub reaper_glory_kill_instant_hp: f32,
    /// Bonus HP restored by Vampiric Overclock on Glory Kill.
    pub vampiric_glory_kill_hp: f32,
    /// Bonus HP restored by Blood Contract on Glory Kill (replaces disabled standard shards).
    pub blood_contract_glory_kill_hp: f32,
    /// Bonus HP per Merciless Harvest stack (diminishing returns).
    pub merciless_harvest_hp_per_stack: f32,
    /// HP restored by Mirror Plating on successful Parry.
    pub mirror_plating_parry_hp: f32,
    /// Armor restored by Mirror Plating on successful Parry.
    pub mirror_plating_parry_armor: f32,
    /// Internal cooldown for Mirror Plating heal/armor proc (seconds).
    pub mirror_plating_icd_secs: f32,
    /// HP restored by Crimson Juggernaut on dashing through enemies (once per ICD).
    pub crimson_juggernaut_dash_hp: f32,
    /// Internal cooldown for Crimson Juggernaut dash heal (seconds).
    pub crimson_juggernaut_icd_secs: f32,
    /// Health shard dropped when shattering a Brute or Elite (subject to shatter health ICD).
    pub heavy_shatter_shard_hp: f32,
    /// Minimum seconds between shatter-dropped Health Shards so chain clears cannot flood HP.
    pub shatter_health_drop_icd_secs: f32,
    /// Player HP ratio threshold below which Overdrive / x5+ chain kills may drop a small shard.
    pub low_hp_shatter_drop_threshold: f32,
    /// Rolling time window (seconds) for combat healing diminishing returns.
    pub heal_dr_window_secs: f32,
    /// Recent healing threshold (fraction of Max HP) before non-GK healing starts diminishing.
    pub heal_dr_threshold_fraction: f32,
    /// Minimum efficiency of non-Glory-Kill healing when recent healing exceeds threshold.
    pub heal_dr_non_gk_floor: f32,
    /// Minimum efficiency of Glory-Kill healing when recent healing exceeds threshold.
    pub heal_dr_gk_floor: f32,
    /// Blood Siphon Max HP bonus on first stack (subsequent stacks decay).
    pub blood_siphon_base_max_hp: f32,
    /// Blood Siphon immediate heal on pickup.
    pub blood_siphon_base_heal: f32,
}

impl Default for HealingBalance {
    fn default() -> Self {
        Self {
            glory_kill_shard_count: 2,
            glory_kill_shard_hp: 8.0,
            glory_kill_heavy_armor: 12.0,
            glory_kill_light_armor: 4.0,
            reaper_glory_kill_instant_hp: 12.0,
            vampiric_glory_kill_hp: 10.0,
            blood_contract_glory_kill_hp: 18.0,
            merciless_harvest_hp_per_stack: 5.0,
            mirror_plating_parry_hp: 8.0,
            mirror_plating_parry_armor: 10.0,
            mirror_plating_icd_secs: 1.0,
            crimson_juggernaut_dash_hp: 4.0,
            crimson_juggernaut_icd_secs: 0.85,
            heavy_shatter_shard_hp: 10.0,
            shatter_health_drop_icd_secs: 2.8,
            low_hp_shatter_drop_threshold: 0.72,
            heal_dr_window_secs: 8.0,
            heal_dr_threshold_fraction: 0.45,
            heal_dr_non_gk_floor: 0.45,
            heal_dr_gk_floor: 0.72,
            blood_siphon_base_max_hp: 18.0,
            blood_siphon_base_heal: 18.0,
        }
    }
}

/// Base enemy archetype damage, kinetic armor plates, stagger resistance, and AI limits.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct EnemyArchetypeBalance {
    /// Difficulty damage multipliers `[Standard, Brutal, Hyper]`.
    pub difficulty_damage_mult: [f32; 3],
    /// Difficulty enemy speed multipliers `[Standard, Brutal, Hyper]`.
    pub difficulty_speed_mult: [f32; 3],
    /// Difficulty enemy aggression multipliers `[Standard, Brutal, Hyper]`.
    pub difficulty_aggro_mult: [f32; 3],
    /// Minimum fair windup duration floor (seconds) so high aggro/endless never becomes unreactable.
    pub min_telegraph_windup_secs: f32,
    /// Extra telegraph windup (seconds) when an enemy starts an attack outside the player's FOV.
    pub offscreen_windup_grace_secs: f32,
    /// Maximum simultaneous melee lunge/charge attackers committing at once (prevents unfair pileups).
    pub max_concurrent_melee_attackers: usize,
    /// Predictive lead factor (0.0..1.0) for Bombardier/Boss mortars & Brute/Stalker windups.
    pub predictive_aim_lead_secs: f32,
    /// Base Kinetic Armor Plates for standard Brutes (wall-impact hits needed before shatter).
    pub brute_base_plates: u8,
    /// Stagger immunity duration (seconds) after a Brute or heavy elite recovers from stagger.
    pub heavy_stagger_immunity_secs: f32,
    /// Minimum lethal wall-impact delta-v for standard enemies.
    pub lethal_delta_v: f32,
    /// Higher wall-impact delta-v required to crack Armored elite plates.
    pub armored_plate_delta_v: f32,
    /// Base enemy attack damage values.
    pub swarmer_dmg: f32,
    pub stalker_pounce_dmg: f32,
    pub stalker_melee_dmg: f32,
    pub shieldbearer_bash_dmg: f32,
    pub bombardier_mortar_dmg: f32,
    pub siphon_latch_dmg: f32,
    pub brute_charge_dmg: f32,
    pub brute_elite_charge_dmg: f32,
    pub brute_slam_dmg: f32,
    pub splitter_ram_dmg: f32,
    pub phaser_slash_dmg: f32,
    pub volatile_orb_splash_dmg: f32,
}

