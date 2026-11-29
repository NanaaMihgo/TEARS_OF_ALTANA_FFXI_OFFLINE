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
- `hud-layout.toml`: where you moved HUD windows, per style; written only
  when a layout differs from the original.

Rules for compatibility with older builds: a new `settings.toml` key is
written only when it is not at its default, as a `#! key = value` line that
older builds read as a comment. A missing or unreadable file means the
defaults.

```toml
version = 1

[display]
resolution = "1280x720"
mode = "windowed"        # windowed | borderless | fullscreen
vsync = true

[graphics]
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
auto_target = "any_direction"   # any_direction | in_view
auto_recentre = true
camera_smoothing = 100          # 0 (snap) .. 200
field_of_view = 57              # 45 .. 75 degrees
stick_deadzone = 20             # 5 .. 50 percent
stick_invert_y = false

[bindings]
move_forward = "W"              # one line per action: move_back, move_left,
                                # move_right, autorun, walk_toggle, camera_*,
                                # recenter_camera, cycle_target, clear_target,
                                # interact, engage, strike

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
```

`interface.toml` keys: `interface_style` (classic | modern), `field_panels`,
`log_lines` (1-8), `log_hold` (seconds), `text_font` (engine | game),
`figure_style` (italic; absent = upright), `minimap_range` (default | 32 |
64 | 96 | 128 | 192 | 256 | area) and `style_switch` (insert; absent =
Ctrl+Insert).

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
| Weather | Off, Classic (the original effects and sounds) or Modern |
| Sky / clouds | Classic or Modern sky; cloud quality |
| Baked shading | The zones' own vertex colours (on by default) |
| Dynamic lighting | The zones' own lamps, engine lamp lights where the data leaves lamps dark, light from spells and effects, sun and moon shadows and direction; Light strength (default 2x), Light range (1x), Shadow strength (100 %) and Effect light strength (2x) |

The engine rolls each area's weather itself (the original server sends
it): the weathers an area has come from its own zone file, how often each
comes up is engine-authored, and the result depends only on the area and
the game clock.

## Controls

Key bindings for the movement, camera and target actions (with conflict
detection), camera speed, invert X/Y, mouse sensitivity, auto-target (any
direction or in view only), auto-recentre, camera smoothing, field of view,
and the gamepad's stick deadzone and invert Y.

## Gameplay

The `[rules]` rates above. They apply at once, in the field too, and are
not stored in saves: experience, drops (chance drops only; certain drops
stay certain), gil, skill-ups, enemy damage and health, notorious monster
health, movement speed, respawn time, monster aggression, and the craft
skill limit (None: every craft to 110; Retail: the original shared limit
past 70).

## Interface

Damage numbers, name plates, HUD scale, battle log view and wording, the
Classic log's lines and hold time, cutscene skip (Esc asks; the event's
script still runs to its end, so every outcome is the same as watching),
interface style, Text font (Engine (sharp): the bundled outline font,
default; Classic (game): the client's own font and HUD sprites, rebuilt
sharp when drawn larger than 1:1), Figure style (upright or italic HUD
figures for the Engine font), Map range and the style switch key.
