# Better Solitaire roadmap

## Done

- Klondike rules engine with seeded, version-stable deal numbers
- Draw one / draw three
- Click a card to send it to the best legal spot; drag and drop
- Undo (counts as a move)
- Time, moves, and Windows-style score (time penalty, win bonus)
- Procedurally generated SVG card art with a continuous card-size slider
- macOS `.app` bundle script
- Card movement and dealing animations, speed configurable down to instant
- Win celebrations (cascade, fireworks, fountain) that can fly outside the
  game window via a transparent click-through overlay
- Klondike solver (perfect information) with Winnable / Unwinnable / Unknown
  verdicts
- **Hint** (button or H): follows a solver-proven winning line, instant while
  the player keeps following it; falls back to a best-guess move, with a note,
  when no win is proven

## Planned

- **Solver**: runs in a background thread, never blocks the UI
- **Winnability indicator**: "still winnable?" during play, from the solver
- **Difficulty selection**:
  - Easy: solvable, short and mostly greedy solution
  - Medium: solvable, needs some planning
  - Hard: solvable, needs deep lookahead
  - Dangerous: a raw random deal with no guarantee of a win
- Graded deal bank so new games start instantly
- Persistent settings and per-mode best scores
- App icon; Linux and Windows packaging
- Reduce the solver's Unknown rate (currently 14-19% at 2M positions)

## Look and feel (noted for later)

- **Card variants**: several built-in decks (e.g. classic, large-index for
  small sizes, four-colour suits, minimal) and several card backs, all as
  generated SVG so they stay sharp at any size; selectable in Options
- **Background variants**: built-in table backgrounds made as small tiling
  images so they add little to the app's size (or generated SVG tiles)
- **Custom background**: the player picks their own picture, displayed either
  stretched to fill the window or tiled
- Replaceable card art (custom decks)
