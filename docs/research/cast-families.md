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

The Trust type's own effects are baked from `cafa` and `shfa`
(`asset_cache::action_effects::trust_cast`) and played as a Trust call
starts and completes: two generators and a sound at the start, eight
generators and two sounds at the finish on the reference install.
Building them needed two things of the effect reader: the particle
update command that changes a particle's colour rates over time (its
four signed constants a second are added to the rates the colour step
uses, each step truncated toward zero), and the sounds an event-bank
routine starts with the generator-start command and a numeric name.

## Not known

Where the client takes the two-letter type from for a given spell (no
table of these names is in its code): the spell's own record or the
server's cast message. For Trust the pairing rests on the name (`fa`,
Faith, the original name of Trust) and on the routine reusing the
summoning clip.

## Still open

The routines' control commands the reader leaves out (the weapon
handling of `hwmg`, the frozen-source command of `eifa`, the `wash` of
the finish), and the stop routine `stfa` on an interrupted call: the
engine ends the start's effects at once, where `stfa` stops the sound
and lets the particles die out.
