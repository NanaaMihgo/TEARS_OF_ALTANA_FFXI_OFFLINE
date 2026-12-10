<p align="center">
  <img src="docs/logo.png" alt="Tears of Altana Offline" width="640">
</p>

<p align="center">
  <a href="https://github.com/NanaaMihgo/TOAO_FFXI_OFFLINE/actions/workflows/ci.yml"><img src="https://github.com/NanaaMihgo/TOAO_FFXI_OFFLINE/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="NOTICE"><img src="https://img.shields.io/badge/licence-MIT%20%2B%20GPL--3.0--or--later-blue" alt="Licence: MIT + GPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/rust-1.95%2B-orange?logo=rust" alt="Rust 1.95+">
  <img src="https://img.shields.io/badge/platform-Linux-lightgrey?logo=linux&logoColor=white" alt="Platform: Linux">
  <img src="https://img.shields.io/badge/Windows-experimental%2C%20untested-lightgrey" alt="Windows: experimental, untested">
</p>

# Tears of Altana Offline

An offline, single-player reimplementation of the FINAL FANTASY XI client and
its game world, written from scratch in Rust on `wgpu`. One native program,
no Wine, no server.

**It ships no game content.** It builds the game from a FINAL FANTASY XI
install you own (PlayOnline or Steam) and reads only that. A personal
project, not affiliated with or endorsed by Square Enix.

## Features

- **The game, rebuilt from your install:** zones, models, motions, music,
  interface art and event scripts, read by the project's own file readers.
- **Its own game rules,** run by an embedded host: combat, jobs to level 99,
  quests, story missions and saves.
- **Content:** a title screen, lobby and character creation; the three
  nations and the later expansion areas; Trust alter egos, crafting,
  fishing, dungeon doors, chests and keys.
- **Interface:** a Classic look drawn with the client's own windows, or a
  Modern one; keyboard, mouse and gamepad; a full Settings window, also
  from the game menu (Esc) while you play.
- **A launcher** that builds, checks, updates and starts the game, switches
  and deletes builds, and backs up your saves.
- **Any recent client:** any install at or above the minimum (all eight
  expansion folders) builds; what a later client cannot give is left out
  rather than stopping the build.

What works and the known gaps: [docs/STATUS.md](docs/STATUS.md).

## Install

1. Download `tears-of-altana-offline-v<version>-x86_64-linux.tar.gz` from
   [Releases](https://github.com/NanaaMihgo/TOAO_FFXI_OFFLINE/releases) and
   unpack it anywhere (`sha256sum -c` checks it against the `.sha256`).
2. Run `tears-of-altana-launcher` in the unpacked folder.
3. Choose a builds folder (no spaces in its path) and your FINAL FANTASY XI
   folder. The launcher says whether that install is supported.
4. Press **Build**. Play opens once the start towns are built (about 13
   minutes); the rest of the world builds in the background.

No Rust or source checkout is needed. Changes per version:
[CHANGELOG.md](CHANGELOG.md).

### Requirements

| | |
|---|---|
| System | Linux x86_64, glibc 2.35+ (Ubuntu 22.04, Debian 12 or later), X11 or Wayland, ALSA |
| Graphics | A Vulkan driver (OpenGL ES 3 as a fallback) |
| Tools | Python 3.10+ and ffmpeg on `PATH` |
| Disk | About 15 GB for the first build, 45 GB for the whole game, plus temporary space |
| Memory | Up to 8 GB per bake step; with under 32 GB, set "Steps at once" to 1 in the launcher's Settings |

Windows is not supported yet.

### If something goes wrong

- **No usable GPU:** install your graphics card's Vulkan driver
  (`vulkaninfo` should list it).
- **ffmpeg not found:** install it with your package manager.
- **Install "too old":** update the client, then choose the folder again.
- **Logs** are in `~/.local/state/tears-of-altana-offline/`; **saves** in
  `~/.local/share/ffxi-new-engine/saves` (backed up from the Saves page).
- **Report a bug** on GitHub with the version, what you did and the log.
  Do not attach game files.

Saves carry over to new releases and rebuilds. After a client update the
launcher builds the new game beside the old one and switches only when every
save loads in it. This is an early release: back up your saves first.

## Build from source

Needs Rust 1.95 or newer, plus Python 3.10+ and ffmpeg for the game builder.

```sh
cargo run --release -p launcher                    # the launcher, as in a release

# or by hand:
python3 scripts/build-game.py --data "/path/to/FINAL FANTASY XI" --out ~/tears-of-altana
~/tears-of-altana/play.sh

cargo run --release -p viewer -- --cube            # GPU check, no game data needed
cargo test --workspace                             # install tests skip without FFXI_DATA_DIR
```

The whole build takes about 35 minutes and 45 GB, and resumes where it
stopped. The game is playable before its last phase, which checks every
cutscene. Details: [docs/TOOLS.md](docs/TOOLS.md) and
[docs/LAUNCHER.md](docs/LAUNCHER.md). Windows builds are experimental and
untested: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Documentation

| Document | What it covers |
|---|---|
| [STATUS](docs/STATUS.md) / [ROADMAP](docs/ROADMAP.md) | What works, known gaps, what is next |
| [PLAYING](docs/PLAYING.md) / [SETTINGS](docs/SETTINGS.md) | Controls, menus, systems, every setting |
| [LAUNCHER](docs/LAUNCHER.md) | The launcher, builds, saves and backups |
| [CAMPAIGN](docs/CAMPAIGN.md) | How far each storyline goes |
| [DEVELOPMENT](docs/DEVELOPMENT.md) / [TOOLS](docs/TOOLS.md) | Checks, scripts, bake tools, viewer modes |
| [content-authoring](docs/content-authoring.md) / [research](docs/research/README.md) | Content tables, file formats, provenance |
| [CLAUDE.md](CLAUDE.md) | Orientation for contributors and AI assistants |

## How it was made

The engine code is the project's own: it is not copied from the retail
client or from server emulators ([provenance](docs/research/provenance.md)).
LandSandBoat served as a behavioural reference, and some of its data tables
are used under their licence (below).

Much of the code, tables, tests and documentation was written with AI coding
assistants (Anthropic's Claude), directed and reviewed by the maintainer.
The tests and the build's checks pass, but not everything has been played
through by a person. Values the engine invents are marked `ENGINE` or
`ENGINE-AUTHORED`.

## Contributing

Issues and pull requests are welcome, AI-written ones included. Test what
you change and say what you did not test. See
[CONTRIBUTING.md](CONTRIBUTING.md) and [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Licences and credits

- **Engine source code: MIT** ([LICENSE](LICENSE)), for every file that does
  not state another licence.
- **Fira Sans Condensed** (in `crates/ui/fonts/`, unmodified): SIL Open Font
  License 1.1 ([OFL.txt](crates/ui/fonts/OFL.txt)); copyright The Mozilla
  Foundation and Telefonica S.A. Fira Sans is a trademark of The Mozilla
  Corporation.
- **LandSandBoat data tables: GPL-3.0-or-later.** The tables in
  `crates/world-core/content/lsb/` and the others [NOTICE](NOTICE) lists
  are derived from LandSandBoat, the open-source FFXI server emulator
  (https://github.com/LandSandBoat/server). Thanks to the LandSandBoat
  contributors past and present, and to the DarkStar Project before them.
  LandSandBoat's source files are licensed under the GNU GPL version 3 or
  any later version ([LICENSES/GPL-3.0.txt](LICENSES/GPL-3.0.txt)). The
  tables are modified: selected rows and columns were converted to TSV/text,
  trimmed to what the engine uses and joined with engine-authored values;
  each file's header names its source commit, its licence and what was
  changed. No LandSandBoat code is used.

**What that means:** `world-core` compiles those tables into the engine, so
`world-core` and the crates that link it (`world-host`, `asset-cache`,
`viewer`) are `MIT AND GPL-3.0-or-later` in their Cargo manifests, and a
built engine binary is a combined work that contains GPL-3.0-or-later
material. If you distribute a binary, you must do so under the GNU GPL
version 3 or later as a whole and make the corresponding source available.
The other crates are MIT. The MIT-licensed source
files stay MIT and can be reused on their own, without the LandSandBoat
data. The project as a whole is therefore not MIT-only. Full details:
[NOTICE](NOTICE).

No Square Enix assets are included. FINAL FANTASY is a registered trademark
of Square Enix Holdings Co., Ltd. This project is not affiliated with or
endorsed by Square Enix.
