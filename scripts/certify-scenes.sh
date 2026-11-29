#!/bin/bash
# Strict scene recertification: one viewer run per runs.tsv candidate (every
# candidate, every time, with the given viewer) against the package's own
# catalog. Writes results.tsv (in runs.tsv order), strict-scenes.txt (passing
# scenes only) and timings.tsv (per-scene wall seconds) into the output dir.
#
# Usage: scripts/certify-scenes.sh [options] <bake dir> <package dir>
#   -P N               viewer runs at a time (default $CERTIFY_P, else 8; the
#                      measured best on the 16-core/30 GB build machine, see
#                      docs/DEVELOPMENT.md "Release gate")
#   --viewer PATH      viewer executable (default $VIEWER, else
#                      <bake dir>/viewer, else target/release/viewer)
#   --avatars PATH     avatar registry (default $AVATARS, else
#                      <package>/avatars/avatars.registry)
#   --runs FILE        candidates (default $RUNS, else <bake dir>/runs.tsv)
#   --out DIR          output dir (default $OUT, else <bake dir>)
#   --mode MODE        --check-event (default, $MODE) or --verify-event
#   --catalog FILE     area catalog (default <package>/world-toau.areas)
#   --connections FILE (default <package>/rank-ten.connections)
#   --order FILE       an earlier timings.tsv; scenes run longest first
#                      (default <out>/timings.tsv when present). Order only
#                      changes scheduling, never which scenes run.
#   --no-data          run without FFXI_DATA_DIR (also NO_DATA=1)
#   --data-dir DIR     owned data install (default $FFXI_DATA_DIR; one of the
#                      two, or --no-data, is required)
#   --timeout S        per-scene timeout in seconds (default 900)
#   PROBE_EXTRA="VAR=value ..." adds environment to every run (probes).
# The bake's actors.effects, priest.reactions, event.doors, event.subareas and
# event.stages (re712) are passed when present, mirroring packaged play.
set -u
here=$(cd "$(dirname "$0")/.." && pwd)
P=${CERTIFY_P:-8}
MODE=${MODE:---check-event}
NO_DATA=${NO_DATA:-}
DATA_DIR=${FFXI_DATA_DIR:-}
TIMEOUT=900
ORDER=""; CATALOG=""; CONNECTIONS=""
args=()
while [ $# -gt 0 ]; do
  case $1 in
    -P) P=$2; shift 2 ;;
    -P*) P=${1#-P}; shift ;;
    --viewer) VIEWER=$2; shift 2 ;;
    --avatars) AVATARS=$2; shift 2 ;;
    --runs) RUNS=$2; shift 2 ;;
    --out) OUT=$2; shift 2 ;;
    --mode) MODE=$2; shift 2 ;;
    --catalog) CATALOG=$2; shift 2 ;;
    --connections) CONNECTIONS=$2; shift 2 ;;
    --order) ORDER=$2; shift 2 ;;
    --no-data) NO_DATA=1; shift ;;
    --data-dir) DATA_DIR=$2; shift 2 ;;
    --timeout) TIMEOUT=$2; shift 2 ;;
    -h|--help) sed -n '2,30p' "$0"; exit 0 ;;
    -*) echo "unknown option $1" >&2; exit 2 ;;
    *) args+=("$1"); shift ;;
  esac
done
[ ${#args[@]} -eq 2 ] || { sed -n '2,30p' "$0" >&2; exit 2; }
case $P in ''|*[!0-9]*|0) echo "-P needs a positive number" >&2; exit 2 ;; esac
if [ -z "$NO_DATA" ] && [ ! -f "$DATA_DIR/FTABLE.DAT" ]; then
  echo "no owned install: give --data-dir DIR or set FFXI_DATA_DIR (or --no-data)" >&2; exit 2
fi
# Each check-event viewer holds about 1.1 GB resident; never start more than
# the available memory holds (other work on the machine may be using it).
avail_kb=$(awk '/^MemAvailable:/ {print $2}' /proc/meminfo 2>/dev/null)
if [ -n "$avail_kb" ]; then
  fit=$(( avail_kb / (1200 * 1024) )); [ "$fit" -lt 1 ] && fit=1
  if [ "$fit" -lt "$P" ]; then
    echo "only $((avail_kb / 1024)) MB available: P lowered from $P to $fit" >&2; P=$fit
  fi
fi
B=$(cd "${args[0]}" && pwd); PKG=$(cd "${args[1]}" && pwd)
if [ -z "${VIEWER:-}" ]; then
  if [ -x "$B/viewer" ]; then VIEWER=$B/viewer; else VIEWER=$here/target/release/viewer; fi
fi
[ -x "$VIEWER" ] || { echo "no viewer executable at $VIEWER" >&2; exit 2; }
AVATARS=${AVATARS:-$PKG/avatars/avatars.registry}
RUNS=${RUNS:-$B/runs.tsv}
OUT=${OUT:-$B}
CATALOG=${CATALOG:-$PKG/world-toau.areas}
CONNECTIONS=${CONNECTIONS:-$PKG/rank-ten.connections}
cd "$here"  # as the earlier per-round scripts: the viewer runs from the repo root
export TMPDIR=${TMPDIR:-/tmp}
mkdir -p "$TMPDIR" "$OUT/runs"
[ -z "$ORDER" ] && [ -f "$OUT/timings.tsv" ] && ORDER=$OUT/timings.tsv
# Keep the previous timings for scheduling before this run replaces them.
if [ -n "$ORDER" ]; then cp "$ORDER" "$OUT/.order.tsv" 2>/dev/null || ORDER=""; fi

EXTRA="${PROBE_EXTRA:-}"
[ -f "$B/actors.effects" ] && EXTRA="$EXTRA FFXI_EVENT_ACTOR_EFFECTS=$B/actors.effects"
[ -f "$B/priest.reactions" ] && EXTRA="$EXTRA FFXI_CREATURE_REACTIONS=$B/priest.reactions"
[ -f "$B/event.doors" ] && EXTRA="$EXTRA FFXI_EVENT_DOORS=$B/event.doors"
[ -f "$B/event.subareas" ] && EXTRA="$EXTRA FFXI_EVENT_SUBAREAS=$B/event.subareas"
[ -f "$B/event.stages" ] && EXTRA="$EXTRA FFXI_EVENT_STAGES=$B/event.stages"
export B PKG OUT VIEWER AVATARS MODE NO_DATA DATA_DIR TIMEOUT CATALOG CONNECTIONS EXTRA

run() {
  IFS=$'\t' read -r zone event campaign params <<<"$1"
  out=$OUT/runs/$zone-$event
  rm -rf "$out"
  if [ "$params" = "-" ]; then args="$zone"; else args="$zone $event $params"; fi
  if [ -n "$NO_DATA" ]; then data=(); else data=("FFXI_DATA_DIR=$DATA_DIR"); fi
  start=$(date +%s.%N)
  # $EXTRA and $args are deliberately word-split (VAR=value lists, CLI args).
  env -u FFXI_CAMPAIGN -u FFXI_DATA_DIR FFXI_CAMPAIGN=$campaign FFXI_EVENTS=$B/events.cache \
    FFXI_EVENT_MOTIONS=$B/scenes.providers FFXI_EVENT_CREATURES=$B/creatures/event-creatures.registry \
    "${data[@]}" \
    FFXI_UI_ART=$PKG/menu.art FFXI_UI_SKIN=$PKG/window.skin FFXI_AUDIO_DEVICE=null FFXI_NPC_LOOKS=1 $EXTRA \
    FFXI_SAVE_DIR=$out-saves \
    timeout "$TIMEOUT" "$VIEWER" --avatars "$AVATARS" --connections "$CONNECTIONS" \
      $MODE "$out" "$CATALOG" $args > "$out.log" 2>&1
  rc=$?
  end=$(date +%s.%N)
  verdict=$(head -1 "$out/report.txt" 2>/dev/null | cut -c1-140)
  [ -z "$verdict" ] && verdict=$(grep -A1 panicked "$out.log" | tail -1 | cut -c1-200)
  rm -rf "$out-saves"
  printf '%s\t%s\t%s\t%s\n' "$zone" "$event" "$rc" "$verdict"
  printf '%s\t%s\t%.2f\t%s\n' "$zone" "$event" "$(echo "$end - $start" | bc)" "$rc" >> "$OUT/.timings.part"
}
export -f run

rm -f "$OUT/.timings.part"
# Every candidate runs; a scene with a recorded time runs longest first, new
# scenes first of all (unknown cost), so the slowest scene never starts last.
grep -v '^#' "$RUNS" | grep -v '^$' > "$OUT/.candidates.tsv"
if [ -n "$ORDER" ]; then
  awk -F'\t' 'NR==FNR {t[$1"\t"$2]=$3; next} {k=$1"\t"$2; printf "%s\t%s\n", (k in t ? t[k] : 1e9), $0}' \
    "$OUT/.order.tsv" "$OUT/.candidates.tsv" | sort -t$'\t' -k1,1gr -s | cut -f2- > "$OUT/.scheduled.tsv"
else
  cp "$OUT/.candidates.tsv" "$OUT/.scheduled.tsv"
fi
started=$(date +%s)
echo "certifying $(wc -l < "$OUT/.candidates.tsv") scenes, P=$P, viewer $VIEWER ($(sha256sum "$VIEWER" | cut -c1-16))" >&2
xargs -P"$P" -d '\n' -I{} bash -c 'run "$1"' _ {} < "$OUT/.scheduled.tsv" > "$OUT/.results.part"
# results.tsv in runs.tsv order, independent of P and completion order.
awk -F'\t' 'NR==FNR {r[$1"\t"$2]=$0; next} ($1"\t"$2) in r {print r[$1"\t"$2]}' \
  "$OUT/.results.part" "$OUT/.candidates.tsv" > "$OUT/results.tsv"
awk -F'\t' 'NR==FNR {r[$1"\t"$2]=$0; next} ($1"\t"$2) in r {print r[$1"\t"$2]}' \
  "$OUT/.timings.part" "$OUT/.candidates.tsv" > "$OUT/timings.tsv"
rm -f "$OUT/.results.part" "$OUT/.timings.part" "$OUT/.candidates.tsv" "$OUT/.scheduled.tsv" "$OUT/.order.tsv"
awk -F'\t' '$3==0 && $4 ~ /^PASS/ {print $1"/"$2}' "$OUT/results.tsv" | sort -t/ -k1,1n -k2,2n > "$OUT/strict-scenes.txt"
sort -t$'\t' -k3,3g "$OUT/timings.tsv" | awk -F'\t' -v wall=$(( $(date +%s) - started )) -v p="$P" \
  '{t[NR]=$3; s+=$3} END {if (NR) {q=int(NR*0.9); if (q<1) q=1; printf "scene seconds: sum %.0f, median %.1f, p90 %.1f, max %.1f (%s/%s); wall %ds at P=%s\n", s, t[int((NR+1)/2)], t[q], t[NR], $1, $2, wall, p}}' >&2
echo "certified $(wc -l < "$OUT/strict-scenes.txt") of $(grep -v '^#' "$RUNS" | grep -vc '^$')"
