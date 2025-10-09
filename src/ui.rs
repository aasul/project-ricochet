use crate::{
    arena::{ActiveWaveEvent, ArenaLayout, MapSeed},
    audio::{MusicController, PlaySfx, SfxKind},
    combat::{ActivePinStruggle, CombatState, OVERDRIVE_KILLS_REQUIRED, PinPhase},
    enemies::{BossHealth, Enemy, EnemyKind, MortarShell, SpawnTelegraph, WaveDirector},
    player::{Player, PlayerCamera, PlayerHealth},
    quests::{ForgePurchaseAction, QuestTracker},
    save::{CodexCategory, CodexMilestoneId, MetaUpgradeId, PlayerRecords, UserSettings},
    showcase::ShowcaseState,
    state::{
        ChallengeId, CharacterId, Difficulty, GameState, GauntletModId, MAX_OVERCLOCK_TIER,
        MutatorKind, RunMutators, RunStats, SelectedChallenge, SelectedCharacter,
        SelectedDifficulty, SelectedGauntletMod, SelectedOverclock, StartRunRequest, StyleRank,
    },
    ui_assets::UiTextures,
    upgrades::{
        ActiveUpgrades, BanishUpgradeMessage, PendingUpgradeDraft, RerollDraftMessage,
        SelectUpgradeMessage, UpgradeRarity,
    },
    vfx::{HudFeedbackState, StyleFeedAccent},
};
use bevy::{
    app::AppExit,
    ecs::system::{EntityCommands, SystemParam},
    picking::{
        PickingSystems,
        events::{
            PointerClick, PointerDrag, PointerOut, PointerOver, PointerPress, PointerRelease,
        },
        pointer::PointerButton,
    },
    prelude::*,
    ui::{RelativeCursorPosition, UiStack, UiSystems},
    ui_widgets::{ScrollArea, ScrollIntoView},
};

// =============================================================================
// STRICT COLOR DISCIPLINE — MATTE OBSIDIAN, BONE WHITE, MOLTEN AMBER, SEMANTIC
// =============================================================================
const TEXT_PRIMARY: Color = Color::srgb(0.957, 0.957, 0.941); // #F4F4F0 Bone White
const TEXT_MUTED: Color = Color::srgb(0.541, 0.565, 0.604); // #8A909A Warm Gray

const OBSIDIAN: Color = Color::srgb(0.035, 0.039, 0.051);
const BG_OBSIDIAN_LIGHT: Color = Color::srgba(0.035, 0.039, 0.051, 0.78); // #090A0D @ 78%
const BG_OBSIDIAN: Color = Color::srgba(0.035, 0.039, 0.051, 0.86); // #090A0D @ 86%
const BG_OBSIDIAN_DEEP: Color = Color::srgba(0.035, 0.039, 0.051, 0.92); // #090A0D @ 92%
const BG_OVERLAY: Color = Color::srgba(0.020, 0.024, 0.031, 0.84); // Scrim behind modals

const BG_SURFACE_ACTIVE: Color = Color::srgba(0.125, 0.082, 0.050, 0.92);
const BG_SURFACE_DANGER: Color = Color::srgba(0.145, 0.045, 0.042, 0.90);
const BG_HOVER: Color = Color::srgba(0.135, 0.094, 0.062, 0.94);
const BG_PRESS: Color = Color::srgba(0.215, 0.122, 0.054, 0.98);
const TRACK_BG: Color = Color::srgba(0.110, 0.120, 0.148, 0.78);
const LINE_HAIR: Color = Color::srgba(0.957, 0.957, 0.941, 0.10);

// Single Brand Accent
const ACCENT_AMBER: Color = Color::srgb(1.0, 0.478, 0.094); // #FF7A18 Molten Amber
const ACCENT_AMBER_DIM: Color = Color::srgba(1.0, 0.478, 0.094, 0.48);

// Semantic Accents Only
const ACCENT_CRIMSON: Color = Color::srgb(1.0, 0.200, 0.165); // #FF332A Danger / Executions
const ACCENT_GOLD: Color = Color::srgb(1.0, 0.824, 0.298); // #FFD24C Relics / S-Rank / Cores

// =============================================================================
// EXPLICIT UI LAYER HIERARCHY (ZERO UNLAYERED ABSOLUTE OVERLAYS)
// =============================================================================
const Z_VIGNETTE: i32 = 1; // Damage / speed / glory screen-edge vignettes
const Z_HUD: i32 = 10; // Vitals, run status, style, boss bar, XP, contract
const Z_CROSSHAIR: i32 = 20; // Reticle, hitmarker, grapple lock, threat bars, prompts
const Z_CALLOUT: i32 = 30; // Center-top unified callout slot + pin struggle
const Z_MODAL: i32 = 50; // Main Menu, Pause, Level-Up, Forge, Game Over, Victory
const Z_SUBMODAL: i32 = 55; // Settings / Controls modal over Pause
const Z_TOAST: i32 = 60; // Now Playing toast

const MAX_DASH_BARS: usize = 5;
const MAX_THREAT_CUES: usize = 6;
const THREAT_RADIUS: f32 = 80.0;
const THREAT_SIZE: f32 = 18.0;
const HUD_SHADOW: TextShadow = TextShadow {
    offset: Vec2::new(1.5, 1.5),
    color: Color::srgba(0.0, 0.0, 0.0, 0.85),
};

// =============================================================================
// TYPOGRAPHY SYSTEM (STRICT MINIMUM >= 13px)
// =============================================================================
#[derive(Resource, Clone)]
struct UiFonts {
    display: Handle<Font>,
    heading: Handle<Font>,
    body: Handle<Font>,
}

impl UiFonts {
    #[inline]
    fn display(&self, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.display.clone()),
            font_size: FontSize::Px(size.max(13.0)),
            ..default()
        }
    }

    #[inline]
    fn heading(&self, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.heading.clone()),
            font_size: FontSize::Px(size.max(13.0)),
            ..default()
        }
    }

    #[inline]
    fn body(&self, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.body.clone()),
            font_size: FontSize::Px(size.max(13.0)),
            ..default()
        }
    }
}

impl FromWorld for UiFonts {
    fn from_world(world: &mut World) -> Self {
        let asset_server = world.resource::<AssetServer>();
        Self {
            display: asset_server.load("fonts/display_extrabold.ttf"),
            heading: asset_server.load("fonts/heading_bold.ttf"),
            body: asset_server.load("fonts/body_medium.ttf"),
        }
    }
}

// =============================================================================
// NAVIGATION & PANEL STATE
// =============================================================================
#[derive(Resource, Default, PartialEq, Eq, Clone, Copy, Debug)]
enum MenuSubpanel {
    #[default]
    None,
    Loadout,
    OverclockMods,
    CodexStats,
    Settings,
    Controls,
}

#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
struct MenuTabState {
    loadout_armory: bool,
    overclock_challenges: bool,
    codex_stats_view: bool,
    settings_controls_view: bool,
}

#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
struct CodexViewState {
    filter: Option<CodexCategory>,
    page: usize,
}

impl CodexViewState {
    const PER_PAGE: usize = 8;

    fn milestones(self) -> impl Iterator<Item = CodexMilestoneId> {
        CodexMilestoneId::ALL
            .iter()
            .copied()
            .filter(move |m| self.filter.is_none_or(|category| m.category() == category))
    }

    fn pagination(self) -> (usize, usize) {
        let pages = self.milestones().count().div_ceil(Self::PER_PAGE).max(1);
        (self.page.min(pages - 1), pages)
    }
}

// =============================================================================
// UI MARKER COMPONENTS
// =============================================================================
#[derive(Component)]
struct ForgeUiRoot;

#[derive(Component)]
enum ForgeText {
    Discount,
    Scrap,
    Category(ForgePurchaseAction),
}

#[derive(Component)]
struct LoadingUiRoot;

#[derive(Component)]
struct MainMenuRoot;

#[derive(Component)]
struct MenuNavItem(MenuSubpanel);

#[derive(Component)]
struct MenuDeploySummaryText;

#[derive(Component)]
struct MenuCoresText;

#[derive(Component)]
struct PauseUiRoot;

#[derive(Component)]
struct LevelUpUiRoot;

#[derive(Component)]
struct SummaryUiRoot;

#[derive(Component)]
struct SubpanelOverlayRoot;

#[derive(Component)]
struct DrawerBody(MenuSubpanel);

#[derive(Component)]
struct CodexMilestoneGrid;

#[derive(Component)]
struct CodexPageText;

#[derive(Component)]
enum DrawerSelectionText {
    RigStats,
    RigRecord,
    GauntletMod,
    Difficulty,
    OverclockTier,
    OverclockDescription,
    HeatSummary,
}

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct HudTrailerHide;

#[derive(Component)]
enum HudVignette {
    Tension,
    Speed,
    Glory,
}

#[derive(Component)]
struct HudDamageArc;

#[derive(Component)]
enum ReticleMeter {
    Dash(usize),
    Ability,
}

#[derive(Component)]
struct HudCrosshairTick {
    base_offset: Vec2,
    dir: Vec2,
}

#[derive(Component)]
struct HudHitMarkerTick;

#[derive(Component)]
struct HudHitMarkerGroup;

#[derive(Component)]
struct HudParryFlash;

#[derive(Component)]
struct HudGrappleBracket;

#[derive(Component)]
struct HudInteractPill;

#[derive(Component)]
struct HudInteractText;

#[derive(Component)]
struct HudAltInteract;

#[derive(Component)]
struct HudCalloutPrimary;

#[derive(Component)]
struct HudCalloutSub;

#[derive(Component)]
struct HudChainTrack;

#[derive(Component)]
struct HudChainBarFill;

#[derive(Component)]
struct HudPinStruggleRoot;

#[derive(Component)]
struct HudPinStruggleTitle;

#[derive(Component)]
struct HudPinStrugglePercent;

#[derive(Component)]
struct HudPinStruggleFill;

#[derive(Component)]
struct HudHealthBarFill;

#[derive(Component)]
struct HudPlayerGhost;

#[derive(Component)]
struct HudHealthText;

#[derive(Component)]
struct HudHealthMaxText;

#[derive(Component)]
struct HudDashSlot(usize);

#[derive(Component)]
struct HudDashBarFill(usize);

#[derive(Component)]
struct HudOverdriveFill;

#[derive(Component)]
struct HudOverdriveText;

#[derive(Component)]
struct HudAbilityText;

#[derive(Component)]
struct HudAbilityFill;

#[derive(Component)]
struct HudBossBarRoot;

#[derive(Component)]
struct HudBossName;

#[derive(Component)]
struct HudBossPhaseText;

#[derive(Component)]
struct HudBossHpFill;

#[derive(Component)]
struct HudBossGhost;

#[derive(Component)]
struct HudBossStaggerFill;

#[derive(Component)]
struct HudBossStatusText;

#[derive(Component)]
struct HudBossGloryKeys;

#[derive(Component)]
struct HudMapSeedText;

#[derive(Component)]
struct HudStyleFeedLine(usize);

#[derive(Component)]
struct HudThreatChevron(usize);

#[derive(Component)]
struct NowPlayingToastRoot;

#[derive(Component)]
struct NowPlayingText;

#[derive(Component)]
struct HudWaveText;

#[derive(Component)]
struct HudEnemiesText;

#[derive(Component)]
struct HudDiffTag;

#[derive(Component)]
struct HudScrapText;

#[derive(Component)]
struct HudTimerText;

#[derive(Component)]
struct HudScoreText;

#[derive(Component)]
struct HudXpFill;

#[derive(Component)]
struct HudLevelText;

#[derive(Component)]
struct HudUpgradesStripText;

#[derive(Component)]
struct HudStyleBadge;

#[derive(Component)]
struct HudStyleTitle;

#[derive(Component)]
struct HudStyleMult;

#[derive(Component)]
struct HudStyleBarFill;

#[derive(Component)]
struct HudStyleAccentBar;

#[derive(Component)]
struct HudQuestTitle;

#[derive(Component)]
struct HudQuestObjective;

#[derive(Component)]
struct HudQuestCounter;

#[derive(Component)]
struct HudQuestBarFill;

// Settings UI dynamic indicators
#[derive(Component)]
struct SettingValueText(SettingField);

#[derive(Component)]
struct SettingSliderFill(SettingField);

#[derive(Component)]
struct SettingSliderTrack(SettingField);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SettingField {
    Sensitivity,
    Fov,
    MasterVol,
    MusicVol,
    SfxVol,
    AmbienceVol,
    WindowMode,
    Vsync,
    GraphicsQuality,
    ShadowQuality,
    BloomEnabled,
    AtmosphericFog,
    AntiAliasing,
    ParticleDensity,
    LightingQuality,
    TextureQuality,
    RenderScale,
}

#[derive(Component, Clone, Copy)]
enum UiAction {
    Play,
    Resume,
    Restart,
    ContinueEndless,
    ToggleNavPanel(MenuSubpanel),
    OpenSettings,
    OpenControls,
    CloseSubpanel,
    SetLoadoutArmory(bool),
    SetOverclockChallenges(bool),
    SetCodexStatsView(bool),
    SetSettingsControlsView(bool),
    CloseForge,
    ForgePurchase(ForgePurchaseAction),
    MainMenu,
    Quit,
    SelectDifficulty(Difficulty),
    SelectCharacter(CharacterId),
    SelectGauntletMod(GauntletModId),
    AdjustOverclock(i8),
    StartChallenge(ChallengeId),
    SetCodexFilter(Option<CodexCategory>),
    CodexPage(i8),
    ToggleMutator(MutatorKind),
    UnlockCharacter(CharacterId),
    BuyMetaUpgrade(MetaUpgradeId),
    PickUpgrade(usize),
    RerollDraft,
    BanishUpgrade(usize),
    AdjustSetting(SettingField, i8),
    ToggleSetting(SettingField),
}

#[derive(Component, Clone, Copy, PartialEq)]
#[require(UiHoverMotion)]
struct UiButtonColors {
    rest_bg: Color,
    hover_bg: Color,
    press_bg: Color,
    rest_border: BorderColor,
    hover_border: BorderColor,
}

impl UiButtonColors {
    fn new(rest_bg: Color, rest_border: BorderColor) -> Self {
        Self {
            rest_bg,
            hover_bg: BG_HOVER,
            press_bg: BG_PRESS,
            rest_border,
            hover_border: rest_border,
        }
    }

    fn row(active: bool) -> Self {
        Self::new(
            if active {
                BG_SURFACE_ACTIVE
            } else {
                Color::NONE
            },
            BorderColor::all(LINE_HAIR),
        )
    }

    fn primary(accent: Color) -> Self {
        let gold = accent == ACCENT_GOLD;
        Self {
            rest_bg: accent,
            hover_bg: if gold {
                Color::srgb(1.0, 0.91, 0.55)
            } else {
                Color::srgb(1.0, 0.62, 0.24)
            },
            press_bg: if gold {
                Color::srgb(0.87, 0.68, 0.20)
            } else {
                Color::srgb(0.90, 0.38, 0.06)
            },
            rest_border: BorderColor::all(Color::NONE),
            hover_border: BorderColor::all(Color::NONE),
        }
    }

    fn components(self) -> (Self, BackgroundColor, BorderColor) {
        (self, BackgroundColor(self.rest_bg), self.rest_border)
    }
}

#[derive(Component, Default)]
struct UiHoverMotion {
    hovered: bool,
    pressed: bool,
    t: f32,
    slide_px: f32,
}

#[derive(Resource, Default)]
struct UiMenuFocus {
    root: Option<Entity>,
    index: usize,
    entity: Option<Entity>,
    pressed: bool,
}

#[derive(Component, Default, PartialEq)]
struct HudGhostBar {
    current_pct: f32,
    target_pct: f32,
    hold_timer: f32,
}

impl HudGhostBar {
    fn update(&mut self, pct: f32, dt: f32) {
        if pct > self.target_pct {
            self.current_pct = pct;
            self.hold_timer = 0.0;
        } else if pct < self.target_pct {
            self.hold_timer = 0.25;
        }
        self.target_pct = pct;
        let decay_dt = (dt - self.hold_timer).max(0.0);
        self.hold_timer = (self.hold_timer - dt).max(0.0);
        self.current_pct += (pct - self.current_pct) * (decay_dt * 6.5).min(1.0);
        if (self.current_pct - pct).abs() < 0.125 {
            self.current_pct = pct;
        }
    }
}

#[derive(Component)]
#[require(UiTransform)]
struct UiScalePop {
    scale: f32,
    decay: f32,
}

impl Default for UiScalePop {
    fn default() -> Self {
        Self {
            scale: 1.0,
            decay: 14.0,
        }
    }
}

#[derive(Component)]
struct UiSlideIn {
    start_offset: Vec2,
    elapsed: f32,
    duration: f32,
}

impl UiSlideIn {
    fn from_offset(start_offset: Vec2, delay: f32) -> (Self, UiTransform) {
        (
            Self {
                start_offset,
                elapsed: -delay,
                duration: 0.16,
            },
            UiTransform::from_xy(Val::Px(start_offset.x), Val::Px(start_offset.y)),
        )
    }
}

#[allow(clippy::type_complexity)]
fn animate_ui_transforms(
    time: Res<Time<Real>>,
    mut nodes: Query<
        (
            &mut UiTransform,
            Option<&mut UiSlideIn>,
            Option<&mut UiScalePop>,
        ),
        Or<(With<UiSlideIn>, With<UiScalePop>)>,
    >,
) {
    let dt = time.delta_secs();
    for (mut transform, slide, pop) in &mut nodes {
        if let Some(mut slide) = slide
            && slide.elapsed < slide.duration
        {
            slide.elapsed = (slide.elapsed + dt).min(slide.duration);
            let u = (slide.elapsed / slide.duration).max(0.0);
            let offset = slide.start_offset.lerp(Vec2::ZERO, 1.0 - (1.0 - u).powi(3));
            let translation = Val2::new(Val::Px(offset.x), Val::Px(offset.y));
            if transform.translation != translation {
                transform.translation = translation;
            }
        }
        if let Some(mut pop) = pop {
            let scale = Vec2::splat(pop.scale);
            if transform.scale != scale {
                transform.scale = scale;
            }
            if pop.scale > 1.0 {
                let excess = (pop.scale - 1.0) * (-pop.decay * dt).exp();
                pop.scale = if excess < 0.002 { 1.0 } else { 1.0 + excess };
            }
        }
    }
}

// =============================================================================
// PLUGIN REGISTRATION
// =============================================================================
pub struct UiPlugin;

