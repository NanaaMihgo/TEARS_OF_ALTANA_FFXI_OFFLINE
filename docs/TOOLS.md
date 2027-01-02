# Tools

The engine reads the owned install directly for development, but the full
game runs from **caches** baked from it: converted zones, models, motions,
event scripts, interface art, music and sound. Caches are your own
converted data; keep them outside the repository and never distribute
them. Every tool writes only to a new output path and never overwrites.

## Bake and audit examples

`crates/asset-cache/examples/` holds about 290 examples, run as

```sh
FFXI_DATA_DIR="/path/to/FINAL FANTASY XI" \
  cargo run --release -p asset-cache --example <name> -- <arguments>
```

Each file's header comment gives its arguments and the cache it writes.
The main groups:

| Group | Examples (some) |
|---|---|
| Interface | `ui_skin`, `ui_art`, `ui_font`, `ui_hud`, `ui_lobby`, `ui_title`, `ui_items`, `ui_key_items`, `ui_music`, `ui_sounds`, `ui_titles` |
| Events | `events` (`events bake <install> <output> [zone...]`, `events check <cache>`; a zone may also be a zone's second event table, such as `1000` for Aht Urhgan Whitegate), `event_run` (one event to its end), `event_motion_bake`, `bake_event_doors`, `bake_event_subareas` |
| World | `bake_zone_lines`, `bake_field_doors`, `bake_lifts` (`bake_lifts <NEW out> <zone>...`: each lift's shaft, stops, ride, landing gates and platform), `bake_zone_water`, `bake_zone_lights`, `weather`, `zone_music`, `bake_mog_houses`, `bake_furniture` (`<NEW out>`: the models of the Mog House furniture), `footsteps` and `area_sounds` (`bake <NEW out>`: the ground of every area with its step sounds, and the sounds areas make of their own), `zone_flames` (`bake <NEW file>`, `check <file>`, `cost <file> [zone]`: the flames of the zones' own lamps and fires, and what they cost), `area_npc_spots` (which original places of people in deeper areas can be reached on foot; writes nothing) |
| Actors | `monster_models`, `npc_models`, `trust_models`, `trust_cast_motions` (the alter egos' own casting motions, `FFXI_TRUST_CAST_MOTIONS`), `npc_looks`, `bake_avatar`, `bake_original_avatars`, `preview_wardrobe` (`--gear INSTALL REGISTRY OUT` dresses every body in every dropped or kept piece, fails if one does not dress, and draws contact sheets; `--dual INSTALL REGISTRY OUT` draws a one-handed weapon in each hand on every body and fails if one leaves its hand), `bake_battle_effects`, `bake_field_spawns`, `bake_fishing_motions`, `bake_body_shows`, `bake_show_effects`, `bake_mount`, `bake_pets` (`<NEW out>`: the bodies of the jug pets, wyvern, avatars and spirits with their Ready moves' clips) |
| Story packs | `bake_cop_*`, `bake_toau_*`, `bake_zilart_*`, `bake_wotg_access` |
| Audits and surveys | `audit_*`, `*_survey`, `scene_audit`, `terrain_census`, `zone_holes`, `verify_*`, `town_npc_placements <build> <catalog>` (every town person: how far from its retail spot it stands, whether its feet meet the drawn floor, whether it stands in a wall and whether the entry's floor leads to it on foot; writes nothing), `audit_particle_ops` (the particle ops and per-path refusals an install's generators meet, and each op's parity with the client's handler, gaps ranked by generators), `owned_text_overlap` (word runs of the tree, string escapes read as spaces, that repeat the install's event, item, `d_msg`, battle-message and system text: `owned_text_overlap [--min WORDS] [--show] PATH...`; it prints install text, so keep its output out of the tree), `weapon_skill_audit <actions.effects> <action.motions>` (for every weapon skill and race of two built caches: particles, sounds, trails and body clips found, and what is passed over; writes nothing), `event_cast_audit` (who every zone event calls to its stage and how each is drawn; lists the entries with no body, per zone and model; its header gives the arguments; writes nothing), `creature_bodies` (the creature models of an install whose own mesh is blank or missing) |

`map_sections table <NEW file>` writes the rows of
`crates/world-core/content/map-sections.tsv` (which of a zone's several maps
each part of its floor is on) from the install's area files;
`map_sections audit [zone...]` prints for every zone of several maps how much
of its walkable floor the committed table gives a map and a square, and how
much of that agrees with the area file.

`action_effects <NEW out | --plan> <group>...` bakes the effects of actions
(an absolute path for `out`). Its groups are `weaponskills`,
`classic-bodies` and `body-abilities` (abilities whose effect is a clip file
of each body), `casts` (the casting routine of each kind of magic),
`provoke`, `classic-abilities`, `expansion` and `extra-abilities` (the other
abilities), `spells` (every spell, song, ninjutsu, Blue Magic and Geomancy
the engine casts, by the number of its effect file, which is not its spell
id), `monsterskills`, `derivedskills` (the TP moves of every other monster
family), `trustskills` and `petskills`. `races:1` keeps the
groups after it once instead of once for each body. `--plan` prints what it
would bake. The recipe is `scripts/game-recipe/effects.bakes`.

Many bakes also have a `check` mode that validates a cache they wrote.

`fall_survey --out <NEW dir> [--cell M] [--max-cells N] [--threads N]
[--only AREA,...]` looks for places where the player's body walks into a
fall the engine has to recover from ("return to safe footing"). For each
admitted area it reads the terrain from the install, starts from the
LandSandBoat NPC, monster spawn and home point positions, and floods the
area by walking the body (the player's rules, 60 ticks a second) eight
ways from every pose it reaches. `areas.tsv` counts per area the poses
reached and the walks that ended in a recovery; `falls.tsv` lists each
takeoff point with one start and heading that reach it, how far the body
fell before it was put back (a few centimetres means it hung on faces it
cannot stand on) and the floors at and beyond the takeoff. It writes only
coordinates. Some seeds stand where no player goes, so use the counts to
compare movement rules and look at each finding before calling it a hole.

`monster_models probe <install> <model>...` tries each export on a monster
model and prints the one that converts with its fingerprint, the value a
row of `crates/asset-cache/src/monster_models.tsv` records. A model whose
file has parts but no rig of its own (an assembled look, such as the
Mamool Ja's 1609) is tried with the `assembled-*` exports on the rig of
the base model its file names, and the line shows that base.
`bake_battle_effects` reads such a look's routines from its own file, or
else from its base model's. The world rig recipe
(`scripts/game-recipe/world-rigs.tsv`, `bake_rigs`) takes the same
`assembled-*` exports, with the look's own file as the source.

A world rig is named by its key, `<source>@<export>` (the export column as
written, fit included, e.g. `ROM/5/27.DAT@owned`), in
`world-creatures.tsv` and the presentation plans; an event rig by
`events/creatures/<file>`. The fingerprint a row records is the reference
install's. `bake_rigs bake` writes each rig as `models/<fingerprint>.creature`
under the fingerprint your install gives, and `rigs.keys` in the package
(`FFXI_RIG_KEYS_V1`, then `key, recorded, actual, path` per baked rig);
the area registries and `world_plan bake` resolve keys through it. A
registry row for a rig whose fingerprint differs adds the recorded one as a
third column, by which the game's tables (and the battle effects'
model lookup) still find it.

When no plain hostile export fits, the probe tries the engine-authored
fits (`asset_cache::creature::Fit`), written after the export's name in
both tables and taken by `owned`, `owned-stationary` and
`owned-hidden-defeat`:

- `+surfaced`: for a burrowing rig whose first idle pose lies wholly below
  its origin. Idle and move come from the file's surfaced `1dl0` and `1un0`.
- `+strike-<tag>`: for a rig with no `at00`. It strikes with its first
  full-rig `at?0` clip, or with its battle stance `btl0` when every attack
  clip is a partial layer.

The probe never offers a rig whose idle pose stands under the floor. Each
line ends with the vertical span of the four poses (`idle_y=...`).
`monster_models layout <install> <DAT>` lists a file's skeleton, mesh and
motion records in file order.

### Rekey: committed expectations against an install

```sh
cargo run --release -p asset-cache --example rekey -- \
  --data "/path/to/FINAL FANTASY XI" --out DIR [--tree REPOSITORY]
```

`rekey` recomputes, from the given install, every value the tree commits
that was measured on the reference install, and compares: the landscape
fingerprints (`world_core::landscapes::VERIFIED`), the table revisions the
rules bind areas to (`owned_tests::ruled_revisions`), the rig fingerprints
of `scripts/game-recipe/world-rigs.tsv`, `event-creatures.tsv` and
`crates/asset-cache/src/monster_models.tsv` and the registries of
`world-creatures.tsv` that name them, each area plan's actor ids (one
named row of the install's entity-name table) and pinned revisions, and
the resident talk lines (`world_core::lsb_talk::resolve_line`). It writes
into DIR, a new folder (an existing one is refused):

- `report.tsv`: one row per expectation (`kind key status committed
  install detail`). Status `same`; `differ` (the install gives another
  value); `missing` (it gives none); and, for rows that are not
  expectations of the install, `pinned` (an earlier client's revision a
  plan keeps), `moved` (a talk line the viewer finds at another number)
  and `off` (one it does not show).
- `summary.txt`: the install's profile rows, whether it is the reference
  install, the count of each status per kind and the number of
  differences (`differ` and `missing`).
- `proposed/fingerprints.tsv` (each changed fingerprint, old and new) and
  `proposed/<file>.changes`: each committed line holding an old value,
  with the line it would become. Nothing is applied; a rig's file name, a
  table's sort order and an identity's save upgrade path need review.

The rigs the build bakes by key (`rig`, keyed `<source>@<export>`;
`event-rig`, keyed `events/creatures/<file>`; and `registry`) report
`degraded` instead of `differ` when the install gives another fingerprint
(the build still bakes and registers that rig) and `missing` when it gives
none (not baked; its actors are left out); `summary.txt` counts both. A
`model` row of `monster_models.tsv` that differs stays `differ`, since the
bakers that take a model from that table still check its identity.

It never edits the tree and never reads a save. `--tree` names the
repository whose tables it reads (default: the one it was built from). On
the reference install it reports no differences. Rigs convert on four
threads; a run takes a few minutes in a release build.

## Table generators

`scripts/field-pets.py` writes the field masters' pets: the generated block
(between `# BEGIN field-pets` and `# END field-pets`) of
`crates/world-core/content/lsb/mob-pets.tsv`, of
`crates/world-core/content/lsb/quest-spawns.tsv` and of
`crates/asset-cache/src/monster_models.tsv`. It reads a LandSandBoat
checkout at commit a1f2e77d (its `sql/` folder, where `mob_pets.sql`
still exists, and the masters' scripts under `scripts/zones/`) and this
repository's field spawns, quest monsters, fishing monsters, monster model
rows and area plans. It never reads the game install.

```sh
python3 scripts/field-pets.py --lsb /path/to/landsandboat --out NEW_FOLDER
python3 scripts/field-pets.py --lsb /path/to/landsandboat --check
```

`--out` writes the three tables, with only their blocks replaced, and
`report.txt` (each master left out and why) to a new folder; copy the
tables into the tree. `--check` exits 1 when a committed block differs from
what the tool makes. A master is left out when LandSandBoat never calls its
pet (a summoner with no summoning spell, a dragoon without the
`job_special` mixin), when its LandSandBoat spawn name is not the engine's
field spawn of the same id, when its pet is already a field spawn, when no row of
the monster model table has a rig for the pet's look (probe the look with
`monster_models probe` and add an `lsb-model:<look>` row, then run it
again), or when the pet would take its area past the actor bound.

## Triggers against LandSandBoat

`scripts/compare-triggers.py` lists where the game's mission and quest
triggers (who, where, which event, which items) differ from the scripts of a
LandSandBoat checkout:

```sh
cargo run -p world-core --example trigger_list > ours.tsv
python3 scripts/compare-triggers.py --lsb /path/to/landsandboat --ours ours.tsv --out NEW_DIR
```

It reads the scripts by their nesting only and copies nothing of them. A row
is a place to look at, not a proof: LandSandBoat is a reimplementation too,
and some of the game's steps are authored stand-ins ([STATUS.md](STATUS.md)).

## Viewer modes

`viewer --help` lists every mode. The main ones:

| Mode | What it does |
|---|---|
| `--play [ZONE.DAT]` | Explore one zone straight from the install |
| `--zone ZONE.DAT`, `--textures FILE.DAT` | Orbit a decoded zone; browse a file's textures |
| `--bake BUNDLE`, `--bake-zone ZONE.DAT BUNDLE` | Write a self-contained area bundle; `--self-contained BUNDLE` plays it without the install |
| `--areas CATALOG` | Play an area catalog (the game with travel between areas) |
| `--check-catalog`, `--check-areas`, `--check-content CATALOG` | Check a catalog and its caches without a window |
| `--verify-*` | Automated play routes that capture frames into a new output folder and report PASS or FAIL |
| `--check-bundle BUNDLE` | Validate a bundle without a display |
| `--check-looks CATALOG` | With `--avatars` and the build's environment (as `play.sh` sets it): build every NPC look of the look table in every world of the catalog, then list as `STAND-IN area id name kind` each actor a presentation binds to a Hume body that has no look of its own (no event creature, NPC model, engine look with a body or player-race retail look) and so is drawn with the generic stand-in Hume; the last line counts them |
| `--capture-lighting NEW_OUT BUNDLE [PHASE]...` | Development: draw one area bundle's landscape and water offscreen from a few standing points at each day phase (0 to 1, default 0.5), once with every graphics option off and once per lighting option (`all`, `ao`, `shadows`, `natural`, `atmospherics`, `materials`, `water`), as PNG files in the new folder `NEW_OUT`. The images are your own game data: the folder must be outside the source tree. It uses the engine's plain day light, not the zone's weather light |
| `--playthrough NEW_OUT CATALOG NATION [LINE]...` | With `--connections` and the build's environment (`FFXI_ZONE_LINES` above all: without it the character meets stand-in borders no player does): one new character of `NATION` (`sandoria`, `bastok`, `windurst`) goes through that nation's missions, or instead through each `LINE` named in turn (the nations' own names, `zilart`, `promathia`, `ahturhgan`, `wotg`, `acp`, `amk`, `asa`, `abyssea`, `soa`, `rov`) as a player does, without a window: into each area over its border, on foot to the person or place, every original event run to its end, every fight fought, and after each step a save that is loaded again from disk. `NEW_OUT/report.txt` has one `PASS` line a step; `PLACED` names a target with no way on foot, `FAULT` what does not work. It checks triggers, not balance: the tool gives the character its level, gear, full HP in a fight and the items a step asks for, and travels long ways by the map menu |
| `--check-saves CATALOG` | With `FFXI_SAVE_DIR` naming a COPY of a saves folder (it may change it): select and Continue every character on the roster headless, connected as the play front end connects (`--connections`, `--avatars`, `FFXI_CAMPAIGN`); first the start-up save upgrades the title runs (monsters a build moved or added), then one `PASS save NAME` or `FAIL save NAME: why` line each, exit 1 if any failed. With `--previous PREVIOUS_CATALOG` it first moves the copy's saves from that build's areas to this one's (as `--rebase-saves`). The launcher runs it before switching builds after a client update, and before "Make current" switches to a build made from another install |
| `--rebase-saves PREVIOUS_CATALOG CATALOG` | Move the saves in `FFXI_SAVE_DIR` (or the default saves folder) from the areas of the build that made `PREVIOUS_CATALOG` to the matching areas of `CATALOG` (`world_host::source_rebase`): an area rebuilt from a patched install with actors left out or renumbered, or other name-table revisions, keeps its character, and a left-out actor's state is dropped; an actor whose home the new build moved stands at its new home. Each changed journal is backed up beside it (`*.before-migration-*.bak`). All or nothing: when any character's area cannot move (zone file, binding or entry changed, an actor added or given another role or body, a save taken in a fight or cast there; a rest just ends, a changed quest, loot or shop), no save is changed. `REBASED`, `PASS` or `FAIL` lines; exit 1 on a refusal. The launcher runs it when it switches to a build made after a client update, or by "Make current" to a build made from another install |

The `viewer` example `capture_site_models` draws the looks made of effects
alone (the eight elementals) on their own skeletons, one picture per look and
moment, for review: `capture_site_models EFFECT.models "FINAL FANTASY XI"
NEW_OUTPUT [LOOK ...]`, where `EFFECT.models` is a build's `ui/effect.models`.
The pictures are your own game data: keep them outside the source tree.

The `viewer` example `capture_hud` draws the Classic field HUD and its
windows (menus, items, equipment, shops, the Auction House, storage, the
journal, NPC talk, config, the game menu, warp lists, passages, travel,
settings, party, skills, career, the ability pages, the weapons inventory,
fishing, return to title) over a flat backdrop into a new output
folder, for review: `capture_hud HUD_CACHE OUT_DIR [WxH ...]`, with
`FFXI_UI_ART`, `FFXI_UI_SKIN`, `FFXI_UI_ITEMS` and `FFXI_UI_GAME_FONT`
naming a build's caches, `FFXI_CAPTURE_ONLY=shop,items` keeping only
the captures whose names start so, and `FFXI_UI_ENGINE_WINDOWS=1`
drawing the windows in the engine's own layouts (the Classic windows
setting's Engine). Each capture prints any text that did
not fit its box (`clipped:`).

The `viewer` example `world_frame_cost` measures an area's landscape and
water without a window: `world_frame_cost BUNDLE [--zone N] [--size WxH]
[--points N] [--headings N] [--frames N] [--hour H]` draws the bundle
offscreen (default 2560x1440) from a play camera at several standing
points and headings and prints, per view and over all views, the visible
triangles, draw calls, the main thread's time to prepare and encode the
frame and the GPU's time (timestamp queries). With `--zone` and
`FFXI_WEATHER` naming a build's `ui/world.weather`, the zone's own light
and fog are used. It writes nothing; actors, the sky and the interface are
not drawn.

Two more measure walking on an area's map, without a window or a graphics
card: `route_cost BUNDLE [POINTS]` times the routes monsters, Trusts and pets
look for, and `walk_cost BUNDLE [--points N] [--headings N] [--frames N]
[--speed X] [--unlimited]` the player's step and the search for a way along a
wall. Both print a fingerprint of their answers, which a change that only
makes them faster keeps (`walk_cost` with `--unlimited`). They write nothing.
`fight_check CATALOG ZONE [--name TEXT] [--job N] [--level N] [--trusts
ID,ID] [--seconds N] [--bastok RANK,STEP] [--all] [--log]` has a new
character fight a built area's monsters through the host, one of each name,
and names those that would stop the game with an error.

`--verify-event` takes two test variables: `FFXI_EVENT_CHECK_EVERY=N` also
captures every N-th frame (a film strip of the scene, for looking at staging
and motion), and `FFXI_VERIFY_EVENT_SKIP_AT=TICK` answers "Skip this
cutscene?" with Yes at that event tick. `FFXI_EVENT_CHECK_FIELD_BODIES=1`
draws the area's NPCs with the models play gives them instead of the bodies
the scene was certified with.

`scripts/build-game.py` runs these tools in order to build the complete
game (title, lobby, every area and cache together, with a launcher); its
recipe, one row or step per output file, is in `scripts/game-recipe/`.
`--list` prints the steps, `--only STEP,...` rebuilds some of them,
`--force STEP,...` redoes them even when they are up to date, `--jobs N`
sets how many steps run at once (default 2) and `--check-only` runs just
the closing checks on a finished build. It builds its tools with cargo,
unless they are prebuilt: `--tools DIR` names a folder of them (each tool
by its name, the engine as `viewer`), and a release folder's `tools/` is
used by default (`scripts/stage-release.py` makes one; see
[DEVELOPMENT.md](DEVELOPMENT.md)).

The build has two phases. The first bakes every step outside the `certify`
group and runs the package checks; the game is then playable, and
`.build/build.json` records `"playable": true`, `"certified": false` and
`"pending"` (the certification steps left). When a check fails the record
is removed, so the build does not count as finished; an `--only` run never
writes one. The second runs
`certify:events/strict-scenes.txt` (`scripts/certify-scenes.py`: one engine
run per scene candidate, `CERTIFY_P` at a time, default 8, lowered to fit the
free memory). It takes many minutes; every 15 seconds the builder prints
`scenes N of M checked` when the count has changed (and a `scenes` event
with `--progress-json`), which the launcher shows. Nothing depends on it. While it is pending,
`events/strict-scenes.txt` is a stand-in holding only comments, which
certifies no scene: every cutscene plays on the non-strict path. The engine
also reads a missing list as certifying no scene, never as "every scene
strict", and `--check-event-inputs` reports either as a `GAP` line ("none
certified"), not a failure. `--check-catalog` and `--check-content` do not read
the list. When certification ends, the list is replaced,
build.json says `"certified": true`, and `--check-event-inputs` runs again,
because it checks that every certified scene is covered by the provider
cache and the creature registry. The engine reads the list once, at the first
cutscene of a run, so a game started after that uses it.

One run does both phases and prints `playable:` between them (with
`--progress-json`, a `playable` event). `--defer-certify` stops after the
first phase. `--certify` runs only the second phase on a playable build.
Running the same command again resumes either phase. Certification keeps each
scene's verdict as it ends, in
`.build/intermediate/certify-partial/<key>/` (`certify-scenes.py
--resume`), so a stopped run plays only the scenes it had not judged yet. The
folder is named after the step's key (the engine, the caches, the catalog);
verdicts kept for other inputs are deleted, and the folder is removed when
the step finishes. A later change to a step that certification depends on
makes it pending again, and the stand-in replaces the old list.

`--set starter` (**experimental** for direct use; the default is `--set
full`; the launcher's first build uses it, see [LAUNCHER.md](LAUNCHER.md))
builds a
smaller game first: only the areas `scripts/game-recipe/starter.areas`
names (the three nations' start towns and their cities, the areas of San
d'Oria's rank 1 missions and the Rescue Drill, Gustaberg, Sarutabaruta and
the dungeons beside them, and the three title-screen bundles that no listed
area holds). Every global step (rigs, effects, interface, fonts, music,
avatars, Mog House, event stages, the events cache) is built as in the full
set. `world.areas` holds only the listed rows, and `world.pending` lists the
others (`FFXI_AREAS_PENDING_V1`, then one `name<TAB>area ordinal` row each).
Scene certification plays only the start towns' scenes (`certify-scenes.py
--zones 230,235,241`); the others play on the non-strict path. It writes
about 15 GB instead of 45. `build.json` records `"set"` and
`"areas": {"built": N, "pending": M}`.

The engine reads `world.pending` beside the catalog (without it nothing is
pending). A pending area is part of the game: a rule pack whose areas are
not all built stays on, so a new character's rules are those of the full
build. Where the rules name a pack's areas (regional content, Clouds, the
Kazham passage, the Royal route) an area neither built nor pending is still
refused; the other checks run and decide when they pass, and with pending
areas a failure counts as pending (the full build checks it). Travel into a
pending area (an area exit, a home point, a warp, a service, a trial) is
refused with "<Area> is still being built. It will open after the build
finishes and you restart the game.", nothing spent; Continue on a character
saved in one shows the same message and leaves the save as it is.

The package checks print what they counted as present because of pending
areas as `PENDING` lines: one `PENDING area ordinal=N name="<Area>"
scene=<hex>: not built yet` per area, the `PASS` line a full build prints
for a check whose areas are not all built with `PENDING` in place of
`PASS`, and `PENDING <check>: ...` notes. `--check-saves` reports a
character saved in a pending area as `PENDING save <name>: ...`, not a
failure. `PASS catalog capabilities`
lists the catalog-wide rule packs that are on; it is the same line in a
starter build and in the full build.

The launcher's first build is the starter set, followed by the full set
in the background ([LAUNCHER.md](LAUNCHER.md)). One starter build has been
made end to end, from a later client than the minimum with the launcher's
options (15 GB; the three package checks pass with their `PENDING` lines;
Windurst rank 1, with 1-2's orb route, and Bastok rank 1 pass the mission
walk; Windurst rank 2 stops at the Maze of Shakhrami, which the set does
not hold). Before that, the engine side was checked on a copy of a full build cut down to the
starter areas with a `world.pending` (the three package checks pass, their
`PASS` lines all kept against the full build's, the same capabilities; a
new San d'Oria or Windurst character plays its opening there with
`--check-event`), but playing such a build in a window has not been tried.

A later `--set full` over the same folder keeps every step the two sets
share (each area's bundle and rows, the rigs and every global step have the
same key in both sets, so their files are the same), replaces the catalog
once every area is built and removes `world.pending`. Until the full game is
playable, `build.json` stays the starter's. `--certify` refuses a build of
the other set. A check line that starts with `PENDING` (a part of the world
the build does not hold yet) is counted and reported, not a failure; with
`--reference`, a reference `PASS` line whose text matches a `PENDING` line
here is not counted as lost, nor is one that names a pending area (its
`area="<Area>"`, its scene, or an actor of its zone).

`--hold-catalog` bakes every step except `world:areas` and the steps that
read the catalog (`world:catalog`, `frontend:ui/zone.lines`,
`frontend:ui/title.scenery`, `events:events/scenes.providers` and
certification), then stops without checks: `world.areas`, `world.pending`,
those files and `build.json` stay as they were. The same command without the
option then runs only the held steps, the checks, and marks the game
playable. A running game reads `events/scenes.providers` again at each
certified cutscene (and the other files at start), so a `--set full` run
over a starter build that a game may be playing holds the catalog until the
game has closed; the launcher does that. With `--progress-json` the `plan`
and `finished` events name the held steps (`"held"`). It takes no
`--certify`, `--only` or `--check-only`.

Before baking, the builder runs `check_install` (a `world-core` example),
which reads the install's structure only (`formats::client_profile`): the
base and the eight expansion file-table pairs (`ROM2` to `ROM9`), each with
at least the minimum client's 102,961 slots; an area-name table of at least
298 rows whose anchor rows hold their names; and the zone file of every area
the engine knows resolving to a file. An install older than that stops the
build with one sentence naming what is missing. A later client's appended
slots and area rows are accepted (status `resolved`).

Everything else that differs is reported, not refused, in
`DIR/.build/compat.tsv` (columns `feature`, `key`, `status`, `detail`;
status `ok`, `resolved`, `degraded` or `off`), and each `degraded` or `off`
row is also printed:

- `install`: one row per file-table pair and one for the area-name table.
- `zone`: each known zone file; `resolved` when its fingerprint differs from
  the engine's (a later client revised it). Its bundle is baked under the
  area's own key (`landscapes::zone_key`), so the rules and saves that name
  the area still find it, and the area's geometry is checked as it bakes
  (spawn, collision).
- `rig` (keyed by the rig's key, `<source>@<export>`, see below),
  `event-rig` (keyed by its `event-creatures.tsv` key) and `model` (an NPC
  or Trust shelf model, keyed by its table name): a rig that converts
  to another fingerprint than the recorded one (a patched model file) is
  still baked, from your install, and used (`degraded`, "model file
  changed; rig rebuilt from your install"); a hand-fitted world rig whose
  fit no longer converts takes the plain export instead (said in the
  detail). A world rig that does not convert at all is skipped (`off`);
  `bake_rigs` fails only when no rig bakes. An event rig that does not
  convert at all is not exported (`event-rig ... off` from
  `event_creature_export`, which prints `-` in place of its fingerprint);
  the events registry leaves it out, `bake_package_events` leaves out the
  scenes it plays in (`event-rig entity:<id> off`, and "creature rig does
  not convert" in its census), and without the priest's rig the priest
  reactions are left out (`reactions priest off`). A scene's provider
  binding names an event rig by its recorded fingerprint and checks its
  bind topology against the install's model, so a rebuilt (`degraded`) rig
  still plays its scenes. `skill-motions`: a species whose model no longer
  bakes TP-move clips, or no longer has its family's skeleton, is left out
  of `ui/monster.skill.motions` (`off`). `registry`: the builder drops a
  skipped rig from the area registries (an area whose every registered rig
  was skipped fails its step). `--strict` fails on any `degraded` row, so
  the reference install must give every recorded fingerprint.
- `actor-id`: an actor whose id names another entity on this install (a
  later client inserted rows before it, which moves the ids after them) is
  found again there (`resolved`, the install's id and row in the detail);
  the builder also lists these in `DIR/.build/resolved-ids.tsv` (columns
  `area`, `id`, `found`). The area keeps the engine's id. Every actor a
  plan names by id has an identity in `crates/asset-cache/src/actor_identity.tsv`
  (ENGINE-AUTHORED from the reference install: the fingerprint of its name,
  no text, and its rank among its zone's rows of that name), so a monster
  that shares its name with a dozen others is found exactly: it is the row
  of the same rank among this install's rows of that name, when their count
  is unchanged; when the count changed, the row of that name whose id is
  nearest. An actor found by its identity keeps its reference row (the
  table records it), so an area is numbered as on the reference install
  and bakes to the same area on every client; the install's row only finds
  the entity (its name, and its id for the events). An actor without an identity, or whose name this install no
  longer holds, is looked for by its LandSandBoat name (`lsb_npcs`, or the
  name `content/lsb/field-npc-names.tsv` gives a field NPC), and kept as it
  is when the name is nowhere. The RESOLVED line says which way it was
  found. `drift_survey <plan-dir> <reference install> <other install>`
  (`asset-cache` example) lists, without names, every by-id actor two
  installs number differently and what the bake makes of it.
- `actor`: an actor found neither way, or whose rig was skipped, is left
  out of its area with its objective target, presentation and loot rows
  (`world_plan bake`). An objective giver or shopkeeper that is left out
  still fails the area.
- `objective`: an area whose objective targets were all left out keeps its
  hunt with the hostile actors nearest the giver as stand-ins
  (`degraded`, ENGINE-AUTHORED; the stand-ins are in the detail).
- `weather`: an area whose baked weathers are not the ones the engine's
  zone weather table lists (`degraded`). The game shows the table's
  weathers the cache holds and the area's baseline for the rest.
- `body`: a player body (skeleton, motions, mesh) or one of its effect
  models whose data differs from the reference client's is `resolved`: it is
  baked as the install has it under its race's committed key and
  calibration (the keys saves name), after the same validation (required
  clips, finite poses and hands, every gesture sampled).
- `battle message` / `status name`: a used battle-message template that
  does not expand on this client, or a status without a noun-and-predicate
  name row, is `degraded`; those lines keep the engine's own text. The
  table must have at least the reference client's 1,024 entries.
- A soft step (a `*.bakes` row whose output starts with `?`) that fails
  leaves its file out with an `off` row naming the step and its error, and
  the build goes on. The build's `launch.json` and `play.sh` then do not
  name that file, so the game runs without the feature: no effect or
  motion for those actions, no local lights, idle and silent fishing, no
ground sit, a hidden rider and no synthesis show, and
  the engine's own font and tables in place of the client's item records,
  font, merit and job point tables and cutscene music. It is recorded as
  done under its key, so it runs again when the tool or the install
  changes. Only the tool's own refusal leaves the file out: a tool that
  was stopped (interrupted, or killed for memory) or a full disk fails the
  step, which runs again on the next run. The soft rows are the action, battle and
  model effect caches, the action and monster skill motions, the luopans, the pets,
  the zone lights, the zone flames, the two fishing caches, the ground sit, riding and
crafting motions, the synthesis and Trust cast effects and the two
rider's mounts (`effects.bakes`), and the
  item, font, merit, job point and event music caches (`frontend.bakes`).
  Only a file the engine and `--check-event-inputs` read as optional may
  be soft: the title, lobby, HUD, sound, battle message, name colour,
  zone music and cast motion caches, and the event caches, stay required.

The areas world-core's rules bind to a name-table revision (the Zilart,
Promathia and Aht Urhgan zones, Norg, the regional areas;
`world_plan::ruled_sources`) bake with that revision on any install, so
their identity and their rule checks hold while their own rows are
unchanged. Saves made in a build from another install move with
`viewer --rebase-saves`.

Tools write these rows to their step log as `compat\t<feature>\t<key>\t<status>\t<detail>`
lines; the builder collects them per step under `DIR/.build/compat/` and
merges them at the end. `--strict` fails the build when any row is
`degraded` or `off`: on the install the engine was made against, such a row
is a regression. The package checks at the end stay strict: a feature left
out on another install can still fail them (treating those failures as
warnings is not done yet).

Each step's record keeps a digest of the install (its FTABLE/VTABLE files and
its profile), so a patched install bakes every step again. `.build/build.json`
keeps it too (`install`). `check_install` prints the same digest
(`install-digest\t<hex>`, from `formats::client_profile::install_digest`) and
the builder stops if the two differ; the launcher uses that function to
notice a client update ([LAUNCHER.md](LAUNCHER.md)). A record from a
build made before the digest existed is taken as made from the current
install (nothing rebakes) and keeps the digest from then on.

The area catalog's row files (each area's population, actor visuals,
objective, loot and shop) are not in the source tree: it holds their text
plans, `scripts/game-recipe/world/<file>-plan`, which keep only the authored
fields (actor ids, roles, positions, bodies, visual choices, rewards, drops
and prices). `world_plan bake` (an `asset-cache` example) makes each file
from its plan, your install's name tables and the area's freshly baked zone
bundle and rigs; `world_plan export` writes plans from baked files and checks
that they bake back byte for byte.

## Music

`FFXI_BGM_FILE` selects an owned BGW music file for `--play` and `--bake`;
the cached front end and areas pick their own tracks. Shift+M mutes, F6/F7 change
the volume.

`zone_music bake` writes the tracks the areas play (`ui/zone.music`,
`FFXI_ZONE_MUSIC`). `zone_music bake-rest` writes every other owned track
(`ui/event.music`, `FFXI_EVENT_MUSIC`), which cutscenes ask for by number;
without it those cutscenes are silent. A track file over 32 MB is left out
with a warning.
