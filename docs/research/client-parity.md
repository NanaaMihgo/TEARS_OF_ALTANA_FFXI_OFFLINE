# Client parity checklist

What the original client presents or keeps from the messages its server
sends it, and whether the engine has the same, by game feature. It was
made by going through every server message the client registers a handler
for, with the client as a behavioural reference and LandSandBoat's message
definitions for their meaning; nothing from either is copied
([provenance.md](provenance.md)). In the engine the host's state stands
in for those messages: the viewer reads it directly.

Of the 108 handled messages: 40 are covered, 25 partly, 8 are missing, 28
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
  shadows, Steal, points, cooldown, TP/MP, range, Trust refusals); an
  encounter's start, poison ticks, Trust and pet actions, buff lines and
  the engine's own gates keep the engine's wording.
- ✅ Party members' status icons beside the party list.
- 🟡 Pets: the pet's HP, MP and TP are in the pet command panel only; the
  client also shows them in a small window under the party list.
- 🟡 Revival: the window shown while knocked out returns you home, or,
  while you hold Reraise, offers Reraise with the HP it restores.
  Alter egos raise one another, not the player.
- ✅ Ability recasts.
- ✅ `/assist`, from the host's state (a monster here only fights you or
  your party).
- 🟡 Wide Scan lists nearby foes in the battle log; there is no scan
  window or tracking arrow.

## Battlefields

- ⬜ The time left: every battlefield keeps its time limit, but none shows
  a countdown, as the client's countdown bar does.
- ✅ Entry and registration (each piece of content has its own rules).

## Character and progression

- ✅ Jobs and levels, attributes, skills, merits, job points, titles.
- ✅ Status icons with their time left.
- ✅ Key items and the mission and quest journal.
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

1. No countdown in battlefields.
2. No always-shown pet gauge.
3. The engine's own wording of the battle and system messages the
   client's tables are not yet used for (buffs, Trust and pet actions).
4. Results of spells, weapon skills and abilities shown before their
   effect lands.
5. No mount music; battlefield music outside cutscenes.
6. No map images or floor maps.
7. Wide Scan's window and tracking.
8. The Mog House's delivery box, furnishing and gardening.
9. Currencies, Records of Eminence and Unity.
