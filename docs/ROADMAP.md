# Roadmap

Where the project is going and how far along it is. Current state and
gaps in detail: [STATUS.md](STATUS.md).

## The goal

The whole game offline for one player: every expansion's story, jobs and
areas to level 99, on the data of an install the player owns, with the
original look as the default and modern options beside it.

A checked box means done; an open box means not done or not finished.

## Goals at a glance

- [x] **The engine.** Readers for the client's files, asset caches, the
  renderer, zone streaming, the interface and an embedded single-player
  host with file saves.
- [x] **Play to level 99.** 22 jobs, limit breaks, merits, job points.
- [x] **The base game's story.** The three nations to 9-2, Rise of the
  Zilart, Chains of Promathia and Treasures of Aht Urhgan.
- [ ] **The later stories.** Wings of the Goddess, Seekers of Adoulin,
  Rhapsodies of Vana'diel, Abyssea and the add-on scenarios are partly in.
- [ ] **The endgame.** Level 75 and level 99; mostly missing.
- [ ] **A first public release.** Version 0.140.0, for Linux.
- [ ] **Windows.** Compiles; not yet built and played on a real machine.
- [ ] **macOS.** Not started.

## The first public release (0.140.0)

Goal: a self-contained Linux download whose launcher builds the game from
the player's own install, with no checkout and no Rust needed.

- [x] The build accepts any install at or above the minimum client, not
  one exact version. Built from two client versions so far.
- [x] A smaller first build of the start towns and the areas around them
  (about 15 GB), with the other areas built later: one has been made and
  passes the package checks and the rank 1 mission walks.
- [ ] A starter build played in a window.
- [x] A release archive staged from the source and started from its
  unpacked folder.
- [x] Release notes generated from [CHANGELOG.md](../CHANGELOG.md).
- [ ] Scene certification run to its end on a starter build.
- [ ] Publish the release.

## The engine's phases

| | Phase | Goal | State |
|---|---|---|---|
| ✅ | 0 | Workspace, ECS, wgpu | Done |
| ✅ | 1 | Clean-room readers for the client's `.dat` files | Done for everything the game uses today; some effect operations remain |
| ✅ | 2 | Asset caches and the viewer | Done |
| ✅ | 3 | Runtime and zone streaming | Done: areas, interiors, zone lines, doors, collision |
| ✅ | 4 | Interface | Done: title, lobby, creation, both HUD styles, Settings, gamepad |
| ✅ | 5 | Game server | Done as an embedded single-player host with file saves, not a separate server |
| 🟡 | 6 | Content | Ongoing: TSV tables, LandSandBoat-derived data, owned event scripts |

## Next, roughly in order

### 1. Story

Goal: every storyline plays to its end.

- [ ] Wings of the Goddess from mission 38: the last Crystal War quests of
  each nation (Chasing Shadows and Face of the Future for San d'Oria, The
  Truth Lies Hid and Bonds of Mythril for Bastok), then the Walk of Echoes
  for missions 46 to 54.
- [ ] The Windurst Crystal War route past Knot Quite There.
- [ ] Seekers of Adoulin from 4-3 (The Gates, whose fight LandSandBoat
  does not script) and the later frontier areas.
- [ ] A Moogle Kupo d'Etat from mission 10 (Roar!, which LandSandBoat has
  no script for).
- [ ] A Shantotto Ascension from mission 5 (Enemy of the Empire (I) needs
  the Soultrapper and soul plates).
- [ ] Rhapsodies of Vana'diel from 2-20 (Temporary Farewells).
- [ ] The Eschan Portals and Geas Fete of Escha and Reisenjima.
- [ ] Looks for the scene actors that still lack one.

### 2. Population leftovers

Goal: every area is populated and has been played.

- [ ] Models for the last unconverted species.
- [ ] TP move motions for the newest species.
- [ ] Waypoints and weather for the remaining frontier areas.
- [ ] The newest dungeons and Rabao: a play test, their inner gates and a
  few notorious monsters.
- [ ] A play test of Windurst's first two missions inside the Horutoto
  Ruins.

### 3. Town quests

Goal: the original town quests as data, each one played.

- [ ] A play test of every carried quest, first.
- [ ] More of the original town quests as data (the step list covers
  talks, examined spots, hand-overs, hand-outs, defeats, arrivals and
  weather), among them more of the quests the reference never scripts
  (from the client's own events and BG-Wiki facts, as the first eight
  are).
- [ ] The artifact quests still missing: Thief's first, every second and
  third, the advanced jobs'.
- [ ] Decide whether the advanced jobs should be locked behind their
  quests.
- [ ] The original's eight-slot trade window (the trade list takes four
  kinds of item).
- [ ] The weapon-skill quests' weapons of trials.
- [ ] Maps that matter on the map screen.

### 4. Fishing and crafting

Goal: both look and play as in the original.

- [ ] Chests on the line, contests and the original float.
- [ ] Water data for the zones that still allow a cast anywhere.
- [ ] The synthesis animation and crystal effect.

### 5. Interface polish

The [client parity checklist](research/client-parity.md) lists, by
feature, what the original client presents that the engine covers, covers
in part or lacks; its most noticeable gaps are the list to work from.

- [x] A countdown of the time left in battlefields.
- [x] An always-shown pet gauge (not yet seen in a window).
- [x] A Tutorial window, and a quest tracker with the way to the next step
  (not yet seen in a window).
- [ ] The tracker for the expansion lines without a journal page.
- [ ] A play check of name plates at a distance.
- [ ] A play check of long names in the target window.
- [ ] Long names in the party list.

### 6. Performance

- [ ] Lower memory on modest hardware.

### 7. Windows

Goal: the engine, the builder and the launcher built and played on a real
Windows machine.

- [x] The Windows target passes Clippy.
- [ ] A first real build and play test of the engine, the builder and the
  launcher.
- [x] Audio ambience and spatial sound.
- [ ] The sounds of town doors, and other people's footsteps.

### 8. macOS

Not started; nothing has been built or run on a Mac. The plan, in order:

- [ ] **Compile.** Add the `aarch64-apple-darwin` and
  `x86_64-apple-darwin` targets to a Clippy check like the Windows one,
  and fix what it finds. The Unix code paths (file locks, signals, `libc`)
  should carry over; the pieces written for Linux only are the `/proc`
  checks in the bake tools' output guards, which already fall back
  elsewhere.
- [ ] **Sound.** The audio crate has ALSA and WASAPI backends and plays to
  no device on any other system. A Core Audio backend is the one piece of
  new platform code the port needs.
- [ ] **Window and graphics.** The renderer is `wgpu`, which draws through
  Metal on macOS, and the window is `winit`; both support macOS, but the
  shaders, the surface formats and the retina scale factor have never
  been exercised there. The launcher's `eframe` is built with the X11 and
  Wayland features only and needs its macOS windowing enabled.
- [ ] **Folders.** Saves, settings and logs follow the XDG folders on
  Linux and `%LOCALAPPDATA%` on Windows; macOS should use
  `~/Library/Application Support`, with a test for each.
- [ ] **The game data.** The builder reads a Windows install of the game;
  on a Mac that means pointing `--data` at an install copied from a PC or
  made under a compatibility layer. The scripts are standard-library
  Python and should run unchanged; `play.sh` generation needs a macOS
  check.
- [ ] **Packaging.** An `.app` bundle for the launcher (the Linux desktop
  entry has no macOS counterpart yet), unsigned at first.
- [ ] **CI and a first play.** A `macos.yml` workflow that builds and
  tests on a GitHub macOS runner, as `windows.yml` does, then a play test
  on real hardware. Until that has happened the documents must keep
  saying macOS is unverified.

## The later expansions and levels 76-99

The plan for the content after level 75 works phase by phase; most of the
early phases are done:

| | Phase | Content | State |
|---|---|---|---|
| ✅ | 1 | Levels 76-99: limit breaks, EXP curve, skills, traits, spells | Done |
| ✅ | 2 | Merits | Done |
| ✅ | 3 | Geomancer and Rune Fencer | Done |
| ✅ | 4 | Job points and gifts | Done |
| 🟡 | 5 | Wings of the Goddess and the [S] world | Missions 1-37 and most [S] areas; the rest in progress |
| 🟡 | 6 | Abyssea | Nine areas, atma and lights; pop items, staggers and the later areas open |
| 🟡 | 7 | Seekers of Adoulin | Adoulin, the frontier, Waypoints, Coalition Assignments, missions to 4-2-4 |
| 🟡 | 8 | Rhapsodies of Vana'diel, then The Voracious Resurgence | Rhapsodies 1-1 to 2-19 (Escha - Zi'Tah and the Walk of Echoes are built); 2-20 is next; TVR needs a newer reference install |
| 🟡 | - | The add-on scenarios | A Crystalline Prophecy to Banishing the Echo (LandSandBoat has no script for missions 10-12); A Moogle Kupo d'Etat to mission 9 (LandSandBoat has no script for Roar!); A Shantotto Ascension to mission 4 (Enemy of the Empire (I) needs the Soultrapper and soul plates) |
| ⬜ | 9 | Item levels, the level-99 endgame | Not started; master levels are not planned |

✅ done · 🟡 partly done · ⬜ not started

Decisions taken for this plan: the [S] areas, Abyssea and Adoulin's
Waypoints work as in the original; where the original story waits on
content that is not in the install or in LandSandBoat, the engine adds
its own stand-ins (for example Coalition Assignments, or the battles of
some instances) and marks them ENGINE-AUTHORED.
