# Working on Better Solitaire

Notes for anyone (people or coding assistants) picking the project up, on
the Mac or the Windows machine.

## Where to look

- DEVELOPING.md: building, testing, packaging, CI, and how the code is
  laid out.
- ROADMAP.md: what is done and what is planned.
- PLATFORMS.md: desktops versus phones and tablets: where the phone work
  stands, its known problems, the plan, and how to test on an Android
  phone.
- HELP.md: the player's help, compiled into the app; keep it in step with
  what the game does.

## How work is done here

- Run `scripts/check.sh` (release build, tests, clippy with warnings as
  errors, cargo audit) before every commit, and commit after each feature
  rather than in one large batch. Never `git commit --no-verify`.
- For phone and iOS changes, also lint those targets (commands in
  DEVELOPING.md, iOS and Android); clippy on the host does not see code
  behind `cfg(target_os = ...)`.
- A test that guards a fix must be seen to fail without the fix: break
  the code and check the test goes red.
- When fixing a bug, look for the same shape elsewhere and fix those too.
- Never put elapsed-time claims in the docs ("after weeks of..."); dates
  are fine.
- The user is colour-blind: never a four-colour deck, and keep the reds
  bright.

## Writing style

For docs, commit messages, UI text and HELP.md: plain ASCII only, no em
dashes (use `--` if a dash is unavoidable), and no emojis.
