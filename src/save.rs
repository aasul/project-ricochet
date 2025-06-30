use crate::state::{
    ChallengeId, CharacterId, GameState, GauntletModId, MAX_OVERCLOCK_TIER, MutatorKind, RunStats,
};
use bevy::{
    prelude::*,
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[cfg(all(target_os = "windows", feature = "public_slice"))]
const APP_DIR: &str = "project-ricochet-act1";
#[cfg(not(all(target_os = "windows", feature = "public_slice")))]
const APP_DIR: &str = "project-ricochet";

fn default_ambience_volume() -> f32 {
    0.55
}

fn default_music_volume() -> f32 {
    0.65
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraphicsQuality {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl GraphicsQuality {
    #[allow(dead_code)]
    pub fn shadow_map_size(self) -> usize {
        match self {
            Self::Low => 1024,
            Self::Medium => 1024,
            Self::High => 2048,
            Self::Ultra => 2048,
        }
    }

    pub fn bloom_intensity(self) -> f32 {
        match self {
            Self::Low => 0.08,
            Self::Medium => 0.14,
            Self::High => 0.17,
            Self::Ultra => 0.21,
        }
    }

    pub fn max_decals(self) -> usize {
        match self {
            Self::Low => 24,
            Self::Medium => 48,
            Self::High => 64,
            Self::Ultra => 96,
        }
    }

    pub fn max_ambient_motes(self) -> usize {
        match self {
            Self::Low => 0,
            Self::Medium => 28,
            Self::High => 44,
            Self::Ultra => 68,
        }
    }

    pub fn max_combat_lights(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 4,
            Self::High => 6,
            Self::Ultra => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Ultra => "ULTRA",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Low,
        }
    }

    pub fn distant_anim_throttle_m(self) -> f32 {
        match self {
            Self::Low => 28.0,
            Self::Medium => 38.0,
            Self::High => 48.0,
            Self::Ultra => 65.0,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_render_scale() -> u8 {
    100
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShadowQuality {
    Off,
    Low,
    Medium,
    #[default]
    High,
}

impl ShadowQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Low => "LOW (512)",
            Self::Medium => "MEDIUM (1024)",
            Self::High => "HIGH (2048)",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Off => Self::Low,
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Off,
        }
    }

    pub fn map_size(self) -> usize {
        match self {
            Self::Off | Self::Low => 512,
            Self::Medium => 1024,
            Self::High => 2048,
        }
    }

    pub fn cascade_config(self) -> (usize, f32, f32) {
        match self {
            Self::Off | Self::Low => (1, 14.0, 42.0),
            Self::Medium => (2, 16.0, 64.0),
            Self::High => (3, 18.0, 85.0),
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AntiAliasingMode {
    #[default]
    Off,
    Fxaa,
}

impl AntiAliasingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Fxaa => "FXAA",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Off => Self::Fxaa,
            Self::Fxaa => Self::Off,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticleDensity {
    Low,
    Medium,
    #[default]
    High,
}

impl ParticleDensity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW (35%)",
            Self::Medium => "MEDIUM (65%)",
            Self::High => "HIGH (100%)",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn scale(self) -> f32 {
        match self {
            Self::Low => 0.35,
            Self::Medium => 0.65,
            Self::High => 1.0,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LightingQuality {
    Low,
    Medium,
    #[default]
    High,
}

impl LightingQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn max_combat_lights(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 4,
            Self::High => 6,
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureQuality {
    Low,
    Medium,
    #[default]
    High,
}

impl TextureQuality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW (1x)",
            Self::Medium => "MEDIUM (4x)",
            Self::High => "HIGH (8x)",
        }
    }

    pub fn cycle_next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn anisotropy(self) -> u16 {
        match self {
            Self::Low => 1,
            Self::Medium => 4,
            Self::High => 8,
        }
    }
}

#[derive(Resource, Reflect, Serialize, Deserialize, Clone, Debug)]
#[reflect(Resource)]
pub struct UserSettings {
    pub mouse_sensitivity: f32,
    pub base_fov_deg: f32,
    pub master_volume: f32,
    pub sfx_volume: f32,
    #[serde(default = "default_ambience_volume")]
    pub ambience_volume: f32,
    #[serde(default = "default_music_volume")]
    pub music_volume: f32,
    pub borderless_fullscreen: bool,
    pub vsync: bool,
    #[serde(default)]
    pub graphics_quality: GraphicsQuality,
    #[serde(default)]
    pub shadow_quality: ShadowQuality,
    #[serde(default = "default_true")]
    pub bloom_enabled: bool,
    #[serde(default = "default_true")]
    pub atmospheric_fog: bool,
    #[serde(default)]
    pub anti_aliasing: AntiAliasingMode,
    #[serde(default)]
    pub particle_density: ParticleDensity,
    #[serde(default)]
    pub lighting_quality: LightingQuality,
    #[serde(default)]
    pub texture_quality: TextureQuality,
    #[serde(default = "default_render_scale")]
    pub render_scale_pct: u8,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.0022,
            base_fov_deg: 102.0,
            master_volume: 0.85,
            sfx_volume: 0.90,
            ambience_volume: 0.55,
            music_volume: 0.65,
            borderless_fullscreen: false,
            vsync: true,
            graphics_quality: GraphicsQuality::High,
            shadow_quality: ShadowQuality::High,
            bloom_enabled: true,
            atmospheric_fog: true,
            anti_aliasing: AntiAliasingMode::Off,
            particle_density: ParticleDensity::High,
            lighting_quality: LightingQuality::High,
            texture_quality: TextureQuality::High,
            render_scale_pct: 100,
        }
    }
}

impl UserSettings {
    pub fn apply_quality_preset(&mut self, preset: GraphicsQuality) {
        self.graphics_quality = preset;
        match preset {
            GraphicsQuality::Low => {
                self.shadow_quality = ShadowQuality::Low;
                self.bloom_enabled = false;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Off;
                self.particle_density = ParticleDensity::Low;
                self.lighting_quality = LightingQuality::Low;
                self.texture_quality = TextureQuality::Low;
            }
            GraphicsQuality::Medium => {
                self.shadow_quality = ShadowQuality::Medium;
                self.bloom_enabled = true;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Off;
                self.particle_density = ParticleDensity::Medium;
                self.lighting_quality = LightingQuality::Medium;
                self.texture_quality = TextureQuality::Medium;
            }
            GraphicsQuality::High => {
                self.shadow_quality = ShadowQuality::High;
                self.bloom_enabled = true;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Off;
                self.particle_density = ParticleDensity::High;
                self.lighting_quality = LightingQuality::High;
                self.texture_quality = TextureQuality::High;
            }
            GraphicsQuality::Ultra => {
                self.shadow_quality = ShadowQuality::High;
                self.bloom_enabled = true;
                self.atmospheric_fog = true;
                self.anti_aliasing = AntiAliasingMode::Fxaa;
                self.particle_density = ParticleDensity::High;
                self.lighting_quality = LightingQuality::High;
                self.texture_quality = TextureQuality::High;
            }
        }
    }

    pub fn effective_max_decals(&self) -> usize {
        ((self.graphics_quality.max_decals() as f32) * self.particle_density.scale()).round()
            as usize
    }

    pub fn effective_max_ambient_motes(&self) -> usize {
        ((self.graphics_quality.max_ambient_motes() as f32) * self.particle_density.scale()).round()
            as usize
    }

    pub fn effective_max_combat_lights(&self) -> usize {
        self.graphics_quality
            .max_combat_lights()
            .min(self.lighting_quality.max_combat_lights())
            .max(1)
    }

    pub fn effective_max_vfx_particles(&self) -> usize {
        ((crate::vfx::MAX_VFX_PARTICLES as f32) * self.particle_density.scale())
            .round()
            .max(32.0) as usize
    }

    pub fn cycle_render_scale(&mut self) {
        self.render_scale_pct = match self.render_scale_pct {
            100 => 85,
            85 => 75,
            75 => 67,
            67 => 50,
            _ => 100,
        };
    }

    pub fn clamp_valid(&mut self) {
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(0.0005, 0.0080);
        self.base_fov_deg = self.base_fov_deg.clamp(85.0, 120.0);
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.sfx_volume = self.sfx_volume.clamp(0.0, 1.0);
        self.ambience_volume = self.ambience_volume.clamp(0.0, 1.0);
        self.music_volume = self.music_volume.clamp(0.0, 1.0);
        if !matches!(self.render_scale_pct, 50 | 67 | 75 | 85 | 100) {
            self.render_scale_pct = 100;
        }
    }

    pub fn effective_sfx_volume(&self) -> f32 {
        (self.master_volume * self.sfx_volume).clamp(0.0, 1.0)
    }

    pub fn effective_ambience_volume(&self) -> f32 {
        (self.master_volume * self.ambience_volume * 0.22).clamp(0.0, 0.35)
    }

    pub fn effective_music_volume(&self) -> f32 {
        (self.master_volume * self.music_volume * 0.72).clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// 14 PERMANENT ARMORY META-UPGRADES (12–18h PROGRESSION CURVE)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetaUpgradeId {
    MaxHp = 0,
    StartingReroll = 1,
    CoreGain = 2,
    GloryWindow = 3,
    StartingBanishes = 4,
    ExtraDraftSlot = 5,
    ForgeDiscount = 6,
    EliteCoreBounty = 7,
    ComboDecaySlow = 8,
    SecondWind = 9,
    HazardMastery = 10,
    OverdriveEfficiency = 11,
    RelicAttunement = 12,
    PinEscapeBoost = 13,
}

