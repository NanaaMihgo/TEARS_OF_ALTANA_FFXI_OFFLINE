# Sitting on the ground

`/sit` is built from this: `asset_cache::body_shows` bakes the routines,
`world_core::emote` holds the sit as three kinds (sit down, the seated
loop, stand up) and the viewer plays them on the body. This note records
what the original does, read from an owned install and from the client
as a behavioural reference.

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

## What was found building it

On all eight bodies `sit0` plays `si0` once (120 ticks) and then loops
`si1` (150 ticks a cycle), and `sit2` plays `si2` once (120 ticks). So
`sit1` is not needed.

## How the engine differs

The host keeps the sit as an emote-like state (ENGINE), not as an
animation number, and a fight does not end it: the host refuses the sit
while engaged instead.
