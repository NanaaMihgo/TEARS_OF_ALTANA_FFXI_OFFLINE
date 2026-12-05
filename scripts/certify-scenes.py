#!/usr/bin/env python3
"""Strict scene recertification: one viewer run per runs.tsv candidate (every
candidate, every time, with the given viewer, unless --resume holds its
verdict) against the package's own catalog. Writes results.tsv (in runs.tsv order), strict-scenes.txt (passing
scenes only) and timings.tsv (per-scene wall seconds) into the output dir.

Usage: scripts/certify-scenes.py [options] <bake dir> <package dir>
  -P N               viewer runs at a time (default $CERTIFY_P, else 8; the
                     measured best on a 16-core/30 GB machine)
  --viewer PATH      viewer executable (default $VIEWER, else
                     <bake dir>/viewer, else target/release/viewer)
  --avatars PATH     avatar registry (default $AVATARS, else
                     <package>/avatars/avatars.registry)
  --runs FILE        candidates (default $RUNS, else <bake dir>/runs.tsv)
  --out DIR          output dir (default $OUT, else <bake dir>)
  --mode MODE        --check-event (default, $MODE) or --verify-event
  --catalog FILE     area catalog (default <package>/world-toau.areas)
  --connections FILE (default <package>/rank-ten.connections)
  --order FILE       an earlier timings.tsv; scenes run longest first
                     (default <out>/timings.tsv when present). Order only
                     changes scheduling, never which scenes run.
  --no-data          run without FFXI_DATA_DIR (also NO_DATA=1)
  --data-dir DIR     owned data install (default $FFXI_DATA_DIR; one of the
                     two, or --no-data, is required)
  --timeout S        per-scene timeout in seconds (default 900)
  --zones Z,...      certify only the candidates of these zones (area
                     ordinals); the others are left out of every output
  --resume DIR       keep each scene's verdict in DIR as it ends, and take the
                     verdicts already there instead of running those scenes
                     again (a stopped run resumes). DIR must belong to these
                     exact inputs: the caller names it after them.
  PROBE_EXTRA="VAR=value ..." adds environment to every run (probes).
Relative paths are taken from the folder this starts in; the viewer runs
from the repository root.
The bake's actors.effects, priest.reactions, event.doors, event.subareas and
event.stages are passed when present, mirroring packaged play.

Standard library only; runs on Linux and Windows (Python 3.10+). On Windows
the viewer is viewer.exe and a timed-out run is ended with TerminateProcess.
scripts/certify-scenes.sh runs this script.
"""
import concurrent.futures
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
EXE = '.exe' if os.name == 'nt' else ''
TIMED_OUT = 124   # the exit status of a run that hit --timeout (as GNU timeout)
PER_RUN = 1200 * 1024 * 1024   # bytes: each check-event viewer holds about 1.1 GB


def usage(code):
    (sys.stderr if code else sys.stdout).write(__doc__.split('\n\nStandard library')[0] + '\n')
    sys.exit(code)


def parse(argv):
    env = os.environ
    o = {'P': env.get('CERTIFY_P') or '8', 'mode': env.get('MODE') or '--check-event',
         'no_data': env.get('NO_DATA', ''), 'data_dir': env.get('FFXI_DATA_DIR', ''),
         'timeout': '900', 'order': '', 'catalog': '', 'connections': '',
         'viewer': env.get('VIEWER', ''), 'avatars': env.get('AVATARS', ''),
         'runs': env.get('RUNS', ''), 'out': env.get('OUT', ''), 'resume': '', 'zones': ''}
    flags = {'--viewer': 'viewer', '--avatars': 'avatars', '--runs': 'runs', '--out': 'out',
             '--mode': 'mode', '--catalog': 'catalog', '--connections': 'connections',
             '--order': 'order', '--data-dir': 'data_dir', '--timeout': 'timeout', '-P': 'P',
             '--resume': 'resume', '--zones': 'zones'}
    args, i = [], 0
    while i < len(argv):
        a = argv[i]
        if a in flags:
            if i + 1 >= len(argv):
                usage(2)
            o[flags[a]] = argv[i + 1]
            i += 2
            continue
        if a.startswith('-P'):
            o['P'] = a[2:]
        elif a == '--no-data':
            o['no_data'] = '1'
        elif a in ('-h', '--help'):
            usage(0)
        elif a.startswith('-'):
            sys.exit(f'unknown option {a}')
        else:
            args.append(a)
        i += 1
    if len(args) != 2:
        usage(2)
    if not o['P'].isdigit() or int(o['P']) == 0:
        print('-P needs a positive number', file=sys.stderr)
        sys.exit(2)
    if o['zones'] and not all(z.isdigit() for z in o['zones'].split(',')):
        print('--zones needs area ordinals separated by commas', file=sys.stderr)
        sys.exit(2)
    return o, args


def available_memory():
    """Bytes of memory available now, or None when unknown."""
    if os.name == 'nt':
        import ctypes

        class Status(ctypes.Structure):
            _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong),
                        ('total_phys', ctypes.c_ulonglong), ('avail_phys', ctypes.c_ulonglong),
                        ('total_page', ctypes.c_ulonglong), ('avail_page', ctypes.c_ulonglong),
                        ('total_virtual', ctypes.c_ulonglong), ('avail_virtual', ctypes.c_ulonglong),
                        ('avail_extended', ctypes.c_ulonglong)]
        status = Status(length=ctypes.sizeof(Status))
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return status.avail_phys
        return None
    try:
        for line in Path('/proc/meminfo').read_text().splitlines():
            if line.startswith('MemAvailable:'):
                return int(line.split()[1]) * 1024
    except (OSError, ValueError, IndexError):
        pass
    return None


def number(text):
    """The leading number of `text`, as `sort -n`/`sort -g` read it (0 when none)."""
    m = re.match(r'\s*([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)', text)
    return float(m.group(1)) if m else 0.0


def verdict(out, log):
    """The first line of the run's report.txt (140 bytes), else the line after
    the last 'panicked' in its log (200 bytes), else ''."""
    try:
        with open(out / 'report.txt', 'rb') as f:
            first = f.readline().rstrip(b'\n')
        if first:
            return first[:140].decode('utf-8', 'replace')
    except OSError:
        pass
    try:
        lines = log.read_bytes().split(b'\n')
    except OSError:
        return ''
    if lines and lines[-1] == b'':
        lines.pop()
    hits = [n for n, line in enumerate(lines) if b'panicked' in line]
    if not hits:
        return ''
    last = hits[-1]
    line = lines[last + 1] if last + 1 < len(lines) else lines[last]
    return line[:200].decode('utf-8', 'replace')


def select(lines, zones=''):
    """The candidate lines of runs.tsv, only those of `zones` (comma-separated
    area ordinals) when given."""
    candidates = [l for l in lines if not l.startswith('#') and l != '']
    if zones:
        wanted = {int(z) for z in zones.split(',')}
        candidates = [l for l in candidates if l.split('\t')[0].isdigit()
                      and int(l.split('\t')[0]) in wanted]
    return candidates


def kept(o, line):
    """The (result, timing) rows --resume kept for this candidate, or None."""
    if not o['resume']:
        return None
    zone, event = (line.split('\t') + [''])[:2]
    try:
        rows = (Path(o['resume']) / f'{zone}-{event}.tsv').read_text(encoding='utf-8').split('\n')
    except OSError:
        return None
    if len(rows) != 3 or rows[2] != '' or rows[0].split('\t')[:2] != [zone, event]:
        return None   # cut short while written: the scene runs again
    return rows[0], rows[1]


def run_one(o, line):
    zone, event, campaign, params = (line.split('\t', 3) + ['', '', ''])[:4]
    again = kept(o, line)
    if again:
        return (zone, event), again[0], again[1]
    out = Path(o['OUT']) / 'runs' / f'{zone}-{event}'
    saves = Path(f'{out}-saves')
    shutil.rmtree(out, ignore_errors=True)
    words = [zone] if params == '-' else f'{zone} {event} {params}'.split()
    env = {k: v for k, v in os.environ.items() if k not in ('FFXI_CAMPAIGN', 'FFXI_DATA_DIR')}
    B, PKG = o['B'], o['PKG']
    env.update({'FFXI_CAMPAIGN': campaign, 'FFXI_EVENTS': f'{B}/events.cache',
                'FFXI_EVENT_MOTIONS': f'{B}/scenes.providers',
                'FFXI_EVENT_CREATURES': f'{B}/creatures/event-creatures.registry'})
    if not o['no_data']:
        env['FFXI_DATA_DIR'] = o['data_dir']
    env.update({'FFXI_UI_ART': f'{PKG}/menu.art', 'FFXI_UI_SKIN': f'{PKG}/window.skin',
                'FFXI_AUDIO_DEVICE': 'null', 'FFXI_NPC_LOOKS': '1'})
    # EXTRA is a word-split VAR=value list, as the shell script took it.
    for word in o['EXTRA'].split():
        name, _, value = word.partition('=')
        env[name] = value
    env['FFXI_SAVE_DIR'] = str(saves)
    cmd = [o['viewer'], '--avatars', o['avatars'], '--connections', o['connections'],
           *o['mode'].split(), str(out), o['catalog'], *words]
    start = time.monotonic()
    with open(f'{out}.log', 'wb') as log:
        child = subprocess.Popen(cmd, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                 stdin=subprocess.DEVNULL)
        try:
            rc = child.wait(timeout=float(o['timeout']))
        except subprocess.TimeoutExpired:
            child.terminate()
            child.wait()
            rc = TIMED_OUT
    seconds = time.monotonic() - start
    found = verdict(out, Path(f'{out}.log'))
    shutil.rmtree(saves, ignore_errors=True)
    result, timing = f'{zone}\t{event}\t{rc}\t{found}', f'{zone}\t{event}\t{seconds:.2f}\t{rc}'
    # A run ended by a signal (the run stopped from outside) is no verdict.
    if o['resume'] and rc >= 0:
        keep = Path(o['resume']) / f'{zone}-{event}.tsv'
        partial = keep.with_name(keep.name + '.new')
        partial.write_text(f'{result}\n{timing}\n', encoding='utf-8', newline='\n')
        os.replace(partial, keep)
    return (zone, event), result, timing


def main(argv):
    o, (bake, package) = parse(argv)
    P = int(o['P'])
    if o['data_dir']:
        o['data_dir'] = os.path.abspath(o['data_dir'])
    if not o['no_data'] and not Path(o['data_dir'], 'FTABLE.DAT').is_file():
        print('no owned install: give --data-dir DIR or set FFXI_DATA_DIR (or --no-data)',
              file=sys.stderr)
        sys.exit(2)
    avail = available_memory()
    if avail is not None:
        fit = max(1, avail // PER_RUN)
        if fit < P:
            print(f'only {avail // (1024 * 1024)} MB available: P lowered from {P} to {fit}',
                  file=sys.stderr)
            P = fit
    B, PKG = os.path.abspath(bake), os.path.abspath(package)
    for d in (B, PKG):
        if not os.path.isdir(d):
            sys.exit(f'no folder {d}')
    viewer = os.path.abspath(o['viewer']) if o['viewer'] else ''
    if not viewer:
        own = Path(B, f'viewer{EXE}')
        viewer = str(own if os.access(own, os.X_OK) and own.is_file()
                     else ROOT / 'target' / 'release' / f'viewer{EXE}')
    if not (os.path.isfile(viewer) and os.access(viewer, os.X_OK)):
        print(f'no viewer executable at {viewer}', file=sys.stderr)
        sys.exit(2)
    o.update(B=B, PKG=PKG, viewer=viewer,
             avatars=o['avatars'] or f'{PKG}/avatars/avatars.registry',
             runs=o['runs'] or f'{B}/runs.tsv', OUT=o['out'] or B,
             catalog=o['catalog'] or f'{PKG}/world-toau.areas',
             connections=o['connections'] or f'{PKG}/rank-ten.connections')
    # The viewer runs from the repository root; paths given relative mean
    # relative to where this was started.
    for k in ('viewer', 'avatars', 'runs', 'OUT', 'catalog', 'connections'):
        o[k] = os.path.abspath(o[k])
    if o['order']:
        o['order'] = os.path.abspath(o['order'])
    if o['resume']:
        o['resume'] = os.path.abspath(o['resume'])
        os.makedirs(o['resume'], exist_ok=True)
    os.environ.setdefault('TMPDIR', '/tmp' if os.name != 'nt' else os.environ.get('TEMP', ''))
    if os.environ['TMPDIR']:
        os.makedirs(os.environ['TMPDIR'], exist_ok=True)
    out = Path(o['OUT'])
    (out / 'runs').mkdir(parents=True, exist_ok=True)
    order = o['order'] or (str(out / 'timings.tsv') if (out / 'timings.tsv').is_file() else '')
    earlier = {}
    if order:
        try:
            for line in Path(order).read_text(encoding='utf-8').splitlines():
                f = line.split('\t')
                if len(f) >= 3:
                    earlier[(f[0], f[1])] = number(f[2])
        except OSError:
            earlier = {}

    extra = os.environ.get('PROBE_EXTRA', '')
    for name, var in (('actors.effects', 'FFXI_EVENT_ACTOR_EFFECTS'),
                      ('priest.reactions', 'FFXI_CREATURE_REACTIONS'),
                      ('event.doors', 'FFXI_EVENT_DOORS'), ('event.subareas', 'FFXI_EVENT_SUBAREAS'),
                      ('event.stages', 'FFXI_EVENT_STAGES')):
        if Path(B, name).is_file():
            extra += f' {var}={B}/{name}'
    o['EXTRA'] = extra

    text = Path(o['runs']).read_text(encoding='utf-8').split('\n')
    if text and text[-1] == '':
        text.pop()
    candidates = select(text, o['zones'])
    key = lambda line: tuple(line.split('\t')[:2] + [''] * 2)[:2]
    # Every candidate runs; a scene with a recorded time runs longest first, new
    # scenes first of all (unknown cost), so the slowest scene never starts last.
    scheduled = sorted(candidates, key=lambda l: -earlier.get(key(l), 1e9)) if order else candidates
    started = time.monotonic()
    with open(viewer, 'rb') as f:
        digest = hashlib.sha256(f.read()).hexdigest()[:16]
    print(f'certifying {len(candidates)} scenes, P={P}, viewer {viewer} ({digest})', file=sys.stderr)
    results, timings = {}, {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=P) as pool:
        for k, result, timing in pool.map(lambda line: run_one(o, line), scheduled):
            results[k], timings[k] = result, timing
    # results.tsv in runs.tsv order, independent of P and completion order.
    rows = [results[key(c)] for c in candidates if key(c) in results]
    times = [timings[key(c)] for c in candidates if key(c) in timings]
    (out / 'results.tsv').write_text(''.join(r + '\n' for r in rows), encoding='utf-8', newline='\n')
    (out / 'timings.tsv').write_text(''.join(t + '\n' for t in times), encoding='utf-8', newline='\n')
    passed = []
    for row in rows:
        f = row.split('\t')
        if len(f) >= 4 and number(f[2]) == 0 and f[2].strip() and f[3].startswith('PASS'):
            passed.append(f'{f[0]}/{f[1]}')
    passed.sort(key=lambda s: (number(s.split('/')[0]), number(s.split('/', 1)[1] if '/' in s else ''),
                               s.encode()))
    (out / 'strict-scenes.txt').write_text(''.join(p + '\n' for p in passed), encoding='utf-8',
                                           newline='\n')
    measured = sorted((t.split('\t') for t in times), key=lambda f: number(f[2]))
    if measured:
        t = [number(f[2]) for f in measured]
        n = len(t)
        q = max(1, int(n * 0.9))
        print(f'scene seconds: sum {sum(t):.0f}, median {t[(n + 1) // 2 - 1]:.1f}, '
              f'p90 {t[q - 1]:.1f}, max {t[-1]:.1f} ({measured[-1][0]}/{measured[-1][1]}); '
              f'wall {int(time.monotonic() - started)}s at P={P}', file=sys.stderr)
    print(f'certified {len(passed)} of {len(candidates)}', flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
