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

impl Default for EnemyArchetypeBalance {
    fn default() -> Self {
        Self {
            difficulty_damage_mult: [0.95, 1.15, 1.38],
            difficulty_speed_mult: [1.0, 1.14, 1.28],
            difficulty_aggro_mult: [1.0, 1.20, 1.42],
            min_telegraph_windup_secs: 0.28,
            offscreen_windup_grace_secs: 0.14,
            max_concurrent_melee_attackers: 4,
            predictive_aim_lead_secs: 0.42,
            brute_base_plates: 1,
            heavy_stagger_immunity_secs: 1.5,
            lethal_delta_v: 15.0,
            armored_plate_delta_v: 22.0,
            swarmer_dmg: 15.0,
            stalker_pounce_dmg: 20.0,
            stalker_melee_dmg: 16.0,
            shieldbearer_bash_dmg: 22.0,
            bombardier_mortar_dmg: 22.0,
            siphon_latch_dmg: 13.0,
            brute_charge_dmg: 28.0,
            brute_elite_charge_dmg: 35.0,
            brute_slam_dmg: 21.0,
            splitter_ram_dmg: 19.0,
            phaser_slash_dmg: 21.0,
            volatile_orb_splash_dmg: 24.0,
        }
    }
}

/// Elite enemy modifier scaling and fairness caps.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct EliteBalance {
    /// Base Kinetic Armor Plates granted to any non-boss Elite enemy.
    pub base_elite_plates: u8,
    /// Extra plates granted by the `Armored` elite affix.
    pub armored_extra_plates: u8,
    /// Move speed multiplier for `Frenzied` elites.
    pub frenzied_speed_mult: f32,
    /// Attack cadence multiplier for `Frenzied` elites.
    pub frenzied_aggro_mult: f32,
    /// Seconds without impact before a `Regenerating` elite restores 1 cracked plate (up to max).
    pub regenerating_plate_interval_secs: f32,
    /// Cooldown for `SupportAegis` elite protective pulse to nearby allies.
    pub support_aegis_interval_secs: f32,
    /// Radius for `SupportAegis` elite pulse.
    pub support_aegis_radius_m: f32,
    /// Stagger immunity duration for `Juggernaut` / stagger-resistant elites.
    pub juggernaut_stagger_immunity_secs: f32,
    /// Threat cost multiplier when the encounter director promotes a unit to Elite.
    pub elite_threat_cost_mult: f32,
}

impl Default for EliteBalance {
    fn default() -> Self {
        Self {
            base_elite_plates: 1,
            armored_extra_plates: 1,
            frenzied_speed_mult: 1.22,
            frenzied_aggro_mult: 1.28,
            regenerating_plate_interval_secs: 5.5,
            support_aegis_interval_secs: 5.0,
            support_aegis_radius_m: 12.0,
            juggernaut_stagger_immunity_secs: 2.2,
            elite_threat_cost_mult: 1.75,
        }
    }
}

/// Boss durability, stagger escalation, weak-point riposte, and attack damage parameters.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct BossBalance {
    /// Base Max HP for Act I Boss: The Iron Warden.
    pub iron_warden_hp: f32,
    /// Base Max HP for Act II Boss: The Cryo Archon.
    pub cryo_archon_hp: f32,
    /// Base Max HP for Endless/Act III Alt Boss: The Ricochet Overlord.
    pub ricochet_overlord_hp: f32,
    /// Base Max HP for Act III Final Boss: The Apex Dreadnought.
    pub apex_colossus_hp: f32,
    /// Base stagger bar capacity before first Weak-Point Break.
    pub base_stagger_max: f32,
    /// Multiplicative stagger bar escalation per completed stagger break (+25% each break).
    pub stagger_escalation_per_break: f32,
    /// Maximum stagger escalation multiplier (prevents stagger from becoming unreachable).
    pub max_stagger_escalation_mult: f32,
    /// Duration of Weak-Point Expose / Stagger Break window when stagger reaches 100% above execute HP.
    pub stagger_expose_secs: f32,
    /// Damage multiplier taken by a boss during Weak-Point Expose / Stagger Break.
    pub stagger_weakpoint_damage_mult: f32,
    /// Duration of post-stagger resistance where stagger buildup is halved.
    pub post_stagger_resist_secs: f32,
    /// HP fraction below which the boss enters lethal Glory-Kill execution threshold (0.18 = 18%).
    pub execute_hp_threshold: f32,
    /// Fraction of Max HP dealt by a non-lethal Riposte Finisher (`[E]/[F]` while staggered > 18% HP).
    pub riposte_hp_fraction: f32,
    /// Phase 3 (Enraged) HP fraction threshold (0.30 = 30%).
    pub phase3_hp_threshold: f32,
    /// Minimum cooldown between separate radial blasts damaging the same boss (prevents mob-explosion deletes).
    pub blast_damage_icd_secs: f32,
    /// Minimum cooldown between wall-slam chunk hits on the same boss.
    pub wall_slam_icd_secs: f32,
    /// Base boss damage values per attack type (before controlled `boss_damage_mult`).
    pub punch_base_dmg: f32,
    pub punch_staggered_dmg: f32,
    pub parry_base_dmg: f32,
    pub overdrive_base_dmg: f32,
    pub wall_slam_base_dmg: f32,
    pub barrel_orb_blast_dmg: f32,
    pub meteor_slam_blast_dmg: f32,
    pub minor_blast_dmg: f32,
    pub reflected_mortar_dmg: f32,
    /// Base boss stagger values per attack type.
    pub punch_stagger: f32,
    pub parry_stagger: f32,
    pub overdrive_stagger: f32,
    pub wall_slam_stagger: f32,
    pub barrel_orb_stagger: f32,
    pub meteor_slam_stagger: f32,
    pub minor_blast_stagger: f32,
    pub reflected_mortar_stagger: f32,
    /// Base damage of boss attacks against player.
    pub boss_slam_dmg: f32,
    pub apex_slam_dmg: f32,
    pub boss_barrage_dmg: f32,
}

impl Default for BossBalance {
    fn default() -> Self {
        Self {
            iron_warden_hp: 1150.0,
            cryo_archon_hp: 1550.0,
            ricochet_overlord_hp: 1850.0,
            apex_colossus_hp: 2250.0,
            base_stagger_max: 120.0,
            stagger_escalation_per_break: 0.25,
            max_stagger_escalation_mult: 2.25,
            stagger_expose_secs: 2.8,
            stagger_weakpoint_damage_mult: 1.35,
            post_stagger_resist_secs: 4.5,
            execute_hp_threshold: 0.18,
            riposte_hp_fraction: 0.14,
            phase3_hp_threshold: 0.30,
            blast_damage_icd_secs: 0.45,
            wall_slam_icd_secs: 1.80,
            punch_base_dmg: 12.0,
            punch_staggered_dmg: 22.0,
            parry_base_dmg: 60.0,
            overdrive_base_dmg: 66.0,
            wall_slam_base_dmg: 76.0,
            barrel_orb_blast_dmg: 64.0,
            meteor_slam_blast_dmg: 48.0,
            minor_blast_dmg: 24.0,
            reflected_mortar_dmg: 86.0,
            punch_stagger: 5.5,
            parry_stagger: 28.0,
            overdrive_stagger: 26.0,
            wall_slam_stagger: 30.0,
            barrel_orb_stagger: 24.0,
            meteor_slam_stagger: 20.0,
            minor_blast_stagger: 10.0,
            reflected_mortar_stagger: 30.0,
            boss_slam_dmg: 28.0,
            apex_slam_dmg: 34.0,
            boss_barrage_dmg: 22.0,
        }
    }
}

/// Data-driven threat budgets, archetype costs, and arena concurrency caps for `WaveDirector`.
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct EncounterDirectorBalance {
    /// Maximum simultaneous live enemies in normal waves (protects readability & frame time).
    pub max_active_enemies: usize,
    /// Minimum fraction of non-boss wave spawns kept as light/fodder enemies for Glory Kills & ricochet fuel.
    pub min_fodder_fraction: f32,
    /// Threat costs per enemy archetype (used to assemble balanced waves instead of raw enemy spam).
    pub cost_swarmer: f32,
    pub cost_volatile_orb: f32,
    pub cost_stalker: f32,
    pub cost_splitter: f32,
    pub cost_shieldbearer: f32,
    pub cost_bombardier: f32,
    pub cost_phaser: f32,
    pub cost_siphon_weaver: f32,
    pub cost_brute: f32,
}

impl Default for EncounterDirectorBalance {
    fn default() -> Self {
        Self {
            max_active_enemies: 52,
            min_fodder_fraction: 0.28,
            cost_swarmer: 1.0,
            cost_volatile_orb: 1.8,
            cost_stalker: 2.0,
            cost_splitter: 2.5,
            cost_shieldbearer: 2.8,
            cost_bombardier: 2.8,
            cost_phaser: 3.2,
            cost_siphon_weaver: 3.4,
            cost_brute: 4.0,
        }
    }
}

/// Predictable wave-driven progression curves across Acts I–III and Endless Mode (Wave 13+).
#[derive(Reflect, Serialize, Deserialize, Clone, Debug)]
pub struct EndlessScalingBalance {
    /// Incoming enemy damage increase per wave in Acts I–III (Wave 1..=12).
    pub campaign_damage_per_wave: f32,
    /// Incoming enemy damage increase per Endless wave (Wave 13+).
    pub endless_damage_per_wave: f32,
    /// Hard cap on wave-based incoming damage multiplier to avoid unavoidable 1-shots.
    pub max_wave_damage_mult: f32,
    /// Enemy movement speed increase per wave.
    pub speed_per_wave: f32,
    /// Hard cap on wave-based enemy movement speed multiplier.
    pub max_wave_speed_mult: f32,
    /// Enemy aggression / attack cadence increase per wave.
    pub aggro_per_wave: f32,
    /// Hard cap on wave-based aggression multiplier.
    pub max_wave_aggro_mult: f32,
    /// Boss HP linear scaling per endless wave past Wave 12.
    pub endless_boss_hp_per_wave: f32,
    /// Boss HP mild power-curve component per endless wave past Wave 12.
    pub endless_boss_hp_curve: f32,
    /// Base elite promotion chance in Wave 12 (end of Act III).
    pub wave12_elite_chance: f32,
    /// Additional elite chance per Endless wave.
    pub endless_elite_chance_per_wave: f32,
    /// Hard cap on elite promotion chance (preserves ordinary enemies for Glory Kills).
    pub max_elite_chance: f32,
    /// Extra hazard cadence multiplier per 4 endless waves (periodic complexity spikes).
    pub endless_hazard_rate_per_tier: f32,
}

impl Default for EndlessScalingBalance {
    fn default() -> Self {
        Self {
            campaign_damage_per_wave: 0.028,
            endless_damage_per_wave: 0.045,
            max_wave_damage_mult: 2.45,
            speed_per_wave: 0.014,
            max_wave_speed_mult: 1.42,
            aggro_per_wave: 0.022,
            max_wave_aggro_mult: 1.65,
            endless_boss_hp_per_wave: 0.09,
            endless_boss_hp_curve: 0.008,
            wave12_elite_chance: 0.20,
            endless_elite_chance_per_wave: 0.016,
            max_elite_chance: 0.50,
            endless_hazard_rate_per_tier: 0.08,
        }
    }
}

// ---------------------------------------------------------------------------
// PURE MATHEMATICAL HELPERS (SHARED BY GAMEPLAY & DETERMINISTIC SIMULATIONS)
// ---------------------------------------------------------------------------

/// Smooth hyperbolic soft-cap for positive multipliers (`raw >= 1.0`).
/// Linear below `knee`; smoothly approaches `cap` above `knee` without an abrupt cliff.
#[inline]
pub fn soft_cap_mult(raw: f32, knee: f32, cap: f32) -> f32 {
    if raw <= knee || cap <= knee {
        return raw.min(cap);
    }
    let excess = raw - knee;
    let headroom = cap - knee;
    knee + headroom * (excess / (excess + headroom))
}

/// Diminishing returns sum for a stacked upgrade (`count` stacks).
/// Stack 1 grants `first`, and each subsequent stack decays multiplicatively by `decay` (e.g. 0.72).
#[inline]
pub fn diminishing_stack_sum(count: u8, first: f32, decay: f32) -> f32 {
    let mut sum = 0.0;
    let mut step = first;
    for _ in 0..count {
        sum += step;
        step *= decay;
    }
    sum
}

/// Sums the first `rank` entries of a diminishing-returns meta table.
#[inline]
pub fn sum_rank_table(table: &[f32], rank: u8) -> f32 {
    table.iter().take(rank as usize).copied().sum()
}

/// Computes effective damage resistance multiplier (`1.0 - DR`) clamped by `max_damage_resistance`.
#[inline]
pub fn effective_dr_mult(raw_dr: f32, max_dr: f32) -> f32 {
    1.0 - raw_dr.clamp(0.0, max_dr.clamp(0.0, 0.75))
}

impl BalanceConfig {
    /// Wave-based incoming enemy damage multiplier (1.0 at Wave 1, steadily climbing through Endless).
    pub fn wave_damage_mult(&self, wave: u32) -> f32 {
        let w = wave.max(1);
        let campaign_steps = (w.min(12) - 1) as f32;
        let endless_steps = w.saturating_sub(12) as f32;
        let raw = 1.0
            + campaign_steps * self.endless.campaign_damage_per_wave
            + endless_steps * self.endless.endless_damage_per_wave;
        raw.min(self.endless.max_wave_damage_mult)
    }

    /// Wave-based enemy movement speed multiplier (gentle, readable, capped at `max_wave_speed_mult`).
    pub fn wave_speed_mult(&self, wave: u32) -> f32 {
        let steps = wave.saturating_sub(1) as f32;
        (1.0 + steps * self.endless.speed_per_wave).min(self.endless.max_wave_speed_mult)
    }

    /// Wave-based enemy aggression / attack frequency multiplier.
    pub fn wave_aggro_mult(&self, wave: u32) -> f32 {
        let steps = wave.saturating_sub(1) as f32;
        (1.0 + steps * self.endless.aggro_per_wave).min(self.endless.max_wave_aggro_mult)
    }

    /// Wave-based boss HP scaling multiplier across campaign loops and endless rounds.
    /// Combined with Overclock boss HP multiplier at spawn time.
    pub fn wave_boss_hp_mult(&self, wave: u32, act_loop: u32) -> f32 {
        let endless_waves = wave.saturating_sub(12) as f32;
        let loop_bonus = (act_loop as f32) * 0.12;
        if endless_waves <= 0.0 {
            1.0 + loop_bonus
        } else {
            1.0 + loop_bonus
                + endless_waves * self.endless.endless_boss_hp_per_wave
                + endless_waves.powf(1.45) * self.endless.endless_boss_hp_curve
        }
    }

    /// Wave-based elite promotion probability (before Overclock and Elite Hunt bonuses).
    pub fn wave_elite_chance(&self, wave: u32) -> f32 {
        let raw = match wave {
            0..=1 => 0.0,
            2 => 0.04,
            3 => 0.08,
            4 => 0.11,
            5..=8 => 0.11 + (wave - 4) as f32 * 0.018,
            9..=12 => 0.18 + (wave - 8) as f32 * 0.008,
            w => {
                self.endless.wave12_elite_chance
                    + (w - 12) as f32 * self.endless.endless_elite_chance_per_wave
            }
        };
        raw.min(self.endless.max_elite_chance)
    }

    /// Wave threat budget used by the Encounter Director to compose complementary enemy squads.
    pub fn wave_threat_budget(&self, wave: u32, is_boss_wave: bool) -> f32 {
        let base = match wave {
            0..=1 => 16.0,
            2 => 26.0,
            3 => 36.0,
            4 => 34.0,  // Act I Boss + balanced escort
            5 => 48.0,  // Act II begins
            6 => 60.0,
            7 => 74.0,
            8 => 56.0,  // Act II Boss + escort
            9 => 86.0,  // Act III begins
            10 => 102.0,
            11 => 118.0,
            12 => 84.0, // Act III Boss + escort
            w => {
                let e = (w - 12) as f32;
                let endless_raw = 115.0 + e * 18.0 + e.powf(1.42) * 1.45;
                if is_boss_wave {
                    endless_raw * 0.68
                } else {
                    endless_raw
                }
            }
        };
        base
    }

    /// Simultaneous active enemy concurrency cap for a given wave (strictly <= `max_active_enemies`).
    pub fn wave_active_cap(&self, wave: u32) -> usize {
        let target = match wave {
            0..=1 => 14,
            2 => 18,
            3 => 22,
            4 => 20,
            5..=8 => 24 + ((wave - 5) as usize) * 3,
            9..=12 => 36 + ((wave - 9) as usize) * 3,
            w => 46 + (((w - 12) / 3) as usize),
        };
        target.min(self.director.max_active_enemies)
    }

    /// Periodic endless complexity tier (0 in Waves 1–12, increments every 4 endless waves: W13+, W17+, W21+...).
    pub fn endless_complexity_tier(&self, wave: u32) -> u32 {
        if wave <= 12 {
            0
        } else {
            1 + (wave - 13) / 4
        }
    }

    /// Combined hazard cycle rate multiplier from Overclock and Endless complexity tier.
    pub fn wave_hazard_rate_mult(&self, wave: u32) -> f32 {
        let tier = self.endless_complexity_tier(wave);
        (1.0 + (tier as f32) * self.endless.endless_hazard_rate_per_tier).min(1.65)
    }

    /// Computes controlled total Boss Damage Multiplier combining additive character, gauntlet mod,
    /// run upgrades/relics, and situational bonuses through a smooth soft cap.
    /// Eliminates unintended 13x multiplicative stacking while preserving dramatic build growth.
    pub fn compute_boss_damage_mult(
        &self,
        char_bonus: f32,
        mod_bonus: f32,
        run_offense_bonus: f32,
        situational_bonus: f32,
    ) -> f32 {
        let raw = 1.0 + char_bonus + mod_bonus + run_offense_bonus + situational_bonus;
        soft_cap_mult(
            raw.max(0.5),
            self.scaling.boss_damage_mult_knee,
            self.scaling.boss_damage_mult_cap,
        )
    }

    /// Computes controlled total Kinetic Knockback / Force Power Multiplier.
    pub fn compute_power_mult(&self, char_bonus: f32, run_power_bonus: f32) -> f32 {
        let raw = 1.0 + char_bonus + run_power_bonus;
        soft_cap_mult(
            raw.max(0.5),
            self.scaling.power_mult_knee,
            self.scaling.power_mult_cap,
        )
    }
}

pub struct BalancePlugin;

impl Plugin for BalancePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<BalanceConfig>()
            .register_type::<PlayerBalance>()
            .register_type::<PowerScalingBalance>()
            .register_type::<PermanentMetaBalance>()
            .register_type::<HealingBalance>()
            .register_type::<EnemyArchetypeBalance>()
            .register_type::<EliteBalance>()
            .register_type::<BossBalance>()
            .register_type::<EncounterDirectorBalance>()
            .register_type::<EndlessScalingBalance>()
            .init_resource::<BalanceConfig>();
    }
}
