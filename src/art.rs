//! Card art, generated as SVG. Every card face and the back come from the
//! functions in this module, so replacing the deck means replacing these
//! functions (or having them load SVG files) and nothing else.
//!
//! All art is drawn in a 250 x 350 coordinate space and rasterized at
//! whatever size the card-size slider asks for.

use crate::cards::{Suit, rank_label};

pub const CARD_W: f32 = 250.0;
pub const CARD_H: f32 = 350.0;

pub(crate) const FONT: &str = "Georgia, 'Times New Roman', 'DejaVu Serif', 'Liberation Serif', serif";
const SANS: &str = "Arial, Helvetica, 'DejaVu Sans', 'Liberation Sans', sans-serif";
/// Bright, slightly orange red: it keeps its contrast against black for
/// colour-blind players (about 40% more than a typical dark card red under
/// simulated protanopia). Decks stay two-colour on purpose.
const RED: &str = "#f23a1d";
const BLACK: &str = "#1b1b1b";
const GOLD: &str = "#d4a72c";
/// High contrast: pure black, and a red pushed further from black (about
/// 6:1 against black, 4:1 under simulated protanopia, versus 5.4 and 3.7
/// for `RED`) while staying readable on white.
const HC_RED: &str = "#ff4400";
const HC_BLACK: &str = "#000000";

/// Card face designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deck {
    Classic,
    /// Big corner index with the suit beside it, readable at small sizes
    /// and in tight fans; smaller centre art.
    LargePrint,
    /// Maximum legibility: pure white and black, a brighter red, heavy
    /// sans-serif indexes, a black edge, and no tint or gold anywhere.
    HighContrast,
    /// Big rank and suit in the corner, one large suit symbol in the middle.
    Minimal,
    /// The biggest corner index: rank and suit fill the strip that shows
    /// in a fanned column, for phones; small centre art.
    Jumbo,
}

impl Deck {
    pub const ALL: [Deck; 5] = [Deck::Classic, Deck::LargePrint, Deck::HighContrast, Deck::Minimal, Deck::Jumbo];

    pub fn name(self) -> &'static str {
        match self {
            Deck::Classic => "Classic",
            Deck::LargePrint => "Large print",
            Deck::HighContrast => "High contrast",
            Deck::Minimal => "Minimal",
            Deck::Jumbo => "Jumbo",
        }
    }

    /// The red and black this deck prints with.
    fn inks(self) -> (&'static str, &'static str) {
        match self {
            Deck::HighContrast => (HC_RED, HC_BLACK),
            _ => (RED, BLACK),
        }
    }

    fn ink(self, s: Suit) -> &'static str {
        let (red, black) = self.inks();
        if s.is_red() { red } else { black }
    }
}

/// Card back designs: a colour scheme and a repeating pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Back {
    BlueLattice,
    RedLattice,
    GreenDots,
    CharcoalWaves,
    PurpleStripes,
    GoldChecks,
}

#[derive(Clone, Copy)]
enum Pattern {
    Lattice,
    Dots,
    Waves,
    Stripes,
    Checks,
}

impl Back {
    pub const ALL: [Back; 6] = [
        Back::BlueLattice,
        Back::RedLattice,
        Back::GreenDots,
        Back::CharcoalWaves,
        Back::PurpleStripes,
        Back::GoldChecks,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Back::BlueLattice => "Blue lattice",
            Back::RedLattice => "Red lattice",
            Back::GreenDots => "Green dots",
            Back::CharcoalWaves => "Charcoal waves",
            Back::PurpleStripes => "Purple stripes",
            Back::GoldChecks => "Gold checks",
        }
    }

    /// (base, pattern lines, accent, frame) colours and the pattern.
    fn style(self) -> (&'static str, &'static str, &'static str, &'static str, Pattern) {
        match self {
            Back::BlueLattice => ("#1f4f8b", "#7fa6dc", "#c9daf2", "#173d6c", Pattern::Lattice),
            Back::RedLattice => ("#9e1b1b", "#e88a7d", "#f7d2cb", "#6e1111", Pattern::Lattice),
            Back::GreenDots => ("#1f6b45", "#6fc79a", "#d7f1e2", "#134a2f", Pattern::Dots),
            Back::CharcoalWaves => ("#2b2f36", "#8a93a3", "#d0d5de", "#16191d", Pattern::Waves),
            Back::PurpleStripes => ("#4b2a7a", "#6d45a8", "#cbb8ea", "#311a52", Pattern::Stripes),
            Back::GoldChecks => ("#7a5a12", "#a37a1e", "#f1d58a", "#4e3a0b", Pattern::Checks),
        }
    }
}

/// Suit symbol drawn as paths in a 100 x 100 box (no font needed).
pub(crate) fn suit_shape(s: Suit) -> &'static str {
    match s {
        Suit::Hearts => {
            r#"<path d="M50 94 C22 72 2 54 2 30 C2 12 15 2 29 2 C40 2 47 9 50 19 C53 9 60 2 71 2 C85 2 98 12 98 30 C98 54 78 72 50 94 Z"/>"#
        }
        Suit::Diamonds => r#"<path d="M50 0 L88 50 L50 100 L12 50 Z"/>"#,
        Suit::Spades => {
            r#"<path d="M50 0 C78 26 98 42 98 62 C98 78 86 88 72 88 C63 88 56 84 52 77 C54 88 58 95 67 100 L33 100 C42 95 46 88 48 77 C44 84 37 88 28 88 C14 88 2 78 2 62 C2 42 22 26 50 0 Z"/>"#
        }
        Suit::Clubs => {
            r#"<circle cx="50" cy="26" r="23"/><circle cx="25" cy="59" r="23"/><circle cx="75" cy="59" r="23"/><path d="M38 40 L62 40 L56 64 L44 64 Z"/><path d="M47 56 C47 80 41 92 31 100 L69 100 C59 92 53 80 53 56 Z"/>"#
        }
    }
}

fn pip(d: Deck, s: Suit, cx: f32, cy: f32, size: f32, flip: bool) -> String {
    let k = size / 100.0;
    let rot = if flip { 180 } else { 0 };
    format!(
        r#"<g transform="translate({cx} {cy}) rotate({rot}) scale({k}) translate(-50 -50)" fill="{}">{}</g>"#,
        d.ink(s),
        suit_shape(s)
    )
}

fn corner_index(rank: u8, s: Suit) -> String {
    let d = Deck::Classic;
    let (size, spacing) = if rank == 10 { (40, -4) } else { (48, 0) };
    format!(
        r#"<text x="30" y="56" font-family="{FONT}" font-size="{size}" font-weight="bold" text-anchor="middle" letter-spacing="{spacing}" fill="{}">{}</text>{}"#,
        d.ink(s),
        rank_label(rank),
        pip(d, s, 30.0, 79.0, 28.0, false)
    )
}

fn corner_index_large(rank: u8, s: Suit) -> String {
    let d = Deck::LargePrint;
    let (size, spacing, pip_x) = if rank == 10 { (58, -7, 104.0) } else { (72, 0, 96.0) };
    format!(
        r#"<text x="44" y="72" font-family="{FONT}" font-size="{size}" font-weight="bold" text-anchor="middle" letter-spacing="{spacing}" fill="{}">{}</text>{}"#,
        d.ink(s),
        rank_label(rank),
        pip(d, s, pip_x, 36.0, 34.0, false)
    )
}

/// Large-print geometry in a heavy sans-serif, thickened further with a
/// stroke in the same ink so the strokes survive small card sizes.
fn corner_index_hc(rank: u8, s: Suit) -> String {
    let d = Deck::HighContrast;
    let (size, spacing, x, pip_x) = if rank == 10 { (60, -6, 46, 106.0) } else { (74, 0, 42, 98.0) };
    let ink = d.ink(s);
    format!(
        r#"<text x="{x}" y="72" font-family="{SANS}" font-size="{size}" font-weight="bold" text-anchor="middle" letter-spacing="{spacing}" fill="{ink}" stroke="{ink}" stroke-width="2.5" stroke-linejoin="round">{}</text>{}"#,
        rank_label(rank),
        pip(d, s, pip_x, 38.0, 38.0, false)
    )
}

/// A big rank with the suit beside it, both within the strip that stays
/// visible when cards are fanned down a column.
fn corner_index_minimal(rank: u8, s: Suit) -> String {
    let d = Deck::Minimal;
    let (size, spacing, x, pip_x) = if rank == 10 { (60, -6, 46, 106.0) } else { (74, 0, 42, 98.0) };
    format!(
        r#"<text x="{x}" y="72" font-family="{SANS}" font-size="{size}" font-weight="bold" text-anchor="middle" letter-spacing="{spacing}" fill="{}">{}</text>{}"#,
        d.ink(s),
        rank_label(rank),
        pip(d, s, pip_x, 38.0, 38.0, false)
    )
}

/// A rank and suit as big as fit across the card and within the visible
/// strip of a fanned column (about the top third on a phone).
fn corner_index_jumbo(rank: u8, s: Suit) -> String {
    let d = Deck::Jumbo;
    let (size, spacing, x) = if rank == 10 { (90, -10, 70) } else { (112, 0, 62) };
    format!(
        r#"<text x="{x}" y="100" font-family="{SANS}" font-size="{size}" font-weight="bold" text-anchor="middle" letter-spacing="{spacing}" fill="{}">{}</text>{}"#,
        d.ink(s),
        rank_label(rank),
        pip(d, s, 182.0, 56.0, 64.0, false)
    )
}

/// Pip positions as (column, row fraction). Columns: 0 left, 1 center, 2 right.
fn pip_layout(rank: u8) -> &'static [(u8, f32)] {
    const T: f32 = 1.0 / 3.0;
    const TT: f32 = 2.0 / 3.0;
    match rank {
        2 => &[(1, 0.0), (1, 1.0)],
        3 => &[(1, 0.0), (1, 0.5), (1, 1.0)],
        4 => &[(0, 0.0), (2, 0.0), (0, 1.0), (2, 1.0)],
        5 => &[(0, 0.0), (2, 0.0), (1, 0.5), (0, 1.0), (2, 1.0)],
        6 => &[(0, 0.0), (2, 0.0), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
        7 => &[(0, 0.0), (2, 0.0), (1, 0.25), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
        8 => &[(0, 0.0), (2, 0.0), (1, 0.25), (0, 0.5), (2, 0.5), (1, 0.75), (0, 1.0), (2, 1.0)],
        9 => &[(0, 0.0), (2, 0.0), (0, T), (2, T), (1, 0.5), (0, TT), (2, TT), (0, 1.0), (2, 1.0)],
        10 => &[
            (0, 0.0),
            (2, 0.0),
            (1, 1.0 / 6.0),
            (0, T),
            (2, T),
            (0, TT),
            (2, TT),
            (1, 5.0 / 6.0),
            (0, 1.0),
            (2, 1.0),
        ],
        _ => &[],
    }
}

fn pips(d: Deck, rank: u8, s: Suit) -> String {
    const COLS: [f32; 3] = [85.0, 125.0, 165.0];
    const TOP: f32 = 74.0;
    const SPAN: f32 = 202.0;
    pip_layout(rank)
        .iter()
        .map(|&(col, f)| pip(d, s, COLS[col as usize], TOP + f * SPAN, 44.0, f > 0.5))
        .collect()
}

fn ace(d: Deck, s: Suit) -> String {
    let size = if s == Suit::Spades { 140.0 } else { 120.0 };
    let mut out = String::new();
    if s == Suit::Spades && d != Deck::HighContrast {
        out.push_str(&format!(
            r#"<circle cx="125" cy="175" r="82" fill="none" stroke="{GOLD}" stroke-width="3"/>"#
        ));
    }
    out.push_str(&pip(d, s, 125.0, 175.0, size, false));
    out
}

/// Simple emblem for each court card, in a 100 x 60 box.
fn emblem(rank: u8) -> &'static str {
    match rank {
        // King: crown
        13 => {
            r#"<path d="M6 56 L6 18 L28 36 L50 4 L72 36 L94 18 L94 56 Z"/><rect x="6" y="46" width="88" height="10"/><circle cx="6" cy="18" r="5"/><circle cx="50" cy="4" r="5"/><circle cx="94" cy="18" r="5"/>"#
        }
        // Queen: tiara
        12 => {
            r#"<path d="M8 56 C18 32 34 28 50 12 C66 28 82 32 92 56 Z"/><circle cx="50" cy="10" r="7"/><circle cx="27" cy="34" r="4"/><circle cx="73" cy="34" r="4"/>"#
        }
        // Jack: plumed cap
        _ => {
            r#"<path d="M8 56 C12 28 38 16 60 18 C80 21 92 38 92 56 Z"/><path d="M58 22 C68 4 88 -2 98 4 C86 8 74 14 66 26 Z"/>"#
        }
    }
}

/// Each half of a court card stays above the centre line. The letter sits
/// high enough for a J or Q whose tail drops below the baseline (as in
/// DejaVu Serif, a common Linux serif), and the clip catches any font whose
/// tail drops further: the two halves used to cross into each other.
const HALF_CLIP: &str = r#"<clipPath id="half"><rect x="0" y="0" width="250" height="175"/></clipPath>"#;

fn court(d: Deck, rank: u8, s: Suit) -> String {
    let ink = d.ink(s);
    if d == Deck::HighContrast {
        // Solid emblem and a heavy letter on plain white: nothing competes
        // with the ink.
        let half = format!(
            r#"<g transform="translate(85 64) scale(0.8)" fill="{ink}">{emblem}</g><text x="125" y="158" font-family="{SANS}" font-size="60" font-weight="bold" text-anchor="middle" fill="{ink}" stroke="{ink}" stroke-width="2" stroke-linejoin="round">{label}</text>{left}{right}"#,
            emblem = emblem(rank),
            label = rank_label(rank),
            left = pip(d, s, 80.0, 146.0, 26.0, false),
            right = pip(d, s, 170.0, 146.0, 26.0, false),
        );
        return format!(
            r#"<rect x="58" y="44" width="134" height="262" rx="8" fill="none" stroke="{ink}" stroke-width="5"/>{HALF_CLIP}<g clip-path="url(#half)">{half}</g><g transform="rotate(180 125 175)"><g clip-path="url(#half)">{half}</g></g><line x1="62" y1="175" x2="188" y2="175" stroke="{ink}" stroke-width="3"/>"#
        );
    }
    let tint = if s.is_red() { "#fdecea" } else { "#e9eef6" };
    let half = format!(
        r#"<g transform="translate(85 62) scale(0.8)" fill="{GOLD}" stroke="{ink}" stroke-width="2.5" stroke-linejoin="round">{emblem}</g><text x="125" y="157" font-family="{FONT}" font-size="58" font-weight="bold" text-anchor="middle" fill="{ink}">{label}</text>{left}{right}"#,
        emblem = emblem(rank),
        label = rank_label(rank),
        left = pip(d, s, 84.0, 146.0, 22.0, false),
        right = pip(d, s, 166.0, 146.0, 22.0, false),
    );
    format!(
        r#"<rect x="58" y="44" width="134" height="262" rx="8" fill="{tint}" stroke="{ink}" stroke-width="3"/><rect x="64" y="50" width="122" height="250" rx="5" fill="none" stroke="{GOLD}" stroke-width="2"/>{HALF_CLIP}<g clip-path="url(#half)">{half}</g><g transform="rotate(180 125 175)"><g clip-path="url(#half)">{half}</g></g><line x1="64" y1="175" x2="186" y2="175" stroke="{GOLD}" stroke-width="2"/>"#
    )
}

fn wrap(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {CARD_W} {CARD_H}" width="{CARD_W}" height="{CARD_H}">{body}</svg>"#
    )
}

pub fn card_svg(rank: u8, s: Suit, deck: Deck) -> String {
    let corner = match deck {
        Deck::Classic => corner_index(rank, s),
        Deck::LargePrint => corner_index_large(rank, s),
        Deck::HighContrast => corner_index_hc(rank, s),
        Deck::Minimal => corner_index_minimal(rank, s),
        Deck::Jumbo => corner_index_jumbo(rank, s),
    };
    let mut center = match (deck, rank) {
        // One big symbol, low enough to clear the corner.
        (Deck::Minimal, _) => pip(deck, s, 125.0, 210.0, 130.0, false),
        (_, 1) => ace(deck, s),
        (_, 2..=10) => pips(deck, rank, s),
        _ => court(deck, rank, s),
    };
    if matches!(deck, Deck::LargePrint | Deck::HighContrast | Deck::Jumbo) {
        // Shrink the centre art to clear the big corner indexes.
        let k = match (deck, rank) {
            (Deck::Jumbo, 1) => 0.6,
            // Courts are taller in the middle; clear the Q's tail.
            (Deck::Jumbo, 11..) => 0.42,
            (Deck::Jumbo, _) => 0.5,
            (_, 1) => 0.8,
            _ => 0.72,
        };
        center = format!(r#"<g transform="translate(125 175) scale({k}) translate(-125 -175)">{center}</g>"#);
    }
    // Minimal keeps only the top-left corner; the rest are mirrored.
    let mirrored = if deck == Deck::Minimal { String::new() } else { format!(r#"<g transform="rotate(180 125 175)">{corner}</g>"#) };
    let edge = match deck {
        Deck::HighContrast => r##"<rect x="2.5" y="2.5" width="245" height="345" rx="16" fill="#ffffff" stroke="#000000" stroke-width="5"/>"##,
        _ => r##"<rect x="1.5" y="1.5" width="247" height="347" rx="16" fill="#fffdf7" stroke="#a8a395" stroke-width="3"/>"##,
    };
    wrap(&format!("{edge}{corner}{mirrored}{center}"))
}

fn pattern_tile(p: Pattern, base: &str, line: &str, accent: &str) -> String {
    match p {
        Pattern::Lattice => format!(
            r#"<pattern id="pat" width="22" height="22" patternUnits="userSpaceOnUse"><rect width="22" height="22" fill="{base}"/><path d="M11 0 L22 11 L11 22 L0 11 Z" fill="none" stroke="{line}" stroke-width="1.6"/><circle cx="11" cy="11" r="2.2" fill="{accent}"/></pattern>"#
        ),
        Pattern::Dots => format!(
            r#"<pattern id="pat" width="22" height="22" patternUnits="userSpaceOnUse"><rect width="22" height="22" fill="{base}"/><circle cx="5.5" cy="5.5" r="3" fill="{line}"/><circle cx="16.5" cy="16.5" r="3" fill="{line}"/><circle cx="16.5" cy="5.5" r="1.3" fill="{accent}"/><circle cx="5.5" cy="16.5" r="1.3" fill="{accent}"/></pattern>"#
        ),
        Pattern::Waves => format!(
            r#"<pattern id="pat" width="24" height="12" patternUnits="userSpaceOnUse"><rect width="24" height="12" fill="{base}"/><path d="M0 6 Q6 0 12 6 T24 6" fill="none" stroke="{line}" stroke-width="1.8"/><circle cx="6" cy="9.5" r="0.9" fill="{accent}"/></pattern>"#
        ),
        Pattern::Stripes => format!(
            r#"<pattern id="pat" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="14" height="14" fill="{base}"/><rect width="5" height="14" fill="{line}"/><rect x="9" width="1.2" height="14" fill="{accent}"/></pattern>"#
        ),
        Pattern::Checks => format!(
            r#"<pattern id="pat" width="16" height="16" patternUnits="userSpaceOnUse"><rect width="16" height="16" fill="{base}"/><rect width="8" height="8" fill="{line}"/><rect x="8" y="8" width="8" height="8" fill="{line}"/><rect x="6" y="6" width="4" height="4" fill="{accent}"/></pattern>"#
        ),
    }
}

/// Where a picture goes on a picture card back, in card units: x, y,
/// width, height and corner radius (the same frame the designs use).
pub const PICTURE_FRAME: [f32; 5] = [14.0, 14.0, 222.0, 322.0, 10.0];

/// A picture card back, drawn in three layers: this (the card itself), then
/// the picture inside `PICTURE_FRAME`, then `picture_back_frame_svg` over
/// its edge.
pub fn picture_back_card_svg() -> String {
    wrap(r##"<rect x="1.5" y="1.5" width="247" height="347" rx="16" fill="#fdfdfb" stroke="#9aa3ad" stroke-width="3"/>"##)
}

pub fn picture_back_frame_svg() -> String {
    let [x, y, w, h, r] = PICTURE_FRAME;
    wrap(&format!(r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="none" stroke="#9aa3ad" stroke-width="3"/>"##))
}

pub fn back_svg(back: Back) -> String {
    let (base, line, accent, frame, pattern) = back.style();
    let tile = pattern_tile(pattern, base, line, accent);
    wrap(&format!(
        r##"<defs>{tile}</defs><rect x="1.5" y="1.5" width="247" height="347" rx="16" fill="#fdfdfb" stroke="#9aa3ad" stroke-width="3"/><rect x="14" y="14" width="222" height="322" rx="10" fill="url(#pat)" stroke="{frame}" stroke-width="3"/><rect x="24" y="24" width="202" height="302" rx="6" fill="none" stroke="{accent}" stroke-width="2" opacity="0.7"/>"##
    ))
}
