use crate::{
    arena::ArenaLayout,
    assets::{GameAssets, RigAnimationBinding},
    audio::{PlaySfx, SfxKind},
    player::{Player, PlayerHealth},
    save::{CodexMilestoneId, PlayerRecords},
    showcase::ShowcaseState,
    state::{
        ArenaEntity, ChallengeId, GameLayer, GameState, RunMutators, RunStats, SelectedOverclock,
        SimSet,
    },
};
use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*, world_serialization::WorldAssetRoot};

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UpgradeId {
    // --- 24 BASE UPGRADES (6 archetypes x 4) ---
    // 1. Pinball / Ricochet
    SuperElasticity = 0,
    DominoMultiplier = 1,
    ZeroFriction = 2,
    RicochetAccelerator = 3,
    // 2. Slam / Seismic
    ImplosionSlam = 4,
    KineticAftershock = 5,
    SeismicTremor = 6,
    CraterQuake = 7,
    // 3. Grapple / Singularity
    GrappleDetonator = 8,
    MagneticTether = 9,
    VortexPull = 10,
    SkyhookMomentum = 11,
    // 4. Parry / Reflect
    AegisCounter = 12,
    MirrorPlating = 13,
    RiposteOvercharge = 14,
    DeflectorField = 15,
    // 5. Dash / Momentum
    OverweightDash = 16,
    OverclockedThrusters = 17,
    SlipstreamBoost = 18,
    KineticCharge = 19,
    // 6. Blood / Execution
    BloodSiphon = 20,
    ExecutionerRush = 21,
    SanguineBurst = 22,
    MercilessHarvest = 23,

    // --- 14 DUO SYNERGY EVOLUTIONS ---
    PinballNova = 24,
    CrimsonJuggernaut = 25,
    SingularityTether = 26,
    FrictionlessAvalanche = 27,
    SonicBoom = 28,
    HyperRicochet = 29,
    TectonicCataclysm = 30,
    EventHorizon = 31,
    AegisTempest = 32,
    PhantomVelocity = 33,
    BloodEngine = 34,
    OrbitalHook = 35,
    ReflectorNova = 36,
    ReaperHarvest = 37,

    // --- 10 CURSED / BOSS RELICS ---
    GlassCannon = 38,
    VampiricOverclock = 39,
    VolatileBlood = 40,
    KineticOverload = 41,
    TitanShackles = 42,
    BloodContract = 43,
    OverclockedCore = 44,
    GravityInverter = 45,
    ShatterCurse = 46,
    BerserkerEngine = 47,
}

pub const UPGRADE_COUNT: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeRarity {
    Common,
    Uncommon,
    Rare,
    Synergy,
    Cursed,
}

impl UpgradeRarity {
    pub fn weight(self) -> u32 {
        match self {
            UpgradeRarity::Common => 55,
            UpgradeRarity::Uncommon => 34,
            UpgradeRarity::Rare => 20,
            UpgradeRarity::Synergy => 95,
            UpgradeRarity::Cursed => 55,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UpgradeRarity::Common => "STANDARD",
            UpgradeRarity::Uncommon => "OVERCLOCKED",
            UpgradeRarity::Rare => "EXPERIMENTAL",
            UpgradeRarity::Synergy => "SYNERGY EVOLUTION",
            UpgradeRarity::Cursed => "CURSED RELIC",
        }
    }

    pub fn color(self) -> Color {
        match self {
            UpgradeRarity::Common => Color::srgb(0.541, 0.565, 0.604),
            UpgradeRarity::Uncommon => Color::srgb(0.957, 0.957, 0.941),
            UpgradeRarity::Rare => Color::srgb(1.0, 0.478, 0.094),
            UpgradeRarity::Synergy => Color::srgb(1.0, 0.824, 0.298),
            UpgradeRarity::Cursed => Color::srgb(1.0, 0.200, 0.165),
        }
    }
}

pub const BASE_UPGRADES: [UpgradeId; 24] = [
    UpgradeId::SuperElasticity,
    UpgradeId::DominoMultiplier,
    UpgradeId::ZeroFriction,
    UpgradeId::RicochetAccelerator,
    UpgradeId::ImplosionSlam,
    UpgradeId::KineticAftershock,
    UpgradeId::SeismicTremor,
    UpgradeId::CraterQuake,
    UpgradeId::GrappleDetonator,
    UpgradeId::MagneticTether,
    UpgradeId::VortexPull,
    UpgradeId::SkyhookMomentum,
    UpgradeId::AegisCounter,
    UpgradeId::MirrorPlating,
    UpgradeId::RiposteOvercharge,
    UpgradeId::DeflectorField,
    UpgradeId::OverweightDash,
    UpgradeId::OverclockedThrusters,
    UpgradeId::SlipstreamBoost,
    UpgradeId::KineticCharge,
    UpgradeId::BloodSiphon,
    UpgradeId::ExecutionerRush,
    UpgradeId::SanguineBurst,
    UpgradeId::MercilessHarvest,
];

pub const SYNERGY_UPGRADES: [UpgradeId; 14] = [
    UpgradeId::PinballNova,
    UpgradeId::CrimsonJuggernaut,
    UpgradeId::SingularityTether,
    UpgradeId::FrictionlessAvalanche,
    UpgradeId::SonicBoom,
    UpgradeId::HyperRicochet,
    UpgradeId::TectonicCataclysm,
    UpgradeId::EventHorizon,
    UpgradeId::AegisTempest,
    UpgradeId::PhantomVelocity,
    UpgradeId::BloodEngine,
    UpgradeId::OrbitalHook,
    UpgradeId::ReflectorNova,
    UpgradeId::ReaperHarvest,
];

pub const CURSED_RELICS: [UpgradeId; 10] = [
    UpgradeId::GlassCannon,
    UpgradeId::VampiricOverclock,
    UpgradeId::VolatileBlood,
    UpgradeId::KineticOverload,
    UpgradeId::TitanShackles,
    UpgradeId::BloodContract,
    UpgradeId::OverclockedCore,
    UpgradeId::GravityInverter,
    UpgradeId::ShatterCurse,
    UpgradeId::BerserkerEngine,
];

pub const ALL_UPGRADES: [UpgradeId; 48] = [
    UpgradeId::SuperElasticity,
    UpgradeId::DominoMultiplier,
    UpgradeId::ZeroFriction,
    UpgradeId::RicochetAccelerator,
    UpgradeId::ImplosionSlam,
    UpgradeId::KineticAftershock,
    UpgradeId::SeismicTremor,
    UpgradeId::CraterQuake,
    UpgradeId::GrappleDetonator,
    UpgradeId::MagneticTether,
    UpgradeId::VortexPull,
    UpgradeId::SkyhookMomentum,
    UpgradeId::AegisCounter,
    UpgradeId::MirrorPlating,
    UpgradeId::RiposteOvercharge,
    UpgradeId::DeflectorField,
    UpgradeId::OverweightDash,
    UpgradeId::OverclockedThrusters,
    UpgradeId::SlipstreamBoost,
    UpgradeId::KineticCharge,
    UpgradeId::BloodSiphon,
    UpgradeId::ExecutionerRush,
    UpgradeId::SanguineBurst,
    UpgradeId::MercilessHarvest,
    UpgradeId::PinballNova,
    UpgradeId::CrimsonJuggernaut,
    UpgradeId::SingularityTether,
    UpgradeId::FrictionlessAvalanche,
    UpgradeId::SonicBoom,
    UpgradeId::HyperRicochet,
    UpgradeId::TectonicCataclysm,
    UpgradeId::EventHorizon,
    UpgradeId::AegisTempest,
    UpgradeId::PhantomVelocity,
    UpgradeId::BloodEngine,
    UpgradeId::OrbitalHook,
    UpgradeId::ReflectorNova,
    UpgradeId::ReaperHarvest,
    UpgradeId::GlassCannon,
    UpgradeId::VampiricOverclock,
    UpgradeId::VolatileBlood,
    UpgradeId::KineticOverload,
    UpgradeId::TitanShackles,
    UpgradeId::BloodContract,
    UpgradeId::OverclockedCore,
    UpgradeId::GravityInverter,
    UpgradeId::ShatterCurse,
    UpgradeId::BerserkerEngine,
];

impl UpgradeId {
    pub fn name(self) -> &'static str {
        match self {
            Self::SuperElasticity => "SUPER-ELASTICITY",
            Self::DominoMultiplier => "DOMINO MULTIPLIER",
            Self::ZeroFriction => "ZERO FRICTION",
            Self::RicochetAccelerator => "RICOCHET ACCELERATOR",
            Self::ImplosionSlam => "IMPLOSION SLAM",
            Self::KineticAftershock => "KINETIC AFTERSHOCK",
            Self::SeismicTremor => "SEISMIC TREMOR",
            Self::CraterQuake => "CRATER QUAKE",
            Self::GrappleDetonator => "GRAPPLE DETONATOR",
            Self::MagneticTether => "MAGNETIC TETHER",
            Self::VortexPull => "VORTEX PULL",
            Self::SkyhookMomentum => "SKYHOOK MOMENTUM",
            Self::AegisCounter => "AEGIS COUNTER",
            Self::MirrorPlating => "MIRROR PLATING",
            Self::RiposteOvercharge => "RIPOSTE OVERCHARGE",
            Self::DeflectorField => "DEFLECTOR FIELD",
            Self::OverweightDash => "OVERWEIGHT DASH",
            Self::OverclockedThrusters => "OVERCLOCKED THRUSTERS",
            Self::SlipstreamBoost => "SLIPSTREAM BOOST",
            Self::KineticCharge => "KINETIC CHARGE",
            Self::BloodSiphon => "BLOOD SIPHON",
            Self::ExecutionerRush => "EXECUTIONER RUSH",
            Self::SanguineBurst => "SANGUINE BURST",
            Self::MercilessHarvest => "MERCILESS HARVEST",
            // Synergies
            Self::PinballNova => "PINBALL NOVA",
            Self::CrimsonJuggernaut => "CRIMSON JUGGERNAUT",
            Self::SingularityTether => "SINGULARITY TETHER",
            Self::FrictionlessAvalanche => "FRICTIONLESS AVALANCHE",
            Self::SonicBoom => "SONIC BOOM",
            Self::HyperRicochet => "HYPER RICOCHET",
            Self::TectonicCataclysm => "TECTONIC CATACLYSM",
            Self::EventHorizon => "EVENT HORIZON",
            Self::AegisTempest => "AEGIS TEMPEST",
            Self::PhantomVelocity => "PHANTOM VELOCITY",
            Self::BloodEngine => "BLOOD ENGINE",
            Self::OrbitalHook => "ORBITAL HOOK",
            Self::ReflectorNova => "REFLECTOR NOVA",
            Self::ReaperHarvest => "REAPER HARVEST",
            // Relics
            Self::GlassCannon => "GLASS CANNON",
            Self::VampiricOverclock => "VAMPIRIC OVERCLOCK",
            Self::VolatileBlood => "VOLATILE BLOOD",
            Self::KineticOverload => "KINETIC OVERLOAD",
            Self::TitanShackles => "TITAN SHACKLES",
            Self::BloodContract => "BLOOD CONTRACT",
            Self::OverclockedCore => "OVERCLOCKED CORE",
            Self::GravityInverter => "GRAVITY INVERTER",
            Self::ShatterCurse => "SHATTER CURSE",
            Self::BerserkerEngine => "BERSERKER ENGINE",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::SuperElasticity => "BOUNCE",
            Self::DominoMultiplier => "DOMINO",
            Self::ZeroFriction => "SLIDE",
            Self::RicochetAccelerator => "ACCEL",
            Self::ImplosionSlam => "IMPLODE",
            Self::KineticAftershock => "SHOCK",
            Self::SeismicTremor => "TREMOR",
            Self::CraterQuake => "CRATER",
            Self::GrappleDetonator => "HOOK",
            Self::MagneticTether => "TETHER",
            Self::VortexPull => "VORTEX",
            Self::SkyhookMomentum => "SKYHOOK",
            Self::AegisCounter => "AEGIS",
            Self::MirrorPlating => "MIRROR",
            Self::RiposteOvercharge => "RIPOSTE",
            Self::DeflectorField => "DEFLECT",
            Self::OverweightDash => "RAM",
            Self::OverclockedThrusters => "DASH+",
            Self::SlipstreamBoost => "SLIP",
            Self::KineticCharge => "CHARGE",
            Self::BloodSiphon => "SIPHON",
            Self::ExecutionerRush => "RUSH",
            Self::SanguineBurst => "SANGUINE",
            Self::MercilessHarvest => "HARVEST",
            Self::PinballNova => "EVO:PINBALL",
            Self::CrimsonJuggernaut => "EVO:JUGGER",
            Self::SingularityTether => "EVO:SINGULAR",
            Self::FrictionlessAvalanche => "EVO:AVALANCHE",
            Self::SonicBoom => "EVO:SONIC",
            Self::HyperRicochet => "EVO:HYPER",
            Self::TectonicCataclysm => "EVO:TECTONIC",
            Self::EventHorizon => "EVO:HORIZON",
            Self::AegisTempest => "EVO:TEMPEST",
            Self::PhantomVelocity => "EVO:PHANTOM",
            Self::BloodEngine => "EVO:BLOODENG",
            Self::OrbitalHook => "EVO:ORBITAL",
            Self::ReflectorNova => "EVO:REFLECT",
            Self::ReaperHarvest => "EVO:REAPER",
            Self::GlassCannon => "RELIC:GLASS",
            Self::VampiricOverclock => "RELIC:VAMP",
            Self::VolatileBlood => "RELIC:VOLATILE",
            Self::KineticOverload => "RELIC:OVERLOAD",
            Self::TitanShackles => "RELIC:TITAN",
            Self::BloodContract => "RELIC:CONTRACT",
            Self::OverclockedCore => "RELIC:OVERCORE",
            Self::GravityInverter => "☠LOWG",
            Self::ShatterCurse => "☠CURSE",
            Self::BerserkerEngine => "☠BERSERK",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::SuperElasticity => {
                "Launched enemies rebound off walls +1 time at 115% speed before shattering."
            }
            Self::DominoMultiplier => {
                "Each chain-reaction collision boosts transferred knockback velocity (diminishing, up to 1.8x)."
            }
            Self::ZeroFriction => {
                "Launched enemies glide across the floor with near-zero friction like hockey pucks."
            }
            Self::RicochetAccelerator => {
                "Wall bounces & Pinball Bumpers boost knockback & Boss wall-slam damage by +18% (diminishing)."
            }
            Self::ImplosionSlam => {
                "Meteor Slam & Overdrive create a 0.35s gravity pull before blasting outward."
            }
            Self::KineticAftershock => {
                "Wall shatters trigger a secondary radial shockwave launching nearby enemies (max chain depth 3)."
            }
            Self::SeismicTremor => {
                "+18% Meteor Slam blast radius and +15% slam knockback velocity (diminishing)."
            }
            Self::CraterQuake => {
                "Meteor Slam leaves a concussive ring that shatters shields and cracks Brute armor."
            }
            Self::GrappleDetonator => {
                "Arriving at a Grapple target detonates a kinetic shockwave blast."
            }
            Self::MagneticTether => {
                "-14% Grapple cooldown (floor 50%) and +8m Grapple lock-on range."
            }
            Self::VortexPull => {
                "Grapple arrival pulls nearby enemies within 8m inward and staggers them."
            }
            Self::SkyhookMomentum => {
                "Grapple arrival restores +1 Dash charge and boosts upward launch lift."
            }
            Self::AegisCounter => {
                "+22% Parry knockback, +18% Boss parry damage, and wider deflection cone."
            }
            Self::MirrorPlating => {
                "Successful Parries restore +8 HP & +10 Kinetic Armor (1s CD) and trigger a 6m parry ring."
            }
            Self::RiposteOvercharge => {
                "Parries award +2 Overdrive charge and +100 bonus Style points."
            }
            Self::DeflectorField => {
                "Reflected mortar shells detonate at +35% radius and deal +30% Boss damage."
            }
            Self::OverweightDash => {
                "Dashing plows through Swarmers at lethal knockback speed and staggers Brutes."
            }
            Self::OverclockedThrusters => {
                "+1 Max Dash Charge and -14% Dash recharge cooldown (0.65s floor)."
            }
            Self::SlipstreamBoost => {
                "+9% base movement speed and +10% directional Dash burst velocity (diminishing)."
            }
            Self::KineticCharge => {
                "Dashing empowers your next Heavy Strike with +18% speed and +16% Boss damage."
            }
            Self::BloodSiphon => {
                "+18 Max HP (diminishing), instant heal, and +45% shard magnet radius (32m cap)."
            }
            Self::ExecutionerRush => {
                "Glory Kills trigger 3.2s Blood Frenzy speed boost and refill +1 Dash charge."
            }
            Self::SanguineBurst => {
                "Glory Kills unleash a 7.2m crimson shockwave staggering nearby enemies."
            }
            Self::MercilessHarvest => {
                "Glory Kills grant +35% bonus XP, +3 Scrap Cells, and +5 bonus HP (diminishing)."
            }
            // Synergies
            Self::PinballNova => {
                "EVOLUTION (Super-Elasticity + Aftershock): Wall bounces blast a radial nova and add +1 bounce."
            }
            Self::CrimsonJuggernaut => {
                "EVOLUTION (Blood Siphon + Overweight Dash): Dash plows heal +4 HP (0.85s CD), add +6 Armor & shatter shields."
            }
            Self::SingularityTether => {
                "EVOLUTION (Implosion Slam + Grapple Detonator): Grapple arrival spawns a gravity vortex that implodes crowds."
            }
            Self::FrictionlessAvalanche => {
                "EVOLUTION (Domino Multiplier + Zero Friction): Sliding foes accelerate across floors with +28% chain velocity."
            }
            Self::SonicBoom => {
                "EVOLUTION (Overclocked Thrusters + Kinetic Aftershock): Directional Dashes detonate a 6.0m shockwave behind you."
            }
            Self::HyperRicochet => {
                "EVOLUTION (Super-Elasticity + Ricochet Accelerator): +2 wall bounces & bounces arc shockwaves into nearby foes."
            }
            Self::TectonicCataclysm => {
                "EVOLUTION (Seismic Tremor + Crater Quake): Meteor Slams unleash a 14m double-wave seismic eruption."
            }
            Self::EventHorizon => {
                "EVOLUTION (Vortex Pull + Implosion Slam): Gravity implosions pull from 1.45x range and inflict heavy Boss stagger."
            }
            Self::AegisTempest => {
                "EVOLUTION (Aegis Counter + Mirror Plating): Every Parry unleashes a 9.5m shockwave, +12 Armor & reflects mortars."
            }
            Self::PhantomVelocity => {
                "EVOLUTION (Slipstream Boost + Overclocked Thrusters): Dashing resets punch cooldown and boosts move speed +12%."
            }
            Self::BloodEngine => {
                "EVOLUTION (Executioner Rush + Sanguine Burst): Glory Kills refund 35% of [Q] cooldown and grant +3 Overdrive charge."
            }
            Self::OrbitalHook => {
                "EVOLUTION (Magnetic Tether + Skyhook Momentum): Grappling enemies slams them downward into a crater shockwave."
            }
            Self::ReflectorNova => {
                "EVOLUTION (Riposte Overcharge + Deflector Field): Every Parry grants +50% Overdrive charge & empowered reflect blast."
            }
            Self::ReaperHarvest => {
                "EVOLUTION (Merciless Harvest + Blood Siphon): Every 5th shatter heals +10 HP, +8 Armor & bursts bonus Scrap Cells."
            }
            // Cursed Relics
            Self::GlassCannon => {
                "RELIC: -30% Max HP, but +38% offense power & Boss damage and +45% Score multiplier."
            }
            Self::VampiricOverclock => {
                "RELIC: Steady -2.0 HP/s bleed (stops at 10 HP), but +1 bonus Overdrive charge per kill & +10 GK HP."
            }
            Self::VolatileBlood => {
                "RELIC: Taking damage unleashes an 8.5m blast; 30% of non-chained shatters explode like Volatile Orbs."
            }
            Self::KineticOverload => {
                "RELIC: -22% Dash & [Q] cooldowns (respects floors), but enemies move +18% faster."
            }
            Self::TitanShackles => {
                "RELIC: -14% move speed, but +42% knockback power, +30 Max HP & instant shield break."
            }
            Self::BloodContract => {
                "RELIC: Standard Health Shards disabled, but Glory Kills heal +18 bonus HP & Scrap/Score +45%."
            }
            Self::OverclockedCore => {
                "RELIC: Take +25% incoming damage, but Overdrive charges +50% faster."
            }
            Self::GravityInverter => {
                "RELIC: Permanent Low-G + +28% aerial knockback & slam speed, +35% Score multiplier."
            }
            Self::ShatterCurse => {
                "RELIC: Enemies deal +22% damage, but direct wall shatters trigger a 7.2m chain aftershock."
            }
            Self::BerserkerEngine => {
                "RELIC: Punch whiffs cost 2 HP (down to 10 HP), but -20% punch cooldown & +28% Boss damage."
            }
        }
    }

