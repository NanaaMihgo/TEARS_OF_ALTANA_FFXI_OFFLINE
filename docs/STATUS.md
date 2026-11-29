# Status

What the engine does today and what is known to be missing. Everything
needs the data of a FINAL FANTASY XI install you own; the engine ships no
game content. Plans: [ROADMAP.md](ROADMAP.md).

## What works

- **Front end.** Title screen over live zone scenery, lobby, character
  creation for all eight races, a character select (Classic or Modern
  style) with the highlighted character drawn in its own gear, music,
  interface sounds and loading screens.
- **World.** 186 areas from the original data with their zone lines,
  interiors, doors and levers, collision, water and seas, Classic weather
  (rain, snow, lightning, night lighting) and the sky. Home Points,
  Survival Guides, outpost warps and, in Adoulin, Waypoints. The
  Shadowreign [S] areas stay locked until Wings of the Goddess mission 1
  at a Cavernous Maw, as in the original.
- **Population.** Field monsters at LandSandBoat's spawn points with their
  levels, respawn times, hours, roaming, aggression by sight and sound and
  linking; Notorious Monsters (lottery, timed, weather and quest-spawned);
  drops and crystals. Town residents placed with their own models and gear,
  most of them talking with the original lines; shops, guilds, the Mog
  House and a single-player Auction House.
- **Jobs and combat.** 22 jobs (Geomancer and Rune Fencer included) to
  level 99 through the limit-break quests, merits and job points. Melee,
  ranged attacks, magic, weapon skills with skillchains and magic bursts,
  job abilities, two-hour abilities, Corsair rolls, songs, pets, luopans
  and runes, with their effects and sounds. Monster TP moves and spells;
  criticals, parries, blocks, added effects, spikes and counters.
- **Party.** Party companions, Trust alter egos (unlocked through the
  original Trust quests and ciphers) and your other characters as
  companions, which you can equip from the Party window.
- **Story.** About 700 cutscenes play to their end on the original event
  scripts. The nation missions (San d'Oria to rank 9, the early Bastok and
  Windurst ranks), Rise of the Zilart, Chains of Promathia, Treasures of
  Aht Urhgan, Wings of the Goddess to mission 36, Seekers of Adoulin to
  3-6-2, Coalition Assignments, Abyssea's first nine areas and many
  quests. Battlefields and instances are in. See [CAMPAIGN.md](CAMPAIGN.md).
- **Crafts and fishing.** Synthesis in every craft to skill 110, with
  desynthesis and key-item recipes; fishing with rods, bait, the bite and
  fight window, monsters on the line, fishing attire, an optional daily
  limit and the rods' own sounds, Fishing to 110.
- **Interface.** A Classic interface drawn from the client's own window
  art, and a Modern one (translucent windows, a hotbar, a round map); both
  movable with a HUD layout editor. Two text fonts: the client's own font
  rebuilt sharp at any size, or a bundled outline font. Keyboard, mouse and
  gamepad.
- **Graphics.** Optional rim light, anti-aliasing, shadows, ambient
  occlusion, bloom and dynamic lighting (the zones' own lamps, effect
  lights, sun and moon shadows), all off by default. Every actor is drawn
  between the host's 60 Hz ticks, so motion is smooth at any frame rate.
- **Tuning.** Experience, drop, gil and skill-up rates, enemy damage and
  health, movement speed, respawn time, monster aggression and the craft
  skill limit in Settings > Gameplay.
- **Saves.** File saves in one folder; each newer build upgrades older
  saves, keeping a backup.
- **Building and launching.** One command builds the whole game from the
  source and your install, and a launcher app plays, checks, builds and
  switches builds and backs up the saves ([LAUNCHER.md](LAUNCHER.md)).

## Known gaps

- **Story.** Wings of the Goddess stops before mission 37 (it needs The
  Throne Room [S] and its battlefield). The Bastok Crystal War route stops
  at Beadeaux [S], which is not built; the Windurst route stops after
  Knot Quite There (LandSandBoat has no scripts for the quests after it).
  Seekers of Adoulin stops before 3-6-3 (it needs the Cirdas Caverns [U]
  instance). Some scenes still have actors without a look or model.
  Rhapsodies of Vana'diel is not started; The Voracious Resurgence is
  newer than the reference install.
- **Monsters.** A few species have no model the converter accepts, some
  new species play their TP moves without body motions, and some frontier
  areas have more spawns than the per-area bound. Seekers of Adoulin
  frontier monsters are capped at level 75 for now.
- **Endgame.** The level-75 endgame (Dynamis, Limbus, Sky, Sea, Einherjar,
  Salvage) and the level-99 endgame (item levels, Escha, Ambuscade) are
  mostly missing. Master levels are not planned (neither the install nor
  LandSandBoat has them).
- **Fishing and crafting.** No chests on the line or contests; the float is
  an engine mark; zones without baked water data allow a cast anywhere.
  No synthesis animation or crystal effect.
- **Interface.** The character select model cannot be rotated by dragging;
  distant name plates can overlap; the target window cuts long names.
- **Audio.** Zone music is chosen by the engine (the original server
  sends it); ambience and spatial sound are incomplete.
- **Platform.** Linux is the only tested platform. The Windows port
  (engine, builder and launcher) has not been built or played on a real
  Windows machine. Peak memory is about
  3 to 5 GB in the densest areas under a software renderer.

Engine-authored stand-ins (marked ENGINE or ENGINE-AUTHORED in the code
and tables) fill the places where the original server's behaviour is not
in the client data and LandSandBoat has nothing to copy.
