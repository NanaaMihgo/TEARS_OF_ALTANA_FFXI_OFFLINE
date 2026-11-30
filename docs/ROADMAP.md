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
   Quite There; Seekers of Adoulin from 3-6-4 (Salvation) and the later
   frontier areas; scene actors that still lack a look.
2. **Population leftovers.** Models for the last unconverted species, TP
   move motions for the newest ones, Waypoints and weather for the
   remaining frontier areas. The newest dungeons and Rabao: a play
   test, their doors and inner gates, chests, notorious monsters, Rabao's
   shops, and the two Windurst missions inside the Horutoto Ruins.
3. **Town quests.** A play test of every carried quest first. Then more
   of the original town quests as data (the step list covers talks,
   examined spots, hand-overs, hand-outs, defeats, arrivals and weather);
   the artifact quests still missing (Thief's first, every second and
   third, the advanced jobs'); whether the advanced jobs should be locked
   behind their quests; a trade window; the weapon-skill quests' weapons
   of trials; and maps that matter on the map screen.
4. **Fishing and crafting.** Chests on the line, contests and the original
   float; water data for the zones that still allow a cast anywhere; the
   synthesis animation and crystal effect.
5. **Interface polish.** Name plates at a distance, long names in the
   target window, rotating the character select model.
6. **Performance.** Lower memory on modest hardware.
7. **Windows.** A first real build and play test of the engine, the builder
   and the launcher; audio ambience and spatial sound on both systems.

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
| 7 | Seekers of Adoulin | Adoulin, the frontier, Waypoints, Coalition Assignments, missions to 3-6-3 |
| 8 | Rhapsodies of Vana'diel, then The Voracious Resurgence | Not started; TVR needs a newer reference install |
| 9 | Item levels, the level-99 endgame | Not started; master levels are not planned |

Decisions taken for this plan: the [S] areas, Abyssea and Adoulin's
Waypoints work as in the original; where the original story waits on
content that is not in the install or in LandSandBoat, the engine adds
its own stand-ins (for example Coalition Assignments, or the battles of
some instances) and marks them ENGINE-AUTHORED.
