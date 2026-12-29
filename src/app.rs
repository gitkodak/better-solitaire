//! The window: toolbar, board painting, pointer handling, animation hookup.
//! Klondike is drawn and played here; Pyramid's table is in `pyramid_view`.

mod freecell_view;
mod pyramid_view;
mod spider_view;

use std::collections::HashMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2, pos2, vec2,
};

use crate::anim::{CardKey, Tweens, key};
use crate::art;
use crate::backgrounds::{self, Background};
use crate::cards::{Card, SplitMix64, Suit};
use crate::deal::{DealShow, Dealt, Style as DealStyle};
use crate::deal_bank;
use crate::difficulty::Difficulty;
use crate::celebrate::{BlastSetup, Celebration, Setup, Style, Throw};
use crate::game::{Board, DrawMode, Game, PileId};
use crate::freecell;
use crate::help::{self, MenuCommand};
use crate::job::Job;
use crate::kind::GameKind;
use crate::pyramid;
use crate::rage::{self as rage_fx, Crack, Style as RageStyle};
use crate::records::{self, Mode as RecordMode, NewRecord, Records};
use crate::trash::{Phase as TrashPhase, TrashCan};
use crate::render::Rasterizer;
use crate::resume;
use crate::picture;
use crate::platform;
use crate::scoring;
use crate::spider::{self, Suits};
use crate::settings::{self, BackFit, CardBack, PictureMode, Settings, Table};
use crate::solver::{self, Action, Fate, Line, Verdict, ordinal};
use crate::sound::{self, Audio, Sound};

const FELT: Color32 = Color32::from_rgb(24, 92, 58);
/// Texture name (and thumbnail key prefix) for the picture card back.
const PICTURE_BACK: &str = "picture-back";
const MIN_CARD_W: f32 = 50.0;
const MAX_CARD_W: f32 = 240.0;
const ASPECT: f32 = art::CARD_H / art::CARD_W;
const MAX_ANIM_MS: f32 = 500.0;
/// Solver positions per hint request; about a second at worst.
const HINT_BUDGET: u64 = 1_500_000;
const HINT_SHOW: Duration = Duration::from_secs(4);
const HINT_GOLD: Color32 = Color32::from_rgb(255, 205, 40);
/// Rage quit timing: the cards leave a moment after the punch lands.
const RAGE_LAUNCH: Duration = Duration::from_millis(120);
const RAGE_SHAKE: Duration = Duration::from_millis(350);
const RAGE_CRACK_GROW: Duration = Duration::from_millis(300);
const RAGE_RED: Color32 = Color32::from_rgb(230, 80, 70);
/// Every rage quit starts with a wind-up: the table shakes harder and
/// harder while everything turns red, then the red drains away in the last
/// moment and the rage style itself plays.
const RAGE_WINDUP: f32 = 1.0;
const RAGE_TINT_FADE: f32 = 0.15;
const RAGE_TINT_MAX: f32 = 0.62;
/// "Am I stuck?" needs this much play first, so it is not a crutch.
const STUCK_MIN_TIME: Duration = Duration::from_secs(180);
const STUCK_MIN_MOVES: u32 = 30;
const NOTICE_SHOW: Duration = Duration::from_secs(10);
/// Chance (per thousand new Easy/Medium/Hard games) of a surprise
/// unwinnable deal that goes straight in the trash can.
const SURPRISE_PER_MILLE: u64 = 30;
/// Chance (percent) the optional mid-game trash can fires when a game
/// becomes unwinnable. Rolled once per game.
const MIDGAME_TRASH_PERCENT: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrashReason {
    /// A surprise unwinnable deal, binned at the start.
    Surprise,
    /// The player's moves made the game unwinnable (optional).
    Lost,
    /// Developer preview.
    Preview,
}

const ALL_PILES: [PileId; 13] = [
    PileId::Stock,
    PileId::Waste,
    PileId::Foundation(0),
    PileId::Foundation(1),
    PileId::Foundation(2),
    PileId::Foundation(3),
    PileId::Tableau(0),
    PileId::Tableau(1),
    PileId::Tableau(2),
    PileId::Tableau(3),
    PileId::Tableau(4),
    PileId::Tableau(5),
    PileId::Tableau(6),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Face {
    Front(u8, Suit),
    Back,
}

impl Face {
    fn of(card: Card) -> Face {
        if card.face_up { Face::Front(card.rank, card.suit) } else { Face::Back }
    }

    /// The picture for a card known by its key (copies look the same).
    fn of_key(k: CardKey, up: bool) -> Face {
        if up { Face::Front(crate::anim::face_rank(k), k.1) } else { Face::Back }
    }
}

/// Rasterized card images for the current deck, back and on-screen pixel
/// size. Changing any of those throws them away; they are re-rendered from
/// SVG on demand.
struct CardTextures {
    raster: Rasterizer,
    px: u32,
    deck: art::Deck,
    back: CardBack,
    /// The player's card back picture (when loaded) and how it fits.
    back_image: Option<Arc<image::RgbaImage>>,
    back_fit: BackFit,
    map: HashMap<Face, TextureHandle>,
    /// Small fixed-size previews for the Appearance window.
    thumbs: HashMap<String, TextureHandle>,
}

impl CardTextures {
    fn new() -> Self {
        CardTextures {
            raster: Rasterizer::new(),
            px: 0,
            deck: art::Deck::Classic,
            back: Settings::default().back,
            back_image: None,
            back_fit: BackFit::Stretch,
            map: HashMap::new(),
            thumbs: HashMap::new(),
        }
    }

    fn set_style(&mut self, deck: art::Deck, back: CardBack, image: Option<&Arc<image::RgbaImage>>, fit: BackFit) {
        let same_image = match (&self.back_image, image) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !same_image || fit != self.back_fit {
            self.thumbs.retain(|k, _| !k.starts_with(PICTURE_BACK));
        }
        if (deck, back, fit) != (self.deck, self.back, self.back_fit) || !same_image {
            self.deck = deck;
            self.back = back;
            self.back_image = image.cloned();
            self.back_fit = fit;
            self.map.clear();
        }
    }

    /// A small picture card back for the Appearance window, if the picture
    /// is loaded.
    fn picture_back_thumb(&mut self, ctx: &egui::Context, px: u32) -> Option<egui::TextureId> {
        let image = self.back_image.clone()?;
        let (raster, fit) = (&self.raster, self.back_fit);
        Some(
            self.thumbs
                .entry(format!("{PICTURE_BACK}@{px}"))
                .or_insert_with(|| ctx.load_texture(PICTURE_BACK, raster.picture_back(&image, fit, px), TextureOptions::LINEAR))
                .id(),
        )
    }

    fn get(&mut self, ctx: &egui::Context, face: Face, px: u32) -> egui::TextureId {
        if px != self.px {
            self.map.clear();
            self.px = px;
        }
        let (raster, deck, back, fit) = (&self.raster, self.deck, self.back, self.back_fit);
        let image = &self.back_image;
        self.map
            .entry(face)
            .or_insert_with(|| {
                let pixels = match (face, back, image) {
                    (Face::Front(r, s), _, _) => raster.rasterize(&art::card_svg(r, s, deck), px),
                    (Face::Back, CardBack::Picture, Some(img)) => raster.picture_back(img, fit, px),
                    (Face::Back, CardBack::Design(b), _) => raster.rasterize(&art::back_svg(b), px),
                    // The picture isn't loaded (yet): the default design.
                    (Face::Back, CardBack::Picture, None) => {
                        let CardBack::Design(b) = Settings::default().back else { unreachable!("the default is a design") };
                        raster.rasterize(&art::back_svg(b), px)
                    }
                };
                ctx.load_texture(format!("{face:?}"), pixels, TextureOptions::LINEAR)
            })
            .id()
    }

    fn thumb(&mut self, ctx: &egui::Context, name: String, px: u32, svg: impl FnOnce() -> String) -> egui::TextureId {
        let raster = &self.raster;
        self.thumbs
            .entry(format!("{name}@{px}"))
            .or_insert_with(|| ctx.load_texture(name, raster.rasterize(&svg(), px), TextureOptions::LINEAR))
            .id()
    }
}

#[derive(Default)]
struct Timer {
    started: Option<Instant>,
    frozen: Option<Duration>,
    /// Time already played before this run (a game picked up from last
    /// time). The clock carries on from it at the next move.
    carried: Duration,
}

impl Timer {
    fn carried_over(played: Duration) -> Timer {
        Timer { carried: played, ..Timer::default() }
    }
    fn start_if_needed(&mut self) {
        self.started.get_or_insert_with(Instant::now);
    }
    fn stop(&mut self) {
        if self.frozen.is_none() {
            self.frozen = Some(self.elapsed());
        }
    }
    fn elapsed(&self) -> Duration {
        self.frozen.unwrap_or_else(|| self.carried + self.started.map(|s| s.elapsed()).unwrap_or_default())
    }
    fn running(&self) -> bool {
        self.started.is_some() && self.frozen.is_none()
    }
}

struct Drag {
    from: PileId,
    count: usize,
    /// Pointer position relative to the top-left of the grabbed card.
    grab: Vec2,
}

/// Moves made in the game of this kind (before the app exists).
fn kind_moves(kind: GameKind, game: &Game, pyr: &pyramid::Game, fc: &freecell::Game, sp: &spider::Game) -> u32 {
    match kind {
        GameKind::Klondike => game.moves,
        GameKind::Pyramid => pyr.moves,
        GameKind::FreeCell => fc.moves,
        GameKind::Spider => sp.moves,
    }
}

/// Lays out `count` items in rows that wrap at the available width.
/// egui's `horizontal_wrapped` only wraps widgets whose size it knows
/// before placing them, not framed groups like the Appearance choices,
/// so this remembers each item's width from the frame before (redrawing
/// once when a width changes, so a wrong first guess isn't seen).
fn wrapped_rows(ui: &mut egui::Ui, id: egui::Id, count: usize, mut item: impl FnMut(&mut egui::Ui, usize)) {
    let avail = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let known: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut widths = vec![0.0; count];
    let mut next = 0;
    while next < count {
        ui.horizontal(|ui| {
            let mut used = 0.0;
            while next < count {
                let w = known.get(next).copied().unwrap_or(0.0);
                if used > 0.0 && used + gap + w > avail {
                    break;
                }
                let width = ui.scope(|ui| item(ui, next)).response.rect.width();
                widths[next] = width;
                used += if used > 0.0 { gap + width } else { width };
                next += 1;
            }
        });
    }
    if widths != known {
        ui.data_mut(|d| d.insert_temp(id, widths));
        ui.ctx().request_discard("wrapped rows measured");
    }
}

/// On a phone or tablet, makes a window a full-screen page, scrolling
/// what doesn't fit. The desktop leaves windows as they are.
fn fit_screen<'a>(window: egui::Window<'a>, ctx: &egui::Context) -> egui::Window<'a> {
    if !platform::MOBILE {
        return window;
    }
    // A page filling the safe part of the screen: a definite width, so
    // rows of choices wrap rather than run off the edge, and a scroll bar
    // when it is taller than the screen.
    let page = ctx.content_rect().shrink(6.0);
    window.collapsible(false).resizable(false).anchor(Align2::LEFT_TOP, page.min.to_vec2()).fixed_size(page.size() - vec2(0.0, 40.0)).vscroll(true)
}

/// Bigger controls and text for fingers rather than a mouse pointer.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn touch_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            font.size *= 1.4;
        }
        let spacing = &mut style.spacing;
        spacing.interact_size = vec2(52.0, 48.0);
        spacing.button_padding = vec2(16.0, 10.0);
        spacing.item_spacing = vec2(12.0, 12.0);
        spacing.window_margin = egui::Margin::same(12);
        spacing.slider_width = 220.0;
        spacing.icon_width = 28.0;
        spacing.icon_width_inner = 16.0;
        // Scroll bars always drawn, and wide enough to drag: egui's
        // default floats and fades out until hovered, which never
        // happens on a touch screen, so nothing says there is more.
        spacing.scroll = egui::style::ScrollStyle::solid();
        spacing.scroll.bar_width = 12.0;
    });
}

/// The gap between columns, as a fraction of the card width.
const GAP: f32 = 0.12 * platform::GAP_SCALE;

/// The card width actually used: the chosen size, shrunk if needed so all
/// seven columns (plus margins) fit across the table.
fn fit_card_width(chosen: f32, area: Rect) -> f32 {
    // Seven cards, six gaps and two side margins, each `GAP` card wide.
    let widest = area.width() / (7.0 + 8.0 * GAP);
    if widest.is_finite() && widest > 0.0 { chosen.min(widest).max(1.0) } else { chosen }
}

/// Where everything sits on screen for a given board and card size.
struct Layout {
    w: f32,
    h: f32,
    left: f32,
    gap: f32,
    top_y: f32,
    tab_y: f32,
    waste_fan: f32,
    waste_visible: usize,
    fan_down: f32,
    fan_up: f32,
    /// Per-column squeeze so tall columns fit in the window.
    col_scale: [f32; 7],
}

struct Placed {
    pile: PileId,
    idx: usize,
    rect: Rect,
}

impl Layout {
    fn new(area: Rect, card_w: f32, board: &Board, draw_mode: DrawMode) -> Self {
        let w = fit_card_width(card_w, area);
        let h = w * ASPECT;
        let gap = w * GAP;
        let board_w = 7.0 * w + 6.0 * gap;
        let left = area.left() + ((area.width() - board_w) / 2.0).max(gap);
        let top_y = area.top() + gap;
        let tab_y = top_y + h + gap * 1.5;
        let fan_down = h * 0.10;
        let fan_up = h * 0.27 * platform::FAN_STRETCH;
        let avail = area.bottom() - gap - tab_y;
        let mut col_scale = [1.0; 7];
        for (i, pile) in board.tableau.iter().enumerate() {
            let fanned: f32 = pile
                .iter()
                .take(pile.len().saturating_sub(1))
                .map(|c| if c.face_up { fan_up } else { fan_down })
                .sum();
            if fanned > 0.0 && h + fanned > avail {
                col_scale[i] = ((avail - h) / fanned).clamp(0.3, 1.0);
            }
        }
        Layout {
            w,
            h,
            left,
            gap,
            top_y,
            tab_y,
            waste_fan: w * 0.25,
            waste_visible: draw_mode.count(),
            fan_down,
            fan_up,
            col_scale,
        }
    }

    fn col_x(&self, col: usize) -> f32 {
        self.left + col as f32 * (self.w + self.gap)
    }

    fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }

    fn slot(&self, pile: PileId) -> Rect {
        let min = match pile {
            PileId::Stock => pos2(self.col_x(0), self.top_y),
            PileId::Waste => pos2(self.col_x(1), self.top_y),
            PileId::Foundation(i) => pos2(self.col_x(3 + i), self.top_y),
            PileId::Tableau(i) => pos2(self.col_x(i), self.tab_y),
        };
        Rect::from_min_size(min, self.size())
    }

    /// Cards to draw, bottom to top. Hidden stock and waste cards are left
    /// out; everything that can become visible mid-animation is included.
    fn placed(&self, board: &Board) -> Vec<Placed> {
        let mut out = Vec::with_capacity(60);
        let mut push = |pile, idx, min: Pos2| {
            out.push(Placed { pile, idx, rect: Rect::from_min_size(min, self.size()) })
        };
        if !board.stock.is_empty() {
            push(PileId::Stock, board.stock.len() - 1, self.slot(PileId::Stock).min);
        }
        let n = board.waste.len();
        let first_fanned = n.saturating_sub(self.waste_visible);
        for i in n.saturating_sub(self.waste_visible + 1)..n {
            let k = i.saturating_sub(first_fanned) as f32;
            push(PileId::Waste, i, self.slot(PileId::Waste).min + vec2(k * self.waste_fan, 0.0));
        }
        for f in PileId::FOUNDATIONS {
            for i in 0..board.pile(f).len() {
                push(f, i, self.slot(f).min);
            }
        }
        for (col, pile) in board.tableau.iter().enumerate() {
            let mut y = self.tab_y;
            for (i, c) in pile.iter().enumerate() {
                push(PileId::Tableau(col), i, pos2(self.col_x(col), y));
                y += (if c.face_up { self.fan_up } else { self.fan_down }) * self.col_scale[col];
            }
        }
        out
    }

    fn hit(&self, board: &Board, p: Pos2) -> Option<Placed> {
        self.placed(board).into_iter().rev().find(|pl| pl.rect.contains(p))
    }

    /// The area a dragged run has to overlap to land on `pile`.
    fn drop_rect(&self, board: &Board, pile: PileId) -> Rect {
        let slot = self.slot(pile);
        if let PileId::Tableau(_) = pile
            && let Some(last) = self.placed(board).iter().rev().find(|pl| pl.pile == pile) {
            return slot.union(last.rect);
        }
        slot
    }
}

/// A picture being read and decoded off the UI thread.
struct PictureJob {
    path: std::path::PathBuf,
    /// Just chosen by the player (keep a copy and switch to it), rather than
    /// the table picture already in the settings folder.
    chosen: bool,
    job: Job<PictureRead>,
}

/// A picture read and decoded, with the file's bytes; or why it couldn't be.
type PictureRead = Result<(picture::Picture, Vec<u8>), String>;

/// A solver search running in the background for a hint.
struct HintJob {
    board: Board,
    job: Job<solver::Report>,
}

struct ShownHint {
    action: Action,
    since: Instant,
}

struct Rage {
    style: RageStyle,
    /// When the style's own animation starts: after the wind-up.
    started: Instant,
    /// Where the blow lands, in window coordinates: the punch's impact, the
    /// kick's point on the bottom edge, or the sweep's start (hand position)
    /// with `sweep_dir` giving its direction.
    impact: Pos2,
    sweep_dir: f32,
    /// Only a punch cracks the table.
    crack: Option<Crack>,
    /// The chop's jagged split line.
    seam: Vec<Pos2>,
    /// Which way the cat's first swat goes (they alternate).
    cat_first_swat: f32,
    /// Bullet holes: where and when each round lands.
    holes: Vec<(Pos2, f32)>,
    /// The cards have been thrown (they are no longer drawn on the table).
    launched: bool,
    /// What became of the game, worked out in the background.
    rx: Option<Job<Fate>>,
    fate: Option<Fate>,
}

impl Rage {
    /// Seconds into the style's animation; negative during the wind-up.
    fn t(&self) -> f32 {
        let now = Instant::now();
        if now >= self.started { (now - self.started).as_secs_f32() } else { -(self.started - now).as_secs_f32() }
    }

    /// How red the screen is (0 to 1 of `RAGE_TINT_MAX`): building up over
    /// the wind-up, then fading out fast just before the animation.
    fn tint(&self) -> f32 {
        rage_tint(self.t())
    }
}

/// The wind-up's redness at animation time `t` (negative while winding up).
fn rage_tint(t: f32) -> f32 {
    if t >= 0.0 {
        return 0.0;
    }
    let since = RAGE_WINDUP + t;
    let build = (since / (RAGE_WINDUP - RAGE_TINT_FADE)).clamp(0.0, 1.0);
    let build = build * build * (3.0 - 2.0 * build);
    let fade = (-t / RAGE_TINT_FADE).min(1.0);
    // A slight throb, like a pulse in the temples.
    let throb = 1.0 + 0.12 * (since * 16.0).sin();
    (build * fade * throb).clamp(0.0, 1.0)
}

/// Which effect a timed sound belongs to: it is dropped if that effect
/// ends first (a skipped celebration, a new game in the middle of a deal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CueOwner {
    Rage,
    Deal,
    Win,
}

/// A sound waiting for its moment.
struct Cue {
    at: Instant,
    sound: Sound,
    owner: CueOwner,
}

/// What a move changed, to choose its sound: cards gone home, face-down
/// cards (fewer means one was turned over), the stock, and finished suits.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    home: usize,
    face_down: usize,
    stock: usize,
    suits: usize,
}

struct ActiveCelebration {
    sim: Celebration,
    /// Drawn on a transparent full-screen window instead of inside ours.
    overlay: bool,
    /// Global position of our window's content, for in-window drawing.
    origin: Pos2,
    /// Whether the overlay window has drawn a frame yet. On Windows it stays
    /// hidden until then: a new window there is solid white until painted.
    overlay_painted: bool,
}

pub struct SolitaireApp {
    /// The game for the next deal, and the one on the table.
    kind: GameKind,
    playing: GameKind,
    /// Klondike's state (used while `playing` is Klondike).
    game: Game,
    /// Pyramid's state, the card picked up for pairing, a dragged card (and
    /// where it was grabbed), and Pyramid hints.
    pyr: pyramid::Game,
    pyr_sel: Option<pyramid::Spot>,
    pyr_drag: Option<(pyramid::Spot, Vec2)>,
    pyr_hint_job: Option<pyramid_view::PyHintJob>,
    pyr_hint: Option<(pyramid::Act, Instant)>,
    /// FreeCell's state, a dragged card or run (where from, how many, and
    /// where it was grabbed), and FreeCell hints.
    fc: freecell::Game,
    fc_drag: Option<(freecell::Loc, usize, Vec2)>,
    fc_hint_job: Option<freecell_view::FcHintJob>,
    fc_hint: Option<(freecell::Move, Instant)>,
    /// Spider's state, the suit count for the next deal, a dragged run
    /// (column, first card, where it was grabbed), and Spider hints.
    sp: spider::Game,
    spider_suits: Suits,
    sp_drag: Option<(usize, usize, Vec2)>,
    sp_hint_job: Option<spider_view::SpHintJob>,
    sp_hint: Option<(spider::Act, Instant)>,
    /// Mode for the next deal; can differ from the current game's mode.
    draw_mode: DrawMode,
    /// Level for the next deal, and the level of the deal being played.
    difficulty: Difficulty,
    game_difficulty: Difficulty,
    card_w: f32,
    /// Card move duration; 0 means instant.
    anim_ms: f32,
    celebrate_outside: bool,
    textures: CardTextures,
    drag: Option<Drag>,
    timer: Timer,
    tweens: Tweens,
    last_auto: Instant,
    /// The board's screen area from the most recent frame.
    board_area: Rect,
    pending_deal_anim: bool,
    /// The deal animation playing, how games are dealt (None: a different
    /// style each time, from a shuffle bag), and a one-off style for the
    /// next deal (Developer menu, demo states).
    deal: Option<DealShow>,
    deal_choice: Option<DealStyle>,
    deal_bag: Vec<DealStyle>,
    deal_last: Option<DealStyle>,
    deal_override: Option<DealStyle>,
    celebration: Option<ActiveCelebration>,
    celebrated: bool,
    rng: SplitMix64,
    /// Whether the main window has been switched back to opaque (see logic()).
    root_made_opaque: bool,
    hint_job: Option<HintJob>,
    hint: Option<ShownHint>,
    hint_note: Option<String>,
    /// The last winning line found; reused while the player follows it.
    line: Option<Line>,
    /// Developer tools are shown (see `help::dev_mode`).
    dev: bool,
    /// `BETTER_SOLITAIRE_DEMO=hint`: ask for a hint once the board is up.
    demo_hint: bool,
    rage: Option<Rage>,
    /// Shuffle bag of rage quit styles (what's left of this round) and the
    /// last one used, so the same style never comes up twice running.
    rage_bag: Vec<RageStyle>,
    rage_last: Option<RageStyle>,
    /// Win celebrations come from a shuffle bag too (not remembered between
    /// runs), and a demo can ask for a particular one.
    celebration_bag: Vec<Style>,
    celebration_last: Option<Style>,
    demo_celebration: Option<Style>,
    records: Records,
    /// Records the last win set (celebrated in the win box), and when that
    /// box first appeared.
    win_records: Vec<NewRecord>,
    win_shown: Option<Instant>,
    show_records: bool,
    records_tab: RecordMode,
    confirm_reset: bool,
    trash: Option<(TrashCan, TrashReason)>,
    /// This deal is a surprise unwinnable one; bin it once it has landed.
    game_surprise: bool,
    surprise_pending: bool,
    /// Keep the game in progress between runs (not for demo runs).
    keep_progress: bool,
    /// What `save_progress` last wrote: the game and its move count, or
    /// None for "no game in progress".
    progress_saved: Option<Option<(GameKind, u64, u32)>>,
    /// The next deal must be a real one ("Deal me a real one").
    force_real: bool,
    /// Optional mid-game trash can, and its per-game state.
    midgame_trash: bool,
    /// Sound effects on, and their volume (0 to 1).
    sound: bool,
    volume: f32,
    /// Single sounds turned off (Advanced options).
    sounds_off: Vec<Sound>,
    audio: Audio,
    show_advanced: bool,
    /// Timed sounds for the deal, rage quit or celebration under way.
    cues: Vec<Cue>,
    /// An undo is being performed (it gets its own sound).
    undoing: bool,
    midgame_rolled: bool,
    /// The check and the move count it was for (moves only ever go up, so
    /// the count identifies the position).
    midgame_job: Option<(Job<Verdict>, u32)>,
    /// A short message over the bottom of the table, and when it appeared.
    notice: Option<(String, Instant)>,
    /// Background verdict on the game just abandoned (for the notice).
    last_game: Option<Job<Fate>>,
    /// Background answer to "Am I stuck?".
    stuck_job: Option<Job<Verdict>>,
    /// `BETTER_SOLITAIRE_DEMO=rage`: rage quit once the deal has landed.
    demo_rage: bool,
    /// `BETTER_SOLITAIRE_DEMO=abandon`: play a few moves, then start over.
    demo_abandon: bool,
    /// `BETTER_SOLITAIRE_DEMO=win` in Pyramid: play the last King.
    demo_pyr_win: bool,
    show_help: bool,
    show_about: bool,
    /// The phone and tablet menu (see `mobile_menu_ui`).
    show_menu: bool,
    /// Android: the system's insets, when they were read, and the screen
    /// size they were read for (see `raw_input_hook`).
    #[cfg(target_os = "android")]
    insets: Option<(Instant, Option<Vec2>, Option<egui::SafeAreaInsets>)>,
    show_appearance: bool,
    show_settings: bool,
    table: Table,
    /// The player's own table picture (a copy in the settings folder).
    picture: Option<std::path::PathBuf>,
    picture_mode: PictureMode,
    /// The loaded picture: its path, texture and size in pixels.
    picture_tex: Option<(std::path::PathBuf, TextureHandle, Vec2)>,
    picture_error: Option<String>,
    /// A picture being read and decoded in the background.
    picture_job: Option<PictureJob>,
    /// The table picture that couldn't be loaded this session: shown as the
    /// default table without trying again every frame, but kept in the
    /// settings in case the trouble passes.
    picture_failed: Option<std::path::PathBuf>,
    /// Where settings are kept; None for demo runs, which must never
    /// overwrite the player's settings.
    settings_dir: Option<std::path::PathBuf>,
    /// The settings file is there but couldn't be read: don't save over it.
    settings_unreadable: bool,
    saved: Settings,
    save_due: Option<Instant>,
    bg_textures: HashMap<Background, TextureHandle>,
    deck: art::Deck,
    back: CardBack,
    /// The player's card back picture (a copy in the settings folder), how
    /// it fits, and the loaded pixels.
    back_picture: Option<std::path::PathBuf>,
    back_fit: BackFit,
    back_image: Option<(std::path::PathBuf, Arc<image::RgbaImage>)>,
    back_job: Option<PictureJob>,
    /// Like `picture_failed`, for the card back picture.
    back_failed: Option<std::path::PathBuf>,
    back_error: Option<String>,
    #[cfg(target_os = "macos")]
    menu: Option<help::NativeMenu>,
}

/// The Developer menu in the toolbar where there is no native menu bar
/// (macOS has it there): the same commands, in submenus.
fn developer_menu(ui: &mut egui::Ui) -> Option<MenuCommand> {
    let mut picked = None;
    ui.menu_button("Developer", |ui| {
        let mut pick = |ui: &mut egui::Ui, cmd: MenuCommand, text: &str| {
            if ui.button(text).clicked() {
                picked = Some(cmd);
                ui.close();
            }
        };
        pick(ui, MenuCommand::PreviewCelebration, "Preview win celebration");
        pick(ui, MenuCommand::PreviewTrash, "Preview trash can");
        ui.separator();
        ui.menu_button("Rage quit as", |ui| {
            for style in RageStyle::ALL {
                pick(ui, MenuCommand::RageAs(style), style.name());
            }
        });
        ui.menu_button("Deal as", |ui| {
            for style in DealStyle::ALL {
                pick(ui, MenuCommand::DealAs(style), style.name());
            }
        });
        ui.menu_button("Celebrate as", |ui| {
            for style in Style::ALL {
                pick(ui, MenuCommand::CelebrateAs(style), style.name());
            }
        });
        // Stays open, to try one sound after another.
        ui.menu_button("Play sound", |ui| {
            for group in sound::Group::ALL {
                ui.menu_button(group.name(), |ui| {
                    for &s in Sound::ALL.iter().filter(|s| s.group() == group) {
                        if ui.button(s.id()).clicked() {
                            picked = Some(MenuCommand::PlaySound(s));
                        }
                    }
                });
            }
        });
    });
    picked
}

fn random_seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    1 + SplitMix64::new(nanos as u64).below(999_999_999)
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// Draws a rage quit's limb (or wind, or cat). `shift` moves it from window
/// coordinates into the painter's.
fn paint_limb(rage: &Rage, area: Rect, card_w: f32, painter: &egui::Painter, shift: Vec2) {
    let t = rage.t();
    if t < 0.0 {
        return; // Still winding up.
    }
    let (area, impact) = (area.translate(shift), rage.impact + shift);
    match rage.style {
        RageStyle::Sweep => {
            rage_fx::paint_sweep(painter, area, card_w, impact.x, rage.sweep_dir, impact.y, t);
        }
        RageStyle::Kick => {
            rage_fx::paint_kick(painter, area, card_w, impact.x, t);
        }
        RageStyle::Flip => rage_fx::paint_flip_hands(painter, area, card_w, t),
        RageStyle::Chop => rage_fx::paint_chop_hand(painter, area, card_w, impact.x, t),
        RageStyle::Wind => {
            rage_fx::paint_wind(painter, area, card_w, impact.x, rage.sweep_dir, t);
        }
        RageStyle::Cat => {
            rage_fx::paint_cat(painter, area, card_w, impact, -rage.sweep_dir, rage.cat_first_swat, t);
        }
        RageStyle::Chainsaw => {
            rage_fx::paint_chainsaw(painter, area, card_w, impact.x, rage.sweep_dir, impact.y, t);
        }
        RageStyle::Nuke => rage_fx::paint_nuke(painter, area, card_w, impact, t),
        RageStyle::Axe => rage_fx::paint_axe(painter, card_w, impact, rage.sweep_dir, t),
        RageStyle::Tornado => {
            rage_fx::paint_tornado(painter, area, card_w, impact.x, rage.sweep_dir, t);
        }
        RageStyle::BlackHole => rage_fx::paint_black_hole(painter, card_w, impact, t),
        RageStyle::Wreck => {
            rage_fx::paint_wrecking_ball(painter, area, card_w, rage.sweep_dir, t);
        }
        RageStyle::Burn => {
            rage_fx::paint_fire(painter, area, card_w, impact, t);
        }
        RageStyle::Stomp => {
            rage_fx::paint_stomp(painter, area, card_w, impact, t);
        }
        RageStyle::Dog => {
            rage_fx::paint_dog(painter, area, card_w, impact, rage.sweep_dir, t);
        }
        RageStyle::Misfire => rage_fx::paint_misfire(painter, card_w, &rage.seam, &rage.holes, rage.impact, shift, t),
        RageStyle::Punch | RageStyle::Bullets => {}
    }
}

/// What a rage quit leaves in the table itself (bullet holes, the saw cut,
/// the axe hole, the scorch, the cat's pile): drawn on the table, under any
/// cards flying above it.
fn paint_marks(rage: &Rage, card_w: f32, area: Rect, painter: &egui::Painter, shift: Vec2) {
    let t = rage.t();
    if t < 0.0 {
        return;
    }
    let (area, impact) = (area.translate(shift), rage.impact + shift);
    match rage.style {
        RageStyle::Chainsaw => rage_fx::paint_saw_cut(painter, area, card_w, impact.x, rage.sweep_dir, impact.y, t),
        RageStyle::Nuke => rage_fx::paint_nuke_scorch(painter, card_w, impact, t),
        RageStyle::Axe => rage_fx::paint_axe_hole(painter, card_w, impact, t),
        RageStyle::Bullets => rage_fx::paint_bullets(painter, card_w, &rage.holes, shift, t),
        RageStyle::Cat => rage_fx::paint_cat_mess(painter, card_w, impact, -rage.sweep_dir, t),
        RageStyle::Burn => rage_fx::paint_char(painter, card_w, impact, t),
        RageStyle::Stomp => rage_fx::paint_footprint(painter, card_w, impact, t),
        RageStyle::Dog => rage_fx::paint_puddle(painter, card_w, impact, rage.sweep_dir, t),
        RageStyle::Misfire => rage_fx::paint_misfire_marks(painter, card_w, &rage.seam, &rage.holes, shift, t),
        _ => {}
    }
}

/// Record ribbons in the win box: when the first appears, and the gap
/// between them.
const RIBBON_DELAY: f32 = 0.35;
const RIBBON_STAGGER: f32 = 0.45;
const RIBBON_GOLD: Color32 = Color32::from_rgb(232, 190, 64);

fn ribbon_text(r: NewRecord, level: &str, mode: &str) -> (String, String) {
    let t = |s: u64| fmt_time(Duration::from_secs(s));
    match r {
        NewRecord::FirstWin => ("First win!".into(), format!("Your first {level} win at {mode}")),
        NewRecord::BestTime { secs, was } => ("New best time!".into(), format!("{} (was {})", t(secs), t(was))),
        NewRecord::FewestMoves { moves, was } => ("Fewest moves!".into(), format!("{moves} (was {was})")),
        NewRecord::HighScore { score, was } => ("New high score!".into(), format!("{score} (was {was})")),
        NewRecord::BestStreak { streak } => ("Best streak!".into(), format!("{streak} wins in a row")),
    }
}

/// A gold ribbon that slides in, bursts a few sparks, then gently pulses.
/// `t` is seconds since it should start appearing (negative: not yet).
fn paint_ribbon(ui: &mut egui::Ui, title: &str, detail: &str, t: f32) {
    // Wide enough for both texts, whatever the game and level names.
    let text_w = |s: &str, size: f32| ui.painter().layout_no_wrap(s.to_owned(), FontId::proportional(size), Color32::WHITE).size().x;
    let needed = text_w(title, 17.0) + text_w(detail, 13.0) + 2.0 * 12.0 + 18.0 + 24.0;
    let size = vec2(needed.max(330.0), 40.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if t <= 0.0 {
        return;
    }
    let slide = 1.0 - (1.0 - (t / 0.35).min(1.0)).powi(3);
    let pulse = 1.0 + 0.04 * (t * 5.0).sin() * (-(t - 0.35).max(0.0) * 0.8).exp();
    let r = Rect::from_center_size(rect.center() + vec2((1.0 - slide) * 180.0, 0.0), size * pulse);
    let alpha = slide;
    let painter = ui.painter();
    let notch = 12.0;
    let shape = vec![
        r.left_top(),
        r.right_top(),
        pos2(r.right() - notch, r.center().y),
        r.right_bottom(),
        r.left_bottom(),
        pos2(r.left() + notch, r.center().y),
    ];
    // Concave outline: draw as two convex halves plus a border line.
    let gold = RIBBON_GOLD.gamma_multiply(alpha);
    painter.add(egui::Shape::convex_polygon(vec![shape[0], shape[1], shape[2], shape[5]], gold, Stroke::NONE));
    painter.add(egui::Shape::convex_polygon(vec![shape[5], shape[2], shape[3], shape[4]], gold, Stroke::NONE));
    let mut outline = shape.clone();
    outline.push(shape[0]);
    painter.add(egui::Shape::line(outline, Stroke::new(1.5, Color32::from_rgb(150, 110, 20).gamma_multiply(alpha))));
    let ink = Color32::from_rgb(40, 28, 6).gamma_multiply(alpha);
    painter.text(pos2(r.left() + notch + 10.0, r.center().y), Align2::LEFT_CENTER, title, FontId::proportional(17.0), ink);
    painter.text(pos2(r.right() - notch - 8.0, r.center().y), Align2::RIGHT_CENTER, detail, FontId::proportional(13.0), ink);
    // Sparks from the left end as it lands.
    let spark_t = t - 0.3;
    if (0.0..0.7).contains(&spark_t) {
        let fade = 1.0 - spark_t / 0.7;
        for k in 0..10 {
            let a = k as f32 / 10.0 * std::f32::consts::TAU;
            let d = 8.0 + spark_t * 90.0;
            let p = pos2(r.left() + 6.0, r.center().y) + vec2(a.cos(), a.sin()) * d;
            painter.circle_filled(p, 2.5 * fade + 0.5, Color32::from_rgb(255, 230, 120).gamma_multiply(fade));
        }
    }
}

/// A deal number for the chosen level: from the graded bank for Easy,
/// Medium and Hard, a random shuffle for Classic (or if the bank is empty).
fn deal_for(mode: DrawMode, level: Difficulty, rng: &mut SplitMix64, last: u64) -> (u64, Difficulty) {
    match deal_bank::pick(mode, level, rng, last) {
        Some(seed) => (seed, level),
        None => (1 + rng.below(999_999_999), Difficulty::Classic),
    }
}

/// A finished-but-not-won board for checking the end-of-game animations:
/// `BETTER_SOLITAIRE_DEMO=win`. (`BETTER_SOLITAIRE_DEMO=hint` opens a deal
/// and asks for a hint; `=rage` rage quits once the deal has landed.)
fn demo_win_board() -> Board {
    let mut b = Board::default();
    for (i, s) in Suit::ALL.iter().enumerate() {
        b.tableau[i] = (1..=13).rev().map(|r| Card::new(r, *s).up()).collect();
    }
    b
}

/// Spider one move from a win: seven runs cleared, the last one split.
fn demo_spider_win_board() -> spider::Board {
    let mut b = spider::Board::default();
    for r in 0..7u8 {
        b.done.push(
            (1..=13)
                .map(|rank| {
                    let mut c = Card::new(rank, Suit::Spades).up();
                    c.copy = r;
                    c
                })
                .collect(),
        );
    }
    let card = |rank| {
        let mut c = Card::new(rank, Suit::Spades).up();
        c.copy = 7;
        c
    };
    b.cols[0] = (2..=13).rev().map(card).collect();
    b.cols[1] = vec![card(1)];
    b
}

/// FreeCell with only the Kings left, in order, to finish by itself.
fn demo_freecell_win_board() -> freecell::Board {
    let mut b = freecell::Board::default();
    for (f, s) in Suit::ALL.iter().enumerate() {
        b.foundations[f] = (1..=12).map(|r| Card::new(r, *s).up()).collect();
        b.cols[f * 2] = vec![Card::new(13, *s).up()];
    }
    b
}

/// Pyramid one move from a win: only a King left in the pyramid.
fn demo_pyramid_win_board() -> pyramid::Board {
    let mut b = pyramid::Board::deal(1);
    let king = (0..pyramid::PYRAMID).find(|&i| b.pyramid[i].is_some_and(|c| c.rank == 13)).unwrap_or(0);
    let keep = b.pyramid[king].take();
    b.removed = b.pyramid.iter_mut().filter_map(Option::take).collect();
    b.pyramid[pyramid::PYRAMID - 1] = keep;
    b
}

impl SolitaireApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Only the macOS menu bar and the touch style need it.
        #[cfg(not(any(target_os = "macos", target_os = "android", target_os = "ios")))]
        let _ = cc;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        touch_style(&cc.egui_ctx);
        let demo = std::env::var("BETTER_SOLITAIRE_DEMO").unwrap_or_default();
        let dev = help::dev_mode();
        // Demo runs leave the real settings and records alone, unless a
        // folder is given explicitly with BETTER_SOLITAIRE_CONFIG_DIR.
        let explicit_dir = std::env::var_os("BETTER_SOLITAIRE_CONFIG_DIR").is_some();
        let settings_dir = if demo.is_empty() || explicit_dir { settings::config_dir(dev) } else { None };
        // A file that's there but can't be read is left alone: no saving
        // over it, and the player is told.
        let mut problems = Vec::new();
        let records = match settings_dir.as_deref().map(records::load).transpose() {
            Ok(r) => r.unwrap_or_default(),
            Err(e) => {
                eprintln!("could not read records: {e}");
                problems.push("records");
                Records::default()
            }
        };
        let (mut saved, settings_unreadable) = match settings_dir.as_deref().map(settings::load).transpose() {
            Ok(s) => (s.unwrap_or_default(), false),
            Err(e) => {
                eprintln!("could not read settings: {e}");
                problems.push("settings");
                (Settings::default(), true)
            }
        };
        saved.picture = saved.picture.map(|p| settings::picture_from_file(settings_dir.as_deref(), &p));
        let store_warning = (!problems.is_empty()).then(|| {
            format!("Couldn't read your saved {}; they won't be saved over this time.", problems.join(" or "))
        });
        let mut draw_mode = saved.draw_mode;
        let difficulty = saved.difficulty;
        let mut kind = saved.game;
        let mut rng = SplitMix64::new(random_seed());
        let (seed, mut game_difficulty) = deal_for(draw_mode, difficulty, &mut rng, 0);
        let mut game = Game::new(seed, draw_mode);
        let mut pyr = pyramid::Game::new(1);
        let mut fc = freecell::Game::new(1);
        if kind == GameKind::Pyramid {
            let (seed, level) = pyramid::deal_for(difficulty, &mut rng, 0);
            pyr = pyramid::Game::new(seed);
            game_difficulty = level;
        }
        if kind == GameKind::FreeCell {
            let (seed, level) = freecell::deal_for(difficulty, &mut rng, 0);
            fc = freecell::Game::new(seed);
            game_difficulty = level;
        }
        let mut spider_suits = saved.spider_suits;
        let mut sp = spider::Game::new(1, spider_suits);
        if kind == GameKind::Spider {
            let (seed, level) = spider::deal_for(spider_suits, difficulty, &mut rng, 0);
            sp = spider::Game::new(seed, spider_suits);
            game_difficulty = level;
        }
        // A particular deal for the first game (Classic: its level is unknown).
        if let Some(seed) = std::env::var("BETTER_SOLITAIRE_DEAL").ok().and_then(|v| v.parse::<u64>().ok()) {
            game = Game::new(seed, draw_mode);
            pyr = pyramid::Game::new(seed);
            fc = freecell::Game::new(seed);
            sp = spider::Game::new(seed, spider_suits);
            game_difficulty = Difficulty::Classic;
        }
        // The game left in progress last time, if any: carry on with it.
        // (Not for demo runs, or when a deal is asked for.)
        let keep_progress = demo.is_empty() && settings_dir.is_some();
        let resumed = if keep_progress && std::env::var_os("BETTER_SOLITAIRE_DEAL").is_none() {
            settings_dir.as_deref().and_then(resume::load)
        } else {
            None
        };
        let mut timer = Timer::default();
        let mut game_surprise = false;
        if let Some(r) = resumed.as_ref().map(|r| (r.level, r.surprise, r.elapsed)) {
            (game_difficulty, game_surprise, timer) = (r.0, r.1, Timer::carried_over(r.2));
        }
        let resumed = resumed.map(|r| r.game);
        if let Some(r) = resumed {
            kind = r.kind();
            match r {
                resume::Playing::Klondike(g) => {
                    draw_mode = g.draw_mode;
                    game = g;
                }
                resume::Playing::Pyramid(g) => pyr = g,
                resume::Playing::FreeCell(g) => fc = g,
                resume::Playing::Spider(g) => {
                    spider_suits = g.suits;
                    sp = g;
                }
            }
        }
        let is_resumed = game_surprise || timer.carried > Duration::ZERO || kind_moves(kind, &game, &pyr, &fc, &sp) > 0;
        match demo.as_str() {
            d if d == "win" || d.starts_with("win-") => {
                game.board = demo_win_board();
                pyr.board = demo_pyramid_win_board();
                fc.board = demo_freecell_win_board();
                sp.board = demo_spider_win_board();
            }
            // "Am I stuck?" already unlocked.
            "stuck" => {
                game.moves = STUCK_MIN_MOVES;
                pyr.moves = STUCK_MIN_MOVES;
            }
            // A deal where the first winning line starts in the stock.
            "hint" => game = Game::new(523_323_127, draw_mode),
            _ => {}
        }
        SolitaireApp {
            kind,
            playing: kind,
            game,
            pyr,
            pyr_sel: None,
            pyr_drag: None,
            pyr_hint_job: None,
            pyr_hint: None,
            fc,
            fc_drag: None,
            fc_hint_job: None,
            fc_hint: None,
            sp,
            spider_suits,
            sp_drag: None,
            sp_hint_job: None,
            sp_hint: None,
            difficulty,
            game_difficulty,
            draw_mode,
            // A phone's screen is small enough that cards are always as
            // big as it fits (there's no card size slider there).
            card_w: if platform::MOBILE { MAX_CARD_W } else { saved.card_w.clamp(MIN_CARD_W, MAX_CARD_W) },
            anim_ms: saved.anim_ms.min(MAX_ANIM_MS),
            celebrate_outside: saved.celebrate_outside,
            textures: CardTextures::new(),
            drag: None,
            timer: if demo == "stuck" {
                Timer { started: Instant::now().checked_sub(STUCK_MIN_TIME), ..Timer::default() }
            } else {
                timer
            },
            tweens: Tweens::default(),
            last_auto: Instant::now(),
            board_area: Rect::NOTHING,
            // A game picked up from last time is already dealt.
            pending_deal_anim: !is_resumed,
            deal: None,
            deal_choice: saved.deal,
            deal_bag: saved.deal_bag.clone(),
            deal_last: saved.deal_last,
            deal_override: demo.strip_prefix("deal-").and_then(DealStyle::from_id),
            celebration: None,
            celebrated: false,
            rng,
            root_made_opaque: false,
            hint_job: None,
            hint: None,
            hint_note: None,
            line: None,
            demo_hint: demo == "hint",
            rage: None,
            rage_bag: saved.rage_bag.clone(),
            rage_last: saved.rage_last,
            celebration_bag: Vec::new(),
            celebration_last: None,
            demo_celebration: demo.strip_prefix("win-").and_then(Style::from_id),
            records,
            win_records: Vec::new(),
            win_shown: None,
            show_records: demo == "records",
            records_tab: match kind {
                GameKind::Klondike => RecordMode::klondike(draw_mode),
                GameKind::Pyramid => RecordMode::Pyramid,
                GameKind::FreeCell => RecordMode::FreeCell,
                GameKind::Spider => RecordMode::spider(spider_suits),
            },
            confirm_reset: false,
            trash: None,
            game_surprise,
            keep_progress,
            progress_saved: None,
            surprise_pending: demo == "trash",
            force_real: false,
            midgame_trash: saved.midgame_trash,
            sound: saved.sound,
            volume: saved.volume,
            sounds_off: saved.sounds_off.clone(),
            audio: Audio::default(),
            show_advanced: demo == "advanced",
            cues: Vec::new(),
            undoing: false,
            midgame_rolled: false,
            midgame_job: None,
            notice: store_warning
                .or_else(|| is_resumed.then(|| "Welcome back: here's the game you left.".to_string()))
                .map(|w| (w, Instant::now())),
            last_game: None,
            stuck_job: None,
            demo_rage: demo.starts_with("rage"),
            demo_abandon: demo == "abandon",
            demo_pyr_win: (demo == "win" || demo.starts_with("win-")) && matches!(kind, GameKind::Pyramid | GameKind::Spider),
            show_help: demo == "help",
            show_about: demo == "about",
            show_appearance: demo == "appearance",
            show_settings: demo == "settings",
            show_menu: false,
            #[cfg(target_os = "android")]
            insets: None,
            table: saved.table,
            picture: saved.picture.clone(),
            picture_mode: saved.picture_mode,
            picture_tex: None,
            picture_error: None,
            picture_job: None,
            picture_failed: None,
            bg_textures: HashMap::new(),
            deck: saved.deck,
            back: saved.back,
            back_picture: saved.back_picture.as_deref().map(|p| settings::picture_from_file(settings_dir.as_deref(), p)),
            back_fit: saved.back_fit,
            back_image: None,
            back_job: None,
            back_failed: None,
            back_error: None,
            settings_dir,
            settings_unreadable,
            saved,
            save_due: None,
            #[cfg(target_os = "macos")]
            menu: help::NativeMenu::install(&cc.egui_ctx, dev),
            dev,
        }
    }

    fn won(&self) -> bool {
        match self.playing {
            GameKind::Klondike => self.game.board.is_won(),
            GameKind::Pyramid => self.pyr.board.is_won(),
            GameKind::FreeCell => self.fc.board.is_won(),
            GameKind::Spider => self.sp.board.is_won(),
        }
    }

    fn moves(&self) -> u32 {
        match self.playing {
            GameKind::Klondike => self.game.moves,
            GameKind::Pyramid => self.pyr.moves,
            GameKind::FreeCell => self.fc.moves,
            GameKind::Spider => self.sp.moves,
        }
    }

    /// The game in progress, as what identifies its state: which game, its
    /// deal and its move counter (which every action, undo included, moves
    /// on). None when there is nothing to carry on with: no move made yet,
    /// won, or given up.
    fn progress(&self) -> Option<(GameKind, u64, u32)> {
        (self.moves() > 0 && !self.won() && self.rage.is_none()).then(|| (self.playing, self.seed(), self.moves()))
    }

    /// Keeps the game in progress for next time (or forgets it when there
    /// is none), whenever that changes.
    fn save_progress(&mut self) {
        if !self.keep_progress {
            return;
        }
        let now = self.progress();
        if self.progress_saved == Some(now) {
            return;
        }
        self.progress_saved = Some(now);
        let Some(dir) = self.settings_dir.clone() else { return };
        let result = match now {
            None => resume::clear(&dir),
            Some(_) => {
                let game = match self.playing {
                    GameKind::Klondike => resume::PlayingRef::Klondike(&self.game),
                    GameKind::Pyramid => resume::PlayingRef::Pyramid(&self.pyr),
                    GameKind::FreeCell => resume::PlayingRef::FreeCell(&self.fc),
                    GameKind::Spider => resume::PlayingRef::Spider(&self.sp),
                };
                let s = resume::ToSave {
                    level: self.game_difficulty,
                    surprise: self.game_surprise,
                    elapsed: self.timer.elapsed(),
                    game,
                };
                resume::save(&dir, &s)
            }
        };
        if let Err(e) = result {
            eprintln!("could not save the game in progress to {}: {e}", dir.display());
        }
    }

    fn seed(&self) -> u64 {
        match self.playing {
            GameKind::Klondike => self.game.seed,
            GameKind::Pyramid => self.pyr.seed,
            GameKind::FreeCell => self.fc.seed,
            GameKind::Spider => self.sp.seed,
        }
    }

    /// Points from play, before the time penalty and win bonus.
    fn play_points(&self) -> i32 {
        match self.playing {
            GameKind::Klondike => self.game.score,
            GameKind::Pyramid => self.pyr.score,
            GameKind::FreeCell => self.fc.score,
            GameKind::Spider => self.sp.score,
        }
    }

    fn can_undo_game(&self) -> bool {
        match self.playing {
            GameKind::Klondike => self.game.can_undo(),
            GameKind::Pyramid => self.pyr.can_undo(),
            GameKind::FreeCell => self.fc.can_undo(),
            GameKind::Spider => self.sp.can_undo(),
        }
    }

    fn record_mode(&self) -> RecordMode {
        match self.playing {
            GameKind::Klondike => RecordMode::klondike(self.game.draw_mode),
            GameKind::Pyramid => RecordMode::Pyramid,
            GameKind::FreeCell => RecordMode::FreeCell,
            GameKind::Spider => RecordMode::spider(self.sp.suits),
        }
    }

    /// Card width on screen right now.
    fn card_w_now(&self) -> f32 {
        match self.playing {
            GameKind::Klondike => fit_card_width(self.card_w, self.board_area),
            GameKind::Pyramid => pyramid_view::fit_width(self.card_w, self.board_area),
            GameKind::FreeCell => freecell_view::fit_width(self.card_w, self.board_area),
            GameKind::Spider => spider_view::fit_width(self.card_w, self.board_area),
        }
    }

    /// Every card on the table, whether it shows its face, and where it is
    /// drawn right now (cards inside a pile report the pile's place).
    fn table_cards(&self) -> Vec<(Card, Rect)> {
        match self.playing {
            GameKind::Klondike => {
                let rects = self.card_rects(&self.layout());
                let board = &self.game.board;
                ALL_PILES.iter().flat_map(|&p| board.pile(p).iter()).map(|c| (*c, rects[&key(*c)])).collect()
            }
            GameKind::Pyramid => {
                let rects = self.pyr_card_rects(&self.pyr_layout());
                let b = &self.pyr.board;
                b.stock
                    .iter()
                    .chain(&b.waste)
                    .chain(&b.removed)
                    .chain(b.pyramid.iter().flatten())
                    .map(|c| (*c, rects[&key(*c)]))
                    .collect()
            }
            GameKind::FreeCell => self.fc_cards(),
            GameKind::Spider => self.sp_cards(),
        }
    }

    fn current_settings(&self) -> Settings {
        Settings {
            game: self.kind,
            draw_mode: self.draw_mode,
            spider_suits: self.spider_suits,
            difficulty: self.difficulty,
            card_w: self.card_w,
            anim_ms: self.anim_ms,
            celebrate_outside: self.celebrate_outside,
            deck: self.deck,
            back: self.back,
            back_picture: self.back_picture.as_deref().map(|p| settings::picture_for_file(self.settings_dir.as_deref(), p)),
            back_fit: self.back_fit,
            table: self.table,
            midgame_trash: self.midgame_trash,
            sound: self.sound,
            volume: self.volume,
            sounds_off: self.sounds_off.clone(),
            rage_bag: self.rage_bag.clone(),
            rage_last: self.rage_last,
            deal: self.deal_choice,
            deal_bag: self.deal_bag.clone(),
            deal_last: self.deal_last,
            picture: self.picture.as_deref().map(|p| settings::picture_for_file(self.settings_dir.as_deref(), p)),
            picture_mode: self.picture_mode,
        }
    }

    /// Saves shortly after a change: dragging a slider writes once, not on
    /// every frame, and quitting soon after still keeps the change.
    fn autosave(&mut self, ctx: &egui::Context) {
        const DELAY: Duration = Duration::from_millis(400);
        let current = self.current_settings();
        if current == self.saved {
            self.save_due = None;
            return;
        }
        let due = *self.save_due.get_or_insert_with(|| Instant::now() + DELAY);
        if Instant::now() >= due {
            self.save_now(current);
        } else {
            ctx.request_repaint_after(due - Instant::now());
        }
    }

    fn save_now(&mut self, current: Settings) {
        if let Some(dir) = self.settings_dir.as_ref().filter(|_| !self.settings_unreadable)
            && let Err(e) = settings::save(dir, &current) {
            eprintln!("could not save settings to {}: {e}", dir.display());
        }
        self.saved = current;
        self.save_due = None;
    }

    fn anim_duration(&self) -> Duration {
        Duration::from_secs_f32(self.anim_ms / 1000.0)
    }

    fn layout(&self) -> Layout {
        Layout::new(self.board_area, self.card_w, &self.game.board, self.game.draw_mode)
    }

    /// Starts working out, in the background, what became of the current
    /// game (see `solver::fate`).
    fn judge_game(&self) -> Job<Fate> {
        if self.playing == GameKind::Pyramid {
            let line = self.pyr.line();
            // Banked deals are already proven winnable.
            let dealt_winnable = self.game_difficulty != Difficulty::Classic
                && !self.game_surprise
                && line[0] == pyramid::Board::deal(self.pyr.seed);
            return Job::spawn(move |cancel| pyramid::fate(&line, dealt_winnable, Some(cancel)));
        }
        if self.playing == GameKind::Spider {
            let line = self.sp.line();
            let dealt_winnable =
                self.game_difficulty != Difficulty::Classic && line[0] == spider::Board::deal(self.sp.seed, self.sp.suits);
            return Job::spawn(move |cancel| spider::fate(&line, dealt_winnable, Some(cancel)));
        }
        if self.playing == GameKind::FreeCell {
            let line = self.fc.line();
            let dealt_winnable = self.game_difficulty != Difficulty::Classic && line[0] == freecell::Game::new(self.fc.seed).board;
            return Job::spawn(move |cancel| freecell::fate(&line, dealt_winnable, Some(cancel)));
        }
        let line = self.game.line();
        let mode = self.game.draw_mode;
        // Banked deals are already proven winnable.
        let dealt_winnable =
            self.game_difficulty != Difficulty::Classic && !self.game_surprise && line[0] == Board::deal(self.game.seed);
        Job::spawn(move |cancel| solver::fate(&line, mode, dealt_winnable, 2_000_000, Some(cancel)))
    }

    fn show_notice(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Plays a sound effect, unless sound effects or this one are off.
    fn play(&mut self, sound: Sound) {
        if self.sound && !self.sounds_off.contains(&sound) {
            self.audio.play(sound, self.volume);
        }
    }

    /// Queues sounds for an effect, `(seconds from now, sound)` each.
    fn cue(&mut self, owner: CueOwner, cues: Vec<(f32, Sound)>) {
        let now = Instant::now();
        self.cues
            .extend(cues.into_iter().map(|(t, sound)| Cue { at: now + Duration::from_secs_f32(t.max(0.0)), sound, owner }));
    }

    /// Plays the cues that are due, and drops those whose effect has ended.
    fn fire_cues(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let (rage, deal, win) = (self.rage.is_some(), self.deal.is_some(), self.celebration.is_some());
        let mut due = Vec::new();
        self.cues.retain(|c| {
            let live = match c.owner {
                CueOwner::Rage => rage,
                CueOwner::Deal => deal,
                CueOwner::Win => win,
            };
            if live && c.at <= now {
                due.push(c.sound);
            }
            live && c.at > now
        });
        for sound in due {
            self.play(sound);
        }
        if let Some(next) = self.cues.iter().map(|c| c.at).min() {
            ctx.request_repaint_after(next.saturating_duration_since(now));
        }
    }

    /// The counts a move's sound is chosen from, for the game being played.
    fn tally(&self) -> Tally {
        match self.playing {
            GameKind::Klondike => {
                let b = &self.game.board;
                Tally {
                    home: b.foundations.iter().map(Vec::len).sum(),
                    face_down: b.tableau.iter().flatten().filter(|c| !c.face_up).count(),
                    stock: b.stock.len(),
                    suits: b.foundations.iter().filter(|f| f.len() == 13).count(),
                }
            }
            GameKind::Pyramid => Tally { home: self.pyr.board.removed.len(), stock: self.pyr.board.stock.len(), ..Tally::default() },
            GameKind::FreeCell => {
                let b = &self.fc.board;
                Tally {
                    home: b.foundations.iter().map(Vec::len).sum(),
                    suits: b.foundations.iter().filter(|f| f.len() == 13).count(),
                    ..Tally::default()
                }
            }
            GameKind::Spider => {
                let b = &self.sp.board;
                Tally {
                    home: b.done.iter().map(Vec::len).sum(),
                    face_down: b.cols.iter().flatten().filter(|c| !c.face_up).count(),
                    stock: b.stock.len(),
                    suits: b.done.len(),
                }
            }
        }
    }

    /// The sound for a move (or a drop that didn't take), from what it
    /// changed. `before` is the tally from just before it.
    fn move_sound(&mut self, before: Tally, changed: bool, dropped: bool) {
        if !changed {
            if dropped {
                self.play(Sound::CardInvalid);
            }
            return;
        }
        if self.undoing {
            self.play(Sound::Undo);
            return;
        }
        let after = self.tally();
        self.play(if after.suits > before.suits {
            Sound::SuitDone
        } else if after.home > before.home {
            Sound::Foundation
        } else if after.stock < before.stock {
            Sound::StockDraw
        } else if after.stock > before.stock {
            Sound::StockRecycle
        } else {
            Sound::CardPlace
        });
        if after.face_down < before.face_down {
            self.play(Sound::CardFlip);
        }
    }

    /// "Am I stuck?" opens up after this much play in the current game.
    fn stuck_unlocked(&self) -> bool {
        self.timer.elapsed() >= STUCK_MIN_TIME && self.moves() >= STUCK_MIN_MOVES
    }

    /// Works out in the background whether the game on the table can still
    /// be won.
    fn check_winnable(&self, budget: u64) -> Job<Verdict> {
        match self.playing {
            GameKind::Klondike => {
                let (board, mode) = (self.game.board.clone(), self.game.draw_mode);
                Job::spawn(move |cancel| solver::solve(&board, mode, budget, Some(cancel)).verdict)
            }
            GameKind::Pyramid => {
                let board = self.pyr.board.clone();
                Job::spawn(move |cancel| pyramid::solve(&board, budget, Some(cancel)).verdict)
            }
            GameKind::Spider => {
                let board = self.sp.board.clone();
                Job::spawn(move |cancel| spider::solve(&board, spider::BUDGET, Some(cancel)).verdict)
            }
            GameKind::FreeCell => {
                // FreeCell positions are bigger: a tenth of the budget is
                // plenty and keeps it quick.
                let board = self.fc.board.clone();
                Job::spawn(move |cancel| freecell::solve(&board, (budget / 10).max(freecell::BUDGET), Some(cancel)).verdict)
            }
        }
    }

    fn ask_stuck(&mut self) {
        if !self.stuck_unlocked() || self.stuck_job.is_some() || self.rage.is_some() || self.won() {
            return;
        }
        self.stuck_job = Some(self.check_winnable(2_000_000));
        self.show_notice("Checking...");
    }

    /// Picks up background answers: "Am I stuck?" and the last game's fate.
    fn poll_verdicts(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.stuck_job {
            match job.try_recv() {
                Ok(v) => {
                    self.stuck_job = None;
                    match v {
                        Verdict::Winnable => self.play(Sound::StuckNo),
                        Verdict::Unwinnable => self.play(Sound::StuckYes),
                        Verdict::Unknown => {}
                    }
                    self.show_notice(match v {
                        Verdict::Winnable => "Not stuck: you can still win this one.",
                        Verdict::Unwinnable => "Sorry, you're stuck: this game can't be won from here.",
                        Verdict::Unknown => "Couldn't tell for sure. If there's a way through, it's a long one.",
                    });
                }
                Err(mpsc::TryRecvError::Disconnected) => self.stuck_job = None,
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if let Some(job) = &self.last_game {
            match job.try_recv() {
                Ok(fate) => {
                    self.last_game = None;
                    self.show_notice(match fate {
                        Fate::StillWinnable => "Last game: you could still have won it.".to_string(),
                        Fate::NeverWinnable => "Last game: that deal could never have been won.".to_string(),
                        Fate::BecameUnwinnable { after, exact: true } => {
                            format!("Last game: it was winnable until your {} move.", ordinal(after))
                        }
                        Fate::BecameUnwinnable { after, exact: false } => {
                            format!("Last game: it was lost by your {} move at the latest.", ordinal(after))
                        }
                        Fate::Unknown => "Last game: the solver couldn't tell whether it could be won.".to_string(),
                    });
                }
                Err(mpsc::TryRecvError::Disconnected) => self.last_game = None,
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
    }

    /// Changes the records, on disk as well (re-read first, so another
    /// running copy's games aren't undone). If they can't be saved, the
    /// change still shows for this session.
    fn change_records<R>(&mut self, f: impl Fn(&mut Records) -> R) -> R {
        if let Some(dir) = &self.settings_dir {
            match records::update(dir, &f) {
                Ok((saved, out)) => {
                    self.records = saved;
                    return out;
                }
                Err(e) => eprintln!("could not save records to {}: {e}", dir.display()),
            }
        }
        f(&mut self.records)
    }

    /// A game given up on counts against the streak (surprise deals, which
    /// can't be won, don't count at all).
    fn record_loss(&mut self) {
        if self.moves() > 0 && !self.game_surprise && !self.won() {
            let (mode, level) = (self.record_mode(), self.game_difficulty);
            self.change_records(|r| r.record_loss(mode, level));
        }
    }

    fn record_win(&mut self) {
        if self.game_surprise {
            return;
        }
        let secs = self.timer.elapsed().as_secs();
        let score = scoring::display_score(self.play_points(), secs, true);
        let (mode, level, moves) = (self.record_mode(), self.game_difficulty, self.moves());
        self.win_records = self.change_records(|r| r.record_win(mode, level, secs, moves, score));
    }

    fn new_game(&mut self) {
        // Abandoning a game in progress: say afterwards whether it was lost.
        let abandoned = self.moves() > 0 && !self.won() && self.rage.is_none();
        if abandoned {
            self.record_loss();
        }
        self.win_records.clear();
        self.win_shown = None;
        self.last_game = abandoned.then(|| self.judge_game());
        self.stuck_job = None;
        if !abandoned {
            self.notice = None;
        }
        let kind = self.kind;
        let last = if self.playing == kind { self.seed() } else { 0 };
        let (mut seed, level) = match kind {
            GameKind::Klondike => deal_for(self.draw_mode, self.difficulty, &mut self.rng, last),
            GameKind::Pyramid => pyramid::deal_for(self.difficulty, &mut self.rng, last),
            GameKind::FreeCell => freecell::deal_for(self.difficulty, &mut self.rng, last),
            GameKind::Spider => spider::deal_for(self.spider_suits, self.difficulty, &mut self.rng, last),
        };
        let roll_surprise = !std::mem::take(&mut self.force_real)
            && level != Difficulty::Classic
            && self.rng.below(1000) < SURPRISE_PER_MILLE;
        let surprise = roll_surprise
            .then(|| match kind {
                GameKind::Klondike => deal_bank::pick_unwinnable(self.draw_mode, &mut self.rng),
                GameKind::Pyramid => pyramid::pick_unwinnable(&mut self.rng),
                // Unwinnable FreeCell deals are too rare to keep a pool of.
                GameKind::FreeCell => None,
                // Spider deals cannot be proven unwinnable (yet).
                GameKind::Spider => None,
            })
            .flatten();
        if let Some(s) = surprise {
            seed = s;
        }
        self.game_surprise = surprise.is_some();
        self.surprise_pending = surprise.is_some();
        self.playing = kind;
        match kind {
            GameKind::Klondike => self.game = Game::new(seed, self.draw_mode),
            GameKind::Pyramid => self.pyr = pyramid::Game::new(seed),
            GameKind::FreeCell => self.fc = freecell::Game::new(seed),
            GameKind::Spider => self.sp = spider::Game::new(seed, self.spider_suits),
        }
        self.pyr_sel = None;
        self.pyr_drag = None;
        self.fc_drag = None;
        self.sp_drag = None;
        self.game_difficulty = level;
        self.trash = None;
        self.midgame_rolled = false;
        self.midgame_job = None;
        self.timer = Timer::default();
        self.drag = None;
        self.tweens.clear();
        self.celebration = None;
        self.celebrated = false;
        self.pending_deal_anim = true;
        self.deal = None;
        self.clear_hint();
        self.line = None;
        self.rage = None;
    }

    fn clear_hint(&mut self) {
        // Dropping a job stops its search.
        self.hint_job = None;
        self.cancel_pyr_hint();
        self.cancel_fc_hint();
        self.cancel_sp_hint();
        self.hint = None;
        self.hint_note = None;
    }

    fn request_hint(&mut self) {
        if self.playing == GameKind::Pyramid {
            self.request_pyr_hint();
            return;
        }
        if self.playing == GameKind::FreeCell {
            self.request_fc_hint();
            return;
        }
        if self.playing == GameKind::Spider {
            self.request_sp_hint();
            return;
        }
        if self.game.board.is_won() || self.hint_job.is_some() || self.rage.is_some() || self.trash.is_some() {
            return;
        }
        // Follow the remembered line, except where it says to draw: a fresh
        // search may find a winning move on the board, and players expect
        // "draw" only when the board has nothing.
        match self.action_from_line() {
            Some(Action::Draw) | None => {}
            Some(action) => {
                self.show_hint(action, None);
                return;
            }
        }
        let board = self.game.board.clone();
        let mode = self.game.draw_mode;
        let b = board.clone();
        let job = Job::spawn(move |cancel| solver::solve_for_hint(&b, mode, HINT_BUDGET, Some(cancel)));
        self.hint_job = Some(HintJob { board, job });
        self.hint = None;
        self.hint_note = Some("Thinking...".into());
    }

    fn action_from_line(&mut self) -> Option<Action> {
        let line = self.line.as_mut()?;
        if !line.sync(&self.game.board) {
            self.line = None;
            return None;
        }
        line.next()
    }

    fn show_hint(&mut self, action: Action, note: Option<&str>) {
        self.hint = Some(ShownHint { action, since: Instant::now() });
        self.hint_note = note.map(str::to_owned);
        self.play(Sound::Hint);
    }

    fn show_fallback_hint(&mut self, why: &str) {
        match solver::heuristic_action(&self.game.board) {
            Some(action) => self.show_hint(action, Some(&format!("{why} Best guess:"))),
            None => {
                self.hint = None;
                self.hint_note = Some(format!("{why} No moves left."));
            }
        }
    }

    fn poll_hint(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.hint_job else { return };
        let report = match job.job.try_recv() {
            Ok(report) => report,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.hint_job = None;
                self.hint_note = Some("Hint failed.".into());
                return;
            }
        };
        let job = self.hint_job.take().expect("checked above");
        if job.board != self.game.board {
            return; // The player moved on while we were thinking.
        }
        match report.verdict {
            Verdict::Winnable => {
                self.line = Some(Line::new(job.board, self.game.draw_mode, report.solution));
                match self.action_from_line() {
                    Some(action) => self.show_hint(action, None),
                    None => self.show_fallback_hint("Hint failed."),
                }
            }
            Verdict::Unwinnable => {
                self.line = None;
                self.show_fallback_hint("This game can't be won from here.");
            }
            Verdict::Unknown => self.show_fallback_hint("No sure win found in time."),
        }
    }

    /// Where every card is drawn right now, including mid-flight cards.
    /// Cards that are not drawn (inside the stock) report their pile's slot.
    fn card_rects(&self, layout: &Layout) -> HashMap<CardKey, Rect> {
        let board = &self.game.board;
        let now = Instant::now();
        let mut rects = HashMap::with_capacity(52);
        for pile in ALL_PILES {
            for c in board.pile(pile) {
                rects.insert(key(*c), layout.slot(pile));
            }
        }
        for pl in layout.placed(board) {
            let k = key(board.pile(pl.pile)[pl.idx]);
            rects.insert(k, self.tweens.current(k, pl.rect, now).unwrap_or(pl.rect));
        }
        rects
    }

    /// Runs a game action and animates every card it moved. `overrides`
    /// gives starting positions for cards that are not where the layout
    /// says (cards being dragged).
    fn perform(&mut self, overrides: &[(CardKey, Rect)], action: impl FnOnce(&mut Game) -> bool) -> bool {
        let counts = self.tally();
        let mut before = self.card_rects(&self.layout());
        before.extend(overrides.iter().copied());
        let changed = action(&mut self.game);
        self.animate_from(&before);
        if changed {
            self.clear_hint();
            self.timer.start_if_needed();
            if self.game.board.is_won() {
                self.timer.stop();
            }
            self.start_midgame_check();
        }
        self.move_sound(counts, changed, !overrides.is_empty());
        changed
    }

    /// Optional mid-game trash can: after a move, check in the background
    /// whether the game can still be won (Easy, Medium and Hard only).
    fn start_midgame_check(&mut self) {
        if !self.midgame_trash
            || self.midgame_rolled
            || self.game_surprise
            || self.game_difficulty == Difficulty::Classic
            || self.won()
        {
            return;
        }
        // Only the latest position matters; older checks are dropped.
        self.midgame_job = Some((self.check_winnable(500_000), self.moves()));
    }

    fn poll_midgame(&mut self) {
        let Some((rx, at_moves)) = &self.midgame_job else { return };
        let verdict = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Verdict::Unknown,
        };
        // An undo can make a lost game winnable again: only act on a
        // verdict for the position still on the table.
        let current = *at_moves == self.moves();
        self.midgame_job = None;
        if verdict == Verdict::Unwinnable && current && self.trash.is_none() && self.rage.is_none() {
            self.midgame_rolled = true;
            if self.rng.below(100) < MIDGAME_TRASH_PERCENT {
                self.start_trash(TrashReason::Lost);
            }
        }
    }

    /// Every card on the table goes in the can.
    fn start_trash(&mut self, reason: TrashReason) {
        if self.trash.is_some() || self.rage.is_some() || self.board_area.is_negative() {
            return;
        }
        self.clear_hint();
        self.drag = None;
        self.tweens.clear();
        self.pyr_sel = None;
        self.pyr_drag = None;
        self.fc_drag = None;
        self.sp_drag = None;
        self.deal = None;
        let cards = self.table_cards().into_iter().map(|(c, r)| (key(c), c.face_up, r)).collect();
        self.trash = Some((TrashCan::new(cards, self.board_area, self.card_w_now()), reason));
    }

    fn trash_step(&mut self, ctx: &egui::Context) {
        if self.surprise_pending && self.board_area.is_positive() && self.settled() && self.trash.is_none() {
            self.surprise_pending = false;
            self.start_trash(TrashReason::Surprise);
        }
        self.poll_midgame();
        let mut sound = None;
        if let Some((can, _)) = &mut self.trash {
            let was = can.phase();
            can.step();
            let now = can.phase();
            if now != was {
                sound = match now {
                    TrashPhase::Swallow => Some(Sound::TrashIn),
                    TrashPhase::Shake => Some(Sound::TrashShake),
                    _ => None,
                };
            }
            if now == TrashPhase::Done {
                self.trash = None;
            } else if now != TrashPhase::Full {
                ctx.request_repaint();
            }
        }
        if let Some(sound) = sound {
            self.play(sound);
        }
    }

    fn trash_overlay(&mut self, ctx: &egui::Context) {
        let Some((can, reason)) = &mut self.trash else { return };
        if can.phase() != TrashPhase::Full {
            return;
        }
        let reason = *reason;
        let (title, body) = match reason {
            TrashReason::Surprise => ("Plot twist!", "This deal could never have been won, so it went straight in the trash."),
            TrashReason::Lost => ("Into the trash", "Your moves made this game impossible to win."),
            TrashReason::Preview => ("Trash can", "Developer preview."),
        };
        let mut shake = false;
        let mut deal = false;
        egui::Area::new(egui::Id::unique("trash"))
            .anchor(Align2::CENTER_TOP, vec2(0.0, 140.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(20.0).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(title);
                        ui.label(body);
                        ui.add_space(6.0);
                        let deal_text = if reason == TrashReason::Surprise { "Deal me a real one" } else { "New game" };
                        if ui.button(deal_text).clicked() {
                            deal = true;
                        }
                        if ui.button("Shake them back out").clicked() {
                            shake = true;
                        }
                        ui.weak(if reason == TrashReason::Lost {
                            "Shaking them out puts every card back, so you can undo your way out."
                        } else {
                            "Or click the trash can."
                        });
                    });
                });
            });
        if deal {
            self.force_real = reason == TrashReason::Surprise;
            self.new_game();
        } else if shake
            && let Some((can, _)) = &mut self.trash {
            can.shake();
        }
    }

    fn animate_from(&mut self, before: &HashMap<CardKey, Rect>) {
        let layout = self.layout();
        let dur = self.anim_duration();
        let board = &self.game.board;
        for pl in layout.placed(board) {
            let k = key(board.pile(pl.pile)[pl.idx]);
            if let Some(old) = before.get(&k)
                && old.min.distance(pl.rect.min) > 0.5 {
                self.tweens.start(k, *old, dur, Duration::ZERO);
            }
        }
    }

    /// Starts the deal animation for the game just dealt, in the chosen
    /// style (or the next from the shuffle bag). None at instant speed.
    fn start_deal(&mut self) {
        self.deal = None;
        if self.anim_ms <= 0.0 || !self.board_area.is_positive() {
            return;
        }
        let style = match self.deal_override.take().or(self.deal_choice) {
            Some(s) => s,
            None => {
                let s = crate::cards::next_from_bag(&mut self.deal_bag, self.deal_last, &DealStyle::ALL, &mut self.rng);
                self.deal_last = Some(s);
                s
            }
        };
        let mut cards = Vec::new();
        let dealt = |c: &Card, from: Rect, to: Rect| Dealt { card: key(*c), face_up: c.face_up, from, to };
        match self.playing {
            GameKind::Klondike => {
                let layout = self.layout();
                let rects = self.card_rects(&layout);
                let from = layout.slot(PileId::Stock);
                // In dealing order: across the columns, row by row.
                for row in 0..7 {
                    for col in row..7 {
                        if let Some(c) = self.game.board.tableau[col].get(row) {
                            cards.push(dealt(c, from, rects[&key(*c)]));
                        }
                    }
                }
                if style.moves_whole_deck() {
                    cards.extend(self.game.board.stock.iter().rev().map(|c| dealt(c, from, from)));
                }
            }
            GameKind::Pyramid => {
                let layout = self.pyr_layout();
                let rects = self.pyr_card_rects(&layout);
                let from = layout.slot(pyramid_view::Place::Stock);
                cards.extend(self.pyr.board.pyramid.iter().flatten().map(|c| dealt(c, from, rects[&key(*c)])));
                if style.moves_whole_deck() {
                    cards.extend(self.pyr.board.stock.iter().rev().map(|c| dealt(c, from, from)));
                }
            }
            GameKind::FreeCell => {
                // No stock in FreeCell: the deck sits in the first free cell.
                let layout = self.fc_layout();
                let rects = self.fc_card_rects(&layout);
                let from = layout.slot(freecell::Loc::Cell(0));
                let b = &self.fc.board;
                // Across the columns, row by row (any Aces already went up).
                cards.extend(b.foundations.iter().flatten().map(|c| dealt(c, from, rects[&key(*c)])));
                for row in 0..7 {
                    for col in &b.cols {
                        if let Some(c) = col.get(row) {
                            cards.push(dealt(c, from, rects[&key(*c)]));
                        }
                    }
                }
            }
            GameKind::Spider => {
                let layout = self.sp_layout();
                let rects = self.sp_card_rects(&layout);
                let from = layout.slot(spider_view::Place::Stock);
                let b = &self.sp.board;
                for row in 0..6 {
                    for col in &b.cols {
                        if let Some(c) = col.get(row) {
                            cards.push(dealt(c, from, rects[&key(*c)]));
                        }
                    }
                }
                if style.moves_whole_deck() {
                    cards.extend(b.stock.iter().rev().map(|c| dealt(c, from, rects[&key(*c)])));
                }
            }
        }
        let speed = (self.anim_ms / 180.0).max(0.25);
        let seed = self.rng.next_u64();
        self.deal = Some(DealShow::new(style, cards, self.board_area, self.card_w_now(), speed, seed));
        self.cue(CueOwner::Deal, sound::deal_cues(style));
    }

    /// Nothing is moving: no card tweens and no deal animation.
    fn settled(&self) -> bool {
        !self.tweens.active() && self.deal.is_none()
    }

    fn undo(&mut self) {
        // A won game is over (and already in the records).
        if self.trash.is_some() || self.won() {
            return;
        }
        self.undoing = true;
        match self.playing {
            GameKind::Klondike => {
                self.perform(&[], |g| g.undo());
            }
            GameKind::Pyramid => {
                self.pyr_perform(&[], |g| g.undo());
            }
            GameKind::FreeCell => {
                self.fc_perform(&[], |g| g.undo());
            }
            GameKind::Spider => {
                self.sp_perform(&[], |g| g.undo());
            }
        }
        self.undoing = false;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (undo, new, hint, help_key) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                i.consume_key(egui::Modifiers::NONE, egui::Key::H),
                i.consume_key(egui::Modifiers::NONE, egui::Key::F1),
            )
        });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::M)) {
            self.sound = !self.sound;
            self.show_notice(if self.sound { "Sound on." } else { "Sound off. Press M to turn it back on." });
        }
        if help_key {
            self.show_help = true;
        }
        if hint {
            self.request_hint();
        }
        // On macOS the menu bar owns Cmd+Z and Cmd+N (see run_menu_command).
        if undo && self.rage.is_none() && cfg!(not(target_os = "macos")) {
            self.undo();
        }
        if new && cfg!(not(target_os = "macos")) {
            self.new_game();
        }
    }

    fn auto_complete_step(&mut self, ctx: &egui::Context) {
        if self.playing == GameKind::FreeCell {
            self.fc_auto_complete_step(ctx);
            return;
        }
        if self.playing != GameKind::Klondike
            || self.drag.is_some()
            || self.rage.is_some()
            || !self.game.board.can_auto_complete()
        {
            return;
        }
        let step = self.anim_duration().mul_f32(0.45).max(Duration::from_millis(16));
        if self.last_auto.elapsed() >= step {
            if let Some((from, to)) = self.game.board.next_foundation_move() {
                self.perform(&[], |g| g.try_move(from, 1, to));
            }
            self.last_auto = Instant::now();
        }
        ctx.request_repaint_after(step);
    }

    /// Where flying cards may go (global coordinates), whether that needs
    /// the overlay window, and the global position of our window's content.
    fn fly_area(&self, ctx: &egui::Context) -> (Rect, bool, Pos2) {
        let info = ctx.input(|i| i.viewport().clone());
        let origin = info.inner_rect.map(|r| r.min).unwrap_or(Pos2::ZERO);
        let window = self.board_area.translate(origin.to_vec2());
        match (self.celebrate_outside && platform::SEPARATE_WINDOWS, info.inner_rect, info.monitor_size) {
            (true, Some(inner), Some(monitor)) => {
                // Assume the window's monitor starts at the origin when the
                // window fits there; otherwise just give it plenty of room.
                let screen = Rect::from_min_size(Pos2::ZERO, monitor);
                let b = if screen.contains_rect(inner) { screen } else { inner.expand(300.0) };
                (b, true, origin)
            }
            _ => (window, false, origin),
        }
    }

    /// Punch the table: crack, shake, and (a moment later) every card flies
    /// off. Meanwhile the solver works out whether the game could be won.
    /// Rage quit in a random style (or the given one, for dev mode).
    fn rage_quit(&mut self) {
        if self.rage.is_some() || self.trash.is_some() || self.won() {
            return;
        }
        let style = rage_fx::next_style(&mut self.rage_bag, self.rage_last, &mut self.rng);
        self.rage_last = Some(style);
        self.rage_quit_as(style);
    }

    fn rage_quit_as(&mut self, style: RageStyle) {
        if self.rage.is_some() || self.trash.is_some() || self.won() {
            return;
        }
        self.clear_hint();
        self.deal = None;
        self.drag = None;
        self.pyr_drag = None;
        self.fc_drag = None;
        self.sp_drag = None;
        self.pyr_sel = None;
        self.tweens.clear();
        self.celebration = None;
        self.timer.stop();
        let a = self.board_area;
        let (fx, fy) = (self.rng.below(1000) as f32 / 1000.0, self.rng.below(1000) as f32 / 1000.0);
        let card_w = self.card_w_now();
        let sweep_dir = if self.rng.below(2) == 0 { 1.0 } else { -1.0 };
        let (impact, crack) = match style {
            RageStyle::Punch => (
                pos2(a.left() + a.width() * (0.3 + 0.4 * fx), a.top() + a.height() * (0.35 + 0.35 * fy)),
                Some(Crack::new(self.rng.next_u64(), card_w)),
            ),
            // The hand starts just off the side it comes from, at tableau height.
            RageStyle::Sweep => {
                let x = if sweep_dir > 0.0 { a.left() - card_w } else { a.right() + card_w };
                (pos2(x, a.top() + a.height() * (0.3 + 0.2 * fy)), None)
            }
            RageStyle::Kick => (pos2(a.left() + a.width() * (0.35 + 0.3 * fx), a.bottom()), None),
            RageStyle::Flip => (a.center(), None),
            RageStyle::Chop => (pos2(a.left() + a.width() * (0.38 + 0.24 * fx), a.top()), None),
            // The wind starts just off the side it blows from.
            RageStyle::Wind => {
                let x = if sweep_dir > 0.0 { a.left() - card_w * 0.5 } else { a.right() + card_w * 0.5 };
                (pos2(x, a.center().y), None)
            }
            RageStyle::Cat => (pos2(a.center().x + (fx - 0.5) * card_w * 2.0, a.top() + a.height() * 0.42), None),
            // The blade tip starts just off the side it comes from.
            RageStyle::Chainsaw => {
                let x = if sweep_dir > 0.0 { a.left() - card_w * 0.3 } else { a.right() + card_w * 0.3 };
                (pos2(x, a.top() + a.height() * (0.3 + 0.25 * fy)), None)
            }
            RageStyle::Nuke => (pos2(a.center().x + (fx - 0.5) * card_w * 2.0, a.top() + a.height() * (0.5 + 0.15 * fy)), None),
            RageStyle::Axe => {
                (pos2(a.left() + a.width() * (0.35 + 0.3 * fx), a.top() + a.height() * (0.3 + 0.25 * fy)), None)
            }
            RageStyle::Bullets => (a.center(), None),
            // The funnel starts off the side it comes from.
            RageStyle::Tornado => {
                let x = if sweep_dir > 0.0 { a.left() - card_w * 2.5 } else { a.right() + card_w * 2.5 };
                (pos2(x, a.bottom()), None)
            }
            RageStyle::BlackHole => (a.center() + vec2((fx - 0.5) * card_w * 2.0, (fy - 0.5) * card_w), None),
            RageStyle::Wreck => (a.center(), None),
            RageStyle::Burn => (pos2(a.left() + a.width() * (0.2 + 0.6 * fx), a.top() + a.height() * (0.2 + 0.5 * fy)), None),
            RageStyle::Stomp => (
                pos2(a.left() + a.width() * (0.3 + 0.4 * fx), a.top() + a.height() * (0.3 + 0.3 * fy)),
                Some(Crack::new(self.rng.next_u64(), card_w * 1.6)),
            ),
            // Where the dog ends up doing its business.
            RageStyle::Dog => (pos2(a.center().x + (fx - 0.5) * card_w * 2.0, a.top() + a.height() * 0.5), None),
            // Where the firework is set down and lit.
            RageStyle::Misfire => (pos2(a.left() + a.width() * (0.3 + 0.4 * fx), a.top() + a.height() * (0.35 + 0.3 * fy)), None),
        };
        // Bullets: where the rounds land. The misfire: its path (in `seam`)
        // and its bangs.
        let mut holes =
            if style == RageStyle::Bullets { rage_fx::bullet_holes(self.rng.next_u64(), a, card_w) } else { Vec::new() };

        let mut seam = if style == RageStyle::Chop { rage_fx::chop_seam(self.rng.next_u64(), a, card_w) } else { Vec::new() };
        if style == RageStyle::Misfire {
            let (path, bangs) = rage_fx::misfire_path(self.rng.next_u64(), a, card_w, impact);
            seam = path;
            holes = bangs;
        }
        let cat_first_swat = if self.rng.below(2) == 0 { 1.0 } else { -1.0 };

        self.record_loss();
        let rx = self.judge_game();
        self.rage = Some(Rage {
            style,
            started: Instant::now() + Duration::from_secs_f32(RAGE_WINDUP),
            impact,
            sweep_dir,
            crack,
            seam,
            cat_first_swat,
            holes,
            launched: false,
            rx: Some(rx),
            fate: None,
        });
        let mut cues = vec![(0.0, Sound::RageWindup)];
        cues.extend(sound::rage_cues(style).into_iter().map(|(t, s)| (RAGE_WINDUP + t, s)));
        self.cue(CueOwner::Rage, cues);
    }

    fn rage_step(&mut self, ctx: &egui::Context) {
        let Some(rage) = &mut self.rage else { return };
        if let Some(rx) = &rage.rx {
            match rx.try_recv() {
                Ok(f) => {
                    rage.fate = Some(f);
                    rage.rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    rage.fate = Some(Fate::Unknown);
                    rage.rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if rage.t() < RAGE_SHAKE.max(RAGE_CRACK_GROW).as_secs_f32() {
            ctx.request_repaint();
        }
        // The punch and kick throw the cards when they connect; the sweep's
        // cards each wait for the arm to reach them.
        let launch_at = match rage.style {
            RageStyle::Punch => RAGE_LAUNCH,
            RageStyle::Sweep
            | RageStyle::Wind
            | RageStyle::Cat
            | RageStyle::Chainsaw
            | RageStyle::Bullets
            | RageStyle::Tornado
            | RageStyle::BlackHole
            | RageStyle::Wreck
            | RageStyle::Burn
            | RageStyle::Dog
            | RageStyle::Misfire => Duration::ZERO,
            RageStyle::Stomp => Duration::from_secs_f32(rage_fx::STOMP_HIT),
            RageStyle::Nuke => Duration::from_secs_f32(rage_fx::NUKE_DROP),
            RageStyle::Axe => Duration::from_secs_f32(rage_fx::AXE_LAST),
            RageStyle::Kick => Duration::from_secs_f32(rage_fx::KICK_HIT),
            RageStyle::Flip => Duration::from_secs_f32(rage_fx::FLIP_START + 0.2),
            RageStyle::Chop => Duration::from_secs_f32(rage_fx::CHOP_HIT + 0.1),
        };
        // The cat keeps swishing its tail; everything else settles.
        // Keep animating for as long as any style can run (the fire and the
        // dog take a while); the cat's pile keeps steaming for good.
        if rage.style == RageStyle::Cat || rage.t() < 8.0 {
            ctx.request_repaint();
        }
        if rage.launched || rage.t() < launch_at.as_secs_f32() {
            return;
        }
        rage.launched = true;
        let scatter = sound::rage_scatters(rage.style);
        let (bounds, overlay, origin) = self.fly_area(ctx);
        if scatter {
            self.play(Sound::CardsScatter);
        }
        let table = self.table_cards();
        let card_w = self.card_w_now();
        let card_size = vec2(card_w, card_w * ASPECT);
        let cards = table.iter().map(|(c, r)| (key(*c), c.face_up, r.center() + origin.to_vec2())).collect();
        let rage = self.rage.as_ref().expect("checked");
        let impact = rage.impact + origin.to_vec2();
        let area = self.board_area.translate(origin.to_vec2());
        let throw = match rage.style {
            RageStyle::Punch => Throw::Radial { impact },
            RageStyle::Kick => Throw::Kick { origin: impact },
            RageStyle::Sweep => Throw::Sweep { start_x: impact.x, dir: rage.sweep_dir, speed: rage_fx::SWEEP_SPEED },
            RageStyle::Flip => Throw::Flip { top: area.top(), bottom: area.bottom(), center_x: area.center().x },
            RageStyle::Chop => Throw::Chop { seam_x: impact.x, gap: card_w * 1.2 },
            RageStyle::Wind => Throw::Wind { start_x: impact.x, dir: rage.sweep_dir, speed: rage_fx::WIND_SPEED },
            RageStyle::Cat => Throw::Cat { center: impact, sit: rage_fx::CAT_SQUAT },
            RageStyle::Chainsaw => Throw::Saw {
                y: impact.y,
                start_x: impact.x,
                dir: rage.sweep_dir,
                speed: rage_fx::SAW_SPEED,
                rev: rage_fx::SAW_REV,
            },
            RageStyle::Nuke | RageStyle::Axe | RageStyle::Stomp => Throw::Radial { impact },
            RageStyle::Bullets | RageStyle::Misfire => Throw::Shot,
            RageStyle::Tornado => Throw::Tornado { start_x: impact.x, dir: rage.sweep_dir, speed: rage_fx::TORNADO_SPEED },
            RageStyle::BlackHole => Throw::BlackHole { center: impact },
            // Explicit delays say when the ball reaches each card.
            RageStyle::Wreck => Throw::Sweep { start_x: area.left(), dir: rage.sweep_dir, speed: 1.0 },
            RageStyle::Burn => Throw::Burn { origin: impact, speed: rage_fx::FIRE_SPEED },
            RageStyle::Dog => {
                let (start, speed) = rage_fx::dog_run(area, card_w, rage.sweep_dir);
                Throw::Sweep { start_x: start, dir: rage.sweep_dir, speed }
            }
        };
        // The cat's frenzy: each swat sends off a share of the cards on its
        // side, nearest the cat first.
        let delays = (rage.style == RageStyle::Cat).then(|| {
            let mut delays = vec![rage_fx::CAT_SQUAT; table.len()];
            for side in [-1.0f32, 1.0] {
                let swats: Vec<f32> = (0..rage_fx::CAT_SWATS.len())
                    .filter(|&i| rage_fx::cat_swat_dir(i, rage.cat_first_swat) == side)
                    .map(|i| rage_fx::CAT_SWATS[i])
                    .collect();
                let mut mine: Vec<usize> = (0..table.len())
                    .filter(|&i| (table[i].1.center().x - rage.impact.x).signum() * side >= 0.0)
                    .filter(|&i| side > 0.0 || table[i].1.center().x != rage.impact.x)
                    .collect();
                mine.sort_by(|&a, &b| {
                    let d = |i: usize| (table[i].1.center().x - rage.impact.x).abs();
                    d(a).total_cmp(&d(b))
                });
                let per = mine.len().div_ceil(swats.len().max(1)).max(1);
                for (n, &i) in mine.iter().enumerate() {
                    delays[i] = swats[(n / per).min(swats.len() - 1)] + 0.04 + (n % per) as f32 * 0.012;
                }
            }
            delays
        });
        // The nuke's shockwave reaches each card in turn; bullets knock each
        // card off when a round first lands on it (or the nearest one).
        let delays = delays.or_else(|| match rage.style {
            RageStyle::Nuke => Some(table.iter().map(|(_, r)| (r.center() + origin.to_vec2()).distance(impact) / rage_fx::NUKE_WAVE).collect()),
            RageStyle::Bullets => Some(
                table
                    .iter()
                    .map(|(_, r)| {
                        let hit = rage.holes.iter().filter(|(p, _)| r.contains(*p)).map(|h| h.1).fold(f32::INFINITY, f32::min);
                        if hit.is_finite() {
                            hit + 0.02
                        } else {
                            let near = rage.holes.iter().min_by(|a, b| a.0.distance(r.center()).total_cmp(&b.0.distance(r.center())));
                            near.map_or(0.0, |h| h.1 + 0.05)
                        }
                    })
                    .collect(),
            ),
            // The misfire: a card goes when the rocket skids into it or a bang
            // goes off near it, and the last bang takes the rest.
            RageStyle::Misfire => Some(
                table
                    .iter()
                    .map(|(_, r)| {
                        let c = r.center() + origin.to_vec2();
                        let reach = r.width() * 0.8;
                        let skid = rage.seam.iter().position(|p| (*p + origin.to_vec2()).distance(c) < reach).map(|k| rage_fx::MISFIRE_LIT + k as f32 / 60.0);
                        let bang = rage.holes.iter().filter(|(p, _)| (*p + origin.to_vec2()).distance(c) < card_w * 2.5).map(|b| b.1).fold(f32::INFINITY, f32::min);
                        let last = rage.holes.last().map_or(0.0, |b| b.1);
                        skid.unwrap_or(f32::INFINITY).min(bang).min(last)
                    })
                    .collect(),
            ),
            RageStyle::Wreck => Some(
                table
                    .iter()
                    .map(|(_, r)| {
                        // The first moment the ball touches the card.
                        let c = r.center() + origin.to_vec2();
                        let reach = rage_fx::ball_radius(card_w) + card_w * 0.5;
                        let steps = 120;
                        (0..=steps)
                            .map(|i| rage_fx::BALL_SWING * i as f32 / steps as f32)
                            .find(|&t| rage_fx::wrecking_ball(area, card_w, rage.sweep_dir, t).1.distance(c) < reach)
                            .unwrap_or_else(|| {
                                (0..=steps)
                                    .map(|i| rage_fx::BALL_SWING * i as f32 / steps as f32)
                                    .min_by(|&a, &b| {
                                        let d = |t| (rage_fx::wrecking_ball(area, card_w, rage.sweep_dir, t).1.x - c.x).abs();
                                        d(a).total_cmp(&d(b))
                                    })
                                    .unwrap_or(0.0)
                            })
                    })
                    .collect(),
            ),
            _ => None,
        });
        // Rounds hit whatever card is in their way, even one in the air.
        let hits = if rage.style == RageStyle::Bullets { rage.holes.iter().map(|(p, at)| (*p + origin.to_vec2(), *at)).collect() } else { Vec::new() };
        let soot = match rage.style {
            RageStyle::Nuke => Some((impact, card_w * 4.5)),
            RageStyle::Misfire => rage.holes.last().map(|(p, _)| (*p + origin.to_vec2(), card_w * 4.0)),
            _ => None,
        };
        let sim = Celebration::blast(BlastSetup {
            cards,
            throw,
            delays,
            card_size,
            bounds,
            seed: self.rng.next_u64(),
            hits,
            soot,
        });
        self.celebration = Some(ActiveCelebration { sim, overlay, origin, overlay_painted: false });
    }

    /// Board shake right after the punch.
    fn shake(&self) -> Vec2 {
        let Some(rage) = &self.rage else { return Vec2::ZERO };
        let t = rage.t();
        if t < 0.0 {
            // The wind-up: trembling that builds to a rattle, settling as
            // the red drains away.
            let since = RAGE_WINDUP + t;
            let k = (since / (RAGE_WINDUP - RAGE_TINT_FADE)).clamp(0.0, 1.0);
            let settle = (-t / RAGE_TINT_FADE).min(1.0);
            let amp = (1.5 + 9.0 * k * k) * settle;
            return vec2((since * 71.0).sin() + 0.5 * (since * 131.0).sin(), (since * 83.0).cos() * 0.8) * amp;
        }
        match rage.style {
            RageStyle::Punch => {
                if t >= RAGE_SHAKE.as_secs_f32() {
                    return Vec2::ZERO;
                }
                let k = 1.0 - t / RAGE_SHAKE.as_secs_f32();
                vec2((t * 90.0).sin(), (t * 73.0).cos()) * 12.0 * k
            }
            // The table jumps when the boot connects.
            RageStyle::Kick => {
                let u = t - rage_fx::KICK_HIT;
                if !(0.0..0.45).contains(&u) {
                    return Vec2::ZERO;
                }
                let k = 1.0 - u / 0.45;
                vec2((u * 60.0).sin() * 4.0, -(u * 40.0).cos().abs() * 22.0) * k
            }
            RageStyle::Chop => {
                let u = t - rage_fx::CHOP_HIT;
                if !(0.0..0.35).contains(&u) {
                    return Vec2::ZERO;
                }
                let k = 1.0 - u / 0.35;
                vec2((u * 80.0).sin() * 6.0, (u * 70.0).cos() * 10.0) * k
            }
            RageStyle::Cat => {
                let u = t - rage_fx::CAT_LAND;
                if !(0.0..0.2).contains(&u) { Vec2::ZERO } else { vec2(0.0, (u * 50.0).sin() * 5.0 * (1.0 - u / 0.2)) }
            }
            RageStyle::Chainsaw => {
                if t < rage_fx::SAW_REV { vec2(0.0, (t * 50.0).sin() * 1.5) } else if t < 4.0 { vec2((t * 97.0).sin() * 3.0, (t * 83.0).cos() * 2.5) } else { Vec2::ZERO }
            }
            RageStyle::Nuke => {
                let u = t - rage_fx::NUKE_DROP;
                if !(0.0..0.9).contains(&u) {
                    return Vec2::ZERO;
                }
                let k = 1.0 - u / 0.9;
                vec2((u * 70.0).sin(), (u * 61.0).cos()) * 24.0 * k * k
            }
            RageStyle::Axe => {
                let u = rage_fx::AXE_CHOPS.iter().map(|c| t - c).filter(|u| *u >= 0.0).fold(f32::INFINITY, f32::min);
                if u < 0.18 { vec2((u * 90.0).sin() * 3.0, (u * 60.0).cos() * 9.0) * (1.0 - u / 0.18) } else { Vec2::ZERO }
            }
            RageStyle::Bullets => {
                let end = rage_fx::bullets_end(self.rage.as_ref().map_or(&[][..], |r| &r.holes));
                if t < end + 0.05 { vec2((t * 140.0).sin() * 2.5, (t * 113.0).cos() * 2.5) } else { Vec2::ZERO }
            }
            RageStyle::Stomp => {
                let u = t - rage_fx::STOMP_HIT;
                if !(0.0..0.6).contains(&u) {
                    return Vec2::ZERO;
                }
                let k = 1.0 - u / 0.6;
                vec2((u * 55.0).sin() * 8.0, -(u * 45.0).cos().abs() * 26.0) * k * k
            }
            RageStyle::Wreck => {
                let u = (t - rage_fx::BALL_SWING / 2.0).abs();
                if u < 0.3 { vec2((t * 70.0).sin() * 6.0, (t * 53.0).cos() * 4.0) * (1.0 - u / 0.3) } else { Vec2::ZERO }
            }
            RageStyle::Tornado | RageStyle::BlackHole => {
                if t < 3.0 { vec2((t * 41.0).sin(), (t * 37.0).cos()) * 2.0 } else { Vec2::ZERO }
            }
            RageStyle::Misfire => {
                // A jolt at every bang, the biggest at the last.
                let n = self.rage.as_ref().map_or(0, |r| r.holes.len());
                self.rage.as_ref().map_or(Vec2::ZERO, |r| {
                    r.holes.iter().enumerate().fold(Vec2::ZERO, |acc, (k, (_, at))| {
                        let u = t - at;
                        if !(0.0..0.35).contains(&u) {
                            return acc;
                        }
                        let big = if k + 1 == n { 18.0 } else { 8.0 };
                        acc + vec2((u * 80.0).sin(), (u * 67.0).cos()) * big * (1.0 - u / 0.35)
                    })
                })
            }
            RageStyle::Sweep | RageStyle::Flip | RageStyle::Wind | RageStyle::Burn | RageStyle::Dog => Vec2::ZERO,
        }
    }

    /// Is the table itself moving (flipped or split), so the normal table
    /// and its outlines should not be drawn?
    fn table_moving(&self) -> bool {
        self.rage.as_ref().is_some_and(|r| {
            let t = r.t();
            (r.style == RageStyle::Flip && t > rage_fx::FLIP_START) || (r.style == RageStyle::Chop && t > rage_fx::CHOP_HIT)
        })
    }

    /// The arm or boot, drawn over the table.
    /// The arm, hand, boot, wind or cat, drawn on the table. Once cards are
    /// in the air it is drawn with them instead (see `show_celebration`), so
    /// it stays in front of them.
    fn paint_rage_limb(&self, painter: &egui::Painter) {
        if self.celebration.is_none()
            && let Some(rage) = &self.rage {
            paint_limb(rage, self.board_area, self.card_w_now(), painter, Vec2::ZERO);
        }
    }

    fn rage_overlay(&mut self, ctx: &egui::Context) {
        let Some(rage) = &self.rage else { return };
        let rage_style = rage.style;
        let message = match rage.fate {
            None => "Checking whether this game could have been won...".to_string(),
            Some(Fate::StillWinnable) => "Ouch. You could still have won this one.".to_string(),
            Some(Fate::NeverWinnable) => "Fair enough. This deal could never have been won.".to_string(),
            Some(Fate::BecameUnwinnable { after, exact: true }) => {
                format!("You were stuck. This deal was winnable until your {} move.", ordinal(after))
            }
            Some(Fate::BecameUnwinnable { after, exact: false }) => {
                format!("You were stuck. This deal was winnable, but lost by your {} move at the latest.", ordinal(after))
            }
            Some(Fate::Unknown) => "The solver couldn't tell whether this game could have been won.".to_string(),
        };
        let stats = format!("Time {}   Moves {}", fmt_time(self.timer.elapsed()), self.moves());
        // The cat's and the dog's parting gifts stay in view: the box sits low.
        let (align, offset) =
            if matches!(rage_style, RageStyle::Cat | RageStyle::Dog) { (Align2::CENTER_BOTTOM, vec2(0.0, -60.0)) } else { (Align2::CENTER_CENTER, Vec2::ZERO) };
        egui::Area::new(egui::Id::unique("rage"))
            .anchor(align, offset)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(20.0).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(egui::RichText::new("Rage quit").color(RAGE_RED));
                        ui.weak(rage_style.flavour());
                        ui.label(message);
                        ui.weak(stats);
                        if ui.button("New game").clicked() {
                            self.new_game();
                        }
                    });
                });
            });
    }

    fn start_celebration(&mut self, ctx: &egui::Context, foundations: [Vec<CardKey>; 4], style: Option<Style>) {
        let (bounds, overlay, origin) = self.fly_area(ctx);
        let card_w = self.card_w_now();
        let card_size = vec2(card_w, card_w * ASPECT);
        let foundations = std::array::from_fn(|f| {
            // Pyramid's cleared cards all leave from the one pile.
            let slot = match self.playing {
                GameKind::Klondike => self.layout().slot(PileId::Foundation(f)),
                GameKind::Pyramid => self.pyr_layout().slot(pyramid_view::Place::Removed),
                GameKind::FreeCell => self.fc_layout().slot(freecell::Loc::Found(f)),
                GameKind::Spider => self.sp_layout().slot(spider_view::Place::Done(f)),
            };
            (foundations[f].clone(), slot.center() + origin.to_vec2())
        });
        let style = style.unwrap_or_else(|| {
            crate::cards::next_from_bag(&mut self.celebration_bag, self.celebration_last, &Style::ALL, &mut self.rng)
        });
        self.celebration_last = Some(style);
        let sim = Celebration::new(
            style,
            Setup {
                foundations,
                card_size,
                bounds,
                floor: bounds.bottom() - 4.0,
                stage: self.board_area.translate(origin.to_vec2()),
                seed: self.rng.next_u64(),
            },
        );
        self.celebration = Some(ActiveCelebration { sim, overlay, origin, overlay_painted: false });
        self.cue(CueOwner::Win, sound::win_cues(style));
    }

    fn preview_celebration(&mut self, ctx: &egui::Context, style: Option<Style>) {
        let full = std::array::from_fn(|f| (1..=13).map(|r| (r, Suit::ALL[f])).collect());
        self.start_celebration(ctx, full, style);
    }

    fn show_celebration(&mut self, ctx: &egui::Context) {
        let card_w = self.card_w_now();
        let Some(active) = self.celebration.as_mut() else { return };
        active.sim.step();
        if active.sim.finished() {
            self.celebration = None;
            return;
        }
        let px = (card_w * ctx.pixels_per_point()).round() as u32;
        let textures = &mut self.textures;
        let (rage, board_area) = (self.rage.as_ref(), self.board_area);
        let window_origin = active.origin;
        if active.overlay {
            let bounds = active.sim_bounds();
            let builder = egui::ViewportBuilder::default()
                .with_title("Better Solitaire celebration")
                .with_decorations(false)
                .with_transparent(true)
                .with_mouse_passthrough(true)
                .with_window_level(egui::WindowLevel::AlwaysOnTop)
                .with_taskbar(false)
                .with_has_shadow(false)
                .with_resizable(false)
                .with_active(false)
                // Only on Windows: showing a window later on macOS brings
                // it forward and takes the keyboard from the game window.
                .with_visible(active.overlay_painted || !cfg!(windows))
                .with_position(bounds.min)
                .with_inner_size(bounds.size());
            let sim = &active.sim;
            let embedded = ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("celebration"),
                builder,
                |ui, class| {
                    if class == egui::ViewportClass::EmbeddedWindow {
                        return true;
                    }
                    let origin = ui.ctx().input(|i| i.viewport().inner_rect.map(|r| r.min)).unwrap_or(bounds.min);
                    let ctx = ui.ctx().clone();
                    sim.paint(ui.painter(), -origin.to_vec2(), &mut |k, up| {
                        textures.get(&ctx, Face::of_key(k, up), px)
                    });
                    if let Some(rage) = rage {
                        paint_limb(rage, board_area, card_w, ui.painter(), window_origin - origin);
                    }
                    false
                },
            );
            active.overlay_painted = true;
            if embedded {
                // No separate windows on this platform: draw inside ours.
                active.overlay = false;
            }
        } else {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("celebration")));
            let offset = -active.origin.to_vec2();
            active.sim.paint(&painter, offset, &mut |k, up| {
                textures.get(ctx, Face::of_key(k, up), px)
            });
            if let Some(rage) = rage {
                paint_limb(rage, board_area, card_w, &painter, Vec2::ZERO);
            }
        }
        ctx.request_repaint();
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        if platform::MOBILE {
            // Five buttons across a portrait phone: a little smaller than
            // the rest of the touch text so they fit.
            if let Some(font) = ui.style_mut().text_styles.get_mut(&egui::TextStyle::Button) {
                font.size *= 0.9;
            }
            ui.spacing_mut().button_padding.x = 12.0;
            ui.spacing_mut().item_spacing.x = 8.0;
        }
        ui.horizontal(|ui| {
            if ui.button("New game").clicked() {
                self.new_game();
            }
            let busy = self.rage.is_some() || self.trash.is_some();
            let won = self.won();
            let can_undo = self.can_undo_game() && !busy && !won;
            if ui.add_enabled(can_undo, egui::Button::new("Undo")).clicked() {
                self.undo();
            }
            let can_hint = !won && self.hint_job.is_none() && self.pyr_hint_job.is_none() && self.fc_hint_job.is_none() && self.sp_hint_job.is_none() && !busy;
            if ui
                .add_enabled(can_hint, egui::Button::new("Hint"))
                .on_hover_text("Suggest a move (H)")
                .clicked()
            {
                self.request_hint();
            }
            let can_rage = !busy && !won;
            if ui
                .add_enabled(can_rage, egui::Button::new(egui::RichText::new("Rage quit").color(RAGE_RED)))
                .on_hover_text("Give up, loudly")
                .clicked()
            {
                self.rage_quit();
            }
            if platform::MOBILE {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Menu").clicked() {
                        self.show_menu = !self.show_menu;
                    }
                });
                return;
            }
            self.stuck_button(ui);
            ui.separator();
            self.game_choices(ui, false);
            ui.separator();
            ui.spacing_mut().slider_width = 90.0;
            ui.add(egui::Slider::new(&mut self.card_w, MIN_CARD_W..=MAX_CARD_W).show_value(false))
                .on_hover_text("Card size");
            // macOS has these in the real menu bar (Settings, View, Help).
            if cfg!(not(target_os = "macos")) {
                ui.separator();
                if ui.button("Appearance").clicked() {
                    self.show_appearance = !self.show_appearance;
                }
                // Stays open while you adjust things: only a click outside closes it.
                let stay_open = egui::containers::menu::MenuConfig::new()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                egui::containers::menu::MenuButton::new("Options").config(stay_open).ui(ui, |ui| {
                    if self.settings_ui(ui) {
                        ui.close();
                    }
                });
                if ui.button("Records").clicked() {
                    self.show_records = !self.show_records;
                }
                ui.menu_button("Help", |ui| {
                    if ui.button("Better Solitaire Help  (F1)").clicked() {
                        self.show_help = true;
                        ui.close();
                    }
                    if ui.button("About Better Solitaire").clicked() {
                        self.show_about = true;
                        ui.close();
                    }
                });
                if self.dev
                    && let Some(cmd) = developer_menu(ui)
                {
                    self.run_menu_command(&ui.ctx().clone(), cmd);
                }
            }
        });
    }

    /// "Am I stuck?", which opens up partway into a game.
    fn stuck_button(&mut self, ui: &mut egui::Ui) {
        let busy = self.rage.is_some() || self.trash.is_some();
        let won = self.won();
        let unlocked = self.stuck_unlocked() && !busy && !won;
        let stuck_tip = if unlocked {
            "Ask whether this game can still be won".to_string()
        } else {
            format!(
                "Opens up after {} minutes and {} moves in a game",
                STUCK_MIN_TIME.as_secs() / 60,
                STUCK_MIN_MOVES
            )
        };
        if ui
            .add_enabled(unlocked && self.stuck_job.is_none(), egui::Button::new("Am I stuck?"))
            .on_hover_text(&stuck_tip)
            .on_disabled_hover_text(&stuck_tip)
            .clicked()
        {
            self.ask_stuck();
        }
        if platform::MOBILE && !unlocked {
            ui.weak(stuck_tip);
        }
    }

    /// Which game, its draw or suits, and how hard: the next game's. With
    /// `touch` (the phone menu) each choice is a row of buttons rather
    /// than a drop-down.
    fn game_choices(&mut self, ui: &mut egui::Ui, touch: bool) {
        let mut kind = self.kind;
        if touch {
            ui.horizontal_wrapped(|ui| {
                for k in GameKind::ALL {
                    ui.selectable_value(&mut kind, k, k.name());
                }
            });
        } else {
            egui::ComboBox::from_id_salt("game")
                .selected_text(kind.name())
                .width(80.0)
                .show_ui(ui, |ui| {
                    for k in GameKind::ALL {
                        ui.selectable_value(&mut kind, k, k.name()).on_hover_text(k.describe());
                    }
                });
        }
        if kind != self.kind {
            self.set_kind(kind);
        }
        let mut variant = |ui: &mut egui::Ui| {
            if self.kind == GameKind::Spider {
                ui.label("Suits");
                let mut suits = self.spider_suits;
                for s in Suits::ALL {
                    ui.selectable_value(&mut suits, s, s.id()).on_hover_text(s.name());
                }
                if suits != self.spider_suits {
                    self.set_spider_suits(suits);
                }
            }
            if self.kind == GameKind::Klondike {
                ui.label("Draw");
                let mut mode = self.draw_mode;
                ui.selectable_value(&mut mode, DrawMode::One, "1");
                ui.selectable_value(&mut mode, DrawMode::Three, "3");
                if mode != self.draw_mode {
                    self.set_draw_mode(mode);
                }
            }
        };
        if touch {
            ui.horizontal(variant);
        } else {
            variant(ui);
            ui.separator();
        }
        let mut level = self.difficulty;
        if touch {
            ui.horizontal_wrapped(|ui| {
                for d in Difficulty::ALL {
                    ui.selectable_value(&mut level, d, d.name());
                }
            });
            ui.weak(level.describe());
        } else {
            egui::ComboBox::from_id_salt("difficulty")
                .selected_text(level.name())
                .show_ui(ui, |ui| {
                    for d in Difficulty::ALL {
                        ui.selectable_value(&mut level, d, d.name()).on_hover_text(d.describe());
                    }
                })
                .response
                .on_hover_text(self.difficulty.describe());
        }
        if level != self.difficulty {
            self.set_difficulty(level);
        }
        let draw_differs = (self.kind == GameKind::Klondike && self.draw_mode != self.game.draw_mode)
            || (self.kind == GameKind::Spider && self.spider_suits != self.sp.suits);
        if self.kind != self.playing || draw_differs || self.difficulty != self.game_difficulty {
            ui.weak("(next game)");
        }
    }

    /// The phone and tablet menu: everything the desktop toolbar and menus
    /// have beyond New game, Undo, Hint and Rage quit.
    fn mobile_menu_ui(&mut self, ui: &mut egui::Ui) {
        ui.weak(format!("Playing {}", self.deal_name()));
        self.game_choices(ui, true);
        ui.separator();
        self.stuck_button(ui);
        ui.separator();
        let open = |ui: &mut egui::Ui, label: &str, flag: &mut bool| {
            if ui.add(egui::Button::new(label).min_size(vec2(ui.available_width(), 0.0))).clicked() {
                *flag = true;
                true
            } else {
                false
            }
        };
        let picked = open(ui, "Appearance", &mut self.show_appearance)
            | open(ui, "Settings", &mut self.show_settings)
            | open(ui, "Records", &mut self.show_records)
            | open(ui, "Help", &mut self.show_help)
            | open(ui, "About Better Solitaire", &mut self.show_about);
        if self.dev
            && let Some(cmd) = developer_menu(ui)
        {
            self.run_menu_command(&ui.ctx().clone(), cmd);
        }
        if picked {
            self.show_menu = false;
        }
    }

    /// Which game and deal this is, for the status bar.
    fn deal_name(&self) -> String {
        format!("{} deal #{} ({})", self.playing.name(), self.seed(), self.game_difficulty.name())
    }

    /// Time, moves and score, and which deal this is, along the bottom.
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // No room on a phone; its menu says which deal this is.
            if !platform::MOBILE {
                ui.weak(self.deal_name());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let secs = self.timer.elapsed().as_secs();
                let score = scoring::display_score(self.play_points(), secs, self.won());
                ui.label(format!("Score {score}"));
                ui.separator();
                ui.label(format!("Moves {}", self.moves()));
                ui.separator();
                ui.label(format!("Time {}", fmt_time(self.timer.elapsed())));
            });
        });
    }

    fn click(&mut self, layout: &Layout, p: Pos2) {
        let board = &self.game.board;
        if layout.slot(PileId::Stock).contains(p) {
            self.perform(&[], |g| g.click_stock());
            return;
        }
        let Some(hit) = layout.hit(board, p) else { return };
        let len = board.pile(hit.pile).len();
        let count = match hit.pile {
            PileId::Waste | PileId::Foundation(_) if hit.idx + 1 == len => 1,
            PileId::Tableau(_) if board.pile(hit.pile)[hit.idx].face_up => len - hit.idx,
            _ => return,
        };
        self.perform(&[], |g| g.auto_move(hit.pile, count));
    }

    fn begin_drag(&mut self, layout: &Layout, p: Pos2) {
        let board = &self.game.board;
        let Some(hit) = layout.hit(board, p) else { return };
        let len = board.pile(hit.pile).len();
        let count = len - hit.idx;
        let top_only = matches!(hit.pile, PileId::Waste | PileId::Foundation(_));
        if (top_only && count != 1) || !board.can_pick_up(hit.pile, count) {
            return;
        }
        self.drag = Some(Drag { from: hit.pile, count, grab: p - hit.rect.min });
        self.play(Sound::CardPickup);
    }

    /// Lands the dragged run on the legal pile it overlaps most, or sends it
    /// home. Either way the cards animate from where they were let go.
    fn drop_drag(&mut self, layout: &Layout, drag: Drag, p: Pos2) {
        let board = &self.game.board;
        let held = Rect::from_min_size(p - drag.grab, layout.size());
        let target = PileId::FOUNDATIONS
            .into_iter()
            .chain(PileId::TABLEAU)
            .filter(|&to| board.can_move(drag.from, drag.count, to))
            .map(|to| (to, held.intersect(layout.drop_rect(board, to))))
            .filter(|(_, r)| r.is_positive())
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|(to, _)| to);
        let pile = board.pile(drag.from);
        let overrides: Vec<(CardKey, Rect)> = pile[pile.len() - drag.count..]
            .iter()
            .enumerate()
            .map(|(k, c)| (key(*c), held.translate(vec2(0.0, k as f32 * layout.fan_up))))
            .collect();
        self.perform(&overrides, |g| target.is_some_and(|to| g.try_move(drag.from, drag.count, to)));
    }

    fn board_ui(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        self.board_area = area;
        let response = ui.allocate_rect(area, Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        let pointer = ctx.input(|i| i.pointer.latest_pos());

        if self.pending_deal_anim {
            self.pending_deal_anim = false;
            self.start_deal();
        }

        if self.celebration.is_some() {
            // Any click skips the celebration.
            if response.clicked() || response.drag_started() {
                self.celebration = None;
            }
        } else if let Some((can, _)) = &mut self.trash {
            if response.clicked() && response.interact_pointer_pos().is_some_and(|p| can.hit(p)) {
                can.shake();
            }
        } else if self.deal.is_some() {
            // Hands off while the cards are still coming in.
        } else if self.rage.is_none() && self.playing == GameKind::Spider {
            let layout = self.sp_layout();
            if response.drag_started()
                && let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                self.sp_begin_drag(&layout, p);
            }
            if response.drag_stopped() {
                if let (Some((from, idx, grab)), Some(p)) = (self.sp_drag.take(), pointer) {
                    self.sp_drop(&layout, from, idx, grab, p);
                }
            } else if response.clicked()
                && let Some(p) = response.interact_pointer_pos() {
                self.sp_click(&layout, p);
            }
        } else if self.rage.is_none() && self.playing == GameKind::FreeCell {
            let layout = self.fc_layout();
            if response.drag_started()
                && let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                self.fc_begin_drag(&layout, p);
            }
            if response.drag_stopped() {
                if let (Some((from, count, grab)), Some(p)) = (self.fc_drag.take(), pointer) {
                    self.fc_drop(&layout, from, count, grab, p);
                }
            } else if response.clicked()
                && let Some(p) = response.interact_pointer_pos() {
                self.fc_click(&layout, p);
            }
        } else if self.rage.is_none() && self.playing == GameKind::Pyramid {
            let layout = self.pyr_layout();
            if response.drag_started()
                && let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                self.pyr_begin_drag(&layout, p);
            }
            if response.drag_stopped() {
                if let (Some((spot, grab)), Some(p)) = (self.pyr_drag.take(), pointer) {
                    self.pyr_drop(&layout, spot, grab, p);
                }
            } else if response.clicked()
                && let Some(p) = response.interact_pointer_pos() {
                self.pyr_click(&layout, p);
            }
        } else if self.rage.is_none() {
            let layout = self.layout();
            if response.drag_started()
                && let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                self.begin_drag(&layout, p);
            }
            if response.drag_stopped() {
                if let (Some(drag), Some(p)) = (self.drag.take(), pointer) {
                    self.drop_drag(&layout, drag, p);
                }
            } else if response.clicked()
                && let Some(p) = response.interact_pointer_pos() {
                self.click(&layout, p);
            }
        }

        let painter = ui.painter_at(area);
        self.paint_background(&painter, &ctx, area);
        let px = (self.card_w_now() * ctx.pixels_per_point()).round() as u32;
        match self.playing {
            GameKind::Klondike => self.paint(&painter, &ctx, px, pointer),
            GameKind::Pyramid => {
                let shake = self.shake();
                self.paint_pyramid(&painter, &ctx, px, shake, pointer);
            }
            GameKind::FreeCell => {
                let shake = self.shake();
                self.paint_freecell(&painter, &ctx, px, shake, pointer);
            }
            GameKind::Spider => {
                let shake = self.shake();
                self.paint_spider(&painter, &ctx, px, shake, pointer);
            }
        }
        if let Some(rage) = &self.rage {
            paint_marks(rage, self.card_w_now(), self.board_area, &painter, self.shake());
        }
        self.paint_rage_limb(&painter);
        self.paint_hint_note(&painter, area);
        if let Some((text, _)) = &self.notice {
            let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(16.0), Color32::WHITE);
            let pos = pos2(area.center().x - galley.size().x / 2.0, area.bottom() - 84.0);
            let bg = Rect::from_min_size(pos, galley.size()).expand2(vec2(14.0, 8.0));
            painter.rect_filled(bg, 8.0, Color32::from_black_alpha(190));
            painter.galley(pos, galley, Color32::WHITE);
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            painter.rect_filled(area, 0.0, Color32::from_black_alpha(140));
            painter.text(area.center(), Align2::CENTER_CENTER, "Drop a picture to use it as the table", FontId::proportional(24.0), Color32::WHITE);
        }
    }

    /// Hint status, floating over the bottom of the board so it never
    /// pushes the toolbar around.
    fn paint_hint_note(&self, painter: &egui::Painter, area: Rect) {
        let Some(note) = &self.hint_note else { return };
        let galley = painter.layout_no_wrap(note.clone(), FontId::proportional(15.0), HINT_GOLD);
        let pos = pos2(area.center().x - galley.size().x / 2.0, area.bottom() - 40.0);
        let bg = Rect::from_min_size(pos, galley.size()).expand2(vec2(12.0, 7.0));
        painter.rect_filled(bg, 8.0, Color32::from_black_alpha(180));
        painter.galley(pos, galley, HINT_GOLD);
    }

    fn paint(&mut self, painter: &egui::Painter, ctx: &egui::Context, px: u32, pointer: Option<Pos2>) {
        let shake = self.shake();
        let layout = Layout::new(self.board_area.translate(shake), self.card_w, &self.game.board, self.game.draw_mode);
        let radius = layout.w * 0.064;
        let outline = Stroke::new(1.5, Color32::from_white_alpha(70));
        let faint = Color32::from_white_alpha(70);
        let board = &self.game.board;
        let now = Instant::now();

        let table_moving = self.table_moving();
        for pile in ALL_PILES {
            if table_moving {
                break;
            }
            let r = layout.slot(pile);
            painter.rect_stroke(r, radius, outline, StrokeKind::Inside);
            match pile {
                PileId::Foundation(_) => {
                    painter.text(r.center(), Align2::CENTER_CENTER, "A", FontId::proportional(layout.w * 0.4), faint);
                }
                PileId::Stock if board.stock.is_empty() && !board.waste.is_empty() => {
                    painter.circle_stroke(r.center(), layout.w * 0.22, Stroke::new(layout.w * 0.04, faint));
                }
                _ => {}
            }
        }

        if let Some((can, _)) = &self.trash {
            let textures = &mut self.textures;
            can.paint(painter, &mut |k, up| {
                textures.get(ctx, Face::of_key(k, up), px)
            });
            return;
        }
        if let Some(rage) = &self.rage {
            let grow = (rage.t() - rage_fx::crack_at(rage.style)) / RAGE_CRACK_GROW.as_secs_f32();
            if let Some(crack) = rage.crack.as_ref().filter(|_| grow > 0.0) {
                crack.paint(painter, rage.impact + shake, grow);
            }
            if rage.launched {
                return; // The cards are in the air (or gone).
            }
        }

        let dragging = self.drag.as_ref().map(|d| (d.from, board.pile(d.from).len() - d.count));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mut in_flight = Vec::new();
        for pl in layout.placed(board) {
            if dragging.is_some_and(|(from, first)| pl.pile == from && pl.idx >= first) {
                continue;
            }
            if let (Some(c), PileId::Foundation(f)) = (&self.celebration, pl.pile)
                && pl.idx + c.sim.launched_from(f) >= board.pile(pl.pile).len() {
                continue;
            }
            let card = board.pile(pl.pile)[pl.idx];
            if self.deal.as_ref().is_some_and(|d| d.hides(key(card))) {
                continue;
            }
            match self.tweens.current(key(card), pl.rect, now) {
                Some(rect) => in_flight.push((card, rect)),
                None => {
                    let tex = self.textures.get(ctx, Face::of(card), px);
                    painter.image(tex, pl.rect, uv, Color32::WHITE);
                }
            }
        }
        // Moving cards go on top of everything that is standing still.
        for (card, rect) in in_flight {
            let tex = self.textures.get(ctx, Face::of(card), px);
            painter.image(tex, rect, uv, Color32::WHITE);
        }
        if let Some(deal) = &self.deal {
            let textures = &mut self.textures;
            deal.paint(painter, &mut |k, up| textures.get(ctx, Face::of_key(k, up), px));
        }

        self.paint_hint(painter, &layout, ctx);

        if let (Some(drag), Some(p)) = (&self.drag, pointer) {
            let pile = board.pile(drag.from);
            let base = p - drag.grab;
            let run = &pile[pile.len() - drag.count..];
            let span = vec2(0.0, layout.fan_up * (run.len() as f32 - 1.0));
            let shadow = Rect::from_min_size(base + vec2(4.0, 6.0), layout.size() + span);
            painter.rect_filled(shadow, radius, Color32::from_black_alpha(70));
            for (k, card) in run.iter().enumerate() {
                let rect = Rect::from_min_size(base + vec2(0.0, k as f32 * layout.fan_up), layout.size());
                let tex = self.textures.get(ctx, Face::of(*card), px);
                painter.image(tex, rect, uv, Color32::WHITE);
            }
        }
    }

    /// A pulsing outline on what to move and where, joined by an arrow.
    fn paint_hint(&self, painter: &egui::Painter, layout: &Layout, ctx: &egui::Context) {
        let Some(hint) = &self.hint else { return };
        // Outlines are drawn at resting positions; wait for cards to land.
        if !self.settled() {
            return;
        }
        let age = hint.since.elapsed();
        if age > HINT_SHOW {
            return;
        }
        ctx.request_repaint();
        let board = &self.game.board;
        let pulse = 0.5 + 0.5 * (age.as_secs_f32() * 6.0).sin();
        let color = HINT_GOLD.gamma_multiply(0.55 + 0.45 * pulse);
        let stroke = Stroke::new((layout.w * 0.045).max(2.5), color);
        let radius = layout.w * 0.064;
        let placed = layout.placed(board);
        let top_rect = |pile: PileId| {
            placed.iter().rev().find(|pl| pl.pile == pile).map(|pl| pl.rect).unwrap_or(layout.slot(pile))
        };
        match hint.action {
            Action::Draw => {
                painter.rect_stroke(layout.slot(PileId::Stock), radius, stroke, StrokeKind::Outside);
            }
            Action::Move { from, count, to } => {
                let first = board.pile(from).len().saturating_sub(count);
                let src = placed
                    .iter()
                    .filter(|pl| pl.pile == from && pl.idx >= first)
                    .fold(Rect::NOTHING, |acc, pl| acc.union(pl.rect));
                let dst = top_rect(to);
                painter.rect_stroke(src, radius, stroke, StrokeKind::Outside);
                painter.rect_stroke(dst, radius, stroke, StrokeKind::Outside);
                let (a, b) = (src.center(), dst.center());
                painter.arrow(a, (b - a) * 0.85, Stroke::new(stroke.width * 0.8, color));
            }
        }
    }

    /// Animation and celebration settings. Returns true if it started a
    /// celebration preview (so a containing menu can close).
    fn settings_ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label("Card animation speed");
        ui.add(
            egui::Slider::new(&mut self.anim_ms, 0.0..=MAX_ANIM_MS)
                .step_by(10.0)
                .custom_formatter(|v, _| if v == 0.0 { "instant".into() } else { format!("{v:.0} ms") }),
        );
        ui.weak("Lower is faster. 0 turns animation off.");
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Dealing");
            let label = self.deal_choice.map_or("Surprise me", DealStyle::name);
            egui::ComboBox::from_id_salt("deal-style").selected_text(label).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.deal_choice, None, "Surprise me").on_hover_text("A different way each game");
                for style in DealStyle::ALL {
                    ui.selectable_value(&mut self.deal_choice, Some(style), style.name());
                }
            });
        });
        ui.separator();
        if platform::SEPARATE_WINDOWS {
            ui.checkbox(&mut self.celebrate_outside, "Let celebrations fly outside the window");
        }
        ui.checkbox(&mut self.midgame_trash, "Mid-game trash can")
            .on_hover_text("Easy, Medium and Hard: when your moves make the game unwinnable, now and then the cards get thrown in the trash. You can always shake them back out.");
        ui.separator();
        ui.checkbox(&mut self.sound, "Sound effects  (M)");
        ui.add_enabled_ui(self.sound, |ui| {
            ui.horizontal(|ui| {
                ui.label("Volume");
                let slider = ui.add(
                    egui::Slider::new(&mut self.volume, 0.0..=1.0)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                        .custom_parser(|t| t.trim().trim_end_matches('%').parse::<f64>().ok().map(|v| v / 100.0)),
                );
                // A sample at the new level, once the slider is let go.
                if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                    self.play(Sound::CardPlace);
                }
            });
        });
        if ui.button("Advanced…").on_hover_text("Hear each sound, and turn off the ones you don't like").clicked() {
            self.show_advanced = true;
            return true;
        }
        if self.dev && ui.button("Preview win celebration (dev)").clicked() {
            let ctx = ui.ctx().clone();
            self.preview_celebration(&ctx, None);
            return true;
        }
        false
    }

    /// Advanced options: every sound, to hear and to turn off one by one.
    fn advanced_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sounds");
        ui.label("Press Play to hear a sound. Untick one you don't like and it never plays.");
        if !self.sound {
            ui.weak("Sound effects are off (Options, or press M). You can still listen here.");
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.sounds_off.is_empty(), egui::Button::new("Turn them all back on")).clicked() {
                self.sounds_off.clear();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for group in sound::Group::ALL {
                let sounds = Sound::ALL.iter().copied().filter(|s| s.group() == group);
                let off = sounds.clone().filter(|s| self.sounds_off.contains(s)).count();
                let title = if off == 0 { group.name().to_string() } else { format!("{} ({off} off)", group.name()) };
                egui::CollapsingHeader::new(title).id_salt(group.name()).show(ui, |ui| {
                    for s in sounds {
                        ui.horizontal(|ui| {
                            // Plays even when sounds are off, to decide.
                            if ui.small_button("Play").clicked() {
                                self.audio.play(s, self.volume.max(0.05));
                            }
                            let mut on = !self.sounds_off.contains(&s);
                            if ui.checkbox(&mut on, s.label()).changed() {
                                if on {
                                    self.sounds_off.retain(|&x| x != s);
                                } else {
                                    self.sounds_off.push(s);
                                    // Saved in the list's order, not the order turned off.
                                    self.sounds_off.sort_by_key(|x| Sound::ALL.iter().position(|y| y == x));
                                }
                            }
                        });
                    }
                });
            }
        });
    }

    /// Draw mode and difficulty apply to the next game, or straight away if
    /// nothing has been played yet. (Levels are graded per draw mode, so
    /// either change means a fresh deal.)
    fn set_draw_mode(&mut self, mode: DrawMode) {
        self.draw_mode = mode;
        if self.playing == GameKind::Klondike && self.moves() == 0 && self.game.draw_mode != mode && self.rage.is_none() {
            self.new_game();
        }
    }

    /// Spider's suit count for the next deal; straight away if nothing has
    /// been played.
    fn set_spider_suits(&mut self, suits: Suits) {
        self.spider_suits = suits;
        if self.kind == GameKind::Spider {
            self.records_tab = RecordMode::spider(suits);
        }
        if self.playing == GameKind::Spider && self.moves() == 0 && self.sp.suits != suits && self.rage.is_none() {
            self.new_game();
        }
    }

    /// The game for the next deal; straight away if nothing has been played.
    fn set_kind(&mut self, kind: GameKind) {
        self.kind = kind;
        self.records_tab = match kind {
            GameKind::Klondike => RecordMode::klondike(self.draw_mode),
            GameKind::Pyramid => RecordMode::Pyramid,
            GameKind::FreeCell => RecordMode::FreeCell,
            GameKind::Spider => RecordMode::spider(self.spider_suits),
        };
        if self.moves() == 0 && self.playing != kind && self.rage.is_none() {
            self.new_game();
        }
    }

    fn set_difficulty(&mut self, level: Difficulty) {
        self.difficulty = level;
        if self.moves() == 0 && self.game_difficulty != level && self.rage.is_none() {
            self.new_game();
        }
    }

    fn run_menu_command(&mut self, ctx: &egui::Context, cmd: MenuCommand) {
        match cmd {
            MenuCommand::Help => self.show_help = true,
            MenuCommand::About => self.show_about = true,
            MenuCommand::Settings => self.show_settings = true,
            MenuCommand::Appearance => self.show_appearance = true,
            MenuCommand::NewGame => self.new_game(),
            MenuCommand::Undo => {
                if self.rage.is_none() {
                    self.undo();
                }
            }
            MenuCommand::Hint => self.request_hint(),
            MenuCommand::RageQuit => self.rage_quit(),
            MenuCommand::AmIStuck => self.ask_stuck(),
            MenuCommand::Records => self.show_records = true,
            MenuCommand::GameKlondike => self.set_kind(GameKind::Klondike),
            MenuCommand::GamePyramid => self.set_kind(GameKind::Pyramid),
            MenuCommand::GameFreeCell => self.set_kind(GameKind::FreeCell),
            MenuCommand::GameSpider => self.set_kind(GameKind::Spider),
            MenuCommand::SpiderOne => self.set_spider_suits(Suits::One),
            MenuCommand::SpiderTwo => self.set_spider_suits(Suits::Two),
            MenuCommand::SpiderFour => self.set_spider_suits(Suits::Four),
            MenuCommand::DrawOne => self.set_draw_mode(DrawMode::One),
            MenuCommand::DrawThree => self.set_draw_mode(DrawMode::Three),
            MenuCommand::PreviewCelebration => {
                if self.dev {
                    self.preview_celebration(ctx, None);
                }
            }
            MenuCommand::CelebrateAs(style) => {
                if self.dev {
                    self.preview_celebration(ctx, Some(style));
                }
            }
            MenuCommand::RageAs(style) => {
                if self.dev {
                    self.rage_quit_as(style);
                }
            }
            MenuCommand::PlaySound(sound) => {
                // Plays even with sound effects off, for trying sounds out.
                if self.dev {
                    self.audio.play(sound, self.volume);
                }
            }
            MenuCommand::DealAs(style) => {
                if self.dev {
                    self.deal_override = Some(style);
                    self.new_game();
                }
            }
            MenuCommand::PreviewTrash => {
                if self.dev {
                    self.start_trash(TrashReason::Preview);
                }
            }
            MenuCommand::BiggerCards => self.card_w = (self.card_w + 10.0).min(MAX_CARD_W),
            MenuCommand::SmallerCards => self.card_w = (self.card_w - 10.0).max(MIN_CARD_W),
            MenuCommand::LevelEasy | MenuCommand::LevelMedium | MenuCommand::LevelHard | MenuCommand::LevelClassic => {
                if let Some(level) = cmd.level() {
                    self.set_difficulty(level);
                }
            }
        }
    }

    /// The repeating tile for a built-in background (made on first use).
    fn bg_texture(&mut self, ctx: &egui::Context, bg: Background) -> egui::TextureId {
        let raster = &self.textures.raster;
        self.bg_textures
            .entry(bg)
            .or_insert_with(|| {
                let image = match bg.tile() {
                    Some(rgba) => egui::ColorImage::from_rgba_unmultiplied([backgrounds::TILE; 2], &rgba),
                    None => raster.rasterize(&backgrounds::casino_svg(), backgrounds::TILE as u32),
                };
                let options = TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
                ctx.load_texture(format!("bg-{bg:?}"), image, options)
            })
            .id()
    }

    /// Uses a picture as the table: reads and checks it in the background
    /// (see `poll_picture`), then keeps a copy next to the settings (so the
    /// original can move) and switches to it.
    fn set_picture(&mut self, src: &std::path::Path) {
        self.picture_error = None;
        self.start_picture_job(src.to_path_buf(), true);
    }

    fn start_picture_job(&mut self, path: std::path::PathBuf, chosen: bool) {
        let p = path.clone();
        self.picture_job = Some(PictureJob { path, chosen, job: Job::spawn(move |_| picture::load(&p)) });
    }

    /// The picture a job finished reading: (path, chosen just now, result).
    /// None while it is still working (or there is no job).
    fn finished_picture(
        slot: &mut Option<PictureJob>,
        ctx: &egui::Context,
    ) -> Option<(std::path::PathBuf, bool, PictureRead)> {
        let pj = slot.as_ref()?;
        let result = match pj.job.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return None;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err(format!("Couldn't read {}.", pj.path.display())),
        };
        let PictureJob { path, chosen, .. } = slot.take()?;
        Some((path, chosen, result))
    }

    /// Where a picture is kept: a picture just chosen is copied into the
    /// settings folder under `stem`; one loaded from there stays put.
    fn keep_picture(&self, path: std::path::PathBuf, chosen: bool, bytes: &[u8], stem: &str) -> Result<std::path::PathBuf, String> {
        match &self.settings_dir {
            Some(dir) if chosen => picture::import(&path, bytes, dir, stem).map_err(|e| format!("Couldn't copy the picture: {e}")),
            // Demo runs leave the settings folder alone.
            _ => Ok(path),
        }
    }

    /// Picks up a table picture read in the background.
    fn poll_picture(&mut self, ctx: &egui::Context) {
        let Some((path, chosen, result)) = Self::finished_picture(&mut self.picture_job, ctx) else { return };
        let (pic, bytes) = match result {
            Ok(loaded) => loaded,
            Err(e) => {
                self.picture_error = Some(e);
                if !chosen {
                    // Show the default table, but keep the setting.
                    self.picture_failed = Some(path);
                }
                return;
            }
        };
        let path = match self.keep_picture(path, chosen, &bytes, picture::TABLE) {
            Ok(p) => p,
            Err(e) => {
                self.picture_error = Some(e);
                return;
            }
        };
        let image = egui::ColorImage::from_rgba_unmultiplied(pic.size, &pic.rgba);
        let options = TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..TextureOptions::LINEAR };
        let tex = ctx.load_texture("table-picture", image, options);
        self.picture_tex = Some((path.clone(), tex, vec2(pic.size[0] as f32, pic.size[1] as f32)));
        self.picture_failed = None;
        self.picture_error = None;
        self.picture = Some(path);
        self.table = Table::Picture;
    }

    /// Uses a picture on the card backs (read and checked in the
    /// background, like the table picture).
    fn set_back_picture(&mut self, src: &std::path::Path) {
        self.back_error = None;
        self.start_back_job(src.to_path_buf(), true);
    }

    fn start_back_job(&mut self, path: std::path::PathBuf, chosen: bool) {
        let p = path.clone();
        let job = Job::spawn(move |_| picture::load(&p).map(|(pic, bytes)| (pic.shrunk(picture::BACK_SIDE), bytes)));
        self.back_job = Some(PictureJob { path, chosen, job });
    }

    /// Loads the card back picture from the settings folder when there is
    /// one and it isn't loaded (so its preview shows even when a design is
    /// in use).
    fn ensure_back_image(&mut self) {
        let Some(path) = self.back_picture.clone() else { return };
        if self.back_image.as_ref().is_some_and(|(p, _)| *p == path)
            || self.back_job.is_some()
            || self.back_failed.as_ref() == Some(&path)
        {
            return;
        }
        self.start_back_job(path, false);
    }

    fn poll_back_picture(&mut self, ctx: &egui::Context) {
        let Some((path, chosen, result)) = Self::finished_picture(&mut self.back_job, ctx) else { return };
        let (pic, bytes) = match result {
            Ok(loaded) => loaded,
            Err(e) => {
                self.back_error = Some(e);
                if !chosen {
                    // The default back shows, but the setting is kept.
                    self.back_failed = Some(path);
                }
                return;
            }
        };
        let path = match self.keep_picture(path, chosen, &bytes, picture::BACK) {
            Ok(p) => p,
            Err(e) => {
                self.back_error = Some(e);
                return;
            }
        };
        self.back_image = Some((path.clone(), Arc::new(pic.into_image())));
        self.back_failed = None;
        self.back_error = None;
        self.back_picture = Some(path);
        if chosen {
            self.back = CardBack::Picture;
        }
    }

    fn choose_back_picture(&mut self) {
        if let Some(path) = platform::pick_picture("Choose a picture for the card backs") {
            self.set_back_picture(&path);
        }
    }

    fn choose_picture(&mut self) {
        if let Some(path) = platform::pick_picture("Choose a picture for the table") {
            self.set_picture(&path);
        }
    }

    /// The player's picture as a texture. The first time, it is loaded in
    /// the background; until then (or if it can't be) the default table
    /// shows.
    fn picture_texture(&mut self) -> Option<(egui::TextureId, Vec2)> {
        let path = self.picture.clone()?;
        if self.picture_tex.as_ref().is_none_or(|(p, _, _)| *p != path) {
            if self.picture_job.is_none() && self.picture_failed.as_ref() != Some(&path) {
                self.start_picture_job(path, false);
            }
            return None;
        }
        self.picture_tex.as_ref().map(|(_, t, size)| (t.id(), *size))
    }

    fn paint_background(&mut self, painter: &egui::Painter, ctx: &egui::Context, area: Rect) {
        // A shaking table takes its cloth with it (drawn a little oversized
        // so no edge shows).
        let shake = self.shake();
        let cloth = if shake == Vec2::ZERO { area } else { area.expand(24.0).translate(shake) };
        if self.table == Table::Picture
            && let Some((tex, px_size)) = self.picture_texture() {
            let uv = picture::uv_for(self.picture_mode, cloth.size(), px_size / ctx.pixels_per_point());
            let mut mesh = egui::epaint::Mesh::with_texture(tex);
            mesh.add_rect_with_uv(cloth, uv, Color32::WHITE);
            painter.add(egui::Shape::mesh(mesh));
            return;
        }
        let bg = match self.table {
            Table::Builtin(bg) => bg,
            Table::Picture => Background::GreenFelt,
        };
        let tex = self.bg_texture(ctx, bg);
        let tile = backgrounds::TILE as f32 / ctx.pixels_per_point();
        if let Some(rage) = &self.rage {
            let t = rage.t();
            if rage.style == RageStyle::Flip && t > rage_fx::FLIP_START {
                rage_fx::paint_flip_table(painter, area, tex, tile, t);
                return;
            }
            if rage.style == RageStyle::Chop && t > rage_fx::CHOP_HIT {
                rage_fx::paint_chop_table(painter, area, tex, tile, rage.impact.x, &rage.seam, t);
                return;
            }
        }
        let uv = Rect::from_min_size(pos2(0.0, 0.0), cloth.size() / tile);
        let mut mesh = egui::epaint::Mesh::with_texture(tex);
        mesh.add_rect_with_uv(cloth, uv, Color32::WHITE);
        painter.add(egui::Shape::mesh(mesh));
    }

    /// The wind-up's red wash over the whole window, cards and all.
    fn paint_rage_tint(&self, ctx: &egui::Context) {
        let Some(rage) = &self.rage else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("rage-tint")));
        if rage.style == RageStyle::Nuke {
            let flash = rage_fx::nuke_flash(rage.t());
            if flash > 0.0 {
                painter.rect_filled(ctx.content_rect(), 0.0, Color32::from_white_alpha((flash * 250.0) as u8));
            }
        }
        let tint = rage.tint();
        if tint <= 0.0 {
            return;
        }
        let alpha = (tint * RAGE_TINT_MAX * 255.0).round() as u8;
        painter.rect_filled(ctx.content_rect(), 0.0, Color32::from_rgba_unmultiplied(255, 25, 15, alpha));
    }

    /// Pick the card faces, card back and table.
    fn appearance_ui(&mut self, ui: &mut egui::Ui) {
        const THUMB_W: f32 = 56.0;
        let ctx = ui.ctx().clone();
        let px = (THUMB_W * ctx.pixels_per_point()).round() as u32;
        let size = vec2(THUMB_W, THUMB_W * ASPECT);
        // A framed choice; clicking anywhere in it (images included) picks it.
        let pick = |ui: &mut egui::Ui, selected: bool, add: &mut dyn FnMut(&mut egui::Ui) -> bool| {
            let stroke = if selected { Stroke::new(3.0, HINT_GOLD) } else { Stroke::new(1.0, Color32::from_gray(90)) };
            let shown = egui::Frame::new()
                .stroke(stroke)
                .corner_radius(6.0)
                .inner_margin(6.0)
                .show(ui, |ui| ui.vertical(|ui| add(ui)).inner);
            shown.inner || shown.response.interact(Sense::click()).clicked()
        };
        let thumb = |ui: &mut egui::Ui, id: egui::TextureId| {
            ui.add(egui::Image::new((id, size)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };

        ui.label(egui::RichText::new("Cards").strong());
        wrapped_rows(ui, egui::Id::unique("appearance-decks"), art::Deck::ALL.len(), |ui, i| {
            let deck = art::Deck::ALL[i];
            let mut ids = Vec::new();
            for (r, s) in [(13, Suit::Hearts), (10, Suit::Spades)] {
                ids.push(self.textures.thumb(&ctx, format!("{deck:?}-{r}-{s:?}"), px, || art::card_svg(r, s, deck)));
            }
            let clicked = pick(ui, self.deck == deck, &mut |ui| {
                let hit = ui.horizontal(|ui| ids.iter().fold(false, |hit, id| thumb(ui, *id) | hit)).inner;
                ui.label(deck.name());
                hit
            });
            if clicked {
                self.deck = deck;
            }
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Table").strong());
        // The built-in tables, then the player's own picture once there is one.
        let own = if self.picture.is_some() { self.picture_texture() } else { None };
        let tables = Background::ALL.len() + usize::from(own.is_some());
        wrapped_rows(ui, egui::Id::unique("appearance-tables"), tables, |ui, i| {
            if let Some(&bg) = Background::ALL.get(i) {
                let id = self.bg_texture(&ctx, bg);
                let swatch = egui::Image::new((id, vec2(84.0, 56.0)))
                    .uv(Rect::from_min_max(pos2(0.0, 0.0), pos2(0.6, 0.4)))
                    .corner_radius(4.0)
                    .sense(Sense::click());
                let clicked = pick(ui, self.table == Table::Builtin(bg), &mut |ui| {
                    let hit = ui.add(swatch.clone()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                    ui.small(bg.name());
                    hit
                });
                if clicked {
                    self.table = Table::Builtin(bg);
                }
            } else if let Some((id, px_size)) = own {
                let size = vec2(84.0, 56.0);
                let swatch = egui::Image::new((id, size))
                    .uv(picture::uv_for(PictureMode::Fill, size, px_size))
                    .corner_radius(4.0)
                    .sense(Sense::click());
                let clicked = pick(ui, self.table == Table::Picture, &mut |ui| {
                    let hit = ui.add(swatch.clone()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                    ui.small("Your picture");
                    hit
                });
                if clicked {
                    self.table = Table::Picture;
                }
            }
        });
        if platform::PICKS_PICTURES {
            ui.horizontal(|ui| {
                if ui.button("Choose a picture...").clicked() {
                    self.choose_picture();
                }
                ui.weak("or drop one on the window");
            });
        }
        if self.table == Table::Picture {
            ui.horizontal(|ui| {
                for mode in PictureMode::ALL {
                    ui.radio_value(&mut self.picture_mode, mode, mode.name());
                }
            });
            ui.weak(match self.picture_mode {
                PictureMode::Stretch => "Fills the table exactly; the picture may look squashed.",
                PictureMode::Fill => "Fills the table keeping the picture's shape; the edges may be cropped.",
                PictureMode::Tile => "Repeats the picture at its own size.",
            });
        }
        if self.picture_job.as_ref().is_some_and(|j| j.chosen) {
            ui.label("Loading the picture...");
        }
        if let Some(err) = &self.picture_error {
            ui.colored_label(RAGE_RED, err);
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Card back").strong());
        // The built-in backs, then the player's own picture once there is one.
        let own_back = self.textures.picture_back_thumb(&ctx, px);
        let backs = art::Back::ALL.len() + usize::from(own_back.is_some());
        wrapped_rows(ui, egui::Id::unique("appearance-backs"), backs, |ui, i| {
            if let Some(&back) = art::Back::ALL.get(i) {
                let id = self.textures.thumb(&ctx, format!("{back:?}"), px, || art::back_svg(back));
                let clicked = pick(ui, self.back == CardBack::Design(back), &mut |ui| {
                    let hit = thumb(ui, id);
                    ui.small(back.name());
                    hit
                });
                if clicked {
                    self.back = CardBack::Design(back);
                }
            } else if let Some(id) = own_back {
                let clicked = pick(ui, self.back == CardBack::Picture, &mut |ui| {
                    let hit = thumb(ui, id);
                    ui.small("Your picture");
                    hit
                });
                if clicked {
                    self.back = CardBack::Picture;
                }
            }
        });
        if platform::PICKS_PICTURES && ui.button("Choose a picture...").on_hover_text("Any picture: a photo of the dog, say").clicked() {
            self.choose_back_picture();
        }
        if self.back == CardBack::Picture {
            ui.horizontal(|ui| {
                for fit in BackFit::ALL {
                    ui.radio_value(&mut self.back_fit, fit, fit.name());
                }
            });
            ui.weak(match self.back_fit {
                BackFit::Stretch => "Stretched or shrunk to fill the back; the picture may look squashed.",
                BackFit::Fill => "Fills the back keeping the picture's shape; the edges may be cropped.",
            });
        }
        if self.back_job.as_ref().is_some_and(|j| j.chosen) {
            ui.label("Loading the picture...");
        }
        if let Some(err) = &self.back_error {
            ui.colored_label(RAGE_RED, err);
        }
    }

    fn win_overlay(&mut self, ctx: &egui::Context) {
        let secs = self.timer.elapsed().as_secs();
        let score = scoring::display_score(self.play_points(), secs, true);
        let shown = *self.win_shown.get_or_insert_with(Instant::now);
        let age = shown.elapsed().as_secs_f32();
        let stats = self.records.get(self.record_mode(), self.game_difficulty);
        let level = self.game_difficulty.name();
        let mode = self.record_mode().name();
        let ribbons: Vec<(String, String)> = self.win_records.iter().map(|r| ribbon_text(*r, level, mode)).collect();
        if age < RIBBON_DELAY + RIBBON_STAGGER * ribbons.len() as f32 + 2.0 {
            ctx.request_repaint();
        }
        egui::Area::new(egui::Id::unique("win"))
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(20.0).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("You won!");
                        ui.label(format!(
                            "Time {}   Moves {}   Score {score}",
                            fmt_time(self.timer.elapsed()),
                            self.moves()
                        ));
                        if !self.game_surprise {
                            ui.weak(format!(
                                "{level}, {mode}: won {} of {}, streak {}",
                                stats.won, stats.played, stats.streak
                            ));
                        }
                        for (i, (title, detail)) in ribbons.iter().enumerate() {
                            paint_ribbon(ui, title, detail, age - RIBBON_DELAY - RIBBON_STAGGER * i as f32);
                        }
                        ui.add_space(6.0);
                        if ui.button("Play again").clicked() {
                            self.new_game();
                        }
                    });
                });
            });
    }

    fn records_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for mode in RecordMode::ALL {
                ui.selectable_value(&mut self.records_tab, mode, mode.tab());
            }
        });
        ui.add_space(6.0);
        egui::Grid::new("records").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
            for h in ["", "Played", "Won", "Win %", "Streak", "Best streak", "Best time", "Fewest moves", "High score"] {
                ui.strong(h);
            }
            ui.end_row();
            let dash = || "-".to_string();
            for level in Difficulty::ALL {
                let s = self.records.get(self.records_tab, level);
                ui.label(level.name());
                ui.label(s.played.to_string());
                ui.label(s.won.to_string());
                ui.label(s.win_percent().map_or_else(dash, |p| format!("{p}%")));
                ui.label(s.streak.to_string());
                ui.label(s.best_streak.to_string());
                ui.label(s.best_time.map_or_else(dash, |t| fmt_time(Duration::from_secs(t))));
                ui.label(s.fewest_moves.map_or_else(dash, |m| m.to_string()));
                ui.label(s.high_score.map_or_else(dash, |h| h.to_string()));
                ui.end_row();
            }
        });
        ui.add_space(8.0);
        if self.confirm_reset {
            ui.horizontal(|ui| {
                ui.colored_label(RAGE_RED, "Erase every record, for every game?");
                if ui.button("Erase").clicked() {
                    self.change_records(Records::reset);
                    self.confirm_reset = false;
                }
                if ui.button("Keep them").clicked() {
                    self.confirm_reset = false;
                }
            });
        } else if ui.button("Reset records...").clicked() {
            self.confirm_reset = true;
        }
    }
}

impl ActiveCelebration {
    fn sim_bounds(&self) -> Rect {
        self.sim.bounds()
    }
}

impl eframe::App for SolitaireApp {
    /// Android: tells egui which edges the system bars and camera cutout
    /// cover, so the toolbar and status bar stay clear of them. Asked
    /// again when the screen turns, and every so often in case they change.
    #[cfg(target_os = "android")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let size = raw_input.screen_rect.map(|r| r.size());
        let stale = self.insets.as_ref().is_none_or(|(at, was, _)| *was != size || at.elapsed() > Duration::from_secs(2));
        if stale {
            let ppp = ctx.pixels_per_point();
            let found = crate::android::system_insets().map(|[l, t, r, b]| {
                egui::SafeAreaInsets(egui::epaint::MarginF32 {
                    left: l as f32 / ppp,
                    top: t as f32 / ppp,
                    right: r as f32 / ppp,
                    bottom: b as f32 / ppp,
                })
            });
            let keep = found.or_else(|| self.insets.as_ref().and_then(|i| i.2));
            if self.insets.as_ref().is_none_or(|i| i.2 != keep) {
                eprintln!("safe area: {keep:?}");
            }
            self.insets = Some((Instant::now(), size, keep));
        }
        if let Some((_, _, Some(insets))) = &self.insets {
            raw_input.safe_area_insets = Some(*insets);
        }
    }

    /// Transparent, so the celebration overlay window can be see-through.
    /// The game window itself is fully covered by its panels.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        {
            while let Some(cmd) = self.menu.as_ref().and_then(|m| m.poll()) {
                self.run_menu_command(ctx, cmd);
            }
            let can_undo = self.can_undo_game() && self.rage.is_none() && self.trash.is_none() && !self.won();
            let (game, draw, suits, level) = (self.kind, self.draw_mode, self.spider_suits, self.difficulty);
            let can_ask = self.stuck_unlocked() && self.rage.is_none() && !self.won() && self.stuck_job.is_none();
            if let Some(menu) = &mut self.menu {
                menu.sync(can_undo, can_ask, game, draw, suits, level);
            }
        }
        if !self.root_made_opaque {
            // The main window is created transparent only because the
            // renderer decides once, from the main window, whether any
            // window may be see-through (the celebration overlay needs it).
            // Left transparent, macOS draws an invisible title bar, so make
            // the main window opaque again straight away.
            self.root_made_opaque = true;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Transparent(false));
        }
        self.handle_shortcuts(ctx);
        self.fire_cues(ctx);
        if self.demo_abandon && self.board_area.is_positive() && self.settled() {
            self.demo_abandon = false;
            for _ in 0..12 {
                if self.playing == GameKind::Pyramid {
                    match pyramid::best_guess(&self.pyr.board) {
                        Some(act) => self.pyr.apply(act),
                        None => break,
                    };
                    continue;
                }
                if self.playing == GameKind::Spider {
                    match spider::best_guess(&self.sp.board) {
                        Some(a) => self.sp.apply(a),
                        None => break,
                    };
                    continue;
                }
                if self.playing == GameKind::FreeCell {
                    match freecell::best_guess(&self.fc.board) {
                        Some(m) => self.fc.try_move(m),
                        None => break,
                    };
                    continue;
                }
                let action = solver::heuristic_action(&self.game.board);
                match action {
                    Some(Action::Move { from, count, to }) => {
                        self.game.try_move(from, count, to);
                    }
                    Some(Action::Draw) => {
                        self.game.click_stock();
                    }
                    None => break,
                }
            }
            self.new_game();
        }
        if self.demo_rage && self.board_area.is_positive() && self.settled() {
            self.demo_rage = false;
            let named = std::env::var("BETTER_SOLITAIRE_DEMO")
                .ok()
                .and_then(|d| d.strip_prefix("rage-").and_then(RageStyle::from_id));
            match named {
                Some(style) => self.rage_quit_as(style),
                None => self.rage_quit(),
            }
        }
        if self.demo_pyr_win && self.board_area.is_positive() && self.settled() {
            self.demo_pyr_win = false;
            if self.playing == GameKind::Spider {
                if let Some(act) = spider::best_guess(&self.sp.board) {
                    self.sp_perform(&[], |g| g.apply(act));
                }
            } else if let Some(act) = pyramid::best_guess(&self.pyr.board) {
                self.pyr_perform(&[], |g| g.apply(act));
            }
        }
        self.rage_step(ctx);
        self.trash_step(ctx);
        self.poll_verdicts(ctx);
        if self.notice.as_ref().is_some_and(|(_, t)| t.elapsed() > NOTICE_SHOW) {
            self.notice = None;
        }
        let dropped: Vec<std::path::PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(path) = dropped.iter().find(|p| picture::is_supported(p)) {
            self.set_picture(path);
        } else if !dropped.is_empty() {
            self.picture_error = Some("That isn't a picture this game can show.".into());
            self.show_appearance = true;
        }
        self.poll_picture(ctx);
        self.poll_back_picture(ctx);
        self.ensure_back_image();
        self.autosave(ctx);
        self.save_progress();
        if self.demo_hint && self.board_area.is_positive() {
            self.demo_hint = false;
            self.request_hint();
        }
        self.poll_hint(ctx);
        self.poll_pyr_hint(ctx);
        self.poll_fc_hint(ctx);
        self.poll_sp_hint(ctx);
        // A hint is shown once the cards have landed; its time on screen
        // starts then.
        if !self.settled() {
            let now = Instant::now();
            if let Some(h) = &mut self.hint {
                h.since = now;
            }
            if let Some(h) = &mut self.pyr_hint {
                h.1 = now;
            }
            if let Some(h) = &mut self.fc_hint {
                h.1 = now;
            }
            if let Some(h) = &mut self.sp_hint {
                h.1 = now;
            }
        }
        if self.hint.as_ref().is_some_and(|h| h.since.elapsed() > HINT_SHOW)
            || self.pyr_hint.is_some_and(|(_, since)| since.elapsed() > HINT_SHOW)
            || self.fc_hint.is_some_and(|(_, since)| since.elapsed() > HINT_SHOW)
            || self.sp_hint.is_some_and(|(_, since)| since.elapsed() > HINT_SHOW)
        {
            self.hint = None;
            self.pyr_hint = None;
            self.fc_hint = None;
            self.sp_hint = None;
            self.hint_note = None;
        }
        self.auto_complete_step(ctx);
        self.tweens.prune(Instant::now());
        if self.tweens.active() {
            ctx.request_repaint();
        }
        if self.deal.as_ref().is_some_and(DealShow::done) {
            self.deal = None;
        } else if self.deal.is_some() {
            ctx.request_repaint();
        }
        if self.won() && !self.celebrated && self.settled() {
            self.celebrated = true;
            self.record_win();
            let foundations = match self.playing {
                GameKind::Klondike => {
                    std::array::from_fn(|f| self.game.board.foundations[f].iter().map(|c| key(*c)).collect())
                }
                // Pyramid's cleared cards, dealt into four streams by suit.
                GameKind::Pyramid => std::array::from_fn(|f| {
                    self.pyr.board.removed.iter().filter(|c| c.suit == Suit::ALL[f]).map(|c| key(*c)).collect()
                }),
                GameKind::FreeCell => std::array::from_fn(|f| self.fc.board.foundations[f].iter().map(|c| key(*c)).collect()),
                // Spider's eight cleared runs, two to a stream.
                GameKind::Spider => std::array::from_fn(|f| {
                    let done = &self.sp.board.done;
                    done.iter().skip(f).step_by(4).flatten().map(|c| key(*c)).collect()
                }),
            };
            let style = self.demo_celebration.take();
            self.start_celebration(ctx, foundations, style);
        }
        if self.timer.running() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn on_exit(&mut self) {
        let current = self.current_settings();
        if current != self.saved {
            self.save_now(current);
        }
        // Saved after every move already; again now for the time played.
        self.progress_saved = None;
        self.save_progress();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Felt under the system bars and camera cutout too, where the
        // panels (kept inside the safe area) don't reach.
        if platform::MOBILE {
            let ctx = ui.ctx();
            ctx.layer_painter(egui::LayerId::background()).rect_filled(ctx.viewport_rect(), 0.0, FELT);
        }
        // The root Ui covers the whole screen, under any system bars or
        // camera cutout too; the panels go in the part that is clear of
        // them (all of it on the desktop).
        let safe = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(safe), |ui| {
            // On a phone or tablet the buttons go along the bottom, in
            // reach of a thumb, and the score and time along the top (still
            // below the camera: the safe area keeps both clear of it).
            let (toolbar, status) = if platform::MOBILE {
                (egui::Panel::bottom("toolbar"), egui::Panel::top("status"))
            } else {
                (egui::Panel::top("toolbar"), egui::Panel::bottom("status"))
            };
            toolbar
                .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(6.0))
                .show(ui, |ui| self.toolbar(ui));
            status
                .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(10, 4)))
                .show(ui, |ui| self.status_bar(ui));
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(FELT))
                .show(ui, |ui| self.board_ui(ui));
        });
        let ctx = ui.ctx().clone();
        self.paint_rage_tint(&ctx);
        self.show_celebration(&ctx);
        if self.won() && self.celebration.is_none() && self.celebrated {
            self.win_overlay(&ctx);
        }
        if self.rage.as_ref().is_some_and(|r| r.launched && r.t() >= rage_fx::result_after(r.style)) && self.celebration.is_none() {
            self.rage_overlay(&ctx);
        }
        self.trash_overlay(&ctx);
        // Each window's own settings go inside `fit_screen`, which comes
        // last so that on a phone its full-screen page wins over them.
        let mut open = self.show_menu;
        fit_screen(egui::Window::new("Menu").anchor(Align2::RIGHT_TOP, vec2(-8.0, 8.0)).resizable(false), &ctx)
            .open(&mut open)
            .show(&ctx, |ui| self.mobile_menu_ui(ui));
        self.show_menu &= open;
        fit_screen(egui::Window::new("Better Solitaire Help").default_size([600.0, 640.0]).max_width(900.0).vscroll(true), &ctx)
            .open(&mut self.show_help)
            .show(&ctx, help::help_ui);
        let mut open = self.show_records;
        fit_screen(egui::Window::new("Records").resizable(false), &ctx).open(&mut open).show(&ctx, |ui| self.records_ui(ui));
        self.show_records = open;
        if !open {
            self.confirm_reset = false;
        }
        let mut open = self.show_settings;
        fit_screen(egui::Window::new("Settings").resizable(false), &ctx).open(&mut open).show(&ctx, |ui| {
            self.settings_ui(ui);
        });
        self.show_settings = open;
        let mut open = self.show_advanced;
        fit_screen(egui::Window::new("Advanced options").default_size([380.0, 560.0]), &ctx)
            .open(&mut open)
            .show(&ctx, |ui| self.advanced_ui(ui));
        self.show_advanced = open;
        let mut open = self.show_appearance;
        fit_screen(egui::Window::new("Appearance").resizable(false), &ctx)
            .open(&mut open)
            .show(&ctx, |ui| self.appearance_ui(ui));
        self.show_appearance = open;
        self.textures.set_style(self.deck, self.back, self.back_image.as_ref().map(|(_, i)| i), self.back_fit);
        fit_screen(
            egui::Window::new("About Better Solitaire")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)),
            &ctx,
        )
        .open(&mut self.show_about)
        .show(&ctx, help::about_ui);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    /// Framed groups wider in total than the screen wrap onto more rows
    /// rather than running off the edge (the Appearance choices on a
    /// phone). Two passes: the first measures, as in the app.
    #[test]
    fn wrapped_rows_keep_framed_groups_on_a_phone_screen() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(448.0, 997.0));
        let mut rects = Vec::new();
        for _ in 0..3 {
            rects.clear();
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let _ = ctx.run_ui(input, |ui| {
                wrapped_rows(ui, egui::Id::unique("test-rows"), 5, |ui, _| {
                    let shown = egui::Frame::new().inner_margin(6.0).show(ui, |ui| {
                        ui.allocate_exact_size(vec2(128.0, 60.0), Sense::hover());
                    });
                    rects.push(shown.response.rect);
                });
            });
        }
        assert_eq!(rects.len(), 5);
        for r in &rects {
            assert!(r.right() <= screen.right() + 0.5, "off the right edge: {r:?}");
        }
        let rows = rects.iter().map(|r| r.top().round() as i32).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(rows.len(), 2, "three to a row, then two: {rects:?}");
    }

    #[test]
    fn rage_tint_builds_then_drains_before_the_animation() {
        assert_eq!(rage_tint(-RAGE_WINDUP), 0.0, "starts clear");
        let peak = rage_tint(-RAGE_TINT_FADE - 0.01);
        assert!(peak > 0.8, "nearly full red just before the fade: {peak}");
        assert!(rage_tint(-RAGE_TINT_FADE / 2.0) < peak, "fading");
        assert!(rage_tint(-0.001) < 0.02, "gone as the animation starts");
        assert_eq!(rage_tint(0.0), 0.0);
        assert_eq!(rage_tint(2.0), 0.0);
        let early = rage_tint(-RAGE_WINDUP + 0.2);
        assert!(early > 0.0 && early < peak, "building: {early}");
    }

    #[test]
    fn cards_shrink_to_fit_but_never_grow() {
        let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 600.0));
        let w = fit_card_width(150.0, narrow);
        assert!(w < 150.0);
        let layout = Layout::new(narrow, 150.0, &Board::deal(1), DrawMode::One);
        let last = layout.slot(PileId::Tableau(6));
        assert!(last.right() <= narrow.right(), "seventh column {last:?} spills out of {narrow:?}");
        let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(3000.0, 600.0));
        assert_eq!(fit_card_width(150.0, wide), 150.0);
    }
}
