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

fn update_hit_flashes(
    time: Res<Time>,
    mut commands: Commands,
    mut flash_q: Query<(Entity, &mut HitFlashState)>,
    mut mat_q: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let dt = time.delta_secs();
    for (entity, mut flash) in &mut flash_q {
        flash.timer -= dt;
        if flash.timer <= 0.0 {
            for (mesh_ent, orig) in flash.saved.drain(..) {
                if let Ok(mut mat) = mat_q.get_mut(mesh_ent) {
                    mat.0 = orig;
                }
            }
            if let Ok(mut ecmd) = commands.get_entity(entity) {
                ecmd.remove::<HitFlashState>();
            }
        }
    }
}

fn update_shockwaves(
    time: Res<Time>,
    mut pool: ResMut<ShockwavePool>,
    mut q: Query<(Entity, &mut ShockwaveRing, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    for (entity, mut ring, mut tf, mut vis) in &mut q {
        if !ring.active {
            continue;
        }
        ring.timer -= dt;
        if ring.timer <= 0.0 {
            ring.active = false;
            *vis = Visibility::Hidden;
            pool.free.push(entity);
            continue;
        }
        let u = 1.0 - (ring.timer / ring.duration);
        let ease = 1.0 - (1.0 - u) * (1.0 - u);
        let radius = 0.4 + ease * ring.max_radius;
        let height = (1.0 - u).max(0.05) * 0.45;
        tf.scale = Vec3::new(radius, height, radius);
    }
}

fn update_vfx_particles(
    time: Res<Time>,
    mut pool: ResMut<VfxParticlePool>,
    mut q: Query<(Entity, &mut VfxParticle, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    let mut expired_any = false;
    for (entity, mut p, mut tf, mut vis) in &mut q {
        if !p.active {
            continue;
        }
        p.timer -= dt;
        if p.timer <= 0.0 {
            p.active = false;
            *vis = Visibility::Hidden;
            pool.free.push(entity);
            expired_any = true;
            continue;
        }
        p.velocity.y -= 24.0 * dt;
        tf.translation += p.velocity * dt;
        let s = (p.timer / p.max_timer).clamp(0.15, 1.0);
        tf.scale = Vec3::splat(s);
    }
    if expired_any {
        pool.entities
            .retain(|e| q.get(*e).is_ok_and(|(_, p, _, _)| p.active));
    }
}

fn update_grapple_tether(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    stats: Res<crate::state::RunStats>,
    player_q: Query<&Player>,
    cam_q: Query<&GlobalTransform, With<PlayerCamera>>,
    mut beam_q: Query<(Entity, &mut Transform, &mut Visibility), With<GrappleTetherBeam>>,
) {
    let Ok(player) = player_q.single() else {
        return;
    };
    let Ok(cam_tf) = cam_q.single() else {
        return;
    };

    if !player.grapple_active {
        for (_, _, mut vis) in &mut beam_q {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
        return;
    }

    let start = cam_tf.translation()
        + cam_tf.left().as_vec3() * 0.34
        + cam_tf.down().as_vec3() * 0.22
        + cam_tf.forward().as_vec3() * 0.55;
    let end = player.grapple_anchor_pos;
    let diff = end - start;
    let len = diff.length().max(0.1);
    let mid = (start + end) * 0.5;
    let rot = Quat::from_rotation_arc(Vec3::Y, diff / len);

    if let Ok((_, mut tf, mut vis)) = beam_q.single_mut() {
        tf.translation = mid;
        tf.rotation = rot;
        tf.scale = Vec3::new(1.0, len, 1.0);
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    } else if let Some(assets) = assets {
        commands.spawn((
            Name::new("GrappleTetherBeam"),
            ArenaEntity {
                run_id: stats.run_id,
            },
            GrappleTetherBeam,
            Mesh3d(assets.tether_mesh.clone()),
            MeshMaterial3d(assets.tether_mat.clone()),
            NotShadowCaster,
            Transform::from_translation(mid)
                .with_rotation(rot)
                .with_scale(Vec3::new(1.0, len, 1.0)),
        ));
    }
}

fn tick_hud_feedback(
    time: Res<Time>,
    mut feedback: ResMut<HudFeedbackState>,
    player_q: Query<(&Player, &avian3d::prelude::LinearVelocity)>,
) {
    let dt = time.delta_secs();
    feedback.crosshair_bloom = (feedback.crosshair_bloom - dt * 5.0).max(0.0);
    feedback.hit_marker_timer = (feedback.hit_marker_timer - dt).max(0.0);
    feedback.parry_flash_timer = (feedback.parry_flash_timer - dt).max(0.0);
    feedback.lootbox_banner_timer = (feedback.lootbox_banner_timer - dt).max(0.0);
    feedback.glory_callout_timer = (feedback.glory_callout_timer - dt).max(0.0);
    feedback.glory_splatter_timer = (feedback.glory_splatter_timer - dt).max(0.0);
    feedback.pin_callout_timer = (feedback.pin_callout_timer - dt).max(0.0);
    feedback.chain_callout_timer = (feedback.chain_callout_timer - dt).max(0.0);
    for entry in &mut feedback.style_feed {
        entry.timer -= dt;
    }
    feedback.style_feed.retain(|e| e.timer > 0.0);

    let target_speed_lines = if let Ok((player, vel)) = player_q.single() {
        if player.is_dashing() || player.grapple_active || player.slam_active {
            0.85
        } else {
            ((vel.0.length() - 20.0) / 18.0).clamp(0.0, 0.55)
        }
    } else {
        0.0
    };
    feedback.speed_lines_alpha +=
        (target_speed_lines - feedback.speed_lines_alpha) * (dt * 12.0).min(1.0);
}

#[allow(clippy::too_many_arguments)]
fn handle_spawn_decals(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    settings: Res<UserSettings>,
    stats: Res<crate::state::RunStats>,
    layout: Res<ArenaLayout>,
    spatial_query: SpatialQuery,
    mut pool: ResMut<DecalPool>,
    mut reader: MessageReader<SpawnDecal>,
    mut decal_q: Query<(
        &mut EnvironmentalDecal,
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
    let max_decals = settings.effective_max_decals();
    let filter = SpatialQueryFilter::from_mask(GameLayer::Arena);

    for msg in reader.read() {
        if max_decals == 0 {
            continue;
        }

        // Raycast downward against authored Arena colliders so decals rest flush on balconies,
        // pits, bridges, and ramps without floating or Z-fighting.
        let probe_start = msg.origin + Vec3::Y * 1.1;
        let (pos, normal) = if let Some(hit) =
            spatial_query.cast_ray(probe_start, Dir3::NEG_Y, 4.5, true, &filter)
        {
            (
                probe_start - Vec3::Y * hit.distance + hit.normal * 0.024,
                hit.normal.normalize_or_zero(),
            )
        } else {
            let gy = layout.ground_y_at(msg.origin.x, msg.origin.z);
            (Vec3::new(msg.origin.x, gy + 0.024, msg.origin.z), Vec3::Y)
        };
        let stagger_y = (pool.entities.len() % 7) as f32 * 0.0025;
        let align_rot = Quat::from_rotation_arc(Vec3::Y, normal)
            * Quat::from_rotation_y(fastrand::f32() * std::f32::consts::TAU);
        let mat = match msg.kind {
            DecalKind::Blood => assets.blood_decal_mat.clone(),
            DecalKind::Scorch => assets.scorch_decal_mat.clone(),
        };
        let sx = msg.radius * (0.82 + fastrand::f32() * 0.38);
        let sz = msg.radius * (0.82 + fastrand::f32() * 0.38);
        let tf_new = Transform::from_translation(pos + normal * stagger_y)
            .with_rotation(align_rot)
            .with_scale(Vec3::new(sx, 1.0, sz));

        // Reuse pooled decal entity in-place (or recycle oldest active decal at cap)
        let mut recycled_id: Option<Entity> = None;
        if pool.entities.len() >= max_decals {
            while let Some(oldest) = pool.entities.pop_front() {
                if let Ok((mut dec, mut tf, mut mat_c, mut vis)) = decal_q.get_mut(oldest) {
                    dec.timer = 24.0;
                    dec.active = true;
                    *tf = tf_new;
                    mat_c.0 = mat.clone();
                    *vis = Visibility::Visible;
                    recycled_id = Some(oldest);
                    break;
                }
            }
        } else {
            while let Some(free_ent) = pool.free.pop() {
                if let Ok((mut dec, mut tf, mut mat_c, mut vis)) = decal_q.get_mut(free_ent) {
                    dec.timer = 24.0;
                    dec.active = true;
                    *tf = tf_new;
                    mat_c.0 = mat.clone();
                    *vis = Visibility::Visible;
                    recycled_id = Some(free_ent);
                    break;
                }
            }
        }

        let id = recycled_id.unwrap_or_else(|| {
            commands
                .spawn((
                    Name::new("EnvironmentalDecal"),
                    ArenaEntity {
                        run_id: stats.run_id,
                    },
                    EnvironmentalDecal {
                        timer: 24.0,
                        active: true,
                    },
                    Mesh3d(assets.decal_quad_mesh.clone()),
                    MeshMaterial3d(mat),
                    NotShadowCaster,
                    tf_new,
                    Visibility::Visible,
                ))
                .id()
        });
        pool.entities.push_back(id);
    }
}

fn update_decals(
    time: Res<Time>,
    mut pool: ResMut<DecalPool>,
    mut q: Query<(Entity, &mut EnvironmentalDecal, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    let mut expired = false;
    for (entity, mut decal, mut tf, mut vis) in &mut q {
        if !decal.active {
            continue;
        }
        decal.timer -= dt;
        if decal.timer <= 0.0 {
            decal.active = false;
            *vis = Visibility::Hidden;
            pool.free.push(entity);
            expired = true;
            continue;
        }
        if decal.timer < 2.0 {
            let fade = (decal.timer / 2.0).clamp(0.05, 1.0);
            tf.scale.x *= 1.0 - (1.0 - fade) * dt * 0.8;
            tf.scale.z *= 1.0 - (1.0 - fade) * dt * 0.8;
        }
    }
    if expired {
        pool.entities
            .retain(|e| q.get(*e).is_ok_and(|(_, d, _, _)| d.active));
    }
}

fn handle_spawn_combat_lights(
    mut commands: Commands,
    settings: Res<UserSettings>,
    stats: Res<crate::state::RunStats>,
    mut pool: ResMut<CombatLightPool>,
    mut reader: MessageReader<SpawnCombatLight>,
    mut existing_q: Query<(
        &mut TransientCombatLight,
        &mut PointLight,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    if reader.is_empty() {
        return;
    }
    let max_lights = settings.effective_max_combat_lights();
    let mut active = existing_q.iter().filter(|(c, _, _, _)| c.active).count();
    for msg in reader.read() {
        if active >= max_lights {
            continue;
        }
        active += 1;
        let dur = msg.duration.max(0.05);
        let mut reused = false;
        while let Some(free_ent) = pool.free.pop() {
            if let Ok((mut cl, mut pl, mut tf, mut vis)) = existing_q.get_mut(free_ent) {
                cl.base_intensity = msg.intensity;
                cl.timer = dur;
                cl.max_timer = dur;
                cl.active = true;
                pl.color = msg.color;
                pl.intensity = msg.intensity;
                pl.range = msg.range;
                tf.translation = msg.origin;
                *vis = Visibility::Visible;
                reused = true;
                break;
            }
        }
        if !reused {
            commands.spawn((
                Name::new("CombatImpactLight"),
                ArenaEntity {
                    run_id: stats.run_id,
                },
                TransientCombatLight {
                    base_intensity: msg.intensity,
                    timer: dur,
                    max_timer: dur,
                    active: true,
                },
                PointLight {
                    color: msg.color,
                    intensity: msg.intensity,
                    range: msg.range,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(msg.origin),
                Visibility::Visible,
            ));
        }
    }
}

fn update_combat_lights(
    time: Res<Time>,
    mut pool: ResMut<CombatLightPool>,
    mut q: Query<(
        Entity,
        &mut TransientCombatLight,
        &mut PointLight,
        &mut Visibility,
    )>,
) {
    let dt = time.delta_secs();
    for (entity, mut cl, mut light, mut vis) in &mut q {
        if !cl.active {
            continue;
        }
        cl.timer -= dt;
        if cl.timer <= 0.0 {
            cl.active = false;
            light.intensity = 0.0;
            *vis = Visibility::Hidden;
            pool.free.push(entity);
            continue;
        }
        let u = (cl.timer / cl.max_timer).clamp(0.0, 1.0);
        light.intensity = cl.base_intensity * u * u;
    }
}

/// Distance-culled ambient industrial sparks, cryo frost motes, and reactor plasma embers
/// orbiting near the player within a strict quality-based recycled entity pool.
#[allow(clippy::too_many_arguments)]
fn update_environmental_motes(
    time: Res<Time>,
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    settings: Res<UserSettings>,
    stats: Res<crate::state::RunStats>,
    layout: Res<ArenaLayout>,
    mut pool: ResMut<MotePool>,
    player_q: Query<&Position, With<Player>>,
    mut mote_q: Query<(
        Entity,
        &mut EnvironmentalMote,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
    mut spawn_accum: Local<f32>,
) {
    let dt = time.delta_secs();
    let mut count = 0usize;
    for (entity, mut mote, mut tf, _, mut vis) in &mut mote_q {
        if !mote.active {
            continue;
        }
        mote.timer -= dt;
        if mote.timer <= 0.0 {
            mote.active = false;
            *vis = Visibility::Hidden;
            pool.free.push(entity);
            continue;
        }
        count += 1;
        tf.translation += mote.velocity * dt;
        let life = (mote.timer / mote.max_timer).clamp(0.0, 1.0);
        let pulse = (life * std::f32::consts::PI).sin().max(0.1);
        tf.scale = Vec3::splat(pulse * 0.95);
    }

    let max_motes = settings.effective_max_ambient_motes();
    if max_motes == 0 || count >= max_motes {
        return;
    }
    let Some(assets) = assets else {
        return;
    };
    let Ok(ppos) = player_q.single() else {
        return;
    };

    *spawn_accum += dt;
    let spawn_interval = 0.09;
    while *spawn_accum >= spawn_interval && count < max_motes {
        *spawn_accum -= spawn_interval;
        count += 1;
        let angle = fastrand::f32() * std::f32::consts::TAU;
        let dist = 4.0 + fastrand::f32() * 30.0;
        let x = ppos.0.x + angle.cos() * dist;
        let z = ppos.0.z + angle.sin() * dist;
        let base_y = layout.ground_y_at(x, z);
        let (y, vel, mat, dur) = match layout.act {
            BiomeAct::Act1Foundry => (
                base_y + 0.5 + fastrand::f32() * 6.0,
                Vec3::new(
                    (fastrand::f32() - 0.5) * 1.4,
                    1.6 + fastrand::f32() * 2.2,
                    (fastrand::f32() - 0.5) * 1.4,
                ),
                assets.steam_mote_mat.clone(),
                2.2 + fastrand::f32() * 1.8,
            ),
            BiomeAct::Act2CryoVault => (
                base_y + 2.0 + fastrand::f32() * 8.0,
                Vec3::new(
                    (fastrand::f32() - 0.5) * 1.8,
                    -0.7 - fastrand::f32() * 0.9,
                    (fastrand::f32() - 0.5) * 1.8,
                ),
                assets.cryo_mote_mat.clone(),
                2.6 + fastrand::f32() * 2.0,
            ),
            BiomeAct::Act3ReactorCore => (
                base_y + 0.4 + fastrand::f32() * 7.5,
                Vec3::new(
                    (fastrand::f32() - 0.5) * 1.6,
                    1.9 + fastrand::f32() * 2.6,
                    (fastrand::f32() - 0.5) * 1.6,
                ),
                assets.reactor_mote_mat.clone(),
                2.0 + fastrand::f32() * 1.6,
            ),
        };
        let tf_new = Transform::from_xyz(x, y, z).with_scale(Vec3::splat(0.2));
        let mut reused = false;
        while let Some(free_ent) = pool.free.pop() {
            if let Ok((_, mut mote, mut tf, mut mat_c, mut vis)) = mote_q.get_mut(free_ent) {
                mote.velocity = vel;
                mote.timer = dur;
                mote.max_timer = dur;
                mote.active = true;
                *tf = tf_new;
                mat_c.0 = mat.clone();
                *vis = Visibility::Visible;
                reused = true;
                break;
            }
        }
        if !reused {
            commands.spawn((
                Name::new("EnvMote"),
                ArenaEntity {
                    run_id: stats.run_id,
                },
                EnvironmentalMote {
                    velocity: vel,
                    timer: dur,
                    max_timer: dur,
                    active: true,
                },
                Mesh3d(assets.ambient_mote_mesh.clone()),
                MeshMaterial3d(mat),
                NotShadowCaster,
                tf_new,
                Visibility::Visible,
            ));
        }
    }
}
