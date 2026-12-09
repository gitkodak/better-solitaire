//! Spider: rules, solver, grading and the deal bank.
//!
//! Two decks (104 cards) in one, two or four suits. Ten columns get 54
//! cards (six in each of the first four, five in the rest), only the top
//! one face up; the other 50 wait in the stock and are dealt ten at a time,
//! one onto every column, but only while no column is empty. Any card goes
//! on the next higher card, whatever its suit, but only a run in one suit
//! moves as a unit. A full run from King down to Ace in one suit is cleared
//! off the table; clear all eight to win.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cards::{Card, SplitMix64, Suit, shuffle};
use crate::difficulty::Difficulty;
use crate::solver::{Fate, Verdict, fate_with};

pub const COLS: usize = 10;
pub const RUNS: usize = 8;

/// How many suits the two decks are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Suits {
    One,
    Two,
    Four,
}

impl Suits {
    pub const ALL: [Suits; 3] = [Suits::One, Suits::Two, Suits::Four];

    pub fn name(self) -> &'static str {
        match self {
            Suits::One => "1 suit",
            Suits::Two => "2 suits",
            Suits::Four => "4 suits",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Suits::One => "1",
            Suits::Two => "2",
            Suits::Four => "4",
        }
    }

    pub fn from_id(id: &str) -> Option<Suits> {
        Suits::ALL.into_iter().find(|s| s.id() == id)
    }

    fn suits(self) -> &'static [Suit] {
        match self {
            Suits::One => &[Suit::Spades],
            Suits::Two => &[Suit::Spades, Suit::Hearts],
            Suits::Four => &Suit::ALL,
        }
    }
}

/// The 104 cards for this many suits, each duplicate numbered.
fn decks(suits: Suits) -> Vec<Card> {
    let list = suits.suits();
    let copies = 8 / list.len();
    let mut out = Vec::with_capacity(104);
    for &s in list {
        for copy in 0..copies {
            for rank in 1..=13 {
                let mut c = Card::new(rank, s);
                c.copy = copy as u8;
                out.push(c);
            }
        }
    }
    out
}

/// One player action: move the cards of column `from` from position `idx`
/// up onto column `to`, or deal a row from the stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Move { from: usize, idx: usize, to: usize },
    Deal,
}

/// Does `upper` continue a one-suit run down from `lower`?
fn follows(upper: Card, lower: Card) -> bool {
    upper.suit == lower.suit && upper.rank + 1 == lower.rank
}

/// The last element of each Vec is the top card.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Board {
    pub cols: [Vec<Card>; COLS],
    pub stock: Vec<Card>,
    /// Cleared runs, each Ace up to King (so the King shows on top).
    pub done: Vec<Vec<Card>>,
}

impl Board {
    pub fn deal(seed: u64, suits: Suits) -> Board {
        let mut deck = decks(suits);
        shuffle(&mut deck, &mut SplitMix64::new(seed));
        let mut b = Board::default();
        let rest = deck.split_off(54);
        for (i, c) in deck.into_iter().enumerate() {
            b.cols[i % COLS].push(c);
        }
        for col in &mut b.cols {
            if let Some(top) = col.last_mut() {
                top.face_up = true;
            }
        }
        b.stock = rest;
        b
    }

    /// Where the movable run at the top of column `i` starts (its length is
    /// `len - start`): face-up cards in one suit, each one rank lower.
    pub fn run_start(&self, i: usize) -> usize {
        let col = &self.cols[i];
        if col.is_empty() {
            return 0;
        }
        let mut s = col.len() - 1;
        while s > 0 && col[s - 1].face_up && follows(col[s], col[s - 1]) {
            s -= 1;
        }
        s
    }

    pub fn can_move(&self, from: usize, idx: usize, to: usize) -> bool {
        if from == to || from >= COLS || to >= COLS {
            return false;
        }
        let col = &self.cols[from];
        if idx >= col.len() || idx < self.run_start(from) || !col[idx].face_up {
            return false;
        }
        match self.cols[to].last() {
            None => true,
            Some(top) => top.rank == col[idx].rank + 1,
        }
    }

    fn flip_top(&mut self, i: usize) -> bool {
        match self.cols[i].last_mut() {
            Some(c) if !c.face_up => {
                c.face_up = true;
                true
            }
            _ => false,
        }
    }

    /// Clears a finished King-to-Ace run from the top of column `i`.
    fn clear_run(&mut self, i: usize) -> bool {
        let col = &self.cols[i];
        if col.len() < 13 || col[col.len() - 1].rank != 1 {
            return false;
        }
        let n = col.len();
        if self.run_start(i) > n - 13 || col[n - 13].rank != 13 {
            return false;
        }
        let mut run: Vec<Card> = self.cols[i].drain(n - 13..).collect();
        run.reverse();
        self.done.push(run);
        self.flip_top(i);
        true
    }

    /// Moves cards; returns (cards turned face up, runs cleared).
    pub fn apply_move(&mut self, from: usize, idx: usize, to: usize) -> Option<(usize, usize)> {
        if !self.can_move(from, idx, to) {
            return None;
        }
        let moving: Vec<Card> = self.cols[from].drain(idx..).collect();
        self.cols[to].extend(moving);
        let revealed = usize::from(self.flip_top(from));
        let cleared = usize::from(self.clear_run(to));
        Some((revealed, cleared))
    }

    pub fn can_deal(&self) -> bool {
        !self.stock.is_empty() && self.cols.iter().all(|c| !c.is_empty())
    }

    /// One card onto every column; returns the runs it completed.
    pub fn deal_row(&mut self) -> Option<usize> {
        if !self.can_deal() {
            return None;
        }
        for i in 0..COLS {
            let mut c = self.stock.pop().expect("checked: at least ten left");
            c.face_up = true;
            self.cols[i].push(c);
        }
        Some((0..COLS).filter(|&i| self.clear_run(i)).count())
    }

    pub fn apply(&mut self, act: Act) -> bool {
        match act {
            Act::Move { from, idx, to } => self.apply_move(from, idx, to).is_some(),
            Act::Deal => self.deal_row().is_some(),
        }
    }

    pub fn is_won(&self) -> bool {
        self.done.len() == RUNS
    }

    /// Where a click on card `idx` of column `from` sends it: onto a card of
    /// the same suit, then onto any card that fits, then an empty column.
    pub fn best_target(&self, from: usize, idx: usize) -> Option<usize> {
        let card = *self.cols[from].get(idx)?;
        let fits = |j: usize| self.can_move(from, idx, j);
        let same = (0..COLS).find(|&j| fits(j) && self.cols[j].last().is_some_and(|t| t.suit == card.suit));
        let any = (0..COLS).find(|&j| fits(j) && !self.cols[j].is_empty());
        let empty = (idx > 0).then(|| (0..COLS).find(|&j| fits(j) && self.cols[j].is_empty())).flatten();
        same.or(any).or(empty)
    }

    /// Sensible player moves (for the solver and hints): moves that build
    /// in suit, or that uncover something, onto cards or empty columns.
    pub fn moves(&self) -> Vec<Act> {
        let mut out = Vec::new();
        let first_empty = (0..COLS).find(|&j| self.cols[j].is_empty());
        for from in 0..COLS {
            let col = &self.cols[from];
            if col.is_empty() {
                continue;
            }
            for idx in self.run_start(from)..col.len() {
                let card = col[idx];
                // What the moving cards sit on now.
                let under = idx.checked_sub(1).map(|i| col[i]);
                let natural = under.is_some_and(|u| u.face_up && follows(card, u));
                if natural {
                    continue; // Already where it belongs.
                }
                let on_fit = under.is_some_and(|u| u.face_up && u.rank == card.rank + 1);
                // Does moving from here turn a card over or empty the column?
                let uncovers = idx == 0 || !col[idx - 1].face_up;
                for to in 0..COLS {
                    if to == from || !self.can_move(from, idx, to) {
                        continue;
                    }
                    match self.cols[to].last() {
                        Some(top) => {
                            // Building in suit is always worth a look; onto
                            // another suit only if it uncovers something.
                            if top.suit != card.suit && (on_fit || !uncovers) {
                                continue;
                            }
                            out.push(Act::Move { from, idx, to });
                        }
                        None => {
                            if Some(to) == first_empty && idx > 0 && !on_fit {
                                out.push(Act::Move { from, idx, to });
                            }
                        }
                    }
                }
            }
        }
        if self.can_deal() {
            out.push(Act::Deal);
        }
        out
    }

    /// No legal move at all, and no deal: the game is over.
    pub fn stuck(&self) -> bool {
        if self.is_won() || self.can_deal() {
            return false;
        }
        !(0..COLS).any(|from| {
            let start = self.run_start(from);
            (start..self.cols[from].len()).any(|idx| (0..COLS).any(|to| self.can_move(from, idx, to)))
        })
    }

    pub fn face_down(&self) -> usize {
        self.cols.iter().flatten().filter(|c| !c.face_up).count()
    }
}

/// Points for play, before the time penalty and win bonus.
pub const RUN_CLEARED: i32 = 100;
pub const REVEAL: i32 = 5;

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
    pub suits: Suits,
    pub moves: u32,
    pub score: i32,
    history: Vec<Snapshot>,
}

impl Game {
    pub fn new(seed: u64, suits: Suits) -> Self {
        Game { board: Board::deal(seed, suits), seed, suits, moves: 0, score: 0, history: Vec::new() }
    }

    fn record(&mut self, snap: Snapshot, revealed: usize, cleared: usize) {
        self.history.push(snap);
        self.moves += 1;
        self.score = (self.score + REVEAL * revealed as i32 + RUN_CLEARED * cleared as i32).max(0);
    }

    pub fn try_move(&mut self, from: usize, idx: usize, to: usize) -> bool {
        let snap = Snapshot { board: self.board.clone(), score: self.score, act: Act::Move { from, idx, to } };
        match self.board.apply_move(from, idx, to) {
            Some((revealed, cleared)) => {
                self.record(snap, revealed, cleared);
                true
            }
            None => false,
        }
    }

    pub fn deal(&mut self) -> bool {
        let snap = Snapshot { board: self.board.clone(), score: self.score, act: Act::Deal };
        match self.board.deal_row() {
            Some(cleared) => {
                self.record(snap, 0, cleared);
                true
            }
            None => false,
        }
    }

    pub fn apply(&mut self, act: Act) -> bool {
        match act {
            Act::Move { from, idx, to } => self.try_move(from, idx, to),
            Act::Deal => self.deal(),
        }
    }

    pub fn auto_move(&mut self, from: usize, idx: usize) -> bool {
        match self.board.best_target(from, idx) {
            Some(to) => self.try_move(from, idx, to),
            None => false,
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

    pub fn line(&self) -> Vec<Board> {
        self.history.iter().map(|s| s.board.clone()).chain(std::iter::once(self.board.clone())).collect()
    }

    /// The actions along the current line of play (undone ones are not on
    /// it).
    pub fn steps(&self) -> Vec<Act> {
        self.history.iter().map(|s| s.act).collect()
    }

    /// The game reached by playing `acts` from deal `seed`, or None if any
    /// of them isn't legal there. `moves` is the move counter to show.
    pub fn replay(seed: u64, suits: Suits, acts: &[Act], moves: u32) -> Option<Game> {
        let mut g = Game::new(seed, suits);
        for &act in acts {
            if !g.apply(act) {
                return None;
            }
        }
        g.moves = moves.max(g.moves);
        Some(g)
    }
}

// ---------------------------------------------------------------------------
// Solver: best-first search over positions with full knowledge of the
// face-down cards and the stock (it is judging the deal, not playing it
// blind). Duplicate cards are interchangeable, and so are columns, so the
// positions seen are kept as hashes of a canonical form.

fn code(c: &Card) -> u8 {
    let s = Suit::ALL.iter().position(|&x| x == c.suit).expect("a suit") as u8;
    (u8::from(c.face_up) << 7) | (s << 4) | c.rank
}

fn key(b: &Board) -> u128 {
    let mut cols: Vec<Vec<u8>> = b.cols.iter().map(|c| c.iter().map(code).collect()).collect();
    cols.sort_unstable();
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    let mut feed = |x: u8| {
        h1 = (h1 ^ x as u64).wrapping_mul(0x0100_0000_01b3);
        h2 = (h2 ^ x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(7);
    };
    feed(b.stock.len() as u8);
    feed(b.done.len() as u8);
    for col in cols {
        feed(0xFF);
        for c in col {
            feed(c);
        }
    }
    (h1 as u128) << 64 | h2 as u128
}

/// Lower is closer to a win.
fn heuristic(b: &Board) -> u32 {
    let mut h = b.face_down() as u32 * 5 + b.stock.len() as u32;
    for col in &b.cols {
        // Every break in the face-up cards is a run that still has to move.
        for w in col.windows(2) {
            if w[1].face_up && !follows(w[1], w[0]) {
                h += 3;
            }
        }
    }
    let empty = b.cols.iter().filter(|c| c.is_empty()).count() as u32;
    (h + (RUNS - b.done.len()) as u32 * 30).saturating_sub(empty * 4)
}

#[derive(Clone, Debug)]
pub struct Report {
    pub verdict: Verdict,
    #[cfg_attr(not(test), allow(dead_code))]
    pub nodes: u64,
    pub solution: Vec<Act>,
}

/// A position packed into bytes: stock size, runs cleared, then each column
/// (cards as `code`) ended by 0xFF. The stock's cards are always the start
/// of the original stock, so only its size is kept.
fn pack(b: &Board) -> Box<[u8]> {
    let mut out = Vec::with_capacity(2 + 104 + COLS);
    out.push(b.stock.len() as u8);
    out.push(b.done.len() as u8);
    for col in &b.cols {
        out.extend(col.iter().map(code));
        out.push(0xFF);
    }
    out.into_boxed_slice()
}

fn unpack(bytes: &[u8], stock: &[Card]) -> Board {
    let mut b = Board { stock: stock[..bytes[0] as usize].to_vec(), done: vec![Vec::new(); bytes[1] as usize], ..Board::default() };
    let mut col = 0;
    for &x in &bytes[2..] {
        if x == 0xFF {
            col += 1;
            continue;
        }
        let mut c = Card::new(x & 0x0F, Suit::ALL[((x >> 4) & 0x3) as usize]);
        c.face_up = x & 0x80 != 0;
        b.cols[col].push(c);
    }
    b
}

pub fn solve(board: &Board, budget: u64, cancel: Option<&AtomicBool>) -> Report {
    if board.is_won() {
        return Report { verdict: Verdict::Winnable, nodes: 0, solution: Vec::new() };
    }
    let stock = board.stock.clone();
    // How each position was reached (for the way back), and the packed
    // positions still waiting to be looked at.
    let mut trail: Vec<(u32, Option<Act>)> = vec![(u32::MAX, None)];
    let mut waiting: Vec<Option<Box<[u8]>>> = vec![Some(pack(board))];
    let mut seen: HashSet<u128> = HashSet::new();
    seen.insert(key(board));
    let mut open = BinaryHeap::new();
    open.push(Reverse((heuristic(board), 0u32)));
    let mut expanded = 0u64;
    while let Some(Reverse((_, idx))) = open.pop() {
        expanded += 1;
        if expanded > budget || (expanded.is_multiple_of(1024) && cancel.is_some_and(|c| c.load(Ordering::Relaxed))) {
            return Report { verdict: Verdict::Unknown, nodes: expanded, solution: Vec::new() };
        }
        let b = unpack(&waiting[idx as usize].take().expect("each position is looked at once"), &stock);
        for act in b.moves() {
            let mut next = b.clone();
            next.apply(act);
            if !seen.insert(key(&next)) {
                continue;
            }
            trail.push((idx, Some(act)));
            let child = (trail.len() - 1) as u32;
            if next.is_won() {
                let mut solution = Vec::new();
                let mut at = child;
                while let (parent, Some(a)) = trail[at as usize] {
                    solution.push(a);
                    at = parent;
                }
                solution.reverse();
                return Report { verdict: Verdict::Winnable, nodes: expanded, solution };
            }
            waiting.push(Some(pack(&next)));
            open.push(Reverse((heuristic(&next), child)));
        }
    }
    // The search skips moves that rarely help (see `moves`), so running out
    // of positions proves nothing, unless there was never a legal move.
    let verdict = if board.stuck() { Verdict::Unwinnable } else { Verdict::Unknown };
    Report { verdict, nodes: expanded, solution: Vec::new() }
}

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

/// Solver positions per question.
pub const BUDGET: u64 = 60_000;

pub fn hint(board: &Board, cancel: Option<&AtomicBool>) -> (Verdict, Option<Act>) {
    let r = solve(board, BUDGET, cancel);
    match r.verdict {
        Verdict::Winnable => (Verdict::Winnable, r.solution.first().copied()),
        v => (v, best_guess(board)),
    }
}

/// When no win is in sight: the move that leaves the best-looking position
/// (dealing only when nothing else helps).
pub fn best_guess(board: &Board) -> Option<Act> {
    let here = heuristic(board);
    let mut best: Option<(u32, Act)> = None;
    for act in board.moves() {
        let mut b = board.clone();
        b.apply(act);
        let h = heuristic(&b) + if act == Act::Deal { 4 } else { 0 };
        if best.is_none_or(|(bh, _)| h < bh) {
            best = Some((h, act));
        }
    }
    best.filter(|(h, a)| *h < here + 20 || *a == Act::Deal).map(|(_, a)| a)
}

pub fn fate(line: &[Board], dealt_winnable: bool, cancel: Option<&AtomicBool>) -> Fate {
    fate_with(line.len(), dealt_winnable, |i| solve(&line[i], BUDGET, cancel).verdict)
}

// ---------------------------------------------------------------------------
// Grading: by how much search it takes the solver to find a win, per suit
// count (see `spider_stats`). Only deals proven winnable go in the bank.

#[cfg_attr(not(test), allow(dead_code))]
fn cutoffs(suits: Suits) -> (u64, u64) {
    match suits {
        Suits::One => (EASY_ONE, MEDIUM_ONE),
        Suits::Two => (EASY_TWO, MEDIUM_TWO),
        Suits::Four => (EASY_FOUR, MEDIUM_FOUR),
    }
}
const EASY_ONE: u64 = 480;
const MEDIUM_ONE: u64 = 1320;
const EASY_TWO: u64 = 1580;
const MEDIUM_TWO: u64 = 15_000;
// The solver cannot yet prove four-suit deals winnable, so these are not
// used for a bank (four suits plays random deals).
const EASY_FOUR: u64 = 2000;
const MEDIUM_FOUR: u64 = 10_000;

#[cfg_attr(not(test), allow(dead_code))]
pub fn level_for(nodes: u64, suits: Suits) -> Difficulty {
    let (easy, medium) = cutoffs(suits);
    if nodes <= easy {
        Difficulty::Easy
    } else if nodes <= medium {
        Difficulty::Medium
    } else {
        Difficulty::Hard
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn grade(seed: u64, suits: Suits, budget: u64) -> Option<Difficulty> {
    let r = solve(&Board::deal(seed, suits), budget, None);
    (r.verdict == Verdict::Winnable).then(|| level_for(r.nodes, suits))
}

// ---------------------------------------------------------------------------
// The deal bank (data/spider.txt): `<1|2|4> <easy|medium|hard> <deal>`.

const BANK_TEXT: &str = include_str!("../data/spider.txt");

fn bank() -> &'static std::collections::HashMap<(Suits, Difficulty), Vec<u64>> {
    static BANK: std::sync::OnceLock<std::collections::HashMap<(Suits, Difficulty), Vec<u64>>> = std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        let mut bank = std::collections::HashMap::new();
        for line in BANK_TEXT.lines() {
            let mut parts = line.split_whitespace();
            let (Some(s), Some(l), Some(Ok(seed))) = (parts.next(), parts.next(), parts.next().map(str::parse::<u64>)) else { continue };
            let Some(suits) = Suits::from_id(s) else { continue };
            let level = match l {
                "easy" => Difficulty::Easy,
                "medium" => Difficulty::Medium,
                "hard" => Difficulty::Hard,
                _ => continue,
            };
            bank.entry((suits, level)).or_insert_with(Vec::new).push(seed);
        }
        bank
    })
}

fn banked(suits: Suits, level: Difficulty) -> &'static [u64] {
    bank().get(&(suits, level)).map(Vec::as_slice).unwrap_or(&[])
}

/// A deal number for the level, and the level it really is (Classic for a
/// random shuffle, or when the bank has none for this level).
pub fn deal_for(suits: Suits, level: Difficulty, rng: &mut SplitMix64, avoid: u64) -> (u64, Difficulty) {
    match crate::deal_bank::pick_from(banked(suits, level), rng, avoid) {
        Some(seed) => (seed, level),
        None => (1 + rng.below(999_999_999), Difficulty::Classic),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Suit::*;

    fn up(rank: u8, suit: Suit) -> Card {
        Card::new(rank, suit).up()
    }

    #[test]
    fn deals_104_cards_as_54_and_50() {
        for suits in Suits::ALL {
            let b = Board::deal(1, suits);
            let lens: Vec<usize> = b.cols.iter().map(Vec::len).collect();
            assert_eq!(lens, vec![6, 6, 6, 6, 5, 5, 5, 5, 5, 5]);
            assert_eq!(b.stock.len(), 50);
            assert!(b.cols.iter().all(|c| c.last().unwrap().face_up && c[..c.len() - 1].iter().all(|x| !x.face_up)));
            // Every card is there, and duplicates are told apart.
            let mut all: Vec<(u8, u8, usize)> = b.cols.iter().flatten().chain(&b.stock).map(|c| (c.rank, c.copy, Suit::ALL.iter().position(|&s| s == c.suit).unwrap())).collect();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), 104, "{suits:?}");
        }
        assert_eq!(Board::deal(1, Suits::Two), Board::deal(1, Suits::Two));
    }

    #[test]
    fn only_one_suit_runs_move_together() {
        let mut b = Board::default();
        b.cols[0] = vec![up(9, Hearts), up(8, Spades), up(7, Spades)];
        b.cols[1] = vec![up(9, Clubs)];
        assert_eq!(b.run_start(0), 1, "the 9 of hearts is a different suit");
        assert!(b.can_move(0, 1, 1), "8-7 of spades onto any 9");
        assert!(!b.can_move(0, 0, 1), "9 of hearts does not carry the spades");
        b.cols[2] = vec![up(8, Hearts)];
        assert!(b.can_move(0, 2, 2), "the 7 onto the 8 of hearts");
    }

    #[test]
    fn a_full_run_clears_and_the_card_under_it_turns_over() {
        let mut b = Board::default();
        b.cols[0] = vec![Card::new(5, Clubs)];
        b.cols[0].extend((2..=13).rev().map(|r| up(r, Spades)));
        b.cols[1] = vec![up(1, Spades)];
        assert_eq!(b.apply_move(1, 0, 0), Some((0, 1)));
        assert_eq!(b.done.len(), 1);
        assert_eq!(b.done[0].last().unwrap().rank, 13, "the King shows on top");
        assert!(b.cols[0][0].face_up);
    }

    #[test]
    fn no_dealing_onto_an_empty_column() {
        let mut b = Board::deal(4, Suits::One);
        let moved = b.cols[4].clone();
        b.cols[4].clear();
        assert!(!b.can_deal());
        b.cols[4] = moved;
        assert!(b.can_deal());
        assert_eq!(b.deal_row(), Some(0));
        assert_eq!(b.stock.len(), 40);
        assert!(b.cols.iter().all(|c| c.last().unwrap().face_up));
    }

    #[test]
    fn clicks_prefer_the_same_suit() {
        let mut b = Board::default();
        for i in 0..COLS {
            b.cols[i] = vec![up(2, Clubs)];
        }
        b.cols[0] = vec![up(7, Hearts)];
        b.cols[1] = vec![up(8, Clubs)];
        b.cols[2] = vec![up(8, Hearts)];
        assert_eq!(b.best_target(0, 0), Some(2));
    }

    #[test]
    fn one_suit_deals_solve_and_replay() {
        for seed in 1..=4 {
            let b = Board::deal(seed, Suits::One);
            let r = solve(&b, 200_000, None);
            assert_eq!(r.verdict, Verdict::Winnable, "deal {seed} after {} nodes", r.nodes);
            assert!(replay(&b, &r.solution).expect("legal").is_won());
        }
    }

    #[test]
    fn only_a_true_dead_end_is_called_unwinnable() {
        // Two columns, nothing fits anywhere, no stock, no empty column.
        let mut b = Board::default();
        for i in 0..COLS {
            b.cols[i] = vec![Card::new(1, Spades), up(if i % 2 == 0 { 5 } else { 9 }, Hearts)];
        }
        assert!(b.stuck());
        assert_eq!(solve(&b, 1000, None).verdict, Verdict::Unwinnable);
        // A deal that cannot be solved in budget is never called unwinnable.
        let r = solve(&Board::deal(1, Suits::Four), 50, None);
        assert_eq!(r.verdict, Verdict::Unknown);
    }

    #[test]
    fn bank_has_one_and_two_suits() {
        for suits in [Suits::One, Suits::Two] {
            for (n, level) in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard].into_iter().enumerate() {
                let deals = banked(suits, level);
                assert!(deals.len() >= 100, "{suits:?} {level:?}: only {}", deals.len());
                for &seed in deals.iter().skip(n).step_by(149) {
                    assert_eq!(grade(seed, suits, 200_000), Some(level), "{suits:?} deal {seed}");
                }
            }
        }
        assert!(banked(Suits::Four, Difficulty::Easy).is_empty());
    }

    #[test]
    fn game_counts_and_undoes() {
        let mut g = Game::new(9, Suits::Four);
        assert!(g.deal());
        assert!(g.undo());
        assert_eq!(g.moves, 2);
        assert_eq!(g.board, Board::deal(9, Suits::Four));
    }

    /// `SUITS=1 N=100 cargo test --release spider_stats -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn spider_stats() {
        let n: u64 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
        let suits = std::env::var("SUITS").ok().and_then(|v| Suits::from_id(&v)).unwrap_or(Suits::One);
        let budget: u64 = std::env::var("BUDGET").ok().and_then(|v| v.parse().ok()).unwrap_or(200_000);
        let t = std::time::Instant::now();
        let (mut unknown, mut lost) = (0, 0);
        let mut nodes = Vec::new();
        for seed in 1..=n {
            let r = solve(&Board::deal(seed, suits), budget, None);
            match r.verdict {
                Verdict::Winnable => nodes.push(r.nodes),
                Verdict::Unknown => unknown += 1,
                Verdict::Unwinnable => lost += 1,
            }
        }
        nodes.sort_unstable();
        println!("{suits:?}: {n} deals in {:?}: {} winnable, {lost} unwinnable, {unknown} unknown", t.elapsed(), nodes.len());
        if !nodes.is_empty() {
            let pct = |p: usize| nodes[(nodes.len() - 1) * p / 100];
            println!("node percentiles 10/30/50/65/90: {} {} {} {} {}", pct(10), pct(30), pct(50), pct(65), pct(90));
            let count = |d| nodes.iter().filter(|&&e| level_for(e, suits) == d).count();
            println!("levels: Easy {} Medium {} Hard {}", count(Difficulty::Easy), count(Difficulty::Medium), count(Difficulty::Hard));
        }
    }

    /// `cargo test --release generate_spider_bank -- --ignored --nocapture`
    /// writes data/spider.txt: up to PER_LEVEL graded deals per suit count
    /// and level (fewer if the solver cannot prove enough in the time).
    #[test]
    #[ignore]
    fn generate_spider_bank() {
        use std::sync::Mutex;
        use std::sync::atomic::AtomicU64;
        const PER_LEVEL: usize = 300;
        let mut lines = vec!["# Spider deals: <suits 1|2|4> <easy|medium|hard> <deal number>".to_string()];
        // Four suits is left out: the solver cannot prove those deals yet.
        for suits in [Suits::One, Suits::Two] {
            let budget = 200_000;
            let tries: u64 = std::env::var("TRIES").ok().and_then(|v| v.parse().ok()).unwrap_or(6000);
            let found: Mutex<[Vec<u64>; 3]> = Mutex::new(Default::default());
            let next = AtomicU64::new(0);
            // Each search can hold a lot of positions: keep it to four at once.
            let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(4);
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| loop {
                        if found.lock().unwrap().iter().all(|v| v.len() >= PER_LEVEL) {
                            return;
                        }
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= tries {
                            return;
                        }
                        let seed = 1 + SplitMix64::new(0x5B1D_0000 + n).below(999_999_999);
                        if let Some(level) = grade(seed, suits, budget) {
                            let mut f = found.lock().unwrap();
                            let slot = level as usize;
                            if f[slot].len() < PER_LEVEL {
                                f[slot].push(seed);
                            }
                        }
                    });
                }
            });
            let levels = found.into_inner().unwrap();
            println!("{suits:?}: easy {} medium {} hard {} from {} deals", levels[0].len(), levels[1].len(), levels[2].len(), next.load(Ordering::Relaxed));
            for (name, mut seeds) in ["easy", "medium", "hard"].into_iter().zip(levels) {
                seeds.sort_unstable();
                lines.extend(seeds.iter().map(|s| format!("{} {name} {s}", suits.id())));
            }
        }
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/data/spider.txt");
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
        println!("wrote {out}");
    }
}
