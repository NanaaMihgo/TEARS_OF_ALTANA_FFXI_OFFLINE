#!/usr/bin/env python3
"""Run one shard of a crate's unit tests, for parallel CI jobs.

    scripts/ci-test-shard.py --crate world-core --shard 2/3 [-- cargo args]

Builds the crate's library tests, lists them, deals them out round-robin
in name order (so the slow tests of one module spread over every shard),
and runs this shard's tests with the standard test runner in one
invocation, so all cores stay busy until the shard is done. Every test
lands in exactly one shard. Extra arguments after `--` go to `cargo test`
(e.g. `--config`).
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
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


# Room under Windows' 32,767 characters for the program's own path.
WINDOWS_COMMAND_LINE = 30000


def batches(names, limit):
    """`names` in order, split so each batch's command line stays under
    `limit` characters (each name counted with its quotes and a space);
    one batch when `limit` is None."""
    if limit is None:
        return [names]
    out, size = [[]], 0
    for name in names:
        cost = len(name) + 3
        if out[-1] and size + cost > limit:
            out.append([])
            size = 0
        out[-1].append(name)
        size += cost
    return out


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
    mine = sorted(names)[i - 1::n]
    print(f'{args.crate}: shard {i}/{n} runs {len(mine)} of {len(names)} tests', flush=True)
    # The test runner's working directory, as `cargo test` would set it.
    cwd = ROOT / 'crates' / args.crate
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(cwd),
               RUST_BACKTRACE=os.environ.get('RUST_BACKTRACE', '1'))
    # Exact-name filters on one command line: about 100 KB for a third of
    # world-core, far below Linux's argument limit. Windows allows 32,767
    # characters for a whole command line, so there the shard runs as
    # several invocations, one after another; a failure in one does not
    # stop the rest.
    failed = 0
    for names in batches(mine, WINDOWS_COMMAND_LINE if os.name == 'nt' else None):
        failed |= subprocess.run([binary, '--exact', *names], cwd=cwd, env=env).returncode != 0
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main()
