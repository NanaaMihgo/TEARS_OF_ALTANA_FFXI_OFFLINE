#!/usr/bin/env python3
"""Print a release's notes: its CHANGELOG.md section.

    release-notes.py TAG

TAG must be `v` followed by the workspace version in Cargo.toml, and
CHANGELOG.md must hold a `## VERSION` section; otherwise it exits with an
error (the release workflow runs it before building). Standard library
only; runs on Linux and Windows.
"""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent


def workspace_version(root=ROOT):
    text = (root / 'Cargo.toml').read_text(encoding='utf-8')
    m = re.search(r'^version = "([^"]+)"', text, re.M)
    if not m:
        raise SystemExit('Cargo.toml names no workspace version')
    return m.group(1)


def notes(tag, root=ROOT):
    version = workspace_version(root)
    if tag != f'v{version}':
        raise SystemExit(f'tag {tag} does not match the workspace version {version} (expected v{version})')
    lines = (root / 'CHANGELOG.md').read_text(encoding='utf-8').splitlines()
    try:
        start = lines.index(f'## {version}') + 1
    except ValueError:
        raise SystemExit(f'CHANGELOG.md has no "## {version}" section')
    end = next((i for i in range(start, len(lines)) if lines[i].startswith('## ')), len(lines))
    body = '\n'.join(lines[start:end]).strip()
    if not body:
        raise SystemExit(f'the CHANGELOG.md section for {version} is empty')
    return body + '\n'


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: release-notes.py TAG')
    sys.stdout.write(notes(sys.argv[1]))
