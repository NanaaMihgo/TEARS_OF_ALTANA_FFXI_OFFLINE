# CLAUDE.md

Guidance for AI coding assistants (and a quick orientation for people)
working in this repository.

## What this is

Tears of Altana Offline is an offline, single-player reimplementation of the
FINAL FANTASY XI client and its game world, in Rust on `wgpu`. It ships no
game content: it reads the data files of an install the player owns. The
older working name "FFXI New Engine" survives in some names
(`ffxi-new-engine` folders, `FFXI_*` variables); leave those as they are,
because saves and settings depend on them.

Read these before a larger change:

- [README.md](README.md): overview, build and run, licences.
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): the checks, scripts,
  environment variables, rules for changes.
- [docs/STATUS.md](docs/STATUS.md) and [docs/ROADMAP.md](docs/ROADMAP.md):
  what works, what is missing, what is next.
- [docs/TOOLS.md](docs/TOOLS.md): bake tools, viewer modes, the game builder.
- [docs/content-authoring.md](docs/content-authoring.md): the content tables.
- [docs/research/provenance.md](docs/research/provenance.md): the clean-room
  rules.

## Hard rules

1. **No game data in the tree.** Nothing read from an install may be
   committed: no assets, dialogue, names, measured heights, zone
   fingerprints or baked caches, not even small binary records. Tables name
   owned ids and the engine resolves them at run time or at bake time. The
   only binary files allowed are the bundled fonts and `docs/logo.png`.
2. **Nothing private in the tree.** No local paths (home folders, mounted
   drives), user names, e-mail addresses, keys, saves or settings files.
   Use placeholders such as `/path/to/FINAL FANTASY XI`. Run
   `python3 scripts/check-public-tree.py` before every commit; CI runs it
   too and fails on a finding.
3. **Clean room.** Engine code is written for this project. File formats
   are derived from owned data. Server-emulator code is a behavioural
   reference only: never copy or transliterate it. LandSandBoat *data
   tables* may be copied, with the SOURCE / LICENSE / Modified header that
   `docs/content-authoring.md` shows, and listed in `NOTICE`
   (GPL-3.0-or-later).
4. **Label authored content.** Where the engine invents behaviour that
   neither the install nor LandSandBoat holds, mark it `ENGINE` or
   `ENGINE-AUTHORED`. Do not present an authored value as a retail one.
5. **Never set `FFXI_CAMPAIGN` for `cargo test`.** It is for the viewer's
   catalog checks only. Owned-data tests run with `FFXI_DATA_DIR` set and no
   other `FFXI_` variable.
6. **Do not touch a player's saves.** Tools and tests use a new, empty
   folder of their own. Bake and verify tools write only to a new output
   path and never overwrite.

## Commands

```sh
# The checks every change must pass (the same ones CI runs):
python3 scripts/check-public-tree.py
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets --no-fail-fast
python3 scripts/test-dev-tools.py
python3 scripts/test-build-game.py

# Faster and narrower:
cargo test -p world-core some_test_name       # one crate, tests matching a name
python3 scripts/parallel-tests.py             # every test binary at once
cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
                                              # checks the Windows build from Linux

# Running:
cargo run --release -p viewer -- --cube       # GPU check, no game data
FFXI_DATA_DIR="/path/to/FINAL FANTASY XI" cargo run --release -p viewer -- --play
python3 scripts/build-game.py --data "/path/to/FINAL FANTASY XI" --out DIR   # the whole game
cargo run --release -p launcher               # the launcher app
```

Things to know about the tests:

- Without `FFXI_DATA_DIR`, tests that need the install skip. So a green run
  without it does not cover the readers and bakes against real data; say so
  when you report results.
- Owned-data tests are *contract* tests (`owned_tests::install()`: hold on
  any install at or above the minimum client) or *reference* tests
  (`owned_tests::reference()`: exact values, run only when the install is
  the reference one, detected from the committed table revisions; on
  another install they skip with one printed line). An unclassified owned
  test is a reference test. `rekey` (an `asset-cache` example) compares
  the committed expectations with an install. See docs/DEVELOPMENT.md.
- GPU tests skip when there is no adapter.
- `world-core` has about 3,300 unit tests and takes several minutes; filter
  by name while iterating and run the whole crate before you finish.
- The full game build takes about 35 minutes and 45 GB. Do not start it to
  test a small change; `--only STEP,...` rebuilds single steps and
  `scripts/test-build-game.py` tests the builder without game data.

## Architecture

| Crate | Role |
|---|---|
| `formats` | Clean-room readers for the client's `.dat` files |
| `asset-cache` | Bakes owned data into caches; about 290 bake and audit examples |
| `engine`, `renderer`, `animation` | ECS and timing, the wgpu renderer, skeletal playback |
| `ui`, `audio` | Interface drawing and fonts; sound (ALSA, WASAPI on Windows) |
| `world-core` | Game rules, content tables, the intent protocol, collision |
| `world-host` | The embedded single-player host: sessions, entry, saves |
| `viewer` | The engine binary: front end, play, check and verify modes |
| `launcher` | The egui launcher: play, check, build, switch builds, back up saves |

- **The viewer only presents.** It sends intents to the host; the host owns
  every rule, the world state and the saves, and ticks at a fixed 60 Hz.
  Put game logic in `world-core` or `world-host`, not in the viewer.
- **Content is text.** Tables under `crates/world-core/content/` are
  compiled in with `include_str!`, parsed and validated at start-up, and a
  parser refuses anything it does not understand. Add a test with a new
  table.
- **Identities.** Many tables and save records carry a fingerprint of their
  rules or text, which saves and caches store. Changing such a table changes
  its identity and needs a save upgrade path; check the module's
  `identity()` and its tests first. A comment-only change must keep the
  identity (`world_core::licence_text` shows how).
- **The game is built, not committed.** `scripts/build-game.py` runs the
  bake tools in order from the recipe in `scripts/game-recipe/` (`*.bakes`
  tables, `*.py` step lists). Steps are resumable and keyed by their inputs.
  Area data is kept as text plans (`scripts/game-recipe/world/*-plan`) that
  hold only authored fields; `world_plan bake` makes the binary files from a
  plan and the player's install. Edit plans, never add baked files.
- **One launch description.** `scripts/game-recipe/launch.json` says how a
  build starts; the builder copies it into the build and generates `play.sh`
  from it, and the launcher reads it. Change the launch environment there
  only.

## Conventions

- Rust 1.95 or newer (the launcher's egui needs it); edition 2021. Code must
  be `rustfmt`-clean and free of Clippy warnings.
- Scripts are standard-library Python 3.10+ and must run on Linux and
  Windows: no shell, no `bash`-only steps, paths through `pathlib`, text
  files opened as UTF-8. Lists in environment variables are joined with
  `os.pathsep` and read with `std::env::split_paths`.
- Commit messages: a short area prefix and a plain summary, for example
  `fix(launcher): long pages scroll`, `build-game: run on Windows without a
  shell`, `docs: ...`, `ci: ...`. Work is committed on a branch and reaches
  `main` through a pull request.
- Keep the documentation true. When a change adds a mode, a setting, a
  script, a step or a gap, update the matching file in `docs/` in the same
  commit. Do not write claims you have not checked.
- Documentation is plain: say what a thing does and how to use it; no
  internal ticket numbers or private build names (the leak check refuses
  them in `README.md` and `docs/`).

## Platform state

Linux is the tested platform. The Windows port of the engine, the builder
and the launcher passes Clippy for the Windows target, but it has not been
built or played on a real Windows machine yet. Treat anything
Windows-specific as unverified until `.github/workflows/windows.yml` has
built it (it runs weekly, on request, and on pushes to `windows-*`
branches), and keep the documents saying so until someone has played it.
