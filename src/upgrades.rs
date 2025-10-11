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

    pub fn stat_delta(self) -> &'static str {
        match self {
            Self::SuperElasticity => "+1 WALL BOUNCE  •  115% REBOUND VEL",
            Self::DominoMultiplier => "+25% CHAIN VELOCITY PER COLLISION",
            Self::ZeroFriction => "NEAR-ZERO FLOOR FRICTION ON LAUNCH",
            Self::RicochetAccelerator => "+25% BOUNCE & WALL-SLAM DAMAGE",
            Self::ImplosionSlam => "0.35s GRAVITY VORTEX ON SLAM / OVERDRIVE",
            Self::KineticAftershock => "+4.8m RADIAL SHOCKWAVE ON SHATTER",
            Self::SeismicTremor => "+25% SLAM RADIUS  •  +20% SLAM SPEED",
            Self::CraterQuake => "SLAM SHATTERS SHIELDS & LAUNCHES BRUTES",
            Self::GrappleDetonator => "FREE 6.5m SHOCKWAVE ON GRAPPLE ARRIVAL",
            Self::MagneticTether => "-20% GRAPPLE CD  •  +10m RANGE",
            Self::VortexPull => "8m INWARD PULL ON GRAPPLE ARRIVAL",
            Self::SkyhookMomentum => "+1 DASH CHARGE ON GRAPPLE ARRIVAL",
            Self::AegisCounter => "+35% PARRY FORCE  •  +30% BOSS PARRY DMG",
            Self::MirrorPlating => "+12 HP & 6m RING ON PARRY",
            Self::RiposteOvercharge => "+2 OVERDRIVE  •  +100 STYLE ON PARRY",
            Self::DeflectorField => "+50% REFLECTED MORTAR BLAST & BOSS DMG",
            Self::OverweightDash => "DASH LAUNCHES SWARMERS  •  STAGGERS BRUTES",
            Self::OverclockedThrusters => "+1 MAX DASH  •  -20% COOLDOWN",
            Self::SlipstreamBoost => "+12% MOVE SPEED  •  +14% DASH SPEED",
            Self::KineticCharge => "+25% NEXT STRIKE SPEED AFTER DASH",
            Self::BloodSiphon => "+25 MAX HP  •  +35 HEAL  •  2x MAGNET",
            Self::ExecutionerRush => "3.5s FRENZY + 1 DASH ON GLORY KILL",
            Self::SanguineBurst => "7.5m STAGGER WAVE ON GLORY KILL",
            Self::MercilessHarvest => "+50% XP  •  +3 SCRAP  •  +10 HP ON GK",
            Self::PinballNova => "WALL BOUNCE NOVA  •  +1 BONUS BOUNCE",
            Self::CrimsonJuggernaut => "DASH HEALS +8 HP  •  LAUNCHES BRUTES",
            Self::SingularityTether => "GRAPPLE SPAWNS GRAVITY SINGULARITY",
            Self::FrictionlessAvalanche => "FLOOR SLIDE ACCEL  •  +40% CHAIN VELOCITY",
            Self::SonicBoom => "6.5m KINETIC SHOCKWAVE ON EVERY DASH",
            Self::HyperRicochet => "+2 BOUNCES  •  ARC LIGHTNING ON BOUNCE",
            Self::TectonicCataclysm => "16m DOUBLE-WAVE SEISMIC METEOR SLAM",
            Self::EventHorizon => "1.6x IMPLOSION PULL  •  AUTO-STAGGER BOSS",
            Self::AegisTempest => "11m PARRY SHOCKWAVE  •  AUTO-REFLECT",
            Self::PhantomVelocity => "DASH RESETS PUNCH CD  •  +15% SPEED",
            Self::BloodEngine => "GLORY KILL: -50% [Q] CD  •  +4 OVERDRIVE",
            Self::OrbitalHook => "GRAPPLE CRATER SLAM ON ENEMY ARRIVAL",
            Self::ReflectorNova => "PARRY INSTANTLY FILLS 100% OVERDRIVE",
            Self::ReaperHarvest => "EVERY 5TH SHATTER: +15 HP & SCRAP BURST",
            Self::GlassCannon => "-30% MAX HP  •  +55% POWER  •  +50% SCORE",
            Self::VampiricOverclock => "-1.8 HP/s  •  2x OVERDRIVE  •  +15 GK HEAL",
            Self::VolatileBlood => "RETALIATION BLAST  •  40% ORB SHATTERS",
            Self::KineticOverload => "-35% DASH & [Q] CD  •  +20% ENEMY SPEED",
            Self::TitanShackles => "-14% SPEED  •  +80% POWER  •  +45 MAX HP",
            Self::BloodContract => "NO HEALTH SHARDS  •  +40 GK HP  •  +45% SCORE",
            Self::OverclockedCore => "+25% DMG TAKEN  •  2x OVERDRIVE RATE",
            Self::GravityInverter => "PERMANENT LOW-G  •  +40% AIR POWER  •  +35% SCORE",
            Self::ShatterCurse => "+20% ENEMY DMG  •  8.5m ALL-SHATTER NOVA",
            Self::BerserkerEngine => "WHIFF -2 HP  •  -30% PUNCH CD  •  +40% BOSS DMG",
        }
    }

    pub fn rarity(self) -> UpgradeRarity {
        match self {
            Self::OverclockedThrusters
            | Self::BloodSiphon
            | Self::DominoMultiplier
            | Self::SeismicTremor
            | Self::MagneticTether
            | Self::AegisCounter
            | Self::SlipstreamBoost
            | Self::MercilessHarvest => UpgradeRarity::Common,

            Self::ZeroFriction
            | Self::OverweightDash
            | Self::KineticAftershock
            | Self::RicochetAccelerator
            | Self::CraterQuake
            | Self::MirrorPlating
            | Self::KineticCharge
            | Self::ExecutionerRush => UpgradeRarity::Uncommon,

            Self::SuperElasticity
            | Self::ImplosionSlam
            | Self::GrappleDetonator
            | Self::VortexPull
            | Self::SkyhookMomentum
            | Self::RiposteOvercharge
            | Self::DeflectorField
            | Self::SanguineBurst => UpgradeRarity::Rare,

            Self::PinballNova
            | Self::CrimsonJuggernaut
            | Self::SingularityTether
            | Self::FrictionlessAvalanche
            | Self::SonicBoom
            | Self::HyperRicochet
            | Self::TectonicCataclysm
            | Self::EventHorizon
            | Self::AegisTempest
            | Self::PhantomVelocity
            | Self::BloodEngine
            | Self::OrbitalHook
            | Self::ReflectorNova
            | Self::ReaperHarvest => UpgradeRarity::Synergy,

            Self::GlassCannon
            | Self::VampiricOverclock
            | Self::VolatileBlood
            | Self::KineticOverload
            | Self::TitanShackles
            | Self::BloodContract
            | Self::OverclockedCore
            | Self::GravityInverter
            | Self::ShatterCurse
            | Self::BerserkerEngine => UpgradeRarity::Cursed,
        }
    }

    pub fn max_stacks(self) -> u8 {
        match self {
            Self::SuperElasticity | Self::OverclockedThrusters => 3,
            Self::ZeroFriction => 2,
            id if matches!(id.rarity(), UpgradeRarity::Synergy | UpgradeRarity::Cursed) => 1,
            _ => 4,
        }
    }

    pub fn synergy_parents(self) -> Option<(UpgradeId, UpgradeId)> {
        match self {
            Self::PinballNova => Some((UpgradeId::SuperElasticity, UpgradeId::KineticAftershock)),
            Self::CrimsonJuggernaut => Some((UpgradeId::BloodSiphon, UpgradeId::OverweightDash)),
            Self::SingularityTether => Some((UpgradeId::ImplosionSlam, UpgradeId::GrappleDetonator)),
            Self::FrictionlessAvalanche => Some((UpgradeId::DominoMultiplier, UpgradeId::ZeroFriction)),
            Self::SonicBoom => Some((UpgradeId::OverclockedThrusters, UpgradeId::KineticAftershock)),
            Self::HyperRicochet => Some((UpgradeId::SuperElasticity, UpgradeId::RicochetAccelerator)),
            Self::TectonicCataclysm => Some((UpgradeId::SeismicTremor, UpgradeId::CraterQuake)),
            Self::EventHorizon => Some((UpgradeId::VortexPull, UpgradeId::ImplosionSlam)),
            Self::AegisTempest => Some((UpgradeId::AegisCounter, UpgradeId::MirrorPlating)),
            Self::PhantomVelocity => Some((UpgradeId::SlipstreamBoost, UpgradeId::OverclockedThrusters)),
            Self::BloodEngine => Some((UpgradeId::ExecutionerRush, UpgradeId::SanguineBurst)),
            Self::OrbitalHook => Some((UpgradeId::MagneticTether, UpgradeId::SkyhookMomentum)),
            Self::ReflectorNova => Some((UpgradeId::RiposteOvercharge, UpgradeId::DeflectorField)),
            Self::ReaperHarvest => Some((UpgradeId::MercilessHarvest, UpgradeId::BloodSiphon)),
            _ => None,
        }
    }

    /// ~60% of the 30 new expansion upgrades/synergies/relics are gated behind Codex milestones!
    /// All 18 original upgrades remain unlocked by default.
    pub fn required_milestone(self) -> Option<CodexMilestoneId> {
        match self {
            Self::RicochetAccelerator => Some(CodexMilestoneId::FirstShatters),
            Self::SeismicTremor => Some(CodexMilestoneId::CenturySlayer),
            Self::CraterQuake => Some(CodexMilestoneId::DominoChain6),
            Self::SlipstreamBoost => Some(CodexMilestoneId::StyleRankA),
            Self::AegisCounter => Some(CodexMilestoneId::ParryApprentice),
            Self::MirrorPlating => Some(CodexMilestoneId::ParryVirtuoso),
            Self::ExecutionerRush => Some(CodexMilestoneId::Executioner10),
            Self::KineticCharge => Some(CodexMilestoneId::PinBreakSurvivor),
            Self::SanguineBurst => Some(CodexMilestoneId::EliteHunter),
            Self::VortexPull => Some(CodexMilestoneId::SplitterShatterer),
            Self::MercilessHarvest => Some(CodexMilestoneId::ScrapCollector),
            Self::MagneticTether => Some(CodexMilestoneId::ForgeApprentice),
            Self::SkyhookMomentum => Some(CodexMilestoneId::ArmoryInvestor),
            Self::RiposteOvercharge => Some(CodexMilestoneId::OverclockTier1),
            Self::DeflectorField => Some(CodexMilestoneId::OverclockTier3),
            // New Synergies
            Self::HyperRicochet => Some(CodexMilestoneId::FoundryReaper),
            Self::TectonicCataclysm => Some(CodexMilestoneId::DominoChain12),
            Self::PhantomVelocity => Some(CodexMilestoneId::StyleRankS),
            Self::AegisTempest => Some(CodexMilestoneId::ParryLegend),
            Self::BloodEngine => Some(CodexMilestoneId::Executioner35),
            Self::EventHorizon => Some(CodexMilestoneId::PhaserHunter),
            Self::ReaperHarvest => Some(CodexMilestoneId::ScrapMagnate),
            Self::OrbitalHook => Some(CodexMilestoneId::ForgeMaster),
            Self::ReflectorNova => Some(CodexMilestoneId::OverclockTier5),
            // New Cursed Relics
            Self::BerserkerEngine => Some(CodexMilestoneId::StyleRankRicochet),
            Self::TitanShackles => Some(CodexMilestoneId::PinBreakMaster),
            Self::OverclockedCore => Some(CodexMilestoneId::EliteBane),
            Self::ShatterCurse => Some(CodexMilestoneId::BossHunter15),
            Self::GravityInverter => Some(CodexMilestoneId::OverclockTier8),
            Self::BloodContract => Some(CodexMilestoneId::OverclockTier10),
            _ => None,
        }
    }

    pub fn is_unlocked(self, records: &PlayerRecords) -> bool {
        match self.required_milestone() {
            Some(m) => records.is_milestone_unlocked(m),
            None => true,
        }
    }
}

#[derive(Resource, Reflect, Clone, Debug)]
#[reflect(Resource)]
pub struct ActiveUpgrades {
    pub counts: [u8; UPGRADE_COUNT],
    pub relic_attunement_mult: f32,
}

impl Default for ActiveUpgrades {
    fn default() -> Self {
        Self {
            counts: [0; UPGRADE_COUNT],
            relic_attunement_mult: 1.0,
        }
    }
}

impl ActiveUpgrades {
    pub fn reset(&mut self) {
        self.counts = [0; UPGRADE_COUNT];
        self.relic_attunement_mult = 1.0;
    }

    #[inline]
    pub fn count(&self, id: UpgradeId) -> u8 {
        self.counts[id as usize]
    }

    #[inline]
    pub fn has(&self, id: UpgradeId) -> bool {
        self.counts[id as usize] > 0
    }

    pub fn is_synergy_unlocked(&self, id: UpgradeId) -> bool {
        if self.count(id) >= id.max_stacks() {
            return false;
        }
        if let Some((a, b)) = id.synergy_parents() {
            self.count(a) > 0 && self.count(b) > 0
        } else {
            false
        }
    }

    pub fn apply(
        &mut self,
        id: UpgradeId,
        player: Option<&mut Player>,
        health: Option<&mut PlayerHealth>,
    ) {
        let slot = &mut self.counts[id as usize];
        if *slot < id.max_stacks() {
            *slot += 1;
        }

        let p_cfg = crate::balance::PlayerBalance::default();
        let h_cfg = crate::balance::HealingBalance::default();
        let new_count = self.counts[id as usize];

        match id {
            UpgradeId::OverclockedThrusters => {
                if let Some(p) = player {
                    p.max_dash_charges = p.max_dash_charges.saturating_add(1).min(5);
                    p.dash_charges = p.max_dash_charges;
                    p.dash_cooldown =
                        (p.dash_cooldown * 0.86).max(p_cfg.min_dash_cooldown_secs);
                }
            }
            UpgradeId::MagneticTether => {
                if let Some(p) = player {
                    p.grapple_cd_mult =
                        (p.grapple_cd_mult * 0.86).max(p_cfg.min_grapple_cd_mult);
                }
            }
            UpgradeId::BloodSiphon => {
                if let Some(hp) = health {
                    let decay = 0.78f32.powi((new_count.saturating_sub(1)) as i32);
                    let add_hp = (h_cfg.blood_siphon_base_max_hp * decay).round();
                    let heal_amt = (h_cfg.blood_siphon_base_heal * decay).round();
                    hp.max += add_hp;
                    hp.heal(heal_amt);
                }
            }
            UpgradeId::GlassCannon => {
                if let Some(hp) = health {
                    hp.max = (hp.max * 0.70).max(1.0);
                    hp.current = hp.current.min(hp.max);
                }
            }
            UpgradeId::TitanShackles => {
                if let Some(hp) = health {
                    hp.max += 30.0;
                    hp.heal(25.0);
                    hp.add_armor(15.0);
                }
            }
            UpgradeId::KineticOverload => {
                if let Some(p) = player {
                    p.dash_cooldown =
                        (p.dash_cooldown * 0.78).max(p_cfg.min_dash_cooldown_secs);
                    p.ability_max_cooldown =
                        (p.ability_max_cooldown * 0.78).max(p_cfg.min_ability_cooldown_secs);
                    p.ability_cooldown = p.ability_cooldown.min(p.ability_max_cooldown);
                }
            }
            _ => {}
        }
    }

    /// Mid-Run Forge helper: upgrades an owned base card by +1 stack (returns upgraded ID).
    pub fn upgrade_random_owned(
        &mut self,
        player: Option<&mut Player>,
        health: Option<&mut PlayerHealth>,
    ) -> Option<UpgradeId> {
        let candidates: Vec<UpgradeId> = BASE_UPGRADES
            .iter()
            .copied()
            .filter(|&id| {
                let c = self.count(id);
                c > 0 && c < id.max_stacks()
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let chosen = candidates[fastrand::usize(0..candidates.len())];
        self.apply(chosen, player, health);
        Some(chosen)
    }

    pub const MAX_EFFECTIVE_WALL_BOUNCES: u8 = 3;

    pub fn max_wall_bounces(&self) -> u8 {
        self.count(UpgradeId::SuperElasticity)
            .saturating_add(self.count(UpgradeId::PinballNova))
            .saturating_add(self.count(UpgradeId::HyperRicochet) * 2)
    }

    /// Effective bounces capped at 3 so launched enemies never ping-pong endlessly.
    pub fn effective_wall_bounces(&self) -> u8 {
        self.max_wall_bounces().min(Self::MAX_EFFECTIVE_WALL_BOUNCES)
    }

    /// Excess bounce stacks beyond 3 convert into explosive Pinball shockwave radius & ricochet homing.
    pub fn excess_wall_bounces(&self) -> u8 {
        self.max_wall_bounces()
            .saturating_sub(Self::MAX_EFFECTIVE_WALL_BOUNCES)
    }

    /// +25% Pinball Shockwave Radius per excess wall-bounce stack beyond 3.
    pub fn pinball_shockwave_radius_mult(&self) -> f32 {
        1.0 + (self.excess_wall_bounces() as f32) * 0.25
    }

    /// 45% base ricochet homing blend toward nearest live enemy, boosted +30% per excess stack beyond 3.
    pub fn ricochet_homing_blend(&self) -> f32 {
        (0.45 * (1.0 + (self.excess_wall_bounces() as f32) * 0.30)).clamp(0.45, 0.90)
    }

    pub fn domino_velocity_mult(&self, chain_depth: u32) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let stack_bonus = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::DominoMultiplier),
            0.14,
            0.72,
        );
        let depth = chain_depth.clamp(1, cfg.max_domino_chain_counted) as f32;
        let mut mult = 1.0 + stack_bonus * (1.0 + (depth - 1.0) * 0.45);
        if self.has(UpgradeId::FrictionlessAvalanche) {
            mult += 0.28 * self.relic_attunement_mult;
        }
        mult.min(cfg.max_domino_velocity_mult)
    }

    pub fn magnet_radius(&self) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let bonus = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::BloodSiphon),
            0.45,
            0.70,
        );
        (14.0 * (1.0 + bonus)).min(cfg.max_magnet_radius_m)
    }

    /// Additive run-level knockback / kinetic offense bonus (before soft-cap).
    pub fn run_power_bonus(&self) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let att = self.relic_attunement_mult.clamp(1.0, 1.20);
        let mut bonus = 0.0;
        if self.has(UpgradeId::GlassCannon) {
            bonus += cfg.glass_cannon_power_bonus * att;
        }
        if self.has(UpgradeId::TitanShackles) {
            bonus += cfg.titan_shackles_power_bonus * att;
        }
        bonus
    }

    /// Additive run-level Boss damage bonus (before soft-cap).
    pub fn run_boss_damage_bonus(&self) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let att = self.relic_attunement_mult.clamp(1.0, 1.20);
        let mut bonus = self.run_power_bonus();
        if self.has(UpgradeId::BerserkerEngine) {
            bonus += cfg.berserker_boss_bonus * att;
        }
        bonus
    }

    /// Controlled knockback/force power multiplier (soft-capped via `BalanceConfig`).
    pub fn power_mult(&self) -> f32 {
        let cfg = crate::balance::BalanceConfig::default();
        cfg.compute_power_mult(0.0, self.run_power_bonus())
    }

    /// Controlled knockback/force power multiplier including character identity bonus.
    pub fn power_mult_for_char(&self, character: crate::state::CharacterId) -> f32 {
        let cfg = crate::balance::BalanceConfig::default();
        cfg.compute_power_mult(character.power_bonus(), self.run_power_bonus())
    }

    /// Controlled Boss damage multiplier (soft-capped via `BalanceConfig`, no multi-layer explosion).
    pub fn boss_damage_mult(&self) -> f32 {
        let cfg = crate::balance::BalanceConfig::default();
        cfg.compute_boss_damage_mult(0.0, 0.0, self.run_boss_damage_bonus(), 0.0)
    }

    /// Complete controlled Boss damage multiplier integrating character, gauntlet mod, run upgrades,
    /// and situational triggers (parry, kinetic charge, aerial) inside one soft-capped pipeline.
    pub fn boss_damage_mult_full(
        &self,
        character: crate::state::CharacterId,
        gauntlet_mod: crate::state::GauntletModId,
        situational_bonus: f32,
    ) -> f32 {
        let cfg = crate::balance::BalanceConfig::default();
        cfg.compute_boss_damage_mult(
            character.boss_damage_bonus(),
            gauntlet_mod.boss_damage_bonus(),
            self.run_boss_damage_bonus(),
            situational_bonus,
        )
    }

    pub fn aegis_parry_kb_mult(&self) -> f32 {
        1.0 + crate::balance::diminishing_stack_sum(self.count(UpgradeId::AegisCounter), 0.22, 0.65)
    }

    pub fn aegis_boss_parry_bonus(&self) -> f32 {
        crate::balance::diminishing_stack_sum(self.count(UpgradeId::AegisCounter), 0.18, 0.65)
    }

    pub fn deflector_mortar_radius_mult(&self) -> f32 {
        1.0 + crate::balance::diminishing_stack_sum(self.count(UpgradeId::DeflectorField), 0.35, 0.65)
            .min(0.85)
    }

    pub fn deflector_mortar_boss_mult(&self) -> f32 {
        1.0 + crate::balance::diminishing_stack_sum(self.count(UpgradeId::DeflectorField), 0.30, 0.65)
            .min(0.75)
    }

    pub fn kinetic_charge_speed_bonus(&self) -> f32 {
        let count = self.count(UpgradeId::KineticCharge);
        if count > 0 {
            crate::balance::diminishing_stack_sum(count, 0.18, 0.70)
        } else if self.has(UpgradeId::PhantomVelocity) {
            0.14
        } else {
            0.0
        }
    }

    pub fn kinetic_charge_boss_bonus(&self) -> f32 {
        let count = self.count(UpgradeId::KineticCharge);
        if count > 0 {
            crate::balance::diminishing_stack_sum(count, 0.16, 0.70)
        } else {
            0.0
        }
    }

    pub fn move_speed_mult(&self) -> f32 {
        let p_cfg = crate::balance::PlayerBalance::default();
        let slip = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::SlipstreamBoost),
            0.09,
            0.70,
        );
        let mut m = 1.0 + slip;
        if self.has(UpgradeId::PhantomVelocity) {
            m += 0.12;
        }
        if self.has(UpgradeId::TitanShackles) {
            m *= 0.86;
        }
        m.clamp(0.70, p_cfg.max_move_speed_mult)
    }

    pub fn dash_speed_mult(&self) -> f32 {
        let p_cfg = crate::balance::PlayerBalance::default();
        let slip = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::SlipstreamBoost),
            0.10,
            0.70,
        );
        (1.0 + slip).min(p_cfg.max_dash_speed_mult)
    }

    pub fn punch_cd_mult(&self) -> f32 {
        if self.has(UpgradeId::BerserkerEngine) {
            0.80
        } else {
            1.0
        }
    }

    pub fn slam_radius_mult(&self) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let tremor = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::SeismicTremor),
            0.18,
            0.70,
        );
        let mut m = 1.0 + tremor;
        if self.has(UpgradeId::TectonicCataclysm) {
            m += 0.28;
        }
        m.min(cfg.max_slam_radius_mult)
    }

    pub fn slam_speed_mult(&self) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let tremor = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::SeismicTremor),
            0.15,
            0.70,
        );
        let mut m = 1.0 + tremor;
        if self.has(UpgradeId::GravityInverter) {
            m += 0.28;
        }
        m.min(cfg.max_slam_speed_mult)
    }

    pub fn grapple_range_bonus(&self) -> f32 {
        crate::balance::diminishing_stack_sum(self.count(UpgradeId::MagneticTether), 8.0, 0.75)
    }

    pub fn bounce_damage_mult(&self) -> f32 {
        let cfg = crate::balance::PowerScalingBalance::default();
        let bonus = crate::balance::diminishing_stack_sum(
            self.count(UpgradeId::RicochetAccelerator),
            0.18,
            0.70,
        );
        (1.0 + bonus).min(cfg.max_bounce_damage_mult)
    }

    pub fn incoming_damage_mult(&self) -> f32 {
        let mut m = 1.0;
        if self.has(UpgradeId::OverclockedCore) {
            m *= 1.25;
        }
        if self.has(UpgradeId::ShatterCurse) {
            m *= 1.22;
        }
        m
    }

    pub fn score_mult(&self) -> f32 {
        let mut m = 1.0;
        if self.has(UpgradeId::GlassCannon) {
            m *= 1.45;
        }
        if self.has(UpgradeId::BloodContract) {
            m *= 1.45;
        }
        if self.has(UpgradeId::GravityInverter) {
            m *= 1.35;
        }
        m
    }

    pub fn enemy_speed_mult(&self) -> f32 {
        if self.has(UpgradeId::KineticOverload) {
            1.18
        } else {
            1.0
        }
    }

    pub fn active_list(&self) -> Vec<(UpgradeId, u8)> {
        ALL_UPGRADES
            .iter()
            .filter_map(|&id| {
                let c = self.count(id);
                (c > 0).then_some((id, c))
            })
            .collect()
    }
}

#[derive(Resource, Default, Debug)]
pub struct PendingUpgradeDraft {
    pub choices: Vec<UpgradeId>,
    pub rerolls_remaining: u8,
    pub banishes_remaining: u8,
    pub card_slots: usize,
    pub banished: Vec<UpgradeId>,
    pub is_relic_draft: bool,
    pub draft_title: String,
    pub draft_version: u32,
}

impl PendingUpgradeDraft {
    #[cfg(feature = "dev")]
    pub fn reset_for_new_run(&mut self, starting_rerolls: u8) {
        self.reset_for_new_run_with_meta(starting_rerolls, 2, 3);
    }

    pub fn reset_for_new_run_with_meta(
        &mut self,
        starting_rerolls: u8,
        starting_banishes: u8,
        card_slots: usize,
    ) {
        self.choices.clear();
        self.rerolls_remaining = starting_rerolls;
        self.banishes_remaining = starting_banishes;
        self.card_slots = card_slots.clamp(3, 4);
        self.banished.clear();
        self.is_relic_draft = false;
        self.draft_title.clear();
        self.draft_version = 0;
    }

    #[cfg(feature = "dev")]
    pub fn roll(&mut self, active: &ActiveUpgrades) {
        self.roll_with_records(active, None);
    }

    pub fn roll_with_records(&mut self, active: &ActiveUpgrades, records: Option<&PlayerRecords>) {
        self.is_relic_draft = false;
        self.draft_title = "SELECT MODULE".into();
        self.roll_standard_internal(active, records);
        self.draft_version = self.draft_version.wrapping_add(1);
    }

    pub fn roll_relics_with_records(
        &mut self,
        active: &ActiveUpgrades,
        records: Option<&PlayerRecords>,
        title: &str,
    ) {
        self.is_relic_draft = true;
        self.draft_title = title.into();
        self.choices.clear();

        let is_ok = |id: UpgradeId| records.is_none_or(|r| id.is_unlocked(r));

        let mut pool: Vec<(UpgradeId, u32)> = CURSED_RELICS
            .iter()
            .filter(|&&id| {
                is_ok(id) && active.count(id) < id.max_stacks() && !self.banished.contains(&id)
            })
            .map(|&id| (id, 80))
            .collect();

        for &syn in &SYNERGY_UPGRADES {
            if is_ok(syn) && active.is_synergy_unlocked(syn) && !self.banished.contains(&syn) {
                pool.push((syn, 90));
            }
        }
        let target_slots = self.card_slots.clamp(3, 4);
        if pool.len() < target_slots {
            for &id in &BASE_UPGRADES {
                if is_ok(id)
                    && id.rarity() == UpgradeRarity::Rare
                    && active.count(id) < id.max_stacks()
                    && !self.banished.contains(&id)
                {
                    pool.push((id, 30));
                }
            }
        }
        if pool.len() < target_slots {
            for &id in &BASE_UPGRADES {
                if is_ok(id)
                    && !pool.iter().any(|(x, _)| *x == id)
                    && active.count(id) < id.max_stacks()
                {
                    pool.push((id, 20));
                }
            }
        }

        self.pick_weighted(pool, target_slots);
        self.draft_version = self.draft_version.wrapping_add(1);
    }

    #[cfg(feature = "dev")]
    pub fn reroll(&mut self, active: &ActiveUpgrades) -> bool {
        self.reroll_with_records(active, None)
    }

    pub fn reroll_with_records(
        &mut self,
        active: &ActiveUpgrades,
        records: Option<&PlayerRecords>,
    ) -> bool {
        if self.rerolls_remaining == 0 {
            return false;
        }
        self.rerolls_remaining -= 1;
        if self.is_relic_draft {
            let title = self.draft_title.clone();
            self.roll_relics_with_records(active, records, &title);
        } else {
            self.roll_with_records(active, records);
        }
        true
    }

    #[cfg(feature = "dev")]
    pub fn banish_choice(&mut self, index: usize, active: &ActiveUpgrades) -> bool {
        self.banish_choice_with_records(index, active, None)
    }

    pub fn banish_choice_with_records(
        &mut self,
        index: usize,
        active: &ActiveUpgrades,
        records: Option<&PlayerRecords>,
    ) -> bool {
        if self.banishes_remaining == 0 {
            return false;
        }
        let Some(&id) = self.choices.get(index) else {
            return false;
        };
        self.banishes_remaining -= 1;
        if !self.banished.contains(&id) {
            self.banished.push(id);
        }
        let is_ok = |c: UpgradeId| records.is_none_or(|r| c.is_unlocked(r));
        let mut candidates: Vec<UpgradeId> = if self.is_relic_draft {
            CURSED_RELICS
                .iter()
                .chain(BASE_UPGRADES.iter())
                .copied()
                .filter(|&c| {
                    is_ok(c)
                        && active.count(c) < c.max_stacks()
                        && !self.banished.contains(&c)
                        && !self.choices.contains(&c)
                })
                .collect()
        } else {
            SYNERGY_UPGRADES
                .iter()
                .copied()
                .filter(|&s| is_ok(s) && active.is_synergy_unlocked(s))
                .chain(
                    BASE_UPGRADES
                        .iter()
                        .copied()
                        .filter(|&b| is_ok(b) && active.count(b) < b.max_stacks()),
                )
                .filter(|c| !self.banished.contains(c) && !self.choices.contains(c))
                .collect()
        };

        if candidates.is_empty() {
            self.choices.remove(index);
        } else {
            let pick = fastrand::usize(0..candidates.len());
            self.choices[index] = candidates.swap_remove(pick);
        }
        self.draft_version = self.draft_version.wrapping_add(1);
        true
    }

    fn roll_standard_internal(
        &mut self,
        active: &ActiveUpgrades,
        records: Option<&PlayerRecords>,
    ) {
        self.choices.clear();
        let mut pool: Vec<(UpgradeId, u32)> = Vec::new();
        let is_ok = |id: UpgradeId| records.is_none_or(|r| id.is_unlocked(r));

        for &syn in &SYNERGY_UPGRADES {
            if is_ok(syn) && active.is_synergy_unlocked(syn) && !self.banished.contains(&syn) {
                pool.push((syn, syn.rarity().weight()));
            }
        }
        for &id in &BASE_UPGRADES {
            if is_ok(id) && active.count(id) < id.max_stacks() && !self.banished.contains(&id) {
                pool.push((id, id.rarity().weight()));
            }
        }

        if pool.is_empty() {
            pool = vec![
                (UpgradeId::BloodSiphon, 10),
                (UpgradeId::DominoMultiplier, 10),
                (UpgradeId::KineticAftershock, 10),
            ];
        }

        let target_slots = self.card_slots.clamp(3, 4);
        self.pick_weighted(pool, target_slots);
    }

    fn pick_weighted(&mut self, mut pool: Vec<(UpgradeId, u32)>, count: usize) {
        if let Some(syn_pos) = pool
            .iter()
            .position(|(id, _)| id.rarity() == UpgradeRarity::Synergy)
        {
            let (id, _) = pool.swap_remove(syn_pos);
            self.choices.push(id);
        }

        while self.choices.len() < count && !pool.is_empty() {
            let total: u32 = pool.iter().map(|(_, w)| *w).sum();
            let mut pick = fastrand::u32(0..total.max(1));
            let mut chosen_idx = 0;
            for (i, &(_, w)) in pool.iter().enumerate() {
                if pick < w {
                    chosen_idx = i;
                    break;
                }
                pick -= w;
            }
            let (id, _) = pool.swap_remove(chosen_idx);
            self.choices.push(id);
        }
    }
}

#[derive(Message, Debug, Clone, Copy)]
pub struct SelectUpgradeMessage {
    pub index: usize,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct RerollDraftMessage;

#[derive(Message, Debug, Clone, Copy)]
pub struct BanishUpgradeMessage {
    pub index: usize,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
pub enum PickupKind {
    Xp(u32),
    Health(f32),
    GloryHealth(f32),
    Scrap(u32),
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct PickupShard {
    pub kind: PickupKind,
    pub lifetime: f32,
    pub spin_phase: f32,
}

pub struct UpgradesPlugin;

impl Plugin for UpgradesPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<ActiveUpgrades>()
            .register_type::<PickupShard>()
            .init_resource::<ActiveUpgrades>()
            .init_resource::<PendingUpgradeDraft>()
            .add_message::<SelectUpgradeMessage>()
            .add_message::<RerollDraftMessage>()
            .add_message::<BanishUpgradeMessage>()
            .add_systems(
                FixedUpdate,
                (update_and_collect_pickups, tick_vampiric_overclock).in_set(SimSet::Cleanup),
            )
            .add_systems(
                Update,
                (
                    handle_level_up_hotkeys.run_if(in_state(GameState::LevelUp)),
                    handle_draft_reroll_and_banish.run_if(in_state(GameState::LevelUp)),
                    apply_selected_upgrade,
                ),
            );
    }
}

pub fn spawn_pickup_shard(
    commands: &mut Commands,
    assets: &GameAssets,
    pos: Vec3,
    kind: PickupKind,
    run_id: u32,
) {
    let jitter = Vec3::new(
        (fastrand::f32() - 0.5) * 1.6,
        0.55 + fastrand::f32() * 0.45,
        (fastrand::f32() - 0.5) * 1.6,
    );

    if matches!(kind, PickupKind::Scrap(_)) {
        commands.spawn((
            Name::new("ScrapCellPickup"),
            ArenaEntity { run_id },
            PickupShard {
                kind,
                lifetime: 35.0,
                spin_phase: fastrand::f32() * std::f32::consts::TAU,
            },
            WorldAssetRoot(assets.scrap_cell_scene.clone()),
            RigAnimationBinding {
                graph: None,
                initial_clip: None,
                loop_initial: false,
                render_layer: None,
                disable_shadows: true,
                owner_entity: None,
            },
            Transform::from_translation(pos + jitter).with_scale(Vec3::splat(1.25)),
            TransformInterpolation,
            Collider::sphere(0.36),
            Sensor,
            CollisionLayers::new(GameLayer::Pickup, [GameLayer::Player]),
        ));
        return;
    }

    let mat = match kind {
        PickupKind::Xp(_) => assets.xp_shard_mat.clone(),
        PickupKind::Health(_) | PickupKind::GloryHealth(_) => assets.health_shard_mat.clone(),
        PickupKind::Scrap(_) => unreachable!(),
    };
    commands.spawn((
        Name::new("PickupShard"),
        ArenaEntity { run_id },
        PickupShard {
            kind,
            lifetime: 28.0,
            spin_phase: fastrand::f32() * std::f32::consts::TAU,
        },
        Mesh3d(assets.shard_mesh.clone()),
        MeshMaterial3d(mat),
        NotShadowCaster,
        Transform::from_translation(pos + jitter),
        TransformInterpolation,
        Collider::sphere(0.32),
        Sensor,
        CollisionLayers::new(GameLayer::Pickup, [GameLayer::Player]),
    ));
}

fn tick_vampiric_overclock(
    time: Res<Time>,
    upgrades: Res<ActiveUpgrades>,
    mut player_q: Query<(&Player, &mut PlayerHealth)>,
) {
    if !upgrades.has(UpgradeId::VampiricOverclock) {
        return;
    }
    let Ok((player, mut hp)) = player_q.single_mut() else {
        return;
    };
    if player.glory_kill_active {
        return;
    }
    if hp.current > 10.0 {
        hp.current = (hp.current - 2.0 * time.delta_secs()).max(10.0);
    }
}

#[derive(Default)]
struct PickupChimeState {
    streak: u32,
    reset_timer: f32,
}

#[allow(clippy::too_many_arguments)]
fn update_and_collect_pickups(
    time: Res<Time>,
    mut commands: Commands,
    layout: Res<ArenaLayout>,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mutators: Res<RunMutators>,
    showcase: Res<ShowcaseState>,
    mut stats: ResMut<RunStats>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut next_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<PlaySfx>,
    mut player_q: Query<(&Position, &mut PlayerHealth), With<Player>>,
    mut shard_q: Query<(Entity, &mut Transform, &mut PickupShard), Without<Player>>,
    mut chime: Local<PickupChimeState>,
) {
    let Ok((player_pos_comp, mut health)) = player_q.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    if chime.reset_timer > 0.0 {
        chime.reset_timer = (chime.reset_timer - dt).max(0.0);
        if chime.reset_timer == 0.0 {
            chime.streak = 0;
        }
    }
    let magnet_r = upgrades.magnet_radius();
    let player_pos = player_pos_comp.0;
    let oc_heal_mult = SelectedOverclock::heal_mult(stats.overclock_tier);
    let no_std_heal = mutators.glory_kills_only_healing
        || upgrades.has(UpgradeId::BloodContract)
        || stats.challenge == Some(ChallengeId::BloodOath);
    let mut leveled_up = false;

    for (entity, mut tf, mut shard) in &mut shard_q {
        shard.lifetime -= dt;
        if shard.lifetime <= 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }

        shard.spin_phase += dt * 4.2;
        tf.rotation = Quat::from_rotation_y(shard.spin_phase) * Quat::from_rotation_x(0.35);

        let to_player = player_pos - tf.translation;
        let dist = to_player.length();

        if dist <= 1.45 {
            let climb = (chime.streak.min(18) as f32) * 0.045;
            chime.streak = chime.streak.saturating_add(1).min(24);
            chime.reset_timer = 0.55;
            match shard.kind {
                PickupKind::Xp(amount) => {
                    if stats.add_xp(amount) {
                        leveled_up = true;
                    }
                    sfx.write(PlaySfx::pitched(SfxKind::Pickup, 1.05 + climb, 0.44));
                }
                PickupKind::Health(amount) => {
                    if !no_std_heal {
                        health.heal_with_source(amount * oc_heal_mult, false);
                        sfx.write(PlaySfx::pitched(SfxKind::Pickup, 1.30 + climb, 0.56));
                    }
                }
                PickupKind::GloryHealth(amount) => {
                    health.heal_with_source(amount, true);
                    sfx.write(PlaySfx::pitched(SfxKind::Pickup, 1.38 + climb, 0.60));
                }
                PickupKind::Scrap(amount) => {
                    let bonus = if upgrades.has(UpgradeId::BloodContract) {
                        ((amount as f32) * 1.45).round() as u32
                    } else {
                        amount
                    };
                    stats.scrap_cells = stats.scrap_cells.saturating_add(bonus);
                    stats.scrap_collected_total =
                        stats.scrap_collected_total.saturating_add(bonus);
                    sfx.write(PlaySfx::pitched(SfxKind::Pickup, 1.18 + climb, 0.65));
                }
            }
            commands.entity(entity).try_despawn();
            continue;
        }

        if dist <= magnet_r {
            let pull_speed = 36.0 + (1.0 - dist / magnet_r) * 52.0;
            let step = (pull_speed * dt).min(dist);
            tf.translation += (to_player / dist.max(0.01)) * step;
        } else {
            let floor = layout.ground_y_at(tf.translation.x, tf.translation.z);
            let target_y = floor + 0.72 + (shard.spin_phase * 0.8).sin() * 0.16;
            tf.translation.y += (target_y - tf.translation.y) * (dt * 4.0).min(1.0);
        }
    }

    if leveled_up && !showcase.is_showcase_active() {
        draft.roll_with_records(&upgrades, Some(&records));
        sfx.write(PlaySfx::simple(SfxKind::LevelUp));
        next_state.set(GameState::LevelUp);
    }
}

fn handle_level_up_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mut writer: MessageWriter<SelectUpgradeMessage>,
    mut reroll_writer: MessageWriter<RerollDraftMessage>,
) {
    if keys.just_pressed(KeyCode::Digit1) {
        writer.write(SelectUpgradeMessage { index: 0 });
    } else if keys.just_pressed(KeyCode::Digit2) {
        writer.write(SelectUpgradeMessage { index: 1 });
    } else if keys.just_pressed(KeyCode::Digit3) {
        writer.write(SelectUpgradeMessage { index: 2 });
    } else if keys.just_pressed(KeyCode::Digit4) {
        writer.write(SelectUpgradeMessage { index: 3 });
    } else if keys.just_pressed(KeyCode::KeyR) {
        reroll_writer.write(RerollDraftMessage);
    }
}

fn handle_draft_reroll_and_banish(
    mut rerolls: MessageReader<RerollDraftMessage>,
    mut banishes: MessageReader<BanishUpgradeMessage>,
    upgrades: Res<ActiveUpgrades>,
    records: Res<PlayerRecords>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    for _ in rerolls.read() {
        if draft.reroll_with_records(&upgrades, Some(&records)) {
            sfx.write(PlaySfx::pitched(SfxKind::UiClick, 1.25, 0.8));
        }
    }
    for msg in banishes.read() {
        if draft.banish_choice_with_records(msg.index, &upgrades, Some(&records)) {
            sfx.write(PlaySfx::pitched(SfxKind::UiClick, 0.78, 0.8));
        }
    }
}

fn apply_selected_upgrade(
    mut reader: MessageReader<SelectUpgradeMessage>,
    mut upgrades: ResMut<ActiveUpgrades>,
    mut stats: ResMut<RunStats>,
    mut draft: ResMut<PendingUpgradeDraft>,
    mut player_q: Query<(&mut Player, &mut PlayerHealth)>,
    mut next_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    for msg in reader.read() {
        let Some(&chosen) = draft.choices.get(msg.index) else {
            continue;
        };
        if let Ok((mut player, mut health)) = player_q.single_mut() {
            upgrades.apply(chosen, Some(&mut player), Some(&mut health));
        } else {
            upgrades.apply(chosen, None, None);
        }
        stats.relic_score_mult = upgrades.score_mult();
        draft.choices.clear();
        sfx.write(PlaySfx::simple(SfxKind::UiClick));
        next_state.set(GameState::Playing);
        break;
    }
}
