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

**Tears of Altana Offline** is an offline, single-player reimplementation of the FINAL FANTASY XI client and
its game world, written from scratch in Rust on `wgpu`. Linux-first. One
native binary, embedded storage, no Wine/Proton, no database server.

**It ships no game content.** The engine reads the data files of a copy of
FINAL FANTASY XI that you own and installed yourself, through PlayOnline or
Steam. Without that data it can only show a test cube and run its unit
tests. The minimum client is one with all eight expansion folders (`ROM2` to
`ROM9`), file tables of at least 102,961 slots and an area-name table of at
least 298 rows; the build accepts a later client's appended slots and rows,
changed name tables and changed models. Two client versions have been built
from: the PlayOnline install the engine was made against (the whole game)
and a later Steam install (the starter areas).

The project was developed under the working name "FFXI New Engine", which
still appears in some file and folder names (the saves folder among them)
and in code comments.

This is a personal project. It is not affiliated with or endorsed by Square
Enix.

## What it does

The engine reads the client's `.dat` archives (zones, models, motions,
textures, interface art, event scripts, text, music) with its own
clean-room readers, and runs its own game rules on top of them: an embedded
host owns combat, jobs, quests, missions and saves, with no network server.
A built game includes a title screen, lobby and character
creation, three nations and later expansion areas, jobs to level 99, story
missions, Trust alter egos, crafting and fishing, a Classic and a Modern
interface, keyboard, mouse and gamepad, and optional graphics enhancements.
What works today and the known gaps: [docs/STATUS.md](docs/STATUS.md) and
[docs/ROADMAP.md](docs/ROADMAP.md).

The whole game is built from this source and your install by one command,
`scripts/build-game.py` (below): it bakes every area, model, effect, sound
and interface cache from your data and writes a folder with a launcher. The
individual tools it runs are described in [docs/TOOLS.md](docs/TOOLS.md).

## Download and play

1. Download `tears-of-altana-offline-v<version>-x86_64-linux.tar.gz` from
   the [Releases](https://github.com/NanaaMihgo/TOAO_FFXI_OFFLINE/releases)
   page and unpack it anywhere. The `.sha256` file beside it lets you check
   the download (`sha256sum -c`).
2. Run `tears-of-altana-launcher` in the unpacked folder.
3. On the first start, choose a builds folder (a path without spaces, on a
   disk with room; see Requirements) and your FINAL FANTASY XI folder. The
   launcher tells you whether that install is supported.
4. Press Build. The first build makes the three nations' start towns and
   the areas around them; Play is enabled as soon as they are done, and the
   rest of the world is built in the background while you play.

The release holds the launcher, the engine and every build tool prebuilt:
no Rust and no source checkout are needed. What changed in each version:
[CHANGELOG.md](CHANGELOG.md).

### Requirements

- **Linux, x86_64**, with a Vulkan driver (or OpenGL ES 3), X11 or
  Wayland, and ALSA for sound. The prebuilt programs need glibc 2.35 or
  newer (Ubuntu 22.04, Debian 12 and later). Windows is not supported by
  this release.
- **Your own FINAL FANTASY XI install** at or above the minimum client
  (above). It is only read, never changed.
- **Python 3.10 or newer** and **ffmpeg** on `PATH`, for the game builder.
- **Disk:** about 45 GB for a whole built game, plus room for temporary
  files while it builds (the launcher refuses to start with less than it
  needs and says how much). The first, starter build needs about 15 GB.
- **Memory:** the largest single bake takes up to about 8 GB, and the
  builder runs two steps at a time by default. It has been run on a 32 GB
  machine; with less memory, lower "Steps at once" in the launcher's Settings
  to 1.
- **Time:** about 35 minutes for the whole build on a 16-thread desktop;
  the start towns are playable after about 13 minutes.

### Troubleshooting

- **"No usable GPU" when the game starts.** The engine needs a Vulkan
  driver, or OpenGL ES 3 as a fallback. Install your graphics card's Vulkan
  driver (`vulkaninfo` should list it). The launcher shows the engine's
  message on its Play page.
- **The builds folder is refused.** Its path must not contain a space
  (scene certification cannot run from one), and its disk must have the
  room the launcher names. Choose another folder in Settings.
- **"ffmpeg is required and was not found on PATH".** Install ffmpeg with your distribution's
  package manager; music and voices are converted with it.
- **"Too old" for your install.** Update the client through PlayOnline (or
  Steam) and choose the folder again.
- **Logs.** The launcher keeps the game's last output (`last-game.log`),
  build and check logs in `~/.local/state/tears-of-altana-offline/`
  (`$XDG_STATE_HOME` if set). Each build also writes `.build/` logs in its
  own folder.
- **Saves** are in `~/.local/share/ffxi-new-engine/saves`; the launcher
  backs them up before a different build first plays them (Saves page).
- **Reporting a bug.** Open an issue on GitHub with the version (shown on
  the title screen and in the launcher), what you did, and the log. Do not
  attach files from the game's data.

### Saves and client updates

Saves are kept across new releases and rebuilds. A save records the areas
its character stands in; when a FINAL FANTASY XI update changes an area,
the launcher builds the new game beside the old one, checks a copy of every
save against it, and switches only when they all load. If one does not,
you keep playing on the build you have, and the launcher says so. This is
an early release: back up the saves folder before you try a new version.

## Build from source


You need a stable Rust toolchain (`rust-toolchain.toml`; Rust 1.95 or newer)
and, on Linux, the usual Vulkan or GL driver and X11/Wayland libraries
(loaded at run time), plus ALSA for sound.

**Windows is experimental and untested.** The code is ported and passes
Clippy for the Windows target, but it has not yet been built or played on a
real Windows machine. It needs the MSVC Rust toolchain
(`stable-x86_64-pc-windows-msvc`, with the Visual Studio C++ build tools
rustup asks for), Python 3.10 or newer and `ffmpeg.exe` on `PATH` for the
game builder; sound goes through WASAPI and the graphics through Direct3D 12
or Vulkan. The commands below are the same (`python` instead of `python3`).

```sh
cargo build --release -p viewer
cargo test --workspace                 # unit tests; GPU tests skip without an adapter

export FFXI_DATA_DIR="/path/to/FINAL FANTASY XI"   # the folder with ROM/, ROM2/, ...
cargo run --release -p viewer -- --play            # explore an area from your data
cargo run --release -p viewer -- --cube            # GPU check, needs no game data
```

Controls, Settings and gameplay notes: [docs/PLAYING.md](docs/PLAYING.md)
and [docs/SETTINGS.md](docs/SETTINGS.md). The checks every change passes
and the owned-data tests: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

Tests that need the game data run only when `FFXI_DATA_DIR` is set; without
it they skip.

### Build the game

```sh
python3 scripts/build-game.py --data "/path/to/FINAL FANTASY XI" --out ~/tears-of-altana
~/tears-of-altana/play.sh
```

The build took about 35 minutes on a 16-thread desktop with 32 GB of memory
(`--jobs 3`; the default is 2). It needs about 45 GB free for the game
folder, up to about 8 GB of memory for the largest single bake, `ffmpeg` for
music and voices (`ffmpeg.exe` on `PATH` on Windows), and the same Rust
toolchain as above. It first checks that
your install is at least the minimum client and stops only if it is older;
how it differs from the install the engine was made against (zone files,
rigs, entity names) is written to `.build/compat.tsv`, and a feature it
cannot give is left out rather than stopping the build. It is resumable: run the same command again after an
interruption or a source update and only the changed parts are rebaked.

The game is playable before the build is finished. The builder first bakes
everything the game runs from and runs the engine's own checks on it
(`play.sh --check-content` runs them again later); it then prints
`playable:` and `.build/build.json` says `"certified": false`. Its last
phase, scene certification, plays every cutscene candidate to its end with
the new engine (744 candidates in a recent build). Until it ends, every
cutscene plays on the engine's non-strict path; afterwards the scenes that
passed play on the strict path, from the next start of the game. If
certification is interrupted, the same command resumes it and keeps the
scenes already judged. `--defer-certify` stops at the playable game, and
`--certify` later runs only the certification. Timings for these phases are
estimates, not a timed run: replaying the step times recorded in a full build
with the builder's scheduling at `--jobs 3` gives about 20 minutes of baking
before the game is playable, about 3 minutes of checks, then about 25
minutes of certification (1,501 s recorded). Compiling the tools comes on
top. Details: [docs/PLAYING.md](docs/PLAYING.md).

The launcher (`cargo build --release -p launcher`) does all of this in one
window: it builds and updates the game, checks it, starts it, switches
between builds and backs up the saves. Its builds stop at the playable game;
it then certifies the cutscenes in the background while it is open (you can
pause it, and it resumes at the next start). Its first build is smaller: the
three nations' start towns and the areas around them (`--set starter`,
about 15 GB), playable when they are done, then the rest of the world into
the same folder in the background while you play; the new areas open when
you restart the game. Estimates from the step times of a full build, not a
timed run, and without compiling the tools: about 13 minutes of baking before
the start towns are playable at the default `--jobs 2` (about 28 for the
whole world), then about 18 minutes for the rest of the world with two
steps at a time, or about 33 with one (the launcher uses one while the game
runs), then the checks and the certification as above. The starter build
has been made once with the launcher's options, from a later client than
the minimum: 15 GB, playable, its checks passing; the launcher's buttons
driving it, the background full build and playing it in a window have not
been tried with a real build yet. You choose your FINAL FANTASY XI
folder yourself (the launcher never searches your disk); it reads that
folder's structure only and tells you whether it is supported or too old.
After a client update the game you have stays playable: the launcher
offers to rebuild beside it in the background (or does so on its own, if
you turn that on) and switches only when the new build
passes its checks and a copy of every save loads in it. It also lists, in
plain words, what your install could not give a build. See
[docs/LAUNCHER.md](docs/LAUNCHER.md).

On Windows the builder runs without a shell and the folder's engine is
`engine.exe`. The builder's closing checks go through `play.sh`, which needs
bash, so they are skipped there; run Check from the launcher instead.

## Documentation

| Document | What it covers |
|---|---|
| [docs/STATUS.md](docs/STATUS.md) | What works, known gaps |
| [docs/ROADMAP.md](docs/ROADMAP.md) | What is next, the later expansions |
| [docs/PLAYING.md](docs/PLAYING.md) | Running, controls (keyboard and gamepad), menus and systems |
| [docs/SETTINGS.md](docs/SETTINGS.md) | The Settings window and its files, graphics options |
| [docs/LAUNCHER.md](docs/LAUNCHER.md) | The launcher app, launch.json, saves backups |
| [docs/CAMPAIGN.md](docs/CAMPAIGN.md) | How the story is run, and how far each storyline goes |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | Building, the checks, scripts, environment variables |
| [docs/TOOLS.md](docs/TOOLS.md) | Bake and audit tools, viewer modes |
| [docs/content-authoring.md](docs/content-authoring.md) | The content tables and their rules |
| [docs/research/](docs/research/README.md) | File formats and provenance |
| [CLAUDE.md](CLAUDE.md) | Orientation and rules for AI coding assistants and new contributors |

## Workspace

| Crate | Role |
|---|---|
| `crates/engine` | ECS, transforms, timing |
| `crates/renderer` | wgpu device, pipelines, shaders |
| `crates/viewer` | the engine binary (viewer, play mode, checks) |
| `crates/formats` | clean-room readers for the client's `.dat` archives |
| `crates/asset-cache` | baked asset caches made from your data, and the bake tools |
| `crates/animation` | keyframe and skeletal playback |
| `crates/ui` | interface: windows, log, menus, hotbar, fonts |
| `crates/audio` | music and sound effect playback (ALSA; WASAPI on Windows) |
| `crates/world-core` | game rules, content tables, intent protocol, collision |
| `crates/world-host` | the embedded host: sessions, entry, saves |
| `crates/launcher` | the launcher app: play, check, build, switch builds, back up saves |

## How it was made

The engine code is written for this project; it is not copied from the
retail client or from server emulators. The owner's own copy of the client
was studied to describe its behaviour, and the LandSandBoat server emulator
was used as a reference. Some LandSandBoat data tables are copied (see
below). The rules: [docs/research/provenance.md](docs/research/provenance.md).

## AI-assisted content

Much of this project's code, content tables, tests and documentation was
written with AI coding assistants (Anthropic's Claude), directed and
reviewed by the maintainer. Read it with that in mind:

- **It is tested, but not all of it has been played by a person.** The
  automated tests and the build's own checks pass; long stretches of the
  game have been walked through and many have not. Expect mistakes, and
  please report the ones you find.
- **The engine invents what its sources do not hold.** Where neither the
  game's own files nor LandSandBoat's data gives a behaviour or a number,
  the engine's stand-in is marked `ENGINE` or `ENGINE-AUTHORED` in the code
  and tables. Do not take such a value for the original's.
- **No game content was generated or included.** The repository holds no
  assets, dialogue or data read from the game; everything shown in play
  comes from your own install.
- [docs/STATUS.md](docs/STATUS.md) lists what works and what is known to
  be missing or unverified.

## Contributing

Issues and pull requests are welcome. Using AI tools to write a change is
fine. What is asked of every change is that you tested it and say how:
run the checks, add a test with what you add, try content against the real
game data, and state plainly what you did not test.
[CONTRIBUTING.md](CONTRIBUTING.md) has the short list;
[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) has the checks, tools and rules
in full. [CLAUDE.md](CLAUDE.md) is a short guide to the code base for AI
coding assistants, and a quick orientation for people too.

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
