#!/usr/bin/env python3
"""Cross-check literal public appearance leads against owned PC model tables.

Never executes Lua, imports reference code, changes coverage, or verifies an
item/model join. Reports empty placeholders separately from model ordinal zero.
References and reports stay outside the distributable content catalog.
"""
import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import struct

CLIENT_SHA = '3da0a1e0dc897294880c0a4bf9ea0e9c580786b2d05698290e588c761a802835'
SLOTS = {'head': 1, 'body': 2, 'hands': 3, 'legs': 4, 'feet': 5,
         'main': 6, 'sub': 7, 'ranged': 8}
EQUIP = ['main', 'sub', 'ranged', 'ammo', 'head', 'body', 'hands', 'legs',
         'feet', 'neck', 'waist', 'ear-left', 'ear-right', 'ring-left',
         'ring-right', 'back']
ROW = re.compile(r'''models\.(\w+)\[(\d+|"None")\]\s*=\s*\{\s*name\s*=\s*"([^"\\]*)"\s*,\s*(?:enl\s*=\s*"[^"\\]*"\s*,\s*)?model\s*=\s*(\d+|' ')\s*\}\s*(?:--.*)?''')


def digest(data):
    return hashlib.sha256(data).hexdigest()


def literals(data, slot):
    """Deliberately narrow data grammar: reject expressions and duplicate IDs."""
    if len(data) > 5 * 1024 * 1024:
        raise ValueError('Reference table exceeds bound')
    result = {}
    for line_number, line in enumerate(data.decode('utf-8-sig').splitlines(), 1):
        line = line.strip()
        if not line.startswith('models.') or '[' not in line:
            continue
        if any(line.startswith(f'models.{slot}["{key}"]') for key in ('Unknown', 'Unused', 'Blanks')):
            continue
        match = ROW.fullmatch(line)
        if not match or match[1] != slot:
            raise ValueError(f'Unsupported literal reference row {slot}:{line_number}')
        key = None if match[2] == '"None"' else int(match[2])
        value = None if match[4] == "' '" else int(match[4])
        if key in result or (value is not None and not 0 <= value <= 65535) or (key is not None and not 0 < key <= 0xffffffff):
            raise ValueError(f'Duplicate/out-of-range reference row {slot}:{line_number}')
        result[key] = (value, match[3], line_number)
    if None not in result or result[None][0] is None or len(result) < 2:
        raise ValueError(f'Missing explicit empty entry or item records: {slot}')
    return result


def read_owned(root, relative, limit=8 * 1024 * 1024):
    path = root / relative
    if path.resolve(strict=True) != path or not path.is_file():
        raise ValueError('Owned evidence cannot follow symlinks')
    with path.open('rb') as stream:
        data = stream.read(limit + 1)
    if len(data) > limit:
        raise ValueError('Owned source exceeds bound')
    return data


def audit(root, requirements, reference, viewer=None):
    sources = {}

    def owned(path):
        data = read_owned(root, path)
        sources[('owned', path)] = (len(data), digest(data))
        return data

    dll = owned('FFXiMain.dll')
    if digest(dll) != CLIENT_SHA or len(dll) != 2869840:
        raise ValueError('Unsupported owned client revision')
    tables = []
    for n in range(1, 10):
        folder, suffix = ('', '') if n == 1 else (f'ROM{n}/', str(n))
        fpath, vpath = f'{folder}FTABLE{suffix}.DAT', f'{folder}VTABLE{suffix}.DAT'
        if not (root / fpath).exists():
            continue
        ft, vt = owned(fpath), owned(vpath)
        if len(ft) != 2 * len(vt):
            raise ValueError('Invalid owned file table extent')
        tables.append((n, ft, vt))

    def resolve(file_id):
        matches = [(n, struct.unpack_from('<H', ft, file_id * 2)[0])
                   for n, ft, vt in tables if file_id < len(vt) and vt[file_id] == n]
        if not matches:
            return None
        if len(matches) != 1:
            raise ValueError('Ambiguous owned file table resolution')
        n, physical = matches[0]
        return f'{"ROM" if n == 1 else f"ROM{n}"}/{physical // 128}/{physical % 128}.DAT'

    refs = {}
    for slot in SLOTS:
        path = reference / f'{slot}.lua'
        data = path.read_bytes()
        refs[slot] = literals(data, slot)
        sources[('external-lead-only', str(path))] = (len(data), digest(data))
    viewer_rows = {}
    if viewer is not None:
        with viewer.open('rb') as stream:
            data = stream.read(16 * 1024 * 1024 + 1)
        if len(data) > 16 * 1024 * 1024:
            raise ValueError('Viewer reference exceeds bound')
        sources[('external-name-lead-only', str(viewer))] = (len(data), digest(data))
        for race in json.loads(data)['races']:
            body = race.get('lookRace')
            if body in (5, 6, 7, 8):
                if body in viewer_rows:
                    raise ValueError('Duplicate viewer body')
                viewer_rows[body] = race['slots']

    def model_source(body, slot, ordinal):
        if slot not in SLOTS or type(ordinal) is not int or not 0 <= ordinal <= 4095:
            return None, None
        # Five groups in this pinned revision; reserved groups consume ordinals.
        at = 0x34df8 + (body - 5) * 0x168 + SLOTS[slot] * 40
        first = 0
        for group in range(5):
            base, count = struct.unpack_from('<II', dll, at + group * 8)
            if first <= ordinal < first + count:
                file_id = base + ordinal - first if base else None
                return file_id, resolve(file_id) if file_id is not None else None
            first += count
        return None, None

    cross = io.StringIO()
    cross_writer = csv.writer(cross, delimiter='\t', lineterminator='\n')
    cross_writer.writerow(['body', 'item', 'item_label', 'slot', 'viewer_ordinal', 'viewer_file_id',
                           'viewer_paths', 'owned_file_id', 'owned_path', 'owned_sha256',
                           'viewer_status', 'dressup_relation', 'join_status'])
    scope_data = requirements.read_bytes()
    sources[('requirements', str(requirements))] = (len(scope_data), digest(scope_data))
    result = io.StringIO()
    writer = csv.writer(result, delimiter='\t', lineterminator='\n')
    writer.writerow(['body', 'item', 'item_label', 'equip_slot', 'model_slot', 'encoded_model',
                     'model_ordinal', 'reference_line', 'reference_label', 'name_match',
                     'file_id', 'path', 'bytes', 'sha256', 'candidate_status', 'join_status'])
    seen = set()
    for row in csv.DictReader(io.StringIO(scope_data.decode()), delimiter='\t'):
        if row['origin'] == 'authored':
            continue
        body, item, slots = int(row['body']), int(row['item']), int(row['slots'], 16)
        if row['origin'] != 'owned-item' or body not in (5, 6, 7, 8) or (body, item) in seen or not 0 < slots <= 65535:
            raise ValueError('Invalid/duplicate retail requirement')
        seen.add((body, item))
        for index, slot in enumerate(EQUIP):
            if slots & (1 << index) == 0:
                continue
            prefix = [body, item, row['label'], slot, SLOTS.get(slot, '')]
            lead = refs.get(slot, {}).get(item)
            if viewer is not None:
                models = viewer_rows.get(body, {}).get('range' if slot == 'ranged' else slot, [])
                matches = [m for m in models if m['label'].casefold() == row['label'].casefold()]
                cp = [body, item, row['label'], slot]
                if len(matches) != 1:
                    status = 'missing-body-row' if body not in viewer_rows else ('no-exact-label' if not matches else 'ambiguous-label')
                    cross_writer.writerow(cp + [''] * 6 + [status, '', 'unverified'])
                else:
                    match = matches[0]
                    mid = match.get('mid')
                    file_id, path = model_source(body, slot, mid)
                    paths = [p.replace('\\', '/') for p in match['paths']]
                    if path is not None and ('owned', path) not in sources:
                        owned(path)
                    sha = sources.get(('owned', path), ('', ''))[1]
                    status = 'owned-path-or-id-mismatch'
                    if path is not None and paths == [path]:
                        if file_id == match.get('fileId'):
                            status = 'owned-path-agrees'
                        elif type(match.get('fileId')) is int and match['fileId'] >= 0 and resolve(match['fileId']) == path:
                            status = 'owned-path-agrees-file-id-alias'
                    relation = 'no-item-reference' if lead is None else (
                        'empty-item-reference' if lead[0] == refs[slot][None][0] else (
                            'ordinal-agrees' if lead[0] is not None and lead[0] & 4095 == mid else 'ordinal-conflict'))
                    cross_writer.writerow(cp + [mid, match.get('fileId'), '|'.join(paths), file_id, path, sha, status, relation, 'unverified'])
            if lead is None:
                writer.writerow(prefix + [''] * 9 + ['no-reference-row', 'unverified'])
                continue
            encoded, label, line = lead
            ordinal = encoded & 4095 if encoded is not None else None
            prefix += [encoded, ordinal, line, label, str(label.casefold() == row['label'].casefold()).lower()]
            if encoded is None or encoded >> 12 != SLOTS[slot]:
                writer.writerow(prefix + [''] * 4 + ['wrong-encoded-slot', 'unverified'])
                continue
            if encoded == refs[slot][None][0]:
                writer.writerow(prefix + [''] * 4 + ['matches-explicit-empty-placeholder', 'unverified'])
                continue
            file_id, path = model_source(body, slot, ordinal)
            if path is None:
                writer.writerow(prefix + [file_id or '', '', '', '', 'unresolved-owned-model', 'unverified'])
                continue
            if ('owned', path) not in sources:
                owned(path)
            size, sha = sources['owned', path]
            writer.writerow(prefix + [file_id, path, size, sha, 'owned-model-candidate', 'unverified'])
    if not seen:
        raise ValueError('Empty retail requirement set')
    source_text = io.StringIO()
    writer = csv.writer(source_text, delimiter='\t', lineterminator='\n')
    writer.writerow(['kind', 'path', 'bytes', 'sha256'])
    for (kind, path), (size, sha) in sorted(sources.items()):
        writer.writerow([kind, path, size, sha])
    return {'candidates.tsv': result.getvalue(), 'sources.tsv': source_text.getvalue(),
            'viewer-cross-check.tsv': cross.getvalue()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('owned_root', type=Path)
    parser.add_argument('requirements', type=Path)
    parser.add_argument('reference_directory', type=Path)
    parser.add_argument('new_output_directory', type=Path)
    parser.add_argument('--viewer-list', type=Path)
    args = parser.parse_args()
    root = args.owned_root.resolve(strict=True)
    output = args.new_output_directory.absolute()
    if output.parent.resolve(strict=True).is_relative_to(root):
        parser.error('Evidence output must be outside the owned installation')
    reports = audit(root, args.requirements, args.reference_directory, args.viewer_list)
    output.mkdir()
    for name, text in reports.items():
        with (output / name).open('x') as stream:
            stream.write(text)
    print('Retail candidate audit written. Every item/model join remains explicitly unverified.')


if __name__ == '__main__':
    main()
