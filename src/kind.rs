//! Which solitaire is being played.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameKind {
    Klondike,
    Pyramid,
}

impl GameKind {
    pub const ALL: [GameKind; 2] = [GameKind::Klondike, GameKind::Pyramid];

    pub fn name(self) -> &'static str {
        match self {
            GameKind::Klondike => "Klondike",
            GameKind::Pyramid => "Pyramid",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            GameKind::Klondike => "The classic: build the four suits up from Ace to King.",
            GameKind::Pyramid => "Clear the pyramid by pairing cards that add up to 13. Kings go alone.",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            GameKind::Klondike => "klondike",
            GameKind::Pyramid => "pyramid",
        }
    }

    pub fn from_id(id: &str) -> Option<GameKind> {
        GameKind::ALL.into_iter().find(|k| k.id() == id)
    }
}
