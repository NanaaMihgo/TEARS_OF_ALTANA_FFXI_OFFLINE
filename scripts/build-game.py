#!/usr/bin/env python3
"""Build the playable game from source and a FINAL FANTASY XI install you own.

    scripts/build-game.py --data "/path/to/FINAL FANTASY XI" --out DIR [options]

Everything the game runs from is baked from the install by the engine's own
tools, in one pass: the area catalog and its zone bundles, the interface,
music, events, creature and character models, effects and the rules files.
The result is a self-contained folder with a launch description
(DIR/launch.json, read by the launcher app) and a script made from it
(DIR/play.sh); the install is not read again at run time.

The build is resumable. Each step records what it was made from in
DIR/.build/; running the same command again skips steps whose inputs are
unchanged and redoes the rest. A failed step leaves the earlier ones in place.
The inputs include a digest of the install's file tables (FTABLE/VTABLE) and
area-name row count, so a patched install bakes again.

It runs in two phases. The first bakes everything the game runs from and
runs the package checks; the game is then playable (DIR/.build/build.json
is written with "certified": false and "pending" naming the steps left).
The second, scene certification, plays every cutscene candidate to its end
with the package's own engine; until it ends, events/strict-scenes.txt is a
stand-in that certifies no scene, and every cutscene plays on the engine's
non-strict path. When it ends the list is replaced, build.json says
"certified": true and the event-inputs check runs again on the new list; a
game started after that uses it. Certification resumes: scenes already
judged with the same inputs are not played again.

Any install at or above the minimum client works: the base game and all
eight expansion folders (ROM2-ROM9), with at least the slots and area-name
rows of the client the engine was made against (formats::client_profile).
An older install stops the build with one sentence naming what is missing.
Anything else that differs is reported, not refused: DIR/.build/compat.tsv
lists, per feature (install, zone, rig, actor, actor-id, objective, weather), its key, a status
(ok, resolved, degraded, off) and the detail. A rig that no longer converts
is left out, and so is an actor whose id or rig the install cannot give,
unless its LandSandBoat name names exactly one row of the zone's table: then
it keeps its id with that row (DIR/.build/resolved-ids.tsv lists those); a
zone file that changed is reported, and its areas bake only if their own
checks pass.

Options:
  --jobs N          steps run in parallel (default 2; the large bakes use
                    3-5 GB of memory each)
  --only STEP,...   run only these steps (and nothing that depends on them)
  --list            print the steps and exit
  --defer-certify   stop once the game is playable; certification is left
                    pending for a later run (this command again without the
                    option, or --certify)
  --certify         run only the pending certification of a playable build
  --hold-catalog    bake every step but the catalog (world:areas) and the
                    steps that read it, and stop: the catalog-wide files a
                    running game reads (world.areas, world.pending,
                    ui/zone.lines, ui/title.scenery, events/scenes.providers)
                    and build.json stay as they are. The same command without
                    the option then puts them in place, checks the game and
                    marks it playable. The launcher uses it for a --set full
                    run over a starter build while the starter game may run
  --set full|starter
                    the areas to build (default full: the whole world).
                    starter (experimental for direct use; the launcher's
                    first build uses it) builds only the areas of
                    scripts/game-recipe/starter.areas (the three nations'
                    start towns, their first missions' areas and the title
                    screen's bundles), about 15 GB; the rest are listed in
                    DIR/world.pending, which the engine reads (travel there
                    is refused until they are built), and only the start
                    towns' scenes are certified. One starter build has been
                    made end to end (from a later client than the minimum:
                    15 GB, playable, its checks pass); none has been played
                    in a window yet. A later --set full over the same
                    DIR keeps every step the two sets share, and the
                    starter game stays playable until the full one is
  --check-only      skip baking; run the package checks on DIR
  --reference DIR   compare the checks and every file with another package
                    (DIR/manifest.json's sha256 when it has one); writes
                    DIR/.build/compare.tsv
  --reference-checks DIR
                    the reference's check outputs (catalog.out, content.out,
                    event-inputs.out; default: the reference's .build/checks/)
  --force STEP,...  redo these steps even if they look up to date
  --strict          fail the build when compat.tsv has a degraded or off row
                    (for the install the engine was made against, where any
                    such row is a regression)
  --progress-json   also print one machine-readable line per event, for the
                    launcher app: "@progress " and a JSON object with "event"
                    (plan, start, done, failed, check, checked, playable,
                    finished; with --hold-catalog, plan and finished also
                    name the held steps) and its fields; the text lines are
                    unchanged
  --tools DIR       use the prebuilt tools in DIR (each bake tool by its
                    name, the engine as viewer) instead of building them;
                    a release archive's tools/ folder is used by default

Requirements: Python 3.10+, ffmpeg (music and voices), Rust (stable) unless
the tools are prebuilt (a release archive), about
45 GB free for DIR plus about 15 GB of temporary space (TMPDIR), and a GPU
only for playing, not for building.

Windows: the same command (python scripts/build-game.py ...) with the MSVC
Rust toolchain and ffmpeg.exe on PATH; the package's engine is engine.exe.
No shell is needed to build. The package checks at the end start the game
through play.sh, so they are skipped there (not yet play-tested on Windows).
"""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
WINDOWS = os.name == 'nt'
EXE = '.exe' if WINDOWS else ''   # the suffix of the engine's executables
# Text the builder writes is UTF-8 with \n line ends on every system (the
# package's text files and its own records), as it reads it.
TEXT = {'encoding': 'utf-8', 'newline': '\n'}
RECIPE = ROOT / 'scripts' / 'game-recipe'
# A release archive's prebuilt tools (scripts/stage-release.py): every bake
# tool by its name and the engine as `viewer`.
PREBUILT = ROOT / 'tools'
FORMAT = 'tears-of-altana-offline-build-v1'
PROGRESS = False   # --progress-json


def progress(event, **fields):
    """One --progress-json event line (nothing without the option)."""
    if PROGRESS:
        say('@progress ' + json.dumps({'event': event, **fields}, sort_keys=True))


def say(line):
    """One whole output line in one write, so that a line a step's own
    thread prints (a long step's progress) never lands inside another."""
    sys.stdout.write(line + '\n')
    sys.stdout.flush()


# --------------------------------------------------------------------------
# Steps

class Step:
    """One command that writes some package files.

    `outputs` are paths relative to the package root; one ending in `/` is a
    folder and stands for every file the step writes below it. The command
    writes into a fresh staging folder laid out like the package; when it
    succeeds the outputs are moved into place. `run` is called with a Context and
    the staging folder and returns nothing; it raises on failure.
    `optional` lists outputs the step may leave out (a feature this install
    cannot give, with a compat row saying so); the rest must be written.
    `soft` names the feature a step gives when the game can run without it:
    if the step fails (a client whose data the tool does not recognise), its
    outputs are left out, an `off` compat row says why, and the build goes
    on. A fixed tool or another install runs it again (its key changes).
    `pending` (steps of a DEFERRED group only) is called with a Context when
    the game is playable and the step is not done yet; it writes the stand-in
    the game runs with meanwhile. `after` names steps it waits for when they
    are part of the run, without depending on them (not part of its key).
    """

    def __init__(self, name, group, outputs, run, deps=(), inputs=(), tools=(), memory_gb=1,
                 intermediates=(), params=None, optional=(), pending=None, after=(), soft=None):
        self.name, self.group = name, group
        self.params = params            # recipe text that defines the step (part of its key)
        self.outputs = list(outputs)
        self.optional = set(optional)
        self.intermediates = list(intermediates)  # under DIR/.build/intermediate/, not shipped
        self.run = run
        self.deps = list(deps)
        self.inputs = list(inputs)      # repo files whose contents define the step
        self.tools = list(tools)        # tool names (examples or 'viewer')
        self.memory_gb = memory_gb
        self.pending = pending
        self.after = list(after)        # steps it runs after when they are selected (order only, not its key)
        self.watch = None               # a function of the build whose result is part of the key
        self.soft = soft                # the feature's name when the game runs without it


class Context:
    def __init__(self, args):
        self.data = Path(args.data).resolve() if args.data else None
        self.out = Path(args.out).resolve()
        self.state = self.out / '.build'
        self.logs = self.state / 'logs'
        self.tmp = Path(os.environ.get('TMPDIR')
                        or (tempfile.gettempdir() if WINDOWS else '/tmp')).resolve()
        self.target = Path(os.environ.get('CARGO_TARGET_DIR') or ROOT / 'target').resolve()
        # Prebuilt tools (a release archive's tools/ folder, or --tools): the
        # bake tools and the engine are used as they are, without cargo.
        tools = getattr(args, 'tools', None)
        self.prebuilt = (Path(tools).resolve() if tools
                         else PREBUILT if PREBUILT.is_dir() else None)
        self.lock = threading.Lock()
        self.strict = getattr(args, 'strict', False)
        self.install = None   # the install digest (check_install); None: not part of the records

    def tool(self, name):
        if self.prebuilt:
            return self.prebuilt / f'{name}{EXE}'
        if name == 'viewer':
            return self.target / 'release' / f'viewer{EXE}'
        return self.target / 'release' / 'examples' / f'{name}{EXE}'

    def env(self, **extra):
        env = {k: v for k, v in os.environ.items() if not k.startswith('FFXI_')}
        env['TMPDIR'] = str(self.tmp)
        if WINDOWS:   # the tools' temporary folder there (Rust reads TMP, not TMPDIR)
            env['TMP'] = env['TEMP'] = str(self.tmp)
        if self.data:
            env['FFXI_DATA_DIR'] = str(self.data)
        # The music and voice decoders (default /usr/bin/ffmpeg; on Windows ffmpeg.exe on PATH).
        if shutil.which('ffmpeg'):
            env['FFXI_BAKE_FFMPEG'] = shutil.which('ffmpeg')
        env.update({k: str(v) for k, v in extra.items()})
        return env

    def capture(self, cmd):
        """Run a tool outside any step; its exit status and output as text."""
        return subprocess.run([str(c) for c in cmd], env=self.env(), capture_output=True,
                              text=True, encoding='utf-8', errors='replace',
                              stdin=subprocess.DEVNULL)

    def sh(self, step, cmd, cwd=None, env=None, stdout=None):
        """Run a command, appending its output to the step's log."""
        cmd = [str(c) for c in cmd]
        log = self.logs / f'{slug(step.name)}.log'
        with open(log, 'a', encoding='utf-8') as f:
            f.write(f'$ {" ".join(cmd)}\n')
            f.flush()
            started = time.monotonic()
            out = open(stdout, 'wb') if stdout else f
            try:
                rc = subprocess.run(cmd, cwd=cwd, env=env or self.env(), stdout=out,
                                    stderr=f, stdin=subprocess.DEVNULL).returncode
            finally:
                if stdout:
                    out.close()
            f.write(f'# exit {rc} after {time.monotonic() - started:.1f} s\n')
        # Ended from outside (a signal on POSIX, a status such as Ctrl-C's
        # on Windows): the tool gave no verdict on the data.
        if rc < 0 or rc > 255:
            raise StepInterrupted(f'{Path(cmd[0]).name} was stopped ({rc}); see {log}')
        if rc != 0:
            why = last_words(log)
            failure = StepInterrupted if PASSING.search(why) else StepFailed
            raise failure(f'{Path(cmd[0]).name} exited {rc}: {why}; see {log}')


class StepFailed(Exception):
    pass


class StepInterrupted(StepFailed):
    """A tool was stopped from outside (interrupted, killed for memory), or
    by something that passes (PASSING). A soft step is not left out for it:
    the step fails and runs again."""


# A tool's error that says nothing about the install: a full disk, no memory,
# too many open files, a drive that went away (Linux's and Windows's codes as
# Rust prints them).
PASSING = re.compile(
    r'no space left|not enough space|disk quota|out of memory|cannot allocate|allocation of|'
    r'too many open files|input/output error|'
    r'\(os error (?:4|5|12|23|24|28|112|121|122|1450|1455)\)', re.IGNORECASE)


def last_words(log, limit=300):
    """What a failed tool said last: its error line from the end of `log`."""
    with open(log, 'rb') as f:
        f.seek(0, os.SEEK_END)
        f.seek(max(0, f.tell() - 8192))
        lines = [l.strip() for l in f.read().decode('utf-8', 'replace').splitlines()]
    said = [l for l in lines if l and not l.startswith(('$ ', '# exit ', 'note: '))]
    errors = [l for l in said if re.match(r'(?i)error|thread .* panicked|traceback', l)]
    return (errors or said or ['it said nothing'])[-1][:limit]


def slug(name):
    """A step name as one file name (step names hold ':' and '/')."""
    return name.replace('/', '__').replace(':', '--')


def sha256(path, chunk=1 << 22):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        while block := f.read(chunk):
            h.update(block)
    return h.hexdigest()


def recipe_lines(name):
    """Non-comment, non-blank lines of a scripts/game-recipe file."""
    lines = (RECIPE / name).read_text(encoding='utf-8').splitlines()
    return [l for l in lines if l.strip() and not l.lstrip().startswith('#')]


# --------------------------------------------------------------------------
# The recipe. Groups are filled in by the recipe modules below; each adds
# Steps to STEPS. Order inside a group does not matter: deps decide it.

STEPS = {}


def step(*a, **k):
    s = Step(*a, **k)
    if s.name in STEPS:
        raise SystemExit(f'duplicate step {s.name}')
    STEPS[s.name] = s
    return s


def copy_rules(ctx, stage):
    for line in recipe_lines('rules.tsv'):
        name, source = line.split('\t')
        dest = stage / name
        if source.startswith('campaign/'):
            shutil.copyfile(ROOT / 'crates/world-core/content' / source, dest)
        elif source.startswith('marker:'):
            ctx.sh(STEPS['rules'], [ctx.tool('pack_marker'), source[len('marker:'):]], stdout=dest)
        else:
            raise StepFailed(f'rules.tsv: unknown source {source!r} for {name}')


ENGINE = f'engine{EXE}'   # the package's engine executable (engine.exe on Windows)


def copy_engine(ctx, stage):
    shutil.copy2(ctx.tool('viewer'), stage / ENGINE)


# The launch description: scripts/game-recipe/launch.json is the one source
# of truth for how the game starts (engine, environment, arguments, checks).
# The build gets it as launch.json, read by the launcher app, and as play.sh,
# a shell script generated from it.
LAUNCH_FORMAT = 1
BUILD_PATH = '{build}/'
PLAY_SH_HEAD = """#!/usr/bin/env bash
# Start Tears of Altana Offline from this folder (written by scripts/build-game.py).
#
#   ./play.sh                    play
#   ./play.sh --check-catalog    quick check of the area catalog (seconds)
#   ./play.sh --check-content    read every area and its caches (a few minutes)
#   ./play.sh --check-event-inputs  check the interface, event and model caches
#
# Saves and settings go to FFXI_SAVE_DIR, by default
# ${XDG_DATA_HOME:-~/.local/share}/ffxi-new-engine/saves.
# Generated from scripts/game-recipe/launch.json, as is launch.json beside it.
set -euo pipefail
# -P: the engine refuses some files reached through a symlinked folder.
here=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
"""
SAFE_PATH = re.compile(r'^[A-Za-z0-9._/-]+$')
SAFE_NAME = re.compile(r'^[A-Z][A-Z0-9_]*$')


def launch_description(windows=None):
    """The recipe's launch.json for a build on this platform (or `windows`)."""
    launch = json.loads((RECIPE / 'launch.json').read_text(encoding='utf-8'))
    if launch.get('format') != LAUNCH_FORMAT:
        raise StepFailed(f'launch.json: format {launch.get("format")!r}, expected {LAUNCH_FORMAT}')
    if windows if windows is not None else os.name == 'nt':
        launch['engine'] += '.exe'
    return launch


def _sh_value(value):
    """One shell word for a launch.json value: a build path, path list or literal."""
    if isinstance(value, list):
        return '"' + ':'.join(_sh_value(v)[1:-1] for v in value) + '"'
    if value.startswith(BUILD_PATH):
        rel = value[len(BUILD_PATH):]
        if not SAFE_PATH.match(rel) or '..' in rel.split('/'):
            raise StepFailed(f'launch.json: unsupported build path {value!r}')
        return f'"$here/{rel}"'
    if '{build}' in value:
        raise StepFailed(f'launch.json: {{build}} must start a value: {value!r}')
    return "'" + value.replace("'", "'\\''") + "'"


def play_sh(launch):
    """play.sh for a launch description: the same environment, arguments and
    --check-* modes as launch.json, for a shell."""
    engine = _sh_value(BUILD_PATH + launch['engine'])
    words = lambda args: ' '.join(_sh_value(a) for a in args)
    saves = launch['saves_env']
    lines = [PLAY_SH_HEAD,
             f'export {saves}="${{{saves}:-${{XDG_DATA_HOME:-$HOME/.local/share}}/ffxi-new-engine/saves}}"\n',
             f'mkdir -p -- "${saves}"\n\n']
    for name, value in launch['env'].items():
        if not SAFE_NAME.match(name) or name == saves:
            raise StepFailed(f'launch.json: unsupported variable name {name!r}')
        lines.append(f'export {name}={_sh_value(value)}\n')
    lines.append('\ncase "${1:-}" in\n')
    lines.append(f"  '') exec {engine} {words(launch['args'])} ;;\n")
    for check, args in launch['checks'].items():
        if not re.match(r'^[a-z-]+$', check):
            raise StepFailed(f'launch.json: unsupported check name {check!r}')
        lines.append(f'  --check-{check}) [[ $# == 1 ]]; exec {engine} {words(args)} ;;\n')
    lines.append("""  --help|-h) sed -n '2,10p' "$0" | sed 's/^# \\{0,1\\}//' ;;\n""")
    lines.append('  *) echo "unknown option $1; see --help" >&2; exit 2 ;;\nesac\n')
    return ''.join(lines)


def left_out_paths(ctx):
    """The build paths of the soft steps recorded as left out (their
    feature is off in this build)."""
    paths = set()
    if ctx is None:
        return paths
    for s in STEPS.values():
        if not s.soft:
            continue
        try:
            done = json.loads((ctx.state / f'{slug(s.name)}.json').read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if 'left_out' in done:
            paths.update(s.outputs)
    return paths


def without_left_out(launch, paths):
    """`launch` without the variables that name a left-out file: the engine
    reads an unset variable as the feature being off. A path list keeps its
    other files."""
    named = {BUILD_PATH + p for p in paths}
    env = {}
    for name, value in launch['env'].items():
        if isinstance(value, list):
            value = [v for v in value if v not in named]
            if not value:
                continue
        elif value in named:
            continue
        env[name] = value
    # The game says at the start of play what it runs without.
    lacks = sorted({feature_words(p) for p in paths})
    if lacks:
        env[MISSING] = '; '.join(lacks)
    return {**launch, 'env': env}


MISSING = 'FFXI_MISSING_FEATURES'


def feature_words(path):
    """What a player misses without the optional file `path`
    (scripts/game-recipe/features.tsv), or the path itself."""
    for line in recipe_lines('features.tsv'):
        file, words = line.split('\t')
        if file == path:
            return words
    return path


def write_launcher(ctx, stage):
    launch = without_left_out(launch_description(), left_out_paths(ctx))
    (stage / 'launch.json').write_text(json.dumps(launch, indent=1) + '\n', **TEXT)
    (stage / 'play.sh').write_text(play_sh(launch), **TEXT)
    (stage / 'play.sh').chmod(0o755)


# The sets of areas a build can hold. `full` is the whole catalog. `starter`
# (EXPERIMENTAL) is the areas scripts/game-recipe/starter.areas names: the
# world group writes the others to world.pending and bakes none of their
# rows or bundles. Every other step is the same in both sets, with the same
# key, so a later --set full over a starter build keeps them.
SETS = ('full', 'starter')
SET = None   # the set load_recipe last loaded


def load_recipe(set_='full'):
    """Fill STEPS with the recipe of one set: the core steps here, then the
    groups whose recipes live in their own files (scripts/game-recipe/*.py),
    each defining steps with the helpers above and reading SET."""
    global SET
    if set_ not in SETS:
        raise SystemExit(f'unknown set {set_!r}; the sets are {", ".join(SETS)}')
    STEPS.clear()
    SET = set_
    step('rules', 'core',
         [l.split('\t')[0] for l in recipe_lines('rules.tsv')],
         copy_rules,
         inputs=['scripts/game-recipe/rules.tsv', 'crates/world-core/content/campaign',
                 'crates/world-core/src/nation_mission/finale'],
         tools=['pack_marker'])
    step('engine', 'core', [ENGINE], copy_engine, tools=['viewer'])
    step('launcher', 'core', ['play.sh', 'launch.json'], write_launcher,
         inputs=['scripts/game-recipe/launch.json', 'scripts/game-recipe/features.tsv'],
         params=f'launch-format-{LAUNCH_FORMAT}:play.sh-v2')
    for module in sorted(RECIPE.glob('*.py')):
        code = compile(module.read_text(encoding='utf-8'), str(module), 'exec')
        exec(code, {'step': step, 'STEPS': STEPS, 'Step': Step, 'StepFailed': StepFailed,
                    'recipe_lines': recipe_lines, 'ROOT': ROOT, 'RECIPE': RECIPE,
                    'shutil': shutil, 'Path': Path, 'os': os, 'json': json, 'sha256': sha256,
                    'sys': sys, 'TEXT': TEXT, 'WINDOWS': WINDOWS, 'ENGINE': ENGINE, 'SET': SET,
                    'compat_row': lambda *a: compat_row(*a),   # defined below
                    'step_key': lambda *a: step_key(*a),
                    'threading': threading, 'say': say,
                    'progress': lambda *a, **k: progress(*a, **k),   # reads PROGRESS when called
                    '__name__': f'game_recipe.{module.stem}'})
    # The launch description leaves out what the soft steps left out: it is
    # written after them and again when that set changes.
    STEPS['launcher'].after = [n for n, s in STEPS.items() if s.soft]
    STEPS['launcher'].watch = lambda ctx: sorted(left_out_paths(ctx))
    return STEPS


# --------------------------------------------------------------------------
# Building the tools

def needed_tools(steps):
    tools = set()
    for s in steps:
        tools.update(s.tools)
    return sorted(tools)


TOOL_CRATE = {}   # example name -> crate, filled from cargo metadata


def cargo_examples():
    meta = json.loads(subprocess.run(
        ['cargo', 'metadata', '--no-deps', '--format-version', '1', '--locked'],
        cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    for package in meta['packages']:
        for target in package['targets']:
            if 'example' in target['kind']:
                TOOL_CRATE[target['name']] = package['name']


def build_tools(ctx, tools):
    if ctx.prebuilt:
        missing = [t for t in tools if not ctx.tool(t).is_file()]
        if missing:
            raise SystemExit(f'the prebuilt tools in {ctx.prebuilt} lack: {", ".join(missing)}')
        return
    cargo_examples()
    crates, targets = set(), []
    for tool in tools:
        if tool == 'viewer':
            crates.add('viewer')
            targets += ['--bin', 'viewer']
            continue
        crate = TOOL_CRATE.get(tool)
        if not crate:
            raise SystemExit(f'no cargo example named {tool}')
        crates.add(crate)
        targets += ['--example', tool]
    cmd = ['cargo', 'build', '--release', '--locked']
    for crate in sorted(crates):
        cmd += ['-p', crate]
    cmd += targets
    print(f'building {len(tools)} tools (cargo build --release)...', flush=True)
    subprocess.run(cmd, cwd=ROOT, check=True)


def tool_digest(ctx, step_):
    h = hashlib.sha256()
    for tool in step_.tools:
        h.update(tool.encode() + b'\0' + sha256(ctx.tool(tool)).encode())
    return h.hexdigest()


def inputs_digest(step_):
    h = hashlib.sha256()
    for rel in step_.inputs:
        path = ROOT / rel
        files = sorted(p for p in path.rglob('*') if p.is_file()) if path.is_dir() else [path]
        for p in files:
            h.update(p.relative_to(ROOT).as_posix().encode() + b'\0' + p.read_bytes() + b'\0')
    return h.hexdigest()


# --------------------------------------------------------------------------
# Running

def step_key(ctx, s):
    deps = {d: json.loads((ctx.state / f'{slug(d)}.json').read_text(encoding='utf-8'))['key'] for d in s.deps}
    key = {'format': FORMAT, 'outputs': s.outputs, 'deps': deps,
           'tools': tool_digest(ctx, s), 'inputs': inputs_digest(s)}
    if s.params is not None:
        key['params'] = s.params
    if s.watch is not None:
        key['watch'] = s.watch(ctx)
    return hashlib.sha256(json.dumps(key, sort_keys=True).encode()).hexdigest()


def up_to_date(ctx, s, key):
    record = ctx.state / f'{slug(s.name)}.json'
    if not record.exists():
        return False
    try:
        done = json.loads(record.read_text(encoding='utf-8'))
    except ValueError:
        return False  # cut short by a kill or a full disk: the step runs again
    if done.get('key') != key or 'files' not in done:
        return False
    # Made from another install (patched since, or another one): bake again.
    # A record from before the builder kept the install has none and is
    # taken as made from this one (run_step then adds it).
    if ctx.install and done.get('install', ctx.install) != ctx.install:
        return False
    return all((ctx.out / p).exists() and (ctx.out / p).stat().st_size == f['bytes']
               for p, f in done['files'].items()) and all(
        (ctx.state / 'intermediate' / p).is_file() for p in s.intermediates)


def run_step(ctx, s):
    key = step_key(ctx, s)
    if up_to_date(ctx, s, key):
        record = ctx.state / f'{slug(s.name)}.json'
        done = json.loads(record.read_text(encoding='utf-8'))
        if ctx.install and 'install' not in done:   # adopt an earlier build's record
            partial = record.with_name(record.name + '.new')
            partial.write_text(json.dumps({**done, 'install': ctx.install}, indent=1,
                                          sort_keys=True) + '\n', **TEXT)
            os.replace(partial, record)
        return 'up to date'
    stage = ctx.out / '.build' / 'staging' / slug(s.name)
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    for rel in {str(Path(p).parent) for p in s.outputs}:
        (stage / rel).mkdir(parents=True, exist_ok=True)
    (ctx.logs / f'{slug(s.name)}.log').write_text('', **TEXT)
    started = time.monotonic()
    try:
        s.run(ctx, stage)
    except StepFailed as e:
        # Only a tool's own refusal leaves a soft step out. A stopped tool,
        # or an error of this script (a full disk), fails the step so that
        # the next run tries it again.
        if not s.soft or isinstance(e, StepInterrupted):
            raise
        return leave_out(ctx, s, key, stage, e, started)
    finally:
        collect_compat(ctx, s)
    written = []
    for rel in s.outputs:
        if not rel.endswith('/'):
            if rel in s.optional and not (stage / rel).exists():
                continue   # left out; the step's compat rows say why
            written.append(rel)
            continue
        found = sorted(p.relative_to(stage).as_posix() for p in (stage / rel).rglob('*')
                       if p.is_file() or p.is_symlink())
        if not found:
            raise StepFailed(f'{s.name} wrote nothing in {rel}')
        written += [f for f in found if f not in written]
    files = {}
    for rel in written:
        src = stage / rel
        if not src.is_file() or src.is_symlink():
            raise StepFailed(f'{s.name} did not write {rel}')
        files[rel] = {'bytes': src.stat().st_size, 'sha256': sha256(src)}
    record = ctx.state / f'{slug(s.name)}.json'
    if record.exists():   # files an earlier run of this step wrote and this one did not
        for rel in json.loads(record.read_text(encoding='utf-8'))['files']:
            if rel not in files:
                (ctx.out / rel).unlink(missing_ok=True)
    for rel in written:
        dest = ctx.out / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        os.replace(stage / rel, dest)
    shutil.rmtree(stage)
    record = ctx.state / f'{slug(s.name)}.json'
    partial = record.with_name(record.name + '.new')
    done = {'key': key, 'seconds': round(time.monotonic() - started, 1), 'files': files}
    if ctx.install:
        done['install'] = ctx.install
    partial.write_text(json.dumps(done, indent=1, sort_keys=True) + '\n', **TEXT)
    os.replace(partial, record)
    return f'{time.monotonic() - started:.0f} s'


def leave_out(ctx, s, key, stage, error, started):
    """A soft step that failed. Where an earlier run of it wrote its files
    from this same install, they stay (a `degraded` compat row): the install
    holds the feature, so the fault is the newer tool's, and the engine reads
    the earlier formats. Else the feature is left out of the build (an `off`
    compat row), files made from another install are removed, and the step is
    recorded as done under its key with no files."""
    reason = (str(error).strip().splitlines() or ['failed'])[0]
    # The report may be posted: no folder of this computer in it.
    reason = reason.split('; see ')[0]
    for folder, word in ((ctx.data, 'the install'), (ctx.out, 'the build'), (ROOT, 'the source'),
                         (Path.home(), '~')):
        if folder:
            reason = reason.replace(str(folder), word)
    reason = reason[:200]
    shutil.rmtree(stage, ignore_errors=True)
    record = ctx.state / f'{slug(s.name)}.json'
    done = {}
    if record.exists():
        try:
            done = json.loads(record.read_text(encoding='utf-8'))
        except ValueError:
            pass
    earlier = done.get('files', {})
    kept = bool(earlier) and bool(ctx.install) and done.get('install') == ctx.install and all(
        (ctx.out / p).is_file() and (ctx.out / p).stat().st_size == f['bytes']
        for p, f in earlier.items())
    what = ', '.join(sorted({feature_words(p) for p in s.outputs})) or s.soft
    if kept:
        compat_row(ctx, s, 'feature', what, 'degraded',
                   f'{s.name}: kept from the earlier build: {reason}')
        done = {'key': key, 'seconds': round(time.monotonic() - started, 1), 'files': earlier,
                'kept': reason}
    else:
        compat_row(ctx, s, 'feature', what, 'off', f'{s.name}: left out: {reason}')
        for rel in earlier:
            (ctx.out / rel).unlink(missing_ok=True)
        done = {'key': key, 'seconds': round(time.monotonic() - started, 1), 'files': {},
                'left_out': reason}
    if ctx.install:
        done['install'] = ctx.install
    partial = record.with_name(record.name + '.new')
    partial.write_text(json.dumps(done, indent=1, sort_keys=True) + '\n', **TEXT)
    os.replace(partial, record)
    return f'kept from the earlier build: {reason}' if kept else f'left out: {reason}'


# --------------------------------------------------------------------------
# The compatibility report: DIR/.build/compat.tsv

COMPAT_HEADER = 'feature\tkey\tstatus\tdetail\n'
COMPAT_STATUSES = ('ok', 'resolved', 'degraded', 'off')
RESOLVED_HEADER = 'area\tid\tfound\n'


def compat_row(ctx, s, feature, key, status, detail):
    """A compat row of the builder's own (e.g. a registry entry it left out),
    written to the step's log as the tools write theirs (collect_compat
    gathers and prints them when the step ends)."""
    if status not in COMPAT_STATUSES:
        raise ValueError(status)
    clean = lambda v: re.sub(r'[\t\r\n]', ' ', str(v))
    line = '\t'.join(['compat', clean(feature), clean(key), status, clean(detail)])
    with open(ctx.logs / f'{slug(s.name)}.log', 'a', encoding='utf-8') as f:
        f.write(line + '\n')


def _compat_lines(text):
    """The `compat\\t...` rows of a tool's output, without the prefix."""
    rows = []
    for line in text.splitlines():
        fields = line.split('\t')
        if fields[0] == 'compat' and len(fields) == 5 and fields[3] in COMPAT_STATUSES:
            rows.append('\t'.join(fields[1:]))
    return rows


def collect_compat(ctx, s):
    """The step's compat rows (from its log) into DIR/.build/compat/<step>.tsv;
    each soft failure is also printed, so none is silent."""
    log = ctx.logs / f'{slug(s.name)}.log'
    rows = _compat_lines(log.read_text(encoding='utf-8', errors='replace')) if log.exists() else []
    path = ctx.state / 'compat' / f'{slug(s.name)}.tsv'
    if not rows:
        path.unlink(missing_ok=True)
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(''.join(r + '\n' for r in rows), **TEXT)
    for r in rows:
        feature, key, status, detail = r.split('\t')
        if status in ('degraded', 'off'):
            print(f'  {status:6} {s.name}: {feature} {key}: {detail[:160]}', flush=True)


def write_compat(ctx):
    """DIR/.build/compat.tsv from the install's rows and every step's (steps
    up to date keep the rows of the run that made them). Returns
    {status: count}."""
    folder = ctx.state / 'compat'
    names = ['install'] + [slug(n) for n in STEPS]
    rows = []
    for name in names:
        path = folder / f'{name}.tsv'
        if path.is_file():
            rows += [l for l in path.read_text(encoding='utf-8').splitlines() if l]
    ctx.state.mkdir(parents=True, exist_ok=True)
    (ctx.state / 'compat.tsv').write_text(COMPAT_HEADER + ''.join(r + '\n' for r in rows), **TEXT)
    # The actors this install numbers differently, found again by name
    # (world_plan's `actor-id` rows): area file, engine id, what was found.
    resolved = []
    for r in rows:
        feature, key, status, detail = r.split('\t')
        if feature == 'actor-id' and status == 'resolved' and ' ' in key:
            area, actor = key.split(' ', 1)
            resolved.append(f'{area}\t{actor}\t{detail}\n')
    (ctx.state / 'resolved-ids.tsv').write_text(
        RESOLVED_HEADER + ''.join(resolved), **TEXT)
    counts = {s: 0 for s in COMPAT_STATUSES}
    for r in rows:
        counts[r.split('\t')[2]] += 1
    return counts


def select(names, include_dependents=False):
    if not names:
        return dict(STEPS)
    chosen = set()
    for n in names:
        if n not in STEPS and not any(s.group == n for s in STEPS.values()):
            raise SystemExit(f'unknown step or group {n}; see --list')
        chosen.update(s.name for s in STEPS.values() if s.name == n or s.group == n)
    return {n: STEPS[n] for n in STEPS if n in chosen}


def run_all(ctx, steps, jobs, force):
    for name in force:
        (ctx.state / f'{slug(name)}.json').unlink(missing_ok=True)
    pending = dict(steps)
    done, failed = set(), {}
    running = {}
    # A dep outside the selection must have been built by an earlier run.
    for s in list(pending.values()):
        missing = [d for d in s.deps if d not in steps and not (ctx.state / f'{slug(d)}.json').exists()]
        if missing:
            failed[s.name] = f'needs {", ".join(missing)} (not built in {ctx.out}; build it first)'
            print(f'  FAILED {s.name}: {failed[s.name]}', flush=True)
            progress('failed', step=s.name, error=failed[s.name])
            del pending[s.name]
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        while pending or running:
            ready = [s for s in pending.values()
                     if all(d in done or d not in steps for d in s.deps + s.after)
                     and not any(d in failed for d in s.deps + s.after)]
            blocked = [s for s in pending.values() if any(d in failed for d in s.deps + s.after)]
            for s in blocked:
                failed[s.name] = 'skipped: a step it needs failed'
                progress('failed', step=s.name, error=failed[s.name])
                del pending[s.name]
            for s in ready[:max(0, jobs - len(running))]:
                del pending[s.name]
                running[pool.submit(run_step, ctx, s)] = s
                print(f'  start  {s.name}', flush=True)
                progress('start', step=s.name)
            if not running:
                if pending:
                    raise SystemExit('dependency cycle among: ' + ', '.join(pending))
                break
            finished, _ = concurrent.futures.wait(running, return_when=concurrent.futures.FIRST_COMPLETED)
            for f in finished:
                s = running.pop(f)
                try:
                    result = f.result()
                    print(f'  done   {s.name} ({result})', flush=True)
                    progress('done', step=s.name, result=result)
                    done.add(s.name)
                except Exception as e:
                    failed[s.name] = str(e)
                    print(f'  FAILED {s.name}: {e}', flush=True)
                    progress('failed', step=s.name, error=str(e))
    return failed


# --------------------------------------------------------------------------
# Checks on the finished package

CHECKS = ('catalog', 'content', 'event-inputs')


def run_checks(ctx, reference, reference_checks=None, checks=CHECKS):
    """The package checks, through the package's launcher. True when they
    pass, None when they cannot run here (Windows: play.sh needs bash)."""
    play = ctx.out / 'play.sh'
    if WINDOWS:
        print('  checks not run: they start the game through play.sh, which needs bash '
              '(Linux); run them there or with the launcher once it can', flush=True)
        if reference:
            compare_files(ctx, reference)
        return None
    results = ctx.state / 'checks'
    results.mkdir(parents=True, exist_ok=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith('FFXI_')}
    env['FFXI_SAVE_DIR'] = str(ctx.state / 'check-saves')
    (ctx.state / 'check-saves').mkdir(exist_ok=True)
    if reference and not reference_checks:
        reference_checks = Path(reference) / '.build' / 'checks'
    ok = True
    for check in checks:
        out = results / f'{check}.out'
        print(f'  check  {check}', flush=True)
        progress('check', check=check)
        with open(out, 'w') as f:
            rc = subprocess.run([play, f'--check-{check}'], env=env, stdout=f,
                                stderr=subprocess.STDOUT).returncode
        text = out.read_text(encoding='utf-8')
        counts = verdict_counts(text)
        print(f'         exit {rc}: {counts["PASS"]} pass, {counts["GAP"]} gap, '
              f'{counts["PENDING"]} pending, {counts["FAIL"]} fail', flush=True)
        progress('checked', check=check, exit=rc, passed=counts['PASS'], gaps=counts['GAP'],
                 pending=counts['PENDING'], failures=counts['FAIL'], report=str(out))
        ok &= rc == 0 and counts['FAIL'] == 0
        if reference_checks:
            ok &= compare_check(Path(reference_checks) / f'{check}.out', text)
    if reference:
        compare_files(ctx, reference)
    return ok


# A check's verdict lines. PENDING: a part of the world this build has not
# built yet (a starter build's pending areas); reported, not a failure.
VERDICTS = ('PASS', 'GAP', 'PENDING', 'FAIL')


def _verdict(line):
    """The verdict a line starts with, or None."""
    return next((w for w in VERDICTS if line.startswith(w)), None)


def verdict_counts(text):
    """{verdict: number of lines} of a check's output."""
    lines = text.splitlines()
    return {w: sum(1 for l in lines if _verdict(l) == w) for w in VERDICTS}


def _verdicts(text):
    return [l for l in text.splitlines() if _verdict(l)]


def _subject(line):
    """A verdict line without its verdict, its numbers blanked."""
    return _shape(line[len(_verdict(line)):])


def _shape(line):
    """A verdict line with its numbers blanked, to pair lines whose counts changed."""
    return re.sub(r'\d+(\.\d+)?', '#', line)


_PENDING_AREA = re.compile(r'^PENDING area ordinal=(\d+) name=("[^"]*") scene=([0-9a-f]{16}): ')


def _pending_areas(lines):
    """What names an area a check reports not built yet (its `PENDING area`
    line): `area="Name"`, its scene, or one of its actors (an owned entity id,
    0x01ZZZnnn, names its zone ZZZ)."""
    keys = set()
    for m in map(_PENDING_AREA.match, lines):
        if m:
            ordinal, name, scene = m.groups()
            keys |= {f'area={name}', scene, f'actor=0x01{int(ordinal):03x}'}
    return keys


def _names_pending(line, keys):
    """Whether a verdict line names a pending area."""
    return any(k in line for k in keys)


def compare_check(ref, text):
    """The verdict lines against the reference's. Fails when a reference PASS
    line has no PASS or PENDING line of the same shape here (its numbers may
    differ), or when this run has a FAIL line; lines whose numbers changed
    are listed. A PENDING line (a part not built yet) is no failure."""
    if not ref.exists():
        print(f'         (no {ref.name} in the reference)')
        return True
    ours, theirs = _verdicts(text), _verdicts(ref.read_text(encoding='utf-8'))
    our_set = set(ours)
    # A reference PASS whose subject is pending here is not lost (same shape
    # after the verdict word).
    our_pass = {_subject(l) for l in ours if _verdict(l) in ('PASS', 'PENDING')}
    # The engine prints one `PENDING area ordinal=N name="Name" scene=<hex>:`
    # line per area not built yet; a reference PASS line about such an area
    # is pending here too, not lost.
    areas = _pending_areas(ours)
    lost = [l for l in theirs if _verdict(l) == 'PASS' and _subject(l) not in our_pass]
    of_pending = [l for l in lost if _names_pending(l, areas)]
    lost = [l for l in lost if l not in of_pending]
    changed = [l for l in theirs if l not in our_set and l not in lost]
    new = [l for l in ours if l not in set(theirs)]
    pending = sum(1 for l in ours if _verdict(l) == 'PENDING')
    print(f'         vs reference: {len(theirs)} lines there, {len(ours)} here; '
          f'{len(lost)} PASS lost, {len(changed)} changed, {len(new)} new or changed here'
          + (f'; {pending} pending (not built yet)' if pending else '')
          + (f'; {len(of_pending)} reference PASS lines about pending areas' if of_pending else ''))
    for line in lost[:40]:
        print(f'         lost: {line[:200]}')
    if len(lost) > 40:
        print(f'         ... and {len(lost) - 40} more')
    return not lost and not any(l.startswith('FAIL') for l in ours)


def _our_files(ctx):
    """{path: (bytes, sha256)} of the package, from the step records."""
    files = {}
    for record in ctx.state.glob('*.json'):
        if record.name == 'build.json':
            continue
        for rel, f in json.loads(record.read_text(encoding='utf-8')).get('files', {}).items():
            files[rel] = (f['bytes'], f['sha256'])
    return files


def _reference_files(ref):
    manifest = ref / 'manifest.json'
    if manifest.is_file():
        return {f['path']: (f['bytes'], f['sha256']) for f in json.loads(manifest.read_text(encoding='utf-8'))['files']}
    return {p.relative_to(ref).as_posix(): (p.stat().st_size, sha256(p)) for p in ref.rglob('*')
            if p.is_file() and '.build' not in p.relative_to(ref).parts}


def compare_files(ctx, reference):
    """Every file here and in the reference (its manifest.json when it has
    one): identical, differs, new (only here) or missing (only there), in
    DIR/.build/compare.tsv."""
    ours, theirs = _our_files(ctx), _reference_files(Path(reference))
    rows, counts = [], {'identical': 0, 'differs': 0, 'new': 0, 'missing': 0}
    for rel in sorted(set(ours) | set(theirs)):
        a, b = ours.get(rel), theirs.get(rel)
        kind = 'new' if not b else 'missing' if not a else 'identical' if a[1] == b[1] else 'differs'
        counts[kind] += 1
        rows.append('\t'.join([rel, kind, str(a[0]) if a else '-', str(b[0]) if b else '-',
                               a[1] if a else '-', b[1] if b else '-']))
    (ctx.state / 'compare.tsv').write_text('path\tstatus\tbytes\treference_bytes\tsha256\treference_sha256\n'
                                           + ''.join(r + '\n' for r in rows), **TEXT)
    summary = ', '.join(f'{n} {k}' for k, n in counts.items())
    print(f'  files  {len(ours)} here, {len(theirs)} in the reference: {summary} (.build/compare.tsv)')
    return counts


# --------------------------------------------------------------------------
# Preflight

def preflight(ctx, steps):
    problems = []
    if not ctx.data or not ctx.data.is_dir():
        problems.append('--data must name the FINAL FANTASY XI folder (it holds ROM/, ROM2/, ...)')
    for inside, what in ((ROOT, 'the source tree'), (ctx.data, 'the install')):
        if inside and (ctx.out == inside or inside in ctx.out.parents):
            problems.append(f'--out must be outside {what} (the bake tools refuse to write there)')
    for exe in ('ffmpeg',) if ctx.prebuilt else ('cargo', 'ffmpeg'):
        if not shutil.which(exe):
            problems.append(f'{exe} is required and was not found on PATH')
    if ' ' in str(ctx.out):
        # Known now, not after the bake: the last step refuses such a path.
        problems.append(f'--out must not contain a space ({ctx.out}): scene certification, '
                        'the last phase, cannot use such a path yet')
    if ctx.out.exists() and any(ctx.out.iterdir()) and not (ctx.out / '.build').is_dir():
        problems.append(f'{ctx.out} is not empty and is not an earlier build; choose a new folder')
    if problems:
        raise SystemExit('cannot build:\n  ' + '\n  '.join(problems))
    there = next(p for p in (ctx.out, *ctx.out.parents) if p.exists())
    free = shutil.disk_usage(there).free / 1e9
    need = DISK_GB[SET]
    if free < need and not (ctx.state / f'{slug("engine")}.json').exists():
        print(f'warning: only {free:.0f} GB free for {ctx.out}; a {SET} build needs about {need} GB',
              flush=True)


# About how much a build of each set writes (measured: the zone bundles are
# 35 of a full build's 45 GB; the starter set's are about 4).
DISK_GB = {'full': 45, 'starter': 15}


INSTALL_TABLES = ['FTABLE.DAT', 'VTABLE.DAT'] + [
    f'ROM{n}/{t}{n}.DAT' for n in range(2, 10) for t in ('FTABLE', 'VTABLE')]


def install_digest(ctx, install_rows):
    """What the steps' records keep of the install: its file tables' bytes
    and its profile (slot counts, area-name rows). A patched install changes
    it, and every step bakes again. check_install prints the same digest
    (formats::client_profile::install_digest, which the launcher also uses
    to notice a client update); check_install below insists they agree."""
    h = hashlib.sha256()
    for rel in INSTALL_TABLES:
        path = ctx.data / rel
        h.update(rel.encode() + b'\0' + (sha256(path) if path.is_file() else '-').encode() + b'\0')
    for row in install_rows:
        h.update(row.encode() + b'\n')
    return h.hexdigest()


def check_install(ctx):
    """The install's profile and its report (check_install): stops the build
    only when the install is older than the minimum client; everything else
    goes to compat.tsv. Sets ctx.install."""
    print('checking the install...', flush=True)
    run = ctx.capture([ctx.tool('check_install'), ctx.data])
    for line in (run.stdout + run.stderr).splitlines():
        if not line.startswith(('compat\t', 'install-digest\t')):
            print(f'  {line}', flush=True)
    if run.returncode != 0:
        raise SystemExit('this install cannot be built from (see the line above). Nothing was built.')
    rows = _compat_lines(run.stdout)
    (ctx.state / 'compat').mkdir(parents=True, exist_ok=True)
    (ctx.state / 'compat' / 'install.tsv').write_text(''.join(r + '\n' for r in rows), **TEXT)
    install = [r for r in rows if r.startswith('install\t')]
    if any(r.split('\t')[2] == 'resolved' for r in install):
        print('  a later client than the minimum: its appended slots and area rows are accepted',
              flush=True)
    zones = [r.split('\t') for r in rows if r.startswith('zone\t')]
    changed = [z for z in zones if z[2] != 'ok']
    if changed:
        print(f'  warning: {len(changed)} of {len(zones)} zone files differ from the ones the engine '
              'was made against; their areas bake only if their own checks pass '
              '(.build/compat.tsv lists them)', flush=True)
    ctx.install = install_digest(ctx, install)
    tool = [l.split('\t')[1].strip() for l in run.stdout.splitlines() if l.startswith('install-digest\t')]
    if tool and tool[0] != ctx.install:
        raise SystemExit(f'check_install reports install digest {tool[0]}, the builder computed '
                         f'{ctx.install}: the two definitions disagree (a bug; nothing was built)')


# --------------------------------------------------------------------------
# Phases: the playable game, then the deferred groups (scene certification)

# Groups that run after the game is playable. Nothing else depends on them.
DEFERRED = ('certify',)


def certification_pending(ctx):
    """The deferred steps that are not done: no record, or one made from
    other inputs than the package has now."""
    pending = []
    for s in STEPS.values():
        if s.group not in DEFERRED:
            continue
        try:
            done = up_to_date(ctx, s, step_key(ctx, s))
        except (OSError, ValueError, KeyError):   # a dep without a record
            done = False
        if not done:
            pending.append(s.name)
    return pending


def mark_certification(ctx):
    """Writes the stand-ins of the deferred steps not done and records in
    build.json whether the build is certified. Returns the pending steps."""
    pending = certification_pending(ctx)
    for name in pending:
        if STEPS[name].pending:
            STEPS[name].pending(ctx)
    record = ctx.state / 'build.json'
    if record.is_file():
        build = json.loads(record.read_text(encoding='utf-8'))
        build.update(playable=True, certified=not pending, pending=pending)
        partial = record.with_name(record.name + '.new')
        partial.write_text(json.dumps(build, indent=1) + '\n', **TEXT)
        os.replace(partial, record)
    return pending


def _rows(path, header):
    """The rows of a package catalog file (0 when it is missing)."""
    if not path.is_file():
        return 0
    lines = path.read_text(encoding='utf-8').splitlines()
    return sum(1 for l in lines[1:] if l and not l.startswith('#')) if lines[:1] == [header] else 0


def source_info():
    """The game version and source the builder runs from: a release
    archive's RELEASE.json (written by stage-release.py),
    else the workspace Cargo.toml and git (commit None and not clean when
    there is no git checkout)."""
    release = ROOT / 'RELEASE.json'
    if release.is_file():
        r = json.loads(release.read_text(encoding='utf-8'))
        return r.get('version'), r.get('commit'), r.get('clean') is True
    cargo = ROOT / 'Cargo.toml'
    m = re.search(r'^version = "([^"]+)"', cargo.read_text(encoding='utf-8'), re.M) if cargo.is_file() else None

    def git(*words):
        try:
            r = subprocess.run(['git', *words], cwd=ROOT, capture_output=True, text=True)
        except OSError:
            return None
        return r.stdout if r.returncode == 0 else None

    commit, status = git('rev-parse', 'HEAD'), git('status', '--porcelain')
    return (m.group(1) if m else None), (commit.strip() if commit else None), status == ''


def write_build_record(ctx, steps):
    version, commit, clean = source_info()
    (ctx.state / 'build.json').write_text(json.dumps({
        'format': FORMAT,
        'version': version,
        'source_commit': commit,
        'source_clean': clean,
        'steps': sorted(steps),
        'install': ctx.install,
        'set': SET,
        'areas': {'built': _rows(ctx.out / 'world.areas', 'FFXI_AREAS_V1'),
                  'pending': _rows(ctx.out / 'world.pending', 'FFXI_AREAS_PENDING_V1')},
    }, indent=1) + '\n', **TEXT)


def keeps_record(ctx):
    """Whether a run keeps the build's record while it bakes: a full run over
    a playable starter build (the starter game stays playable until the full
    one is)."""
    try:
        build = json.loads((ctx.state / 'build.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return False
    return SET == 'full' and build.get('set') == 'starter' and build.get('playable') is True


def report_compat(ctx):
    counts = write_compat(ctx)
    soft = counts['degraded'] + counts['off']
    print('compatibility: ' + ', '.join(f'{n} {k}' for k, n in counts.items())
          + ' (.build/compat.tsv)', flush=True)
    if soft:
        print(f'  {soft} feature(s) are degraded or left out on this install; '
              '.build/compat.tsv says which and why', flush=True)
    return soft


def stop(failed, what):
    progress('finished', ok=False, failed=sorted(failed))
    print(f'\n{len(failed)} step(s) did not finish:')
    for name, why in failed.items():
        print(f'  {name}: {why}')
    print(what)
    sys.exit(1)


# The step that writes the catalog. With --hold-catalog it waits, and so does
# every step that reads the catalog (they depend on it).
CATALOG_STEP = 'world:areas'


def held_steps(steps):
    """The steps of `steps` --hold-catalog leaves for a later run: the catalog
    step and every step that depends on it, directly or not."""
    held = {CATALOG_STEP} & set(steps)
    grew = True
    while grew:
        more = {n for n, s in steps.items() if n not in held and any(d in held for d in s.deps)}
        held |= more
        grew = bool(more)
    return held


# A full run over a playable starter build replaces the catalog and the files
# made from it one step at a time. Until the last of them is in place the
# folder is neither game, so what the starter game starts from is kept in
# DIR/.build/starter-kept/ and put back when the run does not finish.
KEPT = 'starter-kept'


def _kept_paths(ctx, s):
    """What step `s` has in the build now: (its record, files, intermediates)."""
    record = ctx.state / f'{slug(s.name)}.json'
    files = {o for o in s.outputs if not o.endswith('/') and (ctx.out / o).is_file()}
    try:
        files |= {f for f in json.loads(record.read_text(encoding='utf-8')).get('files', {})
                  if (ctx.out / f).is_file()}
    except (OSError, ValueError):
        pass
    inter = [i for i in s.intermediates if (ctx.state / 'intermediate' / i).is_file()]
    return record, sorted(files), inter


def keep_starter(ctx, steps):
    """Copies the starter game's catalog, the files made from it, their
    records and build.json aside. The list is written last: a copy cut short
    has none and is thrown away."""
    kept = ctx.state / KEPT
    shutil.rmtree(kept, ignore_errors=True)
    listed = {}
    for name in sorted(held_steps(steps)):
        record, files, inter = _kept_paths(ctx, steps[name])
        for rel in files:
            (kept / 'files' / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ctx.out / rel, kept / 'files' / rel)
        for rel in inter:
            (kept / 'intermediate' / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ctx.state / 'intermediate' / rel, kept / 'intermediate' / rel)
        if record.is_file():
            (kept / 'records').mkdir(parents=True, exist_ok=True)
            shutil.copy2(record, kept / 'records' / record.name)
        listed[name] = {'files': files, 'intermediates': inter, 'record': record.is_file()}
    kept.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ctx.state / 'build.json', kept / 'build.json')
    partial = kept / 'kept.json.new'
    partial.write_text(json.dumps(listed, indent=1, sort_keys=True) + '\n', **TEXT)
    os.replace(partial, kept / 'kept.json')


def restore_starter(ctx, steps):
    """Puts back what keep_starter copied, over whatever the unfinished run
    left: the starter game starts again and the next run bakes these steps
    again (their records are the starter's). Returns whether it did."""
    kept = ctx.state / KEPT
    try:
        listed = json.loads((kept / 'kept.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        shutil.rmtree(kept, ignore_errors=True)
        return False
    for name, was in listed.items():
        if name in steps:
            record, files, inter = _kept_paths(ctx, steps[name])
            for rel in files:
                (ctx.out / rel).unlink(missing_ok=True)
            for rel in inter:
                (ctx.state / 'intermediate' / rel).unlink(missing_ok=True)
            record.unlink(missing_ok=True)
        for rel in was['files']:
            (ctx.out / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(kept / 'files' / rel, ctx.out / rel)
        for rel in was['intermediates']:
            dest = ctx.state / 'intermediate' / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(kept / 'intermediate' / rel, dest)
        if was['record']:
            shutil.copy2(kept / 'records' / f'{slug(name)}.json', ctx.state / f'{slug(name)}.json')
    shutil.copy2(kept / 'build.json', ctx.state / 'build.json')
    shutil.rmtree(kept, ignore_errors=True)
    print('the full set is not in place: the starter game\'s area list and the files made '
          'from it were put back, so the start towns stay playable', flush=True)
    return True


def build_held(ctx, steps, args):
    """--hold-catalog: every step but the held ones; build.json, the catalog
    and the files made from it are left as they are."""
    held = held_steps(steps)
    bake = {n: s for n, s in steps.items() if n not in held and s.group not in DEFERRED}
    jobs, force = max(1, args.jobs), [n for n in args.force.split(',') if n]
    print(f'baking {len(bake)} steps into {ctx.out} ({jobs} at a time); the catalog and '
          f'{len(held) - 1} steps that read it wait (--hold-catalog)...', flush=True)
    progress('plan', steps=list(bake), out=str(ctx.out), held=sorted(held))
    failed = run_all(ctx, bake, jobs, force)
    report_compat(ctx)
    if failed:
        stop(failed, 'Fix the cause and run the same command again; finished steps are kept.')
    print('done (catalog held): run the same command without --hold-catalog to put the '
          'catalog in place, check the game and mark it playable', flush=True)
    progress('finished', ok=True, partial=True, held=sorted(held))


KEPT_AREAS = 'kept-areas'


def keep_areas(ctx):
    """Before a run rewrites the build, the new engine keeps its catalog's
    areas in `kept-areas/` beside it (`viewer --keep-areas`), once per area
    identity: an area this run changes is then still there for the engine
    to move saves from (`save_rebase::rebase_kept`). A failure is reported
    and the run goes on (the saves of a build nobody has played need none)."""
    catalog = ctx.out / 'world.areas'
    if not catalog.exists():
        return
    try:
        r = subprocess.run([str(ctx.tool('viewer')), '--keep-areas', str(catalog),
                            str(ctx.out / KEPT_AREAS)], capture_output=True, text=True,
                           encoding='utf-8', errors='replace', timeout=600)
    except (OSError, subprocess.SubprocessError) as e:
        print(f'warning: the areas of the build in place were not kept ({e}); saves that '
              f'hold an area this run changes may need moving by hand', flush=True)
        return
    lines = [l for l in r.stdout.splitlines() if l.strip()]
    if r.returncode != 0:
        print('warning: the areas of the build in place were not kept: '
              + (lines[-1] if lines else f'exit {r.returncode}'), flush=True)
    elif lines and lines[-1] != 'kept 0 area(s)':
        print(f'  {lines[-1]} of the build in place, so saves can move to this run\'s areas',
              flush=True)


def build(ctx, steps, args):
    """The two phases over `steps` (after the preflight, the tools and the
    install check). Exits non-zero on a failure."""
    if not args.certify:
        keep_areas(ctx)
    if getattr(args, 'hold_catalog', False):
        return build_held(ctx, steps, args)
    only, certify, defer = bool(args.only), args.certify, args.defer_certify
    game = {n: s for n, s in steps.items() if s.group not in DEFERRED}
    later = {n: s for n, s in steps.items() if s.group in DEFERRED}
    jobs, force = max(1, args.jobs), [n for n in args.force.split(',') if n]
    print(f'baking {len(steps)} steps into {ctx.out} ({jobs} at a time)...', flush=True)
    progress('plan', steps=list(game if defer else steps), out=str(ctx.out))
    if not certify:
        # A full run that stops part-way must not leave the earlier run's
        # "finished" record behind (the launcher reads it), except a starter
        # build's, which stays playable while the full set is baked over it.
        over_starter = False
        if not only:
            # A run over a starter build that was stopped before it could put
            # the starter's files back left them aside: put them back first.
            restore_starter(ctx, steps)
            over_starter = keeps_record(ctx)
        if not only and not over_starter:
            (ctx.state / 'build.json').unlink(missing_ok=True)
        elif not only:
            print('the starter build stays playable until the full set is built', flush=True)
            keep_starter(ctx, steps)
        try:
            failed = run_all(ctx, game, jobs, force) if game else {}
        except BaseException:
            if over_starter:
                restore_starter(ctx, steps)
            raise
        soft = report_compat(ctx)
        if soft and ctx.strict and not failed:
            failed = {'compat': f'--strict: {soft} degraded or off row(s) in .build/compat.tsv'}
        if failed:
            if over_starter:
                restore_starter(ctx, steps)
            stop(failed, 'Fix the cause and run the same command again; finished steps are kept.')
        # An --only run keeps a finished build's record and writes none of
        # its own: a few steps are not a game.
        if not only:
            write_build_record(ctx, steps)
        pending = mark_certification(ctx)
        if only and not later:
            print('done (partial build: --only); run without --only to finish and check the game')
            progress('finished', ok=True, partial=True)
            return
        if not only:
            print('checking the playable game...', flush=True)
            ok = run_checks(ctx, args.reference, args.reference_checks)
            if ok is False and over_starter and restore_starter(ctx, steps):
                progress('finished', ok=False, checks=False)
                sys.exit('the full set was built but a check failed; see .build/checks/')
            shutil.rmtree(ctx.state / KEPT, ignore_errors=True)
            if ok is False:
                # Not a finished game: the launcher reads the record.
                (ctx.state / 'build.json').unlink(missing_ok=True)
                progress('finished', ok=False, checks=False)
                sys.exit('the game was built but a check failed; see .build/checks/')
            progress('playable', certified=not pending, pending=pending, checks=ok)
            where = f'{ctx.out}/play.sh' if not WINDOWS else f'{ctx.out} (its engine is {ENGINE})'
            if not pending:
                print(f'done. Play with: {where}')
                progress('finished', ok=True, checks=ok, certified=True)
                return
            print(f'playable: {where}. Cutscenes play now on the non-strict path; scene '
                  'certification is pending.', flush=True)
            if defer:
                print('Certify later: run this command again without --defer-certify, or with '
                      '--certify; a game started after it ends uses the certified scenes.')
                progress('finished', ok=True, checks=ok, certified=False)
                return
            print('certifying the scenes (the game can be played meanwhile)...', flush=True)
    else:
        if not (ctx.state / 'build.json').is_file():
            raise SystemExit(f'cannot certify: {ctx.out} is not a playable build (no .build/build.json); '
                             'build it first')
        built = json.loads((ctx.state / 'build.json').read_text(encoding='utf-8')).get('set', 'full')
        if built != SET:
            raise SystemExit(f'cannot certify: {ctx.out} is a {built} build; run --certify with --set {built}')
        pending = certification_pending(ctx)
    failed = run_all(ctx, later, jobs, force)
    report_compat(ctx)
    left = mark_certification(ctx)
    if failed:
        stop(failed, 'The game still plays (cutscenes on the non-strict path). Fix the cause and run '
                     'the same command again; scenes already certified are kept.')
    if only:
        print('done (partial build: --only); run without --only to finish and check the game')
        progress('finished', ok=True, partial=True)
        return
    ok = True
    if pending and not left:
        # The event-inputs check reads the certified list; it runs again on the new one.
        print('checking the certified scenes...', flush=True)
        ok = run_checks(ctx, None, checks=('event-inputs',))
        if ok is False:
            progress('finished', ok=False, checks=False, certified=True)
            sys.exit('the scenes were certified but the event-inputs check failed; see .build/checks/')
    progress('finished', ok=True, checks=ok, certified=not left)
    print('done: the game is certified; a game started now uses the certified scenes.')


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    p.add_argument('--data', help='the FINAL FANTASY XI folder of an install you own')
    p.add_argument('--out', required=True, help='the folder to build the game into')
    p.add_argument('--jobs', type=int, default=2)
    p.add_argument('--only', default='')
    p.add_argument('--force', default='')
    p.add_argument('--list', action='store_true')
    p.add_argument('--check-only', action='store_true')
    p.add_argument('--reference')
    p.add_argument('--reference-checks')
    p.add_argument('--progress-json', action='store_true')
    p.add_argument('--strict', action='store_true')
    p.add_argument('--set', default='full', choices=SETS,
                   help='the areas to build (default full). starter (experimental): the start '
                   'towns and their first areas only (see the top of this script)')
    phase = p.add_mutually_exclusive_group()
    phase.add_argument('--defer-certify', action='store_true')
    phase.add_argument('--certify', action='store_true')
    p.add_argument('--hold-catalog', action='store_true')
    p.add_argument('--tools', help='a folder of prebuilt tools to use instead of building them '
                   '(a release archive has one, tools/, which is used by default)')
    args = p.parse_args()
    global PROGRESS
    PROGRESS = args.progress_json
    load_recipe(args.set)

    if args.list:
        for s in STEPS.values():
            later = '  (after the game is playable)' if s.group in DEFERRED else ''
            print(f'{s.group:10} {s.name:32} {len(s.outputs):5} files  '
                  f'needs: {", ".join(s.deps) or "-"}{later}')
        return
    if args.hold_catalog and (args.certify or args.only or args.check_only):
        raise SystemExit('--hold-catalog bakes the game but its catalog; it takes no --certify, '
                         '--only or --check-only')
    ctx = Context(args)
    if args.check_only:
        if not (ctx.out / 'play.sh').is_file() and not WINDOWS:
            raise SystemExit(f'cannot check: {ctx.out} is not a finished build (no play.sh)')
        ok = run_checks(ctx, args.reference, args.reference_checks)
        progress('finished', ok=bool(ok), checks=ok)
        sys.exit(2 if ok is None else 0 if ok else 1)
    if args.certify and args.only:
        raise SystemExit('--certify runs the certification steps; it takes no --only')
    steps = select([n for n in args.only.split(',') if n] or (list(DEFERRED) if args.certify else []))
    preflight(ctx, steps)
    ctx.logs.mkdir(parents=True, exist_ok=True)
    build_tools(ctx, sorted(set(needed_tools(steps.values())) | {'check_install'}))
    check_install(ctx)
    build(ctx, steps, args)


if __name__ == '__main__':
    main()
