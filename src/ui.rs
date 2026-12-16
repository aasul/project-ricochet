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

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiFonts>()
            .init_resource::<UiTextures>()
            .init_resource::<MenuSubpanel>()
            .init_resource::<UiMenuFocus>()
            .init_resource::<MenuTabState>()
            .init_resource::<CodexViewState>()
            .add_systems(Startup, spawn_now_playing_toast)
            .add_systems(OnEnter(GameState::Loading), spawn_loading_ui)
            .add_systems(OnExit(GameState::Loading), despawn_tagged::<LoadingUiRoot>)
            .add_systems(OnEnter(GameState::MainMenu), spawn_main_menu_ui)
            .add_systems(
                OnExit(GameState::MainMenu),
                (
                    despawn_tagged::<MainMenuRoot>,
                    despawn_tagged::<SubpanelOverlayRoot>,
                    reset_subpanel,
                ),
            )
            .add_systems(OnEnter(GameState::Playing), ensure_hud_spawned)
            .add_systems(OnEnter(GameState::MainMenu), despawn_tagged::<HudRoot>)
            .add_systems(OnEnter(GameState::Paused), spawn_pause_ui)
            .add_systems(
                OnExit(GameState::Paused),
                (
                    despawn_tagged::<PauseUiRoot>,
                    despawn_tagged::<SubpanelOverlayRoot>,
                    reset_subpanel,
                ),
            )
            .add_systems(OnEnter(GameState::LevelUp), spawn_level_up_ui)
            .add_systems(OnExit(GameState::LevelUp), despawn_tagged::<LevelUpUiRoot>)
            .add_systems(OnEnter(GameState::Forge), spawn_forge_ui)
            .add_systems(OnExit(GameState::Forge), despawn_tagged::<ForgeUiRoot>)
            .add_systems(OnEnter(GameState::GameOver), spawn_summary_ui)
            .add_systems(OnExit(GameState::GameOver), despawn_tagged::<SummaryUiRoot>)
            .add_systems(OnEnter(GameState::Victory), spawn_summary_ui)
            .add_systems(OnExit(GameState::Victory), despawn_tagged::<SummaryUiRoot>)
            .add_observer(on_ui_button_over)
            .add_observer(on_ui_button_out)
            .add_observer(on_ui_button_press)
            .add_observer(on_ui_button_release)
            .add_observer(on_ui_button_click)
            .add_observer(on_slider_press)
            .add_observer(on_slider_drag)
            .configure_sets(PreUpdate, UiSystems::Focus.before(PickingSystems::Hover))
            .add_systems(
                PostUpdate,
                (animate_buttons, animate_ui_transforms).before(UiSystems::Layout),
            )
            .add_systems(
                Update,
                (
                    handle_escape_and_summary_hotkeys,
                    (
                        refresh_codex_page,
                        rebuild_subpanel_on_change,
                        navigate_menu,
                    )
                        .chain()
                        .run_if(not(in_state(GameState::Playing))),
                    refresh_drawer_selection.run_if(not(in_state(GameState::Playing))),
                    refresh_main_menu_rail.run_if(in_state(GameState::MainMenu)),
                    rebuild_level_up_ui_on_draft_change.run_if(in_state(GameState::LevelUp)),
                    refresh_forge_ui.run_if(in_state(GameState::Forge)),
                    refresh_settings_ui.run_if(not(in_state(GameState::Playing))),
                    update_now_playing_toast,
                    (
                        update_hud_bars_and_crosshair,
                        update_hud_vitals_texts,
                        update_hud_ability_text,
                        update_hud_callouts,
                        update_hud_screen_feedback,
                        update_reticle_meters,
                        update_hud_style,
                        update_hud_style_feed,
                        update_hud_threat_indicators,
                        update_hud_quests,
                        update_hud_boss_bar,
                        update_hud_progression_and_markers,
                        update_hud_pin_struggle,
                        sync_showcase_hud_visibility,
                    )
                        .run_if(in_state(GameState::Playing)),
                ),
            );
    }
}

// =============================================================================
// SHARED HELPERS & DISCIPLINED COLOR MAPPERS
// =============================================================================
fn despawn_tagged<T: Component>(mut commands: Commands, q: Query<Entity, With<T>>) {
    for e in &q {
        commands.entity(e).try_despawn();
    }
}

fn reset_subpanel(mut sub: ResMut<MenuSubpanel>) {
    *sub = MenuSubpanel::None;
}

fn format_time(secs: f32) -> String {
    let total = secs.max(0.0) as u32;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}

#[inline]
fn set_text_str(txt: &mut Text, value: &str) {
    if txt.0 != value {
        txt.0.clear();
        txt.0.push_str(value);
    }
}

#[inline]
fn clear_text_if_nonempty(txt: &mut Text) {
    if !txt.0.is_empty() {
        txt.0.clear();
    }
}

#[inline]
fn set_width_pct(node: &mut Mut<Node>, pct: f32) {
    let snapped = (pct.clamp(0.0, 100.0) * 4.0).round() * 0.25;
    let target = Val::Percent(snapped);
    if node.width != target {
        node.width = target;
    }
}

fn update_ghost_fill(ghost: &mut Mut<HudGhostBar>, node: &mut Mut<Node>, pct: f32, dt: f32) {
    if ghost.target_pct != pct || ghost.current_pct != pct {
        ghost.update(pct, dt);
    }
    set_width_pct(node, ghost.current_pct);
}

#[inline]
fn set_bg(bg: &mut BackgroundColor, color: Color) {
    if bg.0 != color {
        bg.0 = color;
    }
}

#[inline]
fn set_text_color(col: &mut TextColor, color: Color) {
    if col.0 != color {
        col.0 = color;
    }
}

#[inline]
fn set_border(border: &mut BorderColor, target: BorderColor) {
    if *border != target {
        *border = target;
    }
}

fn difficulty_color(diff: Difficulty) -> Color {
    match diff {
        Difficulty::Standard => TEXT_PRIMARY,
        Difficulty::Brutal => ACCENT_AMBER,
        Difficulty::Hyper => ACCENT_CRIMSON,
    }
}

fn style_rank_color(rank: StyleRank) -> Color {
    rank.color()
}

fn rarity_color(rarity: UpgradeRarity) -> Color {
    rarity.color()
}

fn style_feed_color(accent: StyleFeedAccent, alpha: f32) -> Color {
    let (r, g, b) = match accent {
        StyleFeedAccent::Cyan | StyleFeedAccent::Emerald => (0.957, 0.957, 0.941),
        StyleFeedAccent::Amber => (1.0, 0.478, 0.094),
        StyleFeedAccent::Crimson => (1.0, 0.200, 0.165),
        StyleFeedAccent::Gold => (1.0, 0.824, 0.298),
    };
    Color::srgba(r, g, b, alpha)
}

fn spawn_divider(parent: &mut ChildSpawnerCommands, margin_y: f32) {
    parent.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(1.0),
            margin: UiRect::vertical(Val::Px(margin_y)),
            ..default()
        },
        BackgroundColor(LINE_HAIR),
    ));
}

fn panel_image(textures: &UiTextures) -> ImageNode {
    ImageNode {
        color: BG_OBSIDIAN_DEEP,
        image_mode: NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect::all(14.0),
            ..default()
        }),
        ..ImageNode::new(textures.panel_chamfer.clone())
    }
}

fn spawn_keycap(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    textures: &UiTextures,
    key_label: &str,
) {
    parent
        .spawn((
            Pickable::IGNORE,
            Node {
                min_width: Val::Px(24.0),
                height: Val::Px(22.0),
                padding: UiRect::horizontal(Val::Px(6.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(OBSIDIAN),
            ImageNode {
                image_mode: NodeImageMode::Sliced(TextureSlicer {
                    border: BorderRect::all(5.0),
                    ..default()
                }),
                color: TEXT_PRIMARY,
                ..ImageNode::new(textures.keycap_frame.clone())
            },
        ))
        .with_children(|cap| {
            cap.spawn((
                Pickable::IGNORE,
                Text::new(key_label),
                fonts.heading(13.0),
                TextColor(TEXT_PRIMARY),
            ));
        });
}

fn spawn_action_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: UiAction,
    width: Val,
    accent: Color,
    primary: bool,
) -> EntityCommands<'a> {
    let mut button = parent.spawn((
        action,
        Node {
            width,
            height: Val::Px(if primary { 52.0 } else { 44.0 }),
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Center,
            border: UiRect::bottom(Val::Px(if primary { 0.0 } else { 1.0 })),
            column_gap: Val::Px(10.0),
            padding: UiRect::horizontal(Val::Px(20.0)),
            ..default()
        },
        if primary {
            UiButtonColors::primary(accent)
        } else {
            UiButtonColors::row(false)
        }
        .components(),
    ));
    button.with_children(|btn| {
        btn.spawn((
            Pickable::IGNORE,
            Text::new(label),
            if primary {
                fonts.display(20.0)
            } else {
                fonts.heading(16.0)
            },
            TextColor(if primary { OBSIDIAN } else { accent }),
        ));
    });
    button
}

fn spawn_compact_btn<'a>(
    parent: &'a mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: UiAction,
    width: Val,
    accent: Color,
    active: bool,
) -> EntityCommands<'a> {
    let mut button = parent.spawn((
        action,
        Node {
            width,
            height: Val::Px(36.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::bottom(Val::Px(if matches!(action, UiAction::BanishUpgrade(_)) {
                0.0
            } else {
                1.0
            })),
            column_gap: Val::Px(8.0),
            padding: UiRect::horizontal(Val::Px(12.0)),
            ..default()
        },
        UiButtonColors::row(active).components(),
    ));
    button.with_children(|btn| {
        btn.spawn((
            Pickable::IGNORE,
            Text::new(label),
            fonts.heading(14.0),
            TextColor(if active {
                accent
            } else if matches!(action, UiAction::BanishUpgrade(_)) {
                TEXT_MUTED
            } else {
                TEXT_PRIMARY
            }),
        ));
    });
    button
}

fn spawn_tab_btn(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    action: UiAction,
    active: bool,
) {
    parent
        .spawn((
            action,
            Node {
                height: Val::Px(38.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(18.0)),
                border: UiRect::bottom(Val::Px(if active { 3.0 } else { 1.0 })),
                ..default()
            },
            UiButtonColors::new(
                if active {
                    BG_SURFACE_ACTIVE
                } else {
                    Color::NONE
                },
                BorderColor {
                    bottom: if active { ACCENT_AMBER } else { LINE_HAIR },
                    ..BorderColor::all(Color::NONE)
                },
            )
            .components(),
        ))
        .with_children(|btn| {
            btn.spawn((
                Pickable::IGNORE,
                Text::new(label),
                fonts.heading(15.0),
                TextColor(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
            ));
        });
}

fn format_deploy_summary(
    selected_char: CharacterId,
    selected_diff: Difficulty,
    selected_oc: u8,
    mutators: &RunMutators,
) -> String {
    let rig = selected_char.name();
    let difficulty = selected_diff.label();
    let heat = mutators.active_count();
    if heat > 0 {
        format!("{rig}  ·  {difficulty}\nOC-{selected_oc}  ·  {heat} HEAT")
    } else {
        format!("{rig}  ·  {difficulty}\nOC-{selected_oc}")
    }
}

fn format_character_record(records: &PlayerRecords, ch: CharacterId) -> String {
    let rec = records.character_record(ch);
    let mastery = if rec.highest_overclock_cleared >= 0 {
        format!("  ·  MASTERY OC-{}", rec.highest_overclock_cleared)
    } else {
        String::new()
    };
    if rec.best_score == 0 && rec.highest_wave == 0 {
        format!("NO SORTIES LOGGED{}", mastery)
    } else {
        format!(
            "BEST SCORE {}  ·  WAVE {}{}",
            rec.best_score, rec.highest_wave, mastery
        )
    }
}

fn spawn_stat_tile(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    value: &str,
    val_color: Color,
) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(LINE_HAIR),
        ))
        .with_children(|tile| {
            tile.spawn((
                Text::new(label),
                fonts.heading(13.0),
                TextColor(TEXT_MUTED),
            ));
            tile.spawn((
                Text::new(value),
                fonts.display(22.0),
                TextColor(val_color),
            ));
        });
}

fn spawn_keybind_row(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    textures: &UiTextures,
    key: &str,
    desc: &str,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            },
            BorderColor {
                bottom: LINE_HAIR,
                top: Color::NONE,
                left: Color::NONE,
                right: Color::NONE,
            },
        ))
        .with_children(|row| {
            row.spawn((Text::new(desc), fonts.body(14.0), TextColor(TEXT_PRIMARY)));
            row.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|keys| {
                for (index, label) in key.split(" / ").enumerate() {
                    if index != 0 {
                        keys.spawn((Text::new("or"), fonts.body(13.0), TextColor(TEXT_MUTED)));
                    }
                    spawn_keycap(keys, fonts, textures, label);
                }
            });
        });
}

// =============================================================================
// GLOBAL TOAST (Z_TOAST = 60)
// =============================================================================
fn spawn_now_playing_toast(mut commands: Commands, fonts: Res<UiFonts>) {
    commands
        .spawn((
            NowPlayingToastRoot,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(28.0),
                bottom: Val::Px(24.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(BG_OBSIDIAN),
            BorderColor {
                left: Color::NONE,
                top: Color::NONE,
                right: Color::NONE,
                bottom: ACCENT_AMBER_DIM,
            },
            GlobalZIndex(Z_TOAST),
        ))
        .with_children(|toast| {
            toast.spawn((
                NowPlayingText,
                Text::new(""),
                fonts.heading(13.0),
                TextColor(TEXT_PRIMARY),
            ));
        });
}

fn update_now_playing_toast(
    music: Res<MusicController>,
    mut root_q: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), With<NowPlayingToastRoot>>,
    mut text_q: Query<(&mut Text, &mut TextColor), With<NowPlayingText>>,
) {
    let Ok((mut node, mut bg, mut border)) = root_q.single_mut() else {
        return;
    };
    if music.now_playing_timer <= 0.0 || music.now_playing_text.is_empty() {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    }
    if node.display != Display::Flex {
        node.display = Display::Flex;
    }
    let fade = if music.now_playing_timer < 0.9 {
        (music.now_playing_timer / 0.9).clamp(0.0, 1.0)
    } else if music.now_playing_timer > 4.0 {
        ((4.4 - music.now_playing_timer) / 0.4).clamp(0.0, 1.0)
    } else {
        1.0
    };
    set_bg(&mut bg, Color::srgba(0.035, 0.039, 0.051, 0.86 * fade));
    set_border(
        &mut border,
        BorderColor {
            left: Color::NONE,
            top: Color::NONE,
            right: Color::NONE,
            bottom: ACCENT_AMBER_DIM.with_alpha(0.5 * fade),
        },
    );
    if let Ok((mut txt, mut col)) = text_q.single_mut() {
        set_text_str(&mut txt, &music.now_playing_text);
        set_text_color(&mut col, Color::srgba(0.957, 0.957, 0.941, fade));
    }
}

// =============================================================================
// LOADING SCREEN (Z_MODAL = 50)
// =============================================================================
fn spawn_loading_ui(mut commands: Commands, fonts: Res<UiFonts>) {
    commands
        .spawn((
            LoadingUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.035, 0.039, 0.051)),
            GlobalZIndex(Z_MODAL),
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("PROJECT RICOCHET"),
                fonts.display(58.0),
                TextColor(TEXT_PRIMARY),
            ));
            root.spawn((
                Node {
                    width: Val::Px(96.0),
                    height: Val::Px(3.0),
                    ..default()
                },
                BackgroundColor(ACCENT_AMBER),
            ));
            root.spawn((
                Text::new("INITIALIZING PROVING GROUND  ·  AUDIO  ·  RIGS"),
                fonts.heading(14.0),
                TextColor(TEXT_MUTED),
            ));
        });
}

// =============================================================================
// PASS 3: MAIN MENU — VERTICAL LEFT FPS NAV RAIL OVER LIVE 3D ARENA
// =============================================================================
#[allow(clippy::too_many_arguments)]
fn spawn_main_menu_ui(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    records: Res<PlayerRecords>,
    selected_diff: Res<SelectedDifficulty>,
    selected_char: Res<SelectedCharacter>,
    selected_oc: Res<SelectedOverclock>,
    mutators: Res<RunMutators>,
    subpanel: Res<MenuSubpanel>,
) {
    let summary = format_deploy_summary(selected_char.0, selected_diff.0, selected_oc.0, &mutators);

    commands
        .spawn((
            MainMenuRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(56.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Px(332.0),
                max_width: Val::Vw(26.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Stretch,
                row_gap: Val::Px(8.0),
                padding: UiRect::right(Val::Px(16.0)),
                ..default()
            },
            BackgroundGradient(vec![
                LinearGradient::to_right(vec![
                    ColorStop::new(BG_OBSIDIAN, Val::Percent(0.0)),
                    ColorStop::new(BG_OBSIDIAN_LIGHT, Val::Percent(45.0)),
                    ColorStop::new(Color::NONE, Val::Percent(100.0)),
                ])
                .into(),
            ]),
            GlobalZIndex(Z_MODAL),
        ))
        .with_children(|rail| {
            // Minimal floating Brand Lockup
            rail.spawn((Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                margin: UiRect::bottom(Val::Px(16.0)),
                padding: UiRect::left(Val::Px(18.0)),
                ..default()
            },))
                .with_children(|brand| {
                    brand.spawn((
                        Text::new("PROJECT"),
                        fonts.heading(13.0),
                        TextColor(ACCENT_AMBER),
                    ));
                    brand.spawn((
                        Text::new("RICOCHET"),
                        fonts.display(62.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                    brand.spawn((
                        MenuDeploySummaryText,
                        Text::new(summary),
                        fonts.heading(13.0),
                        TextColor(TEXT_MUTED),
                    ));
                    brand.spawn((
                        MenuCoresText,
                        Text::new(format!("KINETIC CORES  {}", records.kinetic_cores)),
                        fonts.heading(14.0),
                        TextColor(ACCENT_GOLD),
                    ));
                });

            // Primary PLAY CTA
            spawn_action_button(
                rail,
                &fonts,
                if cfg!(feature = "public_slice") {
                    "PLAY ACT I"
                } else {
                    "PLAY"
                },
                UiAction::Play,
                Val::Percent(100.0),
                ACCENT_AMBER,
                true,
            );

            // Sleek Vertical Navigation Rail
            let nav_items = [
                ("LOADOUT", MenuSubpanel::Loadout),
                ("OVERCLOCK & MODS", MenuSubpanel::OverclockMods),
                ("CODEX / STATS", MenuSubpanel::CodexStats),
                ("SETTINGS", MenuSubpanel::Settings),
            ];
            for (label, target) in nav_items {
                let active = *subpanel == target;
                rail.spawn((
                    MenuNavItem(target),
                    UiHoverMotion {
                        slide_px: 6.0,
                        ..default()
                    },
                    UiAction::ToggleNavPanel(target),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(42.0),
                        justify_content: JustifyContent::FlexStart,
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(Val::Px(20.0)),
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..default()
                    },
                    UiButtonColors::row(active).components(),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        Pickable::IGNORE,
                        Text::new(label),
                        fonts.heading(17.0),
                        TextColor(if active { ACCENT_AMBER } else { TEXT_PRIMARY }),
                    ));
                });
            }

            // Quiet bottom Quit item
            rail.spawn(Node {
                margin: UiRect::top(Val::Px(10.0)),
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|q| {
                spawn_action_button(
                    q,
                    &fonts,
                    "QUIT",
                    UiAction::Quit,
                    Val::Percent(100.0),
                    ACCENT_CRIMSON,
                    false,
                );
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn refresh_main_menu_rail(
    subpanel: Res<MenuSubpanel>,
    records: Res<PlayerRecords>,
    selected_diff: Res<SelectedDifficulty>,
    selected_char: Res<SelectedCharacter>,
    selected_oc: Res<SelectedOverclock>,
    mutators: Res<RunMutators>,
    mut nav_q: Query<(&MenuNavItem, &mut UiButtonColors, &Children)>,
    mut texts: ParamSet<(
        Query<&mut Text, With<MenuDeploySummaryText>>,
        Query<&mut Text, With<MenuCoresText>>,
        Query<&mut TextColor, (Without<MenuDeploySummaryText>, Without<MenuCoresText>)>,
    )>,
) {
    if !subpanel.is_changed()
        && !records.is_changed()
        && !selected_diff.is_changed()
        && !selected_char.is_changed()
        && !selected_oc.is_changed()
        && !mutators.is_changed()
    {
        return;
    }

    for (item, mut colors, kids) in &mut nav_q {
        let active = item.0 == *subpanel;
        colors.set_if_neq(UiButtonColors::row(active));
        for &kid in kids {
            if let Ok(mut tc) = texts.p2().get_mut(kid) {
                set_text_color(&mut tc, if active { ACCENT_AMBER } else { TEXT_PRIMARY });
            }
        }
    }

    if let Ok(mut txt) = texts.p0().single_mut() {
        let s = format_deploy_summary(selected_char.0, selected_diff.0, selected_oc.0, &mutators);
        set_text_str(&mut txt, &s);
    }
    if let Ok(mut txt) = texts.p1().single_mut() {
        let s = format!("KINETIC CORES  {}", records.kinetic_cores);
        set_text_str(&mut txt, &s);
    }
}

// =============================================================================
// PASS 2: PROFESSIONAL IN-GAME HUD (BORDERLESS, LAYERED, ZERO CLUTTER)
// =============================================================================
fn centered_hud_row(top: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        top,
        bottom,
        width: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn ensure_hud_spawned(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    existing: Query<Entity, With<HudRoot>>,
) {
    if !existing.is_empty() {
        return;
    }

    // -------------------------------------------------------------------------
    // LAYER 1: SCREEN-EDGE VIGNETTES (Z_VIGNETTE = 1)
    // -------------------------------------------------------------------------
    commands
        .spawn((
            HudRoot,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(Z_VIGNETTE),
        ))
        .with_children(|layer| {
            for (kind, z) in [
                (HudVignette::Tension, 1),
                (HudVignette::Speed, 2),
                (HudVignette::Glory, 3),
            ] {
                layer.spawn((
                    kind,
                    Pickable::IGNORE,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    ImageNode {
                        color: Color::NONE,
                        ..ImageNode::new(textures.vignette_radial.clone())
                    },
                    ZIndex(z),
                ));
            }
        });

    // -------------------------------------------------------------------------
    // LAYER 2: MAIN HUD CLUSTERS (Z_HUD = 10)
    // -------------------------------------------------------------------------
    commands
        .spawn((
            HudRoot,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(Z_HUD),
        ))
        .with_children(|hud| {
            // 1. TOP-LEFT FLOATING RUN STATUS STRIP (Zero boxes!)
            hud.spawn((
                HudTrailerHide,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(32.0),
                    top: Val::Px(24.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    ..default()
                },
                ZIndex(1),
            ))
            .with_children(|tl| {
                tl.spawn(Node {
                    align_items: AlignItems::FlexEnd,
                    column_gap: Val::Px(22.0),
                    ..default()
                })
                .with_children(|strip| {
                    strip
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|wave| {
                            wave.spawn((
                                HudDiffTag,
                                HUD_SHADOW,
                                Text::new("STANDARD"),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                            wave.spawn((
                                HudWaveText,
                                HUD_SHADOW,
                                Text::new("WAVE 01"),
                                fonts.display(30.0),
                                TextColor(ACCENT_AMBER),
                            ));
                        });
                    strip
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|enemies| {
                            enemies.spawn((
                                HUD_SHADOW,
                                Text::new("ENEMIES"),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                            enemies.spawn((
                                HudEnemiesText,
                                HUD_SHADOW,
                                Text::new("00"),
                                fonts.display(30.0),
                                TextColor(TEXT_PRIMARY),
                            ));
                        });
                });

                tl.spawn(Node {
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|metadata| {
                    metadata.spawn((
                        HudScrapText,
                        HUD_SHADOW,
                        Text::new("SCRAP 0"),
                        fonts.heading(13.0),
                        TextColor(TEXT_MUTED),
                    ));
                    metadata.spawn((
                        HudScoreText,
                        Node {
                            width: Val::Px(124.0),
                            ..default()
                        },
                        HUD_SHADOW,
                        Text::new("SCORE 0"),
                        fonts.heading(13.0),
                        TextColor(TEXT_MUTED),
                    ));
                    metadata.spawn((
                        HudTimerText,
                        Node {
                            width: Val::Px(104.0),
                            ..default()
                        },
                        HUD_SHADOW,
                        Text::new("TIME 00:00"),
                        fonts.heading(13.0),
                        TextColor(TEXT_MUTED),
                    ));
                });
                tl.spawn((
                    HudMapSeedText,
                    HUD_SHADOW,
                    Text::new("SUNKEN FOUNDRY · #00000000"),
                    fonts.body(13.0),
                    TextColor(TEXT_MUTED),
                ));
            });

            // 2. TOP-RIGHT FLOATING CONTRACT INDICATOR (Borderless, clean right accent)
            hud.spawn((
                HudTrailerHide,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(24.0),
                    right: Val::Px(32.0),
                    width: Val::Px(276.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::right(Val::Px(12.0)),
                    border: UiRect::right(Val::Px(3.0)),
                    ..default()
                },
                BorderColor {
                    right: ACCENT_AMBER,
                    top: Color::NONE,
                    left: Color::NONE,
                    bottom: Color::NONE,
                },
                ZIndex(1),
            ))
            .with_children(|q| {
                q.spawn(Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn((
                        HUD_SHADOW,
                        Text::new("CONTRACT"),
                        fonts.heading(13.0),
                        TextColor(ACCENT_AMBER),
                    ));
                    hdr.spawn((
                        HudQuestCounter,
                        HUD_SHADOW,
                        Text::new("0 / 4"),
                        fonts.heading(15.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
                q.spawn((
                    HudQuestTitle,
                    HUD_SHADOW,
                    Text::new("IMPALER"),
                    fonts.display(19.0),
                    TextColor(TEXT_PRIMARY),
                ));
                q.spawn((
                    HudQuestObjective,
                    HUD_SHADOW,
                    Text::new("Shatter 4 enemies on Spike Pillars"),
                    fonts.body(13.0),
                    TextColor(TEXT_MUTED),
                ));
                q.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(4.0),
                        margin: UiRect::top(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BG_OBSIDIAN_LIGHT),
                ))
                .with_children(|track| {
                    track.spawn((
                        HudQuestBarFill,
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(ACCENT_AMBER),
                    ));
                });
            });

            // 3. RIGHT-MIDDLE FLOATING STYLE RANK + BORDERLESS FEED
            hud.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(32.0),
                    top: Val::Percent(34.0),
                    width: Val::Px(240.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
                ZIndex(2),
            ))
            .with_children(|right_col| {
                right_col
                    .spawn((
                        HudStyleAccentBar,
                        Node {
                            width: Val::Px(192.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexEnd,
                            row_gap: Val::Px(3.0),
                            padding: UiRect::right(Val::Px(14.0)),
                            border: UiRect::right(Val::Px(4.0)),
                            ..default()
                        },
                        BorderColor {
                            right: style_rank_color(StyleRank::D),
                            top: Color::NONE,
                            left: Color::NONE,
                            bottom: Color::NONE,
                        },
                    ))
                    .with_children(|st| {
                        st.spawn((
                            HudStyleBadge,
                            UiScalePop::default(),
                            HUD_SHADOW,
                            Text::new("D"),
                            fonts.display(50.0),
                            TextColor(style_rank_color(StyleRank::D)),
                        ));
                        st.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::FlexEnd,
                            align_items: AlignItems::Baseline,
                            column_gap: Val::Px(10.0),
                            ..default()
                        })
                        .with_children(|meta| {
                            meta.spawn((
                                HudStyleTitle,
                                HUD_SHADOW,
                                Text::new("DORMANT"),
                                fonts.heading(14.0),
                                TextColor(TEXT_MUTED),
                            ));
                            meta.spawn((
                                HudStyleMult,
                                HUD_SHADOW,
                                Text::new("1.00x"),
                                fonts.heading(15.0),
                                TextColor(ACCENT_AMBER),
                            ));
                        });
                        st.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(4.0),
                                margin: UiRect::top(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(BG_OBSIDIAN_LIGHT),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                HudStyleBarFill,
                                Node {
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(style_rank_color(StyleRank::D)),
                            ));
                        });
                    });

                // Borderless fading style feed lines
                right_col
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::FlexEnd,
                        row_gap: Val::Px(3.0),
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|feed| {
                        for idx in 0..5 {
                            feed.spawn((
                                HudStyleFeedLine(idx),
                                HUD_SHADOW,
                                Text::new(""),
                                fonts.heading(14.0),
                                TextColor(Color::NONE),
                            ));
                        }
                    });
            });

            // 4. BOTTOM-LEFT COMPACT VITALS & MOBILITY CLUSTER (Floating, zero box outlines!)
            hud.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(32.0),
                    bottom: Val::Px(28.0),
                    width: Val::Px(324.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    ..default()
                },
                ZIndex(2),
            ))
            .with_children(|bl| {
                // High-contrast floating HP readout + borderless geometric health bar
                bl.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|hp_col| {
                    hp_col
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Baseline,
                            ..default()
                        })
                        .with_children(|r| {
                            r.spawn(Node {
                                align_items: AlignItems::Baseline,
                                column_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|nums| {
                                nums.spawn((
                                    HudHealthText,
                                    Node {
                                        width: Val::Px(90.0),
                                        ..default()
                                    },
                                    HUD_SHADOW,
                                    Text::new("100"),
                                    fonts.display(36.0),
                                    TextColor(TEXT_PRIMARY),
                                ));
                                nums.spawn((
                                    HudHealthMaxText,
                                    HUD_SHADOW,
                                    Text::new("/ 100"),
                                    fonts.heading(16.0),
                                    TextColor(TEXT_MUTED),
                                ));
                            });
                            r.spawn((
                                HUD_SHADOW,
                                Text::new("INTEGRITY"),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                        });

                    // Sleek borderless geometric HP bar with subtle matte backplate
                    hp_col
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(12.0),
                                border: UiRect::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(BG_OBSIDIAN),
                            BorderColor::all(BG_OBSIDIAN),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                HudPlayerGhost,
                                HudGhostBar::default(),
                                Pickable::IGNORE,
                                Node {
                                    position_type: PositionType::Absolute,
                                    top: Val::Px(0.0),
                                    left: Val::Px(0.0),
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(TEXT_PRIMARY.with_alpha(0.75)),
                            ));
                            track.spawn((
                                HudHealthBarFill,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(TEXT_PRIMARY),
                            ));
                        });
                });

                // Geometric Segmented Dash Bars (replaces raw Unicode squares!)
                bl.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|dash_col| {
                    dash_col
                        .spawn((
                            Pickable::IGNORE,
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            },
                        ))
                        .with_children(|label| {
                            spawn_keycap(label, &fonts, &textures, "SHIFT");
                            label.spawn((
                                HUD_SHADOW,
                                Text::new("DASH"),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                        });
                    dash_col
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(8.0),
                            column_gap: Val::Px(5.0),
                            ..default()
                        })
                        .with_children(|seg_row| {
                            for idx in 0..MAX_DASH_BARS {
                                seg_row
                                    .spawn((
                                        HudDashSlot(idx),
                                        Node {
                                            flex_grow: 1.0,
                                            height: Val::Percent(100.0),
                                            padding: UiRect::all(Val::Px(1.0)),
                                            display: if idx < 2 {
                                                Display::Flex
                                            } else {
                                                Display::None
                                            },
                                            ..default()
                                        },
                                        BackgroundColor(BG_OBSIDIAN),
                                    ))
                                    .with_children(|slot| {
                                        slot.spawn((
                                            HudDashBarFill(idx),
                                            Node {
                                                width: Val::Percent(100.0),
                                                height: Val::Percent(100.0),
                                                ..default()
                                            },
                                            BackgroundColor(ACCENT_AMBER),
                                        ));
                                    });
                            }
                        });
                });

                // Signature ability and overdrive meters
                bl.spawn(Node {
                    width: Val::Percent(100.0),
                    column_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|row| {
                    // Signature ability
                    row.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Percent(50.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|ab| {
                        ab.spawn((
                            Pickable::IGNORE,
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            },
                        ))
                        .with_children(|label| {
                            spawn_keycap(label, &fonts, &textures, "Q");
                            label.spawn((
                                HudAbilityText,
                                Node {
                                    width: Val::Px(122.0),
                                    ..default()
                                },
                                TextLayout::no_wrap(),
                                HUD_SHADOW,
                                Text::new("READY"),
                                fonts.heading(13.0),
                                TextColor(ACCENT_AMBER),
                            ));
                        });
                        ab.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(6.0),
                                ..default()
                            },
                            BackgroundColor(BG_OBSIDIAN),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                HudAbilityFill,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_AMBER),
                            ));
                        });
                    });

                    // Overdrive charge
                    row.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Percent(50.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|od| {
                        od.spawn((
                            Pickable::IGNORE,
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                ..default()
                            },
                        ))
                        .with_children(|label| {
                            spawn_keycap(label, &fonts, &textures, "F");
                            label.spawn((
                                HudOverdriveText,
                                HUD_SHADOW,
                                Text::new(format!("OVERDRIVE 0/{OVERDRIVE_KILLS_REQUIRED}")),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                        });
                        od.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(6.0),
                                ..default()
                            },
                            BackgroundColor(BG_OBSIDIAN),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                HudOverdriveFill,
                                Node {
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_AMBER),
                            ));
                        });
                    });
                });
            });

            // 5. BOTTOM-CENTER MINIMAL XP BAR + AUGMENTS STRIP (Floating)
            hud.spawn((
                centered_hud_row(Val::Auto, Val::Px(26.0)),
                Pickable::IGNORE,
                ZIndex(1),
            ))
            .with_children(|center| {
                center
                    .spawn((
                        Pickable::IGNORE,
                        HudTrailerHide,
                        Node {
                            width: Val::Px(400.0),
                            max_width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(5.0),
                            ..default()
                        },
                    ))
                    .with_children(|bc| {
                        bc.spawn((
                            Pickable::IGNORE,
                            HudUpgradesStripText,
                            HUD_SHADOW,
                            Text::new(""),
                            fonts.body(13.0),
                            TextColor(TEXT_MUTED),
                        ));
                        bc.spawn((
                            Pickable::IGNORE,
                            HudLevelText,
                            HUD_SHADOW,
                            Text::new("LVL 1"),
                            fonts.heading(13.0),
                            TextColor(TEXT_PRIMARY),
                        ));
                        bc.spawn((
                            Pickable::IGNORE,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(4.0),
                                ..default()
                            },
                            BackgroundColor(BG_OBSIDIAN_LIGHT),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Pickable::IGNORE,
                                HudXpFill,
                                Node {
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_AMBER),
                            ));
                        });
                    });
            });

            // 6. BOSS HEALTH BAR (Hidden until Boss Active)
            hud.spawn((
                centered_hud_row(Val::Px(104.0), Val::Auto),
                Pickable::IGNORE,
                ZIndex(3),
            ))
            .with_children(|center| {
                center
                    .spawn((
                        Pickable::IGNORE,
                        HudBossBarRoot,
                        Node {
                            width: Val::Px(500.0),
                            max_width: Val::Percent(100.0),
                            display: Display::None,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(6.0),
                            padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                            ..default()
                        },
                        panel_image(&textures),
                    ))
                    .with_children(|boss| {
                        boss.spawn((
                            Pickable::IGNORE,
                            Node {
                                width: Val::Percent(100.0),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Baseline,
                                ..default()
                            },
                        ))
                        .with_children(|hdr| {
                            hdr.spawn((
                                Pickable::IGNORE,
                                HudBossName,
                                HUD_SHADOW,
                                Text::new("THE IRON WARDEN"),
                                fonts.display(20.0),
                                TextColor(TEXT_PRIMARY),
                            ));
                            hdr.spawn((
                                Pickable::IGNORE,
                                HudBossPhaseText,
                                HUD_SHADOW,
                                Text::new("PHASE I"),
                                fonts.heading(14.0),
                                TextColor(ACCENT_GOLD),
                            ));
                        });
                        boss.spawn((
                            Pickable::IGNORE,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(10.0),
                                ..default()
                            },
                            BackgroundColor(TRACK_BG),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                HudBossGhost,
                                HudGhostBar::default(),
                                Pickable::IGNORE,
                                Node {
                                    position_type: PositionType::Absolute,
                                    top: Val::Px(0.0),
                                    left: Val::Px(0.0),
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_GOLD.with_alpha(0.75)),
                            ));
                            track.spawn((
                                Pickable::IGNORE,
                                HudBossHpFill,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_CRIMSON),
                            ));
                        });
                        boss.spawn((
                            Pickable::IGNORE,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(4.0),
                                ..default()
                            },
                            BackgroundColor(TRACK_BG),
                        ))
                        .with_children(|track| {
                            track.spawn((
                                Pickable::IGNORE,
                                HudBossStaggerFill,
                                Node {
                                    width: Val::Percent(0.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_AMBER),
                            ));
                        });
                        boss.spawn((
                            Pickable::IGNORE,
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            },
                        ))
                        .with_children(|status| {
                            status.spawn((
                                HudBossStatusText,
                                HUD_SHADOW,
                                Text::new(""),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                            status
                                .spawn((
                                    HudBossGloryKeys,
                                    Pickable::IGNORE,
                                    Node {
                                        display: Display::None,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(5.0),
                                        ..default()
                                    },
                                ))
                                .with_children(|keys| {
                                    spawn_keycap(keys, &fonts, &textures, "E");
                                    keys.spawn((
                                        HUD_SHADOW,
                                        Text::new("or"),
                                        fonts.body(13.0),
                                        TextColor(TEXT_MUTED),
                                    ));
                                    spawn_keycap(keys, &fonts, &textures, "F");
                                });
                        });
                    });
            });
        });

    // -------------------------------------------------------------------------
    // LAYER 3: GEOMETRIC CROSSHAIR, THREAT BARS & INTERACT PILL (Z_CROSSHAIR = 20)
    // -------------------------------------------------------------------------
    commands
        .spawn((
            HudRoot,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                width: Val::Px(0.0),
                height: Val::Px(0.0),
                ..default()
            },
            GlobalZIndex(Z_CROSSHAIR),
        ))
        .with_children(|ch| {
            // Crisp center dot
            ch.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-1.5),
                    top: Val::Px(-1.5),
                    width: Val::Px(3.0),
                    height: Val::Px(3.0),
                    ..default()
                },
                BackgroundColor(TEXT_PRIMARY),
                ZIndex(2),
            ));

            // 4 geometric crosshair ticks
            let ticks = [
                (Vec2::new(-1.0, -14.0), Vec2::new(0.0, -1.0), 2.0, 8.0),
                (Vec2::new(-1.0, 6.0), Vec2::new(0.0, 1.0), 2.0, 8.0),
                (Vec2::new(-14.0, -1.0), Vec2::new(-1.0, 0.0), 8.0, 2.0),
                (Vec2::new(6.0, -1.0), Vec2::new(1.0, 0.0), 8.0, 2.0),
            ];
            for (base, dir, w, h) in ticks {
                ch.spawn((
                    HudCrosshairTick {
                        base_offset: base,
                        dir,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(base.x),
                        top: Val::Px(base.y),
                        width: Val::Px(w),
                        height: Val::Px(h),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.957, 0.957, 0.941, 0.88)),
                    ZIndex(2),
                ));
            }

            // Geometric Hitmarker (4 crisp corner ticks around reticle)
            let hm_ticks = [
                (-10.0f32, -10.0f32, 6.0f32, 2.0f32),
                (-10.0, -10.0, 2.0, 6.0),
                (4.0, -10.0, 6.0, 2.0),
                (8.0, -10.0, 2.0, 6.0),
                (-10.0, 8.0, 6.0, 2.0),
                (-10.0, 4.0, 2.0, 6.0),
                (4.0, 8.0, 6.0, 2.0),
                (8.0, 4.0, 2.0, 6.0),
            ];
            ch.spawn((
                HudHitMarkerGroup,
                UiScalePop::default(),
                Pickable::IGNORE,
                ZIndex(3),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(0.0),
                    height: Val::Px(0.0),
                    ..default()
                },
            ))
            .with_children(|group| {
                for (x, y, w, h) in hm_ticks {
                    group.spawn((
                        HudHitMarkerTick,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(x),
                            top: Val::Px(y),
                            width: Val::Px(w),
                            height: Val::Px(h),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        ZIndex(3),
                    ));
                }
            });

            // Geometric Grapple Lock Brackets
            ch.spawn((
                HudGrappleBracket,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-22.0),
                    top: Val::Px(-14.0),
                    width: Val::Px(7.0),
                    height: Val::Px(28.0),
                    border: UiRect {
                        left: Val::Px(2.0),
                        top: Val::Px(2.0),
                        bottom: Val::Px(2.0),
                        right: Val::Px(0.0),
                    },
                    ..default()
                },
                BorderColor::all(Color::NONE),
                ZIndex(3),
            ));
            ch.spawn((
                HudGrappleBracket,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(15.0),
                    top: Val::Px(-14.0),
                    width: Val::Px(7.0),
                    height: Val::Px(28.0),
                    border: UiRect {
                        right: Val::Px(2.0),
                        top: Val::Px(2.0),
                        bottom: Val::Px(2.0),
                        left: Val::Px(0.0),
                    },
                    ..default()
                },
                BorderColor::all(Color::NONE),
                ZIndex(3),
            ));

            ch.spawn((
                HudDamageArc,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-64.0),
                    top: Val::Px(-32.0),
                    width: Val::Px(128.0),
                    height: Val::Px(64.0),
                    ..default()
                },
                UiTransform::default(),
                ImageNode {
                    color: Color::NONE,
                    ..ImageNode::new(textures.damage_arc.clone())
                },
                ZIndex(1),
            ));

            for index in 0..MAX_THREAT_CUES {
                ch.spawn((
                    HudThreatChevron(index),
                    Pickable::IGNORE,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(-THREAT_SIZE / 2.0),
                        top: Val::Px(-THREAT_SIZE / 2.0),
                        width: Val::Px(THREAT_SIZE),
                        height: Val::Px(THREAT_SIZE),
                        ..default()
                    },
                    UiTransform::default(),
                    ImageNode {
                        color: Color::NONE,
                        ..ImageNode::new(textures.threat_chevron.clone())
                    },
                    ZIndex(1),
                ));
            }

            ch.spawn((
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(26.0),
                    left: Val::Px(-18.0),
                    width: Val::Px(36.0),
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(3.0),
                    ..default()
                },
            ))
            .with_children(|meters| {
                for slot in 0..MAX_DASH_BARS {
                    meters.spawn((
                        ReticleMeter::Dash(slot),
                        Pickable::IGNORE,
                        Node {
                            width: Val::Px(4.0),
                            height: Val::Px(2.0),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                    ));
                }
            });
            ch.spawn((
                ReticleMeter::Ability,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(26.0),
                    top: Val::Px(-1.5),
                    width: Val::Px(3.0),
                    height: Val::Px(3.0),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));

            // Parry Flash Label
            ch.spawn((
                HudParryFlash,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-60.0),
                    top: Val::Px(-52.0),
                    width: Val::Px(120.0),
                    display: Display::None,
                    ..default()
                },
                HUD_SHADOW,
                Text::new("PARRY"),
                TextLayout {
                    justify: Justify::Center,
                    ..default()
                },
                fonts.display(18.0),
                TextColor(Color::NONE),
                ZIndex(4),
            ));

            ch.spawn((
                HudInteractPill,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-250.0),
                    top: Val::Px(96.0),
                    width: Val::Px(500.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(18.0),
                    display: Display::None,
                    ..default()
                },
                ZIndex(4),
            ))
            .with_children(|slot| {
                slot.spawn((
                    Pickable::IGNORE,
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    spawn_keycap(row, &fonts, &textures, "E");
                    row.spawn((
                        HudInteractText,
                        HUD_SHADOW,
                        Text::new(""),
                        fonts.heading(15.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
                slot.spawn((
                    HudAltInteract,
                    Pickable::IGNORE,
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    spawn_keycap(row, &fonts, &textures, "G");
                    row.spawn((
                        HUD_SHADOW,
                        Text::new("Elite ambush"),
                        fonts.heading(15.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
            });
        });

    // -------------------------------------------------------------------------
    // LAYER 4: UNIFIED CENTER-TOP CALLOUT SLOT + PIN STRUGGLE (Z_CALLOUT = 30)
    // -------------------------------------------------------------------------
    commands
        .spawn((
            HudRoot,
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(Z_CALLOUT),
        ))
        .with_children(|layer| {
            // Single Prioritized Center-Top Callout Slot (generous breathing room above crosshair)
            layer
                .spawn((
                    centered_hud_row(Val::Px(26.0), Val::Auto),
                    Pickable::IGNORE,
                    ZIndex(1),
                ))
                .with_children(|center| {
                    center
                        .spawn((
                            Pickable::IGNORE,
                            Node {
                                width: Val::Px(520.0),
                                max_width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(5.0),
                                ..default()
                            },
                        ))
                        .with_children(|slot| {
                            slot.spawn((
                                Pickable::IGNORE,
                                HudCalloutPrimary,
                                UiScalePop::default(),
                                HUD_SHADOW,
                                Text::new(""),
                                TextLayout {
                                    justify: Justify::Center,
                                    ..default()
                                },
                                fonts.display(28.0),
                                TextColor(ACCENT_AMBER),
                            ));
                            slot.spawn((
                                Pickable::IGNORE,
                                HudChainTrack,
                                Node {
                                    width: Val::Px(200.0),
                                    height: Val::Px(3.0),
                                    display: Display::None,
                                    ..default()
                                },
                                BackgroundColor(BG_OBSIDIAN_LIGHT),
                            ))
                            .with_children(|track| {
                                track.spawn((
                                    Pickable::IGNORE,
                                    HudChainBarFill,
                                    Node {
                                        width: Val::Percent(0.0),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    BackgroundColor(ACCENT_AMBER),
                                ));
                            });
                            slot.spawn((
                                Pickable::IGNORE,
                                HudCalloutSub,
                                HUD_SHADOW,
                                Text::new(""),
                                TextLayout {
                                    justify: Justify::Center,
                                    ..default()
                                },
                                fonts.heading(14.0),
                                TextColor(TEXT_MUTED),
                            ));
                        });
                });

            // Center-Bottom Pin-Down Struggle Meter
            layer
                .spawn((
                    centered_hud_row(Val::Auto, Val::Px(132.0)),
                    Pickable::IGNORE,
                    ZIndex(2),
                ))
                .with_children(|center| {
                    center
                        .spawn((
                            Pickable::IGNORE,
                            HudPinStruggleRoot,
                            Node {
                                width: Val::Px(440.0),
                                max_width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(8.0),
                                padding: UiRect::axes(Val::Px(22.0), Val::Px(14.0)),
                                border: UiRect::top(Val::Px(1.0)),
                                display: Display::None,
                                ..default()
                            },
                            panel_image(&textures),
                            BorderColor::all(LINE_HAIR),
                        ))
                        .with_children(|pin| {
                            pin.spawn((
                                Pickable::IGNORE,
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(8.0),
                                    ..default()
                                },
                            ))
                            .with_children(|prompt| {
                                prompt.spawn((
                                    HudPinStruggleTitle,
                                    HUD_SHADOW,
                                    Text::new("Mash"),
                                    fonts.display(20.0),
                                    TextColor(ACCENT_CRIMSON),
                                ));
                                spawn_keycap(prompt, &fonts, &textures, "E");
                                prompt.spawn((
                                    HUD_SHADOW,
                                    Text::new("to break free"),
                                    fonts.display(20.0),
                                    TextColor(TEXT_PRIMARY),
                                ));
                            });
                            pin.spawn((
                                Pickable::IGNORE,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(12.0),
                                    padding: UiRect::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(TRACK_BG),
                            ))
                            .with_children(|track| {
                                track.spawn((
                                    Pickable::IGNORE,
                                    HudPinStruggleFill,
                                    Node {
                                        width: Val::Percent(0.0),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    BackgroundColor(ACCENT_AMBER),
                                ));
                            });
                            pin.spawn((
                                Pickable::IGNORE,
                                HudPinStrugglePercent,
                                HUD_SHADOW,
                                Text::new("ESCAPE 0%"),
                                fonts.heading(13.0),
                                TextColor(TEXT_PRIMARY),
                            ));
                        });
                });
        });
}

// =============================================================================
// PASS 3: PAUSE, LEVEL-UP DRAFT, MID-RUN FORGE, GAME OVER / VICTORY
// =============================================================================
fn spawn_pause_ui(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    map_seed: Res<MapSeed>,
    layout: Res<ArenaLayout>,
) {
    commands
        .spawn((
            PauseUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_OVERLAY),
            GlobalZIndex(Z_MODAL),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(400.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    ..default()
                },
                UiSlideIn::from_offset(Vec2::new(0.0, 24.0), 0.0),
                panel_image(&textures),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("COMBAT LINK SUSPENDED"),
                    fonts.heading(13.0),
                    TextColor(ACCENT_AMBER),
                ));
                panel.spawn((
                    Text::new("PAUSED"),
                    fonts.display(44.0),
                    TextColor(TEXT_PRIMARY),
                ));
                panel.spawn((
                    Text::new(format!(
                        "{}  ·  SEED #{}",
                        layout.archetype.label(),
                        map_seed.short_hex()
                    )),
                    fonts.body(13.0),
                    TextColor(TEXT_MUTED),
                ));
                spawn_divider(panel, 8.0);
                spawn_action_button(
                    panel,
                    &fonts,
                    "RESUME",
                    UiAction::Resume,
                    Val::Percent(100.0),
                    ACCENT_AMBER,
                    true,
                )
                .with_children(|btn| spawn_keycap(btn, &fonts, &textures, "ESC"));
                spawn_action_button(
                    panel,
                    &fonts,
                    "RESTART RUN",
                    UiAction::Restart,
                    Val::Percent(100.0),
                    TEXT_PRIMARY,
                    false,
                );
                spawn_action_button(
                    panel,
                    &fonts,
                    "SETTINGS",
                    UiAction::OpenSettings,
                    Val::Percent(100.0),
                    TEXT_MUTED,
                    false,
                );
                spawn_action_button(
                    panel,
                    &fonts,
                    "CONTROLS",
                    UiAction::OpenControls,
                    Val::Percent(100.0),
                    TEXT_MUTED,
                    false,
                );
                spawn_action_button(
                    panel,
                    &fonts,
                    "MAIN MENU",
                    UiAction::MainMenu,
                    Val::Percent(100.0),
                    ACCENT_CRIMSON,
                    false,
                );
            });
        });
}

fn spawn_level_up_ui(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    stats: Res<RunStats>,
    upgrades: Res<ActiveUpgrades>,
    draft: Res<PendingUpgradeDraft>,
    showcase: Res<ShowcaseState>,
) {
    if showcase.is_showcase_active() {
        return;
    }
    build_level_up_ui(&mut commands, &fonts, &textures, &stats, &upgrades, &draft);
}

fn rebuild_level_up_ui_on_draft_change(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    stats: Res<RunStats>,
    upgrades: Res<ActiveUpgrades>,
    draft: Res<PendingUpgradeDraft>,
    existing: Query<Entity, With<LevelUpUiRoot>>,
) {
    if !draft.is_changed() || draft.choices.is_empty() {
        return;
    }
    for e in &existing {
        commands.entity(e).try_despawn();
    }
    build_level_up_ui(&mut commands, &fonts, &textures, &stats, &upgrades, &draft);
}

fn build_level_up_ui(
    commands: &mut Commands,
    fonts: &UiFonts,
    textures: &UiTextures,
    stats: &RunStats,
    upgrades: &ActiveUpgrades,
    draft: &PendingUpgradeDraft,
) {
    let header_tag = if draft.is_relic_draft {
        "CURSED RELIC VAULT".to_string()
    } else {
        format!("KINETIC AUGMENTATION · LEVEL {}", stats.level)
    };
    let title = if draft.draft_title.is_empty() {
        "SELECT AUGMENT"
    } else {
        draft.draft_title.as_str()
    };

    commands
        .spawn((
            LevelUpUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(16.0),
                padding: UiRect::all(Val::Px(32.0)),
                ..default()
            },
            BackgroundColor(BG_OVERLAY),
            GlobalZIndex(Z_MODAL),
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(header_tag),
                fonts.heading(14.0),
                TextColor(if draft.is_relic_draft {
                    ACCENT_GOLD
                } else {
                    ACCENT_AMBER
                }),
            ));
            root.spawn((
                Text::new(title),
                fonts.display(42.0),
                TextColor(TEXT_PRIMARY),
            ));
            let card_w = if draft.choices.len() >= 4 {
                268.0
            } else {
                316.0
            };
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(if draft.choices.len() >= 4 { 16.0 } else { 22.0 }),
                margin: UiRect::top(Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Stretch,
                ..default()
            })
            .with_children(|row| {
                for (idx, &id) in draft.choices.iter().enumerate() {
                    let rarity = id.rarity();
                    let cur = upgrades.count(id);
                    let accent = rarity_color(rarity);
                    let cta = if draft.is_relic_draft {
                        ACCENT_GOLD
                    } else {
                        ACCENT_AMBER
                    };

                    row.spawn((
                        UiSlideIn::from_offset(Vec2::new(0.0, 24.0), idx as f32 * 0.04),
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(8.0),
                            align_items: AlignItems::Stretch,
                            ..default()
                        },
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            UiAction::PickUpgrade(idx),
                            Node {
                                width: Val::Px(card_w),
                                min_height: Val::Px(300.0),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                padding: UiRect::all(Val::Px(24.0)),
                                border: UiRect::top(Val::Px(1.0)),
                                ..default()
                            },
                            panel_image(textures),
                            UiButtonColors {
                                hover_border: BorderColor::all(accent),
                                ..UiButtonColors::new(Color::NONE, BorderColor::all(Color::NONE))
                            }
                            .components(),
                        ))
                        .with_children(|card| {
                            card.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(12.0),
                                ..default()
                            })
                            .with_children(|top| {
                                // 1. Category Tag + Tier
                                top.spawn(Node {
                                    width: Val::Percent(100.0),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|hdr| {
                                    hdr.spawn(Node {
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(8.0),
                                        ..default()
                                    })
                                    .with_children(|tag| {
                                        tag.spawn((
                                            Node {
                                                width: Val::Px(20.0),
                                                height: Val::Px(2.0),
                                                ..default()
                                            },
                                            BackgroundColor(accent),
                                        ));
                                        tag.spawn((
                                            Text::new(rarity.label()),
                                            fonts.heading(13.0),
                                            TextColor(accent),
                                        ));
                                    });
                                    hdr.spawn((
                                        Text::new(format!("T{} → T{}", cur, cur + 1)),
                                        fonts.heading(13.0),
                                        TextColor(TEXT_MUTED),
                                    ));
                                });

                                // 2. Bold Title
                                top.spawn((
                                    Text::new(id.name()),
                                    fonts.display(24.0),
                                    TextColor(TEXT_PRIMARY),
                                ));

                                // 3. Concise 1-line Stat Impact
                                top.spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                        border: UiRect::vertical(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BorderColor::all(LINE_HAIR),
                                ))
                                .with_children(|pill| {
                                    pill.spawn((
                                        Text::new(id.stat_delta()),
                                        fonts.heading(14.0),
                                        TextColor(accent),
                                    ));
                                });

                                top.spawn((
                                    Text::new(id.description()),
                                    fonts.body(14.0),
                                    TextColor(TEXT_MUTED),
                                ));
                            });

                            card.spawn((
                                Pickable::IGNORE,
                                Node {
                                    width: Val::Percent(100.0),
                                    height: Val::Px(40.0),
                                    padding: UiRect::horizontal(Val::Px(10.0)),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    margin: UiRect::top(Val::Px(16.0)),
                                    ..default()
                                },
                                BackgroundColor(cta),
                            ))
                            .with_children(|footer| {
                                footer.spawn((
                                    Pickable::IGNORE,
                                    Text::new("INSTALL"),
                                    fonts.display(16.0),
                                    TextColor(OBSIDIAN),
                                ));
                                spawn_keycap(footer, fonts, textures, &(idx + 1).to_string());
                            });
                        });

                        // Subtle Banish Button underneath
                        let banish_lbl = if draft.banishes_remaining > 0 {
                            format!("BANISH  ({} LEFT)", draft.banishes_remaining)
                        } else {
                            "NO BANISHES".into()
                        };
                        spawn_compact_btn(
                            slot,
                            fonts,
                            &banish_lbl,
                            UiAction::BanishUpgrade(idx),
                            Val::Percent(100.0),
                            if draft.banishes_remaining > 0 {
                                ACCENT_CRIMSON
                            } else {
                                TEXT_MUTED
                            },
                            false,
                        );
                    });
                }
            });

            // Reroll Action Bar
            root.spawn(Node {
                margin: UiRect::top(Val::Px(10.0)),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|bar| {
                let reroll_label = if draft.rerolls_remaining > 0 {
                    format!("REROLL DRAFT  ·  {} LEFT", draft.rerolls_remaining)
                } else {
                    "NO REROLLS REMAINING".into()
                };
                spawn_action_button(
                    bar,
                    fonts,
                    &reroll_label,
                    UiAction::RerollDraft,
                    Val::Px(300.0),
                    if draft.rerolls_remaining > 0 {
                        ACCENT_AMBER
                    } else {
                        TEXT_MUTED
                    },
                    false,
                )
                .with_children(|button| spawn_keycap(button, fonts, textures, "R"));
            });
        });
}

fn spawn_forge_ui(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    stats: Res<RunStats>,
    records: Res<PlayerRecords>,
) {
    build_forge_ui(&mut commands, &fonts, &textures, &stats, &records);
}

fn forge_offer(action: ForgePurchaseAction, discount: f32, scrap: u32) -> (u32, bool, Color) {
    let cost = action.cost_with_discount(discount);
    let affordable = scrap >= cost;
    let accent = if matches!(action, ForgePurchaseAction::BuyCursedRelic) {
        ACCENT_GOLD
    } else if affordable {
        ACCENT_AMBER
    } else {
        TEXT_MUTED
    };
    (cost, affordable, accent)
}

fn forge_header(stats: &RunStats, discount: f32) -> String {
    let discount_pct = ((1.0 - discount) * 100.0).round().max(0.0) as i32;
    format!(
        "SANCTUARY TERMINAL  ·  {}  ·  DISCOUNT -{discount_pct}%",
        stats.act.label()
    )
}

#[allow(clippy::type_complexity)]
fn refresh_forge_ui(
    stats: Res<RunStats>,
    records: Res<PlayerRecords>,
    mut text: Query<(&mut Text, &mut TextColor, Option<&ForgeText>)>,
    mut buttons: Query<(&UiAction, &mut UiButtonColors, &Children)>,
) {
    if !stats.is_changed() && !records.is_changed() {
        return;
    }
    let discount = records.forge_cost_mult();
    for (mut text, mut color, kind) in &mut text {
        match kind {
            Some(ForgeText::Discount) => set_text_str(&mut text, &forge_header(&stats, discount)),
            Some(ForgeText::Scrap) => set_text_str(&mut text, &stats.scrap_cells.to_string()),
            Some(ForgeText::Category(action)) => {
                let (_, _, accent) = forge_offer(*action, discount, stats.scrap_cells);
                set_text_color(&mut color, accent);
            }
            None => {}
        }
    }
    for (action, mut colors, children) in &mut buttons {
        let UiAction::ForgePurchase(action) = *action else {
            continue;
        };
        let (cost, affordable, _) = forge_offer(action, discount, stats.scrap_cells);
        let palette = UiButtonColors::row(affordable);
        colors.set_if_neq(palette);

        if let Some(&label) = children.first()
            && let Ok((mut text, mut color, _)) = text.get_mut(label)
        {
            set_text_str(&mut text, &format!("FORGE  ·  {cost} SCRAP"));
            set_text_color(
                &mut color,
                if affordable {
                    ACCENT_GOLD
                } else {
                    TEXT_PRIMARY
                },
            );
        }
    }
}

fn build_forge_ui(
    commands: &mut Commands,
    fonts: &UiFonts,
    textures: &UiTextures,
    stats: &RunStats,
    records: &PlayerRecords,
) {
    let discount_mult = records.forge_cost_mult();
    let actions = [
        (ForgePurchaseAction::UpgradeOwnedCard, "AUGMENT"),
        (ForgePurchaseAction::HullRepair, "INTEGRITY"),
        (ForgePurchaseAction::BuyCursedRelic, "RELIC VAULT"),
        (ForgePurchaseAction::RefillRerollsOverdrive, "KINETIC SURGE"),
    ];

    commands
        .spawn((
            ForgeUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_OVERLAY),
            GlobalZIndex(Z_MODAL),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(820.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(18.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    ..default()
                },
                UiSlideIn::from_offset(Vec2::new(0.0, 24.0), 0.0),
                panel_image(textures),
            ))
            .with_children(|panel| {
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::FlexEnd,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|l| {
                            l.spawn((
                                ForgeText::Discount,
                                Text::new(forge_header(stats, discount_mult)),
                                fonts.heading(13.0),
                                TextColor(ACCENT_AMBER),
                            ));
                            l.spawn((
                                Text::new("MID-RUN KINETIC FORGE"),
                                fonts.display(34.0),
                                TextColor(TEXT_PRIMARY),
                            ));
                        });
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexEnd,
                            row_gap: Val::Px(1.0),
                            ..default()
                        })
                        .with_children(|bank| {
                            bank.spawn((
                                Text::new("SCRAP CELLS"),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                            bank.spawn((
                                ForgeText::Scrap,
                                Text::new(stats.scrap_cells.to_string()),
                                fonts.display(32.0),
                                TextColor(ACCENT_GOLD),
                            ));
                        });
                    });

                spawn_divider(panel, 2.0);

                // 2x2 Grid of Structured Forge Cards
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                        column_gap: Val::Px(14.0),
                        row_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for (action, category) in actions {
                            let (cost, can_afford, accent) =
                                forge_offer(action, discount_mult, stats.scrap_cells);

                            grid.spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    justify_content: JustifyContent::SpaceBetween,
                                    row_gap: Val::Px(12.0),
                                    padding: UiRect::all(Val::Px(18.0)),
                                    border: UiRect::bottom(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(LINE_HAIR),
                            ))
                            .with_children(|card| {
                                card.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(5.0),
                                    ..default()
                                })
                                .with_children(|info| {
                                    info.spawn((
                                        ForgeText::Category(action),
                                        Text::new(category),
                                        fonts.heading(13.0),
                                        TextColor(accent),
                                    ));
                                    info.spawn((
                                        Text::new(action.title()),
                                        fonts.display(20.0),
                                        TextColor(TEXT_PRIMARY),
                                    ));
                                    info.spawn((
                                        Text::new(action.description()),
                                        fonts.body(14.0),
                                        TextColor(TEXT_MUTED),
                                    ));
                                });

                                spawn_compact_btn(
                                    card,
                                    fonts,
                                    &format!("FORGE  ·  {cost} SCRAP"),
                                    UiAction::ForgePurchase(action),
                                    Val::Percent(100.0),
                                    ACCENT_GOLD,
                                    can_afford,
                                );
                            });
                        }
                    });

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::FlexEnd,
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|ftr| {
                        spawn_action_button(
                            ftr,
                            fonts,
                            "RETURN TO SANCTUARY",
                            UiAction::CloseForge,
                            Val::Px(340.0),
                            TEXT_PRIMARY,
                            false,
                        )
                        .with_children(|btn| spawn_keycap(btn, fonts, textures, "ESC"));
                    });
            });
        });
}

fn spawn_summary_ui(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    state: Res<State<GameState>>,
    stats: Res<RunStats>,
    map_seed: Res<MapSeed>,
) {
    let victory = *state.get() == GameState::Victory;
    let (title, subtitle) = match (victory, cfg!(feature = "public_slice")) {
        (true, true) => ("ACT I COMPLETE", "ENDLESS MODE UNLOCKED"),
        (true, false) => ("VICTORY", "PROVING GROUND CONQUERED"),
        (false, _) => ("RUN TERMINATED", "INTEGRITY DEPLETED"),
    };
    let accent = if victory { ACCENT_GOLD } else { ACCENT_CRIMSON };
    let best_rank = StyleRank::from_index(stats.best_style_rank);

    commands
        .spawn((
            SummaryUiRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BG_OVERLAY),
            GlobalZIndex(Z_MODAL),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(640.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(16.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    ..default()
                },
                UiSlideIn::from_offset(Vec2::new(0.0, 24.0), 0.0),
                panel_image(&textures),
            ))
            .with_children(|panel| {
                // Header + Peak Style Badge
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(3.0),
                            ..default()
                        })
                        .with_children(|l| {
                            l.spawn((
                                Text::new(format!(
                                    "{}  ·  {}  ·  #{}",
                                    subtitle,
                                    stats.difficulty.label(),
                                    map_seed.short_hex()
                                )),
                                fonts.heading(13.0),
                                TextColor(accent),
                            ));
                            l.spawn((
                                Text::new(title),
                                fonts.display(46.0),
                                TextColor(TEXT_PRIMARY),
                            ));
                            let mode_tag = if let Some(ch) = stats.challenge {
                                format!("{}  ·  {}", stats.character.name(), ch.name())
                            } else {
                                format!(
                                    "{}  ·  {}  ·  OC-{}  ·  x{:.2}",
                                    stats.character.name(),
                                    stats.act.label(),
                                    stats.overclock_tier,
                                    stats.mutator_score_mult
                                )
                            };
                            l.spawn((
                                Text::new(mode_tag),
                                fonts.body(14.0),
                                TextColor(TEXT_MUTED),
                            ));
                        });
                        hdr.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexEnd,
                            row_gap: Val::Px(2.0),
                            ..default()
                        })
                        .with_children(|b| {
                            b.spawn((
                                Text::new("PEAK STYLE"),
                                fonts.heading(13.0),
                                TextColor(TEXT_MUTED),
                            ));
                            b.spawn((
                                Text::new(best_rank.badge()),
                                fonts.display(46.0),
                                TextColor(style_rank_color(best_rank)),
                            ));
                        });
                    });

                spawn_divider(panel, 2.0);

                // Crisp 2-column Stat Grid
                let score_str = if stats.new_best_score {
                    format!("{}  NEW BEST", stats.score)
                } else {
                    format!("{}", stats.score)
                };
                let chain_str = if stats.new_best_chain {
                    format!("x{}  NEW BEST", stats.max_chain)
                } else {
                    format!("x{}", stats.max_chain)
                };
                let time_str = if stats.new_best_time {
                    format!("{}  NEW BEST", format_time(stats.elapsed_secs))
                } else {
                    format_time(stats.elapsed_secs)
                };

                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                        column_gap: Val::Px(10.0),
                        row_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        spawn_stat_tile(grid, &fonts, "FINAL SCORE", &score_str, ACCENT_AMBER);
                        spawn_stat_tile(
                            grid,
                            &fonts,
                            "KINETIC CORES EARNED",
                            &format!("+{}", stats.cores_earned),
                            ACCENT_GOLD,
                        );
                        spawn_stat_tile(
                            grid,
                            &fonts,
                            "WAVE REACHED",
                            &format!("WAVE {:02}", stats.wave),
                            TEXT_PRIMARY,
                        );
                        spawn_stat_tile(grid, &fonts, "SURVIVAL TIME", &time_str, TEXT_PRIMARY);
                        spawn_stat_tile(
                            grid,
                            &fonts,
                            "SHATTERS / BOSSES",
                            &format!("{}  ·  {}", stats.kills, stats.bosses_defeated),
                            TEXT_PRIMARY,
                        );
                        spawn_stat_tile(
                            grid,
                            &fonts,
                            "MAX CHAIN / PARRIES",
                            &format!("{}  ·  {}", chain_str, stats.parries),
                            ACCENT_AMBER,
                        );
                    });

                if !stats.newly_unlocked_milestones.is_empty() {
                    let joined = stats.newly_unlocked_milestones.join("  ·  ");
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                                border: UiRect::bottom(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(BG_SURFACE_ACTIVE),
                            BorderColor::all(LINE_HAIR),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new(format!("MILESTONE UNLOCKED:  {joined}")),
                                fonts.heading(14.0),
                                TextColor(ACCENT_GOLD),
                            ));
                        });
                }

                spawn_divider(panel, 2.0);

                // Clear Primary / Secondary Action Hierarchy
                panel
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|btns| {
                        if victory {
                            spawn_action_button(
                                btns,
                                &fonts,
                                "CONTINUE ENDLESS OVERDRIVE",
                                UiAction::ContinueEndless,
                                Val::Percent(100.0),
                                ACCENT_GOLD,
                                true,
                            );
                        }
                        spawn_action_button(
                            btns,
                            &fonts,
                            "REDEPLOY",
                            UiAction::Restart,
                            Val::Percent(100.0),
                            if victory { ACCENT_GOLD } else { ACCENT_AMBER },
                            true,
                        )
                        .with_children(|btn| spawn_keycap(btn, &fonts, &textures, "R"));
                        spawn_action_button(
                            btns,
                            &fonts,
                            "MAIN MENU",
                            UiAction::MainMenu,
                            Val::Percent(100.0),
                            TEXT_MUTED,
                            false,
                        );
                    });
            });
        });
}

// =============================================================================
// PASS 3: CONTEXTUAL RIGHT-SIDE PANELS (MAIN MENU) & PAUSE SUB-MODALS
// =============================================================================
#[allow(clippy::too_many_arguments)]
fn rebuild_subpanel_on_change(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    textures: Res<UiTextures>,
    state: Res<State<GameState>>,
    subpanel: Res<MenuSubpanel>,
    tabs: Res<MenuTabState>,
    codex_view: Res<CodexViewState>,
    settings: Res<UserSettings>,
    records: Res<PlayerRecords>,
    selected_diff: Res<SelectedDifficulty>,
    selected_char: Res<SelectedCharacter>,
    selected_mod: Res<SelectedGauntletMod>,
    selected_oc: Res<SelectedOverclock>,
    mutators: Res<RunMutators>,
    existing: Query<Entity, With<SubpanelOverlayRoot>>,
    bodies: Query<(&DrawerBody, &ScrollPosition)>,
) {
    let records_changed = records.is_changed()
        && matches!(
            *subpanel,
            MenuSubpanel::Loadout | MenuSubpanel::OverclockMods | MenuSubpanel::CodexStats
        );
    if !subpanel.is_changed() && !tabs.is_changed() && !records_changed {
        return;
    }
    if *subpanel == MenuSubpanel::None && existing.is_empty() {
        return;
    }
    let position = if tabs.is_changed() {
        ScrollPosition::default()
    } else {
        bodies
            .single()
            .ok()
            .filter(|(body, _)| body.0 == *subpanel)
            .map_or_else(ScrollPosition::default, |(_, position)| position.clone())
    };
    for e in &existing {
        commands.entity(e).try_despawn();
    }

    let in_menu = *state.get() == GameState::MainMenu;
    match *subpanel {
        MenuSubpanel::None => {}
        MenuSubpanel::Loadout => spawn_loadout_panel(
            &mut commands,
            &fonts,
            &textures,
            &records,
            selected_char.0,
            selected_mod.0,
            tabs.loadout_armory,
            position,
        ),
        MenuSubpanel::OverclockMods => spawn_overclock_panel(
            &mut commands,
            &fonts,
            &textures,
            &records,
            selected_diff.0,
            selected_oc.0,
            &mutators,
            tabs.overclock_challenges,
            position,
        ),
        MenuSubpanel::CodexStats => spawn_codex_stats_panel(
            &mut commands,
            &fonts,
            &textures,
            &records,
            *codex_view,
            tabs.codex_stats_view,
            position,
        ),
        MenuSubpanel::Settings => spawn_settings_panel(
            &mut commands,
            &fonts,
            &textures,
            &settings,
            in_menu,
            in_menu && tabs.settings_controls_view,
            position,
        ),
        MenuSubpanel::Controls => spawn_settings_panel(
            &mut commands,
            &fonts,
            &textures,
            &settings,
            in_menu,
            true,
            position,
        ),
    }
}

fn spawn_menu_drawer_shell(
    commands: &mut Commands,
    textures: &UiTextures,
    width: f32,
    centered: bool,
    z_index: i32,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    if centered {
        commands
            .spawn((
                SubpanelOverlayRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(BG_OVERLAY),
                GlobalZIndex(z_index),
            ))
            .with_children(|root| {
                root.spawn((
                    Node {
                        width: Val::Px(width),
                        max_width: Val::Vw(94.0),
                        max_height: Val::Vh(90.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(16.0),
                        padding: UiRect::all(Val::Px(28.0)),
                        ..default()
                    },
                    UiSlideIn::from_offset(Vec2::new(0.0, 24.0), 0.0),
                    panel_image(textures),
                ))
                .with_children(build);
            });
    } else {
        // Right-side contextual panel anchored cleanly over the live 3D arena
        commands
            .spawn((
                SubpanelOverlayRoot,
                UiSlideIn::from_offset(Vec2::new(24.0, 0.0), 0.0),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(48.0),
                    top: Val::Px(36.0),
                    bottom: Val::Px(36.0),
                    width: Val::Px(width),
                    max_width: Val::Vw(62.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                GlobalZIndex(z_index),
            ))
            .with_children(|anchor| {
                anchor
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            max_height: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(16.0),
                            padding: UiRect::all(Val::Px(26.0)),
                            ..default()
                        },
                        panel_image(textures),
                    ))
                    .with_children(build);
            });
    }
}

fn spawn_drawer_body<'a>(
    panel: &'a mut ChildSpawnerCommands,
    subpanel: MenuSubpanel,
    position: ScrollPosition,
) -> ChildSpawnerCommands<'a> {
    let viewport = panel
        .spawn((
            DrawerBody(subpanel),
            ScrollArea,
            position,
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ))
        .id();
    let content = panel
        .commands()
        .spawn((
            ChildOf(viewport),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                row_gap: Val::Px(16.0),
                ..default()
            },
        ))
        .id();
    ChildSpawnerCommands::new(panel.commands(), content)
}

fn mutator_button_colors(active: bool) -> UiButtonColors {
    UiButtonColors::new(
        if active {
            BG_SURFACE_DANGER
        } else {
            Color::NONE
        },
        BorderColor::all(LINE_HAIR),
    )
}

fn mutator_label(mutator: MutatorKind, unlocked: bool, active: bool) -> String {
    let label = mutator.label();
    if !unlocked {
        format!("{label}  [LOCKED]")
    } else if active {
        format!("{label}  [ACTIVE]")
    } else {
        label.to_string()
    }
}

fn heat_summary(mutators: &RunMutators) -> String {
    format!(
        "ACTIVE HEAT: {}   ·   SCORE x{:.2}   ·   CORES x{:.2}",
        mutators.active_count(),
        mutators.score_multiplier(),
        mutators.core_multiplier()
    )
}

#[allow(clippy::too_many_arguments)]
fn spawn_loadout_panel(
    commands: &mut Commands,
    fonts: &UiFonts,
    textures: &UiTextures,
    records: &PlayerRecords,
    selected_char: CharacterId,
    selected_mod: GauntletModId,
    show_armory: bool,
    position: ScrollPosition,
) {
    spawn_menu_drawer_shell(commands, textures, 760.0, false, Z_MODAL + 1, |panel| {
        // Header + Cores + Close
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|l| {
                    l.spawn((
                        Text::new("OPERATIVE CONFIGURATION"),
                        fonts.heading(13.0),
                        TextColor(ACCENT_AMBER),
                    ));
                    l.spawn((
                        Text::new("LOADOUT & ARMORY"),
                        fonts.display(30.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
                hdr.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(14.0),
                    ..default()
                })
                .with_children(|r| {
                    r.spawn((
                        Text::new(format!("CORES  {}", records.kinetic_cores)),
                        fonts.display(22.0),
                        TextColor(ACCENT_GOLD),
                    ));
                    spawn_compact_btn(
                        r,
                        fonts,
                        "CLOSE",
                        UiAction::CloseSubpanel,
                        Val::Px(120.0),
                        TEXT_MUTED,
                        false,
                    )
                    .with_children(|btn| spawn_keycap(btn, fonts, textures, "ESC"));
                });
            });

        // Clean 2-tab bar
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(8.0),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            })
            .with_children(|tabs| {
                spawn_tab_btn(
                    tabs,
                    fonts,
                    "RIGS & GAUNTLET MODS",
                    UiAction::SetLoadoutArmory(false),
                    !show_armory,
                );
                spawn_tab_btn(
                    tabs,
                    fonts,
                    "PERMANENT FORGE (14)",
                    UiAction::SetLoadoutArmory(true),
                    show_armory,
                );
            });

        let panel = &mut spawn_drawer_body(panel, MenuSubpanel::Loadout, position);
        if !show_armory {
            // Section 1: 6 Operative Rigs
            panel.spawn((
                Text::new("OPERATIVE RIG"),
                fonts.heading(14.0),
                TextColor(TEXT_MUTED),
            ));
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(3, 1.0),
                    column_gap: Val::Px(8.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|grid| {
                    for ch in CharacterId::ALL {
                        let unlocked = records.is_character_unlocked(ch);
                        let active = ch == selected_char;
                        let cost = ch.unlock_cost();
                        let mastery = records.character_record(ch).highest_overclock_cleared;
                        let tag = if !unlocked {
                            format!("UNLOCK {}C", cost)
                        } else if mastery >= 0 {
                            format!("OC-{}", mastery)
                        } else {
                            ch.role_tag().to_string()
                        };

                        grid.spawn((
                            if unlocked {
                                UiAction::SelectCharacter(ch)
                            } else {
                                UiAction::UnlockCharacter(ch)
                            },
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(3.0),
                                padding: UiRect::axes(Val::Px(14.0), Val::Px(11.0)),
                                border: UiRect::bottom(Val::Px(1.0)),
                                ..default()
                            },
                            UiButtonColors::row(active).components(),
                        ))
                        .with_children(|card| {
                            card.spawn((
                                Pickable::IGNORE,
                                Text::new(ch.name()),
                                fonts.display(19.0),
                                TextColor(if active {
                                    ACCENT_AMBER
                                } else if unlocked {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                }),
                            ));
                            card.spawn((
                                Pickable::IGNORE,
                                Text::new(tag),
                                fonts.heading(13.0),
                                TextColor(if !unlocked || mastery >= 0 {
                                    ACCENT_GOLD
                                } else {
                                    TEXT_MUTED
                                }),
                            ));
                        });
                    }
                });

            // Selected Rig Summary Banner
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)),
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(LINE_HAIR),
                ))
                .with_children(|info| {
                    info.spawn((
                        DrawerSelectionText::RigStats,
                        Text::new(selected_char.stats_summary()),
                        fonts.body(14.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                    info.spawn((
                        DrawerSelectionText::RigRecord,
                        Text::new(format_character_record(records, selected_char)),
                        fonts.heading(13.0),
                        TextColor(ACCENT_GOLD),
                    ));
                });

            // Section 2: Gauntlet Loadout Mods
            panel.spawn((
                Text::new("GAUNTLET LOADOUT MOD"),
                fonts.heading(14.0),
                TextColor(TEXT_MUTED),
            ));
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    for m in GauntletModId::ALL {
                        let unlocked = records.is_gauntlet_mod_unlocked(m);
                        let active = m == selected_mod;
                        let lbl = if unlocked {
                            m.short_label().to_string()
                        } else {
                            format!("{} [LOCKED]", m.short_label())
                        };
                        spawn_compact_btn(
                            row,
                            fonts,
                            &lbl,
                            UiAction::SelectGauntletMod(m),
                            Val::Percent(24.0),
                            ACCENT_AMBER,
                            active,
                        );
                    }
                });
            panel.spawn((
                DrawerSelectionText::GauntletMod,
                Text::new(selected_mod.description()),
                fonts.body(14.0),
                TextColor(TEXT_MUTED),
            ));
        } else {
            // 14 Permanent Meta-Forge Nodes in clean 2-column list
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                    column_gap: Val::Px(10.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|grid| {
                    for id in MetaUpgradeId::ALL {
                        let rank = records.meta_rank(id);
                        let max_rank = id.max_rank();
                        let maxed = rank >= max_rank;
                        let cost = id.cost_for_rank(rank);
                        let can_afford = !maxed && records.kinetic_cores >= cost;

                        grid.spawn((
                            Node {
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                border: UiRect::bottom(Val::Px(1.0)),
                                ..default()
                            },
                            BorderColor::all(LINE_HAIR),
                        ))
                        .with_children(|row| {
                            row.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                max_width: Val::Px(240.0),
                                ..default()
                            })
                            .with_children(|info| {
                                info.spawn((
                                    Text::new(format!("{}  ·  {rank}/{max_rank}", id.name())),
                                    fonts.heading(14.0),
                                    TextColor(if maxed { ACCENT_GOLD } else { TEXT_PRIMARY }),
                                ));
                                info.spawn((
                                    Text::new(id.bonus_desc()),
                                    fonts.body(13.0),
                                    TextColor(TEXT_MUTED),
                                ));
                            });

                            let lbl = if maxed {
                                "MAX".into()
                            } else {
                                format!("{cost}C")
                            };
                            spawn_compact_btn(
                                row,
                                fonts,
                                &lbl,
                                UiAction::BuyMetaUpgrade(id),
                                Val::Px(74.0),
                                if maxed {
                                    ACCENT_GOLD
                                } else if can_afford {
                                    ACCENT_AMBER
                                } else {
                                    TEXT_MUTED
                                },
                                false,
                            );
                        });
                    }
                });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_overclock_panel(
    commands: &mut Commands,
    fonts: &UiFonts,
    textures: &UiTextures,
    records: &PlayerRecords,
    selected_diff: Difficulty,
    selected_oc: u8,
    mutators: &RunMutators,
    show_challenges: bool,
    position: ScrollPosition,
) {
    spawn_menu_drawer_shell(commands, textures, 760.0, false, Z_MODAL + 1, |panel| {
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|l| {
                    l.spawn((
                        Text::new("DIFFICULTY SCALING & COMBAT TRIALS"),
                        fonts.heading(13.0),
                        TextColor(ACCENT_AMBER),
                    ));
                    l.spawn((
                        Text::new("OVERCLOCK & MODS"),
                        fonts.display(30.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
                spawn_compact_btn(
                    hdr,
                    fonts,
                    "CLOSE",
                    UiAction::CloseSubpanel,
                    Val::Px(120.0),
                    TEXT_MUTED,
                    false,
                )
                .with_children(|btn| spawn_keycap(btn, fonts, textures, "ESC"));
            });

        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(8.0),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            })
            .with_children(|tabs| {
                spawn_tab_btn(
                    tabs,
                    fonts,
                    "THREAT, OVERCLOCK & HEAT",
                    UiAction::SetOverclockChallenges(false),
                    !show_challenges,
                );
                spawn_tab_btn(
                    tabs,
                    fonts,
                    &format!(
                        "CHALLENGES ({}/{})",
                        records.completed_challenge_count(),
                        ChallengeId::ALL.len()
                    ),
                    UiAction::SetOverclockChallenges(true),
                    show_challenges,
                );
            });

        let panel = &mut spawn_drawer_body(panel, MenuSubpanel::OverclockMods, position);
        if !show_challenges {
            // Threat Tier
            panel.spawn((
                Text::new("THREAT TIER"),
                fonts.heading(14.0),
                TextColor(TEXT_MUTED),
            ));
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(3, 1.0),
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    for diff in Difficulty::ALL {
                        let active = diff == selected_diff;
                        spawn_compact_btn(
                            row,
                            fonts,
                            diff.label(),
                            UiAction::SelectDifficulty(diff),
                            Val::Auto,
                            difficulty_color(diff),
                            active,
                        );
                    }
                });
            panel.spawn((
                DrawerSelectionText::Difficulty,
                Text::new(selected_diff.subtitle()),
                fonts.body(14.0),
                TextColor(difficulty_color(selected_diff)),
            ));

            spawn_divider(panel, 2.0);

            // Overclock Ladder (OC 0-10)
            panel.spawn((
                Text::new(format!(
                    "OVERCLOCK LADDER  (UNLOCKED OC-{} / {})",
                    records.highest_overclock_unlocked, MAX_OVERCLOCK_TIER
                )),
                fonts.heading(14.0),
                TextColor(TEXT_MUTED),
            ));
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    spawn_compact_btn(
                        row,
                        fonts,
                        "-",
                        UiAction::AdjustOverclock(-1),
                        Val::Px(48.0),
                        ACCENT_AMBER,
                        false,
                    );
                    row.spawn((
                        Node {
                            flex_grow: 1.0,
                            height: Val::Px(40.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::bottom(Val::Px(1.0)),
                            ..default()
                        },
                        BorderColor::all(LINE_HAIR),
                    ))
                    .with_children(|box_node| {
                        box_node.spawn((
                            DrawerSelectionText::OverclockTier,
                            Text::new(SelectedOverclock::tier_name(selected_oc)),
                            fonts.heading(16.0),
                            TextColor(if selected_oc > 0 {
                                ACCENT_AMBER
                            } else {
                                TEXT_PRIMARY
                            }),
                        ));
                    });
                    spawn_compact_btn(
                        row,
                        fonts,
                        "+",
                        UiAction::AdjustOverclock(1),
                        Val::Px(48.0),
                        ACCENT_AMBER,
                        false,
                    );
                });
            panel.spawn((
                DrawerSelectionText::OverclockDescription,
                Text::new(SelectedOverclock::tier_desc(selected_oc)),
                fonts.body(14.0),
                TextColor(if selected_oc > 0 {
                    ACCENT_AMBER
                } else {
                    TEXT_MUTED
                }),
            ));

            spawn_divider(panel, 2.0);

            // Heat Mutators
            panel.spawn((
                Text::new("HEAT MUTATORS"),
                fonts.heading(14.0),
                TextColor(TEXT_MUTED),
            ));
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                    column_gap: Val::Px(10.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|grid| {
                    for m in MutatorKind::ALL {
                        let unlocked = records.is_mutator_unlocked(m);
                        let on = unlocked && mutators.is_enabled(m);
                        let lbl = mutator_label(m, unlocked, on);
                        grid.spawn((
                            UiAction::ToggleMutator(m),
                            Node {
                                height: Val::Px(40.0),
                                justify_content: JustifyContent::FlexStart,
                                align_items: AlignItems::Center,
                                padding: UiRect::horizontal(Val::Px(14.0)),
                                border: UiRect::bottom(Val::Px(1.0)),
                                ..default()
                            },
                            mutator_button_colors(on).components(),
                        ))
                        .with_children(|chip| {
                            chip.spawn((
                                Pickable::IGNORE,
                                Text::new(lbl),
                                fonts.heading(14.0),
                                TextColor(if on {
                                    ACCENT_AMBER
                                } else if unlocked {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                }),
                            ));
                        });
                    }
                });
            panel.spawn((
                DrawerSelectionText::HeatSummary,
                Text::new(heat_summary(mutators)),
                fonts.heading(14.0),
                TextColor(if mutators.active_count() > 0 {
                    ACCENT_CRIMSON
                } else {
                    TEXT_MUTED
                }),
            ));
        } else {
            // 8 Challenge Trials
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                    column_gap: Val::Px(10.0),
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|grid| {
                    for &ch in ChallengeId::ALL {
                        let done = records.is_challenge_completed(ch);
                        grid.spawn((
                            Node {
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                padding: UiRect::all(Val::Px(14.0)),
                                border: UiRect::bottom(Val::Px(1.0)),
                                ..default()
                            },
                            BorderColor::all(LINE_HAIR),
                        ))
                        .with_children(|card| {
                            card.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(3.0),
                                max_width: Val::Px(225.0),
                                ..default()
                            })
                            .with_children(|info| {
                                info.spawn((
                                    Text::new(if done {
                                        format!("{}  [CLEARED]", ch.name())
                                    } else {
                                        format!("{}  +{}C", ch.name(), ch.core_reward())
                                    }),
                                    fonts.heading(14.0),
                                    TextColor(if done { ACCENT_GOLD } else { TEXT_PRIMARY }),
                                ));
                                info.spawn((
                                    Text::new(ch.rules()),
                                    fonts.body(13.0),
                                    TextColor(TEXT_MUTED),
                                ));
                            });

                            spawn_compact_btn(
                                card,
                                fonts,
                                "DEPLOY",
                                UiAction::StartChallenge(ch),
                                Val::Px(84.0),
                                ACCENT_AMBER,
                                !done,
                            );
                        });
                    }
                });
        }
    });
}

fn spawn_codex_stats_panel(
    commands: &mut Commands,
    fonts: &UiFonts,
    textures: &UiTextures,
    records: &PlayerRecords,
    view: CodexViewState,
    show_stats: bool,
    position: ScrollPosition,
) {
    let unlocked_total = records.unlocked_milestone_count();
    let best_rank = StyleRank::from_index(records.best_style_rank);

    spawn_menu_drawer_shell(commands, textures, 780.0, false, Z_MODAL + 1, |panel| {
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|l| {
                    l.spawn((
                        Text::new("PROGRESSION & TELEMETRY"),
                        fonts.heading(13.0),
                        TextColor(ACCENT_AMBER),
                    ));
                    l.spawn((
                        Text::new("CODEX & CAREER STATS"),
                        fonts.display(30.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
                spawn_compact_btn(
                    hdr,
                    fonts,
                    "CLOSE",
                    UiAction::CloseSubpanel,
                    Val::Px(120.0),
                    TEXT_MUTED,
                    false,
                )
                .with_children(|btn| spawn_keycap(btn, fonts, textures, "ESC"));
            });

        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(8.0),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            })
            .with_children(|tabs| {
                spawn_tab_btn(
                    tabs,
                    fonts,
                    &format!("CODEX ({unlocked_total}/{})", CodexMilestoneId::COUNT),
                    UiAction::SetCodexStatsView(false),
                    !show_stats,
                );
                spawn_tab_btn(
                    tabs,
                    fonts,
                    "CAREER STATS",
                    UiAction::SetCodexStatsView(true),
                    show_stats,
                );
            });

        let panel = &mut spawn_drawer_body(panel, MenuSubpanel::CodexStats, position);
        if show_stats {
            // Career Telemetry Grid
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::flex(3, 1.0),
                    column_gap: Val::Px(12.0),
                    row_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|grid| {
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "PEAK STYLE RANK",
                        best_rank.badge(),
                        style_rank_color(best_rank),
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "KINETIC CORES",
                        &format!("{}", records.kinetic_cores),
                        ACCENT_GOLD,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "OVERCLOCK UNLOCKED",
                        &format!("OC-{} / {}", records.highest_overclock_unlocked, MAX_OVERCLOCK_TIER),
                        ACCENT_AMBER,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "BEST SCORE",
                        &format!("{}", records.best_score),
                        ACCENT_AMBER,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "MAX CHAIN",
                        &format!("x{}", records.max_chain),
                        TEXT_PRIMARY,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "BEST SURVIVAL",
                        &format_time(records.best_time_secs),
                        TEXT_PRIMARY,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "TOTAL SHATTERS",
                        &format!("{}", records.total_kills),
                        TEXT_PRIMARY,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "BOSSES SLAIN",
                        &format!("{}", records.bosses_defeated),
                        ACCENT_CRIMSON,
                    );
                    spawn_stat_tile(
                        grid,
                        fonts,
                        "ARENAS CLEARED",
                        &format!("{}", records.runs_completed),
                        ACCENT_GOLD,
                    );
                });
        } else {
            // Codex Milestones with Category Filters + Paging
            let (page, total_pages) = view.pagination();

            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|filters| {
                    let defs = [
                        (None, "ALL"),
                        (Some(CodexCategory::Upgrades), "UPGRADES"),
                        (Some(CodexCategory::Relics), "RELICS"),
                        (Some(CodexCategory::ModsAndMutators), "MODS & HEAT"),
                        (Some(CodexCategory::Mastery), "MASTERY"),
                    ];
                    for (cat, lbl) in defs {
                        spawn_compact_btn(
                            filters,
                            fonts,
                            lbl,
                            UiAction::SetCodexFilter(cat),
                            Val::Percent(19.2),
                            ACCENT_AMBER,
                            view.filter == cat,
                        );
                    }
                });

            panel
                .spawn((
                    CodexMilestoneGrid,
                    Node {
                        width: Val::Percent(100.0),
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::flex(2, 1.0),
                        column_gap: Val::Px(10.0),
                        row_gap: Val::Px(8.0),
                        ..default()
                    },
                ))
                .with_children(|grid| spawn_codex_milestones(grid, fonts, records, view));

            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|ftr| {
                    spawn_compact_btn(
                        ftr,
                        fonts,
                        "PREV",
                        UiAction::CodexPage(-1),
                        Val::Px(96.0),
                        ACCENT_AMBER,
                        false,
                    );
                    ftr.spawn((
                        CodexPageText,
                        Text::new(format!("PAGE {} / {}", page + 1, total_pages)),
                        fonts.heading(14.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                    spawn_compact_btn(
                        ftr,
                        fonts,
                        "NEXT",
                        UiAction::CodexPage(1),
                        Val::Px(96.0),
                        ACCENT_AMBER,
                        false,
                    );
                });
        }
    });
}

fn spawn_codex_milestones(
    grid: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    records: &PlayerRecords,
    view: CodexViewState,
) {
    let (page, _) = view.pagination();
    for m in view
        .milestones()
        .skip(page * CodexViewState::PER_PAGE)
        .take(CodexViewState::PER_PAGE)
    {
        let unlocked = records.is_milestone_unlocked(m);
        grid.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(10.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(LINE_HAIR),
        ))
        .with_children(|card| {
            card.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|top| {
                top.spawn((
                    Text::new(m.title()),
                    fonts.heading(14.0),
                    TextColor(if unlocked { ACCENT_GOLD } else { TEXT_PRIMARY }),
                ));
                top.spawn((
                    Text::new(if unlocked {
                        "UNLOCKED".into()
                    } else {
                        format!("+{}C", m.core_bonus())
                    }),
                    fonts.heading(13.0),
                    TextColor(ACCENT_GOLD),
                ));
            });
            card.spawn((
                Text::new(m.condition_desc()),
                fonts.body(13.0),
                TextColor(TEXT_MUTED),
            ));
            card.spawn((
                Text::new(format!("REWARD: {}", m.reward_label())),
                fonts.heading(13.0),
                TextColor(if unlocked { TEXT_PRIMARY } else { ACCENT_AMBER }),
            ));
        });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn refresh_codex_page(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    records: Res<PlayerRecords>,
    view: Res<CodexViewState>,
    grids: Query<Entity, With<CodexMilestoneGrid>>,
    mut page_text: Query<&mut Text, With<CodexPageText>>,
    mut filters: Query<(&UiAction, &mut UiButtonColors, &Children)>,
    mut label_colors: Query<&mut TextColor>,
) {
    if !view.is_changed() {
        return;
    }
    let Ok(grid) = grids.single() else {
        return;
    };

    commands
        .entity(grid)
        .despawn_children()
        .with_children(|cards| {
            spawn_codex_milestones(cards, &fonts, &records, *view);
        });
    if let Ok(mut text) = page_text.single_mut() {
        let (page, total_pages) = view.pagination();
        set_text_str(&mut text, &format!("PAGE {} / {}", page + 1, total_pages));
    }
    for (action, mut colors, children) in &mut filters {
        if let UiAction::SetCodexFilter(filter) = action {
            let active = *filter == view.filter;
            let palette = UiButtonColors::row(active);
            colors.set_if_neq(palette);
            if let Some(&child) = children.first()
                && let Ok(mut color) = label_colors.get_mut(child)
            {
                set_text_color(&mut color, if active { ACCENT_AMBER } else { TEXT_PRIMARY });
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn refresh_drawer_selection(
    records: Res<PlayerRecords>,
    character: Res<SelectedCharacter>,
    gauntlet_mod: Res<SelectedGauntletMod>,
    difficulty: Res<SelectedDifficulty>,
    overclock: Res<SelectedOverclock>,
    mutators: Res<RunMutators>,
    mut buttons: Query<(&UiAction, &mut UiButtonColors, &Children)>,
    mut text: Query<(
        &mut Text,
        &mut TextColor,
        Option<&DrawerSelectionText>,
        &ChildOf,
    )>,
    mut tier_border: Query<&mut BorderColor, Without<UiButtonColors>>,
) {
    if !(character.is_changed()
        || gauntlet_mod.is_changed()
        || difficulty.is_changed()
        || overclock.is_changed()
        || mutators.is_changed())
    {
        return;
    }

    for (action, mut colors, children) in &mut buttons {
        let mut label = None;
        let (palette, fg) = match *action {
            UiAction::SelectCharacter(id) | UiAction::UnlockCharacter(id)
                if character.is_changed() =>
            {
                let active = id == character.0;
                let unlocked = records.is_character_unlocked(id);
                let fg = if active {
                    ACCENT_AMBER
                } else if unlocked {
                    TEXT_PRIMARY
                } else {
                    TEXT_MUTED
                };
                (UiButtonColors::row(active), fg)
            }
            UiAction::SelectGauntletMod(id) if gauntlet_mod.is_changed() => {
                let active = id == gauntlet_mod.0;
                let fg = if active { ACCENT_AMBER } else { TEXT_PRIMARY };
                (UiButtonColors::row(active), fg)
            }
            UiAction::SelectDifficulty(id) if difficulty.is_changed() => {
                let active = id == difficulty.0;
                let accent = difficulty_color(id);
                (
                    UiButtonColors::row(active),
                    if active { accent } else { TEXT_PRIMARY },
                )
            }
            UiAction::ToggleMutator(id) if mutators.is_changed() => {
                let unlocked = records.is_mutator_unlocked(id);
                let active = unlocked && mutators.is_enabled(id);
                label = Some(mutator_label(id, unlocked, active));
                let fg = if active {
                    ACCENT_AMBER
                } else if unlocked {
                    TEXT_PRIMARY
                } else {
                    TEXT_MUTED
                };
                (mutator_button_colors(active), fg)
            }
            _ => continue,
        };
        colors.set_if_neq(palette);
        if let Some(&child) = children.first()
            && let Ok((mut text, mut text_color, _, _)) = text.get_mut(child)
        {
            set_text_color(&mut text_color, fg);
            if let Some(label) = label {
                set_text_str(&mut text, &label);
            }
        }
    }

    for (mut text, mut color, kind, parent) in &mut text {
        match kind {
            Some(DrawerSelectionText::RigStats) if character.is_changed() => {
                set_text_str(&mut text, character.0.stats_summary());
            }
            Some(DrawerSelectionText::RigRecord) if character.is_changed() => {
                set_text_str(&mut text, &format_character_record(&records, character.0));
            }
            Some(DrawerSelectionText::GauntletMod) if gauntlet_mod.is_changed() => {
                set_text_str(&mut text, gauntlet_mod.0.description());
            }
            Some(DrawerSelectionText::Difficulty) if difficulty.is_changed() => {
                set_text_str(&mut text, difficulty.0.subtitle());
                set_text_color(&mut color, difficulty_color(difficulty.0));
            }
            Some(DrawerSelectionText::OverclockTier) if overclock.is_changed() => {
                set_text_str(&mut text, SelectedOverclock::tier_name(overclock.0));
                let active = overclock.0 > 0;
                set_text_color(&mut color, if active { ACCENT_AMBER } else { TEXT_PRIMARY });
                if let Ok(mut border) = tier_border.get_mut(parent.parent()) {
                    border.bottom = if active { ACCENT_CRIMSON } else { LINE_HAIR };
                }
            }
            Some(DrawerSelectionText::OverclockDescription) if overclock.is_changed() => {
                set_text_str(&mut text, SelectedOverclock::tier_desc(overclock.0));
                set_text_color(
                    &mut color,
                    if overclock.0 > 0 {
                        ACCENT_AMBER
                    } else {
                        TEXT_MUTED
                    },
                );
            }
            Some(DrawerSelectionText::HeatSummary) if mutators.is_changed() => {
                set_text_str(&mut text, &heat_summary(&mutators));
                set_text_color(
                    &mut color,
                    if mutators.active_count() > 0 {
                        ACCENT_CRIMSON
                    } else {
                        TEXT_MUTED
                    },
                );
            }
            _ => {}
        }
    }
}

fn setting_ratio(settings: &UserSettings, field: SettingField) -> f32 {
    match field {
        SettingField::Sensitivity => {
            ((settings.mouse_sensitivity - 0.0005) / (0.0080 - 0.0005)).clamp(0.0, 1.0)
        }
        SettingField::Fov => ((settings.base_fov_deg - 85.0) / (120.0 - 85.0)).clamp(0.0, 1.0),
        SettingField::MasterVol => settings.master_volume.clamp(0.0, 1.0),
        SettingField::MusicVol => settings.music_volume.clamp(0.0, 1.0),
        SettingField::SfxVol => settings.sfx_volume.clamp(0.0, 1.0),
        SettingField::AmbienceVol => settings.ambience_volume.clamp(0.0, 1.0),
        _ => 1.0,
    }
}

fn setting_value_string(settings: &UserSettings, field: SettingField) -> String {
    let mut value = String::new();
    write_setting_value(&mut value, settings, field);
    value
}

fn write_setting_value(value: &mut String, settings: &UserSettings, field: SettingField) {
    use std::fmt::Write;

    value.clear();
    match field {
        SettingField::Sensitivity => {
            let _ = write!(value, "{:.4}", settings.mouse_sensitivity);
        }
        SettingField::Fov => {
            let _ = write!(value, "{:.0} DEG", settings.base_fov_deg);
        }
        SettingField::WindowMode => value.push_str(if settings.borderless_fullscreen {
            "BORDERLESS"
        } else {
            "WINDOWED"
        }),
        SettingField::Vsync => value.push_str(if settings.vsync {
            "ENABLED"
        } else {
            "DISABLED"
        }),
        SettingField::GraphicsQuality => value.push_str(settings.graphics_quality.label()),
        SettingField::ShadowQuality => value.push_str(settings.shadow_quality.label()),
        SettingField::BloomEnabled => value.push_str(if settings.bloom_enabled {
            "ENABLED"
        } else {
            "OFF"
        }),
        SettingField::AtmosphericFog => value.push_str(if settings.atmospheric_fog {
            "ENABLED"
        } else {
            "OFF"
        }),
        SettingField::AntiAliasing => value.push_str(settings.anti_aliasing.label()),
        SettingField::ParticleDensity => value.push_str(settings.particle_density.label()),
        SettingField::LightingQuality => value.push_str(settings.lighting_quality.label()),
        SettingField::TextureQuality => value.push_str(settings.texture_quality.label()),
        SettingField::RenderScale => {
            let _ = write!(value, "{}%", settings.render_scale_pct);
        }
        _ => {
            let _ = write!(value, "{:.0}%", setting_ratio(settings, field) * 100.0);
        }
    }
}

fn spawn_settings_panel(
    commands: &mut Commands,
    fonts: &UiFonts,
    textures: &UiTextures,
    settings: &UserSettings,
    docked_right: bool,
    show_controls: bool,
    position: ScrollPosition,
) {
    let subpanel = if !docked_right && show_controls {
        MenuSubpanel::Controls
    } else {
        MenuSubpanel::Settings
    };
    let z = if docked_right {
        Z_MODAL + 1
    } else {
        Z_SUBMODAL
    };
    spawn_menu_drawer_shell(commands, textures, 760.0, !docked_right, z, |panel| {
        panel
            .spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|l| {
                    l.spawn((
                        Text::new("CHANGES SAVE AUTOMATICALLY"),
                        fonts.heading(13.0),
                        TextColor(ACCENT_AMBER),
                    ));
                    l.spawn((
                        Text::new(if show_controls {
                            "COMBAT CONTROLS"
                        } else {
                            "SYSTEM SETTINGS"
                        }),
                        fonts.display(30.0),
                        TextColor(TEXT_PRIMARY),
                    ));
                });
                spawn_compact_btn(
                    hdr,
                    fonts,
                    "DONE",
                    UiAction::CloseSubpanel,
                    Val::Px(120.0),
                    ACCENT_AMBER,
                    true,
                )
                .with_children(|btn| spawn_keycap(btn, fonts, textures, "ESC"));
            });

        if docked_right {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    column_gap: Val::Px(8.0),
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..default()
                })
                .with_children(|tabs| {
                    spawn_tab_btn(
                        tabs,
                        fonts,
                        "VIDEO, INPUT & AUDIO",
                        UiAction::SetSettingsControlsView(false),
                        !show_controls,
                    );
                    spawn_tab_btn(
                        tabs,
                        fonts,
                        "COMBAT CONTROLS",
                        UiAction::SetSettingsControlsView(true),
                        show_controls,
                    );
                });
        }

        let panel = &mut spawn_drawer_body(panel, subpanel, position);
        if show_controls {
            let bindings = [
                ("WASD", "Move with zero inertia"),
                ("SPACE", "Jump or wall-kick near a wall"),
                ("LEFT SHIFT", "Dash in your movement direction"),
                ("LEFT CLICK", "Heavy strike, parry, or air dunk"),
                ("RIGHT CLICK", "Use Kinetic Grapple"),
                ("LEFT CTRL / C", "Meteor Slam while airborne"),
                ("Q", "Use your signature ability"),
                ("E / F / PUNCH", "Glory kill a staggered enemy"),
                ("E / PUNCH", "Open a supply cache or claim a relic"),
                ("E", "Accept a blood altar sacrifice"),
                ("G", "Trigger an elite ambush"),
                ("1–4", "Select an augment"),
                ("R", "Reroll the draft"),
                ("ESC", "Pause or resume"),
            ];
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                })
                .with_children(|list| {
                    for (k, desc) in bindings {
                        spawn_keybind_row(list, fonts, textures, k, desc);
                    }
                });
        } else {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    column_gap: Val::Px(28.0),
                    ..default()
                })
                .with_children(|cols| {
                    cols.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Percent(50.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Text::new("INPUT & DISPLAY"),
                            fonts.heading(14.0),
                            TextColor(ACCENT_AMBER),
                        ));
                        spawn_slider_row(left, fonts, "MOUSE SENSITIVITY", SettingField::Sensitivity, settings);
                        spawn_slider_row(left, fonts, "FIELD OF VIEW", SettingField::Fov, settings);
                        spawn_toggle_row(left, fonts, "WINDOW MODE", SettingField::WindowMode, settings);
                        spawn_toggle_row(left, fonts, "VSYNC", SettingField::Vsync, settings);
                        spawn_toggle_row(left, fonts, "GRAPHICS QUALITY", SettingField::GraphicsQuality, settings);
                        spawn_toggle_row(left, fonts, "SHADOWS", SettingField::ShadowQuality, settings);
                        spawn_toggle_row(left, fonts, "BLOOM", SettingField::BloomEnabled, settings);
                        spawn_toggle_row(left, fonts, "ATMOSPHERIC FOG", SettingField::AtmosphericFog, settings);
                        spawn_toggle_row(left, fonts, "ANTI-ALIASING", SettingField::AntiAliasing, settings);
                        spawn_toggle_row(left, fonts, "PARTICLES & GORE", SettingField::ParticleDensity, settings);
                        spawn_toggle_row(left, fonts, "LIGHTING", SettingField::LightingQuality, settings);
                        spawn_toggle_row(left, fonts, "TEXTURES", SettingField::TextureQuality, settings);
                        spawn_toggle_row(left, fonts, "RENDER SCALE", SettingField::RenderScale, settings);
                    });

                    cols.spawn(Node {
                        flex_grow: 1.0,
                        flex_basis: Val::Percent(50.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|right| {
                        right.spawn((
                            Text::new("AUDIO MIX"),
                            fonts.heading(14.0),
                            TextColor(ACCENT_AMBER),
                        ));
                        spawn_slider_row(right, fonts, "MASTER VOLUME", SettingField::MasterVol, settings);
                        spawn_slider_row(right, fonts, "MUSIC VOLUME", SettingField::MusicVol, settings);
                        spawn_slider_row(right, fonts, "SFX VOLUME", SettingField::SfxVol, settings);
                        spawn_slider_row(right, fonts, "AMBIENCE BED", SettingField::AmbienceVol, settings);
                    });
                });
        }
    });
}

fn spawn_slider_row(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    field: SettingField,
    settings: &UserSettings,
) {
    let ratio = setting_ratio(settings, field);
    let val_str = setting_value_string(settings, field);

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                padding: UiRect::bottom(Val::Px(8.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(LINE_HAIR),
        ))
        .with_children(|col| {
            col.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(label),
                    fonts.heading(13.0),
                    TextColor(TEXT_MUTED),
                ));
                hdr.spawn((
                    SettingValueText(field),
                    Text::new(val_str),
                    fonts.heading(15.0),
                    TextColor(TEXT_PRIMARY),
                ));
            });

            col.spawn(Node {
                width: Val::Percent(100.0),
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                spawn_compact_btn(
                    row,
                    fonts,
                    "-",
                    UiAction::AdjustSetting(field, -1),
                    Val::Px(38.0),
                    ACCENT_AMBER,
                    false,
                );
                row.spawn((
                    SettingSliderTrack(field),
                    RelativeCursorPosition::default(),
                    Node {
                        flex_grow: 1.0,
                        height: Val::Px(8.0),
                        ..default()
                    },
                    BackgroundColor(TRACK_BG),
                ))
                .with_children(|track| {
                    track.spawn((
                        SettingSliderFill(field),
                        Pickable::IGNORE,
                        Node {
                            width: Val::Percent(ratio * 100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(ACCENT_AMBER),
                    ));
                });
                spawn_compact_btn(
                    row,
                    fonts,
                    "+",
                    UiAction::AdjustSetting(field, 1),
                    Val::Px(38.0),
                    ACCENT_AMBER,
                    false,
                );
            });
        });
}

fn spawn_toggle_row(
    parent: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
    field: SettingField,
    settings: &UserSettings,
) {
    let val_str = setting_value_string(settings, field);
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                margin: UiRect::top(Val::Px(4.0)),
                padding: UiRect::bottom(Val::Px(6.0)),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(LINE_HAIR),
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                fonts.heading(13.0),
                TextColor(TEXT_MUTED),
            ));
            row.spawn((
                UiAction::ToggleSetting(field),
                Node {
                    width: Val::Px(150.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..default()
                },
                UiButtonColors::row(false).components(),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Pickable::IGNORE,
                    SettingValueText(field),
                    Text::new(val_str),
                    fonts.heading(14.0),
                    TextColor(TEXT_PRIMARY),
                ));
            });
        });
}

// =============================================================================
// INPUT & POINTER OBSERVERS
// =============================================================================
fn handle_escape_and_summary_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    showcase: Res<ShowcaseState>,
    mut next_state: ResMut<NextState<GameState>>,
    mut subpanel: ResMut<MenuSubpanel>,
    mut start_writer: MessageWriter<StartRunRequest>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        if showcase.is_showcase_active() {
            return;
        }
        if *subpanel != MenuSubpanel::None {
            *subpanel = MenuSubpanel::None;
            return;
        }
        match state.get() {
            GameState::Playing => next_state.set(GameState::Paused),
            GameState::Paused | GameState::Forge => next_state.set(GameState::Playing),
            _ => {}
        }
    }

    if keys.just_pressed(KeyCode::KeyR)
        && matches!(state.get(), GameState::GameOver | GameState::Victory)
    {
        start_writer.write(StartRunRequest {
            endless_continue: false,
        });
    }
}

fn on_ui_button_over(
    mut ev: On<PointerOver>,
    mut buttons: Query<&mut UiHoverMotion>,
    mut sfx: MessageWriter<PlaySfx>,
) {
    if let Ok(mut motion) = buttons.get_mut(ev.entity) {
        ev.propagate(false);
        if !motion.hovered {
            motion.hovered = true;
            sfx.write(PlaySfx::pitched(SfxKind::UiHover, 1.0, 0.30));
        }
    }
}

fn on_ui_button_out(mut ev: On<PointerOut>, mut buttons: Query<&mut UiHoverMotion>) {
    if let Ok(mut motion) = buttons.get_mut(ev.entity) {
        ev.propagate(false);
        if motion.hovered || motion.pressed {
            motion.hovered = false;
            motion.pressed = false;
        }
    }
}

fn on_ui_button_press(mut ev: On<PointerPress>, mut buttons: Query<&mut UiHoverMotion>) {
    if ev.button == PointerButton::Primary
        && let Ok(mut motion) = buttons.get_mut(ev.entity)
    {
        ev.propagate(false);
        if !motion.pressed {
            motion.pressed = true;
        }
    }
}

fn on_ui_button_release(mut ev: On<PointerRelease>, mut buttons: Query<&mut UiHoverMotion>) {
    if ev.button == PointerButton::Primary
        && let Ok(mut motion) = buttons.get_mut(ev.entity)
    {
        ev.propagate(false);
        if motion.pressed {
            motion.pressed = false;
        }
    }
}

fn blend_color(rest: Color, hover: Color, t: f32) -> Color {
    if t == 0.0 || rest == hover {
        rest
    } else if t == 1.0 {
        hover
    } else {
        rest.mix(&hover, t)
    }
}

#[allow(clippy::type_complexity)]
fn animate_buttons(
    time: Res<Time<Real>>,
    focus: Res<UiMenuFocus>,
    mut buttons: Query<(
        Entity,
        Ref<UiButtonColors>,
        &mut UiHoverMotion,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&Children>,
    )>,
    mut labels: Query<&mut UiTransform>,
) {
    let dt = time.delta_secs();
    for (entity, colors, mut motion, mut bg, mut border, children) in &mut buttons {
        let focused = focus.entity == Some(entity);
        let speed = if motion.hovered || focused {
            14.0
        } else {
            -9.0
        };
        let t = (motion.t + speed * dt).clamp(0.0, 1.0);
        if t == motion.t && !motion.is_changed() && !colors.is_changed() && !focus.is_changed() {
            continue;
        }
        if t != motion.t {
            motion.t = t;
        }
        let pressed = motion.pressed || (focused && focus.pressed);
        let fill = if pressed {
            colors.press_bg
        } else {
            blend_color(colors.rest_bg, colors.hover_bg, t)
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
        let (a, b, factor) = (
            colors.rest_border,
            colors.hover_border,
            if pressed { 1.0 } else { t },
        );
        let edge = BorderColor {
            left: blend_color(a.left, b.left, factor),
            right: blend_color(a.right, b.right, factor),
            top: blend_color(a.top, b.top, factor),
            bottom: blend_color(a.bottom, b.bottom, factor),
        };
        if *border != edge {
            *border = edge;
        }
        // Move the nav label inside the stationary hit area.
        if motion.slide_px != 0.0
            && let Some(label) = children.and_then(|children| children.first())
            && let Ok(mut transform) = labels.get_mut(*label)
        {
            let offset = Val2::new(Val::Px(motion.slide_px * t), Val::Px(0.0));
            if transform.translation != offset {
                transform.translation = offset;
            }
        }
    }
}

#[derive(SystemParam)]
struct UiClickParams<'w> {
    next_state: ResMut<'w, NextState<GameState>>,
    subpanel: ResMut<'w, MenuSubpanel>,
    tabs: ResMut<'w, MenuTabState>,
    codex_view: ResMut<'w, CodexViewState>,
    settings: ResMut<'w, UserSettings>,
    records: ResMut<'w, PlayerRecords>,
    selected_diff: ResMut<'w, SelectedDifficulty>,
    selected_char: ResMut<'w, SelectedCharacter>,
    selected_mod: ResMut<'w, SelectedGauntletMod>,
    selected_oc: ResMut<'w, SelectedOverclock>,
    selected_challenge: ResMut<'w, SelectedChallenge>,
    mutators: ResMut<'w, RunMutators>,
    start_writer: MessageWriter<'w, StartRunRequest>,
    forge_writer: MessageWriter<'w, ForgePurchaseAction>,
    upgrade_writer: MessageWriter<'w, SelectUpgradeMessage>,
    reroll_writer: MessageWriter<'w, RerollDraftMessage>,
    banish_writer: MessageWriter<'w, BanishUpgradeMessage>,
    sfx: MessageWriter<'w, PlaySfx>,
    exit: MessageWriter<'w, AppExit>,
}

fn on_ui_button_click(mut ev: On<PointerClick>, q: Query<&UiAction>, p: UiClickParams) {
    let Ok(&action) = q.get(ev.entity) else {
        return;
    };
    ev.propagate(false);
    dispatch_ui_action(action, p);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn navigate_menu(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<UiMenuFocus>,
    roots: Query<
        (Entity, Has<SubpanelOverlayRoot>),
        Or<(
            With<MainMenuRoot>,
            With<PauseUiRoot>,
            With<ForgeUiRoot>,
            With<SummaryUiRoot>,
            With<SubpanelOverlayRoot>,
        )>,
    >,
    stack: Res<UiStack>,
    parents: Query<&ChildOf>,
    buttons: Query<&UiAction>,
    mut p: UiClickParams,
) {
    let root = roots
        .iter()
        .max_by_key(|(_, overlay)| *overlay)
        .map(|(entity, _)| entity);
    if root != focus.root {
        *focus = UiMenuFocus { root, ..default() };
    } else if focus.entity.is_some_and(|entity| !buttons.contains(entity)) {
        focus.entity = None;
        focus.pressed = false;
    }
    let press = keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]);
    let held = keys.any_pressed([KeyCode::Enter, KeyCode::Space]);
    if focus.pressed && !held {
        focus.pressed = false;
    }
    let up = keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]);
    let down = keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]);
    let Some(root) = root.filter(|_| up || down || press) else {
        return;
    };
    let candidates = || {
        stack.uinodes.iter().copied().filter(|&entity| {
            buttons.contains(entity) && parents.iter_ancestors(entity).any(|parent| parent == root)
        })
    };
    let count = candidates().count();
    if count == 0 {
        return;
    }
    let index = match candidates().position(|entity| Some(entity) == focus.entity) {
        Some(index) if up => (index + count - 1) % count,
        Some(index) if down => (index + 1) % count,
        Some(index) => index,
        None if up => count - 1,
        None => focus.index.min(count - 1),
    };
    if let Some(entity) = candidates().nth(index) {
        if focus.entity != Some(entity) {
            p.sfx.write(PlaySfx::pitched(SfxKind::UiHover, 1.0, 0.30));
            commands.trigger(ScrollIntoView { entity });
        }
        focus.index = index;
        focus.entity = Some(entity);
        focus.pressed = press;
        if press && let Ok(&action) = buttons.get(entity) {
            dispatch_ui_action(action, p);
        }
    }
}

fn dispatch_ui_action(action: UiAction, mut p: UiClickParams) {
    p.sfx.write(PlaySfx::simple(SfxKind::UiClick));
    match action {
        UiAction::Play => {
            *p.subpanel = MenuSubpanel::None;
            p.selected_challenge.0 = None;
            p.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
        }
        UiAction::Restart => {
            *p.subpanel = MenuSubpanel::None;
            p.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
        }
        UiAction::ContinueEndless => {
            p.start_writer.write(StartRunRequest {
                endless_continue: true,
            });
        }
        UiAction::Resume | UiAction::CloseForge => {
            *p.subpanel = MenuSubpanel::None;
            p.next_state.set(GameState::Playing);
        }
        UiAction::ForgePurchase(act) => {
            p.forge_writer.write(act);
        }
        UiAction::ToggleNavPanel(target) => {
            if *p.subpanel == target {
                *p.subpanel = MenuSubpanel::None;
            } else {
                *p.subpanel = target;
            }
        }
        UiAction::OpenSettings => *p.subpanel = MenuSubpanel::Settings,
        UiAction::OpenControls => *p.subpanel = MenuSubpanel::Controls,
        UiAction::CloseSubpanel => *p.subpanel = MenuSubpanel::None,
        UiAction::SetLoadoutArmory(v) => {
            p.tabs
                .map_unchanged(|tabs| &mut tabs.loadout_armory)
                .set_if_neq(v);
        }
        UiAction::SetOverclockChallenges(v) => {
            p.tabs
                .map_unchanged(|tabs| &mut tabs.overclock_challenges)
                .set_if_neq(v);
        }
        UiAction::SetCodexStatsView(v) => {
            p.tabs
                .map_unchanged(|tabs| &mut tabs.codex_stats_view)
                .set_if_neq(v);
        }
        UiAction::SetSettingsControlsView(v) => {
            p.tabs
                .map_unchanged(|tabs| &mut tabs.settings_controls_view)
                .set_if_neq(v);
        }
        UiAction::SetCodexFilter(filter) => {
            p.codex_view.set_if_neq(CodexViewState { filter, page: 0 });
        }
        UiAction::CodexPage(delta) => {
            let (page, pages) = p.codex_view.pagination();
            let page = page
                .saturating_add_signed(isize::from(delta))
                .min(pages - 1);
            p.codex_view
                .map_unchanged(|view| &mut view.page)
                .set_if_neq(page);
        }
        UiAction::StartChallenge(ch) => {
            *p.subpanel = MenuSubpanel::None;
            p.selected_challenge.0 = Some(ch);
            p.start_writer.write(StartRunRequest {
                endless_continue: false,
            });
        }
        UiAction::MainMenu => {
            *p.subpanel = MenuSubpanel::None;
            p.next_state.set(GameState::MainMenu);
        }
        UiAction::Quit => {
            p.exit.write(AppExit::Success);
        }
        UiAction::SelectDifficulty(diff) => {
            p.selected_diff.0 = diff;
        }
        UiAction::SelectCharacter(ch) => {
            if p.records.is_character_unlocked(ch) {
                p.selected_char.0 = ch;
            } else if p.records.unlock_character(ch) {
                p.selected_char.0 = ch;
                p.sfx.write(PlaySfx::simple(SfxKind::RelicClaim));
            }
        }
        UiAction::SelectGauntletMod(mod_id) => {
            if p.records.is_gauntlet_mod_unlocked(mod_id) {
                p.selected_mod.0 = mod_id;
            } else {
                p.codex_view.filter = Some(CodexCategory::ModsAndMutators);
                p.codex_view.page = 0;
                p.tabs.codex_stats_view = false;
                *p.subpanel = MenuSubpanel::CodexStats;
            }
        }
        UiAction::AdjustOverclock(delta) => {
            let max_oc = p.records.highest_overclock_unlocked.min(MAX_OVERCLOCK_TIER);
            let next = (p.selected_oc.0 as i16 + delta as i16).clamp(0, max_oc as i16) as u8;
            p.selected_oc.0 = next;
        }
        UiAction::ToggleMutator(m) => {
            if p.records.is_mutator_unlocked(m) {
                p.mutators.toggle(m);
            } else {
                p.codex_view.filter = Some(CodexCategory::ModsAndMutators);
                p.codex_view.page = 0;
                p.tabs.codex_stats_view = false;
                *p.subpanel = MenuSubpanel::CodexStats;
            }
        }
        UiAction::UnlockCharacter(ch) => {
            if p.records.unlock_character(ch) {
                p.selected_char.0 = ch;
                p.sfx.write(PlaySfx::simple(SfxKind::RelicClaim));
            }
        }
        UiAction::BuyMetaUpgrade(id) => {
            if p.records.buy_meta_upgrade(id) {
                p.sfx.write(PlaySfx::simple(SfxKind::QuestComplete));
            }
        }
        UiAction::PickUpgrade(idx) => {
            p.upgrade_writer.write(SelectUpgradeMessage { index: idx });
        }
        UiAction::RerollDraft => {
            p.reroll_writer.write(RerollDraftMessage);
        }
        UiAction::BanishUpgrade(idx) => {
            p.banish_writer.write(BanishUpgradeMessage { index: idx });
        }
        UiAction::AdjustSetting(field, dir) => {
            edit_slider(&mut p.settings, field, |value, _, _, step| {
                value + f32::from(dir) * step
            });
        }
        UiAction::ToggleSetting(field) => match field {
            SettingField::WindowMode => {
                p.settings.borderless_fullscreen = !p.settings.borderless_fullscreen;
            }
            SettingField::Vsync => {
                p.settings.vsync = !p.settings.vsync;
            }
            SettingField::GraphicsQuality => {
                let next = p.settings.graphics_quality.cycle_next();
                p.settings.apply_quality_preset(next);
            }
            SettingField::ShadowQuality => {
                p.settings.shadow_quality = p.settings.shadow_quality.cycle_next();
            }
            SettingField::BloomEnabled => {
                p.settings.bloom_enabled = !p.settings.bloom_enabled;
            }
            SettingField::AtmosphericFog => {
                p.settings.atmospheric_fog = !p.settings.atmospheric_fog;
            }
            SettingField::AntiAliasing => {
                p.settings.anti_aliasing = p.settings.anti_aliasing.cycle_next();
            }
            SettingField::ParticleDensity => {
                p.settings.particle_density = p.settings.particle_density.cycle_next();
            }
            SettingField::LightingQuality => {
                p.settings.lighting_quality = p.settings.lighting_quality.cycle_next();
            }
            SettingField::TextureQuality => {
                p.settings.texture_quality = p.settings.texture_quality.cycle_next();
            }
            SettingField::RenderScale => {
                p.settings.cycle_render_scale();
            }
            _ => {}
        },
    }
}

fn edit_slider(
    settings: &mut ResMut<UserSettings>,
    field: SettingField,
    edit: impl FnOnce(f32, f32, f32, f32) -> f32,
) {
    let settings_value = settings.bypass_change_detection();
    let (value, min, max, step) = match field {
        SettingField::Sensitivity => (
            &mut settings_value.mouse_sensitivity,
            0.0005,
            0.0080,
            0.0003,
        ),
        SettingField::Fov => (&mut settings_value.base_fov_deg, 85.0, 120.0, 2.0),
        SettingField::MasterVol => (&mut settings_value.master_volume, 0.0, 1.0, 0.05),
        SettingField::MusicVol => (&mut settings_value.music_volume, 0.0, 1.0, 0.05),
        SettingField::SfxVol => (&mut settings_value.sfx_volume, 0.0, 1.0, 0.05),
        SettingField::AmbienceVol => (&mut settings_value.ambience_volume, 0.0, 1.0, 0.05),
        SettingField::WindowMode
        | SettingField::Vsync
        | SettingField::GraphicsQuality
        | SettingField::ShadowQuality
        | SettingField::BloomEnabled
        | SettingField::AtmosphericFog
        | SettingField::AntiAliasing
        | SettingField::ParticleDensity
        | SettingField::LightingQuality
        | SettingField::TextureQuality
        | SettingField::RenderScale => return,
    };
    let target = edit(*value, min, max, step).clamp(min, max);
    if *value != target {
        *value = target;
        settings.set_changed();
    }
}

fn slider_pointer(
    entity: Entity,
    sliders: &Query<(&SettingSliderTrack, &RelativeCursorPosition)>,
    settings: &mut ResMut<UserSettings>,
) -> bool {
    let Ok((track, cursor)) = sliders.get(entity) else {
        return false;
    };
    if let Some(pos) = cursor.normalized
        && pos.x.is_finite()
    {
        edit_slider(settings, track.0, |_, min, max, _| {
            min + (pos.x + 0.5) * (max - min)
        });
    }
    true
}

fn on_slider_press(
    mut ev: On<PointerPress>,
    sliders: Query<(&SettingSliderTrack, &RelativeCursorPosition)>,
    mut settings: ResMut<UserSettings>,
) {
    if ev.button == PointerButton::Primary && slider_pointer(ev.entity, &sliders, &mut settings) {
        ev.propagate(false);
    }
}

fn on_slider_drag(
    mut ev: On<PointerDrag>,
    sliders: Query<(&SettingSliderTrack, &RelativeCursorPosition)>,
    mut settings: ResMut<UserSettings>,
) {
    if ev.button == PointerButton::Primary && slider_pointer(ev.entity, &sliders, &mut settings) {
        ev.propagate(false);
    }
}

fn refresh_settings_ui(
    settings: Res<UserSettings>,
    mut value: Local<String>,
    mut txt_q: Query<(&SettingValueText, &mut Text)>,
    mut fill_q: Query<(&SettingSliderFill, &mut Node)>,
) {
    if !settings.is_changed() {
        return;
    }
    for (field, mut text) in &mut txt_q {
        write_setting_value(&mut value, &settings, field.0);
        if text.0 != *value {
            set_text_str(&mut text, &value);
        }
    }
    for (field, mut node) in &mut fill_q {
        set_width_pct(&mut node, setting_ratio(&settings, field.0) * 100.0);
    }
}

// =============================================================================
// REAL-TIME HUD UPDATE SYSTEMS (DIRTY-CHECKED & ALLOCATION-LIGHT)
// =============================================================================
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_hud_bars_and_crosshair(
    time: Res<Time>,
    stats: Res<RunStats>,
    combat: Res<CombatState>,
    feedback: Res<HudFeedbackState>,
    player_q: Query<(&Player, &PlayerHealth)>,
    mut hud_nodes: ParamSet<(
        Query<(&HudCrosshairTick, &mut Node)>,
        Query<
            (&mut Node, &mut BackgroundColor, Option<&mut HudGhostBar>),
            Or<(With<HudHealthBarFill>, With<HudPlayerGhost>)>,
        >,
        Query<(&HudDashSlot, &mut Node)>,
        Query<(&HudDashBarFill, &mut Node, &mut BackgroundColor)>,
        Query<(&mut Node, &mut BackgroundColor), With<HudOverdriveFill>>,
        Query<&mut Node, With<HudChainBarFill>>,
        Query<&mut Node, With<HudXpFill>>,
        Query<(&mut Node, &mut BackgroundColor), With<HudAbilityFill>>,
    )>,
) {
    let Ok((player, hp)) = player_q.single() else {
        return;
    };
    let t = time.elapsed_secs();

    // Dynamic crosshair bloom
    let spread = (feedback.crosshair_bloom * 12.0 * 4.0).round() * 0.25;
    for (tick, mut node) in &mut hud_nodes.p0() {
        let nl = Val::Px(tick.base_offset.x + tick.dir.x * spread);
        let nt = Val::Px(tick.base_offset.y + tick.dir.y * spread);
        if node.left != nl {
            node.left = nl;
        }
        if node.top != nt {
            node.top = nt;
        }
    }

    // Sleek borderless geometric HP bar
    let hp_ratio = (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0);
    for (mut node, mut bg, ghost) in &mut hud_nodes.p1() {
        if let Some(mut ghost) = ghost {
            update_ghost_fill(&mut ghost, &mut node, hp_ratio * 100.0, time.delta_secs());
            continue;
        }
        set_width_pct(&mut node, hp_ratio * 100.0);
        let target_col = if hp.damage_flash > 0.1 {
            ACCENT_CRIMSON
        } else if hp.heal_flash > 0.1 {
            ACCENT_GOLD
        } else if hp_ratio <= 0.30 {
            let p = (t * 8.0).sin() * 0.5 + 0.5;
            Color::srgb(1.0, 0.16 + p * 0.18, 0.14)
        } else if hp_ratio <= 0.55 {
            ACCENT_AMBER
        } else {
            TEXT_PRIMARY
        };
        set_bg(&mut bg, target_col);
    }

    // Geometric segmented dash bars (visibility + smooth recharge fill)
    let max_dashes = (player.max_dash_charges as usize).clamp(1, MAX_DASH_BARS);
    let charges = player.dash_charges as usize;
    let recharge_pct = (player.dash_recharge_timer / player.dash_cooldown.max(0.1)).clamp(0.0, 1.0) * 100.0;
    for (slot, mut node) in &mut hud_nodes.p2() {
        let target_disp = if slot.0 < max_dashes {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != target_disp {
            node.display = target_disp;
        }
    }
    for (fill, mut node, mut bg) in &mut hud_nodes.p3() {
        if fill.0 < charges {
            set_width_pct(&mut node, 100.0);
            set_bg(&mut bg, ACCENT_AMBER);
        } else if fill.0 == charges {
            set_width_pct(&mut node, recharge_pct);
            set_bg(&mut bg, ACCENT_AMBER_DIM);
        } else {
            set_width_pct(&mut node, 0.0);
            set_bg(&mut bg, ACCENT_AMBER_DIM);
        }
    }

    // Overdrive gauge
    if let Ok((mut node, mut bg)) = hud_nodes.p4().single_mut() {
        set_width_pct(&mut node, combat.charge_ratio() * 100.0);
        let target = if combat.overdrive_ready {
            let pulse = (t * 10.0).sin() * 0.5 + 0.5;
            if pulse > 0.5 { ACCENT_GOLD } else { ACCENT_AMBER }
        } else {
            ACCENT_AMBER
        };
        set_bg(&mut bg, target);
    }

    // Chain decay track
    if let Ok(mut node) = hud_nodes.p5().single_mut() {
        let base_window = if stats.chain_kills >= 5 { 3.6 } else { 3.0 };
        let max_window = base_window / stats.combo_decay_slow_mult.max(0.45);
        let ratio = (stats.chain_timer / max_window).clamp(0.0, 1.0);
        set_width_pct(&mut node, if stats.chain_kills >= 2 { ratio * 100.0 } else { 0.0 });
    }

    // XP progress bar
    if let Ok(mut node) = hud_nodes.p6().single_mut() {
        let xp_pct = (stats.xp as f32 / stats.xp_to_next.max(1) as f32 * 100.0).clamp(0.0, 100.0);
        set_width_pct(&mut node, xp_pct);
    }

    // Ability gauge
    if let Ok((mut node, mut bg)) = hud_nodes.p7().single_mut() {
        let ready_ratio = if player.ability_cooldown <= 0.0 {
            1.0
        } else {
            (1.0 - player.ability_cooldown / player.ability_max_cooldown.max(0.1)).clamp(0.0, 1.0)
        };
        set_width_pct(&mut node, ready_ratio * 100.0);
        set_bg(
            &mut bg,
            if player.ability_cooldown <= 0.0 {
                ACCENT_AMBER
            } else {
                TEXT_MUTED
            },
        );
    }
}

#[derive(Default)]
struct HudVitalsCache {
    run_id: u32,
    hp_ceil: i32,
    hp_max: i32,
    od_kills: u32,
    od_ready: bool,
    wave: u32,
    total_waves: u32,
    remaining: usize,
    endless: bool,
    timer_secs: u32,
    score: u64,
    scrap: u32,
    initialized: bool,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_hud_vitals_texts(
    stats: Res<RunStats>,
    combat: Res<CombatState>,
    director: Res<WaveDirector>,
    player_q: Query<&PlayerHealth, With<Player>>,
    enemy_q: Query<(), With<Enemy>>,
    telegraph_q: Query<(), With<SpawnTelegraph>>,
    mut hud_texts: ParamSet<(
        Query<(&mut Text, &mut TextColor), With<HudHealthText>>,
        Query<&mut Text, With<HudHealthMaxText>>,
        Query<(&mut Text, &mut TextColor), With<HudOverdriveText>>,
        Query<&mut Text, With<HudWaveText>>,
        Query<&mut Text, With<HudEnemiesText>>,
        Query<(&mut Text, &mut TextColor), With<HudDiffTag>>,
        Query<&mut Text, With<HudTimerText>>,
        Query<&mut Text, With<HudScoreText>>,
    )>,
    mut scrap_q: Query<
        &mut Text,
        (
            With<HudScrapText>,
            Without<HudHealthText>,
            Without<HudHealthMaxText>,
            Without<HudOverdriveText>,
            Without<HudWaveText>,
            Without<HudEnemiesText>,
            Without<HudDiffTag>,
            Without<HudTimerText>,
            Without<HudScoreText>,
        ),
    >,
    mut cache: Local<HudVitalsCache>,
) {
    let Ok(hp) = player_q.single() else {
        return;
    };

    let force = !cache.initialized || cache.run_id != stats.run_id;
    let hp_ceil = hp.current.ceil() as i32;
    let hp_max = hp.max.round() as i32;
    let armor_ceil = hp.armor.ceil() as i32;
    let remaining =
        director.remaining_to_spawn as usize + enemy_q.iter().count() + telegraph_q.iter().count();
    let timer_secs = stats.elapsed_secs.max(0.0) as u32;

    if force || cache.hp_ceil != hp_ceil {
        if let Ok((mut txt, mut col)) = hud_texts.p0().single_mut() {
            let s = format!("{hp_ceil}");
            set_text_str(&mut txt, &s);
            let hp_col = if hp.current <= hp.max * 0.30 {
                ACCENT_CRIMSON
            } else {
                TEXT_PRIMARY
            };
            set_text_color(&mut col, hp_col);
        }
        cache.hp_ceil = hp_ceil;
    }
    if let Ok(mut txt) = hud_texts.p1().single_mut() {
        let s = if armor_ceil > 0 {
            format!("/ {hp_max}  +{armor_ceil}A")
        } else {
            format!("/ {hp_max}")
        };
        set_text_str(&mut txt, &s);
        cache.hp_max = hp_max;
    }
    if force || cache.od_ready != combat.overdrive_ready || cache.od_kills != combat.overdrive_kills
    {
        if let Ok((mut txt, mut col)) = hud_texts.p2().single_mut() {
            if combat.overdrive_ready {
                set_text_str(&mut txt, "OVERDRIVE READY");
                set_text_color(&mut col, ACCENT_GOLD);
            } else {
                let s = format!(
                    "OVERDRIVE {}/{}",
                    combat.overdrive_kills, combat.overdrive_required
                );
                set_text_str(&mut txt, &s);
                set_text_color(&mut col, TEXT_MUTED);
            }
        }
        cache.od_ready = combat.overdrive_ready;
        cache.od_kills = combat.overdrive_kills;
    }
    if force
        || cache.wave != stats.wave
        || cache.total_waves != director.total_waves
        || cache.endless != stats.endless_mode
    {
        if let Ok(mut txt) = hud_texts.p3().single_mut() {
            let s = if stats.endless_mode {
                format!("ENDLESS {:02}", stats.wave)
            } else {
                format!("WAVE {:02}", stats.wave)
            };
            set_text_str(&mut txt, &s);
        }
        cache.wave = stats.wave;
        cache.total_waves = director.total_waves;
        cache.endless = stats.endless_mode;
    }
    if force || cache.remaining != remaining {
        if let Ok(mut txt) = hud_texts.p4().single_mut() {
            let s = format!("{remaining:02}");
            set_text_str(&mut txt, &s);
        }
        cache.remaining = remaining;
    }
    if force
        && let Ok((mut txt, mut col)) = hud_texts.p5().single_mut()
    {
        let tag = if stats.overclock_tier > 0 {
            format!("{}  OC-{}", stats.difficulty.label(), stats.overclock_tier)
        } else {
            stats.difficulty.label().to_string()
        };
        set_text_str(&mut txt, &tag);
        set_text_color(&mut col, difficulty_color(stats.difficulty));
    }
    if force || cache.timer_secs != timer_secs {
        if let Ok(mut txt) = hud_texts.p6().single_mut() {
            let s = format!("TIME {}", format_time(stats.elapsed_secs));
            set_text_str(&mut txt, &s);
        }
        cache.timer_secs = timer_secs;
    }
    if force || cache.scrap != stats.scrap_cells {
        if let Ok(mut txt) = scrap_q.single_mut() {
            let s = format!("SCRAP {}", stats.scrap_cells);
            set_text_str(&mut txt, &s);
        }
        cache.scrap = stats.scrap_cells;
    }
    if force || cache.score != stats.score {
        if let Ok(mut txt) = hud_texts.p7().single_mut() {
            let s = format!("SCORE {}", stats.score);
            set_text_str(&mut txt, &s);
        }
        cache.score = stats.score;
    }

    cache.run_id = stats.run_id;
    cache.initialized = true;
}

#[derive(Default)]
struct HudAbilityCache {
    seed: u64,
    character: Option<CharacterId>,
    cd_tenths: i32,
}

fn update_hud_ability_text(
    map_seed: Res<MapSeed>,
    layout: Res<ArenaLayout>,
    stats: Res<RunStats>,
    player_q: Query<&Player>,
    mut ability_q: Query<(&mut Text, &mut TextColor), With<HudAbilityText>>,
    mut seed_q: Query<&mut Text, (With<HudMapSeedText>, Without<HudAbilityText>)>,
    mut cache: Local<HudAbilityCache>,
) {
    if cache.seed != map_seed.0 || map_seed.is_changed() {
        if let Ok(mut txt) = seed_q.single_mut() {
            let desired = format!(
                "{}  ·  {}  ·  #{}",
                stats.act.label(),
                layout.archetype.label(),
                map_seed.short_hex()
            );
            set_text_str(&mut txt, &desired);
        }
        cache.seed = map_seed.0;
    }
    let Ok(player) = player_q.single() else {
        return;
    };
    let cd_tenths = if player.ability_cooldown <= 0.0 {
        0
    } else {
        (player.ability_cooldown * 10.0).ceil() as i32
    };
    if cache.character != Some(player.character) || cache.cd_tenths != cd_tenths {
        if let Ok((mut txt, mut col)) = ability_q.single_mut() {
            if cd_tenths == 0 {
                let s = player.character.ability_name();
                set_text_str(&mut txt, s);
                set_text_color(&mut col, ACCENT_AMBER);
            } else {
                let s = format!("{:.1}s", cd_tenths as f32 * 0.1);
                set_text_str(&mut txt, &s);
                set_text_color(&mut col, TEXT_MUTED);
            }
        }
        cache.character = Some(player.character);
        cache.cd_tenths = cd_tenths;
    }
}

#[derive(Default)]
struct HudCalloutScratch {
    primary_buf: String,
    sub_buf: String,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_hud_callouts(
    stats: Res<RunStats>,
    director: Res<WaveDirector>,
    showcase: Res<ShowcaseState>,
    wave_event: Res<ActiveWaveEvent>,
    quests: Res<QuestTracker>,
    feedback: Res<HudFeedbackState>,
    mut last_chain_timer: Local<f32>,
    mut scratch: Local<HudCalloutScratch>,
    mut callouts: ParamSet<(
        Query<(&mut Text, &mut TextColor, &mut UiScalePop), With<HudCalloutPrimary>>,
        Query<(&mut Text, &mut TextColor), With<HudCalloutSub>>,
        Query<&mut Node, With<HudChainTrack>>,
    )>,
) {
    use std::fmt::Write as _;
    // Unified Center-Top Prioritized Callout Hierarchy (zero per-frame heap allocations via Local scratch buffers)
    scratch.primary_buf.clear();
    scratch.sub_buf.clear();
    let mut show_chain_track = false;
    let mut primary_col: Option<Color> = None;
    let mut sub_col: Option<Color> = None;

    if feedback.glory_callout_timer > 0.0 {
        scratch.primary_buf.push_str("GLORY KILL");
        primary_col = Some(ACCENT_CRIMSON);
    } else if feedback.pin_callout_timer > 0.0 && !feedback.pin_callout_text.is_empty() {
        let col = if feedback.pin_callout_text.contains("EXECUTION") {
            ACCENT_CRIMSON
        } else {
            ACCENT_AMBER
        };
        scratch.primary_buf.push_str(&feedback.pin_callout_text);
        primary_col = Some(col);
    } else if feedback.chain_callout_timer > 0.0 && feedback.chain_callout_tier > 0 {
        let (label, col) = match feedback.chain_callout_tier {
            1 => ("OVERKILL", ACCENT_AMBER),
            2 => ("KINETIC GOD", ACCENT_GOLD),
            3 => ("UNSTOPPABLE", ACCENT_AMBER),
            4 => ("SUPERNOVA CHAIN", ACCENT_GOLD),
            _ => ("REALITY SHATTERED", ACCENT_GOLD),
        };
        let _ = write!(scratch.primary_buf, "x{}  {label}", stats.chain_kills.max(2));
        primary_col = Some(col);
        show_chain_track = stats.chain_kills >= 2;
    } else if stats.chain_kills >= 2 {
        let col = match stats.chain_kills {
            2..=4 => ACCENT_AMBER,
            5..=9 => ACCENT_CRIMSON,
            _ => ACCENT_GOLD,
        };
        let _ = write!(
            scratch.primary_buf,
            "x{}  {}",
            stats.chain_kills,
            stats.style_callout()
        );
        primary_col = Some(col);
        show_chain_track = true;
    } else if director.banner_timer > 0.0 {
        let _ = write!(scratch.primary_buf, "WAVE {:02} ENGAGED", director.wave);
        primary_col = Some(TEXT_PRIMARY);
    } else if !showcase.recording_active && showcase.post_banner_timer > 0.0 {
        scratch.primary_buf.push_str(&showcase.post_banner_text);
        primary_col = Some(ACCENT_AMBER);
    } else if quests.completion_banner_timer > 0.0 {
        let _ = write!(
            scratch.primary_buf,
            "CONTRACT COMPLETE  ·  {}",
            quests.last_completed_title
        );
        primary_col = Some(ACCENT_GOLD);
        scratch.sub_buf.push_str("SUPPLY CACHE INBOUND");
        sub_col = Some(TEXT_MUTED);
    } else if feedback.lootbox_banner_timer > 0.0 && !feedback.lootbox_banner_text.is_empty() {
        scratch.primary_buf.push_str(&feedback.lootbox_banner_text);
        primary_col = Some(ACCENT_GOLD);
    } else if let Some(ev) = wave_event.current {
        let _ = write!(scratch.primary_buf, "EVENT  ·  {}", ev.label());
        primary_col = Some(ACCENT_AMBER);
        if wave_event.announce_timer > 0.0 {
            scratch.sub_buf.push_str(ev.description());
            sub_col = Some(TEXT_MUTED);
        }
    }

    if sub_col.is_none()
        && let Some(ev) = wave_event.current
        && primary_col.is_some()
        && !scratch.primary_buf.starts_with("EVENT")
    {
        let _ = write!(scratch.sub_buf, "ACTIVE EVENT  ·  {}", ev.label());
        sub_col = Some(TEXT_MUTED);
    }

    if let Ok((mut txt, mut col, mut pop)) = callouts.p0().single_mut() {
        if let Some(c) = primary_col {
            if show_chain_track
                && (txt.0 != scratch.primary_buf || feedback.chain_callout_timer > *last_chain_timer)
            {
                pop.scale = 1.38;
            }
            set_text_str(&mut txt, &scratch.primary_buf);
            set_text_color(&mut col, c);
        } else {
            clear_text_if_nonempty(&mut txt);
        }
    }
    *last_chain_timer = feedback.chain_callout_timer;
    if let Ok((mut txt, mut col)) = callouts.p1().single_mut() {
        if let Some(c) = sub_col {
            set_text_str(&mut txt, &scratch.sub_buf);
            set_text_color(&mut col, c);
        } else {
            clear_text_if_nonempty(&mut txt);
        }
    }
    if let Ok(mut node) = callouts.p2().single_mut() {
        let target = if show_chain_track {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != target {
            node.display = target;
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_hud_screen_feedback(
    time: Res<Time>,
    feedback: Res<HudFeedbackState>,
    pin: Res<ActivePinStruggle>,
    health: Query<&PlayerHealth, With<Player>>,
    mut vignettes: Query<(&HudVignette, &mut ImageNode)>,
    mut arc: Query<(&mut ImageNode, &mut UiTransform), (With<HudDamageArc>, Without<HudVignette>)>,
) {
    let hp = health.single().ok();
    let t = time.elapsed_secs();
    let low_hp = if hp.is_some_and(|hp| hp.current <= hp.max * 0.28) {
        0.10 + (t * 6.5).sin().mul_add(0.5, 0.5) * 0.45
    } else {
        0.0
    };
    let pin_tension = if pin.active && pin.phase == PinPhase::Struggling {
        0.22 + (t * 14.0).sin().mul_add(0.5, 0.5) * 0.46
    } else {
        0.0
    };
    for (kind, mut image) in &mut vignettes {
        let tint = match kind {
            HudVignette::Tension => ACCENT_CRIMSON.with_alpha(f32::max(low_hp, pin_tension)),
            HudVignette::Speed => {
                ACCENT_AMBER.with_alpha(feedback.speed_lines_alpha.clamp(0.0, 1.0) * 0.13)
            }
            HudVignette::Glory => {
                let ratio = (feedback.glory_splatter_timer / 0.58).clamp(0.0, 1.0);
                ACCENT_CRIMSON.with_alpha(ratio * ratio * 0.8)
            }
        };
        if image.color != tint {
            image.color = tint;
        }
    }

    if let Ok((mut image, mut transform)) = arc.single_mut() {
        let strength = hp.map_or(0.0, |hp| hp.damage_flash.clamp(0.0, 1.0));
        if let Some(hp) = hp.filter(|_| strength > 0.0) {
            let target = Rot2::radians(hp.damage_dir_rad);
            let k = 1.0 - (-24.0 * time.delta_secs()).exp();
            let angle = if image.color.alpha() == 0.0 {
                target
            } else {
                transform.rotation.slerp(target, k)
            };
            let offset = angle * Vec2::new(0.0, -30.0);
            transform.set_if_neq(UiTransform {
                rotation: angle,
                translation: Val2::new(Val::Px(offset.x), Val::Px(offset.y)),
                ..default()
            });
        }
        let tint = ACCENT_CRIMSON.with_alpha(strength * 0.94);
        if image.color != tint {
            image.color = tint;
        }
    }
}

fn update_reticle_meters(
    player: Query<&Player>,
    mut meters: Query<(&ReticleMeter, &mut BackgroundColor)>,
) {
    let player = player.single().ok();
    for (meter, mut color) in &mut meters {
        let tint = match *meter {
            ReticleMeter::Dash(slot) if player.is_some_and(|p| slot < p.dash_charges as usize) => {
                TEXT_PRIMARY.with_alpha(0.44)
            }
            ReticleMeter::Dash(slot)
                if player.is_some_and(|p| slot < p.max_dash_charges as usize) =>
            {
                TEXT_PRIMARY.with_alpha(0.12)
            }
            ReticleMeter::Ability if player.is_some_and(|p| p.ability_cooldown <= 0.0) => {
                ACCENT_AMBER.with_alpha(0.56)
            }
            _ => Color::NONE,
        };
        set_bg(&mut color, tint);
    }
}

#[allow(clippy::type_complexity)]
fn update_hud_boss_bar(
    time: Res<Time>,
    boss_q: Query<(Entity, &BossHealth, &Enemy)>,
    mut last_boss: Local<Option<Entity>>,
    mut boss_ui: ParamSet<(
        Query<&mut Node, With<HudBossBarRoot>>,
        Query<&mut Text, With<HudBossName>>,
        Query<&mut Text, With<HudBossPhaseText>>,
        Query<(&mut Node, &mut BackgroundColor), With<HudBossHpFill>>,
        Query<(&mut Node, &mut BackgroundColor), With<HudBossStaggerFill>>,
        Query<(&mut Text, &mut TextColor), With<HudBossStatusText>>,
        Query<&mut Node, With<HudBossGloryKeys>>,
        Query<(&mut HudGhostBar, &mut Node), With<HudBossGhost>>,
    )>,
) {
    let active_boss = boss_q.iter().find(|(_, b, _)| !b.dying);
    let Some((entity, boss, enemy)) = active_boss else {
        if let Ok(mut root) = boss_ui.p0().single_mut()
            && root.display != Display::None
        {
            root.display = Display::None;
        }
        *last_boss = None;
        return;
    };

    if let Ok(mut root) = boss_ui.p0().single_mut()
        && root.display != Display::Flex
    {
        root.display = Display::Flex;
    }
    if let Ok(mut txt) = boss_ui.p1().single_mut() {
        set_text_str(&mut txt, &boss.name);
    }
    if let Ok(mut txt) = boss_ui.p2().single_mut() {
        set_text_str(
            &mut txt,
            if boss.phase >= 3 {
                "PHASE III • ENRAGED"
            } else if boss.phase == 2 {
                "PHASE II"
            } else {
                "PHASE I"
            },
        );
    }
    if let Ok((mut ghost, mut node)) = boss_ui.p7().single_mut() {
        if *last_boss != Some(entity) {
            ghost.set_if_neq(HudGhostBar::default());
        }
        update_ghost_fill(
            &mut ghost,
            &mut node,
            boss.ratio() * 100.0,
            time.delta_secs(),
        );
    }
    *last_boss = Some(entity);
    if let Ok((mut node, mut bg)) = boss_ui.p3().single_mut() {
        set_width_pct(&mut node, boss.ratio() * 100.0);
        let target_bg = if enemy.glory_ready_timer > 0.0 {
            let pulse = (time.elapsed_secs() * 12.0).sin() * 0.5 + 0.5;
            if pulse > 0.5 { ACCENT_GOLD } else { ACCENT_AMBER }
        } else {
            ACCENT_CRIMSON
        };
        set_bg(&mut bg, target_bg);
    }
    if let Ok((mut node, mut bg)) = boss_ui.p4().single_mut() {
        let stag_pct = if enemy.glory_ready_timer > 0.0 {
            100.0
        } else {
            boss.stagger_ratio() * 100.0
        };
        set_width_pct(&mut node, stag_pct);
        set_bg(
            &mut bg,
            if enemy.glory_ready_timer > 0.0 || stag_pct >= 99.0 {
                ACCENT_GOLD
            } else {
                ACCENT_AMBER
            },
        );
    }
    if let Ok(mut keys) = boss_ui.p6().single_mut() {
        let display = if enemy.glory_ready_timer > 0.0 {
            Display::Flex
        } else {
            Display::None
        };
        if keys.display != display {
            keys.display = display;
        }
    }
    if let Ok((mut txt, mut col)) = boss_ui.p5().single_mut() {
        if enemy.glory_ready_timer > 0.0 {
            set_text_str(&mut txt, "Execute with");
            set_text_color(&mut col, ACCENT_GOLD);
        } else if boss.phase_transition_timer > 0.0 {
            set_text_str(&mut txt, "PHASE II OVERLOAD  ·  BRACE FOR SHOCKWAVE");
            set_text_color(&mut col, ACCENT_CRIMSON);
        } else {
            let s = format!(
                "{:.0} / {:.0} HP   ·   STAGGER {:.0}%",
                boss.current.ceil(),
                boss.max,
                boss.stagger_ratio() * 100.0
            );
            set_text_str(&mut txt, &s);
            set_text_color(&mut col, TEXT_MUTED);
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_hud_style(
    stats: Res<RunStats>,
    mut previous_rank: Local<Option<StyleRank>>,
    mut style_q: ParamSet<(
        Query<(&mut Text, &mut TextColor, &mut UiScalePop), With<HudStyleBadge>>,
        Query<&mut Text, With<HudStyleTitle>>,
        Query<&mut Text, With<HudStyleMult>>,
        Query<(&mut Node, &mut BackgroundColor), With<HudStyleBarFill>>,
        Query<&mut BorderColor, With<HudStyleAccentBar>>,
    )>,
) {
    let rank = stats.style_rank();
    let rank_col = style_rank_color(rank);

    if let Ok((mut txt, mut col, mut pop)) = style_q.p0().single_mut() {
        if previous_rank.is_some_and(|previous| rank > previous) {
            pop.scale = 1.38;
        }
        *previous_rank = Some(rank);
        set_text_str(&mut txt, rank.badge());
        set_text_color(&mut col, rank_col);
    }
    if let Ok(mut txt) = style_q.p1().single_mut() {
        set_text_str(&mut txt, rank.title());
    }
    if let Ok(mut txt) = style_q.p2().single_mut() {
        let mult_str = match rank {
            StyleRank::D => "1.00x",
            StyleRank::C => "1.25x",
            StyleRank::B => "1.50x",
            StyleRank::A => "2.00x",
            StyleRank::S => "2.50x",
            StyleRank::SS => "3.25x",
            StyleRank::Ricochet => "4.50x",
        };
        set_text_str(&mut txt, mult_str);
    }
    if let Ok((mut node, mut bg)) = style_q.p3().single_mut() {
        set_width_pct(&mut node, stats.style_rank_progress() * 100.0);
        set_bg(&mut bg, rank_col);
    }
    if let Ok(mut border) = style_q.p4().single_mut()
        && border.right != rank_col
    {
        border.right = rank_col;
    }
}

fn update_hud_style_feed(
    feedback: Res<HudFeedbackState>,
    mut feed_q: Query<(&HudStyleFeedLine, &mut Text, &mut TextColor)>,
) {
    for (slot, mut txt, mut col) in &mut feed_q {
        if let Some(entry) = feedback.style_feed.get(slot.0) {
            set_text_str(&mut txt, &entry.label);
            let alpha = (entry.timer / 0.75).clamp(0.0, 1.0);
            set_text_color(&mut col, style_feed_color(entry.accent, alpha));
        } else {
            clear_text_if_nonempty(&mut txt);
            set_text_color(&mut col, Color::NONE);
        }
    }
}

#[derive(Clone, Copy)]
struct ThreatCue {
    direction: Vec2,
    distance: f32,
    range: f32,
    color: Color,
}

fn offscreen_direction(clip: Vec4, viewport: Vec2) -> Option<Vec2> {
    if clip.w > 0.0 && clip.x.abs() <= clip.w && clip.y.abs() <= clip.w {
        return None;
    }
    // For a target behind the camera, keep its camera-relative side instead of dividing by negative w.
    let direction = Vec2::new(clip.x, -clip.y) * viewport;
    Some(direction.try_normalize().unwrap_or(Vec2::Y))
}

fn update_hud_threat_indicators(
    time: Res<Time>,
    cameras: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
    enemies: Query<(&GlobalTransform, &Enemy)>,
    shells: Query<(&GlobalTransform, &MortarShell)>,
    mut chevrons: Query<(&HudThreatChevron, &mut UiTransform, &mut ImageNode)>,
) {
    let mut nearest = [None::<ThreatCue>; MAX_THREAT_CUES];
    if let Ok((camera, transform)) = cameras.single()
        && let Some(viewport) = camera.logical_viewport_size()
    {
        let view = transform.affine().inverse();
        let projection = camera.clip_from_view();
        let mut register = |target: Vec3, range: f32, color: Color| {
            let position = view.transform_point3(target);
            let distance = position.length();
            if distance < 1.0 || distance > range {
                return;
            }
            let Some(direction) = offscreen_direction(projection * position.extend(1.0), viewport)
            else {
                return;
            };
            let index =
                nearest.partition_point(|cue| cue.is_some_and(|cue| cue.distance <= distance));
            if index < nearest.len() {
                nearest[index..].rotate_right(1);
                nearest[index] = Some(ThreatCue {
                    direction,
                    distance,
                    range,
                    color,
                });
            }
        };

        for (transform, enemy) in &enemies {
            if enemy.being_glory_killed || enemy.pinning_player || enemy.launched {
                continue;
            }
            let priority = enemy.kind.is_boss()
                || (enemy.kind == EnemyKind::Stalker
                    && (enemy.lunge_windup_timer > 0.0 || enemy.lunge_timer > 0.0));
            let (range, color) = if priority {
                (90.0, ACCENT_CRIMSON)
            } else {
                (220.0, TEXT_PRIMARY)
            };
            register(transform.translation(), range, color);
        }
        for (transform, shell) in &shells {
            if !shell.reflected {
                register(transform.translation(), 36.0, ACCENT_AMBER);
            }
        }
    }

    let pulse = 0.85 + (time.elapsed_secs() * 11.0).sin() * 0.15;
    for (slot, mut transform, mut image) in &mut chevrons {
        let tint = if let Some(cue) = nearest[slot.0] {
            let offset = cue.direction * THREAT_RADIUS;
            transform.set_if_neq(UiTransform {
                translation: Val2::new(Val::Px(offset.x), Val::Px(offset.y)),
                rotation: Rot2::radians(cue.direction.x.atan2(-cue.direction.y)),
                ..default()
            });
            let urgency = (1.0 - cue.distance / cue.range).clamp(0.2, 1.0);
            let intensity = if cue.color == TEXT_PRIMARY {
                0.68
            } else {
                0.95 * pulse
            };
            cue.color.with_alpha(0.15 + intensity * urgency * 0.85)
        } else {
            Color::NONE
        };
        if image.color != tint {
            image.color = tint;
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_hud_quests(
    quests: Res<QuestTracker>,
    mut quest_q: ParamSet<(
        Query<&mut Text, With<HudQuestTitle>>,
        Query<&mut Text, With<HudQuestObjective>>,
        Query<&mut Text, With<HudQuestCounter>>,
        Query<&mut Node, With<HudQuestBarFill>>,
    )>,
    mut synced_once: Local<bool>,
) {
    if *synced_once && !quests.is_changed() {
        return;
    }
    *synced_once = true;
    if let Ok(mut txt) = quest_q.p0().single_mut() {
        set_text_str(&mut txt, quests.active.title());
    }
    if let Ok(mut txt) = quest_q.p1().single_mut() {
        set_text_str(&mut txt, quests.active.objective());
    }
    if let Ok(mut txt) = quest_q.p2().single_mut() {
        let s = format!("{} / {}", quests.progress, quests.target());
        set_text_str(&mut txt, &s);
    }
    if let Ok(mut node) = quest_q.p3().single_mut() {
        set_width_pct(&mut node, quests.ratio() * 100.0);
    }
}

#[derive(Default)]
struct HudProgCache {
    run_id: u32,
    level: u32,
    xp: u32,
    xp_to_next: u32,
    initialized: bool,
}

#[allow(clippy::type_complexity)]
fn update_hud_progression_and_markers(
    stats: Res<RunStats>,
    upgrades: Res<ActiveUpgrades>,
    feedback: Res<HudFeedbackState>,
    mut extra: ParamSet<(
        Query<&mut Text, With<HudLevelText>>,
        Query<&mut Text, With<HudUpgradesStripText>>,
        Query<&mut BackgroundColor, With<HudHitMarkerTick>>,
        Query<(&mut TextColor, &mut Node), With<HudParryFlash>>,
        Query<&mut BorderColor, With<HudGrappleBracket>>,
        Query<&mut Node, With<HudInteractPill>>,
        Query<&mut Text, With<HudInteractText>>,
        Query<&mut Node, With<HudAltInteract>>,
    )>,
    mut cache: Local<HudProgCache>,
    mut kill_pop: Query<&mut UiScalePop, With<HudHitMarkerGroup>>,
    mut last_kill_timer: Local<f32>,
) {
    let force = !cache.initialized || cache.run_id != stats.run_id;
    if force
        || cache.level != stats.level
        || cache.xp != stats.xp
        || cache.xp_to_next != stats.xp_to_next
    {
        if let Ok(mut txt) = extra.p0().single_mut() {
            let s = format!("LVL {}  ({}/{})", stats.level, stats.xp, stats.xp_to_next);
            set_text_str(&mut txt, &s);
        }
        cache.level = stats.level;
        cache.xp = stats.xp;
        cache.xp_to_next = stats.xp_to_next;
    }
    if (force || upgrades.is_changed())
        && let Ok(mut txt) = extra.p1().single_mut()
    {
        let active = upgrades.active_list();
        if active.is_empty() {
            clear_text_if_nonempty(&mut txt);
        } else {
            let line: Vec<String> = active
                .iter()
                .map(|(id, c)| format!("{} x{}", id.short_tag(), c))
                .collect();
            let joined = line.join("  ·  ");
            set_text_str(&mut txt, &joined);
        }
    }
    cache.run_id = stats.run_id;
    cache.initialized = true;

    // Geometric Hitmarker
    let kill_timer = if feedback.hit_marker_kill {
        feedback.hit_marker_timer
    } else {
        0.0
    };
    if kill_timer > *last_kill_timer
        && let Ok(mut pop) = kill_pop.single_mut()
    {
        pop.scale = 1.38;
    }
    *last_kill_timer = kill_timer;
    let hm_col = if feedback.hit_marker_timer > 0.0 {
        if feedback.hit_marker_kill {
            ACCENT_CRIMSON
        } else {
            ACCENT_AMBER
        }
    } else {
        Color::NONE
    };
    for mut bg in &mut extra.p2() {
        set_bg(&mut bg, hm_col);
    }

    // Parry Flash
    if let Ok((mut color, mut node)) = extra.p3().single_mut() {
        let display = if feedback.parry_flash_timer > 0.0 {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        set_text_color(&mut color, ACCENT_GOLD);
    }

    // Geometric Grapple Lock Brackets
    let grp_col = if feedback.grapple_locked {
        ACCENT_AMBER
    } else {
        Color::NONE
    };
    for mut border in &mut extra.p4() {
        set_border(&mut border, BorderColor::all(grp_col));
    }

    let (prompt, alt) = if feedback.glory_target_in_sight {
        (Some("Glory kill"), false)
    } else if feedback.nearby_relic {
        (Some("Claim relic"), false)
    } else if feedback.nearby_forge {
        (Some("Open Kinetic Forge"), false)
    } else if feedback.nearby_portal {
        (Some("Enter biome portal"), false)
    } else if feedback.nearby_cursed_shrine {
        (Some("Accept cursed contract (25 scrap or HP)"), false)
    } else if feedback.nearby_shrine {
        (Some("Blood sacrifice"), true)
    } else if feedback.nearby_lootbox {
        (Some("Open supply cache"), false)
    } else {
        (None, false)
    };
    if let Ok(mut node) = extra.p5().single_mut() {
        let display = if prompt.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    if let (Some(label), Ok(mut text)) = (prompt, extra.p6().single_mut()) {
        set_text_str(&mut text, label);
    }
    if let Ok(mut node) = extra.p7().single_mut() {
        let display = if alt { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_hud_pin_struggle(
    time: Res<Time>,
    active_pin: Res<ActivePinStruggle>,
    mut pin_ui: ParamSet<(
        Query<(&mut Node, &mut BorderColor), With<HudPinStruggleRoot>>,
        Query<&mut TextColor, With<HudPinStruggleTitle>>,
        Query<(&mut Node, &mut BackgroundColor), With<HudPinStruggleFill>>,
        Query<(&mut Text, &mut TextColor), With<HudPinStrugglePercent>>,
    )>,
) {
    let show = active_pin.active && active_pin.phase == PinPhase::Struggling;
    let t = time.elapsed_secs();

    if let Ok((mut node, mut border)) = pin_ui.p0().single_mut() {
        if !show {
            if node.display != Display::None {
                node.display = Display::None;
            }
            return;
        }
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let pulse = (t * 16.0).sin() * 0.5 + 0.5;
        let top_col = if pulse > 0.5 {
            ACCENT_CRIMSON
        } else {
            ACCENT_AMBER
        };
        set_border(
            &mut border,
            BorderColor {
                top: top_col,
                left: Color::NONE,
                right: Color::NONE,
                bottom: Color::NONE,
            },
        );
    }

    let pct = (active_pin.struggle_progress * 100.0).clamp(0.0, 100.0);
    let pulse = (t * 18.0).sin() * 0.5 + 0.5;

    if let Ok(mut col) = pin_ui.p1().single_mut() {
        set_text_color(
            &mut col,
            if pulse > 0.5 {
                TEXT_PRIMARY
            } else {
                ACCENT_CRIMSON
            },
        );
    }
    if let Ok((mut node, mut bg)) = pin_ui.p2().single_mut() {
        set_width_pct(&mut node, pct);
        let target = if pct >= 75.0 {
            ACCENT_GOLD
        } else if pct >= 40.0 {
            ACCENT_AMBER
        } else {
            ACCENT_CRIMSON
        };
        set_bg(&mut bg, target);
    }
    if let Ok((mut txt, mut col)) = pin_ui.p3().single_mut() {
        let s = format!("ESCAPE {:.0}%", pct.round());
        set_text_str(&mut txt, &s);
        set_text_color(&mut col, if pct >= 75.0 { ACCENT_GOLD } else { TEXT_PRIMARY });
    }
}

fn sync_showcase_hud_visibility(
    showcase: Res<ShowcaseState>,
    mut root_q: Query<&mut Visibility, (With<HudRoot>, Without<HudTrailerHide>)>,
    mut hide_q: Query<&mut Visibility, (With<HudTrailerHide>, Without<HudRoot>)>,
) {
    let root_vis = if showcase.is_no_hud() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut vis in &mut root_q {
        if *vis != root_vis {
            *vis = root_vis;
        }
    }

    let non_essential_vis = if showcase.is_clean_hud() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut vis in &mut hide_q {
        if *vis != non_essential_vis {
            *vis = non_essential_vis;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        camera::NormalizedRenderTarget,
        picking::{
            backend::HitData,
            events::Pointer,
            pointer::{Location, PointerId},
        },
    };

    #[test]
    fn offscreen_cues_preserve_projected_bearing() {
        let viewport = Vec2::new(1280.0, 720.0);
        assert!(offscreen_direction(Vec4::new(0.9, -0.7, 0.1, 1.0), viewport).is_none());
        let expected = viewport.normalize();
        for clip in [
            Vec4::new(2.0, -2.0, 0.1, 1.0),
            Vec4::new(2.0, -2.0, 0.1, -1.0),
        ] {
            let actual = offscreen_direction(clip, viewport).unwrap();
            assert!(actual.abs_diff_eq(expected, 0.0001));
        }
        assert_eq!(
            offscreen_direction(Vec4::new(0.0, 0.0, 0.1, -1.0), viewport),
            Some(Vec2::Y),
        );
    }

    #[test]
    fn ghost_health_holds_damage_and_snaps_on_heal() {
        let mut ghost = HudGhostBar::default();
        ghost.update(100.0, 0.0);
        ghost.update(40.0, 0.10);
        ghost.update(40.0, 0.10);
        assert_eq!(ghost.current_pct, 100.0);

        ghost.update(40.0, 0.10);
        assert!((ghost.current_pct - 80.5).abs() < 0.001);
        ghost.update(55.0, 0.0);
        assert_eq!(ghost.current_pct, 55.0);
        assert_eq!(ghost.hold_timer, 0.0);
    }

    #[test]
    fn pointer_out_restores_spawn_colors() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<UiMenuFocus>()
            .add_systems(Update, animate_buttons)
            .add_message::<PlaySfx>()
            .add_observer(on_ui_button_over)
            .add_observer(on_ui_button_out);
        let world = app.world_mut();
        let palette = UiButtonColors::primary(ACCENT_AMBER);
        let button = world
            .spawn((UiAction::CloseForge, palette.components()))
            .id();
        let pointer = Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        );
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);

        world.trigger(PointerOver {
            entity: button,
            pointer: pointer.clone(),
            hit: hit.clone(),
        });
        assert_eq!(
            world.get::<BackgroundColor>(button).unwrap().0,
            palette.rest_bg
        );
        world
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(40));
        app.update();
        let world = app.world_mut();
        let hover = world.get::<UiHoverMotion>(button).unwrap().t;
        assert!((0.0..1.0).contains(&hover));

        world.trigger(PointerOut {
            entity: button,
            pointer,
            hit,
        });
        world
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(20));
        app.update();
        let world = app.world_mut();
        let fade = world.get::<UiHoverMotion>(button).unwrap().t;
        assert!(fade > 0.0 && fade < hover);
        world
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(100));
        app.update();
        let world = app.world();
        assert_eq!(
            world.get::<BackgroundColor>(button).unwrap().0,
            palette.rest_bg
        );
        assert_eq!(
            *world.get::<BorderColor>(button).unwrap(),
            palette.rest_border
        );
    }
}
