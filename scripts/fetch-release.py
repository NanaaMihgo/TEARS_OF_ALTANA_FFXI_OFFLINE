#!/usr/bin/env python3
"""Look for a newer release of the game, and download and unpack one.

    fetch-release.py check [--current VERSION] [--prerelease]
    fetch-release.py fetch --into DIR [--prerelease]

`check` asks the project's releases page for the newest release and says
whether it is newer than VERSION. `fetch` downloads that release's archive
for this system (Linux: .tar.gz, Windows: .zip) and its .sha256 into DIR,
checks the archive against it, and unpacks it as a new folder of DIR. A
folder of that name already there is left as it is and reported.

The launcher runs both (its Settings screen, "Check for updates") and reads
the `@update {...}` lines; everything else printed is for a person.

What goes over the network: one request to the project's releases API on
GitHub for `check`, and for `fetch` that request and the two downloads.
Each carries a fixed client name and nothing about the machine: no version,
user name, path or identifier. Requests start only at the project's own
release addresses over https, and a redirect is followed only to https.
The archive must match the SHA-256 published with the release, must not be
larger than the release says, and is unpacked only into its own new folder
(a member that would land outside it, or a link, is refused). The checksum
shows the download is the file the release holds; it does not show who
published the release.
A pre-release is looked at only with --prerelease.

--api URL names another releases API (the tests use a local one). Standard
library only; runs on Linux and Windows.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tarfile
import urllib.error
import urllib.request
import zipfile

API = 'https://api.github.com/repos/NanaaMihgo/TEARS_OF_ALTANA_FFXI_OFFLINE'
# A release's files are taken from the project's own release downloads only.
DOWNLOADS = 'https://github.com/NanaaMihgo/TEARS_OF_ALTANA_FFXI_OFFLINE/releases/download/'
# No archive is anywhere near this; a download that passes it is stopped.
MAX_BYTES = 2 << 30
AGENT = 'tears-of-altana-launcher'
WINDOWS = os.name == 'nt'
SUFFIX = '-x86_64-windows.zip' if WINDOWS else '-x86_64-linux.tar.gz'
LAUNCHER = 'tears-of-altana-launcher' + ('.exe' if WINDOWS else '')
TIMEOUT = 30


def event(name, **fields):
    print('@update ' + json.dumps({'event': name, **fields}), flush=True)


def version_key(text):
    """Orders versions: `0.140.2` after `0.140.2-rc1` after `0.140.1`.
    None when `text` is not a version."""
    m = re.fullmatch(r'v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.]+))?', text.strip())
    if not m:
        return None
    pre = m.group(4)
    parts = [] if pre is None else [(0, int(p), '') if p.isdigit() else (1, 0, p)
                                    for p in re.findall(r'\d+|[A-Za-z]+', pre)]
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)), pre is None, parts)


def allowed(url, api):
    """The addresses a request may start at: the project's releases API and
    its release downloads, over https. With --api (the tests' local server)
    only that server."""
    if api != API:
        return url.startswith(api.split('/repos')[0] + '/')
    return url.startswith(API + '/') or url.startswith(DOWNLOADS)


class HttpsOnly(urllib.request.HTTPRedirectHandler):
    """A redirect is followed to an https address only (GitHub sends a
    release download on to its file store)."""
    api = API

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not newurl.startswith('https://') and self.api == API:
            raise urllib.error.URLError(f'redirect to an address that is not https: {newurl}')
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def get(url, api):
    if not allowed(url, api):
        raise SystemExit(f'refusing {url}: not an address of the project\'s releases')
    request = urllib.request.Request(url, headers={
        'User-Agent': AGENT, 'Accept': 'application/vnd.github+json'})
    handler = HttpsOnly()
    handler.api = api
    return urllib.request.build_opener(handler).open(request, timeout=TIMEOUT)


def newest(api, prerelease):
    """The newest release that has this system's archive and its checksum:
    (version, tag, prerelease, archive asset, checksum asset)."""
    try:
        with get(f'{api}/releases?per_page=30', api) as r:
            releases = json.load(r)
    except OSError as e:
        raise SystemExit(f'the releases page could not be read: {e}')
    best = None
    for release in releases:
        if release.get('draft') or (release.get('prerelease') and not prerelease):
            continue
        key = version_key(release.get('tag_name', ''))
        assets = {a['name']: a for a in release.get('assets', [])}
        archive = next((a for n, a in assets.items() if n.endswith(SUFFIX)), None)
        if key is None or archive is None or archive['name'] + '.sha256' not in assets:
            continue
        if best is None or key > best[0]:
            best = (key, release['tag_name'], bool(release.get('prerelease')), archive,
                    assets[archive['name'] + '.sha256'])
    if best is None:
        raise SystemExit('no release has an archive for this system yet')
    return best[1].lstrip('v'), best[1], best[2], best[3], best[4]


def check(args):
    version, tag, pre, archive, _ = newest(args.api, args.prerelease)
    current = version_key(args.current) if args.current else None
    newer = current is None or version_key(version) > current
    event('latest', version=version, tag=tag, prerelease=pre, newer=newer,
          asset=archive['name'], size=archive.get('size', 0))
    print(f'{version} is the newest release' + (
        f'; this is {args.current}' if args.current else '') + (
        '' if newer else ' (up to date)'))


def download(url, dest, api, total):
    done, last = 0, -1
    h = hashlib.sha256()
    with get(url, api) as r, open(dest, 'wb') as f:
        while True:
            block = r.read(1 << 20)
            if not block:
                break
            done += len(block)
            if done > max(total, 1) * 2 or done > MAX_BYTES:
                raise SystemExit('the download is larger than the release says; stopped')
            f.write(block)
            h.update(block)
            step = done * 50 // total if total else done >> 24
            if step != last:
                last = step
                event('download', done=done, total=total)
    return h.hexdigest()


def inside(root, name):
    """`name` as a path under `root`; None when it would leave it."""
    if not name or name.startswith(('/', '\\')) or re.match(r'^[A-Za-z]:', name):
        return None
    path = (root / name).resolve()
    return path if path == root or root in path.parents else None


def unpack(archive, into):
    """Unpack into the new folder `into`, refusing any member that would be
    written outside it or is a link, device or other special file."""
    into = into.resolve()
    if archive.name.endswith('.zip'):
        with zipfile.ZipFile(archive) as z:
            for info in z.infolist():
                if inside(into, info.filename) is None:
                    raise SystemExit(f'the archive holds an unsafe path: {info.filename}')
            z.extractall(into)
        return
    with tarfile.open(archive) as t:
        members = t.getmembers()
        for m in members:
            if inside(into, m.name) is None or not (m.isfile() or m.isdir()):
                raise SystemExit(f'the archive holds an unsafe member: {m.name}')
        for m in members:
            t.extract(m, into, set_attrs=True, **(
                {'filter': 'data'} if hasattr(tarfile, 'data_filter') else {}))


def fetch(args):
    into = Path(args.into).resolve()
    if not into.is_dir():
        raise SystemExit(f'{into} is not a folder')
    version, tag, _, archive, checksum = newest(args.api, args.prerelease)
    name = archive['name'][:-len('.zip' if WINDOWS else '.tar.gz')]
    folder = into / name
    if folder.exists():
        if not (folder / LAUNCHER).is_file():
            raise SystemExit(f'{folder} exists and holds no launcher; move it away first')
        print(f'{folder} is already there; nothing downloaded')
        event('unpacked', version=version, folder=str(folder), launcher=str(folder / LAUNCHER),
              fresh=False)
        return
    work = into / f'.update-{tag}.partial'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir()
    try:
        print(f'downloading {archive["name"]}...', flush=True)
        with get(checksum['browser_download_url'], args.api) as r:
            words = r.read(4096).decode('ascii', 'replace').split()
        if not words or not re.fullmatch(r'[0-9a-f]{64}', words[0]):
            raise SystemExit('the release checksum is not a SHA-256')
        file = work / archive['name']
        digest = download(archive['browser_download_url'], file, args.api, archive.get('size', 0))
        if digest != words[0]:
            raise SystemExit('the download does not match the release checksum; nothing was unpacked')
        print('unpacking...', flush=True)
        event('unpacking')
        unpack(file, work / 'tree')
        top = work / 'tree' / name
        if not (top / LAUNCHER).is_file() or not (top / 'RELEASE.json').is_file():
            raise SystemExit('the archive is not a release folder')
        os.replace(top, folder)
    except OSError as e:
        raise SystemExit(f'the update could not be fetched: {e}')
    finally:
        shutil.rmtree(work, ignore_errors=True)
    print(f'{version} is in {folder}')
    event('unpacked', version=version, folder=str(folder), launcher=str(folder / LAUNCHER),
          fresh=True)


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('--api', default=API, help=argparse.SUPPRESS)
    sub = p.add_subparsers(dest='command', required=True)
    c = sub.add_parser('check')
    c.add_argument('--current')
    c.add_argument('--prerelease', action='store_true')
    c.set_defaults(run=check)
    f = sub.add_parser('fetch')
    f.add_argument('--into', required=True)
    f.add_argument('--prerelease', action='store_true')
    f.set_defaults(run=fetch)
    args = p.parse_args(argv)
    args.api = args.api.rstrip('/')
    args.run(args)


if __name__ == '__main__':
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(130)
