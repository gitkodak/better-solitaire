//! Pyramid: rules, solver and deal grading.
//!
//! 28 cards are dealt face up in a pyramid of seven rows, each card
//! half-covered by the two below it; the other 24 make the stock. A card is
//! free once both cards covering it are gone. Free cards are removed in
//! pairs that add up to 13 (Jack 11, Queen 12); a King (13) goes on its own.
//! The stock turns one card at a time onto the waste, whose top card is also
//! free, and the stock can be gone through three times in all. Clearing the
//! pyramid wins.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cards::{Card, SplitMix64, full_deck, shuffle};
use crate::difficulty::Difficulty;
use crate::solver::{Fate, Verdict, fate_with};

pub const ROWS: usize = 7;
pub const PYRAMID: usize = 28;
#[cfg_attr(not(test), allow(dead_code))]
pub const STOCK: usize = 24;
/// Times through the stock: the first, plus two recycles.
pub const PASSES: u8 = 3;

/// Position in the pyramid array of card `i` (0-based) of row `row`.
pub const fn index(row: usize, i: usize) -> usize {
    row * (row + 1) / 2 + i
}

/// (row, position in row) of a pyramid index.
pub fn row_col(idx: usize) -> (usize, usize) {
    let mut row = 0;
    while index(row + 1, 0) <= idx {
        row += 1;
    }
    (row, idx - index(row, 0))
}

/// The two cards that cover `idx`, if it is not on the bottom row.
pub fn covers(idx: usize) -> Option<(usize, usize)> {
    let (row, i) = row_col(idx);
    (row + 1 < ROWS).then(|| (index(row + 1, i), index(row + 1, i + 1)))
}

/// A card that can be played: a free pyramid card or the top of the waste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Pyramid(usize),
    Waste,
}

/// One player action: remove a King (`b` is None) or a pair, or click the
/// stock (draw, or turn the waste back over).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Remove(Spot, Option<Spot>),
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawOutcome {
    Drew,
    Recycled,
    Nothing,
}

/// The last element of each Vec is the top of that pile.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Board {
    pub pyramid: [Option<Card>; PYRAMID],
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    /// Cards taken out of play, in the order they went.
    pub removed: Vec<Card>,
    /// Passes through the stock started so far (1 to `PASSES`).
    pub pass: u8,
}

impl Board {
    pub fn deal(seed: u64) -> Board {
        let mut deck = full_deck();
        shuffle(&mut deck, &mut SplitMix64::new(seed));
        let mut cards = deck.into_iter();
        let pyramid = std::array::from_fn(|_| Some(cards.next().expect("52 cards").up()));
        Board { pyramid, stock: cards.collect(), waste: Vec::new(), removed: Vec::new(), pass: 1 }
    }

    /// Present and not covered.
    pub fn is_free(&self, idx: usize) -> bool {
        self.pyramid[idx].is_some()
            && covers(idx).is_none_or(|(a, b)| self.pyramid[a].is_none() && self.pyramid[b].is_none())
    }

    /// The card at a spot, if it is in play.
    pub fn card(&self, spot: Spot) -> Option<Card> {
        match spot {
            Spot::Pyramid(i) => self.pyramid[i].filter(|_| self.is_free(i)),
            Spot::Waste => self.waste.last().copied(),
        }
    }

    /// Every playable card's spot: free pyramid cards (top row first), then
    /// the waste.
    pub fn free_spots(&self) -> Vec<Spot> {
        let mut out: Vec<Spot> = (0..PYRAMID).filter(|&i| self.is_free(i)).map(Spot::Pyramid).collect();
        if !self.waste.is_empty() {
            out.push(Spot::Waste);
        }
        out
    }

    pub fn can_remove(&self, a: Spot, b: Option<Spot>) -> bool {
        let Some(ca) = self.card(a) else { return false };
        match b {
            None => ca.rank == 13,
            Some(b) => b != a && self.card(b).is_some_and(|cb| ca.rank + cb.rank == 13),
        }
    }

    /// The free cards that pair with the one at `spot`.
    pub fn partners(&self, spot: Spot) -> Vec<Spot> {
        self.free_spots().into_iter().filter(|&b| self.can_remove(spot, Some(b))).collect()
    }

    fn take(&mut self, spot: Spot) -> Card {
        match spot {
            Spot::Pyramid(i) => self.pyramid[i].take().expect("checked free"),
            Spot::Waste => self.waste.pop().expect("checked non-empty"),
        }
    }

    pub fn remove(&mut self, a: Spot, b: Option<Spot>) -> bool {
        if !self.can_remove(a, b) {
            return false;
        }
        // Take the pyramid card before the waste one so indexes stay valid
        // (they do anyway; pyramid slots never shift).
        let first = self.take(a);
        self.removed.push(first);
        if let Some(b) = b {
            let second = self.take(b);
            self.removed.push(second);
        }
        true
    }

    pub fn can_recycle(&self) -> bool {
        self.stock.is_empty() && !self.waste.is_empty() && self.pass < PASSES
    }

    /// Turns a card, or turns the waste back over into the stock.
    pub fn draw(&mut self) -> DrawOutcome {
        if let Some(mut c) = self.stock.pop() {
            c.face_up = true;
            self.waste.push(c);
            DrawOutcome::Drew
        } else if self.can_recycle() {
            self.stock = self.waste.drain(..).rev().map(|mut c| {
                c.face_up = false;
                c
            }).collect();
            self.pass += 1;
            DrawOutcome::Recycled
        } else {
            DrawOutcome::Nothing
        }
    }

    pub fn is_won(&self) -> bool {
        self.pyramid.iter().all(Option::is_none)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn pyramid_left(&self) -> usize {
        self.pyramid.iter().filter(|c| c.is_some()).count()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn apply(&mut self, act: Act) -> bool {
        match act {
            Act::Remove(a, b) => self.remove(a, b),
            Act::Draw => self.draw() != DrawOutcome::Nothing,
        }
    }

    /// Could anything at all still be done?
    pub fn has_moves(&self) -> bool {
        !self.stock.is_empty()
            || self.can_recycle()
            || self.free_spots().iter().any(|&a| self.can_remove(a, None) || !self.partners(a).is_empty())
    }
}

/// Points for play, before the time penalty and win bonus (see scoring).
pub const PYRAMID_CARD: i32 = 5;
pub const WASTE_CARD: i32 = 2;
pub const RECYCLE: i32 = -20;

#[derive(Clone)]
struct Snapshot {
    board: Board,
    score: i32,
    /// The action taken from this position.
    act: Act,
}

#[derive(Clone)]
pub struct Game {
    pub board: Board,
    pub seed: u64,
    pub moves: u32,
    pub score: i32,
    history: Vec<Snapshot>,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Game { board: Board::deal(seed), seed, moves: 0, score: 0, history: Vec::new() }
    }

    fn snapshot(&self, act: Act) -> Snapshot {
        Snapshot { board: self.board.clone(), score: self.score, act }
    }

    pub fn try_remove(&mut self, a: Spot, b: Option<Spot>) -> bool {
        let snap = self.snapshot(Act::Remove(a, b));
        if !self.board.remove(a, b) {
            return false;
        }
        let points: i32 = [Some(a), b]
            .into_iter()
            .flatten()
            .map(|s| if matches!(s, Spot::Pyramid(_)) { PYRAMID_CARD } else { WASTE_CARD })
            .sum();
        self.history.push(snap);
        self.moves += 1;
        self.score = (self.score + points).max(0);
        true
    }

    pub fn click_stock(&mut self) -> bool {
        let snap = self.snapshot(Act::Draw);
        match self.board.draw() {
            DrawOutcome::Nothing => false,
            outcome => {
                self.history.push(snap);
                self.moves += 1;
                if outcome == DrawOutcome::Recycled {
                    self.score = (self.score + RECYCLE).max(0);
                }
                true
            }
        }
    }

    pub fn apply(&mut self, act: Act) -> bool {
        match act {
            Act::Remove(a, b) => self.try_remove(a, b),
            Act::Draw => self.click_stock(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Undo still counts as a move.
    pub fn undo(&mut self) -> bool {
        match self.history.pop() {
            Some(s) => {
                self.board = s.board;
                self.score = s.score;
                self.moves += 1;
                true
            }
            None => false,
        }
    }

    /// The actions along the current line of play (undone ones are not on
    /// it).
    pub fn steps(&self) -> Vec<Act> {
        self.history.iter().map(|s| s.act).collect()
    }

    /// The game reached by playing `acts` from deal `seed`, or None if any
    /// of them isn't legal there. `moves` is the move counter to show.
    pub fn replay(seed: u64, acts: &[Act], moves: u32) -> Option<Game> {
        let mut g = Game::new(seed);
        for &act in acts {
            if !g.apply(act) {
                return None;
            }
        }
        g.moves = moves.max(g.moves);
        Some(g)
    }

    /// Every position along the current line of play, deal first.
    pub fn line(&self) -> Vec<Board> {
        self.history.iter().map(|s| s.board.clone()).chain(std::iter::once(self.board.clone())).collect()
    }
}

// ---------------------------------------------------------------------------
// Solver. Pyramid has no hidden information that matters to a solver (the
// stock order is fixed), and its positions are small, so a depth-first
// search over compact states settles nearly every deal quickly.

/// The stock and waste as one fixed sequence in draw order: cards before
/// `pos` (and not gone) are on the waste, the rest still in the stock.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct State {
    /// Bit i set: pyramid card i is still there.
    pyramid: u32,
    /// Bit i set: sequence card i has been removed.
    gone: u32,
    pos: u8,
    pass: u8,
}

impl State {
    fn key(self) -> u64 {
        self.pyramid as u64 | (self.gone as u64) << 28 | (self.pos as u64) << 52 | (self.pass as u64) << 57
    }
}

struct Solver<'a> {
    ranks: [u8; PYRAMID],
    /// Pyramid positions holding each rank (index 0 unused).
    by_rank: [u32; 14],
    seq: &'a [u8],
    seen: HashSet<u64>,
    nodes: u64,
    budget: u64,
    cancel: Option<&'a AtomicBool>,
    path: Vec<Act>,
    out_of_budget: bool,
    /// Dead-card pruning (off only to cross-check it in tests).
    prune: bool,
}

/// Every card that must go before card i is free (all of the triangle
/// below it), and every card that cannot be free while i is there.
const BELOW: [u32; PYRAMID] = {
    let mut out = [0u32; PYRAMID];
    let mut idx = PYRAMID;
    while idx > 0 {
        idx -= 1;
        let c = COVERS[idx];
        let mut m = c;
        let mut j = 0;
        while j < PYRAMID {
            if c & (1 << j) != 0 {
                m |= out[j];
            }
            j += 1;
        }
        out[idx] = m;
    }
    out
};
const ABOVE: [u32; PYRAMID] = {
    let mut out = [0u32; PYRAMID];
    let mut i = 0;
    while i < PYRAMID {
        let mut j = 0;
        while j < PYRAMID {
            if BELOW[j] & (1 << i) != 0 {
                out[i] |= 1 << j;
            }
            j += 1;
        }
        i += 1;
    }
    out
};

const COVERS: [u32; PYRAMID] = {
    let mut out = [0u32; PYRAMID];
    let mut row = 0;
    while row + 1 < ROWS {
        let mut i = 0;
        while i <= row {
            out[index(row, i)] = (1 << index(row + 1, i)) | (1 << index(row + 1, i + 1));
            i += 1;
        }
        row += 1;
    }
    out
};

impl Solver<'_> {
    fn waste_top(&self, s: State) -> Option<usize> {
        (0..s.pos as usize).rev().find(|&i| s.gone & (1 << i) == 0)
    }

    fn next_stock(&self, s: State) -> Option<usize> {
        (s.pos as usize..self.seq.len()).find(|&i| s.gone & (1 << i) == 0)
    }

    fn free(&self, s: State) -> impl Iterator<Item = usize> + '_ {
        (0..PYRAMID).filter(move |&i| s.pyramid & (1 << i) != 0 && s.pyramid & COVERS[i] == 0)
    }

    /// A pyramid card none of whose possible partners can ever be free at
    /// the same time as it: every one is gone, or sits in the triangle
    /// below it (must go first) or above it (cannot be free until it goes).
    fn has_dead_card(&self, s: State) -> bool {
        let mut in_seq = [false; 14];
        for (i, &r) in self.seq.iter().enumerate() {
            if s.gone & (1 << i) == 0 {
                in_seq[r as usize] = true;
            }
        }
        let mut left = s.pyramid;
        while left != 0 {
            let i = left.trailing_zeros() as usize;
            left &= left - 1;
            let r = self.ranks[i];
            if r == 13 {
                continue;
            }
            let need = 13 - r as usize;
            let reachable = self.by_rank[need] & s.pyramid & !BELOW[i] & !ABOVE[i];
            if reachable == 0 && !in_seq[need] {
                return true;
            }
        }
        false
    }

    /// True if won; the winning actions are left in `path`.
    fn search(&mut self, s: State) -> bool {
        if s.pyramid == 0 {
            return true;
        }
        if self.out_of_budget || !self.seen.insert(s.key()) {
            return false;
        }
        if self.prune && self.has_dead_card(s) {
            return false;
        }
        self.nodes += 1;
        if self.nodes > self.budget || (self.nodes.is_multiple_of(4096) && self.cancel.is_some_and(|c| c.load(Ordering::Relaxed))) {
            self.out_of_budget = true;
            return false;
        }
        let free: Vec<usize> = self.free(s).collect();
        let waste = self.waste_top(s);
        // A King is always worth removing at once: it pairs with nothing.
        if let Some(&i) = free.iter().find(|&&i| self.ranks[i] == 13) {
            return self.step(Act::Remove(Spot::Pyramid(i), None), State { pyramid: s.pyramid & !(1 << i), ..s });
        }
        if let Some(w) = waste.filter(|&w| self.seq[w] == 13) {
            return self.step(Act::Remove(Spot::Waste, None), State { gone: s.gone | (1 << w), ..s });
        }
        // Pairs within the pyramid, deepest rows first (they free the most).
        for (n, &a) in free.iter().enumerate().rev() {
            for &b in free[..n].iter().rev() {
                if self.ranks[a] + self.ranks[b] == 13 {
                    let next = State { pyramid: s.pyramid & !(1 << a) & !(1 << b), ..s };
                    if self.step(Act::Remove(Spot::Pyramid(a), Some(Spot::Pyramid(b))), next) {
                        return true;
                    }
                }
            }
        }
        if let Some(w) = waste {
            for &a in free.iter().rev() {
                if self.ranks[a] + self.seq[w] == 13 {
                    let next = State { pyramid: s.pyramid & !(1 << a), gone: s.gone | (1 << w), ..s };
                    if self.step(Act::Remove(Spot::Pyramid(a), Some(Spot::Waste)), next) {
                        return true;
                    }
                }
            }
        }
        match self.next_stock(s) {
            Some(i) => self.step(Act::Draw, State { pos: i as u8 + 1, ..s }),
            None if s.pass < PASSES && waste.is_some() => self.step(Act::Draw, State { pos: 0, pass: s.pass + 1, ..s }),
            None => false,
        }
    }

    fn step(&mut self, act: Act, next: State) -> bool {
        self.path.push(act);
        if self.search(next) {
            return true;
        }
        self.path.pop();
        false
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub verdict: Verdict,
    #[cfg_attr(not(test), allow(dead_code))]
    pub nodes: u64,
    /// For a winnable position, actions that win it.
    pub solution: Vec<Act>,
}

pub fn solve(board: &Board, budget: u64, cancel: Option<&AtomicBool>) -> Report {
    solve_with(board, budget, cancel, true)
}

fn solve_with(board: &Board, budget: u64, cancel: Option<&AtomicBool>, prune: bool) -> Report {
    let ranks: [u8; PYRAMID] = std::array::from_fn(|i| board.pyramid[i].map_or(0, |c| c.rank));
    let mut by_rank = [0u32; 14];
    for (i, &r) in ranks.iter().enumerate() {
        by_rank[r as usize] |= 1 << i;
    }
    let pyramid = (0..PYRAMID).filter(|&i| board.pyramid[i].is_some()).fold(0u32, |m, i| m | 1 << i);
    // Draw order: the waste bottom to top, then the stock top to bottom.
    let seq: Vec<u8> = board.waste.iter().chain(board.stock.iter().rev()).map(|c| c.rank).collect();
    let start = State { pyramid, gone: 0, pos: board.waste.len() as u8, pass: board.pass };
    let mut solver = Solver {
        ranks,
        by_rank,
        seq: &seq,
        seen: HashSet::new(),
        nodes: 0,
        budget,
        cancel,
        path: Vec::new(),
        out_of_budget: false,
        prune,
    };
    let won = solver.search(start);
    let verdict = if won {
        Verdict::Winnable
    } else if solver.out_of_budget {
        Verdict::Unknown
    } else {
        Verdict::Unwinnable
    };
    Report { verdict, nodes: solver.nodes, solution: if won { solver.path } else { Vec::new() } }
}

/// Plays `acts` from `board`; None if one is illegal.
#[cfg_attr(not(test), allow(dead_code))]
pub fn replay(board: &Board, acts: &[Act]) -> Option<Board> {
    let mut b = board.clone();
    for &a in acts {
        if !b.apply(a) {
            return None;
        }
    }
    Some(b)
}

/// Solver positions per question; Pyramid deals settle far below this.
pub const BUDGET: u64 = 2_000_000;

/// A hint: the first move of a winning line, preferring a removal that is
/// on the board right now over a draw when one also wins.
pub fn hint(board: &Board, cancel: Option<&AtomicBool>) -> (Verdict, Option<Act>) {
    let report = solve(board, BUDGET, cancel);
    match report.verdict {
        Verdict::Winnable => (Verdict::Winnable, report.solution.first().copied()),
        v => (v, best_guess(board)),
    }
}

/// A sensible move when no win is in sight: a King, then a pair (pyramid
/// pairs first, the lowest rows first), then the stock.
pub fn best_guess(board: &Board) -> Option<Act> {
    let free = board.free_spots();
    if let Some(&a) = free.iter().find(|&&a| board.can_remove(a, None)) {
        return Some(Act::Remove(a, None));
    }
    let mut pairs: Vec<(Spot, Spot)> = Vec::new();
    for (n, &a) in free.iter().enumerate() {
        for &b in &free[n + 1..] {
            if board.can_remove(a, Some(b)) {
                pairs.push((a, b));
            }
        }
    }
    let depth = |s: Spot| match s {
        Spot::Pyramid(i) => i as i32,
        Spot::Waste => -1,
    };
    if let Some(&(a, b)) = pairs.iter().max_by_key(|(a, b)| depth(*a).min(depth(*b)) * 100 + depth(*a).max(depth(*b))) {
        return Some(Act::Remove(a, Some(b)));
    }
    (!board.stock.is_empty() || board.can_recycle()).then_some(Act::Draw)
}

/// What became of a game, from its line of play (see `solver::fate`).
pub fn fate(line: &[Board], dealt_winnable: bool, cancel: Option<&AtomicBool>) -> Fate {
    fate_with(line.len(), dealt_winnable, |i| solve(&line[i], BUDGET, cancel).verdict)
}

// ---------------------------------------------------------------------------
// Grading. A simple player sees what a person sees (not the stock order)
// and takes whatever pair is in front of it, sometimes not the best one.
// How much of the pyramid it clears, on average, sets the level.

#[cfg_attr(not(test), allow(dead_code))]
pub const TRIALS: u32 = 20;

/// Plays one game; returns how many pyramid cards it cleared (28 is a win).
#[cfg_attr(not(test), allow(dead_code))]
pub fn play_simple(start: &Board, rng: &mut SplitMix64) -> u32 {
    let mut b = start.clone();
    for _ in 0..1000 {
        if b.is_won() {
            break;
        }
        let free = b.free_spots();
        if let Some(&a) = free.iter().find(|&&a| b.can_remove(a, None)) {
            b.remove(a, None);
            continue;
        }
        let mut pairs = Vec::new();
        for (n, &a) in free.iter().enumerate() {
            for &c in &free[n + 1..] {
                if b.can_remove(a, Some(c)) {
                    pairs.push((a, c));
                }
            }
        }
        if !pairs.is_empty() {
            // Usually a pyramid-only pair if there is one, else any.
            let inner: Vec<_> = pairs.iter().filter(|(a, c)| *a != Spot::Waste && *c != Spot::Waste).collect();
            let pick = if !inner.is_empty() && rng.below(4) != 0 {
                *inner[rng.below(inner.len() as u64) as usize]
            } else {
                pairs[rng.below(pairs.len() as u64) as usize]
            };
            b.remove(pick.0, Some(pick.1));
            continue;
        }
        if b.draw() == DrawOutcome::Nothing {
            break;
        }
    }
    (PYRAMID - b.pyramid_left()) as u32
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn ease(board: &Board, seed: u64) -> f32 {
    let mut rng = SplitMix64::new(seed ^ 0x9E7A_3D11);
    (0..TRIALS).map(|_| play_simple(board, &mut rng)).sum::<u32>() as f32 / TRIALS as f32
}

/// Ease cut-offs (Easy at or above, Medium at or above), set from the
/// measured distribution so the levels come out roughly 30/35/35 (see
/// `pyramid_stats`).
#[cfg_attr(not(test), allow(dead_code))]
pub const EASY: f32 = 27.2;
#[cfg_attr(not(test), allow(dead_code))]
pub const MEDIUM: f32 = 23.25;

#[cfg_attr(not(test), allow(dead_code))]
pub fn level_for(ease: f32) -> Difficulty {
    if ease >= EASY {
        Difficulty::Easy
    } else if ease >= MEDIUM {
        Difficulty::Medium
    } else {
        Difficulty::Hard
    }
}

/// None unless the deal is proven winnable.
#[cfg_attr(not(test), allow(dead_code))]
pub fn grade(seed: u64) -> Option<Difficulty> {
    let board = Board::deal(seed);
    (solve(&board, BUDGET, None).verdict == Verdict::Winnable).then(|| level_for(ease(&board, seed)))
}

// ---------------------------------------------------------------------------
// The graded deal bank (data/pyramid.txt), so games start instantly:
// `<easy|medium|hard|unwinnable> <deal number>`. Every Pyramid verdict is a
// proof (the solver's pruning is all sound), so one solve settles a deal.
// Regenerate with the `generate_pyramid_bank` ignored test.

const BANK_TEXT: &str = include_str!("../data/pyramid.txt");

struct Bank {
    levels: [Vec<u64>; 3],
    unwinnable: Vec<u64>,
}

fn parse_bank(text: &str) -> Bank {
    let mut bank = Bank { levels: Default::default(), unwinnable: Vec::new() };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(kind), Some(Ok(seed))) = (parts.next(), parts.next().map(str::parse::<u64>)) else { continue };
        match kind {
            "easy" => bank.levels[0].push(seed),
            "medium" => bank.levels[1].push(seed),
            "hard" => bank.levels[2].push(seed),
            "unwinnable" => bank.unwinnable.push(seed),
            _ => {}
        }
    }
    bank
}

fn bank() -> &'static Bank {
    static BANK: std::sync::OnceLock<Bank> = std::sync::OnceLock::new();
    BANK.get_or_init(|| parse_bank(BANK_TEXT))
}

fn banked(level: Difficulty) -> &'static [u64] {
    match level {
        Difficulty::Easy => &bank().levels[0],
        Difficulty::Medium => &bank().levels[1],
        Difficulty::Hard => &bank().levels[2],
        Difficulty::Classic => &[],
    }
}

/// A deal number for the level, and the level it really is (Classic for a
/// random shuffle, or if the bank is somehow empty).
pub fn deal_for(level: Difficulty, rng: &mut SplitMix64, avoid: u64) -> (u64, Difficulty) {
    match crate::deal_bank::pick_from(banked(level), rng, avoid) {
        Some(seed) => (seed, level),
        None => (1 + rng.below(999_999_999), Difficulty::Classic),
    }
}

/// A deal that can never be won, for the trash-can surprise.
pub fn pick_unwinnable(rng: &mut SplitMix64) -> Option<u64> {
    crate::deal_bank::pick_from(&bank().unwinnable, rng, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit;

    #[test]
    fn bank_is_graded_and_proven() {
        for (n, level) in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard].into_iter().enumerate() {
            let deals = banked(level);
            assert!(deals.len() >= 100, "{level:?}: only {}", deals.len());
            let mut sorted = deals.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), deals.len(), "{level:?} has duplicates");
            // Spot-check a few (all of them would make the test slow).
            for &seed in deals.iter().skip(n).step_by(97) {
                assert_eq!(grade(seed), Some(level), "deal {seed}");
            }
        }
        assert!(bank().unwinnable.len() >= 50);
        for &seed in bank().unwinnable.iter().step_by(23) {
            assert_eq!(solve(&Board::deal(seed), BUDGET, None).verdict, Verdict::Unwinnable, "deal {seed}");
        }
        assert_eq!(parse_bank("easy 5\nhard x\nnope 3\n\nunwinnable 9\n").levels[0], vec![5]);
    }

    /// `cargo test --release generate_pyramid_bank -- --ignored --nocapture`
    /// writes data/pyramid.txt: 400 deals per level and 100 unwinnable ones.
    #[test]
    #[ignore]
    fn generate_pyramid_bank() {
        use std::sync::Mutex;
        use std::sync::atomic::AtomicU64;
        const PER_LEVEL: usize = 400;
        const UNWINNABLE: usize = 100;
        let found: Mutex<([Vec<u64>; 3], Vec<u64>)> = Mutex::new(Default::default());
        let next = AtomicU64::new(0);
        let done = |f: &([Vec<u64>; 3], Vec<u64>)| f.0.iter().all(|v| v.len() >= PER_LEVEL) && f.1.len() >= UNWINNABLE;
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| loop {
                    if done(&found.lock().unwrap()) {
                        return;
                    }
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let seed = 1 + SplitMix64::new(0x9A7A_0000 + n).below(999_999_999);
                    let board = Board::deal(seed);
                    let verdict = solve(&board, BUDGET, None).verdict;
                    let mut f = found.lock().unwrap();
                    match verdict {
                        Verdict::Winnable => {
                            drop(f);
                            let slot = level_for(ease(&board, seed)) as usize;
                            let mut f = found.lock().unwrap();
                            if f.0[slot].len() < PER_LEVEL {
                                f.0[slot].push(seed);
                            }
                        }
                        Verdict::Unwinnable if f.1.len() < UNWINNABLE => f.1.push(seed),
                        _ => {}
                    }
                });
            }
        });
        let (levels, unwinnable) = found.into_inner().unwrap();
        let mut lines = vec!["# Pyramid deals: <easy|medium|hard|unwinnable> <deal number>".to_string()];
        for (name, seeds) in ["easy", "medium", "hard"].iter().zip(levels).chain(std::iter::once((&"unwinnable", unwinnable))) {
            let mut seeds = seeds;
            seeds.sort_unstable();
            lines.extend(seeds.iter().map(|s| format!("{name} {s}")));
        }
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/data/pyramid.txt");
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
        println!("looked at {} deals; wrote {out}", next.load(Ordering::Relaxed));
    }

    #[test]
    fn geometry() {
        assert_eq!(index(6, 6), 27);
        assert_eq!(row_col(0), (0, 0));
        assert_eq!(row_col(5), (2, 2));
        assert_eq!(row_col(27), (6, 6));
        assert_eq!(covers(0), Some((1, 2)));
        assert_eq!(covers(4), Some((7, 8)));
        assert_eq!(covers(21), None);
        for (i, &cover) in COVERS.iter().enumerate() {
            let expect = covers(i).map_or(0, |(a, b)| (1 << a) | (1 << b));
            assert_eq!(cover, expect, "card {i}");
        }
        // The top card has everything below it; a bottom card nothing.
        assert_eq!(BELOW[0], ((1u32 << PYRAMID) - 1) & !1);
        assert_eq!(BELOW[27], 0);
        assert_eq!(BELOW[4], (1 << 7) | (1 << 8) | (1 << 11) | (1 << 12) | (1 << 13) | (1 << 16) | (1 << 17) | (1 << 18) | (1 << 19)
            | (1 << 22) | (1 << 23) | (1 << 24) | (1 << 25) | (1 << 26));
        assert_eq!(ABOVE[0], 0);
        assert_eq!(ABOVE[4], (1 << 0) | (1 << 1) | (1 << 2));
    }

    /// Deal numbers must mean the same deal forever.
    #[test]
    fn deal_is_pinned() {
        let b = Board::deal(1);
        let top = b.pyramid[0].unwrap();
        let first_stock = *b.stock.last().unwrap();
        assert_eq!(b.stock.len(), STOCK);
        assert!(b.pyramid.iter().all(|c| c.is_some_and(|c| c.face_up)));
        assert_eq!(format!("{top:?} {first_stock:?}"), PINNED);
    }
    const PINNED: &str = "Card { rank: 7, suit: Diamonds, face_up: true, copy: 0 } Card { rank: 7, suit: Spades, face_up: false, copy: 0 }";

    fn c(rank: u8) -> Card {
        Card::new(rank, Suit::Hearts).up()
    }

    #[test]
    fn only_free_cards_pair_and_only_to_thirteen() {
        let mut b = Board::deal(7);
        b.pyramid = [None; PYRAMID];
        b.pyramid[0] = Some(c(6));
        b.pyramid[1] = Some(c(7));
        b.pyramid[2] = Some(c(13));
        b.waste = vec![c(6)];
        assert!(!b.is_free(0), "covered by 1 and 2");
        assert!(!b.can_remove(Spot::Pyramid(0), Some(Spot::Pyramid(1))));
        assert!(b.can_remove(Spot::Pyramid(1), Some(Spot::Waste)));
        assert!(!b.can_remove(Spot::Pyramid(1), None), "a 7 needs a partner");
        assert!(b.remove(Spot::Pyramid(2), None), "a King goes alone");
        assert!(b.remove(Spot::Pyramid(1), Some(Spot::Waste)));
        assert!(b.is_free(0));
        assert_eq!(b.removed.len(), 3);
    }

    #[test]
    fn stock_recycles_twice_then_stops() {
        let mut b = Board::deal(3);
        for pass in 1..=PASSES {
            assert_eq!(b.pass, pass);
            for _ in 0..STOCK {
                assert_eq!(b.draw(), DrawOutcome::Drew);
            }
            let next = b.draw();
            assert_eq!(next, if pass < PASSES { DrawOutcome::Recycled } else { DrawOutcome::Nothing });
        }
        assert!(b.stock.is_empty() && b.waste.len() == STOCK);
    }

    #[test]
    fn recycling_keeps_the_draw_order() {
        let mut b = Board::deal(11);
        let first: Vec<Card> = (0..STOCK).map(|_| {
            b.draw();
            *b.waste.last().unwrap()
        }).collect();
        b.draw();
        let again: Vec<Card> = (0..STOCK).map(|_| {
            b.draw();
            *b.waste.last().unwrap()
        }).collect();
        assert_eq!(first, again);
    }

    #[test]
    fn undo_restores_and_counts() {
        let mut g = Game::new(5);
        assert!(g.click_stock());
        let after = g.board.clone();
        assert!(g.undo());
        assert_eq!(g.board, Board::deal(5));
        assert_eq!(g.moves, 2);
        assert_ne!(after, g.board);
        assert_eq!(g.line().len(), 1);
    }

    #[test]
    fn solutions_replay_to_a_win() {
        let mut won = 0;
        for seed in 1..=60 {
            let b = Board::deal(seed);
            let r = solve(&b, BUDGET, None);
            assert_ne!(r.verdict, Verdict::Unknown, "deal {seed} took {} nodes", r.nodes);
            if r.verdict == Verdict::Winnable {
                won += 1;
                assert!(replay(&b, &r.solution).expect("legal moves").is_won(), "deal {seed}");
            }
        }
        assert!(won > 0, "some deals are winnable");
    }

    /// The dead-card rule must never turn a win into "unwinnable": wherever
    /// the plain search settles a deal, both searches agree.
    #[test]
    fn pruning_agrees_with_plain_search() {
        let mut compared = 0;
        for seed in 1..=150 {
            let b = Board::deal(seed);
            let plain = solve_with(&b, 300_000, None, false).verdict;
            if plain != Verdict::Unknown {
                assert_eq!(solve(&b, BUDGET, None).verdict, plain, "deal {seed}");
                compared += 1;
            }
        }
        assert!(compared >= 50, "only {compared} deals settled without pruning");
    }

    #[test]
    fn solver_works_mid_game() {
        // Take a winnable deal, play its solution part way, and solve again
        // from there (with cards already on the waste and some removed).
        let seed = (1..200).find(|&s| solve(&Board::deal(s), BUDGET, None).verdict == Verdict::Winnable).unwrap();
        let b = Board::deal(seed);
        let sol = solve(&b, BUDGET, None).solution;
        let mid = replay(&b, &sol[..sol.len() / 2]).unwrap();
        let r = solve(&mid, BUDGET, None);
        assert_eq!(r.verdict, Verdict::Winnable);
        assert!(replay(&mid, &r.solution).unwrap().is_won());
    }

    #[test]
    fn a_dead_end_is_unwinnable() {
        let mut b = Board::deal(1);
        b.pyramid = [None; PYRAMID];
        b.pyramid[27] = Some(c(5));
        b.stock = vec![c(5).up(), c(4).up()];
        b.waste.clear();
        assert_eq!(solve(&b, BUDGET, None).verdict, Verdict::Unwinnable);
        assert_eq!(best_guess(&b), Some(Act::Draw));
        b.stock.push(c(8));
        let r = solve(&b, BUDGET, None);
        assert_eq!(r.verdict, Verdict::Winnable);
        assert_eq!(r.solution, vec![Act::Draw, Act::Remove(Spot::Pyramid(27), Some(Spot::Waste))]);
    }

    #[test]
    fn fate_finds_the_losing_move() {
        // A 6 in the pyramid; the stock turns a 7 and then a Queen, with
        // no recycles left. Drawing past the 7 buries it for good.
        let mut b = Board::deal(1);
        b.pyramid = [None; PYRAMID];
        b.pyramid[27] = Some(c(6));
        b.stock = vec![c(12), c(7)];
        b.pass = PASSES;
        let mut g = Game { board: b, seed: 1, moves: 0, score: 0, history: Vec::new() };
        assert!(g.click_stock());
        assert_eq!(fate(&g.line(), false, None), Fate::StillWinnable);
        assert!(g.click_stock());
        assert_eq!(fate(&g.line(), false, None), Fate::BecameUnwinnable { after: 2, exact: true });
        assert_eq!(fate(&g.line()[2..], false, None), Fate::NeverWinnable);
    }

    #[test]
    fn simple_player_and_levels() {
        let mut b = Board::deal(1);
        b.pyramid = [None; PYRAMID];
        b.pyramid[27] = Some(c(13));
        assert_eq!(ease(&b, 1), 28.0);
        assert_eq!(level_for(28.0), Difficulty::Easy);
        assert_eq!(level_for(EASY - 0.1), Difficulty::Medium);
        assert_eq!(level_for(MEDIUM - 0.1), Difficulty::Hard);
    }

    /// Winnable share, solver effort and the ease distribution:
    /// `cargo test --release pyramid_stats -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pyramid_stats() {
        let t = std::time::Instant::now();
        let (mut winnable, mut unknown, mut max_nodes) = (0, 0, 0);
        let mut eases = Vec::new();
        let n: u64 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
        for seed in 1..=n {
            let b = Board::deal(seed);
            let r = solve(&b, BUDGET, None);
            max_nodes = max_nodes.max(r.nodes);
            match r.verdict {
                Verdict::Winnable => {
                    winnable += 1;
                    eases.push(ease(&b, seed));
                }
                Verdict::Unknown => unknown += 1,
                Verdict::Unwinnable => {}
            }
        }
        eases.sort_by(f32::total_cmp);
        let pct = |p: usize| eases[(eases.len() - 1) * p / 100];
        let count = |d| eases.iter().filter(|&&e| level_for(e) == d).count();
        println!("{n} deals in {:?}: {winnable} winnable, {unknown} unknown, max nodes {max_nodes}", t.elapsed());
        println!("ease percentiles 10/20/30/35/50/65/70/80: {} {} {} {} {} {} {} {}", pct(10), pct(20), pct(30), pct(35), pct(50), pct(65), pct(70), pct(80));
        println!("levels: Easy {} Medium {} Hard {}", count(Difficulty::Easy), count(Difficulty::Medium), count(Difficulty::Hard));
    }
}
