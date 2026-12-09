# Developing Better Solitaire

Notes for working on the game. Player-facing help lives in HELP.md (it is
compiled into the app); plans live in ROADMAP.md.

## Building and running

- `cargo run` runs a development build.
- `cargo test` runs the test suite.
- `scripts/bundle-macos.sh [--universal]` builds
  `target/release/bundle/Better Solitaire.app`.
- `scripts/publish-local.sh` builds the bundle and installs it to
  `~/Applications/Better Solitaire.app`, swapping it in atomically so a copy
  that is already running is not disturbed.

## Dev mode

Developer tools are hidden from players. Turn them on with either:

- the `--dev` switch: `cargo run -- --dev`, or for the app bundle
  `open -a "Better Solitaire" --args --dev`
- the environment variable `BETTER_SOLITAIRE_DEV=1` (any value except empty
  or `0`)

Dev mode adds:

- a **Developer** menu on macOS with **Preview Win Celebration**,
  **Preview Trash Can**, a **Rage Quit** item for every style, a
  **Deal** item for every deal style and a **Celebrate** item for every
  win celebration (all made from the style lists, so new styles appear on
  their own)
- a **Preview win celebration (dev)** button in Settings (and in the Options
  menu on Windows and Linux)

`scripts/dev.sh` builds and starts a dev copy alongside the normal one. On
macOS it is its own app bundle, "Better Solitaire Dev" (started from inside
the bundle; a bare binary would show `better_solitaire` in the menu bar),
and in dev mode the window title and menu bar say "Better Solitaire (dev)".
It keeps its own settings and records in a "Better Solitaire Dev" folder next
to the real one (seeded from your real settings on first run), so dev rage
quits never count against your records.

## Demo states

`BETTER_SOLITAIRE_DEMO` starts the game in a particular state, for checking
things without playing up to them. Demo runs never read or write the
player's settings.

- `win`: a finished board, so auto-complete and the win celebration play;
  `win-<style>` picks the celebration: cascade, fireworks, fountain,
  champagne, dominoes, balloons, doglap, liftoff, disco, cardhouse
- `hint`: deal #523323127 with a hint requested at once
- `rage`: rage quits as soon as the deal has landed (next style from the
  shuffle bag); `rage-<style>` picks one: punch, sweep, kick, flip, chop,
  wind, cat, chainsaw, nuke, axe, bullets, tornado, blackhole, wreck, burn,
  stomp, dog, misfire
- `deal-<style>`: the first game is dealt that way: classic, hands, ufo,
  pickup, dog, magician, cannon, rain, tornado, rake, pigeons, shark (the
  Developer menu has **Deal: ...** items for each, which start
  a new game)
- `abandon`: plays a few moves, then starts a new game (shows the
  last-game note)
- `stuck`: "Am I stuck?" already unlocked
- `trash`: the first deal is binned as a surprise (trash can)
- `help`, `about`, `settings`, `appearance`, `records`: opens that window

`BETTER_SOLITAIRE_DEAL=<number>` starts the first game on that deal number
(in whichever game the settings choose), shown as Classic.

## Settings

Settings are stored as `settings.txt` (plain `key = value` lines) in:

- macOS: `~/Library/Application Support/Better Solitaire`
- Windows: `%APPDATA%\Better Solitaire`
- Linux: `$XDG_CONFIG_HOME/better-solitaire` (default `~/.config/...`)

Records live next to them in `records.txt`.

`BETTER_SOLITAIRE_CONFIG_DIR` points the game at another folder, which is
how to test settings and records without touching your own. Demo runs use
no folder at all unless one is given this way (so `BETTER_SOLITAIRE_DEMO=win`
with a prepared folder shows record ribbons).

## Solver tools

These are ignored tests, run explicitly:

- `cargo test --release solver_bench -- --ignored --nocapture` with
  `SOLVER_MODE=1|3`, `SOLVER_SEEDS=a-b` or `a,b,c`, `SOLVER_BUDGET=nodes`:
  counts Winnable / Unwinnable / Unknown and lists the Unknown deals.
- `cargo test --release solver_crosscheck -- --ignored --nocapture`:
  confirms every Unwinnable verdict against a search without the pruning
  rules that are not formally proven.
- `cargo test --release solver_stats -- --ignored --nocapture`: the
  500-deal benchmark quoted in ROADMAP.md.

## Difficulty and the deal bank

- `cargo test --release difficulty_stats -- --ignored --nocapture` shows how
  the simple player's "ease" spreads over winnable deals and how many land in
  each level with the current cut-offs (in src/difficulty.rs).
- `cargo test --release generate_deal_bank -- --ignored --nocapture`
  regenerates data/deals.txt (400 deals per level and draw mode; about a
  minute on a multi-core machine). Deal numbers never change meaning, so an
  existing bank stays valid unless the grading itself changes.

`cargo test --release generate_unwinnable_pool -- --ignored --nocapture`
regenerates data/unwinnable.txt: 100 deals per draw mode proven unwinnable
by the normal solver and confirmed by the search without unproven pruning.

## Pyramid

Pyramid's rules, solver, grading and deal bank are all in src/pyramid.rs;
its table, clicks and drags in src/app/pyramid_view.rs.

- `N=2000 cargo test --release pyramid_stats -- --ignored --nocapture`:
  winnable share, Unknowns and the ease spread over the first N deals, with
  how many land in each level (cut-offs `EASY` and `MEDIUM`).
- `cargo test --release generate_pyramid_bank -- --ignored --nocapture`
  regenerates data/pyramid.txt: 400 deals per level and 100 unwinnable.
  Every Pyramid verdict is a proof (the dead-card rule is sound, and
  `pruning_agrees_with_plain_search` checks it), so no second solve is
  needed.

Demo states work in Pyramid as well when the settings folder picks it
(`game = pyramid` in its settings.txt); `win` there plays the last King.

## FreeCell

Rules, solver, grading and the deal bank are in src/freecell.rs; the table
in src/app/freecell_view.rs.

- `N=1000 cargo test --release freecell_stats -- --ignored --nocapture`:
  solver results and how many positions it takes to win, with the level
  split from the cut-offs (`EASY_NODES`, `MEDIUM_NODES`). The levels depend
  on the solver's search order, so changing the solver means regenerating
  the bank.
- `cargo test --release generate_freecell_bank -- --ignored --nocapture`
  regenerates data/freecell.txt (400 deals per level).

## Spider

Rules, solver, grading and the deal bank are in src/spider.rs; the table in
src/app/spider_view.rs.

- `SUITS=2 N=120 BUDGET=200000 cargo test --release spider_stats -- --ignored --nocapture`:
  how many deals the solver proves, and the search effort spread that sets
  the level cut-offs (per suit count, in `cutoffs`).
- `cargo test --release generate_spider_bank -- --ignored --nocapture`
  regenerates data/spider.txt (300 per level, 1 and 2 suits; four threads,
  as each search can hold a lot of positions). Four suits is skipped: the
  solver cannot prove those deals yet. The solver skips moves that rarely
  help, so it never calls a deal unwinnable unless no move exists at all.

## Art review sheets

- `SHEET=/path/cards.png cargo test contact_sheet -- --ignored`: every card
  in every deck, plus every back.
- `BG_SHEET=/path/bg.png cargo test bg_sheet -- --ignored`: each table
  background repeated 2 x 2, to spot seams.
