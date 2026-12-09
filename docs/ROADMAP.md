# Roadmap

The goal is the whole game offline for one player: every expansion's story,
jobs and areas to level 99, on the data of an install the player owns, with
the original look as the default and modern options beside it. Current
state and gaps: [STATUS.md](STATUS.md).

## Where the original phases stand

| Phase | Goal | State |
|---|---|---|
| 0 | Workspace, ECS, wgpu | Done |
| 1 | Clean-room readers for the client's `.dat` files | Done for everything the game uses today; some effect operations remain |
| 2 | Asset caches and the viewer | Done |
| 3 | Runtime and zone streaming | Done: areas, interiors, zone lines, doors, collision |
| 4 | Interface | Done: title, lobby, creation, both HUD styles, Settings, gamepad |
| 5 | Game server | Done as an embedded single-player host with file saves, not a separate server |
| 6 | Content | Ongoing: TSV tables, LandSandBoat-derived data, owned event scripts |

## Next, roughly in order

1. **Story.** Wings of the Goddess from mission 38: the last Crystal War
   quests of each nation (Chasing Shadows and Face of the Future for San
   d'Oria, The Truth Lies Hid and Bonds of Mythril for Bastok), then the
   Walk of Echoes for missions 46 to 54; the Windurst route past Knot
   Quite There; Seekers of Adoulin from 4-3 (The Gates, whose fight
   LandSandBoat does not script) and the later frontier areas; A Moogle Kupo d'Etat from mission 10 (Roar!, which
   LandSandBoat has no script for); A Shantotto Ascension from mission 5
   (Enemy of the Empire (I) needs the Soultrapper and soul plates);
   Rhapsodies of Vana'diel from 2-20 (Temporary Farewells); the Eschan
   Portals and Geas Fete of Escha and Reisenjima; scene actors that still
   lack a look.
2. **Population leftovers.** Models for the last unconverted species, TP
   move motions for the newest ones, Waypoints and weather for the
   remaining frontier areas. The newest dungeons and Rabao: a play
   test, their doors and inner gates, chests, notorious monsters, Rabao's
   shops, and Windurst's second mission inside the Outer Horutoto Ruins.
3. **Town quests.** A play test of every carried quest first. Then more
   of the original town quests as data (the step list covers talks,
   examined spots, hand-overs, hand-outs, defeats, arrivals and weather),
   among them more of the quests the reference never scripts (from the
   client's own events and BG-Wiki facts, as the first eight are);
   the artifact quests still missing (Thief's first, every second and
   third, the advanced jobs'); whether the advanced jobs should be locked
   behind their quests; the original's eight-slot trade window (the
   trade list takes four kinds of item); the weapon-skill quests' weapons
   of trials; and maps that matter on the map screen.
4. **Fishing and crafting.** Chests on the line, contests and the original
   float; water data for the zones that still allow a cast anywhere; the
   synthesis animation and crystal effect.
5. **Interface polish.** A play check of name plates at a distance and
   long names in the target window; long names in the party list.
6. **Performance.** Lower memory on modest hardware.
7. **Windows.** A first real build and play test of the engine, the builder
   and the launcher; audio ambience and spatial sound on both systems.
8. **macOS.** Not started; nothing has been built or run on a Mac. The
   plan, in order:
   1. *Compile.* Add the `aarch64-apple-darwin` and `x86_64-apple-darwin`
      targets to a Clippy check like the Windows one, and fix what it finds.
      The Unix code paths (file locks, signals, `libc`) should carry over;
      the pieces written for Linux only are the `/proc` checks in the bake
      tools' output guards, which already fall back elsewhere.
   2. *Sound.* The audio crate has ALSA and WASAPI backends and plays to no
      device on any other system. A Core Audio backend is the one piece of
      new platform code the port needs.
   3. *Window and graphics.* The renderer is `wgpu`, which draws through
      Metal on macOS, and the window is `winit`; both support macOS, but
      the shaders, the surface formats and the retina scale factor have
      never been exercised there. The launcher's `eframe` is built with the
      X11 and Wayland features only and needs its macOS windowing enabled.
   4. *Folders.* Saves, settings and logs follow the XDG folders on Linux
      and `%LOCALAPPDATA%` on Windows; macOS should use
      `~/Library/Application Support`, with a test for each.
   5. *The game data.* The builder reads a Windows install of the game;
      on a Mac that means pointing `--data` at an install copied from a PC
      or made under a compatibility layer. The scripts are standard-library
      Python and should run unchanged; `play.sh` generation needs a macOS
      check.
   6. *Packaging.* An `.app` bundle for the launcher (the Linux desktop
      entry has no macOS counterpart yet), unsigned at first.
   7. *CI and a first play.* A `macos.yml` workflow that builds and tests
      on a GitHub macOS runner, as `windows.yml` does, then a play test on
      real hardware. Until that has happened the documents must keep saying
      macOS is unverified.

## The later expansions and levels 76-99

The plan for the content after level 75 works phase by phase; most of the
early phases are done:

| Phase | Content | State |
|---|---|---|
| 1 | Levels 76-99: limit breaks, EXP curve, skills, traits, spells | Done |
| 2 | Merits | Done |
| 3 | Geomancer and Rune Fencer | Done |
| 4 | Job points and gifts | Done |
| 5 | Wings of the Goddess and the [S] world | Missions 1-37 and most [S] areas; the rest in progress |
| 6 | Abyssea | Nine areas, atma and lights; pop items, staggers and the later areas open |
| 7 | Seekers of Adoulin | Adoulin, the frontier, Waypoints, Coalition Assignments, missions to 4-2-4 |
| 8 | Rhapsodies of Vana'diel, then The Voracious Resurgence | Rhapsodies 1-1 to 2-19 (Escha - Zi'Tah and the Walk of Echoes are built); 2-20 is next; TVR needs a newer reference install |
| - | The add-on scenarios | A Crystalline Prophecy to Banishing the Echo (LandSandBoat has no script for missions 10-12); A Moogle Kupo d'Etat to mission 9 (LandSandBoat has no script for Roar!); A Shantotto Ascension to mission 4 (Enemy of the Empire (I) needs the Soultrapper and soul plates) |
| 9 | Item levels, the level-99 endgame | Not started; master levels are not planned |

Decisions taken for this plan: the [S] areas, Abyssea and Adoulin's
Waypoints work as in the original; where the original story waits on
content that is not in the install or in LandSandBoat, the engine adds
its own stand-ins (for example Coalition Assignments, or the battles of
some instances) and marks them ENGINE-AUTHORED.
