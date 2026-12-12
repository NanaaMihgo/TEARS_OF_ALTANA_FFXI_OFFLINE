# Synthesis: the motion and the crystal effect (identified, not built)

The engine resolves a synthesis at once and shows no motion or effect.
This note records how the original client presents one, read from the
client as a behavioural reference (no client code is reproduced here), so
the presentation can be built from it.

## What the client does

- **The server's message.** LandSandBoat sends an effect message (its
  packet 0x030) naming the character, an effect number, a result and a
  time, and sets the character's animation to 44 while the synthesis
  runs. The effect numbers are 0x10 to 0x17, one per crystal element
  (water, wind, fire, earth, lightning, ice, light, dark).
- **The effect file.** The client treats the effect number as an item
  effect: the file is the item effect file of that number (file-table
  slot 4912 + the number below 100, as `formats::event::action_visual_file`
  kind 0 already computes). So the eight crystal effects are slots 4928 to
  4935. Each of those files holds the schedulers `main`, `strt`, `loop`,
  `frst`, `stcr`, `ednn`, `edmm` and `edxx` (and one of `s000` / `t000`)
  with their particle generators, keyframes, textures, models and sounds.
- **The body.** There is no synthesis body routine. The character kneels
  with the rest-start routine `res0` and stands with the rest-end routine
  `res2`, the ones `asset_cache::original_states` already reads. That is
  why the animation table holds no routine for animation 44.
- **The sequence.**
  1. The body plays `res0`; the client waits for it to end.
  2. It starts the file's scheduler `frst` on the character.
  3. While `frst` runs and the synthesis is still in progress, it counts
     the message's time down; at zero it stops `frst` and starts the
     result scheduler. If `frst` ends first, the result scheduler starts
     at once.
  4. The result scheduler is `ednn`, `edmm` or `edxx` for result 0, 1 or
     2 of the message (LandSandBoat's success, failure and high-quality
     results).
  5. When it ends, the body plays `res2` and the client tells the server
     the synthesis has finished.
  - If the character's animation stops being 44 while `frst` runs (an
    interrupted synthesis), the client stops `frst`, starts `stcr`, plays
    `res2` and reports the interruption.

## What is not known

- What `main`, `strt`, `loop` and `s000` / `t000` are for: the sequence
  above never names them, so `frst` (or the result schedulers) presumably
  starts them itself. Reading the schedulers' own commands will tell.
- The time the server sends (LandSandBoat's value) and how long each
  scheduler runs in practice.

## To build it

- Bake the eight files as action effect entries with their named
  schedulers (the item effect bake already reads this file range).
- Give the host a synthesis in progress (today it resolves at once) or
  present the sequence after the result, as the engine chooses; say which.
- Play `res0`, `frst`, the result scheduler and `res2` on the player's
  body in that order.

No stand-in is shown meanwhile; `docs/STATUS.md` keeps the gap.
