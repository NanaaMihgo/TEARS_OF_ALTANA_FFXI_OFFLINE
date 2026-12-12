# Sitting on the ground (identified, not built)

The engine offers the chair sit (`/sitchair`) but not the ordinary `/sit`.
This note records what the original does, read from an owned install and
from the client as a behavioural reference, so it can be built.

## What the original does

- **The routines.** Each PC body's movement file (the one
  `asset_cache::original_states` reads the rest routines `res0` and `res2`
  from) also holds `sit0`, `sit1` and `sit2`.
- **When they play.** Sitting is not an emote from the emote table: it is
  an animation state, like resting. A server sets the character's
  animation to 47 for `/sit` and back when the character stands. The
  client plays `sit0` on the body when the animation becomes 47 and `sit2`
  when it stops being 47. Its code never names `sit1`, so `sit0` leads
  into the seated loop by itself.
- The chair is animation 48, with its own routines in the action bank
  (the ones the engine's chair sit already plays).

## What is not known

- The steps inside `sit0`, `sit1` and `sit2` (their clips, lengths and
  loops): reading the routines as `original_states` reads the rest ones
  will tell.
- What ends a sit besides the command (moving, engaging): LandSandBoat's
  handling is the reference for that.

## To build it

- Read `sit0` and `sit2` (and `sit1` if `sit0` does not hold the loop)
  beside the rest routines in the states cache.
- Give the host a sitting state that `/sit` toggles and that movement or
  a fight ends, without the recovery resting gives.
- Play the routines on the body as the rest ones are played.
