//! Which solitaire is being played.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameKind {
    Klondike,
    Pyramid,
    FreeCell,
}

impl GameKind {
    pub const ALL: [GameKind; 3] = [GameKind::Klondike, GameKind::Pyramid, GameKind::FreeCell];

    pub fn name(self) -> &'static str {
        match self {
            GameKind::Klondike => "Klondike",
            GameKind::Pyramid => "Pyramid",
            GameKind::FreeCell => "FreeCell",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            GameKind::Klondike => "The classic: build the four suits up from Ace to King.",
            GameKind::Pyramid => "Clear the pyramid by pairing cards that add up to 13. Kings go alone.",
            GameKind::FreeCell => "Every card face up, four free cells to work with. Almost every deal can be won.",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            GameKind::Klondike => "klondike",
            GameKind::Pyramid => "pyramid",
            GameKind::FreeCell => "freecell",
        }
    }

    pub fn from_id(id: &str) -> Option<GameKind> {
        GameKind::ALL.into_iter().find(|k| k.id() == id)
    }
}
