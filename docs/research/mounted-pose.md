# Riding: the rider's pose (identified, not built)

While riding, the engine hides the character's body and draws the
stables' chocobo at the player's place. This note records where the
original keeps the rider's motions, read from an owned install, so the
seated rider can be built.

## What the install holds

- **The riding file.** Each PC race's action bank (the bank
  `asset_cache::fishing_motions` reads the fishing file from, at ordinal
  1) holds a riding file at ordinal 0. It has one group and:
  - clips in the two usual parts (`…0` the legs, `…1` the upper body):
    `chi` (sitting still), `wlk` and `run` (the rider's own walk and run
    in the saddle), `mvb`, `chh`, `ch1` and `ch2`;
  - three routines: `coff` (plays `ch1`, then `ch2`: getting off), `chor`
    (plays `chh`) and `cdam` (plays `chd` and `bb1`: taking a hit).
- **The seat is in the clips.** The riding clips lift the body's hip bone
  to saddle height themselves (about 0.7 to 0.85 in model units in `chi`,
  `wlk`, `run` and `mvb`, where an ordinary clip moves it about 0.01), and
  the getting-off clip brings it back to the ground. So the rider is not
  attached to a bone of the mount: rider and mount stand at the same
  place.
- **The mount.** In the client the chocobo is an ordinary skeleton actor
  with no behaviour of its own.

## What is not known

- Where the `chd` clip of `cdam` lives (it is not in the riding file).
- What `mvb` and the `chor` routine are for.
- Whether the rider and mount really share one origin: the clips say so,
  the client's code has not been read for it.

## To build it

- Bake each race's riding file as the fishing file is baked (routines and
  clips, bounded by the race's skeleton).
- While the host has a ride, draw the body again and play `chi` when
  still and `wlk` / `run` when moving, at the mount's place; play `coff`
  when the ride ends.
