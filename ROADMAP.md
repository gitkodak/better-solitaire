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
- Win celebrations that can fly outside the game window via a transparent
  click-through overlay: cascade, fireworks (rockets with trails that burst
  and fling the cards), fountain, champagne (cork, foam, cards gush from the
  bottle), dominoes (the deck stood in a row and toppled in a wave),
  balloons (cards drift down, each balloon fills, they float off), the dog's
  victory lap (trophy in its mouth, confetti off its back), rocket liftoff
  (one per foundation pile), disco (dimmed table, spotlights, mirror ball,
  every card dancing in a grid), house of cards (built level by level,
  wobbles, collapses). Picked from a shuffle bag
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
- Card faces (Classic, Large print, High contrast, Minimal) and six card
  backs; six built-in table backgrounds generated in code as seamless
  tiles; Appearance window
- Bright red for red suits; decks stay two-colour (colour-blind friendly;
  no four-colour decks, by request)
- macOS menu bar: Settings (Cmd+,), Game and View menus
- Settings remembered between launches (settings.txt in the platform
  settings folder; demo runs never touch it)
- **The game in progress is kept between runs** (game.txt): saved after
  every move and on quit, picked up on the next launch with its undo
  history, level, clock and move count. Stored as the deal plus the moves
  along the undo line and replayed through the game's own rules, so a
  damaged file can't produce an impossible position
- Cards shrink to fit the window when the chosen size would overflow
- **Rage quit wind-up**: before every style, the table shakes harder and
  harder while the whole window turns red; the red drains away just before
  the style plays
- **Rage quit styles**: punch (crack, blast), arm sweep (cards go as the arm
  reaches them), kick (table jumps, cards fly up), table flip (felt turns
  over to its wooden underside), karate chop (table splits, halves part),
  gust of wind (cards flutter off like leaves), cat (a frenzy of
  alternating swats scatters every card, then it squats, leaves a pile with
  stink lines on the table, and struts off; idea from the user's wife),
  chainsaw (revs, then cuts across; cards above the cut fly up, below
  drop), nuke (bomb, white flash, shockwave, mushroom cloud, scorch), axe
  (quickening blows hack a splintered hole, the last sends everything
  flying), bullet holes (three sprays stitch the felt; each card hops off
  when hit), tornado (cards whirl up the moving funnel and are flung out),
  black hole (cards spiral in, shrinking to nothing), wrecking ball (one
  swing through), burn it down (fire spreads in a ring, cards char and
  burn away, the table is left charred), giant foot (shadow, stomp, crack,
  footprint), fireworks gone wrong (a lit rocket tips over and skitters
  round the table, leaving a scorched track and setting off bangs; cards go
  as it reaches them, and the last bang sends the rest off sooty), dog
  (charges through, sniffs, lifts its leg, leaves a puddle,
  trots off). Marks left in the table are drawn under the flying cards;
  bullet rounds hole any card in their way, even mid-air, and the hole
  stays on the card; the chainsaw cuts the cards on its line in two; the
  nuke leaves soot on the nearest cards; picked from a shuffle bag so none repeats back to
  back; Developer menu and demo states to trigger each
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
- The player's own picture on the card backs (any picture, no SVG needed):
  file picker under Card back; Stretch (the default) or Fill; drawn inside
  the card's white border and rounded frame, resized to the exact pixels
  at every card size; copied into the settings folder as back-picture.<ext>
- **Pyramid**: pairs to 13, Kings alone, three passes through the stock,
  clear the pyramid to win. Click a card then its partner, drag one onto
  the other, or click a card with only one partner to pair at once. Its own
  solver (Kings first, a sound dead-card rule, cross-checked against the
  plain search; about 1% Unknown on random deals), hints, "Am I stuck?",
  after-the-fact verdicts, trash can, rage quit and records. Easy, Medium
  and Hard from a bank of 400 graded deals each (data/pyramid.txt), plus
  100 proven unwinnable for surprises
- **FreeCell**: eight face-up columns, four free cells, supermoves sized
  by free cells and empty columns, safe cards up automatically and the rest
  once everything is in order. Click sends a card or run to the best spot;
  drag works too. Best-first solver over canonical positions (about 99% of
  random deals settled within 200k positions); levels by how much search a
  deal takes (data/freecell.txt, 400 per level). Hints, Am I stuck?,
  verdicts, rage quits, deal styles, records. No surprise trash-can deals
  (unwinnable FreeCell deals are too rare to pool)
- **Spider** (1, 2 or 4 suits): two decks, ten columns, stock dealt ten at
  a time while no column is empty, one-suit runs move together, King-to-Ace
  runs clear. Click sends a card or run to the best spot (same suit first),
  drag works too. Best-first solver over packed positions (copies and
  column order ignored); proves every one-suit deal tried and about 55% of
  two-suit deals, so Easy/Medium/Hard come from data/spider.txt (300 per
  level) for 1 and 2 suits. Cards now carry a copy number for duplicates.
  Deal shows are paced so 52- and 54-card deals take as long as 28-card
  ones
- Game choice (Klondike, Pyramid, FreeCell or Spider) in the toolbar and Game menu; time,
  moves, score and deal number in a status bar along the bottom
- **Deal styles**: Classic, Dealer's hands (cards pitched with a spin),
  UFO (hovers over each spot and beams the card down), 52-card pickup (all
  52 go up; every one lands exactly in place, "Nailed it."), the dog
  fetching them (column by column, card in mouth, "Good boy!"; the dog, not
  the cat, by request), magician (wand tap, puff of smoke, top hat,
  "Ta-da!"), card cannon, raining cards (clouds, splashes), reverse
  tornado, croupier's rake, carrier pigeons, card shark (one hand spreads the
  deck in a ribbon across the table, a wave rolls down it, then each card
  is flicked off and spun into place). Settings:
  Surprise me (shuffle bag, no repeats) or always one. Scales with the
  animation speed; instant skips it
- App icon, drawn in code: a fan of cards bursting off the felt, the Ace
  of Spades in front in mirrored shades
- **Windows and Linux builds** from GitHub Actions (tests and clippy on
  all three platforms): a Windows zip with the icon in the .exe, a Linux
  tarball with a desktop entry, icons and an installer; tags publish a
  release
- **iOS and Android scaffolding**: the game is a library (src/lib.rs)
  started by the desktop program, an iOS app (a plain Rust binary bundled
  by scripts/ios-app.sh, no Xcode project) and an Android app
  (NativeActivity, no Java; the Gradle project in mobile/android, built by
  scripts/android-build.sh). Settings in each app's own storage;
  celebrations stay inside the screen; the card art falls back on egui's
  built-in font where the system has none of its fonts; icons for both. CI
  builds the APK and the iOS simulator app
- `scripts/publish-local.sh` installs the current build to
  ~/Applications/Better Solitaire.app for playing

## Planned

- **More rage quit variations**: eighteen so far; room for more
- **More win celebrations**: ten so far; room for more
- **More deal styles**: twelve so far; room for more
- **More game types**: a small, curated set of other solitaires (not a
  giant collection like AisleRiot). Pyramid, FreeCell and Spider are done;
  next candidates are TriPeaks and Yukon. Each needs its own rules, layout and
  hint logic; the solver, winnability and difficulty grading would be
  adapted per game where it makes sense (FreeCell deals are almost always
  winnable, Spider and Yukon need their own solvers)
- Signed Windows builds (no SmartScreen warning), a Linux AppImage or
  Flatpak, ARM builds for both
- **iOS and Android**: the scaffolding is done (see Done). Still to do:
  run them on real devices and simulators; a touch-friendly layout for
  portrait phones (the toolbar is far too wide), bigger touch targets,
  long-press instead of hover tooltips; the notch and home-bar safe areas;
  photo pickers for the table and card back pictures; check the game is
  saved when the app goes to the background; release signing (an Android
  upload key, an Apple developer team) and store listings
- **A stronger Spider solver**: four-suit deals are never proven winnable
  yet (so 4 suits has no Easy/Medium/Hard, only random deals and best-guess
  hints), and about 45% of two-suit deals go unproven
- Reduce the solver's Unknown rate further. At 2M positions over 500 deals:
  draw-one 10%, draw-three 13% (down from 14% and 19% after the run-split
  pruning rule and restarts with perturbed move order)

## Look and feel (still to do)

- **Your own picture on the card faces** (maybe): the backs are done
- Never a four-colour deck: the user is colour-blind and finds it harder
