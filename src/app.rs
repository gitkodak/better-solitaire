//! The window: toolbar, board painting, and pointer handling.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2, pos2, vec2,
};

use crate::art;
use crate::cards::{Card, SplitMix64, Suit};
use crate::game::{Board, DrawMode, Game, PileId};
use crate::render::Rasterizer;
use crate::scoring;

const FELT: Color32 = Color32::from_rgb(24, 92, 58);
const MIN_CARD_W: f32 = 50.0;
const MAX_CARD_W: f32 = 240.0;
const ASPECT: f32 = art::CARD_H / art::CARD_W;
const AUTO_STEP: Duration = Duration::from_millis(70);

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

    /// Cards to draw, bottom to top. Only cards that can be seen (or that
    /// become visible while the top one is being dragged) are included.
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
            let len = board.pile(f).len();
            for i in len.saturating_sub(2)..len {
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

pub struct SolitaireApp {
    game: Game,
    /// Mode for the next deal; can differ from the current game's mode.
    draw_mode: DrawMode,
    card_w: f32,
    textures: CardTextures,
    drag: Option<Drag>,
    timer: Timer,
    last_auto: Instant,
}

fn random_seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    1 + SplitMix64::new(nanos as u64).below(999_999_999)
}

fn fmt_time(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

impl SolitaireApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let draw_mode = DrawMode::One;
        SolitaireApp {
            game: Game::new(random_seed(), draw_mode),
            draw_mode,
            card_w: 100.0,
            textures: CardTextures { raster: Rasterizer::new(), px: 0, map: HashMap::new() },
            drag: None,
            timer: Timer::default(),
            last_auto: Instant::now(),
        }
    }

    fn new_game(&mut self) {
        self.game = Game::new(random_seed(), self.draw_mode);
        self.timer = Timer::default();
        self.drag = None;
    }

    fn after_action(&mut self, changed: bool) {
        if changed {
            self.timer.start_if_needed();
            if self.game.board.is_won() {
                self.timer.stop();
            }
        }
    }

    fn undo(&mut self) {
        let changed = self.game.undo();
        self.after_action(changed);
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
        if self.last_auto.elapsed() >= AUTO_STEP {
            if let Some((from, to)) = self.game.board.next_foundation_move() {
                let changed = self.game.try_move(from, 1, to);
                self.after_action(changed);
            }
            self.last_auto = Instant::now();
        }
        ctx.request_repaint_after(AUTO_STEP);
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
        let changed = if layout.slot(PileId::Stock).contains(p) {
            self.game.click_stock()
        } else if let Some(hit) = layout.hit(board, p) {
            let len = board.pile(hit.pile).len();
            match hit.pile {
                PileId::Stock => self.game.click_stock(),
                PileId::Waste | PileId::Foundation(_) if hit.idx + 1 == len => {
                    self.game.auto_move(hit.pile, 1)
                }
                PileId::Tableau(_) if board.pile(hit.pile)[hit.idx].face_up => {
                    self.game.auto_move(hit.pile, len - hit.idx)
                }
                _ => false,
            }
        } else {
            false
        };
        self.after_action(changed);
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
        if let Some(to) = target {
            let changed = self.game.try_move(drag.from, drag.count, to);
            self.after_action(changed);
        }
    }

    fn board_ui(&mut self, ui: &mut egui::Ui) {
        let area = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(area, Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        let pointer = ctx.input(|i| i.pointer.latest_pos());

        let layout = Layout::new(area, self.card_w, &self.game.board, self.game.draw_mode);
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

        // Re-layout: the move may have changed how much a column is squeezed.
        let layout = Layout::new(area, self.card_w, &self.game.board, self.game.draw_mode);
        let painter = ui.painter_at(area);
        let px = (self.card_w * ctx.pixels_per_point()).round() as u32;
        self.paint(&painter, &ctx, &layout, px, pointer);
    }

    fn paint(&mut self, painter: &egui::Painter, ctx: &egui::Context, layout: &Layout, px: u32, pointer: Option<Pos2>) {
        let radius = layout.w * 0.064;
        let outline = Stroke::new(1.5, Color32::from_white_alpha(70));
        let faint = Color32::from_white_alpha(70);
        let board = &self.game.board;

        // Empty-pile markers.
        for pile in [PileId::Stock, PileId::Waste].into_iter().chain(PileId::FOUNDATIONS).chain(PileId::TABLEAU) {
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
        for pl in layout.placed(board) {
            if let Some((from, first)) = dragging {
                if pl.pile == from && pl.idx >= first {
                    continue;
                }
            }
            let face = Face::of(board.pile(pl.pile)[pl.idx]);
            let tex = self.textures.get(ctx, face, px);
            painter.image(tex, pl.rect, uv, Color32::WHITE);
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

impl eframe::App for SolitaireApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        self.auto_complete_step(ctx);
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
        if self.game.board.is_won() {
            let ctx = ui.ctx().clone();
            self.win_overlay(&ctx);
        }
    }
}
