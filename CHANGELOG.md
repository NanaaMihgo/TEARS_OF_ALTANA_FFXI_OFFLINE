# Changelog

Each release's section is also its release notes. Versions follow the
game builds: 0.140.0 is the 140th build, and 0.x means the game is early
and still changing.

## 0.140.1

Replaces 0.140.0, whose archives could not build a complete game.

**Fixed.**
- The game now builds from a release archive. In 0.140.0, 28 of the bake
  tools looked for the folder they had been compiled in, which exists
  only on the machine that made the release, and stopped with "cannot
  find the file" (os error 2). Their steps were left out of the build,
  and the game then failed to start. Both the Linux and the Windows
  archive were affected.
- A build no longer stops on a client newer than the ones the game was
  made against in two places a tester hit. An area whose weathers differ
  from the engine's table is baked anyway, and the game shows the
  weathers both have. An area whose hunt targets are all missing from
  that client keeps its hunt with the nearest hostile creatures instead.
  `.build/compat.tsv` in the build folder lists each such difference.
- A newer client numbers some field objects (hunt books, battlefield
  circles, doors) differently. Such an object was left out, which stopped
  its area's build when it was the hunt's giver, or it took another
  character's name. It is now found by its name.
- The launcher no longer starts a build that did not finish. It used to
  start the engine, which stopped with "Open area catalog ... cannot find
  the file" and its usage text. It now says the build is not finished and
  points at Build / update.
- On Windows the launcher no longer labels a finished build "partial".

**If you built with 0.140.0.** Unpack 0.140.1, point its launcher at the
same builds folder and press Build / update: the steps that finished are
kept and the ones that failed are made.

The archives of 0.140.1 were replaced once, on 2026-12-13, to add the
last four fixes. If yours is older, download it again.

What the game is and what it needs: the [0.140.0](CHANGELOG.md#01400) section below.
The Windows archive is still for testers; nobody has played the game on
Windows.

## 0.140.0

The first public release.

**What it is.** An offline, single-player reimplementation of the FINAL
FANTASY XI client and its game world. It contains no game data: the
launcher builds the game from a FINAL FANTASY XI installation you own,
on your own computer.

**What you can do in it.**
- A title screen, lobby and character creation.
- The three nations and the later expansion areas, with jobs up to level 99.
- Story missions and quests. Windurst's first two missions are carried
  out inside the Horutoto Ruins.
- Trust alter egos, crafting and fishing.
- Treasure chests in the dungeons, opened with the key their monsters drop.
- A trade list (main menu > Trade) for handing quest items over.
- A Classic interface drawn with the client's own windows, or a Modern
  one. Settings > Interface > Classic windows switches the Classic windows
  between the client's arrangement (Retail) and the engine's own layouts
  (Engine).
- Keyboard, mouse and gamepad.

What works and what does not: [docs/STATUS.md](docs/STATUS.md).

**Requirements.**
- Linux x86_64. Windows is not supported yet: the Windows archive is for
  testers, and nobody has played the game on Windows.
- A Vulkan or OpenGL graphics driver.
- Python 3.10 or newer and ffmpeg.
- A FINAL FANTASY XI installation with all expansions, from PlayOnline or
  Steam (a later client than the minimum builds too).
- About 45 GB of free disk space for the game, plus about 15 GB of
  temporary space while it builds.
- See [README.md](README.md).

**Known gaps.** This is an early build:
- Several later storylines stop partway.
- Some dungeons have no doors, chests or quests yet (the starting
  nations' dungeons have their doors and chests).
- Endgame content is mostly missing.
- Shops do not sell food or potions.
- Some systems have not been played through in the game yet.
- [docs/STATUS.md](docs/STATUS.md) lists them all.

**Licences.**
- The engine's own source is MIT.
- The release binaries are GPL-3.0-or-later as a combined work, because
  they embed data tables derived from LandSandBoat (see NOTICE).
- The corresponding source is this repository at the release's tag.
