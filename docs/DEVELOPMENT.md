# Development

## Building and testing

You need the Rust toolchain from `rust-toolchain.toml` (Rust 1.95 or newer)
and Python 3 for the helper scripts. On Linux the viewer loads Vulkan or
GL, X11 or Wayland and ALSA at run time; no extra packages are needed to
build or test.

Windows (x86_64, MSVC toolchain) is experimental: the port passes Clippy
for the Windows target, and one tester has played 0.142.0-rc14 on it, but
it has had no other check on a real Windows machine. A separate workflow builds and tests it
(`.github/workflows/windows.yml`: weekly, on request and on every push to a
branch named `windows-*`; it uploads the release `viewer.exe` as the
artifact `viewer-windows` and the release archive as `release-windows`). Sound goes through WASAPI there. To check the Windows build from Linux without a
Windows linker:

```sh
rustup target add x86_64-pc-windows-msvc
cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
```

The CI `viewer.exe` can be tried under Wine (untested): download the
`viewer-windows` artifact from the workflow run, unzip it, and run
`wine viewer.exe --cube` (a GPU check without game data; Wine passes
Vulkan through to the host driver) or, with `FFXI_DATA_DIR` set to the
install as Wine sees it (`Z:\` and the Linux path), `wine viewer.exe --play`. `FFXI_AUDIO_DEVICE=null` skips the
sound device.

The game builder (`scripts/build-game.py`) and the scene certifier
(`scripts/certify-scenes.py`) are standard-library Python and need no
shell; `python scripts/test-build-game.py` checks the builder on either
system.

The check every change must pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets --no-fail-fast
FFXI_DATA_DIR="/path/to/FINAL FANTASY XI" cargo test --workspace --all-targets --no-fail-fast
python3 scripts/test-dev-tools.py
```

The first test run uses no game data. Tests that read the owned install
run only when `FFXI_DATA_DIR` is set and skip otherwise; run them with
only `FFXI_DATA_DIR` set and no other `FFXI_` variable (see "Owned-data
tests" below for the two kinds). GPU tests skip when no adapter is
available (one headless device is shared per test process).
CI (`.github/workflows/ci.yml`) runs the data-free checks on every push
to `main` and on pull requests: one lint job (the leak check, the scripts'
tests, format, Clippy) and four test jobs (`world-core`'s unit tests in
three shards, and every other test). The Windows build is separate (above).
Pushing a tag `v*` runs `.github/workflows/release.yml`, which attaches a
self-contained Linux archive to a GitHub release, and then a Windows zip
for testers (a failing Windows job leaves the Linux release up):
`scripts/stage-release.py --out NEW_DIR [--archive]` builds and lays it
out, with the launcher, every bake tool and the engine prebuilt in
`tools/` (which `build-game.py` then uses instead of cargo), the build
scripts and recipe, every source file a build step reads, the documents,
the licences and `RELEASE.json` (version and commit). It refuses
uncommitted changes unless `--allow-dirty`. The tag must be
`v` and the workspace version in `Cargo.toml` (for example `v0.140.0`),
and `CHANGELOG.md` must have a `## 0.140.0` section: the release notes are
that section (`scripts/release-notes.py TAG` prints them, and refuses a
tag that does not match; in the workflow it also turns links to files of
the repository into links to them at the tag). The workflow builds on the
Ubuntu 22.04 image so that the programs run from glibc 2.35 on. Versions follow the game builds (0.140.0 is
build 140).

Releases go through release candidates while testers try a build:

- A test round is tagged `v0.142.0-rc1`, `-rc2`, ... with the workspace
  version set to match (`version = "0.142.0-rc1"`). The workflow makes
  it a GitHub prerelease, so the launcher's update check offers it only
  to players who tick "Include test releases"; others are not offered it.
- The candidates share one `## 0.142.0` CHANGELOG section that grows with
  each round (a candidate may have its own `## 0.142.0-rc2` section
  instead; `release-notes.py` takes that first).
- Before a tag, build the game once from the release's own recipe and look
  at the end of the builder's output and at `.build/compat.tsv`: an optional
  file that could not be made (a `feature` row, such as the graphics of
  spells) does not stop the build, so nothing else tells.
- When testers are done, the version becomes `0.142.0` and the tag
  `v0.142.0`: the release every player is offered. The next round starts
  at `0.143.0-rc1`.
- A patch release (`0.142.1`) is only for an urgent fix after a release. The version shows in `viewer --version`, the window title, the
title screen's corner, the launcher, and `.build/build.json` (`version`).

Before you commit, run the leak check too. It refuses local paths, private
files, keys, e-mail addresses, unexpected binary files and install text
(a quoted sentence right after a message number) anywhere in
the tree:

```sh
python3 scripts/check-public-tree.py
```

`world-host`'s tests are built with `opt-level = 2`; the dev profile keeps
no debug info and builds incrementally.

### Owned-data tests: contract and reference

A test that reads the install is one of two kinds, chosen by the helper it
takes the install from (the `owned-tests` crate, a dev-dependency of the
crates with owned tests):

- **Contract** (`owned_tests::install()`): holds on any install at or
  above the minimum client: readers parse, the minimum client's invariants
  hold, anchors resolve, bakes succeed, structural properties. It runs
  whenever `FFXI_DATA_DIR` is set.
- **Reference** (`owned_tests::reference()`, `reference_var()`,
  `is_reference()`): asserts exact values of the install the engine was
  measured on (names, hashes, counts, byte-identical bakes, fixed ids and
  positions). It runs only when `FFXI_DATA_DIR` is that install. On any
  other install it returns early, and the test process prints one line
  (`owned-tests: ... is not the reference install (...); reference tests
  skip, contract tests run`) past the test harness's capture, so a skipped
  run is never silent.

Which install is the reference one is decided from what the tree already
commits, with no extra variable and no install fingerprint of its own
(`owned_tests::reference_check`): the install's tables and area-name rows
are exactly the minimum client's, and every entity-name and area-name
table revision world-core's rules bind an area to (the Zilart, Promathia
and Aht Urhgan zones, Norg, the regional areas) is that table's
fingerprint on the install. A client update that appends a file slot or
an area, or changes the name table of any of those areas, makes the
install another one. A patch that touches none of them is not caught:
its reference failures then show what changed.

A test that has not been classified counts as a reference test (the
`FFXI_DATA_DIR` reads of the tests take `reference()`). Make a new owned
test a contract test when its assertions hold on any supported install;
when only part of it does, assert that part and return early unless
`owned_tests::is_reference()`. Tools and examples read `FFXI_DATA_DIR`
directly; the split is for tests only.

On the reference install every owned test runs, as before. To see what a
later client would do, point `FFXI_DATA_DIR` at a view of the install
that is not the reference one. On Linux,

```sh
cargo run -p owned-tests --example appended_npc_view -- "/path/to/FINAL FANTASY XI" VIEW
FFXI_DATA_DIR=VIEW cargo test -p formats
```

makes one in the new folder VIEW (every file linked, Norg's entity-name
table a copy with one row appended, as a patch adding an NPC would) and
runs a crate's tests against it: the reference tests skip and the
contract tests run. Delete VIEW afterwards. The creature readers refuse a
file whose real path leaves the install, so in such a view no rig converts
(`rekey` reports the rigs `missing` there); a contract test that converts
rigs needs a copied view instead.

### Kept reach fills

The Assault reach tests in `asset-cache` (`assault_*_reach_*` and
`assault_imperial_agent_rescue_gates_open_the_way_to_the_hatches`) fill
the character's reach over an area's owned floor, which takes from a
second to a minute a fill. Each fill is kept in `target/reach-fills`
(under `CARGO_TARGET_DIR` when the build sets it) under a key of all it
is made from: the reach code's source (`navigation::REACH_CODE`), the
collision world's fingerprint, the kind of fill and its arguments. A
later run reads a fill back only when every one of them is the same, so
the first run after a change to the reach or collision code, the install
or a mission's places fills again, and a run with nothing changed takes
seconds (the Assault tests: about 3 minutes, then about 8 seconds, in
release). The fills hold floor read from the install and stay out of the
tree; old fills are not removed, so delete the folder (or `cargo clean`)
to reclaim the space (about 90 MB for one set).

### After updating the reference install

When the reference install itself is updated to a later client, the
committed expectations measured on it (landscape and rig fingerprints,
table revisions, actor ids, talk-line numbers) may change. Run the
`rekey` tool ([TOOLS.md](TOOLS.md)) against it into a new folder, review
its report and proposed changes, apply the ones you accept (each changed
identity needs a save upgrade path; see CLAUDE.md, Identities), then run
the owned tests with `FFXI_DATA_DIR` set: once the rules' table revisions
match the updated install, it is the reference install again and the
reference tests run against it.

## Trying a change without building the whole game

A full build is about 35 minutes and 45 GB, so do not run one to try a
change in play. The builder resumes, and its `engine` step only copies the
viewer binary, so a built game you already have can be given a new engine
in a couple of minutes:

```sh
# 1. Make the trial its own build folder, so the build you play stays as it
#    is. Hard links share the baked data, so this costs no disk.
cd /path/to/builds
cp -al build-you-play trial-name
rm trial-name/engine                    # the step writes a new one
rm -rf trial-name/.build && cp -a build-you-play/.build trial-name/.build

# 2. Compile the change and drop it in. Run this from the tree you are
#    changing: the builder compiles the viewer of the source tree it lives in.
cd /path/to/source
python3 scripts/build-game.py --data "/path/to/FINAL FANTASY XI" \
    --out /path/to/builds/trial-name --only engine
```

`trial-name` then appears in the launcher beside the other builds, with the
engine you just built and the baked data of the build it was copied from.
Delete the folder when you are done; the original keeps its own files.

The copied `.build/build.json` still names the old source commit, so correct
it before you trust what the launcher shows, and before you report results:
it should hold the commit you built from and whether that tree was clean.

Notes:

- `--only STEP` runs one step and nothing else; `python3
  scripts/build-game.py --out DIR --list` names them. Rebuilding the
  engine is the only step a Rust-only change needs.
- A copy made with hard links shares every baked file with the original, so
  a step that rewrites one of them changes both. Remove the files a step
  will write before running it (as with `engine` above), or copy those
  files instead of linking them.
- `--only` over a finished build keeps that build's record, so the trial
  still counts as a complete build for the launcher.
- A setting added by the change is not on for a player whose settings file
  predates it. Say so when you hand a trial over, or the trial looks
  unchanged.
- Saves are shared with the build you normally play. Back them up (the
  launcher does it) or play a throwaway character when the change touches
  something a save records.
- To reach what the change touches without playing up to it, see
  [Testing in play with debug commands](#testing-in-play-with-debug-commands).

## Testing in play with debug commands

Much of the game sits behind progress: a stable wants the Chocobo License
and a level, a Trust call wants a learned spell, a synthesis wants a
crystal and materials, a far area wants the walk there. The `/debug` chat
commands give a test character those things directly, so a change can be
tried in minutes. They are ENGINE-AUTHORED and not part of the game.

They are off in a normal game. The host refuses every one of them unless
the game was started with `FFXI_DEBUG_GRANTS=1`, and `/debug` then only
says they are off.

### Steps

1. **Use a save folder kept for testing.** A grant changes the character
   as play does, and a save made afterwards keeps it; nothing marks the
   character. Copy your saves somewhere and point the game at the copy,
   or start from an empty folder and make a new character:

   ```sh
   cp -a ~/.local/share/ffxi-new-engine/saves /path/to/test-saves
   ```

2. **Start the game from a terminal with the switch on.** From a built
   game's folder:

   ```sh
   FFXI_DEBUG_GRANTS=1 FFXI_SAVE_DIR=/path/to/test-saves ./play.sh
   ```

   To test an engine you just compiled, put it in a trial build first
   ([Trying a change without building the whole game](#trying-a-change-without-building-the-whole-game))
   and start that build the same way. From the launcher, tick
   **Debug commands for testers** on its Settings page instead: Play then
   starts the game with the switch on (the launcher plays its own saves
   folder, so point that at a copy first).

3. **Load the character and open chat** with T. `/debug` on its own lists
   the commands; a command that changes nothing says why.

4. **Type the command and press Enter.** What was given is written to the
   log (F3 shows it), each line starting with "Debug:".

5. **Test, then throw the test saves away** (or keep them for the next
   test). Start the game without the switch to play normally.

### Commands

| Command | Gives |
|---|---|
| `/debug` | The list |
| `/debug licence` | The Chocobo License, so a stable rents to the character (the stable's level still applies) |
| `/debug trust` | The first Trust spell, learned; call it from the Trust menu in a field |
| `/debug gil` | 10,000 gil |
| `/debug ride` | A chocobo ride, started where the character stands (not inside the Mog House, in a conversation or in a fight) |
| `/debug level N` | The main job raised to level N (1 to 99; never lowered) |
| `/debug item ID [COUNT]` | An item by its number, up to 99 of it: a catalog item to the bag, a crafting item (crystals, materials) to its satchel |
| `/debug warp AREA` | Travel to the area whose name holds AREA (an exact name first), as the area list names it |
| `/debug at X Y Z` | Move the character to the ground at a place of the area, in whole metres (Y is up) |
| `/debug mog` | Into the Mog House of this town |
| `/debug npc NAME` | Move the character a step from the actor of this area whose name holds NAME (an exact name first), facing it |

### Examples

| To test | Type |
|---|---|
| The rider and the mount, anywhere | `/debug ride`, then ride; `/dismount` gets off |
| A real rental at a stable | `/debug level 20`, `/debug licence`, `/debug gil`, `/debug npc` with the stable renter's name, then talk to the renter |
| A shop, a quest giver or a mission NPC | `/debug warp` to its area, `/debug npc` with its name, then talk |
| A Trust call | `/debug trust`, `/debug warp west ronfaure` (a call needs a field), then call it from the Trust menu |
| The past areas' chocobo | `/debug warp` to an area whose name ends in `[S]`, then `/debug ride` |
| A synthesis and its three results | `/debug item 4096 12` (fire crystals) and the recipe's materials, or `/debug gil` and let the Synthesis menu's Recipes page buy them |
| A monster camp or a door in a far area | `/debug warp` there, with `/debug level` high enough to survive |

### Adding a command

A grant is a variant of `world_core::debug_grants::Grant`: give it its
request bytes (`encode`, `decode`), its chat words (`parse`), a refusal
(`about`) and a log line (`line`), then do the work in
`authority::chocobo_actions::debug_grant`, which already refuses when the
grants are off. Add it to `LIST`, to the host test
`debug_grants_are_refused_until_enabled_and_then_given_once`, and to the
tables above. A command that needs the viewer rather than the host (as
`warp` does, since the viewer loads areas, and `npc`, which finds the
actor by name before asking the host to move the character) is caught
in `viewer/src/chat.rs` before the grants are parsed.

Keep a grant to what play could reach: it should leave the character in
a state the game can produce, so a save made after it still loads.

## Helper scripts

| Script | Use |
|---|---|
| `scripts/dev-check.py --label NAME -- cargo ...` | Runs one Cargo command with timing and a log, one at a time, with owned-data tests off |
| `scripts/parallel-tests.py` | Builds every test target once, then runs all test binaries at once (same tests, shorter wall time) |
| `scripts/build-cache.py` | Reports or trims rebuildable compiler caches under `target/` within a size budget |
| `scripts/test-dev-tools.py` | The scripts' own tests |
| `scripts/build-game.py`, `scripts/game-recipe/` | Builds the whole game from the source and your install ([TOOLS.md](TOOLS.md)); `scripts/test-build-game.py` tests it without game data |
| `scripts/certify-scenes.py` | Runs every cutscene candidate through the viewer and lists the ones that pass (the builder's `certify` step) |
| `scripts/check-public-tree.py` | The leak check (above) |
| `scripts/ci-test-shard.py --crate NAME --shard I/N` | Runs one share of a crate's unit tests; CI uses it to split `world-core` |
| `scripts/field-pets.py --lsb DIR --out NEW` / `--check` | Writes or checks the field masters' pet rows from a LandSandBoat checkout ([TOOLS.md](TOOLS.md)) |
| `scripts/compare-triggers.py --lsb DIR --ours FILE --out NEW` | Lists the mission and quest triggers that differ from a LandSandBoat checkout's scripts ([TOOLS.md](TOOLS.md)) |
| `scripts/make-logo.py` | Renders `docs/logo.png` (needs Pillow and the Cinzel font) |
| `scripts/build-item-model-table.py`, `audit-retail-model-candidates.py`, `audit-wardrobe-eligibility.py` | Authoring and audit tools for the item model table (`content/wardrobe/`), run over your own data |

## Workspace layout

| Crate | Role |
|---|---|
| `formats` | Clean-room readers for the client's files ([research/README.md](research/README.md)) |
| `asset-cache` | Converts owned data into baked caches; bake and audit examples ([TOOLS.md](TOOLS.md)) |
| `engine`, `renderer`, `animation` | ECS and timing, the wgpu renderer, skeletal playback |
| `ui`, `audio` | Interface drawing and fonts; music and sound through ALSA (WASAPI on Windows) |
| `world-core` | Game rules, content tables, the intent protocol, collision |
| `world-host` | The embedded single-player host: sessions, entry, saves |
| `viewer` | The binary: front end, play, the check and verify modes |
| `launcher` | The launcher app (egui): play, check, build, switch builds, back up saves ([LAUNCHER.md](LAUNCHER.md)) |
| `owned-tests` | Test support: the contract and reference owned-data test helpers and the reference-install check |

The viewer only presents: it sends intents to the host, and the host owns
every rule, the world state and the saves. The host ticks at a fixed 60 Hz.

## Rules for changes

- **Clean room.** Formats are derived from the owned data; engine code is
  written for this project. Emulator code is a behavioural reference
  only; data tables may be copied with a licence header (see
  [content-authoring.md](content-authoring.md) and
  [research/provenance.md](research/provenance.md)).
- **No game data in the repository.** Caches, captures and saves stay
  outside Git.
- **Saves stay compatible.** Save records and content tables carry
  identities (fingerprints of their rules or text). A change that moves a
  stored identity needs an upgrade path; a new build upgrades older saves
  and keeps a backup. `world_core::licence_text` shows how a comment-only
  change keeps a stored identity.
- **Label authored content.** What the engine invents where the original
  server's behaviour is unknown is marked ENGINE or ENGINE-AUTHORED.

## Environment variables

| Variable | Meaning |
|---|---|
| `FFXI_DATA_DIR` | The owned install (`.../FINAL FANTASY XI`); enables owned-data tests |
| `FFXI_SAVE_DIR` | The save root (saves, `settings.toml`, `interface.toml`); without it `%LOCALAPPDATA%\ffxi-new-engine\saves` on Windows |
| `FFXI_EVENTS` | A baked events cache; enables cutscenes |
| `FFXI_BGM_FILE` | An owned BGW music file for `--play` / `--bake` |
| `FFXI_AUDIO_DEVICE` | ALSA device on Linux, WASAPI endpoint ID on Windows (default `default`; `null` plays to no device; `file:PATH` records instead: one raw 16-bit file per stream, `PATH.0`, `PATH.1`, ..., at the rate and channels the log names) |
| `FFXI_NO_GAMEPAD` | Turns the gamepad off |
| `FFXI_CAMPAIGN` | Selects the nation campaign for the viewer's catalog checks only; never set it for `cargo test` |
| `FFXI_DEBUG_GRANTS` | `1` turns the `/debug` chat commands on, in the normal game ([Testing in play with debug commands](#testing-in-play-with-debug-commands)) |
| `FFXI_DEBUG_GAMEPLAY` | `1` swaps the game's interface for the development controls (no game menus); not needed for `/debug` |

The engine logs at info by default; `RUST_LOG` adds more by target. For
the actors that stream by distance (town residents and field monsters),
`RUST_LOG=stream=debug` logs each body built (its distance and build time)
and each actor that starts to fade in (its distance and the draw distance).
A frame that spends more than 12 ms building bodies is logged at info
(`stream`) without it.

Most other `FFXI_*` variables point the viewer at one baked cache (`FFXI_UI_SKIN`,
`FFXI_ZONE_MUSIC`, `FFXI_NPC_MODELS`, ...); the bake example that writes a
cache names the variable that reads it.
The creature model registries `FFXI_EVENT_CREATURES`, `FFXI_NPC_MODELS` and
`FFXI_TRUST_MODELS` are shelves (`asset_cache::creature_registry::Shelf`):
opening one reads only its manifest, a rig is read and checked the first
time an actor needs it, and a shelf keeps a byte budget of rigs decoded
(96 MiB of encoded rigs each, `EVENT_KEPT`), forgetting the
least recently used first; a forgotten rig still drawn stays shared.
