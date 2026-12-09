//! Klondike solver.
//!
//! Solves with perfect information ("thoughtful solitaire"): it knows where
//! every face-down card is. A deal is *winnable* if some sequence of legal
//! moves wins it, which is what this answers.
//!
//! Search is depth-first with a transposition table, heuristic move
//! ordering, and these reductions:
//!
//! * The stock and waste form one "talon" list with a position marker. A
//!   single solver move can play any card that some number of draws would
//!   bring to the top of the waste (draw-3 groupings are respected), so
//!   drawing is never searched one card at a time.
//! * Cards go to a foundation automatically, without branching, when no card
//!   could ever need to be stacked on them (both opposite-colour foundations
//!   are high enough).
//! * Pointless moves are skipped: a king already at the bottom of a column
//!   moving to an empty one, a run split that neither frees a card for a
//!   foundation nor makes room for a card that could actually go there, a
//!   foundation card pulled down with nothing to place on it.
//!
//! Results are three-valued: a search that runs out of budget says Unknown
//! rather than guessing.

use std::collections::HashSet;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::cards::{Card, SplitMix64, Suit};
use crate::game::{Board, DrawMode, PileId};

const MAX_COL: usize = 20;
const MAX_TALON: usize = 24;

/// Card encoding: suit index in the high nibble, rank (1..=13) in the low.
type C = u8;

fn suit_index(s: Suit) -> u8 {
    match s {
        Suit::Clubs => 0,
        Suit::Diamonds => 1,
        Suit::Hearts => 2,
        Suit::Spades => 3,
    }
}

fn enc(c: Card) -> C {
    (suit_index(c.suit) << 4) | c.rank
}

fn rank(c: C) -> u8 {
    c & 15
}

fn suit(c: C) -> usize {
    (c >> 4) as usize
}

fn red(c: C) -> bool {
    matches!(suit(c), 1 | 2)
}

fn make(suit: usize, rank: u8) -> C {
    ((suit as u8) << 4) | rank
}

/// The two suits of the other colour.
fn opposite_suits(c: C) -> [usize; 2] {
    if red(c) { [0, 3] } else { [1, 2] }
}

fn bit(c: C) -> u64 {
    1u64 << c
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SMove {
    /// Play talon card at index `at` (drawing as needed) to its foundation.
    TalonToFound { at: u8, card: C },
    TalonToTab { at: u8, card: C, col: u8 },
    TabToFound { col: u8 },
    TabToTab { from: u8, count: u8, to: u8 },
    FoundToTab { suit: u8, col: u8 },
}

#[derive(Clone, Copy)]
struct State {
    cols: [[C; MAX_COL]; 7],
    len: [u8; 7],
    /// Cards `0..down[i]` of column i are face down.
    down: [u8; 7],
    /// Highest rank on each suit's foundation (0 = empty).
    found: [u8; 4],
    /// Waste bottom..top followed by stock top..bottom: the order cards come
    /// off the stock. `talon[..pos]` is the waste.
    talon: [C; MAX_TALON],
    tlen: u8,
    pos: u8,
}

impl State {
    fn from_board(b: &Board) -> State {
        let mut s = State {
            cols: [[0; MAX_COL]; 7],
            len: [0; 7],
            down: [0; 7],
            found: [0; 4],
            talon: [0; MAX_TALON],
            tlen: 0,
            pos: b.waste.len() as u8,
        };
        for (i, col) in b.tableau.iter().enumerate() {
            for (j, c) in col.iter().enumerate() {
                s.cols[i][j] = enc(*c);
            }
            s.len[i] = col.len() as u8;
            s.down[i] = col.iter().take_while(|c| !c.face_up).count() as u8;
        }
        for f in &b.foundations {
            if let Some(top) = f.last() {
                s.found[suit_index(top.suit) as usize] = top.rank;
            }
        }
        for c in b.waste.iter().chain(b.stock.iter().rev()) {
            s.talon[s.tlen as usize] = enc(*c);
            s.tlen += 1;
        }
        s
    }

    fn col(&self, i: usize) -> &[C] {
        &self.cols[i][..self.len[i] as usize]
    }

    fn top(&self, i: usize) -> Option<C> {
        self.col(i).last().copied()
    }

    fn won(&self) -> bool {
        self.found.iter().all(|&r| r == 13)
    }

    fn can_found(&self, c: C) -> bool {
        self.found[suit(c)] + 1 == rank(c)
    }

    fn can_stack(c: C, onto: Option<C>) -> bool {
        match onto {
            None => rank(c) == 13,
            Some(t) => red(c) != red(t) && rank(c) + 1 == rank(t),
        }
    }

    /// Nothing could ever need to be placed on `c`, so sending it up loses
    /// nothing.
    fn safe_to_found(&self, c: C) -> bool {
        let r = rank(c);
        r <= 2 || opposite_suits(c).iter().all(|&s| self.found[s] + 1 >= r)
    }

    fn push(&mut self, col: usize, c: C) {
        let n = self.len[col] as usize;
        self.cols[col][n] = c;
        self.len[col] += 1;
    }

    fn pop(&mut self, col: usize) -> C {
        self.len[col] -= 1;
        self.cols[col][self.len[col] as usize]
    }

    /// Turn the top card face up if it is face down.
    fn reveal(&mut self, col: usize) {
        if self.len[col] > 0 && self.down[col] == self.len[col] {
            self.down[col] -= 1;
        }
    }

    fn take_talon(&mut self, at: usize) -> C {
        let c = self.talon[at];
        self.talon.copy_within(at + 1..self.tlen as usize, at);
        self.tlen -= 1;
        self.pos = at as u8;
        c
    }

    /// Bitmask over talon indexes whose card can be brought to the top of
    /// the waste by drawing (with unlimited redeals).
    fn reachable(&self, three: bool) -> u32 {
        let n = self.tlen as u32;
        if n == 0 {
            return 0;
        }
        if !three {
            return (1u32 << n) - 1;
        }
        let mut mask = 0u32;
        let mut mark = |q: u32| {
            if q > 0 {
                mask |= 1 << (q - 1);
            }
        };
        let p = self.pos as u32;
        mark(p);
        let mut q = p;
        while q < n {
            q = (q + 3).min(n);
            mark(q);
        }
        let mut q = 0;
        while q < n {
            q = (q + 3).min(n);
            mark(q);
        }
        mask
    }

    fn apply(&mut self, m: SMove) {
        match m {
            SMove::TalonToFound { at, .. } => {
                let c = self.take_talon(at as usize);
                self.found[suit(c)] += 1;
            }
            SMove::TalonToTab { at, col, .. } => {
                let c = self.take_talon(at as usize);
                self.push(col as usize, c);
            }
            SMove::TabToFound { col } => {
                let c = self.pop(col as usize);
                self.found[suit(c)] += 1;
                self.reveal(col as usize);
            }
            SMove::TabToTab { from, count, to } => {
                let (from, to, count) = (from as usize, to as usize, count as usize);
                let start = self.len[from] as usize - count;
                let run = self.cols[from];
                for &c in &run[start..start + count] {
                    self.push(to, c);
                }
                self.len[from] -= count as u8;
                self.reveal(from);
            }
            SMove::FoundToTab { suit, col } => {
                let s = suit as usize;
                let c = make(s, self.found[s]);
                self.found[s] -= 1;
                self.push(col as usize, c);
            }
        }
    }

    /// Plays every safe foundation move, recording them. Board cards always
    /// go before stock cards: the order is replayed as hints, and digging in
    /// the stock while a card on the board could go up reads as a bad hint.
    fn auto_moves(&mut self, three: bool, path: &mut Vec<SMove>) {
        loop {
            let mut moved = true;
            while moved {
                moved = false;
                for col in 0..7 {
                    if let Some(c) = self.top(col)
                        && self.can_found(c) && self.safe_to_found(c) {
                        self.apply(SMove::TabToFound { col: col as u8 });
                        path.push(SMove::TabToFound { col: col as u8 });
                        moved = true;
                    }
                }
            }
            // In draw-one every talon card stays reachable, so removing one
            // never costs anything. In draw-three it shifts the groupings.
            if three {
                return;
            }
            let Some(at) = (0..self.tlen as usize).find(|&at| {
                let c = self.talon[at];
                self.can_found(c) && self.safe_to_found(c)
            }) else {
                return;
            };
            let m = SMove::TalonToFound { at: at as u8, card: self.talon[at] };
            self.apply(m);
            path.push(m);
        }
    }

    /// Everything is face up and the talon is empty: the game finishes by
    /// repeatedly sending up the lowest card, which is always on top.
    fn trivially_won(&self) -> bool {
        self.tlen == 0 && self.down.iter().all(|&d| d == 0)
    }

    fn finish(&mut self, path: &mut Vec<SMove>) {
        while !self.won() {
            let col = (0..7)
                .filter(|&i| self.top(i).is_some_and(|c| self.can_found(c)))
                .min_by_key(|&i| rank(self.top(i).unwrap()))
                .expect("an all-face-up board always has a foundation move");
            self.apply(SMove::TabToFound { col: col as u8 });
            path.push(SMove::TabToFound { col: col as u8 });
        }
    }

    /// Cards a move could bring onto a newly exposed card: face-up tableau
    /// cards and reachable talon cards.
    fn available(&self, reach: u32) -> u64 {
        let mut m = 0;
        for i in 0..7 {
            for &c in &self.col(i)[self.down[i] as usize..] {
                m |= bit(c);
            }
        }
        for at in 0..self.tlen as usize {
            if reach & (1 << at) != 0 {
                m |= bit(self.talon[at]);
            }
        }
        m
    }

    /// Reachable talon cards plus the first face-up card of each column.
    fn movable(&self, reach: u32) -> u64 {
        let mut m = 0;
        for i in 0..7 {
            if self.down[i] < self.len[i] {
                m |= bit(self.cols[i][self.down[i] as usize]);
            }
        }
        for at in 0..self.tlen as usize {
            if reach & (1 << at) != 0 {
                m |= bit(self.talon[at]);
            }
        }
        m
    }

    /// Is one of the cards that could be stacked on `c` in `cards`?
    fn could_host(&self, c: C, cards: u64) -> bool {
        rank(c) > 1 && opposite_suits(c).iter().any(|&s| cards & bit(make(s, rank(c) - 1)) != 0)
    }

    /// Could something useful happen to `e` once it is uncovered?
    fn worth_exposing(&self, e: C, cards: u64) -> bool {
        self.can_found(e) || self.could_host(e, cards)
    }

    /// `tight` enables the stronger pruning rules (see `Search::tight`).
    fn moves(&self, three: bool, tight: bool) -> Vec<SMove> {
        let mut out: Vec<(i32, SMove)> = Vec::with_capacity(32);
        let reach = self.reachable(three);
        let available = self.available(reach);
        // Cards that can move as a unit right now: reachable talon cards and
        // the bottom card of each face-up run.
        let movable = if tight { self.movable(reach) } else { available };
        let first_empty = (0..7).find(|&i| self.len[i] == 0);
        // Only a king can use an empty column. Emptying one while no king
        // is ready to move in can always wait until one is, losing nothing,
        // so it is not searched now.
        let king_waiting = (0..7).any(|i| {
            let d = self.down[i] as usize;
            d > 0 && (d as u8) < self.len[i] && rank(self.cols[i][d]) == 13
        }) || (0..self.tlen as usize).any(|at| reach & (1 << at) != 0 && rank(self.talon[at]) == 13);

        for col in 0..7 {
            if let Some(c) = self.top(col)
                && self.can_found(c) {
                out.push((100, SMove::TabToFound { col: col as u8 }));
            }
        }
        for at in 0..self.tlen as usize {
            if reach & (1 << at) == 0 {
                continue;
            }
            let c = self.talon[at];
            if self.can_found(c) {
                out.push((95, SMove::TalonToFound { at: at as u8, card: c }));
            }
            for to in 0..7 {
                if Self::can_stack(c, self.top(to)) && (self.len[to] > 0 || Some(to) == first_empty) {
                    let p = if self.len[to] == 0 { 45 } else { 50 };
                    out.push((p, SMove::TalonToTab { at: at as u8, card: c, col: to as u8 }));
                }
            }
        }
        for from in 0..7 {
            let (len, down) = (self.len[from] as usize, self.down[from] as usize);
            for i in down..len {
                let c = self.cols[from][i];
                let whole = i == down;
                if !whole && !self.worth_exposing(self.cols[from][i - 1], movable) {
                    continue;
                }
                if i == 0 && !king_waiting {
                    continue;
                }
                for to in 0..7 {
                    if to == from || !Self::can_stack(c, self.top(to)) {
                        continue;
                    }
                    if self.len[to] == 0 && (i == 0 || Some(to) != first_empty) {
                        continue;
                    }
                    let p = if whole && down > 0 {
                        80 + down as i32
                    } else if whole {
                        60
                    } else {
                        30
                    };
                    out.push((p, SMove::TabToTab { from: from as u8, count: (len - i) as u8, to: to as u8 }));
                }
            }
        }
        // Pull a foundation card down only if something could go on it.
        let tableau_up = available;
        for s in 0..4 {
            let r = self.found[s];
            if r < 2 || r == 13 {
                continue;
            }
            let c = make(s, r);
            if !opposite_suits(c).iter().any(|&o| tableau_up & bit(make(o, r - 1)) != 0) {
                continue;
            }
            for to in 0..7 {
                if self.len[to] > 0 && Self::can_stack(c, self.top(to)) {
                    out.push((10, SMove::FoundToTab { suit: s as u8, col: to as u8 }));
                }
            }
        }
        out.sort_by_key(|&(p, _)| -p);
        out.into_iter().map(|(_, m)| m).collect()
    }

    /// Position identity for the transposition table. Column order does not
    /// matter; in draw-one neither does the talon position, since every
    /// talon card is reachable from anywhere.
    fn key(&self, three: bool) -> u128 {
        let mut idx = [0usize, 1, 2, 3, 4, 5, 6];
        idx.sort_unstable_by(|&a, &b| self.col(a).cmp(self.col(b)).then(self.down[a].cmp(&self.down[b])));
        let mut buf = [0u8; 192];
        let mut n = 0;
        let mut put = |b: u8| {
            buf[n] = b;
            n += 1;
        };
        for i in idx {
            put(0x80 | self.down[i]);
            for &c in self.col(i) {
                put(c);
            }
        }
        for &f in &self.found {
            put(0xC0 | f);
        }
        for &c in &self.talon[..self.tlen as usize] {
            put(c);
        }
        if three {
            put(0xE0 | self.pos);
        }
        let bytes = &buf[..n];
        let mut a: u64 = 0xcbf2_9ce4_8422_2325;
        let mut b: u64 = 0x9E37_79B9_7F4A_7C15;
        for &x in bytes {
            a = (a ^ x as u64).wrapping_mul(0x0100_0000_01b3);
            b = (b.rotate_left(5) ^ x as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        }
        ((a as u128) << 64) | b as u128
    }
}

/// The table keys are already well-mixed hashes; don't hash them again.
#[derive(Default)]
struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(8) ^ b as u64;
        }
    }
    fn write_u128(&mut self, x: u128) {
        self.0 = (x as u64) ^ ((x >> 64) as u64);
    }
}

type Seen = HashSet<u128, BuildHasherDefault<KeyHasher>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Winnable,
    Unwinnable,
    /// The search budget ran out (or it was cancelled) before an answer.
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub verdict: Verdict,
    /// Positions examined; a rough measure of how hard the deal is.
    pub nodes: u64,
    /// For a winnable deal, moves that win it from the given position.
    pub solution: Vec<SMove>,
}

struct Search<'a> {
    three: bool,
    /// Stronger pruning: split a run only to uncover a card that can go up
    /// or that a card able to move right now could land on. Not proven
    /// complete, so `solve_with` can turn it off to cross-check
    /// Unwinnable verdicts.
    tight: bool,
    seen: Seen,
    nodes: u64,
    max_nodes: u64,
    cancel: Option<&'a AtomicBool>,
    path: Vec<SMove>,
    aborted: bool,
    /// Perturbs move order for restarts; None keeps the heuristic order.
    jitter: Option<SplitMix64>,
    /// How deep the recursion is, and how deep it may go (see MAX_DEPTH).
    depth: u32,
    max_depth: u32,
}

/// The deepest the search recurses. Every level is a position not seen
/// before, so only the node budget would stop it otherwise, and millions of
/// levels would overflow even the solver thread's big stack, which kills the
/// whole game rather than just the search. Winning lines are a few hundred
/// moves; past this the search gives up (Unknown).
const MAX_DEPTH: u32 = 10_000;

impl Search<'_> {
    fn dfs(&mut self, s: State) -> bool {
        if self.depth >= self.max_depth {
            self.aborted = true;
            return false;
        }
        self.depth += 1;
        let won = self.dfs_here(s);
        self.depth -= 1;
        won
    }

    fn dfs_here(&mut self, mut s: State) -> bool {
        let mark = self.path.len();
        s.auto_moves(self.three, &mut self.path);
        if s.won() {
            return true;
        }
        if s.trivially_won() {
            s.finish(&mut self.path);
            return true;
        }
        self.nodes += 1;
        if self.nodes > self.max_nodes
            || (self.nodes & 1023 == 0 && self.cancel.is_some_and(|c| c.load(Ordering::Relaxed)))
        {
            self.aborted = true;
            return false;
        }
        if !self.seen.insert(s.key(self.three)) {
            self.path.truncate(mark);
            return false;
        }
        let mut moves = s.moves(self.three, self.tight);
        if let Some(rng) = &mut self.jitter {
            // Swap some neighbours: keeps the heuristic order roughly, but
            // sends the search down different early branches.
            for i in 1..moves.len() {
                if rng.below(3) == 0 {
                    moves.swap(i - 1, i);
                }
            }
        }
        for m in moves {
            let mut t = s;
            t.apply(m);
            self.path.push(m);
            if self.dfs(t) {
                return true;
            }
            if self.aborted {
                return false;
            }
            self.path.pop();
        }
        self.path.truncate(mark);
        false
    }
}

/// Solves from the current position. `cancel` lets a caller abandon a
/// search whose position is out of date.
pub fn solve(board: &Board, mode: DrawMode, max_nodes: u64, cancel: Option<&AtomicBool>) -> Report {
    solve_with(board, mode, max_nodes, cancel, true)
}

/// `solve` with the stronger pruning rules switchable (for cross-checks).
pub fn solve_with(board: &Board, mode: DrawMode, max_nodes: u64, cancel: Option<&AtomicBool>, tight: bool) -> Report {
    // Depth-first search can sink its whole budget into one bad early
    // choice. Spend half the budget in heuristic order, then restart a few
    // times with the order perturbed. A restart that finishes its search is
    // just as conclusive as the first attempt.
    const RESTARTS: u64 = 3;
    let first = search_once(board, mode, max_nodes / 2, cancel, tight, None, MAX_DEPTH);
    if first.verdict != Verdict::Unknown {
        return first;
    }
    let mut nodes = first.nodes;
    for seed in 1..=RESTARTS {
        let r = search_once(board, mode, max_nodes / 2 / RESTARTS, cancel, tight, Some(SplitMix64::new(seed)), MAX_DEPTH);
        nodes += r.nodes;
        if r.verdict != Verdict::Unknown {
            return Report { nodes, ..r };
        }
    }
    Report { verdict: Verdict::Unknown, nodes, solution: Vec::new() }
}

fn search_once(
    board: &Board,
    mode: DrawMode,
    max_nodes: u64,
    cancel: Option<&AtomicBool>,
    tight: bool,
    jitter: Option<SplitMix64>,
    max_depth: u32,
) -> Report {
    let start = State::from_board(board);
    let three = mode == DrawMode::Three;
    // Deep searches recurse deeply; give them room regardless of caller.
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("solver".into())
            .stack_size(256 << 20)
            .spawn_scoped(scope, || {
                let mut search = Search {
                    three,
                    tight,
                    seen: Seen::default(),
                    nodes: 0,
                    max_nodes,
                    cancel,
                    path: Vec::new(),
                    aborted: false,
                    jitter,
                    depth: 0,
                    max_depth,
                };
                let won = search.dfs(start);
                let verdict = if won {
                    Verdict::Winnable
                } else if search.aborted {
                    Verdict::Unknown
                } else {
                    Verdict::Unwinnable
                };
                let solution = if won { search.path } else { Vec::new() };
                Report { verdict, nodes: search.nodes, solution }
            })
            .expect("spawn solver thread")
            .join()
            .expect("solver thread panicked")
    })
}

/// Solves for a hint. A winning line found by plain search may open with a
/// card dug out of the stock even when a move is sitting on the board; as a
/// hint that reads as "draw" and feels wrong. So if the best line starts
/// with a stock click, try the moves the player can see (in the solver's
/// own priority order) and prefer one that still wins.
pub fn solve_for_hint(board: &Board, mode: DrawMode, max_nodes: u64, cancel: Option<&AtomicBool>) -> Report {
    let full = solve(board, mode, max_nodes, cancel);
    let starts_on_board = full
        .solution
        .first()
        .and_then(|&m| next_action(board, m))
        .is_some_and(|a| a != Action::Draw);
    if full.verdict == Verdict::Unwinnable || starts_on_board {
        return full;
    }
    let start = State::from_board(board);
    let visible = start.moves(mode == DrawMode::Three, true).into_iter().filter(|m| match *m {
        SMove::TalonToFound { at, .. } | SMove::TalonToTab { at, .. } => at as usize + 1 == start.pos as usize,
        _ => true,
    });
    let mut nodes = full.nodes;
    for m in visible.take(8) {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            break;
        }
        let Ok(after) = replay(board, mode, &[m]) else { continue };
        let r = solve(&after, mode, max_nodes / 4, cancel);
        nodes += r.nodes;
        if r.verdict == Verdict::Winnable {
            let mut solution = vec![m];
            solution.extend(r.solution);
            return Report { verdict: Verdict::Winnable, nodes, solution };
        }
    }
    Report { nodes, ..full }
}

/// One real game action: a click on the stock, or a card move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Draw,
    Move { from: PileId, count: usize, to: PileId },
}

fn foundation_for(board: &Board, card: Card) -> Option<PileId> {
    PileId::FOUNDATIONS.into_iter().find(|&f| board.can_drop(card, 1, f))
}

/// The next real action that carries out solver move `m` on `board`.
/// Talon moves may take several draws first; call again after each one.
pub fn next_action(board: &Board, m: SMove) -> Option<Action> {
    match m {
        SMove::TalonToFound { card, .. } | SMove::TalonToTab { card, .. } => {
            let top = board.waste.last().copied();
            if top.map(enc) != Some(card) {
                return Some(Action::Draw);
            }
            let to = match m {
                SMove::TalonToTab { col, .. } => PileId::Tableau(col as usize),
                _ => foundation_for(board, top?)?,
            };
            Some(Action::Move { from: PileId::Waste, count: 1, to })
        }
        SMove::TabToFound { col } => {
            let from = PileId::Tableau(col as usize);
            let to = foundation_for(board, *board.pile(from).last()?)?;
            Some(Action::Move { from, count: 1, to })
        }
        SMove::TabToTab { from, count, to } => Some(Action::Move {
            from: PileId::Tableau(from as usize),
            count: count as usize,
            to: PileId::Tableau(to as usize),
        }),
        SMove::FoundToTab { suit, col } => {
            let from = PileId::FOUNDATIONS
                .into_iter()
                .find(|&f| board.pile(f).last().is_some_and(|c| suit_index(c.suit) == suit))?;
            Some(Action::Move { from, count: 1, to: PileId::Tableau(col as usize) })
        }
    }
}

/// Plays a solver line on a real board using only the game's own rules.
/// Returns the board afterwards, or why a step was not legal.
pub fn replay(board: &Board, mode: DrawMode, moves: &[SMove]) -> Result<Board, String> {
    let mut b = board.clone();
    for (n, &m) in moves.iter().enumerate() {
        let mut draws = 0;
        loop {
            match next_action(&b, m).ok_or_else(|| format!("step {n} {m:?}: no action"))? {
                Action::Draw => {
                    draws += 1;
                    if draws > 3 * (MAX_TALON + 2) {
                        return Err(format!("step {n} {m:?}: card never reached the waste"));
                    }
                    b.draw(mode);
                }
                Action::Move { from, count, to } => {
                    b.apply_move(from, count, to)
                        .ok_or_else(|| format!("step {n} {m:?}: illegal {from:?} -> {to:?}"))?;
                    break;
                }
            }
        }
    }
    Ok(b)
}

/// A winning line being followed from some position. Lets hints continue
/// along a known solution without searching again, as long as the player
/// keeps playing its moves.
pub struct Line {
    board: Board,
    mode: DrawMode,
    moves: Vec<SMove>,
    idx: usize,
}

impl Line {
    pub fn new(board: Board, mode: DrawMode, moves: Vec<SMove>) -> Self {
        Line { board, mode, moves, idx: 0 }
    }

    /// Plays the line's next real action on its own board.
    fn advance(&mut self) -> bool {
        let Some(&m) = self.moves.get(self.idx) else { return false };
        match next_action(&self.board, m) {
            Some(Action::Draw) => {
                self.board.draw(self.mode);
                true
            }
            Some(Action::Move { from, count, to }) => {
                if self.board.apply_move(from, count, to).is_none() {
                    return false;
                }
                self.idx += 1;
                true
            }
            None => false,
        }
    }

    /// Catches up to `current` if the player has been playing this line's
    /// moves. Returns false if they went their own way.
    pub fn sync(&mut self, current: &Board) -> bool {
        for _ in 0..4096 {
            if self.board == *current {
                return true;
            }
            if !self.advance() {
                return false;
            }
        }
        false
    }

    pub fn next(&self) -> Option<Action> {
        next_action(&self.board, *self.moves.get(self.idx)?)
    }
}

/// A sensible move without any search, for when the solver has no winning
/// line: send a card up, uncover a face-down card, play the waste, or draw.
pub fn heuristic_action(board: &Board) -> Option<Action> {
    if let Some((from, to)) = board.next_foundation_move() {
        return Some(Action::Move { from, count: 1, to });
    }
    let reveal = PileId::TABLEAU.into_iter().filter_map(|from| {
        let pile = board.pile(from);
        let first_up = pile.iter().position(|c| c.face_up)?;
        if first_up == 0 {
            return None;
        }
        let count = pile.len() - first_up;
        let to = board.best_target(from, count)?;
        Some(Action::Move { from, count, to })
    });
    if let Some(a) = reveal.max_by_key(|a| match a {
        Action::Move { from, count, .. } => board.pile(*from).len() - count,
        Action::Draw => 0,
    }) {
        return Some(a);
    }
    if let Some(to) = board.best_target(PileId::Waste, 1) {
        return Some(Action::Move { from: PileId::Waste, count: 1, to });
    }
    if !board.stock.is_empty() || board.waste.len() > 1 {
        return Some(Action::Draw);
    }
    None
}

/// What became of a game, judged after the fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Could still be won from where the player stopped.
    StillWinnable,
    /// Was winnable, until action number `after` (1-based along the line of
    /// play) made it unwinnable. `exact` is false if the solver could not
    /// settle some positions, making `after` a latest bound.
    BecameUnwinnable { after: usize, exact: bool },
    /// The deal could never have been won.
    NeverWinnable,
    /// The solver could not tell in time.
    Unknown,
}

/// Judges a game from its line of play (see `Game::line`). Winnability can
/// only be lost, never regained, along one line of play, so a binary search
/// finds the fatal move with a handful of solves. `dealt_winnable` skips
/// proving the deal when it is already known (banked deals).
pub fn fate(line: &[Board], mode: DrawMode, dealt_winnable: bool, budget: u64, cancel: Option<&AtomicBool>) -> Fate {
    fate_with(line.len(), dealt_winnable, |i| solve(&line[i], mode, budget, cancel).verdict)
}

/// The search behind `fate`, for any game: `verdict_at(i)` solves position
/// `i` of a line of play `len` positions long (0 is the deal).
pub fn fate_with(len: usize, dealt_winnable: bool, mut verdict_at: impl FnMut(usize) -> Verdict) -> Fate {
    if len == 0 {
        return Fate::Unknown;
    }
    match verdict_at(len - 1) {
        Verdict::Winnable => return Fate::StillWinnable,
        Verdict::Unknown => return Fate::Unknown,
        Verdict::Unwinnable => {}
    }
    if len == 1 {
        return Fate::NeverWinnable;
    }
    if !dealt_winnable {
        match verdict_at(0) {
            Verdict::Winnable => {}
            Verdict::Unwinnable => return Fate::NeverWinnable,
            Verdict::Unknown => return Fate::Unknown,
        }
    }
    // Position lo is winnable and position hi is not.
    let (mut lo, mut hi, mut exact) = (0, len - 1, true);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        match verdict_at(mid) {
            Verdict::Winnable => lo = mid,
            Verdict::Unwinnable => hi = mid,
            Verdict::Unknown => {
                // Treat it as still winnable: the answer can then only be
                // late, never early, so "by move N at the latest" holds.
                exact = false;
                lo = mid;
            }
        }
    }
    Fate::BecameUnwinnable { after: hi, exact }
}

/// "1st", "2nd", "23rd", ...
pub fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit::*;

    fn up(rank: u8, suit: Suit) -> Card {
        Card::new(rank, suit).up()
    }

    #[test]
    fn solves_an_all_face_up_board() {
        let mut b = Board::default();
        for (i, s) in Suit::ALL.iter().enumerate() {
            b.tableau[i] = (1..=13).rev().map(|r| up(r, *s)).collect();
        }
        let r = solve(&b, DrawMode::One, 10_000, None);
        assert_eq!(r.verdict, Verdict::Winnable);
        assert!(replay(&b, DrawMode::One, &r.solution).unwrap().is_won());
    }

    /// Two columns each hide the ace the other column's 2 needs, and every
    /// other column is empty, so only kings could move there.
    fn deadlock() -> Board {
        let mut b = Board::default();
        b.foundations[0] = (1..=13).map(|r| up(r, Hearts)).collect();
        b.foundations[1] = (1..=13).map(|r| up(r, Spades)).collect();
        b.tableau[0] = (3..=13).rev().map(|r| Card::new(r, Diamonds)).collect();
        b.tableau[0].push(Card::new(1, Clubs));
        b.tableau[0].push(up(2, Diamonds));
        b.tableau[1] = (3..=13).rev().map(|r| Card::new(r, Clubs)).collect();
        b.tableau[1].push(Card::new(1, Diamonds));
        b.tableau[1].push(up(2, Clubs));
        b
    }

    #[test]
    fn proves_a_deadlock_unwinnable() {
        let r = solve(&deadlock(), DrawMode::One, 100_000, None);
        assert_eq!(r.verdict, Verdict::Unwinnable);
    }

    #[test]
    fn a_waste_card_can_break_the_deadlock() {
        // Same deadlock, but with the ace of clubs in the stock instead:
        // it goes up, the 2 of clubs follows, and that frees the other ace.
        let mut b = deadlock();
        let ace = b.tableau[0].remove(11);
        assert_eq!((ace.rank, ace.suit), (1, Clubs));
        b.stock.push(ace);
        let r = solve(&b, DrawMode::Three, 100_000, None);
        assert_eq!(r.verdict, Verdict::Winnable);
        assert!(replay(&b, DrawMode::Three, &r.solution).unwrap().is_won());
    }

    #[test]
    fn tiny_budget_reports_unknown_not_unwinnable() {
        let b = Board::deal(5);
        let r = solve(&b, DrawMode::Three, 3, None);
        assert_eq!(r.verdict, Verdict::Unknown);
    }

    #[test]
    fn too_deep_a_search_gives_up_as_unknown() {
        // Find a deal this budget wins, then cap the depth below what it
        // needs: the answer must be Unknown, never Unwinnable.
        let (b, mode) = (1..=12)
            .flat_map(|seed| [DrawMode::One, DrawMode::Three].map(|m| (Board::deal(seed), m)))
            .find(|(b, m)| search_once(b, *m, 200_000, None, true, None, MAX_DEPTH).verdict == Verdict::Winnable)
            .expect("some deal solves");
        assert_eq!(search_once(&b, mode, 200_000, None, true, None, 3).verdict, Verdict::Unknown);
    }
    #[test]
    fn cancel_stops_the_search() {
        let cancel = AtomicBool::new(true);
        let r = solve(&Board::deal(5), DrawMode::Three, u64::MAX, Some(&cancel));
        assert!(r.verdict != Verdict::Unwinnable);
    }

    /// The solver's idea of which talon cards are reachable must match what
    /// actually clicking the stock produces.
    #[test]
    fn talon_reachability_matches_real_draws() {
        for three in [false, true] {
            let mode = if three { DrawMode::Three } else { DrawMode::One };
            for n in 0..=24usize {
                for pos in 0..=n {
                    let mut b = Board::default();
                    let cards: Vec<Card> = crate::cards::full_deck().into_iter().take(n).collect();
                    b.waste = cards[..pos].iter().map(|c| c.up()).collect();
                    b.stock = cards[pos..].iter().rev().copied().collect();
                    let s = State::from_board(&b);
                    let mut seen = 0u32;
                    for _ in 0..200 {
                        if let Some(top) = b.waste.last() {
                            let at = s.talon[..n].iter().position(|&c| c == enc(*top)).unwrap();
                            seen |= 1 << at;
                        }
                        b.draw(mode);
                    }
                    assert_eq!(s.reachable(three), seen, "three={three} n={n} pos={pos}");
                }
            }
        }
    }

    #[test]
    fn solutions_for_real_deals_replay_to_a_win() {
        let mut won = 0;
        for seed in 1..=12 {
            for mode in [DrawMode::One, DrawMode::Three] {
                let b = Board::deal(seed);
                let r = solve(&b, mode, 200_000, None);
                if r.verdict == Verdict::Winnable {
                    won += 1;
                    let end = replay(&b, mode, &r.solution).unwrap_or_else(|e| panic!("seed {seed} {mode:?}: {e}"));
                    assert!(end.is_won(), "seed {seed} {mode:?}: line did not win");
                }
            }
        }
        // Most random Klondike deals are winnable with perfect play.
        assert!(won >= 12, "only {won}/24 deals solved");
    }

    #[test]
    fn line_follows_the_player_and_notices_divergence() {
        let start = Board::deal(3);
        let r = solve(&start, DrawMode::One, 500_000, None);
        assert_eq!(r.verdict, Verdict::Winnable);
        let mut line = Line::new(start.clone(), DrawMode::One, r.solution);

        // Play ten hinted actions on a separate board, as a player would.
        let mut played = start.clone();
        for _ in 0..10 {
            match line_next_on(&mut line, &played) {
                Action::Draw => {
                    played.draw(DrawMode::One);
                }
                Action::Move { from, count, to } => {
                    played.apply_move(from, count, to).unwrap();
                }
            }
        }
        assert!(line.sync(&played), "line should catch up to a player who followed it");
        assert!(line.next().is_some());

        // A position the line never passes through: it must say so.
        let mut fresh = Line::new(start, DrawMode::One, line.moves.clone());
        assert!(!fresh.sync(&Board::deal(4)));
    }

    fn line_next_on(line: &mut Line, played: &Board) -> Action {
        assert!(line.sync(played));
        line.next().expect("line not finished")
    }

    #[test]
    fn heuristic_prefers_foundation_then_reveal_then_draw() {
        let b = Board { waste: vec![up(1, Hearts)], ..Board::default() };
        assert!(matches!(heuristic_action(&b), Some(Action::Move { to: PileId::Foundation(_), .. })));

        let mut b = Board::default();
        b.tableau[0] = vec![Card::new(4, Clubs), up(9, Hearts)];
        b.tableau[1] = vec![up(10, Spades)];
        assert_eq!(
            heuristic_action(&b),
            Some(Action::Move { from: PileId::Tableau(0), count: 1, to: PileId::Tableau(1) })
        );

        let b = Board { stock: vec![Card::new(5, Clubs)], ..Board::default() };
        assert_eq!(heuristic_action(&b), Some(Action::Draw));
        assert_eq!(heuristic_action(&Board::default()), None);
    }


    /// Deal #523323127 (draw one): plain search opens by digging the ace of
    /// clubs out of the stock, so the hint said "draw" with good moves on
    /// the board. The hint search must offer a board move that still wins.
    #[test]
    fn hint_prefers_a_winning_move_on_the_board() {
        let b = Board::deal(523_323_127);
        let plain = solve(&b, DrawMode::One, 1_500_000, None);
        assert_eq!(next_action(&b, plain.solution[0]), Some(Action::Draw), "precondition changed");

        let hint = solve_for_hint(&b, DrawMode::One, 1_500_000, None);
        assert_eq!(hint.verdict, Verdict::Winnable);
        assert!(matches!(next_action(&b, hint.solution[0]), Some(Action::Move { .. })));
        assert!(replay(&b, DrawMode::One, &hint.solution).unwrap().is_won());
    }


    /// Deal #471872169 (draw one), after the player sends both black aces
    /// up: the 2 of spades can go up too, but the remembered line used to
    /// dig the ace of hearts out of the stock first, so the hint said draw.
    #[test]
    fn followed_line_plays_board_cards_before_digging_in_the_stock() {
        let start = Board::deal(471_872_169);
        let h = solve_for_hint(&start, DrawMode::One, 1_500_000, None);
        assert_eq!(h.verdict, Verdict::Winnable);
        let mut line = Line::new(start.clone(), DrawMode::One, h.solution);
        let mut b = start;
        b.apply_move(PileId::Tableau(4), 1, PileId::Foundation(0)).unwrap();
        b.apply_move(PileId::Tableau(6), 1, PileId::Foundation(1)).unwrap();
        assert!(line.sync(&b));
        assert_eq!(
            line.next(),
            Some(Action::Move { from: PileId::Tableau(2), count: 1, to: PileId::Foundation(1) })
        );
    }


    /// Configurable benchmark for solver work. Env: SOLVER_MODE=1|3,
    /// SOLVER_SEEDS=a-b or a,b,c, SOLVER_BUDGET=nodes. Lists Unknown seeds.
    /// `cargo test --release solver_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn solver_bench() {
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let mode = if env("SOLVER_MODE", "1") == "3" { DrawMode::Three } else { DrawMode::One };
        let budget: u64 = env("SOLVER_BUDGET", "2000000").parse().unwrap();
        let spec = env("SOLVER_SEEDS", "1-200");
        let seeds: Vec<u64> = match spec.split_once('-') {
            Some((a, b)) => (a.parse().unwrap()..=b.parse().unwrap()).collect(),
            None => spec.split(',').map(|x| x.trim().parse().unwrap()).collect(),
        };
        let (mut w, mut l, mut u, mut nodes) = (0, 0, 0, 0u64);
        let mut unknown = Vec::new();
        let t = std::time::Instant::now();
        for &seed in &seeds {
            let r = solve(&Board::deal(seed), mode, budget, None);
            nodes += r.nodes;
            match r.verdict {
                Verdict::Winnable => w += 1,
                Verdict::Unwinnable => l += 1,
                Verdict::Unknown => {
                    u += 1;
                    unknown.push(seed);
                }
            }
        }
        println!(
            "BENCH {mode:?} n={} budget={budget}: W {w} L {l} U {u} avg_nodes {} time {:?}",
            seeds.len(),
            nodes / seeds.len() as u64,
            t.elapsed()
        );
        println!("UNKNOWN {}", unknown.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(","));
    }


    /// Every Unwinnable verdict from the pruned search must not be
    /// winnable without the pruning. Env as in solver_bench.
    /// `cargo test --release solver_crosscheck -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn solver_crosscheck() {
        let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        let mode = if env("SOLVER_MODE", "1") == "3" { DrawMode::Three } else { DrawMode::One };
        let (a, b) = env("SOLVER_SEEDS", "1-200").split_once('-').map(|(a, b)| (a.parse::<u64>().unwrap(), b.parse::<u64>().unwrap())).unwrap();
        let (mut checked, mut confirmed) = (0, 0);
        for seed in a..=b {
            let board = Board::deal(seed);
            if solve(&board, mode, 2_000_000, None).verdict != Verdict::Unwinnable {
                continue;
            }
            checked += 1;
            let strict = solve_with(&board, mode, 10_000_000, None, false);
            assert_ne!(strict.verdict, Verdict::Winnable, "seed {seed}: pruning hid a win");
            if strict.verdict == Verdict::Unwinnable {
                confirmed += 1;
            }
        }
        println!("CROSSCHECK {mode:?}: {checked} unwinnable verdicts, none winnable without pruning, {confirmed} independently confirmed");
    }


    #[test]
    fn fate_finds_the_move_that_lost_the_game() {
        let mut won = Board::default();
        for (i, s) in Suit::ALL.iter().enumerate() {
            won.tableau[i] = (1..=13).rev().map(|r| up(r, *s)).collect();
        }
        let lost = deadlock();
        let line = vec![won.clone(), won.clone(), won.clone(), lost.clone(), lost.clone()];
        assert_eq!(fate(&line, DrawMode::One, false, 100_000, None), Fate::BecameUnwinnable { after: 3, exact: true });
        assert_eq!(fate(&line[..3], DrawMode::One, false, 100_000, None), Fate::StillWinnable);
        assert_eq!(fate(&[lost.clone(), lost], DrawMode::One, false, 100_000, None), Fate::NeverWinnable);
    }

    #[test]
    fn ordinals() {
        let got: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 101, 111].iter().map(|&n| ordinal(n)).collect();
        assert_eq!(got, ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "101st", "111th"]);
    }

    /// Stats over many deals: `cargo test --release solver_stats -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn solver_stats() {
        for mode in [DrawMode::One, DrawMode::Three] {
            let (mut w, mut l, mut u, mut nodes) = (0, 0, 0, 0u64);
            let t = std::time::Instant::now();
            for seed in 1..=500 {
                let r = solve(&Board::deal(seed), mode, 2_000_000, None);
                nodes += r.nodes;
                match r.verdict {
                    Verdict::Winnable => w += 1,
                    Verdict::Unwinnable => l += 1,
                    Verdict::Unknown => u += 1,
                }
            }
            println!(
                "{mode:?}: winnable {w}, unwinnable {l}, unknown {u}, avg nodes {}, total {:?}",
                nodes / 500,
                t.elapsed()
            );
        }
    }
}



