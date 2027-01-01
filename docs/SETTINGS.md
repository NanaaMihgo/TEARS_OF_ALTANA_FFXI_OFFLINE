# Settings

One Settings window with five pages: Graphics, Audio, Controls, Gameplay
and Interface. It opens from the title's Config button, and in play from
the main menu's Config panel; Ctrl+I opens a quick page of the interface
settings. Up/Down choose a row, Left/Right change it, Enter toggles or
starts a key binding, Tab / Page Up / Page Down change page, Esc goes
back; the mouse works too. Changes apply at once.

## Files

Settings are presentation and rules choices for the install, never part
of a character's save. They live in the save root (`FFXI_SAVE_DIR`, or the
default saves folder; see [PLAYING.md](PLAYING.md)):

- `settings.toml`: display, graphics, audio, controls, bindings, gameplay
  rates.
- `interface.toml`: interface style and font choices (read by key name;
  unknown keys are ignored).
- `character-<id>.macros` and `character-<id>.tracker`: a character's
  macros, and what its quest tracker follows (`follow = auto`, `off` or one
  mission or quest).
- `hud-layout.toml`: where you moved HUD windows, per style; written only
  when a layout differs from the original.

Rules for compatibility with older builds: a new `settings.toml` key is
written only when it is not at its default, as a `#! key = value` line that
older builds read as a comment. `target_system`, `target_range` and
`draw_distance` are always written in that form: a file that names the target system is the only one that
takes the modern order, so a new file has to name it. A missing or unreadable
file means the defaults.

```toml
version = 1

[display]
resolution = "1280x720"
mode = "windowed"        # windowed | borderless | fullscreen
vsync = true

[graphics]
#! draw_distance = "far"  # standard | far | very_far
rim_lighting = false
anti_aliasing = "off"    # off | fxaa
shadows = "off"          # off | low | high
ambient_occlusion = false
bloom = false
bloom_intensity = 100    # 0..200 percent
weather = "classic"      # off | classic | modern
sky = "classic"          # classic | modern
cloud_quality = "medium" # low | medium | high
baked_shading = true     # the zones' own vertex colours
#! dynamic_lighting = true            # written only when on

[audio]
master = 100
music = 100
effects = 100
voice = 100

[controls]
camera_speed = 100
invert_x = false
invert_y = false
mouse_sensitivity = 100
auto_target = "any_direction"   # any_direction | in_view (Classic below)
#! target_system = "modern"     # modern | classic; see Controls below
#! target_range = "standard"    # close | standard | original
auto_recentre = true
camera_smoothing = 100          # 0 (snap) .. 200
field_of_view = 57              # 45 .. 75 degrees
stick_deadzone = 20             # 5 .. 50 percent
stick_invert_y = false
#! pad_lock = "l3"              # r3 (default, the line absent) | l3 | lt | lb | back | off

[bindings]
move_forward = "W"              # one line per action: move_back, move_left,
                                # move_right, autorun, walk_toggle, camera_*,
                                # recenter_camera, cycle_target, clear_target,
                                # interact, engage, strike
#! lock_on = "End"              # the lock-on key; absent = Numpad *
#! chat = "Space"               # the chat line's key (T always opens it too);
                                # a file without this line is from before it,
                                # and its strike moves from Space to `

[gameplay]
damage_numbers = "environment"  # environment | off | on
name_plates = true
hud_scale = 100
battle_log_view = "battle"      # battle | chat
battle_log_wording = "original" # original | engine
cutscene_skip = true
skip_seen_only = false

[rules]                         # percent; 100 is the engine's normal play
experience = 100                # 50 .. 1000
drops = 100                     # 50 .. 1000
gil = 100                       # 50 .. 1000
enemy_damage = 100              # 50 .. 300 (Easy 50, Normal 100, Hard 150, Very Hard 200)
enemy_hp = 100                  # 25 .. 500
nm_hp = 100                     # 25 .. 500, notorious monsters
movement = 100                  # 50 .. 200
respawn = 100                   # 25 .. 100: the share of a respawn wait kept
skill_ups = 100                 # 50 .. 1000
aggression = true               # monster aggression and linking
#! craft_limit = "retail"       # none (default) | retail
#! job_quests = false           # advanced jobs open without their original quests (default: needed, the line absent)
#! ability_wait = 50            # 10 .. 100 in tens: the share of a job ability's wait kept (default 100, the line absent)
#! burst_window = 5             # 3 .. 30: seconds a skillchain stays open to magic bursts (default 10, the line absent)
#! nm_spawns = "fast"           # retail | standard | fast: notorious monster spawns (default standard, the line absent)
#! mark_placeholders = false    # Wide Scan's list does not name placeholders (default: it does)
#! all_gil = true               # every monster drops gil (default: off)
#! autosave = 10                # 0 (off) | 2 | 5 | 10 | 15 | 30: minutes between automatic saves (default 5, the line absent)
#! save_resting = true          # F5 and the menu's Save only while resting (default: off)
#! owned_maps = true            # an area's F2 map shows only once its own or its region's map is held (default: off)
```

`interface.toml` keys: `interface_style` (classic | modern), `field_panels`,
`log_lines` (1-8), `log_hold` (seconds), `text_font` (engine | game),
`figure_style` (italic; absent = upright), `minimap_range` (default | 32 |
64 | 96 | 128 | 192 | 256 | area), `minimap_rotation` (camera | facing;
absent = north up), `style_switch` (insert; absent = Ctrl+Insert),
`log_text` (80-200, percent; absent = 100), `log_color_<kind>` (one line for
each kind of log line whose colour was changed), `classic_windows` (engine;
absent = retail), `target_lines` (both | off; absent = monsters),
`exit_lines` (off; absent = on) and `classic_hotbar` (held:
shown while Ctrl or Alt is held | off; absent = always; "on" and
"always" read as always; builds that knew only on and off read "held" as
their default, on; a file without the line written by a build whose
default was held now reads as always).

## Graphics

All enhancements are off by default; with them off the frame is the
original drawing. Presets set rim, anti-aliasing, shadows, ambient
occlusion and bloom together ("Original" is all off).

| Option | What it does |
|---|---|
| Rim lighting | A rim of the actor's own light on characters and what they hold |
| Anti-aliasing | FXAA as the last pass before the HUD (no MSAA) |
| Shadows | A directional shadow map from the sun or moon (Low 1024², High 2048²) |
| Ambient occlusion | Screen-space ambient occlusion |
| Bloom | Half-resolution bloom with a soft tone map; adjustable intensity |
| Indoor light | How much caves, dungeons and roofed places are brightened, 0 to 300 % (100 % by default). "Original" (0) draws them as dark as the zone data says. An engine addition: dark places gain the most, bright ones almost nothing, and the change eases in as you walk under a roof. Presets leave it alone. |
| Draw distance | How far away town people and field monsters are drawn: Standard 50 units (the original's reach), Far 80 (the default) or Very far 120. They fade in over half a second as they come into range and fade out as they leave it. Far and Very far are engine choices and hold more bodies in memory. Targeting is unchanged. Presets leave it alone. |
| Weather | Off, Classic (the original effects and sounds) or Modern |
| Sky / clouds | Classic or Modern sky; cloud quality |
| Baked shading | The zones' own vertex colours (on by default) |
| Dynamic lighting | Engine lamp lights where the data leaves lamps dark, light from spells and effects, sun and moon shadows and direction, and the three parts below; Light strength (default 2x), Light range (1x), Shadow strength (100 %) and Effect light strength (2x) |
| Natural light | (Dynamic lighting part, outdoors with Sun and moon direction) sunlight takes the sun's colour (golden low in the sky, white at noon, cool under the moon) and is a little brighter; shade takes the sky's colour and keeps its brightness |
| Atmospherics | (Dynamic lighting part) haze that gathers low down and far off in the zone's fog colour, glowing toward the sun or moon; with shadows on, light shafts where the shadow map lets the light through |
| Surface materials | (Dynamic lighting part) the texture's light and dark detail catches the light as relief, and pale unsaturated surfaces (stone, metal) take a specular highlight from the sun, moon and lamps |
| Water | (Dynamic lighting part) rivers, ponds and the sea ripple, reflect the sky more the flatter you look across them, and glint in the sun, moon and lamps. An engine addition: the original draws water as a moving texture only. The reflection is the sky's colour, not the scene |

The zones' own lamps light their surroundings whether Dynamic lighting is on
or not, as in the original. With it on, its Local lights row turns them off.

Each surface takes the 32 lights nearest the camera (a character the 8
nearest itself). Where more lamps and fires reach than that, as in the
towns, the farthest ones taken fade out toward the first one left out, so
lights change without popping as you move.

Light particles (the point lights some scene, weather and effect programs
carry) light their surroundings too: those of scenes and weather with the
local lights, those of spells, emotes and other effects with the effect
lights. As in the original, particles of one name share one light, and a
name the zone's own lamps already use is left to the lamp. The original
lights with them only the zone surfaces that name them; here they light
whatever is near, like the zone's lamps.

The four parts are on by default once Dynamic lighting is switched on;
each is written to `settings.toml` only when off (`#! dynamic_natural_light`,
`#! dynamic_atmospherics`, `#! dynamic_materials`, `#! dynamic_water` =
false). Shadows darken
the shown colour as the zones' own light composes it, so they read as deep
as the Shadow strength says.

The engine rolls each area's weather itself (the original server sends
it): the weathers an area has come from its own zone file, how often each
comes up is engine-authored, and the result depends only on the area and
the game clock.

## Controls

Key bindings for the movement, camera, target and large map actions (with conflict
detection), camera speed, invert X/Y, mouse sensitivity, target system,
target range, Tab lock, auto-target, auto-recentre, camera smoothing, field
of view, and the gamepad's stick deadzone, invert Y and lock-on button.

R may carry a binding (auto-run on R, for example); while you are downed R
still returns you to the home point.

The target system (`target_system`) picks how Tab and the `<st>` sub-target
cursor choose among the actors in range, and the target range
(`target_range`) how far those actors may stand: `close` 12 units,
`standard` 25 (the default) or `original` the 50 units the game's own actions
use, which is what the engine offered before the setting existed. Anything
beyond the reach is not offered at all.

The reach is also how far the camera lock holds: keep a target and walk out
past the reach and the lock lets go, while the target stays selected until it
is cleared (Backspace) or another is taken — so a locked opponent that runs
off releases the view, but you do not lose the target by drifting. A name
plate may still be clicked out to the 50 units the game's actions use, which
selects the actor without the camera holding it.

Tab locks camera on target (`tab_lock`, on by default, also on the
Ctrl+I quick page) says whether Tab and Shift+Tab lock the camera on the
target they take. Off, Tab only selects, as the original client's Tab
does: the camera stays where you put it and you run freely; a lock you
held lets go at the next Tab. Clicking a name plate still locks. The line
is written only when the lock is off (`#! tab_lock = false`, a comment to
older builds); a file without it keeps the lock on.

Lock on / off (Numpad * by default) locks the camera on the current target
without engaging it, or lets it go, as `/lockon` does. Gamepad lock-on
button (`pad_lock`) picks the pad button for it: R3 (the default), L3, LT,
LB, Back / View or Off. The button gives up its usual field action, except
that R3 still recentres the camera while you have no target; in Modern the
buttons held with RT keep their hotbar use. A settings file from before the
lock-on key that already uses Numpad * for another action keeps it there,
and lock-on takes a free key (End, if it is free).

The orders:

- Modern (the default for a new file) takes the closest actor in front of
  you. Each candidate costs its distance plus a penalty for how far off the
  middle of the view it stands: 15 units at right angles, and 25 more once
  past the camera (engine-authored figures). An actor beside or behind you is
  therefore only taken when it is nearer by more than that. Nothing is
  dropped: Tab still reaches all round, and behind the camera always comes
  last.
- Classic uses Auto-target: "Any direction" takes the nearest all round the
  player, "In view only" the original's nearest in front and then left to
  right across the view. Auto-target is greyed out while Modern is chosen, and
  keeps its value for when Classic returns.

A settings file written before these exist has neither line: it reads Classic
and Standard. The first keeps a save made before them on the Tab it had; the
second is the engine's own reach, so say so when a trial is handed over.

## Gameplay

The `[rules]` rates above. They apply at once, in the field too, and are
not stored in saves: experience, drops (chance drops only; certain drops
stay certain), gil, skill-ups, enemy damage and health, notorious monster
health, movement speed, respawn time, monster aggression, and the craft
skill limit (None: every craft to 110; Retail: the original shared limit
past 70).

**Job quests** (on by default) makes each advanced job wait for its original
quest; a job a character already has experience in is kept, and off opens
every job. A job still to earn is grey in the job lists and cannot be chosen,
as main or support job. **Maps must be owned** (off by default) shows the F2 map of an
area only once its map is held: the map of its own name (most dungeons) or
the regional map of its conquest region (the engine's own rule). Towns are
never withheld.

**Job ability wait** (10 to 100 %) shortens how long your job abilities take
to be ready again; it applies to a wait already running. Two-hour abilities,
spells, companions and pets keep theirs. **Every monster drops gil** (off by
default) also gives gil for the monsters whose original drops have none, a
sum the engine sets by their level. **Save only while resting** (off by
default) makes F5 and the game menu's Save wait until you rest (H) or stand
out of combat with full HP and MP; leaving the game still saves. **Autosave**
(every 5 minutes by default; off, 2, 5, 10, 15 or 30) saves by itself at the
first quiet moment after that time: out of a fight, with no conversation or
spell under way. A failure is shown; a success is silent.

**Magic burst window** (3 to 30 seconds, 10 by default as in the original
game) is how long after a skillchain a spell of its element can magic burst.
A change counts from the next skillchain.

**Notorious monster spawns** sets how often they come up (Standard and Fast
are the engine's own figures):

| Choice | Wait after a defeat | A lottery's chance per placeholder |
|---|---|---|
| Retail | LandSandBoat's (up to a day) | LandSandBoat's (mostly 5 to 20 %) |
| Standard (default) | The same, 2 hours at most | Added again for every miss: 10 % is certain at the tenth |
| Fast | Half of Standard's | Twice the chance, added again for every miss |

A change applies to waits already running. The enemy respawn time shortens
these waits too. No choice changes the weather, moon or hours a monster waits
for. In every choice the waits of ordinary and notorious monsters run on
while you play in other areas. **Wide Scan marks placeholders** (on by
default) names the notorious monster beside its placeholder in the list.

## Interface

Damage numbers, name plates, HUD scale, battle log view and wording
(Original: the client's battle and system messages where it has one,
including the refusals it words itself such as "You must wait longer to
perform that action."; Engine: the engine's own text everywhere), the
Classic log's lines and hold time, cutscene skip (Esc asks; the event's
script still runs to its end, so every outcome is the same as watching),
Log text size (80 to 200 %), the log's colours (one row for each kind of
line: chat, notices, damage you deal, damage you take, misses, healing,
enemy actions, rewards), interface style, Text font (Engine (sharp): the bundled outline font,
default; Classic (game): the client's own font and HUD sprites, rebuilt
sharp when drawn larger than 1:1), Figure style (upright or italic HUD
figures for the Engine font), Map range, Map rotation (North up, Turn with
camera or Turn with facing: the round map around the player turns so that
where the camera looks or the character faces is up, and the compass marks
on the ring (the N, and the Classic ring's studs) turn with it so they keep
showing the real directions. Turn with camera also draws the camera's view
as a pale cone pointing up, and the player's arrow shows the character's
facing inside it. The whole-area view always stays north up), the style
switch key, Modern Ctrl/Alt hotbars (the two rows over the Modern hotbar,
shown by default; `hotbar_rows` in `interface.toml`), Target lines (a thin
red arc from each monster in a fight to the one it is after: Monsters, the
default; Monsters and you adds a blue one from you to your target; Off), Lines
across exits (dots across every way out of the area near you, with the name of
the place beyond; on by default), and Classic hotbar (the ten-slot bar just above the Classic
log: Always, the default, shows it all the time; Ctrl or Alt held shows
it while either key is held and while a list is open to fill its slots or
the layout editor is open, and its number keys run its slots while it is
hidden; Off leaves the number keys to the fixed actions only; the macro
palette shows while Ctrl or Alt is held whatever this is).
