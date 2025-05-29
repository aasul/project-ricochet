pub use crate::state::GameLayer;

use crate::{
    assets::{BoundAnimationPlayer, GameAssets, RigAnimationBinding, StaticMeshTriCount},
    audio::{PlaySfx, SfxKind},
    combat::{BlastSource, RadialBlastMessage},
    enemies::Enemy,
    milestone::{ManifestMap, MilestoneRegistry},
    player::{Player, PlayerHealth, PlayerInputBuffer},
    save::PlayerRecords,
    state::{ArenaEntity, BiomeAct, GameState, RunStats, SelectedOverclock, SimSet},
    vertical::{
        VerticalMapManifest, VerticalRegistry, WorldLedge, WorldStackingZone, WorldVerticalSurface,
        extract_world_vertical_geometry,
    },
    vfx::{HudFeedbackState, ShockwaveStyle, SpawnShockwave, StyleFeedAccent},
};
use std::time::Duration;
use avian3d::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    camera::{Hdr, visibility::RenderLayers},
    ecs::system::SystemParam,
    gltf::{Gltf, GltfMesh, GltfNode},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster},
    mesh::{Indices, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff},
    post_process::bloom::Bloom,
    prelude::*,
    world_serialization::WorldAssetRoot,
};

pub const ARENA_HALF_SIZE: f32 = 80.0;
pub const PIT_FLOOR_Y: f32 = -2.0;
pub const WALL_HEIGHT: f32 = 18.0;
pub const WALL_THICKNESS: f32 = 2.0;
pub const BARREL_RESPAWN_SECS: f32 = 18.0;

// Cleanly staggered vertical layers to eradicate all coplanar Z-fighting across the 160m arena
pub const LAYER_FLOOR_Y: f32 = 0.0;
pub const LAYER_SURFACE_OVERLAY_Y: f32 = 0.035;
pub const LAYER_RING_OVERLAY_Y: f32 = 0.07;

/// Per-run procedural map seed rolled on every new run.
#[derive(Resource, Reflect, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[reflect(Resource)]
pub struct MapSeed(pub u64);

impl MapSeed {
    pub fn roll_next(&mut self) -> u64 {
        let mut next = fastrand::u64(1..u64::MAX);
        if next == self.0 {
            next = next.wrapping_add(0x9E37_79B9_7F4A_7C15).max(1);
        }
        self.0 = next;
        next
    }

    pub fn short_hex(&self) -> String {
        let folded = ((self.0 ^ (self.0 >> 32)) as u32) ^ 0xA5A5_5A5A;
        format!("{folded:08X}")
    }
}

#[derive(Reflect, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ArenaArchetype {
    #[default]
    SunkenFoundry,
    SkybridgeCitadel,
    PillarColosseum,
    TwinCraterYard,
}

impl ArenaArchetype {
    pub fn label(self) -> &'static str {
        match self {
            Self::SunkenFoundry => "SUNKEN FOUNDRY",
            Self::SkybridgeCitadel => "SKYBRIDGE CITADEL",
            Self::PillarColosseum => "PILLAR COLOSSEUM",
            Self::TwinCraterYard => "TWIN-CRATER YARD",
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug)]
pub struct RectZone {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
    pub y: f32,
}

impl RectZone {
    pub fn from_center_size(cx: f32, cz: f32, w: f32, d: f32, y: f32) -> Self {
        Self {
            min_x: cx - w * 0.5,
            max_x: cx + w * 0.5,
            min_z: cz - d * 0.5,
            max_z: cz + d * 0.5,
            y,
        }
    }

    pub fn contains_inset(&self, x: f32, z: f32, inset: f32) -> bool {
        x >= self.min_x + inset
            && x <= self.max_x - inset
            && z >= self.min_z + inset
            && z <= self.max_z - inset
    }

    pub fn near_edge(&self, x: f32, z: f32, margin: f32) -> bool {
        let in_outer = x >= self.min_x - margin
            && x <= self.max_x + margin
            && z >= self.min_z - margin
            && z <= self.max_z + margin;
        if !in_outer {
            return false;
        }
        let in_inner = x >= self.min_x + margin
            && x <= self.max_x - margin
            && z >= self.min_z + margin
            && z <= self.max_z - margin;
        !in_inner
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new((self.min_x + self.max_x) * 0.5, (self.min_z + self.max_z) * 0.5)
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.max_x - self.min_x, self.max_z - self.min_z)
    }
}

#[derive(Clone, Debug)]
pub struct RampSpec {
    pub name: &'static str,
    pub low_pt: Vec3,
    pub high_pt: Vec3,
    pub width: f32,
    pub mid_top: Vec3,
    pub size: Vec3,
    pub rot: Quat,
    pub footprint: RectZone,
}

#[derive(Clone, Debug)]
pub struct CatwalkSpec {
    pub name: &'static str,
    pub center_top: Vec3,
    pub span: f32,
    pub width: f32,
    pub along_x: bool,
    pub side_sign: f32,
    pub has_railings: bool,
}

#[derive(Clone, Debug)]
pub struct PillarSpec {
    pub base_pos: Vec3,
    pub width: f32,
    pub height: f32,
    pub grapple_anchor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect)]
pub enum RicochetSurfaceKind {
    Ricochet,
    Guard,
}

#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component)]
pub struct RicochetSurface {
    pub kind: RicochetSurfaceKind,
}

#[allow(dead_code)]
#[derive(Component, Clone, Copy, Debug)]
pub struct AuthoredColliderDebug {
    pub kind: RicochetSurfaceKind,
    pub size: Vec3,
    pub is_trimesh: bool,
}

#[derive(Component, Debug)]
pub struct ArenaTerminal {
    #[allow(dead_code)]
    pub id: String,
    pub cooldown: f32,
    pub max_cooldown: f32,
}

#[derive(Component, Debug)]
pub struct IndustrialLightPulse {
    pub base_intensity: f32,
    pub phase: f32,
    pub speed: f32,
    pub amplitude: f32,
}

#[derive(Component)]
pub struct ArenaSunLightMarker;

#[derive(Component)]
pub struct ArenaFillLightMarker;

/// Oriented 2D obstacle footprint (in XZ plane) for authored architecture clearance & AI avoidance.
#[derive(Clone, Copy, Debug)]
pub struct ObstacleFootprint {
    pub center: Vec2,
    pub half_extents: Vec2,
    pub yaw: f32,
}

impl ObstacleFootprint {
    pub fn contains_padded(&self, x: f32, z: f32, margin: f32) -> bool {
        let dx = x - self.center.x;
        let dz = z - self.center.y;
        let (sin_y, cos_y) = (-self.yaw).sin_cos();
        let lx = dx * cos_y - dz * sin_y;
        let lz = dx * sin_y + dz * cos_y;
        lx.abs() <= self.half_extents.x + margin && lz.abs() <= self.half_extents.y + margin
    }

    pub fn push_out_vector(&self, x: f32, z: f32, margin: f32) -> Option<Vec2> {
        let dx = x - self.center.x;
        let dz = z - self.center.y;
        let (sin_y, cos_y) = (-self.yaw).sin_cos();
        let lx = dx * cos_y - dz * sin_y;
        let lz = dx * sin_y + dz * cos_y;
        let ex = self.half_extents.x + margin;
        let ez = self.half_extents.y + margin;
        if lx.abs() >= ex || lz.abs() >= ez {
            return None;
        }
        let pen_x = ex - lx.abs();
        let pen_z = ez - lz.abs();
        let local_push = if pen_x < pen_z {
            Vec2::new(if lx >= 0.0 { pen_x } else { -pen_x }, 0.0)
        } else {
            Vec2::new(0.0, if lz >= 0.0 { pen_z } else { -pen_z })
        };
        let (sin_f, cos_f) = self.yaw.sin_cos();
        Some(Vec2::new(
            local_push.x * cos_f - local_push.y * sin_f,
            local_push.x * sin_f + local_push.y * cos_f,
        ))
    }
}

#[derive(Clone, Debug)]
pub struct EncounterZoneSpec {
    #[allow(dead_code)]
    pub id: String,
    pub position: Vec3,
    pub role: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct NavLaneSpec {
    #[allow(dead_code)]
    pub id: String,
    pub kind: String,
    pub waypoints: Vec<Vec3>,
    #[allow(dead_code)]
    pub width: f32,
}

#[derive(Clone, Debug)]
pub struct InteractiveTerminalSpec {
    pub id: String,
    pub position: Vec3,
}

#[derive(SystemParam)]
pub struct ArenaGltfResources<'w> {
    pub gltfs: Res<'w, Assets<Gltf>>,
    pub gltf_nodes: Res<'w, Assets<GltfNode>>,
    pub gltf_meshes: Res<'w, Assets<GltfMesh>>,
    pub registry: Res<'w, MilestoneRegistry>,
    pub vertical: Res<'w, VerticalRegistry>,
}

#[derive(Resource, Clone, Debug)]
pub struct ArenaLayout {
    pub seed: u64,
    pub act: BiomeAct,
    pub archetype: ArenaArchetype,
    pub authored_map: Option<ManifestMap>,
    pub vertical_map: Option<VerticalMapManifest>,
    pub climb_surfaces: Vec<WorldVerticalSurface>,
    pub ledges: Vec<WorldLedge>,
    pub stacking_zones: Vec<WorldStackingZone>,
    #[allow(dead_code)]
    pub vertical_grapple_transfer: Option<Vec3>,
    pub sunken_zones: Vec<RectZone>,
    pub raised_zones: Vec<RectZone>,
    pub overhead_zones: Vec<RectZone>,
    pub solid_obstacles: Vec<ObstacleFootprint>,
    pub encounter_zones: Vec<EncounterZoneSpec>,
    #[allow(dead_code)]
    pub nav_lanes: Vec<NavLaneSpec>,
    pub portal_socket: Option<Vec3>,
    pub terminals: Vec<InteractiveTerminalSpec>,
    pub ice_zones: Vec<RectZone>,
    pub deck_slabs: Vec<(Vec3, Vec3)>,
    pub catwalks: Vec<CatwalkSpec>,
    pub ramps: Vec<RampSpec>,
    pub pillars: Vec<PillarSpec>,
    pub barrel_spawns: Vec<Vec3>,
    pub jump_pads: Vec<Vec3>,
    pub spike_pillars: Vec<Vec3>,
    pub grapple_anchors: Vec<Vec3>,
    pub pinball_bumpers: Vec<Vec3>,
    pub crusher_pistons: Vec<Vec3>,
    pub laser_pylons: Vec<Vec3>,
    pub cryo_mines: Vec<Vec3>,
    pub gravity_wells: Vec<Vec3>,
    pub shrine_spawns: Vec<Vec3>,
    pub lootbox_drops: Vec<Vec3>,
    pub player_spawn: Vec3,
    pub player_spawn_yaw: Option<f32>,
}

impl Default for ArenaLayout {
    fn default() -> Self {
        Self::generate_for_act(0x5249_434F_4348_4554, BiomeAct::Act1Foundry)
    }
}

fn build_ramp_spec(
    name: &'static str,
    low_pt: Vec3,
    high_pt: Vec3,
    width: f32,
    thick: f32,
) -> RampSpec {
    let diff = high_pt - low_pt;
    let run = Vec2::new(diff.x, diff.z).length().max(0.1);
    let rise = diff.y;
    let len = (run * run + rise * rise).sqrt();
    let angle = (rise / run).atan();
    let mid_top = (low_pt + high_pt) * 0.5;
    let along_x = diff.x.abs() > diff.z.abs();
    let (size, rot, min_x, max_x, min_z, max_z) = if along_x {
        let sign = diff.x.signum();
        (
            Vec3::new(len, thick, width),
            Quat::from_rotation_z(sign * angle),
            low_pt.x.min(high_pt.x) - 0.8,
            low_pt.x.max(high_pt.x) + 0.8,
            mid_top.z - width * 0.5 - 0.8,
            mid_top.z + width * 0.5 + 0.8,
        )
    } else {
        let sign = diff.z.signum();
        (
            Vec3::new(width, thick, len),
            Quat::from_rotation_x(-sign * angle),
            mid_top.x - width * 0.5 - 0.8,
            mid_top.x + width * 0.5 + 0.8,
            low_pt.z.min(high_pt.z) - 0.8,
            low_pt.z.max(high_pt.z) + 0.8,
        )
    };
    RampSpec {
        name,
        low_pt,
        high_pt,
        width,
        mid_top,
        size,
        rot,
        footprint: RectZone {
            min_x,
            max_x,
            min_z,
            max_z,
            y: mid_top.y,
        },
    }
}

impl ArenaLayout {
    pub fn generate_for_act(seed: u64, act: BiomeAct) -> Self {
        Self::generate_for_act_with_milestone(seed, act, None)
    }

    pub fn generate_for_act_with_milestone(
        seed: u64,
        act: BiomeAct,
        registry: Option<&MilestoneRegistry>,
    ) -> Self {
        Self::generate_for_act_with_registries(seed, act, registry, None)
    }

    pub fn generate_for_act_with_registries(
        seed: u64,
        act: BiomeAct,
        registry: Option<&MilestoneRegistry>,
        vertical_registry: Option<&VerticalRegistry>,
    ) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let archetype = match act {
            BiomeAct::Act1Foundry => {
                if rng.bool() {
                    ArenaArchetype::SunkenFoundry
                } else {
                    ArenaArchetype::TwinCraterYard
                }
            }
            BiomeAct::Act2CryoVault => ArenaArchetype::SkybridgeCitadel,
            BiomeAct::Act3ReactorCore => ArenaArchetype::PillarColosseum,
        };

        if let Some(reg) = registry
            && let Some(authored) = reg.map_for(archetype)
        {
            let vmap = vertical_registry.and_then(|vr| vr.map_for_archetype(archetype).cloned());
            return Self::build_authored_layout(
                seed,
                act,
                archetype,
                authored.clone(),
                vmap,
                &mut rng,
            );
        }

        Self::build_procedural_layout(seed, act, archetype, &mut rng)
    }

    fn build_authored_layout(
        seed: u64,
        act: BiomeAct,
        archetype: ArenaArchetype,
        map: ManifestMap,
        vertical_map: Option<VerticalMapManifest>,
        rng: &mut fastrand::Rng,
    ) -> Self {
        let mut sunken_zones = Vec::new();
        let mut raised_zones = Vec::new();
        let mut overhead_zones = Vec::new();
        let mut deck_slabs = Vec::new();
        let mut ramps = Vec::new();
        let mut nav_lanes = Vec::new();
        let mut solid_obstacles = Vec::new();

        // 1. Classify walkable surfaces from the authored manifest
        for surf in &map.surfaces {
            let cx = surf.center[0];
            let cy = surf.center[1];
            let cz = surf.center[2];
            let rect = RectZone::from_center_size(cx, cz, surf.width_m, surf.depth_m, cy);
            if cy < -0.5 {
                sunken_zones.push(rect);
            } else if cy.abs() <= 0.25 {
                deck_slabs.push((
                    Vec3::new(cx, -1.5, cz),
                    Vec3::new(surf.width_m, 3.0, surf.depth_m),
                ));
            } else if cy >= 4.0 {
                // Overhead catwalks, bridges, casting balconies, overlooks & reactor arms
                // (players & enemies can walk underneath at grade y = 0!)
                overhead_zones.push(rect);
            } else {
                // Mid-height platforms (e.g. Press Hall y = 2.8m)
                raised_zones.push(rect);
            }
        }

        // 2. Routes: ramps (with exact low_pt -> high_pt) and tactical lanes
        for route in &map.routes {
            if route.kind == "ramp"
                && let (Some(s), Some(e)) = (route.start, route.end)
            {
                let p0 = Vec3::from_array(s);
                let p1 = Vec3::from_array(e);
                let (low, high) = if p0.y <= p1.y { (p0, p1) } else { (p1, p0) };
                ramps.push(build_ramp_spec(
                    "AuthoredRamp",
                    low,
                    high,
                    route.width_m,
                    0.5,
                ));
            } else if let Some(wps) = &route.waypoints {
                nav_lanes.push(NavLaneSpec {
                    id: route.id.clone(),
                    kind: route.kind.clone(),
                    waypoints: wps.iter().map(|w| Vec3::from_array(*w)).collect(),
                    width: route.width_m,
                });
            }
        }

