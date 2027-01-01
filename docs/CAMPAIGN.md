# Story and campaign

The engine is its own server: it decides which step of a mission or quest
you are on and which cutscene plays next, and it plays the cutscenes from
the event scripts and dialogue of your own install. Event scripts are
baked into a private events cache (`events` example, `FFXI_EVENTS`); no
dialogue or script bytes are in the repository.

## How a story step works

- **Steps** are host state in the save, kept by the modules of
  `crates/world-core/src/` (`nation_mission`, `sandoria_events`,
  `nation_events`, `zilart_missions`, `cop_missions`, `toau_missions`,
  `crystal_war`, `wotg`, `soa`, `abyssea`, `coalition`, `quests`). Which
  event a step plays, its parameters and what it grants come from the
  original event banks and, since the emulator data was allowed, from
  LandSandBoat's mission and quest scripts read as data
  (`content/lsb/story-steps.tsv`, `story-beats.tsv`, `wotg-steps.tsv`,
  `soa.tsv`, ...).
- **Cutscenes** run on the engine's event interpreter. A scene is
  *certified* when the viewer can run it headless to its end with every
  actor, message and placement resolved (`--verify-event`,
  `--verify-mission`); about 700 scenes are certified.
- **Battlefields and instances** are areas entered by an event, with their
  opponents called up as quest monsters.
- **Gates.** Retail prerequisites are kept: the [S] areas open at Wings of
  the Goddess mission 1 at a Cavernous Maw; WotG and SoA missions wait for
  their nation quests and imprimaturs.

## Storylines

| Storyline | State |
|---|---|
| Nation missions | San d'Oria, Bastok and Windurst 1-1 to 9-2 on the original events; a few objectives with a stand-in opponent or place |
| Rise of the Zilart | All 17 missions and the epilogue at the original's places and on its events (`story_beats`); battlefields with their opponents; the Ark Angels are one fight |
| Chains of Promathia | 1-1 to 8-4 at the original's places and on its events (`story_beats`), with their battles; some guardian monsters and the Warmachine are left out |
| Treasures of Aht Urhgan | Missions 1 to 48 at the original's places and on its events (`story_beats`); 36 and 46 to 48 at the engine's own speakers |
| Wings of the Goddess | Missions 1-54, the Crystal War nation chains (San d'Oria and Bastok further than Windurst) |
| Seekers of Adoulin | 1-1 to 4-3-1, Waypoints, Children of the Rune, Dances with Luopans |
| A Crystalline Prophecy | Missions 1-9 on the original events, from Lower Jeuno at level 10: the Seedspall items, the fields' Goblins and their key items, the Seed Mandragoras at Qufim Island (an engine-authored fight), Fei'Yin's Seed Afterglows and the Mark of Seed, Qu'Bia Arena's Seed battlefield, the Hall of the Gods and Lower Delkfutt's Tower; stops at Banishing the Echo, for which LandSandBoat has no script |
| A Moogle Kupo d'Etat | All fourteen missions from the Mog House moogle at level 10 (the Mog House steps in engine text, the rest on the original events): the helm key items, the Cardian orbs and confrontation, the chocobo `/dig`, the nine stones, the Mog Festival's booths; the battles with Nanaa Mihgo and Riko Kupenreich are not fought (their scenes play) |
| A Shantotto Ascension | Missions 1-5 on the original events, from Windurst Walls at level 10: the Sarutabaruta scenes and the Enfeeblement Kit, Trodden Snow, the six Cloisters' primes (quest monsters, without the battlefield) and their counterseals, Andrause's three pictures; stops at Enemy of the Empire (II), which LandSandBoat has no script for |
| Rhapsodies of Vana'diel | 1-1 to 2-25 on the original events (Whitegate's from its second event table), from a nation town at level 3, on the Selbina or Mhaura path: Norg's Oaken Door, the Shattered Telepoints, Qufim Island's Undulating Confluence and Ophiotaurus, Escha - Zi'Tah's arrival, the Yuhtunga Jungle's Siren, Jeuno, Whitegate, the Alzadaal ruins, the Cavernous Maws' ???, the Walk of Echoes' Ornate Door and Grauberg [S]'s Cetus; engine lines where a scene never ends on its default answer; stops at 2-26 |
| Abyssea | Nine areas, the Cavernous Maw entrances, visitant time, atma and lights; the first two quests of its story; the notorious monsters the ??? of six areas call with their pop items and key items; five of the nine area quests and five more of the quest log's |
| Limit breaks | Maat's quests to 75, the Nomad Moogle's to 99 |

## Engine-authored content

Where the original story depends on something neither the install nor
LandSandBoat holds, the engine adds its own, marked ENGINE-AUTHORED:

- **Coalition Assignments** (`world_core::coalition`): ten completed
  assignments meet Seekers of Adoulin 1-6's imprimatur gate.
- The battles of some instances (Ghoyu's Reverie, Everbloom Hollow) at the
  original rows.
- Wings of the Goddess mission 37's battle: the Throne Room [S]'s door
  leads into its first arena, where the Shadow Lord stands (LandSandBoat
  has no battlefield for it). He is drawn with his battle body of the
  present-day Throne Room, because his own model of the past has no
  attack animations.
- Seekers of Adoulin 3-6-3's battle in Cirdas Caverns [U]: the Primogenial
  Marolith and four Gargouille Drudges at LandSandBoat's positions, entered
  from the Hollowed Pathway of Kamihr Drifts (LandSandBoat has no instance
  for the zone). The three allies of the original battle are left out.
- Seekers of Adoulin 4-1-1 and 4-1-2: Port Storage always asks for the
  four Locks of Manticore Hair (LandSandBoat picks one of five item sets
  at random; the other four are not items the engine carries), and
  speaking to it while carrying them is the trade.
- A character left on Mount Kamihr with no mission step there is carried
  back down to Kamihr Drifts.
- Text stand-ins for the few events missing from the install's banks.

Progress beyond what older builds can read is kept in sidecar files beside
the save (for example `.coalition`, `.crafts`, `.fishing`, `.questlog`), which older
builds leave alone.
