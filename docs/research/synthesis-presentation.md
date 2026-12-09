# Synthesis: the motion and the crystal effect (open)

The engine resolves a synthesis at once and shows no motion or effect. This
note records what a bounded search found, so the next attempt starts from it.

## What was checked

- **The client's animation table.** The table that names a PC body's
  routine for each animation number (the one `asset_cache::fishing_motions`
  reads the fishing routines from: `fsh0` and `fsh2` to `fsh9` at
  animations 38 to 43, 50 to 53 and 56 to 62) holds no routine for
  animation 44, the number a server sets while a character synthesizes.
  Its entry is the table's "no routine" value, as are its neighbours. The
  synthesis pose is therefore not a body routine chosen by animation
  number, the way the fishing ones are.
- **The body's action files.** The files beside the fishing one in the
  Hume male action bank hold the chocobo riding clips and the fishing
  clips; none holds a routine or clip that reads as synthesis.
- **How a server starts it.** LandSandBoat sends an effect message
  (its packet 0x030: the character, an effect number, a type and a
  status) with effect numbers 0x10 to 0x17, one per crystal element
  (water, wind, fire, earth, lightning, ice, light, dark), and the result
  in the type. So the client plays a scheduled effect chosen by that
  number, which carries the body's motion, the crystal and the sounds.

## What is not known

Which of the install's files that effect number selects. The action effect
caches (`asset_cache::action_effects`) find an ability's or a spell's file
from its own table; no table read so far maps these eight numbers to a
file. Finding it means reading how the client handles that message.

## Rule for the engine meanwhile

No stand-in. An engine-invented motion or effect is not shown in place of
the client's own; `docs/STATUS.md` keeps the gap.
