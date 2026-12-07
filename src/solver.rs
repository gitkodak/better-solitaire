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

use crate::cards::{Card, Suit};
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

    /// Plays every safe foundation move, recording them.
    fn auto_moves(&mut self, three: bool, path: &mut Vec<SMove>) {
        loop {
            let mut moved = false;
            for col in 0..7 {
                if let Some(c) = self.top(col) {
                    if self.can_found(c) && self.safe_to_found(c) {
                        self.apply(SMove::TabToFound { col: col as u8 });
                        path.push(SMove::TabToFound { col: col as u8 });
                        moved = true;
                    }
                }
            }
            // In draw-one every talon card stays reachable, so removing one
            // never costs anything. In draw-three it shifts the groupings.
            if !three {
                for at in 0..self.tlen as usize {
                    let c = self.talon[at];
                    if self.can_found(c) && self.safe_to_found(c) {
                        let m = SMove::TalonToFound { at: at as u8, card: c };
                        self.apply(m);
                        path.push(m);
                        moved = true;
                        break;
                    }
                }
            }
            if !moved {
                return;
            }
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

    /// Could something useful happen to `e` once it is uncovered?
    fn worth_exposing(&self, e: C, available: u64) -> bool {
        self.can_found(e)
            || (rank(e) > 1 && opposite_suits(e).iter().any(|&s| available & bit(make(s, rank(e) - 1)) != 0))
    }

    fn moves(&self, three: bool) -> Vec<SMove> {
        let mut out: Vec<(i32, SMove)> = Vec::with_capacity(32);
        let reach = self.reachable(three);
        let available = self.available(reach);
        let first_empty = (0..7).find(|&i| self.len[i] == 0);

        for col in 0..7 {
            if let Some(c) = self.top(col) {
                if self.can_found(c) {
                    out.push((100, SMove::TabToFound { col: col as u8 }));
                }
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
                if !whole && !self.worth_exposing(self.cols[from][i - 1], available) {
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
    seen: Seen,
    nodes: u64,
    max_nodes: u64,
    cancel: Option<&'a AtomicBool>,
    path: Vec<SMove>,
    aborted: bool,
}

impl Search<'_> {
    fn dfs(&mut self, mut s: State) -> bool {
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
        for m in s.moves(self.three) {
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
                    seen: Seen::default(),
                    nodes: 0,
                    max_nodes,
                    cancel,
                    path: Vec::new(),
                    aborted: false,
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
