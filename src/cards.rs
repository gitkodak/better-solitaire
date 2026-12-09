//! Card primitives and the deterministic RNG used for seeded deals.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Suit {
    Clubs,
    Diamonds,
    Hearts,
    Spades,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Diamonds | Suit::Hearts)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Card {
    /// 1 = Ace ... 13 = King.
    pub rank: u8,
    pub suit: Suit,
    pub face_up: bool,
    /// Which copy of this card (Spider plays with two decks or more, so
    /// several cards share a rank and suit); 0 everywhere else.
    pub copy: u8,
}

impl Card {
    pub fn new(rank: u8, suit: Suit) -> Self {
        debug_assert!((1..=13).contains(&rank));
        Card { rank, suit, face_up: false, copy: 0 }
    }

    pub fn up(mut self) -> Self {
        self.face_up = true;
        self
    }
}

pub fn rank_label(rank: u8) -> &'static str {
    const LABELS: [&str; 13] = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
    LABELS[(rank - 1) as usize]
}

/// An ordered 52-card deck, all face down.
pub fn full_deck() -> Vec<Card> {
    Suit::ALL
        .iter()
        .flat_map(|&s| (1..=13).map(move |r| Card::new(r, s)))
        .collect()
}

/// SplitMix64. Implemented here rather than pulled from a crate so that a
/// given deal number produces the same deal forever, regardless of
/// dependency upgrades.
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform value in `0..n` without modulo bias.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0);
        let zone = u64::MAX - (u64::MAX % n);
        loop {
            let v = self.next_u64();
            if v < zone {
                return v % n;
            }
        }
    }
}

pub fn shuffle(cards: &mut [Card], rng: &mut SplitMix64) {
    for i in (1..cards.len()).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        cards.swap(i, j);
    }
}

/// Picks from a shuffle bag: every item of `all` once, in random order,
/// before any repeats, and a fresh bag never starts with `last` (so nothing
/// comes up twice in a row). `bag` holds what is left of the current round.
pub fn next_from_bag<T: Copy + PartialEq>(bag: &mut Vec<T>, last: Option<T>, all: &[T], rng: &mut SplitMix64) -> T {
    if bag.is_empty() {
        let mut fresh = all.to_vec();
        for i in (1..fresh.len()).rev() {
            fresh.swap(i, rng.below(i as u64 + 1) as usize);
        }
        // The bag is used from the end; keep `last` away from the end.
        if fresh.len() > 1 && fresh.last().copied() == last {
            let n = fresh.len();
            fresh.swap(n - 1, rng.below(n as u64 - 1) as usize);
        }
        *bag = fresh;
    }
    bag.pop().expect("bag refilled above")
}
