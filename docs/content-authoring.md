# Authoring content

Game content that is not in the client's files (what the original server
knew) lives as text tables under `crates/world-core/content/`. They are
compiled into the binary with `include_str!`, parsed and validated once at
start-up, and checked by `cargo test -p world-core`. No table holds client
assets; where a table needs the client's data it names owned ids, which
the engine resolves in your install.

## Where things are

| Path | Holds |
|---|---|
| `content/campaign/` | Rule tables: jobs, abilities, magic, gear, rewards, missions, quests, encounters, populations of the early authored areas |
| `content/lsb/` | Tables derived from LandSandBoat, one file per table |
| `content/npc/` | Town residents, field spawns and roaming, NPC looks and models, warps, talk lines |
| `content/wardrobe/item-models.tsv` | Which model each item draws |
| `content/weather/zone-weather.tsv` | Which weathers each area can have |
| `content/forest.rhai` | A small Rhai script for the first authored quest |
| `crates/asset-cache/src/*.tsv` | Bake-time tables such as zone music and the lamp table |

## Format rules

- Lines starting with `#` are comments; the header of every table says what
  it is, which module reads it, its columns and its sources. Tab-separated
  tables have one row per line; `.txt` rule files start with a format line
  (for example `FFXI_ROSTER_JOBS 1`) followed by records.
- A parser refuses what it does not understand: an unknown key, a bad
  value or a wrong column count stops start-up with the file and line,
  and a test catches it first.
- **Label every row's evidence.** Owned (read from the user's client data),
  LandSandBoat (copied data), or ENGINE / ENGINE-AUTHORED (the engine's own
  choice where the original is unknown). Do not present an authored value
  as a retail one.
- **Cite owned text by number, never by quote.** Evidence and notes name
  the owned line by zone, event and message number (`237/503 msgs
  7530-7543`) and, when it helps, a short description written fresh. Do
  not copy the install's words into a column, a comment or a test assert,
  not even a short phrase. A line LandSandBoat quotes in its `IDs.lua`
  comments may be copied as LandSandBoat's, with the provenance header (or,
  in code, a comment naming LandSandBoat). A test of owned text asserts its
  shape (printable, ends a sentence, distinct lines), not its words. The
  leak check flags a message number followed by a quoted sentence of four
  or more words. To find install text in other forms, run the
  `owned_text_overlap` example over the files you changed (it reads the
  install at run time and lists word runs the install also has; a run of
  names, such as a list of zones or missions, is not a quote). It also
  reads the battle-message and system tables, and treats string escapes
  such as `\x7f` as spaces, so a byte-string test fixture that spells an
  install template between its control codes is found too: write such
  fixtures with the codes and your own wording.
- **Lines shown from the install.** A table that makes the engine show an
  area's dialogue line (`content/lsb/activity-lines.tsv`,
  `content/npc/talk-lines.tsv`) names the line by area and message
  number, and anchors it to a line LandSandBoat's `IDs.lua` quotes near
  it (often the line itself; pick one whose text is unique there), so a
  client that numbers the area's messages differently still finds it.
  Add an owned contract test that every named line resolves
  (`asset-cache`'s `owned_text` tests show how), and keep the engine's
  own line for when it does not.
- **Identities.** Many tables have an identity (a fingerprint of their rules
  or text) that saves and caches store. Changing such a table changes its
  identity, which needs a save upgrade; check the module's `identity()` and
  its tests before editing. A comment-only change to an identified table
  must keep its identity (see `world_core::licence_text`).

## Quests of several steps

`content/lsb/quest-chains.tsv` holds a quest as one `quest` row and its steps
in order; `world_core::quest_log` reads it. The first step begins the quest,
the last completes it. The table's header explains every row. The kinds of
step: `step` (speak, examine or trade), `arrive`, `hunt`, `fell`, `kills`,
`rainbow` and `visit` (several people in any order). Rows after a step add to
it: `gift`, `needs`, `worn`, `pay`, `dusk`, `stone`, `tally`, `table`, `myth`,
`call` (after `hunt` rows: the object whose examining calls their monsters),
`carry` (the scene's end takes the character elsewhere), `party`, `either`
(trade one of several things, with its own reward) and `amass` (a great many
items over many trades). Rows after the quest row add to the quest: `job`,
`unlocks`, `artifact`, `begun`, `promotion`, `mythic`, `reward` (experience,
cruor or bayld), `wings` (a Wings of the Goddess mission) and `instead`.

Add quests at the end or anywhere: a save keeps a quest by its log and id, not
by its place. Do not change the order or the number of steps of a quest that
has been released: a save keeps how many steps are done.

`content/lsb/quest-key-items.tsv` names the key items a quest lends and takes
back: log, quest, step (from 0, or `end`), `gain` or `lose`, key item. What a
character holds of them follows from the steps done, so nothing more is saved
and a changed row also applies to quests under way.

## Expansion missions

`content/lsb/story-beats.tsv` holds what each mission of Rise of the Zilart,
Chains of Promathia and Treasures of Aht Urhgan asks for, one row for each
talk, arrival, point, spot and fight; `world_core::story_beats` reads it and
its header explains the columns. The `bit` of a row is what a save keeps while
its mission is in progress: give a new row a new bit of its mission, and never
renumber one. `content/lsb/story-passages.tsv` holds the ways inside one area
that an event of the client takes, with the missions between which each is
open.

## Data copied from LandSandBoat

Tables from LandSandBoat (https://github.com/LandSandBoat/server) are
allowed as data; its code is a behavioural reference only and is never
copied or transliterated. Each derived table starts with a header that
names:

```text
# SOURCE: LandSandBoat server, https://github.com/LandSandBoat/server, commit
# <full commit hash> (<date>): <the files and tables used>.
# LICENSE: GPL-3.0-or-later (LandSandBoat). This file is derived from that
# data (no code); see NOTICE and docs/research/provenance.md.
# Modified: <what was selected, converted, joined or corrected>.
```

Put a whole copied table in `content/lsb/`. A table that joins LandSandBoat
values with the engine's own (owned ids, measured heights) lives with the
engine content and carries the same header, and NOTICE lists it. These
tables are GPL-3.0-or-later, which makes `world-core` and the crates that
link it GPL-3.0-or-later as a whole (NOTICE).

## Facts from BG-Wiki

For content neither the install nor LandSandBoat holds, values may come
from BG-Wiki (rules in
[research/provenance.md](research/provenance.md#bg-wiki-facts)): facts
only, never its text. Resolve ids, names and messages from the install
wherever it holds them. A table that uses wiki facts starts with:

```text
# SOURCE: BG-WIKI, facts only (no text copied), read <date>:
# <page URL>, <page URL>, ...
# Modified: <what was taken, and which values the engine chose itself
# (ENGINE-AUTHORED) where the pages are vague>.
```

A table that mixes LandSandBoat rows and wiki facts carries both headers.

## The Rhai script

`content/forest.rhai` describes the first authored quest (stages, three
NPCs, dialogue pages and rewards) through six pure functions that run once
at start-up; the engine keeps their validated output and drops the script
engine before play. Scripts get no access to the player, files or the
host; source size, operations, call depth, strings and arrays are bounded,
and loops, closures, `eval`, modules, time and floats are disabled.
