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

