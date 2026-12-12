# Riding: the rider's pose

The seated rider is built from this: `asset_cache::body_shows` bakes each
race's riding clips and the viewer plays them on the body while the host
has a ride. This note records where the original keeps the rider's
motions, read from an owned install.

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

## What was found building it

`coff` plays `ch1` (104 ticks) and then `ch2` (72 ticks). The two
Tarutaru riding files hold no `ch2` clip, so their getting off is `ch1`
alone.

## The mount's size

The riding clips seat the bodies at different heights: measured at the
hips in the still clip, an Elvaan and a Galka ride about a quarter higher
than a Hume, a Mithra a little lower and a Tarutaru about a sixth lower.
The install's chocobo models are all one size, so one mount cannot fit
every rider at one place. How the original sizes the mount is not known:
every chocobo skeleton in the install is the same size, and no per-race
table of sizes was found in the client.
ENGINE-AUTHORED: the engine sizes the mount so that its saddle meets the
rider's hips (`chocobo_ride::fit`).

One outside fact fits the rule in one direction: the game's own lore
has a chocobo breed reduced in size to carry Tarutaru (a fact from a
community wiki's chocobo page, not its text). Nothing found says the
same of a larger mount for an Elvaan or a Galka; that half rests on the
riding clips alone.

## The rider's own mount model

The install holds a chocobo model made for riders, apart from the
stables' NPC chocobos: a file with the chocobo's skeleton and meshes,
its own clips under the same names as the rider's (`chi`, `wlk`, `run`,
`mvb`, `ch1`, `chh`, and a hit clip) and its own `coff`, `chor` and
`cdam` routines. The file beside it is the same chocobo in separate body
parts. The client picks the mount by a model kind and a number added to
that file's place in the file table.

Built: `asset_cache::creature::Creature::load_owned_mount` bakes that
model with its still and running clips into `ui/mount.creature`, and the
viewer draws it under the rider with its clip at the rider's own phase.
Its walk clip, its getting-off clip and its routines are not used.

The client asks for the second of the two models (an armoured chocobo
in separate body parts) in the Wings of the Goddess past areas and for
the first everywhere else, and the engine does the same
(`ui/mount-past.creature`). The client can add further parts from a look
sent for the mount; none is sent for a rental, so the file's own parts
are what is drawn. A dozen of its face corners overshoot a texture edge
by a sixty-fourth; the converter takes those back to the edge, for the
rider's mounts only (ENGINE).

## How the engine differs

The engine plays `chi` when still and `run` when moving (never `wlk`),
does not play `cdam` or `chor`, and plays `coff` after the host has
already ended the ride (ENGINE: the host ends a ride at once).
