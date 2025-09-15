use crate::{
    arena::ArenaLayout,
    assets::GameAssets,
    player::{Player, PlayerCamera},
    save::UserSettings,
    state::{ArenaEntity, BiomeAct, GameLayer, GameState},
};
use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};
use std::collections::VecDeque;

pub const MAX_VFX_PARTICLES: usize = 160;
pub const MAX_SHOCKWAVES: usize = 36;

#[derive(Clone, Copy, Debug)]
pub enum ShockwaveStyle {
    Normal,
    Overdrive,
    Explosion,
    Parry,
    Lootbox,
    BloodMist,
    VioletSiphon,
    GoldRelic,
    VoltLightning,
    BossPhase,
    Cryo,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnShockwave {
    pub origin: Vec3,
    pub max_radius: f32,
    pub duration: f32,
    pub style: ShockwaveStyle,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnSparks {
    pub origin: Vec3,
    pub dir_hint: Vec3,
    pub count: usize,
    pub is_blood: bool,
}

impl SpawnSparks {
    pub fn metal(origin: Vec3, dir_hint: Vec3, count: usize) -> Self {
        Self {
            origin,
            dir_hint,
            count,
            is_blood: false,
        }
    }

    pub fn blood(origin: Vec3, dir_hint: Vec3, count: usize) -> Self {
        Self {
            origin,
            dir_hint,
            count,
            is_blood: true,
        }
    }
}

#[derive(Message, Debug, Clone, Copy)]
pub struct TriggerHitFlash {
    pub entity: Entity,
    pub duration: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecalKind {
    Blood,
    Scorch,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnDecal {
    pub origin: Vec3,
    pub radius: f32,
    pub kind: DecalKind,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnCombatLight {
    pub origin: Vec3,
    pub color: Color,
    pub intensity: f32,
    pub range: f32,
    pub duration: f32,
}

#[derive(Component)]
pub struct EnvironmentalDecal {
    pub timer: f32,
    pub active: bool,
}

#[derive(Component)]
pub struct TransientCombatLight {
    pub base_intensity: f32,
    pub timer: f32,
    pub max_timer: f32,
    pub active: bool,
}

#[derive(Component)]
pub struct EnvironmentalMote {
    pub velocity: Vec3,
    pub timer: f32,
    pub max_timer: f32,
    pub active: bool,
}

#[derive(Resource, Default)]
pub struct DecalPool {
    pub entities: VecDeque<Entity>,
    pub free: Vec<Entity>,
}

#[derive(Component)]
pub struct ShockwaveRing {
    pub timer: f32,
    pub duration: f32,
    pub max_radius: f32,
    pub active: bool,
}

#[derive(Component)]
pub struct VfxParticle {
    pub velocity: Vec3,
    pub timer: f32,
    pub max_timer: f32,
    pub active: bool,
}

#[derive(Component)]
pub struct GrappleTetherBeam;

#[derive(Component)]
pub struct HitFlashState {
    pub timer: f32,
    pub saved: Vec<(Entity, Handle<StandardMaterial>)>,
}

#[derive(Resource, Default)]
pub struct VfxParticlePool {
    pub entities: VecDeque<Entity>,
    pub free: Vec<Entity>,
}

#[derive(Resource, Default)]
struct ShockwavePool {
    free: Vec<Entity>,
}

#[derive(Resource, Default)]
struct CombatLightPool {
    free: Vec<Entity>,
}

#[derive(Resource, Default)]
struct MotePool {
    free: Vec<Entity>,
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleFeedAccent {
    Cyan,
    Amber,
    Crimson,
    Gold,
    Emerald,
}

#[derive(Reflect, Clone, Debug)]
pub struct StyleFeedEntry {
    pub label: String,
    pub timer: f32,
    pub accent: StyleFeedAccent,
}

#[derive(Resource, Reflect, Default, Debug)]
#[reflect(Resource)]
pub struct HudFeedbackState {
    pub crosshair_bloom: f32,
    pub hit_marker_timer: f32,
    pub hit_marker_kill: bool,
    pub parry_flash_timer: f32,
    pub grapple_locked: bool,
    pub speed_lines_alpha: f32,
    pub nearby_lootbox: bool,
    pub nearby_shrine: bool,
    pub nearby_relic: bool,
    pub nearby_forge: bool,
    pub nearby_portal: bool,
    pub nearby_cursed_shrine: bool,
    pub lootbox_banner_timer: f32,
    pub lootbox_banner_text: String,
    pub glory_target_in_sight: bool,
    pub glory_callout_timer: f32,
    pub glory_splatter_timer: f32,
    pub pin_callout_timer: f32,
    pub pin_callout_text: String,
    pub chain_callout_timer: f32,
    pub chain_callout_tier: u8,
    pub style_feed: Vec<StyleFeedEntry>,
}

impl HudFeedbackState {
    pub fn push_style_event(&mut self, label: impl Into<String>, accent: StyleFeedAccent) {
        self.style_feed.insert(
            0,
            StyleFeedEntry {
                label: label.into(),
                timer: 2.5,
                accent,
            },
        );
        if self.style_feed.len() > 5 {
            self.style_feed.truncate(5);
        }
    }
}

pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<StyleFeedAccent>()
            .register_type::<StyleFeedEntry>()
            .register_type::<HudFeedbackState>()
            .init_resource::<VfxParticlePool>()
            .init_resource::<DecalPool>()
            .init_resource::<ShockwavePool>()
            .init_resource::<CombatLightPool>()
            .init_resource::<MotePool>()
            .init_resource::<HudFeedbackState>()
            .add_message::<SpawnShockwave>()
            .add_message::<SpawnSparks>()
            .add_message::<TriggerHitFlash>()
            .add_message::<SpawnDecal>()
            .add_message::<SpawnCombatLight>()
            .add_systems(
                Update,
                (
                    handle_spawn_shockwaves,
                    handle_spawn_sparks,
                    handle_trigger_hit_flash,
                    handle_spawn_decals,
                    handle_spawn_combat_lights,
                    update_shockwaves,
                    update_vfx_particles,
                    update_hit_flashes,
                    update_decals,
                    update_combat_lights,
                    update_grapple_tether,
                    tick_hud_feedback,
                )
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                PostUpdate,
                // A run reset in Update must flush its despawns before a mote uses the run ID.
                update_environmental_motes
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}

