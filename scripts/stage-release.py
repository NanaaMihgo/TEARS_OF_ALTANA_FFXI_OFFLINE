#!/usr/bin/env python3
"""Stage a self-contained release folder (and, with --archive, its archive).

    stage-release.py --out NEW_DIR [--archive] [--allow-dirty] [--no-build]

A player needs no git checkout and no Rust: the folder holds the launcher,
the engine and every bake tool prebuilt (tools/, which scripts/build-game.py
uses instead of building them), the build scripts and recipe, every source
file a build step reads (the content tables and the rest of the steps'
inputs), the documents and the licences, and RELEASE.json (version, commit).

It builds the tools first (cargo build --release --locked) unless
--no-build. NEW_DIR must not exist or be empty. The tree must be clean
(committed) unless --allow-dirty, which records `"clean": false`.
--archive also writes NAME.tar.gz (NAME.zip on Windows) and its .sha256
beside the folder. Standard library only; runs on Linux and Windows.
"""
import argparse
import hashlib
import importlib.util
import json
import platform
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
WINDOWS = sys.platform == 'win32'
EXE = '.exe' if WINDOWS else ''
LAUNCHER = f'tears-of-altana-launcher{EXE}'
# Source paths every release holds besides the steps' inputs.
ALWAYS = ['scripts', 'crates/world-core/content', 'docs', 'LICENSE', 'LICENSES', 'NOTICE',
          'README.md', 'CHANGELOG.md']
IGNORED = shutil.ignore_patterns('__pycache__', '*.pyc')


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'scripts' / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def recipe_needs():
    """The tools and the source inputs of every step of every set."""
    bg = load('build_game', 'build-game.py')
    tools, inputs = {'check_install'}, set()
    for set_ in bg.SETS:
        bg.load_recipe(set_)
        for s in bg.STEPS.values():
            tools.update(s.tools)
            inputs.update(s.inputs)
    return bg, sorted(tools), sorted(inputs)


def git(*words):
    r = subprocess.run(['git', *words], cwd=ROOT, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f'git {" ".join(words)} failed: {r.stderr.strip()}')
    return r.stdout


def build(bg, tools):
    bg.cargo_examples()
    cmd = ['cargo', 'build', '--release', '--locked', '-p', 'launcher', '--bin',
           'tears-of-altana-launcher']
    crates, targets = set(), []
    for tool in tools:
        if tool == 'viewer':
            crates.add('viewer')
            targets += ['--bin', 'viewer']
            continue
        crate = bg.TOOL_CRATE.get(tool)
        if not crate:
            raise SystemExit(f'no cargo example named {tool}')
        crates.add(crate)
        targets += ['--example', tool]
    for crate in sorted(crates):
        cmd += ['-p', crate]
    print(f'building the launcher and {len(tools)} tools...', flush=True)
    subprocess.run(cmd + targets, cwd=ROOT, check=True)


def copy(rel, dest):
    src = ROOT / rel
    if not src.exists():
        raise SystemExit(f'{rel} is missing from the source tree')
    target = dest / rel
    target.parent.mkdir(parents=True, exist_ok=True)
    if src.is_dir():
        shutil.copytree(src, target, ignore=IGNORED, dirs_exist_ok=True)
    else:
        shutil.copy2(src, target)


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def stage(out, allow_dirty, no_build):
    release_notes = load('release_notes', 'release-notes.py')
    version = release_notes.workspace_version()
    release_notes.notes(f'v{version}')   # a CHANGELOG section must exist
    clean = git('status', '--porcelain') == ''
    if not clean and not allow_dirty:
        raise SystemExit('the source tree has uncommitted changes; commit them (or --allow-dirty)')
    commit = git('rev-parse', 'HEAD').strip()
    out = out.resolve()
    if out.exists() and any(out.iterdir()):
        raise SystemExit(f'{out} is not empty; choose a new folder')
    bg, tools, inputs = recipe_needs()
    if not no_build:
        build(bg, tools)
    target = Path(bg.Context(argparse.Namespace(data=None, out=str(out))).target) / 'release'
    arch = {'amd64': 'x86_64'}.get(platform.machine().lower(), platform.machine().lower())
    name = f'tears-of-altana-offline-v{version}-{arch}-{"windows" if WINDOWS else "linux"}'
    dest = out / name
    (dest / 'tools').mkdir(parents=True)
    for tool in tools:
        src = target / (f'viewer{EXE}' if tool == 'viewer' else f'examples/{tool}{EXE}')
        if not src.is_file():
            raise SystemExit(f'{src} is missing; run without --no-build')
        shutil.copy2(src, dest / 'tools' / f'{tool}{EXE}')
    shutil.copy2(target / LAUNCHER, dest / LAUNCHER)
    if not WINDOWS:
        shutil.copy2(ROOT / 'crates/launcher/linux/tears-of-altana-launcher.desktop', dest)
    for rel in sorted(set(ALWAYS) | set(inputs)):
        copy(rel, dest)
    (dest / 'RELEASE.json').write_text(json.dumps(
        {'format': 1, 'version': version, 'commit': commit, 'clean': clean}, indent=1) + '\n',
        encoding='utf-8')
    print(f'staged {dest}', flush=True)
    return dest


def archive(dest):
    if WINDOWS:
        path = dest.with_name(dest.name + '.zip')
        with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as z:
            for p in sorted(dest.rglob('*')):
                z.write(p, p.relative_to(dest.parent).as_posix())
    else:
        path = dest.with_name(dest.name + '.tar.gz')
        with tarfile.open(path, 'w:gz') as t:
            t.add(dest, arcname=dest.name)
    digest = path.with_name(path.name + '.sha256')
    digest.write_text(f'{sha256(path)}  {path.name}\n', encoding='utf-8')
    print(f'archived {path}', flush=True)
    return path


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    p.add_argument('--out', required=True, help='a new folder to stage the release in')
    p.add_argument('--archive', action='store_true', help='also write the archive and its .sha256')
    p.add_argument('--allow-dirty', action='store_true', help='stage uncommitted changes too')
    p.add_argument('--no-build', action='store_true', help='use the tools already built')
    args = p.parse_args()
    dest = stage(Path(args.out), args.allow_dirty, args.no_build)
    if args.archive:
        archive(dest)


if __name__ == '__main__':
    main()
