# Platforms: desktops, phones and tablets

How the game copes with the differences between macOS, Windows, Linux,
Android and iOS: where things stand, what is wrong, and the plan. Written
so work can pick up on any machine. Build and setup details are in
DEVELOPING.md; the wider plans are in ROADMAP.md.

## Where things stand (2026-12-26)

The first round of phone work (on the `mobile-fixes` branch, merged into
`main` and released as v0.4.0 on 2026-12-26), oldest first:

- sound effects on phones and tablets (rodio's cpal plays through AAudio
  on Android, CoreAudio on iOS);
- touch-sized controls and text (`touch_style`), cards always as big as
  fit, a short toolbar (New game, Undo, Hint, Rage quit, Menu) with the
  rest in a Menu window (`mobile_menu_ui`), windows kept on the screen
  (`fit_screen`), the deal name moved from the status bar to the menu;
- Android's system bar and camera cutout insets, read over JNI
  (`src/android.rs`) and handed to egui as the safe area
  (`raw_input_hook`); the panels are laid out inside it;
- one signing key for every Android build, so updates install over each
  other (see Signing below);
- saving on Android: Rust's `File::lock` is unsupported there, so every
  save failed; `store::with_lock` now saves without a lock where the
  platform has none;
- a Jumbo deck (the biggest corner index), the default on phones, with
  face-up cards fanned further apart there (`platform::FAN_STRETCH`);
- a clean restart: Android sometimes starts the activity again in the same
  process, which winit can't do (one event loop per process), so the
  process now exits when the game's loop ends;
- every window shown as a full-screen page, with bigger touch text and
  always-drawn scroll bars; narrower column gaps so cards are wider; the
  safe area also clear of the gesture strips along the top and bottom
  edges (taps near the top were pulling down the notification shade);
- the Appearance choices wrap at the screen's width (`wrapped_rows`, with
  a headless test at phone width).

Checked on a Pixel 9 Pro XL (Android 17, 1008x2244 pixels at 2.25, so 448
x 997 points): the app starts, deals and plays sound; the toolbar fits
and sits clear of the camera and the top gesture strip; the status bar
sits above the bottom one; settings, records and the game in progress
save; a new build installs over the last without uninstalling; the Menu
and Appearance pages fill the screen and wrap (all five decks show);
Jumbo reads well on the board.

iOS has never run: there is no simulator runtime on the Mac yet (Xcode >
Settings > Components). CI builds the simulator app.

### Known problems

- **Pages are desktop windows stretched to the screen.** They fill it and
  scroll, but only Menu and Appearance have been checked on the phone;
  Settings, Sounds, Records, Help and About may still have rows that
  don't fit. Closing a page is the small X in its title bar.
- **Hover**: thirteen tooltips, and "Am I stuck?" explains when it opens
  only on hover. Phones have no hover. (On touch the Menu shows the "Am I
  stuck?" note as text; the rest are still hover-only.)
- **Keyboard and mouse words**: "(H)", "(M)", "(F1)", "or drop one on the
  window", and HELP.md says "click" throughout.
- **No back gesture**: Android's back does not close a window or the
  menu.
- **No photo picker**, so phones can't use a picture for the table or the
  card back (the buttons are hidden there).
- **The band behind the camera is black**, not felt: the felt painted
  under the whole screen (in `ui`) doesn't show there yet.
- **The first start after an update** logs `EventLoop can't be recreated`:
  Android restarted the activity in the old process. That process now
  exits and a fresh one starts, so it recovers, but it is worth watching.
- **Releases**: the v0.3.1 APK on GitHub (and earlier ones) was signed
  with a throwaway key. Anyone who installed it has to uninstall once
  before a newer, properly signed version will install. Android's own
  backup (`allowBackup` in the manifest) usually brings the settings and
  records back on the reinstall: on the Pixel, a fresh install restored
  the earlier choice of deck. From the next release on, updates install
  over each other.

## The plan

The UI was designed for a mouse and floating windows, and the phone was
fitted in with `if platform::MOBILE` patches. Rather than keep patching,
make the differences explicit. In order:

1. **Choose the layout from the screen, not the operating system.**
   Replace the compile-time `platform::MOBILE` switches in the UI with a
   runtime form, *desktop* (mouse, windows, keyboard) or *touch* (phone
   or tablet), worked out from the screen size and the kind of input. A
   tablet, or a phone in landscape, can then get a roomier touch layout.
   Keep compile-time switches only for what really differs per OS (the
   file dialog, extra windows, JNI).
   *Done when:* the UI asks the form, not `MOBILE`.
2. **A phone preview on the desktop.** `BETTER_SOLITAIRE_FORM=phone`
   (and `tablet`) opens a window the size of a phone, with the touch form
   and a pretend safe area, so a layout can be checked in seconds rather
   than through a CI build and a phone (about five minutes a round).
   *Done when:* the Pixel screenshots and the preview agree.
3. **Separate each panel's contents from the window around it.**
   Appearance, Settings, Sounds, Records, Help and About each become
   content that lays itself out for the width it is given (wrapping rows,
   columns from the width, nothing at a fixed width). The desktop keeps
   floating windows; touch shows one panel at a time as a full-screen
   page with a Back button, and Android's back gesture closes it. Start
   with Appearance.
   *Done when:* every option in every panel can be reached on the phone.
4. **Every cue works without hover or a keyboard.** On touch, tooltips
   become visible text or a small info button, shortcut hints are left
   out, and HELP.md has touch wording ("tap", "drag") where it differs.
   *Done when:* nothing on touch depends on hovering or a key.
5. **Layout tests.** Render every panel and the board without a window
   (egui headless) at phone, tablet and desktop sizes, and fail if a
   control falls outside the screen or overlaps another. This catches the
   cut-off-decks kind of bug for good.
   *Done when:* the tests fail on the current Appearance and pass after
   step 3 (check they really fail first).
6. **Later**: photo pickers (Android's photo picker over JNI, iOS's
   PHPicker); a capability list in `src/platform.rs` (file picker, extra
   windows, keyboard, hover, haptics); tap-to-select as well as dragging;
   haptics; landscape phones.

Steps 1 and 2 first (they make the rest cheaper to check), then 3 and 4
panel by panel, with step 5 growing alongside. Work on a branch, merge
into `main` in pieces as they work, and tag releases as they are good
enough to hand out.

## Testing on an Android phone

There is no Android SDK on either development machine; CI builds the APK
(about five minutes for the Android job), and adb installs it.

1. On the phone: Settings > System > Developer options > **USB
   debugging** on (separate from developer options itself). Plug it in,
   set the USB mode to File transfer if asked, and accept "Allow USB
   debugging?" (tick Always allow). Some cables only charge.
2. adb: on the Mac, `brew install --cask android-platform-tools` (it is at
   `/opt/homebrew/bin/adb`); on Windows, `winget install
   Google.PlatformTools`. `adb devices -l` should list the phone as
   `device` (`unauthorized` means the prompt on the phone wasn't
   accepted).
3. Build a branch on CI: `gh workflow run build.yml --ref <branch>`,
   then `gh run list --branch <branch> --limit 1` for its id.
4. Install and look:

   ```
   gh run download <run-id> -n Android -D apk
   adb install -r apk/better-solitaire-*-android.apk
   adb shell am start -n dev.bettersolitaire.app/android.app.NativeActivity
   adb exec-out screencap -p > screen.png
   adb logcat -d | grep RustStdoutStderr
   ```

   The game's `eprintln!` output shows in logcat under
   `RustStdoutStderr`. Check the screen is on (`adb shell dumpsys power |
   grep mWakefulness`) before trusting a black screenshot.

Useful facts from the phone: `adb shell wm size` and `wm density` give
the screen (points = pixels / (density / 160)); `adb shell dumpsys window
| grep InsetsSource` lists the system bars and camera cutout.

## Signing

Android refuses an update signed with a different key than the installed
app, so every build is signed with the project's release key (alias
`better-solitaire`, a PKCS12 keystore, certificate SHA-256
`335c6226...51e94705`, valid to 2056).

- CI has it as the repository secrets `ANDROID_KEYSTORE_BASE64` and
  `ANDROID_KEYSTORE_PASSWORD`. Nothing else is needed to build signed
  APKs from any machine: push and let CI build.
- The keystore and its password are kept outside the repository, on the
  Mac in `~/.android/better-solitaire/` (`release.p12`, `password.txt`).
  They should be backed up somewhere safe; if they are lost, every phone
  has to uninstall before it can take a newer version.
- To sign a local build (on a machine with the SDK), copy the keystore
  there and set `ANDROID_KEYSTORE` and `ANDROID_KEYSTORE_PASSWORD`; see
  DEVELOPING.md.
