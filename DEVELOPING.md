# Developing Better Solitaire

Notes for working on the game. Player-facing help lives in HELP.md (it is
compiled into the app); plans live in ROADMAP.md; the differences between
desktops, phones and tablets, and the plan for them, in PLATFORMS.md.

## Building and running

- `cargo run` runs a development build.
- `cargo test` runs the test suite.
- `scripts/check.sh` runs everything worth checking before a commit: the
  release build, the tests, clippy with warnings as errors, and
  `cargo audit` against the RustSec advisory database (if installed:
  `cargo install --locked cargo-audit`). It stops at the first failure.
- `scripts/bundle-macos.sh [--universal]` builds
  `target/release/bundle/Better Solitaire.app`, including its icon (see
  App icon below).
- `scripts/publish-local.sh` builds the bundle and installs it to
  `~/Applications/Better Solitaire.app`, swapping it in atomically so a copy
  that is already running is not disturbed.
- `scripts/package-linux.sh` packages a Linux build as
  `dist/better-solitaire-<version>-linux-<arch>.tar.gz`: the program, a
  desktop entry, hicolor icons and `install.sh` (installs to `~/.local`,
  or `PREFIX=...`; `--uninstall` removes it).

## Sound effects

The sounds are built into the program from the `.ogg` files in
`assets/sounds`; `assets/sounds/README.md` lists what each one is for and
where it came from. To replace one, drop a `.wav` or `.flac` with the same
name into that folder and run `scripts/encode-sounds.sh` (needs ffmpeg). It
trims the silence, makes it mono and writes the `.ogg`. Git ignores the
originals. The Developer menu's **Play sound** plays any of them, even with
sound effects off.

## Windows, Linux and CI

`.github/workflows/build.yml` runs the tests and clippy on Linux, Windows
and macOS for every push and pull request, and packages the Linux and
Windows builds (downloadable from the run's page as artifacts):

- **Linux**: built on Ubuntu 22.04 so it runs on that glibc or newer;
  `scripts/package-linux.sh` makes the tarball. No GTK: file dialogs go
  through the desktop portal, and the graphics and windowing libraries are
  loaded at run time. Sound needs ALSA: `libasound2-dev` to build (CI
  installs it), and `libasound2`, which every desktop distribution has, to
  run. Under Wayland the game runs through XWayland when it's there
  (`use_xwayland` in `lib.rs`): Wayland won't tell a window where it is or
  let one be placed, so cards couldn't fly outside the window.
  `BETTER_SOLITAIRE_WAYLAND=1` keeps native Wayland, sharper with
  fractional scaling, with the cards kept inside the window.
- **Windows**: a zip with `Better Solitaire.exe` (no console window, see
  `windows_subsystem` in `main.rs`). The .exe's icon comes from the app
  itself: build, `better_solitaire.exe --write-ico <file>`, then build
  again with `BETTER_SOLITAIRE_ICO=<file>` so `build.rs` embeds it.
  Settings live in `%APPDATA%\Better Solitaire`.

The Rust release is pinned in `rust-toolchain.toml`, locally and on CI,
because newer releases bring new clippy lints (the first CI run, on a
newer stable, failed on 11 of them). Moving up is a deliberate change:
bump it, run `scripts/check.sh`, fix what it finds.

Pushing a tag like `v0.2.0` also publishes the Windows, Linux and Android
packages as a GitHub release. The release waits for the Linux, Windows and
Android jobs but not the macOS one: macOS runners are scarce, and GitHub
has cancelled jobs that waited 15 minutes for one (v0.1.0 was published by
hand from its run's packages for that reason). Check the macOS job passed
for the commit before tagging. The actions are pinned to commit hashes; update them on purpose.

Locally, `cargo clippy --release --all-targets --target
x86_64-pc-windows-msvc -- -D warnings` (and the same for
`x86_64-unknown-linux-gnu`) catches code that only breaks on the other
platforms, without their linkers (`rustup target add` both first). From
Windows or macOS the Linux check needs a stand-in for pkg-config, which
ALSA's build asks for: a script that prints `-lasound`, named in
`PKG_CONFIG`, with `PKG_CONFIG_ALLOW_CROSS=1`.

## iOS and Android

Where the phone work stands, its known problems, the plan, and how to
test on an Android phone from the Mac or Windows: PLATFORMS.md.

The game is a library (`src/lib.rs`, `run`); three things start it:

- the desktop program, `src/main.rs` (`desktop_main`);
- iOS: the same binary, built for iOS (`ios_main`). winit runs a plain
  Rust binary as an iOS app, so there is no Xcode project:
  `scripts/ios-app.sh` builds it, bundles it with `mobile/ios/Info.plist`
  and an icon compiled by `actool`, and signs it. `--run` installs and
  launches it in the Simulator (needs an iOS simulator runtime: Xcode >
  Settings > Components). `--device` signs for a phone with
  `IOS_SIGN_IDENTITY` and `IOS_PROFILE` (untested so far);
- Android: `mobile/android/native`, a tiny cdylib crate (a workspace
  member) exporting `android_main`, which Android's own NativeActivity
  calls; no Java or Kotlin. `mobile/android` is the Gradle project around
  it; `scripts/android-build.sh [--release] [--install]` builds the Rust
  library for arm64 and x86_64 with cargo-ndk, writes the launcher icons,
  and runs Gradle. Needs the Android SDK and NDK, JDK 17+, Gradle and
  `cargo install --locked cargo-ndk`.

What differs on phones and tablets is in `src/platform.rs`:

- no file dialog (rfd is desktop-only), so the picture buttons are hidden
  until there are photo pickers;
- one screen-sized window, so celebrations never use the overlay window;
- eframe's features are listed per platform in `Cargo.toml`: no clipboard
  (its Linux code gets built for iOS) and no accesskit (on Android it
  needs GameActivity);
- settings: iOS uses the app's `Library/Application Support` (found from
  `HOME`), Android its private data folder (`settings::set_platform_dir`,
  from the activity);
- fonts: `render::font_database` adds egui's built-in Ubuntu Light and
  points the generic serif and sans families at fonts that exist, so card
  ranks draw even where fontdb finds no system fonts (Android);
- the screen: touch-sized controls and text and always-drawn scroll bars
  (`touch_style`), cards as big as fit with narrower column gaps
  (`platform::GAP_SCALE`), a short toolbar with the rest under **Menu**
  (`mobile_menu_ui`), and every window shown as a full-screen page
  (`fit_screen`). Rows of framed choices use `wrapped_rows`, since
  egui's `horizontal_wrapped` can't wrap groups it can't measure ahead.
  Android draws edge to edge, so `src/android.rs` asks it over JNI which
  edges the system bars, gesture strips and camera cutout cover; the app
  hands that to egui as the safe area (`raw_input_hook`) and lays its
  panels out inside it (egui's root Ui covers the whole screen).
  egui-winit works out the safe area itself on iOS.

CI builds the release APK and the iOS simulator app, and lints both.

The APK is signed with the project's release key, so each version
installs over the last; Android refuses an update signed with a
different key. CI has it as two repository secrets,
`ANDROID_KEYSTORE_BASE64` (the PKCS12 keystore, base64) and
`ANDROID_KEYSTORE_PASSWORD`; the key's alias is `better-solitaire`. A tag
build fails without them, and every signed build checks the APK carries
the certificate pinned in `build.yml` (SHA-256 `335c6226...51e94705`).
To sign a local build, set `ANDROID_KEYSTORE` to the keystore's path and
`ANDROID_KEYSTORE_PASSWORD`; without them Gradle uses the debug key. The
keystore itself is not in the repository: if it is lost, every phone has
to uninstall before it can take a newer version (Android's backup may
bring its settings and records back).

To lint the phone builds locally:
`cargo clippy --release --all-targets --target aarch64-apple-ios -- -D
warnings` and `cargo clippy --release -p better_solitaire_android --target
aarch64-linux-android -- -D warnings` (`rustup target add` both first).

## Dev mode

Developer tools are hidden from players. Turn them on with either:

- the `--dev` switch: `cargo run -- --dev`, or for the app bundle
  `open -a "Better Solitaire" --args --dev`
- the environment variable `BETTER_SOLITAIRE_DEV=1` (any value except empty
  or `0`)

Dev mode adds:

- a **Developer** menu (in the menu bar on macOS, at the end of the
  toolbar on Windows and Linux) with **Preview Win Celebration**,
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
In dev mode the game keeps its own settings and records in a "Better
Solitaire Dev" folder next to the real one (it copies your real settings
there on first run, never the records), however dev mode was turned on, so
dev rage quits never count against your records.
`BETTER_SOLITAIRE_CONFIG_DIR` still overrides the folder.

## Saved files

Settings, records, the game in progress and the table picture live in the settings folder (see
`settings::config_dir`). Everything that writes there goes through
`store.rs`:

- writes go to a uniquely named temporary file, are flushed to disk, then
  renamed into place, so a crash leaves the old file or the new one;
- a file that is there but can't be read is never treated as missing: the
  game warns, starts from defaults and does not save over it; a file with
  bytes that aren't text is copied to `<name>.bad-<seconds>` before it is
  repaired;
- records are changed with `records::update`, which re-reads the file under
  the folder's lock, applies the change and writes it back, so two running
  copies of the game both count.

The game in progress is `game.txt` (`resume.rs`): the deal's seed, the
level, the clock, the move counter and the moves along the undo line
(each game's `steps()`), written after every action and on quit, and
removed once the game is won or given up. Loading replays the moves with
`Game::replay`, which refuses any move that isn't legal, with indexes
range-checked while parsing; a file that doesn't replay is ignored. Demo
runs and `BETTER_SOLITAIRE_DEAL` runs neither load nor save it.

The table picture is kept as `table-picture.<ext>` and the card back
picture as `back-picture.<ext>`, each stored in settings.txt by name only,
so the folder can move. Pictures are read and decoded on a background
thread, with size limits (256 MB file, 16384 pixels a side). A card back
picture is then shrunk to 1600 pixels at most and composited by
`Rasterizer::picture_back` (card SVG, the picture resized to the frame's
exact pixels and clipped to its rounded rectangle, the frame SVG on top),
cached per card size like the designs.

## Background work

Solver searches and picture decoding run as `job::Job`s. Dropping a job
sets its cancel flag, which the solvers check as they go, so a search that
is replaced or no longer wanted stops instead of running on. The Klondike
search also caps its recursion depth (`MAX_DEPTH`) and reports Unknown past
it, rather than risk overflowing its stack.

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
- `help`, `about`, `settings`, `appearance`, `records`, `advanced`: opens
  that window (`advanced` is Advanced options)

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

## App icon

The icon is drawn in code like the cards (`src/icon.rs`): a fan of cards
on a burst of felt, the Ace of Spades in front in mirrored shades.

- The app writes it out for packaging: `--write-iconset <dir>` (the PNGs
  `scripts/bundle-macos.sh` turns into `AppIcon.icns`), `--write-ico
  <file>` (Windows) and `--write-hicolor <dir>` (Linux).
- The app also sets the icon itself at startup, so the Dock shows it under
  a plain `cargo run`, and the title bar and taskbar show it on Windows and
  Linux. Its app id, `better-solitaire`, matches the Linux desktop entry.
- Windows and Linux get a tighter crop (`Frame::Tight`), the tile nearly
  filling the canvas as icons there do.
- The tile follows Apple's icon grid (824 square at 100 on a 1024 canvas,
  corner radius 185). Recent macOS puts any other shape inside a grey
  rounded tile of its own, so keep the art inside that tile.
