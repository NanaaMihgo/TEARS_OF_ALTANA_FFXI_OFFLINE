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
| Interface | `ui_skin`, `ui_art`, `ui_font`, `ui_hud`, `ui_lobby`, `ui_title`, `ui_items`, `ui_music`, `ui_sounds`, `ui_titles` |
| Events | `events` (`events bake <install> <output> [zone...]`, `events check <cache>`; a zone may also be a zone's second event table, such as `1000` for Aht Urhgan Whitegate), `event_run` (one event to its end), `event_motion_bake`, `bake_event_doors`, `bake_event_subareas` |
| World | `bake_zone_lines`, `bake_field_doors`, `bake_zone_water`, `bake_zone_lights`, `weather`, `zone_music`, `bake_mog_houses` |
| Actors | `monster_models`, `npc_models`, `trust_models`, `npc_looks`, `bake_avatar`, `bake_battle_effects`, `bake_field_spawns`, `bake_fishing_motions` |
| Story packs | `bake_cop_*`, `bake_toau_*`, `bake_zilart_*`, `bake_wotg_access` |
| Audits and surveys | `audit_*`, `*_survey`, `scene_audit`, `terrain_census`, `zone_holes`, `verify_*` |

Many bakes also have a `check` mode that validates a cache they wrote.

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

`--verify-event` takes two test variables: `FFXI_EVENT_CHECK_EVERY=N` also
captures every N-th frame (a film strip of the scene, for looking at staging
and motion), and `FFXI_VERIFY_EVENT_SKIP_AT=TICK` answers "Skip this
cutscene?" with Yes at that event tick.

`scripts/build-game.py` runs these tools in order to build the complete
game (title, lobby, every area and cache together, with a launcher); its
recipe, one row or step per output file, is in `scripts/game-recipe/`.
`--list` prints the steps, `--only STEP,...` rebuilds some of them,
`--force STEP,...` redoes them even when they are up to date, `--jobs N`
sets how many steps run at once (default 2) and `--check-only` runs just
the closing checks on a finished build.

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
the cached front end and areas pick their own tracks. M mutes, F6/F7 change
the volume.

`zone_music bake` writes the tracks the areas play (`ui/zone.music`,
`FFXI_ZONE_MUSIC`). `zone_music bake-rest` writes every other owned track
(`ui/event.music`, `FFXI_EVENT_MUSIC`), which cutscenes ask for by number;
without it those cutscenes are silent. A track file over 32 MB is left out
with a warning.
