//! Klondike rules. `Board` is pure game state plus legality checks (the
//! solver will build on it); `Game` adds move counting, scoring and undo.

use crate::cards::{Card, SplitMix64, full_deck, shuffle};
use crate::scoring;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DrawMode {
    One,
    Three,
}

impl DrawMode {
    pub fn count(self) -> usize {
        match self {
            DrawMode::One => 1,
            DrawMode::Three => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PileId {
    Stock,
    Waste,
    Foundation(usize),
    Tableau(usize),
}

impl PileId {
    pub const FOUNDATIONS: [PileId; 4] = [
        PileId::Foundation(0),
        PileId::Foundation(1),
        PileId::Foundation(2),
        PileId::Foundation(3),
    ];
    pub const TABLEAU: [PileId; 7] = [
        PileId::Tableau(0),
        PileId::Tableau(1),
        PileId::Tableau(2),
        PileId::Tableau(3),
        PileId::Tableau(4),
        PileId::Tableau(5),
        PileId::Tableau(6),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveOutcome {
    pub from: PileId,
    pub to: PileId,
    pub count: usize,
    /// A face-down tableau card was turned over as a result of the move.
    pub revealed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawOutcome {
    Drew(usize),
    Recycled,
    Nothing,
}

/// The last element of each Vec is the top of that pile.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Board {
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    pub foundations: [Vec<Card>; 4],
    pub tableau: [Vec<Card>; 7],
}

impl Board {
    pub fn deal(seed: u64) -> Board {
        let mut deck = full_deck();
        shuffle(&mut deck, &mut SplitMix64::new(seed));
        let mut cards = deck.into_iter();
        let mut board = Board::default();
        for row in 0..7 {
            for col in row..7 {
                board.tableau[col].push(cards.next().expect("52 cards"));
            }
        }
        for pile in &mut board.tableau {
            if let Some(top) = pile.last_mut() {
                top.face_up = true;
            }
        }
        board.stock = cards.collect();
        board
    }

    pub fn pile(&self, id: PileId) -> &Vec<Card> {
        match id {
            PileId::Stock => &self.stock,
            PileId::Waste => &self.waste,
            PileId::Foundation(i) => &self.foundations[i],
            PileId::Tableau(i) => &self.tableau[i],
        }
    }

    fn pile_mut(&mut self, id: PileId) -> &mut Vec<Card> {
        match id {
            PileId::Stock => &mut self.stock,
            PileId::Waste => &mut self.waste,
            PileId::Foundation(i) => &mut self.foundations[i],
            PileId::Tableau(i) => &mut self.tableau[i],
        }
    }

    /// Can the top `count` cards of `from` be lifted as a unit?
    pub fn can_pick_up(&self, from: PileId, count: usize) -> bool {
        let pile = self.pile(from);
        if count == 0 || count > pile.len() {
            return false;
        }
        match from {
            PileId::Stock => false,
            PileId::Waste | PileId::Foundation(_) => count == 1,
            // Every face-up run in the tableau is a valid sequence by
            // construction, so the bottom card being face up is enough.
            PileId::Tableau(_) => pile[pile.len() - count].face_up,
        }
    }

    /// Can a run whose bottom card is `card` (and which is `count` long) be
    /// placed on `to`?
    pub fn can_drop(&self, card: Card, count: usize, to: PileId) -> bool {
        let pile = self.pile(to);
        match to {
            PileId::Foundation(_) => {
                count == 1
                    && match pile.last() {
                        None => card.rank == 1,
                        Some(top) => top.suit == card.suit && card.rank == top.rank + 1,
                    }
            }
            PileId::Tableau(_) => match pile.last() {
                None => card.rank == 13,
                Some(top) => {
                    top.face_up
                        && top.suit.is_red() != card.suit.is_red()
                        && card.rank + 1 == top.rank
                }
            },
            PileId::Stock | PileId::Waste => false,
        }
    }

    pub fn can_move(&self, from: PileId, count: usize, to: PileId) -> bool {
        if from == to || !self.can_pick_up(from, count) {
            return false;
        }
        let pile = self.pile(from);
        self.can_drop(pile[pile.len() - count], count, to)
    }

    pub fn apply_move(&mut self, from: PileId, count: usize, to: PileId) -> Option<MoveOutcome> {
        if !self.can_move(from, count, to) {
            return None;
        }
        let src = self.pile_mut(from);
        let moved = src.split_off(src.len() - count);
        let mut revealed = false;
        if let PileId::Tableau(_) = from
            && let Some(top) = src.last_mut()
            && !top.face_up
        {
            top.face_up = true;
            revealed = true;
        }
        self.pile_mut(to).extend(moved);
        Some(MoveOutcome { from, to, count, revealed })
    }

    pub fn draw(&mut self, mode: DrawMode) -> DrawOutcome {
        if self.stock.is_empty() {
            if self.waste.is_empty() {
                return DrawOutcome::Nothing;
            }
            while let Some(mut c) = self.waste.pop() {
                c.face_up = false;
                self.stock.push(c);
            }
            return DrawOutcome::Recycled;
        }
        let n = mode.count().min(self.stock.len());
        for _ in 0..n {
            let mut c = self.stock.pop().expect("checked len");
            c.face_up = true;
            self.waste.push(c);
        }
        DrawOutcome::Drew(n)
    }

    pub fn is_won(&self) -> bool {
        self.foundations.iter().all(|f| f.len() == 13)
    }

    /// Nothing hidden and nothing left to draw: the game plays itself out.
    pub fn can_auto_complete(&self) -> bool {
        !self.is_won()
            && self.stock.is_empty()
            && self.waste.is_empty()
            && self.tableau.iter().flatten().all(|c| c.face_up)
    }

    /// The lowest-ranked card that can go to a foundation right now.
    pub fn next_foundation_move(&self) -> Option<(PileId, PileId)> {
        let sources = std::iter::once(PileId::Waste).chain(PileId::TABLEAU);
        sources
            .filter_map(|from| {
                let card = *self.pile(from).last()?;
                PileId::FOUNDATIONS
                    .into_iter()
                    .find(|&to| self.can_move(from, 1, to))
                    .map(|to| (card.rank, from, to))
            })
            .min_by_key(|&(rank, _, _)| rank)
            .map(|(_, from, to)| (from, to))
    }

    /// Where a click on this run should send it: a foundation if the run is
    /// a single card that fits, else a non-empty tableau pile, else an empty
    /// one (unless that would just shuffle a king between empty columns).
    pub fn best_target(&self, from: PileId, count: usize) -> Option<PileId> {
        if !self.can_pick_up(from, count) {
            return None;
        }
        if count == 1 && !matches!(from, PileId::Foundation(_))
            && let Some(to) = PileId::FOUNDATIONS.into_iter().find(|&to| self.can_move(from, 1, to)) {
            return Some(to);
        }
        let start = match from {
            PileId::Tableau(i) => i + 1,
            _ => 0,
        };
        let whole_column = matches!(from, PileId::Tableau(_)) && count == self.pile(from).len();
        let mut empty_choice = None;
        for k in 0..7 {
            let to = PileId::Tableau((start + k) % 7);
            if !self.can_move(from, count, to) {
                continue;
            }
            if self.pile(to).is_empty() {
                if !whole_column {
                    empty_choice.get_or_insert(to);
                }
            } else {
                return Some(to);
            }
        }
        empty_choice
    }
}

/// One player action, as kept for saving and replaying a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Move { from: PileId, count: usize, to: PileId },
    /// Clicked the stock: drew, or turned the waste back over.
    Stock,
}

/// The position before an action, and the action taken from it.
#[derive(Clone)]
struct Snapshot {
    board: Board,
    score: i32,
    step: Step,
}

pub struct Game {
    pub board: Board,
    pub draw_mode: DrawMode,
    pub seed: u64,
    pub moves: u32,
    /// Points from play, before the time penalty and win bonus.
    pub score: i32,
    history: Vec<Snapshot>,
}

impl Game {
    pub fn new(seed: u64, draw_mode: DrawMode) -> Self {
        Game {
            board: Board::deal(seed),
            draw_mode,
            seed,
            moves: 0,
            score: 0,
            history: Vec::new(),
        }
    }

    fn snapshot(&self, step: Step) -> Snapshot {
        Snapshot { board: self.board.clone(), score: self.score, step }
    }

    fn add_score(&mut self, points: i32) {
        self.score = (self.score + points).max(0);
    }

    pub fn try_move(&mut self, from: PileId, count: usize, to: PileId) -> bool {
        let snap = self.snapshot(Step::Move { from, count, to });
        match self.board.apply_move(from, count, to) {
            Some(outcome) => {
                self.history.push(snap);
                self.moves += 1;
                self.add_score(scoring::move_points(&outcome));
                true
            }
            None => false,
        }
    }

    pub fn click_stock(&mut self) -> bool {
        let snap = self.snapshot(Step::Stock);
        match self.board.draw(self.draw_mode) {
            DrawOutcome::Nothing => false,
            outcome => {
                self.history.push(snap);
                self.moves += 1;
                if outcome == DrawOutcome::Recycled {
                    self.add_score(scoring::recycle_points(self.draw_mode));
                }
                true
            }
        }
    }

    pub fn auto_move(&mut self, from: PileId, count: usize) -> bool {
        match self.board.best_target(from, count) {
            Some(to) => self.try_move(from, count, to),
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Every position along the current line of play, from the deal to now
    /// (undone moves are not on it). Position `i` is the board after `i`
    /// actions.
    pub fn line(&self) -> Vec<Board> {
        self.history.iter().map(|s| s.board.clone()).chain(std::iter::once(self.board.clone())).collect()
    }

    /// The actions along the current line of play, from the deal (undone
    /// ones are not on it).
    pub fn steps(&self) -> Vec<Step> {
        self.history.iter().map(|s| s.step).collect()
    }

    /// The game reached by playing `steps` from deal `seed`, or None if any
    /// of them isn't a legal move there. `moves` is the move counter to
    /// show (it also counts undos, which `steps` leaves out).
    pub fn replay(seed: u64, draw_mode: DrawMode, steps: &[Step], moves: u32) -> Option<Game> {
        let mut g = Game::new(seed, draw_mode);
        for &step in steps {
            let ok = match step {
                Step::Move { from, count, to } => g.try_move(from, count, to),
                Step::Stock => g.click_stock(),
            };
            if !ok {
                return None;
            }
        }
        g.moves = moves.max(g.moves);
        Some(g)
    }

    /// Restores the board and score. Undo still counts as a move, so the
    /// move counter cannot be gamed by undoing.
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Suit::*;
    use std::collections::HashSet;

    fn c(rank: u8, suit: crate::cards::Suit) -> Card {
        Card::new(rank, suit).up()
    }

    #[test]
    fn deal_layout_is_correct() {
        let b = Board::deal(42);
        for (i, pile) in b.tableau.iter().enumerate() {
            assert_eq!(pile.len(), i + 1);
            assert!(pile.last().unwrap().face_up);
            assert!(pile[..i].iter().all(|c| !c.face_up));
        }
        assert_eq!(b.stock.len(), 24);
        assert!(b.stock.iter().all(|c| !c.face_up));
        assert!(b.waste.is_empty());
        let all: HashSet<_> = b
            .stock
            .iter()
            .chain(b.tableau.iter().flatten())
            .map(|c| (c.rank, c.suit))
            .collect();
        assert_eq!(all.len(), 52);
    }

    #[test]
    fn deals_are_deterministic_and_vary_by_seed() {
        assert_eq!(Board::deal(7), Board::deal(7));
        assert_ne!(Board::deal(7), Board::deal(8));
    }

    #[test]
    fn deal_number_is_stable_across_versions() {
        // Pins the shuffle so a change to the RNG or dealing order, which
        // would silently renumber every deal, fails loudly.
        let b = Board::deal(1);
        let tops: Vec<(u8, crate::cards::Suit)> =
            b.tableau.iter().map(|p| p.last().map(|c| (c.rank, c.suit)).unwrap()).collect();
        assert_eq!(tops, DEAL_1_TOPS.to_vec());
    }
    const DEAL_1_TOPS: [(u8, crate::cards::Suit); 7] =
        [(7, Diamonds), (6, Diamonds), (2, Diamonds), (2, Clubs), (13, Hearts), (11, Spades), (8, Spades)];

    #[test]
    fn tableau_rules() {
        let mut b = Board::default();
        b.tableau[0] = vec![c(8, Spades)];
        assert!(b.can_drop(c(7, Hearts), 1, PileId::Tableau(0)));
        assert!(!b.can_drop(c(7, Clubs), 1, PileId::Tableau(0)), "same color");
        assert!(!b.can_drop(c(6, Hearts), 1, PileId::Tableau(0)), "wrong rank");
        assert!(b.can_drop(c(13, Hearts), 1, PileId::Tableau(1)), "king on empty");
        assert!(!b.can_drop(c(12, Hearts), 1, PileId::Tableau(1)), "non-king on empty");
        b.tableau[2] = vec![Card::new(8, Spades)];
        assert!(!b.can_drop(c(7, Hearts), 1, PileId::Tableau(2)), "face-down top");
    }

    #[test]
    fn foundation_rules() {
        let mut b = Board::default();
        assert!(b.can_drop(c(1, Hearts), 1, PileId::Foundation(0)));
        assert!(!b.can_drop(c(2, Hearts), 1, PileId::Foundation(0)));
        b.foundations[0] = vec![c(1, Hearts)];
        assert!(b.can_drop(c(2, Hearts), 1, PileId::Foundation(0)));
        assert!(!b.can_drop(c(2, Diamonds), 1, PileId::Foundation(0)));
        assert!(!b.can_drop(c(2, Hearts), 2, PileId::Foundation(0)), "runs can't go up");
    }

    #[test]
    fn moving_reveals_card_underneath() {
        let mut b = Board::default();
        b.tableau[0] = vec![Card::new(3, Clubs), c(7, Hearts)];
        b.tableau[1] = vec![c(8, Spades)];
        let out = b.apply_move(PileId::Tableau(0), 1, PileId::Tableau(1)).unwrap();
        assert!(out.revealed);
        assert!(b.tableau[0][0].face_up);
        assert_eq!(b.tableau[1].len(), 2);
    }

    #[test]
    fn cannot_pick_up_face_down_run() {
        let mut b = Board::default();
        b.tableau[0] = vec![Card::new(9, Clubs), c(8, Hearts)];
        assert!(b.can_pick_up(PileId::Tableau(0), 1));
        assert!(!b.can_pick_up(PileId::Tableau(0), 2));
    }

    #[test]
    fn draw_three_and_recycle() {
        let mut b = Board { stock: (1..=5).map(|r| Card::new(r, Clubs)).collect(), ..Board::default() };
        assert_eq!(b.draw(DrawMode::Three), DrawOutcome::Drew(3));
        assert_eq!(b.waste.iter().map(|c| c.rank).collect::<Vec<_>>(), vec![5, 4, 3]);
        assert_eq!(b.draw(DrawMode::Three), DrawOutcome::Drew(2));
        assert_eq!(b.draw(DrawMode::Three), DrawOutcome::Recycled);
        // After recycling, the stock deals out in the original order again.
        assert_eq!(b.stock.iter().map(|c| c.rank).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
        assert!(b.stock.iter().all(|c| !c.face_up));
        assert_eq!(b.draw(DrawMode::One), DrawOutcome::Drew(1));
        assert_eq!(b.waste[0].rank, 5);
    }

    #[test]
    fn best_target_prefers_foundation_then_built_pile() {
        let mut b = Board { waste: vec![c(1, Spades)], ..Board::default() };
        assert_eq!(b.best_target(PileId::Waste, 1), Some(PileId::Foundation(0)));

        b.waste = vec![c(12, Hearts)];
        b.tableau[5] = vec![c(13, Spades)];
        assert_eq!(b.best_target(PileId::Waste, 1), Some(PileId::Tableau(5)));
    }

    #[test]
    fn best_target_does_not_shuffle_lone_king_between_empty_columns() {
        let mut b = Board::default();
        b.tableau[0] = vec![c(13, Spades)];
        assert_eq!(b.best_target(PileId::Tableau(0), 1), None);
        b.tableau[0] = vec![Card::new(2, Clubs), c(13, Spades)];
        assert_eq!(b.best_target(PileId::Tableau(0), 1), Some(PileId::Tableau(1)));
    }

    #[test]
    fn auto_complete_finishes_the_game() {
        let mut b = Board::default();
        for (i, s) in crate::cards::Suit::ALL.iter().enumerate() {
            b.tableau[i] = (1..=13).rev().map(|r| c(r, *s)).collect();
        }
        assert!(b.can_auto_complete());
        let mut steps = 0;
        while let Some((from, to)) = b.next_foundation_move() {
            b.apply_move(from, 1, to).unwrap();
            steps += 1;
        }
        assert_eq!(steps, 52);
        assert!(b.is_won());
    }

    #[test]
    fn undo_restores_board_and_score_but_counts_as_move() {
        let mut g = Game::new(3, DrawMode::One);
        let before = g.board.clone();
        assert!(g.click_stock());
        assert!(g.undo());
        assert_eq!(g.board, before);
        assert_eq!(g.score, 0);
        assert_eq!(g.moves, 2);
        assert!(!g.undo());
    }

    #[test]
    fn illegal_move_changes_nothing() {
        let mut g = Game::new(3, DrawMode::One);
        let before = g.board.clone();
        assert!(!g.try_move(PileId::Stock, 1, PileId::Tableau(0)));
        assert_eq!(g.board, before);
        assert_eq!(g.moves, 0);
        assert!(!g.can_undo());
    }

    #[test]
    fn scoring_for_moves() {
        let mut g = Game::new(0, DrawMode::One);
        g.board = Board::default();
        g.board.waste = vec![c(1, Hearts)];
        g.board.tableau[0] = vec![Card::new(5, Clubs), c(1, Spades)];
        assert!(g.try_move(PileId::Waste, 1, PileId::Foundation(0)));
        assert_eq!(g.score, 10);
        assert!(g.try_move(PileId::Tableau(0), 1, PileId::Foundation(1)));
        assert_eq!(g.score, 25, "+10 foundation, +5 reveal");
    }
}
