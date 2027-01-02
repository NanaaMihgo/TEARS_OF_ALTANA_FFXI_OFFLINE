# Status

What the engine does today and what is known to be missing. Everything
needs the data of a FINAL FANTASY XI install you own; the engine ships no
game content. Plans: [ROADMAP.md](ROADMAP.md).

**The goal:** the whole game offline for one player, to level 99, with the
original look as the default and modern options beside it.

## At a glance

✅ works · 🟡 works, with the gaps listed · ⬜ mostly missing or not started

| Area | State | Today | Still open |
|---|---|---|---|
| [Front end](#front-end) | ✅ | Title, lobby, character creation for all eight races, character select | |
| [World](#world) | 🟡 | 235 areas with zone lines, interiors, doors, collision, weather and sky | The dungeons added last pass the build's checks but have not been played ([Areas](#areas)) |
| [Population](#population) | 🟡 | Field monsters, Notorious Monsters, drops; town residents, shops, guilds, Auction House | [Monsters](#monsters), [Items](#items) |
| [Jobs and combat](#jobs-and-combat) | 🟡 | 22 jobs to level 99, magic, weapon skills, skillchains, pets, monster TP moves | Part of the level 76-99 kit ([Jobs](#jobs), [Limit breaks](#limit-breaks)) |
| [Party](#party) | 🟡 | Companions and 43 Trust alter egos | [Trust](#trust) |
| [Story](#story) | 🟡 | The three nations to 9-2, Rise of the Zilart, Chains of Promathia, Treasures of Aht Urhgan | Seekers of Adoulin from 4-3-2, Rhapsodies from 2-26, the add-on scenarios ([Story gaps](#story-1)) |
| [Quests](#quests) | 🟡 | 526 quests carried, with fame and a quest log | A play test of every carried quest; more of the town quests |
| [Endgame](#endgame) | ⬜ | Parts only, Dynamis, Limbus, Assault and Nyzul Isle among them | The level-75 and level-99 endgame are mostly missing |
| [Crafts and fishing](#crafts-and-fishing) | 🟡 | Every craft and Fishing to skill 110 | No chests on the line or contests; the synthesis show is not play-tested ([Fishing and crafting](#fishing-and-crafting)) |
| Side systems | 🟡 | [Treasure](#treasure), [orb battlefields](#orb-battlefields), [gathering points](#gathering-points), [chocobos](#chocobos), [Fields and Grounds of Valor](#fields-and-grounds-of-valor), [conquest](#conquest-single-player-core) | Each has its own gap entry below |
| [Interface](#interface) | ✅ | Classic and Modern styles, HUD layout editor, keyboard, mouse and gamepad | A few play checks ([Interface gaps](#interface-1)) |
| [Graphics](#graphics) | ✅ | Optional shadows, bloom, dynamic lighting, natural light and more, all off by default | Not tuned across every area and weather |
| [Audio](#audio) | 🟡 | Music, interface and battle sounds | Ambience and spatial sound |
| [Saves](#saves) | ✅ | File saves that newer builds upgrade, with a backup | [Saves across a client update](#saves-across-a-client-update) |
| [Building and launching](#building-and-launching) | ✅ | One command or the launcher builds the game from your install | [Smaller first build](#smaller-first-build-in-progress) |
| [Client versions](#client-versions) | 🟡 | Any install at or above the minimum; built from two client versions | [Later client versions](#later-client-versions) |
| [Platform](#platform) | 🟡 | Linux is tested | Windows is unverified; macOS is not started |

The sections below give the detail: first what works, then the known
gaps, area by area.

## What works

### Front end

Title screen over live zone scenery, lobby, character
creation for all eight races, a character select (Classic or Modern
style) with the highlighted character drawn in its own gear, music
(the original title track on the title, lobby and character select,
read from the event music cache; the race and nation tracks in
creation), interface sounds and loading screens.

### World

235 areas from the original data with their zone lines,
interiors, doors and levers, collision, water and seas, Classic weather
(rain, snow, lightning, night lighting) and the sky. Only models the client
draws with its alpha test (foliage and field overlays) have clear parts; all
other ground and walls are solid. Home Points,
Survival Guides, outpost warps and, in Adoulin, Waypoints; their
menus' lines (and the Cavernous Maws') are the install's own, read by
number from the events cache (`FFXI_EVENTS`), and left out when that
cache lacks them or the line of that number has another shape (one
`compat` line each). The Home Point and Survival Guide lines are
counted from a line LandSandBoat quotes, so a client that numbers those
messages differently still finds them; the others are fixed numbers. The
Shadowreign [S] areas stay locked until Wings of the Goddess mission 1
at a Cavernous Maw, as in the original, and nobody walks into them from
today's areas or back.

### Population

The field areas' ??? monsters (`world_core::field_pops`,
`content/lsb/field-pops.tsv`): 83 ??? call 87 notorious monsters
(Behemoth and King Behemoth, Fafnir and Nidhogg, Adamantoise and
Aspidochelone, Tinnin, Tyger, Sarameya, Pandemonium Warden, Sacrarium's
Fomor and others). Examining one while holding what it asks for hands it
over and calls the monster beside it; without it the ??? names what it
wants. Moon, night, race and percent chances are LandSandBoat's, and a ???
rests after its monster falls. A test checks that each pop item has a
source: monsters, orb battlefields, four ??? that hide one, Sanraku's zeni
trades, crafting or shops; the Auction House sells what nothing else gives
(ENGINE, two items now).
Zeni (`world_core::znm`): Ryo in Aht Urhgan Whitegate sells a Soultrapper and
blank soul plates for gil; using a plate on the monster you fight takes a
picture, Sanraku buys up to ten a Vana'diel day, sells the pop items of the
Aht Urhgan notorious monsters for zeni and takes their trophies for the seals
that open the next tier. The gil prices, what a picture is worth, the menus
and the words are ENGINE-AUTHORED (in LandSandBoat the Soultrapper costs
Einherjar's points, which the engine does not have). Six are drawn on another
monster's look because their own file holds no rig the engine converts.
ENGINE simplifications are listed in the table's header. Levels are 75 at
most and the monsters' fight scripts are not there.
The Voidwalkers (`world_core::voidwalker`, `content/lsb/voidwalkers.tsv`):
164 monsters in 22 areas, unseen until resting with an abyssite beside
them. Assai Nybaem in Ru'Lude Gardens takes 1,000 gil for the Clear
Abyssite when spoken to (no menu); a defeat turns the abyssite into the
next one time in ten. All calls are session state: leaving the area or
restoring a save sends the monsters away. None of this has been played by
a person.

Field monsters at LandSandBoat's spawn points with their
levels, respawn times, hours, roaming, aggression by sight and sound and
linking (a monster that links joins a fight within 10 m that it can see or
hear: with its own family, and with the families LandSandBoat links it to,
`content/lsb/mob-link-groups.tsv`); the field monsters the area plans list by hand stand at their
LandSandBoat spawn points too (a fixed point, or a point the engine chose
inside the spawn's roam region), except the opponents a mission or quest
module places itself; Notorious Monsters (lottery, timed,
weather and quest-spawned);
a monster that fights you does not mirror you (ENGINE-AUTHORED,
`area_motion`, each monster with its own figures): it runs in legs that it
aims again every 0.55 to 0.9 s (or once it has run past you), stops a
little short of you and stands its ground while you move about inside its
reach; standing, it looks for you every 0.4 to 0.8 s, and only then sets
off after you or turns to you, a quarter turn at a time;
a fight goes on wherever it leads (ENGINE: until you and the monster are
50 m apart): the monster gives up when it has not sensed you for
LandSandBoat's time, walks home, and is set down there after a minute, or
at once when you are 50 m from it and its home; held up at the edge of a
cliff above you it comes down over it, a floating or flying one (bombs,
bats, birds and others) also up it, and one that has found no way at all
for half a minute goes home (all three ENGINE-AUTHORED);
melee reach depends on the monster's size, as in the original: 2.0 units
plus your body size (0.4) plus the monster's (its LandSandBoat pool's
hitbox size, `content/lsb/mob-size.tsv` and `world_core::monster_size`),
so a big monster is hit from farther away, and a pursuer stops at its
reach less 0.4. Every character
and party member counts as 0.4 (Tarutaru and Galka are not sized apart
yet), and a monster without a LandSandBoat size counts as 0.1 (a reach
of 2.5; both engine figures). Weapon skills, Shield Bash, Weapon Bash,
the alter egos' melee and the monster's own swings use the same reach;
saves written before keep loading;
drops (bag items to the bag, crafting materials the bag does not hold to
the satchel) and crystals. Town residents placed with their own models and gear,
most of them talking with the original lines; shops, guilds, the Mog
House and a single-player Auction House. Town residents and field
monsters are drawn within the Draw distance setting (50, 80 or 120
units) and fade in and out at its edge.

### Treasure

Chests and coffers are drawn by their own models, in 38 zones. After an
opening one is gone for three minutes and comes back at another of its
places. Its key, which the zone's monsters drop, opens it for certain and
gives gil or an item (or the map a few coffers hold). Keys stack to 99 and
may be stored: the original's Rare rule does not apply to them
(ENGINE-AUTHORED, `world_core::inventory::treasure_key`). A main job Thief can
use Thief's Tools, a Living Key or a Skeleton Key instead, which may fail,
set off a trap (Weakness) or, at a coffer, meet a mimic; a mimic drops the
zone's coffer key. A chest whose loot was taken not long ago is an illusion.

### Mog House

Talk to the moogle for the pages below.

- **Furniture**: a piece you hold is set up in front of you, on the floor, on
  a table or on the wall you face; it can be moved, turned by quarters and put
  away, and stands in your way. Up to 40 pieces. The build bakes the models
  (`ui/room.furniture`, `FFXI_FURNITURE`); a piece whose file holds particles
  only is a plain box. ENGINE: a piece stands anywhere instead of on the
  original's squares.
- **Flowerpots**: a Porcelain or a Brass Flowerpot takes seeds, then a
  crystal when the plant asks for one (trees twice). Look at a slow plant now
  and then, or it wilts. The results are LandSandBoat's; those the engine has
  no item for are passed over. ENGINE: a plant's "day" is one Vana'diel hour
  of play, since the world stands still while nobody plays.
- **Delivery box**: sends items and gil to the other characters of the same
  save folder, up to eight parcels at once (ENGINE; there is nobody else to
  send to). A parcel can be taken back until it is fetched. It is sent when
  the sender saves.

### Orb battlefields

Fifty-nine orb fights of Waughroon Shrine, Horlais Peak, Balga's Dais,
Ghelsba Outpost, Qu'Bia Arena, the Chamber of Oracles and the Throne Room
(the Cloudy, Sky, Star, Comet and Moon Orb fights, and the 18 of the Themis,
Clotho, Lachesis and Atropos Orbs), from LandSandBoat's data: their monsters,
the time or the wound at which more of them come, time limits and loot. Examining the arena's Burning
Circle (Ghelsba Outpost's Hut Door) while holding an orb of one of its
fights spends the orb and carries you into the arena; defeating every
monster wins and pays the loot, the time limit or falling loses. Either
way you are carried back to the entrance once nothing is still
fighting you. The orbs come from Shami in Port Jeuno, who trades them
for Beastmen's Seals through his original menu (20 for a Cloudy Orb up
to 60 for a Moon Orb) and for Kindred's Seals (30, or 99 for a Themis Orb); monsters that give experience drop the seals
(one kill in five below level 50, one in ten from level 50, where the
engine's own Kindred's Seal drop takes the other half; at most one seal
every five minutes).

Twenty fights cost a key item instead (`world_core::enm`): fourteen ENMs of
Bearclaw Pinnacle, Boneyard Gully, Monarch Linn, Mine Shaft #2716, the
Shrouded Maw and the Spires of Holla and Mea, and six of the Imperial orders
at Talacca Cove, the Jade Sepulcher and the Navukgo Execution Chamber. Venessa,
Morangeart, Ghebi Damomohe, Zebada, Jakaka, Twinkbrix and Shajaf hand the key
items out (what each asks for stands in their menu), every five Vana'diel days
and Shajaf every day (ENGINE; no Imperial Standing is asked). The arenas
the Promathia story uses are entered at the story's own gates while you
hold the key item. Not played.

### Jobs and combat

Locked on a target (the camera lock, which the host is told of), the
player keeps facing the target, moving or standing; engaged without a lock
it turns and runs freely, as in the original client, and standing in reach
it stays turned as you left it (without a lock nothing turns it to the target). Auto-attack swings only while you
face the target (within 45 degrees each way, an engine figure); facing
away it waits and the log says that you cannot see the target. A side step circles the
target at the same distance. As in the
original client, a step falls in one of four quarters against the facing
(forward, right, back, left; both diagonals ahead count as forward, those
behind as side steps). A forward step keeps the speed. A side step goes
at the original client's fixed side-step speed, 3.75 units a second
(three quarters of the default run; the engine never lets it exceed the
step it replaces) and plays the movement files' side-step clips
(`mvl0`/`mvl1`, `mvr0`/`mvr1`) at the walk/run playback rule. A back
step goes at half the running speed (an engine figure) and plays the
back-step clips (`mvb0`/`mvb1`). The clips are cached in the avatar
armory; an avatar cache baked before the back step plays the walk
backwards, and one baked before the side steps keeps the walk or run for
them, until the avatar step is baked again. The original client also
plays a forward step for two ticks when a step turns straight from one
side to the other; the engine does not. Checked by tests and an
off-screen render; not yet looked at in a window.

Engaging (C) draws the weapon and holds a field monster up to 30 m away
(an engine rule, `world_core::authority` `engage_actions`; battlefield and
trial opponents and the Puppetmaster quest's source monster are still
engaged within 10 m and fight at once); one that
does not aggro is left alone until you act on it: its fight begins when
you walk into melee reach (your swing first) or something of yours reaches
it. A spell, song or shot reaches it when it lands, resisted or not; while
it is under way the monster does not know, and an interrupted one leaves it
at peace (a save made during the cast forgets this, and the monster fights).
Alter egos wait for your fight to begin. One that an object, a fence or a wall
up to 6 yalms thick holds up walks through it, and one that gets nowhere for
three seconds is placed beside you (ENGINE). They are out only while you play:
a character that continues a save comes back alone. Monsters notice only the player, never an alter ego or a companion (ENGINE);
one that notices you attacks as before. A fight
still begins only within 50 m of the monster (battlefield opponents keep
their home range), and a held target is not saved. A weapon skill
needs no engagement and does not wait for the next swing. A monster left
alive regains its HP slowly (ENGINE-AUTHORED pace) instead of all at once.

An area spell, weapon skill or pet's move strikes every enemy within its
radius that could be attacked, fighting or not, however many they are, and
those it strikes join the fight (`world_core::authority` `area_targets`):
the -ga, -ja and -ra spells, Banishga, Diaga, Sleepga and Poisonga, Horde
Lullaby, the Blue Magic of `content/lsb/blue-areas.tsv` (round the target, or
a cone in front of the caster), the area weapon skills (Cyclone, Shockwave,
Earth Crusher and the like, round their target), alter egos' area moves and
pets' area moves. Left out are people, hidden and scripted bodies, monsters on
their way home and, in a battlefield, whoever is not part of it. ENGINE: the
others take what an area weapon skill did to its target, where the original
resolves each by itself; a Blue Magic cone points at the target, where the
original's points the way the caster faces; and a blue spell that lowers a
foe's defence or the like marks its target alone.

While Invisible, Hide or Camouflage is up the player's own body, gear and
weapon are drawn see-through (39 parts in 128, the client's own value), a
companion's not at all, and their feet make no sound. What ends them, and
Sneak and Deodorize, follows LandSandBoat's rules
(`world_core::authority` `concealment_actions` has the table), each with the
install's wear-off line: beginning a spell, using an item or an ability ends
the three that hide the body, not Sneak; attacking, and a spell or ability
that reaches an enemy, ends all; so does an enemy's blow, shot, spell or move
that does damage or whose ailment takes hold, whether Sneak came from the
spell, Silent Oil or Spectral Jig. ENGINE: a swing that misses ends nothing
(LandSandBoat ends them for a miss too), and talking to somebody, trading or
opening something ends Invisible. Poison and the like end nothing. Tonko and
Monomi hide the ninja the same way (ENGINE: for the five minutes of Invisible
and Sneak; LandSandBoat gives seven, and ten for Tonko: Ni). A
companion loses its own by the same rules, without a line in the log.

Monsters and the player walk through each other, as in the original;
people and things that can be spoken to or examined still stop the player,
and monsters still keep clear of each other.

Maximum HP and MP follow the race: the engine's own job figures times the
original's ratio of that race to a Hume (`world_core::race_resources`,
`content/lsb/race-resources.tsv`), so Galka have the most HP and Tarutaru
the most MP. The totals themselves are the engine's, not the original's
(every job starts at 100 HP), and alter egos have no race difference.

22 jobs (Geomancer and Rune Fencer included) to
level 99 through the limit-break quests, merits and job points. Melee,
ranged attacks, magic, weapon skills with skillchains and magic bursts,
job abilities, one-hour abilities, Corsair rolls, songs, pets, luopans
and runes, with their effects and sounds. A job ability is used on the
run and during the user's own swing (ENGINE: a swing that has not landed
starts again after it); a spell or weapon skill needs the user to stand. Monster TP moves for every
family LandSandBoat gives a skill list (thirteen families with their own
animations and effects, the rest from its data) and monster spells;
criticals, parries, blocks, added effects, spikes and counters. A
monster may rise again where it fell (a reraise rule,
`world_core::monster_reraise`: how many times, the chance a fall has,
the HP share and the wait; content data names who uses it: Central
Temenos's Basement's Aerns, the field Aerns of the Sea's three areas,
`world_core::field_reraise`, and the Garden's called Ix'aern,
`world_core::sea`). A monster's pet answers its master's fall
(`world_core::monster_pets`): a summoner's pet falls with it, and the
others fight on and leave once out of their fight. Masters outside
Limbus call their pets in their fight by a call rule (Ark Angel MR and
GK, Jailer of Justice, Ve'Lugannon Palace's Detectors, and 728 field
beastmasters, summoners and dragoons: Goblins, Gigas, Yagudo,
Tonberries, Demons, the Kindred, the Dynamis Vanguard, the Sea's
Aerns and others).
A spell's cast motion follows its magic type, which is LandSandBoat's
spell group (`world_core::spell_groups`): white, black, summoning,
ninjutsu and blue magic play their own start and release clips. Songs
and geomancy play the body routine the caster's ranged item selects, as
the original client does: a song sings with no instrument (or with a
ranged item of another kind) and has a pose for each of the two
instrument classes; geomancy has one for the handbell and one without
it. A cast motion cache baked before songs and geomancy keeps the generic
cast for them until it is baked again. The effect of a cast is the
original's own: the casting routine of its kind of magic (the circle, the
light and the sound while it is cast; geomancy has none yet) and, as it
completes, the effect file the spell names (`world_core::spell_groups`,
from LandSandBoat's spell table), for the spells of the spell book, songs,
ninjutsu, Blue Magic, dark magic, helices, geomancy and summoning. Both
need the builder's `effects:ui/actions.effects` step; Fire, Fire II, Firaga,
Thunder II, Blizzard II, Bio II and Sleepga were looked at in the game, the
others are checked by tests and by the bake. The heat haze of the fire
spells is drawn for Fire only. The damage a spell goes on doing (Dia, Bio,
poison) and what Dread Spikes or a samba gives back show their numbers
without the spell's effect. The song without an instrument was
looked at in a window; the others are checked by tests.
A Trust is called with the summoning cast clips, which the original's
Trust cast routines play (`docs/research/cast-families.md`), and with
those routines' own effects from `ui/show.effects`: the motes and the
sound while the call is cast, and the rings, the burst of light and the
sound as it completes. The effects were looked at in an off-screen
capture through the game's own presenter, with their sounds submitted,
and seen in a run of the game (the cast bar, the casting pose with the
motes, the rings and the burst), first with the cast started by a test
hook and then as a real call from the Trust menu of a spell learned
with `/debug trust`, the alter ego arriving at its end. Its sound was measured at the game's audio
output during the cast and the finish, not listened to. A call cut short ends the start's
effects at once, as every interrupted cast's effects end in the engine
(the routine's own stop lets its particles die out). The scheduler commands the engine's sources never mention are
listed in `docs/research/scheduler-commands.md`.

The Mog House moogle plays four of its own routines, read from its model
at bake time (`mog/moogle.motions`), where the install's Mog House menu
lines carry them (a message control code plays a routine on the moogle):
its dance (`job0`) with a change of main or support job, and its
explaining (`exp0`, a loop) while the Mog Safe or the storage is open.
Each plays the sound its event script pairs with it (ENGINE: the menu
line's code starts the routine only, and whether the client plays that
sound there is not established), and the explaining ends as the window
closes (ENGINE). The menu's lines themselves are not shown. It shows its joy (`hap0`) when
furniture is set up or a plant harvested, and its news (`new0`) when you talk
to it while a parcel waits (ENGINE: which moment plays them). `tlk0` and
`gak0` are baked but not played.
A build made before the file was baked keeps the moogle idle and
silent. Not seen or heard in play yet.

### Party

Party companions, Trust alter egos (unlocked through the
original Trust quests and ciphers) and your other characters as
companions, which you can equip from the Party window. Three alter egos
at once; four with Rhapsody in White and five with Rhapsody in Umber
(Rhapsodies of Vana'diel's key items; ENGINE: LandSandBoat gives the fifth
with Rhapsody in Crimson).
Ciphers come from San d'Oria 2-3 (Halver, Semih Lafihna), Rhapsodies of
Vana'diel (Lion II at 1-11, Zeid II at 1-17, Tenzen II at 2-2, Prishe II
at 2-3, Nashmeira II at 2-7, Lilisette II at 2-16), Abquhbah in
Whitegate (after Immortal Sentries, with the Rhapsodies at Ever Forward)
the conquest guards (Rahal, Kukki-Chebukki and Makki-Chebukki, 1000
conquest points each), the first Records of Eminence objectives
(Valaineral, Mihli Aliapoh, Tenzen, Adelheid, Joachim, each for calling the
one before) and the Sparks shops (Ferreous Coffin, Cid, Gilgamesh, Qultada,
King of Hearts, 500 sparks each, and at the same price Shantotto II,
which the original gave only in a login campaign: ENGINE); trading one to Gondebaud, Clarion Star or Wetata,
or talking to one of them with the cipher in the bag (ENGINE), teaches its alter
ego to a holder of a Trust permit; without the permit the cipher stays. Shantotto teaches hers after Curses, Foiled... a
Golem!? once Kupipi, Nanaa Mihgo, Ajido-Marujido, Excenmille, Curilla,
Trion, Ayame, Naji and Volker are learned; Rigobertine teaches Ingrid
after Seekers of Adoulin's The Merciless One.

### Story

About 700 cutscenes play to their end on the original event
scripts. The nation missions of San d'Oria, Bastok and Windurst from 1-1
to 9-2, Rise of the Zilart, Chains of Promathia, Treasures of Aht
Urhgan, Wings of the Goddess to mission 54, Seekers of Adoulin to
4-3-1, Rhapsodies of Vana'diel to 2-25, Coalition Assignments,
Abyssea's first nine areas, the limit
breaks, the Crystal War quests, A Crystalline Prophecy's first
nine missions, A Moogle Kupo d'Etat and A Shantotto
Ascension's first five. Battlefields and
instances are in.
See [CAMPAIGN.md](CAMPAIGN.md).

An event's cast is drawn from the first of: the look its own script sets,
the area's own binding, the engine's NPC look tables,
`content/lsb/cast-looks.tsv`, and its model among the built rigs
(`asset_cache::cast_models`). A member with none of these is not drawn; no
one is drawn as a stand-in Hume. `event_cast_audit` lists the members left
without a body (some 25 models have no body the readers can build). The
eight elementals are drawn by the effects of their model files that start by
themselves and never stop, from the builder's `effects:ui/effect.models`
step (an older build's cache shows little more than their glow); Fire's and
Dark's miss one effect each (`dis0`), and an elemental in a cutscene or a
summoned spirit is not drawn this way. Checked in pictures
(`capture_site_models`), not in a window.
A staged cutscene hides whom the original client hides: while its
presentation mode asks for it, every actor that does not join the event
is not drawn, NPCs, monsters, pets, Trusts and the party seats among
them, and an actor the event only names is hidden too. An alter ego
counts as another player's character (ENGINE). Ordinary talk hides no
one, and everyone shows again when the event ends. The town goes on moving
during a talk. Someone who only answers in the talk window turns to the
player and plays the talk gesture the zone scripts use for that body
(`viewer/src/resident_talk.rs`; ENGINE: once a page, for as long as the
mouth moves; also where the talk is an owned event of the player and one
speaker that names no gesture, where the original shows none); a model no script gives a gesture only turns. The townspeople a
scene names take part from where they stand, drawn from its first frame,
as in the original client (checked in off-screen captures of two San
d'Oria scenes); an actor the area does not have waits for the script to
show it. Not yet checked in a window.

### Crafts and fishing

Synthesis in every craft to skill 110, with
desynthesis and key-item recipes. The skill-up curve is the engine's own
(ENGINE, `crafting::rise`): nothing from a recipe at or under your level, then
from 65% for up to 0.2 at one level under it to 100% for up to 0.5 at eight.
"Synthesize all" repeats a recipe until the materials run out (ENGINE). The
guild masters of the eight craft guilds and the fishermen's (ten people) give
the rank tests with their own scenes. ENGINE: everyone counts as a guild
member, and the Expert test only takes its item: the original's Expert
mini-quest (a key item for guild points, a signed item) is left out. The
scenes were run by the event tool, not seen in a window. A build made before
this change plays them without the item's name until its events are baked
again; the log line names the item either way. Synergy takes several players, so its
engineers and furnaces are not placed, and 611 of its recipes are ordinary
ones (`content/lsb/craft-synergy.tsv`: BG-Wiki's ingredients and results;
ENGINE-AUTHORED crystal, craft and level). Recipes that only add a random
augment are left out. As with the other recipes, most of the gear made
cannot be worn yet. There is also fishing with rods, bait, the bite and
fight window, monsters on the line, fishing attire, an optional daily
limit and the rods' own sounds, Fishing to 110. The foods you cook are
eaten for their attribute, HP, MP, attack, defense, accuracy and evasion
bonuses, and potions, ethers, the Remedy and the Panacea are used, from
the item list or the crafting satchel. What the bag has no kind for is kept
in that satchel and listed with the bag's items. A scroll learned shows the
original's item motion and the scroll's light (from `ui/body.shows` and
`ui/show.effects`); food and medicines show the motion alone.

### Gathering points

Harvesting, excavation, logging and mining points
in 34 zones (LandSandBoat's points and drop tables, only the items the
engine has). Examine a point holding its tool (a Pickaxe, sold in town
shops; a Hatchet, sold by the crafting supplies; a Sickle, made by
synthesis): half the uses find an item, and a
point moves to another spot after four finds and comes back two minutes
later. ENGINE: the tool never breaks (a third of the uses break it in
LandSandBoat). Without the tool, a point only says which one it wants.

### Temporary items

A separate bag (`world_core::temporary_items`) of
items that belong to one piece of content: Nyzul Isle's Vending Box and
Armoury Crates, Orichalcum Survey's pickaxe and ore and the blue Treasure
Caskets fill it. It holds
one of each, is never saved, stays behind when the character leaves the
area and empties as the content ends or a game is loaded. The Dusty
Potion (300 HP), Dusty Ether (150 MP) and Dusty Elixir (a quarter of
both), the caskets' potions, ethers, wings and remedies are used with
`/temp NAME` (`/temp` lists the bag; the Items
window names what is held); the drinks' other effects (attributes,
attack, Regen, Refresh, Reraise, the boosts) and the fireflies' way out are not carried yet, so those items
are held but refused.

### Chocobos

The stable renters of San d'Oria, Bastok, Windurst, the
three Jeuno cities and Kazham rent a chocobo (LandSandBoat's stables)
with their own rental menu, to a character holding the Chocobo License
(from Chocobo's Wounds) at level 15 in the starting cities and 20
elsewhere. The price is LandSandBoat's (the level, more in Jeuno, 5 %
more per recent sale); the ride lasts 15 minutes, 30 from level 20, and
starts in the field beside the city. A rider runs 1.6 times as fast (the
Settings movement speed applies on top), monsters ignore a rider, and a
rider cannot talk, fight, cast or use items; an attack, `/dismount`,
defeat, the end of the time or an area that does not allow mounts ends
the ride.

### Fields and Grounds of Valor

The Field Manuals of 26 outdoor zones
and the Grounds Tomes of 16 dungeons (118 books, 212 pages), from
LandSandBoat's data. Examining a book lists its pages; choosing one takes
up its training regime (one at a time; another page replaces it, and the
book can cancel it). Defeating the listed monsters of that zone, when
they give experience, counts toward it; the last defeat pays the page's
gil and as much experience (none when the main job is more than fifteen
levels below the page). The finished regime then begins again by itself
(ENGINE: on from the start); the book's "Repeat the regime when finished"
turns that off.

The undead notice a hurt character: from 8 yalms with 51 to 75 % of the HP
left, 18 with 26 to 50 % and 20 with 25 % or less. The HP number turns
yellow (75 % and less), orange and red at the same steps.

### Conquest (single-player core)

A gate or embassy guard of your
nation plays its original conquest event and casts Signet, for (rank +
4) hours, with the original's casting motion and effect (they need
`ui/cast.motions` and `events/actors.effects`); an outpost's Conquest
Overseer does the same. Signet counts down in play and is kept with the save. Under
Signet, a defeat that gives experience in a conquest region (Ronfaure to
Jeuno) earns conquest points, LandSandBoat's rule: 10 % of the
experience where your nation controls the region, 15 % elsewhere. Who
controls a region is fixed: LandSandBoat's starting owners (San d'Oria
holds Ronfaure, Zulkheim and Norvallen; Bastok Gustaberg and Derfland;
Windurst Sarutabaruta, Kolshushu, Aragoneu and Qufim; the beastmen the
rest), never changed by a tally. Your nation's guards and outpost
Conquest Overseers sell LandSandBoat's conquest stock for points (179 of
its 183 rows), in the guard's own event and in the engine's menu; each row of
the event's list shows its item's icon, and the selected one its description
(the install's, from the item cache). The four alter ego ciphers are always
for sale (ENGINE: the original sells them while an Alter Ego Extravaganza
runs). The Chariot, Empress and Emperor Bands
are sold or recharged once in a Vana'diel week (ENGINE: the time between two
conquest tallies, which the engine has not), none beside another; trade a band to
a guard to recharge it for points. The Return and Homing Rings go to the
region's outpost once you have registered it, the Warp Ring home. Jeuno's four
overseers (Morlepiche, Emitt, Alrauverat and Kochahy-Muwachahy) serve a
character of any nation. The nations' armour and weapons go
into the bag as kept gear and are worn with LandSandBoat's level, jobs,
defence, attributes, accuracy, attack, evasion and weapon numbers; a piece
the build has no model for shows the body's own. Its
other modifiers work, the Royal Spearman's Horn's March effect aside. A
piece an older build put into the crafting satchel stays there, as it
was (it still cannot be worn; the guards' new ones can). The outpost
teleporters also warp to a registered outpost for a tenth of its gil
fee in points.

### Interface

A Classic interface drawn from the client's own window
art, and a Modern one (translucent windows, a hotbar); both movable
with a HUD layout editor. Modern has two more hotbar rows on Ctrl+1-0 and Alt+1-0 (a setting hides
them). Both have a hotbar of four sets of ten slots,
kept in one file per character so the slots carry over between the two;
Classic's (engine-authored, on the client's window theme, its list arrows
and item icons) stands just above the chat log, shows all the time (a
setting shows it only while Ctrl or Alt is held, or turns it off; its
number keys work while it is hidden), shows each slot's key, name, count and recast in whole seconds, and
switches sets with Shift+Up/Down or its arrows, since Ctrl+1..0 are the
macros there. Each job has its own bar, a padlock locks the slots, and a
right click fills or clears one. The gauge of the enemy you fight stands by
the party in both, and Modern's target bar keeps it whatever you target. The gamepad's hotbar chord is Modern only. Each has a round field map of the ground
around the player (authored from the area's collision, not the
client's map images), and a large one of the whole area. Both carry the
original maps' squares (`world_core::map_grid`, `content/map-grids.tsv`:
where the client places each map; 97 of 108 people of seven zones stand in
the square BG-Wiki gives, most of the others one beside it). A zone of several
maps (90 areas; Korroloka Tunnel has five) shows one at a time:
the round map only the floors of the map you are on, with its number before
the square ("Map 5 K-8"), and the large one that map first, with arrows (or
the wheel) to the others. A place the original has no map of (parts of
Pso'Xja, the Colosseum and others) shows the ground without squares. Which map a place is on is read from the number
each collision piece of the area's file carries, made into boxes once
(`content/map-sections.tsv`, the `map_sections` example), so a build made
before needs no new bake. The large one opens with
M, `/map`, (ENGINE-AUTHORED; Shift+F2 or a click on the round one), in its own trim, with the party's members marked
in light blue (an engine colour). Beside it a Wide Scan list (`/widescan`,
`world_core::wide_scan`) names who is around with LandSandBoat's ranges and
marks one of them on the maps; unlike the original it lists other floors
too, and it needs the mouse to pick a name. The window shown while knocked out
offers Reraise, and the HP share it restores, while the player holds
Reraise (the same button would otherwise return home). In both, the player's status
icons, each with its time left, sit in rows at the top of the
screen: Classic on the client's `buff` window, nine to a row, centred
(an engine place; the record's own is the top-left corner); Modern at
the top left,
sixteen to a row (fewer, under the target window, when the HUD scale
leaves less room), at most 32. While a battlefield's time limit runs
(and in Limbus, Assault, Nyzul Isle and Dynamis, an engine addition) a
countdown shows the time left: Classic on the client's countdown window
with its hourglass (HUD cache version 8; an older cache gets an engine
window of the same size), under the cast bar (an engine place; the
record's own is the cast bar's), red and pulsing in the last minute;
Modern under its round map. Both move with Ctrl+L ("Battlefield time").
Two text fonts: the client's own font
rebuilt sharp at any size, or a bundled outline font. Keyboard, mouse
and gamepad. In Classic, the field, command menus, magic and ability
lists, items, equipment, shops and home storage are drawn on the
client's own window records (place, size, frame, rows, cursor); the shop
shows its wares, gil, quantity and Buy/Sell on the retail `shop`,
`money`, `itemctrl` and `shopmain` windows (the engine keeps the three
open together, side by side, where retail shows one at a time), and
storage lists on `bank` with the count on `itemctrl` and
Deposit/Withdraw on the `mogpost` frame (engine labels: retail has no
such window); the Auction House lists on its own `auclist` window, with
Bid and Sell on `auc1` (Sales Status greyed: the engine keeps none), a
bid or sale confirmed on `aucyn`, and the engine's category with the
client's arrows in the listing's title strip; equipment help pages
through the item-info windows, and the journal is shown on the client's
quest page (`quset`). Skills, Career (character and magic), Party and
the ability pages (job abilities, weapon skills, party abilities,
skillchains, Maat trials), the weapons inventory and Settings in play
use the client's character screen: its status window on the left (the
engine's values beside the client's HP/MP/TP and attribute labels), the
page in its content window, the engine's commands on its command window
and the help line (engine-authored contents). The windows retail has no
counterpart for (Settings before play, area loading, fishing and the
rest) keep the engine's layouts but draw with the client's parts: its
glyphs, its hand (also in place of the engine's selected-row band), its
page arrows, its window theme, choices as plain rows without boxes, and
a one-line text too wide for its box narrowed to fit. NPC talk is shown
on the client's event message window ("Name : text", the engine's offers
as choice rows at its foot), and the return-to-title and Holla retreat
questions on its Yes/No window (`comyn`). Config, the game menu, warp
lists, passages and travel are on the client's event choice window
(`evitem`; exit without saving asks on `comyn`), emotes on its emote
list, and the magic, ability and emote lists show the chosen action's
details in the item-info window (clicking the chosen row again uses it).
Settings > Interface > Classic windows = Engine keeps the engine's own
layouts for every one of these windows instead (saved in
`interface.toml`); verification routes always use them).

Event dialogue expands the owned text's control codes as the client's
text parser does: colour switches and the element and auto-translate
gaiji, player, speaker, item, key-item, title and area names, numbers and
picks, singular/plural pairs (plural unless the number is exactly 1), the
capital a name takes at the start of a sentence, counted items ("a bronze
sword" / "3 bronze swords", plural names from the events cache), times as
`h:mm:ss`, and the client's accented Latin letters. Still left out (the
engine has no values for them): weather names, the event's string slots
(names a server sends as text), Trust and monster-family names, the Mog
Locker's dates and times, and the speaker's compass direction.

With Settings > Interface > battle log wording = Original (the default)
and the game's `ui/battle.messages` cache, the battle log writes its lines
from the client's battle message table, by the number a server would send
(LandSandBoat's message ids as the reference for which number means
what): hits, misses, criticals, parries, blocks, spells and their
resists, abilities, weapon skills, skillchains, defeats, experience and
levels, and also skill-ups (with the client's skill names, and the new
level when one is reached), Chakra, paralysis, afflictions taking hold
and their removal by a spell, an ability or a remedy item ("uses an
Antidote."), shadows absorbing a hit, a heal on a party member, counters,
added afflictions, a Steal that took something, limit, merit, capacity
and job points, an enhancing spell's "gains the effect of" line, a job
ability's effect cancelled ("wears off"), a weapon skill's poison, a
satchel item used and what it restored, and an alter ego's hits, hits
taken, spells, heals, abilities, weapon skills, paralysis, Third Eye,
Retaliation and Stoneskin. An alter ego called, defeated or released
says its own line from the client's Trust message table ("(Name) ..."),
as the client shows it. A pet's melee hits and misses take the same
lines as a player's, with the pet by name (a charmed pet's own name,
else its kind: "Wyvern", "Carbuncle"; a pet the log never saw is "the
pet"). An enemy's drop takes the system message
table's "You find ... on ..." and "... obtains ..." rows (a full bag
takes its "could not obtain" row, followed by the engine's how-to). An
encounter's start and stop write no line, as the client writes none.
Refusals the client words itself take its message too: "You must wait
longer to perform that action.", not enough TP or MP, silence, an action
on a target it cannot take, a target too far away or out of range, a
full bag, and the Trust call refusals; system lines come from the
client's system message table (a thrown-away item, a second rare item,
the alter-ego limits). Item names in these lines are the engine's. The
status names, drops, item lines and alter egos' lines need a
`ui/battle.messages` cache baked with this version (rebuild step
`frontend:ui/battle.messages`); an older cache keeps the engine's text
for them. Still in the engine's wording: the engine's own companions
joining or leaving the party (the client has no line for that), a
character companion called or released (no Trust line of its own), pet
actions other than melee (blood pacts, ready moves, breaths, orders), a
medicine that only removed effects, the battle log's mission, quest
and most content lines, and the engine's own gates ("Learn the
scroll first"). A few alter-ego lines hold a symbol (a note or a star)
the log shows as "?".

Nyzul Isle Investigation and the battlefields take their lines from the
area's own dialogue (the zone message the original server names, read
from the game's `events/events.cache`; LandSandBoat's `IDs.lua` numbers in
`content/lsb/activity-lines.tsv`, found again near their number on a
client that numbers the area's messages differently): in Nyzul Isle the
start and time limit, the floor welcome, the objective, the archaic gear
rules and penalties, the floor cleared, the time left, the fall and
failure, tokens, the disc's record, the lamps and the key items; in a
battlefield the entry line with its name and the time limit, the time-up
line and the all-fallen line. The orb fights, the Rise of the Zilart,
Chains of Promathia and Aht Urhgan battlefields that are battlefields in
the original, and Purple, The New Black take them. A battlefield's win,
the stand-in and field fights (Sealed Shrine, Carpenters' Landing,
Misareaux Coast, Al'Taieu and others), Ark Angels' entry (one engine
battlefield for five), The Celestial Nexus's time-up, Nyzul Isle's pathos
and Vigil lines, Assault, Dynamis, Limbus and the other content keep the
engine's wording. A line keeps the engine's wording too when the install
does not give it, and Engine wording always does. The areas the lines
need were added to the events cache (rebuild step
`events:events/events.cache`); an older cache keeps the engine's lines
for Horlais Peak, the Spires, Monarch Linn, Empyreal Paradox and the other
newly listed areas.
`cargo test -p viewer message_census -- --nocapture` drives
fights headless and prints what still falls back.

### Graphics

Optional rim light, anti-aliasing, shadows, ambient
occlusion, bloom and dynamic lighting (the zones' own lamps, effect
lights, sun and moon shadows, and the ENGINE natural light, atmospherics,
surface materials and water), all off by default. Natural light colours the
sunlit share of each pixel by the sun's height (from the engine sky
model) and the shade by the sky; atmospherics add height haze, a glow
toward the sun or moon and shadow-map light shafts; surface materials
read each texture's brightness as relief and gloss (no material data is
decoded: it is a heuristic). The occlusion, shadows and natural light
read each surface's own shading normal from an extra pass over the lit
opaque geometry; they used to rebuild it from the depth buffer, which
showed every triangle as a facet and far-off ground as grain. A shadowed
pixel is darkened once (the shadow takes the sun's share, the natural
light then colours what is left); it used to be darkened again by the
natural light, which left forest floors nearly black. Shadow edges and
light shafts no longer carry a per-pixel dither. ENGINE-AUTHORED water:
the zones' alpha-blended water layers ripple (a sum of travelling waves),
reflect the sky more the flatter the view and glint in the sun, moon and
lamps; the reflection is the zone's sky and haze colours, not the scene
(no trees or banks in it), and the owned client draws none of this. These
have been checked on offscreen captures of one forest area under the
engine's plain day light (`viewer --capture-lighting`), not in a window,
not under a zone's own weather light, and not tuned across every area
and weather. Every actor is drawn
between the host's 60 Hz ticks, so motion is smooth at any frame rate.
A monster's melee swing plays its attack clip at the clip's own rate
(about 1.2 s for a rarab); the host resolves the hit a quarter of a
second into the swing, and its result is shown when the swing's own
routine reaches its contact (see below).

Melee results are shown when the blow lands, as the original client
applies a result only when the attack's routine reaches its result step
(`dada`), not when the action arrives. The host resolves a hit at its own
impact tick, earlier than the bodies' contacts, so the viewer holds each
melee result until then: the player's one-hand swing until its swing
routine's contact, each fist of a hand-to-hand round until that fist
lands, a monster's swing until its first swing routine's contact. The
battle log line, the damage number, the target window's and party list's
HP, the player's own HP and hit reaction, the hit spark and the flinch
all wait together, in Classic and Modern; results stay in the feed's
order (a defeat line and the monster's death clip wait for the killing
blow), no result waits more than a second (ENGINE-AUTHORED cap), and a
zone change, a knockout or a target that is no longer there shows
everything at once. Presentation only: the host's rules and timing do
not change. Spells, weapon skills, abilities, ranged attacks and kicks
are still shown at the host's tick. Every retail weapon skill's own effect
file plays through: body clips, particles, sounds and the weapon's
glowing trail (`asset_cache::action_effects::trail`). Steps that only
move, tint or hide an actor (scheduler ops 15-18, 22, 23, 28, 2A, 40-47,
55 and 88) are passed over, so an effect the client leaves on a fixed
spot follows its actor here, and the screen heat shimmer (particle init
32) of about 70 skills is not drawn. Seen on a Hume body off screen; the
other races are checked by `weapon_skill_audit`. An alter
ego's weapon skill is the player's of its race (LandSandBoat sends a move
numbered below 256 as a weapon skill), with that race's body clip, and its
Provoke and job abilities show their effects; a character companion's own
weapon skill still shows none. Bard, Blue Mage, Corsair, Puppetmaster,
Scholar and merit abilities and pet orders show theirs, and the dances and
the Rune Fencer's wards and effusions play the user's own per-race banks,
a Step, a Flourish or an effusion the one of the weapon in hand; these need
the builder's `effects:ui/actions-expansion.effects` and
`effects:ui/action.motions` steps, and their weapon trails show on a Hume
male only (one set of effects serves every race), and an
effusion's burst of the rune's element is not drawn. None of this was looked
at in a window. Checked by tests (a host fight, both
fists of a round, order, the cap, the flushes); not yet seen in a
window. A monster changing motion (a swing ending in its
idle, a stop, a start) cross-fades between the two clips over a quarter
of a second (ENGINE) rather than cutting; its death clip is not faded,
and a body just drawn for the first time, or a paused game, cuts.
A Trust alter ego's own body still cuts between its clips, but for its
casts and TP moves: it plays its model's own casting motion for the kind
of spell (a model without one its race's), held at the clip's own rate to
the end of the cast, then the release (`docs/research/cast-families.md`).
An alter ego dressed as a character draws its weapon with its body's
own draw routine when the player engages and stows it when the player
disengages or it falls, as the player's body does, and its real weapon
models are drawn in its hands (ENGINE-AUTHORED: the host keeps no
engagement per companion, so they engage with the player). A field
monster that comes back from its respawn wait fades in over the timing
of its body's own appearing routine (`pop0`: clear, then whole over 86
ticks), in eighths like the draw-distance fade; every body is shown
with that one timing (a few monster files appear through their own
effects instead, which are not played). A defeated field monster plays
its death clip and then loops its corpse clip (`cor0`, as the client's
`dead` routine does) until it despawns five seconds after its fall
(ENGINE-AUTHORED), then fades out over the 90 ticks of the client's
despawn fade (`kesu`, which a server starts by name; LandSandBoat sends
it as a monster despawns) instead of vanishing. The corpse loop needs a
creature cache baked by this version (cache version 2, rebuilt by the
build steps `world:rigs` and `events:events/creatures/`); an older cache
still holds the death clip's last frame. Checked by unit and owned
tests, not in a window.
NPC bodies on screen within 20 yalms are posed every frame; farther
ones at most 30 times a second, beyond 45 yalms 15 times, and ones off
screen twice a second, their clips keeping their timing
(`viewer::pose_rate`), which cuts the CPU time of a busy frame.
The sounds and meshes of the effect caches are checked when the game
starts and read from their files when first used (`asset_cache::held`).
Effect particles (spells, abilities, emotes, area effects and weather)
run the client's particle programs. The bake admits every particle op
in the install's generators except one (an actor anchor point the engine
does not model: 4 generators of the reference install's 326,725), and
the ops the client skips are skipped; the behaviour was read from the
client as a reference, not copied. Admitted is not always played:
`audit_particle_ops` prints the parity of each op (compared with the
client's handler, not yet compared, played in part, or not played) with
how many generators hold it. Not played: the distortion strength (no
distortion is drawn), a field of two flag-21 particle classes, the
flare's own parameters and the path release on death. Played in part:
the closed-form quad clusters of single-file generators (drawn for
sprites on every path, not for null or line particles or clusters with
a point list), the high byte of the blend word, the box cull's
occlusion query and the occlusion query of update 0x53 (weather only).
About an eighth of the op commands in the reference install run ops
that work but have not yet been compared with the client's handler. With it, particle point lights light
their surroundings (with Dynamic lighting on), particle meshes draw their
reflection layer, sound particles follow their day volume, distance
modes and placement along a line, and actions, emotes, cutscene and area
effects get the camera, the day and the screen flash the weather already
had. Some generators are still left out on a given path (the bake reports
each): flares outside the weather, one camera-frame branch of update
0x2E, area effects that follow an actor, and a weather opacity op on
area effects. `audit_particle_ops` counts them on an install. ENGINE
differences are marked in the code: among them, particle lights light
whatever is near rather than only the zone surfaces that name them, an
out-of-range particle sound keeps playing silently instead of restarting,
and the reflection map is sampled at full size under a neutral scene
light. Checked by tests, by bakes of the reference install and by
off-screen renderer tests of the new light, reflection and flash stages;
not yet looked at in a window. The Classic field's log window
keeps its painted theme and frame between redraws, so a moving gauge
(targeting, a hit) repaints the interface in about 2 ms instead of
about 17 ms at 1920x1080. The Modern interface keeps each element (and
each hotbar slot, the round map's ground and every drawn text) as drawn
and draws again only what changed; the round map's marks and arrow move
in steps of about a pixel and a recast pie in 256ths of a turn, so
sub-pixel motion draws nothing. On its benchmark (a synthetic font, no
game data: `cargo test -p ui --release modern_frame_cost -- --ignored
--nocapture`) a walking frame takes about 1.5 ms at 1920x1080 and 6 ms
at 3840x2160, where every frame took 20 to 30 ms and 75 to 115 ms
before. `FFXI_FRAME_PROFILE=<file>` records each frame's CPU time by
phase for measuring; while it is set the game keeps drawing behind other
windows, and `FFXI_CAMERA_SPIN=<radians per second>` turns the play
camera steadily so a profile covers every direction. The blended
triangles of the landscape (tens of thousands in an open field) are put
in draw order by one integer key each instead of the general comparison:
the same order, at a third to a half of the main thread's landscape
cost (on a desktop CPU at 2560x1440, about 1.1 ms a frame became about
0.4 ms in the Gustaberg fields). The `viewer` example `world_frame_cost`
measures an area's landscape frame headless (see
[TOOLS.md](TOOLS.md)). Each frame waits for the world's answer, so a
slow world step also slows the picture. The route graph of a monster, Trust
or pet walks an edge only when a search comes to it, a search for a way round
an obstacle goes on over several ticks (all monsters together, and all
companions together, search 12 cells a tick), and the viewer's search for a
way along a wall stops after 2 ms. The examples `route_cost` and
`walk_cost` measure these on an area's map.

### Tuning

Experience, drop, gil and skill-up rates, enemy damage and
health, movement speed, respawn time, monster aggression and the craft
skill limit in Settings > Gameplay. At a raised movement speed (the
setting, a mount, Flee, Chocobo Jig or Bolter's Roll) the camera
follows at the same distance as at the original's speed, and the slide
along walls looks ahead by the player's own speed.

### Camera

The follow camera uses the original client's rules: its trail and
minimum distances, look-at lag, turn and height speeds, auto-recentre,
Home recentre, zoom range, floor and ceiling clearance and wall rule. A
camera lock frames the player and the target the original's way (the
look-at point between them, a cone the view may drift in, a distance
band set by the separation and the zoom). First person looks around
with the camera keys and springs back. Where the engine differs on
purpose: an eye a wall pushed in eases back out to the player's
distance, turning the camera releases a lock, the view's tilt is held to
a range, and both zoom keys together (the original's zoom reset) is not
bound (the wheel zooms). The lock framing takes the target's aim height
as the player's. Checked by tests, including a headless probe of a
tight room; not yet looked at in a window.

### Saves

File saves in one folder; each newer build upgrades older
saves, keeping a backup. When a build adds monsters to an area, the
records saved in that area are grown at start-up, before a character is
chosen. The monsters the area plans first placed by hand beside each
area's entry (213, in 48 areas) now stand at LandSandBoat's spawn points;
84 more that a mission or quest module places itself stay where they
were;
a record saved before that has them moved to their new places at
start-up, each keeping its respawn timer. Tested with synthetic areas and
saves and on a copy of one real saves folder (three characters, two with
records in moved areas, all continue); a character whose record was saved in a fight or cast there,
or who stands where a monster now stands, is refused with a logged reason
and its save is left as it was.

### Building and launching

One command builds the whole game from the
source and your install, and a launcher app plays, checks, builds and
switches builds and backs up the saves ([LAUNCHER.md](LAUNCHER.md)).
The game is playable once the bakes and checks are done. Scene
certification runs after that as a resumable phase. Until it ends, every
cutscene plays on the non-strict path. The launcher runs it in the
background and can pause it ([TOOLS.md](TOOLS.md)). The phase split is
tested without game data. A full build with the split has not been timed
yet. The launcher reads only the FINAL FANTASY XI folder the player chooses
(it never searches the disk) and says whether it is supported or too old.
After a client update it keeps the current build playable, offers to
rebuild into a new build folder in the background (on its own only if
the player turns that on; off by default), and switches to it only when its
checks pass and a copy of every save, moved to the new build's areas
(`viewer --check-saves --previous`), continues in it; on the switch it
moves the saves themselves (`viewer --rebase-saves`, a backup of each
journal kept). It summarises a build's `.build/compat.tsv` in plain
words. Tested with synthetic installs, builds and saves, and the save move
with an area baked from the owned install and from patched copies of its
name tables; no real client update has been through it yet.

### Client versions

The build accepts any install at or above the
minimum client (all eight expansion folders, file tables of at least
102,961 slots, an area-name table of at least 298 rows) and stops only an
older one. A later client's appended slots and area rows are accepted; a
creature rig whose model file a patch changed is rebuilt from that file
and still used (committed tables name rigs by key, the owned file and
export rule, and the build resolves each key to the fingerprint the
install gives); a rig that no longer converts at all is left out; an
actor whose id the install numbers differently is found again by its name
and its rank among the rows of that name (`actor_identity`; monsters
included), else by its LandSandBoat name (listed in
`.build/resolved-ids.tsv`), and one that cannot be found is left out; a
changed zone file is reported, all in `.build/compat.tsv`
([TOOLS.md](TOOLS.md)). Every area keeps the reference install's name-table fingerprints as its
identity on any install (`crates/asset-cache/src/name_sources.tsv`; the
Zilart, Promathia and Aht Urhgan zones, Norg and the regional areas keep
the revisions their rules name), so a client update that changes a zone's
name table changes neither the area nor what the rules check of it; its
actors' names and places still must match (a later client's row numbers
may differ). A resident's line is checked against the line
LandSandBoat quotes for it (the whole quote, its placeholders standing
for any text): when this install numbers the zone's messages
differently the nearest line that is the quote is taken (two as near on
either side keep the number, unchecked), and when it is not
near the line is not shown (a `message ... off` compat line on the
viewer's stderr). The client binary is admitted by its own tables, not
its hash: a later client's moved tables (the font widths) and its sixth
gear group per slot are read, and the game resolves every model as the
reference client does. The source files the bakes pin (5,562 of them:
models, skeletons, motions, effects) are read as the install has them;
one that differs from the reference client's is reported once (a
`source file ... resolved` compat row) and its decoders validate it. The
emote-code table is found in the client binary by its contents, and the
battle-message sources by file-table slot. A zone file a later client
revised is baked under its area's committed key, so rules and saves still
find the area. Two optional caches (the fishing motions and sounds) are
left out, not fatal, when they do not bake. A player body whose files a
later client revised keeps its race's committed key and calibration (the
keys saves store), is validated as the install has it, and is reported. An area plan's `current` actor on
an install whose name table is the plan's own revision is an ordinary
actor. Two client versions have been built from: the reference install
(the whole game) and a later Steam install (the starter areas, with every
check passing); the tolerance for others is tested with synthetic tables,
and the rig rebuild with recipe rows whose recorded fingerprint was
changed. The town NPC and Trust model shelves rebuild a
changed model the same way, and engine code and campaign plans that name
a rig by its recorded fingerprint find a rebuilt one through the
registries' third column. The event scenes' provider bake takes a
changed event rig the same way, and an event rig that does not convert at
all is left out with the scenes it plays in (simulated with changed
recipe rows; no real patch yet). No build step takes a rig through the
strict fingerprint check (`monster_models::Row::load`) any more; the
tools that still do (`monster_models`, `bake_field_spawns` and the
historical `bake_cop_*` / `bake_wave_*` stage tools, which read an earlier
package) are not run by the builder.

### Owned-data tests on another install

The owned tests are split into
contract tests, which run on any install at or above the minimum, and
reference tests, which assert the reference install's exact values and
skip, with one printed line, on any other
([DEVELOPMENT.md](DEVELOPMENT.md)). Most owned tests are still reference
tests: only a handful (the client profile, the file-head and container
walks, the file catalog, the launcher's install check, the resident
lines, the job-ability bakes, the interface sounds and font) have been
made contract tests so far. The `rekey` tool ([TOOLS.md](TOOLS.md))
reports which committed expectations an install changes.

## Known gaps

### Smaller first build (in progress)

`build-game.py --set starter`
builds only the start towns and the areas around them, about 15 GB, and
lists the other areas in `world.pending` ([TOOLS.md](TOOLS.md)). The
engine reads it: the rule packs stay on (a pending area counts as
present), the package checks report what is pending as `PENDING` lines,
and travel into a pending area, or Continue on a character saved in one,
is refused with a message. It is experimental: one starter build has
been made, from a later client than the minimum (15 GB, playable, the
package checks pass, Windurst and Bastok rank 1 pass the mission walk);
none has been played in a window. A full build cut down to the
starter areas passes the three package checks against the full build's
output, and a new San d'Oria or Windurst character plays its opening
there headless (`--check-event`). The launcher's first build uses it:
the start towns first, then the full set into the same folder in the
background, its catalog held (`--hold-catalog`) until no game runs
([LAUNCHER.md](LAUNCHER.md)). The launcher driving that flow is tested
against a fake builder only.

### Saves across a client update

A build from a patched install can
give an area another identity than the saves record. The save move
(`viewer --rebase-saves`) handles an area whose actors were left out or
renumbered or whose name tables changed; it refuses (and the launcher
keeps the current build) an area whose zone file, binding or entry
changed, one that gained or moved an actor, a save taken in a fight or cast
there (a character who was resting just stands up), and one whose quest, loot or shop changed. Those cases need
the previous build until a later upgrade. "Make current" on the Builds
page runs the same check and move when the chosen build was made from
another install than the build in use, and refuses the switch if any save
would be refused; between two builds of which one does not record its
install it switches without moving the saves. The
Puppetmaster trial instance's population is checked against fixed
revisions of both name tables, so a client that changes either fails its
check. A client update also rebakes every step (each step keys on the
whole install digest), so it costs a full build's time and disk. Builds
made before the builder recorded the install digest are not compared.

### Story

Wings of the Goddess runs to its last mission, 54, Lest We Forget
(`world_core::wotg::epilogue`; not played). Mission 38 waits for Face of the
Future (San d'Oria) or Bonds of Mythril (Bastok); At Journey's End
(Windurst) has no script, and the Windurst Crystal War route stops after
Knot Quite There for the same reason. ENGINE-AUTHORED: missions 46 and 51's
battles in the Walk of Echoes' first arena (LandSandBoat has the monsters
and no battlefield; the Fourth Spitewarden has no look there and is left
out), the ways in and out of that arena, and Face of the Future's battle in
Everbloom Hollow; Bonds of Mythril's battle in the Throne Room is left out.
The waits of a day between scenes are left out, and the Moonshade Earring
carries no augments. Seekers of Adoulin stops at 4-3-2, A New
Force Arises, which is played in Outer Ra'Kaznar, an area the engine does
not have. LandSandBoat has no foe for 4-3, The Gates; the fight in Cirdas
Caverns [U] with Balamor's Adumbration is ENGINE-AUTHORED. In 4-1-1 LandSandBoat asks at random for
one of five item sets (its own placeholder); the engine always asks for
the four Locks of Manticore Hair, the only one of the five it carries
as an item (ENGINE). The steps from 3-6-4 to 4-2-4 pass their unit and
authority tests and their events run to their end headless, with the
answers a player gives (the Crawling Cave's 33, Levil's 159 and Mount
Kamihr's 2 loop on the default menu answer); they have not been played.
Some scenes still have actors without a look or model. The Coalition
Assignment desks' greeting, explanation, question, rows and replies are
the install's own lines, read by number from the events cache as the
warp menus' are (each desk greets in its coalition's own words), and so
are the assignments' labels and objective lines.
Rise of the Zilart, Chains of Promathia and Treasures of Aht Urhgan are
played at the original's own places when the whole game is loaded
(`world_core::story_beats`, `content/lsb/story-beats.tsv`): each mission
asks for its talks, arrivals, points to examine, spots to walk to and fights
one after the other, with the original events, and the save holds which of
them are done. A save from before goes on with the mission it was in. The
ways inside an area that the client's events and zone lines take are open
too (`story-passages.tsv`: Ru'Aun Gardens' teleporters, the Hall of the
Gods' circles, Pso'Xja's towers, Phomiuna's ladders, the Grand Palace of
Hu'Xzoi and the Garden of Ru'Hmet). The Stellar Fulcrum is entered from the
teleporter on the twelfth floor of Upper Delkfutt's Tower, which asks as the
client's event does; the connections of an older build, which had the way in
at the Elevator, are read as the teleporter's. ENGINE: the fight's arrival
is beside Kam'lanaut, as the Fulcrum's entrance hall is not joined to his
chamber; waits for the next Vana'diel day are left out, as are guardian
monsters whose kind the build does not hold (the headstones' guardians, the
Ancient Vessel, the Minotaur and others: the point answers without the
fight), the Metal Chips and the Gold Key, the race of the Garden's Ebon
Panel (the first one serves everybody) and the brands its lift asks for.
Bibiki Bay's Warmachine is left out (nobody can sail to Purgonorgo Isle),
and the Cradle of Rebirth, Pso'Xja's lower Stone Door and its two Avatar
Gates and the Hall of the Gods' lower circle stand on the nearest floor that
can be walked to. Mine Shaft #2716 is reached through Tarnotik (a Snow Lily)
or from the east of Newton Movalpolos; Newton's firesand doors stand open,
and Sleakachiq's rides and Twinkbrix's way to the shaft are left out, as is
the climb to Newton's east on foot, which retail only has with others' help.
Monberaux stands before the Infirmary,
whose doorway the collision closes, and Gilgamesh stays on Norg's dock.
Where a fight's monsters stand away from its entrance, the character is
carried to them, and back out of an arena without a way out. The scenes in
Behemoth's Dominion, the Shrine of Ru'Avitau, the Promyvions, Attohwa Chasm,
Pso'Xja and Upper Delkfutt's Tower play in a game whose events step was
built with them in `events.zones`; in an older build those points answer
without their scene. Treasures of Aht Urhgan 36 (Gaze of the Saboteur) and
46 to 48 keep the engine's own speakers, and six Whitegate scenes and one of
the Alzadaal ruins that do not end on the default answers stay out. The
mission battlefields give LandSandBoat's titles, and Promathia's its
experience points. None of it has been played in a window.
The
nation missions follow LandSandBoat's order of steps
(`world_core::nation_events::routes`): three magicites, two offerings,
three rings and three verses in any order, either opening of 5-1, and the
scenes that play on entering an area. A saved mission step keeps its
number, so a character in the middle of a mission goes on from there.
Blind Moby of Bastok 3-2 is not in the Gusgen Mines until one Hare Meat is
traded to the ??? at the pool (`nation_events::LURES`); only he gives the
Glocolite, the ??? is away while he is about and for three minutes after,
and he can be called again while no Glocolite is held (ENGINE: he stays
until he falls or the area is left). The ambassadors' doors of 3-3 in Lower
Delkfutt's Tower open with the Delkfutt key only (the key item, or the
physical key, which then becomes the key item). Windurst's two battles at
Full Moon Fountain begin at the Moon Spiral. Bastok's and Windurst's
missions give LandSandBoat's titles when the missions of a rank end. None
of this has been played in a window. Windurst's first mission (The
Horutoto Ruins Experiment) is carried out inside the Inner Horutoto
Ruins: the scene at the magical gate, then the six receptacles until the
broken orb is found (which one is the engine's choice). A character that
had already made the arrival under the old rule keeps its progress; one
that had only been briefed goes to the gate. Its second (The Heart of the
Matter) is carried out inside the Outer Horutoto Ruins when the build
holds East Sarutabaruta, the Outer Horutoto Ruins and Windurst Woods and
links the first two both ways: Apururu's briefing gives six dark orbs,
Pore-Ohre in East Sarutabaruta gives the laboratory charm, each
receptacle takes its orb, the gate's scene charges them (and spends the
charm), and each receptacle then returns a glowing orb for Apururu. The
scenes are the install's own; where Pore-Ohre, the gate and the
receptacles stand, which scene deposits and which retrieves, and when the
charm is spent are the engine's choices. A character briefed under the
old rule (one aggregate orb item) keeps the arrival in East Sarutabaruta,
as does a build without those areas; `FFXI_WINDURST_ORBS=0` turns the
route off and `=1` makes a build without it an error. Both missions are
walked by the mission check (`--verify-mission ... windurst 1`), on a
full build and on a starter build from a later client, but not yet
played in a window. Windurst 2-1 (the hideout's Mahogany Door), 3-2
(the central tower's Gate of Light) and 6-1 (the laboratory gate under
the southwest tower) are examined in the Horutoto Ruins, each standing
just ahead of where its own scene puts the player. Windurst 6-1's and 6-2's opponents (Full
Moon Fountain's four Aces on their owned Cardian rig, Balga's Dais' four
Yagudo champions, all four on Juu Zeni's owned Yagudo rig) now stand in
those areas at engine-chosen spots; the two areas bake with them, but
neither battlefield has been walked or played in a build yet. A ??? or a
gate calls the opponents of Bastok 6-1 (two Sphinxes), 6-2 (Salamander and
Magma, for an Adaman Ore that is taken with the victory: ENGINE), 7-1 (two
Mokkurkalfi) and 9-1 (Gigaplasm), and of Windurst 6-1 (four Jacks) and 8-2
(two Queens); each fight is one group at LandSandBoat's spots with the
engine's levels of 62 to 72. Bastok 7-2's fight is Waughroon Shrine's On My
Way. The opponents of Bastok 8-1 (Quicksand Caves' three Antica, by the
Talekeeper's statue) and of both nations' 9-2 (Zeid, then Zeid with two
Shadows of Rage, in the Throne Room; Fenrir Prime beside the Aces at Full
Moon Fountain) are in no area's population: the host calls them up while
the mission's next step fights them (`content/lsb/quest-spawns.tsv`,
caller `mission`), and they show once the fight is entered. Until then
those three missions could not be finished. They stand at LandSandBoat's
spots, with the engine's levels of 62 to 70 (ENGINE-AUTHORED, as are the
two Shadows' spots), the fight is one group without LandSandBoat's phases
or its helping characters, and no save is made during it; checked by
tests and on the install's own floors, not played. Their three new looks
(an Antica, Zeid and his shadow) need the build's event creatures step
again; in an older build these opponents have no body. Windurst 8-1's Orc is
Davoi's own notorious Dirtyhanded Gochakzuk (level 71), the one
LandSandBoat gives the Curse Wand; his defeat is the step and the wand is
not handed over. The mission
check stops at 5-1's Qu'Bia Arena fight, which its party does not win at
level 55. Abyssea plays the first two quests of its story (A Journey
Begins, The Truth Beckons); Dawn of Death is then accepted. Abyssea's
messages (the visit's time, the surveyor, confluxes, cruor, atma, the
maws and Joachim) are the install's own lines, read by number from the
events cache (`FFXI_EVENTS`); without that cache, or on a client whose
line of that number has another shape, the line is not shown and a
`compat` line says so. A visit's last minute of hidden time counts down
with the install's exit countdown line, as the eject warning itself has
only minutes. The quest
log carries twenty more of LandSandBoat's Abyssea quests as step lists
on their original events: Dawn of Death, the nine area quests (A
Goldstruck Gigas to An Ulcerous Uragnite), The Forbidden Frontier, Scars
of Abyssea, Heroes of Abyssea, First Contact, An Officer and a Pirate,
Heart of Madness, Tenuous Existence, Champions of Abyssea, A Sea Dog's
Summons and Death and Rebirth. An area quest begins at its area's
Cavernous Maw (with a Traverser Stone held), and The Forbidden Frontier,
Scars of Abyssea and Heroes of Abyssea begin at Joachim. An area quest
ends with its notorious monster's defeat (Briareus, Kukulkan, Glavoid,
Sedna, Cirein-croin, Itzpapalotl, Bennu, Resheph, Amphitrite), called
at its ??? with key items other notorious monsters give
(`world_core::abyssea_nms`, below). Six area quests can be completed
from the placed monsters: A Goldstruck Gigas (Briareus), To Paste a
Peiste (Kukulkan), A Fluttery Fiend (Itzpapalotl), A Beaked Blusterer
(Bennu), An Ulcerous Uragnite (Amphitrite) and Megadrile Menace
(Glavoid; the Resilient Mane that calls Muscaliet comes from the Vermes
Carnium beside his ???, ENGINE, as the Hieracosphinx is not placed). The Beast of Bastore (Sedna), A Delectable Demon (Cirein-croin)
and A Man-eating Mite (Resheph) wait on their areas' ???: LandSandBoat's
scripts for Abyssea - Vunkerl, Misareaux and Uleguerand are stubs with
no pop data. So Dawn of Death (three area quests), The Forbidden Frontier, First
Contact, An Officer and a Pirate, Heart of Madness (five) and Tenuous
Existence can be completed; Scars of Abyssea and Heroes of Abyssea (each
its region's three), Champions of Abyssea (seven) and the quests after
it wait.
Once The Truth Beckons is done, Joachim's stone menu hands over Traverser
Stones, up to three held: one gathers every Vana'diel day (ENGINE, in
place of LandSandBoat's 20 real hours).
Once an area quest ends, it pays the key item its count earns (the
second Lunar Abyssite, which gives an atma slot, then six Ivory
Abyssites, the third Lunar Abyssite and two more Ivory ones). The ???
of La Theine and the Hall of the Gods steps answer from 18:00 to 5:00
(the scripts' notes; three of the scripts test an hour no clock
reaches). Not carried: Emissaries of God (its six caturae include
Kutharei and Sippoy of Abyssea - Misareaux and Vunkerl, whose ??? are
not served, and it follows Death and Rebirth), and Beneath a Blood Red
Sky, The
Wyrm God and Meanwhile, Back on Abyssea (Abyssea - Empyreal Paradox and
Shinryu's battlefield are not served). Each of these quests under way
takes one of the 128 places the quest log keeps for quests of
several steps. None of this has been played by a person.
Abyssea's notorious monster pops (`world_core::abyssea_nms`,
LandSandBoat's ??? scripts and `xi.abyssea.mob` as data): the 132 ??? of
Abyssea - Konschtat, Tahrongi, La Theine, Attohwa, Altepa and Grauberg
stand at LandSandBoat's spots as undrawn session objects. Examining one
while holding its pop item (or its key items) hands it over (or spends
them) and calls its notorious monster beside it (no trade window and no
confirmation event: engine readings); without them it names what it
asks for. The 114 monsters they call are quest monsters at level 75
(the engine's bound; 51 of them have no level in LandSandBoat's spawn
rows and are given 75, ENGINE-AUTHORED); each pays its LandSandBoat
drop list, its atma (the atma system's rule) and each key item of its
`xi.abyssea.mob` list one time in five (LandSandBoat's chance without a
red stagger, which the engine does not serve); the field notorious
monsters of Abyssea give theirs the same way. The pop key items (and
the abyssites some monsters give, which have no effect) are kept as
quest-log key items. The 38 pop items the engine lacked are bag items
now. A call is session state: leaving the area or restoring a save
sends the called monsters away. Not served: the staggers and
weaknesses, the Sturdy Pyxis and the monsters' fight scripts. Seventeen
of the 114 cannot be reached yet, as no placed monster drops their pop
items or the key items before them (their carriers have no converted
look, no spawn rows or are themselves out of reach): Dozing Dorian,
Nguruvilu and Poroggo Dom Juan (La Theine), Clingy Clare, Bloodeye
Vileberry and Eccentric Eve (Konschtat), Muscaliet, Chloris, Glavoid and
Lacovie (Tahrongi), Kampe (Attohwa), Rani (Altepa), and Alfard, Azdaja,
Ningishzida, Raja and Teugghia (Grauberg).
A Crystalline Prophecy plays its first nine missions and stops at the
tenth, Banishing the Echo: LandSandBoat has no step for missions 10 to
12. Gatherer of Light (II)'s confrontation is only stubbed in
LandSandBoat; the engine stages it (engine-authored): the ??? of Qufim
Island calls the five Seed Mandragoras at LandSandBoat's spots, to be
defeated within 30 minutes. Fei'Yin's nine Seed Afterglows are undrawn
markers; the Mark of Seed's glow is kept for the session only, and the
choice at the end of its scene is not read (the Mark is given, not the
Azure Key). Qu'Bia Arena's Seed battlefield (Those Who Lurk in Shadows
(III), marked experimental in LandSandBoat) is fought like an orb
battlefield: no entry menu, no entry or win scene, the level cap not
enforced. The arrival scenes of Remember Me in Your Dreams and Born of
Her Nightmares play only when the area is reached from Ro'Maeve or
Qufim Island. The line's first scene does not send its event update (it
plays as for a character with Verena and the Star Sibyl present); the
Viridian, Amber, Azure and Ivory Keys and the fights that repeat for
them are not given.
A Moogle Kupo d'Etat plays its fourteen missions. It
begins at the moogle in a Mog House of the character's own nation at
level 10 (LandSandBoat's Mog House exposition is not kept, so it is not
asked); the two Mog House steps are engine text, since the room is not
the zone their original events are staged in. Upper Jeuno's
Inconspicuous Door, Shantotto, Outer Horutoto Ruins' ???, Sea Serpent
Grotto's Shady Sconce and Waterfall Basin, the Goblin Geologist and
the Chamber of Oracles' Shimmering Circle play their original events.
The key items are the retail ones, in the quest log: the mining,
logging and harvesting points give mission 4's (5 %), Outer Horutoto's
Cardians drop their suit's orb, and the ??? calls five to fifteen
Cardians (LandSandBoat's own rows, drawn with the area's Cardian rig;
level 40 and without the orbs' damage immunities: engine choices).
Mission 7 is dug for from a rented chocobo with `/dig` (Gysahl Greens,
one per dig) in the zone the door names; the hints are engine text.
Mission 9's twenty ??? are LandSandBoat's `qm_amk` rows in id order
(its zone file never lists them). Two battles are not fought, and the
scenes after them play instead: Nanaa Mihgo at the Shimmering Circle
(mission 10) and Riko Kupenreich at the Throne Room's gate (mission 14).
LandSandBoat's battlefields for them are marked experimental and not tied
to the missions. The Mog Festival (mission 13) is walked booth by booth,
Beaucedine Glacier, Xarcabard, Castle Zvahl Baileys and Castle Zvahl Keep,
each kupon bought with the one before it; its treasure chest opens without
the number (the engine has no number entry), the trivia questions are not
asked, and the Gauntlet of Fortitude has no clock. Three of the keep's
four Craggy Pillars stand outside their rooms, which only its teleporters
(not run by the engine) lead to. The line's gear rewards
are not given. Not played.
A Shantotto Ascension plays missions 1 to 5 and stops at 6, Enemy of the
Empire (II) (LandSandBoat has no script for missions 6 to 15). For the
fifth, Norg's Andrause wants pictures of three monsters of the Sea Serpent
Grotto; he gives the Soultrapper and the plates (the original sells them),
each picture counts as it is taken, and the journal names the monsters,
which his own events leave blank (the engine sends them no reply).
Walking into Windurst Walls from Windurst Waters or Woods at level 10
plays its first two scenes; leaving Windurst for East Sarutabaruta (from
Windurst Woods, not riding) or West Sarutabaruta (from Windurst Waters
or Port Windurst) plays the second mission's, which names one of the
four Enfeeblement Kits (drawn by the engine and given to the scene as
its first parameter; the engine sends no update reply). Kuroido-Moido,
Faulpie and Abd-al-Raziq tell how the kit is synthesized; Qufim Island's
Trodden Snow (an undrawn marker) takes it while it is held (no trade
window) and gives the six Domina's seals. Each Cloister's protocrystal
(an undrawn marker) refuses its seal once, then calls the Cloister's
prime: LandSandBoat's battlefield monster, level 40, as a quest monster
at the spot where the avatar trials stand theirs, without the
battlefield, its time limit or the prime's five Astral Flows before it
can fall (engine choices). After its fall the protocrystal plays its
scene and gives the counterseal; three or more counterseals at Trodden
Snow play its scene and pay 3,000 to 50,000 gil. The key items are the
retail ones, in the quest log. Every scene plays its original event in
its own zone. Not played.
Rhapsodies of Vana'diel plays 1-1 to 2-25 (LandSandBoat's scripts) and
stops at 2-26 (current, not carried yet). It
begins on arriving in a nation town at level 3 and takes the Selbina or
the Mhaura path. Every scene plays its original event in its own zone,
Whitegate's (165 to 169) from its second event table; the Shattered
Telepoints' The Path Untraveled scenes ask where to go until the answer is
Qufim Island. Gilgamesh's Introductory Letter, given by Set Free while
support jobs are locked, unlocks them at main level 18 with Isacio
(Selbina) or Vera (Mhaura): speak twice. Eddies of Despair
I's 64 carries the character to Escha - Zi'Tah, whose arrival scene (1)
completes the mission. Sacrifice (2-17) is played in the Walk of Echoes,
entered through Grauberg [S]'s Veridical Conflux (an engine choice:
LandSandBoat scripts no way in for it): the arrival plays 26 before
Wings of the Goddess's Fate in Haze, the Ornate Door's 27 carries the
character to Grauberg [S], whose arrival plays 47. Somber Dreams (2-18):
Grauberg [S]'s ??? calls Cetus (a quest monster at LandSandBoat's spot,
level 75 for its placeholder 150, fought unseen: no export converts its
look, 2929), then plays 48; the second ??? plays 49, whose answer 99
carries the character into the Walk of Echoes, where 28 completes it. Of
Light and Darkness (2-19) is the Oaken Door's 285. Not checked: A
Forbidden Reunion and Champion of the Dawn (the engine has neither
quest); not given: Somber Dreams' title. The Beginning's answer sends the
character to Norg's Home Point (LandSandBoat: Norg's own entry). Set
Free's three Clumps of Bee Pollen (La Theine's and Konschtat's Huge
Wasps) or Mandragora Dewdrops (Tahrongi's Pygmaioi) are handed over by
speaking to Abelard or Ekokoko while they are held. Ophiotaurus (Qufim
Island) and Siren (Yuhtunga Jungle, level 75, the engine's bound) are
called by the Confluence and the ??? as quest monsters, without their
fight scripts; Siren has no body (no export converts her model, 2610),
so she is fought unseen. Ru'Lude Gardens' and Whitegate's trigger
areas are checked on the ground plane. Arrivals by a warp count as the
reference's zone-ins. The missions ask the other lines as the
reference does: nation rank 6 for Fate's Call, Chains of Promathia's A
Vessel Without a Captain for Crashing Waves, Treasures of Aht Urhgan's
Royal Puppeteer for Ever Forward, and Tenzen, Prishe, Aphmau, Lilisette
or Cait Sith present (not away on their own line's missions). The six
alter ego ciphers are given as their missions complete, to a character
who has begun a Trust quest; one the bag cannot take then, or owed from
before the first Trust quest, is handed over by the next Trust giver
spoken to (ENGINE: LandSandBoat holds the mission until the item fits).
Not given: Set Free's Copper A.M.A.N. Voucher (given in place
of Gilgamesh's Introductory Letter when support jobs are unlocked) and
the update replies of 51, 165, 183 and 399 (their values are passed as
the scenes' parameters). The Boarding Permit is not asked: reaching
Whitegate stands for it. The key items are the retail ones, in the
quest log. Not played. The Voracious Resurgence is newer than the
reference install.

### Quests

Fame and a quest log are kept, and residents' lines follow
them. 526 quests are carried (the count grows as the reference's scripts
are turned into step lists, each with its monsters called at their ??? or
standing while wanted, and unsupplied rewards left out; ten of Abyssea's twenty carried quests
are counted, the other ten cannot be completed yet: see Story; the
Assault promotion tests are not counted here). Of them, 396 are full
quests and 130 are minimal ones: only an accepting scene and an item
trade at the same resident (at most two steps, both at that resident,
the last handing over items or gil, with no fight, place, worn item or
time window). Known differences from
LandSandBoat: The Moonlit Path pays gil and offers no choice, A Job for the
Consortium cannot end in being caught with the goods, the braziers of Save My
Sister are lit in a fixed order, and The Truth Lies Hid and Chasing Shadows do
not ask for the quests before them. The project counts the minimal ones as carried by its own
policy; a test computes both numbers from the tables
(`world_core::quest_log::counts`), so they stay true. The count was kept
by hand before (352) and had fallen behind the tables. Eight of them are quests the reference
names but never scripts, carried from the owned client's own events and
BG-Wiki facts (`content/lsb/quest-chains.tsv`, "Quests that exist only
in the client"): Heaven Cent, Babban Ny Mheillea, All by Myself,
Fisherman's Heart, Mithran Delicacies, The Firebloom Tree, The Search for
Goldmane and Forest for the Trees, simplified (ENGINE-AUTHORED: Ken's
escort, the coin room behind the Iron Door, Rohemolipaud's fight and the
waits are left out; the Firebloom Tree's roots and spouts are taken in a
fixed order; rewards the engine has no item for are left out; Ken's
escort stays out with escorts carried, as no source holds his route
through Dangruf Wadi, and he fights monsters and fails the quest on
seeing the character, which the escorts do not model). Twenty-two
of the minimal ones are the quests where talking to a resident begins the
quest and bringing that resident a fixed set of items completes it
(`content/lsb/quests.tsv`: seven in San d'Oria, nine in Bastok, one in
Windurst, four in Jeuno, one in Aht Urhgan). Talking while
holding the items (or the gil a step asks for) hands them over, and a
fish is taken from the fishing creel, where the engine keeps every
catch. The main menu's Trade opens a trade window too (a list, not
the original's eight slots, of up to four kinds of item): a quest's
hand-over then counts only what was offered. The other hand-overs
(pop items, orbs, seals, keys) answer a trade as they answer being
examined, whatever is offered. Not played.
The Auction House also sells the quest items the engine has no other
source for, at its own price rule (engine policy, not retail). A quest's
experience reward is not given, a map changes nothing on the map
screen unless the `owned_maps` setting is turned on: then the F2 map of
an area shows only once its map is held: the map of its own name (most
dungeons and beastmen strongholds), or else the regional map of its
conquest region (the engine's own rule: the San d'Oria area map for
Ronfaure, the Kuzotz region's for its areas, and so on). Towns and the
minimap are not affected, the Jeuno area map therefore gates nothing, and
none of this
has been played by a person. The twelve map vendors sell their maps
through their original menu, as key items; the purchases of a visit are
settled when the menu closes.
The fourteen weapon-skill quests run from their original
resident to their original monster and back (Old Wounds for Savage
Blade, and so on), simplified: there is no weapon of trials to wear in,
the monster stands at its spot while the map is held instead of being
called at a ???, and the quest asks for the level cap and the weapon's
skill, as the engine's paid step at the job station does. That paid step
remains as another way. Quests of several steps can be carried too
(talking to residents in order, examining a door or a spot, handing
items over, a step only at night): so far the original quests
that lead to all fourteen advanced jobs: Beastmaster (Chocobo's Wounds,
Save My Son, Path
of the Beastmaster), Bard (The Old Monument, A Minstrel in Despair, Path
of the Bard), Corsair (Luck of the Draw), Dancer (Lakeside Minuet),
Puppetmaster (No Strings Attached), Ranger (The Fanged One), Ninja
(Ayame and Kaede), Paladin (A Squire's Test, A Squire's Test II, A
Knight's Test) and Dark Knight (Blade of Darkness: its hundred defeats
count with any weapon, as the engine has no Chaosbringer) and Samurai
(Forge Your Destiny: its halves in a fixed order) and Scholar (A Little
Knowledge: its last step does not ask for a two-hour ability) and Blue
Mage (An Empty Vessel: the divination's answers are not read, and the
item asked for is always the Dangruf Stone, taken at its spot in the
wadi) and Dragoon (The Holy Crest: its battlefield is not entered; the
battlefield's dragon stands in Ghelsba Outpost while wanted) and
Summoner (I Can Hear a Rainbow: the seven colours come from the engine's
own weather, and each colour's scene plays without its count). They are simplified: there are no waits (the
chocobo's feedings, the day at Ghatsad's), no Beast Whistle or Corsair
Die (the engine has no such items), the automaton's chosen name is not
applied, and one event is left unplayed because it does not end in the engine's event
player. Every quest event
was run to its end without a window; none was watched. The first artifact
quests of the six starting jobs (The Doorman, Ghosts of the Past,
Messenger from Beyond, The Three Magi, The Crimson Trial, The Tenshodo
Showdown) are carried too: each begins on its own job at level
40 and its last step hands out the original's weapon (Razor Axe, Beat Cesti,
Blessed Hammer, Casting Wand, Fencing Degen, Marauder's Knife). The artifact
weapons and armor have their original numbers, names, levels and stats
(`world_core::artifact_gear`, LandSandBoat's item tables); a save from
before 0.142.0-rc30, when they were the engine's own items, opens with the
real ones. A quest hands its piece out to whoever could accept the quest,
below the piece's own level too. ENGINE: who has lost a quest's piece gets
it again from the one who gave it. The key items a quest lends on its way
are held and taken back as in LandSandBoat's scripts
(`content/lsb/quest-key-items.tsv`). The Crimson Trial's
Purpleflash Brukdok comes up in Davoi while his defeat is the next step
and is there again after a loss or a departure. Thief's stew is taken from a defeated Quadav of
Beadeaux, not stolen. The second and third quests of Warrior, Monk, White Mage,
Black Mage, Red Mage and Thief hand out a piece of armor of the job's set the same way,
without its coffer's key. In 44 quests the ??? or other object that calls
the monsters in the original does so here (`call` rows): examining it
brings them up, together where they come together, and Ayame and Kaede's
coral and Chasing Quotas' legacy are found by examining it once more. The
tracker names the object, its area and its map square. An object
that hangs over the floor or stands where there is none (a lamp, a well, a
door) is met at the floor beside or under it (ENGINE). What is called
goes when you leave the area and can be called again. Still simpler than
the original: seven calls bring one monster where the original brings two
to six (Blade of Evil, The Requiem, A New Dawn, A Bitter Past, One Good
Deed, A Chocobo's Tale and A Timely Visit), and the hours and weathers
some ask for are not kept. Of the advanced jobs, these pay from the
job's own set the same way: all three of every advanced job from Paladin to
Scholar (Puppetmaster's set pays by quest once the starter automaton is
owned; Scholar's first, On Sabbatical, is carried without its schema, and
its set has no weapon). Of the calls that take an item, two ask for it (a pickaxe held for Ghosts
of the Past, a flask of holy water for The Requiem); the others, whose
items the engine does not sell, are only examined.
Where a quest ends in a battlefield, one of the battlefield's monsters
stands while wanted outside it: a Gaki by Waughroon Shrine's Burning
Circle, an Immortal Flan and Valkeng (on his own automaton body) where
the Navukgo Execution Chamber and Talacca Cove are entered, and
Summoner's four just inside the Cloisters of Tremors, Frost, Storms and
Gales, which are in the catalog for them. The six avatar trials (Trial
by Fire, Earth, Water, Wind, Lightning and Ice and their Trial-Size
versions) are carried the same way: the prime stands just inside its
Cloister's entrance while wanted, with no level cap or time limit; the full trials pay only their
gil choice, as the engine has none of the other rewards. Two are thin: Corsair's third leaves out its
fight aboard the Ashu Talif (not an area the engine has), and Scholar's
third, which LandSandBoat has no script for, is four of Erlene's own
scenes and an arrival in Grauberg [S], without its search or its fight;
the rest of
artifact armor is still earned by the engine's own routes. Every other
town quest is still missing, an advanced job
needs its original quest unless the Job quests setting is turned off (a
job a character already has experience in is kept), and the engine's own routes
stand in for the avatar pacts (Waking the Beast is not carried).

### Mission lines walked by the check

For 0.142.0-rc30, `viewer --playthrough` ([TOOLS.md](TOOLS.md)) walked these
lines to their last step in a full build: the three nations' (to rank 10),
Rise of the Zilart, Chains of Promathia, Treasures of Aht Urhgan and Rhapsodies
of Vana'diel. Where a fault stopped a line it was fixed, and the line went on
from its last save rather than from a new character. The tool sets the character
beside a target that it finds no way to on foot, and keeps full HP in a fight,
so this shows that each step can be triggered, not how the fights play.
Wings of the Goddess, Seekers of Adoulin, the Abyssea quests and the three
add-on scenarios are beyond the tool so far.

### Scenes that are left out

`scripts/compare-triggers.py` ([TOOLS.md](TOOLS.md)) compares every mission
and quest trigger with LandSandBoat's scripts. None of the differences stops a
mission or quest, but these leave out a talk, a scene or an item that
LandSandBoat's have:

| Line | Left out or shortened |
|---|---|
| Bastok | 1-3 (the guards' first answer to the four parts), 2-3 by San d'Oria first (Baraka), 7-2 (Gumbah after the battle), 8-2 (the first ??? in the Kuftal Tunnel and its three ghosts) |
| San d'Oria | 5-1 (the scene on entering the Chateau), 6-2 (the tomb's stone door, and the guards between two visits) |
| Windurst | 1-2 (the theft on the way out; only the report of somebody who warps home plays), 1-3 (the Rhinostery), 2-1 (the House of the Hero's door), 2-3 by San d'Oria first (Heruze-Moruze), 3-1 (Kupipi and Hakkuru-Rinkuru), 6-2 (Kaa Toru the Just and the Ashura Necklace), 7-2 (Romaa Mihgo, and the Cursed Key for the Granite Door), 8-1 (the Qu'Hau Spring), 9-1 (Yoran-Oran, and the Goobbue Humus) |
| All nations | 4-1 (Paya-Sabya and Muckvix speak in the engine's words) |
| Rise of the Zilart | 4 (the two scenes in the Sacrificial Chamber after the fight) |
| Chains of Promathia | 1-1 (the scenes that follow the first two), 1-2 and 1-3 (the Hall of Transference; the three arrival scenes go by area, not by order), 3-5 (the scene in the Shrouded Maw), 8-4 (one scene before and two after the last battle; the ring goes by job and is not chosen) |
| Treasures of Aht Urhgan | 2 (only Daswil takes the package), 3 and 4 (Naja's and Cacaroon's first talks), 15 and 40 (two following scenes each), 42 and 44 (the Blank Lamp) |
| Quests | A scene or talk of Omens, Transformations, Navigating the Unfriendly Seas, Soothing Waters, Embers of His Past, Got It All, Led Astray, The Prankster, Vanishing Act, What Friends Are For, Striking a Balance, Saga of the Skyserpent, Promotion: Chief Sergeant, Chocobo on the Loose, Unlisted Qualities, The Road to Aht Urhgan, Comeback Queen, A Question of Taste, Chasing Dreams, Yomi Okuri, Tea with a Tonberry, The Sweetest Things, The Talekeeper's Gift, Onion Rings, Crying Over Onions, As Thick as Thieves, Hitting the Marquisate, Teacher's Pet and Rycharde the Chef |

One talk shows one scene here, so a scene that runs on into the next one in the
original ends after the first.

### Mission battlefields

A mission's fight in Ghelsba Outpost's hut, Horlais Peak, Waughroon Shrine,
Balga's Dais, Qu'Bia Arena, the Throne Room or Full Moon Fountain plays the owned entry and win
scenes where the install holds one for it, and holds the character's (and
their companions') level at LandSandBoat's cap (25 for the rank 2 fights). The
character starts at the arena's own start; ENGINE: the monsters wait, and the
fight and its time begin, as the character comes within 21 yalms of one.
Leaving goes through the circle at the start ("Run away"), and only there; the
arena has no line. Known gaps: the Shadow Lord's fight in
the Throne Room and both of Heir to the Light stand where the engine
authored them, not in the arena with a tunnel, so they start at a clear spot
24 to 30 yalms away and their way in leads out; the Yagudo champions of Balga's Dais do not follow into
the tunnel; a save made in the arena before the fight begins opens
without the fight (enter again). Chains of Promathia's fights with a cap
below 75 are not capped, because their opponents here are made for levels 70
to 75. The orb fights' own fly-over scenes are not played. A gained nation
rank shows as a large "R A N K n" once the cutscenes end (ENGINE-AUTHORED).
Checked by tests and headless event runs; not played.

### Orb battlefields

Shami keeps no seals for you: he counts and takes the Beastmen's Seals you
carry (there is no deposit, and taking seals back does nothing); his menu
opens while you hold a seal or crest, and the orbs he sells for crests
open nothing LandSandBoat has a script for, so they are not sold.
Missing ENMs: You Are What You Eat (Spire of Dem), Pulling the Plug and
Pulling the Strings and Automaton Assault (their monsters' bodies do not
convert), so their key items are not handed out. Dark Ixion is not there. The seal drop's split between Beastmen's and Kindred's Seals and
its five-minute cooldown (kept for the area only, started by either seal) are
the engine's reading of the original rule, and orb battlefield monsters drop
no seals. The level cap holds every job's level, its abilities and spells
while the fight is open; equipment above it comes off and is worn again after.
The fight starts at the arena's own start, and the circle there leads out.
There is no trade window or fight menu: where your orbs open several fights at
one arena, the first is entered, and each later entry in the session takes the
next. The monsters use the special moves of their skill lists, but not the
pets and phases of their own scripts (one leech of Charming Trio has no
move the engine knows); only LandSandBoat's first battlefield
area is used, the fight is not saved (a restore or leaving the area ends it,
the orb stays spent). An Armoury Crate appears in the arena after the win:
open it for the loot and to leave. The scroll of Absorb-STR is
the one prize left out. Of their scripts, Royal Jelly's princesses do not
merge and a chosen box of Treasure and Tribulations is a mimic every time.
Not played.

### Treasure pool and equipment drops

What a full bag cannot take waits in the Treasure Pool (`/treasure`) for ten
minutes (ENGINE; the original's is five). There is no lotting or passing:
nobody else would take the item.

**Every piece of equipment in the drop table drops.** Its 1,028 pieces that
nothing else in the engine holds come from `world_core::drop_gear`, with
LandSandBoat's jobs, levels, DEF, attributes, HP, MP, accuracy, attack,
evasion, enmity and weapon numbers. Rods and bait go to the fishing gear. A
grip is held only under a two-handed weapon. A copy an older build kept in the
crafting satchel or the quest pouch moves to the bag when there is room.
Home storage takes these pieces, the Mog Safe all but the RARE ones, and an
Auction House counter buys those with a BaseSell (it never stocks them;
ENGINE). Any shopkeeper buys any item that has a BaseSell for that price,
whatever the shop itself sells, and never for more than it asks itself. Stored pieces are kept beside the save in `<file>.stored`; a build
older than this feature does not show them.

**The inventory** holds 30 stacks or pieces of equipment (only what is worn
as ammunition stacks: `inventory::shares_place`). Each of the ten Gobbiebag quests of Lower
Jeuno's Bluffnix (his materials and Jeuno fame) makes it five larger, up to 80
(`Bag::sew`, kept beside the save); a character who completed some before that
gets the room on loading. The original's other payment, a Goblin Stew, is not taken.

**The carried bags.** The Mog Satchel, Sack and Case each hold as many stacks
as the inventory, and the eight Mog Wardrobes 80 pieces of equipment each
(`world_core::mog_bags`). ENGINE: every character has all of them and opens
them anywhere, where the original gives them out one by one. The equipment
window lists what the wardrobes hold; a piece worn from one takes no place in
the inventory and keeps its own in the wardrobe, so a full inventory dresses
from one too. Character companions wear from their own wardrobes the same way.
A RARE item in a bag counts as held.
They are kept beside the save with the Mog House room (`<file>.room`), which a
build older than this feature leaves out.

**The account bank** (`world_core::account_bank`, ENGINE-AUTHORED) is one store
of 500 places for every character of a saves folder, in `account.bank` with a
second copy `account.bank.bak`. It takes anything in the inventory or the
crafting satchel, Rare and Ex items too, but not what the fishing creel holds.
A transfer is the renaming of that file; the
character's save remembers in `<file>.bank` which transfers it knows. A
character that comes from a save that knows fewer (a crash, a failed save, an
older save) is settled when it enters the world: what the bank has leaves the
character, what left the bank and is not on the character goes back. With both
copies damaged the bank stays closed and is not written over. Limits: what was
got after an older save and then put into the bank stays there when that save
is continued, and can be got again; materials the older save still has are not
taken for what was made of them since; and a build older than this feature
does not show the bank. Tested on files and on the host, not played.

**Lines in the world** (`crates/viewer/src/world_lines.rs`, ENGINE-AUTHORED): an arc from
each monster in a fight to the top of its enmity, as the host has it, and dots
across the exits within 45 m, on the ground where one can stand. Not seen in a
running game yet.

**The pieces show on the character**, on all eight bodies: armour, weapons,
shields, bows, guns and instruments (accessories, grips and a few bracelets
and headbands have no model in the original either). The bake finds each
model through the install's own tables and leaves out, with a printed line,
one the install lacks. A build made before this still plays, and shows the
body's own piece, or no weapon, for a model it lacks: rebuild the step
`actors:avatars/` to see them. Checked offscreen on the reference install
(`preview_wardrobe --gear`), not played.

The other modifiers of worn gear work too (`world_core::gear_mods`), for these
pieces and for the older kept gear: haste, Store TP, Subtle Blow, Double and
Triple Attack, Zanshin, Counter, Kick Attacks, critical hits, weapon, defence
and magic skills, magic accuracy, attack, defence and evasion by element,
status resistances, damage taken, Cure Potency, Fast Cast,
Conserve MP, spell interruption, magic burst, Regen, Refresh, resting HP and
MP, killer effects, avatar upkeep, movement speed, weapons that land several
hits a swing, and the additional effects of weapons and ammunition (elemental
damage, HP, MP and TP drain, poison, Flash, evasion down, dispel, the four
winds against the Sky gods) and the burning leg armour. Six pairs of gloves can be worn only by their
race. So do the pieces that change one ability, spell or trait: Cover,
Rampart, Sentinel, Shield Bash, Warcry, Meditate, Third Eye, Chakra,
Counterstance, jumps, wyvern breath and traits, Charm, Tame, Reward, jug pets,
blood pacts and avatar upkeep, Repair, Random Deal, waltzes, steps, Violent
Flourish, the Chocobo Jig, songs, ninja tools and ninjutsu, Snapshot, Rapid
Shot, Recycle, Steal, Mug, Regen, Drain and Aspir, Absorb spells, bar spells,
enspells, spikes, breath-type Blue Magic, critical spells, the Arts' casting
time, Fencer, Occult Acumen, skillchain and weapon skill bonuses, damage made
nothing, healing or MP, the Cooking knife, Gilfinder and Treasure Hunter.
ENGINE: a level of Treasure Hunter makes drops 25 percent more frequent (200
at most), the first of Gilfinder adds 25 percent gil and each further one 3, a
level of a song counts as 100 singing skill unless an instrument of the
engine's own carries the song, a Mug takes a tenth more HP, and Regen potency
counts at each pulse of the party's Regens. A bonus with a condition (HP, TP,
time, weather, party, sub job, food, drawn weapon and more: `content/lsb/gear-latents.tsv`) counts while it holds.
ENGINE: a hasted swing takes the nearest interval the engine's rounds know,
and a hasted swing under way is saved as finished. Fast Cast shortens
the cast of every kind of magic, songs, Ninjutsu, Blue Magic and the calling of
avatars among them, and the cast bar, the casting pose and the effects follow
the shortened time. A spell's recast is worked out once, as it completes: half
the Fast Cast off (at most 40 %), then haste, never below a fifth; what is worn
afterwards changes nothing, and the spell list shows the times as they would be
now. ENGINE: Reprisal's runs down faster by what is worn at the moment instead,
and gear that slows lengthens no recast. HP and MP above the character's own maximum
under a condition (a day, the moon, a companion's job) are not saved. Tested
by the engine's tests; not played.

Still missing:

- What `gear_mods::IDLE` lists has no effect, for the engine has nothing it
  could change: Mazurka, virtue stones, a
  roll's bonus for a job in the party, and resistance to instant death,
  which nothing puts on the player. Also a weapon's damage rank, the Dia
  Wand's Dia damage, Buzzard Tuck's enspell time and Hymnus.
- Conditions the engine has no state for (Allied Tags) never count:
  18 conditional rows.
- The four winds of the Sky deal their damage to their own god, but do not end
  the added effect of the god's attacks.

A one-handed weapon in each hand (Dual Wield) is drawn in both hands on all
eight bodies, with the original's own two-weapon stance, movement, swings of
either hand and draw and stow (one hand after the other), read from the
install's tables when the wardrobes are baked. Checked offscreen with
`preview_wardrobe --dual`; not played. Shields and hand-to-hand weapons are as
before. Its limits:

- A build made before this keeps its wardrobes: the off-hand weapon is then not
  drawn while the character fights. Building the avatars again adds the motion.
- Some of the original's clips (casts, guard and parry on some bodies) leave a
  weapon at the hip or under the feet; there both are kept in the hands
  (ENGINE).
- Every round plays the first swing of each hand, although the banks hold two
  or three; the moment a swing meets its target is taken from the ordinary
  bank's routine.

### Records of Eminence

**Objectives.** 695 of LandSandBoat's 1,083 records can be taken on (up to
thirty at once) from the Quests window or `/roe`: tutorials, exploration,
combat, crafting, missions and quests, 27 weekly and 3 daily ones. The first
list, "Tutorial: Basics", is under way from the start and shows a new
character the first things to do. A repeatable one begins again
by itself until it is given up, as in the original; daily and weekly ones
are taken on again. ENGINE: "daily" and "weekly" follow the
Vana'diel calendar, and the Unity's records are open to all. Records whose
deed or monster the engine does not have are left out; an item it does not
have is not given.

**Timed objectives.** 11 of LandSandBoat's 14: defeat 20 of one of
nine kinds of monster, gain 5,000 experience points, or obtain 3 seals. One
runs each Vana'diel day (57.6 minutes; ENGINE, the original changes them
every four hours of real time), with no need to undertake it, and pays 300
Sparks of Eminence (900 the first time) and 1,500 experience points.
It begins again when completed (ENGINE), and unfinished progress is lost at
midnight. `/roe` shows it.

Rolandienne (Southern San d'Oria), Isakoth (Bastok Markets) and Fhelm Jobeizat
(Windurst Woods) sell for sparks: the rows of the shop whose item the engine
carries in the bag. Missing: the timed ones for treasure caskets and for
physical and magic damage kills; Unity and its accolades; the Copper A.M.A.N.
voucher. Tested by the engine's tests; not played.

### Treasure

Leaving the area closes an empty chest again. Missing: the lid's opening
motion, artifact armor and other quest items from chests, and the zones
whose key the engine does not carry. A chest was seen standing in Fort
Ghelsba; opening, traps and mimics are checked by the engine's tests only.

Treasure Caskets (`world_core::side_systems::caskets`) are left by field
monsters in 60 areas, one defeat in five (ENGINE; the drop rate setting does
not change it): blue ones with temporary items, brown ones with a
number lock and items. Items the engine does not carry are never in one. The
lid does not move. Tested by the engine's tests; not played.

### Clamming, digging, guild points, Garrison and other side systems

`world_core::side_systems` keeps these in a file beside the save (`.sides`).
Each is an engine menu, not the original's event. Tested by the engine's
tests; not played.

- Clamming in Bibiki Bay, without the gear for better results.
- Chocobo digging in 52 areas (`/dig`).
- Guild points: the nine guilds' union representatives. The key items can
  still be bought for gil in the Synthesis window.
- Porter Moogles: 28 storage slips, remembered instead of carried.
- Abjurations: Alphollon C Meriard (Northern San d'Oria). The abjurations of
  the latest sets (Triton, Bushin, Vale, Grove and on) are sold by him too, for
  Domain points. In the original Zurim (Norg) sells them and Domain Invasion
  pays the points; the engine has neither, so (an engine choice) each monster
  felled in Escha - Zi'Tah, Escha - Ru'Aun and Reisenjima pays five.
- Garrison at 16 outposts (`side_systems::garrison`). Engine choices: once in
  eight Vana'diel days, no soldiers of the outpost fight along, and the
  region need not be your nation's.
- The Strange Apparatus in eight dungeons. Its password is not asked for as
  text, and a wrong chip is refused, so no elemental comes.
- Brigand's and Pirate's Chart, and Zaldon's fish (eight kinds he takes in
  the original are not engine items).
- Appraisal: Drahbah only. An unappraised item remembers which Assault or
  which notorious monster it came from; Nyzul Isle's are handed over as the
  monster falls, without the Armoury Crate.
- Beastmen's treasure: Peddlestox in three areas. She names the map square
  instead of marking the map.

Missing: the Hunt Registry (its Evoliths are not in the engine) and Domain
Invasion.

### Mog House

Furniture gives no Moghancement and no extra storage, and there is no second
floor. A plant is not drawn in its flowerpot, and the day, the moon, the pot
and the furniture around it do not count. Setting up, moving away, wall
pieces and the saved room were looked at in play; gardening and the delivery
box are checked by the engine's tests only.

### Areas

The two Metalworks elevators run. The build bakes each one from the zone
file (`bake_lifts`, `events/zone.lifts`, `FFXI_LIFTS`): its shaft, its two
stops, its 480-tick ride, the gate at each landing and the platform's
triangles. The timing is LandSandBoat's: a ride starts every 8 Vana'diel
minutes, and the two platforms move together, one up and one down. A
landing's gate is open only while the platform stands there. While the
platforms stand, their floors are walkable; during a ride the player on a
platform is carried with it. Engine choices (ENGINE): there is no moving
collision, so the rider is set on the floor after each movement step, and
the platforms' floors are flat squares over the shafts, reaching 0.6 m
past them over the gap to each landing's edge. Companions and
creatures are not carried. The gates are not
drawn opening or closing (the client file has no program for them), and
the ride has no sound. Areas other than Metalworks have no lifts baked:
Pso'Xja (11, timed), Palborough Mines, Davoi and Fort Ghelsba (one each, moved
by a lever) keep their platform at the stop the zone file draws it at.
Checked by tests (on the reference and Steam clients, the platforms'
triangles are found in the zone's drawn mesh) and by an automated walk in
a Steam-client starter build (`--verify-areas` with
`FFXI_VERIFY_INTERIOR`, offscreen): onto the platform at the top, down,
off at the bottom, back on, up and off at the top, without a fall, with
the drawn platforms moving. Not yet played by hand in a window.

Steps and stairs. The character steps up anything up to 0.55 m (ENGINE; the
original's half metre and a little, for stairs of 0.51 m in Northern San
d'Oria). A riser is a step when it stands on a landing at both
edges (in four areas also on sloped landings,
`collision::SLOPED_LANDING_SCENES`). ENGINE: a face that lies within
0.5 m above the feet, under walkable ground at its top, and floats over
the floor below it is a step too: the slabs of open-riser stairs, such
as the stairs in Bastok Mines and the stair Port Bastok's authored spawn
stands on. ENGINE: the body also passes any steep face where it touches
the front of a step: walkable ground before the face, below the touch
and no more than a step above the feet, and on the other side walkable
ground no steeper than about 37 degrees, no more than a step above that,
covering the touch. This lets the character up and down stairs the riser
rules miss, in every area: block stairs whose risers sink a few
millimetres under the tread before them (the thicker stairs of Bastok
Markets), risers on sloped landings, risers that lean out a little,
steep risers wider than 0.3 m, and the next riser of a stair whose treads
are shallower than the body. Walls, ledges taller than a step and the
foot of a steep hillside still stop it. ENGINE: a step that ends in a
crack under a centimetre wide between two floors (the treads of a flight
in Windurst Waters) stands on the floor beside it instead of stopping
the character. ENGINE: over a gap narrower than the body (0.6 m) between
two planks, treads or stones the character is carried at their height, and
where a plank's or tread's edge lies under its sides it stands on that edge
instead of catching on it: the rope bridges of Ghelsba Outpost are crossed
from end to end. ENGINE: a step that is blocked slides along the wall, post
or rope before it. Curbs and steps beside walls or objects may still stop
the character where the original steps up, and none of this has been
checked against the original client.

Footing. The player's body follows the original client where it has
been read: after each tick's movement there must be some face (of any
slope) from half a unit above the feet to 40 below them, or the tick is
undone and the fall speed cleared, so an edge over nothing, or over a
drop deeper than 40, holds the character like a wall (as on Lower
Jeuno's lower walkways, where the collision has no wall). Walking into
a slope too steep to stand on (a pit wall or hillside in Gustaberg)
stops the character at its foot, as the original's walls do. A wall holds
only from its front, as in the original: whoever stands behind it, or on a
rock inside a ring of walls, walks out through it. Still
different from the original: it treats faces steeper than about 45
degrees as walls (the engine's walkable limit is about 49 degrees), a
steep face pushes a falling body off it sideways so that it slides down
(the engine's body hangs or settles), and a walk off an edge gains fall
speed no faster than the walk covers ground.
ENGINE: a fall steered over nothing falls on where it was (the original
hangs in the air while the steering holds); the character does not take
off into a fall that, steered as it is, would not land within about
seven seconds (it would hang on faces it cannot stand on until the bounded
recovery put it back), and a fall that still hangs on such faces settles
on the walkable ground beside it, up to 4 m across and 16 m down with
nothing in between, instead of hanging for ten seconds and being put
back ("return to safe footing"). A survey of every admitted area
(`fall_survey`, on the reference install) found about 45,000 takeoff
points from which the character was put back before the footing rules
and about 1,800 with 0.142.0's first ones. Now the walks it makes find
none (the survey holds its heading, as the takeoff check does, so a
player who turns mid-fall can still meet one), and the poses it reaches
are 0.05 % fewer than before; most of that is Upper Delkfutt's Tower,
whose drops through its holes are deeper than 40, and Port Bastok. Not
yet played by hand.
ENGINE: a save made while a fall hung below the floor beside it loads
with the character where the fall began.

The gates of the Eldieme Necropolis and Garlaige Citadel work
(`world_core::dungeon_gates`). The Necropolis' twenty gates are two sets, one
open and one shut, and each of its eight switch plates changes both over; a
shut gate says the install's line, and with the Magicked Astrolabe it opens for
8 seconds from either side. Churano-Shurano in Windurst Waters sells the
astrolabe once for 10,000 gil through the original events. Garlaige's three
Banishing Gates stand where the original has them and open, from either side,
1.5 seconds after the talk and for 15 seconds, with the Pouch of Weighted
Stones, which its ??? gives through the original event. ENGINE-AUTHORED:
without the pouch three living companions within 12 metres stand in for the
people on the four plates (the gate then stays open 30, 45 or 60 seconds), the
inner side of a Banishing Gate always opens, and the gates stand as at first
each time the area is entered. The plates of the Banishing Gates themselves
cannot be stepped on, and the Necropolis' braziers are not set up. Checked by
tests, by a bake of the two zones' doors and by walking their collision (a
plate can be reached from either side of every shut gate). Seen in runs of the
game: a switch plate changing the Necropolis' gates over, and the pouch found
and opening Banishing Gate #1.

The original and Zilart dungeons added last (Dangruf Wadi,
the Horutoto Ruins, Gusgen Mines, the Maze of Shakhrami, Toraimarai
Canal, Full Moon Fountain, Sea Serpent Grotto, the Boyahda Tree, Dragon's
Aery, Ifrit's Cauldron, Gustav Tunnel, the Labyrinth of Onzozo) and Rabao
pass the build's checks but have not been played. Dangruf Wadi, the
Horutoto Ruins, Gusgen Mines and the Maze of Shakhrami have their doors
(Gusgen's six oak doors open from their levers, each lever its own door
only; the Outer Ruins' Stone Doors open to the touch), their monsters'
drops and their treasure chests, and most of their notorious monsters;
the Horutoto mission gates and Cracked Walls and the quests of the
Strange Apparatuses are not set up.

Doors: `bake_field_doors` ties each area's doors to their models, by the
install's own data where it can and by LandSandBoat's names where entity order
alone names the wrong one (`content/lsb/door-tags.tsv`). A door with an event of
its own stays locked, unless LandSandBoat keeps nobody out of it
(`content/lsb/open-doors.tsv`). Doors that ask for a key, a key item or a
mission in the original and never open here yet: the inner door of Qulun Dome,
the Sahagin door of Sea Serpent Grotto, two Granite Doors of the Temple of
Uggalepih (Uggalepih Key, Cursed Key), the Cermet Door of the Chamber of
Oracles, the Crematory Hatch of Garlaige Citadel, the Iron Door of the Maze of
Shakhrami, a cell of Bostaunieux Oubliette and the two Assault gates of
Caedarva Mire. The other way round, the Heavens Tower's Starway Stairway asks
for no bauble or citizenship, a door of the Phomiuna Aqueducts needs none of its
lamps, the Quicksand Caves' Ornate Doors need no weight and Halvung's lever
gates stand open. ENGINE.

Rabao's five shops sell their LandSandBoat stock. Full Moon Fountain
holds only Windurst 6-1's four Aces (The Moonlit Path's Fenrir Prime and
Windurst 9-2's stand there while wanted, not yet seen in a build). The Cloisters of Tremors, Gales, Storms and Frost are in the
catalog, linked by their zone lines, with no battlefields (the
monsters of Summoner's artifact quests and the avatar trials' primes
stand in them while wanted); they pass
the build's checks but have not been played. The Cloisters of Flames and
Tides are in the catalog the same way, linked to Ifrit's Cauldron and
the Den of Rancor, with only their trials' primes; no build has checked them yet
and they have not been played. Halvung, Mamook and Castle Oztroja [S]
are in the catalog with no field monsters or people (only the warp
points of Halvung and Mamook, and the spots and monsters of the few
quests carried there, stand in them), linked to their neighbours
by their zone lines; no build has checked
them yet and they have not been played. Ve'Lugannon Palace and the
Shrine of Ru'Avitau, the start of the Sky, are in the catalog with
their field monsters (field spawn revision 21) but no people, chests or
doors (only the Shrine's Home Point and the ??? of the Sky gods' chains
stand there), linked to
Ru'Aun Gardens by their zone lines (the Shrine's lines to and from The
Celestial Nexus are left out: the Nexus keeps only its Zilart passages
to and from Ru'Aun Gardens); `viewer --check-areas` passes them over a
staged catalog, no full build has checked them yet and they have not
been played. The ten original Dynamis areas (San d'Oria, Bastok,
Windurst, Jeuno, Beaucedine, Xarcabard, Valkurm, Buburimu, Qufim and
Tavnazia) are in the catalog with their field monsters (field spawn
revision 24) and no people, reached only through their entry markings
(see Endgame); `viewer --check-areas` passes them over a staged
catalog, no full build has checked them yet and they have not been
played. Mount Kamihr (Seekers of Adoulin 4-2 and 4-2-2) is in the
catalog with no people or monsters, reached only by the missions'
passage from Kamihr Drifts' Alpine Trail, which its arrival scene
carries the character back down; `viewer --check-areas` passes it over
a staged catalog, no full build has checked it yet and it has not been
played. The level-99 areas Escha - Zi'Tah, Escha - Ru'Aun, Reisenjima
and the Walk of Echoes are in the catalog (`world_core::level99_areas`,
see Endgame) with their field monsters (field spawn revision 27; none
in the Walk of Echoes) and no people; `viewer --check-areas` passes them
over a staged catalog, no full build has checked them yet and they have
not been played.
Not built yet: the later Adoulin frontier, the ferries and airships.

### Jobs

The jobs are complete to the level-75 kit. Of the spells
learned from level 76 to 99, those of a family the engine already has
work with their own strength: Cure VI, Curaga V, Cura II and III, Holy
II, the tier V nukes, the six -ja spells, Protect V, Regen V and Refresh
II, the eight Helix II (Scholar 99, an engine-authored rise), and the
lower tiers other jobs reach past 75 (Red Mage's tier IV nukes, Raise II,
Regen II, Dark Knight's tier III nukes, Scholar's Raise III and Reraise
III). Every scroll of a spell some job learns only past 75 has a source
in play (a test checks each): their retail vendors where the engine
places them, with LandSandBoat's stock (Brave Ox in Rabao sells Cure VI,
Protect V and Cura II; Ezura-Romazura in Windurst Waters [S], placed for
this, the tier V nukes but Thunder V and the -ja spells but Blizzaja
and Thundaja; the town magic shopkeepers sell their LandSandBoat rows of
these scrolls beside their usual stock, such as Susu's Fire IV and
Blizzard IV and Mazween's Aspir II; Ledericus in Western Adoulin sells
Geomancer's -ra scrolls), the monsters that drop them, or the
engine's magic catalog. The seven whose retail sources the engine lacks
(Legion, Meeble Burrows, Voidwatch, the Goblin Box, the Sparks shop
and Macchi Gazlitah's third stock tier) are sold by the Auction
House at its quest-supply price (four times the item's base sell price,
at least 10 gil, so Holy II and Regen V cost 10 gil) to a main job at
the level it learns the spell (engine policy, not retail): Curaga V,
Holy II, Thunder V, Blizzaja, Thundaja, Cura III
and Regen V. Helix II
needs no scroll: the engine teaches every Helix by Scholar level. Still
missing: the Bard songs past 75 (their saved records need a new revision
first), Blue Magic, the new ninjutsu, and spells with no family yet
(Dispelga, Impact, Meteor, Comet and others). Drain III and Temper II are
job point gifts without a scroll, and the spell catalog is kept by scroll.
Break, Arise, Absorb-Attri and the Boost and Gain spells work; what is learned
of them is in the `.kit` sidecar, because the older spell record is full. The
storms, Klimaform, Distract, Frazzle, Flurry
(I and II), Addle, Gravity II, Haste II, Temper, Enlight and Endark work.
ENGINE: a storm turns the weather for you alone, a companion under Haste II
has Haste's 15 percent, Addle does not slow casting and Gravity II weighs as
Gravity does (`authority/kit_spells.rs`).
ENGINE-AUTHORED: Temper is learned at Red Mage 50 and Paladin 75 (LandSandBoat:
Red Mage 95).
Job traits of all levels are under "Job traits" below.
Of the job abilities learned past 75, Geomancer and Rune Fencer have theirs, Dancer has Divine Waltz II and
Curing Waltz V (the waltz path, potency an engine-authored rise over the
lower tier), and Corsair has Bolter's, Caster's, Tactician's, Allies' and
Avenger's Rolls with LandSandBoat's powers (movement speed, Fast Cast, TP
every 3 s, skillchain damage, Counter; no bust penalty, like the older
rolls). Twenty-five more keep their recasts and effects in one shared record
beside the save (the `.ja99` sidecar; a save without it loads with
nothing on recast), at LandSandBoat's levels, recasts and powers: Spirit
and Soul Jump (Dragoon; Jump's strike on their own recasts, with the
wyvern's attack and TP bonus but not its forced critical hit), Enmity
Douse (the target's enmity toward you falls to the floor), Manawell (the
next spell is free) and Spontaneity (the next spell is instant), both on
the main spell path only, Nether Void (the next Drain or Aspir +50 %),
Blood Rage (+20 % critical hit rate, 30 s, for you only), Brazen Rush
(+100 % double attack falling 10 every 3 s, under the earned-trait melee
rules), Perfect Counter, Inner Strength, Sacrosanctity and Asylum (for you
only), Subtle Sorcery (not its lower enmity), Stymie, Conspirator (its figure
for a small party), Divine Emblem (not its enmity), Palisade, Overkill,
Sengikori (the skillchain, not the magic burst), Futae (one tool, not two),
Issekigan (the parry rate, not its enmity), Fly High, Mana Cede, Astral
Conduit and Grand Pas (the Finishing Moves stay full). The rest are missing,
and `ability_book_tests.rs` names each: they need a status or system the
engine lacks (Unbridled Learning, the new blood pacts LandSandBoat gives no
numbers for, Courser's, Blitzer's, Miser's and Companion's Rolls and others).
Of those whose family exists, Smiting and Restoring Breath, Steady
Wing and Tactical Switch need a pet past level 75,
and the pets have only their level-75 definitions (a master past 75 calls
the pet at 75, an engine bound); Healing Breath IV needs breath tiers the
wyvern does not have; Holy Mist and Blindside would change the blood pact
table bound into the Summoner record; Marcato and Crooked Cards need a mark
in the saved song or roll, which re-derives its power. Restraint, Impetus,
Mana Wall, Saboteur, Double and Triple Shot, Hagakure, Presto and Perpetuance
work (`authority/kit_99.rs`). ENGINE: Restraint raises the weapon skill's base
damage; Mana Wall pays the damage from MP on the tick after the hit, so a hit
above the HP left still knocks out; Double and Triple Shot multiply a landed
shot and use the ammunition for it; Hagakure counts for melee weapon skills
only; Saboteur lengthens the effect but does not strengthen it. Job point gifts apply for the
main job at 99 where the engine models the stat: attack, defence,
accuracy, evasion, magic attack, defence and accuracy, critical hit rate,
double and triple attack, counter, subtle blow, Store TP, zanshin,
recycle, Fast Cast, healing cast time, Elemental Celerity, cure potency,
magic damage, magic burst, skillchain damage, Shield Mastery, guarding, every
magic skill, singing and instrument skill, magic evasion, critical damage and
defence, counter damage, enspell damage, Martial Arts, Dual Wield, Snapshot,
Fencer, song casting time, blood pact delay, the special ability's wait (taken
off once, thirty minutes after its use) and the pets' accuracy, evasion,
attack and defence. The others (weapon skill damage, superior level, Treasure
Hunter, Daken and the rest) are not applied. Of the job point types
`job_points::WIRED` lists those with a rule (107 of 220 with the ones their own
modules read); the others say so, take points only when no working type is left
to raise, and give back what they hold. `retail_merits::UNWIRED` lists eleven
merits without a rule: Diffusion (Blue Magic's own effects have no record for
a companion), Loaded Deck (Random Deal never fails here), Lunge Effect (Swipe
and Lunge always land), Primeval Zeal (no Collimated Fervor), Con Anima and Con
Brio (no source gives a rule) among them. Abilities and
their effects past the older records are in the `.kit` sidecar
(`world_core::job_kit`); a save without it loads with none running. Missing up
to 75: Sange (no Daken). The jug pets are drawn from the `pets.creatures`
registry (`FFXI_PETS`); a build without it draws none. ENGINE: Consume Mana
adds a tenth of the MP as damage after defence, and Accession's longer recast
begins when the spell lands. Relic, mythic and empyrean
weapons are missing; the relic and empyrean weapon skills stay refused,
and a mythic weapon skill opens through Unlocking a Myth or its unlocked
Vigil weapon (Nyzul Isle, below).

### Limit breaks

Rules: `world_core::limit_break`. Maat's five quests (In
Defiant Challenge to Shattering Stars, 50 to 75) and the Nomad Moogle's
five (New Worlds Await to Beyond Infinity, 75 to 99) are carried, with
LandSandBoat's requirements and merit point costs, but as the engine's
own steps, not quest-log rows. Maat speaks in his own scenes from the install (the
quests' offers, reminders and ends, and his fight's), with the engine's page
under them; answering No leaves a quest unaccepted, and talking to him with the
three items gives them to him (ENGINE; the original waits for a trade). The Nomad
Moogle still talks through the engine's dialogue (G), with no cutscene. The
earned level limit is the career's saved rules identity. EXP from 76 to
99 follows LandSandBoat's table; monsters of level 70 or more gain a
level for each level the player stands above 75 (an engine rule), and
from those the Kindred's Crests drop at engine-authored rates.
Shattering Stars' Maat fights are engine-authored approximations (his
HP and damage are the engine's) in Horlais Peak, Waughroon Shrine and
Balga's Dais for nineteen jobs; Puppetmaster, Geomancer and
Rune Fencer have no fight (LandSandBoat lets only the first fifteen jobs
take the quest), so they change job for it. Beyond the Stars' clash and
Dormant Powers Dislodged's egg are narrated in the log. Dormant Powers
asks for one of the five of LandSandBoat's ten items the engine carries
(Magicked Skull, Dhalmel Saliva, Yagudo Caulk, Orcish Axe, Quadav
Backscale), picked from the main job, not drawn. Beyond Infinity's
battlefield is not served: Atori-Tutori is an equipped Tarutaru look
that no monster rig of the orb battlefield table can draw, so the soul
gem's trial is a field fight instead (at main level 95, defeat a monster
that fights at your level or above). Prelude to Puissance and Beyond the
Sun (Maat's Cap) are not carried.

### Monsters that parry

`content/lsb/mob-parry.tsv` (`world_core::monster_parry`; SOURCE/LICENSE
header) names the monster pools LandSandBoat gives a parry rank (its
`mob_pool_mods` CAN_PARRY rows: the Dynamis Vanguard beastmen, rank C).
Only those monsters parry, with that grade's skill at their level, when
they face their attacker in their fight. Every other monster (beasts,
vermin, the field beastmen) has no parry, guard or shield skill and never
parries; Maat keeps his job's defensive skills.

### Magic skills

Healing, Divine, Enhancing, Enfeebling, Elemental and Dark Magic, Ninjutsu,
Singing and Blue Magic (`world_core::magic_skills`; each job's grade and
each spell's skill in `content/lsb/magic-skills.tsv`, SOURCE/LICENSE
header). A finished cast may raise its spell's skill as a landed blow does a
weapon's: the same caps by grade, chance, gain and skill-up rate, against
the foe's level (the caster's own for a friendly spell). The Skills window's
Magic page (F8) lists them; its Defense page lists Evasion with Guard,
Shield and Parrying. The skill is the main
part of a hostile spell's magic accuracy (below). Healing sets what cures restore (below). Enhancing and Singing are
trained and shown but change nothing yet, and gear, merits and job points add nothing to these figures.
Summoning Magic, Geomancy and Handbell stay at the level's cap. Kept beside
the save in `<file>.mgs` (`world_host::magic_skills`); a character from
before starts at four fifths of the caps its job levels give, a level 1 one at
0 (the first candidate gave the full caps, which left nothing to train; its
sidecars are regraded when read).
A spell's MP is spent when the cast ends, as in the original: until then the
MP shown is the MP before it (`State::mana`, `real_magic::set_aside`), for the
player and the party's members alike. An interrupted cast costs no MP and no
recast (`world_core::mp_refund`, ENGINE-AUTHORED), and so does one whose target
is gone when it ends; a ninjutsu tool stays spent. Checked by tests; not
played.

### Monster checks

The words from "Too weak" to "Incredibly tough" come from one rule
(`world_core::check`): the base experience by level difference
(`content/lsb/exp-table.tsv`, LandSandBoat's data), with BG-Wiki's ranges
from level 75. Sight aggro, crystals, seals and weapon points read the same
rule.

The experience of a defeat is the engine's own rule (ENGINE, not the
original's): 100 for an even match, 30 more for each level the monster is
above you and 5 less for each it is below, until it is too weak or the sum
reaches nothing. A notorious monster pays by the same rule, and alter egos
take no share. On top of it, in this order: Corsair's Roll and an experience
ring's Dedication, the Rhapsodies' key items, the experience setting, and
the experience chain (LandSandBoat's table and timers,
`world_core::exp_chain`; even matches and better only).

### Support jobs

ENGINE: a support job works at its own level up to the main job's, not at
half of it, so 99/99 is reached. Its HP and MP still count by half, as the
original's do, and its attributes by the original's support share. Its
abilities, songs, dances, rolls, ninjutsu, set spells and stratagems are open
at that level. The main job's only are the one hour (SP) abilities, those
bought with merits, artifact quests, Geomancer's luopan, and what the
original keeps for it: Composure, both Afflatus, Velocity Shot, Yonin, Innin,
Call Wyvern, Dismiss, Spirit Link and Conspirator. Alter egos keep a support
job of half their level.

### Job traits

A job trait works from the moment its level is reached, from the main job and
from the support job (at the support job's level), with nothing to start and
nowhere to go. Of one trait only the strongest tier counts, whichever job it
comes from. The traits of all 22 jobs with their levels and values are in
`content/lsb/job-trait-book.tsv` (`world_core::trait_book`), LandSandBoat's
table; what set blue magic gives is in `content/lsb/blue-trait-values.tsv`. A
trait joins the same sum as worn gear (`State::gear`), so whatever reads a
piece's bonus reads the trait's too. The Skills window's Traits page (F8)
lists the ones that count now, with the tier, the job and level that give it
and what it does. Alertness, Daken and Cardinal Chant are listed but have no
rule yet.

The level, wait and job of every ability are checked against LandSandBoat's
table (`ability_book_tests.rs`), which was compared with BG-Wiki's job pages.
A one hour ability waits one hour. The saved records keep the older, longer
waits they were made with, and `ability_wait` starts the clock at today's.
Different still: Deploy and Retrieve wait ten seconds for five, Random Deal
fifteen minutes for twenty, Mantra five minutes for ten, and Dismiss has no wait
(five minutes).

The rules a character's jobs bring (traits, abilities, weapon families, the
Bard's and Puppetmaster's rules) also start by themselves, as soon as nothing
stands in the way: a fight, a cast or a battlefield first ends
(`authority/automatic_packs.rs`). A save from before gets them on its first
frame. What has a price of its own keeps it: merit points, scrolls, quests.

Composure is the main Red Mage's: accuracy by level, enhancing magic on
yourself three times as long (thirty minutes at most; every such spell, Haste
II, Flurry, Temper, the Gains and the spikes too), enspell damage
threefold, and spell recasts a quarter longer. Elemental Seal gives the next
elemental, enfeebling or dark spell within a minute 256 magic accuracy.
Afflatus Solace adds a Stoneskin of a quarter of a cure's power, and Afflatus
Misery turns the last damage taken into a stronger Cura. Retaliation answers
two hits in five for three minutes, and slows the stride. Not modelled:
Solace's Holy and bar spell bonuses and Misery's Banish and accuracy bonuses.

### Resting

HP and MP come back every two seconds: 5 on the first pulse and one more on
each after (ENGINE; the original gives MP after twenty seconds and then every
ten). Clear Mind (main or support job, or set blue magic up to rank IV) adds
3 MP a rank, and makes the MP step 2 from rank III, 3 from V and 4 from VI.
Healer's Roll adds to every pulse, and worn "MP recovered while healing" a
fifth of its value.

Alter egos recover with every pulse of the character's rest out of combat, HP
and MP, all of them: what the pulse gives the character, and at least a
thirtieth of their own maximum (ENGINE: LandSandBoat's twentieth every three
seconds, at the engine's pulse). The rest goes on until they are whole too.

A rest can begin during a fight: the weapon is put away, and a hit that lands
ends the rest.

### The Rhapsodies' key items

What Rhapsody in White, Umber, Azure and Crimson do is in
`world_core::rhapsodies` (BG-Wiki's facts): 30 % more experience and limit
points each for won fights, twice the combat and magic skill (White, Crimson
again), Home Point and Survival Guide warps for a fifth, cheaper support in
the Field Manuals and Grounds Tomes, a fourth and fifth alter ego and more of
the Curio Vendor Moogles' stock. Emerald to Ochre have their share there too,
but the story does not reach them yet. Not there: the shorter waits and lower
prices of Dynamis, Assault, Salvage, Einherjar and the Zeni monsters (Azure),
and alter egos in the limit break fights (Umber).

### Spell damage and healing

Elemental Magic has LandSandBoat's MP costs, cast times and recasts
(`content/lsb/elemental-costs.tsv`, `world_core::spell_power::cost`), the
recasts at 120 % of its figures (ENGINE-AUTHORED, `RECAST_PERCENT`).

The player's attack and healing spells follow BG-Wiki's Magic Damage and
Cure Formula pages (`world_core::spell_power`; the numbers of each spell in
`content/lsb/spell-power.tsv`, SOURCE/LICENSE header). Elemental and ancient
magic: a base plus the caster's INT over the target's, by bands. Banish and
Holy: the same with MND and an inflection point. Cure and Cura: MND / 2 +
VIT / 4 + Healing Magic skill, through each spell's soft caps; Curaga: the
older 3 MND + VIT + 3 x (skill / 5). Magic Attack Bonus, merits, Rapture
and Divine Seal apply on top. ENGINE: a
monster's INT and MND come from its level, not its family. Drain, Aspir, Dia, Bio, helixes, ninjutsu and Blue Magic keep their
authored amounts, and so do the spells of party members, pets and monsters.
Checked by tests; not played.

### Resistance, bursts, day and weather

The player's hostile spells (black, white and dark magic, helixes, ninjutsu
and Blue Magic) land by the original's rules (`world_core::magic_hit`, after
BG-Wiki's Resist, Magic Burst and Magic Damage pages and LandSandBoat's
figures). Magic accuracy is the caster's skill, the INT or MND lead, the
spell's own bonus (`content/lsb/spell-resist.tsv`), gifts and songs; magic
evasion is a C grade at the monster's level, 4 more for each level it is
above the caster, times its rank for the element or the status. The hit rate
is 50 in 100 at equal figures, from 5 to 95, and is rolled up to three times:
full strength, a half, a quarter, an eighth. An attack spell is never
resisted outright; a status is, past its own worst state. Dia's and Bio's
effect always lands.

- Ranks: LandSandBoat's resistance set of each monster
  (`content/lsb/monster-resist.tsv`): -3 weak to 11 strong, 8 elements and 8
  statuses. From rank 4 on, damage is halved once more. Field and Dynamis
  monsters have them; the campaign's
  own, called, quest and battlefield monsters count as rank 0.
- Magic burst: 1.25, 0.1 for each skillchain in a row (up to 5) and 0 to 1.5
  by the monster's rank, which the open skillchain lowers by one: 2.2 times
  on an ordinary monster after two weapon skills. It adds 100 magic accuracy.
  Black Mage's and Scholar's burst gifts and Black Mage's job points add
  theirs. The window is the original's 10
  seconds, or 3 to 30 by the Magic burst window setting.
- Day and weather: one cast in three, and every helix, takes 10 in 100 more
  or less for the day, 10 for a weather and 25 for its double, at most 40
  more; the hit rate takes 5 or 10 the same way.

ENGINE: what was a chance in 100 before (songs, rolls, enspell marks,
merits) counts as that much magic accuracy, and a status rolls in hundredths.
Not done: staves and obis, a day's or weather's part in cures, magic bursts
of helixes, ninjutsu and Blue Magic, the notorious monsters' falling damage
from repeated nukes. Enspells, and the spells of party members, pets and
monsters, keep the older rule by level. Checked by tests; not played.

### Monsters' regen and rest

`content/lsb/mob-regen.tsv`
(`world_core::monster_regen`; SOURCE/LICENSE header) names the
monsters LandSandBoat gives a regen that the engine carries, from its
`mob_pool_mods` REGEN rows and the REGEN a mob script or family mixin
sets on every spawn: Al'Taieu's Ul'hpemde and Om'hpemde (10), Ul'yovra
and Om'yovra (50), Jailer of Love (260, cut once nine Qn'xzomit and
nine Qn'hpemde have fallen since he last fell) and Absolute Virtue
(his base 250), Kirin (50), Nunyunuwi (100), Wuur the Sandcomber (35),
Novv the Whitehearted (50), Megalobugard (55), the notorious Mountain
Worm (1 percent of its HP), Shii (20), Shikigami Weapon (5), Ifrit's
Cauldron's Vouivre (50), the five Ark Angels (12 each), Bahamut (50)
and the palace Ix'aern's white mage Qn'aern (3; LandSandBoat's
`Qnaern_whm` spawn). The table's `when` column carries the regen a
script sets under a condition the engine knows: Fraelissa (25 from
Vana'diel hour 4 to 20), Leshonki (160) and Sabotender Mariachi (50)
from hour 6 to 18, as they roam and fight; Sabotender Bailarina (30,
hours 6 to 18) and Emergent Elm (100, all but night and midnight), set
in their fight only and kept as the fight last set them when they leave
it; and Absolute Virtue's 125 more for each kind of Jailer of Love's
minions (Qn'xzomit, Qn'hpemde) of which nine fell before his last fall
(LandSandBoat reads his counts when Virtue spawns). A monster regains
its regen every 3 seconds on the world's beat, in a fight or out of
one. Every monster out of its fight rests as
LandSandBoat's do: it keeps the HP it had, regains a tenth of its most
HP 10 seconds after it left the fight and every 10 seconds after, and
fights again with the HP it has then (before, a monster was whole at
its next fight); a monster that fell is whole when it stands again. The
record is session state, never saved: a restore or a new area forgets
a rest under way and a regen cut's count, and such a monster is whole
at its next fight. No table or save identity changes. ENGINE-AUTHORED:
a flat regen is scaled by the session's enemy (or notorious) HP rate
the fight adopted, so it keeps its share of the HP the session chose;
the engine's monster HP is its own level profile, not LandSandBoat's,
so a flat regen weighs differently against it (Jailer of Love's 260
every 3 seconds is about 4.3 percent of the 6,000 HP his round holds at
a 100 percent rate, so he is hard to wear down before the cut). The
engine counts the minions that fell; LandSandBoat also counts those
Jailer of Love's own fall sends away. Not carried: Celphie's 40 after
its Hundred Fists wears (the engine's field monsters use no two-hour
ability), Absolute Virtue's 2 more or less for each elemental spell cast
on it, conditional regen of monsters the engine does not stage
(Fradubio, Rose Garden, Voluptuous Vilma, King Vinegarroon,
Aspidochelone, Tartaruga Gigante, Aries, Sarameya, Tinnin, Shen and
others), the Coralline and Nightmare Uragnites' regen in their shell
and the Ameretats' inside their spawn area (the engine has neither the
shell nor the area), LandSandBoat's `NO_REST` monsters and the rest's TP loss.

### Items

A new campaign character wears its race's starter clothes (body, hands,
legs and feet), carries its job's starting items and, when its nation is
the race's home, the nation's ring, as LandSandBoat's character creation
gives them: Warrior the Onion Sword, Monk the White Belt, White Mage the
Onion Rod and a Scroll of Cure, Black Mage the Onion Staff and a Scroll
of Stone, Red Mage the Onion Dagger and a Scroll of Dia, Thief the Onion
Knife. The other jobs have none. Each comes once: the engine's own kit
(an equipped weapon for every job, and the Cure and Stone scrolls) is not
doubled. ENGINE: a Red Mage still fights with the engine's Onion Sword
and a Thief with its Onion Dagger (the companions' balance is built on
those), the new daggers beside them; the scrolls are the ordinary ones,
not LandSandBoat's Rare/Ex copies, and the Scroll of Dia comes only in a
campaign that has adopted control magic. The clothes, the belt, the rings and the
Onion Knife are kept beside the save (the `.extras` file). Not given: the
nation's map key item and the job gesture key items. A character made
before this keeps the bag it had; the clothes are not handed out later.
The race lock of the starter pieces is not enforced (no one else can get
them).

Food and potions are kept in the crafting satchel; they are crafted or
bought from the Curio Vendor Moogles of the three ports (Port San d'Oria,
Port Bastok, Port Windurst; `content/lsb/curio-stock.tsv`), who open for
business with the Rhapsody in White and also sell quivers, bolt and bullet
pouches, toolbags, scrolls, treasure keys and an Instant Reraise; each row
asks for a Rhapsody of its own, and only White, Umber, Azure and Crimson are
given so far. LandSandBoat gives no recipe for the containers.

**Usable items.** Every held item LandSandBoat scripts, food aside
(`content/lsb/item-uses.tsv`, `world_core::item_uses`), is used from the item
list, `/item`, a macro or the hotbar: potions that raise an attribute or a
maximum, reraisers, drinks, powders and oils, containers (which open into what
they hold), fireworks and the like. A use takes its casting time; walking
breaks it off and nothing is spent; a use without effect is refused. A worn
piece with an enchantment is used the same way after its wait since it was
put on; its charges and its reuse time are kept beside the save (`.uses`),
and the item window shows both. ENGINE: a reuse time longer than an hour is
one Vana'diel day of play. Not usable: costume items and pieces, the Muting
Potion, Hallowed Water, Dawn Mulsum, the Zoolater Hat, the Melt Baselard and
the Enlight weapons (Hallowed, Sacred); Instant Retrace is not in the game.

A meal shows no status icon, and every race can eat raw fish and meat.

### Monsters

Creatures whose bodies never walk (worms and the like) hold their ground
when engaged; they do not yet cast at a target that moves out of reach.

Action routines now play six more scheduler ops, checked by unit tests
and an offscreen capture, not in a window. Knockback (op 0x5E) pushes
the drawn body of an action's target away from its user, or pulls it
in, and eases it back to where the host keeps it (ENGINE-AUTHORED
return; the host moves no one): explicit pushes always, and a monster
TP move by the knockback level LandSandBoat gives the move (other
actions have no level, as the host sends none). The pushed body does
not yet play its `bb0?`/`bf0?` clip and is not set back on the ground
while displaced. Op 0x85 ends a named running routine on the same pair
of actors (its later effects and sounds never come due). In events,
ops 0xA5, 0xA4, 0x8C and 0x79 choose a creature body's walk, run, idle
and battle-stance clips, op 0xBA keeps a creature body's motion while
locked, and op 0xA3 hides or shows a character body's weapon slots;
a monster form's props (slots 3 and up) are not drawn separately, a
character body's own motion lock is not applied, and op 0xB0 (which
stops a type-6 object, which the engine does not have) is only
counted. Field monster bodies keep their four cached clips, so a form
change there does not switch their families.

The field Aerns LandSandBoat raises (its Aern family
mixin, `mixins/families/aern.lua`: Al'Taieu's Ul'aern and Om'aern, the
Grand Palace of Hu'Xzoi's Eo'aern and The Garden of Ru'Hmet's Aw'aern,
259 field spawns) rise again: `content/lsb/mob-reraise.tsv` names them
by zone and field spawn name with their rule (one rise, four falls in
ten, full HP, 12 seconds later; `world_core::field_reraise`). A rising
fall pays its EXP and no drop (as LandSandBoat); 12 seconds later the
Aern stands where it fell (within the roam leash of its home, else at
its home) and is set on the character; its next fall is for good, with
its ordinary respawn. No field spawn revision or save change: the table
keys on the field spawn rows' zone and name, and the count of rises is
session state, never saved. Engine choices (ENGINE-AUTHORED): a rising
fall fires no other defeat rule (no seal, no count for a regime or
quest, no Sea call: an Aw'aern's rising fall neither stirs the Garden's
??? nor calls the dragoon Ix'aern, as a Limbus sector's rising fall);
a restore or a new area forgets a rise under way, and that Aern stays
down for its ordinary respawn; one the engine's admission rules refuse
(the character fallen or out of reach) stands without fighting. As it
rises it cannot act for 3 seconds (LandSandBoat's `stun(3000)`): no
swing, move, TP move or spell (`monster_reraise::STUN_TICKS`, session
state, never saved); the same holds for every risen monster (the
Garden's Ix'aern and Limbus's Aerns too).
The Garden of Ru'Hmet's called Ix'aern (`Ixaern_DRK.lua` at the same
commit, a behaviour reference) uses the same rule from
`world_core::sea::reraise`: nine falls in ten raise him where he fell,
at full HP, 9 seconds later, set on the character; a rising fall pays
its EXP and no drop and he stays called, so his Deed of Moderation (or
Vice of Avarice) drops only at his last fall. LandSandBoat sets no
limit; ENGINE-AUTHORED: at most 99 rises a call, the reraise rule's
bound (`monster_reraise::MAX_TIMES`; his 100th fall is his last, and 99
rises in a row come about one call in 34,000). He cannot act for 3
seconds as he rises.
Monsters' pets: `content/lsb/mob-pets.tsv` (LandSandBoat's
`mob_pets.sql` and the masters' pools, SOURCE/LICENSE header) names
each master and its pet by owned monster id, with the pet's fate from
the master's main job as LandSandBoat's mob death runs it: a summoner's
pet falls with its master (on any fall, a rising one too), and any
other pet fights on and leaves without a fall once it is out of its
fight while its master is down (LandSandBoat despawns a disengaged pet
of a dead master). A falling pet that fights the character ends that
fight fallen and pays nothing: no EXP, no win counted, no drop, no
defeat rule (`authority::monster_pet_actions`; LandSandBoat gives
Limbus monsters no EXP and the pets no drops). The table names Limbus's
carried masters: the Northern Tower's Telchines Dragoon, Kindred
Summoner and three Cryptonberry Designators, Central Temenos 3rd
Floor's Pee Qoho the Python and Grognard Impaler, the Basement's six
master Aerns and CS Apollyon's Grognard Impaler and Dee Wapa the
Desolator; a Limbus pet gone counts for its run without its
rules, and a reserve pet may be called again when its risen master
fights. (The three `mob_pets.sql` rows of LandSandBoat's second
Basement Aern set, `Temenos_Aern_II`, are left out: no sector script
stands that set.) Other masters call their pets themselves: the table's
`call` column (`FIRST/AGAIN[xMOST][@HPP]`, from LandSandBoat's scripts
and job skills) says how many seconds into the master's fight with the
character it calls first (0: as it engages), how many seconds after its
last call it calls again while one of its pets is not up, how many
calls a fight it makes at most, and at or below what percent of its HP
it may call; each call stands its first pet that is
not up beside it, set on the character. A wave call
(`FIRST/AGAINxMOSTwSIZE`) stands SIZE pets at each call instead, the
master's next wave of its rows in table order, whether or not the
earlier ones stand; a follow-up call (`then:AFTER/AGAIN:COUNTS` rows,
after the master's call rows) comes once the call rule has made its
most calls, AFTER seconds after the last and every AGAIN seconds, and
stands so many of its follow-up pets not up as COUNTS gives for how many
of them stand (a range is drawn). Such a pet is a quest monster
(`content/lsb/quest-spawns.tsv`, caller `pet`; its look an entity row of
the monster model table) that joins the area unseen beside its master
once nothing fights (or with its master, as the master joins), and a
save sends it away with the other called monsters. Central Temenos's
4th Floor's Koo Buzu the Theomanic, a Limbus monster a crate rouses, is
such a master: his Yagudo's Elemental joins with him by the crate that
roused him, and he calls it as a field summoner does (as he engages,
again 70 seconds after while it is not up; it falls with him). Jailer
of Love (Al'Taieu) calls his 27 minions so, as LandSandBoat's script
does: a wave of three 150 seconds into his fight and every 150 seconds
after, eight waves (Qn'xzomit, Qn'hpemde, Ru'phuabo, twice, then
Qn'xzomit and Qn'hpemde), then, 300 seconds after the last wave and
every 150 seconds, his Ru'phuabo by how many of the nine stand (three
while none or three do, one to three while one does, one while two do,
none while more do); all fall with him, paying nothing. His regen (260
HP every 3 seconds) ends once nine Qn'xzomit and nine Qn'hpemde have
fallen (see Monsters' regen below). Not carried: his magic damage
taken mods (the engine has none to cut), the minions' own skills and moves (the Qn'hpemde's open mouth) and his
Astral Flow's call on them. ENGINE-AUTHORED: his minions stand beside
him at once (LandSandBoat: 4 m from him after a 3-second cast; the
follow-up Ru'phuabo beside the character), and the draw of one to three
is the engine's. The masters: La'Loff Amphitheater's Ark Angel MR (her Tiger,
Call Beast as she engages, again 70 seconds after while she has none)
and Ark Angel GK (his Wyvern, on its own look 780; Call Wyvern as he
engages, again a minute after), both pets staying and neither a
condition of the battlefield's win; Jailer of Justice (his six Qn'xzomit,
one as he engages and one a minute after while one is not up, staying);
and the 64 Detectors of Ve'Lugannon Palace (each its Caretaker 15
seconds into its fight, again 15 seconds after the last, five a fight;
a Caretaker falls with its Detector, paying nothing). The opponents the
engine stages itself whose LandSandBoat pets exist call them by the
field masters' rules for their jobs: Calm Before the Storm's summoner
Cryptonberry Assassin (its Tonberry's Elemental, which falls with it and
leaves with the battlefield once it is won or lost), Newton Movalpolos's
Goblin Foreman (its Goblin's Bat), Bhaflau Thickets' Mamool Ja Stabler
(its Mamool Ja's Raptor) and Den of Rancor's Tonberry Beleaguerer (its
Tonberry's Elemental), each pet a `pet` quest monster on the ordinary
field level profile with LandSandBoat's look. Head Wind (Boneyard Gully,
5-3 Ulmia's path) is won once Shikaree Z, Y and X have fallen, as
LandSandBoat's battlefield script has it: Shikaree Z's Wyvern and
Shikaree X's Rabbit, still staged with the battlefield (the area's
population is unchanged), stay hidden until their masters call them
(Shikaree Z hers as she engages, once; Shikaree X hers as she engages,
again 15 seconds after her last call while it is not up, woken afresh),
and their falls are recorded nowhere. Records saved under the earlier
rule, when the pets had to fall too, load unchanged (the BCF2 layout is
the same): one whose three Shikaree had fallen while a pet stood is won
at its first tick (`cop_actions::settle_won`), and one with a pet's
defeat recorded stays open, its Shikaree still to fall (checked by
world-core tests and by world-host tests that write such a save to disk
and Continue it). ENGINE-AUTHORED: Head Wind's pets stand where the
battlefield stages them, 20 to 25 m from their masters (moving them
would change the area's saved population), and a call sets a pet on
the character only while the character stands within its home range
(16 m); beyond it, the called pet waits standing as any hostile does
(LandSandBoat's pets come at their master). Kirin (The Shrine of
Ru'Avitau, a monster of the Sky) calls his four gods by the call rule
(they are no pets in LandSandBoat: its Kirin.lua spawns one every three
minutes of his fight, each once, and despawns them as he dies): Genbu,
Seiryu, Byakko and Suzaku, `pet` quest monsters on the notorious level
profile with the Sky gods' looks, one three minutes into his fight and
again every three minutes, four at most, each falling with him, paying
nothing. ENGINE-AUTHORED: they come in that order (LandSandBoat: at
random among those not yet called), and a god that fell may be called
again in place of a later one once its body is back. The field
masters the engine places, a generated block of the table
(`scripts/field-pets.py`, from LandSandBoat's `mob_pets.sql`, spawn
points, groups, pools and spell lists at a1f2e77d): 373 beastmasters
(Goblin, Gigas, Vanguard, Kindred, Mamool Ja and Aern; Call Beast as
they engage, again 70 seconds after while their pet is not up; the pet
stays), 283 summoners (Yagudo, Tonberry, Demon, Vanguard, Kindred,
Lamia and Aern; their summoning spell likewise, LandSandBoat's 70-second
magic cool-down; the pet falls with its master) and 72 dragoons with
LandSandBoat's job special (the Kindred and the Dynamis Vanguard, Davoi's
Steelbiter Gudrud and Sea Serpent Grotto's Sahagin; Call Wyvern once a
fight at half their HP or below; the wyvern stays). Their 728 pets are
quest monsters on the ordinary field level profile at the top of
LandSandBoat's pet level range (at most 75), with LandSandBoat's names
and looks (each look the rig of the monster model table's row on it;
the Dynamis wyverns' look 761 on its own row, `monster_models probe`:
owned, the converted rig of look 780). Every area with a called pet
keeps room for its plan's population, all its field spawns and all its
quest monsters at once, 16 actors under the bound of 512 (checked by a
test; no area needed to leave a pet out). A pet that falls
to the character pays as any called monster (its level profile's EXP,
its LandSandBoat drop list) and may be called again once its body is
back. No save change: the links are tables and the calls, the falls
not yet answered and the pets called are session state. Engine choices
(ENGINE-AUTHORED): the pet falls one tick (1/60 s) after its master; a
summoner's pet that stands but does not fight leaves at once without a
fall; a master calls only in its fight with the character, counting
from its engagement (LandSandBoat's beastmasters also call while they
roam, so Ark Angel MR's Tiger would stand before the fight), and its
next call from its last; a called pet stands within 4.5 m of its
master (within its roam leash of where it joined); a master out of its
fight ends its call (a falling pet leaves at once, a staying one once
out of its own fight); the pets of a Zilart or Promathia battlefield's
opponent leave at once, paying nothing, when the battlefield is won or
lost; the staged opponents' pets take the field masters' call rules and
the field level profile; Jailer of
Justice's five Qn'xzomit past the first (LandSandBoat's script spawns
them for five minutes, with no pet link) are taken as his pets; the
field beastmasters and summoners call only in their fight (LandSandBoat's
also call while they roam, so their pets stand before the fight there);
a field dragoon calls at half its HP, once a fight (LandSandBoat's job
special picks 40 to 60 percent at random, and its two-hour cool-down
carries over to the dragoon's next fight); a field master's pet takes
the ordinary field level profile whole (LandSandBoat gives a monster's
pet 30 percent of the HP it computes); a pet that no floor within 6 m
of its master bears as it joins stays out of the area until the next
arrival, and its master calls nothing. Astral
Flow's avatars are no pets (LandSandBoat spawns them apart) and are not
linked. Not carried: Ark Angel MR's other pet (LandSandBoat's script
leaves her Mandragora out), 43 of
the 771 field masters `mob_pets.sql` names among the engine's field
spawns (34 dragoons LandSandBoat never has call their wyverns, having no
job special: the Sea's Aerns' Wynav, Arrapago Reef's and Caedarva
Mire's Draugar and Bhaflau Thickets' Mamool Ja; three summoners with no
summoning spell: two Lamie Bellydancers and the Yagudo Prioress; six
Escha - Zi'Tah rows, LandSandBoat's Eschan Ilaerns at a1f2e77d, whose
ids name other monsters in the engine's field spawns), the staged
Mamool Ja Pikeman's wyvern (a dragoon without the job special, as the
field ones) and Chaa Paqa the Profound's elemental (The Saintly
Invitation is a battle group whose room policy confines exactly its four
members).
A bomb's Self-Destruct kills it: everyone within 10 yalms of it takes a
third of the HP it had left as fire damage (ENGINE: the game's own figures;
LandSandBoat's are higher), lowered by a resist roll, Barfire, fire
resistance, Shell and magic defence, and the fight pays experience and drops
as any other. Bomb clusters do not use theirs yet.
Every family's TP moves play their original effect and the monster's own
motion (a few models the engine cannot fit a move's motion to, as some of
the younger Quadav, play the effect alone). Outside thirteen families their
strength is the engine's estimate from LandSandBoat's data, and a status the
engine does not have (Doom, Flash, Elegy and others) is left out. Slow, Weight,
Plague, Curse, Terror, Amnesia, Charm and Max HP Down act on the player
(`world_core::authority::ailment_actions`): Erase, Viruna, Cursna and Holy
Water end those LandSandBoat lets them; Charm holds its victim still for at
most 15 seconds (ENGINE: there is no party to turn on). Only
field and quest monsters use them (an area plan's own camp monster is the
field monster of its name, `world_core::field_spawns::kin`, for its TP
moves, drops, crystals, training regimes, patrols and caskets; its body
size and its resistance to elements are still the default ones); a mission battlefield's
opponents outside the thirteen families still use none. The Promathia and Aht
Urhgan fields and dungeons, Castle Zvahl, The Sanctuary of Zi'Tah and the
other mission areas now hold LandSandBoat's field monsters, but not the
species whose models do not convert (about 440 spawns, among them Aht
Urhgan's Fomors, Jnun, Ephramadian Shades and Fallen Imperials), and
Riverne - Site #B01 still holds its mission actors only. Assembled looks now convert: a
model file with parts but no rig of its own (the Mamool Ja, Lamiae,
Merrows, Trolls and Qutrubs, the Ghrah and the automatons) is drawn on
the rig of the base model it names, with the base's motions; the monster
model table holds 31 such field species, the Mamool Ja's own look and A
Crystalline Prophecy's five Seed monsters. Field spawn revision 20
places their spawns: 429 in all, 196 in Wajaom Woodlands, Bhaflau
Thickets, Arrapago Reef, Mount Zhayolm and Caedarva Mire, 16 Bog Bodies
in Abyssea - Tahrongi and 217 Ghrah in the Grand Palace of Hu'Xzoi and
The Garden of Ru'Hmet; saves made in those areas are grown at start-up.
Halvung and Mamook, new in the catalog, have no field monsters yet.
Field spawn revision 21 places the Sky's: 219 in Ve'Lugannon Palace
and 272 in The Shrine of Ru'Avitau (LandSandBoat's spawns, levels
capped at 75, with the timed notorious monsters Zipacna and Faust; the
Ornamental and Mystic Weapons on their own owned models, new in the
monster model table); saves made there are grown at start-up. The
three Sky areas'
field monsters drop their LandSandBoat drop lists. Ru'Aun Gardens has
held its field monsters since revision 18; revision 22 adds its lottery
notorious monster Despot with its sixteen placeholder Groundskeepers
(any placeholder's respawn draws him at 5 %, at most once per two
hours; all sixteen stay down while he is up, where LandSandBoat holds
only the one he replaced), and saves made there are grown at start-up.
Field spawn revision 23 fills the Sea: Al'Taieu, which held
its mission actors only, takes 225 of LandSandBoat's spawns (its Aern and
Xzomit), and the Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet add
their Aern (92 and 63) to their Ghrah; saves made there are grown at
start-up. Every field Aern is drawn on one owned Aern look (1367), an
engine-authored choice: LandSandBoat gives each job its own look
(1368-1377), whose files have no `at00` strike (they now convert with a
strike fit, below; the field Aern have not been moved to them).
Field spawn revision 25 places the species whose looks convert since
their engine-authored fits: 78 Phuabo, Hpemde and Yovra (the Yovra
timed notorious monsters) in Al'Taieu, 101 Euvhi and Zdei in the Grand
Palace of Hu'Xzoi, 116 Euvhi, Zdei and Qn'zdei (timed) in The Garden of
Ru'Hmet, 64 Detectors (and one more Enkidu) in Ve'Lugannon Palace and 16
Defenders and Mother Globe (timed) in The Shrine of Ru'Avitau, by the
same survey (every earlier row unchanged); saves made in those five
areas are grown at start-up. Field spawn revision 28 places what the
survey's old bound of 288 ordinary spawns an area left out: 119 in
Al'Taieu (its nine Aw'euvhi, 33 Om'phuabo and 77 Hpemde), 116 Euvhi and
Zdei in The Garden of Ru'Hmet and 14 Defenders in The Shrine of
Ru'Avitau (every earlier row unchanged; saves made there are grown at
start-up). The bound came from the area's actor bound of 384; the area
bound is now 512 actors and the survey's ordinary bound 448. Al'Taieu
(436 actors) and the Garden (426) pass 384: the per-actor save rows
beyond 384 go to a second actor extension record (AXT2, save167 in a
journal149), written only for such a population, so every other save
keeps its version and bytes, and a build before revision 28 refuses
such a save. Field spawn revision 29 brings out 83 notorious monsters whose
timer or lottery LandSandBoat keeps in a script instead of its tables
(`content/lsb/mob-scripted-nms.tsv`): Tococo, Bedrock Barry, Numbing Norman,
Duke Decapod, Meteormauler Zhagtegg, Morbolger, Serket, Simurgh and others,
in 46 areas, at LandSandBoat's points, levels (75 at most), drops and
timers (a day at most; the mean of a random one). Each stands at one of its
points and comes back there. A lottery with several placeholders draws from
its first one only; five whose placeholders the engine does not have stand
on their cooldown instead (ENGINE). Field spawn revision 30 adds 93 more in
the same table: those LandSandBoat brings out in a weather (Bayawak, Dosetsu
Tree, Habrok, Toxic Tamlyn, Odqan, Elel), under a full or new moon (Haty,
Bendigeit Vran) or at night (Gusgen Mines' six ghosts), the beastmen kings
and their heirs, Jormungand, Xolotl, King Arthro, the Leshies, Snow Maiden
and Father Frost. Those whose trigger the engine does not serve (another
monster's fall, or no script in LandSandBoat) stand on a two-hour timer, and
one off the owned floor stands on the nearest within 12 metres (ENGINE).
Tzee Xicu the Manifest borrows the Yagudo Avatar's look. Their scripts' special behaviour
(added poison, called pets, immunities) is not there. Field spawn revision 31
adds Ambusher Antlion (on the other antlions' look: its own lies under the
ground while it waits) and the second Carnero and Leaping Lizzy, each on her
twin's placeholder: one draw picks one of the two, and neither comes while
the other is up or cooling. How often notorious monsters come up is a setting
(`area_combat::NmSpawns`; Standard and Fast are ENGINE): Retail keeps
LandSandBoat's waits and chances, Standard caps the waits at two hours and
adds a lottery's chance again for every miss, Fast halves the one and doubles
the other. The misses are saved in the population record (its tag then reads
APC3, which a build before this one refuses). The waits of an area left
behind run on by the world clock. Left out: Biast (no floor), Imdugud
(Riverne - Site #B01 is a battle arena without field monsters), and
Satiator (no rig; Khimaira has since come on a stand-in body); monsters drawn as an equipped
character (Eba, Lugh, Ethniu, the Lamie and others); the opponents of quests,
missions and battlefields; and Abyssea's light-called and the item-level
monsters, which have no level or drops in LandSandBoat's rows. The ???'s and
the Voidwalkers are called monsters (above). Saves made in those areas are
grown at start-up. Four of Al'Taieu's and the Garden's LandSandBoat spawns
have no owned entity row and five no owned floor. The looks convert as hostile
rigs (monster model table rows `lsb-model:<model>`), with engine-authored
fits that pick clips the owned files hold (`asset_cache::creature::Fit`):
- The Phuabo and Hpemde (1154, 1151) burrow: in their files the idle
  and move bodies lie under the ground. They take the same files' surfaced
  stance (`1dl0`, `1un0`) and never burrow. The surfaced Hpemde is exactly
  the Qn'hpemde's rig (1152).
- The Euvhi (526), the per-job Aern (1368-1377) and the spheres (314, 315)
  have no `at00`; each strikes with its own first full-rig attack clip.
- The Yovra (1148, 1149) attack only with ten-bone layers; they strike
  with their battle stance (no swing) and never walk.
- The Zdei and Jailer of Temperance files (1157, 1158) hold two identical
  skeleton records; they are drawn on the first.

The Euvhi, Zdei and Hpemde have no death clip the engine reads (`dd00`),
so they vanish when defeated. The Sea's placed monsters drop their
LandSandBoat drop lists (their organs, chips and tissue are bag items). The
Mamool Ja, Lamiae, Merrows and Ghrah have no death clip the engine
reads (their bases carry `dd00`/`dd10`), so they vanish when defeated, as
the Gargouilles do. Two assembled looks stand on NPC bases with no
strike or death clip and do not convert (Mamool Ja Infiltrators and
Zenists, Hilltroll Monks and Puppetmasters; 16 spawns). A few other
species have no model the converter accepts, some
new species play their TP moves without body motions, and some frontier
areas have more spawns than the per-area bound. Seekers of Adoulin
frontier monsters are capped at level 75 for now.
Field spawn revision 26 grows six Abyssea areas by the species whose
looks convert now, by the same survey (every earlier row unchanged):
137 in Abyssea - Konschtat (among them the Mesa Wivre and Deep Eyes),
144 in Tahrongi (the Canyon Efts), 2 in La Theine, 97 in Attohwa (the
Gullycampa and Ignis Eruca, and Tunga, timed), 73 in Altepa (Ouzelum,
timed) and 85 in Grauberg (Melo Melo, timed), with their LandSandBoat
drop lists; their drops and key items reach the notorious monsters of
five area quests (Story). Saves made in those six areas are grown at
start-up. The survey left 359 of their LandSandBoat spawns out for want
of a converted look and 22 for want of owned floor.
Field spawn revision 27 gives the level-99 areas their LandSandBoat
spawns, by the same survey (no earlier row changes): 288 in Escha -
Zi'Tah (the survey's bound), 156 in Escha - Ru'Aun and 297 in Reisenjima
(13 of them its Thunder and Water Elementals, out in their weather),
with eighteen new looks. LandSandBoat's levels (50 to 126) are bound at
75, the convention of every field spawn; those of 70 and above rise
with a character past 75 (`world_core::post75::scaled_level`), so Escha
- Zi'Tah's lower bands (50 to 69) keep their levels. Saves made in those
areas are grown at start-up. Left out: 188 spawns whose LandSandBoat id
has no owned entity row (most of Escha - Ru'Aun's: newer than this
client), 8 for want of owned floor; their drop lists are not carried.

### Endgame

The level-75 endgame (Dynamis, Limbus, Sky, Sea, Einherjar,
Salvage) and the level-99 endgame (item levels, Escha, Ambuscade) are
mostly missing. The level-99 areas (`world_core::level99_areas`;
LandSandBoat's Confluence and Veridical Conflux scripts as a behaviour
reference, their places and arrivals as data; not played): Qufim
Island's Undulating Confluence (65, once Rhapsodies of Vana'diel has
reached Set Free) leads to Escha - Zi'Tah and Misareaux Coast's (14) to
Escha - Ru'Aun; each area's own Confluence (4, 1) leads back; only the
answer that takes the way carries the character. The Walk of Echoes'
Veridical Conflux (3, answer 99) leads to Grauberg [S]; Grauberg [S]'s
Veridical Conflux leads in at once (an engine choice: LandSandBoat
scripts no way into the Walk of Echoes outside missions). LandSandBoat
scripts no way into Reisenjima at all: here a Shattered Telepoint
(Konschtat Highlands, La Theine Plateau, Tahrongi Canyon) carries a
character there once A Land After Time is done, and its Ethereal
Ingress #1 back to La Theine Plateau's telepoint (engine choices). The
Walk's other Veridical Conflux (toward Xarcabard [S]) stands in a part
of the area its arrival does not walk to and is not placed. Not served:
the Eschan Portals and the other Ethereal Ingresses (a portal network
whose destinations are the client event's own, event 9100, not
LandSandBoat's data, paid in Escha Silt, which the engine does not
have), the Geas Fete notorious monsters and their pop items, the
Ethereal and Eschan Droplets, Vorseals and the Escha sparks and silt
exchanges. Dynamis (`world_core::dynamis`, LandSandBoat's
`globals/dynamis.lua` as a behaviour reference, its entry, exit and time
tables as data; not played):
- Entry follows LandSandBoat's Prismatic Hourglass flow (a key item
  kept for good; its Timeless and Perpetual Hourglass items only appear
  as a refund and event parameters, and are not served): arriving in
  Xarcabard at nation
  rank 6 and main level 65 opens the way, a nation city's Trail Markings
  then hand over the Vial of Shrouded Sand, and Lootblox (Davoi),
  Haggleblix (Beadeaux) or Antiqix (Castle Oztroja) sells the Prismatic
  Hourglass for 50,000 gil from a menu (they stand as figures). With the
  hourglass and main level 65, an area's Trail Markings or Hieroglyphics
  carry you in at LandSandBoat's entry point. The progress (the unlock,
  the vial, the hourglass, the areas visited and won) is kept beside the
  save in a `.dynamis` sidecar; older saves load with none.
- Inside, 60 minutes run, with LandSandBoat's warnings at 10 and 5
  minutes, 1 minute, 30 and 10 seconds; when they run out you are sent
  out to the area's exit point, and the Somnial Threshold sends you out
  at any time. The hour is not saved: a game saved inside continues
  outside.
- The areas hold LandSandBoat's ordinary spawns whose looks convert
  (1,978 in all: the Vanguard beastmen, the Nightmare monsters, the
  Kindred and some notorious monsters), capped at level 75 as every
  field monster, and in the area's spawn bound. Ten new looks were
  added (orc, yagudo and goblin Vanguards and two Kindred models); the
  Vanguards on models 1051, 1052, 1089 and 1090 and the Nightmare Cluster
  have no model the converter accepts and the Hydra fomors are equipped
  looks, so they are left out. A beastman or Kindred defeated there may
  drop its family's ancient currency (Ordelle bronzepieces from orcs, one
  byne bills from quadav, Tukuku whiteshells from yagudo, one of the
  three from goblins and Kindred) at LandSandBoat's base rate (10 %, a notorious monster's
  hundred piece at 0.5 %); the nine currency items are bag items.
- Statues, notorious monsters and megabosses (`world_core::dynamis_spawns`,
  LandSandBoat's `IDs.lua` tables and mob scripts as data,
  `content/lsb/dynamis-spawns.tsv`; 529 monsters and 40 ???, each the
  owned row of its id and name with owned floor under it). They are
  called monsters of the visit, never saved:
  - As the hour begins one member of each time extension group and each
    refill statue group stands. A time extension's fall gives its
    granule (once each visit) and adds its minutes (10, 15 or 20, as
    LandSandBoat's table); another member of its group stands 85 seconds
    later. A refill statue's fall restores the character's HP (green eye)
    or MP (blue eye) within 30 m; another member stands 5 minutes later.
  - A notorious monster whose LandSandBoat placeholder is a field spawn
    of the area is called at its spot one time in ten as the placeholder
    falls, at most once in twenty minutes (82 such monsters); the five
    bijou-dropping notorious monsters of San d'Oria and Bastok that are
    not field spawns stand from the start.
  - The ??? (owned entity rows at LandSandBoat's 2024 spots) take their
    pop items when examined with them held (no trade window) and call
    their monster beside them. Each area's megaboss (Overlord's
    Tombstone, Gu'Dha Effigy, Tzee Xicu Idol, Goblin Golem, Angra
    Mainyu, Dynamis Lord, Cirrate Christelle, Apocalyptic Beast, Antaeus
    and one of the four Diabolos) is called with its pop item (the
    bijous and jujus, which the area's notorious monsters or Nightmare
    monsters drop), and its fall wins the area: its key item (the Hydra
    Corps items and the slivers) is kept in the `.dynamis` record, so
    Beaucedine, Xarcabard and Tavnazia open in turn. The city and
    Xarcabard notorious monsters' ??? and the Arch megaboss ??? (five
    Fiendish Tomes, which the called monsters drop) are carried too.
  - The ten areas' drop lists are carried (field spawns and called
    monsters, LandSandBoat's `mob_droplist`), so the pop items,
    currency, tomes and materials drop; 128 general items were added as
    bag items. The relic armour and its -1 pieces drop too
    (`world_core::drop_gear`).
  - ENGINE-AUTHORED: the Dynamis Lord's own look is an assembled look the
    converter refuses, so he is drawn with the Shadow Lord's present
    body; his ??? stands 5 m east of LandSandBoat's spot, which has no
    owned floor; standing notorious monsters do not stand again within a
    visit. Left out: two refill statues of Bastok and one of Valkurm (no
    owned floor bears them), the Hydra notorious monsters (equipped
    looks), the animated weapons and satellites of Xarcabard (no hostile
    rig), the lottery goblins on looks 1089 and 1090 and the quadav on
    1051, and 15 lottery monsters whose placeholders are not field spawns.
- The goblins of the hourglass (with the vial) change their currency
  (singles for a hundred piece, hundreds for a ten-thousand piece, a
  ten-thousand piece back into hundreds) and sell their shops' seven
  items each for hundred pieces (LandSandBoat's `globals/dynamis.lua`
  tables). ENGINE-AUTHORED: the engine's bag holds one stack of 99, so
  LandSandBoat's rate of 100 is paid as 99.
- Not carried: the cutscenes (the vial, the first visit, the victory,
  the ejection), the wait between entries (no trusted real-time clock),
  the support job restriction, the Treasure Hunter and weakness procs
  (which LandSandBoat ties to the granules held), the megabosses'
  fight scripts (Ying and Yang, Diabolos's job abilities), the titles,
  the relic exchange and relic upgrades, the Timeless Hourglass and the
  Dynamis maps. Valkurm, Buburimu and Qufim ask Chains of Promathia 3-5
  done. Nothing of it has been played; the called monsters' rigs are in
  the event creature registry (372 rigs) but no build has checked them.

Limbus's two areas are in the catalog (`world_core::limbus`; LandSandBoat's
legacy Limbus, which it keeps under `documentation/limbus/` and no longer
runs, as a behaviour reference; not played). Temenos is walked into from
Al'Taieu's north edge and back through the owned zone lines (the same
pair LandSandBoat's `zonelines.sql` holds). Al'Taieu's two Swirling
Vortexes carry a character into Apollyon, the west one to its west
entrance and the east one to its east, asking nothing, as LandSandBoat's
vortex did before it was disabled; Apollyon's two Radiant Aureoles carry
a character back to the Al'Taieu landing beside the vortex (LandSandBoat
uses a trigger box round each aureole and a yes/no event; here the
aureole is examined, an engine choice). The sites' places and owned
entity rows are LandSandBoat's `npc_list.sql` of 2024-03-16 (before its
NPC id shift; its ids are this client's). Temenos holds its Northern,
Western and Eastern Towers and its central 1st to 4th Floors and
Basement; Apollyon
holds NW, SW, SE, NE, Central and CS Apollyon.
- **The cards.** Al'Taieu's nine Aw'euvhi (field spawn revision 28)
  give the White, Red or Black Card as they fall, three of them each,
  when it is not held (LandSandBoat's `Aweuvhi.lua`); the cards are key
  items of the quest ledger.
- **The Cosmo-Cleanse.** Sagheera (Port Jeuno) sells it once Chains of
  Promathia has reached 8-1 Garden of Antiquity, while it is not held,
  for 15,000 gil (1,000 with the Rhapsody in Mauve), as LandSandBoat's
  `Sagheera.lua`. Her owned menu event is not played: she is a menu site
  whose one row buys it (an engine choice). LandSandBoat also waits
  twenty hours after the last sector entry before selling another; as
  Dynamis's wait between entries, that wait is not carried (no trusted
  real-time clock in the rules). Her other services (Ancient Beastcoin
  storage, the chip exchange, the accessories, the artifact and relic
  upgrades) are rows of the same menu
  (`world_core::side_systems::armor_trades`).
- **NW Apollyon** (`world_core::limbus_sectors`; LandSandBoat's
  `nw_apollyon.lua` and its Limbus battlefield at the 2024-03-16 commit
  whose ids are this client's, read as a behaviour reference; its spawn
  rows, crates, portals, levels, looks, drop rates and loot as data in
  `content/lsb/limbus-sectors.tsv`). Apollyon's west inner Swirling
  Vortex offers it while the Cosmo-Cleanse and the Red Card are held;
  both are spent on entry. Inside, 30 minutes run with LandSandBoat's
  battlefield warnings (10 and 5 minutes, 1 minute, 30 and 10 seconds);
  at the end the character is put out at the sector's loss exit. All
  34 monsters of its five floors stand from the entry (a battlefield's
  groups spawn with it), at the top of their levels bound to 75; each
  may drop an Ancient Beastcoin at its group's drop-list rate. On floors
  1 to 4 one member drawn at entry from the boss's escort (Bardha,
  Mountain Buffalo, Apollyon Scavenger, Gorynich) opens the floor's gate
  as it falls, and walking into the gate's 7 by 7 box carries the
  character up a floor; the boss's fall shows the floor's item crate
  where the boss fell (`xi.limbus.spawnFrom`).
  The twelve time crates (5 minutes each) and four recovery crates (HP
  and MP restored) stand from the entry. Kaiser Behemoth's fall shows
  the loot crate; opening it pays its loot (Ancient Beastcoins, rivets,
  cloths, the Magenta Chip and sometimes the Metal Chip) and wins the
  sector, and 5 seconds later the character is put out at the win exit
  (LandSandBoat's 2020 scripts' setPos after the win event and the
  loss). Each crate opens once and pays as LandSandBoat rolls it; its
  loot and the coins are bag items (23 added). The run is session state:
  a restore, a new area or the character's fall ends it (the keys stay
  spent), and a character standing in the sector without a run is put
  out at the loss exit. Engine choices (ENGINE-AUTHORED): where the
  entry and the floor teleports put a character is the client's event,
  so each floor is entered at its far end from its gate (a teleport pad
  of the owned floor); a monster LandSandBoat walks along a path stands
  at the path's first point; the crates are always-present objects
  examined to open (sealed until shown, empty once opened), moved to
  their place as they show; no trade window or event plays.
  Not carried: the patrol paths, the bosses' empowerment (attack and
  accuracy until their escort falls) and the groups' resistance mods,
  the wipe's three-minute wait (a fall loses the run at once), the
  recovery crate's recast reset, the Sentinel Column's time display and
  chip trades, the sector's cutscenes.

- **SW Apollyon** (`sw_apollyon.lua`, the same table). The west inner
  Swirling Vortex offers it beside NW Apollyon, with the Cosmo-Cleanse
  and the Red Card; 30 minutes, 10 more for a time crate; its exits are
  NW's. Floor 1's ten Fir Bholg stand in five pairs (thief, paladin,
  samurai, red mage, black mage), and only the pair of the entering
  character's race counts (Elvaan, Galka, Hume, Mithra, Tarutaru, as
  LandSandBoat's `initiatorRace`): its member drawn at entry opens the
  gate as it falls, its last fall shows an item, a time and a recovery
  crate, linked (opening one empties the others). The character's race
  is its race attributes' race, a Hume while none is adopted. Floor 2's
  seven Jidra and the Jidra boss stand at eight places drawn at entry
  from the script's eight; each Jidra's fall adds its own Arboricole
  (or the Apollyon Sapling) where it fell, beside its body; the adds'
  last fall shows the floor's three linked crates and the boss's fall
  opens the gate. Floor 3's ten Armoury Crates are mimics, standing as
  crate objects: examined, the first three drawn at entry leave for the
  floor's time, item and recovery crates where they stood, the others
  wake and fight, and the fourth drawn one's fall opens the gate. The
  first arrival on floor 4 takes the day's element (LandSandBoat takes
  it at the third floor's teleport event); of the eight elemental trios,
  the last fall of the day's element's trio shows the loot crate
  (Ancient Beastcoins, materials, the Charcoal Chip, sometimes the Metal
  Chip). Engine choices (ENGINE-AUTHORED): the floors' arrivals mirror
  SE Apollyon's across the zone's middle (SW's layout is SE's mirrored);
  floor 3's crates stand sealed beside its gate until a mimic's swap
  moves them (LandSandBoat parks them off the floor); the Fir Bholg's
  looks (LandSandBoat's 1012 to 1040) name small files with no rig the
  engine converts, so they are drawn on the Corse rig of SE Apollyon's
  Grave Digger. Not carried: the elementals' patrols, superlink and
  party links, the Jidra's roam limit, the mimics' draw-in.

- **SE Apollyon** (`se_apollyon.lua`, the same table). Apollyon's east
  inner Swirling Vortex offers it with the Cosmo-Cleanse and the Black
  Card; 30 minutes, 10 more for each time crate. Its 36 monsters of four
  floors stand from the entry. Ghost Clot's fall opens floor 1's gate,
  Tieholtsodi's floor 2's, Grave Digger's floor 3's. On each of floors 1
  to 3 the second, fourth and eighth fall of the boss's troop (Metalloid
  Amoeba, Adamantshell, Inhumer) shows the floor's time, recovery and
  item crate: floor 1's where that amoeba fell, floor 2's at their own
  places, floor 3's at three distinct places drawn at entry from the
  script's six. Evil Armory's fall shows the loot crate (Ancient
  Beastcoins, materials, the Smalt Chip, sometimes the Metal Chip).
  Evil Armory cannot be targeted until the first Flying Spear falls
  (LandSandBoat's battle id 1 until then). Not carried: its damage
  reduction, which each spear's fall lowers (it is fought at full
  strength once targetable), and the groups' mods.
- **NE Apollyon** (`ne_apollyon.lua`). The east vortex offers it with
  the Cosmo-Cleanse and the Black Card; 30 minutes, 5 more a time crate;
  its twelve time crates and four recovery crates stand from the entry.
  Floor 1's three bosses (Barometz, Borametz, Goobbue Harvester) are
  shuffled at entry: the first drawn shows the item crate where it falls,
  the second opens the gate. Floor 2's Bialozar Boss shows its item
  crate where it falls; the member drawn of Bialozar and the two Thiazi
  opens the gate and calls floor 3's Apollyon Sweeper and its four
  Apollyon Cleaners, which stand only from then (LandSandBoat adds two
  more sets for 7 and 13 players; one character meets the first). The
  sweeper opens floor 3's gate; the large cleaner shows the item crate
  where it falls. One drawn of Hyperion, Okeanos and Cronos opens floor
  4's gate, Kerkopes Boss shows its item crate; the eight Troglodyte
  Dhalmels' last fall shows the loot crate (the Smoky Chip, sometimes
  the Metal Chip). Not carried: the groups' nested mods (Hyperion's,
  Okeanos's and Cronos's immunities, the sphinxes' resistances), their
  roaming.
- **Central Apollyon** (`central_apollyon.lua`). The east vortex offers
  it with the Cosmo-Cleanse, the Red or the Black Card and the Smalt,
  Smoky, Charcoal and Magenta Chips, all spent (the chips traded at
  the vortex); 30 minutes. Proto-Omega stands on its one floor; its
  fall shows the loot crate (Ancient Beastcoins, Omega's parts; Omega's
  Heart rarely). LandSandBoat offers it at the west vortex too; here
  only at the east one, with the east exits. Proto-Omega ejects its
  Gunpod (Pod Ejection, LandSandBoat's `Proto-Omega.lua`) 124 seconds
  into its first fight (its first form change and 4.5 seconds), and
  from a quarter of its HP every five minutes while no Gunpod stands;
  the Gunpod stands beside Proto-Omega's place and is set on the
  character. Not carried: Proto-Omega's forms (their damage mods and
  skill lists), the Gunpod's own drop table (chips, materials, coins)
  and its speed. Its four chips are NW's (Magenta), SW's (Charcoal),
  SE's (Smalt) and NE's (Smoky) loot crates', so it can be entered in
  play.
- **CS Apollyon** (`cs_apollyon.lua`). The east vortex offers it with
  the Cosmo-Cleanse, the Red or the Black Card and the Metal Chip, all
  spent; 20 minutes, 5 more a time crate; Central Apollyon's exits.
  Carnagechief Jackbodokk, Na'Qba Chirurgeon and Dee Wapa the Desolator
  stand from the entry; each boss's two support sets (Orcs, Quadav,
  Yagudo, three each) join the area unseen. While a boss fights the
  character its first set stands and is set on the character, and
  whenever the set it called last is gone, the other stands (a fallen
  set stands again: LandSandBoat's `handleBossCombatTick`). From the
  first engagement of a boss, every seven minutes the next boss in turn
  (Jackbodokk, Dee Wapa, Na'Qba) is set on the character if it stands
  (its AutoAggro). Dee Wapa calls Yagudo's Avatar at half its HP (its
  Astral Flow) and his Yagudo's Elemental as he fights and again
  whenever none stands (a summoner's pet spell; it falls with him), and
  Grognard Impaler of Jackbodokk's second set calls his Orc's Wyvern as
  he first fights in a run (Call Wyvern; it fights on after his fall):
  LandSandBoat links both pets by `mob_pets.sql` at the commit the
  sector is read at; each waits unseen at its master's place as the
  support sets do. The bosses' first and second falls show the time crates
  where they fell, the third the loot crate (Ancient Beastcoins,
  sometimes the Metal Chip). Engine choices (ENGINE-AUTHORED): the
  character enters at the arena's north end, in front of the crates;
  LandSandBoat's second sets wait in parking rows and are moved beside
  their boss as they are called, so here they stand at their boss's own
  place (the first sets at their rows beside it), and a fallen set
  stands again once its bodies' respawn wait is over (up to 10
  seconds); a boss is set on the character by the engine's admission
  rules (within 50 m; one they refuse only stands); Astral Flow's share
  is 50 percent (LandSandBoat's 2-hour ability draws 40 to 60); Grognard
  Impaler calls his wyvern once a run (LandSandBoat's job special again
  each time his set stands again while it is gone). Not
  carried: the groups' damage mods, shared hate and superlink (a set
  called is set on the character instead).
- **Temenos's Northern Tower** (`temenos_northern_tower.lua`). Temenos's
  Matter Diffusion Module (at its entrance) offers it with the
  Cosmo-Cleanse and the White Card; 30 minutes, 15 more for a time
  crate. Its 48 monsters of seven floors stand from the entry (the
  Telchines's Wyvern, the Kindred's and Tonberry's elementals and
  avatars as monsters of their own). On floors 1 to 6 the first fall of
  the floor's vortex group (Moblin Dustman, Kari, the Telchines Monks
  and Dragoon, Kindred Black Mage, the Praetorian Guards, the
  Cryptonberry Abductors and Designators) opens the gate (its trigger
  area round the floor's elevator pad), and the last fall of its crate
  group shows an item, a time and a recovery crate, linked: opening one
  empties the other two. The goblins' last fall on floor 7 shows the
  loot crate (the Ivory Chip, sometimes the Metal Chip). Both a win and
  a loss put the character out at the loss's place (LandSandBoat's 2020
  setPos at the entrance; its win event places nothing either commit
  holds: ENGINE-AUTHORED). Two of its places (Thrym's and Goblin
  Warlord's, with the crates beside them) sit over a gap of the owned
  collision; the engine stands them on the floor within 4 m.
- **Temenos's Western Tower** (`temenos_western_tower.lua`). The Matter
  Diffusion Module offers it beside the Northern Tower with the
  Cosmo-Cleanse and the White Card; 30 minutes, 15 more for a time
  crate. Its 51 monsters of seven floors (the Enhanced Tigers,
  Mandragoras, Beetles, Lizards, Slimes, Pugils and Vultures) stand from
  the entry. On floors 1 to 6 the first fall opens the gate, and each
  fall shows the floor's next crate where it fell one time in four
  (LandSandBoat's `math.random(4)`), three crates at most; the three
  were dealt the item, time and recovery kinds at entry (the item crate
  pays the floor's loot). The vultures' last fall on floor 7 shows the
  loot crate (the Emerald Chip, a new bag item, sometimes the Metal
  Chip). Engine choices (ENGINE-AUTHORED): the floors' arrivals are the
  Northern Tower's 560 m south (the three towers' floors repeat 280 m
  apart, as LandSandBoat's trigger areas do), and its exits are the
  Northern Tower's. Not carried: the paths beyond their first points,
  the Mandragoras' link radius.
- **Temenos's Eastern Tower** (`temenos_eastern_tower.lua`). The Matter
  Diffusion Module offers it beside the other towers with the
  Cosmo-Cleanse and the White Card; 30 minutes, 15 more for a time
  crate. On floors 1 to 6 four elementals stand (fire, ice, wind, earth,
  thunder, water); each fall shows the floor's next crate where it fell.
  The four crates were dealt their roles at entry: item (the floor's
  loot), time, recovery and mystic. Opening the item, time or recovery
  crate sends the floor's standing elementals away (no fall, no drop),
  empties the floor's other crates, shown or not, and opens the gate.
  Opening the mystic crate sends the elementals away, locks the floor's
  other crates and calls the floor's Mystic Avatar (Ifrit, Shiva,
  Garuda, Titan, Ramuh, Leviathan) beside the crate; its fall unlocks
  them, and one of them then opens the gate, or, with none shown, its
  fall opens the gate itself. On floor 7 the two Dark Elementals' last
  fall shows the loot and mystic crates (dealt between them); the mystic
  one calls Fenrir and locks the loot crate until he falls. The loot
  crate pays the Scarlet Chip (a new bag item), sometimes the Metal Chip.
  Engine choices (ENGINE-AUTHORED): the floors' arrivals are the Northern
  Tower's 280 m south and its gate boxes at LandSandBoat's trigger
  areas, both at round heights chosen to reach the floor and the
  elevator pads there (its floors lie at other heights than the Northern
  Tower's), its exits are the Northern Tower's; a
  sent-away monster leaves at once (LandSandBoat plays a death and hides
  it 15 seconds later), and one still fighting the character stays until
  the fight ends, its fall counting for nothing; a locked crate's page is
  engine text. Not carried: the elementals' resistance and detection
  mods, the paths beyond their first points.
- **Central Temenos's 1st and 3rd Floors** (`central_temenos_1st_floor.lua`,
  `central_temenos_3rd_floor.lua`). The module offers them with the
  Cosmo-Cleanse and the White Card and a chip, spent: the Emerald Chip
  (the Western Tower's) for the 1st Floor, the Ivory Chip (the Northern
  Tower's) for the 3rd; 45 minutes, no time crates. The 1st Floor's six
  monsters (Airi, Temenos Cleaner, Iruci, Temenos Weapon, Enhanced Dragon
  and Ahriman) stand from the entry; the last fall shows the loot crate
  where it fell (the Orchid Chip, a new bag item). The 3rd Floor's three
  bosses (Abyssdweller Jhabdebb, Orichalcum Quadav, Pee Qoho the Python)
  and their eighteen Orcs, Quadav and Yagudo stand from the entry; the
  bosses' last fall shows the loot crate (the Silver Chip, a new bag
  item). Both sometimes pay the Metal Chip. Engine choices
  (ENGINE-AUTHORED): each is entered beside its floor's elevator pad
  (LandSandBoat's trigger area back to the entrance) and puts the
  character out at the Northern Tower's exits. The 3rd Floor's pets
  join the area unseen: Pee Qoho the Python calls Yagudo's Elemental as
  it fights and again whenever none stands (a summoner's pet spell), and
  Yagudo's Avatar at half its HP (Astral Flow); Grognard Impaler calls
  Orc's Wyvern at half its HP (Call Wyvern); each stands beside its
  master's place and is set on the character (the 2-hour abilities'
  share is 50 percent, ENGINE-AUTHORED: LandSandBoat draws 40 to 60).
  Not carried: the 1st Floor's partner empowerment (a pair's survivor
  gains regain 15 seconds after its partner falls), the 3rd Floor's
  boss regain and the mods their escorts' and each other's falls
  change, the summoner's spell recast (the elemental is called again as
  soon as its body is back).
- **Central Temenos's 2nd Floor** (`central_temenos_2nd_floor.lua`).
  The module offers it with the White Card and the Scarlet Chip (the
  Eastern Tower's), both spent; 45 minutes. Mystic Avatar Carbuncle,
  two Light Elementals and the Fire, Ice, Air, Earth, Thunder and Water
  Elementals stand from the entry. An elemental's or its avatar's fall
  strikes down the elemental weak to it (fire to ice, ice to air, air to
  earth, earth to thunder, thunder to water, water to fire): it falls
  without counting, and its Mystic Avatar (Ifrit, Shiva, Garuda, Titan,
  Ramuh, Leviathan) stands where it stood, whose own fall strikes down
  the next. Carbuncle's fall shows the loot crate (Ancient Beastcoins,
  materials, the Cerulean Chip, a new bag item, sometimes the Metal
  Chip). Engine choices (ENGINE-AUTHORED): it is entered beside its
  elevator pad and puts the character out at the Northern Tower's
  exits; a struck elemental leaves at once and its avatar stands at the
  elemental's place (LandSandBoat waits 3 seconds and uses where it
  stood). Not carried: Carbuncle's elemental weaknesses and bonuses,
  which each fall lowers, and the elementals' damage mods.
- **Central Temenos's 4th Floor** (`central_temenos_4th_floor.lua`).
  The module offers it with the White Card and the Silver, Cerulean and
  Orchid Chips, all spent; 60 minutes. Proto-Ultima and three groups of
  Armoury Crates (four, seven and eight) stand from the entry; each
  group's item crate is dealt at entry. Opening any crate of a group
  empties the rest of it: the item crate pays the floor's loot (Ancient
  Beastcoins and Temenos materials), any other rouses a monster drawn
  from the group's set (Kingslayer Doggvdegg, Ji'Gho Ageless, Koo Buzu
  the Theomanic; the six Mystic Avatars; seven Enhanced beasts) where
  it stood, set on the character. Proto-Ultima's engagement empties
  every crate left; its fall shows the loot crate at its place (Ancient
  Beastcoins and Ultima's parts, its Heart rarely: five new bag items).
  Engine choices (ENGINE-AUTHORED): it is entered beside its elevator
  pad and puts the character out at the Northern Tower's exits; a
  roused monster is drawn among its set's not yet roused (LandSandBoat
  draws any). Koo Buzu the Theomanic, roused, has his Yagudo's
  Elemental join with him and calls it as he fights (see Monsters' pets
  above). Not carried: Koo Buzu's Astral Flow avatar (LandSandBoat's job
  special calls Yagudo's Avatar at 40 to 60 percent of his HP; a fight
  rule's reserve group would wait at one place, not at the crate that
  roused him, and a master's call rule here has one call), Proto-Ultima's
  skills and mods.
- **Central Temenos's Basement** (`central_temenos_basement.lua`, the
  Aern family's reraise in `mixins/families/aern.lua`). The module
  offers it with the White Card and the Metal Chip, both spent; 15
  minutes. Its 27 Temenos Aerns stand from the entry, each with its
  job's look (LandSandBoat's pool looks 1367 to 1372). An Aern's fall
  raises it four times in ten while it has rises left (at most five):
  it leaves the field, is no defeat and fires no rule, and 12 seconds
  later rises where it fell at full HP, set on the character. Each fall
  pays an Ancient Beastcoin and one more for each rise before it (at
  most three more). At entry six of the Aerns' ten squads (LandSandBoat's
  shuffled groups by camp) are drawn and one Aern of each marked; a
  marked Aern's last fall adds 5 minutes. The last Aern's last fall
  stands the Temenos Ghrah where it fell; its fall shows the loot crate
  (seven Ancient Beastcoins, sometimes the Metal Chip). The masters'
  pets (LandSandBoat's `mob_pets.sql`) join unseen: the two dragoons
  call their Aern's Wynav at half HP (Call Wyvern), the two
  beastmasters their Aern's Euvhi as they fight and again whenever none
  stands (Call Beast), the two summoners their Aern's Elemental the same
  way and their Aern's Avatar at half HP (Astral Flow). Engine choices
  (ENGINE-AUTHORED): it is entered at its door, at its elevator pad's
  height, and puts the character out at the Northern Tower's exits; a
  beastmaster calls its Euvhi again as soon as its body is back
  (LandSandBoat's Call Beast waits 70 seconds between uses); a risen
  Aern stands where it fell only within the roam leash of its home (10
  m), else at its home; a rise waits for its body's respawn wait too
  (10 seconds, shorter than the 12). Not carried: the Aerns' hearing
  detection, their other 2-hour abilities. A risen Aern cannot act for
  3 seconds (see Monsters). A summoner Aern's elemental falls with each of its falls, and a
  dragoon's Wynav or beastmaster's Euvhi fights on and leaves once out
  of its fight (see Monsters' pets above).
- The new loot and chips are 29 more bag items (the Ivory, Smalt, Smoky
  and Charcoal Chips, Omega's five parts and 20 Temenos and Apollyon
  materials), the Emerald, Scarlet, Silver and Orchid Chips four more,
  and the Cerulean Chip and Ultima's five parts six more. Where each floor of these sectors is entered is, as in NW
  Apollyon, the floor's far end from its gate (ENGINE-AUTHORED); its
  trigger boxes are LandSandBoat's Zone.lua trigger areas.

Not reached, and why:
- **Called monsters and the fight.** A Limbus monster a fall or a crate
  calls (a late group) joins the population once nothing fights
  (`Authority::settle_limbus`); one a fight calls must be a reserve
  member, joined unseen from the entry, so it stands at the place it
  joined at (its row, or its caller's place), not where its caller
  stands at the time.
- **The monsters.** LandSandBoat's current tables hold only the
  revamped Limbus's spawn points (all scripted, no script spawns them, and
  most of their names are not in this client's entity table). The legacy
  rows remain in its `mob_spawn_points.sql` as comments until commit
  4779c07f (2026-05-23); all 613 of their ids and names match this
  client's entity table. NW, SW, SE, NE, Central and CS Apollyon's, the
  Northern, Western and Eastern Towers' and Central Temenos 1st to 4th
  Floors' and Basement's 434 are carried with their sectors.
- **The units.** Temenos and Apollyon units are not in LandSandBoat's
  legacy Limbus (its crates and bosses give Ancient Beastcoins, chips and
  materials), so there is nothing to carry.

Assault (`world_core::assault`; LandSandBoat's `globals/assault/`
scripts, the commanders', Rytaal's and the staging point's scripts, its
one scripted mission and its promotion quests as a behaviour
reference, its tables as data, `content/lsb/assault.tsv`, with BG-Wiki
facts for the missions LandSandBoat does not script; not played):
- **Rank, tag and orders.** The mercenary rank is the highest Wildcat
  Badge held: 1 with the PSC Wildcat Badge of Immortal Sentries, 2 with
  the PFC Wildcat Badge, up to Captain (11; the later badges are
  quest-log key items). Rytaal (Whitegate, event 268) issues
  the Imperial Army ID tag at main level 50 or more after Immortal
  Sentries (else his 270), takes a mission back for the tag, and settles
  a mission on the way back (completed or failed; the orders and map are
  taken back). The five commanders (Yahsra, Isdebaaq, Famad, Lageegee,
  Bhoy Yhupplo, their own events; event + 6 below rank 1) give their
  area's Assault Orders and map for the tag, and refuse (a battle log
  line, the tag kept) a mission above the character's rank (BG-Wiki's
  rank for each mission). The tag, orders, maps and armband are key
  items of the quest log.
- **Promotion.** Naja Salaheem (Whitegate) tests a Private Second Class
  whose promotion count is 25 or more (5 for a mission's first
  completion, 1 for each again; LandSandBoat's `AssaultPromotion`): she
  asks for an Imp Wing and, given one, hands over the PFC Wildcat Badge
  (rank 2) and the count starts again. The Imp Wing drops from the Aht
  Urhgan Imps (Arrapago Reef's Heraldic and Seneschal Imps, Caedarva
  Mire's Orderly and Heraldic Imps, the Alzadaal Undersea Ruins'
  Seneschal Imps; LandSandBoat's drop lists 1002 and 1302) and Abyssea -
  Konschtat's Dapifer Imps. ENGINE-AUTHORED: her test is a battle log
  line and a page (not her owned events 5000-5002), asked and handed in
  at once; the PSC Wildcat Badge is kept (a mission-line key item).
- **Later promotions.** Superior Private (rank 3) to First Lieutenant
  (rank 10) are quests of several steps (`content/lsb/quest-chains.tsv`,
  quests 6:91-98, LandSandBoat's `Promotion_*.lua` as a behaviour
  reference): each begins only for the rank below its badge with a
  promotion count of 25 or more, plays the owned events at Naja
  Salaheem, Abquhbah, Nafiwaa and Hagakoff (Naja's and Abquhbah's scenes
  of Whitegate's second event table from that table), and on completion
  gives the next Wildcat Badge (and LandSandBoat's title), takes the one
  before and starts the count again. Superior Private: a Warhorse
  Hoofprint. Lance Corporal: the five Mythralline Wellsprings and the
  mixing. Corporal: a hoofprint again. Sergeant: Nashmau, Totoroon (a Bowl
  of Sutlac), Caedarva Mire's ???. Sergeant Major: Naja's three drills.
  Chief Sergeant: Hagakoff, an Aydeewa Subterrane Mushroom Patch and the
  polishing (an Imperial Mythril Piece). Second Lieutenant: the academy
  (three Imperial Gold Pieces, six Imperial Mythril Pieces and a Troll
  Pauldron). First Lieutenant: the final term (five Imperial Gold
  Pieces) and its three courses. ENGINE-AUTHORED (the quest-chain rules):
  each event plays and its step counts whatever is answered, so the
  minigames are played but their results are not read and a failed one
  is not repeated; the days of waiting, the hours and the zoning between
  steps are left out; the passing key items (hoofprint, test tubes,
  transmitter, Scourshroom, academy manual) are not kept; one place of
  several (Wajaom Woodlands' first hoofprint; Aydeewa's fourth patch, its
  harvest scene only), one piece of beastman gear of eleven (the Troll
  Pauldron); Whitegate's trigger areas are taken at Abquhbah (Lance
  Corporal's end, First Lieutenant's start) or on arriving in the area
  (Sergeant's Whitegate and Nashmau scenes); Totoroon is an undrawn point
  (of Nashmau's residents only Awaheen is placed); Lance Corporal's coin
  reward is not paid. The coins come from the carried quests that reward
  them: Saga of the Skyserpent, Ode to the Serpents, Soothing Waters and
  Embers of His Past (a gold piece each), Rat Race (two gold, two mythril
  and three silver pieces) and Not Meant to Be (three gold pieces), Two
  Horn the Savage and Chief Sergeant (a mythril piece each): nine gold and
  four mythril pieces. Awaheen of Nashmau
  (`content/lsb/coin-exchange.tsv`, `world_core::coin_exchange`) changes
  a gold piece into five mythril pieces: talking to him while holding one
  changes one and plays his owned offer (ENGINE-AUTHORED: there is no
  trade window; his mythril-to-silver and silver-to-bronze exchanges are
  left out, as talking cannot say which coin is offered). That is enough
  for the academy (three gold and six mythril) and the final term (five
  gold) with one gold piece changed; a test adds up the route
  (`coin_exchange`'s `the_carried_quests_pay_the_coins_the_promotions_take`).
  Imperial Standing, and Ugrihd's coins bought with it, are not modelled.
- **Captain.** Promotion: Captain (quest 6:99; LandSandBoat has no
  script; BG-Wiki's facts): a First Lieutenant who has completed all 50
  missions and Treasures of Aht Urhgan mission 48 (Eternal Mercenary)
  is promoted by Abquhbah, without a promotion count. His owned scene
  (Whitegate's second table, 5086, the massage) plays and gives the
  Captain Wildcat Badge (rank 11) and the title Captain, and takes the
  First Lieutenant's badge. ENGINE-AUTHORED: the one event is the
  quest, whatever is answered (the wiki's 30 kneads are not counted);
  Aht Urhgan fame is not checked; Captain's free Runic Portal and
  Alzadaal passes and the fourth I.D. tag reserve are not carried.
  Authority test from First Lieutenant to Captain. Not yet played in
  the viewer.
- **Missions as data.** A mission is a table row and its monsters' rows
  (place, levels, look, and role: a target whose defeat counts, a boss,
  or a guard that does not); its objective is met at its count of
  targets defeated, or, for a mission with a helper, when the helper
  takes the temporary item it asks for, or, for a mission with an escort,
  when the escort reaches its goal (below), or, for a mission of chests,
  when the chest drawn for the run is opened, or, for a mission of
  finds, when every captive or switch (or as many finds as the mission
  asks) has been found, or, for a mission of clues, when the spot
  drawn for the run is searched, or, for a race,
  when the character wins it, or, for a mission of look-alikes, when
  the one drawn for the run falls, or, for a mission of suspects, when
  the one drawn for the run is accused, or, for an escorted lead ally,
  when it is brought to its goal, or, for a physician, when it has
  recorded its count of the character's negative statuses. All 50 are
  carried: ten each of Leujaoam's (at Leujaoam Sanctum), Lebros
  Cavern's, the Mamool Ja Training Grounds', Ilrusi Atoll's and
  Periqia's:
- **Leujaoam Cleansing** (rank 1), the one mission LandSandBoat scripts:
  Leujaoam Sanctum (69) is in the catalog. At the Azouph Isle
  staging point (Caedarva Mire), Nareema hands over the Assault Armband
  to a holder of Leujaoam's orders, and the Runic Seal carries a
  character of level 50 or more holding orders and armband to the
  mission's start (the armband spent: its holder leads). Inside, 30
  minutes run with LandSandBoat's warnings; its 15 Leujaoam Worms stand
  (quest monsters, level 75); the fourteenth defeat meets the objective
  (LandSandBoat's required progress 14) and unlocks the Rune of Release,
  which pays the points (1,000, +10 % as leader, +50 % the first time)
  and the Ancient Lockbox's rolls, and carries the character to
  the staging point. Time running out, or three minutes fallen, fails
  it: 100 points, and out. A character found in Leujaoam Sanctum
  without the mission under way (a save made inside) is sent out. The
  progress (the mission, its flags, the points of each area, the
  missions done, the promotion count) is kept beside the save in a new
  `.assault` sidecar; older saves load with none.
- **Shanarha Grass Conservation** (rank 4, level 50, 30 minutes, 1,333
  points): all 20 Conies (LandSandBoat's spawn rows: level 50, the
  rabbit rig). **Imperial Code** (rank 8, level 70, 1,333 points): Saizo,
  Oko and Danzo (levels 79-80); the 16 Kusa and 7 Kudagitsune stand as
  guards and do not count. **Bloody Rondo** (rank 10, level 70, 1,500
  points): Count Dracula (levels 78-80, the vampyr rig). Ranks, levels,
  times, points and objectives are BG-Wiki facts (each page named in the
  table's header); places, levels and looks LandSandBoat's spawn rows.
  ENGINE-AUTHORED: Shanarha Grass Conservation and Imperial Code start
  at Leujaoam Cleansing's start and end at Leujaoam's one Rune of Release
  row (I-8); Bloody Rondo starts, and its rune stands, by the unscripted
  missions' rule below (the floor some 40 m walked from Count Dracula:
  the character's reach from Leujaoam Cleansing's start does not come to
  his room, and the area has no other named start), and its unlock line
  names no square; the Conies, whose
  LandSandBoat rows have no place, stand at its first 20 Vegetation
  rows; their lockbox loot is not paid (no rates); Imperial Code's
  OGMA (a ??? after the last ninja) is met by the third ninja's fall;
  the Conies' grazing (points by the grass left, failure) and Count
  Dracula's called Cursed Doppelganger are left out; Saizo, Oko, Danzo
  and the Kusa are drawn on the Hume stand-in (their looks, models
  1967-1970, hold no owned rig).
- **Orichalcum Survey** (Leujaoam Sanctum, rank 2, level 50, 30
  minutes, 1,200 points; BG-Wiki's facts, LandSandBoat's places): Yahsra
  gives the orders, Nareema the armband, the Azouph Isle seal carries the
  character to Mulwahah. He hands over a temporary Pickaxe; nine Mining
  Points (LandSandBoat's rows) are worked with
  it alone (an ordinary pickaxe does not do) at the engine's mining rates
  (`world_core::helm`: something found 50 in 100; ENGINE: the pickaxe never
  breaks). One point, drawn per run, gives the temporary Orichalcum Ore once;
  the others give Zinc Ore (to the satchel) or nothing. With the ore mined
  the eight Qiqirn Miners (LandSandBoat's places) stand as hostile guards;
  handing the ore to Mulwahah meets the objective, and the Rune of Release
  beside him pays the points and carries the character out, the temporary
  items gone. ENGINE-AUTHORED: the start and the rune stand beside
  Mulwahah (no source holds them); which point holds the ore; the miners
  are levels 52-55 (level 0 in LandSandBoat's rows; BG-Wiki's Tough to
  Very Tough) and are not drawn as NPCs before the ore is mined;
  Mulwahah's and the points' lines are the engine's; the wiki's Pebble
  and treasure pool, the Mineral Worms a failed dig calls (no
  LandSandBoat row) and LandSandBoat's tenth Mining Point (no owned floor
  at its spot) are left out; no lockbox loot.
- **Excavation Duty** (Lebros Cavern, rank 1, level 50, 30 minutes,
  1,100 points): Lebros Cavern (63, `ROM4/0/16.DAT`) joins the catalog
  (landscape, bundle, plans, area name, zone music, stage entry). At the Halvung Staging Point (Mount Zhayolm), Waudeen hands
  over the armband to a holder of Lebros's orders (Famad's), and the
  Runic Seal carries the character to LandSandBoat's start (instance
  6300). The five Brittle Rocks are the targets; the five Qiqirn
  Ceramists, four Qiqirn Volcanists and eight Volcanic Bombs stand as
  guards (LandSandBoat's spawn rows: places, levels, the bomb and Qiqirn
  rigs). The Rune of Release (LandSandBoat's row) carries the character
  back to Mount Zhayolm (its `Zone.lua` point). ENGINE-AUTHORED: one
  Brittle Rock at each of the five blockages (the first of LandSandBoat's
  two rows at each), fought as any monster (BG-Wiki's Qiqirn Mines and
  damage reduction are not modelled), drawn on the Hume stand-in (its
  look converts only as an NPC rig); the unlock line names no map square
  (no source names the rune's); no lockbox loot.
- **Preemptive Strike** (the Mamool Ja Training Grounds, rank 2, level
  60, 30 minutes, 1,000 points): the Mamool Ja Training Grounds (66,
  `ROM4/0/19.DAT`) join the catalog the same way. At the Mamool Ja
  Staging Point (Bhaflau Thickets), Daswil hands over the armband to a
  holder of Isdebaaq's orders, and the Runic Seal carries the character
  to LandSandBoat's start (instance 6601). The 13 Mamool Ja Executioners
  are the targets (BG-Wiki: all 13; the Puk Executioners are not
  needed); the seven Puk Executioners stand as guards (LandSandBoat's
  spawn rows: places, levels, looks). The Rune of Release stands where
  LandSandBoat's instance script (`preemptive_strike.lua`) puts it, in
  the sunken hall with the Executioners, and its unlock line names the
  script's square (I-8; the wiki names I-7); it carries the character
  back to Bhaflau Thickets (its `Zone.lua` point). On the owned
  collision the character comes to the hall from the start only by a
  drop and cannot climb back, which held the mission while its rune
  stood at LandSandBoat's other rune row (by the start): with the
  script's place the rune is in the hall, and the reach test proves the
  way from the landing to it. ENGINE-AUTHORED: two Executioners whose
  rows stand on ledges some 8 m above the hall that the character's
  reach does not come to stand at the nearest floor that reach comes to
  (some 12 and 16 m away, at the height of the hall's Executioner rows,
  the authority standing them on the floor), as Stop the Bloodshed's
  Augmented Chigoe; no lockbox loot; the four Executioners on look 1619
  are drawn on the Hume stand-in (its base is an NPC rig).
- **Lamia No.13** (Ilrusi Atoll, rank 2, level 70, 30 minutes, 1,200
  points): Ilrusi Atoll (55, `ROM4/0/8.DAT`) joins the catalog (235
  areas) the same way. At the Ilrusi Atoll Staging Point (Arrapago Reef),
  Meyaada hands over the armband to a holder of Bhoy Yhupplo's orders,
  and the Runic Seal carries the character to LandSandBoat's start
  (instance 5501). Lamia No.13 (a notorious monster, levels 77-78) is
  the target; the Fallen Volunteer, Fallen Imperial Wizard and Fallen
  Imperial Trooper stand beside her as guards (LandSandBoat's spawn
  rows). The rune (LandSandBoat's row) carries the character back to
  Arrapago Reef (its `Zone.lua` point). ENGINE-AUTHORED: the Fallen are
  hostile guards throughout (BG-Wiki's charm, its removal, Belly Dance
  and their turning on her are not modelled) and are drawn on the Hume
  stand-in (their looks hold no owned rig); the rune stands at
  LandSandBoat's row (not BG-Wiki's H-8) and its line names no square;
  no lockbox loot.
- **Requiem** (Periqia, rank 2, level 70, 30 minutes, 1,000 points):
  Periqia (56) is already in the catalog for the Treasures of Aht Urhgan
  stand-in. At the Dvucca Isle Staging Point (Caedarva Mire), Nahshib
  hands over the armband to a holder of Lageegee's orders, and the Runic
  Seal (LandSandBoat's `_273`, now standing at its row) carries the
  character to LandSandBoat's start (instance 5602). The 18 undead (two
  Putrid Immortal Guards, four Batteilant Bhoots, seven Darkling and five
  Draconic Draugars; LandSandBoat's `requiem.lua`, spawn rows and looks)
  are the targets, all needed. The Rune of Release stands at
  `requiem.lua`'s place (F-9) while the mission is under way and carries
  the character back to Caedarva Mire (its `Zone.lua` point).
  The seal and the rune are also the chapter-five Periqia passage's
  devices: Assault answers the seal only while a Periqia mission is
  taken and the rune only while one is under way; otherwise the passage
  answers them, the rune stands at the passage's place, and a character
  who came by the passage is not sent out of Periqia. ENGINE-AUTHORED:
  the Draugars' wyverns are not called; no lockbox loot.
- **Troll Fugitives** (Lebros Cavern, rank 3, level 70, 30 minutes,
  1,000 points) and **Wamoura Farm Raid** (Lebros Cavern, rank 7, level
  70, 30 minutes, 1,166 points; BG-Wiki's facts, LandSandBoat's
  `troll_fugitives.lua` and `wamoura_farm_raid.lua` as a behaviour
  reference and their spawn rows as data): Famad gives the orders,
  Waudeen the armband, the Halvung seal carries the character to the
  mission's start (instance 6302's; Wamoura Farm Raid's from the
  instance file's commented-out row 6306). Troll Fugitives: all 15 Broken
  Troll Soldiers are the targets. Wamoura Farm Raid: the 17 Ranch
  Wamouracampa stand, and 15 defeated meet the objective
  (LandSandBoat's required progress; BG-Wiki says all of them). The rune
  stands at the script's place while the mission is under way and
  carries the character back to Mount Zhayolm. ENGINE-AUTHORED: the
  trolls start at full HP (LandSandBoat and BG-Wiki: 25-75 %), and the
  four on look 1712 are drawn on the Hume stand-in (its base is an NPC
  rig); the unlock lines name no map square (the scripts' message has
  none for Lebros); no lockbox loot. Eclosion: the four Wamouracampa
  whose next id is a Ranch Wamoura (LandSandBoat's Eclosion skill and the
  family mixin) become it 10 to 20 minutes into the mission, out of a
  fight (an `idle` `become` fight rule, below); the Wamoura stands where
  the Wamouracampa stood and its defeat counts in its stead.
  ENGINE-AUTHORED: the time is drawn once per run from the mission's
  start (LandSandBoat: from each spawn, drawn again as one leaves a
  fight); the Wamoura joins unseen at its Wamouracampa's row (its own
  rows are at 0,0,0).
- **Extermination** (Ilrusi Atoll, rank 3, level 70, 30 minutes, 1,100
  points; BG-Wiki's facts, LandSandBoat's `extermination.lua` and spawn
  rows): Bhoy Yhupplo gives the orders, Meyaada the armband, the Ilrusi
  seal carries the character to instance 5502's start. The 20 Carrion
  Crabs, Leeches, Slimes and Toads are the targets, all needed
  (LandSandBoat's required progress 20); the rune stands at the script's
  place while the mission is under way. ENGINE-AUTHORED: the Undead
  Crab, Leech, Slime or Toad that LandSandBoat raises in place of a
  defeat (1 in 5, once a kind) is left out; one Carrion Leech row has a
  misprinted z of 3747.511, used as 347.511 (owned floor stands there);
  the Carrion Toads are drawn on LandSandBoat's look 321 (its pool row's,
  the Doomed rig); no map square; no lockbox loot.
- **Golden Salvage** (Ilrusi Atoll, rank 1, level 60, 30 minutes, 1,100
  points; BG-Wiki's facts, LandSandBoat's `golden_salvage.lua`, Cursed
  Chest scripts and spawn rows): instance 5500's start. The eight
  Percipient Fish stand as guards; the twelve Cursed Chests stand closed
  (objects, `mimic` rows). Opening one (examining it) either finds the
  golden figurehead, drawn per run among the twelve as LandSandBoat
  draws it, which meets the objective, or wakes the chest: it leaves its
  object and stands as a hostile guard set on the character. The rune
  stands at the script's place while the mission is under way.
  ENGINE-AUTHORED: the chests' lines are the engine's (examined, a found
  or woken chest's battle log line); a closed chest is drawn as a session
  object and a woken one on the Hume stand-in (look 960 converts only as
  an NPC rig); the Cursed Chests' draw-in is not modelled; the other
  chests stay closed after the figurehead is found; no map square; no
  lockbox loot.
- **Escorts and NPC allies** (`world_core::escort`, session only, never
  saved; the authority's `escort_actions`). A mission's `escort` row is
  an actor that walks a route of LandSandBoat path points (`leg` rows,
  and `approach`, `walk` and `escape` rows saying how they join, with a
  leg of several drawn per run): it waits until the character comes
  within 10 m, halts while the character stands within 4 m, and, as a
  runner (`flee`), runs back along its line when a monster stands within
  12 m or when the character has been more than 10 m away for 10 s; it
  tires after a run of 20 to 40 s and pants for 15 s, and the character
  coming within 5 m sets it walking again. Its arrival meets the
  objective; running back past its junction to the end of its escape,
  or falling, fails the mission. An `ally` row is an NPC that keeps a
  place behind the character and, while the character fights, goes to
  the enemy and strikes it every 3 s with the engine's level-75 field
  blow; the `lead` ally's fall fails the mission, a soldier's leaves the
  mission on. Both have HP (the engine's field level profile); a mission
  monster that is not fighting the character and stands within 8 m of an
  ally (or of an escort that keeps its course) walks to it and hits it
  every 3 s for its own blow; the character engaging it draws it off. The
  escort's lines are its owned zone messages (`say` rows), shown as a
  resident's line. Escorts and allies are drawn on the Hume figure.
  ENGINE-AUTHORED: they walk straight from point to point on the floor
  under them (no navigation mesh; up to 3 m without floor in the owned
  mesh, a seam or a stair the collision does not take as floor, as on
  Seagull Grounded's way down to the holding room, is bridged, down at
  most 6 m; a follower left stuck more than 20 m
  behind comes to the character's side); the distances above other than
  LandSandBoat's, the HP, blows, cadence and the monsters' approach are
  the engine's; Seagull Grounded's facing checks are left out.
- **Seagull Grounded** (Periqia, rank 1, level 70, 30 minutes, 1,100
  points; BG-Wiki's facts, LandSandBoat's `seagull_grounded.lua` as a
  behaviour reference and its path, spawn rows and messages as data):
  Lageegee gives the orders, Nahshib the armband, the Dvucca Isle seal
  carries the character to LandSandBoat's start (instance 5601).
  Excaliace stands at his spawn row and, once the character comes, walks
  LandSandBoat's route: the main path, one of each pair of rooms (out and
  back) and one of the two lower forks, drawn per run, to the holding
  room; left alone he runs back down the path to its escape end, which
  fails the mission. The Arrapago Crabs, Periqia Pugils and Debauchers
  (LandSandBoat's rows, places, levels and looks, drawn on their owned
  crab, pugil and doomed rigs) stand as guards, and any one within 12 m
  of him sends him running: the character clears the way. His arrival
  unlocks the Rune of Release (LandSandBoat's place, F-11), which pays
  and carries the character back to Caedarva Mire. ENGINE-AUTHORED: one
  running speed (LandSandBoat's 100) and one line for any monster seen;
  a monster seen sends him back along his line (LandSandBoat also jumps
  him to a room's junction); the 10-second waits at the rooms are left
  out; the 0,0,0 Pugil row is left out; the wiki's F-12 for the rune is
  not used (LandSandBoat's 5, 11 is); no lockbox loot.
- **Red versus Blue** (Leujaoam Sanctum, rank 9, level 70, 30 minutes,
  1,666 points; BG-Wiki's facts, LandSandBoat's spawn rows): Yahsra
  gives the orders; the mission starts at the entrance LandSandBoat's
  spawn file names. Captain Shailham and his eight soldiers (LandSandBoat's
  rows and places) are NPC allies; Raubahn (a notorious monster, the
  target) and his seventeen Immortals stand as hostile monsters at their
  rows. Raubahn's defeat meets the objective; Shailham's fall fails the
  mission. ENGINE-AUTHORED: the rune is Leujaoam's one row (I-8), as for
  the other Leujaoam missions; the two teams fight only as the escort
  rules say (the Immortals go for a red soldier near them, the soldiers
  strike the character's enemy); the points lost for each soldier fallen
  are not taken (the wiki gives no amount); both teams are drawn on the
  Hume figure; no lockbox loot.
- **The shops.** Each commander's menu sells its area's thirteen rows
  for that area's points: the two Trust ciphers (Ovjang and Mnejing,
  3,000 points) and the 40 pieces of Assault armour and accessories
  (earrings, rings, chains, belts, capes and the Amir, Pahluwan and Yigit
  pieces, 3,000 to 20,000 points). The gear is kept gear
  (`world_core::kept_gear`, kept beside the save in `.extras`):
  LandSandBoat's level, jobs, slots, DEF, HP, MP and attributes apply,
  and its other modifiers work as those of the dropped equipment do
  ("Treasure pool and equipment drops").
  The gear is drawn in a build whose `actors:avatars/` step is newer than
  the dropped equipment's models (an older one shows the body's own piece).
  The 15 weapons
  (the Yigit Bulawa, Imperial Bhuj and the rest, 10,000 or 15,000
  points) are kept gear too, with LandSandBoat's `item_weapon` numbers
  (`content/lsb/kept-weapons.tsv`): a melee weapon's damage, delay and
  skill make the swing and open its skill's weapon skills, its jobs and
  level gate the main hand, a one-handed one goes into Sub under Dual
  Wield and a two-handed one clears Sub; a hand-to-hand weapon adds its
  damage and delay to the bare hands' (the Pahluwan Patas); the Imperial
  Gun and Imperial Kaman are ranged weapons (the existing shot, with
  ammunition); the Storm Fife is held in the ranged slot by a Bard and
  does nothing (no instrument effect; LandSandBoat gives it no modifier,
  its latent is listed). A kept weapon in the main hand rides in its own
  `.extras` entry (the main file holds the empty hand; a round whose
  swing is pending is saved without the swing, ENGINE-AUTHORED). A
  weapon's drawn slot shows its MId only where the baked wardrobe holds
  that model (a build made before them draws nothing in the hand); the
  viewer's gear menu offers the guns and bows
  in the ranged slot but, as for every weapon, no Sub weapon.
- **Engine choices.** The tag stock is not counted (no trusted real-time
  clock for its daily restock); the armband costs no Imperial Standing
  (not carried) and is handed over with a battle log line; the seal and
  the rune are examined, without the level-cap menu (the cap is not
  enforced); the lockbox's loot is paid with the points; the fireflies
  are not given. The Azouph Isle seal stands on the floor 2.7 m below
  LandSandBoat's spot. The commanders' and Rytaal's menus are their owned
  events: `event_run` plays them, the shop answers with LandSandBoat's
  option (`2 | row << 14`); the mission pick reaches the client's level
  check only (the runner's character is level 1).
- **Unscripted kills with a chosen start** (BG-Wiki's facts,
  LandSandBoat's spawn rows; the starts by a rule on the owned
  collision): **Sagelord Elimination** (the Training Grounds, rank 3,
  level 60, 30 minutes, 1,200 points: Sagelord Molaal Ja, his 14 Mamool
  Ja Trainees as guards), **Marids in the Mist** (rank 8, level 70: all 8
  Marids, killed, so the wiki's 266 points for killing them; the Mamool Ja
  Breeders, Mahouts and Farriers as guards), **The Susanoo Shuffle**
  (rank 10, level 70, 1,500 points: Orochi), **Better Than One** (Lebros
  Cavern, rank 10, level 70, 1,500 points: Black Shuck), **Shooting Down
  the Baron** (Periqia, rank 4, level 60, 15 minutes, 1,100 points: the
  Black Baron, five Periqia Pugils as guards), **Stop the Bloodshed**
  (rank 6, level 50, 1,000 points: all 35 Augmented Chigoes, three Chigoe
  Breeders as guards), **The Price is Right** (rank 10, level 70, 1,500
  points: King Goldemar) and **Bellerophon's Bliss** (Ilrusi Atoll, rank
  10, level 70, 1,500 points: Khimaira 14X, Martial Maestro Megomak as a
  guard). Each area's commander, staging point and rune serve them as the
  others. ENGINE-AUTHORED, the start: no source holds one the engine can
  use, so a rule picks it from the starts the sources name in the area
  (LandSandBoat's instance rows, also commented-out ones, and its spawn
  file's entrance comments; the table's `entrance` rows): the floor
  walked from a start (`world_core::navigation::Reach`, a 2 m grid whose
  every step is taken by the walking physics) must reach every target
  and every post a warping monster stands at (the Black Baron's: under
  the rule's first form, targets only, Periqia's riser landing rule 2
  would have moved Shooting Down the Baron to Seagull Grounded's start,
  from which one of his posts is not reached); Bloody Rondo (Leujaoam
  Sanctum, above) takes the same rule;
  the mission's own entrance if it does (Sagelord Elimination, Marids in
  the Mist, The Price is Right and Bellerophon's Bliss; the first two
  started at Preemptive Strike's start until the Training Grounds took
  riser landing rule 2, which lets the walk through the area's doorway
  sills), else the area's entrance nearest the targets whose floor does
  (Shooting Down the Baron and Stop the Bloodshed at Periqia's instance
  5600 start), else the floor cell
  some 40 m walked from the first target (The Susanoo Shuffle and Better
  Than One, which no named start reaches). The Rune of Release stands at
  the start and its line names no map square. Owned-data tests
  (`assault_*_unscripted_starts_reach_their_targets`) recompute the rule
  on the owned collision and walk from each start to every target.
- **Every carried mission is reachable on the owned collision.** The
  owned-data tests `assault_*_missions_reach_what_they_need` (one per
  instance area, in asset-cache) fill the character's reach from each
  carried mission's start (`world_core::navigation::Reach::by_player`:
  1 m cells, each step the straight walking-physics step, also run with
  the player's own body and the original movement rules where it climbs
  0.5 m or more, and, where the floor beyond lies 0.6 m or more lower
  (over a gap with no floor, the floor a cell or two further on and at
  most 6 m below),
  the player's body run off the ledge, so drops are taken one way and
  only where no walked way is 20 m shorter)
  and assert that it comes within 3 m of every monster that stands as
  the run opens (not the pets and forms, which join beside their master
  or former), every gate, hatch, helper, mining point, escort, ally and
  warping monster's post, and the Rune of Release; where the way to a
  place takes a drop, the floor from the drop's landing must reach the
  rune too, so no drop strands the character (proved by a way walked
  back from the rune, a walked way on from the landing, or the
  character's reach filled from the landing). The authority tests
  `*_is_walked_on_the_owned_collision` (Leujaoam Sanctum, Periqia,
  Ilrusi Atoll) drive the player with movement input along that way
  from a mission's start to one of its monsters and on to the rune;
  `imperial_agent_rescue_is_played_on_the_owned_collision` does so for
  the Training Grounds. Periqia and Leujaoam Sanctum now take riser
  landing rule 2 (`collision::SLOPED_LANDING_SCENES`) as the Training
  Grounds and Nashmau do. Periqia's doorways share one threshold whose
  riser (0.34 m tall, 0.19 m deep) meets a floor tilted about 4 degrees
  at its lower edge, so under rule 1 every doorway stopped the
  character: the walk from Seagull Grounded's start covered 3,680 cells
  and none of its 18 monsters (under rule 2 some 45,000 and all of
  them). Leujaoam Sanctum's terraces and trench feet are stepped in
  risers up to 0.5 m whose landings are sloped faces: rule 1 takes 776
  of its risers for steps, rule 2 26,641, and the character's reach from
  Leujaoam Cleansing's start reaches every worm under rule 2 (measured
  with an earlier, stricter climb check: some 43,000 cells of 1 m under
  rule 1, some 152,000 under rule 2). Red versus Blue's start
  (LandSandBoat's) stands on a terrace whose edge meets the floor some
  4 m below across a strip with no floor to stand on; the character
  reaches the fight by running off that edge. The other misses the
  coarse 2 m walk had reported (Ilrusi Atoll's Extermination and Golden
  Salvage targets, Lamia No.13's rune, Periqia's Requiem) are floor the
  character does reach, through rubble the 2 m grid did not thread or
  by a drop.
  The fights (BG-Wiki's facts where it gives them, LandSandBoat's rows;
  the fight rules and pets below): Sagelord Molaal Ja flees as he is hurt
  and warps out at 15 % of his HP, which meets the objective; the Black
  Baron starts at one of five places and warps a short time into each
  fight; Black Shuck calls six Nocuous Infernos; King Goldemar calls his
  five weapons one at a time; the beastmaster Trainees call their
  lizards. ENGINE-AUTHORED, the fights: Sagelord flees at 60 and 30 % (the
  wiki gives no share) to one of three Trainees' rows, drawn; the Baron's
  places are his row and four Augmented Chigoe rows in Periqia's tunnels
  (the wiki names the middle and four tunnels, no coordinates), his warp
  30 seconds into each fight; a warped monster keeps its HP, and stands
  at its new place once nothing fights (the mission's monsters leave the
  area and join again, as Nyzul Isle's floors are placed); Black Shuck's
  Infernos all stand at half his HP (LandSandBoat has six rows, the wiki
  says eight), King Goldemar's weapons 30 seconds into his fight and
  every minute after while one is not up, five at most (the wiki gives
  no times; the Bloody Daggers row at 0,0,0 left out); the Trainees'
  five lizard rows (at 1,1,1) are given to the five beastmaster
  Trainees, three by the next-id pairing LandSandBoat's Warder script
  uses, and called as a field beastmaster calls (as it engages, again 70
  seconds after while its pet is not up). The Marids are not captured
  (Zimahd's darts left out), and the Chigoes they call are left out (three
  Chigoe rows for eight Marids, and no source pairs them); the wiki's
  fourth Chigoe Breeder and the Breeders' return are left out; one Augmented Chigoe, whose row is atop
  a ledge the walk does not reach, stands at the nearest floor the walk
  reaches, 7 m away; Megomak's dice are left out; the four
  Trainees on look 1619 and Khimaira 14X (look 1805) are drawn on the Hume
  stand-in (no hostile owned rig; King Goldemar's look 1839 converts with
  `monster_models probe` and has its own monster row); no lockbox loot.
- **Imperial Agent Rescue** (the Training Grounds, rank 1, level 60,
  30 minutes, 1,100 points; BG-Wiki's facts, LandSandBoat's
  `imperial_agent_rescue.lua`, its gate, Warder and pot hatch scripts as
  a behaviour reference and its spawn, NPC and instance rows as data):
  Isdebaaq gives the orders, Daswil the armband, and the seal carries the
  character to LandSandBoat's instance start. Eleven Mamool Ja Warders
  stand as guards (the three beastmasters call their lizards); three
  Dilapidated Gates and three Pot Hatches stand as objects; each
  standing gate closes its doorway to the character, companions and
  monsters, as a closed field door does; a Warder's Firespit, Axe Throw
  or Stave Toss used within 10 m of a standing gate strikes the gate
  instead of its target one time in two (LandSandBoat's chance), four
  Firespits or one throw breaking it, which opens its doorway; a hatch
  opens once the gate before it is broken, and the one drawn per run
  holds the agent Brujeel, which meets the objective and unlocks the rune
  (J-8). The owned-data test
  `assault_imperial_agent_rescue_gates_open_the_way_to_the_hatches` walks
  the owned collision with the doorways as in play: from the start and
  from the rune the walk comes within 5 m of every gate and near no
  hatch, and with one gate broken it reaches the hatch behind that gate
  and no other. The Training Grounds' collision takes riser landing
  rule 2 (`collision::SLOPED_LANDING_SCENES`): every doorway in the area
  has a sill whose far face's lower edge sits about 1.4 cm under the
  sloping floor before it, which rule 1 does not take for a step, so
  before this every doorway stopped the character (and the walk from
  this mission's start ended at its first doorway). The owned-data
  authority test `imperial_agent_rescue_is_played_on_the_owned_collision`
  plays it on the owned collision with the authority's own movement:
  from the start to the drawn hatch's gate, stopped by its doorway, the
  gate broken by a Warder's Axe Throw, through to the hatch (the agent
  found) and back to the rune, which carries the character out. One
  Warder's row lies on a slope that does not bear its body, which made
  every monster of the mission fail to join on the owned collision; an
  Assault monster whose row does not bear it now stands at the nearest
  spot that does (ENGINE-AUTHORED, as the instance battles' monsters;
  a row that bears it is kept). ENGINE-AUTHORED, as
  carried: a standing gate's doorway is a 6 m square box 4 m tall about
  the gate (`assault::Gate::doorway`; in the game the gate stands in a
  door of the zone that its breaking opens, and the engine does not bind
  the area's doors); the area's other doors, closed in LandSandBoat's
  rows, are not closed in the engine; the gates are objects the
  character cannot strike (the wiki's way: the Mamool Ja are made to
  break them) and the Warder's facing check is left out; the Warders,
  whose LandSandBoat templates exist only per job, use the first one's
  moves (Mamool Ja Warder bst's list); Brujeel's appearance, lines and
  warp are a battle log line; the lizards are called as their Warders
  fight, not 5 seconds after they spawn; no lockbox loot. Not yet played
  in the viewer.
- **Finds: Saving Private Ryaaf and Building Bridges** (Periqia;
  BG-Wiki's facts, LandSandBoat's spawn and NPC rows): a `find` row is
  an object or NPC found by examining it, and the mission is met when
  every one of its finds has been found (examined again, a find counts
  once). **Saving Private Ryaaf** (rank 3, level 70, 30 minutes, 1,210
  points): the captives Ryaaf, Balarahb and Rhagmakah are rescued by
  examining them; the 15 Cursed Chigoes and 8 Experimental Undead stand
  as guards at their rows. **Building Bridges** (rank 5, level 70, 15
  minutes, 1,200 points): the four Bridge Switches are thrown, in any
  order. Lageegee gives the orders, Nahshib the armband, the Dvucca Isle
  seal leads in. ENGINE-AUTHORED: both start by the unscripted missions'
  rule (above): Saving Private Ryaaf at its own entrance, Building
  Bridges, which has none, at Periqia's instance 5600 start (the area's
  entrance nearest its switches whose floor reaches them all, as for
  Shooting Down the Baron); the rune stands at the start and its line
  names no square. Rhagmakah's row lies inside a dais whose top the
  character's reach does not climb; he stands at the nearest floor that
  reach comes to, 8 m away (at the height of the room's Cursed Chigoe
  row). The captives stand at LandSandBoat's one
  row each: the wiki's hooded figures, the Fomors among them and its five
  placings drawn per run are left out (no source places them). Building
  Bridges' Lamiae, which send a character they catch back to the start,
  are left out (LandSandBoat's rows hold no place for them), so it has
  no monsters. The captives' and switches' lines are the engine's; no
  lockbox loot. The owned-data reach tests walk from the start to every
  captive, switch and guard; the authority tests play each to success
  and to failure by the time limit. Not yet played in the viewer.
- **A race: Supplies Recovery** (Leujaoam Sanctum, rank 6, level 70,
  30 minutes, 1,000 points; BG-Wiki's facts, LandSandBoat's spawn and NPC
  rows): Yahsra gives the orders, Nareema the armband, the Azouph Isle
  seal leads in. LandSandBoat's ten Imps stand, and the Immortals
  Gasharyad and Salimuhl stand beside the character as NPC allies (as
  Red versus Blue's red team: they follow it and strike its enemy). Each
  Imp felled is a supply: the Immortals' when their blow ended its fight,
  else the character's, with a battle log line giving both counts. Six
  first wins the race (the character's sixth unlocks the rune; the
  Immortals' sixth fails the mission: 100 points, and out); once every
  Imp is felled the side holding more wins, a tie the Immortals'.
  ENGINE-AUTHORED: the start and the rune are at Kuihlud's row (the wiki
  puts both by him); Kuihlud is not drawn and the Imps stand from the
  start (his talk that calls them is left out); every Imp gives a supply
  (the wiki: not all do; no rate is known) and the felling blow decides
  whose it is (the wiki says only that the Immortals can take one the
  party felled); the supplies are a count, not temporary items; the
  Immortals are allies, not a lead whose fall fails the mission; no
  lockbox loot. The reach test walks from the start to every Imp and
  both Immortals; the authority tests play the race won (an Immortal's
  blow felling one Imp, the character's six) and lost (the Immortals'
  six; a five-to-five tie). Not yet played in the viewer.
- **Fight rules and pets** (`world_core::fight_rules`, shared with
  Limbus's sectors; `world_core::monster_pets`). An Assault mission's
  `fight` rows time a monster's rule as a Limbus sector's do (as it
  engages, N seconds into its first or each fight, at an HP share, at a
  drawn time out of a fight, or as the mission opens) and act on it: a
  warp (the monster leaves its fight and stands at another of its
  places), a leave (it leaves the area, counted as its defeat) or a
  become (its form stands where it stood and counts in its stead). Its
  `pet` rows are read by `world_core::monster_pets` with that table's
  own: the pet joins unseen beside its master and stands when the
  master's call rule calls it. The mission's monsters join the area
  once nothing fights (on arrival, and again after a warp).
  ENGINE-AUTHORED: a mission monster whose LandSandBoat templates exist
  only per job (the Mamool Ja Trainees and Warders) takes the TP moves
  of the first of them by name.
- **Engine-placed layouts.** A mission whose monsters or objects no
  source places (LandSandBoat's rows at 0,0,0, BG-Wiki's places only on
  its map images) is laid out by a placement rule (ENGINE-AUTHORED,
  `world_core::assault::spread`, the table's `place` rows): its rows
  stand at places the area's own LandSandBoat rows hold (other
  missions' monsters and finds, none within 20 m of the start) inside a
  region the engine chose from the wiki's directions, the first nearest
  the region's middle and each next the farthest from those taken.
  Nothing is drawn or read from the install, so every install lays it
  out alike; the layouts are the engine's, not retail's, and the owned
  reach tests prove every place is reached from the start. Engine-placed:
  Siegemaster Assassination, The Double Agent, Operation: Snake Eyes,
  Defuse the Threat, Wake the Puppet, Azure Experiments and Evade and
  Escape.
- **Azure Experiments** (Leujaoam Sanctum, rank 7, level 70, 30
  minutes, 1,000 points; BG-Wiki's facts, LandSandBoat's ten Lamia rows
  for their levels and look): Yahsra gives the orders, Nareema the
  armband, the Azouph Isle seal leads in. The four Lamia Prosectors,
  three Bowyers and three Sharpers stand at once by the placement rule
  over the Imps' quarter west of the start and the Conies' to the south,
  and all ten defeated meet the objective. ENGINE-AUTHORED: the wiki's
  grafts from Nareema, each calling one group of two or three Lamiae,
  and its four groups' spots are left out; the mission starts and ends
  as the other Leujaoam missions (Leujaoam Cleansing's start and rune;
  the wiki's G-7 is not used); no lockbox loot. The reach test walks
  from the start to every Lamia and back to the rune; the authority tests
  play it through the commander to success and to failure by the time
  limit. Not yet played in the viewer.
- **Operation: Black Pearl** (Lebros Cavern, rank 9, level 70, 30
  minutes; BG-Wiki's facts, LandSandBoat's rows for the monsters' levels
  and look): Famad gives the orders, Waudeen the armband, the Halvung
  seal leads in. Jorporbor the Hellraker and his first wave (four Troll
  Combatants and five each of Wamouracampa, Crimson Erucas and
  Vulcanian Bombs, guards) stand by the placement rule over the
  cavern's north and east; his fall meets the objective.
  ENGINE-AUTHORED: the later waves, Princess Kadjaya and Whyjham to
  protect, the three lookouts and Jorporbor's hiding are left out;
  1,200 points (the wiki gives none); the start by the unscripted
  missions' rule (Wamoura Farm Raid's entrance), the rune there; no
  lockbox loot. Reach and start-rule tests on the owned collision;
  authority tests to success and to failure by the time limit. Not yet
  played in the viewer.
- **Blitzkrieg** (the Training Grounds, rank 7, level 70, 30 minutes;
  BG-Wiki's facts, LandSandBoat's rows for the Molted monsters' and the
  Festive Firedrake's levels and look): Isdebaaq gives the orders,
  Daswil the armband, the Mamool Ja seal leads in. The 25 Molted
  monsters and the Firedrake stand at once by the placement rule over
  the Marids' and the Sagelord's quarters, all targets; all 26 defeated
  meet the objective. ENGINE-AUTHORED: the wiki's 200 falls in waves
  and Bluethunder Kaqool Ja with his key and caged prisoner are left
  out; 1,000 points (the wiki gives none; the other rank-7 missions');
  the start by the unscripted missions' rule (Preemptive Strike's
  entrance), the rune there; no lockbox loot. Reach and start-rule tests
  on the owned collision; authority test played through. Not yet played
  in the viewer.
- **Egg Conservation** (Lebros Cavern, rank 8, level 70, 30 minutes,
  1,333 points; BG-Wiki's facts, LandSandBoat's rows for the six Qiqirn
  Egglers' levels and look): Famad gives the orders, Waudeen the
  armband, the Halvung seal leads in. The Egglers stand by the placement
  rule over the cavern, all targets; all six defeated meet the
  objective. ENGINE-AUTHORED: the wiki's 15 falls, the Apkallu flock to
  keep alive and its failure are left out; the start by the unscripted
  missions' rule (Excavation Duty's entrance), the rune there, its line
  naming no square; no lockbox loot. Reach and start-rule tests on the
  owned collision; authority test played through. Not yet played in the
  viewer.
- **Searat Salvation** (Ilrusi Atoll, rank 5, level 60, 15 minutes,
  1,166 points; BG-Wiki's facts, LandSandBoat's rows for the five
  Qiqirn Divers): Bhoy Yhupplo gives the orders, Meyaada the armband,
  the Ilrusi seal leads in. The divers stand by the placement rule over
  Golden Salvage's quarter; each examined is sent back to its chief,
  and the fifth meets the objective. ENGINE-AUTHORED: leading each
  diver on foot to the Qiqirn Chief Diver, the Giant Orobons that chase
  them, the rune after the first diver and the points for fewer are
  left out; the start by the unscripted missions' rule (Golden Salvage's
  entrance), the rune there; the divers' lines; no lockbox loot. Reach
  and start-rule tests on the owned collision; authority tests to
  success and to failure by the time limit. Not yet played in the
  viewer.
- **Azure Ailments** (Mamool Ja Training Grounds, rank 9, level 70, 30
  minutes, 1,000 points; BG-Wiki's facts, LandSandBoat's rows for
  Garjham and the 62 monsters' levels and look): the mission starts
  beside Garjham, the rune there. Speaking to him records every negative
  status the character has; the third distinct one meets the objective.
  ENGINE-AUTHORED: any negative status the engine's monster moves give
  counts (the wiki names seven, of which Amnesia, Bio and Slow are not
  modelled on the character); the eight kinds of monsters (guards)
  placed by the placement rule; the second word to unlock the rune is
  left out; Garjham's lines; no lockbox loot. Reach and start-rule tests
  on the owned collision; authority test played through. Not yet played
  in the viewer.
- **Escort Professor Chanoix** (Leujaoam Sanctum, rank 3, level 60, 30
  minutes, 1,100 points; BG-Wiki's facts, LandSandBoat's rows for
  Clavauert B Chanoix and the nine Frozen Bones' and seven Gelid Bhoots'
  levels and look): the professor stands beside the start as the lead
  ally, follows the character and fights beside it; his fall fails the
  mission, and bringing him within 8 m of the goal meets the objective.
  ENGINE-AUTHORED: the goal (the wiki gives the site's rooms only on a
  map; the engine uses Supplies Recovery's start room), his place and
  level, the monsters (guards) placed by the placement rule; his setting
  off when passed, his pauses and the Bhoots' Blizzaga III are left out;
  no lockbox loot. Reach and start-rule tests on the owned collision;
  authority tests to success and to failure when the professor falls.
  Not yet played in the viewer.
- **Counting Sheep** (Leujaoam Sanctum, rank 5, level 60, 15 minutes,
  1,166 points; BG-Wiki's facts, LandSandBoat's rows for the five
  Karakul): the Karakul stand by the placement rule over the Conies'
  quarter; examining one leads it out, and the first meets the
  objective. ENGINE-AUTHORED: the Qiqirn Shepherds and their fees, the
  ice walls, mines and the Mine Baron, Greengrocer and Dealer, and the
  points for more sheep are left out; the sheep's lines; no lockbox
  loot. Reach and start-rule tests on the owned collision; authority
  test played through. Not yet played in the viewer.
- **Breaking Morale** (Mamool Ja Training Grounds, rank 4, level 60, 15
  minutes, 1,333 points; BG-Wiki's facts, LandSandBoat's rows for the
  Supplies Crates, Quhaaja, and the eighteen Mamool Ja Recruits' and
  Trainers' levels and look): five of the eight crates stand at their
  rows (three stand where the character's reach does not come, and are
  left out); the Recruits and Trainers stand as guards by the placement
  rule over the crates' quarter and the Marids'. Taking supplies from
  one crate meets the objective. ENGINE-AUTHORED: carrying them back to
  Quhaaja, being caught and sent away, and the points for more are left
  out; the mission starts beside Quhaaja, the rune there; the crates'
  lines; no lockbox loot. Reach and start-rule tests on the owned
  collision; authority test played through. Not yet played in the
  viewer.
- **Imperial Treasure Retrieval** (Mamool Ja Training Grounds, rank 6,
  level 50, 15 minutes; BG-Wiki's facts, LandSandBoat's rows for the
  nine Coffers): taking a gem from one coffer meets the objective.
  ENGINE-AUTHORED: 1,000 points (the wiki gives none; as the other
  rank-6 missions), the Mamool Ja Savage's tag game, Zahakahm and the
  points for more gems are left out; the start by the unscripted
  missions' rule, the rune there; the coffers' lines; no lockbox loot.
  Reach and start-rule tests on the owned collision; authority test
  played through. Not yet played in the viewer.
- **Lebros Supplies** (Lebros Cavern, rank 2, level 60, 30 minutes,
  1,200 points; BG-Wiki's facts, LandSandBoat's rows for the twelve
  Imperial Stormers and the six Crimson Erucas): the soldiers stand by
  the placement rule over the cavern (LandSandBoat stands them all at
  one place), the Erucas at their rows as guards; feeding each
  (examining it) counts, and the twelfth meets the objective. ENGINE-
  AUTHORED: Yazuhma's dishes and the points each soldier needs are left
  out; the start by the unscripted missions' rule (Excavation Duty's
  entrance), the rune there; the soldiers' lines; no lockbox loot.
  Authority tests to success and to failure by the time limit. Reach and
  start-rule tests on the owned collision; authority test played
  through. Not yet played in the viewer.
- **Apkallu Breeding** (Lebros Cavern, rank 6, level 60, 15 minutes,
  1,300 points; BG-Wiki's facts, LandSandBoat's rows for the sixteen
  Lebros Apkallu and the seven Vulcanian Bombs): the apkallu and the
  Bombs (guards) stand by the placement rule over the cavern; two sent
  off to their mates (examined) meet the objective. ENGINE-AUTHORED:
  their sexes, the pairing by call words, their following, Rhap Nelhah
  and the points for more pairs are left out; the start by the
  unscripted missions' rule, the rune there; the apkallu's lines; no
  lockbox loot. Reach and start-rule tests on the owned collision;
  authority test played through. Not yet played in the viewer.
- **Apkallu Seizure** (Ilrusi Atoll, rank 6, level 70, 30 minutes, 1,166
  points; BG-Wiki's facts, LandSandBoat's rows for the five Fairy
  Apkallu and the eight Kelp Pugils): the apkallu and the Pugils
  (guards) stand by the placement rule over Golden Salvage's quarter;
  one herded (examined) meets the objective. ENGINE-AUTHORED: the Hamsi,
  the bow and welcome, the herding itself and the professor are left
  out; the start by the unscripted missions' rule (Golden Salvage's
  entrance), the rune there; the apkallu's lines; no lockbox loot. Reach
  and start-rule tests on the owned collision; authority test played
  through. Not yet played in the viewer.
- **Lost and Found** (Ilrusi Atoll, rank 7, level 60, 30 minutes, 1,000
  points; BG-Wiki's facts, LandSandBoat's rows for the fifteen ??? and
  Tian Tian's place): the ??? stand by the placement rule over the
  atoll's south; one, drawn per run, holds the ring and meets the
  objective; another searched says how far the ring is, at no cost.
  ENGINE-AUTHORED: Tian Tian's following and her divination's grades,
  the Kelp Crabs and Kulshedras and the Seaweed are left out; the
  mission starts at Tian Tian's place, the rune there; the spots' lines;
  no lockbox loot. Reach and start-rule tests on the owned collision;
  authority test played through. Not yet played in the viewer.
- **Desperately Seeking Cephalopods** (Ilrusi Atoll, rank 9, level 70,
  30 minutes, 1,650 points; BG-Wiki's facts, LandSandBoat's rows for the
  Orobon and the 30 Qiqirn Pecheurs): the Orobon (a boss) stands by the
  placement rule among the Pecheurs (guards, at their rows); its fall
  meets the objective. ENGINE-AUTHORED: fishing it up, the other fished
  monsters, the fishermen's directions and handing the ahtapot to the
  commander are left out; the start by the unscripted missions' rule,
  the rune there; no lockbox loot. Reach and start-rule tests on the
  owned collision; authority test played through. Not yet played in the
  viewer.
- **Demolition Duty** (Ilrusi Atoll, rank 4, level 50, 30 minutes,
  1,000 points; BG-Wiki's facts, LandSandBoat's rows for the five
  Wreckage and the eight Imps' levels and look): Bhoy Yhupplo gives the
  orders, Meyaada the armband, the Ilrusi seal leads in. The wrecks and
  the Imps (guards) stand by the placement rule over Golden Salvage's
  quarter; each wreck examined is brought down, and the fifth meets the
  objective. ENGINE-AUTHORED: the automaton that alone harms a wreck,
  the Carrion Crabs its strikes call and the word with the commander
  before the rune are left out; the start by the unscripted missions'
  rule (Golden Salvage's entrance), the rune there; the wrecks' lines;
  no lockbox loot. Reach and start-rule tests on the owned collision;
  authority tests to success and to failure by the time limit. Not yet
  played in the viewer.
- **Deserter** (Ilrusi Atoll, rank 8, level 70, 30 minutes; BG-Wiki's
  facts, LandSandBoat's rows for the Lamiae, Merrows and Draugars and
  the entrance): Bhoy Yhupplo gives the orders, Meyaada the armband, the
  Ilrusi seal leads in. The eleven Lamiae and Merrows stand at their
  rows, all targets, and the ten Draugars as guards; all eleven defeated
  meet the objective. ENGINE-AUTHORED: a defeat stands for the wiki's
  subdual by a broken weapon (left out, as are the subdued turning to
  NPCs and finishing early); one Merrow row the character's reach from
  the entrance does not come to is left out; 1,333 points (the wiki
  gives none; the other rank-8 missions'); the rune at the start, its
  line naming no square; no lockbox loot. Reach test on the owned
  collision; authority tests to success and to failure by the time
  limit. Not yet played in the viewer.
- **Evade and Escape** (Lebros Cavern, rank 4, level 70, 30 minutes,
  1,000 points; BG-Wiki's facts, LandSandBoat's rows for the three
  Dahaks' levels and look and the three Switches): Famad gives the
  orders, Waudeen the armband, the Halvung seal leads in. The switches
  and the Dahaks (guards) stand by the placement rule over the cavern,
  Black Shuck's room aside; each switch examined is pressed and stays
  so, and the third meets the objective. ENGINE-AUTHORED: the wiki's
  draw of three switches from seven dead ends, their five minutes and
  the press of all three together are left out; the start by the
  unscripted missions' rule (Excavation Duty's entrance), the rune there
  and its line naming no square (the wiki's H-8 is not used); the
  switches' lines; no lockbox loot. The reach test walks from the start
  to every switch and Dahak and back to the rune; the authority tests
  play it through the commander to success and to failure by the time
  limit. Not yet played in the viewer.
- **A mission of look-alikes: Siegemaster Assassination** (Lebros
  Cavern, rank 5, level 70, 30 minutes, 1,100 points; BG-Wiki's facts,
  LandSandBoat's spawn rows for the eight Old Trolls' levels and look):
  Famad gives the orders, Waudeen the armband, the Halvung seal leads in.
  The eight Old Trolls stand by the placement rule over the Troll
  Fugitives' quarter of the cavern; one, drawn per run, is Borgerlur in
  disguise, and his fall meets the objective (the others' count for
  nothing). ENGINE-AUTHORED: the start by the unscripted missions' rule
  (Troll Fugitives' entrance), the rune there and its line naming no
  square (the wiki's G-7 is not used); the trolls' repops (every 3
  minutes 45 seconds) are left out and the others stay once he falls;
  no lockbox loot. The reach test walks from the start to every troll;
  the authority tests play it through the commander to success and to
  failure by the time limit. Not yet played in the viewer.
- **A mission of suspects: The Double Agent** (the Training Grounds,
  rank 5, level 70, 30 minutes, 1,200 points; BG-Wiki's facts,
  LandSandBoat's rows for the 26 Qiqirn Spies and the nine Puks' levels
  and look): Isdebaaq gives the orders, Daswil the armband, the Mamool
  Ja seal leads in. The spies and Puks stand by the placement rule over
  the Marids' and the Sagelord's quarters (not Preemptive Strike's
  sunken hall, from which the character does not climb back). One spy,
  drawn per run, is the double agent; examining a spy accuses it: the
  double agent meets the objective, any other costs 66 points (the
  wiki's) and says how many yalms off the double agent is. The Puks are
  guards. ENGINE-AUTHORED: the distance line (the wiki's spies answer a
  talk menu: close, far, a distance, or nothing), the start by the
  unscripted missions' rule (Preemptive Strike's entrance) with the rune
  there, naming no square (the wiki's I-8 is not used); the Puks' quick
  respawns are left out; no lockbox loot. The reach test walks from the
  start to every spy and Puk; the authority tests play it through the
  commander, with two false accusations, to success (the points less
  132) and to failure by the time limit. Not yet played in the viewer.
- **Operation: Snake Eyes** (Periqia, rank 8, level 70, 30 minutes,
  1,333 points; BG-Wiki's facts, LandSandBoat's rows for levels and
  looks): Lageegee gives the orders. Its monsters stand by the placement
  rule over Stop the Bloodshed's tunnels: four Qutrubs, Merrow No.16,
  Lamia No.14 and Lamia No.17 are its targets, the five Merrow
  Shadowdancers guards. ENGINE-AUTHORED: the first of LandSandBoat's five
  Qutrub rows is left out (its owned row is the chapter-five passage's
  Periqia field Qutrub), so seven defeats meet it; the generals Karazahm
  and Umarid, whose deaths fail the mission on the wiki, are left out,
  and Lamia No.17 stands from the start (the wiki: once Umarid is below
  half his HP); the doors its fights unlock are not modelled; the start
  by the unscripted missions' rule (instance 5600's), the rune there,
  naming no square (the wiki's I-5 is not used); no lockbox loot. The
  reach test walks from the start to every monster; the authority tests
  play it through the commander to success and to failure by the time
  limit. Not yet played in the viewer.
- **Defuse the Threat** (Periqia, rank 7, level 60, 30 minutes, 1,600
  points; BG-Wiki's facts, LandSandBoat's rows for the 15 Qiqirn Mines
  and the seven Qiqirn Miners): Lageegee gives the orders. Mines and
  Miners stand by the placement rule over Saving Private Ryaaf's halls;
  each mine examined is defused, and all 15 defused meet the objective;
  the Miners are guards. ENGINE-AUTHORED: the mines stand visible (the
  wiki's are hidden, with a 30-second timer as one is approached, and
  detonate; all detonated fails the mission), the start by the
  unscripted missions' rule (instance 5600's, as Building Bridges'),
  with the rune there, naming no square (the wiki's H-9 is not used);
  the mines' lines; no lockbox loot. The reach test walks from the start
  to every mine and Miner; the authority tests
  play it through the commander to success and to failure by the time
  limit. Not yet played in the viewer.
- **Wake the Puppet** (Periqia, rank 9, level 70, 30 minutes, 1,200
  points; BG-Wiki's facts, LandSandBoat's six Maymun rows): Lageegee
  gives the orders. The six automatons stand by the placement rule over
  Requiem's halls; examining one wakes it and sends it back, and four
  woken meet the objective. ENGINE-AUTHORED: the wiki's rooms and their
  draw, the escort back to Adeeha, the Wights that go for a woken puppet
  and the points for more than four are left out; the start by the
  unscripted missions' rule with the rune there, naming no square; the
  puppets' lines; no lockbox loot. The reach test walks from the start
  to every puppet; the authority tests play it through the commander to
  success and to failure by the time limit. Not yet played in the viewer.
- **Not served, and why.** The other 18 missions: LandSandBoat scripts
  none of them and holds
  an instance start and entity list for none but Lebros Supplies; their
  objectives on BG-Wiki need mechanics the engine does not have (competing
  NPC teams, finding hidden NPCs among
  disguised monsters, subduing by breaking weapons, darts, emotes, land
  mines, stolen supplies, waves), or more of the wiki's facts than it
  gives (places of monsters and NPCs LandSandBoat leaves at 0,0,0 or at
  one spot, and escort routes the wiki shows only as map images). With
  escorts and allies carried, Escort Professor Chanoix stays out: its
  professor and all its Frozen Bones and Gelid Bhoots are at 0,0,0 in
  LandSandBoat's rows and no source holds his route. With
  temporary items carried, the ones that use them stay out for other
  reasons: Counting Sheep (its Pickaxe and Sickle trades and the Qiqirn
  Shepherds' escort), Lebros Supplies (the twelve Imperial Stormers to
  feed stand at one LandSandBoat spot, and the wiki names only their
  directions) and Desperately Seeking Cephalopods (fishing for an Orobon
  with dropped rods and the fishermen's hints).
  The commanders refuse those missions with a battle log line (the tag
  kept). Nyzul Isle Investigation (mission 51) is its own module, below.

Nyzul Isle Investigation (`world_core::nyzul`; LandSandBoat ships it
switched off and builds every floor by script: `globals/nyzul.lua`,
`globals/nyzul/floor_generation.lua` and `pathos.lua` and the Nyzul Isle
instance, rune, lamp and Sorrowful Sage scripts read as a behaviour
reference; its layouts, spots, starting floors, monster ranges and Vigil
weapons as data, `content/lsb/nyzul.tsv`, with BG-Wiki facts for the
time, objectives, boss floors and tokens; the owned client's entity
names, ids and events; not played in the viewer):
- **Orders and entry.** The Sorrowful Sage (Whitegate, owned event 278;
  284 below rank 1) gives the Nyzul Isle Assault Orders and map for the
  Imperial Army ID tag (answer `1 | 51 << 4`); mission 51 is taken in the
  Assault record, so Rytaal settles it. The Alzadaal Undersea Ruins'
  Runic Seal (the owned row the Treasures of Aht Urhgan stand-in also
  uses; it answers a holder of the orders) carries a character of level
  75 or more to the entry room (instance 7704's start), the orders spent;
  30 minutes run from there with Assault's warnings.
- **Disc and floors.** The entry room's Rune of Transfer issues the
  Runic Disc (a quest-log key item) to a new user, then plays its floor
  menu (owned event 94): floor 1, and floor `5 n + 1` once the disc
  records floor `5 n`, for 0 to 1,900 tokens. Each floor is drawn from
  the run's seed by `nyzul::generate`: every twentieth a boss floor (an
  Archaic Rampart and Adamantoise, Behemoth or Fafnir to floor 40,
  Khimaira, Hydra or Cerberus after); otherwise a free floor (1 in 30,
  once a run, met 9 s after the arrival) or one of the five objectives
  (not the last floor's) on one of 17 layouts: eliminate the enemy
  leader, the specified enemy (the first of the family drawn), the
  specified enemies (2 to 5 of one of seven groups), all enemies (the
  gears excepted) or activate all lamps (one to register, three at once,
  three to five in order), with the Archaic Gears and their rule on 5
  floors in 30 (avoid discovery: a gear the aggression scan sets on the
  character takes the penalty; do not destroy: a gear's fall does), the
  Ramparts, Dahak, up to two notorious monsters of the floor's band and
  parity and 6 to 12 of one of 16 families, each on its own spot of the
  layout. The floor's monsters (349 quest monsters, caller Nyzul) join at
  their spots and the last floor's leave as the character goes up.
- **Runes and tokens.** The objective met, the floor's Rune of Transfer
  (owned event 201) goes up a floor (100 leads to 1) or out: the cleared
  floors' tokens (200, 10 more every five floors), less 117 for each token
  penalty, +10 % for the leader, are paid, the disc records the floor
  reached (at most 100) when the run began within its reach, and the
  character stands at Alzadaal's way out. Floor 100's boss gives the
  Runic Key and two Vigil weapons (the main job's and one of the twenty
  at random), and a notorious monster, leader or boss drops one at
  random 20 times in 100 (LandSandBoat's rate); each goes to the bag, or
  to the treasure pool when it is full or the weapon is already held.
  The Vigil weapons are kept gear with LandSandBoat's weapon numbers, as
  the Assault weapons (above); the Inferno Claws is the saved item the
  Puppetmaster's Stringing study uses. Time running out or three minutes fallen pays nothing; a
  character restored in the investigation's rooms without a run is sent
  out. The disc's floor and the tokens are kept beside the save in a new
  `.nyzul` sidecar (`world_host::nyzul`, the pattern of `.assault`; no
  existing record changes; older saves load with none).
- **Looks.** 348 floor monsters are drawn with their LandSandBoat look's
  owned rig (11 new `lsb-model` rows from `monster_models probe`, 24 new
  event creature rigs, 348 entity rows); Khimaira's look (1805) converts
  with no export and is drawn with the Hume stand-in.
- **ENGINE-AUTHORED.** The party is the character alone (a lamp floor's
  counts for a party of one; no party-size token rate). The lamps are
  examined, not their event 3; a lamp lit at once stays lit 60 s
  (LandSandBoat's unconfirmed 6 s is too short for one character), and in
  the ordered rule a rightly pressed lamp stays lit for the next round,
  a wrong one goes out (BG-Wiki's behaviour, not LandSandBoat's reset).
  A pathos penalty and the rune's left/right menu are shown, not applied
  (no pathos effects); the transfer plays no cutscene; six monsters whose
  LandSandBoat level is 0 take 75; layout 16's arrival stands on the owned
  floor (y 0, LandSandBoat's -4); one spot of layout 17 that has no floor
  is left out, and so are one Draugar and one Psycheflayer whose ids are
  the stand-in's Nyzul Isle hostiles.
- **Temporary items** (`world_core::temporary_items`,
  `content/lsb/temporary-items.tsv`; LandSandBoat's `vending_box.lua`,
  `armoury_crate.lua`, `nyzul.lua` and item scripts, a BG-Wiki fact
  noted below). Arriving, the investigator holds the Undersea Ruins
  Fireflies. The entry room's Vending Box (owned row, LandSandBoat's
  place) plays its owned menu (event 202, the tokens, the held mask and
  the grades' costs 100, 200 and 300 tokens; BG-Wiki gives 50, 100 and
  150, LandSandBoat's are kept) while a run is open: each purchase is one
  answer (an item held already or out of reach buys nothing; "all" buys
  every item not held while the tokens last), and the viewer serves the
  menu's updates with the tokens and mask after each. A floor monster that
  is neither notorious nor a boss leaves an Armoury Crate (one of the four
  owned rows) where it fell at 6 in 100; examined, it plays its owned
  event 2 with one to three distinct items (LandSandBoat's list and
  amounts) and the answer takes one into the bag (refused while one is
  held); a crate goes when empty or as the floor ends. Leaving at a rune
  or failing empties the bag. BG-Wiki's list puts the Shepherd's Drink
  where LandSandBoat's table names the Sprinter's Drink twice.
  ENGINE-AUTHORED: the "preferred" answer buys nothing (no preferences
  kept); the crates' draws are the engine's.
- **Left out.** The Sage's vending preferences; the notorious monsters'
  Armoury Crates (their unappraised items are handed over as they fall); the boss floors' armour; Nyzul Isle Uncharted Area Survey
  (mission 52). Checked with event_run on an events cache baked for
  Nyzul Isle and Whitegate (`events.zones` now lists 77): the floor menu
  answers the group (picks 1 then Yes: 1; 2 then Yes: 2), the Rune of
  Transfer answers 1 (out) and 2 (up), the Sage's 284 plays; his 278
  stops at the client's level check (the runner is level 1), as the
  commanders' do.
- **Weapon skill points** (`world_core::weapon_points`,
  `content/lsb/vigil-weapons.tsv`: LandSandBoat's `UnlockingAMyth`,
  `item_weapon.unlock_points`, `ADDS_WEAPONSKILL`). A weapon skill whose
  first hit lands adds 5 points to the Vigil weapon that made it (the
  main hand's, or the ranged slot's for an archery or marksmanship skill)
  and 2 more per level of a skillchain it closes, up to the weapon's 250;
  a monster that checks "Too weak" gives none. Kept per weapon, not per
  item as LandSandBoat does: the Vigil weapons are RARE (one of each at
  a time, now refused a second copy as LandSandBoat does), so the two
  agree; a weapon thrown away loses its points. A Vigil weapon with all
  its points, worn, gives its job's mythic weapon skill (LandSandBoat's
  `BuildingCharWeaponSkills`). Kept beside the save in a new `.wsp`
  sidecar (`world_host::weapon_points`, record WSP1 with its own
  identity, the pattern of `.nyzul`; no existing record changes, older
  saves load with no points). ENGINE: the MP weapon skills (Starlight, Moonlight, Energy Steal and Drain) and
  pets' weapon skills add no points.
- **Unlocking a Myth** (Jeuno 102-121, one per job; LandSandBoat's
  `Unlocking_A_Myth_*.lua` and `jeuno/helpers.lua`): 20 quests in
  `quest-chains.tsv`. Zalsuhm (Lower Jeuno) begins the quest for the main
  job wearing its Vigil weapon (owned event 10086, the job's number
  passed); while it is under way he answers by the weapon's points
  (10091 a fifth or fewer, 10092 four fifths or fewer, 10093 short of
  all) or 10087 without it; with all 250 he plays 10088, the quest
  completes, the weapon is handed back and the job learns its mythic
  weapon skill, used from main level 75 with a weapon of its kind
  (LandSandBoat's `CanUseWeaponskill`; the Puppetmaster's opens the
  toolkit's Stringing Pummel). New quest rows: `myth` (a Vigil weapon
  shown with all its points, and the answers while short) and `mythic`
  (the weapon skill a quest teaches); `worn` may now follow a first
  step. The learned skill is read from the quest log (no new save field).
  ENGINE-AUTHORED: 10086 begins the quest whatever is answered
  (LandSandBoat's refusal, option 53, and Zalsuhm's upset wait are left
  out). Checked: event_run on an events cache baked for Lower Jeuno ends
  10085-10088 and 10091-10093 (10086 and 10088 with the Warrior's 1:
  zone work 0x1001 = 1); with the owned install every one of them is
  joined by Zalsuhm's block. Play tests: points credited, capped, refused
  on a too-weak monster, a level-1 chain's 7; the Warrior's quest from
  the worn axe to the full one; King's Justice used after it and with
  the unlocked axe worn; points and the learned quest through the host's
  save and Continue.
- **Later mythic steps: not carried.** BG-Wiki (facts only, read
  2026-12-03: Mythic_Weapons, Conqueror_(Level_75), Forging_a_New_Myth,
  Coming_Full_Circle, Unlocking_a_Myth) gives the mythic weapon's chain as
  four quests after Assault's Captain rank: An Imperial Heist; Duties,
  Tasks, and Deeds; Forging a New Myth (Nashmeira; the Palace Door gives
  the statless weapon; Tinnin's Fang, Sarameya's Hide and Tyger's Tail
  traded at Caedarva Mire's Seaprince's Tombstone for the Serpentking
  Zahak relief; Zahak, then Balrahn, fought from the Nyzul Isle Staging
  Point's Runic Seal; the relief shard); and Coming Full Circle (Balrahn,
  the tombstone, the Palace doors, Naja: the level 75 weapon). Later
  stages are Trials of the Magians. What the engine lacks for them:
  Assault's Captain rank (no LandSandBoat promotion script), the four
  quests (LandSandBoat names none and scripts none), the three Zeni
  notorious monsters' items, the Zahak and Balrahn fights, the mythic
  weapons as items (LandSandBoat's `item_basic` holds them, but no
  `item_weapon` row is carried) and the Magian trials. The older
  Alexandrite route is not on the pages read and is not carried either.

The Sky's three areas and their field monsters are in
the catalog, and its five gods can be reached (`world_core::sky`;
LandSandBoat's ??? scripts, drop lists and spawn rows; not played):
- Genbu: the Gem of the North from Zipacna (Ve'Lugannon Palace) and the
  Winterstone from Olla Grande, the last of the Shrine's three Ollas,
  whose ??? takes Ro'Maeve Water (an Aura Pot drop).
- Byakko: the Gem of the West from Despot (Ru'Aun Gardens) and the
  Autumnstone from Ullikummi, whose ??? in the Shrine takes Diorite (an
  Aura Statue drop).
- Suzaku: the Gem of the South from Brigandish Blade, whose ??? in the
  palace takes Curtana (the palace's other ??? gives it when it is not
  held, then hides for two or three hours), and the Summerstone from
  Faust (the Shrine).
- Seiryu: the Gem of the East from Steam Cleaner, whom eight of the
  palace's Detectors may call, and the Springstone from Mother Globe
  (the Shrine's timed notorious monster). Steam Cleaner is not one of
  a Detector's fight calls (those call its Caretaker): the fall of one of
  the eight draws its five calls at once (one in ten each is Steam
  Cleaner, so about two falls in five call him, at the Detector's spot),
  and he then rests two to four hours (session state).
- Kirin: the Shrine's ??? takes the four gods' seals.

Holding a ???'s items and examining it hands them over and calls its
monster (no trade window); each god drops its seal and its LandSandBoat
drop list. Items the engine does not carry (the gods' and notorious
monsters' weapons and armour) are left out, and the battle log counts
them. Called monsters stand until defeated or the area is left; their
idle despawn, Brigandish Blade's 1 % invulnerability and the Curtana
???'s sixteen moving spots are not carried, nor Mother Globe's Slave
Globes or Kirin's Astral Flow. The Detectors call their Caretakers and
Kirin his four gods in their fights (see Monsters' pets above).
The Sea's three areas hold their field monsters with their drop lists,
and every Jailer and Absolute Virtue can be reached (`world_core::sea`;
LandSandBoat's ??? and monster scripts, drop lists and spawn rows; not
played):
- Jailer of Justice (Al'Taieu): the Second Virtue from Jailer of
  Fortitude, whose ??? in The Garden of Ru'Hmet takes twelve Ghrah M
  chips (Ghrah drops); a Deed of Moderation from the Garden's Ix'aern,
  whose ??? answers a character an Aw'aern of the group beside it has
  stirred to animosity (one fall in eight, for ten minutes); and a
  high-quality Xzomit organ from Al'Taieu's Xzomit. He drops the Fourth
  Virtue.
- The palace's Ix'aern (Grand Palace of Hu'Xzoi): one to three
  high-quality Aern organs (Eo'aern drops) call him and a Qn'aern for
  each organ past the first; he drops a Deed of Placidity at 33, 66 or
  100 % by the organs handed over. The bag holds one copy of a
  one-stack drop item, so in play one organ is held and he comes alone,
  dropping it a third of the time.
- Jailer of Hope (Al'Taieu): the First Virtue from Jailer of Temperance,
  whom one of the palace's five still Eo'zdei holds (drawn anew every
  fifteen minutes; that Eo'zdei's fall calls him at its spot, at most
  once in fifteen minutes after his fall); a Deed of Placidity; and a
  high-quality Phuabo organ (Al'Taieu's Phuabo). He drops the Fifth
  Virtue.
- Jailer of Prudence (Al'Taieu, two of him): the Third Virtue from
  Jailer of Faith, whose ??? in the Garden takes a high-quality Euvhi
  organ (the Garden's Aw'euvhi); a Deed of Sensibility from the Garden's
  dragoon Ix'aern, whom one of twelve Aw'aern holds (drawn once, kept
  until he comes; that Aw'aern's fall calls him at its group's spot);
  and a high-quality Hpemde organ (Al'Taieu's Hpemde). Only the second
  to fall drops the Sixth Virtue.
- Jailer of Love (Al'Taieu): the Fourth, Fifth and Sixth Virtues. His
  fall calls Absolute Virtue one time in four, at his spot; Absolute
  Virtue drops the Sins.

The ??? work as the Sky's (no trade window) and stay at one spot each
(LandSandBoat moves the Garden's among four or five); the placeholders'
draws are session state, drawn anew on an arrival or a restore. The
called field-look Aern are drawn on the Aern look 1367; the dragoon
Ix'aern and Absolute Virtue on their own Aern looks (1376, 1378). The
Jailers', the Ix'aern's and Absolute Virtue's fight scripts (pets,
minions, forms, charms, the second Jailer of Prudence's rage) are not
carried, but for the Garden's Ix'aern's reraise, Jailer of Justice's
Qn'xzomit and Jailer of Love's minion waves and regen (see Monsters).
Master levels are not planned (neither the install nor LandSandBoat has
them).

### Fishing and crafting

No chests on the line or contests; the float is
an engine mark; zones without baked water data allow a cast anywhere.
A synthesis is shown on the player with the original's own parts
(`docs/research/synthesis-presentation.md`): the body kneels and crafts,
the crystal's effect runs (two seconds, ENGINE; about ten in the original),
the result's effect
follows (success, break or high quality) and the body stands. Seen in
runs of the game (a wind crystal synthesis in Southern San d'Oria and
in the Mog House, where the player's own effects now play too). Its
sound was measured at the game's audio output during the show, not
listened to. The engine differs in order, by design: the host resolves
the synthesis at once, so crafting stays quick; the items come first and
the show follows, and the result's log line and notice wait until the
result's effect has run; a new synthesis replaces a show still running and
moving ends it. The Synthesis window steps aside for the show (a run started
with Synthesize all keeps it, for its Stop row); Enter or Esc brings it back at
once. Some of the effect schedulers' commands are not played (the
bake tool reports how many). A build without
`ui/show.effects` or `ui/body.shows` shows the part it has. The kneel
and crafting pose were checked on every body in off-screen renders, and
all eight crystals' work effects and the fire crystal's high-quality
effect, with its success and break effects, were looked at in an
off-screen capture through the game's own presenter, with their sounds
submitted and none of them silent.

### Gathering points

No HELM skills or ranks, daily fatigue limits,
gathering gear, gathering cutscenes or emotes, or quest and mission steps
that hook a gathering result. Yuhtunga's and Yhoator's harvesting points
(rain only) are left out, as are Pashhow Marshlands', Abyssea -
Grauberg's and Yahse's, and the points of zones the engine does not
build. Points are placed afresh at each arrival; their state is not
saved. Not play tested.

### Chocobos

The rider is drawn in the saddle with the body's own riding clips (still,
walking, running and the back step, chosen as on foot), read from the
install into `ui/body.shows`, and gets off with its own routine as the
ride ends, the mount getting off with its own clip where the ride ended; rider and mount stand at one place, as the clips are made for
(`docs/research/mounted-pose.md`). The clips seat each body at its own
height (an Elvaan or a Galka well above a Hume, a Tarutaru below), so the
mount is sized to its rider (ENGINE-AUTHORED; how the original sizes it
is not known). Checked on every body in off-screen renders of the rider
on the chocobo, and seen in runs of the game on the default Hume male
(mounted, running and getting off) and on a Mithra on the rider's own
mount, first with the ride started by a test hook and then as a real
rental (Southern San d'Oria's stable: the renter's menu, the payment,
the stable's event and the ride out into West Ronfaure). In that event
the stable's own chocobo actor has no model and is drawn as the default
body. A
developer-only `/debug` chat command (off unless the game is started
with `FFXI_DEBUG_GRANTS=1`, which the launcher's "Debug commands for
testers" setting does; `docs/DEVELOPMENT.md`) grants the licence,
a Trust spell, gil, a ride, a level or an item, or travels to an area
or to an NPC, for testing. A build without
that cache, or a body the clips do not fit, hides the rider as before
and the chocobo stands in for both. The hit reaction while riding is not
played. The chocobo drawn is the model the install keeps for riders
(`ui/mount.creature`), its still, walking, running and back-step clips
kept in step with the rider's (the walk, back step, getting off and the
camera's raised look-at point over a rider were checked in off-screen
renders and tests, not seen in play); a build without that cache draws the stables' NPC chocobo. In
the Wings of the Goddess past areas it is the install's armoured
rider's chocobo (`ui/mount-past.creature`), as the client asks for
there; rendered off-screen with each race, not seen in play. The ride is
not saved (a saved game continues on foot). Al Zahbi's, the [S] cities' and
the field's renters rent by an engine menu, the [S] ones for gil instead of
allied notes. No Chocopass or Chocobo Ticket, no riding-time gear,
no chocobo race. Digging (`world_core::side_systems::digging`) has no
raised chocobo's Burrow or Bore;
the riding music is the chocobo's track, where the event
music cache holds it; renting does not send pets
away. Not played.

### Fields and Grounds of Valor

The book's pages are an engine menu,
not the original book event, and a book is drawn as the engine's book
marker; a Field Manual that already gives an engine camp's field
practice keeps that and offers no regimes. A regime is not saved:
leaving the area ends it. Tabs, the support they buy, repeating and the
Grounds' prowesses are in (`world_core::side_systems::valor`). So are the
rations and ciphers sold for tabs. The prowesses for skill gains, crystals
and weapon skill damage follow engine rules (LandSandBoat only names them).
Missing: the daily limit on the gil, the way to the home nation and elite
training, which LandSandBoat has no rule for. The
pages whose monsters the engine does not place are left out (28, mostly
the deeper Grounds pages), as are the regime zones the engine does not
build. Not played.

### Conquest

Region control is a fixed table (no weekly tally, no
rankings or tally messages, no other players' influence, no beastmen
sieges); crystal drops and outpost warp fees still treat every region as
allied. The warps are an engine menu; Signet's event offers "set my home point here",
which the engine does not do. Left out: four stock rows (the nations' chair sets
and the Refined Chair), the nations' flags, buying from another nation's guards, the
titles a ranked purchase grants, supply runs, expeditionary forces, guard-delivered
missions, the outpost vendors, Besieged and Campaign links and
conquest-based shop prices. Not played.

Rank points (`world_core::rank_points`) follow LandSandBoat's numbers,
which its authors call unaudited. A character from a build without them
starts with what its next mission and the one after it need. San d'Oria's repeated missions add
none. A Telepoint and the refinery of the Palborough Mines answer with
engine wording, and the Sword Offering, Dull Sword and Kindred Crest of the
two orders of Bastok and Windurst 2-3 are mission progress, not key items.
Bastok 3-1 is the original's: entering Beadeaux from Pashhow Marshlands plays
its scene, and its twenty Copper Quadav fall in Beadeaux. Stand-ins that remain
in the missions of ranks 1 to 3: Windurst 3-1 and (without the engine's
experiment and charge objectives) 1-1 and 1-2 have a step completed by arriving.

### Trust

43 alter egos can be learned (the nine nation quest and
teacher ones, Trion, Maat, Cherukiki, Shikaree Z, Nashmeira, Ingrid,
Shantotto, and the ciphers of Halver, Semih Lafihna, Abquhbah, Rahal,
Kukki-Chebukki, Makki-Chebukki, Ovjang and Mnejing (sold for Assault
points), the six of Rhapsodies of Vana'diel, the five of the Records of
Eminence, the two the books of Valor sell (Sakura, Koru-Moru) and the
five of the Sparks shops, which the original sells only while a campaign
runs, with Shantotto II's beside them: ENGINE);
the other 79 of LandSandBoat's 122 are not
(`crates/world-core/content/lsb/trust-unlocks.tsv` names each one's
source and blocker). Missing sources: the Festive Moogle and login
campaigns (LandSandBoat keeps them off: their people are not in the
client) and bayld; Prishe and Ulmia (their
teachers are doors the engine does not decode) and the 33 LandSandBoat gives no source. The hidden
quests' teachers teach as their scene starts (LandSandBoat's answer 2
is not waited for; Shantotto's 529 and Rigobertine's 5062 end on it by
default). A save holding one of the newer ciphers, or with a fourth or
fifth alter ego out, cannot be read by builds from before them. Not
played.

A Trust's casts and songs are not broken by damage (sleep, stun, silence
or a fall stops them). Joachim keeps two songs up: March and Madrigal,
with Paeon below 90 % of his HP and Ballad below 75 % of his MP first, and
Minuet or Minne where a Bard already gives the others or his level has
none. Valaineral uses Uriel Blade without TP when his enemy turns on the
player or another attacks the player nearby; it strikes every enemy
around him and lays Flash. At 1,000 TP he uses Red Lotus Blade or Uriel Blade
at once, before anything else (the engine's choice; LandSandBoat's waits for
2,000 and has three other weapon skills). What the engine adds to LandSandBoat's data is in
`crates/world-core/content/npc/trust-behaviour.tsv`. Alter egos whose
role is still wholly or mostly missing: Qultada (Corsair's rolls), Sakura
(her party-wide bonuses), and the actions of Koru-Moru (Phalanx II,
Flurry, Distract, Dispel, Dia), Adelheid (Dark Arts, storms, helixes,
Stun) and Mnejing (his automaton's Provoke and Flashbulb only strike).
Alter egos' spells get no magic burst bonus.

### Interface

Name plates beyond 50 units fade out (those of monsters that are
neither the target nor in a fight with the player from 10 to 45 units, and
they shrink further) and overlapping ones are stacked or hidden, and a long name in the target window is drawn
smaller before it is cut; neither has been checked in play since. The
party list cuts a name over eight characters to seven and an ellipsis.
The character select's model turns with Left/Right, a drag or the
gamepad's right stick (not tried with a pad). The Classic field map is a round map like
the Modern one, in its own trim; not yet seen in a build.
`/jobemote` plays the main job's emote for every job, from the client's
own routines (the Geomancer's and Rune Fencer's are emote file 27's
`em00` and `em01`; checked by tests and in an avatar cache baked from
the current client, not yet seen in a window). ENGINE: the Rune Fencer's world window is its
routine length, 680 ticks, because its effects launch after its one step
ends. The emote is not gated by LandSandBoat's job gesture key items.
`/sit` sits on the ground with the body's own routines (sit down, the
seated loop, stand up; `docs/research/ground-sit.md`), from
`ui/body.shows`; moving or `/sit` again stands up first. Checked on
every body in off-screen renders, and seen in a run of the game (a
Mithra in Southern San d'Oria: sitting down, the held seat, standing on
a second `/sit`, standing and then walking on a move). Emotes are taken
inside the Mog House too, where a seated character stands before it
walks the room (seen in the same run). The default Hume
male, whose clips are the engine's own, changes to its original-clip
body for the sit, the ride and the crafting kneel, as it does to fish. It gives no recovery, and a build without the cache keeps the
body standing while the host counts it as seated.

Macros (ENGINE-AUTHORED, in the manner of the original's macro palette):
20 books of 10 sets of 20 macros, each a title and six lines of the chat
commands `/ma`, `/ja`, `/ws`, `/pet`, `/item`, `/attack`, `/ta`, `/heal`,
`/follow`, `/assist`, `/lockon`, `/map`, `/wait`, `/echo` (and emotes or chat), run from Alt+1..0 and Ctrl+1..0
(Ctrl+Shift+1..0 in Modern) and edited in a list window from the Social
menu or `/macros`. A command replays the Modern hotbar's path through the
action lists, so it has the menus' rules; names match the rows the
player's own lists show. Checked by tests (parsing, the file, a cast
from a macro with its wait, the editor); not yet tried in a window.
Targets include `<lastst>` and `<p0>`..`<p5>`. More commands wear items
and equipment sets, shoot, search the bags, take friendly targets, and open
list windows (Currencies, Key Items, Equipment Sets, Region Info, Log
Filters, Map Markers; [PLAYING.md](PLAYING.md) lists them). The windows'
layout is the engine's. Equipment sets are kept in
`character-<id>.gearsets`, the filters, markers and key items already read
in `character-<id>.pages`, beside the macros and never in a save. Key items
take their categories, order, names and descriptions from the install
(`ui/key_items.ui`, `FFXI_UI_KEY_ITEMS`); a build without that cache lists
the engine's names in one category. `/follow` steers the
viewer's run intent at the actor (the host checks each step) and keeps an
engine-chosen gap, because the engine has no per-body radius for every
actor (the original adds the two bodies' radii); it is checked by tests
and not yet tried in a window. `/assist` reads the fight from the
snapshot (the player's and the party's opponent), so assisting a monster
finds nothing to select.
While Ctrl or Alt is held (Modern: Alt or Ctrl+Shift) the palette shows
the book, the set and the held row's ten titles, and a click on a title
runs it: Classic on the client's own palette windows (`mcr1pall` and
`mcr2pall`, HUD cache version 7; an older cache draws an engine window
of the same size), centred above the hotbar's place (ENGINE: the
record's own corner is under the status strip); Modern in its own style;
both movable with Ctrl+L. Checked by tests and in off-screen captures on
the install's records; not yet seen in a window. `/recast`, `/equip` and
macro icons are not there.

Pet gauge: while the player's pet is out (a charmed or called pet, an
avatar or spirit, a wyvern, an automaton, or a luopan placed in the
area) a window just above the party list shows its name, HP bar and TP
as the client's own pet line over its party list does (the line has no
MP bar, and a luopan no TP; no HP or MP figure). The values are the
host's, as the pet command panel shows them. ENGINE: the window (the
client's UI data has no record for it; the frame under the client's line
was not traced, so Classic draws it on the client's window theme at the
one-row party window's size, untitled), its place above the target
window (and on a narrow screen above the hotbar and the macro palette's
place) when the party list is too tall for the room under it, and the
Modern window's look and its HP and MP figures. A charmed pet shows the
monster's name. The client's party cursor does not select its pet line
(its extra cursor row is the Adventuring Fellow's, which the engine does
not have), and a click on the gauge does nothing. Movable with Ctrl+L
("Pet gauge"). No HUD cache change. Checked by tests (every pet kind
against the host's values, showing and hiding, placement at every size
and HUD scale with the install's records) and in off-screen captures;
not yet seen in a window.

Tutorial and quest tracker (ENGINE: the original client has neither).
The Tutorial window's pages are the engine's own text
(`content/tutorial.txt`). The guided tutorial's steps
(`world_core::tutorial::STEPS`) are watched by the viewer and shown in the
tracker's place; they name the default keys, not rebound ones or a
gamepad's buttons. The tracker's steps come from the tables the
rules use: the nation missions, the quest log's quests and chains, the
city deliveries, the first Trust quest, and the journal text of A
Crystalline Prophecy, A Moogle Kupo d'Etat, A Shantotto Ascension and
Rhapsodies of Vana'diel. Limits: San d'Oria's missions and the four
expansion lines keep their next step only as text, so the area is the one
that text names; a quest's hint says what to bring, not where to find it;
the other expansion lines (Zilart, Promathia, Aht Urhgan, the
Goddess, Adoulin and the others) are not followed; the way counts walked
areas only and knows no ships, airships, warps, keys or locked doors (a
step that cannot be walked to says so); the exit's distance is a straight
line, not a path. Checked by tests, against the saves of five characters
and in off-screen captures; not yet seen in a window.

Journal and Key Items (ENGINE windows; the original client has its own).
The journal's groups are `world_core::authority::journal`: missions by
nation and expansion, quests by the original quest log's numbers, each
entry under way, next or completed. It lists what the records say: the
missions of a Bastok or Windurst rank passed come from the owned events'
own list, a completed mission or quest keeps its name and, where the
record has it, how often it was done, but no account of its steps, and a
line the engine cannot carry further says so. The titles are grouped by
what the engine gave them for; one earned otherwise stands under Other
deeds. The Key Items window reads one list,
`world_core::held_key_items::all`, which gathers every record that keeps
key items; a test gives one from each. The main menu's Key Items row is
the engine's (the client's record has twelve rows): it takes the social
menu's own label and the window grows by a row. Checked by tests in both
interfaces and in off-screen captures; not yet seen in a window.

### Audio

Each area's field and battle music is LandSandBoat's (its `zone_settings`
table, the tracks a retail server sends at zone-in); an area whose battle
slot names no track keeps its field music in a fight (ENGINE). The
battlefields' own areas are in that table, so their fights have their
music. A chocobo plays its track and a fish on the line one of the two
fishing tracks (ENGINE: from the bite, not from the cast). A build made before this table changed keeps
its old tracks until its zone music cache is baked again
(`build-game.py --only`, [TOOLS.md](TOOLS.md)); a track the cache lacks
is silent.

Waterfalls, rivers, fires, bells and the other sounds of an area come from
their places (`ui/area.sounds`, `FFXI_AREA_SOUNDS`), each with the range and
the hours its own program gives. Your footsteps sound as each
foot comes down (the file holds where the two feet of every body are), by the
ground, your footwear and the weather (`ui/foot.steps`, `FFXI_FOOTSTEPS`; your
own at full loudness, ENGINE), and so do those of residents and party members
within 30 yalms of the camera (ENGINE: monsters, and Trusts drawn with their
own models, walk silently; nobody hears an unseen body's steps). Effects, voices and area sounds are panned between left
and right, and those behind you less so, as in the original. Under a roof the
weather is heard as indoors. Missing: the sounds of town doors. Not listened to in play.

The lamps, candles, torches and fires a zone places show their flames, with
the smoke, spray and sparkles placed the same way (`ui/zone.flames`,
`FFXI_ZONE_FLAMES`). Each stands at its own place and follows its own range
and hours. The Burning Circles (and the circles of the towers' teleporters)
are drawn from the same file, flat on the ground; without a cache that holds
them an ENGINE-AUTHORED flat sigil stands in. The shimmer of the air over a
circle, and other glows built from the zone's encoded models, are not drawn.

### Platform

Linux is the tested platform. One tester has played 0.142.0-rc14 on
Windows; the port (engine, builder and launcher) has had no other check
on a real Windows machine. The viewer compiles and the test suite runs in the
Windows workflow; two whole-frame renderer comparisons are not held
there: a small texture drawn through the padded fallback differs from
the clamped one by up to 119 of 255 on the workflow's adapter, and a
repeating texture shifted by whole periods does not draw the same
frame. Neither has been looked at on real hardware. Peak memory is about
3 to 5 GB in the densest areas under a software renderer. The event
creature rigs (`FFXI_EVENT_CREATURES`, 344 rigs and about 230 MB in the
current recipe) are decoded when an actor that draws one is shown, not
all at the start of a session; up to 96 MiB of them stay decoded past the
ones on screen, the least recently used forgotten first.

### Later client versions

On an install other than the one the engine
was made against: an area whose zone file changed is still refused when
it bakes, which fails the build; and the closing package checks stay
strict, so a feature left out can still fail them. Only the residents'
lines are found again by their quoted text. The lines of escorts,
assaults and other authored talk have no LandSandBoat quote to check
against and are shown as numbered. Some numbers in the Rust rules are
not read from the install at all: the fishing messages' offsets
(`fishing::Event::dialog`, `fishing-zones.tsv`) and Port Jeuno's 8385
and 8406 (`abyssea.rs`) only document where the client keeps those
lines, and the game shows its own text there; 242, 186 and 206 (the
monster TP move status lines, `battle_log.rs`) are ids of the client's
global battle message table, the ids the server sends, not zone dialog
numbers. If the fishing or Joachim lines are ever read from the install,
the fishing ones can be checked against LandSandBoat's quotes
(`FISHING_MESSAGE_OFFSET` in its zone `IDs.lua`, the `FISHMESSAGEOFFSET`
comments); LandSandBoat names neither of Joachim's two lines.

Engine-authored stand-ins (marked ENGINE or ENGINE-AUTHORED in the code
and tables) fill the places where the original server's behaviour is not
in the client data and LandSandBoat has nothing to copy.
