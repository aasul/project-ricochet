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

