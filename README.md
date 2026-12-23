# Better Solitaire

A native desktop solitaire app written in Rust with egui. It has four
games, a solver that knows whether a deal can still be won, and a lot of
silliness when you win or give up.

## Games

- **Klondike** (draw one or draw three)
- **Pyramid**
- **FreeCell**
- **Spider** (one, two or four suits)

## Features

- **Graded deals:** Easy, Medium and Hard deals are all proven winnable,
  and every game also has random deals. (Four-suit Spider has only random
  deals for now.)
- **Hints** that follow a proven winning line where one exists.
- **"Am I stuck?":** asks the solver whether you can still win. After you
  give up, it tells you which move lost the game.
- **Rage quit,** in eighteen styles: punch, table flip, chainsaw, nuke, the
  cat and more.
- **Win celebrations** (fireworks, dominoes, a disco and more) and animated
  deal styles.
- **Your own pictures** on the table and the card backs.
- **Records** for every game and level.
- **Picks up where you left off:** the game in progress is saved when you
  quit.
- **Two-colour decks only,** with bright reds, so the cards stay easy to
  read for colour-blind players.

## Download

Windows and Linux builds come from GitHub Actions: open the latest
successful run under **Actions** and download **Windows** or **Linux**
from its artifacts (tagged versions are also on the **Releases** page).

- **Windows:** unzip and run `Better Solitaire.exe`. It isn't signed, so
  SmartScreen may warn the first time: choose **More info**, then **Run
  anyway**.
- **Linux:** unpack the tarball and run `./install.sh`. That installs it
  for you alone under `~/.local` and adds it to the Games menu.

## Building

You need a recent stable Rust toolchain (edition 2024).

```sh
cargo run --release
```

- `scripts/check.sh` runs the build, tests, clippy and `cargo audit`.
- `scripts/bundle-macos.sh` builds a macOS `.app`;
  `scripts/package-linux.sh` builds the Linux tarball.
- iOS and Android versions are early scaffolding: `scripts/ios-app.sh`
  and `scripts/android-build.sh` (see DEVELOPING.md).

See [DEVELOPING.md](DEVELOPING.md) for how it's put together,
[HELP.md](HELP.md) for how to play (the same help is built into the app),
and [ROADMAP.md](ROADMAP.md) for what's done and what's next.
