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

        // 3. Extract solid ground-level architectural obstacle footprints from collision_meshes
        for cm in &map.collision_meshes {
            if cm.id.starts_with("COL_perimeter") || cm.id.starts_with("COL_grade") {
                continue;
            }
            if cm.shape == "cuboid"
                && let (Some(pos), Some(sz)) = (cm.position, cm.size_m)
            {
                let y_min = pos[1] - sz[1] * 0.5;
                let y_max = pos[1] + sz[1] * 0.5;
                // Any solid cuboid intersecting character height on grade [0.15, 2.3] or pit [-1.85, 0.3]
                if y_min < 2.3 && y_max > 0.15 {
                    solid_obstacles.push(ObstacleFootprint {
                        center: Vec2::new(pos[0], pos[2]),
                        half_extents: Vec2::new(sz[0] * 0.5, sz[2] * 0.5),
                        yaw: cm.yaw_radians,
                    });
                }
            } else if cm.id == "COL_crown_main" {
                // Central reactor column trimesh in PillarColosseum (~9.56m half-extent)
                solid_obstacles.push(ObstacleFootprint {
                    center: Vec2::ZERO,
                    half_extents: Vec2::splat(9.9),
                    yaw: 0.0,
                });
            }
        }

        // 4. Authored spawns, encounters, grapple anchors, interactives & hazards
        let (player_spawn, player_spawn_yaw) = map
            .spawns
            .iter()
            .find(|s| s.kind == "player")
            .map(|s| (Vec3::from_array(s.position), Some(s.yaw_radians)))
            .unwrap_or((Vec3::new(0.0, 0.0, 47.0), Some(0.0)));

        let encounter_zones: Vec<EncounterZoneSpec> = map
            .encounters
            .iter()
            .map(|e| EncounterZoneSpec {
                id: e.id.clone(),
                position: Vec3::from_array(e.position),
                role: e.role.clone(),
            })
            .collect();

        let mut grapple_anchors: Vec<Vec3> = map
            .grapple_anchors
            .iter()
            .map(|g| Vec3::from_array(g.position))
            .collect();

        // 4b. Vertical traversal overlay registration (climb surfaces, ledges, stacking zones,
        //     PK_Grapple_Transfer, elevated support decks, nav route, and obstacle footprints)
        let mut climb_surfaces = Vec::new();
        let mut ledges = Vec::new();
        let mut stacking_zones = Vec::new();
        let mut vertical_grapple_transfer = None;
        if let Some(ref vmap) = vertical_map {
            let (s, l, st) = extract_world_vertical_geometry(vmap);
            climb_surfaces = s;
            ledges = l;
            stacking_zones = st;

            let transfer = Vec3::from_array(vmap.zone.grapple);
            vertical_grapple_transfer = Some(transfer);
            grapple_anchors.push(transfer);

            if !vmap.zone.waypoints.is_empty() {
                nav_lanes.push(NavLaneSpec {
                    id: format!("vertical_{}", vmap.id),
                    kind: "vertical_route".to_string(),
                    waypoints: vmap
                        .zone
                        .waypoints
                        .iter()
                        .map(|w| Vec3::from_array(*w))
                        .collect(),
                    width: 3.5,
                });
            }

            for vmod in &vmap.modules {
                let origin = Vec3::from_array(vmod.origin);
                if let Some(ref supp) = vmod.support_surface {
                    let top_y = origin.y + supp.center[1];
                    if top_y >= 2.0 {
                        overhead_zones.push(RectZone::from_center_size(
                            origin.x + supp.center[0],
                            origin.z + supp.center[2],
                            supp.size_m[0],
                            supp.size_m[2],
                            top_y,
                        ));
                    }
                }
                for cm in &vmod.collision {
                    if cm.shape == "cuboid"
                        && let (Some(pos), Some(sz)) = (cm.position, cm.size_m)
                    {
                        let y_min = pos[1] - sz[1] * 0.5;
                        let y_max = pos[1] + sz[1] * 0.5;
                        if y_min < 2.2 && y_max > 0.15 {
                            solid_obstacles.push(ObstacleFootprint {
                                center: Vec2::new(pos[0], pos[2]),
                                half_extents: Vec2::new(sz[0] * 0.5, sz[2] * 0.5),
                                yaw: 0.0,
                            });
                        }
                    } else if cm.shape == "trimesh" {
                        solid_obstacles.push(ObstacleFootprint {
                            center: Vec2::new(origin.x, origin.z),
                            half_extents: Vec2::new(vmod.size_m[0] * 0.5, vmod.size_m[2] * 0.5),
                            yaw: 0.0,
                        });
                    }
                }
            }
        }

        let mut jump_pads = Vec::new();
        let mut portal_socket = None;
        let mut terminals = Vec::new();
        for inter in &map.interactives {
            let pos = Vec3::from_array(inter.position);
            match inter.kind.as_str() {
                "jump_pad" => jump_pads.push(pos),
                "portal" => portal_socket = Some(pos),
                "terminal" => terminals.push(InteractiveTerminalSpec {
                    id: inter.id.clone(),
                    position: pos,
                }),
                _ => {}
            }
        }

        let mut ice_zones = Vec::new();
        let mut crusher_pistons = Vec::new();
        let mut gravity_wells = Vec::new();
        let mut barrel_spawns = Vec::new();
        let mut pinball_bumpers = Vec::new();
        let mut laser_pylons = Vec::new();
        let mut cryo_mines = Vec::new();
        for hz in &map.hazards {
            let pos = Vec3::from_array(hz.position);
            match hz.kind.as_str() {
                "ice_zone" => {
                    let sz = hz.size_m.unwrap_or([14.0, 0.1, 25.0]);
                    ice_zones.push(RectZone::from_center_size(pos.x, pos.z, sz[0], sz[2], pos.y));
                }
                "crusher_piston" => crusher_pistons.push(pos),
                "gravity_well" => gravity_wells.push(pos),
                "explosive_barrel" => barrel_spawns.push(pos),
                "pinball_bumper" => pinball_bumpers.push(pos),
                "laser_pylon" => laser_pylons.push(pos),
                "cryo_mine" => cryo_mines.push(pos),
                _ => {}
            }
        }

        let mut layout = Self {
            seed,
            act,
            archetype,
            authored_map: Some(map),
            vertical_map,
            climb_surfaces,
            ledges,
            stacking_zones,
            vertical_grapple_transfer,
            sunken_zones,
            raised_zones,
            overhead_zones,
            solid_obstacles,
            encounter_zones,
            nav_lanes,
            portal_socket,
            terminals,
            ice_zones,
            deck_slabs,
            catwalks: Vec::new(),
            ramps,
            pillars: Vec::new(),
            barrel_spawns,
            jump_pads,
            spike_pillars: Vec::new(),
            grapple_anchors,
            pinball_bumpers,
            crusher_pistons,
            laser_pylons,
            cryo_mines,
            gravity_wells,
            shrine_spawns: Vec::new(),
            lootbox_drops: Vec::new(),
            player_spawn,
            player_spawn_yaw,
        };

        // 5. Register all authored marker footprints before seeded combat-economy augmentation
        let mut occupied: Vec<(Vec2, f32)> = vec![(
            Vec2::new(layout.player_spawn.x, layout.player_spawn.z),
            10.0,
        )];
        if let Some(ps) = layout.portal_socket {
            occupied.push((Vec2::new(ps.x, ps.z), 9.0));
        }
        for t in &layout.terminals {
            occupied.push((Vec2::new(t.position.x, t.position.z), 5.0));
        }
        for e in &layout.encounter_zones {
            occupied.push((Vec2::new(e.position.x, e.position.z), 4.5));
        }
        for p in &layout.crusher_pistons {
            occupied.push((Vec2::new(p.x, p.z), 8.0));
        }
        for p in &layout.gravity_wells {
            occupied.push((Vec2::new(p.x, p.z), 8.5));
        }
        for p in &layout.pinball_bumpers {
            occupied.push((Vec2::new(p.x, p.z), 7.5));
        }
        for p in &layout.jump_pads {
            occupied.push((Vec2::new(p.x, p.z), 6.5));
        }
        for p in &layout.barrel_spawns {
            occupied.push((Vec2::new(p.x, p.z), 5.0));
        }
        if let Some(ref vmap) = layout.vertical_map {
            occupied.push((Vec2::new(vmap.zone.approach[0], vmap.zone.approach[2]), 5.5));
            occupied.push((Vec2::new(vmap.zone.stacking[0], vmap.zone.stacking[2]), 5.5));
            for vmod in &vmap.modules {
                let rad = (vmod.size_m[0].max(vmod.size_m[2]) * 0.5 + 2.5).max(4.0);
                occupied.push((Vec2::new(vmod.origin[0], vmod.origin[2]), rad));
            }
        }

        // Seeded Spike Pillars (4-6 per authored arena)
        let target_spikes = rng.usize(4..=6);
        for _ in 0..target_spikes {
            if let Some(pt) = layout.try_pick_point(rng, 12.0, 62.0, 9.5, &occupied) {
                layout.spike_pillars.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 8.0));
            }
        }

        // Augment Pinball Bumpers to 4-6 total (keeping authored bumpers first!)
        let target_bumpers = rng.usize(4..=6);
        while layout.pinball_bumpers.len() < target_bumpers {
            if let Some(pt) = layout.try_pick_point(rng, 12.0, 58.0, 9.5, &occupied) {
                layout.pinball_bumpers.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 8.0));
            } else {
                break;
            }
        }

        // Act-specific signature hazard augmentation (preserving authored positions!)
        match act {
            BiomeAct::Act1Foundry => {
                while layout.crusher_pistons.len() < 3 {
                    if let Some(pt) = layout.try_pick_point(rng, 14.0, 56.0, 11.0, &occupied) {
                        layout.crusher_pistons.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 9.5));
                    } else {
                        break;
                    }
                }
            }
            BiomeAct::Act2CryoVault => {
                while layout.laser_pylons.len() < 3 {
                    if let Some(pt) = layout.try_pick_point(rng, 16.0, 60.0, 12.0, &occupied) {
                        layout.laser_pylons.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 10.5));
                    } else {
                        break;
                    }
                }
                while layout.cryo_mines.len() < 5 {
                    if let Some(pt) = layout.try_pick_point(rng, 12.0, 60.0, 8.5, &occupied) {
                        layout.cryo_mines.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 7.0));
                    } else {
                        break;
                    }
                }
            }
            BiomeAct::Act3ReactorCore => {
                while layout.gravity_wells.len() < 4 {
                    if let Some(pt) = layout.try_pick_point(rng, 18.0, 60.0, 12.0, &occupied) {
                        layout.gravity_wells.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 10.0));
                    } else {
                        break;
                    }
                }
            }
        }

        // Augment Jump Pads to 5-6 total (keeping authored jump pads first!)
        let target_pads = rng.usize(5..=6);
        while layout.jump_pads.len() < target_pads {
            if let Some(pt) = layout.try_pick_point(rng, 14.0, 64.0, 9.0, &occupied) {
                layout.jump_pads.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 7.5));
            } else {
                break;
            }
        }

        // 2-3 Blood Altars (Shrines)
        let shrine_count = rng.usize(2..=3);
        for _ in 0..shrine_count {
            if let Some(pt) = layout.try_pick_point(rng, 18.0, 62.0, 12.0, &occupied) {
                layout.shrine_spawns.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 10.5));
            }
        }

        // Augment Explosive Barrels to 14-18 total (preserving authored barrel positions first,
        // while keeping index 0 seeded or rotated so consecutive runs have distinct layout fingerprints!)
        let target_barrels = rng.usize(14..=18);
        let mut seeded_barrels = Vec::new();
        while layout.barrel_spawns.len() + seeded_barrels.len() < target_barrels {
            if let Some(pt) = layout.try_pick_point(rng, 10.0, 68.0, 6.0, &occupied) {
                seeded_barrels.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 5.2));
            } else {
                break;
            }
        }
        // Put the first seeded barrel first so `layout_fingerprint` varies cleanly per run seed,
        // while retaining every single authored barrel marker in the arena.
        if let Some(first_seeded) = seeded_barrels.first().copied() {
            layout.barrel_spawns.insert(0, first_seeded);
            layout.barrel_spawns.extend(seeded_barrels.into_iter().skip(1));
        }

        // 10-12 Safe Lootbox Drop Points
        let loot_count = rng.usize(10..=12);
        let mut loot_occ = occupied.clone();
        for _ in 0..loot_count {
            if let Some(pt) = layout.try_pick_point(rng, 10.0, 64.0, 6.5, &loot_occ) {
                layout.lootbox_drops.push(pt);
                loot_occ.push((Vec2::new(pt.x, pt.z), 7.5));
            }
        }
        if layout.lootbox_drops.is_empty() {
            layout.lootbox_drops.push(layout.player_spawn);
        }

        layout
    }

    fn build_procedural_layout(
        seed: u64,
        act: BiomeAct,
        archetype: ArenaArchetype,
        rng: &mut fastrand::Rng,
    ) -> Self {
        let twin_rotated = rng.bool();
        let outer_edge = ARENA_HALF_SIZE + WALL_THICKNESS; // 82.0

        let mut sunken_zones = Vec::new();
        let mut raised_zones = Vec::new();
        let mut deck_slabs: Vec<(Vec3, Vec3)> = Vec::new();
        let mut catwalks = Vec::new();
        let mut ramps = Vec::new();
        let mut pillars = Vec::new();
        let mut grapple_anchors = Vec::new();

        let make_ramp = build_ramp_spec;

        match archetype {
            ArenaArchetype::SunkenFoundry => {
                let pit_half = 22.0 + rng.f32() * 4.0; // 22..26m central killbox
                let pit_y = PIT_FLOOR_Y;
                sunken_zones.push(RectZone::from_center_size(
                    0.0,
                    0.0,
                    pit_half * 2.0,
                    pit_half * 2.0,
                    pit_y,
                ));

                // 4 non-overlapping deck slabs framing the central pit
                let deck_depth = outer_edge - pit_half;
                let deck_center = pit_half + deck_depth * 0.5;
                deck_slabs.push((
                    Vec3::new(0.0, -1.0, -deck_center),
                    Vec3::new(outer_edge * 2.0, 2.0, deck_depth),
                ));
                deck_slabs.push((
                    Vec3::new(0.0, -1.0, deck_center),
                    Vec3::new(outer_edge * 2.0, 2.0, deck_depth),
                ));
                deck_slabs.push((
                    Vec3::new(-deck_center, -1.0, 0.0),
                    Vec3::new(deck_depth, 2.0, pit_half * 2.0),
                ));
                deck_slabs.push((
                    Vec3::new(deck_center, -1.0, 0.0),
                    Vec3::new(deck_depth, 2.0, pit_half * 2.0),
                ));

                // 4 wide smooth-slope pit ramps (12m wide)
                let pit_run = 7.5;
                ramps.push(make_ramp(
                    "PitRampNorth",
                    Vec3::new(0.0, pit_y, -(pit_half - pit_run)),
                    Vec3::new(0.0, 0.0, -pit_half),
                    12.0,
                    0.6,
                ));
                ramps.push(make_ramp(
                    "PitRampSouth",
                    Vec3::new(0.0, pit_y, pit_half - pit_run),
                    Vec3::new(0.0, 0.0, pit_half),
                    12.0,
                    0.6,
                ));
                ramps.push(make_ramp(
                    "PitRampWest",
                    Vec3::new(-(pit_half - pit_run), pit_y, 0.0),
                    Vec3::new(-pit_half, 0.0, 0.0),
                    12.0,
                    0.6,
                ));
                ramps.push(make_ramp(
                    "PitRampEast",
                    Vec3::new(pit_half - pit_run, pit_y, 0.0),
                    Vec3::new(pit_half, 0.0, 0.0),
                    12.0,
                    0.6,
                ));

                // 4 Corner Bastions (20x20, y = 4.6m) + ramps + perimeter catwalks
                let b_size = 20.0f32;
                let b_y = 4.6f32;
                let b_center = ARENA_HALF_SIZE - b_size * 0.5; // 70.0
                let b_inner = ARENA_HALF_SIZE - b_size; // 60.0
                for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    raised_zones.push(RectZone::from_center_size(
                        sx * b_center,
                        sz * b_center,
                        b_size,
                        b_size,
                        b_y,
                    ));
                    ramps.push(make_ramp(
                        "BastionRamp",
                        Vec3::new(sx * (b_inner - 11.5), 0.0, sz * (b_inner + 4.0)),
                        Vec3::new(sx * b_inner, b_y, sz * (b_inner + 4.0)),
                        6.0,
                        0.65,
                    ));
                }

                // 4 Perimeter Catwalk Bridges connecting corner bastions (cleanly offset from BastionRamps!)
                let cw_span = b_inner * 2.0; // 120m
                let cw_offset = 73.0;
                catwalks.push(CatwalkSpec {
                    name: "CatwalkNorth",
                    center_top: Vec3::new(0.0, b_y, -cw_offset),
                    span: cw_span,
                    width: 5.0,
                    along_x: true,
                    side_sign: -1.0,
                    has_railings: true,
                });
                catwalks.push(CatwalkSpec {
                    name: "CatwalkSouth",
                    center_top: Vec3::new(0.0, b_y, cw_offset),
                    span: cw_span,
                    width: 5.0,
                    along_x: true,
                    side_sign: 1.0,
                    has_railings: true,
                });
                catwalks.push(CatwalkSpec {
                    name: "CatwalkWest",
                    center_top: Vec3::new(-cw_offset, b_y, 0.0),
                    span: cw_span,
                    width: 5.0,
                    along_x: false,
                    side_sign: -1.0,
                    has_railings: true,
                });
                catwalks.push(CatwalkSpec {
                    name: "CatwalkEast",
                    center_top: Vec3::new(cw_offset, b_y, 0.0),
                    span: cw_span,
                    width: 5.0,
                    along_x: false,
                    side_sign: 1.0,
                    has_railings: true,
                });

