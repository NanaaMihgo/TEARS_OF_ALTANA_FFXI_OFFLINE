# Cast routines by magic type (survey)

`asset_cache::original_cast` gives white, black, summoning, ninjutsu and
blue magic their own cast routines, songs and geomancy the routines their
caster's ranged item selects, and everything else the generic one.
A survey of an owned install's body and system files, with the client as
a behavioural reference, shows what the other magic types have.

## What the files hold

A PC body's movement file names its cast routines `ca` + a two-letter
magic type for the start and `sh` + the type for the finish. Beside the
five the engine uses:

| Type | Start | Finish | What they play |
|---|---|---|---|
| `so` (songs) | `caso` | `shso` | no clip of their own: one command plays `lc0#` / `ls0#` by the ranged item |
| `ge` (geomancy) | `cage` | `shge` | no clip of their own: one command plays `lc1#` / `ls1#` by the ranged item |
| `fa` (Trust) | `cafa` | `shfa` | the summoning start clip, with its own system effects at the start and the finish |
| `lg` (ranged attacks) | `calg` | `shlg` | the same command, `lc##` / `ls##` by the ranged model's class (`original_ranged`) |
| `it` (items) | `cait` | `shit` | the item-use clips |

The system file holds matching effect schedulers per type (a start, a
stop and two more for each), for the types above and a few more (`ao`,
`gc`, `gh`, `te`, `nm`).

## Songs and geomancy

The song and geomancy routines each hold one command that plays a body
routine named `lc` (start) or `ls` (finish) and two digits, which the
client takes from the caster's ranged model's class, the same number the
ranged attack routines use. For a song the class is kept when it is 0, 1
or 2 and read as 0 above that (with no ranged model nothing plays);
geomancy takes 11 for class 11 and 10 for anything else. So a song plays
`lc00`/`ls00` (singing, no instrument: an empty ranged slot is class 0),
`lc01`/`ls01` or `lc02`/`ls02` (the two instrument classes), and geomancy
`lc10`/`ls10` or, with the class 11 handbell, `lc11`/`ls11`. Each `lc`
routine draws, then holds a loop; its `ls` stops it and plays the finish.

Built: five more cast families (`Song0`, `Song1`, `Song2`, `Geomancy10`,
`Geomancy11`), baked into the cast motion cache (its version 2; a version
1 cache is still read and keeps the generic cast for songs and
geomancy), and chosen in the viewer by the body's ranged item.

## Alter egos

An alter ego's model file carries the same start and release routines as
a race's movement file, under the same names, for the kinds of magic it
casts, with clips of its own in up to three parts (body layers). Built:
`trust_cast_motions` bakes them per model
(`asset_cache::trust_cast_motions`, `FFXI_TRUST_CAST_MOTIONS`); the
viewer plays the start routine at its own rate, loops its last clip until
the cast ends, then plays the release. A model that lacks a kind plays
the clips of the race whose skeleton it stands on; one that has neither
keeps its stance. A song uses whichever instrument class the model has.

## Trust magic

The original gives Trust magic its own routines: the body uses the
summoning clips and the effects are the Trust type's own. `cafa` starts
the same clip with the same command as the summoning start, and `shfa`
runs the same release routine as the summoning finish; the two differ
from the summoning pair only in the effect schedulers they name.

Built: Trust spells (ids from 896) have a row in the cast family table
that gives the body the summoning clips without the summoning effects
(`original_cast::Kind::Motion`), and the viewer uses it while a Trust is
being called.

The Trust type's own effects are baked from `cafa` and `shfa`
(`asset_cache::action_effects::trust_cast`) and played as a Trust call
starts and completes: two generators and a sound at the start, eight
generators and two sounds at the finish on the reference install.
Building them needed two things of the effect reader: the particle
update command that changes a particle's colour rates over time (its
four signed constants a second are added to the rates the colour step
uses, each step truncated toward zero), and the sounds an event-bank
routine starts with the generator-start command and a numeric name.

## Where the type comes from

The client holds no table of these names: the server's cast-start
message names the routine (`ca` + the type) and its interrupt (`sp` +
the type). LandSandBoat chooses the type from the spell's group in its
spell list, so the engine reads those groups
(`world_core::spell_groups`, `content/lsb/spell-groups.tsv`) instead of
spell id ranges. They differ from the ranges for 107 spells, among them
Siren (summoning), the `-ga` and `-ja` spells, Cura II and III and the
Boost and Gain spells (white or black), and the elemental and support
spells in the geomancy range (black or white). The id ranges remain only
for a spell the table does not hold.

## Still open

The routines' control commands the reader leaves out (the weapon
handling of `hwmg`, the frozen-source command of `eifa`, the `wash` of
the finish), and the stop routine `stfa` on an interrupted call: the
engine ends the start's effects at once, where `stfa` stops the sound
and lets the particles die out.
