//! Spider on screen: layout, painting, clicks and drags, hints.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::{ASPECT, Face, HINT_GOLD, HINT_SHOW, SolitaireApp};
use crate::anim::{CardKey, key};
use crate::platform;
use crate::sound::Sound;
use crate::cards::Card;
use crate::job::Job;
use crate::solver::Verdict;
use crate::spider::{self, Act, COLS, RUNS};

/// The card width actually used: the chosen size, shrunk so ten columns
/// fit across.
/// The gap between columns, as a fraction of the card width.
const GAP: f32 = 0.1 * platform::GAP_SCALE;

pub(super) fn fit_width(chosen: f32, area: Rect) -> f32 {
    let widest = area.width() / (COLS as f32 + (COLS + 1) as f32 * GAP);
    if widest.is_finite() && widest > 0.0 { chosen.min(widest).max(1.0) } else { chosen }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Stock,
    Done(usize),
    Col(usize),
}

pub(super) struct Placed {
    pub place: Place,
    pub idx: usize,
    pub card: Card,
    pub rect: Rect,
}

pub(super) struct SpLayout {
    pub w: f32,
    pub h: f32,
    pub gap: f32,
    left: f32,
    top: f32,
    tab_y: f32,
    fan_down: f32,
    pub fan_up: f32,
    scale: [f32; COLS],
}

impl SpLayout {
    pub fn new(area: Rect, card_w: f32, board: &spider::Board) -> Self {
        let w = fit_width(card_w, area);
        let h = w * ASPECT;
        let gap = w * GAP;
        let board_w = COLS as f32 * w + (COLS - 1) as f32 * gap;
        let left = area.left() + ((area.width() - board_w) / 2.0).max(gap);
        let top = area.top() + gap;
        let tab_y = top + h + gap * 1.5;
        let (fan_down, fan_up) = (h * 0.1, h * 0.25 * platform::FAN_STRETCH);
        let avail = area.bottom() - gap - tab_y;
        let mut scale = [1.0; COLS];
        for (i, col) in board.cols.iter().enumerate() {
            let need: f32 = col.iter().take(col.len().saturating_sub(1)).map(|c| if c.face_up { fan_up } else { fan_down }).sum();
            if need > 0.0 && h + need > avail {
                scale[i] = ((avail - h) / need).clamp(0.25, 1.0);
            }
        }
        SpLayout { w, h, gap, left, top, tab_y, fan_down, fan_up, scale }
    }

    pub fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }

    fn col_x(&self, i: usize) -> f32 {
        self.left + i as f32 * (self.w + self.gap)
    }

    pub fn slot(&self, place: Place) -> Rect {
        let min = match place {
            Place::Stock => pos2(self.col_x(0), self.top),
            Place::Done(i) => pos2(self.col_x(COLS - RUNS + i), self.top),
            Place::Col(i) => pos2(self.col_x(i), self.tab_y),
        };
        Rect::from_min_size(min, self.size())
    }

    /// Where card `idx` of column `i` sits.
    pub fn col_card(&self, board: &spider::Board, i: usize, idx: usize) -> Rect {
        let y: f32 = board.cols[i][..idx].iter().map(|c| if c.face_up { self.fan_up } else { self.fan_down }).sum::<f32>() * self.scale[i];
        self.slot(Place::Col(i)).translate(vec2(0.0, y))
    }

    /// Cards to draw, bottom to top: the stock (one card per deal left,
    /// fanned a little), the cleared runs, then the columns.
    pub fn placed(&self, board: &spider::Board) -> Vec<Placed> {
        let mut out = Vec::with_capacity(110);
        let deals = board.stock.len().div_ceil(10);
        for d in 0..deals {
            // The top card of each bundle of ten.
            if let Some(&card) = board.stock.get(board.stock.len() - 1 - d * 10) {
                let k = (deals - 1 - d) as f32;
                out.push(Placed { place: Place::Stock, idx: d, card, rect: self.slot(Place::Stock).translate(vec2(k * self.gap * 0.6, 0.0)) });
            }
        }
        for (r, run) in board.done.iter().enumerate() {
            for (idx, &card) in run.iter().enumerate() {
                out.push(Placed { place: Place::Done(r), idx, card, rect: self.slot(Place::Done(r)) });
            }
        }
        for (i, col) in board.cols.iter().enumerate() {
            let mut y = 0.0;
            for (idx, &card) in col.iter().enumerate() {
                out.push(Placed { place: Place::Col(i), idx, card, rect: self.slot(Place::Col(i)).translate(vec2(0.0, y)) });
                y += if card.face_up { self.fan_up } else { self.fan_down } * self.scale[i];
            }
        }
        out
    }

    pub fn hit(&self, board: &spider::Board, p: Pos2) -> Option<Placed> {
        self.placed(board).into_iter().rev().find(|pl| pl.rect.contains(p))
    }

    pub fn drop_rect(&self, board: &spider::Board, i: usize) -> Rect {
        match board.cols[i].len() {
            0 => self.slot(Place::Col(i)),
            n => self.slot(Place::Col(i)).union(self.col_card(board, i, n - 1)),
        }
    }

    /// The whole stock area, for clicks (the fanned bundles included).
    pub fn stock_area(&self, board: &spider::Board) -> Rect {
        let deals = board.stock.len().div_ceil(10).max(1);
        self.slot(Place::Stock).union(self.slot(Place::Stock).translate(vec2((deals - 1) as f32 * self.gap * 0.6, 0.0)))
    }
}

pub(super) struct SpHintJob {
    board: spider::Board,
    job: Job<(Verdict, Option<Act>)>,
}

impl SolitaireApp {
    pub(super) fn sp_layout(&self) -> SpLayout {
        SpLayout::new(self.board_area, self.card_w, &self.sp.board)
    }

    pub(super) fn sp_card_rects(&self, layout: &SpLayout) -> HashMap<CardKey, Rect> {
        let board = &self.sp.board;
        let now = Instant::now();
        let mut rects = HashMap::with_capacity(104);
        for c in &board.stock {
            rects.insert(key(*c), layout.slot(Place::Stock));
        }
        for pl in layout.placed(board) {
            let k = key(pl.card);
            rects.insert(k, self.tweens.current(k, pl.rect, now).unwrap_or(pl.rect));
        }
        rects
    }

    pub(super) fn sp_cards(&self) -> Vec<(Card, Rect)> {
        let rects = self.sp_card_rects(&self.sp_layout());
        let b = &self.sp.board;
        b.stock.iter().chain(b.done.iter().flatten()).chain(b.cols.iter().flatten()).map(|c| (*c, rects[&key(*c)])).collect()
    }

    fn sp_animate_from(&mut self, before: &HashMap<CardKey, Rect>) {
        let layout = self.sp_layout();
        let dur = self.anim_duration();
        for pl in layout.placed(&self.sp.board) {
            let k = key(pl.card);
            if let Some(old) = before.get(&k)
                && old.min.distance(pl.rect.min) > 0.5 {
                self.tweens.start(k, *old, dur, Duration::ZERO);
            }
        }
    }

    pub(super) fn sp_perform(&mut self, overrides: &[(CardKey, Rect)], act: impl FnOnce(&mut spider::Game) -> bool) -> bool {
        let counts = self.tally();
        let mut before = self.sp_card_rects(&self.sp_layout());
        before.extend(overrides.iter().copied());
        let changed = act(&mut self.sp);
        self.sp_animate_from(&before);
        if changed {
            self.clear_hint();
            self.timer.start_if_needed();
            if self.sp.board.is_won() {
                self.timer.stop();
            } else if self.sp.board.stuck() {
                self.show_notice("No moves left. Undo, or start a new game.");
            }
            self.start_midgame_check();
        }
        self.move_sound(counts, changed, !overrides.is_empty());
        changed
    }

    pub(super) fn sp_click(&mut self, layout: &SpLayout, p: Pos2) {
        if layout.stock_area(&self.sp.board).contains(p) && !self.sp.board.stock.is_empty() {
            if self.sp.board.can_deal() {
                self.sp_perform(&[], |g| g.deal());
            } else {
                self.show_notice("Fill every empty column before dealing.");
            }
            return;
        }
        let Some(hit) = layout.hit(&self.sp.board, p) else { return };
        let Place::Col(i) = hit.place else { return };
        if !hit.card.face_up || hit.idx < self.sp.board.run_start(i) {
            return;
        }
        self.sp_perform(&[], |g| g.auto_move(i, hit.idx));
    }

    pub(super) fn sp_begin_drag(&mut self, layout: &SpLayout, p: Pos2) {
        let Some(hit) = layout.hit(&self.sp.board, p) else { return };
        let Place::Col(i) = hit.place else { return };
        if hit.card.face_up && hit.idx >= self.sp.board.run_start(i) {
            self.sp_drag = Some((i, hit.idx, p - hit.rect.min));
            self.play(Sound::CardPickup);
        }
    }

    pub(super) fn sp_drop(&mut self, layout: &SpLayout, from: usize, idx: usize, grab: Vec2, p: Pos2) {
        let board = &self.sp.board;
        let held = Rect::from_min_size(p - grab, layout.size());
        let target = (0..COLS)
            .filter(|&to| board.can_move(from, idx, to))
            .map(|to| (to, held.intersect(layout.drop_rect(board, to))))
            .filter(|(_, r)| r.is_positive())
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|(to, _)| to);
        let overrides: Vec<(CardKey, Rect)> =
            board.cols[from][idx..].iter().enumerate().map(|(k, c)| (key(*c), held.translate(vec2(0.0, k as f32 * layout.fan_up)))).collect();
        self.sp_perform(&overrides, |g| target.is_some_and(|to| g.try_move(from, idx, to)));
    }

    pub(super) fn paint_spider(&mut self, painter: &egui::Painter, ctx: &egui::Context, px: u32, shake: Vec2, pointer: Option<Pos2>) {
        let layout = SpLayout::new(self.board_area.translate(shake), self.card_w, &self.sp.board);
        let radius = layout.w * 0.064;
        let outline = Stroke::new(1.5, Color32::from_white_alpha(70));
        let faint = Color32::from_white_alpha(70);
        let now = Instant::now();

        if !self.table_moving() {
            painter.rect_stroke(layout.slot(Place::Stock), radius, outline, StrokeKind::Inside);
            for r in 0..RUNS {
                let rect = layout.slot(Place::Done(r));
                painter.rect_stroke(rect, radius, outline, StrokeKind::Inside);
                painter.text(rect.center(), Align2::CENTER_CENTER, "K", FontId::proportional(layout.w * 0.4), faint);
            }
            for i in 0..COLS {
                painter.rect_stroke(layout.slot(Place::Col(i)), radius, outline, StrokeKind::Inside);
            }
            // Deals left, under the stock.
            let deals = self.sp.board.stock.len() / 10;
            let label = match deals {
                0 => "No deals left".to_string(),
                1 => "1 deal left".to_string(),
                n => format!("{n} deals left"),
            };
            // In the free space beside the stock.
            painter.text(
                layout.slot(Place::Stock).center() + vec2(layout.w + layout.gap, 0.0),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional((layout.w * 0.15).max(10.0)),
                Color32::from_white_alpha(150),
            );
        }
        if let Some((can, _)) = &self.trash {
            let textures = &mut self.textures;
            can.paint(painter, &mut |k, up| textures.get(ctx, Face::of_key(k, up), px));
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

        let board = &self.sp.board;
        let dragging = self.sp_drag.map(|(i, idx, _)| (i, idx));
        let celebrating = self.celebration.is_some();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mut in_flight = Vec::new();
        for pl in layout.placed(board) {
            if dragging.is_some_and(|(i, idx)| pl.place == Place::Col(i) && pl.idx >= idx) {
                continue;
            }
            if celebrating && matches!(pl.place, Place::Done(_)) {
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
            deal.paint(painter, &mut |k, up| textures.get(ctx, Face::of_key(k, up), px));
        }

        self.paint_sp_hint(painter, &layout, ctx);

        if let (Some((from, idx, grab)), Some(p)) = (self.sp_drag, pointer) {
            let cards: Vec<Card> = self.sp.board.cols[from][idx..].to_vec();
            let base = p - grab;
            let span = vec2(0.0, layout.fan_up * (cards.len() as f32 - 1.0).max(0.0));
            painter.rect_filled(Rect::from_min_size(base + vec2(4.0, 6.0), layout.size() + span), radius, Color32::from_black_alpha(70));
            for (k, card) in cards.iter().enumerate() {
                let rect = Rect::from_min_size(base + vec2(0.0, k as f32 * layout.fan_up), layout.size());
                let tex = self.textures.get(ctx, Face::of(*card), px);
                painter.image(tex, rect, uv, Color32::WHITE);
            }
        }
    }

    fn paint_sp_hint(&self, painter: &egui::Painter, layout: &SpLayout, ctx: &egui::Context) {
        let Some((act, since)) = self.sp_hint else { return };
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
        let board = &self.sp.board;
        match act {
            Act::Deal => {
                painter.rect_stroke(layout.stock_area(board), radius, stroke, StrokeKind::Outside);
            }
            Act::Move { from, idx, to } => {
                let n = board.cols[from].len();
                let src = (idx..n).fold(Rect::NOTHING, |acc, k| acc.union(layout.col_card(board, from, k)));
                let dst = match board.cols[to].len() {
                    0 => layout.slot(Place::Col(to)),
                    m => layout.col_card(board, to, m - 1),
                };
                painter.rect_stroke(src, radius, stroke, StrokeKind::Outside);
                painter.rect_stroke(dst, radius, stroke, StrokeKind::Outside);
                let (a, b) = (src.center(), dst.center());
                painter.arrow(a, (b - a) * 0.85, Stroke::new(stroke.width * 0.8, color));
            }
        }
    }

    pub(super) fn request_sp_hint(&mut self) {
        if self.sp.board.is_won() || self.sp_hint_job.is_some() || self.rage.is_some() || self.trash.is_some() {
            return;
        }
        let board = self.sp.board.clone();
        let b = board.clone();
        let job = Job::spawn(move |cancel| spider::hint(&b, Some(cancel)));
        self.sp_hint_job = Some(SpHintJob { board, job });
        self.sp_hint = None;
        self.hint_note = Some("Thinking...".into());
    }

    pub(super) fn cancel_sp_hint(&mut self) {
        // Dropping the job stops its search.
        self.sp_hint_job = None;
        self.sp_hint = None;
    }

    pub(super) fn poll_sp_hint(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.sp_hint_job else { return };
        let (verdict, act) = match job.job.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.sp_hint_job = None;
                self.hint_note = Some("Hint failed.".into());
                return;
            }
        };
        let job = self.sp_hint_job.take().expect("checked above");
        if job.board != self.sp.board {
            return;
        }
        let note = match (verdict, act) {
            (Verdict::Winnable, _) => None,
            (Verdict::Unwinnable, Some(_)) => Some("This game can't be won from here. Best guess:"),
            (Verdict::Unknown, Some(_)) => Some("No sure win found in time. Best guess:"),
            (_, None) => Some("No moves left."),
        };
        self.hint_note = note.map(str::to_owned);
        self.sp_hint = act.map(|a| (a, Instant::now()));
    }
}
