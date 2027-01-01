# Client parity checklist

What the original client presents or keeps from the messages its server
sends it, and whether the engine has the same, by game feature. It was
made by going through every server message the client registers a handler
for, with the client as a behavioural reference and LandSandBoat's message
definitions for their meaning; nothing from either is copied
([provenance.md](provenance.md)). In the engine the host's state stands
in for those messages: the viewer reads it directly.

Of the 108 handled messages: 42 are covered, 24 partly, 7 are missing, 28
do not apply to an offline single-player game and 7 small ones are not
identified yet. Chat, party lists, the treasure pool, equipment and the
spell and ability lists reach the client by another route and are not in
this count.

✅ covered · 🟡 partial · ⬜ missing

## World and actors

- ✅ Monsters and residents: placing, moving, facing, HP, claim colours on
  the name plates, showing and hiding per quest or mission.
- 🟡 Death and corpses: the death clip, the corpse loop and the fade-out
  (`kesu`) play, and a returning monster fades in. The server starts the
  fade in the original; here the corpse's hold time is the engine's own.
- ✅ Weather, with its sky and sound.
- 🟡 Area animations the server starts (the client's map and actor
  effect routines): those run by events and by actions play; the ones a
  server starts on its own, such as banner announcements, do not.
- ✅ Positions set at once (warps, repositioning).

## Combat

- 🟡 Actions: melee, ranged attacks, spells, abilities, weapon skills and
  monster moves play with their effects, sounds and log lines. Melee
  results show when the blow lands; spells, weapon skills, abilities,
  ranged attacks and kicks still show at once.
- 🟡 Battle and system messages: the battle log and the common refusal
  notices use the client's battle and system message tables (melee,
  spells, abilities, weapon skills, skill-ups, items, afflictions,
  shadows, Steal, points, buffs and their wearing off, enemy drops,
  alter-ego actions, an alter ego's own line when called, defeated or
  released, pets' melee hits by the pet's name, cooldown, TP/MP,
  silence, range, Trust refusals); an encounter's start and stop write
  nothing, as in the client. Nyzul Isle's lines and the battlefields'
  entry, time-limit, time-up and all-fallen lines are the area's own
  dialogue lines. The engine's own companions joining or leaving, pet
  actions other than melee, mission and quest lines, Assault, Dynamis and
  Limbus lines and the engine's own gates keep the engine's wording.
- ✅ Party members' status icons beside the party list.
- ✅ Pets: while a pet is out (a charmed or called pet, an avatar or
  spirit, a wyvern, an automaton, or a luopan) a small window just above
  the party list shows its name, HP bar and TP (a luopan's HP only), as
  the client's pet line over its party list does; the Modern window adds
  MP (the client shows the pet's MP only through chat text). The window's
  frame, and its place above the target window when the party list is
  tall, are the engine's. The client's line for an Adventuring Fellow is
  not there (no Fellows offline).
- 🟡 Revival: the window shown while knocked out returns you home, or,
  while you hold Reraise, offers Reraise with the HP it restores.
  Alter egos raise one another, not the player.
- ✅ Ability recasts.
- ✅ `/assist`, from the host's state (a monster here only fights you or
  your party).
- 🟡 Wide Scan lists nearby foes in the battle log; there is no scan
  window or tracking arrow.

## Battlefields

- ✅ The time left: while a battlefield's time limit runs (orb
  battlefields, mission and quest battlefields, Maat's and the
  Puppetmaster's trials, Limbus) a countdown window shows it as the
  client's does: Classic on the client's own window with its hourglass,
  "M:SS" (from an hour "H:MM:SS"), red and pulsing in the last minute,
  grey at zero; Modern in its own style. ENGINE: it also shows for
  Assault, Nyzul Isle and Dynamis, with a defeat count where the content
  keeps one, and stands under the cast bar (the client shares the cast
  bar's place). The client's objective progress bars, help text and fence
  are not drawn (the rules reference uses them in a few scripts only).
- ✅ Entry and registration (each piece of content has its own rules).

## Character and progression

- ✅ Jobs and levels, attributes, skills, merits, job points, titles.
- ✅ Status icons with their time left.
- ✅ Key items, and the journal of missions, quests and titles.
- ✅ The character's look from its equipment.
- 🟡 Currencies: points are shown in the windows that spend them; there is
  no currencies window.
- ⬜ Records of Eminence and Unity.

## Items, shops and services

- ✅ Bags and item lists. 🟡 Item details lack augments and charges.
- ✅ Shops, guild shops, the Auction House (single player).
- 🟡 Guild recipe advice: the synthesis window lists recipes near your
  level; there is no guild advisor.
- 🟡 Synthesis and chocobo digging: digging works with its result in the
  log but no motion (work on both is in progress separately).
- ✅ Fishing and its fight.

## Mog House

- ✅ The moogle's menu.
- ⬜ The delivery box, furnishing and gardening.

## Map and interface

- ✅ Party members on the field map (light blue marks, an engine colour).
- ⬜ The client's own map images and floor maps: the round map is drawn
  from the area's collision.
- ✅ Settings, emotes and job emotes. ⬜ `/jump`.
- Engine only: the Tutorial window and the quest tracker (the next step,
  the way and a gold map mark). The original client has neither.

## Music

- 🟡 Field and battle music per area, and the music an event sets with its
  fades. There is no mount music, and music a battlefield sets is not
  followed outside cutscenes.

## Conquest and campaigns

- 🟡 Conquest: Signet, points and the guards' stock, with fixed region
  owners; no weekly tally, ranking or Besieged.
- 🟡 The Crystal War campaign: its quests and areas, but no campaign map
  or Allied Notes window.

## Not applicable offline

Other players (their characters, trade, bazaars, party invitations,
checking them, `/jump` by others), linkshells, visiting another's Mog
House, world passes, PvP, server text fragments and game-master messages.

## Gaps a player would notice most

1. The engine's own wording of the battle and system messages the
   client's tables are not yet used for (pet actions other than melee,
   mission and quest lines, and content lines other than Nyzul Isle's and
   the battlefields').
2. Results of spells, weapon skills and abilities shown before their
   effect lands.
3. No mount music; battlefield music outside cutscenes.
4. No map images or floor maps.
5. Wide Scan's window and tracking.
6. The Mog House's delivery box, furnishing and gardening.
7. Currencies, Records of Eminence and Unity.
