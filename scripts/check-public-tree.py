#!/usr/bin/env python3
"""Check the source tree for things that must not be published.

    python3 scripts/check-public-tree.py [ROOT]

Scans every file under ROOT (default: the repository holding this script),
skipping .git (a folder, or a worktree's link file) and target/ at the top and Python's __pycache__/ anywhere,
and exits 1 listing each finding:

- local-machine path shapes (mounted drives, home and user directories,
  Windows user folders);
- private data: saves/, saves-backups/ or profiles/ directories, the
  settings files settings.toml and interface.toml, .DS_Store;
- in docs/ and README.md: work-item ids, private build names and the
  private package link;
- private keys and access tokens;
- e-mail addresses other than no-reply and localhost ones (licence texts
  excepted);
- binary files other than the bundled fonts in crates/ui/fonts/ and the
  project logo, docs/logo.png;
- install text quoted as evidence: a message number ("msg 7540", "msgs
  10-12") followed by a quoted sentence of four or more words. Cite the
  number and describe the line instead; a line that names LandSandBoat (a
  quote of its IDs.lua comments, with provenance) is not flagged.

Generic shapes only, standard library only.
"""
import re
import sys
from pathlib import Path

SKIP_DIRS = {'.git', 'target'}
PRIVATE_DIRS = {'saves', 'saves-backups', 'profiles'}
PRIVATE_FILES = {'settings.toml', 'interface.toml', '.DS_Store'}
BINARY_OK = re.compile(r'^(crates/ui/fonts/[A-Za-z0-9-]+\.otf|docs/logo\.png)$')
LICENCE_TEXT = re.compile(r'^(LICENSE[^/]*|LICENSES/.*|.*/OFL\.txt)$')

EVERYWHERE = [
    ('mounted-drive path', r'/(?:media|mnt|run/media)/[A-Za-z0-9._-]+/'),
    ('home directory', r'/(?:home)/[A-Za-z0-9._-]+/'),
    ('user directory', r'/(?:Users)/[A-Za-z0-9._-]+/'),
    ('Windows user folder', r'\b[A-Za-z]:[\\/]+(?:Users|Documents and Settings)[\\/]+[^\\/\s"\']+'),
    ('private key', r'-{5}BEGIN (?:RSA |OPENSSH |EC |DSA |PGP )?PRIVATE KEY'),
    ('access token', r'\bgh[pousr]_[A-Za-z0-9]{30,}|\bgithub_pat_[A-Za-z0-9_]{30,}'
                     r'|\bsk-[A-Za-z0-9]{30,}|\bAKIA[0-9A-Z]{16}\b|\bxox[abprs]-[A-Za-z0-9-]{10,}'),
]
DOCS_ONLY = [
    ('work-item id', r'\bre[0-9]{3}'),
    ('private build name', r'sandoria-v[0-9]+'),
    ('private package link', r'current-verified'),
]
# A message number, then a quoted run of 4+ words: the install's own line
# quoted as evidence (rule 1 of CLAUDE.md).
QUOTED_MESSAGE = re.compile(
    r'msgs? \d+(?:-\d+)?(?: [^\'"\n]{0,30})?[ (:][\'"][A-Za-z][^\'"\n]*?'
    r'(?: [^\'"\n ]+){3,}[\'"]')
EMAIL = re.compile(r'[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}')
EMAIL_OK = re.compile(r'^(?:[^@]+@localhost|no-?reply@[A-Za-z0-9.-]+|[0-9]+\+[A-Za-z0-9-]+@users\.noreply\.github\.com)$',
                      re.I)


def is_binary(data):
    if b'\0' in data:
        return True
    try:
        data.decode('utf-8')
    except UnicodeDecodeError:
        return True
    return False


def files(root):
    stack = [root]
    while stack:
        here = stack.pop()
        for entry in sorted(here.iterdir()):
            if entry.is_dir() and not entry.is_symlink():
                if (entry.name in SKIP_DIRS and here == root) or entry.name == '__pycache__':
                    continue
                if (entry / '.git').is_file():
                    continue    # a nested linked worktree: its own checkout, checked on its own
                yield entry, True
                stack.append(entry)
            elif entry.name == '.git' and here == root:
                continue    # a worktree's or submodule's link to its repository
            else:
                yield entry, False


def check(root):
    findings = []
    everywhere = [(n, re.compile(p)) for n, p in EVERYWHERE]
    docs_only = [(n, re.compile(p, re.I)) for n, p in DOCS_ONLY]
    for path, is_dir in files(root):
        rel = path.relative_to(root).as_posix()
        if is_dir:
            if path.name in PRIVATE_DIRS:
                findings.append((rel, 'private data directory'))
            continue
        if path.is_symlink():
            findings.append((rel, 'symbolic link'))
            continue
        if path.name in PRIVATE_FILES:
            findings.append((rel, 'private or settings file'))
        data = path.read_bytes()
        if is_binary(data):
            if not BINARY_OK.match(rel):
                findings.append((rel, 'binary file'))
            continue
        text = data.decode('utf-8')
        rules = everywhere + (docs_only if rel.startswith('docs/') or rel == 'README.md' else [])
        for number, line in enumerate(text.splitlines(), 1):
            for name, regex in rules:
                if regex.search(line):
                    findings.append((f'{rel}:{number}', f'{name}: {line.strip()[:120]}'))
            if QUOTED_MESSAGE.search(line) and 'LandSandBoat' not in line:
                findings.append((f'{rel}:{number}', f'quoted message text: {line.strip()[:120]}'))
            if not LICENCE_TEXT.match(rel):
                for match in EMAIL.finditer(line):
                    if not EMAIL_OK.match(match.group(0)):
                        findings.append((f'{rel}:{number}', f'e-mail address {match.group(0)}'))
    return findings


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[1]).resolve()
    findings = check(root)
    for where, what in findings:
        print(f'{where}: {what}')
    if findings:
        print(f'FAIL: {len(findings)} finding(s) in {root}')
        return 1
    print(f'OK: nothing private found in {root}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
