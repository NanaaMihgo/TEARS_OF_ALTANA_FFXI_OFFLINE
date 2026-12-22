# World steps other groups depend on

A contract between the world group (the area catalog and its zone bundles) and
the groups that read it. The builder (`scripts/build-game.py`) fails a step
whose dep has no record in `DIR/.build/` with `needs <step>`, so these names
must exist exactly as written once the world group lands.

## `world:catalog`

One step (or the last step of the world group, depending on all the others)
whose finished outputs, in the package root, are:

- `world.areas` (the catalog `play.sh` opens), `rank-ten.connections`,
  `jungle.connections`;
- every row file the catalog names (`*.area`, `*.creatures`, `*.presentation`,
  and the rest), and the zone bundles (`*.bin`) they name;
- `models/` and `models-field/` (the rigs the `*.creatures` files name; real
  folders, not symlinks).

Among the bundles, `ui/title.scenery` names six by their top-level file names
(relative to `ui/`): `rulude-raw.bin`, `latheine-corrected.bin`,
`windurst-woods-play.bin`, `ronfaure.bin`, `whitegate.bin`, `romaeve.bin`. If the
world group names them differently, change column 2 of
`scripts/game-recipe/title.scenery`.

Steps that depend on it:

| Step | Reads |
|---|---|
| `frontend:ui/zone.lines` | `world.areas`, `rank-ten.connections`, the bundles |
| `frontend:ui/title.scenery` | the six bundles above (checked to exist) |
| `events:events/scenes.providers` | `world.areas` and its rows (run with cwd = the package) |
| `certify:events/strict-scenes.txt` | everything above, plus `models/`, `models-field/` |

The world group may depend on the event rigs: 198 rows of the catalog's
`*.creatures` files name `events/creatures/<file>`; that folder is step
`events:events/creatures/`.

## The world group's side (`scripts/game-recipe/world.py`)

- `world:areas`: copies the catalog text from `scripts/game-recipe/world/`
  into the package root: `world.areas` and the two `.connections` files. Row
  files are named after their area (`west-ronfaure.area`, ...); the bundle
  column keeps the `.bin` names (the six above are unchanged).
- `world:rigs`: bakes the 522 world rigs (`world-rigs.tsv`) into `models/`
  (one folder; there is no `models-field/` any more, each rig is
  `models/<fingerprint>.creature`), writes `rigs.keys` (what each rig key gave
  on this install) and writes the 183 `<area>.creatures` registries
  (`world-creatures.tsv`, which names each rig by its key: `<source>@<export>`
  of a `world-rigs.tsv` row, or `events/creatures/<file>` for a rig the events
  group bakes, 203 registry rows naming 42 rigs; their fingerprints come from the events
  group's registry, so this step depends on `events:events/creatures/`). A rig
  whose model file a patch changed converts to another fingerprint: it is
  still baked, under that fingerprint, and registered (a `degraded` compat
  row). A rig that does not convert on this install is skipped and left out
  of the registries, with compat rows (`docs/TOOLS.md`); the step fails only
  when no rig bakes. `world:<area>` names rigs through `rigs.keys`.
- `world:<bundle>` (235 steps, one per `.bin` in column 2 of `world.areas`):
  the bundle baked from its zone file by the steps in `world-bundles.tsv`
  (`viewer --bake-zone`, then `bake_zone_water` and the add-on examples), so a
  failed or changed bundle is redone alone. Intermediates live under
  `DIR/.build/intermediate/bundles/<bundle>/` and are removed when the step ends.
- `world:bundles`: no files; done when every `world:<bundle>` is.
- `world:<area>` (235 steps, one per catalog row, named after its `.area`
  file): bakes the row's `.area`, `.objective`, `.presentation`, `.loot` and
  `.shop` (columns 3-7) with `world_plan bake` from their text plans
  `scripts/game-recipe/world/<file>-plan`, the install's entity-name and
  area-name tables, the row's bundle (scene, collision, bundled rigs) and the
  rigs the row's `.creatures` registry names. Needs `world:<bundle>` and
  `world:rigs`. The plans hold only authored fields (`asset_cache::world_plan`);
  `world_plan export` writes them from baked files and checks the round trip.
  A new field spawn (`content/npc/field-spawns.tsv`) needs a line in its area's
  `.presentation-plan`, or the area does not bake: `world_plan looks
  scripts/game-recipe NEW-DIR` writes the plans that miss one, with the line
  added. A test fails while any is missing.
  An actor whose id or rig this install cannot give is left out, with a
  compat row.
- `world:catalog`: no files of its own; done when the steps above are.

## The starter set (`build-game.py --set starter`, experimental)

The counts above are the full set's. In the starter set the world group
defines only the rows `starter.areas` names (31 `world:<area>` steps), their
bundles and the three title-screen bundles no listed row holds
(`rulude-raw.bin`, `whitegate.bin`, `romaeve.bin`): 34 `world:<bundle>`
steps. `world:rigs` still bakes every rig and writes every registry.

- `world:areas` writes `world.areas` with only those rows (as they are, in
  catalog order) and `world.pending`: the header `FFXI_AREAS_PENDING_V1`,
  then `<area name>\t<area ordinal>` for every row left out (the ordinal from
  the row's `.area-plan`). The full set's `world:areas` writes no
  `world.pending`; run over a starter build, it removes it (the builder
  deletes files an earlier run of a step wrote and this one did not).
- `world:areas` runs after every `world:<bundle>` and `world:<area>` step of
  the run (ordering only, not part of its key), so a full run over a starter
  build replaces the catalog only once every row exists.
- `world:bundles` and `world:catalog` depend on the set's steps only.

Every `world:<bundle>`, `world:<area>` and `world:rigs` step has the same key
(and so the same files) in both sets; only `world:areas`, `world:bundles`,
`world:catalog` and the steps that read the catalog
(`frontend:ui/zone.lines`, `frontend:ui/title.scenery`,
`events:events/scenes.providers`, `certify:events/strict-scenes.txt`) differ.
`scripts/test-build-game.py` checks this. The engine reads `world.pending`
beside the catalog (`viewer::pending_areas`): a pending area counts as
present for the rules and its travel is refused with a message.
