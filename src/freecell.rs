//! FreeCell: rules, solver, grading and the deal bank.
//!
//! All 52 cards are dealt face up into eight columns (seven, seven, seven,
//! seven, six, six, six, six). Four free cells each hold one card; the four
//! foundations build up by suit from Ace. In the columns, build down in
//! alternating colours. Runs move as a unit when there is room for them in
//! the free cells and empty columns (the classic "supermove" rule). Cards
//! nothing could still be built on go up to the foundations by themselves.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cards::{Card, SplitMix64, Suit, full_deck, shuffle};
use crate::difficulty::Difficulty;
use crate::solver::{Fate, Verdict, fate_with};

pub const COLS: usize = 8;
pub const CELLS: usize = 4;

/// A place a card can be: a column, a free cell, or a foundation (by suit,
/// in `Suit::ALL` order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Loc {
    Col(usize),
    Cell(usize),
    Found(usize),
}

/// One player move: `count` cards from the top of `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Loc,
    pub count: usize,
    pub to: Loc,
}

fn suit_index(s: Suit) -> usize {
    Suit::ALL.iter().position(|&x| x == s).expect("a suit")
}

/// Can `top` go on `under` in a column?
fn builds_on(top: Card, under: Card) -> bool {
    top.rank + 1 == under.rank && top.suit.is_red() != under.suit.is_red()
}

/// The last element of each Vec is the top card.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Board {
    pub cols: [Vec<Card>; COLS],
    pub cells: [Option<Card>; CELLS],
    pub foundations: [Vec<Card>; 4],
}

impl Board {
    pub fn deal(seed: u64) -> Board {
        let mut deck = full_deck();
        shuffle(&mut deck, &mut SplitMix64::new(seed));
        let mut b = Board::default();
        for (i, c) in deck.into_iter().enumerate() {
            b.cols[i % COLS].push(c.up());
        }
        b
    }

    pub fn card_at(&self, loc: Loc) -> Option<Card> {
        match loc {
            Loc::Col(i) => self.cols[i].last().copied(),
            Loc::Cell(i) => self.cells[i],
            Loc::Found(i) => self.foundations[i].last().copied(),
        }
    }

    /// How many cards at the top of column `i` form a run (each on the one
    /// below it in alternating colours, one rank down).
    pub fn run_len(&self, i: usize) -> usize {
        let col = &self.cols[i];
        if col.is_empty() {
            return 0;
        }
        let mut n = 1;
        while n < col.len() && builds_on(col[col.len() - n], col[col.len() - n - 1]) {
            n += 1;
        }
        n
    }

    fn free_cells(&self) -> usize {
        self.cells.iter().filter(|c| c.is_none()).count()
    }

    fn empty_cols(&self) -> usize {
        self.cols.iter().filter(|c| c.is_empty()).count()
    }

    /// The longest run that can move at once: to an empty column, or onto a
    /// card. Every free cell doubles as a stepping stone, and every empty
    /// column (other than the destination) doubles what can be moved.
    pub fn capacity(&self, to_empty: bool) -> usize {
        let empties = self.empty_cols() - usize::from(to_empty);
        (self.free_cells() + 1) << empties
    }

    pub fn can_move(&self, m: Move) -> bool {
        let Move { from, count, to } = m;
        if count == 0 || from == to {
            return false;
        }
        // The cards being moved.
        let moving: &[Card] = match from {
            Loc::Col(i) => {
                let col = &self.cols[i];
                if count > col.len() || count > self.run_len(i) {
                    return false;
                }
                &col[col.len() - count..]
            }
            Loc::Cell(i) => match &self.cells[i] {
                Some(c) if count == 1 => std::slice::from_ref(c),
                _ => return false,
            },
            Loc::Found(i) => match self.foundations[i].last() {
                Some(c) if count == 1 => std::slice::from_ref(c),
                _ => return false,
            },
        };
        let bottom = moving[0];
        match to {
            Loc::Found(f) => count == 1 && suit_index(bottom.suit) == f && self.foundations[f].len() as u8 + 1 == bottom.rank,
            Loc::Cell(c) => count == 1 && self.cells[c].is_none(),
            Loc::Col(j) => match self.cols[j].last() {
                None => count <= self.capacity(true),
                Some(&under) => builds_on(bottom, under) && count <= self.capacity(false),
            },
        }
    }

    /// Makes a move (without the automatic moves that may follow).
    fn apply_raw(&mut self, m: Move) -> bool {
        if !self.can_move(m) {
            return false;
        }
        let cards: Vec<Card> = match m.from {
            Loc::Col(i) => {
                let n = self.cols[i].len();
                self.cols[i].drain(n - m.count..).collect()
            }
            Loc::Cell(i) => vec![self.cells[i].take().expect("checked")],
            Loc::Found(i) => vec![self.foundations[i].pop().expect("checked")],
        };
        match m.to {
            Loc::Col(j) => self.cols[j].extend(cards),
            Loc::Cell(c) => self.cells[c] = Some(cards[0]),
            Loc::Found(f) => self.foundations[f].extend(cards),
        }
        true
    }

    /// Could nothing still in play ever be built on this card? (Both cards
    /// one rank down in the other colour are already on the foundations.)
    fn safe_to_play(&self, c: Card) -> bool {
        // Only an Ace could go on a 2, and Aces never wait in the columns.
        c.rank <= 2
            || Suit::ALL
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_red() != c.suit.is_red())
            .all(|(f, _)| self.foundations[f].len() as u8 + 1 >= c.rank)
    }

    /// The next automatic move to a foundation, if any.
    pub fn next_auto(&self) -> Option<Move> {
        let froms = (0..COLS).map(Loc::Col).chain((0..CELLS).map(Loc::Cell));
        for from in froms {
            let Some(c) = self.card_at(from) else { continue };
            let to = Loc::Found(suit_index(c.suit));
            let m = Move { from, count: 1, to };
            if self.safe_to_play(c) && self.can_move(m) {
                return Some(m);
            }
        }
        None
    }

    /// Plays every safe card up; returns the moves made.
    pub fn auto_play(&mut self) -> Vec<Move> {
        let mut done = Vec::new();
        while let Some(m) = self.next_auto() {
            self.apply_raw(m);
            done.push(m);
        }
        done
    }

    /// A move and the automatic moves after it.
    pub fn play(&mut self, m: Move) -> bool {
        if !self.apply_raw(m) {
            return false;
        }
        self.auto_play();
        true
    }

    pub fn is_won(&self) -> bool {
        self.foundations.iter().all(|f| f.len() == 13)
    }

    /// Everything left is in order (each column a single run, the cells
    /// holding anything): nothing stands in the way any more.
    pub fn can_auto_complete(&self) -> bool {
        !self.is_won() && (0..COLS).all(|i| self.cols[i].windows(2).all(|w| w[1].rank < w[0].rank))
    }

    /// Any card that can go to its foundation now.
    pub fn next_foundation_move(&self) -> Option<Move> {
        let froms = (0..COLS).map(Loc::Col).chain((0..CELLS).map(Loc::Cell));
        for from in froms {
            if let Some(c) = self.card_at(from) {
                let m = Move { from, count: 1, to: Loc::Found(suit_index(c.suit)) };
                if self.can_move(m) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Where a click on `from` (moving `count` cards) should send them: a
    /// foundation, then a card to build on, then an empty column, then a
    /// free cell.
    pub fn best_target(&self, from: Loc, count: usize) -> Option<Loc> {
        let found = (0..4).map(Loc::Found);
        let onto = (0..COLS).filter(|&j| !self.cols[j].is_empty()).map(Loc::Col);
        let empty = (0..COLS).filter(|&j| self.cols[j].is_empty()).map(Loc::Col);
        let cells = (0..CELLS).map(Loc::Cell);
        found.chain(onto).chain(empty).chain(cells).find(|&to| {
            // Moving a whole column into an empty one achieves nothing.
            let pointless = matches!((from, to), (Loc::Col(i), Loc::Col(j)) if self.cols[j].is_empty() && self.cols[i].len() == count);
            !pointless && self.can_move(Move { from, count, to })
        })
    }

    /// Every legal move (for the solver and the simple player).
    pub fn moves(&self) -> Vec<Move> {
        let mut out = Vec::new();
        let first_free = (0..CELLS).find(|&c| self.cells[c].is_none());
        for i in 0..COLS {
            let run = self.run_len(i);
            if run == 0 {
                continue;
            }
            let c = *self.cols[i].last().expect("non-empty");
            out.push(Move { from: Loc::Col(i), count: 1, to: Loc::Found(suit_index(c.suit)) });
            for j in 0..COLS {
                if j == i {
                    continue;
                }
                match self.cols[j].last() {
                    Some(&under) => {
                        // The one part of the run that fits, if any.
                        for n in 1..=run {
                            if builds_on(self.cols[i][self.cols[i].len() - n], under) {
                                out.push(Move { from: Loc::Col(i), count: n, to: Loc::Col(j) });
                            }
                        }
                    }
                    None => {
                        let n = run.min(self.capacity(true));
                        if n < self.cols[i].len() {
                            out.push(Move { from: Loc::Col(i), count: n, to: Loc::Col(j) });
                        }
                    }
                }
            }
            if let Some(f) = first_free {
                out.push(Move { from: Loc::Col(i), count: 1, to: Loc::Cell(f) });
            }
        }
        for c in 0..CELLS {
            let Some(card) = self.cells[c] else { continue };
            out.push(Move { from: Loc::Cell(c), count: 1, to: Loc::Found(suit_index(card.suit)) });
            let mut tried_empty = false;
            for j in 0..COLS {
                if self.cols[j].is_empty() {
                    if tried_empty {
                        continue;
                    }
                    tried_empty = true;
                }
                out.push(Move { from: Loc::Cell(c), count: 1, to: Loc::Col(j) });
            }
        }
        out.retain(|&m| self.can_move(m));
        out
    }

    pub fn on_foundations(&self) -> usize {
        self.foundations.iter().map(Vec::len).sum()
    }
}

/// Points for play, before the time penalty and win bonus.
pub const TO_FOUNDATION: i32 = 10;

#[derive(Clone)]
struct Snapshot {
    board: Board,
    score: i32,
    /// The move made from this position.
    m: Move,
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
        let mut board = Board::deal(seed);
        board.auto_play();
        Game { board, seed, moves: 0, score: 0, history: Vec::new() }
    }

    /// Plays a move (and the automatic moves after it).
    pub fn try_move(&mut self, m: Move) -> bool {
        let snap = Snapshot { board: self.board.clone(), score: self.score, m };
        let before = self.board.on_foundations();
        if !self.board.play(m) {
            return false;
        }
        self.history.push(snap);
        self.moves += 1;
        self.score += TO_FOUNDATION * (self.board.on_foundations() as i32 - before as i32);
        self.score = self.score.max(0);
        true
    }

    /// Sends a card or run wherever suits it best.
    pub fn auto_move(&mut self, from: Loc, count: usize) -> bool {
        match self.board.best_target(from, count) {
            Some(to) => self.try_move(Move { from, count, to }),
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

    /// The moves along the current line of play (undone ones are not on it).
    pub fn steps(&self) -> Vec<Move> {
        self.history.iter().map(|s| s.m).collect()
    }

    /// The game reached by playing `moves_made` from deal `seed`, or None if
    /// any of them isn't legal there. `moves` is the move counter to show.
    pub fn replay(seed: u64, moves_made: &[Move], moves: u32) -> Option<Game> {
        let mut g = Game::new(seed);
        for &m in moves_made {
            if !g.try_move(m) {
                return None;
            }
        }
        g.moves = moves.max(g.moves);
        Some(g)
    }
}

// ---------------------------------------------------------------------------
// Solver: best-first search, guided by how much stands between the cards
// and the foundations, with the positions seen kept (as 128-bit hashes of a
// canonical form: free cells and columns in any order are the same
// position).

fn key(b: &Board) -> u128 {
    let code = |c: &Card| suit_index(c.suit) as u8 * 16 + c.rank;
    let mut cells: Vec<u8> = b.cells.iter().map(|c| c.as_ref().map_or(0, code)).collect();
    cells.sort_unstable();
    let mut cols: Vec<Vec<u8>> = b.cols.iter().map(|c| c.iter().map(code).collect()).collect();
    cols.sort_unstable();
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    let mut feed = |x: u8| {
        h1 = (h1 ^ x as u64).wrapping_mul(0x0100_0000_01b3);
        h2 = (h2 ^ x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(7);
    };
    for f in &b.foundations {
        feed(f.len() as u8);
    }
    for c in cells {
        feed(c);
    }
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
    let mut h = (52 - b.on_foundations() as u32) * 6;
    for col in &b.cols {
        // Cards sitting above a lower card of their column must move first.
        let mut low = 14;
        for c in col {
            if c.rank > low {
                h += 3;
            }
            low = low.min(c.rank);
        }
    }
    h += (CELLS - b.free_cells()) as u32 * 2;
    h.saturating_sub(b.empty_cols() as u32 * 3)
}

#[derive(Clone, Debug)]
pub struct Report {
    pub verdict: Verdict,
    #[cfg_attr(not(test), allow(dead_code))]
    pub nodes: u64,
    pub solution: Vec<Move>,
}

pub fn solve(board: &Board, budget: u64, cancel: Option<&AtomicBool>) -> Report {
    let mut start = board.clone();
    start.auto_play();
    if start.is_won() {
        return Report { verdict: Verdict::Winnable, nodes: 0, solution: Vec::new() };
    }
    // Every position found, with how it was reached.
    let mut nodes: Vec<(Board, u32, Option<Move>)> = vec![(start.clone(), u32::MAX, None)];
    let mut seen: HashSet<u128> = HashSet::new();
    seen.insert(key(&start));
    let mut open = BinaryHeap::new();
    open.push(Reverse((heuristic(&start), 0u32)));
    let mut expanded = 0u64;
    while let Some(Reverse((_, idx))) = open.pop() {
        expanded += 1;
        if expanded > budget || (expanded.is_multiple_of(2048) && cancel.is_some_and(|c| c.load(Ordering::Relaxed))) {
            return Report { verdict: Verdict::Unknown, nodes: expanded, solution: Vec::new() };
        }
        let board = nodes[idx as usize].0.clone();
        for m in board.moves() {
            let mut next = board.clone();
            next.play(m);
            if !seen.insert(key(&next)) {
                continue;
            }
            let won = next.is_won();
            let h = heuristic(&next);
            nodes.push((next, idx, Some(m)));
            let child = (nodes.len() - 1) as u32;
            if won {
                let mut solution = Vec::new();
                let mut at = child;
                while let Some(m) = nodes[at as usize].2 {
                    solution.push(m);
                    at = nodes[at as usize].1;
                }
                solution.reverse();
                return Report { verdict: Verdict::Winnable, nodes: expanded, solution };
            }
            open.push(Reverse((h, child)));
        }
    }
    Report { verdict: Verdict::Unwinnable, nodes: expanded, solution: Vec::new() }
}

/// Plays `moves` from `board`; None if one is illegal.
#[cfg_attr(not(test), allow(dead_code))]
pub fn replay(board: &Board, moves: &[Move]) -> Option<Board> {
    let mut b = board.clone();
    b.auto_play();
    for &m in moves {
        if !b.play(m) {
            return None;
        }
    }
    Some(b)
}

/// Solver positions per question.
pub const BUDGET: u64 = 200_000;

/// A hint: the first move of a winning line (or a sensible guess).
pub fn hint(board: &Board, cancel: Option<&AtomicBool>) -> (Verdict, Option<Move>) {
    let r = solve(board, BUDGET, cancel);
    match r.verdict {
        Verdict::Winnable => (Verdict::Winnable, r.solution.first().copied()),
        v => (v, best_guess(board)),
    }
}

/// When no win is in sight: the move that leaves the best-looking position.
pub fn best_guess(board: &Board) -> Option<Move> {
    board.moves().into_iter().min_by_key(|&m| {
        let mut b = board.clone();
        b.play(m);
        heuristic(&b)
    })
}

pub fn fate(line: &[Board], dealt_winnable: bool, cancel: Option<&AtomicBool>) -> Fate {
    fate_with(line.len(), dealt_winnable, |i| solve(&line[i], BUDGET, cancel).verdict)
}

// ---------------------------------------------------------------------------
// Grading. A casual player picking good-looking moves one at a time gets
// almost nowhere in FreeCell (it rewards thinking ahead), so the level is
// set by how much thinking ahead a deal takes: how many positions the
// solver examines before it finds a win.

/// Solver effort cut-offs (Easy at or below, Medium at or below), set from
/// the measured distribution for a roughly 30/35/35 split (see
/// `freecell_stats`).
#[cfg_attr(not(test), allow(dead_code))]
pub const EASY_NODES: u64 = 200;
#[cfg_attr(not(test), allow(dead_code))]
pub const MEDIUM_NODES: u64 = 680;

#[cfg_attr(not(test), allow(dead_code))]
pub fn level_for(nodes: u64) -> Difficulty {
    if nodes <= EASY_NODES {
        Difficulty::Easy
    } else if nodes <= MEDIUM_NODES {
        Difficulty::Medium
    } else {
        Difficulty::Hard
    }
}

/// None unless the deal is proven winnable.
#[cfg_attr(not(test), allow(dead_code))]
pub fn grade(seed: u64) -> Option<Difficulty> {
    let r = solve(&Board::deal(seed), BUDGET, None);
    (r.verdict == Verdict::Winnable).then(|| level_for(r.nodes))
}

// ---------------------------------------------------------------------------
// The graded deal bank (data/freecell.txt): `<easy|medium|hard> <deal>`.
// FreeCell deals that cannot be won are rare enough that there is no
// surprise-trash-can pool.

const BANK_TEXT: &str = include_str!("../data/freecell.txt");

fn bank() -> &'static [Vec<u64>; 3] {
    static BANK: std::sync::OnceLock<[Vec<u64>; 3]> = std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        let mut levels: [Vec<u64>; 3] = Default::default();
        for line in BANK_TEXT.lines() {
            let mut parts = line.split_whitespace();
            let (Some(kind), Some(Ok(seed))) = (parts.next(), parts.next().map(str::parse::<u64>)) else { continue };
            match kind {
                "easy" => levels[0].push(seed),
                "medium" => levels[1].push(seed),
                "hard" => levels[2].push(seed),
                _ => {}
            }
        }
        levels
    })
}

fn banked(level: Difficulty) -> &'static [u64] {
    match level {
        Difficulty::Easy => &bank()[0],
        Difficulty::Medium => &bank()[1],
        Difficulty::Hard => &bank()[2],
        Difficulty::Classic => &[],
    }
}

/// A deal number for the level, and the level it really is.
pub fn deal_for(level: Difficulty, rng: &mut SplitMix64, avoid: u64) -> (u64, Difficulty) {
    match crate::deal_bank::pick_from(banked(level), rng, avoid) {
        Some(seed) => (seed, level),
        None => (1 + rng.below(999_999_999), Difficulty::Classic),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Suit::*;

    fn c(rank: u8, suit: Suit) -> Card {
        Card::new(rank, suit).up()
    }

    #[test]
    fn deal_is_eight_columns_all_face_up() {
        let b = Board::deal(1);
        let lens: Vec<usize> = b.cols.iter().map(Vec::len).collect();
        assert_eq!(lens, vec![7, 7, 7, 7, 6, 6, 6, 6]);
        assert!(b.cols.iter().flatten().all(|c| c.face_up));
        assert_eq!(Board::deal(1), Board::deal(1));
        assert_eq!(format!("{:?}", b.cols[0][0]), PINNED);
    }
    const PINNED: &str = "Card { rank: 7, suit: Diamonds, face_up: true, copy: 0 }";

    #[test]
    fn building_and_supermoves() {
        let mut b = Board::default();
        b.cols[0] = vec![c(9, Spades), c(8, Hearts), c(7, Clubs), c(6, Diamonds)];
        b.cols[1] = vec![c(10, Hearts)];
        assert_eq!(b.run_len(0), 4);
        // Four cards onto the 10: 4 free cells and 6 empty columns is plenty.
        assert!(b.can_move(Move { from: Loc::Col(0), count: 4, to: Loc::Col(1) }));
        // With every cell full and no empty column, only one card moves.
        b.cells = [Some(c(1, Hearts)), Some(c(2, Hearts)), Some(c(3, Hearts)), Some(c(4, Hearts))];
        for j in 2..COLS {
            b.cols[j] = vec![c(13, Clubs)];
        }
        assert_eq!(b.capacity(false), 1);
        assert!(!b.can_move(Move { from: Loc::Col(0), count: 4, to: Loc::Col(1) }));
        assert!(!b.can_move(Move { from: Loc::Col(0), count: 1, to: Loc::Col(1) }), "6 of diamonds on the 10 of hearts: no");
        // Wrong colour or rank never builds.
        assert!(!builds_on(c(9, Hearts), c(10, Diamonds)));
        assert!(builds_on(c(9, Clubs), c(10, Diamonds)));
    }

    #[test]
    fn safe_cards_go_up_by_themselves() {
        let mut b = Board::default();
        b.cols[0] = vec![c(2, Hearts), c(1, Hearts)];
        b.cols[1] = vec![c(3, Hearts)];
        b.auto_play();
        // Ace and 2 are always safe; the 3 needs both black 2s up first.
        assert_eq!(b.foundations[suit_index(Hearts)].len(), 2);
        assert_eq!(b.cols[1].len(), 1);
    }

    #[test]
    fn click_targets_prefer_foundation_then_building() {
        let mut b = Board::default();
        b.cols[0] = vec![c(5, Clubs)];
        b.cols[1] = vec![c(6, Hearts)];
        assert_eq!(b.best_target(Loc::Col(0), 1), Some(Loc::Col(1)));
        b.cols[1] = vec![c(6, Clubs)];
        assert_eq!(b.best_target(Loc::Col(0), 1), Some(Loc::Cell(0)), "a lone card is not moved to an empty column");
    }

    #[test]
    fn solves_and_replays_random_deals() {
        for seed in 1..=12 {
            let b = Board::deal(seed);
            let r = solve(&b, BUDGET, None);
            assert_eq!(r.verdict, Verdict::Winnable, "deal {seed} after {} nodes", r.nodes);
            assert!(replay(&b, &r.solution).expect("legal").is_won(), "deal {seed}");
        }
    }

    #[test]
    fn proves_a_dead_end() {
        // Every cell full, no empty column, the aces under kings, and no top
        // card that builds on another: nothing can move.
        let mut b = Board::default();
        b.cols[0] = vec![c(1, Clubs), c(13, Clubs)];
        b.cols[1] = vec![c(1, Diamonds), c(13, Spades)];
        b.cols[2] = vec![c(1, Hearts), c(13, Diamonds)];
        b.cols[3] = vec![c(1, Spades), c(13, Hearts)];
        for (i, s) in Suit::ALL.iter().enumerate() {
            b.cols[4 + i] = vec![c(10, *s)];
            b.cells[i] = Some(c(5, *s));
        }
        assert!(b.moves().is_empty());
        assert_eq!(solve(&b, 1000, None).verdict, Verdict::Unwinnable);
        assert_eq!(best_guess(&b), None);
        // Free one cell and the ace of clubs' king can step aside: then the
        // ace goes up, and the position is no longer frozen.
        b.cells[0] = None;
        assert!(!b.moves().is_empty());
    }

    #[test]
    fn game_counts_moves_and_undoes() {
        let mut g = Game::new(3);
        let m = g.board.moves()[0];
        assert!(g.try_move(m));
        assert!(g.undo());
        assert_eq!(g.moves, 2);
        assert_eq!(g.line().len(), 1);
    }

    /// `N=300 cargo test --release freecell_stats -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn freecell_stats() {
        let n: u64 = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
        let t = std::time::Instant::now();
        let (mut unknown, mut max_nodes) = (0, 0);
        let mut nodes = Vec::new();
        for seed in 1..=n {
            let r = solve(&Board::deal(seed), BUDGET, None);
            max_nodes = max_nodes.max(r.nodes);
            match r.verdict {
                Verdict::Winnable => nodes.push(r.nodes),
                Verdict::Unknown => unknown += 1,
                Verdict::Unwinnable => println!("deal {seed} unwinnable"),
            }
        }
        nodes.sort_unstable();
        let pct = |p: usize| nodes[(nodes.len() - 1) * p / 100];
        let count = |d| nodes.iter().filter(|&&e| level_for(e) == d).count();
        println!("{n} deals in {:?}: {} winnable, {unknown} unknown, max nodes {max_nodes}", t.elapsed(), nodes.len());
        println!("node percentiles 10/20/30/35/50/65/70/90: {} {} {} {} {} {} {} {}", pct(10), pct(20), pct(30), pct(35), pct(50), pct(65), pct(70), pct(90));
        println!("levels: Easy {} Medium {} Hard {}", count(Difficulty::Easy), count(Difficulty::Medium), count(Difficulty::Hard));
    }

    /// `cargo test --release generate_freecell_bank -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn generate_freecell_bank() {
        use std::sync::Mutex;
        use std::sync::atomic::AtomicU64;
        const PER_LEVEL: usize = 400;
        let found: Mutex<[Vec<u64>; 3]> = Mutex::new(Default::default());
        let next = AtomicU64::new(0);
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| loop {
                    if found.lock().unwrap().iter().all(|v| v.len() >= PER_LEVEL) {
                        return;
                    }
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let seed = 1 + SplitMix64::new(0xFC_0000 + n).below(999_999_999);
                    if let Some(level) = grade(seed) {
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
        let mut lines = vec!["# FreeCell deals: <easy|medium|hard> <deal number>".to_string()];
        for (name, mut seeds) in ["easy", "medium", "hard"].into_iter().zip(levels) {
            seeds.sort_unstable();
            lines.extend(seeds.iter().map(|s| format!("{name} {s}")));
        }
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/data/freecell.txt");
        std::fs::write(out, lines.join("\n") + "\n").unwrap();
        println!("graded {} deals; wrote {out}", next.load(Ordering::Relaxed));
    }

    #[test]
    fn bank_is_graded() {
        for (n, level) in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard].into_iter().enumerate() {
            let deals = banked(level);
            assert!(deals.len() >= 100, "{level:?}: only {}", deals.len());
            for &seed in deals.iter().skip(n).step_by(131) {
                assert_eq!(grade(seed), Some(level), "deal {seed}");
            }
        }
    }
}
