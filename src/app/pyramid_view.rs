//! Pyramid on screen: layout, painting, clicks and drags, hints.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use super::{ASPECT, Face, HINT_GOLD, HINT_SHOW, SolitaireApp};
use crate::anim::{CardKey, key};
use crate::platform;
use crate::sound::Sound;
use crate::cards::Card;
use crate::pyramid::{self, Act, Spot};
use crate::job::Job;
use crate::solver::Verdict;

/// The gap between cards, as a fraction of the card width.
const GAP: f32 = 0.12 * platform::GAP_SCALE;

/// The card width actually used: the chosen size, shrunk so seven cards
/// fit across and the pyramid (four card heights) plus the row of piles
/// under it fits down.
pub(super) fn fit_width(chosen: f32, area: Rect) -> f32 {
    let by_w = area.width() / (7.0 + 8.0 * GAP);
    let by_h = area.height() / (5.0 * ASPECT + 3.0 * GAP);
    let widest = by_w.min(by_h);
    if widest.is_finite() && widest > 0.0 { chosen.min(widest).max(1.0) } else { chosen }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Stock,
    Waste,
    Removed,
    Pyramid(usize),
}

pub(super) struct Placed {
    pub place: Place,
    pub card: Card,
    pub rect: Rect,
}

pub(super) struct PyLayout {
    pub w: f32,
    pub h: f32,
    gap: f32,
    left: f32,
    top: f32,
}

impl PyLayout {
    pub fn new(area: Rect, card_w: f32) -> Self {
        let w = fit_width(card_w, area);
        let h = w * ASPECT;
        let gap = w * GAP;
        let board_w = 7.0 * w + 6.0 * gap;
        let left = area.left() + ((area.width() - board_w) / 2.0).max(gap);
        PyLayout { w, h, gap, left, top: area.top() + gap }
    }

    pub fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }

    fn col_x(&self, col: f32) -> f32 {
        self.left + col * (self.w + self.gap)
    }

    /// The row of piles, a gap under the pyramid's bottom row.
    fn piles_y(&self) -> f32 {
        self.top + 4.0 * self.h + self.gap
    }

    /// Where a pile or pyramid card sits. The piles go under the pyramid,
    /// stock and waste to the left of its middle and the removed pile to
    /// the right, where the eye (and on a phone, the thumb) already is.
    pub fn slot(&self, place: Place) -> Rect {
        let min = match place {
            Place::Stock => pos2(self.col_x(1.0), self.piles_y()),
            Place::Waste => pos2(self.col_x(2.0), self.piles_y()),
            Place::Removed => pos2(self.col_x(5.0), self.piles_y()),
            Place::Pyramid(idx) => {
                let (row, i) = pyramid::row_col(idx);
                // Row r is centred under the top card, each row half a card
                // lower than the one above.
                pos2(self.col_x(3.0 + i as f32 - row as f32 / 2.0), self.top + row as f32 * self.h * 0.5)
            }
        };
        Rect::from_min_size(min, self.size())
    }

    /// Cards to draw, bottom to top. Only the top two of the waste and the
    /// removed pile are included (the one underneath shows while the top
    /// one moves away).
    pub fn placed(&self, board: &pyramid::Board) -> Vec<Placed> {
        let mut out = Vec::with_capacity(36);
        if let Some(&card) = board.stock.last() {
            out.push(Placed { place: Place::Stock, card, rect: self.slot(Place::Stock) });
        }
        for (place, pile) in [(Place::Waste, &board.waste), (Place::Removed, &board.removed)] {
            for &card in &pile[pile.len().saturating_sub(2)..] {
                out.push(Placed { place, card, rect: self.slot(place) });
            }
        }
        for (idx, c) in board.pyramid.iter().enumerate() {
            if let Some(card) = *c {
                out.push(Placed { place: Place::Pyramid(idx), card, rect: self.slot(Place::Pyramid(idx)) });
            }
        }
        out
    }

    /// The card under the pointer and whether it can be played.
    pub fn hit(&self, board: &pyramid::Board, p: Pos2) -> Option<(Place, Option<Spot>)> {
        let hit = self.placed(board).into_iter().rev().find(|pl| pl.rect.contains(p))?;
        let spot = match hit.place {
            Place::Pyramid(i) if board.is_free(i) => Some(Spot::Pyramid(i)),
            Place::Waste if board.waste.last() == Some(&hit.card) => Some(Spot::Waste),
            _ => None,
        };
        Some((hit.place, spot))
    }

    pub fn spot_rect(&self, spot: Spot) -> Rect {
        match spot {
            Spot::Pyramid(i) => self.slot(Place::Pyramid(i)),
            Spot::Waste => self.slot(Place::Waste),
        }
    }
}

/// A Pyramid hint being worked out in the background.
pub(super) struct PyHintJob {
    board: pyramid::Board,
    job: Job<(Verdict, Option<Act>)>,
}

impl SolitaireApp {
    pub(super) fn pyr_layout(&self) -> PyLayout {
        PyLayout::new(self.board_area, self.card_w)
    }

    /// Where every card is drawn right now, mid-flight cards included.
    /// Cards that are not drawn (deep in a pile) report their pile's slot.
    pub(super) fn pyr_card_rects(&self, layout: &PyLayout) -> HashMap<CardKey, Rect> {
        let board = &self.pyr.board;
        let now = Instant::now();
        let mut rects = HashMap::with_capacity(52);
        for (place, pile) in [(Place::Stock, &board.stock), (Place::Waste, &board.waste), (Place::Removed, &board.removed)] {
            for c in pile {
                rects.insert(key(*c), layout.slot(place));
            }
        }
        for pl in layout.placed(board) {
            let k = key(pl.card);
            rects.insert(k, self.tweens.current(k, pl.rect, now).unwrap_or(pl.rect));
        }
        rects
    }

    fn pyr_animate_from(&mut self, before: &HashMap<CardKey, Rect>) {
        let layout = self.pyr_layout();
        let dur = self.anim_duration();
        for pl in layout.placed(&self.pyr.board) {
            let k = key(pl.card);
            if let Some(old) = before.get(&k)
                && old.min.distance(pl.rect.min) > 0.5 {
                self.tweens.start(k, *old, dur, Duration::ZERO);
            }
        }
    }

    /// Runs a Pyramid action and animates whatever it moved. `overrides`
    /// gives starting positions for cards that are not where the layout
    /// says (a dragged card).
    pub(super) fn pyr_perform(&mut self, overrides: &[(CardKey, Rect)], act: impl FnOnce(&mut pyramid::Game) -> bool) -> bool {
        let counts = self.tally();
        let mut before = self.pyr_card_rects(&self.pyr_layout());
        before.extend(overrides.iter().copied());
        let changed = act(&mut self.pyr);
        self.pyr_animate_from(&before);
        self.pyr_sel = None;
        if changed {
            self.clear_hint();
            self.timer.start_if_needed();
            if self.pyr.board.is_won() {
                self.timer.stop();
            } else if !self.pyr.board.has_moves() {
                self.show_notice("No moves left. Undo, or start a new game.");
            }
            self.start_midgame_check();
        }
        self.move_sound(counts, changed, !overrides.is_empty());
        changed
    }

    pub(super) fn pyr_click(&mut self, layout: &PyLayout, p: Pos2) {
        if layout.slot(Place::Stock).contains(p) {
            self.pyr_perform(&[], |g| g.click_stock());
            return;
        }
        let Some((_, Some(spot))) = layout.hit(&self.pyr.board, p) else {
            self.pyr_sel = None;
            return;
        };
        let board = &self.pyr.board;
        if board.can_remove(spot, None) {
            self.pyr_perform(&[], |g| g.try_remove(spot, None));
            return;
        }
        match self.pyr_sel {
            Some(sel) if sel == spot => self.pyr_sel = None,
            Some(sel) if board.can_remove(sel, Some(spot)) => {
                self.pyr_perform(&[], |g| g.try_remove(sel, Some(spot)));
            }
            _ => {
                // With exactly one partner on the table there is nothing to
                // choose: pair them straight away. Otherwise pick it up and
                // show the candidates.
                let partners = board.partners(spot);
                if let [only] = partners[..] {
                    self.pyr_perform(&[], |g| g.try_remove(spot, Some(only)));
                } else {
                    self.pyr_sel = Some(spot);
                }
            }
        }
    }

    pub(super) fn pyr_begin_drag(&mut self, layout: &PyLayout, p: Pos2) {
        if let Some((place, Some(spot))) = layout.hit(&self.pyr.board, p) {
            self.pyr_drag = Some((spot, p - layout.slot(place).min));
            self.play(Sound::CardPickup);
            self.pyr_sel = None;
        }
    }

    /// Drops a dragged card on the partner it overlaps most; if none, it
    /// goes back (a King dropped anywhere is removed).
    pub(super) fn pyr_drop(&mut self, layout: &PyLayout, from: Spot, grab: Vec2, p: Pos2) {
        let board = &self.pyr.board;
        let held = Rect::from_min_size(p - grab, layout.size());
        let Some(card) = board.card(from) else { return };
        let target = board
            .partners(from)
            .into_iter()
            .map(|to| (to, held.intersect(layout.spot_rect(to))))
            .filter(|(_, r)| r.is_positive())
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|(to, _)| to);
        let overrides = [(key(card), held)];
        if target.is_some() || card.rank == 13 {
            self.pyr_perform(&overrides, |g| g.try_remove(from, target));
        } else {
            // Glide back home.
            self.tweens.start(key(card), held, self.anim_duration(), Duration::ZERO);
            self.play(Sound::CardInvalid);
        }
    }

    pub(super) fn paint_pyramid(&mut self, painter: &egui::Painter, ctx: &egui::Context, px: u32, shake: Vec2, pointer: Option<Pos2>) {
        let layout = PyLayout::new(self.board_area.translate(shake), self.card_w);
        let radius = layout.w * 0.064;
        let outline = Stroke::new(1.5, Color32::from_white_alpha(70));
        let faint = Color32::from_white_alpha(70);
        let board = &self.pyr.board;
        let now = Instant::now();

        if !self.table_moving() {
            for place in [Place::Stock, Place::Waste, Place::Removed] {
                painter.rect_stroke(layout.slot(place), radius, outline, StrokeKind::Inside);
            }
            let stock = layout.slot(Place::Stock);
            if board.stock.is_empty() && board.can_recycle() {
                painter.circle_stroke(stock.center(), layout.w * 0.22, Stroke::new(layout.w * 0.04, faint));
            }
            let pass = format!("Pass {} of {}", board.pass, pyramid::PASSES);
            // Beside the stock: there's nothing under it now but the edge.
            painter.text(
                stock.left_center() - vec2(layout.gap, 0.0),
                Align2::RIGHT_CENTER,
                pass,
                FontId::proportional((layout.w * 0.15).max(11.0)),
                Color32::from_white_alpha(150),
            );
            let removed = layout.slot(Place::Removed);
            painter.text(removed.center(), Align2::CENTER_CENTER, "13", FontId::proportional(layout.w * 0.3), faint);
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

        let dragging = self.pyr_drag.and_then(|(spot, _)| board.card(spot));
        // Once the win celebration starts, the removed pile is in the air.
        let celebrating = self.celebration.is_some();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mut in_flight = Vec::new();
        for pl in layout.placed(board) {
            if Some(pl.card) == dragging || (celebrating && pl.place == Place::Removed) {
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

        // The picked-up card, and the cards it could pair with.
        if let Some(sel) = self.pyr_sel.filter(|s| board.card(*s).is_some()) {
            let stroke = Stroke::new((layout.w * 0.045).max(2.5), HINT_GOLD);
            painter.rect_stroke(layout.spot_rect(sel), radius, stroke, StrokeKind::Outside);
            for p in board.partners(sel) {
                let soft = Stroke::new((layout.w * 0.03).max(2.0), HINT_GOLD.gamma_multiply(0.55));
                painter.rect_stroke(layout.spot_rect(p), radius, soft, StrokeKind::Outside);
            }
        }

        self.paint_pyr_hint(painter, &layout, ctx);

        if let (Some((_, grab)), Some(card), Some(p)) = (self.pyr_drag, dragging, pointer) {
            let rect = Rect::from_min_size(p - grab, layout.size());
            painter.rect_filled(rect.translate(vec2(4.0, 6.0)), radius, Color32::from_black_alpha(70));
            let tex = self.textures.get(ctx, Face::of(card), px);
            painter.image(tex, rect, uv, Color32::WHITE);
        }
    }

    fn paint_pyr_hint(&self, painter: &egui::Painter, layout: &PyLayout, ctx: &egui::Context) {
        let Some((act, since)) = self.pyr_hint else { return };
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
        match act {
            Act::Draw => {
                painter.rect_stroke(layout.slot(Place::Stock), radius, stroke, StrokeKind::Outside);
            }
            Act::Remove(a, b) => {
                let ra = layout.spot_rect(a);
                painter.rect_stroke(ra, radius, stroke, StrokeKind::Outside);
                if let Some(b) = b {
                    let rb = layout.spot_rect(b);
                    painter.rect_stroke(rb, radius, stroke, StrokeKind::Outside);
                    let (p, q) = (ra.center(), rb.center());
                    painter.line_segment([p, q], Stroke::new(stroke.width * 0.6, color));
                }
            }
        }
    }

    pub(super) fn request_pyr_hint(&mut self) {
        if self.pyr.board.is_won() || self.pyr_hint_job.is_some() || self.rage.is_some() || self.trash.is_some() {
            return;
        }
        let board = self.pyr.board.clone();
        let b = board.clone();
        let job = Job::spawn(move |cancel| pyramid::hint(&b, Some(cancel)));
        self.pyr_hint_job = Some(PyHintJob { board, job });
        self.pyr_hint = None;
        self.hint_note = Some("Thinking...".into());
    }

    pub(super) fn cancel_pyr_hint(&mut self) {
        // Dropping the job stops its search.
        self.pyr_hint_job = None;
        self.pyr_hint = None;
    }

    pub(super) fn poll_pyr_hint(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.pyr_hint_job else { return };
        let (verdict, act) = match job.job.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pyr_hint_job = None;
                self.hint_note = Some("Hint failed.".into());
                return;
            }
        };
        let job = self.pyr_hint_job.take().expect("checked above");
        if job.board != self.pyr.board {
            return; // The player moved on while we were thinking.
        }
        let note = match (verdict, act) {
            (Verdict::Winnable, _) => None,
            (Verdict::Unwinnable, Some(_)) => Some("This game can't be won from here. Best guess:"),
            (Verdict::Unknown, Some(_)) => Some("No sure win found in time. Best guess:"),
            (_, None) => Some("No moves left."),
        };
        self.hint_note = note.map(str::to_owned);
        self.pyr_hint = act.map(|a| (a, Instant::now()));
    }
}
