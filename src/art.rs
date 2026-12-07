//! Card art, generated as SVG. Every card face and the back come from the
//! functions in this module, so replacing the deck means replacing these
//! functions (or having them load SVG files) and nothing else.
//!
//! All art is drawn in a 250 x 350 coordinate space and rasterized at
//! whatever size the card-size slider asks for.

use crate::cards::{Suit, rank_label};

pub const CARD_W: f32 = 250.0;
pub const CARD_H: f32 = 350.0;

const FONT: &str = "Georgia, 'Times New Roman', 'DejaVu Serif', 'Liberation Serif', serif";
const RED: &str = "#c62828";
const BLACK: &str = "#1b1b1b";
const GOLD: &str = "#d4a72c";

fn ink(s: Suit) -> &'static str {
    if s.is_red() { RED } else { BLACK }
}

/// Suit symbol drawn as paths in a 100 x 100 box (no font needed).
fn suit_shape(s: Suit) -> &'static str {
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

fn pip(s: Suit, cx: f32, cy: f32, size: f32, flip: bool) -> String {
    let k = size / 100.0;
    let rot = if flip { 180 } else { 0 };
    format!(
        r#"<g transform="translate({cx} {cy}) rotate({rot}) scale({k}) translate(-50 -50)" fill="{}">{}</g>"#,
        ink(s),
        suit_shape(s)
    )
}

fn corner_index(rank: u8, s: Suit) -> String {
    let (size, spacing) = if rank == 10 { (40, -4) } else { (48, 0) };
    format!(
        r#"<text x="30" y="56" font-family="{FONT}" font-size="{size}" font-weight="bold" text-anchor="middle" letter-spacing="{spacing}" fill="{}">{}</text>{}"#,
        ink(s),
        rank_label(rank),
        pip(s, 30.0, 79.0, 28.0, false)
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

fn pips(rank: u8, s: Suit) -> String {
    const COLS: [f32; 3] = [85.0, 125.0, 165.0];
    const TOP: f32 = 74.0;
    const SPAN: f32 = 202.0;
    pip_layout(rank)
        .iter()
        .map(|&(col, f)| pip(s, COLS[col as usize], TOP + f * SPAN, 44.0, f > 0.5))
        .collect()
}

fn ace(s: Suit) -> String {
    let size = if s == Suit::Spades { 140.0 } else { 120.0 };
    let mut out = String::new();
    if s == Suit::Spades {
        out.push_str(&format!(
            r#"<circle cx="125" cy="175" r="82" fill="none" stroke="{GOLD}" stroke-width="3"/>"#
        ));
    }
    out.push_str(&pip(s, 125.0, 175.0, size, false));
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

fn court(rank: u8, s: Suit) -> String {
    let ink = ink(s);
    let tint = if s.is_red() { "#fdecea" } else { "#e9eef6" };
    let half = format!(
        r#"<g transform="translate(85 62) scale(0.8)" fill="{GOLD}" stroke="{ink}" stroke-width="2.5" stroke-linejoin="round">{emblem}</g><text x="125" y="166" font-family="{FONT}" font-size="64" font-weight="bold" text-anchor="middle" fill="{ink}">{label}</text>{left}{right}"#,
        emblem = emblem(rank),
        label = rank_label(rank),
        left = pip(s, 84.0, 146.0, 22.0, false),
        right = pip(s, 166.0, 146.0, 22.0, false),
    );
    format!(
        r#"<rect x="58" y="44" width="134" height="262" rx="8" fill="{tint}" stroke="{ink}" stroke-width="3"/><rect x="64" y="50" width="122" height="250" rx="5" fill="none" stroke="{GOLD}" stroke-width="2"/>{half}<g transform="rotate(180 125 175)">{half}</g><line x1="64" y1="175" x2="186" y2="175" stroke="{GOLD}" stroke-width="2"/>"#
    )
}

fn wrap(body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {CARD_W} {CARD_H}" width="{CARD_W}" height="{CARD_H}">{body}</svg>"#
    )
}

pub fn card_svg(rank: u8, s: Suit) -> String {
    let corner = corner_index(rank, s);
    let center = match rank {
        1 => ace(s),
        2..=10 => pips(rank, s),
        _ => court(rank, s),
    };
    wrap(&format!(
        r##"<rect x="1.5" y="1.5" width="247" height="347" rx="16" fill="#fffdf7" stroke="#a8a395" stroke-width="3"/>{corner}<g transform="rotate(180 125 175)">{corner}</g>{center}"##
    ))
}

pub fn back_svg() -> String {
    wrap(
        r##"<defs><pattern id="lattice" width="22" height="22" patternUnits="userSpaceOnUse"><rect width="22" height="22" fill="#1f4f8b"/><path d="M11 0 L22 11 L11 22 L0 11 Z" fill="none" stroke="#7fa6dc" stroke-width="1.6"/><circle cx="11" cy="11" r="2.2" fill="#c9daf2"/></pattern></defs><rect x="1.5" y="1.5" width="247" height="347" rx="16" fill="#fdfdfb" stroke="#9aa3ad" stroke-width="3"/><rect x="14" y="14" width="222" height="322" rx="10" fill="url(#lattice)" stroke="#173d6c" stroke-width="3"/><rect x="24" y="24" width="202" height="302" rx="6" fill="none" stroke="#c9daf2" stroke-width="2" opacity="0.7"/>"##,
    )
}
