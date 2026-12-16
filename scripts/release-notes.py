#!/usr/bin/env python3
"""Print a release's notes: its CHANGELOG.md section.

    release-notes.py TAG

TAG must be `v` followed by the workspace version in Cargo.toml, and
CHANGELOG.md must hold a `## VERSION` section; otherwise it exits with an
error (the release workflow runs it before building). A release candidate
(`0.142.0-rc2`) uses its own `## 0.142.0-rc2` section when there is one,
else the section of the release it leads to (`## 0.142.0`), so one section
can grow across the candidates. When the
GITHUB_REPOSITORY variable is set (GitHub Actions sets it), links to files
of the repository become links to those files at the tag, because a
release page does not resolve relative links. Standard library only; runs
on Linux and Windows.
"""
import os
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent


def prerelease(tag):
    """Whether a tag names a release candidate (or another prerelease)."""
    return '-' in tag


def workspace_version(root=ROOT):
    text = (root / 'Cargo.toml').read_text(encoding='utf-8')
    m = re.search(r'^version = "([^"]+)"', text, re.M)
    if not m:
        raise SystemExit('Cargo.toml names no workspace version')
    return m.group(1)


def absolute_links(body, repo, tag):
    """Point each relative Markdown link at the file in `repo` at `tag`."""
    def repl(m):
        target = m.group(2)
        if re.match(r'[a-z][a-z0-9+.-]*:|#|/', target, re.I):
            return m.group(0)
        return f'{m.group(1)}(https://github.com/{repo}/blob/{tag}/{target})'
    return re.sub(r'(\[[^\]]*\])\(([^)\s]+)\)', repl, body)


def notes(tag, root=ROOT, repo=None):
    version = workspace_version(root)
    if tag != f'v{version}':
        raise SystemExit(f'tag {tag} does not match the workspace version {version} (expected v{version})')
    lines = (root / 'CHANGELOG.md').read_text(encoding='utf-8').splitlines()
    heads = [f'## {version}']
    if '-' in version:
        heads.append(f'## {version.split("-", 1)[0]}')
    start = next((lines.index(h) + 1 for h in heads if h in lines), None)
    if start is None:
        raise SystemExit(f'CHANGELOG.md has no {" or ".join(repr(h) for h in heads)} section')
    end = next((i for i in range(start, len(lines)) if lines[i].startswith('## ')), len(lines))
    body = '\n'.join(lines[start:end]).strip()
    if not body:
        raise SystemExit(f'the CHANGELOG.md section for {version} is empty')
    if repo:
        body = absolute_links(body, repo, tag)
    return body + '\n'


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('usage: release-notes.py TAG')
    sys.stdout.write(notes(sys.argv[1], repo=os.environ.get('GITHUB_REPOSITORY')))
