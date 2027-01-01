# The launcher

`tears-of-altana-launcher` is one window for playing Tears of Altana
Offline on Linux (Windows is untested; see the end). It starts and checks
the game, builds or updates it from your FINAL FANTASY XI install, switches
between builds, and backs up your saves.

From a release: unpack the archive and run `tears-of-altana-launcher` in
its folder. The release holds the launcher, the engine and every build
tool prebuilt, so it needs no Rust, only Python 3.10 or newer and ffmpeg.
From the source tree:

```sh
cargo build --release -p launcher
target/release/tears-of-altana-launcher          # tears-of-altana-launcher.exe on Windows
```

The first start asks for four folders. You can change them later in
Settings.

- **Builds folder.** Built games live here, one folder each.
- **FINAL FANTASY XI folder.** The install the game is built from.
- **Source tree.** This repository, which holds `scripts/build-game.py`.
  A launcher run from a release folder uses that folder (it holds
  `RELEASE.json` and the scripts), so there is nothing to choose: a
  release you moved, or a newer one unpacked elsewhere, builds from where
  it is now, not from the folder saved in the settings. Only a saved source
  tree (a folder with the builder and no `RELEASE.json`) is kept.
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
  with an error, the launcher shows the last lines of that log, and above
  them the game's own reason when it gave one (for example "No usable
  graphics device. The game needs a Vulkan or OpenGL ES 3 driver..."). Check runs
  the build's checks (`catalog`, `content`, `event-inputs`) one after
  another, each with an empty saves folder of its own. It shows progress
  and ends with "N passed, M known gaps, F failures". The reports go to
  `checks/<build>/` in the logs folder. Below the build, "What your install
  gave this build" summarises the build's `.build/compat.tsv` in plain words,
  one sentence per kind of gap (for example "3 NPCs or creatures in 2 areas
  weren't found in your install and were left out.", or "Left out of this
  build: footsteps."). "Details" lists the
  rows; "Copy report" puts the whole file on the clipboard. Nothing is sent
  anywhere. The panel shows only for builds made by a builder that writes the
  file. A client-update panel appears here too (see below).
- **Build / update.** Runs `scripts/build-game.py` from the source tree
  into `<builds folder>/<build name>`. It streams the output and shows
  progress step by step. Cancel stops the builder and everything it
  started. Running it again resumes or updates the build. When the builder
  stops before any step (it refuses the folders, or ffmpeg is missing), the
  page shows its last line. The launcher
  runs the builder with `--defer-certify`, so the build ends as soon as the
  game is playable and checked; the cutscenes are certified afterwards
  (see below). The first build is smaller: the start towns first, then the
  rest of the world in the background (see "A smaller first build"). The
  launcher
  also says when the source tree has moved on since a build was made: it
  compares the commit in the build's `.build/build.json` with the
  checkout's `HEAD` (a release folder's `RELEASE.json` commit). The builder
  needs Python 3 and ffmpeg, and Rust as well from a source tree (see the
  README). Each build shows the game version it was built from. Before it
  starts, the launcher refuses a build folder whose path holds a space (the
  build's last phase cannot use one yet) and a new build with less free
  space than it needs (about 45 GB for the whole world, 15 GB for the
  start towns), and says why.
  "Rebuild engine only", beside it, works on a finished build named there:
  it runs the builder with `--only engine`, which compiles the engine from
  the source tree and puts it in the build, keeping the game data (a minute
  or two, for trying engine changes). The game must be closed. The build's
  record keeps the commit of its last full run, so the page still says the
  source has moved on until Build / update runs.
- **Builds.** Lists the builds in the builds folder. "Make current" picks
  the build that Play and Check use. "Delete" removes a build's folder
  for good after a second, explicit confirmation on its card ("Delete for
  good"); it cannot be undone. The current build is never deleted (make
  another current first), and nothing is deleted while a build, a check, the
  game, a client update or background work on that build runs. Only an
  entry of the builds folder is removed: of a build that is a link, the
  link alone; and a folder that holds the saves, the source tree, the
  install, the logs, the temporary folder or the settings file is refused.
  The saves are not touched. A build that holds only the start towns
  is not made current over a finished build of the whole world. When the
  chosen build was made from another FINAL FANTASY XI install than the build
  in use (their recorded install digests differ), the switch goes the way a
  client update's does: a copy of the saves is checked against it
  (`save_check` with `--previous`), the saves are backed up and moved to its
  areas (`save_rebase`), and only then is it current. Play and Check wait
  while the saves move; closing the launcher then waits for the move to end
  and makes the build current. If any save would be
  refused, or the check cannot run (a build without `save_check`), nothing
  changes and the page says why. A build that does not record its install
  is switched to without this. The game must be closed and no client update
  work running.
- **Saves.** Shows the characters in the saves folder and the backups.
  "Back up now" makes a backup by hand.
- **Settings.** Every folder, the Python command and the temporary space
  for the builder. Each folder has an "Open" button.
  "Debug commands for testers" (off by default) makes Play start the game
  with the `/debug` chat commands on
  ([DEVELOPMENT.md](DEVELOPMENT.md#testing-in-play-with-debug-commands));
  they change the character being played for good, so test on a copy of
  your saves.
  "Check for updates" (a launcher from a release archive only) asks the
  project's releases page on GitHub for the newest release. When there is
  one, "Download" fetches its archive, checks it against the SHA-256
  published with the release and unpacks it as a new folder beside the
  launcher's own; "Close this launcher and open" then starts the new
  release's launcher. Builds, saves and settings stay where they are, and
  Build / update there redoes only the steps the new release changed.
  "Include test releases" also looks at pre-releases. Nothing is asked
  until the button is pressed, and a request carries nothing about the
  machine (`scripts/fetch-release.py` says what it checks and what the
  checksum does not show: who published the release).

## A smaller first build

When the builds folder holds no build yet, Build / update makes the first
build in two parts, into the same folder:

1. **The start towns.** The builder runs with `--set starter`
   ([TOOLS.md](TOOLS.md)): the three nations' start towns and cities, the
   areas around them and the dungeons of the first missions, with every
   shared part of the game (interface, music, models, events). This is the
   foreground build, with the usual progress. When it ends the game is
   playable: the Play page shows a "start towns" tag, and travel into an
   area not built yet shows "<Area> is still being built. It will open after
   the build finishes and you restart the game."
2. **The rest of the world.** Then the launcher builds the full set over it
   in the background (`--set full`), while you play. The Play page shows a
   "Rest of the world" panel: "Rest of the world: N of M areas" (the area
   rows of the builder's plan that have finished, or the `areas` counts of
   `.build/build.json` before the run reports), **Pause** and **Resume**.
   Pause stops the builder; the steps it finished are kept, and it resumes
   with Resume or at the next start of the launcher. While a game runs it
   bakes one step at a time (`--jobs 1`); a run that started with more steps
   at once is stopped and started again when a game starts (the steps in
   progress are redone). Its output goes to `rest-of-world-<time>.log` in
   the logs folder.

The full set rewrites files that apply to the whole world: `world.areas`,
`world.pending` (removed), `ui/zone.lines`, `ui/title.scenery` and
`events/scenes.providers`. A running game reads the first ones when it
starts, but it reads `events/scenes.providers` again at each certified
cutscene. So the launcher never replaces them under a running game: the
background run uses `--hold-catalog`, which bakes every area but leaves
those files and `build.json` as they are. When it ends while the game runs,
the launcher says "The whole world is ready; restart the game to travel
everywhere." Once no game runs, it runs the builder again without
`--hold-catalog`: that puts the held files in place, runs the package checks
and records the build as the full set. Play and Check wait while that run
lasts. Then
the build is a build of the whole world, and its cutscenes are certified in
the background as for any build (next section).

The starter build's own scene certification (the start towns' scenes only)
is skipped while the rest of the world is wanted, because the full set
replaces it; only one builder works on a folder at a time. The saves record
a starter build as played with `<build>+starter`, so the first Play on the
whole world backs them up first, as before the first Play of any build (see
"Saves and backups").

"After a first build of the start towns, build the rest of the world in the
background" on the Build / update page turns the second part on or off
(`complete_in_background` in the settings file; on by default). Off, the
start towns stay a game of their own; "Build the rest of the world" on the
Play page starts the rest when you want it, and Build / update on the
starter build builds the full set in the foreground. A client-update rebuild
(below) always builds the whole world, and a finished starter build for the
updated install is built over to the full set rather than made current.

The starter set writes about 15 GB instead of 45 (measured once, on a
starter build from a later client than the minimum; its area bundles are
about 4 GB; a full build's are about 35). The times are estimates. Replaying the step times recorded
in a full build with the builder's scheduling, without compiling the tools:
about 13 minutes of baking before the start towns are playable at the
default two steps at a time (about 28 for the whole world), then about 18
minutes for the rest of the world at two steps at a time, or about 33 at
one, then the package checks and the scene certification. The builder
has been run once with the launcher's first-build options and a real
install (playable, checks passing); the launcher driving it, the
background full build after it and playing it in a window have been tested
with a fake builder only.

The launcher cannot see a game started outside it (from `play.sh` or a game
left running by an earlier launcher). Do not run the game that way while
the rest of the world is being put in place.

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

A build rebuilt in place (a newer release's engine, or the rest of the
world over the start towns) can change an area's identity on a later
client, which would leave a save in that area unable to continue. So before
each run the builder has the new engine keep the build's areas in
`kept-areas/` beside its catalog (`viewer --keep-areas`, small files, once
per area identity), and when the game starts on the catalog it first moves
any save whose area the build no longer holds from that kept copy, as a
client update's move does (every journal backed up, none changed unless all
can move). Tested with synthetic areas and saves; not yet seen across a
real in-place rebuild.

Every build plays from the same saves folder, and saves are never copied
between builds. The file `saves.last-build`, beside the saves folder,
names the build that last played them. Before the first Play of a
different build, the launcher copies the whole saves folder to
`saves-backups/<UTC time>Z-before-<build>/`. It compares the copy file by
file before it starts the game. A build that holds only the start towns
counts as `<build>+starter`, so the first Play after the rest of the world
is in place backs the saves up too. A newer build may upgrade the saves, and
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
complete_in_background = true                  # false: a first build stops at the start towns
debug_commands = false                         # true: Play starts the game with /debug in chat
test_releases = false                          # true: "Check for updates" also looks at pre-releases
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
  page runs it the same way when the chosen build was made from another
  install than the build in use.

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
