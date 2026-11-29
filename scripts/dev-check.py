#!/usr/bin/env python3
"""Run a named development check with timing, a log, and serialized Cargo use."""
import argparse
import fcntl
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('build_cache', ROOT/'scripts/build-cache.py')
cache = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cache)


def source_digest(root):
    """Conservative source identity, not a claim about external assets/env."""
    paths = [p for p in (root/'crates').rglob('*') if p.is_file()]
    paths += [root/p for p in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml')]
    paths += [p for p in (root/'scripts').glob('*') if p.is_file()]
    digest = hashlib.sha256()
    for path in sorted(paths):
        digest.update(str(path.relative_to(root)).encode()+b'\0')
        digest.update(path.read_bytes())
    return digest.hexdigest()


def prepare_command(command):
    """Keep explicit owned-data assignments while applying Cargo guarantees."""
    start = 0
    if Path(command[0]).name == 'env':
        start = 1
        while start < len(command) and re.fullmatch(r'[A-Za-z_][A-Za-z_0-9]*=.*', command[start], re.DOTALL):
            start += 1
    if start >= len(command) or Path(command[start]).name != 'cargo':
        return command
    args = command[start:]
    if len(args) < 2 or args[1] not in ('build', 'test', 'check', 'clippy'):
        raise ValueError('Cargo wrapper supports build/test/check/clippy; run other checks directly')
    if any(arg.startswith('--message-format') for arg in args):
        raise ValueError('The timing wrapper owns --message-format')
    if '--target-dir' in args or any(arg.startswith('--target-dir=') for arg in args):
        raise ValueError('Use the existing workspace target directory')
    if any(arg.startswith('CARGO_TARGET_DIR=') for arg in command[1:start]):
        raise ValueError('Use the existing workspace target directory')
    return command[:start] + args[:2] + ['--offline', '--message-format=json-render-diagnostics'] + args[2:]


def run(command, label, root=ROOT):
    target = root/'target'
    if target.is_symlink():
        raise ValueError('Use the existing external-drive target directory, not a symlink')
    tools = target/'dev-tools'
    tools.mkdir(parents=True, exist_ok=True)
    # All wrapper invocations serialize. Direct Cargo remains subject to Cargo's
    # native lock; callers should use this wrapper consistently.
    with open(tools/'workflow.lock', 'a+') as lock:
        print('Waiting for development-check slot...', flush=True)
        wait_start = time.monotonic()
        fcntl.flock(lock, fcntl.LOCK_EX)
        wait_seconds = time.monotonic()-wait_start
        env = os.environ.copy()
        env['CARGO_TARGET_DIR'] = str(target)
        env.setdefault('CARGO_BUILD_JOBS', '4')
        env.pop('FFXI_DATA_DIR', None)  # owned-data audits are an explicit separate task
        command = prepare_command(command)
        path = tools/f'{time.time_ns()}-{label}'
        before = source_digest(root)
        started = time.monotonic()
        build_done = None
        interrupted = False
        with path.with_suffix('.log').open('w') as log:
            log.write('Command: '+repr(command)+'\n')
            process = subprocess.Popen(command, cwd=root, env=env, stdout=subprocess.PIPE,
                                       stderr=subprocess.STDOUT, text=True, start_new_session=True)
            try:
                for line in process.stdout:
                    log.write(line)
                    try:
                        event = json.loads(line)
                    except ValueError:
                        event = None
                    if isinstance(event, dict) and event.get('reason'):
                        if event['reason'] == 'build-finished':
                            build_done = time.monotonic()
                        elif event['reason'] == 'compiler-message':
                            print(event['message'].get('rendered') or event['message']['message'], end='', flush=True)
                    else:
                        print(line, end='', flush=True)
                code = process.wait()
            except KeyboardInterrupt:
                interrupted = True
                os.killpg(process.pid, signal.SIGTERM)
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait()
                code = 130
            finally:
                process.stdout.close()
        finished = time.monotonic()
        after = source_digest(root)
        report = {'label': label, 'command': command,
                  'child_exit_code': code, 'exit_code': code if before == after else (code or 2),
                  'wait_seconds': wait_seconds, 'total_seconds': finished-started,
                  'compile_seconds': None if build_done is None else build_done-started,
                  'post_build_seconds': None if build_done is None else finished-build_done,
                  'source_sha256_before': before, 'source_sha256_after': after,
                  'source_unchanged': before == after,
                  'scope_note': 'Post-build includes test execution and doctests. External data, environment and toolchain changes need separate review. No automatic test-result reuse.'}
        path.with_suffix('.json').write_text(json.dumps(report, indent=2)+'\n')
        print('TIMING '+json.dumps({k:report[k] for k in ('total_seconds','compile_seconds','post_build_seconds','source_unchanged')}))
        print('Evidence:', path.with_suffix('.json'))
        if not interrupted:
            try:
                report_cache = cache.locked_trim(target, apply=True)
                (tools/f'cache-{time.time_ns()}.json').write_text(json.dumps(report_cache, indent=2)+'\n')
                print(f"Compiler cache: {report_cache['cache_after_bytes']/1024**3:.2f} GiB / {cache.BUDGET/1024**3:.0f} GiB; reclaimed {report_cache['reclaimed_bytes']/1024**3:.2f} GiB")
            except (BlockingIOError, ValueError) as error:
                print(f'Cache maintenance deferred: {error}', file=sys.stderr)
        return report['exit_code']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--label', required=True, help='short check scope, e.g. stoneskin-core or batch-workspace')
    parser.add_argument('command', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command[1:] if args.command[:1] == ['--'] else args.command
    if not re.fullmatch(r'[a-zA-Z0-9_-]{1,64}', args.label) or not command:
        parser.error('Supply a safe label and a command after --')
    try:
        return run(command, args.label)
    except (ValueError, OSError) as error:
        parser.exit(2, f'Development check failed: {error}\n')


if __name__ == '__main__':
    sys.exit(main())
