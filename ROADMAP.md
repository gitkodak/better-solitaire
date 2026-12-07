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

## Planned

- **Solver**: runs in a background thread, never blocks the UI
- **Winnability indicator**: "still winnable?" during play, from the solver
- **Hint**: suggest the next move. Built on the solver, so it points toward
  an actual win rather than just any legal move; falls back to the best
  heuristic move when the solver cannot decide in time or the game is lost
- **Difficulty selection**:
  - Easy: solvable, short and mostly greedy solution
  - Medium: solvable, needs some planning
  - Hard: solvable, needs deep lookahead
  - Dangerous: a raw random deal with no guarantee of a win
- Graded deal bank so new games start instantly
- Persistent settings and per-mode best scores
- App icon; Linux and Windows packaging
- Replaceable card art (custom decks)
