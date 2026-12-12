# Cast routines by magic type (survey)

`asset_cache::original_cast` gives white, black, summoning, ninjutsu and
blue magic their own cast routines and everything else the generic one.
A survey of an owned install's body and system files, with the client as
a behavioural reference, shows what the other magic types have.

## What the files hold

A PC body's movement file names its cast routines `ca` + a two-letter
magic type for the start and `sh` + the type for the finish. Beside the
five the engine uses:

| Type | Start | Finish | What they play |
|---|---|---|---|
| `so` (songs) | `caso` | `shso` | no clip (the instrument only), as the engine notes |
| `ge` (geomancy) | `cage` | `shge` | no clip; the finish only sheathes |
| `fa` (Trust) | `cafa` | `shfa` | the summoning start clip, with its own system effects at the start and the finish |
| `lg` | `calg` | `shlg` | weapon handling only |
| `it` (items) | `cait` | `shit` | the item-use clips |

The system file holds matching effect schedulers per type (a start, a
stop and two more for each), for the types above and a few more (`ao`,
`gc`, `gh`, `te`, `nm`).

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

Not built: the Trust type's own effects at the start and the finish.

## Not known

Where the client takes the two-letter type from for a given spell (no
table of these names is in its code): the spell's own record or the
server's cast message. For Trust the pairing rests on the name (`fa`,
Faith, the original name of Trust) and on the routine reusing the
summoning clip.

## To build the effects

Add a Trust family beside the others in `asset_cache::action_effects`
(start `cafa`, stop `stfa`, finish `shfa`) and have the viewer present it
for a Trust call, which is not a spell cast in the host today. A build
then needs its action effect cache baked again.
