# Provenance

Where the engine's knowledge comes from, and what may and may not be in
the repository.

## Sources and what each may be used for

| Source | Use |
|---|---|
| The user's own installed client data | Read by the engine at run or bake time. Formats are derived from bounded reads of it. Its assets, event scripts and message files are never committed (some tables name or quote text such as NPC names or a line, to identify a row); caches made from it stay private. |
| The user's own client executable | Studied to write behaviour specifications in prose (for example [equipment-material-classes.md](equipment-material-classes.md)). No client code is reproduced. |
| LandSandBoat data tables | Copied as data, with a header per file, under GPL-3.0-or-later (below). |
| LandSandBoat and other emulator code | A behavioural reference only: read to learn what the server does, then the engine's own Rust is written. No C++, Lua or SQL is pasted or transliterated. |
| Public written documentation | Allowed as a lead; recorded where used. |
| BG-Wiki (https://www.bg-wiki.com/ffxi/) | Facts only, for content neither the client data nor LandSandBoat holds (below). |
| Crates from crates.io | Permissively licensed dependencies only. |

## LandSandBoat data

Data from LandSandBoat (https://github.com/LandSandBoat/server), commit
`f07e73a86be44b5c8728159c4bdcf63285b922a9` (2026-11-17), read from a local
clone. LandSandBoat's source files are licensed GPL-3.0-or-later, and so
are the tables derived from them.

- Whole tables go one per file into `crates/world-core/content/lsb/`:
  NPC lists, shops, mob pools, groups, spawn points, drops, skills and
  skill lists, abilities, traits, spells to 99, merits, job points, Home
  Points, Survival Guides, outposts, Trusts, crafting, fishing, titles,
  mission and quest steps, Abyssea and Adoulin data.
- Tables that join LandSandBoat values with engine-authored values from
  the owned data (owned entity ids, measured floor heights, owned model
  files, owned message numbers, corrected warp positions) live with the
  engine content in `content/npc/` and `content/campaign/` and carry the
  same header; NOTICE lists them all.
- Each header names the repository, the commit, the files read, the
  licence and how the data was selected, converted or corrected.

## BG-Wiki facts

Where neither the owned client data nor LandSandBoat holds a piece of
content (for example Assault missions, Nyzul Isle floors, Dynamis statues,
quests the server never scripted), the engine may take its values from
BG-Wiki. Prefer the client data first: an id, name or message the install
holds is resolved from the install, not typed in from the wiki.

- BG-Wiki's text is licensed CC BY-NC-SA 3.0, which does not combine with
  this repository's tables, so no wiki text is copied: no descriptions,
  walkthrough prose, tables pasted whole, or images.
- Only facts are taken (levels, HP, timings, counts, drop items and rates,
  positions described in the text, rule conditions) and written into the
  engine's own tables in the engine's own format.
- Each table or row that uses such facts says so, naming the page URLs it
  used and the date read, with the label `BG-WIKI` (see
  [content-authoring.md](../content-authoring.md)). Where the wiki is vague
  and the engine picks a value, that value is labelled ENGINE-AUTHORED as
  well.

## Labels in code and tables

- **Owned** (`[OWN]`, `owned:`): read from the user's install.
- **Observed** (`[OBS]`): a format fact established on owned files.
- **LandSandBoat** (`lsb`): copied data, as above.
- **BG-Wiki** (`BG-WIKI`): facts taken from the wiki's pages, as above;
  no text copied.
- **ENGINE / ENGINE-AUTHORED** (`[AUTHORED]`): the engine's own choice where
  the original server's behaviour is not in the client data, such as zone
  music, weather frequencies, NPC looks, Coalition Assignments and some
  instance battles. These are not claims about the original game.

## Bundled third-party files

Fira Sans Condensed (SIL Open Font License 1.1) in `crates/ui/fonts/`, see
NOTICE. Nothing from Square Enix is included.
