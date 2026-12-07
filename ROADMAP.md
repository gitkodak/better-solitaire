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
  verdicts, run in background threads so the UI never blocks
- **Hint** (button or H): follows a solver-proven winning line, instant while
  the player keeps following it; falls back to a best-guess move, with a note,
  when no win is proven
- **Rage quit**: the table is punched (shake, a crack spreading from the
  impact, flying felt debris) and every card blasts off, out of the window;
  then the solver says whether the deal was winnable and whether the game
  still was at the quit
- Help (HELP.md, compiled in) and About (version, git build, build date,
  platform); native macOS menu bar (app menu, Window, Help), in-window Help
  menu elsewhere; F1 opens help
- Card faces (Classic, Large print) and six card backs; six built-in table
  backgrounds generated in code as seamless tiles; Appearance window
- Bright red for red suits; decks stay two-colour (colour-blind friendly;
  no four-colour decks, by request)
- macOS menu bar: Settings (Cmd+,), Game and View menus
- Settings remembered between launches (settings.txt in the platform
  settings folder; demo runs never touch it)
- Cards shrink to fit the window when the chosen size would overflow
- **Rage quit styles**: punch (crack, blast), arm sweep (cards go as the arm
  reaches them), kick (table jumps, cards fly up); one picked at random;
  Developer menu and demo states to trigger each
- **Records** per draw mode and level (played, won, win %, streaks, best
  time, fewest moves, high score) in records.txt; gold ribbons in the win box
  for each new record (first win, best time, fewest moves, high score, best
  streak) with sparks and a pulse; Records window with reset
- **Winnability features**: after-the-fact verdict on abandon and rage quit
  (which move lost it, by binary search along the line of play); "Am I
  stuck?" unlocking after 3 minutes and 30 moves; the trash can (3% surprise
  unwinnable deals on Easy/Medium/Hard from a pool proven unwinnable twice,
  an optional mid-game version that fires 20% of the time, and shaking the
  can upside down to put every card back)
- **Difficulty levels**: Easy, Medium, Hard (all proven winnable) and Classic
  (random shuffle). Graded by a simple hidden-information player's average
  progress over 20 games, with per-draw-mode cut-offs set from measured
  distributions (balanced roughly 30/35/35). Built-in bank of 400 deals
  per level and draw mode (data/deals.txt) so games start instantly
- The player's own picture as the table: file picker or drag and drop;
  Stretch, Fill (keeps shape, crops) or Tile; copied into the settings
  folder so the original can move
- `scripts/publish-local.sh` installs the current build to
  ~/Applications/Better Solitaire.app for playing

## Planned

- **More rage quit variations** (punch, arm sweep and kick are done; each
  rage quit picks one at random):
  - **Table flip**: hands grab the near edge and flip the whole table up and
    over; the felt rotates away in perspective and every card slides off and
    tumbles out of the window
  - **Karate chop**: a hand comes down edge-first, the table splits along a
    jagged line, the two halves tilt apart and the cards slide into the gap
    and off both sides
  - **Gust of wind**: a whoosh of wind lines sweeps in from one side; cards
    lift, flutter and drift away like leaves, the light ones first, with
    lots of spin and slow, floaty arcs
  - **Cat**: a cat leaps onto the table, lands in the middle, swats a few
    cards off the edge one at a time with a paw, then sits down on what is
    left (and the rest get pushed off as it settles)
  - Polish: the kick's boot reads as a box; give it a clearer boot
    silhouette
- **More game types**: a small, curated set of other solitaires (not a
  giant collection like AisleRiot), e.g. Spider (1, 2 and 4 suits),
  FreeCell, Pyramid, TriPeaks, Yukon. Each needs its own rules, layout and
  hint logic; the solver, winnability and difficulty grading would be
  adapted per game where it makes sense (FreeCell deals are almost always
  winnable, Spider and Yukon need their own solvers)
- App icon; Linux and Windows packaging
- Reduce the solver's Unknown rate further. At 2M positions over 500 deals:
  draw-one 10%, draw-three 13% (down from 14% and 19% after the run-split
  pruning rule and restarts with perturbed move order)

## Look and feel (still to do)

- **High-contrast card face**: a third deck for maximum legibility, e.g.
  pure black and a brighter red on white, heavier strokes and indexes, no
  tinted court-card panels or gold detailing competing with the symbols
- More decks (e.g. minimal) and support for replaceable card art
- Never a four-colour deck: the user is colour-blind and finds it harder
