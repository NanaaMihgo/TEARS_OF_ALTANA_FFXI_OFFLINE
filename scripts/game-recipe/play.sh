#!/usr/bin/env bash
# Start Tears of Altana Offline from this folder (written by scripts/build-game.py).
#
#   ./play.sh                    play
#   ./play.sh --check-catalog    quick check of the area catalog (seconds)
#   ./play.sh --check-content    read every area and its caches (a few minutes)
#   ./play.sh --check-event-inputs  check the interface, event and model caches
#
# Saves and settings go to FFXI_SAVE_DIR, by default
# ${XDG_DATA_HOME:-~/.local/share}/ffxi-new-engine/saves.
set -euo pipefail
# -P: the engine refuses some files reached through a symlinked folder.
here=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
u=$here/ui e=$here/events

export FFXI_SAVE_DIR="${FFXI_SAVE_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/ffxi-new-engine/saves}"
mkdir -p -- "$FFXI_SAVE_DIR"

export FFXI_CAMPAIGN=sandoria FFXI_FIELD_ROAM=1 FFXI_DAMAGE_NUMBERS=1
export FFXI_ZONE_LINES=$u/zone.lines
export FFXI_ACTION_EFFECTS=$u/actions.effects FFXI_ACTION_EFFECTS_EXTRA=$u/actions-expansion.effects
# Merged by key, the first file that has an entry wins.
export FFXI_BATTLE_EFFECTS=$u/combat.effects:$u/defense.effects:$u/battle.effects:$u/ranged.effects:$u/species.effects:$u/readies.effects
export FFXI_ACTION_MOTIONS=$u/action.motions FFXI_MONSTER_SKILL_MOTIONS=$u/monster.skill.motions
export FFXI_CAST_MOTIONS=$u/cast.motions FFXI_EFFECT_MODELS=$u/effect.models FFXI_LUOPANS=$u/luopans.creatures
export FFXI_FISHING_MOTIONS=$u/fishing.motions FFXI_FISHING_SOUNDS=$u/fishing.sfx FFXI_ZONE_LIGHTS=$u/zone.lights
export FFXI_NPC_MODELS=$here/npc-models/npc.models
export FFXI_TRUST_MODELS=$here/trust-models/trust.models FFXI_TRUST_SKILL_MOTIONS=$here/trust-models/trust.skill.motions
export FFXI_MOG_HOUSES=$here/mog/mog.houses
export FFXI_UI_ART=$here/menu.art FFXI_UI_SKIN=$here/window.skin
export FFXI_UI_TITLE=$u/title.art FFXI_UI_SCENERY=$u/title.scenery FFXI_UI_LOBBY=$u/lobby.ui
export FFXI_UI_MUSIC=$u/creation.music FFXI_UI_PREVIEW=$u/preview FFXI_UI_BACKDROP=$u/f_ch.bundle
export FFXI_UI_SOUNDS=$u/creation.sounds FFXI_UI_SFX=$u/ui.sfx FFXI_UI_HUD=$u/hud.ui FFXI_UI_ITEMS=$u/items.ui
export FFXI_UI_BATTLEMSG=$u/battle.messages FFXI_UI_NAMECOL=$u/name.colours FFXI_UI_GAME_FONT=$u/font.ui
export FFXI_UI_MERITS=$u/merits.ui FFXI_UI_JOB_POINTS=$u/job_points.ui FFXI_ZONE_MUSIC=$u/zone.music
export FFXI_EVENTS=$e/events.cache FFXI_EVENT_MOTIONS=$e/scenes.providers FFXI_EVENT_STRICT_SCENES=$e/strict-scenes.txt
export FFXI_EVENT_STAGES=$e/event.stages FFXI_EVENT_CREATURES=$e/creatures/event-creatures.registry
export FFXI_EVENT_ACTOR_EFFECTS=$e/actors.effects FFXI_CREATURE_REACTIONS=$e/priest.reactions:$e/battle.reactions
export FFXI_EVENT_DOORS=$e/event.doors FFXI_EVENT_SUBAREAS=$e/event.subareas FFXI_FIELD_DOORS=$e/field.doors

world=(--connections "$here/rank-ten.connections" --avatars "$here/avatars/avatars.registry")
case "${1:-}" in
  '') exec "$here/engine" --areas "$here/world.areas" "${world[@]}" ;;
  --check-catalog|--check-content) [[ $# == 1 ]]; exec "$here/engine" "$1" "$here/world.areas" "${world[@]}" ;;
  --check-event-inputs) [[ $# == 1 ]]; exec "$here/engine" --check-event-inputs --avatars "$here/avatars/avatars.registry" ;;
  --help|-h) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//' ;;
  *) echo "unknown option $1; see --help" >&2; exit 2 ;;
esac
