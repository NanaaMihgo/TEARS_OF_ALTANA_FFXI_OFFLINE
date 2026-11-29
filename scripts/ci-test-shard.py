#!/usr/bin/env python3
"""Run one shard of a crate's unit tests, for parallel CI jobs.

    scripts/ci-test-shard.py --crate world-core --shard 2/3 [-- cargo args]

Builds the crate's library tests, lists them, keeps the tests whose name
hashes to this shard (a stable FNV-1a hash, so the split is the same on
every machine and only moves when tests are added or renamed), and runs
exactly those with the standard test runner. Every test lands in exactly
one shard. Extra arguments after `--` go to `cargo test` (e.g. `--config`).
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
# Exact-name filters are passed on the command line; keep each run's
# argument list well under the kernel's limit by running in batches.
BATCH = 600


def fnv1a(text):
    h = 0xcbf29ce484222325
    for b in text.encode():
        h = ((h ^ b) * 0x100000001b3) & 0xFFFFFFFFFFFFFFFF
    return h


def test_binary(crate, cargo_args):
    """Build the crate's lib tests and return the test executable's path."""
    out = subprocess.run(
        ['cargo', 'test', '-p', crate, '--lib', '--no-run', '--message-format', 'json', *cargo_args],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout
    for line in out.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if msg.get('reason') == 'compiler-artifact' and msg.get('executable') \
                and msg['target']['kind'] == ['lib'] and msg['profile']['test']:
            return msg['executable']
    sys.exit(f'no library test binary for {crate}')


def list_tests(binary):
    out = subprocess.run([binary, '--list', '--format', 'terse'], cwd=ROOT, check=True,
                         stdout=subprocess.PIPE, text=True).stdout
    names = [line[:-len(': test')] for line in out.splitlines() if line.endswith(': test')]
    if not names:
        sys.exit(f'{binary} listed no tests')
    return names


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    p.add_argument('--crate', required=True)
    p.add_argument('--shard', required=True, help='I/N, 1-based')
    p.add_argument('cargo_args', nargs='*')
    args = p.parse_args()
    i, n = (int(x) for x in args.shard.split('/'))
    if not 1 <= i <= n:
        sys.exit('--shard must be I/N with 1 <= I <= N')

    binary = test_binary(args.crate, args.cargo_args)
    names = list_tests(binary)
    mine = [t for t in names if fnv1a(t) % n == i - 1]
    print(f'{args.crate}: shard {i}/{n} runs {len(mine)} of {len(names)} tests', flush=True)
    # The test runner's working directory, as `cargo test` would set it.
    cwd = ROOT / 'crates' / args.crate
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(cwd),
               RUST_BACKTRACE=os.environ.get('RUST_BACKTRACE', '1'))
    failed = False
    for start in range(0, len(mine), BATCH):
        batch = mine[start:start + BATCH]
        rc = subprocess.run([binary, '--exact', *batch], cwd=cwd, env=env).returncode
        failed |= rc != 0
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main()
