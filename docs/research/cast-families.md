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

## The gap

Trust spells (ids from 896) have no row in the engine's cast family
table, so calling a Trust plays the generic cast. The original gives
Trust magic its own routines: the body uses the summoning start clip and
the effects are the Trust type's own.

## Not known

Where the client takes the two-letter type from for a given spell (no
table of these names is in its code): the spell's own record or the
server's cast message. For Trust the pairing rests on the name (`fa`,
Faith, the original name of Trust) and on the routine reusing the
summoning clip.

## To build it

Add a Trust family to `original_cast` (start `cafa`, finish `shfa`) with
its row in the family table, and its effect routines beside the other
families in `asset_cache::action_effects`. A build then needs its cast
motion and action effect caches baked again.
