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

                // 4 inner foundry grapple pillars around the killbox + 4 outer flank pillars
                let p_dist = pit_half + 7.5;
                for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let bx = sx * p_dist;
                    let bz = sz * p_dist;
                    pillars.push(PillarSpec {
                        base_pos: Vec3::new(bx, 0.0, bz),
                        width: 2.8,
                        height: 12.5,
                        grapple_anchor: true,
                    });
                    grapple_anchors.push(Vec3::new(bx, 8.5, bz));

                    let ox = sx * 44.0;
                    let oz = sz * 44.0;
                    pillars.push(PillarSpec {
                        base_pos: Vec3::new(ox, 0.0, oz),
                        width: 2.6,
                        height: 13.0,
                        grapple_anchor: true,
                    });
                    grapple_anchors.push(Vec3::new(ox, 9.5, oz));
                }
            }

            ArenaArchetype::SkybridgeCitadel => {
                // Full solid main deck at y = 0.0
                deck_slabs.push((
                    Vec3::new(0.0, -1.0, 0.0),
                    Vec3::new(outer_edge * 2.0, 2.0, outer_edge * 2.0),
                ));

                // Central Elevated Citadel Dais (30..36m wide, y = 3.6m) + 4 wide radial ramps
                let dais_half = 15.0 + rng.f32() * 3.0;
                let dais_y = 3.6f32;
                raised_zones.push(RectZone::from_center_size(
                    0.0,
                    0.0,
                    dais_half * 2.0,
                    dais_half * 2.0,
                    dais_y,
                ));
                let dais_run = 10.5;
                ramps.push(make_ramp(
                    "CitadelRampNorth",
                    Vec3::new(0.0, 0.0, -(dais_half + dais_run)),
                    Vec3::new(0.0, dais_y, -dais_half),
                    10.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "CitadelRampSouth",
                    Vec3::new(0.0, 0.0, dais_half + dais_run),
                    Vec3::new(0.0, dais_y, dais_half),
                    10.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "CitadelRampWest",
                    Vec3::new(-(dais_half + dais_run), 0.0, 0.0),
                    Vec3::new(-dais_half, dais_y, 0.0),
                    10.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "CitadelRampEast",
                    Vec3::new(dais_half + dais_run, 0.0, 0.0),
                    Vec3::new(dais_half, dais_y, 0.0),
                    10.0,
                    0.65,
                ));

                // 4 Corner Citadel Towers (18x18, y = 5.0m) + ramps + high skybridges
                let t_size = 18.0f32;
                let t_y = 5.0f32;
                let t_center = ARENA_HALF_SIZE - t_size * 0.5; // 71.0
                let t_inner = ARENA_HALF_SIZE - t_size; // 62.0
                for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    raised_zones.push(RectZone::from_center_size(
                        sx * t_center,
                        sz * t_center,
                        t_size,
                        t_size,
                        t_y,
                    ));
                    ramps.push(make_ramp(
                        "TowerRamp",
                        Vec3::new(sx * (t_inner - 12.0), 0.0, sz * (t_inner + 3.5)),
                        Vec3::new(sx * t_inner, t_y, sz * (t_inner + 3.5)),
                        5.8,
                        0.65,
                    ));
                }

                let cw_span = t_inner * 2.0; // 124m
                let cw_offset = 74.0;
                catwalks.push(CatwalkSpec {
                    name: "SkybridgeNorth",
                    center_top: Vec3::new(0.0, t_y, -cw_offset),
                    span: cw_span,
                    width: 4.8,
                    along_x: true,
                    side_sign: -1.0,
                    has_railings: true,
                });
                catwalks.push(CatwalkSpec {
                    name: "SkybridgeSouth",
                    center_top: Vec3::new(0.0, t_y, cw_offset),
                    span: cw_span,
                    width: 4.8,
                    along_x: true,
                    side_sign: 1.0,
                    has_railings: true,
                });
                catwalks.push(CatwalkSpec {
                    name: "SkybridgeWest",
                    center_top: Vec3::new(-cw_offset, t_y, 0.0),
                    span: cw_span,
                    width: 4.8,
                    along_x: false,
                    side_sign: -1.0,
                    has_railings: true,
                });
                catwalks.push(CatwalkSpec {
                    name: "SkybridgeEast",
                    center_top: Vec3::new(cw_offset, t_y, 0.0),
                    span: cw_span,
                    width: 4.8,
                    along_x: false,
                    side_sign: 1.0,
                    has_railings: true,
                });

                // 2 Cross-Arena High Skybridges spanning over mid-sectors at y = 5.0m (open drop lanes!)
                let cross_offset = if twin_rotated { 38.0 } else { 42.0 };
                catwalks.push(CatwalkSpec {
                    name: "CrossSkybridgeA",
                    center_top: Vec3::new(0.0, t_y, -cross_offset),
                    span: 90.0,
                    width: 4.4,
                    along_x: true,
                    side_sign: -1.0,
                    has_railings: false,
                });
                catwalks.push(CatwalkSpec {
                    name: "CrossSkybridgeB",
                    center_top: Vec3::new(0.0, t_y, cross_offset),
                    span: 90.0,
                    width: 4.4,
                    along_x: true,
                    side_sign: 1.0,
                    has_railings: false,
                });

                // 8 Tall Citadel Grapple Pylons
                for &(px, pz) in &[
                    (-26.0, -26.0),
                    (26.0, -26.0),
                    (-26.0, 26.0),
                    (26.0, 26.0),
                    (-48.0, 0.0),
                    (48.0, 0.0),
                    (0.0, -48.0),
                    (0.0, 48.0),
                ] {
                    pillars.push(PillarSpec {
                        base_pos: Vec3::new(px, 0.0, pz),
                        width: 2.6,
                        height: 13.5,
                        grapple_anchor: true,
                    });
                    grapple_anchors.push(Vec3::new(px, 10.0, pz));
                }
            }

            ArenaArchetype::PillarColosseum => {
                let pit_half = 27.0 + rng.f32() * 4.0; // 27..31m grand colosseum pit
                let pit_y = -1.8;
                sunken_zones.push(RectZone::from_center_size(
                    0.0,
                    0.0,
                    pit_half * 2.0,
                    pit_half * 2.0,
                    pit_y,
                ));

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

                // 4 grand 14m colosseum ramps into the sunken pit
                let pit_run = 7.0;
                ramps.push(make_ramp(
                    "ColosseumPitRampN",
                    Vec3::new(0.0, pit_y, -(pit_half - pit_run)),
                    Vec3::new(0.0, 0.0, -pit_half),
                    14.0,
                    0.6,
                ));
                ramps.push(make_ramp(
                    "ColosseumPitRampS",
                    Vec3::new(0.0, pit_y, pit_half - pit_run),
                    Vec3::new(0.0, 0.0, pit_half),
                    14.0,
                    0.6,
                ));
                ramps.push(make_ramp(
                    "ColosseumPitRampW",
                    Vec3::new(-(pit_half - pit_run), pit_y, 0.0),
                    Vec3::new(-pit_half, 0.0, 0.0),
                    14.0,
                    0.6,
                ));
                ramps.push(make_ramp(
                    "ColosseumPitRampE",
                    Vec3::new(pit_half - pit_run, pit_y, 0.0),
                    Vec3::new(pit_half, 0.0, 0.0),
                    14.0,
                    0.6,
                ));

                // 4 Raised Spectator Terrace Bastions along cardinal edges (y = 3.4m) + ramps
                let ter_y = 3.4f32;
                let ter_depth = 16.0f32;
                let ter_len = 56.0f32;
                let ter_center = ARENA_HALF_SIZE - ter_depth * 0.5; // 72.0
                let ter_inner = ARENA_HALF_SIZE - ter_depth; // 64.0
                raised_zones.push(RectZone::from_center_size(0.0, -ter_center, ter_len, ter_depth, ter_y));
                raised_zones.push(RectZone::from_center_size(0.0, ter_center, ter_len, ter_depth, ter_y));
                raised_zones.push(RectZone::from_center_size(-ter_center, 0.0, ter_depth, ter_len, ter_y));
                raised_zones.push(RectZone::from_center_size(ter_center, 0.0, ter_depth, ter_len, ter_y));

                ramps.push(make_ramp(
                    "TerraceRampN",
                    Vec3::new(0.0, 0.0, -(ter_inner - 9.5)),
                    Vec3::new(0.0, ter_y, -ter_inner),
                    9.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "TerraceRampS",
                    Vec3::new(0.0, 0.0, ter_inner - 9.5),
                    Vec3::new(0.0, ter_y, ter_inner),
                    9.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "TerraceRampW",
                    Vec3::new(-(ter_inner - 9.5), 0.0, 0.0),
                    Vec3::new(-ter_inner, ter_y, 0.0),
                    9.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "TerraceRampE",
                    Vec3::new(ter_inner - 9.5, 0.0, 0.0),
                    Vec3::new(ter_inner, ter_y, 0.0),
                    9.0,
                    0.65,
                ));

                // 2 Elevated Overlook Catwalks flanking the pit at y = 4.6m
                catwalks.push(CatwalkSpec {
                    name: "ColosseumCatwalkA",
                    center_top: Vec3::new(-46.0, 4.6, 0.0),
                    span: 84.0,
                    width: 4.4,
                    along_x: false,
                    side_sign: -1.0,
                    has_railings: false,
                });
                catwalks.push(CatwalkSpec {
                    name: "ColosseumCatwalkB",
                    center_top: Vec3::new(46.0, 4.6, 0.0),
                    span: 84.0,
                    width: 4.4,
                    along_x: false,
                    side_sign: 1.0,
                    has_railings: false,
                });

                // Monumental 8-Pillar Colonnade ring around the pit rim
                let ring_r = pit_half + 9.5;
                let phase = rng.f32() * 0.25;
                for i in 0..8 {
                    let ang = (i as f32 / 8.0) * std::f32::consts::TAU + std::f32::consts::FRAC_PI_8 + phase;
                    let px = ang.cos() * ring_r;
                    let pz = ang.sin() * ring_r;
                    pillars.push(PillarSpec {
                        base_pos: Vec3::new(px, 0.0, pz),
                        width: 3.0,
                        height: 14.0,
                        grapple_anchor: true,
                    });
                    grapple_anchors.push(Vec3::new(px, 10.0, pz));
                }
            }

            ArenaArchetype::TwinCraterYard => {
                // Dual Sunken Craters separated by a Raised Central Spine Causeway!
                // Randomly oriented East/West (`!twin_rotated`) or North/South (`twin_rotated`)
                let pit_y = PIT_FLOOR_Y;
                let c_inner = 15.0f32;
                let c_outer = 55.0f32;
                let c_span_half = 26.0f32; // -26..+26

                let orient = |x: f32, z: f32| -> (f32, f32) {
                    if twin_rotated { (z, x) } else { (x, z) }
                };
                let orient_v3 = |v: Vec3| -> Vec3 {
                    if twin_rotated {
                        Vec3::new(v.z, v.y, v.x)
                    } else {
                        v
                    }
                };
                let orient_rect = |min_x: f32, max_x: f32, min_z: f32, max_z: f32, y: f32| -> RectZone {
                    if twin_rotated {
                        RectZone {
                            min_x: min_z,
                            max_x: max_z,
                            min_z: min_x,
                            max_z: max_x,
                            y,
                        }
                    } else {
                        RectZone {
                            min_x,
                            max_x,
                            min_z,
                            max_z,
                            y,
                        }
                    }
                };

                // Two craters
                sunken_zones.push(orient_rect(-c_outer, -c_inner, -c_span_half, c_span_half, pit_y));
                sunken_zones.push(orient_rect(c_inner, c_outer, -c_span_half, c_span_half, pit_y));

                // 5 non-overlapping deck slabs at y = 0.0 framing the 2 craters cleanly
                let ns_depth = outer_edge - c_span_half; // 56m
                let ns_center = c_span_half + ns_depth * 0.5;
                let outer_strip_w = outer_edge - c_outer; // 27m
                let outer_strip_c = c_outer + outer_strip_w * 0.5;

                let raw_decks = [
                    (
                        Vec3::new(0.0, -1.0, -ns_center),
                        Vec3::new(outer_edge * 2.0, 2.0, ns_depth),
                    ),
                    (
                        Vec3::new(0.0, -1.0, ns_center),
                        Vec3::new(outer_edge * 2.0, 2.0, ns_depth),
                    ),
                    (
                        Vec3::new(-outer_strip_c, -1.0, 0.0),
                        Vec3::new(outer_strip_w, 2.0, c_span_half * 2.0),
                    ),
                    (
                        Vec3::new(0.0, -1.0, 0.0),
                        Vec3::new(c_inner * 2.0, 2.0, c_span_half * 2.0),
                    ),
                    (
                        Vec3::new(outer_strip_c, -1.0, 0.0),
                        Vec3::new(outer_strip_w, 2.0, c_span_half * 2.0),
                    ),
                ];
                for (pos, size) in raw_decks {
                    if twin_rotated {
                        deck_slabs.push((
                            Vec3::new(pos.z, pos.y, pos.x),
                            Vec3::new(size.z, size.y, size.x),
                        ));
                    } else {
                        deck_slabs.push((pos, size));
                    }
                }

                // Ramps into both craters (North & South of each crater)
                let crater_cx = (c_inner + c_outer) * 0.5; // 35.0
                for sx in [-1.0f32, 1.0] {
                    ramps.push(make_ramp(
                        "CraterRampA",
                        orient_v3(Vec3::new(sx * crater_cx, pit_y, -(c_span_half - 7.5))),
                        orient_v3(Vec3::new(sx * crater_cx, 0.0, -c_span_half)),
                        11.0,
                        0.6,
                    ));
                    ramps.push(make_ramp(
                        "CraterRampB",
                        orient_v3(Vec3::new(sx * crater_cx, pit_y, c_span_half - 7.5)),
                        orient_v3(Vec3::new(sx * crater_cx, 0.0, c_span_half)),
                        11.0,
                        0.6,
                    ));
                }

                // Raised Central Spine Causeway dividing the two craters (y = 2.4m)
                let spine_y = 2.4f32;
                raised_zones.push(orient_rect(-9.0, 9.0, -32.0, 32.0, spine_y));
                ramps.push(make_ramp(
                    "SpineRampA",
                    orient_v3(Vec3::new(0.0, 0.0, -41.0)),
                    orient_v3(Vec3::new(0.0, spine_y, -32.0)),
                    10.0,
                    0.65,
                ));
                ramps.push(make_ramp(
                    "SpineRampB",
                    orient_v3(Vec3::new(0.0, 0.0, 41.0)),
                    orient_v3(Vec3::new(0.0, spine_y, 32.0)),
                    10.0,
                    0.65,
                ));

                // 2 Elevated Industrial Overlooks at ends (y = 4.4m) + dual ramps
                let ov_y = 4.4f32;
                raised_zones.push(orient_rect(-38.0, 38.0, -80.0, -64.0, ov_y));
                raised_zones.push(orient_rect(-38.0, 38.0, 64.0, 80.0, ov_y));
                for sx in [-22.0f32, 22.0] {
                    ramps.push(make_ramp(
                        "OverlookRampN",
                        orient_v3(Vec3::new(sx, 0.0, -52.5)),
                        orient_v3(Vec3::new(sx, ov_y, -64.0)),
                        6.5,
                        0.65,
                    ));
                    ramps.push(make_ramp(
                        "OverlookRampS",
                        orient_v3(Vec3::new(sx, 0.0, 52.5)),
                        orient_v3(Vec3::new(sx, ov_y, 64.0)),
                        6.5,
                        0.65,
                    ));
                }

                // 2 Elevated Catwalk Bridges spanning straight across the Twin Craters!
                for sx in [-1.0f32, 1.0] {
                    let (cx, cz) = orient(sx * crater_cx, 0.0);
                    catwalks.push(CatwalkSpec {
                        name: "CraterCatwalk",
                        center_top: Vec3::new(cx, ov_y, cz),
                        span: 128.0,
                        width: 4.6,
                        along_x: twin_rotated,
                        side_sign: sx,
                        has_railings: true,
                    });
                }

                // 8 Yard Grapple Pylons flanking the craters
                for &(px, pz) in &[
                    (-14.0, -30.0),
                    (14.0, -30.0),
                    (-14.0, 30.0),
                    (14.0, 30.0),
                    (-59.0, -28.0),
                    (59.0, -28.0),
                    (-59.0, 28.0),
                    (59.0, 28.0),
                ] {
                    let (ox, oz) = orient(px, pz);
                    pillars.push(PillarSpec {
                        base_pos: Vec3::new(ox, 0.0, oz),
                        width: 2.6,
                        height: 13.0,
                        grapple_anchor: true,
                    });
                    grapple_anchors.push(Vec3::new(ox, 9.5, oz));
                }
            }
        }

        // Add 2–4 additional seeded mid-arena grapple pylons (total 8–12 grapple anchors)
        let extra_pylons = rng.usize(2..=4);
        let mut layout = Self {
            seed,
            act,
            archetype,
            authored_map: None,
            vertical_map: None,
            climb_surfaces: Vec::new(),
            ledges: Vec::new(),
            stacking_zones: Vec::new(),
            vertical_grapple_transfer: None,
            sunken_zones,
            raised_zones,
            overhead_zones: Vec::new(),
            solid_obstacles: Vec::new(),
            encounter_zones: Vec::new(),
            nav_lanes: Vec::new(),
            portal_socket: None,
            terminals: Vec::new(),
            ice_zones: Vec::new(),
            deck_slabs,
            catwalks,
            ramps,
            pillars,
            barrel_spawns: Vec::new(),
            jump_pads: Vec::new(),
            spike_pillars: Vec::new(),
            grapple_anchors,
            pinball_bumpers: Vec::new(),
            crusher_pistons: Vec::new(),
            laser_pylons: Vec::new(),
            cryo_mines: Vec::new(),
            gravity_wells: Vec::new(),
            shrine_spawns: Vec::new(),
            lootbox_drops: Vec::new(),
            player_spawn: Vec3::new(0.0, 0.0, 48.0),
            player_spawn_yaw: None,
        };

        // Pick guaranteed clear player spawn point first
        layout.player_spawn = layout.pick_seeded_clear_point(rng, 10.0, 32.0, 56.0, &[], 0.0);

        // Add extra grapple pylons (bringing total to 10-12)
        let mut occupied: Vec<(Vec2, f32)> = vec![(
            Vec2::new(layout.player_spawn.x, layout.player_spawn.z),
            12.0,
        )];
        for p in &layout.pillars {
            occupied.push((Vec2::new(p.base_pos.x, p.base_pos.z), 5.5));
        }

        for _ in 0..extra_pylons {
            if layout.grapple_anchors.len() >= 12 {
                break;
            }
            if let Some(pt) = layout.try_pick_point(rng, 14.0, 62.0, 8.0, &occupied) {
                let h = 12.5 + rng.f32() * 2.5;
                layout.pillars.push(PillarSpec {
                    base_pos: pt,
                    width: 2.4,
                    height: h,
                    grapple_anchor: true,
                });
                layout
                    .grapple_anchors
                    .push(Vec3::new(pt.x, pt.y + h * 0.72, pt.z));
                occupied.push((Vec2::new(pt.x, pt.z), 8.0));
            }
        }

        // 6–8 Spike Pillar hazards
        let spike_count = rng.usize(6..=8);
        for _ in 0..spike_count {
            if let Some(pt) = layout.try_pick_point(rng, 8.0, 56.0, 9.5, &occupied) {
                layout.spike_pillars.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 8.0));
            }
        }

        // 4–6 Glowing Pinball Bumpers (animated hazard_bounce_bumper.glb!)
        let bumper_count = rng.usize(4..=6);
        for _ in 0..bumper_count {
            if let Some(pt) = layout.try_pick_point(rng, 10.0, 54.0, 10.0, &occupied) {
                layout.pinball_bumpers.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 8.5));
            }
        }

        // Biome-specific signature hazards per Act!
        match act {
            BiomeAct::Act1Foundry => {
                for _ in 0..3 {
                    if let Some(pt) = layout.try_pick_point(rng, 14.0, 54.0, 12.0, &occupied) {
                        layout.crusher_pistons.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 10.0));
                    }
                }
            }
            BiomeAct::Act2CryoVault => {
                // Low-friction cryo ice zones flanking the central Skybridge dais (clear of ramps & pillars)
                layout
                    .ice_zones
                    .push(RectZone::from_center_size(-38.0, 0.0, 16.0, 32.0, 0.0));
                layout
                    .ice_zones
                    .push(RectZone::from_center_size(38.0, 0.0, 16.0, 32.0, 0.0));
                for _ in 0..3 {
                    if let Some(pt) = layout.try_pick_point(rng, 18.0, 56.0, 14.0, &occupied) {
                        layout.laser_pylons.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 11.0));
                    }
                }
                for _ in 0..5 {
                    if let Some(pt) = layout.try_pick_point(rng, 12.0, 56.0, 9.0, &occupied) {
                        layout.cryo_mines.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 7.5));
                    }
                }
            }
            BiomeAct::Act3ReactorCore => {
                for _ in 0..4 {
                    if let Some(pt) = layout.try_pick_point(rng, 14.0, 56.0, 13.0, &occupied) {
                        layout.gravity_wells.push(pt);
                        occupied.push((Vec2::new(pt.x, pt.z), 10.5));
                    }
                }
            }
        }

        // 6–8 Kinetic Jump Pads (distributed across inner & outer rings)
        let pad_count = rng.usize(6..=8);
        for _ in 0..pad_count {
            if let Some(pt) = layout.try_pick_point(rng, 12.0, 62.0, 9.0, &occupied) {
                layout.jump_pads.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 7.5));
            }
        }

        // 2–3 Blood Altars (Shrines)
        let shrine_count = rng.usize(2..=3);
        for _ in 0..shrine_count {
            if let Some(pt) = layout.try_pick_point(rng, 20.0, 58.0, 14.0, &occupied) {
                layout.shrine_spawns.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 12.0));
            }
        }

        // 14–18 Explosive Barrels
        let barrel_count = rng.usize(14..=18);
        for _ in 0..barrel_count {
            if let Some(pt) = layout.try_pick_point(rng, 6.0, 68.0, 6.5, &occupied) {
                layout.barrel_spawns.push(pt);
                occupied.push((Vec2::new(pt.x, pt.z), 5.5));
            }
        }

        // 10–12 Safe Lootbox Drop Points
        let loot_count = rng.usize(10..=12);
        let mut loot_occ = occupied.clone();
        for _ in 0..loot_count {
            if let Some(pt) = layout.try_pick_point(rng, 8.0, 62.0, 7.0, &loot_occ) {
                layout.lootbox_drops.push(pt);
                loot_occ.push((Vec2::new(pt.x, pt.z), 8.0));
            }
        }
        // Fallback guarantee so lists are never empty
        if layout.lootbox_drops.is_empty() {
            layout.lootbox_drops.push(Vec3::new(0.0, layout.ground_y_at(0.0, 0.0), 0.0));
        }

        layout
    }

    fn try_pick_point(
        &self,
        rng: &mut fastrand::Rng,
        min_r: f32,
        max_r: f32,
        min_clearance: f32,
        occupied: &[(Vec2, f32)],
    ) -> Option<Vec3> {
        for _ in 0..72 {
            let angle = rng.f32() * std::f32::consts::TAU;
            let dist = min_r + rng.f32() * (max_r - min_r);
            let x = (angle.cos() * dist).clamp(-(ARENA_HALF_SIZE - 8.0), ARENA_HALF_SIZE - 8.0);
            let z = (angle.sin() * dist).clamp(-(ARENA_HALF_SIZE - 8.0), ARENA_HALF_SIZE - 8.0);
            if !self.is_surface_flat_and_clear(x, z, 3.2) {
                continue;
            }
            let p2 = Vec2::new(x, z);
            if occupied
                .iter()
                .any(|&(o, r)| p2.distance(o) < r.max(min_clearance))
            {
                continue;
            }
            return Some(Vec3::new(x, self.ground_y_at(x, z), z));
        }
        None
    }

    fn pick_seeded_clear_point(
        &self,
        rng: &mut fastrand::Rng,
        clearance: f32,
        min_r: f32,
        max_r: f32,
        occupied: &[(Vec2, f32)],
        fallback_z: f32,
    ) -> Vec3 {
        if let Some(pt) = self.try_pick_point(rng, min_r, max_r, clearance, occupied) {
            return pt;
        }
        let y = self.ground_y_at(0.0, fallback_z);
        Vec3::new(0.0, y, fallback_z)
    }

    /// Returns the solid base ground surface height at `(x, z)` (excluding overhead catwalks so entities walking underneath don't snap upward).
    pub fn ground_y_at(&self, x: f32, z: f32) -> f32 {
        for rz in &self.raised_zones {
            if rz.contains_inset(x, z, 0.0) {
                return rz.y;
            }
        }
        for sz in &self.sunken_zones {
            if sz.contains_inset(x, z, 0.35) {
                return sz.y;
            }
        }
        0.0
    }

    /// Returns the closest walkable surface height at or below `ref_y + 0.85` (including
    /// authored balconies, bridges, terraces, and ramps).
    #[allow(dead_code)]
    pub fn surface_y_near(&self, x: f32, z: f32, ref_y: f32) -> f32 {
        let mut best = self.ground_y_at(x, z);
        let mut best_dist = (ref_y - best).abs();
        for oz in &self.overhead_zones {
            if oz.contains_inset(x, z, 0.0) && oz.y <= ref_y + 0.85 {
                let d = (ref_y - oz.y).abs();
                if d < best_dist {
                    best = oz.y;
                    best_dist = d;
                }
            }
        }
        for r in &self.ramps {
            if r.footprint.contains_inset(x, z, 0.0) {
                let horiz = Vec2::new(r.high_pt.x - r.low_pt.x, r.high_pt.z - r.low_pt.z);
                let len_sq = horiz.length_squared().max(0.01);
                let t = (Vec2::new(x - r.low_pt.x, z - r.low_pt.z).dot(horiz) / len_sq)
                    .clamp(0.0, 1.0);
                let ry = r.low_pt.y + (r.high_pt.y - r.low_pt.y) * t;
                if ry <= ref_y + 1.0 {
                    let d = (ref_y - ry).abs();
                    if d < best_dist {
                        best = ry;
                        best_dist = d;
                    }
                }
            }
        }
        best
    }

    pub fn min_floor_y(&self) -> f32 {
        self.sunken_zones
            .iter()
            .map(|z| z.y)
            .fold(0.0f32, f32::min)
    }

    /// Returns true if `(x, z)` is not on a ramp slope, not straddling an elevation step edge,
    /// and clear of pillars, authored architecture obstacles, terminals, and portal sockets.
    pub fn is_surface_flat_and_clear(&self, x: f32, z: f32, edge_margin: f32) -> bool {
        if x.abs() > ARENA_HALF_SIZE - 5.5 || z.abs() > ARENA_HALF_SIZE - 5.5 {
            return false;
        }
        for rz in &self.raised_zones {
            if rz.near_edge(x, z, edge_margin) {
                return false;
            }
        }
        for sz in &self.sunken_zones {
            if sz.near_edge(x, z, edge_margin) {
                return false;
            }
        }
        for r in &self.ramps {
            if r.footprint.contains_inset(x, z, -1.5) {
                return false;
            }
        }
        for p in &self.pillars {
            let d = Vec2::new(x - p.base_pos.x, z - p.base_pos.z).length();
            if d < p.width * 0.5 + edge_margin {
                return false;
            }
        }
        for obs in &self.solid_obstacles {
            if obs.contains_padded(x, z, edge_margin.min(2.2)) {
                return false;
            }
        }
        let p2 = Vec2::new(x, z);
        for t in &self.terminals {
            if Vec2::new(t.position.x, t.position.z).distance(p2) < edge_margin.min(2.0) + 1.4 {
                return false;
            }
        }
        if let Some(ps) = self.portal_socket
            && Vec2::new(ps.x, ps.z).distance(p2) < edge_margin.min(2.0) + 2.5
        {
            return false;
        }
        true
    }

    /// Returns true if `(x, z)` is clear of structural pillars, spike pillars, jump pads, and pinball bumpers.
    pub fn is_tactical_clear(&self, x: f32, z: f32, margin: f32) -> bool {
        if !self.is_surface_flat_and_clear(x, z, margin) {
            return false;
        }
        let p2 = Vec2::new(x, z);
        if self
            .spike_pillars
            .iter()
            .any(|s| Vec2::new(s.x, s.z).distance(p2) < margin + 1.8)
        {
            return false;
        }
        if self
            .pinball_bumpers
            .iter()
            .any(|b| Vec2::new(b.x, b.z).distance(p2) < margin + 2.2)
        {
            return false;
        }
        if self
            .jump_pads
            .iter()
            .any(|j| Vec2::new(j.x, j.z).distance(p2) < margin + 2.4)
        {
            return false;
        }
        if self
            .crusher_pistons
            .iter()
            .any(|c| Vec2::new(c.x, c.z).distance(p2) < margin + 2.6)
        {
            return false;
        }
        if self
            .laser_pylons
            .iter()
            .any(|l| Vec2::new(l.x, l.z).distance(p2) < margin + 2.2)
        {
            return false;
        }
        if self
            .gravity_wells
            .iter()
            .any(|g| Vec2::new(g.x, g.z).distance(p2) < margin + 2.6)
        {
            return false;
        }
        true
    }

    /// Picks a validated tactical-clear point in a `(min_dist..=max_dist)` flanking ring around the
    /// player, preferring matching elevation and never spawning on the opposite side of the 160m arena.
    pub fn pick_flanking_ring_point(
        &self,
        player_pos: Vec3,
        min_dist: f32,
        max_dist: f32,
    ) -> Vec3 {
        let margin = ARENA_HALF_SIZE - 8.0;
        let player_floor = self.ground_y_at(player_pos.x, player_pos.z);
        let span = (max_dist - min_dist).max(1.0);

        // Pass 1: Preferred flanking ring on the player's current elevation tier
        for _ in 0..36 {
            let angle = fastrand::f32() * std::f32::consts::TAU;
            let dist = min_dist + fastrand::f32() * span;
            let x = (player_pos.x + angle.cos() * dist).clamp(-margin, margin);
            let z = (player_pos.z + angle.sin() * dist).clamp(-margin, margin);
            if !self.is_tactical_clear(x, z, 2.8) {
                continue;
            }
            let actual_dist = Vec2::new(x - player_pos.x, z - player_pos.z).length();
            let gy = self.ground_y_at(x, z);
            if (min_dist..=max_dist).contains(&actual_dist) && (gy - player_floor).abs() <= 1.2 {
                return Vec3::new(x, gy, z);
            }
        }

        // Pass 2: Any tactical-clear point inside the ring regardless of elevation tier
        for _ in 0..36 {
            let angle = fastrand::f32() * std::f32::consts::TAU;
            let dist = min_dist + fastrand::f32() * span;
            let x = (player_pos.x + angle.cos() * dist).clamp(-margin, margin);
            let z = (player_pos.z + angle.sin() * dist).clamp(-margin, margin);
            if !self.is_tactical_clear(x, z, 2.4) {
                continue;
            }
            let actual_dist = Vec2::new(x - player_pos.x, z - player_pos.z).length();
            if (min_dist..=max_dist).contains(&actual_dist) {
                return Vec3::new(x, self.ground_y_at(x, z), z);
            }
        }

        // Pass 3: Corner-escape inward arc toward arena center within the requested ring
        let to_center = Vec2::new(-player_pos.x, -player_pos.z);
        let base_angle = if to_center.length_squared() > 1.0 {
            to_center.y.atan2(to_center.x)
        } else {
            fastrand::f32() * std::f32::consts::TAU
        };
        for _ in 0..24 {
            let angle = base_angle + (fastrand::f32() * 2.0 - 1.0) * 1.15;
            let dist = min_dist + fastrand::f32() * (span * 0.85);
            let x = (player_pos.x + angle.cos() * dist).clamp(-margin, margin);
            let z = (player_pos.z + angle.sin() * dist).clamp(-margin, margin);
            if self.is_tactical_clear(x, z, 2.0) {
                return Vec3::new(x, self.ground_y_at(x, z), z);
            }
        }

        // Fallback: inward point at mid-ring distance from the player (never 120m across the map)
        let dir = if to_center.length_squared() > 1.0 {
            to_center.normalize()
        } else {
            Vec2::X
        };
        let fallback_dist = (min_dist + max_dist) * 0.5;
        let fx = (player_pos.x + dir.x * fallback_dist).clamp(-margin, margin);
        let fz = (player_pos.z + dir.y * fallback_dist).clamp(-margin, margin);
        Vec3::new(fx, self.ground_y_at(fx, fz), fz)
    }

    /// Proximity-biased reinforcement spawn point in a 16m-38m flanking ring around the player
    /// (outside immediate melee range, never 120m away on the opposite side of the 160m map).
    pub fn pick_action_spawn_point(&self, player_pos: Vec3) -> Vec3 {
        self.pick_flanking_ring_point(player_pos, 16.0, 38.0)
    }

    /// Picks a validated safe enemy/boss spawn point at tactical distance from the player,
    /// strongly preferring active combat range (14..=36m) and matching elevation so enemies engage immediately.
    pub fn pick_safe_spawn_point(&self, player_pos: Vec3) -> Vec3 {
        let margin = ARENA_HALF_SIZE - 10.0;
        let player_floor = self.ground_y_at(player_pos.x, player_pos.z);

        // Pass 1: Prefer close-to-mid range (14..=36m) on the same elevation tier as the player
        for _ in 0..32 {
            let angle = fastrand::f32() * std::f32::consts::TAU;
            let dist = 14.0 + fastrand::f32() * 22.0;
            let x = (player_pos.x + angle.cos() * dist).clamp(-margin, margin);
            let z = (player_pos.z + angle.sin() * dist).clamp(-margin, margin);
            if !self.is_tactical_clear(x, z, 3.2) {
                continue;
            }
            let actual_dist = Vec2::new(x - player_pos.x, z - player_pos.z).length();
            let gy = self.ground_y_at(x, z);
            if (14.0..=38.0).contains(&actual_dist) && (gy - player_floor).abs() <= 0.8 {
                return Vec3::new(x, gy, z);
            }
        }

        // Pass 2: Any clear flat point within 14..=48m
        for _ in 0..36 {
            let x = (fastrand::f32() * 2.0 - 1.0) * margin;
            let z = (fastrand::f32() * 2.0 - 1.0) * margin;
            if !self.is_tactical_clear(x, z, 3.2) {
                continue;
            }
            let dist = Vec2::new(x - player_pos.x, z - player_pos.z).length();
            if (14.0..=48.0).contains(&dist) {
                return Vec3::new(x, self.ground_y_at(x, z), z);
            }
        }

        // Fallback: pick opposite side at moderate 26m distance
        let opp = Vec2::new(-player_pos.x, -player_pos.z).normalize_or_zero() * 26.0;
        let fx = opp.x.clamp(-margin, margin);
        let fz = opp.y.clamp(-margin, margin);
        Vec3::new(fx, self.ground_y_at(fx, fz), fz)
    }

    /// Picks an authored encounter point matching `role` if clear and within tactical range,
    /// falling back smoothly to `pick_safe_spawn_point` / `pick_action_spawn_point`.
    pub fn pick_encounter_spawn_point(&self, role: &str, player_pos: Vec3) -> Vec3 {
        if !self.encounter_zones.is_empty() {
            let mut candidates: Vec<Vec3> = self
                .encounter_zones
                .iter()
                .filter(|e| e.role == role)
                .map(|e| e.position)
                .filter(|p| {
                    let d = Vec2::new(p.x - player_pos.x, p.z - player_pos.z).length();
                    (10.0..=68.0).contains(&d)
                })
                .collect();
            if !candidates.is_empty() {
                let idx = fastrand::usize(..candidates.len());
                let base = candidates.swap_remove(idx);
                // Add slight jitter so multiple spawns on one encounter zone don't stack on identical XZ
                let jx = (fastrand::f32() * 2.0 - 1.0) * 2.4;
                let jz = (fastrand::f32() * 2.0 - 1.0) * 2.4;
                let cand = Vec3::new(base.x + jx, base.y, base.z + jz);
                if self.solid_obstacles.iter().all(|o| !o.contains_padded(cand.x, cand.z, 1.4)) {
                    return cand;
                }
                return base;
            }
        }
        if role == "boss" || role == "heavy" {
            self.pick_safe_spawn_point(player_pos)
        } else {
            self.pick_action_spawn_point(player_pos)
        }
    }

    /// Finds a flat, completely unobstructed straight lane of `length` meters heading along `-Z`
    /// positioned close enough to the North perimeter wall (`z = -80m`) for domino wall-shatters.
    #[allow(dead_code)]
    pub fn pick_clear_north_lane(&self, length: f32) -> Vec3 {
        let x_candidates = [
            -56.0f32, 56.0, -32.0, 32.0, -24.0, 24.0, -14.0, 14.0, -48.0, 48.0, -60.0, 60.0,
            -40.0, 40.0, -8.0, 8.0, 0.0,
        ];
        let z_candidates = [
            -54.0f32, -50.0, -46.0, -58.0, 56.0, 50.0, 44.0, 36.0, -40.0, 28.0,
        ];
        for &z_start in &z_candidates {
            for &x in &x_candidates {
                let base_y = self.ground_y_at(x, z_start);
                let mut ok = true;
                let samples = (length / 1.5).ceil() as usize;
                for s in 0..=samples {
                    let z = z_start - (s as f32) * 1.5;
                    if !self.is_tactical_clear(x, z, 2.0)
                        || (self.ground_y_at(x, z) - base_y).abs() > 0.05
                    {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return Vec3::new(x, base_y, z_start);
                }
            }
        }
        self.player_spawn
    }

    pub fn biome_primary_light_color(&self) -> Color {
        match self.act {
            BiomeAct::Act1Foundry => Color::srgb(1.0, 0.50, 0.16),
            BiomeAct::Act2CryoVault => Color::srgb(0.24, 0.88, 1.0),
            BiomeAct::Act3ReactorCore => Color::srgb(0.98, 0.20, 0.45),
        }
    }

    pub fn biome_secondary_light_color(&self) -> Color {
        match self.act {
            BiomeAct::Act1Foundry => Color::srgb(1.0, 0.70, 0.30),
            BiomeAct::Act2CryoVault => Color::srgb(0.68, 0.94, 1.0),
            BiomeAct::Act3ReactorCore => Color::srgb(0.76, 0.28, 1.0),
        }
    }

    pub fn biome_fog_color(&self) -> Color {
        match self.act {
            BiomeAct::Act1Foundry => Color::srgba(0.058, 0.044, 0.042, 1.0),
            BiomeAct::Act2CryoVault => Color::srgba(0.032, 0.062, 0.095, 1.0),
            BiomeAct::Act3ReactorCore => Color::srgba(0.072, 0.030, 0.068, 1.0),
        }
    }

    pub fn is_on_ice(&self, x: f32, z: f32) -> bool {
        self.ice_zones.iter().any(|z_rect| z_rect.contains_inset(x, z, 0.0))
    }

    /// Structural fingerprint used by automated verification to ensure two consecutive runs build distinct layouts.
    #[allow(dead_code)]
    pub fn layout_fingerprint(&self) -> (u64, ArenaArchetype, Vec3, Vec3) {
        (
            self.seed,
            self.archetype,
            self.player_spawn,
            self.barrel_spawns.first().copied().unwrap_or(Vec3::ZERO),
        )
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveEventKind {
    LowGSurge,
    BarrelRain,
    OverchargedPads,
    EliteHunt,
}

impl WaveEventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::LowGSurge => "LOW-G SURGE",
            Self::BarrelRain => "BARREL RAIN",
            Self::OverchargedPads => "OVERCHARGED PADS",
            Self::EliteHunt => "ELITE HUNT",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::LowGSurge => "REDUCED GRAVITY  /  EXTENDED AIRTIME",
            Self::BarrelRain => "ORDNANCE AIRDROP  /  BONUS BARRELS DEPLOYED",
            Self::OverchargedPads => "JUMP PADS AT +45% THRUST  /  PRIME METEOR SLAMS",
            Self::EliteHunt => "ELITE BRUTE SURGE  /  DOUBLE SCORE BOUNTY",
        }
    }
}

#[derive(Resource, Reflect, Default, Debug, Clone)]
#[reflect(Resource)]
pub struct ActiveWaveEvent {
    pub current: Option<WaveEventKind>,
    pub announce_timer: f32,
    pub cycle_index: usize,
}

impl ActiveWaveEvent {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_low_g(&self) -> bool {
        self.current == Some(WaveEventKind::LowGSurge)
    }

    pub fn is_overcharged_pads(&self) -> bool {
        self.current == Some(WaveEventKind::OverchargedPads)
    }

    pub fn is_elite_hunt(&self) -> bool {
        self.current == Some(WaveEventKind::EliteHunt)
    }
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct SpikePillar;

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct GrappleAnchor;

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct JumpPad {
    pub launch_velocity: f32,
    pub radius: f32,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct PinballBumper {
    pub radius: f32,
    pub boost_mult: f32,
    pub pulse_timer: f32,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrusherPhase {
    Raised,
    Windup,
    SlamImpact,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct CrusherPistonHazard {
    pub phase: CrusherPhase,
    pub timer: f32,
    pub impact_fired: bool,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct LaserPylonHazard {
    pub angle: f32,
    pub spin_speed: f32,
    pub overcharge_timer: f32,
    pub hit_cooldown: f32,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct CryoMineHazard {
    pub armed: bool,
    pub rearm_timer: f32,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct GravityWellHazard {
    pub eject_timer: f32,
    pub pulsing_eject: bool,
    pub pulse_anim_timer: f32,
}

#[derive(Component, Reflect, Debug)]
#[reflect(Component)]
pub struct ExplosiveBarrel {
    pub spawner_index: Option<usize>,
    pub prev_velocity: Vec3,
    pub armed: bool,
    pub detonated: bool,
}

#[derive(Component)]
pub struct BarrelRespawnFlash {
    pub timer: f32,
    pub max_timer: f32,
}

#[derive(Resource, Default)]
pub struct BarrelRespawnSchedule {
    /// Countdown timer per barrel spawner slot; `None` means a barrel is currently alive there.
    pub timers: Vec<Option<f32>>,
}

#[derive(Component)]
pub struct MenuCamera {
    pub angle: f32,
}

/// Visual-only fallback arena backdrop shown only in MainMenu (zero physics colliders).
#[derive(Component)]
struct MenuBackdrop;

#[derive(Resource, Default)]
struct MenuStageInitialized(bool);

pub struct ArenaPlugin;

impl Plugin for ArenaPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<MapSeed>()
            .register_type::<ArenaArchetype>()
            .register_type::<RectZone>()
            .register_type::<SpikePillar>()
            .register_type::<GrappleAnchor>()
            .register_type::<JumpPad>()
            .register_type::<PinballBumper>()
            .register_type::<CrusherPhase>()
            .register_type::<CrusherPistonHazard>()
            .register_type::<LaserPylonHazard>()
            .register_type::<CryoMineHazard>()
            .register_type::<GravityWellHazard>()
            .register_type::<ExplosiveBarrel>()
            .register_type::<WaveEventKind>()
            .register_type::<ActiveWaveEvent>()
            .register_type::<RicochetSurface>()
            .init_resource::<MapSeed>()
            .init_resource::<ArenaLayout>()
            .init_resource::<MenuStageInitialized>()
            .init_resource::<BarrelRespawnSchedule>()
            .init_resource::<ActiveWaveEvent>()
            .insert_resource(DirectionalLightShadowMap { size: 2048 })
            .insert_resource(ClearColor(Color::srgb(0.036, 0.032, 0.038)))
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.46, 0.44, 0.48),
                brightness: 245.0,
                affects_lightmapped_meshes: true,
            })
            .add_systems(
                OnEnter(GameState::MainMenu),
                (ensure_menu_stage_built, activate_menu_camera).chain(),
            )
            .add_systems(OnExit(GameState::MainMenu), despawn_menu_backdrop)
            .add_systems(OnEnter(GameState::Playing), deactivate_menu_camera)
            .add_systems(
                Update,
                (
                    orbit_menu_camera.run_if(in_state(GameState::MainMenu)),
                    animate_barrel_respawn_flashes.run_if(in_state(GameState::Playing)),
                    animate_pinball_bumpers.run_if(in_state(GameState::Playing)),
                    animate_industrial_lights.run_if(in_state(GameState::Playing)),
                    cull_distant_point_lights.run_if(in_state(GameState::Playing)),
                    sync_act_atmosphere_lighting.run_if(in_state(GameState::Playing)),
                    sync_biome_hazard_animations.run_if(in_state(GameState::Playing)),
                ),
            )
            .add_systems(
                FixedUpdate,
                (
                    tick_biome_hazards,
                    tick_arena_terminals,
                    tick_barrel_respawns,
                    tick_wave_event_timer,
                )
                    .in_set(SimSet::Cleanup),
            );
    }
}

fn tick_wave_event_timer(time: Res<Time>, mut event: ResMut<ActiveWaveEvent>) {
    if event.announce_timer > 0.0 {
        event.announce_timer = (event.announce_timer - time.delta_secs()).max(0.0);
    }
}

/// Lightweight permanent sun/fill lights, orbiting `MenuCamera`, and visual-only menu floor/perimeter
/// (hidden when entering `Playing` so procedural run geometry owns the space cleanly).
fn ensure_menu_stage_built(
    mut commands: Commands,
    mut initialized: ResMut<MenuStageInitialized>,
    assets: Option<Res<GameAssets>>,
    existing_backdrop: Query<(), With<MenuBackdrop>>,
) {
    let Some(assets) = assets else {
        return;
    };
    if !initialized.0 {
        initialized.0 = true;

        let both_layers = RenderLayers::from_layers(&[0, 1]);

        // Primary high-contrast industrial sun (3 crisp cascades up to 85m on world layer 0)
        commands.spawn((
            Name::new("ArenaSunLight"),
            ArenaSunLightMarker,
            DirectionalLight {
                color: Color::srgb(1.0, 0.89, 0.76),
                illuminance: 12_800.0,
                shadow_maps_enabled: true,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 3,
                first_cascade_far_bound: 18.0,
                maximum_distance: 85.0,
                ..default()
            }
            .build(),
            Transform::from_xyz(-34.0, 62.0, 28.0)
                .looking_at(Vec3::new(0.0, 2.0, -8.0), Vec3::Y),
            RenderLayers::layer(0),
        ));

        // Shadowless key light for first-person viewmodel layer 1 (zero extra shadow passes)
        commands.spawn((
            Name::new("ViewmodelKeyLight"),
            DirectionalLight {
                color: Color::srgb(1.0, 0.94, 0.86),
                illuminance: 13_500.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(42.0, 72.0, 38.0).looking_at(Vec3::ZERO, Vec3::Y),
            RenderLayers::layer(1),
        ));

        // Cool industrial skylight rim fill
        commands.spawn((
            Name::new("ArenaFillLight"),
            ArenaFillLightMarker,
            DirectionalLight {
                color: Color::srgb(0.42, 0.64, 0.96),
                illuminance: 3_100.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(42.0, 40.0, -48.0).looking_at(Vec3::ZERO, Vec3::Y),
            both_layers,
        ));

        // Orbiting Menu Camera over the authored 01 / SINK WORKS industrial arena
        commands.spawn((
            Name::new("MenuCamera"),
            MenuCamera { angle: 0.45 },
            Camera3d::default(),
            Msaa::Off,
            Camera {
                order: -1,
                is_active: true,
                ..default()
            },
            Hdr,
            Bloom {
                intensity: 0.16,
                low_frequency_boost: 0.42,
                low_frequency_boost_curvature: 0.85,
                ..Bloom::NATURAL
            },
            DistanceFog {
                color: Color::srgba(0.052, 0.042, 0.044, 1.0),
                falloff: FogFalloff::Linear {
                    start: 70.0,
                    end: 220.0,
                },
                ..default()
            },
            Projection::from(PerspectiveProjection {
                near: 0.18,
                ..default()
            }),
            Transform::from_xyz(58.0, 28.0, 58.0)
                .looking_at(Vec3::new(0.0, 3.0, -12.0), Vec3::Y),
        ));
    }

    // Visual-only MainMenu showcase backdrop using pre-batched 01 / SINK WORKS sector chunks.
    // Despawned completely on exiting MainMenu so zero zombie menu entities/lights exist during play!
    if existing_backdrop.is_empty() {
        commands
            .spawn((
                Name::new("MenuBackdropRoot"),
                MenuBackdrop,
                Transform::IDENTITY,
                Visibility::Visible,
            ))
            .with_children(|root| {
                for chunk in &assets.map_sunken_foundry.batched_chunks {
                    root.spawn((
                        Mesh3d(chunk.mesh.clone()),
                        MeshMaterial3d(chunk.material.clone()),
                        StaticMeshTriCount(chunk.tri_count),
                        Transform::IDENTITY,
                    ));
                }
                // Combat shader & render-pipeline prewarm cluster (microscopic scale inside MenuCamera view;
                // despawned immediately upon exiting MainMenu so zero shader compilation stutters hit combat!)
                let prewarm_pos = Vec3::new(0.0, 2.5, 0.0);
                let prewarm_mats: [Option<Handle<StandardMaterial>>; 7] = [
                    assets.atlas_material.clone(),
                    Some(assets.blood_decal_mat.clone()),
                    Some(assets.scorch_decal_mat.clone()),
                    Some(assets.shockwave_mat.clone()),
                    Some(assets.blood_spark_mat.clone()),
                    Some(assets.glory_glow_mat.clone()),
                    Some(assets.hit_flash_mat.clone()),
                ];
                for mat in prewarm_mats.into_iter().flatten() {
                    root.spawn((
                        Mesh3d(assets.decal_quad_mesh.clone()),
                        MeshMaterial3d(mat),
                        NotShadowCaster,
                        Transform::from_translation(prewarm_pos).with_scale(Vec3::splat(0.0001)),
                    ));
                }
                for (pos, col, intensity, range) in [
                    (
                        Vec3::new(-24.0, 9.5, -40.0),
                        Color::srgb(1.0, 0.36, 0.08),
                        620_000.0,
                        62.0,
                    ),
                    (
                        Vec3::new(24.0, 9.5, -40.0),
                        Color::srgb(1.0, 0.36, 0.08),
                        620_000.0,
                        62.0,
                    ),
                    (
                        Vec3::new(0.0, 15.0, -34.0),
                        Color::srgb(1.0, 0.56, 0.18),
                        850_000.0,
                        75.0,
                    ),
                    (
                        Vec3::new(0.0, 16.0, 26.0),
                        Color::srgb(0.45, 0.68, 1.0),
                        420_000.0,
                        72.0,
                    ),
                ] {
                    root.spawn((
                        PointLight {
                            color: col,
                            intensity,
                            range,
                            shadow_maps_enabled: false,
                            ..default()
                        },
                        Transform::from_translation(pos),
                    ));
                }
            });
    }
}

fn despawn_menu_backdrop(mut commands: Commands, bg_q: Query<Entity, With<MenuBackdrop>>) {
    for entity in &bg_q {
        commands.entity(entity).try_despawn();
    }
}

fn build_wedge_prism_mesh(pts: [Vec3; 8]) -> Mesh {
    let [a0, a1, b0, b1, c0, c1, d0, d1] = pts;
    let quads = [
        ([a0, a1, c1, c0], Vec3::NEG_X),
        ([b1, b0, d0, d1], Vec3::X),
        ([a0, c0, d0, b0], Vec3::NEG_Z),
        ([b1, d1, c1, a1], Vec3::Z),
        ([a0, b0, b1, a1], Vec3::NEG_Y),
        (
            [c1, d1, d0, c0],
            (d1 - c1).cross(c0 - c1).normalize_or_zero(),
        ),
    ];
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(24);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(24);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(24);
    let mut indices: Vec<u32> = Vec::with_capacity(36);
    for (q, n) in quads {
        let base = positions.len() as u32;
        for (i, p) in q.into_iter().enumerate() {
            positions.push(p.to_array());
            normals.push(n.to_array());
            uvs.push(match i {
                0 => [0.0, 0.0],
                1 => [1.0, 0.0],
                2 => [1.0, 1.0],
                _ => [0.0, 1.0],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Builds a single watertight, zero-T-junction triangle mesh collider for the main arena deck
/// (`y = 0.0` top surface with rectangular cutouts for every `sunken_zone`).
/// Using `TrimeshFlags::FIX_INTERNAL_EDGES` welds every shared top-surface edge so dynamic
/// capsules never hit ghost seam contacts when walking across deck boundaries!
fn build_unified_deck_collider(layout: &ArenaLayout) -> Option<Collider> {
    let outer = ARENA_HALF_SIZE + WALL_THICKNESS;
    let y_top = 0.0f32;
    let y_bot = layout.min_floor_y().min(-2.0);

    let mut xs = vec![-outer, outer];
    let mut zs = vec![-outer, outer];
    for sz in &layout.sunken_zones {
        xs.push(sz.min_x);
        xs.push(sz.max_x);
        zs.push(sz.min_z);
        zs.push(sz.max_z);
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    zs.sort_by(|a, b| a.total_cmp(b));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);

    let nx = xs.len().checked_sub(1)?;
    let nz = zs.len().checked_sub(1)?;
    if nx == 0 || nz == 0 {
        return None;
    }

    let mut solid = vec![vec![true; nz]; nx];
    for ix in 0..nx {
        let cx = (xs[ix] + xs[ix + 1]) * 0.5;
        for iz in 0..nz {
            let cz = (zs[iz] + zs[iz + 1]) * 0.5;
            if layout
                .sunken_zones
                .iter()
                .any(|sz| sz.contains_inset(cx, cz, 0.01))
            {
                solid[ix][iz] = false;
            }
        }
    }

    let vx_len = xs.len();
    let vz_len = zs.len();
    let layer_stride = vx_len * vz_len;
    let mut vertices: Vec<Vec3> = Vec::with_capacity(layer_stride * 2);
    // Layer 0: top surface (y = y_top)
    for &x in &xs {
        for &z in &zs {
            vertices.push(Vec3::new(x, y_top, z));
        }
    }
    // Layer 1: bottom surface (y = y_bot)
    for &x in &xs {
        for &z in &zs {
            vertices.push(Vec3::new(x, y_bot, z));
        }
    }

    let top_idx = |ix: usize, iz: usize| -> u32 { (ix * vz_len + iz) as u32 };
    let bot_idx = |ix: usize, iz: usize| -> u32 { (layer_stride + ix * vz_len + iz) as u32 };

    let mut indices: Vec<[u32; 3]> = Vec::new();
    for ix in 0..nx {
        for iz in 0..nz {
            if !solid[ix][iz] {
                continue;
            }
            let t00 = top_idx(ix, iz);
            let t10 = top_idx(ix + 1, iz);
            let t11 = top_idx(ix + 1, iz + 1);
            let t01 = top_idx(ix, iz + 1);
            let b00 = bot_idx(ix, iz);
            let b10 = bot_idx(ix + 1, iz);
            let b11 = bot_idx(ix + 1, iz + 1);
            let b01 = bot_idx(ix, iz + 1);

            // Top face (+Y)
            indices.push([t00, t01, t11]);
            indices.push([t00, t11, t10]);

            // Bottom face (-Y)
            indices.push([b00, b11, b01]);
            indices.push([b00, b10, b11]);

            // -Z boundary face
            if iz == 0 || !solid[ix][iz - 1] {
                indices.push([t00, t10, b10]);
                indices.push([t00, b10, b00]);
            }
            // +Z boundary face
            if iz + 1 == nz || !solid[ix][iz + 1] {
                indices.push([t01, b11, t11]);
                indices.push([t01, b01, b11]);
            }
            // -X boundary face
            if ix == 0 || !solid[ix - 1][iz] {
                indices.push([t00, b00, b01]);
                indices.push([t00, b01, t01]);
            }
            // +X boundary face
            if ix + 1 == nx || !solid[ix + 1][iz] {
                indices.push([t10, b11, b10]);
                indices.push([t10, t11, b11]);
            }
        }
    }

    Collider::try_trimesh_with_config(
        vertices,
        indices,
        TrimeshFlags::FIX_INTERNAL_EDGES | TrimeshFlags::DELETE_DEGENERATE_TRIANGLES,
    )
    .ok()
}

/// Builds a single seam-free visual deck mesh matching the multi-slab main deck with world-space
/// planar UVs, eliminating all coplanar internal slab-to-slab faces and Z-fighting with walls/pits.
fn build_unified_deck_visual_mesh(layout: &ArenaLayout) -> Option<Mesh> {
    let outer = ARENA_HALF_SIZE + 0.5;
    let y_top = LAYER_FLOOR_Y;
    let y_bot = layout.min_floor_y().min(-2.0) - 0.16;

    let mut xs = vec![-outer, outer];
    let mut zs = vec![-outer, outer];
    for sz in &layout.sunken_zones {
        xs.push(sz.min_x);
        xs.push(sz.max_x);
        zs.push(sz.min_z);
        zs.push(sz.max_z);
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    zs.sort_by(|a, b| a.total_cmp(b));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);

    let nx = xs.len().checked_sub(1)?;
    let nz = zs.len().checked_sub(1)?;
    if nx == 0 || nz == 0 {
        return None;
    }

    let mut solid = vec![vec![true; nz]; nx];
    for ix in 0..nx {
        let cx = (xs[ix] + xs[ix + 1]) * 0.5;
        for iz in 0..nz {
            let cz = (zs[iz] + zs[iz + 1]) * 0.5;
            if layout
                .sunken_zones
                .iter()
                .any(|sz| sz.contains_inset(cx, cz, 0.01))
            {
                solid[ix][iz] = false;
            }
        }
    }

    let uv_span = ARENA_HALF_SIZE * 2.0;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut push_quad = |q: [Vec3; 4], n: Vec3, q_uv: [[f32; 2]; 4]| {
        let base = positions.len() as u32;
        for i in 0..4 {
            positions.push(q[i].to_array());
            normals.push(n.to_array());
            uvs.push(q_uv[i]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    for ix in 0..nx {
        let x0 = xs[ix];
        let x1 = xs[ix + 1];
        for iz in 0..nz {
            if !solid[ix][iz] {
                continue;
            }
            let z0 = zs[iz];
            let z1 = zs[iz + 1];

            let t00 = Vec3::new(x0, y_top, z0);
            let t10 = Vec3::new(x1, y_top, z0);
            let t11 = Vec3::new(x1, y_top, z1);
            let t01 = Vec3::new(x0, y_top, z1);
            let b00 = Vec3::new(x0, y_bot, z0);
            let b10 = Vec3::new(x1, y_bot, z0);
            let b11 = Vec3::new(x1, y_bot, z1);
            let b01 = Vec3::new(x0, y_bot, z1);

            let top_uv = |p: Vec3| [p.x / uv_span + 0.5, p.z / uv_span + 0.5];
            // Top face (+Y)
            push_quad(
                [t00, t01, t11, t10],
                Vec3::Y,
                [top_uv(t00), top_uv(t01), top_uv(t11), top_uv(t10)],
            );

            // -Z boundary face (pit wall facing -Z)
            if iz == 0 || !solid[ix][iz - 1] {
                let u0 = x0 / uv_span + 0.5;
                let u1 = x1 / uv_span + 0.5;
                let v0 = y_top / uv_span;
                let v1 = y_bot / uv_span;
                push_quad(
                    [t00, t10, b10, b00],
                    Vec3::NEG_Z,
                    [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
                );
            }
            // +Z boundary face
            if iz + 1 == nz || !solid[ix][iz + 1] {
                let u0 = x0 / uv_span + 0.5;
                let u1 = x1 / uv_span + 0.5;
                let v0 = y_top / uv_span;
                let v1 = y_bot / uv_span;
                push_quad(
                    [t11, t01, b01, b11],
                    Vec3::Z,
                    [[u1, v0], [u0, v0], [u0, v1], [u1, v1]],
                );
            }
            // -X boundary face
            if ix == 0 || !solid[ix - 1][iz] {
                let u0 = z0 / uv_span + 0.5;
                let u1 = z1 / uv_span + 0.5;
                let v0 = y_top / uv_span;
                let v1 = y_bot / uv_span;
                push_quad(
                    [t01, t00, b00, b01],
                    Vec3::NEG_X,
                    [[u1, v0], [u0, v0], [u0, v1], [u1, v1]],
                );
            }
            // +X boundary face
            if ix + 1 == nx || !solid[ix + 1][iz] {
                let u0 = z0 / uv_span + 0.5;
                let u1 = z1 / uv_span + 0.5;
                let v0 = y_top / uv_span;
                let v1 = y_bot / uv_span;
                push_quad(
                    [t10, t11, b11, b10],
                    Vec3::X,
                    [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
                );
            }
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    Some(mesh)
}

fn spawn_ramp(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat: Handle<StandardMaterial>,
    foundation_mat: Handle<StandardMaterial>,
    arena_layers: CollisionLayers,
    run_id: u32,
    spec: &RampSpec,
) {
    // Single watertight solid convex-hull wedge prism handles BOTH smooth ramp traversal AND
    // solid foundation underneath (zero overlapping colliders, zero hollow under-ramp traps!).
    let horiz = Vec3::new(
        spec.high_pt.x - spec.low_pt.x,
        0.0,
        spec.high_pt.z - spec.low_pt.z,
    );
    let run = horiz.length();
    let rise = spec.high_pt.y - spec.low_pt.y;
    let mut spawned_solid_wedge = false;

    if run > 0.2 && rise > 0.1 {
        let u = horiz / run;
        let w = u.cross(Vec3::Y).normalize_or_zero();
        let basis_rot = Quat::from_mat3(&Mat3::from_cols(u, Vec3::Y, w));
        let hw = (spec.width * 0.5).max(0.2);
        let y_bot = -0.55f32;
        let pts = [
            Vec3::new(0.0, y_bot, -hw),
            Vec3::new(0.0, y_bot, hw),
            Vec3::new(run, y_bot, -hw),
            Vec3::new(run, y_bot, hw),
            Vec3::new(0.0, 0.0, -hw),
            Vec3::new(0.0, 0.0, hw),
            Vec3::new(run, rise, -hw),
            Vec3::new(run, rise, hw),
        ];
        if let Some(wedge_col) = Collider::convex_hull(&pts) {
            // Inset visual foundation slightly on sides, high-end wall seam, and top (-0.03m)
            // so it NEVER Z-fights RampDeckVisual or abutting platform/pit walls while keeping
            // the physics convex hull 100% exact for smooth Gate 13 traversal!
            let hw_vis = (hw - 0.035).max(0.12);
            let run_vis = (run - 0.03).max(0.15);
            let vis_pts = [
                Vec3::new(0.02, y_bot, -hw_vis),
                Vec3::new(0.02, y_bot, hw_vis),
                Vec3::new(run_vis, y_bot, -hw_vis),
                Vec3::new(run_vis, y_bot, hw_vis),
                Vec3::new(0.02, -0.03, -hw_vis),
                Vec3::new(0.02, -0.03, hw_vis),
                Vec3::new(run_vis, rise - 0.03, -hw_vis),
                Vec3::new(run_vis, rise - 0.03, hw_vis),
            ];
            let wedge_mesh = meshes.add(build_wedge_prism_mesh(vis_pts));
            commands.spawn((
                Name::new(spec.name),
                ArenaEntity { run_id },
                Mesh3d(wedge_mesh),
                MeshMaterial3d(foundation_mat),
                Transform::from_translation(spec.low_pt).with_rotation(basis_rot),
                RigidBody::Static,
                wedge_col,
                Friction::new(0.50),
                Restitution::new(0.10),
                arena_layers,
            ));
            spawned_solid_wedge = true;
        }
    }

    // Visual-only textured ramp deck surface (top aligned with exact collider plane, 30mm proud
    // of the inset visual foundation and trimmed 25mm at the high seam for zero Z-fighting).
    let normal = spec.rot * Vec3::Y;
    let deck_thick = 0.07f32;
    let along_x = (spec.high_pt.x - spec.low_pt.x).abs() > (spec.high_pt.z - spec.low_pt.z).abs();
    let slope_dir = (spec.high_pt - spec.low_pt).normalize_or_zero();
    let trim_high = 0.025f32;
    let deck_size = if along_x {
        Vec3::new(
            (spec.size.x - trim_high).max(0.2),
            deck_thick,
            (spec.size.z - 0.02).max(0.2),
        )
    } else {
        Vec3::new(
            (spec.size.x - 0.02).max(0.2),
            deck_thick,
            (spec.size.z - trim_high).max(0.2),
        )
    };
    let deck_center = spec.mid_top - slope_dir * (trim_high * 0.5) - normal * (deck_thick * 0.5);
    if spawned_solid_wedge {
        commands.spawn((
            Name::new("RampDeckVisual"),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::from_size(deck_size))),
            MeshMaterial3d(mat),
            NotShadowCaster,
            Transform::from_translation(deck_center).with_rotation(spec.rot),
        ));
    } else {
        let center = spec.mid_top - normal * (spec.size.y * 0.5);
        commands.spawn((
            Name::new(spec.name),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::from_size(spec.size))),
            MeshMaterial3d(mat),
            Transform::from_translation(center).with_rotation(spec.rot),
            RigidBody::Static,
            Collider::cuboid(spec.size.x, spec.size.y, spec.size.z),
            Friction::new(0.50),
            Restitution::new(0.10),
            arena_layers,
        ));
    }
}

/// Unified arena entry point: spawns the authored Blender milestone environment when present
/// in `ArenaLayout::authored_map`, falling back cleanly to `spawn_procedural_arena` otherwise.
#[allow(clippy::too_many_arguments)]
pub fn spawn_arena(
    commands: &mut Commands,
    assets: &GameAssets,
    meshes: &mut Assets<Mesh>,
    gltfs: &Assets<Gltf>,
    gltf_nodes: &Assets<GltfNode>,
    gltf_meshes: &Assets<GltfMesh>,
    layout: &ArenaLayout,
    run_id: u32,
) {
    if let Some(ref map_spec) = layout.authored_map {
        spawn_authored_arena(
            commands,
            assets,
            meshes,
            gltfs,
            gltf_nodes,
            gltf_meshes,
            layout,
            map_spec,
            run_id,
        );
    } else {
        spawn_procedural_arena(commands, assets, meshes, layout, run_id);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_authored_arena(
    commands: &mut Commands,
    assets: &GameAssets,
    meshes: &mut Assets<Mesh>,
    gltfs: &Assets<Gltf>,
    gltf_nodes: &Assets<GltfNode>,
    gltf_meshes: &Assets<GltfMesh>,
    layout: &ArenaLayout,
    map_spec: &ManifestMap,
    run_id: u32,
) {
    let arena_layers = CollisionLayers::new(
        GameLayer::Arena,
        [
            GameLayer::Player,
            GameLayer::Enemy,
            GameLayer::Debris,
            GameLayer::Hazard,
        ],
    );
    let hazard_layers = CollisionLayers::new(
        GameLayer::Hazard,
        [GameLayer::Player, GameLayer::Enemy, GameLayer::Arena],
    );

    let map_assets = assets.authored_map(layout.archetype);

    // -------------------------------------------------------------------------
    // 1. AUTHORED BLENDER VISUAL ENVIRONMENT (PRE-BATCHED 4x4 SPATIAL SECTORS)
    // -------------------------------------------------------------------------
    if !map_assets.batched_chunks.is_empty() {
        for chunk in &map_assets.batched_chunks {
            commands.spawn((
                ArenaEntity { run_id },
                Mesh3d(chunk.mesh.clone()),
                MeshMaterial3d(chunk.material.clone()),
                StaticMeshTriCount(chunk.tri_count),
                Transform::IDENTITY,
            ));
        }
    } else {
        commands.spawn((
            Name::new(format!("AuthoredMapVisual_{}", map_spec.id)),
            ArenaEntity { run_id },
            WorldAssetRoot(map_assets.visual_scene.clone()),
            Transform::IDENTITY,
            Visibility::default(),
        ));
    }

    // -------------------------------------------------------------------------
    // 2. STATIC PHYSICS COLLIDERS (WATERTIGHT GRADE DECK + PIT FLOORS + CUBOIDS + TRIMESHES)
    // -------------------------------------------------------------------------
    // Weld all y = 0 grade slabs into one seam-free watertight trimesh collider so high-speed
    // sliding capsules NEVER snag on internal slab-to-slab edges!
    if let Some(deck_collider) = build_unified_deck_collider(layout) {
        commands.spawn((
            Name::new("AuthoredDeckUnifiedCollider"),
            ArenaEntity { run_id },
            Transform::IDENTITY,
            RigidBody::Static,
            deck_collider,
            Friction::new(0.50),
            Restitution::new(0.15),
            RicochetSurface {
                kind: RicochetSurfaceKind::Ricochet,
            },
            arena_layers,
        ));
    } else {
        commands.spawn((
            Name::new("AuthoredGradeFallbackCollider"),
            ArenaEntity { run_id },
            Transform::from_xyz(0.0, -1.5, 0.0),
            RigidBody::Static,
            Collider::cuboid(ARENA_HALF_SIZE * 2.0 + 4.0, 3.0, ARENA_HALF_SIZE * 2.0 + 4.0),
            Friction::new(0.50),
            Restitution::new(0.15),
            RicochetSurface {
                kind: RicochetSurfaceKind::Ricochet,
            },
            arena_layers,
        ));
    }

    // Sunken pit floor cuboids (slightly overlapped under pit rims to prevent hairline cracks)
    for sz in &layout.sunken_zones {
        let c = sz.center();
        let s = sz.size() + Vec2::splat(2.4);
        commands.spawn((
            Name::new("AuthoredPitFloorCollider"),
            ArenaEntity { run_id },
            Transform::from_xyz(c.x, sz.y - 1.0, c.y),
            RigidBody::Static,
            Collider::cuboid(s.x, 2.0, s.y),
            Friction::new(0.52),
            Restitution::new(0.15),
            RicochetSurface {
                kind: RicochetSurfaceKind::Ricochet,
            },
            arena_layers,
        ));
    }

    let coll_gltf = gltfs.get(&map_assets.collision_gltf);
    let mut trimesh_count = 0usize;
    let mut cuboid_count = 0usize;

    for cm in &map_spec.collision_meshes {
        // Grade floor cuboids are already represented by the welded unified deck + pit floors above
        if cm.id.starts_with("COL_grade") {
            continue;
        }
        let surface_kind = if cm.surface == "guard" {
            RicochetSurfaceKind::Guard
        } else {
            RicochetSurfaceKind::Ricochet
        };
        let (friction, restitution) = match surface_kind {
            RicochetSurfaceKind::Guard => (0.12, 0.25),
            RicochetSurfaceKind::Ricochet => (0.40, 0.35),
        };

        if cm.shape == "cuboid" {
            if let (Some(pos), Some(sz)) = (cm.position, cm.size_m) {
                cuboid_count += 1;
                commands.spawn((
                    Name::new(cm.id.clone()),
                    ArenaEntity { run_id },
                    Transform::from_translation(Vec3::from_array(pos))
                        .with_rotation(Quat::from_rotation_y(cm.yaw_radians)),
                    RigidBody::Static,
                    Collider::cuboid(sz[0], sz[1], sz[2]),
                    Friction::new(friction),
                    Restitution::new(restitution),
                    RicochetSurface { kind: surface_kind },
                    AuthoredColliderDebug {
                        kind: surface_kind,
                        size: Vec3::from_array(sz),
                        is_trimesh: false,
                    },
                    arena_layers,
                ));
            }
        } else if cm.shape == "trimesh" {
            let mut spawned_tm = false;
            if let Some(cg) = coll_gltf
                && let Some(node_h) = cg.named_nodes.get(cm.id.as_str())
                && let Some(node) = gltf_nodes.get(node_h)
                && let Some(mesh_h) = &node.mesh
                && let Some(gmesh) = gltf_meshes.get(mesh_h)
            {
                for prim in &gmesh.primitives {
                    if let Some(mesh) = meshes.get(&prim.mesh)
                        && let Some(collider) = Collider::trimesh_from_mesh_with_config(
                            mesh,
                            TrimeshFlags::FIX_INTERNAL_EDGES
                                | TrimeshFlags::DELETE_DEGENERATE_TRIANGLES,
                        )
                    {
                        trimesh_count += 1;
                        commands.spawn((
                            Name::new(cm.id.clone()),
                            ArenaEntity { run_id },
                            node.transform,
                            RigidBody::Static,
                            collider,
                            Friction::new(0.45),
                            Restitution::new(0.15),
                            RicochetSurface { kind: surface_kind },
                            AuthoredColliderDebug {
                                kind: surface_kind,
                                size: Vec3::new(6.0, 2.0, 10.0),
                                is_trimesh: true,
                            },
                            arena_layers,
                        ));
                        spawned_tm = true;
                    }
                }
            }
            if !spawned_tm {
                warn!(
                    "Authored trimesh collider `{}` could not be extracted from `{}`",
                    cm.id, map_spec.collision_file
                );
            }
        }
    }

    // -------------------------------------------------------------------------
    // 2b. VERTICAL COMBAT OVERLAY VISUALS & COLLIDERS (UNDER SAME ARENA ROOT)
    // -------------------------------------------------------------------------
    let mut vert_cuboid_count = 0usize;
    let mut vert_trimesh_count = 0usize;
    if let Some(ref vmap) = layout.vertical_map {
        if !map_assets.vertical_batched_chunks.is_empty() {
            for chunk in &map_assets.vertical_batched_chunks {
                commands.spawn((
                    ArenaEntity { run_id },
                    Mesh3d(chunk.mesh.clone()),
                    MeshMaterial3d(chunk.material.clone()),
                    StaticMeshTriCount(chunk.tri_count),
                    Transform::IDENTITY,
                ));
            }
        } else if let Some(ref vscene) = map_assets.vertical_visual_scene {
            commands.spawn((
                Name::new(format!("VerticalMapVisual_{}", vmap.id)),
                ArenaEntity { run_id },
                WorldAssetRoot(vscene.clone()),
                Transform::IDENTITY,
                Visibility::default(),
            ));
        }

        let vcoll_gltf = map_assets
            .vertical_collision_gltf
            .as_ref()
            .and_then(|h| gltfs.get(h));

        for vmod in &vmap.modules {
            for cm in &vmod.collision {
                let surface_kind = if cm.surface == "guard" {
                    RicochetSurfaceKind::Guard
                } else {
                    RicochetSurfaceKind::Ricochet
                };
                if cm.shape == "cuboid" {
                    if let (Some(pos), Some(sz)) = (cm.position, cm.size_m) {
                        vert_cuboid_count += 1;
                        commands.spawn((
                            Name::new(format!("Vert_{}", cm.id)),
                            ArenaEntity { run_id },
                            Transform::from_translation(Vec3::from_array(pos)),
                            RigidBody::Static,
                            Collider::cuboid(sz[0], sz[1], sz[2]),
                            Friction::new(0.42),
                            Restitution::new(0.25),
                            RicochetSurface { kind: surface_kind },
                            AuthoredColliderDebug {
                                kind: surface_kind,
                                size: Vec3::from_array(sz),
                                is_trimesh: false,
                            },
                            arena_layers,
                        ));
                    }
                } else if cm.shape == "trimesh" {
                    let mut spawned_tm = false;
                    if let Some(cg) = vcoll_gltf
                        && let Some(node_h) = cg.named_nodes.get(cm.id.as_str())
                        && let Some(node) = gltf_nodes.get(node_h)
                        && let Some(mesh_h) = &node.mesh
                        && let Some(gmesh) = gltf_meshes.get(mesh_h)
                    {
                        for prim in &gmesh.primitives {
                            if let Some(mesh) = meshes.get(&prim.mesh)
                                && let Some(collider) = Collider::trimesh_from_mesh_with_config(
                                    mesh,
                                    TrimeshFlags::FIX_INTERNAL_EDGES
                                        | TrimeshFlags::DELETE_DEGENERATE_TRIANGLES,
                                )
                            {
                                vert_trimesh_count += 1;
                                commands.spawn((
                                    Name::new(format!("Vert_{}", cm.id)),
                                    ArenaEntity { run_id },
                                    node.transform,
                                    RigidBody::Static,
                                    collider,
                                    Friction::new(0.45),
                                    Restitution::new(0.18),
                                    RicochetSurface { kind: surface_kind },
                                    AuthoredColliderDebug {
                                        kind: surface_kind,
                                        size: Vec3::from_array(vmod.size_m),
                                        is_trimesh: true,
                                    },
                                    arena_layers,
                                ));
                                spawned_tm = true;
                            }
                        }
                    }
                    if !spawned_tm {
                        warn!(
                            "Vertical trimesh collider `{}` could not be extracted from `{}`",
                            cm.id, vmap.collision_file
                        );
                    }
                }
            }
        }
    }

    info!(
        "Spawned authored arena `{}` ({}) — {} cuboid + {} trimesh base colliders, {} cuboid + {} trimesh vertical colliders, {} climb surfaces, {} ledges, {} grapple anchors, {} encounters, {} terminals",
        map_spec.id,
        map_spec.title,
        cuboid_count,
        trimesh_count,
        vert_cuboid_count,
        vert_trimesh_count,
        layout.climb_surfaces.len(),
        layout.ledges.len(),
        layout.grapple_anchors.len(),
        layout.encounter_zones.len(),
        layout.terminals.len(),
    );

    // -------------------------------------------------------------------------
    // 3. CALIBRATED INDUSTRIAL HORROR LIGHTING FROM MANIFEST LIGHTS
    // -------------------------------------------------------------------------
    // Convert Blender wattage into calibrated Bevy lumens (capped to keep GPU clustering fast
    // and combat readability crisp without excessive darkness or blown-out bloom).
    let mut spawned_lights = 0usize;
    let max_authored_lights = 14usize;
    for (idx, light) in map_spec.lights.iter().enumerate() {
        if spawned_lights >= max_authored_lights {
            break;
        }
        // Skip global render-rig studio bounce area lights (covered by Bevy directional sun + fill)
        if matches!(
            light.id.as_str(),
            "high_sodium" | "cold_rim" | "front_bounce" | "far_wall_bounce"
        ) {
            continue;
        }
        let col = Color::linear_rgb(
            light.color_linear[0].clamp(0.02, 1.0),
            light.color_linear[1].clamp(0.02, 1.0),
            light.color_linear[2].clamp(0.02, 1.0),
        );
        let pos = Vec3::from_array(light.position);
        // Calibrate Blender point/area wattage to crisp Bevy lumens
        let (intensity, range) = if light.kind == "area" {
            let lum = (light.blender_power_w * 28.0).clamp(320_000.0, 1_100_000.0);
            let rng = (light.radius_m * 8.0 + 36.0).clamp(42.0, 78.0);
            (lum, rng)
        } else {
            let lum = (light.blender_power_w * 110.0).clamp(95_000.0, 820_000.0);
            let rng = (light.radius_m * 14.0 + 22.0).clamp(24.0, 66.0);
            (lum, rng)
        };
        let is_pulsing = light.id.contains("exhaust")
            || light.id.contains("quarantine")
            || light.id.contains("core_column")
            || light.id.contains("heatwash")
            || light.id.contains("discharge");

        let mut ecmd = commands.spawn((
            Name::new(format!("AuthoredLight_{}", light.id)),
            ArenaEntity { run_id },
            PointLight {
                color: col,
                intensity,
                range,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(pos),
        ));
        if is_pulsing {
            let (speed, amp) = if light.id.contains("quarantine") {
                (3.4, 0.28)
            } else if light.id.contains("core_column") {
                (2.2, 0.22)
            } else {
                (1.7, 0.14)
            };
            ecmd.insert(IndustrialLightPulse {
                base_intensity: intensity,
                phase: (idx as f32) * 1.37,
                speed,
                amplitude: amp,
            });
        }
        spawned_lights += 1;
    }

    // Add 2 subtle ambient fill pools in corners if the authored map had very few point lights
    if spawned_lights < 4 {
        let prim_col = layout.biome_primary_light_color();
        for &(x, z) in &[(-38.0, 38.0), (38.0, 38.0)] {
            commands.spawn((
                Name::new("ArenaSupplementLight"),
                ArenaEntity { run_id },
                PointLight {
                    color: prim_col,
                    intensity: 340_000.0,
                    range: 64.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(x, 14.0, z),
            ));
        }
    }

    // -------------------------------------------------------------------------
    // 4. AUTHORED GRAPPLE ANCHORS (`GR_*`) WITH GLOWING LATCH BEACONS
    // -------------------------------------------------------------------------
    for (idx, &pos) in layout.grapple_anchors.iter().enumerate() {
        commands.spawn((
            Name::new(format!("AuthoredGrappleAnchor_{idx}")),
            ArenaEntity { run_id },
            GrappleAnchor,
            Mesh3d(assets.anchor_ring_mesh.clone()),
            MeshMaterial3d(assets.pinball_bumper_mat.clone()),
            NotShadowCaster,
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ));
    }

    // -------------------------------------------------------------------------
    // 5. INTERACTIVE INDUSTRIAL TERMINALS (`IO_*`)
    // -------------------------------------------------------------------------
    for term in &layout.terminals {
        commands.spawn((
            Name::new(format!("ArenaTerminal_{}", term.id)),
            ArenaEntity { run_id },
            ArenaTerminal {
                id: term.id.clone(),
                cooldown: 0.0,
                max_cooldown: 24.0,
            },
            Mesh3d(assets.term_beacon_mesh.clone()),
            MeshMaterial3d(assets.terminal_active_mat.clone()),
            NotShadowCaster,
            Transform::from_translation(term.position + Vec3::Y * 1.45),
        ));
    }

    // -------------------------------------------------------------------------
    // 6. ICE ZONES (SUBTLE LOW-FRICTION FROST SHIMMER FOR ACT II COLD REGISTRY)
    // -------------------------------------------------------------------------
    for iz in &layout.ice_zones {
        let c = iz.center();
        let s = iz.size();
        let ice_thick = 0.016f32;
        commands.spawn((
            Name::new("CryoIceZone"),
            ArenaEntity { run_id },
            Mesh3d(assets.unit_cuboid_mesh.clone()),
            MeshMaterial3d(assets.cryo_ice_zone_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(
                c.x,
                iz.y + LAYER_SURFACE_OVERLAY_Y - ice_thick * 0.5,
                c.y,
            )
            .with_scale(Vec3::new(s.x, ice_thick, s.y)),
        ));
    }

    // -------------------------------------------------------------------------
    // 7. SHARED GAMEPLAY HAZARDS, JUMP PADS, BUMPERS & SPIKE PILLARS
    // -------------------------------------------------------------------------
    spawn_shared_arena_gameplay_entities(
        commands,
        assets,
        meshes,
        layout,
        arena_layers,
        hazard_layers,
        run_id,
    );
}

fn spawn_shared_arena_gameplay_entities(
    commands: &mut Commands,
    assets: &GameAssets,
    meshes: &mut Assets<Mesh>,
    layout: &ArenaLayout,
    arena_layers: CollisionLayers,
    hazard_layers: CollisionLayers,
    run_id: u32,
) {
    // Spike pillars
    for &pos in &layout.spike_pillars {
        commands
            .spawn((
                Name::new("SpikePillar"),
                ArenaEntity { run_id },
                SpikePillar,
                GrappleAnchor,
                Transform::from_xyz(pos.x, pos.y + 1.5, pos.z),
                Visibility::default(),
                RigidBody::Static,
                Collider::cuboid(1.25, 3.0, 1.25),
                CollisionEventsEnabled,
                hazard_layers,
            ))
            .with_children(|parent| {
                parent.spawn((
                    WorldAssetRoot(assets.spike_pillar_scene.clone()),
                    Transform::from_xyz(0.0, -1.5, 0.0),
                ));
            });
    }

    // Kinetic Jump Pads
    for &pos in &layout.jump_pads {
        commands.spawn((
            Name::new("JumpPad"),
            ArenaEntity { run_id },
            JumpPad {
                launch_velocity: 24.5,
                radius: 2.35,
            },
            Mesh3d(assets.jump_pad_mesh.clone()),
            MeshMaterial3d(assets.jump_pad_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(pos.x, pos.y + 0.11, pos.z),
        ));
    }

    // Animated Bounce Bumpers
    for &pos in &layout.pinball_bumpers {
        let entity = commands
            .spawn((
                Name::new("PinballBumper"),
                ArenaEntity { run_id },
                PinballBumper {
                    radius: 1.95,
                    boost_mult: 1.35,
                    pulse_timer: 0.0,
                },
                Transform::from_xyz(pos.x, pos.y + 0.95, pos.z),
                Visibility::default(),
                RigidBody::Static,
                Collider::cylinder(1.15, 1.9),
                Restitution::new(0.85),
                arena_layers,
            ))
            .id();
        let visual = commands
            .spawn((
                WorldAssetRoot(assets.hazard_bounce_bumper_scene.clone()),
                Transform::from_xyz(0.0, -0.95, 0.0),
                RigAnimationBinding {
                    graph: Some(assets.hazard_bounce_bumper_graph.clone()),
                    initial_clip: Some(assets.hazard_bounce_bumper_clips.idle),
                    loop_initial: true,
                    render_layer: None,
                    disable_shadows: true,
                    owner_entity: Some(entity),
                },
            ))
            .id();
        commands.entity(entity).add_child(visual);
    }

    // Biome Hazards
    for (idx, &pos) in layout.crusher_pistons.iter().enumerate() {
        spawn_crusher_piston(commands, assets, pos, idx, run_id);
    }
    for (idx, &pos) in layout.laser_pylons.iter().enumerate() {
        spawn_laser_pylon(commands, assets, meshes, pos, idx, run_id);
    }
    for &pos in &layout.cryo_mines {
        spawn_cryo_mine(commands, assets, pos, run_id);
    }
    for (idx, &pos) in layout.gravity_wells.iter().enumerate() {
        spawn_gravity_well(commands, assets, pos, idx, run_id);
    }
}

/// Smoothly adapts directional sun, fill, ambient, sky clear color, and camera fog per BiomeAct.
#[allow(clippy::type_complexity)]
fn sync_act_atmosphere_lighting(
    layout: Res<ArenaLayout>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sun_q: Query<(&mut DirectionalLight, &mut Transform), With<ArenaSunLightMarker>>,
    mut fill_q: Query<
        &mut DirectionalLight,
        (With<ArenaFillLightMarker>, Without<ArenaSunLightMarker>),
    >,
    mut fog_q: Query<&mut DistanceFog, With<crate::player::PlayerCamera>>,
    mut last_act: Local<Option<BiomeAct>>,
) {
    if *last_act == Some(layout.act) {
        return;
    }
    *last_act = Some(layout.act);

    let (clear, amb_col, amb_bright, sun_col, sun_lux, sun_pos, fill_col, fill_lux, fog_start, fog_end) =
        match layout.act {
            BiomeAct::Act1Foundry => (
                Color::srgb(0.036, 0.028, 0.030),
                Color::srgb(0.46, 0.39, 0.36),
                235.0,
                Color::srgb(1.0, 0.86, 0.72),
                12_500.0,
                Vec3::new(-34.0, 62.0, 28.0),
                Color::srgb(0.38, 0.58, 0.92),
                3_000.0,
                72.0,
                225.0,
            ),
            BiomeAct::Act2CryoVault => (
                Color::srgb(0.022, 0.044, 0.068),
                Color::srgb(0.34, 0.48, 0.62),
                245.0,
                Color::srgb(0.84, 0.94, 1.0),
                13_200.0,
                Vec3::new(-28.0, 66.0, 32.0),
                Color::srgb(0.28, 0.72, 0.98),
                3_400.0,
                66.0,
                215.0,
            ),
            BiomeAct::Act3ReactorCore => (
                Color::srgb(0.048, 0.022, 0.046),
                Color::srgb(0.50, 0.32, 0.44),
                238.0,
                Color::srgb(1.0, 0.88, 0.82),
                12_200.0,
                Vec3::new(-30.0, 64.0, 24.0),
                Color::srgb(0.68, 0.30, 0.86),
                3_300.0,
                68.0,
                215.0,
            ),
        };

    clear_color.0 = clear;
    ambient.color = amb_col;
    ambient.brightness = amb_bright;
    if let Ok((mut sun, mut tf)) = sun_q.single_mut() {
        sun.color = sun_col;
        sun.illuminance = sun_lux;
        *tf = Transform::from_translation(sun_pos).looking_at(Vec3::new(0.0, 2.0, -8.0), Vec3::Y);
    }
    if let Ok(mut fill) = fill_q.single_mut() {
        fill.color = fill_col;
        fill.illuminance = fill_lux;
    }
    if let Ok(mut fog) = fog_q.single_mut() {
        fog.color = layout.biome_fog_color();
        fog.falloff = FogFalloff::Linear {
            start: fog_start,
            end: fog_end,
        };
    }
}

fn animate_industrial_lights(
    time: Res<Time>,
    mut q: Query<(&IndustrialLightPulse, &mut PointLight, Option<&Visibility>)>,
) {
    let t = time.elapsed_secs();
    for (pulse, mut light, vis) in &mut q {
        if vis.is_some_and(|v| *v == Visibility::Hidden) {
            continue;
        }
        let wave = (t * pulse.speed + pulse.phase).sin()
            + 0.35 * (t * pulse.speed * 2.7 + pulse.phase * 1.9).cos();
        let mult = (1.0 + wave * 0.5 * pulse.amplitude).clamp(0.55, 1.35);
        light.intensity = pulse.base_intensity * mult;
    }
}

/// Conservative frustum & range visibility culling for static arena point lights: hides lights
/// whose influence sphere is strictly behind the camera or beyond visual attenuation range,
/// cutting GPU light clustering & fragment shading work with zero visible popping.
#[allow(clippy::type_complexity)]
fn cull_distant_point_lights(
    cam_q: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    mut light_q: Query<
        (&GlobalTransform, &PointLight, &mut Visibility),
        (Without<crate::vfx::TransientCombatLight>, Without<MenuBackdrop>),
    >,
    mut frame_tick: Local<u32>,
) {
    *frame_tick = frame_tick.wrapping_add(1);
    if (*frame_tick & 3) != 1 {
        return;
    }
    let Ok(cam_tf) = cam_q.single() else {
        return;
    };
    let cam_pos = cam_tf.translation();
    let cam_fwd = cam_tf.forward().as_vec3();

    for (ltf, light, mut vis) in &mut light_q {
        let to_l = ltf.translation() - cam_pos;
        let max_dist = light.range + 46.0;
        let behind = to_l.dot(cam_fwd) < -(light.range + 6.0);
        let too_far = to_l.length_squared() > max_dist * max_dist;
        let target = if behind || too_far {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *vis != target {
            *vis = target;
        }
    }
}

/// Allows the player to activate authored industrial terminals (`IO_*`) with `[E]` to trigger a
/// tactical facility overload pulse (radial blast + bonus Scrap Cells + audio feedback).
#[allow(clippy::too_many_arguments)]
fn tick_arena_terminals(
    time: Res<Time>,
    mut input_buf: ResMut<PlayerInputBuffer>,
    mut stats: ResMut<RunStats>,
    mut hud_feedback: ResMut<HudFeedbackState>,
    player_q: Query<(&Position, &Player)>,
    mut term_q: Query<(&Transform, &mut ArenaTerminal, &mut Visibility)>,
    mut blasts: MessageWriter<RadialBlastMessage>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let dt = time.delta_secs();
    let p_opt = player_q.single().ok();
    for (tf, mut term, mut vis) in &mut term_q {
        if term.cooldown > 0.0 {
            term.cooldown = (term.cooldown - dt).max(0.0);
            *vis = if term.cooldown <= 0.0 {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            continue;
        }
        let Some((ppos, player)) = p_opt else {
            continue;
        };
        if player.glory_kill_active || player.pin_active {
            continue;
        }
        let d = Vec2::new(ppos.0.x - tf.translation.x, ppos.0.z - tf.translation.z).length();
        let dy = (ppos.0.y - tf.translation.y).abs();
        if d <= 3.6 && dy <= 2.5 && input_buf.interact_pressed {
            input_buf.interact_pressed = false;
            term.cooldown = term.max_cooldown;
            *vis = Visibility::Hidden;
            let origin = tf.translation;
            blasts.write(RadialBlastMessage {
                origin,
                radius: 14.0,
                speed: 52.0,
                launches_brutes: true,
                style: ShockwaveStyle::VoltLightning,
                play_explosion_sfx: true,
                chain_depth: 1,
                source: BlastSource::Aftershock,
                is_overdrive: false,
            });
            shockwaves.write(SpawnShockwave {
                origin,
                max_radius: 14.0,
                duration: 0.45,
                style: ShockwaveStyle::VoltLightning,
            });
            sfx.write(PlaySfx::spatial(SfxKind::ForgeHammer, origin, 1.15, 0.85));
            stats.scrap_cells += 15;
            stats.add_style(45.0);
            hud_feedback.push_style_event("FACILITY OVERLOAD +15 SCRAP", StyleFeedAccent::Cyan);
            break;
        }
    }
}

/// Spawns the entire procedural 160m × 160m arena for a run, tagging every entity with `ArenaEntity { run_id }`.
pub fn spawn_procedural_arena(
    commands: &mut Commands,
    assets: &GameAssets,
    meshes: &mut Assets<Mesh>,
    layout: &ArenaLayout,
    run_id: u32,
) {
    let arena_layers = CollisionLayers::new(
        GameLayer::Arena,
        [
            GameLayer::Player,
            GameLayer::Enemy,
            GameLayer::Debris,
            GameLayer::Hazard,
        ],
    );
    let hazard_layers = CollisionLayers::new(
        GameLayer::Hazard,
        [GameLayer::Player, GameLayer::Enemy, GameLayer::Arena],
    );

    // -------------------------------------------------------------------------
    // 1. BIOME ACT SECTOR LIGHTING ACCENTS (5 focused point lights for crisp performance)
    // -------------------------------------------------------------------------
    let prim_col = layout.biome_primary_light_color();
    let sec_col = layout.biome_secondary_light_color();
    let deck_floor_mat = match layout.act {
        BiomeAct::Act1Foundry => assets.floor_mat.clone(),
        BiomeAct::Act2CryoVault => assets.cryo_floor_mat.clone(),
        BiomeAct::Act3ReactorCore => assets.reactor_floor_mat.clone(),
    };
    for &(x, z) in &[(-52.0, -52.0), (52.0, -52.0), (-52.0, 52.0), (52.0, 52.0)] {
        commands.spawn((
            Name::new("SectorBeaconLight"),
            ArenaEntity { run_id },
            PointLight {
                color: prim_col,
                intensity: 520_000.0,
                range: 78.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(x, 15.0, z),
        ));
    }
    commands.spawn((
        Name::new("ArenaFloodLight"),
        ArenaEntity { run_id },
        PointLight {
            color: sec_col,
            intensity: 440_000.0,
            range: 72.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 16.0, 0.0),
    ));

    // -------------------------------------------------------------------------
    // 2. MULTI-TIER FLOORS: SUNKEN KILLBOXES + MAIN DECK SLABS
    // -------------------------------------------------------------------------
    for sz in &layout.sunken_zones {
        let c = sz.center();
        let s = sz.size() + Vec2::splat(2.4); // tucked cleanly under deck walls (which extend to -2.16)
        commands.spawn((
            Name::new("SunkenPitFloor"),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::new(s.x, 2.0, s.y))),
            MeshMaterial3d(assets.pit_floor_mat.clone()),
            Transform::from_xyz(c.x, sz.y - 1.0, c.y),
            RigidBody::Static,
            Collider::cuboid(s.x, 2.0, s.y),
            Friction::new(0.55),
            Restitution::new(0.15),
            arena_layers,
        ));

        // Pit hazard rim trims: dropped 3cm below deck top (y = -0.03), back embedded 2cm into pit wall,
        // and E/W lengths trimmed at corners so zero faces are coplanar with deck, pit walls, or each other.
        let w = sz.max_x - sz.min_x;
        let d = (sz.max_z - sz.min_z - 0.36).max(0.4);
        for (pos, size) in [
            (Vec3::new(c.x, -0.25, sz.min_z + 0.07), Vec3::new(w, 0.44, 0.18)),
            (Vec3::new(c.x, -0.25, sz.max_z - 0.07), Vec3::new(w, 0.44, 0.18)),
            (Vec3::new(sz.min_x + 0.07, -0.25, c.y), Vec3::new(0.18, 0.44, d)),
            (Vec3::new(sz.max_x - 0.07, -0.25, c.y), Vec3::new(0.18, 0.44, d)),
        ] {
            commands.spawn((
                Name::new("PitRimTrim"),
                ArenaEntity { run_id },
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(assets.trim_hazard_mat.clone()),
                NotShadowCaster,
                Transform::from_translation(pos),
            ));
        }
    }

    let unified_deck = if layout.deck_slabs.len() > 1 {
        build_unified_deck_collider(layout)
    } else {
        None
    };

    if let Some(deck_collider) = unified_deck {
        // Single seam-free welded collider for the entire multi-slab main deck
        commands.spawn((
            Name::new("ArenaDeckCollider"),
            ArenaEntity { run_id },
            Transform::IDENTITY,
            RigidBody::Static,
            deck_collider,
            Friction::new(0.55),
            Restitution::new(0.15),
            arena_layers,
        ));
        // Single seam-free unified visual deck mesh (zero internal slab-to-slab Z-fighting!)
        if let Some(deck_visual_mesh) = build_unified_deck_visual_mesh(layout) {
            commands.spawn((
                Name::new("ArenaDeckSlab"),
                ArenaEntity { run_id },
                Mesh3d(meshes.add(deck_visual_mesh)),
                MeshMaterial3d(deck_floor_mat.clone()),
                Transform::IDENTITY,
            ));
        } else {
            for (pos, size) in &layout.deck_slabs {
                commands.spawn((
                    Name::new("ArenaDeckSlab"),
                    ArenaEntity { run_id },
                    Mesh3d(meshes.add(Cuboid::from_size(*size))),
                    MeshMaterial3d(deck_floor_mat.clone()),
                    Transform::from_translation(*pos),
                ));
            }
        }
    } else {
        for (pos, size) in &layout.deck_slabs {
            // Keep physics collider exact while trimming visual outer edge inside walls & deepening bottom
            let vis_span_x = (size.x - 3.0).max(2.0);
            let vis_span_z = (size.z - 3.0).max(2.0);
            let vis_h = size.y + 0.16;
            commands
                .spawn((
                    Name::new("ArenaDeckSlab"),
                    ArenaEntity { run_id },
                    Transform::from_translation(*pos),
                    Visibility::default(),
                    RigidBody::Static,
                    Collider::cuboid(size.x, size.y, size.z),
                    Friction::new(0.55),
                    Restitution::new(0.15),
                    arena_layers,
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Mesh3d(meshes.add(Cuboid::new(vis_span_x, vis_h, vis_span_z))),
                        MeshMaterial3d(deck_floor_mat.clone()),
                        Transform::from_xyz(0.0, -0.08, 0.0),
                    ));
                });
        }
    }

    // Visual Ice Zone overlays for Act II Cryo Skybridge Vault (staggered at LAYER_SURFACE_OVERLAY_Y = +0.035m)
    for iz in &layout.ice_zones {
        let c = iz.center();
        let s = iz.size();
        let ice_thick = 0.02f32;
        commands.spawn((
            Name::new("CryoIceZone"),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::new(s.x, ice_thick, s.y))),
            MeshMaterial3d(assets.cryo_ice_zone_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(
                c.x,
                iz.y + LAYER_SURFACE_OVERLAY_Y - ice_thick * 0.5,
                c.y,
            ),
        ));
    }

    // -------------------------------------------------------------------------
    // 3. PERIMETER WALLS (inner boundary strictly at ±80.0m, height 18.0m; zero corner overlaps)
    // -------------------------------------------------------------------------
    let wall_center = ARENA_HALF_SIZE + WALL_THICKNESS * 0.5;
    let wall_len = ARENA_HALF_SIZE * 2.0 + WALL_THICKNESS * 2.0;
    let inner_span = ARENA_HALF_SIZE * 2.0;
    let wall_h = WALL_HEIGHT + 0.20;
    let wall_cy = WALL_HEIGHT * 0.5 - 0.10;
    for (name, pos, size) in [
        (
            "ArenaWallNorth",
            Vec3::new(0.0, wall_cy, -wall_center),
            Vec3::new(wall_len, wall_h, WALL_THICKNESS),
        ),
        (
            "ArenaWallSouth",
            Vec3::new(0.0, wall_cy, wall_center),
            Vec3::new(wall_len, wall_h, WALL_THICKNESS),
        ),
        (
            "ArenaWallWest",
            Vec3::new(-wall_center, wall_cy, 0.0),
            Vec3::new(WALL_THICKNESS, wall_h, inner_span),
        ),
        (
            "ArenaWallEast",
            Vec3::new(wall_center, wall_cy, 0.0),
            Vec3::new(WALL_THICKNESS, wall_h, inner_span),
        ),
    ] {
        commands.spawn((
            Name::new(name),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(assets.wall_mat.clone()),
            Transform::from_translation(pos),
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
            Friction::new(0.35),
            Restitution::new(0.35),
            arena_layers,
        ));
    }

    // Perimeter hazard bands (embedded 2cm into wall face, E/W trimmed at corners for zero Z-fighting)
    let trim_offset = ARENA_HALF_SIZE - 0.05;
    let trim_ew_len = ARENA_HALF_SIZE * 2.0 - 0.30;
    for &trim_y in &[0.7f32, 5.2, 11.0] {
        for (pos, size) in [
            (
                Vec3::new(0.0, trim_y, -trim_offset),
                Vec3::new(ARENA_HALF_SIZE * 2.0, 0.55, 0.14),
            ),
            (
                Vec3::new(0.0, trim_y, trim_offset),
                Vec3::new(ARENA_HALF_SIZE * 2.0, 0.55, 0.14),
            ),
            (
                Vec3::new(-trim_offset, trim_y, 0.0),
                Vec3::new(0.14, 0.55, trim_ew_len),
            ),
            (
                Vec3::new(trim_offset, trim_y, 0.0),
                Vec3::new(0.14, 0.55, trim_ew_len),
            ),
        ] {
            commands.spawn((
                Name::new("HazardTrim"),
                ArenaEntity { run_id },
                Mesh3d(meshes.add(Cuboid::from_size(size))),
                MeshMaterial3d(assets.trim_hazard_mat.clone()),
                NotShadowCaster,
                Transform::from_translation(pos),
            ));
        }
    }

    // -------------------------------------------------------------------------
    // 4. RAISED BASTIONS, TERRACES, DAISES & SMOOTH-SLOPE RAMPS
    // -------------------------------------------------------------------------
    for rz in &layout.raised_zones {
        let c = rz.center();
        let s = rz.size();
        // Inset visual faces that meet the ±80m perimeter wall by 0.03m and extend bottom -0.04m
        // below y = 0.0 while keeping the top strictly at rz.y and the physics collider exact.
        let wall_inset = 0.03f32;
        let vis_min_x = if rz.min_x <= -ARENA_HALF_SIZE + 0.05 {
            rz.min_x + wall_inset
        } else {
            rz.min_x
        };
        let vis_max_x = if rz.max_x >= ARENA_HALF_SIZE - 0.05 {
            rz.max_x - wall_inset
        } else {
            rz.max_x
        };
        let vis_min_z = if rz.min_z <= -ARENA_HALF_SIZE + 0.05 {
            rz.min_z + wall_inset
        } else {
            rz.min_z
        };
        let vis_max_z = if rz.max_z >= ARENA_HALF_SIZE - 0.05 {
            rz.max_z - wall_inset
        } else {
            rz.max_z
        };
        let vis_w = (vis_max_x - vis_min_x).max(0.2);
        let vis_d = (vis_max_z - vis_min_z).max(0.2);
        let vis_cx = (vis_min_x + vis_max_x) * 0.5;
        let vis_cz = (vis_min_z + vis_max_z) * 0.5;
        let vis_h = rz.y + 0.04;

        commands
            .spawn((
                Name::new("RaisedPlatform"),
                ArenaEntity { run_id },
                Transform::from_xyz(c.x, rz.y * 0.5, c.y),
                Visibility::default(),
                RigidBody::Static,
                Collider::cuboid(s.x, rz.y, s.y),
                Friction::new(0.5),
                Restitution::new(0.15),
                arena_layers,
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(meshes.add(Cuboid::new(vis_w, vis_h, vis_d))),
                    MeshMaterial3d(assets.platform_mat.clone()),
                    Transform::from_xyz(vis_cx - c.x, -0.02, vis_cz - c.y),
                ));
            });

        // Platform trim dropped 3.5cm below platform top (zero coplanar top Z-fighting!) and
        // clamped cleanly inside the perimeter walls.
        let trim_min_x = (vis_min_x - 0.08).max(-ARENA_HALF_SIZE + 0.06);
        let trim_max_x = (vis_max_x + 0.08).min(ARENA_HALF_SIZE - 0.06);
        let trim_min_z = (vis_min_z - 0.08).max(-ARENA_HALF_SIZE + 0.06);
        let trim_max_z = (vis_max_z + 0.08).min(ARENA_HALF_SIZE - 0.06);
        let trim_w = (trim_max_x - trim_min_x).max(0.2);
        let trim_d = (trim_max_z - trim_min_z).max(0.2);
        let trim_cx = (trim_min_x + trim_max_x) * 0.5;
        let trim_cz = (trim_min_z + trim_max_z) * 0.5;
        commands.spawn((
            Name::new("PlatformTrim"),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::new(trim_w, 0.34, trim_d))),
            MeshMaterial3d(assets.trim_hazard_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(trim_cx, rz.y - 0.205, trim_cz),
        ));
    }

    for ramp in &layout.ramps {
        spawn_ramp(
            commands,
            meshes,
            assets.ramp_mat.clone(),
            assets.platform_mat.clone(),
            arena_layers,
            run_id,
            ramp,
        );
    }

    // -------------------------------------------------------------------------
    // 5. ELEVATED CATWALK BRIDGES (open center Meteor Slam drop lanes!)
    // -------------------------------------------------------------------------
    for cw in &layout.catwalks {
        let thick = 0.52;
        let cy = cw.center_top.y - thick * 0.5;
        let (size, vis_size) = if cw.along_x {
            (
                Vec3::new(cw.span, thick, cw.width),
                Vec3::new((cw.span - 0.04).max(1.0), thick, cw.width),
            )
        } else {
            (
                Vec3::new(cw.width, thick, cw.span),
                Vec3::new(cw.width, thick, (cw.span - 0.04).max(1.0)),
            )
        };
        commands
            .spawn((
                Name::new(cw.name),
                ArenaEntity { run_id },
                Transform::from_xyz(cw.center_top.x, cy, cw.center_top.z),
                Visibility::default(),
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Friction::new(0.5),
                Restitution::new(0.15),
                arena_layers,
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh3d(meshes.add(Cuboid::from_size(vis_size))),
                    MeshMaterial3d(assets.catwalk_mat.clone()),
                    Transform::IDENTITY,
                ));
            });

        if cw.has_railings {
            let rail_len = (cw.span * 0.22).clamp(12.0, 24.0);
            let seg_offset = cw.span * 0.34;
            let rail_y = cw.center_top.y + 0.46;
            for &sgn in &[-1.0f32, 1.0] {
                let (r_pos, r_size, t_size) = if cw.along_x {
                    let inner_z = cw.center_top.z - cw.side_sign * (cw.width * 0.5 - 0.12);
                    (
                        Vec3::new(cw.center_top.x + sgn * seg_offset, rail_y, inner_z),
                        Vec3::new(rail_len, 0.84, 0.20),
                        Vec3::new(rail_len + 0.04, 0.18, 0.24),
                    )
                } else {
                    let inner_x = cw.center_top.x - cw.side_sign * (cw.width * 0.5 - 0.12);
                    (
                        Vec3::new(inner_x, rail_y, cw.center_top.z + sgn * seg_offset),
                        Vec3::new(0.20, 0.84, rail_len),
                        Vec3::new(0.24, 0.18, rail_len + 0.04),
                    )
                };
                commands.spawn((
                    Name::new("CatwalkRailing"),
                    ArenaEntity { run_id },
                    Mesh3d(meshes.add(Cuboid::from_size(r_size))),
                    MeshMaterial3d(assets.railing_mat.clone()),
                    Transform::from_translation(r_pos),
                    RigidBody::Static,
                    Collider::cuboid(r_size.x, r_size.y, r_size.z),
                    arena_layers,
                ));
                commands.spawn((
                    Name::new("CatwalkRailingTrim"),
                    ArenaEntity { run_id },
                    Mesh3d(meshes.add(Cuboid::from_size(t_size))),
                    MeshMaterial3d(assets.trim_hazard_mat.clone()),
                    NotShadowCaster,
                    Transform::from_translation(r_pos + Vec3::Y * 0.43),
                ));
            }
        }

        // Structural support columns (visual ends embedded 3cm into floor & catwalk underside)
        for &frac in &[-0.28f32, 0.28] {
            let off = cw.span * frac;
            let col_x = if cw.along_x { cw.center_top.x + off } else { cw.center_top.x };
            let col_z = if cw.along_x { cw.center_top.z } else { cw.center_top.z + off };
            let floor_y = layout.ground_y_at(col_x, col_z);
            let col_h = (cw.center_top.y - thick - floor_y).max(1.0);
            commands
                .spawn((
                    Name::new("CatwalkColumn"),
                    ArenaEntity { run_id },
                    Transform::from_xyz(col_x, floor_y + col_h * 0.5, col_z),
                    Visibility::default(),
                    RigidBody::Static,
                    Collider::cuboid(1.2, col_h, 1.2),
                    arena_layers,
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Mesh3d(meshes.add(Cuboid::new(1.2, col_h + 0.06, 1.2))),
                        MeshMaterial3d(assets.pillar_mat.clone()),
                        Transform::IDENTITY,
                    ));
                });
        }
    }

    // -------------------------------------------------------------------------
    // 6. HIGH GRAPPLE PYLONS / STRUCTURAL PILLARS (8–12 per run)
    // -------------------------------------------------------------------------
    for p in &layout.pillars {
        let cy = p.base_pos.y + p.height * 0.5;
        let mut ecmd = commands.spawn((
            Name::new("ArenaPillar"),
            ArenaEntity { run_id },
            Transform::from_xyz(p.base_pos.x, cy, p.base_pos.z),
            Visibility::default(),
            RigidBody::Static,
            Collider::cuboid(p.width, p.height, p.width),
            Friction::new(0.35),
            Restitution::new(0.42),
            arena_layers,
        ));
        if p.grapple_anchor {
            ecmd.insert(GrappleAnchor);
        }
        ecmd.with_children(|parent| {
            parent.spawn((
                Mesh3d(meshes.add(Cuboid::new(p.width, p.height + 0.04, p.width))),
                MeshMaterial3d(assets.pillar_mat.clone()),
                Transform::from_xyz(0.0, -0.02, 0.0),
            ));
        });
        commands.spawn((
            Name::new("PillarCollar"),
            ArenaEntity { run_id },
            Mesh3d(meshes.add(Cuboid::new(p.width + 0.22, 0.65, p.width + 0.22))),
            MeshMaterial3d(assets.trim_hazard_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(p.base_pos.x, p.base_pos.y + 4.2, p.base_pos.z),
        ));
        if p.grapple_anchor {
            commands.spawn((
                Name::new("GrappleBeaconRing"),
                ArenaEntity { run_id },
                Mesh3d(meshes.add(Cuboid::new(p.width + 0.3, 0.45, p.width + 0.3))),
                MeshMaterial3d(assets.pinball_bumper_mat.clone()),
                NotShadowCaster,
                Transform::from_xyz(p.base_pos.x, p.base_pos.y + p.height - 1.4, p.base_pos.z),
            ));
        }
    }

    // -------------------------------------------------------------------------
    // 7. SPIKE PILLAR HAZARDS (6–8 per run)
    // -------------------------------------------------------------------------
    for &pos in &layout.spike_pillars {
        commands
            .spawn((
                Name::new("SpikePillar"),
                ArenaEntity { run_id },
                SpikePillar,
                GrappleAnchor,
                Transform::from_xyz(pos.x, pos.y + 1.5, pos.z),
                Visibility::default(),
                RigidBody::Static,
                Collider::cuboid(1.25, 3.0, 1.25),
                CollisionEventsEnabled,
                hazard_layers,
            ))
            .with_children(|parent| {
                parent.spawn((
                    WorldAssetRoot(assets.spike_pillar_scene.clone()),
                    Transform::from_xyz(0.0, -1.5, 0.0),
                ));
            });
    }

    // -------------------------------------------------------------------------
    // 8. KINETIC JUMP PADS (6–8 per run, shared mesh, bloom emissive — no redundant point lights)
    // -------------------------------------------------------------------------
    // Base embedded 2cm into floor (bottom at -0.02, top at +0.24) for zero coplanar floor seam
    let jump_pad_mesh = meshes.add(Cylinder::new(2.25, 0.26));
    for &pos in &layout.jump_pads {
        commands.spawn((
            Name::new("JumpPad"),
            ArenaEntity { run_id },
            JumpPad {
                launch_velocity: 24.5,
                radius: 2.35,
            },
            Mesh3d(jump_pad_mesh.clone()),
            MeshMaterial3d(assets.jump_pad_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(pos.x, pos.y + 0.11, pos.z),
        ));
    }

    // -------------------------------------------------------------------------
    // 9. ANIMATED BOUNCE BUMPERS (`hazard_bounce_bumper.glb`, 1.517 x 2.112 x 1.517 m)
    // -------------------------------------------------------------------------
    for &pos in &layout.pinball_bumpers {
        let entity = commands
            .spawn((
                Name::new("PinballBumper"),
                ArenaEntity { run_id },
                PinballBumper {
                    radius: 1.95,
                    boost_mult: 1.35,
                    pulse_timer: 0.0,
                },
                Transform::from_xyz(pos.x, pos.y + 0.95, pos.z),
                Visibility::default(),
                RigidBody::Static,
                Collider::cylinder(1.15, 1.9),
                Restitution::new(0.85),
                arena_layers,
            ))
            .id();
        let visual = commands
            .spawn((
                WorldAssetRoot(assets.hazard_bounce_bumper_scene.clone()),
                Transform::from_xyz(0.0, -0.95, 0.0),
                RigAnimationBinding {
                    graph: Some(assets.hazard_bounce_bumper_graph.clone()),
                    initial_clip: Some(assets.hazard_bounce_bumper_clips.idle),
                    loop_initial: true,
                    render_layer: None,
                    disable_shadows: true,
                    owner_entity: Some(entity),
                },
            ))
            .id();
        commands.entity(entity).add_child(visual);
    }

    // -------------------------------------------------------------------------
    // 10. BIOME HAZARDS (ACT I CRUSHER PISTONS, ACT II LASER PYLONS & CRYO MINES, ACT III GRAVITY WELLS)
    // -------------------------------------------------------------------------
    for (idx, &pos) in layout.crusher_pistons.iter().enumerate() {
        spawn_crusher_piston(commands, assets, pos, idx, run_id);
    }
    for (idx, &pos) in layout.laser_pylons.iter().enumerate() {
        spawn_laser_pylon(commands, assets, meshes, pos, idx, run_id);
    }
    for &pos in &layout.cryo_mines {
        spawn_cryo_mine(commands, assets, pos, run_id);
    }
    for (idx, &pos) in layout.gravity_wells.iter().enumerate() {
        spawn_gravity_well(commands, assets, pos, idx, run_id);
    }
}

pub fn spawn_crusher_piston(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    idx: usize,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("CrusherPistonHazard"),
            ArenaEntity { run_id },
            CrusherPistonHazard {
                phase: CrusherPhase::Raised,
                timer: 2.2 + (idx as f32) * 1.1,
                impact_fired: false,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();
    let visual = commands
        .spawn((
            WorldAssetRoot(assets.hazard_crusher_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.hazard_crusher_graph.clone()),
                initial_clip: Some(assets.hazard_crusher_clips.idle_raised),
                loop_initial: true,
                render_layer: None,
                disable_shadows: true,
                owner_entity: Some(entity),
            },
        ))
        .id();
    commands.entity(entity).add_child(visual);
    entity
}

pub fn spawn_laser_pylon(
    commands: &mut Commands,
    assets: &GameAssets,
    _meshes: &mut Assets<Mesh>,
    ground_pos: Vec3,
    idx: usize,
    run_id: u32,
) -> Entity {
    let beam_mesh = assets.laser_beam_mesh.clone();
    let entity = commands
        .spawn((
            Name::new("LaserPylonHazard"),
            ArenaEntity { run_id },
            LaserPylonHazard {
                angle: (idx as f32) * 1.1,
                spin_speed: if idx.is_multiple_of(2) { 0.85 } else { -0.85 },
                overcharge_timer: 0.0,
                hit_cooldown: 0.0,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
            RigidBody::Static,
            Collider::cylinder(0.60, 3.2),
            CollisionLayers::new(GameLayer::Arena, [GameLayer::Player, GameLayer::Enemy]),
        ))
        .id();
    let visual = commands
        .spawn((
            WorldAssetRoot(assets.hazard_laser_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.hazard_laser_graph.clone()),
                initial_clip: Some(assets.hazard_laser_clips.idle_spin),
                loop_initial: true,
                render_layer: None,
                disable_shadows: true,
                owner_entity: Some(entity),
            },
        ))
        .id();
    let beam = commands
        .spawn((
            Name::new("LaserSweepBeam"),
            Mesh3d(beam_mesh),
            MeshMaterial3d(assets.laser_beam_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(0.0, 1.35, 0.0),
        ))
        .id();
    commands.entity(entity).add_children(&[visual, beam]);
    entity
}

pub fn spawn_cryo_mine(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("CryoMineHazard"),
            ArenaEntity { run_id },
            CryoMineHazard {
                armed: true,
                rearm_timer: 0.0,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();
    let visual = commands
        .spawn((
            WorldAssetRoot(assets.hazard_cryo_mine_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.hazard_cryo_mine_graph.clone()),
                initial_clip: Some(assets.hazard_cryo_mine_clips.idle_pulse),
                loop_initial: true,
                render_layer: None,
                disable_shadows: true,
                owner_entity: Some(entity),
            },
        ))
        .id();
    commands.entity(entity).add_child(visual);
    entity
}

pub fn spawn_gravity_well(
    commands: &mut Commands,
    assets: &GameAssets,
    ground_pos: Vec3,
    idx: usize,
    run_id: u32,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new("GravityWellHazard"),
            ArenaEntity { run_id },
            GravityWellHazard {
                eject_timer: 3.5 + (idx as f32) * 0.9,
                pulsing_eject: false,
                pulse_anim_timer: 0.0,
            },
            Transform::from_translation(ground_pos),
            Visibility::default(),
        ))
        .id();
    let visual = commands
        .spawn((
            WorldAssetRoot(assets.hazard_gravity_well_scene.clone()),
            Transform::IDENTITY,
            RigAnimationBinding {
                graph: Some(assets.hazard_gravity_well_graph.clone()),
                initial_clip: Some(assets.hazard_gravity_well_clips.idle_pull),
                loop_initial: true,
                render_layer: None,
                disable_shadows: true,
                owner_entity: Some(entity),
            },
        ))
        .id();
    commands.entity(entity).add_child(visual);
    entity
}

pub fn spawn_all_run_barrels(
    commands: &mut Commands,
    assets: &GameAssets,
    layout: &ArenaLayout,
    schedule: &mut BarrelRespawnSchedule,
    run_id: u32,
) {
    schedule.timers = vec![None; layout.barrel_spawns.len()];
    for (idx, &pos) in layout.barrel_spawns.iter().enumerate() {
        spawn_single_barrel(commands, assets, Some(idx), pos, run_id, false);
    }
}

pub fn spawn_barrel_rain(
    commands: &mut Commands,
    assets: &GameAssets,
    layout: &ArenaLayout,
    run_id: u32,
) {
    let count = 8usize;
    for i in 0..count {
        let base = if i < layout.barrel_spawns.len() {
            layout.barrel_spawns[(i * 2) % layout.barrel_spawns.len()]
        } else {
            layout.pick_safe_spawn_point(Vec3::ZERO)
        };
        let drop_pos = Vec3::new(base.x, base.y + 13.5 + (i as f32) * 0.4, base.z);
        spawn_single_barrel(commands, assets, None, drop_pos, run_id, true);
    }
}

pub fn spawn_single_barrel(
    commands: &mut Commands,
    assets: &GameAssets,
    spawner_index: Option<usize>,
    ground_pos: Vec3,
    run_id: u32,
    with_flash: bool,
) -> Entity {
    let barrel = commands
        .spawn((
            (
                Name::new("ExplosiveBarrel"),
                ArenaEntity { run_id },
                ExplosiveBarrel {
                    spawner_index,
                    prev_velocity: Vec3::ZERO,
                    armed: false,
                    detonated: false,
                },
                Transform::from_xyz(ground_pos.x, ground_pos.y + 0.62, ground_pos.z),
                Visibility::default(),
                TransformInterpolation,
            ),
            (
                RigidBody::Dynamic,
                Collider::cylinder(0.38, 1.2),
                Mass(2.4),
                SweptCcd {
                    filter: CcdFilter::DEFAULT,
                    mode: SweepMode::Linear,
                    threshold: 0.65,
                },
                MaxLinearSpeed(55.0),
                MaxAngularSpeed(14.0),
                Friction::new(0.45),
                Restitution::new(0.35),
                LinearDamping(0.35),
                AngularDamping(0.6),
                CollisionEventsEnabled,
                CollisionLayers::new(
                    GameLayer::Hazard,
                    [GameLayer::Arena, GameLayer::Player, GameLayer::Enemy],
                ),
            ),
        ))
        .with_children(|parent| {
            parent.spawn((
                WorldAssetRoot(assets.explosive_barrel_scene.clone()),
                crate::roadmap::LegacyBarrelVisual,
                Transform::from_xyz(0.0, -0.60, 0.0),
            ));
        })
        .id();

    if with_flash {
        commands.spawn((
            Name::new("BarrelRespawnFlash"),
            ArenaEntity { run_id },
            BarrelRespawnFlash {
                timer: 0.45,
                max_timer: 0.45,
            },
            Mesh3d(assets.shockwave_mesh.clone()),
            MeshMaterial3d(assets.barrel_respawn_mat.clone()),
            NotShadowCaster,
            Transform::from_xyz(ground_pos.x, ground_pos.y + 0.6, ground_pos.z)
                .with_scale(Vec3::splat(0.4)),
        ));
    }

    barrel
}

fn tick_barrel_respawns(
    time: Res<Time>,
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    layout: Res<ArenaLayout>,
    mut schedule: ResMut<BarrelRespawnSchedule>,
    stats: Res<RunStats>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let Some(assets) = assets else {
        return;
    };
    let dt = time.delta_secs();
    for (idx, slot) in schedule.timers.iter_mut().enumerate() {
        if let Some(remaining) = slot {
            *remaining -= dt;
            if *remaining <= 0.0 {
                *slot = None;
                if let Some(&spawn_pos) = layout.barrel_spawns.get(idx) {
                    spawn_single_barrel(
                        &mut commands,
                        &assets,
                        Some(idx),
                        spawn_pos,
                        stats.run_id,
                        true,
                    );
                    sfx.write(PlaySfx::pitched(SfxKind::Pickup, 0.72, 0.45));
                }
            }
        }
    }
}

fn animate_barrel_respawn_flashes(
    time: Res<Time>,
    mut commands: Commands,
    mut q: Query<(Entity, &mut BarrelRespawnFlash, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut flash, mut tf) in &mut q {
        flash.timer -= dt;
        if flash.timer <= 0.0 {
            commands.entity(entity).try_despawn();
            continue;
        }
        let u = 1.0 - (flash.timer / flash.max_timer);
        let scale = 0.4 + u * 2.2;
        tf.scale = Vec3::new(scale, 0.25 + (1.0 - u) * 0.9, scale);
    }
}

fn animate_pinball_bumpers(
    time: Res<Time>,
    assets: Option<Res<GameAssets>>,
    mut q: Query<(&mut PinballBumper, &mut Transform, Option<&mut BoundAnimationPlayer>)>,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (mut bumper, mut tf, bound_opt) in &mut q {
        if bumper.pulse_timer > 0.0 {
            bumper.pulse_timer = (bumper.pulse_timer - dt).max(0.0);
            let k = (bumper.pulse_timer / 0.35).clamp(0.0, 1.0);
            let s = 1.0 + k * 0.16;
            tf.scale = Vec3::new(s, 1.0 + k * 0.08, s);
            if let (Some(assets), Some(mut bound)) = (assets.as_deref(), bound_opt) {
                let target = assets.hazard_bounce_bumper_clips.rebound_hit;
                if bound.current_clip != Some(target)
                    && let Ok((mut ap, mut tr)) = anim_q.get_mut(bound.player_entity)
                {
                    tr.play(&mut ap, target, Duration::from_millis(30));
                    bound.current_clip = Some(target);
                }
            }
        } else {
            let idle = 1.0 + (t * 4.0).sin() * 0.015;
            tf.scale = Vec3::new(idle, 1.0, idle);
            if let (Some(assets), Some(mut bound)) = (assets.as_deref(), bound_opt) {
                let target = assets.hazard_bounce_bumper_clips.idle;
                if bound.current_clip != Some(target)
                    && let Ok((mut ap, mut tr)) = anim_q.get_mut(bound.player_entity)
                {
                    tr.play(&mut ap, target, Duration::from_millis(80)).repeat();
                    bound.current_clip = Some(target);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tick_biome_hazards(
    time: Res<Time>,
    stats: Res<RunStats>,
    records: Res<PlayerRecords>,
    mut crusher_q: Query<(&Transform, &mut CrusherPistonHazard)>,
    mut laser_q: Query<(&mut Transform, &mut LaserPylonHazard), Without<CrusherPistonHazard>>,
    mut mine_q: Query<
        (&Transform, &mut CryoMineHazard, &mut Visibility),
        (Without<CrusherPistonHazard>, Without<LaserPylonHazard>),
    >,
    mut grav_q: Query<
        (&Transform, &mut GravityWellHazard),
        (
            Without<CrusherPistonHazard>,
            Without<LaserPylonHazard>,
            Without<CryoMineHazard>,
        ),
    >,
    mut enemy_q: Query<(&Position, &mut LinearVelocity, &Enemy), Without<Player>>,
    mut player_q: Query<(&Position, &Player, &mut PlayerHealth)>,
    mut blasts: MessageWriter<RadialBlastMessage>,
    mut shockwaves: MessageWriter<SpawnShockwave>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    let dt = time.delta_secs();
    let cfg = crate::balance::BalanceConfig::default();
    let rate = SelectedOverclock::hazard_rate_mult(stats.overclock_tier)
        * cfg.wave_hazard_rate_mult(stats.wave);
    let mastery = records.hazard_mastery_mult();
    let dmg_mult = stats.difficulty.damage_mult()
        * SelectedOverclock::damage_mult(stats.overclock_tier)
        * cfg.wave_damage_mult(stats.wave);
    let mut p_opt = player_q.single_mut().ok();

    // 1. Act I Crusher Pistons (raised -> windup -> slam_impact)
    for (tf, mut crusher) in &mut crusher_q {
        crusher.timer -= dt * rate;
        match crusher.phase {
            CrusherPhase::Raised => {
                if crusher.timer <= 0.0 {
                    crusher.phase = CrusherPhase::Windup;
                    crusher.timer = 20.0 / 24.0;
                    crusher.impact_fired = false;
                }
            }
            CrusherPhase::Windup => {
                if crusher.timer <= 0.0 {
                    crusher.phase = CrusherPhase::SlamImpact;
                    crusher.timer = 1.0;
                    crusher.impact_fired = false;
                }
            }
            CrusherPhase::SlamImpact => {
                if !crusher.impact_fired && crusher.timer <= 0.58 {
                    crusher.impact_fired = true;
                    let origin = tf.translation;
                    blasts.write(RadialBlastMessage {
                        origin,
                        radius: 6.2 * mastery.sqrt(),
                        speed: 48.0 * mastery,
                        launches_brutes: true,
                        style: ShockwaveStyle::Overdrive,
                        play_explosion_sfx: false,
                        chain_depth: 1,
                        source: BlastSource::Aftershock,
                        is_overdrive: false,
                    });
                    sfx.write(PlaySfx::spatial(SfxKind::OverdriveSlam, origin, 0.78, 0.55));
                    if let Some((ppos, player, ref mut hp)) = p_opt
                        && !player.is_dashing()
                        && !player.pin_active
                        && !player.glory_kill_active
                        && Vec2::new(ppos.0.x - origin.x, ppos.0.z - origin.z).length() <= 3.0
                        && (ppos.0.y - origin.y).abs() <= 2.6
                    {
                        let _ = hp.apply_damage(18.0 * dmg_mult, 0.0);
                    }
                }
                if crusher.timer <= 0.0 {
                    crusher.phase = CrusherPhase::Raised;
                    crusher.timer = 3.2;
                }
            }
        }
    }

    // 2. Act II Laser Pylons (rotating beam sweeps)
    for (mut tf, mut laser) in &mut laser_q {
        laser.angle += laser.spin_speed * rate * dt;
        tf.rotation = Quat::from_rotation_y(laser.angle);
        laser.hit_cooldown = (laser.hit_cooldown - dt).max(0.0);
        if laser.overcharge_timer > 0.0 {
            laser.overcharge_timer = (laser.overcharge_timer - dt).max(0.0);
        }
        let beam_dir = tf.rotation * Vec3::X;
        let center = tf.translation;
        let half_len = 8.5f32;

        // Sweep enemies cleanly via Avian LinearVelocity
        for (epos, mut evel, enemy) in &mut enemy_q {
            if enemy.being_glory_killed || enemy.pinning_player || enemy.kind.is_boss() {
                continue;
            }
            let rel = epos.0 - center;
            if rel.y.abs() > 2.4 {
                continue;
            }
            let along = rel.x * beam_dir.x + rel.z * beam_dir.z;
            if along.abs() > half_len {
                continue;
            }
            let perp = Vec3::new(rel.x - beam_dir.x * along, 0.0, rel.z - beam_dir.z * along);
            if perp.length_squared() < 0.75 * 0.75 {
                let push = Vec3::new(-beam_dir.z, 0.0, beam_dir.x) * laser.spin_speed.signum();
                evel.0 = push * (32.0 * mastery) + Vec3::Y * 5.0;
            }
        }

        if laser.hit_cooldown <= 0.0
            && let Some((ppos, player, ref mut hp)) = p_opt
            && !player.is_dashing()
            && !player.pin_active
            && !player.glory_kill_active
        {
            let rel = ppos.0 - center;
            if rel.y > 0.2 && rel.y < 2.2 {
                let along = rel.x * beam_dir.x + rel.z * beam_dir.z;
                if along.abs() <= half_len {
                    let perp =
                        Vec3::new(rel.x - beam_dir.x * along, 0.0, rel.z - beam_dir.z * along);
                    if perp.length_squared() < 0.65 * 0.65 {
                        laser.hit_cooldown = 0.7;
                        laser.overcharge_timer = 1.0;
                        let _ = hp.apply_damage(12.0 * dmg_mult, 0.0);
                    }
                }
            }
        }
    }

    // 3. Act II Cryo Mines (proximity detonation on enemies -> cryo radial blast!)
    for (tf, mut mine, mut vis) in &mut mine_q {
        if !mine.armed {
            mine.rearm_timer -= dt * rate;
            if mine.rearm_timer <= 0.0 {
                mine.armed = true;
                *vis = Visibility::Visible;
            }
            continue;
        }
        let origin = tf.translation;
        let triggered = enemy_q.iter().any(|(epos, _, enemy)| {
            !enemy.being_glory_killed && epos.0.distance_squared(origin) <= 3.0 * 3.0
        });
        if triggered {
            mine.armed = false;
            mine.rearm_timer = 12.0;
            *vis = Visibility::Hidden;
            blasts.write(RadialBlastMessage {
                origin,
                radius: 8.5 * mastery.sqrt(),
                speed: 44.0 * mastery,
                launches_brutes: true,
                style: ShockwaveStyle::Cryo,
                play_explosion_sfx: true,
                chain_depth: 1,
                source: BlastSource::VolatileOrb,
                is_overdrive: false,
            });
            shockwaves.write(SpawnShockwave {
                origin: origin + Vec3::Y * 0.3,
                max_radius: 8.5,
                duration: 0.40,
                style: ShockwaveStyle::Cryo,
            });
        }
    }

    // 4. Act III Gravity Wells (pull enemies inward, then eject outward every few seconds!)
    for (tf, mut well) in &mut grav_q {
        let origin = tf.translation;
        well.eject_timer -= dt * rate;
        if well.pulse_anim_timer > 0.0 {
            well.pulse_anim_timer = (well.pulse_anim_timer - dt).max(0.0);
            if well.pulse_anim_timer <= 0.0 {
                well.pulsing_eject = false;
            }
        }

        if well.eject_timer <= 0.0 {
            well.eject_timer = 4.5;
            well.pulsing_eject = true;
            well.pulse_anim_timer = 1.0;
            blasts.write(RadialBlastMessage {
                origin,
                radius: 10.5 * mastery.sqrt(),
                speed: 50.0 * mastery,
                launches_brutes: true,
                style: ShockwaveStyle::VioletSiphon,
                play_explosion_sfx: false,
                chain_depth: 1,
                source: BlastSource::Implosion,
                is_overdrive: false,
            });
            sfx.write(PlaySfx::spatial(SfxKind::AbilitySpecial, origin, 1.32, 0.45));
        } else {
            // Gentle gravity pull on nearby non-boss enemies
            for (epos, mut evel, enemy) in &mut enemy_q {
                if enemy.being_glory_killed || enemy.pinning_player || enemy.kind.is_boss() {
                    continue;
                }
                let to_well = origin - epos.0;
                let dist = Vec2::new(to_well.x, to_well.z).length();
                if dist > 1.2 && dist < 11.5 {
                    let pull = Vec3::new(to_well.x, 0.0, to_well.z) / dist * (14.0 * dt);
                    evel.x += pull.x;
                    evel.z += pull.z;
                }
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_biome_hazard_animations(
    assets: Option<Res<GameAssets>>,
    mut crusher_q: Query<(&CrusherPistonHazard, &mut BoundAnimationPlayer)>,
    mut laser_q: Query<
        (&LaserPylonHazard, &mut BoundAnimationPlayer),
        Without<CrusherPistonHazard>,
    >,
    mut grav_q: Query<
        (&GravityWellHazard, &mut BoundAnimationPlayer),
        (Without<CrusherPistonHazard>, Without<LaserPylonHazard>),
    >,
    mut anim_q: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (crusher, mut bound) in &mut crusher_q {
        let (clip, looping) = match crusher.phase {
            CrusherPhase::Raised => (assets.hazard_crusher_clips.idle_raised, true),
            CrusherPhase::Windup => (assets.hazard_crusher_clips.windup, false),
            CrusherPhase::SlamImpact => (assets.hazard_crusher_clips.slam_impact, false),
        };
        if bound.current_clip != Some(clip)
            && let Ok((mut ap, mut tr)) = anim_q.get_mut(bound.player_entity)
        {
            let a = tr.play(&mut ap, clip, Duration::from_millis(45));
            if looping {
                a.repeat();
            }
            bound.current_clip = Some(clip);
        }
    }
    for (laser, mut bound) in &mut laser_q {
        let (clip, looping) = if laser.overcharge_timer > 0.0 {
            (assets.hazard_laser_clips.overcharge, false)
        } else {
            (assets.hazard_laser_clips.idle_spin, true)
        };
        if bound.current_clip != Some(clip)
            && let Ok((mut ap, mut tr)) = anim_q.get_mut(bound.player_entity)
        {
            let a = tr.play(&mut ap, clip, Duration::from_millis(60));
            if looping {
                a.repeat();
            }
            bound.current_clip = Some(clip);
        }
    }
    for (grav, mut bound) in &mut grav_q {
        let (clip, looping) = if grav.pulsing_eject {
            (assets.hazard_gravity_well_clips.pulse_eject, false)
        } else {
            (assets.hazard_gravity_well_clips.idle_pull, true)
        };
        if bound.current_clip != Some(clip)
            && let Ok((mut ap, mut tr)) = anim_q.get_mut(bound.player_entity)
        {
            let a = tr.play(&mut ap, clip, Duration::from_millis(60));
            if looping {
                a.repeat();
            }
            bound.current_clip = Some(clip);
        }
    }
}

fn activate_menu_camera(
    mut cam_q: Query<&mut Camera, With<MenuCamera>>,
    mut bg_q: Query<&mut Visibility, With<MenuBackdrop>>,
) {
    for mut cam in &mut cam_q {
        cam.is_active = true;
    }
    for mut vis in &mut bg_q {
        *vis = Visibility::Visible;
    }
}

fn deactivate_menu_camera(
    mut cam_q: Query<&mut Camera, With<MenuCamera>>,
    mut bg_q: Query<&mut Visibility, With<MenuBackdrop>>,
) {
    for mut cam in &mut cam_q {
        cam.is_active = false;
    }
    for mut vis in &mut bg_q {
        *vis = Visibility::Hidden;
    }
}

fn orbit_menu_camera(time: Res<Time>, mut q: Query<(&mut MenuCamera, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut orbit, mut tf) in &mut q {
        orbit.angle += dt * 0.12;
        let radius = 78.0;
        let x = orbit.angle.cos() * radius;
        let z = orbit.angle.sin() * radius;
        let y = 32.0 + (orbit.angle * 0.7).sin() * 5.0;
        tf.translation = Vec3::new(x, y, z);
        tf.look_at(Vec3::new(0.0, 2.5, 0.0), Vec3::Y);
    }
}
