# Synthesis: the motion and the crystal effect

The engine shows a synthesis with the original's own parts
(`asset_cache::action_effects::synthesis` in `ui/show.effects`,
`asset_cache::body_shows`,
the viewer's `synth_show`). This note records how the original client
presents one, read from the client as a behavioural reference (no client
code is reproduced here) and from an owned install, and how the engine
differs.

## What the client does

- **The server's message.** LandSandBoat sends an effect message (its
  packet 0x030) naming the character, an effect number and a result, and
  sets the character's animation to 44 while the synthesis runs. The
  effect numbers are 0x10 to 0x17, one per crystal element (water, wind,
  fire, earth, lightning, ice, light, dark). LandSandBoat leaves the
  message's time field unset.
- **The effect file.** The client treats the effect number as an item
  effect: the file is the item effect file of that number (file-table
  slot 4912 + the number). So the eight crystal effects are slots 4928 to
  4935. Each of those files holds the schedulers `main`, `strt`, `loop`,
  `frst`, `stcr`, `ednn`, `edmm` and `edxx` with their particle
  generators, keyframes, textures, models and sounds.
- **The body.** There is no synthesis body routine. The character kneels
  with the rest-start routine `res0` and stands with the rest-end routine
  `res2`. That is why the animation table holds no routine for animation
  44.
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

## What the schedulers hold

Read from the files with the engine's scheduler reader:

- `frst` asks the body for the crafting clip `ri0` 20 ticks in (blended
  over 30 ticks), starts `strt` 160 ticks later and then `loop` five
  times, 90 ticks apart. It runs 630 ticks in every one of the eight
  files.
- `strt` and `loop` start the crystal's particle generators and sounds.
- `ednn`, `edmm` and `edxx` start the result's generators and sound. On
  the reference install they run 99 to 220, 76 to 99 and 134 to 174
  ticks.
- `stcr` stops `frst`, `strt` and `loop` and ends their generators.
- `main` starts `strt`, `loop` and a result scheduler by a name built at
  run time; the sequence above never starts it.
- `ri0` is in each body's movement file, beside the rest clips.

## How the engine differs

- The host resolves a synthesis at once (ENGINE, a design decision: a
  synthesis that took the show's time would slow crafting to the
  original's pace), so the items arrive before the show. The result's
  log lines and the menu's notice are held until the result scheduler
  has run, about where the client would report the end and LandSandBoat
  would send the result (its own timer is 16 seconds); a synthesis cut
  short, or a new one, shows them at once (`PlayState::hold_synthesis_result`).
- "Synthesize all" (ENGINE) resolves the next synthesis every 300 ticks
  (`crafting_actions::RUN_PERIOD`), a little longer than one show, so each
  has its own show and result.
- The work and the result are cut short (ENGINE, for a quicker synthesis:
  `synth_show::QUICK_WORK`, 120 ticks, and `QUICK_RESULT`, 80): the work's
  effects end as the result's start, and the body stands while the result's
  effect still plays to its end.
- The body kneels with `res0`'s first clip and then holds the crafting
  clip as a loop; the work scheduler starts 20 ticks before the kneel
  ends, so its own request for the clip falls where the kneel ends. The
  client's wait for `res0` is not reproduced.
- A new synthesis replaces a show still running, and moving ends it; the
  effects then stop at once and `stcr` is not played.
- The scheduler commands the engine's effect reader does not play are
  left out (reported by the bake tool).

## Not known

- How long the client waits on `res0` before `frst`.
- Whether retail sends a time with the message; LandSandBoat does not, so
  `frst` running through is what a LandSandBoat player sees.

## Not seen

The show was seen once in a run of the game (a wind crystal synthesis:
the kneel, the effect for about ten seconds, the result's flash, the
stand), and again in the Mog House. Its sound was measured at the
game's audio output for the length of the show, not listened to. The
kneel and the crafting
pose were checked on every body in off-screen renders, and the fire
crystal's work, success, break and high-quality effects were looked at
in an off-screen capture through the game's own presenter, with their
sounds submitted,
as were the work effects of all eight crystals, each showing its own
element.
