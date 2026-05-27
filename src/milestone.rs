#![allow(dead_code)]

use crate::arena::ArenaArchetype;
use crate::enemies::EnemyKind;
use crate::state::BiomeAct;
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

pub const MILESTONE_MANIFEST_REL: &str = "milestone/manifest.json";

#[derive(Deserialize, Clone, Debug)]
pub struct MilestoneManifestFile {
    pub schema_version: u32,
    pub fps: u32,
    pub maps: Vec<ManifestMap>,
    pub characters: Vec<ManifestCharacter>,
    pub executions: Vec<ManifestExecution>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestMap {
    pub id: String,
    pub act: String,
    pub archetype: String,
    pub title: String,
    pub file: String,
    pub collision_file: String,
    pub playable_size_m: [f32; 2],
    #[serde(default)]
    pub spawns: Vec<ManifestSpawn>,
    #[serde(default)]
    pub encounters: Vec<ManifestEncounter>,
    #[serde(default)]
    pub grapple_anchors: Vec<ManifestGrappleAnchor>,
    #[serde(default)]
    pub hazards: Vec<ManifestHazard>,
    #[serde(default)]
    pub interactives: Vec<ManifestInteractive>,
    #[serde(default)]
    pub lights: Vec<ManifestLight>,
    #[serde(default)]
    pub collision_meshes: Vec<ManifestCollisionMesh>,
    #[serde(default)]
    pub routes: Vec<ManifestRoute>,
    #[serde(default)]
    pub surfaces: Vec<ManifestSurface>,
    #[serde(default)]
    pub landmarks: Vec<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestSpawn {
    pub id: String,
    pub position: [f32; 3],
    pub kind: String,
    #[serde(default)]
    pub yaw_radians: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestEncounter {
    pub id: String,
    pub position: [f32; 3],
    pub role: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestGrappleAnchor {
    pub id: String,
    pub position: [f32; 3],
    #[serde(default = "default_grapple_radius")]
    pub radius_m: f32,
}

fn default_grapple_radius() -> f32 {
    0.9
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestHazard {
    pub id: String,
    pub position: [f32; 3],
    pub kind: String,
    #[serde(default)]
    pub size_m: Option<[f32; 3]>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestInteractive {
    pub id: String,
    pub position: [f32; 3],
    pub kind: String,
    #[serde(default)]
    pub visual: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestLight {
    pub id: String,
    pub position: [f32; 3],
    pub color_linear: [f32; 3],
    #[serde(default)]
    pub blender_power_w: f32,
    #[serde(default)]
    pub radius_m: f32,
    #[serde(default)]
    pub target: Option<[f32; 3]>,
    pub kind: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestCollisionMesh {
    pub id: String,
    pub shape: String,
    #[serde(default)]
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub size_m: Option<[f32; 3]>,
    #[serde(default)]
    pub yaw_radians: f32,
    #[serde(default = "default_surface_kind")]
    pub surface: String,
}

fn default_surface_kind() -> String {
    "ricochet".to_string()
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestRoute {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub start: Option<[f32; 3]>,
    #[serde(default)]
    pub end: Option<[f32; 3]>,
    #[serde(default)]
    pub waypoints: Option<Vec<[f32; 3]>>,
    #[serde(default = "default_route_width")]
    pub width_m: f32,
}

fn default_route_width() -> f32 {
    6.0
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestSurface {
    pub id: String,
    pub center: [f32; 3],
    pub width_m: f32,
    pub depth_m: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestCharacter {
    pub id: String,
    pub file: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub clips: Vec<ManifestClip>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestClip {
    pub id: String,
    #[serde(default)]
    pub duration_s: f32,
    #[serde(default)]
    pub r#loop: bool,
    #[serde(default)]
    pub reference_speed_mps: Option<f32>,
    #[serde(default)]
    pub events: HashMap<String, f32>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestExecution {
    pub id: String,
    pub variant: String,
    pub victim: String,
    pub player: String,
    pub victim_asset: String,
    pub player_asset: String,
    pub clip: String,
    pub sector: String,
    pub duration_s: f32,
    pub events: ManifestExecutionEvents,
    #[serde(default)]
    pub reference_eye: [f32; 3],
    #[serde(default)]
    pub yaw_radians: f32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct ManifestExecutionEvents {
    pub contact: f32,
    pub impact: f32,
    pub release: f32,
    pub complete: f32,
}

/// Runtime resource holding the parsed `assets/milestone/manifest.json` contract.
#[derive(Resource, Clone, Debug, Default)]
pub struct MilestoneRegistry {
    pub loaded: bool,
    pub maps_by_archetype: HashMap<ArenaArchetype, ManifestMap>,
    pub clips_by_actor: HashMap<String, HashMap<String, ManifestClip>>,
    pub executions: Vec<ManifestExecution>,
}

impl MilestoneRegistry {
    pub fn load_from_assets_dir(assets_dir: &str) -> Self {
        let path = Path::new(assets_dir).join(MILESTONE_MANIFEST_REL);
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(err) => {
                warn!(
                    "Milestone manifest not found at `{}` ({err}); procedural fallback remains active",
                    path.display()
                );
                return Self::default();
            }
        };
        Self::from_json_str(&raw).unwrap_or_else(|err| {
            error!(
                "Failed to parse milestone manifest `{}`: {err}",
                path.display()
            );
            Self::default()
        })
    }

    pub fn from_json_str(raw: &str) -> Result<Self, serde_json::Error> {
        let parsed: MilestoneManifestFile = serde_json::from_str(raw)?;
        let mut maps_by_archetype = HashMap::new();
        for map in parsed.maps {
            if let Some(arch) = parse_archetype(&map.archetype) {
                maps_by_archetype.insert(arch, map);
            }
        }
        let mut clips_by_actor = HashMap::new();
        for ch in parsed.characters {
            let mut map = HashMap::new();
            for clip in ch.clips {
                map.insert(clip.id.clone(), clip);
            }
            clips_by_actor.insert(ch.id, map);
        }
        Ok(Self {
            loaded: true,
            maps_by_archetype,
            clips_by_actor,
            executions: parsed.executions,
        })
    }

    pub fn map_for(&self, archetype: ArenaArchetype) -> Option<&ManifestMap> {
        self.maps_by_archetype.get(&archetype)
    }

    pub fn clip_meta(&self, actor_id: &str, clip_id: &str) -> Option<&ManifestClip> {
        self.clips_by_actor.get(actor_id)?.get(clip_id)
    }

    pub fn execution_for(&self, victim_kind: EnemyKind, variant_name: &str) -> Option<&ManifestExecution> {
        let victim_id = enemy_kind_asset_id(victim_kind);
        self.executions
            .iter()
            .find(|e| e.victim_asset == victim_id && e.variant == variant_name)
    }
}

pub fn parse_archetype(s: &str) -> Option<ArenaArchetype> {
    match s {
        "SunkenFoundry" => Some(ArenaArchetype::SunkenFoundry),
        "TwinCraterYard" => Some(ArenaArchetype::TwinCraterYard),
        "SkybridgeCitadel" => Some(ArenaArchetype::SkybridgeCitadel),
        "PillarColosseum" => Some(ArenaArchetype::PillarColosseum),
        _ => None,
    }
}

pub fn archetype_map_id(archetype: ArenaArchetype) -> &'static str {
    match archetype {
        ArenaArchetype::SunkenFoundry => "sunken_foundry",
        ArenaArchetype::TwinCraterYard => "twin_crater_yard",
        ArenaArchetype::SkybridgeCitadel => "skybridge_citadel",
        ArenaArchetype::PillarColosseum => "pillar_colosseum",
    }
}

#[allow(dead_code)]
pub fn parse_biome_act(s: &str) -> Option<BiomeAct> {
    match s {
        "Act1Foundry" => Some(BiomeAct::Act1Foundry),
        "Act2CryoVault" => Some(BiomeAct::Act2CryoVault),
        "Act3ReactorCore" => Some(BiomeAct::Act3ReactorCore),
        _ => None,
    }
}

pub fn enemy_kind_asset_id(kind: EnemyKind) -> &'static str {
    match kind {
        EnemyKind::Swarmer => "swarmer",
        EnemyKind::Brute => "brute",
        EnemyKind::VolatileOrb => "volatile_orb",
        EnemyKind::Stalker => "enemy_stalker",
        EnemyKind::Shieldbearer => "enemy_shieldbearer",
        EnemyKind::Bombardier => "enemy_mortar",
        EnemyKind::SiphonWeaver => "enemy_siphon",
        EnemyKind::Splitter => "enemy_splitter",
        EnemyKind::Phaser => "enemy_phaser",
        EnemyKind::IronWarden => "boss_warden",
        EnemyKind::RicochetOverlord => "boss_overlord",
        EnemyKind::CryoArchon => "boss_cryo_archon",
        EnemyKind::ApexColossus => "boss_apex_colossus",
    }
}

/// Static list of all 14 staged synchronized execution clip pairs in `assets/milestone/executions/`.
#[derive(Clone, Copy, Debug)]
pub struct StagedExecutionAsset {
    pub id: &'static str,
    pub variant_name: &'static str,
    pub victim_kind: EnemyKind,
    pub player_glb: &'static str,
    pub victim_glb: &'static str,
    pub clip_name: &'static str,
}

pub const STAGED_EXECUTIONS: [StagedExecutionAsset; 14] = [
    StagedExecutionAsset {
        id: "rc_gk_swarmer_front_jaw_rip",
        variant_name: "FrontJawRip",
        victim_kind: EnemyKind::Swarmer,
        player_glb: "milestone/executions/rc_gk_swarmer_front_jaw_rip/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_swarmer_front_jaw_rip/victim/swarmer.glb",
        clip_name: "rc_gk_swarmer_front_jaw_rip",
    },
    StagedExecutionAsset {
        id: "rc_gk_swarmer_rear_spine_snap",
        variant_name: "RearSpineSnap",
        victim_kind: EnemyKind::Swarmer,
        player_glb: "milestone/executions/rc_gk_swarmer_rear_spine_snap/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_swarmer_rear_spine_snap/victim/swarmer.glb",
        clip_name: "rc_gk_swarmer_rear_spine_snap",
    },
    StagedExecutionAsset {
        id: "rc_gk_brute_brute_front_core_excision",
        variant_name: "BruteFrontCoreExcision",
        victim_kind: EnemyKind::Brute,
        player_glb: "milestone/executions/rc_gk_brute_brute_front_core_excision/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_brute_brute_front_core_excision/victim/brute.glb",
        clip_name: "rc_gk_brute_brute_front_core_excision",
    },
    StagedExecutionAsset {
        id: "rc_gk_volatile_orb_orb_core_shove",
        variant_name: "OrbCoreShove",
        victim_kind: EnemyKind::VolatileOrb,
        player_glb: "milestone/executions/rc_gk_volatile_orb_orb_core_shove/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_volatile_orb_orb_core_shove/victim/volatile_orb.glb",
        clip_name: "rc_gk_volatile_orb_orb_core_shove",
    },
    StagedExecutionAsset {
        id: "rc_gk_enemy_stalker_stalker_front_rip",
        variant_name: "StalkerFrontRip",
        victim_kind: EnemyKind::Stalker,
        player_glb: "milestone/executions/rc_gk_enemy_stalker_stalker_front_rip/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_enemy_stalker_stalker_front_rip/victim/enemy_stalker.glb",
        clip_name: "rc_gk_enemy_stalker_stalker_front_rip",
    },
    StagedExecutionAsset {
        id: "rc_gk_enemy_shieldbearer_shieldbearer_front_breach",
        variant_name: "ShieldbearerFrontBreach",
        victim_kind: EnemyKind::Shieldbearer,
        player_glb: "milestone/executions/rc_gk_enemy_shieldbearer_shieldbearer_front_breach/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_enemy_shieldbearer_shieldbearer_front_breach/victim/enemy_shieldbearer.glb",
        clip_name: "rc_gk_enemy_shieldbearer_shieldbearer_front_breach",
    },
    StagedExecutionAsset {
        id: "rc_gk_enemy_mortar_mortar_front_turret_crush",
        variant_name: "MortarFrontTurretCrush",
        victim_kind: EnemyKind::Bombardier,
        player_glb: "milestone/executions/rc_gk_enemy_mortar_mortar_front_turret_crush/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_enemy_mortar_mortar_front_turret_crush/victim/enemy_mortar.glb",
        clip_name: "rc_gk_enemy_mortar_mortar_front_turret_crush",
    },
    StagedExecutionAsset {
        id: "rc_gk_enemy_siphon_siphon_airborne_core_rip",
        variant_name: "SiphonAirborneCoreRip",
        victim_kind: EnemyKind::SiphonWeaver,
        player_glb: "milestone/executions/rc_gk_enemy_siphon_siphon_airborne_core_rip/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_enemy_siphon_siphon_airborne_core_rip/victim/enemy_siphon.glb",
        clip_name: "rc_gk_enemy_siphon_siphon_airborne_core_rip",
    },
    StagedExecutionAsset {
        id: "rc_gk_enemy_splitter_splitter_front_shell_crack",
        variant_name: "SplitterFrontShellCrack",
        victim_kind: EnemyKind::Splitter,
        player_glb: "milestone/executions/rc_gk_enemy_splitter_splitter_front_shell_crack/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_enemy_splitter_splitter_front_shell_crack/victim/enemy_splitter.glb",
        clip_name: "rc_gk_enemy_splitter_splitter_front_shell_crack",
    },
    StagedExecutionAsset {
        id: "rc_gk_enemy_phaser_phaser_front_visor_shatter",
        variant_name: "PhaserFrontVisorShatter",
        victim_kind: EnemyKind::Phaser,
        player_glb: "milestone/executions/rc_gk_enemy_phaser_phaser_front_visor_shatter/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_enemy_phaser_phaser_front_visor_shatter/victim/enemy_phaser.glb",
        clip_name: "rc_gk_enemy_phaser_phaser_front_visor_shatter",
    },
    StagedExecutionAsset {
        id: "rc_gk_boss_warden_boss_front_core_execution",
        variant_name: "BossFrontCoreExecution",
        victim_kind: EnemyKind::IronWarden,
        player_glb: "milestone/executions/rc_gk_boss_warden_boss_front_core_execution/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_boss_warden_boss_front_core_execution/victim/boss_warden.glb",
        clip_name: "rc_gk_boss_warden_boss_front_core_execution",
    },
    StagedExecutionAsset {
        id: "rc_gk_boss_overlord_boss_airborne_execution",
        variant_name: "BossAirborneExecution",
        victim_kind: EnemyKind::RicochetOverlord,
        player_glb: "milestone/executions/rc_gk_boss_overlord_boss_airborne_execution/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_boss_overlord_boss_airborne_execution/victim/boss_overlord.glb",
        clip_name: "rc_gk_boss_overlord_boss_airborne_execution",
    },
    StagedExecutionAsset {
        id: "rc_gk_boss_cryo_archon_boss_airborne_execution",
        variant_name: "BossAirborneExecution",
        victim_kind: EnemyKind::CryoArchon,
        player_glb: "milestone/executions/rc_gk_boss_cryo_archon_boss_airborne_execution/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_boss_cryo_archon_boss_airborne_execution/victim/boss_cryo_archon.glb",
        clip_name: "rc_gk_boss_cryo_archon_boss_airborne_execution",
    },
    StagedExecutionAsset {
        id: "rc_gk_boss_apex_colossus_boss_front_core_execution",
        variant_name: "BossFrontCoreExecution",
        victim_kind: EnemyKind::ApexColossus,
        player_glb: "milestone/executions/rc_gk_boss_apex_colossus_boss_front_core_execution/player/player_gauntlets.glb",
        victim_glb: "milestone/executions/rc_gk_boss_apex_colossus_boss_front_core_execution/victim/boss_apex_colossus.glb",
        clip_name: "rc_gk_boss_apex_colossus_boss_front_core_execution",
    },
];

pub const MAP_VISUAL_GLBS: [(ArenaArchetype, &str); 4] = [
    (ArenaArchetype::SunkenFoundry, "milestone/maps/sunken_foundry.glb"),
    (ArenaArchetype::TwinCraterYard, "milestone/maps/twin_crater_yard.glb"),
    (ArenaArchetype::SkybridgeCitadel, "milestone/maps/skybridge_citadel.glb"),
    (ArenaArchetype::PillarColosseum, "milestone/maps/pillar_colosseum.glb"),
];

pub const MAP_COLLISION_GLBS: [(ArenaArchetype, &str); 4] = [
    (ArenaArchetype::SunkenFoundry, "milestone/collision/sunken_foundry.glb"),
    (ArenaArchetype::TwinCraterYard, "milestone/collision/twin_crater_yard.glb"),
    (ArenaArchetype::SkybridgeCitadel, "milestone/collision/skybridge_citadel.glb"),
    (ArenaArchetype::PillarColosseum, "milestone/collision/pillar_colosseum.glb"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_all_maps_characters_and_executions() {
        let reg = MilestoneRegistry::load_from_assets_dir("assets");
        assert!(reg.loaded, "manifest.json must load from assets/milestone");
        assert_eq!(reg.maps_by_archetype.len(), 4);
        assert_eq!(reg.clips_by_actor.len(), 22);
        assert_eq!(reg.executions.len(), 14);
        for arch in [
            ArenaArchetype::SunkenFoundry,
            ArenaArchetype::TwinCraterYard,
            ArenaArchetype::SkybridgeCitadel,
            ArenaArchetype::PillarColosseum,
        ] {
            let map = reg.map_for(arch).expect("missing map archetype");
            assert!(!map.surfaces.is_empty());
            assert!(!map.collision_meshes.is_empty());
            assert!(!map.encounters.is_empty());
            assert!(!map.grapple_anchors.is_empty());
        }
        // Verify all 14 staged execution constants resolve in the manifest
        for staged in STAGED_EXECUTIONS {
            let entry = reg
                .execution_for(staged.victim_kind, staged.variant_name)
                .unwrap_or_else(|| panic!("Missing execution entry for {}", staged.id));
            assert_eq!(entry.clip, staged.clip_name);
            assert!(entry.duration_s > 0.3);
            assert!(entry.events.impact > entry.events.contact);
            assert!(entry.events.release >= entry.events.impact);
        }
    }
}
