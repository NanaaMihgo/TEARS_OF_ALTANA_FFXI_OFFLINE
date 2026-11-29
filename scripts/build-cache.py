#!/usr/bin/env python3
"""Report or trim reconstructible compiler caches; never clean the whole target."""
import argparse
from contextlib import ExitStack
import fcntl
import json
import os
from pathlib import Path
import re
import time

ROOT = Path(__file__).resolve().parents[1]
BUDGET = 24 * 1024**3


def cache_files(target):
    """Only Cargo-owned compiler locations. No directory symlinks are followed."""
    for profile in ('debug', 'release'):
        base = target / profile
        for name in ('deps', '.fingerprint', 'build', 'incremental'):
            directory = base / name
            if directory.is_symlink():
                raise ValueError(f'Refusing symlinked compiler directory: {directory}')
            if directory.exists():
                for parent, dirs, files in os.walk(directory, followlinks=False):
                    if any((Path(parent)/d).is_symlink() for d in dirs):
                        raise ValueError(f'Refusing symlinked compiler subtree: {parent}')
                    for file in files:
                        path = Path(parent)/file
                        if path.is_symlink():
                            raise ValueError(f'Refusing symlinked compiler file: {path}')
                        yield path
        examples = base / 'examples'
        if examples.is_symlink():
            raise ValueError(f'Refusing symlinked example directory: {examples}')
        if examples.exists():
            for path in examples.iterdir():
                if path.is_file() and not path.is_symlink() and (
                        re.search(r'-[0-9a-f]{16}(?:\.|$)', path.name) or path.suffix == '.d'):
                    yield path
        if base.exists():
            for path in base.glob('*.d'):
                if path.is_file() and not path.is_symlink():
                    yield path


def inventory(target):
    groups = {}
    for path in cache_files(target):
        st = path.stat()
        key = (st.st_dev, st.st_ino)
        group = groups.setdefault(key, {'paths': [], 'bytes': st.st_blocks * 512,
                                       'mtime': st.st_mtime_ns, 'links': st.st_nlink})
        group['paths'].append(path)
    # Files linked to named executables/packages or anything outside this
    # whitelist occupy protected space, not disposable cache space.
    kept = [g for g in groups.values() if g['links'] == len(g['paths'])]
    # An incremental compilation session (incremental/<crate>-<hash>/<session>/)
    # is one unit: rustc reuses a session whose files are partly gone and then
    # panics on the missing ones, so a session is trimmed whole or not at all,
    # by its newest file.
    units, sessions = [], {}
    for group in kept:
        session = incremental_session(target, group['paths'][0])
        if session is None:
            units.append(group)
            continue
        unit = sessions.setdefault(session, {'paths': [], 'bytes': 0, 'mtime': 0, 'session': session})
        unit['paths'] += group['paths']
        unit['bytes'] += group['bytes']
        unit['mtime'] = max(unit['mtime'], group['mtime'])
    return units + list(sessions.values())


def incremental_session(target, path):
    """The session directory holding an incremental cache file, else None."""
    rel = path.relative_to(target).parts
    if len(rel) >= 5 and rel[0] in ('debug', 'release') and rel[1] == 'incremental':
        return target.joinpath(*rel[:4])
    return None


def trim(target, budget=BUDGET, apply=False):
    groups = inventory(target)
    before = sum(g['bytes'] for g in groups)
    remaining = before
    removed = []
    if apply and before > budget:
        for group in sorted(groups, key=lambda g: g['mtime']):
            if remaining <= budget:
                break
            for path in group['paths']:
                path.unlink()
                removed.append(str(path.relative_to(target)))
            remaining -= group['bytes']
        # Empty compiler subdirectories are disposable too; preserve roots.
        for profile in ('debug', 'release'):
            for name in ('deps', '.fingerprint', 'build', 'incremental'):
                directory = target/profile/name
                if directory.exists():
                    for parent, dirs, _ in os.walk(directory, topdown=False):
                        for child in dirs:
                            path = Path(parent)/child
                            if not any(path.iterdir()):
                                path.rmdir()
    return {'budget_bytes': budget, 'cache_before_bytes': before,
            'cache_after_bytes': remaining, 'reclaimed_bytes': before-remaining,
            'trimmed_files': removed, 'over_budget': remaining > budget}


def locked_trim(target, budget=BUDGET, apply=False):
    with ExitStack() as stack:
        if apply:
            # Cargo itself uses these locks. Fail safely if another invocation
            # is compiling; never trim beneath an active compiler.
            for profile in ('debug', 'release'):
                base = target/profile
                if base.exists():
                    if base.is_symlink():
                        raise ValueError(f'Refusing symlinked build profile: {base}')
                    lock = stack.enter_context(open(base/'.cargo-lock', 'a+'))
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return trim(target, budget, apply)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--trim', action='store_true', help='trim oldest reconstructible cache files only when over 24 GiB')
    args = parser.parse_args()
    target = ROOT/'target'
    if target.is_symlink():
        parser.error('Use the existing external-drive target directory, not a symlink')
    tools = target/'dev-tools'
    tools.mkdir(parents=True, exist_ok=True)
    try:
        with open(tools/'workflow.lock', 'a+') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            report = locked_trim(target, apply=args.trim)
            if args.trim:
                path = tools/f'cache-{time.time_ns()}.json'
                path.write_text(json.dumps(report, indent=2)+'\n')
    except (BlockingIOError, ValueError) as error:
        parser.exit(2, f'Cache maintenance refused: {error}\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
