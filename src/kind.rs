//! Which solitaire is being played.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GameKind {
    Klondike,
    Pyramid,
    FreeCell,
    Spider,
}

impl GameKind {
    pub const ALL: [GameKind; 4] = [GameKind::Klondike, GameKind::Pyramid, GameKind::FreeCell, GameKind::Spider];

    pub fn name(self) -> &'static str {
        match self {
            GameKind::Klondike => "Klondike",
            GameKind::Pyramid => "Pyramid",
            GameKind::FreeCell => "FreeCell",
            GameKind::Spider => "Spider",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            GameKind::Klondike => "The classic: build the four suits up from Ace to King.",
            GameKind::Pyramid => "Clear the pyramid by pairing cards that add up to 13. Kings go alone.",
            GameKind::FreeCell => "Every card face up, four free cells to work with. Almost every deal can be won.",
            GameKind::Spider => "Two decks, ten columns: build King to Ace in one suit to clear each run.",
        }
    }

    /// Stable name for the settings file.
    pub fn id(self) -> &'static str {
        match self {
            GameKind::Klondike => "klondike",
            GameKind::Pyramid => "pyramid",
            GameKind::FreeCell => "freecell",
            GameKind::Spider => "spider",
        }
    }

    pub fn from_id(id: &str) -> Option<GameKind> {
        GameKind::ALL.into_iter().find(|k| k.id() == id)
    }
}
