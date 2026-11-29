# Development

## Building and testing

You need the Rust toolchain from `rust-toolchain.toml` (Rust 1.87 or newer)
and Python 3 for the helper scripts. On Linux the viewer loads Vulkan or
GL, X11 or Wayland and ALSA at run time; no extra packages are needed to
build or test.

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
only `FFXI_DATA_DIR` set and no other `FFXI_` variable. GPU tests skip when
no adapter is available (one headless device is shared per test process).
CI (`.github/workflows/ci.yml`) runs the data-free checks on every push
to `main` and on pull requests.

`world-host`'s tests are built with `opt-level = 2`; the dev profile keeps
no debug info and builds incrementally.

## Helper scripts

| Script | Use |
|---|---|
| `scripts/dev-check.py --label NAME -- cargo ...` | Runs one Cargo command with timing and a log, one at a time, with owned-data tests off |
| `scripts/parallel-tests.py` | Builds every test target once, then runs all test binaries at once (same tests, shorter wall time) |
| `scripts/build-cache.py` | Reports or trims rebuildable compiler caches under `target/` within a size budget |
| `scripts/test-dev-tools.py` | The scripts' own tests |
| `scripts/build-item-model-table.py`, `audit-retail-model-candidates.py`, `audit-wardrobe-eligibility.py` | Authoring and audit tools for the item model table (`content/wardrobe/`), run over your own data |

## Workspace layout

| Crate | Role |
|---|---|
| `formats` | Clean-room readers for the client's files ([research/README.md](research/README.md)) |
| `asset-cache` | Converts owned data into baked caches; bake and audit examples ([TOOLS.md](TOOLS.md)) |
| `engine`, `renderer`, `animation` | ECS and timing, the wgpu renderer, skeletal playback |
| `ui`, `audio` | Interface drawing and fonts; music and sound through ALSA |
| `world-core` | Game rules, content tables, the intent protocol, collision |
| `world-host` | The embedded single-player host: sessions, entry, saves |
| `viewer` | The binary: front end, play, the check and verify modes |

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
| `FFXI_SAVE_DIR` | The save root (saves, `settings.toml`, `interface.toml`) |
| `FFXI_EVENTS` | A baked events cache; enables cutscenes |
| `FFXI_BGM_FILE` | An owned BGW music file for `--play` / `--bake` |
| `FFXI_AUDIO_DEVICE` | ALSA device (default `default`) |
| `FFXI_NO_GAMEPAD` | Turns the gamepad off |
| `FFXI_CAMPAIGN` | Selects the nation campaign for the viewer's catalog checks only; never set it for `cargo test` |

Most other `FFXI_*` variables point the viewer at one baked cache (`FFXI_UI_SKIN`,
`FFXI_ZONE_MUSIC`, `FFXI_NPC_MODELS`, ...); the bake example that writes a
cache names the variable that reads it.
