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

fn handle_spawn_shockwaves(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    stats: Res<crate::state::RunStats>,
    mut pool: ResMut<ShockwavePool>,
    mut reader: MessageReader<SpawnShockwave>,
    mut existing_q: Query<(
        &mut ShockwaveRing,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
) {
    if reader.is_empty() {
        return;
    }
    let Some(assets) = assets else {
        reader.clear();
        return;
    };
    let mut active = existing_q.iter().filter(|(r, _, _, _)| r.active).count();
    for msg in reader.read() {
        if active >= MAX_SHOCKWAVES {
            continue;
        }
        active += 1;
        let mat = match msg.style {
            ShockwaveStyle::Normal => assets.shockwave_mat.clone(),
            ShockwaveStyle::Overdrive => assets.overdrive_shockwave_mat.clone(),
            ShockwaveStyle::Explosion => assets.explosion_shockwave_mat.clone(),
            ShockwaveStyle::Parry => assets.parry_shockwave_mat.clone(),
            ShockwaveStyle::Lootbox => assets.lootbox_shockwave_mat.clone(),
            ShockwaveStyle::BloodMist => assets.blood_mist_mat.clone(),
            ShockwaveStyle::VioletSiphon => assets.siphon_tether_mat.clone(),
            ShockwaveStyle::GoldRelic => assets.relic_gold_mat.clone(),
            ShockwaveStyle::VoltLightning => assets.volt_lightning_mat.clone(),
            ShockwaveStyle::BossPhase => assets.boss_shield_mat.clone(),
            ShockwaveStyle::Cryo => assets.cryo_shockwave_mat.clone(),
        };
        let mut spawn_origin = msg.origin;
        // Lift slightly above any flat floor/balcony/bridge surface to prevent coplanar Z-fighting
        spawn_origin.y += crate::arena::LAYER_RING_OVERLAY_Y + (active % 5) as f32 * 0.008;
        let dur = msg.duration.max(0.08);
        let tf_new = Transform::from_translation(spawn_origin).with_scale(Vec3::new(0.4, 0.3, 0.4));

        // Reuse pooled inactive shockwave entity if available (zero spawn/despawn churn!)
        let mut reused = false;
        while let Some(free_ent) = pool.free.pop() {
            if let Ok((mut ring, mut tf, mut mat_c, mut vis)) = existing_q.get_mut(free_ent) {
                ring.timer = dur;
                ring.duration = dur;
                ring.max_radius = msg.max_radius;
                ring.active = true;
                *tf = tf_new;
                mat_c.0 = mat.clone();
                *vis = Visibility::Visible;
                reused = true;
                break;
            }
        }
        if !reused {
            commands.spawn((
                Name::new("ShockwaveRing"),
                ArenaEntity {
                    run_id: stats.run_id,
                },
                ShockwaveRing {
                    timer: dur,
                    duration: dur,
                    max_radius: msg.max_radius,
                    active: true,
                },
                Mesh3d(assets.shockwave_mesh.clone()),
                MeshMaterial3d(mat),
                NotShadowCaster,
                tf_new,
                Visibility::Visible,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_spawn_sparks(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    settings: Res<UserSettings>,
    stats: Res<crate::state::RunStats>,
    mut pool: ResMut<VfxParticlePool>,
    mut reader: MessageReader<SpawnSparks>,
    mut decals: MessageWriter<SpawnDecal>,
    mut particle_q: Query<(
        &mut VfxParticle,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
) {
    if reader.is_empty() {
        return;
    }
    let Some(assets) = assets else {
        reader.clear();
        return;
    };
    let max_vfx = settings.effective_max_vfx_particles();
    let count_scale = settings.particle_density.scale();
    for msg in reader.read() {
        if msg.is_blood && msg.count >= 10 {
            decals.write(SpawnDecal {
                origin: msg.origin,
                radius: (0.65 + (msg.count as f32) * 0.045).clamp(0.75, 1.85),
                kind: DecalKind::Blood,
            });
        }
        let count = ((msg.count.min(20) as f32) * count_scale).ceil().max(1.0) as usize;
        for _ in 0..count {
            let rand_dir = Vec3::new(
                fastrand::f32() * 2.0 - 1.0,
                fastrand::f32() * 1.4 + 0.15,
                fastrand::f32() * 2.0 - 1.0,
            )
            .normalize_or_zero();
            let vel = (rand_dir * (9.0 + fastrand::f32() * 14.0)) + msg.dir_hint * 0.35;
            let lifetime = if msg.is_blood {
                0.28 + fastrand::f32() * 0.28
            } else {
                0.20 + fastrand::f32() * 0.22
            };
            let spark_mat = if msg.is_blood {
                assets.blood_spark_mat.clone()
            } else {
                assets.spark_mat.clone()
            };
            let tf_new =
                Transform::from_translation(msg.origin).looking_to(vel.normalize_or_zero(), Vec3::Y);

            // Try to recycle from free list first, or evict oldest active entity at cap (zero despawn!)
            let mut recycled_id: Option<Entity> = None;
            if pool.entities.len() >= max_vfx {
                while let Some(oldest) = pool.entities.pop_front() {
                    if let Ok((mut p, mut tf, mut mat_c, mut vis)) = particle_q.get_mut(oldest) {
                        p.velocity = vel;
                        p.timer = lifetime;
                        p.max_timer = lifetime;
                        p.active = true;
                        *tf = tf_new;
                        mat_c.0 = spark_mat.clone();
                        *vis = Visibility::Visible;
                        recycled_id = Some(oldest);
                        break;
                    }
                }
            } else {
                while let Some(free_ent) = pool.free.pop() {
                    if let Ok((mut p, mut tf, mut mat_c, mut vis)) = particle_q.get_mut(free_ent) {
                        p.velocity = vel;
                        p.timer = lifetime;
                        p.max_timer = lifetime;
                        p.active = true;
                        *tf = tf_new;
                        mat_c.0 = spark_mat.clone();
                        *vis = Visibility::Visible;
                        recycled_id = Some(free_ent);
                        break;
                    }
                }
            }

            let id = recycled_id.unwrap_or_else(|| {
                commands
                    .spawn((
                        Name::new(if msg.is_blood {
                            "VfxBloodDroplet"
                        } else {
                            "VfxSpark"
                        }),
                        ArenaEntity {
                            run_id: stats.run_id,
                        },
                        VfxParticle {
                            velocity: vel,
                            timer: lifetime,
                            max_timer: lifetime,
                            active: true,
                        },
                        Mesh3d(assets.spark_mesh.clone()),
                        MeshMaterial3d(spark_mat),
                        NotShadowCaster,
                        tf_new,
                        Visibility::Visible,
                    ))
                    .id()
            });
            pool.entities.push_back(id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_trigger_hit_flash(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    mut reader: MessageReader<TriggerHitFlash>,
    player_q: Query<&Position, With<Player>>,
    mut enemy_anim_q: Query<(&Position, &Rotation, &mut crate::anim::EnemyAnimController)>,
    children_q: Query<&Children>,
    mut mat_q: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut existing_q: Query<&mut HitFlashState>,
) {
    if reader.is_empty() {
        return;
    }
    let Some(assets) = assets else {
        reader.clear();
        return;
    };
    let p_pos = player_q.single().ok().map(|p| p.0);
    for msg in reader.read() {
        if let (Some(pp), Ok((epos, erot, mut ctrl))) = (p_pos, enemy_anim_q.get_mut(msg.entity)) {
            let incoming = (epos.0 - pp).normalize_or_zero();
            let enemy_fwd = erot.0 * Vec3::NEG_Z;
            ctrl.trigger_hit_reaction(incoming, enemy_fwd, 0.28);
        }
        if let Ok(mut flash) = existing_q.get_mut(msg.entity) {
            flash.timer = flash.timer.max(msg.duration);
            continue;
        }
        let mut saved = Vec::new();
        for desc in children_q.iter_descendants(msg.entity) {
            if let Ok(mut mat) = mat_q.get_mut(desc) {
                saved.push((desc, mat.0.clone()));
                mat.0 = assets.hit_flash_mat.clone();
            }
        }
        if !saved.is_empty()
            && let Ok(mut ecmd) = commands.get_entity(msg.entity) {
                ecmd.try_insert(HitFlashState {
                    timer: msg.duration,
                    saved,
                });
            }
    }
}

