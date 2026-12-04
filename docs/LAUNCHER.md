# The launcher

`tears-of-altana-launcher` is one window for playing Tears of Altana
Offline on Linux and Windows. It starts and checks the game, builds or
updates it from your FINAL FANTASY XI install, switches between builds,
and backs up your saves.

```sh
cargo build --release -p launcher
target/release/tears-of-altana-launcher          # tears-of-altana-launcher.exe on Windows
```

The first start asks for four folders. You can change them later in
Settings.

- **Builds folder.** Built games live here, one folder each.
- **FINAL FANTASY XI folder.** The install the game is built from.
- **Source tree.** This repository. It holds `scripts/build-game.py`.
- **Saves folder.** By default this is the engine's own folder (see below).

You choose the FINAL FANTASY XI folder yourself, by typing it or with
Browse. The launcher never searches your disk for installs. It reads only
the folder you chose, and only its structure (its file tables and area-name
table, `formats::client_profile`), and shows one line under it:

- **Supported**: the engine can build from it.
- **Too old: ...; update it through PlayOnline**: the install is older than
  the oldest client the engine supports; the sentence says what is missing.
- A hint when the folder is not an install at all: choose the folder that
  holds `ROM`, `ROM2` to `ROM9` and `FTABLE.DAT`.

## Screens

- **Play.** Play starts the current build. The game runs on its own, and
  its output goes to `last-game.log` in the logs folder. If the game ends
  with an error, the launcher shows the last lines of that log. Check runs
  the build's checks (`catalog`, `content`, `event-inputs`) one after
  another, each with an empty saves folder of its own. It shows progress
  and ends with "N passed, M known gaps, F failures". The reports go to
  `checks/<build>/` in the logs folder. Below the build, "What your install
  gave this build" summarises the build's `.build/compat.tsv` in plain words,
  one sentence per kind of gap (for example "3 NPCs or creatures in 2 areas
  weren't found in your install and were left out."). "Details" lists the
  rows; "Copy report" puts the whole file on the clipboard. Nothing is sent
  anywhere. The panel shows only for builds made by a builder that writes the
  file. A client-update panel appears here too (see below).
- **Build / update.** Runs `scripts/build-game.py` from the source tree
  into `<builds folder>/<build name>`. It streams the output and shows
  progress step by step. Cancel stops the builder and everything it
  started. Running it again resumes or updates the build. The launcher
  runs the builder with `--defer-certify`, so the build ends as soon as the
  game is playable and checked; the cutscenes are certified afterwards
  (see below). The launcher
  also says when the source tree has moved on since a build was made: it
  compares the commit in the build's `.build/build.json` with the
  checkout's `HEAD`. The builder needs Rust, Python 3 and ffmpeg (see the
  README).
- **Builds.** Lists the builds in the builds folder. "Make current" picks
  the build that Play and Check use.
- **Saves.** Shows the characters in the saves folder and the backups.
  "Back up now" makes a backup by hand.
- **Settings.** Every folder, the Python command and the temporary space
  for the builder. Each folder has an "Open" button.

## Cutscene certification

A build is playable before its cutscenes are certified (the builder's last
phase, [TOOLS.md](TOOLS.md)). When the current build's `.build/build.json`
says `"certified": false`, the Play page shows a "cutscenes being checked"
tag and a Cutscenes panel: "Cutscenes are still being checked; they play
now, checked versions arrive after a restart." Play works throughout.

While the launcher is open and nothing else is building or checking, it
runs the remaining phase for the current build in the background
(`build-game.py --certify`, with `CERTIFY_P=4`, half the builder's default,
so a game can run beside it; its output goes to `certify-<time>.log` in the
logs folder). **Pause** stops it until **Resume** or the next start of the
launcher. Starting a build, an update's rebuild or closing the launcher also
stops it. It resumes where it stopped: the builder keeps each scene's verdict
as it ends. If it fails, the panel shows the log, and it is tried again at
the next start. When it ends, the launcher says so; a game started after that
plays the certified scenes on the strict path. A build made before this phase
existed has no `certified` field and counts as certified. An update's
rebuild (below) also stops at the playable game; its cutscenes are certified
once it is the current build.

## Client updates

A client update never stops play. When the launcher starts (and when the
FINAL FANTASY XI folder changes, or on "Check for a client update" on the
Build / update page), it works out the install digest of the chosen folder
(`formats::client_profile::install_digest`: the file tables' bytes and the
install's profile) and compares it with the digest the current build was
made from (`install` in its `.build/build.json`, or the one its step records
agree on). The builder computes the same digest; a test checks that the two
agree, and the builder refuses to run if `check_install` reports another.

If the install changed:

1. The current build stays the current build, and Play keeps working.
2. The launcher offers to build the game again ("Rebuild for the update"
   on the Play page) into a new folder beside it (`<build name>-2`, `-3`,
   ...), in the background. It resumes an
   unfinished one made from the same install instead of starting another,
   and if a finished build for the updated install already exists it goes
   on with that one. Every step bakes again, because each step's record
   keeps the install digest: plan on the full build time and about 45 GB
   more disk. It does not start on its own unless "After a client update,
   rebuild on its own" on the Build / update page is ticked
   (`auto_rebuild = true` in the settings file; off by default, because
   of the time and disk a rebuild takes). Closing the launcher stops the
   rebuild; it resumes the next time.
3. The new build must pass its checks (the builder's own run of them, or
   the launcher's where the builder could not run them).
4. Saves record area identities (the zone file a character stands in), and
   a build from a patched install can change them. So the launcher copies
   the saves folder into a new folder under the logs folder
   (`save-check/<time>-<id>/saves`), runs the new build's `save_check`
   (`viewer --check-saves`, below) on the copy, with `--previous` naming
   the current build's catalog when the new build has `save_rebase`, so the
   copy's saves are first moved to the new build's areas, and deletes the
   copy afterwards. The player's saves folder is only read. While the game
   is running, this waits until it closes.
5. Only if every character is accepted does the new build become current,
   the way "Make current" does it (with the link kept in step), after the
   saves are backed up as before the first Play of a build and moved to
   the new build's areas (its `save_rebase`, `viewer --rebase-saves`; each
   changed journal also keeps a backup beside it). If that move fails, the
   new build is not made current and the build in use still plays the
   saves. Otherwise the
   current build stays, and the launcher says: "A client update changed some
   areas; your saves need an upgrade that isn't available yet. Keep playing
   on the current build." with the characters that were refused.

A build made before the builder recorded the install digest has none, so the
launcher cannot tell whether the install changed since; it does nothing
until a build that records it is current.

## Saves and backups

Every build plays from the same saves folder, and saves are never copied
between builds. The file `saves.last-build`, beside the saves folder,
names the build that last played them. Before the first Play of a
different build, the launcher copies the whole saves folder to
`saves-backups/<UTC time>Z-before-<build>/`. It compares the copy file by
file before it starts the game. A newer build may upgrade the saves, and
an older build may then refuse them; to go back, restore one of these
backups.

The engine's default saves folder is
`$XDG_DATA_HOME/ffxi-new-engine/saves` (`~/.local/share/...`) on Linux and
`%LOCALAPPDATA%\ffxi-new-engine\saves` on Windows. The launcher passes the
chosen folder to the game as `FFXI_SAVE_DIR`.

## Settings file

The launcher keeps its settings in `launcher.toml`:

- Linux: `$XDG_CONFIG_HOME/tears-of-altana-offline/` (default `~/.config`);
- Windows: `%APPDATA%\tears-of-altana-offline\`.

`--config FILE` uses another file. The keys are:

```toml
builds_dir = "/games/tears-of-altana/builds"   # the builds folder
current_build = "tears-of-altana"              # a folder name in builds_dir
source_dir = "/src/tears-of-altana-offline"    # the source tree
data_dir = "/games/FINAL FANTASY XI"           # the FINAL FANTASY XI folder
saves_dir = "/games/tears-of-altana/saves"     # default: the engine's folder
build_name = "tears-of-altana"                 # the folder a new build gets
log_dir = "..."                                # default: $XDG_STATE_HOME/tears-of-altana-offline
temp_dir = "..."                               # TMPDIR for the builder
python = "python3"                             # "python" on Windows
jobs = 2                                       # builder steps run at once
auto_rebuild = false                           # true: rebuild on its own after a client update
current_link = "/games/tears-of-altana/current"   # optional, see below
```

**A link to the current build.** Some setups keep a symbolic link that
names the current build. The launcher keeps such a link in step:
choosing a build also re-points the link. The link is either the one
`current_link` names or, without that key, the only link in the parent
of `builds_dir` that points at one of the builds. With no `current_build`
set, the build the link names is the current one. Re-pointing a link
works only on Linux.

## Builds and launch.json

A build made by `scripts/build-game.py` contains a `launch.json`. This file
is the one description of how the game starts. The builder copies it from
`scripts/game-recipe/launch.json` and generates `play.sh` from it, so both
files always agree:

```json
{ "format": 1, "engine": "engine", "saves_env": "FFXI_SAVE_DIR",
  "env": { "FFXI_CAMPAIGN": "sandoria",
           "FFXI_ZONE_LINES": "{build}/ui/zone.lines",
           "FFXI_BATTLE_EFFECTS": ["{build}/ui/combat.effects", "{build}/ui/defense.effects"] },
  "args": ["--areas", "{build}/world.areas", "--connections", "{build}/rank-ten.connections"],
  "checks": { "content": ["--check-content", "{build}/world.areas"] } }
```

- `engine` is `engine.exe` in a build made on Windows.
- A value that begins with `{build}/` is a path inside the build folder.
- A list is a path list, joined with `:` on Linux and `;` on Windows (the
  engine reads it with `std::env::split_paths`).
- `saves_env` names the variable that receives the saves folder.
- `checks` maps each check name to its engine arguments. `play.sh
  --check-<name>` runs the same check.
- `save_check` is the engine's arguments for checking a copy of the
  player's saves against the build (`--check-saves`); the launcher runs it
  with `saves_env` naming the copy, never the saves folder itself. A build
  made before it has none, and the launcher then does not switch to it after
  a client update.
- `save_rebase` is the engine's arguments for moving the player's saves
  from the build in use (`{previous}`, its catalog) to this build's areas
  (`--rebase-saves`). The launcher runs it on the saves folder itself, after
  the backup, when it switches to a build made after a client update. A
  build without it gets the saves unchanged. "Make current" on the Builds
  page does not run it.

The launcher resolves the build folder without symbolic links before it
starts the engine, because the engine refuses some files reached through
a symlinked folder. `play.sh` does the same with `cd -P`.

The launcher can still use two older layouts. On Windows, both must be
rebuilt.

- A build made before `launch.json` existed (`play.sh`, `engine` and
  `.build/build.json`) starts through its `play.sh`.
- The older layout with `play-wave-e.sh` and `manifest.json` starts
  through `play-wave-e.sh`. It offers only the `content` check.

## Installing on Linux

```sh
install -Dm755 target/release/tears-of-altana-launcher ~/.local/bin/tears-of-altana-launcher
~/.local/bin/tears-of-altana-launcher --install-desktop
```

`--install-desktop` writes `~/.local/share/applications/tears-of-altana-launcher.desktop`
with the launcher's full path, and installs the icon into the user's icon
theme. `crates/launcher/linux/tears-of-altana-launcher.desktop` is the
template, for a manual install with the launcher on `PATH`.

## Windows

The release build of `tears-of-altana-launcher.exe` opens no console
window. Pin it to Start or make a shortcut to it. The builder runs with
`python` (set `python` in the settings to use `py` instead). Builds that
predate `launch.json` start through shell scripts, so they cannot run on
Windows. The client-update rebuild, the saves check and "Copy report" are
written for Windows too but have not been built or run there.

## Testing the launcher

These options are for testing the launcher itself:

- `--screen NAME` opens on a screen: `play`, `build`, `builds`, `saves` or
  `settings`.
- `--first-run` shows the first-run screen.
- `--window-size WxH` opens the window at that size (default 1180x760).
- `--action check|play|build` presses that button once the window is up.
- `--stop-game-after S` stops a game that `--action play` started, after S
  seconds.
- `--screenshot PNG` saves the window as a PNG once nothing is running,
  then quits. Add `--screenshot-at S` to take the picture S seconds after
  start instead.
