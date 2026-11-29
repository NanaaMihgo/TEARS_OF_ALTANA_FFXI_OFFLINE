#!/usr/bin/env python3
"""Build every workspace test target once, then run all test binaries at once.

`cargo test --workspace --all-targets` runs its ~25 test binaries one after
another, so a binary with one long test (world-host's journal codec test) adds
its full tail to the total while the other 15 cores idle. This builds the same
targets (`cargo test --no-run`, same profile and features), then starts every
binary concurrently, each with libtest's default thread count, from its own
package directory as Cargo does. Results are the same tests and assertions;
the wall time is close to the slowest binary instead of the sum.

Usage: scripts/parallel-tests.py [--log-dir DIR] [--jobs N] [-- extra cargo args]
Owned-data tests stay off (FFXI_DATA_DIR and FFXI_CAMPAIGN are removed), as in
scripts/dev-check.py. Exit status is non-zero when any binary fails.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
RESULT = re.compile(r'^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; '
                    r'(\d+) measured; (\d+) filtered out; finished in ([\d.]+)s')


def build(cargo_args, log):
    command = ['cargo', 'test', '--workspace', '--all-targets', '--no-run',
               '--message-format=json-render-diagnostics', *cargo_args]
    log.write('Command: ' + ' '.join(command) + '\n')
    binaries = []
    process = subprocess.Popen(command, cwd=ROOT, stdout=subprocess.PIPE, text=True)
    for line in process.stdout:
        try:
            event = json.loads(line)
        except ValueError:
            log.write(line)
            continue
        if event.get('reason') == 'compiler-message':
            text = event['message'].get('rendered') or ''
            log.write(text)
            print(text, end='', file=sys.stderr)
        elif event.get('reason') == 'compiler-artifact' and event.get('executable') \
                and event.get('profile', {}).get('test'):
            target = event['target']
            binaries.append({'executable': event['executable'],
                             'package_dir': str(Path(event['manifest_path']).parent),
                             'package': event['package_id'],
                             'name': f"{Path(event['manifest_path']).parent.name}:"
                                     f"{target['kind'][0]}:{target['name']}"})
    return process.wait(), binaries


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--log-dir', type=Path, default=None,
                        help='per-binary logs (default: <target>/parallel-tests/<timestamp>)')
    parser.add_argument('--jobs', type=int, default=0,
                        help='binaries at a time (default: all at once)')
    parser.add_argument('--build-done', type=Path, default=None,
                        help='touch this file once the build has finished (Cargo lock released)')
    parser.add_argument('cargo_args', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    cargo_args = args.cargo_args[1:] if args.cargo_args[:1] == ['--'] else args.cargo_args
    target = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target'))
    logs = args.log_dir or target / 'parallel-tests' / time.strftime('%Y%m%d-%H%M%S')
    logs.mkdir(parents=True, exist_ok=True)

    started = time.monotonic()
    with open(logs / 'build.log', 'w') as log:
        code, binaries = build(cargo_args, log)
    built = time.monotonic()
    if args.build_done:
        args.build_done.touch()
    print(f'build: exit {code}, {len(binaries)} test binaries, {built - started:.1f}s', flush=True)
    if code != 0:
        print(f'build failed; see {logs / "build.log"}')
        return code

    env = os.environ.copy()
    for name in ('FFXI_DATA_DIR', 'FFXI_CAMPAIGN'):
        env.pop(name, None)  # owned-data tests are an explicit separate run
    env.setdefault('CARGO', 'cargo')
    deps = str(target / 'debug' / 'deps')
    env['LD_LIBRARY_PATH'] = deps + (':' + env['LD_LIBRARY_PATH'] if env.get('LD_LIBRARY_PATH') else '')

    pending = list(binaries)
    running = {}
    finished = []
    limit = args.jobs if args.jobs > 0 else len(binaries)
    while pending or running:
        while pending and len(running) < limit:
            b = pending.pop(0)
            out = open(logs / (re.sub(r'[^A-Za-z0-9_.-]', '_', b['name']) + '.log'), 'w')
            benv = dict(env, CARGO_MANIFEST_DIR=b['package_dir'],
                        CARGO_PKG_NAME=Path(b['package_dir']).name)
            p = subprocess.Popen([b['executable']], cwd=b['package_dir'], env=benv,
                                 stdout=out, stderr=subprocess.STDOUT)
            running[p] = (b, out, time.monotonic())
        done = [p for p in running if p.poll() is not None]
        if not done:
            time.sleep(0.05)
        for p in done:
            b, out, t0 = running.pop(p)
            out.close()
            b['exit'] = p.returncode
            b['seconds'] = time.monotonic() - t0
            text = (logs / Path(out.name).name).read_text(errors='replace')
            match = next((RESULT.match(line) for line in reversed(text.splitlines())
                          if RESULT.match(line)), None)
            b['counts'] = tuple(int(match.group(i)) for i in (2, 3, 4)) if match else None
            b['log'] = out.name
            finished.append(b)
            if p.returncode != 0:
                print(f"FAILED {b['name']} (exit {p.returncode}); log {out.name}", flush=True)
    total = time.monotonic() - built

    passed = sum(b['counts'][0] for b in finished if b['counts'])
    failed = sum(b['counts'][1] for b in finished if b['counts'])
    ignored = sum(b['counts'][2] for b in finished if b['counts'])
    broken = [b for b in finished if b['exit'] != 0]
    print(f"{'binary':<56} {'passed':>7} {'failed':>6} {'secs':>8}")
    for b in sorted(finished, key=lambda b: -b['seconds']):
        c = b['counts'] or ('?', '?', '?')
        print(f"{b['name'][:56]:<56} {c[0]:>7} {c[1]:>6} {b['seconds']:>8.1f}")
    print(f'tests: {passed} passed; {failed} failed; {ignored} ignored; '
          f'{len(broken)} failing binaries; run {total:.1f}s; build {built - started:.1f}s')
    summary = {'build_seconds': built - started, 'run_seconds': total, 'passed': passed,
               'failed': failed, 'ignored': ignored,
               'binaries': [{k: b[k] for k in ('name', 'exit', 'seconds', 'counts', 'log')}
                            for b in finished]}
    (logs / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    print(f'logs: {logs}')
    return 1 if broken or failed else 0


if __name__ == '__main__':
    sys.exit(main())
