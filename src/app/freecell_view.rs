//! FreeCell on screen: layout, painting, clicks and drags, hints.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::{ASPECT, Face, HINT_GOLD, HINT_SHOW, SolitaireApp};
use crate::anim::{CardKey, key};
use crate::cards::Card;
use crate::freecell::{self, COLS, CELLS, Loc, Move};
use crate::solver::Verdict;

/// The card width actually used: the chosen size, shrunk so eight columns
/// fit across.
pub(super) fn fit_width(chosen: f32, area: Rect) -> f32 {
    let widest = area.width() / (COLS as f32 + (COLS + 1) as f32 * 0.12);
    if widest.is_finite() && widest > 0.0 { chosen.min(widest).max(1.0) } else { chosen }
}

pub(super) struct Placed {
    pub loc: Loc,
    pub idx: usize,
    pub card: Card,
    pub rect: Rect,
}

pub(super) struct FcLayout {
    pub w: f32,
    pub h: f32,
    gap: f32,
    left: f32,
    top: f32,
    tab_y: f32,
    pub fan: f32,
    /// Per-column squeeze so long columns fit in the window.
    scale: [f32; COLS],
}

impl FcLayout {
    pub fn new(area: Rect, card_w: f32, board: &freecell::Board) -> Self {
        let w = fit_width(card_w, area);
        let h = w * ASPECT;
        let gap = w * 0.12;
        let board_w = COLS as f32 * w + (COLS - 1) as f32 * gap;
        let left = area.left() + ((area.width() - board_w) / 2.0).max(gap);
        let top = area.top() + gap;
        let tab_y = top + h + gap * 1.5;
        let fan = h * 0.27;
        let avail = area.bottom() - gap - tab_y;
        let mut scale = [1.0; COLS];
        for (i, col) in board.cols.iter().enumerate() {
            let need = fan * col.len().saturating_sub(1) as f32;
            if need > 0.0 && h + need > avail {
                scale[i] = ((avail - h) / need).clamp(0.25, 1.0);
            }
        }
        FcLayout { w, h, gap, left, top, tab_y, fan, scale }
    }

    pub fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }

    fn col_x(&self, i: usize) -> f32 {
        self.left + i as f32 * (self.w + self.gap)
    }

    pub fn slot(&self, loc: Loc) -> Rect {
        let min = match loc {
            Loc::Cell(i) => pos2(self.col_x(i), self.top),
            Loc::Found(i) => pos2(self.col_x(CELLS + i), self.top),
            Loc::Col(i) => pos2(self.col_x(i), self.tab_y),
        };
        Rect::from_min_size(min, self.size())
    }

    /// Where card `idx` of column `i` sits.
    pub fn col_card(&self, i: usize, idx: usize) -> Rect {
        self.slot(Loc::Col(i)).translate(vec2(0.0, idx as f32 * self.fan * self.scale[i]))
    }

    /// Cards to draw, bottom to top (the top two of each foundation).
    pub fn placed(&self, board: &freecell::Board) -> Vec<Placed> {
        let mut out = Vec::with_capacity(60);
        for (i, cell) in board.cells.iter().enumerate() {
            if let Some(card) = *cell {
                out.push(Placed { loc: Loc::Cell(i), idx: 0, card, rect: self.slot(Loc::Cell(i)) });
            }
        }
        for (f, pile) in board.foundations.iter().enumerate() {
            for (idx, &card) in pile.iter().enumerate().skip(pile.len().saturating_sub(2)) {
                out.push(Placed { loc: Loc::Found(f), idx, card, rect: self.slot(Loc::Found(f)) });
            }
        }
        for (i, col) in board.cols.iter().enumerate() {
            for (idx, &card) in col.iter().enumerate() {
                out.push(Placed { loc: Loc::Col(i), idx, card, rect: self.col_card(i, idx) });
            }
        }
        out
    }

    pub fn hit(&self, board: &freecell::Board, p: Pos2) -> Option<Placed> {
        self.placed(board).into_iter().rev().find(|pl| pl.rect.contains(p))
    }

    /// The area a dragged card has to overlap to land on `loc`.
    pub fn drop_rect(&self, board: &freecell::Board, loc: Loc) -> Rect {
        match loc {
            Loc::Col(i) if !board.cols[i].is_empty() => self.slot(loc).union(self.col_card(i, board.cols[i].len() - 1)),
            _ => self.slot(loc),
        }
    }
}

/// A FreeCell hint being worked out in the background.
pub(super) struct FcHintJob {
    board: freecell::Board,
    rx: mpsc::Receiver<(Verdict, Option<Move>)>,
    cancel: Arc<AtomicBool>,
}

const ALL_LOCS: [Loc; 16] = [
    Loc::Cell(0),
    Loc::Cell(1),
    Loc::Cell(2),
    Loc::Cell(3),
    Loc::Found(0),
    Loc::Found(1),
    Loc::Found(2),
    Loc::Found(3),
    Loc::Col(0),
    Loc::Col(1),
    Loc::Col(2),
    Loc::Col(3),
    Loc::Col(4),
    Loc::Col(5),
    Loc::Col(6),
    Loc::Col(7),
];

impl SolitaireApp {
    pub(super) fn fc_layout(&self) -> FcLayout {
        FcLayout::new(self.board_area, self.card_w, &self.fc.board)
    }

    /// Where every card is drawn right now, mid-flight cards included.
    pub(super) fn fc_card_rects(&self, layout: &FcLayout) -> HashMap<CardKey, Rect> {
        let board = &self.fc.board;
        let now = Instant::now();
        let mut rects = HashMap::with_capacity(52);
        for (f, pile) in board.foundations.iter().enumerate() {
            for c in pile {
                rects.insert(key(*c), layout.slot(Loc::Found(f)));
            }
        }
        for pl in layout.placed(board) {
            let k = key(pl.card);
            rects.insert(k, self.tweens.current(k, pl.rect, now).unwrap_or(pl.rect));
        }
        rects
    }

    /// Every card and its place on the table, for deals, rage and the trash.
    pub(super) fn fc_cards(&self) -> Vec<(Card, Rect)> {
        let rects = self.fc_card_rects(&self.fc_layout());
        let b = &self.fc.board;
        b.foundations
            .iter()
            .flatten()
            .chain(b.cells.iter().flatten())
            .chain(b.cols.iter().flatten())
            .map(|c| (*c, rects[&key(*c)]))
            .collect()
    }

    fn fc_animate_from(&mut self, before: &HashMap<CardKey, Rect>) {
        let layout = self.fc_layout();
        let dur = self.anim_duration();
        for pl in layout.placed(&self.fc.board) {
            let k = key(pl.card);
            if let Some(old) = before.get(&k) {
                if old.min.distance(pl.rect.min) > 0.5 {
                    self.tweens.start(k, *old, dur, Duration::ZERO);
                }
            }
        }
    }

    /// Runs a FreeCell action and animates whatever it moved. `overrides`
    /// gives starting positions for cards that are not where the layout
    /// says (dragged ones).
    pub(super) fn fc_perform(&mut self, overrides: &[(CardKey, Rect)], act: impl FnOnce(&mut freecell::Game) -> bool) -> bool {
        let mut before = self.fc_card_rects(&self.fc_layout());
        before.extend(overrides.iter().copied());
        let changed = act(&mut self.fc);
        self.fc_animate_from(&before);
        if changed {
            self.clear_hint();
            self.timer.start_if_needed();
            if self.fc.board.is_won() {
                self.timer.stop();
            } else if self.fc.board.moves().is_empty() {
                self.show_notice("No moves left. Undo, or start a new game.");
            }
            self.start_midgame_check();
        }
        changed
    }

    pub(super) fn fc_click(&mut self, layout: &FcLayout, p: Pos2) {
        let Some(hit) = layout.hit(&self.fc.board, p) else { return };
        let count = match hit.loc {
            Loc::Col(i) => {
                let n = self.fc.board.cols[i].len() - hit.idx;
                if n > self.fc.board.run_len(i) {
                    return;
                }
                n
            }
            Loc::Cell(_) => 1,
            Loc::Found(_) => return,
        };
        self.fc_perform(&[], |g| g.auto_move(hit.loc, count));
    }

    pub(super) fn fc_begin_drag(&mut self, layout: &FcLayout, p: Pos2) {
        let Some(hit) = layout.hit(&self.fc.board, p) else { return };
        let count = match hit.loc {
            Loc::Col(i) => self.fc.board.cols[i].len() - hit.idx,
            Loc::Cell(_) => 1,
            Loc::Found(_) => return,
        };
        if let Loc::Col(i) = hit.loc {
            if count > self.fc.board.run_len(i) {
                return;
            }
        }
        self.fc_drag = Some((hit.loc, count, p - hit.rect.min));
    }

    /// Lands the dragged cards where they overlap a legal spot most, or
    /// sends them home.
    pub(super) fn fc_drop(&mut self, layout: &FcLayout, from: Loc, count: usize, grab: Vec2, p: Pos2) {
        let board = &self.fc.board;
        let held = Rect::from_min_size(p - grab, layout.size());
        let target = ALL_LOCS
            .into_iter()
            .filter(|&to| board.can_move(Move { from, count, to }))
            .map(|to| (to, held.intersect(layout.drop_rect(board, to))))
            .filter(|(_, r)| r.is_positive())
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|(to, _)| to);
        let moving: Vec<Card> = match from {
            Loc::Col(i) => board.cols[i][board.cols[i].len() - count..].to_vec(),
            Loc::Cell(i) => board.cells[i].into_iter().collect(),
            Loc::Found(_) => Vec::new(),
        };
        let overrides: Vec<(CardKey, Rect)> =
            moving.iter().enumerate().map(|(k, c)| (key(*c), held.translate(vec2(0.0, k as f32 * layout.fan)))).collect();
        self.fc_perform(&overrides, |g| target.is_some_and(|to| g.try_move(Move { from, count, to })));
    }

    /// When everything left is in order, sends it up one card at a time.
    pub(super) fn fc_auto_complete_step(&mut self, ctx: &egui::Context) {
        if self.fc_drag.is_some() || self.rage.is_some() || !self.fc.board.can_auto_complete() {
            return;
        }
        let step = self.anim_duration().mul_f32(0.45).max(Duration::from_millis(16));
        if self.last_auto.elapsed() >= step {
            if let Some(m) = self.fc.board.next_foundation_move() {
                self.fc_perform(&[], |g| g.try_move(m));
            }
            self.last_auto = Instant::now();
        }
        ctx.request_repaint_after(step);
    }

    pub(super) fn paint_freecell(&mut self, painter: &egui::Painter, ctx: &egui::Context, px: u32, shake: Vec2, pointer: Option<Pos2>) {
        let layout = FcLayout::new(self.board_area.translate(shake), self.card_w, &self.fc.board);
        let radius = layout.w * 0.064;
        let outline = Stroke::new(1.5, Color32::from_white_alpha(70));
        let faint = Color32::from_white_alpha(70);
        let now = Instant::now();

        if !self.table_moving() {
            for loc in ALL_LOCS {
                let r = layout.slot(loc);
                painter.rect_stroke(r, radius, outline, StrokeKind::Inside);
                if let Loc::Found(_) = loc {
                    painter.text(r.center(), Align2::CENTER_CENTER, "A", FontId::proportional(layout.w * 0.4), faint);
                }
            }
        }
        if let Some((can, _)) = &self.trash {
            let textures = &mut self.textures;
            can.paint(painter, &mut |k, up| textures.get(ctx, if up { Face::Front(k.0, k.1) } else { Face::Back }, px));
            return;
        }
        if let Some(rage) = &self.rage {
            let grow = (rage.t() - crate::rage::crack_at(rage.style)) / super::RAGE_CRACK_GROW.as_secs_f32();
            if let Some(crack) = rage.crack.as_ref().filter(|_| grow > 0.0) {
                crack.paint(painter, rage.impact + shake, grow);
            }
            if rage.launched {
                return;
            }
        }

        let board = &self.fc.board;
        let dragging = self.fc_drag.map(|(loc, count, _)| (loc, count));
        let celebrating = self.celebration.is_some();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mut in_flight = Vec::new();
        for pl in layout.placed(board) {
            if let Some((loc, count)) = dragging {
                let first = match loc {
                    Loc::Col(i) => board.cols[i].len() - count,
                    _ => 0,
                };
                if pl.loc == loc && pl.idx >= first {
                    continue;
                }
            }
            if celebrating && matches!(pl.loc, Loc::Found(_)) {
                continue;
            }
            if self.deal.as_ref().is_some_and(|d| d.hides(key(pl.card))) {
                continue;
            }
            match self.tweens.current(key(pl.card), pl.rect, now) {
                Some(rect) => in_flight.push((pl.card, rect)),
                None => {
                    let tex = self.textures.get(ctx, Face::of(pl.card), px);
                    painter.image(tex, pl.rect, uv, Color32::WHITE);
                }
            }
        }
        for (card, rect) in in_flight {
            let tex = self.textures.get(ctx, Face::of(card), px);
            painter.image(tex, rect, uv, Color32::WHITE);
        }
        if let Some(deal) = &self.deal {
            let textures = &mut self.textures;
            deal.paint(painter, &mut |k, up| textures.get(ctx, if up { Face::Front(k.0, k.1) } else { Face::Back }, px));
        }

        self.paint_fc_hint(painter, &layout, ctx);

        if let (Some((from, count, grab)), Some(p)) = (self.fc_drag, pointer) {
            let board = &self.fc.board;
            let cards: Vec<Card> = match from {
                Loc::Col(i) => board.cols[i][board.cols[i].len() - count..].to_vec(),
                Loc::Cell(i) => board.cells[i].into_iter().collect(),
                Loc::Found(_) => Vec::new(),
            };
            let base = p - grab;
            let span = vec2(0.0, layout.fan * (cards.len() as f32 - 1.0).max(0.0));
            painter.rect_filled(Rect::from_min_size(base + vec2(4.0, 6.0), layout.size() + span), radius, Color32::from_black_alpha(70));
            for (k, card) in cards.iter().enumerate() {
                let rect = Rect::from_min_size(base + vec2(0.0, k as f32 * layout.fan), layout.size());
                let tex = self.textures.get(ctx, Face::of(*card), px);
                painter.image(tex, rect, uv, Color32::WHITE);
            }
        }
    }

    fn paint_fc_hint(&self, painter: &egui::Painter, layout: &FcLayout, ctx: &egui::Context) {
        let Some((m, since)) = self.fc_hint else { return };
        if !self.settled() {
            return;
        }
        let age = since.elapsed();
        if age > HINT_SHOW {
            return;
        }
        ctx.request_repaint();
        let pulse = 0.5 + 0.5 * (age.as_secs_f32() * 6.0).sin();
        let color = HINT_GOLD.gamma_multiply(0.55 + 0.45 * pulse);
        let stroke = Stroke::new((layout.w * 0.045).max(2.5), color);
        let radius = layout.w * 0.064;
        let board = &self.fc.board;
        let src = match m.from {
            Loc::Col(i) => {
                let n = board.cols[i].len();
                (n.saturating_sub(m.count)..n).fold(Rect::NOTHING, |acc, idx| acc.union(layout.col_card(i, idx)))
            }
            loc => layout.slot(loc),
        };
        let dst = match m.to {
            Loc::Col(j) if !board.cols[j].is_empty() => layout.col_card(j, board.cols[j].len() - 1),
            loc => layout.slot(loc),
        };
        painter.rect_stroke(src, radius, stroke, StrokeKind::Outside);
        painter.rect_stroke(dst, radius, stroke, StrokeKind::Outside);
        let (a, b) = (src.center(), dst.center());
        painter.arrow(a, (b - a) * 0.85, Stroke::new(stroke.width * 0.8, color));
    }

    pub(super) fn request_fc_hint(&mut self) {
        if self.fc.board.is_won() || self.fc_hint_job.is_some() || self.rage.is_some() || self.trash.is_some() {
            return;
        }
        let board = self.fc.board.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (b, c) = (board.clone(), cancel.clone());
        std::thread::spawn(move || {
            let _ = tx.send(freecell::hint(&b, Some(&c)));
        });
        self.fc_hint_job = Some(FcHintJob { board, rx, cancel });
        self.fc_hint = None;
        self.hint_note = Some("Thinking...".into());
    }

    pub(super) fn cancel_fc_hint(&mut self) {
        if let Some(job) = self.fc_hint_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.fc_hint = None;
    }

    pub(super) fn poll_fc_hint(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.fc_hint_job else { return };
        let (verdict, m) = match job.rx.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.fc_hint_job = None;
                self.hint_note = Some("Hint failed.".into());
                return;
            }
        };
        let job = self.fc_hint_job.take().expect("checked above");
        if job.board != self.fc.board {
            return;
        }
        let note = match (verdict, m) {
            (Verdict::Winnable, _) => None,
            (Verdict::Unwinnable, Some(_)) => Some("This game can't be won from here. Best guess:"),
            (Verdict::Unknown, Some(_)) => Some("No sure win found in time. Best guess:"),
            (_, None) => Some("No moves left."),
        };
        self.hint_note = note.map(str::to_owned);
        self.fc_hint = m.map(|m| (m, Instant::now()));
    }
}
