//! The window: toolbar, board painting, pointer handling, animation hookup.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2, pos2, vec2,
};

use crate::anim::{CardKey, Tweens, key};
use crate::art;
use crate::cards::{Card, SplitMix64, Suit};
use crate::celebrate::{Celebration, Setup, Style};
use crate::game::{Board, DrawMode, Game, PileId};
use crate::render::Rasterizer;
use crate::scoring;

const FELT: Color32 = Color32::from_rgb(24, 92, 58);
const MIN_CARD_W: f32 = 50.0;
const MAX_CARD_W: f32 = 240.0;
const ASPECT: f32 = art::CARD_H / art::CARD_W;
const MAX_ANIM_MS: f32 = 500.0;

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
}

/// Rasterized card images for the current on-screen pixel size. Changing the
/// size throws them away and they are re-rendered from SVG on demand.
struct CardTextures {
    raster: Rasterizer,
    px: u32,
    map: HashMap<Face, TextureHandle>,
}

impl CardTextures {
    fn get(&mut self, ctx: &egui::Context, face: Face, px: u32) -> egui::TextureId {
        if px != self.px {
            self.map.clear();
            self.px = px;
        }
        let raster = &self.raster;
        self.map
            .entry(face)
            .or_insert_with(|| {
                let svg = match face {
                    Face::Front(r, s) => art::card_svg(r, s),
                    Face::Back => art::back_svg(),
                };
                ctx.load_texture(format!("{face:?}"), raster.rasterize(&svg, px), TextureOptions::LINEAR)
            })
            .id()
    }
}

#[derive(Default)]
struct Timer {
    started: Option<Instant>,
    frozen: Option<Duration>,
}

impl Timer {
    fn start_if_needed(&mut self) {
        self.started.get_or_insert_with(Instant::now);
    }
    fn stop(&mut self) {
        if self.frozen.is_none() {
            self.frozen = Some(self.elapsed());
        }
    }
    fn elapsed(&self) -> Duration {
        self.frozen
            .unwrap_or_else(|| self.started.map(|s| s.elapsed()).unwrap_or_default())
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
        let w = card_w;
        let h = w * ASPECT;
        let gap = w * 0.12;
        let board_w = 7.0 * w + 6.0 * gap;
        let left = area.left() + ((area.width() - board_w) / 2.0).max(gap);
        let top_y = area.top() + gap;
        let tab_y = top_y + h + gap * 1.5;
        let fan_down = h * 0.10;
        let fan_up = h * 0.27;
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
        if let PileId::Tableau(_) = pile {
            if let Some(last) = self.placed(board).iter().rev().find(|pl| pl.pile == pile) {
                return slot.union(last.rect);
            }
        }
        slot
    }
}

struct ActiveCelebration {
    sim: Celebration,
    /// Drawn on a transparent full-screen window instead of inside ours.
    overlay: bool,
    /// Global position of our window's content, for in-window drawing.
    origin: Pos2,
}

pub struct SolitaireApp {
    game: Game,
    /// Mode for the next deal; can differ from the current game's mode.
    draw_mode: DrawMode,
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
    celebration: Option<ActiveCelebration>,
    celebrated: bool,
    rng: SplitMix64,
    /// Whether the main window has been switched back to opaque (see logic()).
    root_made_opaque: bool,
}

fn random_seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    1 + SplitMix64::new(nanos as u64).below(999_999_999)
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// A finished-but-not-won board for checking the end-of-game animations:
/// `BETTER_SOLITAIRE_DEMO=win`.
fn demo_win_board() -> Board {
    let mut b = Board::default();
    for (i, s) in Suit::ALL.iter().enumerate() {
        b.tableau[i] = (1..=13).rev().map(|r| Card::new(r, *s).up()).collect();
    }
    b
}

impl SolitaireApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let draw_mode = DrawMode::One;
        let mut game = Game::new(random_seed(), draw_mode);
        if std::env::var("BETTER_SOLITAIRE_DEMO").as_deref() == Ok("win") {
            game.board = demo_win_board();
        }
        SolitaireApp {
            game,
            draw_mode,
            card_w: 100.0,
            anim_ms: 180.0,
            celebrate_outside: true,
            textures: CardTextures { raster: Rasterizer::new(), px: 0, map: HashMap::new() },
            drag: None,
            timer: Timer::default(),
            tweens: Tweens::default(),
            last_auto: Instant::now(),
            board_area: Rect::NOTHING,
            pending_deal_anim: true,
            celebration: None,
            celebrated: false,
            rng: SplitMix64::new(random_seed()),
            root_made_opaque: false,
        }
    }

    fn anim_duration(&self) -> Duration {
        Duration::from_secs_f32(self.anim_ms / 1000.0)
    }

    fn layout(&self) -> Layout {
        Layout::new(self.board_area, self.card_w, &self.game.board, self.game.draw_mode)
    }

    fn new_game(&mut self) {
        self.game = Game::new(random_seed(), self.draw_mode);
        self.timer = Timer::default();
        self.drag = None;
        self.tweens.clear();
        self.celebration = None;
        self.celebrated = false;
        self.pending_deal_anim = true;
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
        let mut before = self.card_rects(&self.layout());
        before.extend(overrides.iter().copied());
        let changed = action(&mut self.game);
        self.animate_from(&before);
        if changed {
            self.timer.start_if_needed();
            if self.game.board.is_won() {
                self.timer.stop();
            }
        }
        changed
    }

    fn animate_from(&mut self, before: &HashMap<CardKey, Rect>) {
        let layout = self.layout();
        let dur = self.anim_duration();
        let board = &self.game.board;
        for pl in layout.placed(board) {
            let k = key(board.pile(pl.pile)[pl.idx]);
            if let Some(old) = before.get(&k) {
                if old.min.distance(pl.rect.min) > 0.5 {
                    self.tweens.start(k, *old, dur, Duration::ZERO);
                }
            }
        }
    }

    /// Deals the tableau out of the stock, one card at a time.
    fn animate_deal(&mut self) {
        let layout = self.layout();
        let from = layout.slot(PileId::Stock);
        let dur = self.anim_duration();
        let mut k = 0;
        for row in 0..7 {
            for col in row..7 {
                if let Some(c) = self.game.board.tableau[col].get(row) {
                    self.tweens.start(key(*c), from, dur, dur.mul_f32(0.3 * k as f32));
                    k += 1;
                }
            }
        }
    }

    fn undo(&mut self) {
        self.perform(&[], |g| g.undo());
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (undo, new) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
            )
        });
        if undo {
            self.undo();
        }
        if new {
            self.new_game();
        }
    }

    fn auto_complete_step(&mut self, ctx: &egui::Context) {
        if self.drag.is_some() || !self.game.board.can_auto_complete() {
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

    fn start_celebration(&mut self, ctx: &egui::Context, foundations: [Vec<CardKey>; 4]) {
        let info = ctx.input(|i| i.viewport().clone());
        let origin = info.inner_rect.map(|r| r.min).unwrap_or(Pos2::ZERO);
        let window = self.board_area.translate(origin.to_vec2());
        let (bounds, overlay) = match (self.celebrate_outside, info.inner_rect, info.monitor_size) {
            (true, Some(inner), Some(monitor)) => {
                // Assume the window's monitor starts at the origin when the
                // window fits there; otherwise just give it plenty of room.
                let screen = Rect::from_min_size(Pos2::ZERO, monitor);
                let b = if screen.contains_rect(inner) { screen } else { inner.expand(300.0) };
                (b, true)
            }
            _ => (window, false),
        };
        let layout = self.layout();
        let foundations = std::array::from_fn(|f| {
            let center = layout.slot(PileId::Foundation(f)).center() + origin.to_vec2();
            (foundations[f].clone(), center)
        });
        let style = Style::ALL[self.rng.below(Style::ALL.len() as u64) as usize];
        let sim = Celebration::new(
            style,
            Setup {
                foundations,
                card_size: layout.size(),
                bounds,
                floor: bounds.bottom() - 4.0,
                seed: self.rng.next_u64(),
            },
        );
        self.celebration = Some(ActiveCelebration { sim, overlay, origin });
    }

    fn preview_celebration(&mut self, ctx: &egui::Context) {
        let full = std::array::from_fn(|f| (1..=13).map(|r| (r, Suit::ALL[f])).collect());
        self.start_celebration(ctx, full);
    }

    fn show_celebration(&mut self, ctx: &egui::Context) {
        let Some(active) = self.celebration.as_mut() else { return };
        active.sim.step();
        if active.sim.finished() {
            self.celebration = None;
            return;
        }
        let px = (self.card_w * ctx.pixels_per_point()).round() as u32;
        let textures = &mut self.textures;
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
                    sim.paint(ui.painter(), -origin.to_vec2(), &mut |k| {
                        textures.get(&ctx, Face::Front(k.0, k.1), px)
                    });
                    false
                },
            );
            if embedded {
                // No separate windows on this platform: draw inside ours.
                active.overlay = false;
            }
        } else {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("celebration")));
            let offset = -active.origin.to_vec2();
            active.sim.paint(&painter, offset, &mut |k| textures.get(ctx, Face::Front(k.0, k.1), px));
        }
        ctx.request_repaint();
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("New game").clicked() {
                self.new_game();
            }
            if ui.add_enabled(self.game.can_undo(), egui::Button::new("Undo")).clicked() {
                self.undo();
            }
            ui.separator();
            ui.label("Draw");
            let before = self.draw_mode;
            ui.selectable_value(&mut self.draw_mode, DrawMode::One, "1");
            ui.selectable_value(&mut self.draw_mode, DrawMode::Three, "3");
            if self.draw_mode != before && self.game.moves == 0 {
                // Nothing played yet: switch this deal over instead of waiting.
                self.game = Game::new(self.game.seed, self.draw_mode);
            }
            if self.draw_mode != self.game.draw_mode {
                ui.weak("(next game)");
            }
            ui.separator();
            ui.label("Card size");
            ui.add(egui::Slider::new(&mut self.card_w, MIN_CARD_W..=MAX_CARD_W).show_value(false));
            ui.separator();
            ui.menu_button("Options", |ui| {
                ui.label("Card animation speed");
                ui.add(
                    egui::Slider::new(&mut self.anim_ms, 0.0..=MAX_ANIM_MS)
                        .step_by(10.0)
                        .custom_formatter(|v, _| if v == 0.0 { "instant".into() } else { format!("{v:.0} ms") }),
                );
                ui.weak("Lower is faster. 0 turns animation off.");
                ui.separator();
                ui.checkbox(&mut self.celebrate_outside, "Let celebrations fly outside the window");
                if ui.button("Preview win celebration").clicked() {
                    let ctx = ui.ctx().clone();
                    self.preview_celebration(&ctx);
                    ui.close();
                }
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let secs = self.timer.elapsed().as_secs();
                let score = scoring::display_score(self.game.score, secs, self.game.board.is_won());
                ui.weak(format!("Deal #{}", self.game.seed));
                ui.separator();
                ui.label(format!("Score {score}"));
                ui.separator();
                ui.label(format!("Moves {}", self.game.moves));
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
            self.animate_deal();
        }

        if self.celebration.is_some() {
            // Any click skips the celebration.
            if response.clicked() || response.drag_started() {
                self.celebration = None;
            }
        } else {
            let layout = self.layout();
            if response.drag_started() {
                if let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                    self.begin_drag(&layout, p);
                }
            }
            if response.drag_stopped() {
                if let (Some(drag), Some(p)) = (self.drag.take(), pointer) {
                    self.drop_drag(&layout, drag, p);
                }
            } else if response.clicked() {
                if let Some(p) = response.interact_pointer_pos() {
                    self.click(&layout, p);
                }
            }
        }

        let painter = ui.painter_at(area);
        let px = (self.card_w * ctx.pixels_per_point()).round() as u32;
        self.paint(&painter, &ctx, px, pointer);
    }

    fn paint(&mut self, painter: &egui::Painter, ctx: &egui::Context, px: u32, pointer: Option<Pos2>) {
        let layout = self.layout();
        let radius = layout.w * 0.064;
        let outline = Stroke::new(1.5, Color32::from_white_alpha(70));
        let faint = Color32::from_white_alpha(70);
        let board = &self.game.board;
        let now = Instant::now();

        for pile in ALL_PILES {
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

        let dragging = self.drag.as_ref().map(|d| (d.from, board.pile(d.from).len() - d.count));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mut in_flight = Vec::new();
        for pl in layout.placed(board) {
            if dragging.is_some_and(|(from, first)| pl.pile == from && pl.idx >= first) {
                continue;
            }
            if let (Some(c), PileId::Foundation(f)) = (&self.celebration, pl.pile) {
                if pl.idx + c.sim.launched_from(f) >= board.pile(pl.pile).len() {
                    continue;
                }
            }
            let card = board.pile(pl.pile)[pl.idx];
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

    fn win_overlay(&mut self, ctx: &egui::Context) {
        let secs = self.timer.elapsed().as_secs();
        let score = scoring::display_score(self.game.score, secs, true);
        egui::Area::new(egui::Id::unique("win"))
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(20.0).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading("You won!");
                        ui.label(format!(
                            "Time {}   Moves {}   Score {score}",
                            fmt_time(self.timer.elapsed()),
                            self.game.moves
                        ));
                        if ui.button("Play again").clicked() {
                            self.new_game();
                        }
                    });
                });
            });
    }
}

impl ActiveCelebration {
    fn sim_bounds(&self) -> Rect {
        self.sim.bounds()
    }
}

impl eframe::App for SolitaireApp {
    /// Transparent, so the celebration overlay window can be see-through.
    /// The game window itself is fully covered by its panels.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
        self.auto_complete_step(ctx);
        self.tweens.prune(Instant::now());
        if self.tweens.active() {
            ctx.request_repaint();
        }
        if self.game.board.is_won() && !self.celebrated && !self.tweens.active() {
            self.celebrated = true;
            let foundations = std::array::from_fn(|f| self.game.board.foundations[f].iter().map(|c| key(*c)).collect());
            self.start_celebration(ctx, foundations);
        }
        if self.timer.running() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("toolbar")
            .frame(egui::Frame::side_top_panel(ui.style()).inner_margin(6.0))
            .show(ui, |ui| self.toolbar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(FELT))
            .show(ui, |ui| self.board_ui(ui));
        let ctx = ui.ctx().clone();
        self.show_celebration(&ctx);
        if self.game.board.is_won() && self.celebration.is_none() && self.celebrated {
            self.win_overlay(&ctx);
        }
    }
}
