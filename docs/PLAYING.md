# Playing

How to start the viewer, the controls, and how the main systems are used.
Every setting and file key: [SETTINGS.md](SETTINGS.md).

## Starting

```sh
export FFXI_DATA_DIR="/path/to/FINAL FANTASY XI"   # holds ROM/, ROM2/, ..., FTABLE.DAT
cargo run --release -p viewer -- --play            # explore Rolanberry Fields
cargo run --release -p viewer -- --play "$FFXI_DATA_DIR/ROM/0/126.DAT"   # another zone file
cargo run --release -p viewer -- --cube            # GPU check without game data
cargo run --release -p viewer -- --help            # every mode and option
```

With `FFXI_DATA_DIR` set, no option starts exploration; without it the
viewer shows the test cube. `--play` straight from the data is a
development route: one area, a simple local character. The full game
(title, lobby, the area catalog, events, music, interface art) runs from
caches baked from your data: build them with
`python3 scripts/build-game.py --data "$FFXI_DATA_DIR" --out DIR` and start
the game with `DIR/play.sh` or the launcher app ([LAUNCHER.md](LAUNCHER.md); the
README has the requirements, the tools it runs are in [TOOLS.md](TOOLS.md)). Saves and settings live in
`FFXI_SAVE_DIR`, or by default `$XDG_DATA_HOME/ffxi-new-engine/saves`
(`~/.local/share/ffxi-new-engine/saves`).

Windows is experimental and untested. The builder is written to run there
(`python scripts\build-game.py ...`, with `ffmpeg.exe` on `PATH`) and the
folder's engine is `engine.exe`; `play.sh` needs bash, so start the game
from the launcher. Without `FFXI_SAVE_DIR` the saves go to
`%LOCALAPPDATA%\ffxi-new-engine\saves`.

The title's Select Character lists up to eight characters of the saves
folder, with the highlighted one drawn in its race, face and gear. Up/Down
choose, Enter plays, Esc goes back; Left/Right, a drag across the
character or the gamepad's right stick turn it round. Config on the title opens Settings.

## Keyboard and mouse

| Key | Action |
|---|---|
| W A S D, or numpad 8 2 4 6 | Move relative to the camera |
| / or numpad / | Walk / run |
| Q or numpad 7 | Autorun (A/D steer; S or the key again ends it). Menus, windows, chat and other keys do not end it |
| Arrows, right-drag | Turn the camera; wheel zooms (while a spell, ability or emote list is open it scrolls the list instead) |
| Home | Recentre the camera behind you |
| Numpad 5 | First-person view: A/D turn, the arrows and right stick look around (up to 81 degrees up or down, 108 to the side) and the view comes back ahead when you let go; right-drag turns and tilts |
| Tab / Shift+Tab | Next / previous target, in the order the Target system setting picks (Modern: the closest actor in front of you, then the rest), and lock the camera on it. Only what the screen shows is taken (Settings > Controls > Tab locks camera on target turns the lock off, so Tab only selects); presses within three seconds keep the order the first one found, and in a fight Tab steps through enemies only; Backspace clears it and you keep moving |
| Numpad * | Lock the camera on your target, or let it go, without engaging |
| C | Engage / disengage (draws your weapon on the target up to 30 m away; a monster that does not aggro waits until you reach it or act on it; bigger monsters are in melee reach from farther away). Spells, abilities, weapon skills and items keep you engaged; the swing waits while they run. Menus, Settings, a shop, a pause, the game menu and another window in front keep you engaged too (the game menu and a pause hold the fight until they close). Melee reaches half a unit farther than LandSandBoat's rule (the engine's choice) |
| ` (left of 1) | Strike (hold to repeat) |
| E or Enter | Talk / examine; Enter also advances dialogue. With an enemy targeted, or in a fight, Enter opens the battle menu (Attack, Abilities, Magic...) instead |
| Numpad - | Main menu (magic, abilities, items, equipment, Party, Trade, Synthesis, Config...) |
| Esc | Close the open window; with none open, clear a target you are neither fighting nor have locked on to yourself (Numpad *, `/lockon`; the lock that comes with Tab does not count); else the game menu (save, exit, Settings, Return to Title) |
| I | Inventory |
| N | Party window |
| H | Rest: HP and MP every 2 seconds, 5 on the first pulse and one more on each after; TP is kept |
| R or Enter | After defeat, return to the home point (the window shown while knocked out has a button too); while Reraise is on you, rise where you fell instead (the window says so) |
| Space or T | Type a chat line (Modern has its own chat box in the log window, also on its T button) or command (`/wave`, `/fish`, `/dismount`, `/dig`, `/temp` to list the temporary items and `/temp NAME` to use one, the macro commands below such as `/follow`, `/assist` and `/lockon`, ...) |
| F1 | Controls panel (the Tutorial is on the game menu, Esc) |
| F2 | Show or hide the round field map; mouse wheel over it or Ctrl+Page Up/Down zooms |
| M, Shift+F2 or `/map` | The large map of the whole area (also a click on the round map, the main menu's Map row, or Modern's map button); Esc or its cross closes it |
| `/treasure` | The Treasure Pool: what waits because your bag was full, and for how long (also Treasure on the action menu) |
| `/roe` | Records of Eminence: the day's objective, those you have taken on, how far they are, and your sparks |
| `/widescan` | The large map with its Wide Scan list; the same again closes it |
| `/helpdesk` | The list of the windows below, with the time you have played (also Help Desk on the social menu) |
| `/currencies` | What you own that is not an item: gil, conquest points, sparks, seals, Assault points, cruor, bayld and the rest |
| `/missions`, `/quests`, `/titles` | The journal (F4) at that tab |
| `/keyitems` | The key items you hold (also Key Items on the main and social menus) |
| `/equipsets` | Equipment sets: wear, keep, name or empty one of 200 |
| `/region` | Who controls each region, and your Signet (also Region Info on the main menu) |
| `/chatfilter` | Show or hide each kind of log line |
| `/marker` | Put a marker with a note where you stand, or take one away; the large map shows them |
| Print Screen or `/screenshot` | Keep a picture of the game as a PNG in the `screenshots` folder beside your saves |
| F3 / F4 | Battle or local chat / the journal (missions, quests, titles) |
| Page Up / Page Down | Scroll the battle log or the local chat, one entry a press (the mouse wheel zooms the camera). In Classic, numpad + takes the log and Enter then opens all of it |
| Left click | Picks people, monsters and buttons: on a name, on the body or just beside it; a click on a door in reach opens it, on one farther off targets it |
| F8 | Skills: combat, defense (Evasion too), ranged, traits, crafts and magic |
| Ctrl+I | Interface quick page |
| Ctrl+L | HUD layout editor |
| Ctrl+Insert | Switch Classic / Modern interface |
| 1-9, 0 | Hotbar slots (Modern, and Classic unless Settings > Interface > Classic hotbar is Off; they run while the Classic bar is hidden too); an empty slot keeps the number's fixed action (1 Salve, 2 Cure...) |
| Shift+Up / Shift+Down | Previous / next hotbar set (either interface) |
| Ctrl+1..0, Alt+1..0 (Modern) | The slots of the two rows over the hotbar; with a list open they place its highlighted entry. An empty slot leaves the keys to the hotbar sets (Ctrl+1..4) and the macros below. Settings > Interface > Modern Ctrl/Alt hotbars hides the rows |
| Alt+1..0 | Run the Alt row of the shown macro set (holding Alt shows the macro palette) |
| Ctrl+1..0 (Classic), Ctrl+Shift+1..0 (either) | Run the Ctrl row of the shown macro set (holding the keys shows the macro palette; Modern keeps Ctrl+1..4 for its hotbar sets; Classic switches sets with Shift+Up/Down) |
| Shift+M, F6 / F7 | Mute, volume down / up |

The movement, camera, target, combat, large map and chat keys can be rebound in
Settings > Controls; T always opens the chat line. In a window that confirms
with Space (warps, synthesis, fishing, trades and the like) Space still
confirms. Settings from before Space opened the chat line change over by
themselves; a key you had put on something else stays there.
The gamepad layout is fixed, except for the lock-on button.

A camera lock looks at the point between you and the target. It turns
the view only when the camera has drifted too far off the line from the
target through you, and keeps the camera at a distance that grows with
how far apart you are and with the zoom, so both stay in frame. A wall
in the way holds the camera in front of it (closer while locked).

While the camera is locked on a target you keep facing it as you move:
forward closes in, left and right circle it at the same distance with the
side-step animations at three quarters of the running speed (the original
client's side-step speed), and back steps away at half speed with the
back-step animation instead of turning round. Turn the camera or clear the
target to run freely. Engaged without a lock you turn and run freely, as
in the original client. (The half speed is the engine's own choice; the original client's
back-step figure is not known.)

Menus, lists, windows, clicks and the chat line never stop you: held movement
keys and autorun go on, and W A S D still steer in most windows (the ability,
skill and merit lists use W and S themselves). A shop, a conversation, a scene
and the game menu (Esc, which pauses the game) hold you while they are open.
Actions that need you to stand still, such as casting, say so while you run.

## Gamepad

Any controller the platform reports (Xbox, DualShock/DualSense, Switch Pro,
generic SDL-mapped pads) works from the title screen on and can be plugged
in at any time. Buttons by position (A = Cross, B = Circle, X = Square,
Y = Triangle):

| Control | In the field | In a window or menu |
|---|---|---|
| Left stick | Move (part push walks, full push runs) | Move the cursor |
| Right stick | Orbit the camera | Turn the model on Select Character |
| D-pad | Turn the camera | Move the cursor |
| A | Talk / examine, else the command menu | Confirm |
| B | Clear the target | Back |
| X | Strike (hold to repeat) | Delete a letter |
| Y | Main menu | Close |
| LB / RB | Previous / next target | Previous / next page |
| LT | Engage / disengage | - |
| RT | Controls panel; in Modern, hold for the hotbar | - |
| L3 | Autorun | - |
| R3 | Lock the camera on the target, or let it go; with no target, recentre the camera (Settings > Controls > Gamepad lock-on button picks another button) | - |
| Start | Game menu | Back |
| Back / View | Inventory | - |

A stick held when a menu opens keeps you running until you let it go; after
that it moves the menu's cursor.

Settings > Controls has the stick deadzone and invert Y.
`FFXI_NO_GAMEPAD=1` turns the pad off.

## Interface

- **Classic** is the original layout drawn with the client's own window
  art, with a ten-slot hotbar just above the chat log (an engine addition:
  the original has none). The bar shows all the time by default;
  Settings > Interface > Classic hotbar shows it only while Ctrl or Alt is
  held (and while a spell, ability or item list is open or the layout
  editor, Ctrl+L, is), or turns it off; its slots run on their numbers
  when it is hidden too. The status icons stand
  centred across the top of the screen; **Modern** has large gauges, its own larger hotbar, the clock and
  the weather. Both interfaces share the same four sets of slots, so a
  slot filled in one is there in the other. Both show a round field map (F2): the ground around you,
  foes, residents, your party's members, your objective and the area's exits, and the levels of
  the monsters that roam the area (for example "Lv 1-9"; notorious
  monsters and mission foes are not counted). Modern shows them on the
  map's range plate, Classic in the map's key. Fill a hotbar slot by opening a spell,
  ability or item list (main menu, K, A, I, F12), highlighting an entry and
  pressing the slot's number or clicking the slot; the same again clears it.
  A right click on a list row puts it on the first empty slot of the set.
  The Abilities menu's Ranged Attack row goes on a slot the same two ways;
  the slot shows how much ammunition is left.
  In the field, a right click on a slot empties it. A slot of the first set
  that you emptied does nothing; another right click brings its number's
  usual action back. A slot's attack spell, song or ability goes to
  your current target at once; without one, or for a cure while you have
  company, the target cursor asks. Weapon skills always take the target. The padlock beside the bar locks the slots
  against changes. Each job has its own bar; a job's first one is a copy of
  the bar you had before bars were kept per job.
  A slot is shaded while its spell or ability recasts and shows the seconds
  left (the rows of the lists show the seconds). A slot runs with its number or a click. Shift+Up/Down or the arrows at
  the bar's left switch between the four sets (Modern also Ctrl+1-4; in
  Classic, Ctrl+1..0 are the macros). An empty slot leaves its number to
  the fixed action keys. The F1 panel says the same; Ctrl+L moves the
  Classic bar ("Hotbar"). The gamepad's hotbar chord (hold RT) is
  Modern only.
- **Notorious Monsters** carry a gold-framed violet emblem beside their name.
- **Status icons.** Every status on you shows as an icon with its time
  left: food, Signet, spells such as Protect and Haste, songs, rolls and job
  abilities as well as ailments. A status whose picture is not in the built
  HUD file shows a letter until `build-game.py --only frontend:ui/hud.ui` is
  run once.
- **Large map** (M, Shift+F2 or `/map`). The whole area's walkable ground, north
  up, with the original map's squares (A-P, 1-16), its exits by name, people,
  enemies, your party and your goal. You can keep walking while it is open.
  It is drawn from the ground itself, not from the original's map pictures,
  but a guide's "(H-10)" is the same place here. The round map shows the same
  lines and names the square you stand in. Where an area has several maps
  that place a spot in different squares, none is shown.
- **Notorious monsters.** Some stand up again a set time after their defeat.
  Others take the place of one certain ordinary monster, the placeholder:
  each time it comes back after a defeat there is a chance that the
  notorious one comes instead. Defeating others of the same kind does
  nothing. Leaping Lizzy's placeholder is the level 8 Rock Lizard in F-9 of
  South Gustaberg (8 % the first time, about 5 minutes apart); she has two
  places there and comes up at either. Every time the placeholder brings
  nothing, the chance is added again, so she is certain by the 13th. The
  count is saved and starts over when she comes. Nobody waits longer than two
  hours, and the waits run while you play in other areas too (not while the
  game is closed). Some come only in their weather, moon or hours. Settings >
  Gameplay > Notorious monster spawns changes all this (Retail, Standard,
  Fast), and Enemy respawn time shortens the waits further.
- **Wide Scan** (the button on the large map, or `/widescan`). A list beside
  the map of the people and monsters around you, nearest first, each with its
  distance and direction: 150 m for every job, up to 350 m for a Ranger and
  300 m for a Beastmaster (main or support job, by level). A click on a name
  marks it in gold on the maps until it falls or you leave the area; the same
  again stops it. The wheel or the arrows turn the page. "Rock Lizard >
  Leaping Lizzy" means that Rock Lizard is Leaping Lizzy's placeholder.
- **Macros.** Main menu > (Right) Social > Macros, or `/macros` on the
  chat line, opens the macro window: 20 books of 10 sets, each set a Ctrl
  row and an Alt row of ten macros. Up/Down picks a macro, Left/Right
  turns the set, Page Up/Down the book, Delete clears one, Enter edits
  it: a title of up to eight letters and six lines. Enter on a row types
  in it (Enter keeps the text, Esc undoes it); Save keeps the macro. A
  macro runs its lines in order; a new macro stops a running one, and
  opening a window stops it too. While Ctrl or Alt is held in the field,
  the macro palette shows the shown book and set and the ten titles of
  that row (a macro without a title shows its first command); a click on
  a title runs that macro. Classic draws it on the client's own palette
  window (the key caps "Ctrl1".."Alt0") centred above the hotbar; Modern
  has its own, shown while Alt or Ctrl+Shift (its keys) is held. It does
  not show over a window, a list or a conversation. Ctrl+L moves it
  ("Macro palette"). Each line is one of:
  - `/ma "Name" <t>` (also `/nin`, `/song`): a spell, song, ninjutsu,
    summon or Trust you have in your Magic lists; `/ja "Name" <t>` a job
    ability; `/ws "Name" <t>` a weapon skill; `/pet "Name" <t>` a pet
    command; `/item "Name" <me>` an item you carry. Names ignore case and
    punctuation; quotes are needed only around a name with spaces when a
    target follows it. Targets: `<t>` the current target, `<me>`, `<bt>`
    the enemy you are fighting, `<st>` choose with the target cursor,
    `<lastst>` the last target you chose with the cursor, `<p0>` yourself
    and `<p1>` to `<p5>` your party members in the party list's order; no
    target works like the menus.
  - `/attack` (engage or disengage, as C; `/attack <bt>` targets the
    battle target first), `/ta <bt>` or `/ta <st>` (target), `/heal`
    (rest, as H), `/wait N` (N seconds, up to 60; or `<wait N>` at the end
    of a line), `/echo text` (a log line for yourself).
  - `/follow` (or `/follow <t>`, `/follow <p1>`, `/follow Name`) runs
    after that actor, the current target when none is named, as the
    original's follow does: it stops a body's width or so short, waits,
    and runs again when the actor moves off. Any movement key, the stick
    or autorun ends it, and so does losing the actor (gone, downed or
    more than 50 units off), changing zone, being knocked out, resting
    or an event. `/assist` (`/as`, with the same targets or a name)
    targets what that actor is fighting: you or a party member assists
    onto your fight. `/lockon` turns the camera lock on the current target
    on or off without engaging it.
  - `/ra` a ranged attack (its aiming time shows as a cast bar); `/equip main "Name"` wears an item (`main`,
    `sub`, `range`, `ammo`, `head`, `neck`, `ear1`, `ear2`, `body`,
    `hands`, `ring1`, `ring2`, `back`, `waist`, `legs`, `feet`; no name
    takes the piece off); `/equipset 3` wears set 3; `/lockstyle on` keeps
    your look whatever armor you change to, until `/lockstyle off`, a job
    change or the end of the session (`/lockstyleset 3` takes the look of
    a set).
  - `/recast "Name"`, `/check`, `/checkparam`, `/clock`, `/playtime`,
    `/random` and `/itemsearch "Name"` (which of your bags hold it)
    answer in the log or a window. `/targetnpc` and `/targetbnpc` take
    the nearest person or enemy, and again the next one. `/focustarget`
    keeps the target as `<ft>`. `/logout` returns to the title and
    `/shutdown` asks before it leaves the game.
  - `/ta <me>` and `/ta <p1>` target yourself or a party member: a
    helpful spell or item then goes there without asking. `<stnpc>` and
    `<stpc>` are `<st>` for enemies and people, or for the party, only;
    `<ht>` is what your party fights.
  - In `/echo` and in what you say, `<t>`, `<me>`, `<p1>`, `<hp>`,
    `<hpp>`, `<mp>`, `<mpp>`, `<tp>`, `<pos>` and `<job>` become the name
    or number they stand for.
  - `/p`, `/l` and `/t` lines are skipped (no party, linkshell or tell
    chat offline); any other line, an emote or plain chat, is typed as if
    on the chat line.
  The same commands, except `/wait`, work on the chat line (T), where Up and
  Down bring back the lines you entered and Left, Right, Home and End move
  the caret. Macros are
  kept per character beside the settings, in `character-<id>.macros`, not
  in the save.
- **Settings** on the game menu (Esc) opens every setting while you play:
  graphics, audio, controls, gameplay and interface. Esc returns to the
  game menu; the world stays paused meanwhile. Config in the main menu
  reaches the same window.
- **Ctrl+I** opens one page of the settings changed most in play (style,
  HUD scale, name plates, damage numbers, log lines, camera, Return to
  Title). **Ctrl+L** outlines every movable window: drag it, or pick it with
  Tab and move it with the arrows; Enter keeps the layout, Esc undoes. `+`
  and `-` change a Modern window's size (for the log, its text size), and
  the log's right edge (or `,` and `.`) its width. Each
  style keeps its own layout. In Classic that is the hotbar, the macro
  palette, the pet gauge, the enemy gauge, the quest tracker, the status icons, the target window, the party
  list, the log, the cast bar, the battlefield countdown (shown while a
  time limit runs: the time left, red in the last minute), the map, the
  menus and the windows that open.
- **Tutorial.** The game menu (Esc) has a Tutorial row, and `/tutorial`
  opens the same window. Its first row starts the guided tutorial: eleven
  short steps in the quest tracker's place (walking, targets, talking, the
  map, filling and clearing the hotbar, saving, a first fight and more). Each
  moves on when you do it; the same row skips one, and the choice of what the
  tracker follows stops it. A new character is told of it once. Below are
  pages to read: getting party members, your other
  characters and recruits, where to go next, moving, fighting, magic, the
  hotbar and macros, crafting, travel, jobs, missions, and saving. Enter opens a page,
  Left/Right turn to the next, Esc goes back. The party page also says what
  your character has to do next for its first alter ego.
- **Quest tracker.** A small window at the left shows one mission or quest
  under way: its title, its next step and the way there. In the step's area
  that is who to see, how far and in which direction; elsewhere it is the
  next area to walk into and its exit. The person, monster or exit is the
  gold mark on the map. By itself it follows what you have begun (a Trust
  quest or your nation's mission first, then quests), else what you can
  begin. To follow another, open its text in the journal (F4) and press
  Enter, or choose it and press Track; the same again turns the tracker
  off. `/tracker` (also the Tutorial window's second row) lists what is open, with Automatic and Off.
  It makes room for an open window or menu; Ctrl+L moves it ("Quest
  tracker"). The choice is kept per character beside the settings, in
  `character-<id>.tracker`, not in the save. The original game has no
  tracker.
- **Party list.** Every member's row, alter egos too, shows HP (red), MP
  (yellow) and TP (green, 0 to 3000) as a bar with its figure; the TP
  figure lights up from 1000. A member whose HP is not known (in another
  area) shows dashes.
- **Pet gauge.** While your pet is out (a charmed or called pet, an
  avatar or spirit, a wyvern, an automaton, or a luopan) a small window
  just above the party list shows its name, its HP bar and its TP (blue
  in Classic and green in Modern from 1000; none for a luopan), as the original's pet line does. With a
  large party it stands above the target window instead. The Modern
  window also shows HP and MP figures. It goes when the pet is released
  or leaves the area. Ctrl+L moves it ("Pet gauge").
- **Examining a monster.** The Check command names a monster's difficulty
  and whether its evasion and defense are high or low for you ("Easy prey,
  high evasion, low defense"), from your accuracy and attack now. Modern's
  target bar shows the same, with a second line only when something stands
  out. "Too weak" starts seven levels below you at level 1 and 20 below at
  level 75; such a monster gives no experience and leaves you alone unless
  you rest.
- **Enemy gauge.** The enemy you are fighting keeps its name, HP bar and
  percent by the party list, whatever you target or lock on. Classic shows
  it while something else is your target (otherwise its target window, over
  the party list, already shows the enemy); Modern shows it for the whole
  fight. Ctrl+L moves it ("Enemy gauge"). The original game has no such
  gauge.
- Loading screens show the destination in the chosen style. Field messages
  fade after a few seconds and stay in the log.

## Systems

- **Monsters called at a ???**. Examine a ??? in the field: it names the item
  it wants. Come back with it (the Auction House sells those nothing else
  gives) and examine it again: the item is taken and the monster appears.
  Some answer only at night, under a full or new moon, or to one race.
- **Voidwalkers**. Speak to Assai Nybaem in Ru'Lude Gardens with 1,000 gil to
  get the Clear Abyssite. Rest (`/heal`) in the old fields: the abyssite tells
  how far and which way the nearest hidden monster lurks. Rest again within
  5 metres and it comes out. One win in ten turns the abyssite into the next,
  which senses stronger ones; those above the Colorful Abyssite break on use.

- **More room.** The Mog Satchel, Sack and Case hold as much as your bag, and
  the eight Mog Wardrobes 80 pieces of equipment each. Open them anywhere:
  Storage in the menu or Z on the equipment screen (Tab goes to the next
  one), or `/satchel`, `/sack`, `/case` and `/wardrobe 1` to `8`. The
  equipment screen offers what the wardrobes hold and wears it straight from
  there, with a full bag too: it takes no place in the bag and keeps its own
  in the wardrobe. The same goes for your companions' wardrobes.
- **A larger bag.** Bluffnix in Lower Jeuno makes your bag five places
  larger for each set of materials he asks for, up to 80 places.
- **Crafting satchel.** Materials, keepsakes such as Samwell's Shank and most
  crafted goods have no place in the bag. They go to the crafting satchel by
  themselves ("Obtained: ... (crafting satchel)"), take no room, and
  Synthesis, trades and quests use them from there. The item list shows them
  after the bag's items. `/craftsatchel`, or Tab from any bag, shows the
  satchel alone.
- **Account bank.** One store for all your characters, 500 places, for
  anything in the bag or the crafting satchel, Rare and Ex items too (not
  the fish and tackle of the fishing creel). It is
  in the moogle's menu, in your Mog House and at the Nomad Moogles, and one of
  the bags Tab goes through where the home storage is in reach. A place holds
  one stack (99 at most from the crafting satchel) or one piece of equipment. A character still carries
  only one of a Rare item. The bank is written at once, apart from your save:
  if you go on from an older save, the bank is right. What you put in since
  that save leaves your character, what you took out since goes back to the
  bank, and a line tells you what moved.
- **Equipment numbers.** The equipment screen shows Attack, Defense, Ranged
  Attack, Accuracy, Ranged Accuracy, Evasion and the resistance to each
  element, as the game itself counts them. While you look at a piece they show
  what it would change. Accuracy and Evasion include your skill and
  attributes; the resistances add up gear, food, bar spells and runes.
- **Lines in the world.** A thin red arc runs from each monster in a fight to
  the one it is after, and a dotted line lies across every way out of the area
  near you, with the name of the place beyond. Settings > Interface turns
  either off, or adds a blue arc from you to your target.
- **Journal.** F4, Missions and Quests in the social menu, or `/missions`,
  `/quests` and `/titles` open one window with three tabs. Missions are
  grouped by nation, then by expansion in the order of their release; quests
  by the region they are taken in, as in the original quest log; titles by
  what earned them. Each group shows how many are under way; in it, what is
  under way comes first and what is completed stands below, apart. Only what
  you have begun is listed, and under Next the mission or first quest that
  waits for you. Up/Down choose (PageUp, PageDown, Home and End move
  further), Enter goes into a group, then to an entry's text, and there
  follows it in the quest tracker; Left/Right change the tab, or the entry
  while its text is open; Esc goes back and F4 closes. The mouse works
  everywhere: click a tab, a group or an entry, and turn the wheel over a
  list or a long text. On the pad the D-pad, A, B and the shoulder buttons
  do the same. The Modern window shows the groups, the entries and the text
  side by side; Classic shows one at a time on the client's quest page.
- **Key items.** Key Items in the main menu (also in the social menu, and
  `/keyitems`) lists every key item you hold, in the original categories
  with the original texts. One leaves the list only when a mission or
  quest takes it.
- **Records of Eminence.** It stands below the regions in the journal's Quests
  tab; Enter, or the Open button, shows the objectives (also `/roe`).
- **Town quests and fame.** A few residents give one of the original
  quests: talk to begin it, then talk again while holding what it asks for
  to hand the items over and take the reward. Finishing quests raises your
  fame with that town, which other quests need. The journal (F4) lists
  your fame last in its Quests tab, and every quest you have begun with
  what it still needs. Only some of the town quests are in so far (see STATUS).
- **Advanced jobs.** Paladin, Dark Knight and the other advanced jobs are
  earned by their original quests (the journal lists the steps); a job a
  character already has experience in is kept. Settings > Gameplay > Job
  quests turns this off and opens every job.
- **Gates in the dungeons.** In the Eldieme Necropolis half of the stone gates
  stand open and half are shut; use any of the switch plates on the walls and
  they change over. With the Magicked Astrolabe (Churano-Shurano in Windurst
  Waters, 10,000 gil) a shut gate opens for you for eight seconds. In Garlaige
  Citadel the three Banishing Gates open with the Pouch of Weighted Stones,
  which lies at a ??? of the first map (G-8), or while three living companions
  stand near you. From their inner side they always open.
- **Maps.** The map vendors of the towns sell area maps through their
  original menu. A map is a key item listed in the Key Items window; the
  F2 map does not need one unless the `owned_maps` setting is on (see
  SETTINGS).
- **Weapon-skill quests.** At the level cap, with enough skill in a weapon,
  the weapon's master (Curilla for swords, Iron Eater for great axes, and
  so on) hands you a map to the Annals of Truth. Defeat the monster that
  keeps them in the dungeon the journal names and return to learn the
  weapon skill. Paying at your home job station still works too.
- **Party.** From level 5 a nation's Trust quest gives the first Trust
  spell (begun at Gondebaud in Southern San d'Oria, Clarion Star in Port
  Bastok or Wetata in Windurst Woods; main menu > Magic > Trust calls
  it); more alter egos come from the original Trust quests and ciphers.
  Trade a cipher to a Trust giver (Gondebaud, Clarion Star or
  Wetata), or talk to one with it in your bag, to learn its alter ego.
  They are dismissed when you save and leave the game. Three alter egos can be out at once;
  Rhapsodies of Vana'diel's Rhapsody in White allows four, Rhapsody in
  Umber five.
  Once you hold a Trust permit, your other characters can join as
  companions in a role you pick. "Change its jobs", under its name in the
  Trust list, picks its main and support job of those it has unlocked (in
  its own save, while it is not called). The Party window (N) equips a
  character companion from its own bag and save; alter egos keep their own
  gear.
- **Experience and limits.** Maat's limit-break quests raise the cap from
  50 to 75 and the Nomad Moogle's from 75 to 99. Merits and, at 99, job
  points use the original menus.
- **Drops, crystals and the Auction House.** Monsters drop what their
  LandSandBoat drop list gives; under Signet (from your nation's guards)
  monsters in the original regions also drop crystals. Any Auction Counter
  or auctioneer sells, at set prices, what your job can use at its level.
- **Nomad Moogles.** Those of Selbina, Mhaura, Kazham, Norg, Rabao, Nashmau
  and Tavnazian Safehold open the Mog Safe, the account bank and the delivery
  box and change your job. The home storage, furniture and flowerpots stay at home.
  Enemies drop gil only where the original's do, unless Settings > Gameplay >
  Every monster drops gil is on.
- **Shops.** Town shopkeepers sell their original goods beside the engine's
  own stock of their kind, and buy whatever you carry that has a selling
  price, whether they stock it or not. When selling, Sell all sells everything
  the list shows after asking once; what you wear and Rare and Ex pieces are
  left alone. Items stack to 99
  (rare ones stay single), so a save with larger stacks does not load in a
  build before 0.142.0-rc12. Each piece of equipment takes a place of its own;
  arrows, bolts, bullets, thrown ammunition, bait and jugs stack. A bag an
  older version filled with stacked equipment keeps all of it, and takes
  nothing more that needs a place until there is room.
- **Magic skills.** Finishing a spell can raise its skill (Elemental, Healing,
  Enfeebling...), up to the cap of your job and level; the last page of the
  Skills window (F8) lists them. Below the cap, enemies resist your spells
  more often; Healing Magic skill also sets how much cures restore. Attack
  spells hit harder the more INT (Banish and Holy: MND) you have over the
  target. A spell's MP is spent when it is finished, not when
  you begin it: an interrupted spell costs nothing and may be cast again at
  once.
- **Elements.** Monsters resist some elements and are weak to others. A
  spell on its own day or in its own weather sometimes hits harder, and on
  the opposite one softer. A spell of a skillchain's element cast right after
  it does about double damage, more on a weak monster or a longer chain.
- **Trade** (main menu): stand by who you mean to trade with, choose up
  to four kinds of item (Enter offers one more of an item), then Offer.
  Talking while holding a quest's items still hands them over.
- **Treasure Pool.** What a full bag cannot take waits there for ten minutes
  (ENGINE: the original's is five), ten items at most, and goes to the bag as
  soon as there is room. `/treasure` or Treasure on the action menu shows it.
  Leaving the area loses it. Items can be dropped during a fight. Crafting
  materials and most crafted goods have no place in the bag and go to the
  crafting satchel. The item list shows them after the bag's own items.
- **Records of Eminence.** Every Vana'diel day (about an hour of play) has one
  objective, named in the log at midnight; it counts by itself. Completing it
  pays sparks and experience, and it begins again at once until the day ends
  (ENGINE). The first list ("Tutorial:
  Basics") is under way from the start: nothing to take on, just do what each
  one asks. The others are taken on and given up with Enter; a repeatable one
  begins again by itself until you give it up. Spend sparks with Rolandienne (Southern San
  d'Oria), Isakoth (Bastok Markets) or Fhelm Jobeizat (Windurst Woods).
- **Synthesis** (main menu, or Use on a crystal in the bag): a crystal and up to eight materials, recipes
  per craft, guild rank tests; every craft reaches 110. Once you have made something,
  the first row (or `/lastsynth`) repeats it. "Synthesize all" makes the
  chosen recipe again every five seconds until the materials or crystals run
  out; the same row stops it, and so do moving, a fight and a full bag.
  A skill rises only from recipes above your level: the farther above, the
  more often and the more at once, up to 0.5. Settings >
  Gameplay > Craft skill limit chooses no shared limit (default) or the
  original one.
- **Guild rank tests.** A skill stops at its rank's cap (10 at first, then ten
  more with each rank). From two levels under the cap, the craft's guild master
  names a test item; bring it and talk to him again, or trade it to him, and
  your rank rises. The log says which item and who takes it when a skill
  reaches its cap, and Synthesis > Crafts shows it too and takes the item
  anywhere. There is no guild to join first.
- **Food and medicines.** Use one from the item list, or in Synthesis >
  Crafting satchel, where U eats the
  selected food or uses the selected potion, ether, Remedy or Panacea
  (rows marked [food] or [medicine]). A meal lasts its original time, one
  at a time, across areas and saves; the log says when it wears off.
- **Fishing** (field menu Fish, or `/fish`): equip a rod and bait, cast in a
  fishing area, then follow the lit arrow with Left/Right until the fish
  tires.
- **Events.** Cutscenes play on the original scripts; Enter advances,
  arrows answer, Esc asks to skip (Settings > Interface).
- **Saving.** The game saves by itself every five minutes when nothing is
  under way (Settings > Gameplay > Autosave). The game menu saves, saves and returns to the title, or exits.
  A newer build upgrades older saves and keeps a backup; an older build may
  refuse a save a newer one upgraded.
