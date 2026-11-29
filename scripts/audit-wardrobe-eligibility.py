#!/usr/bin/env python3
"""Join generated wardrobe requirements to bounded owned EN/JP equipment records.

Read-only source access; exclusive new evidence output. Model and visibility
joins remain unresolved. This does not modify item rules or admit a body.
"""
import argparse
import csv
import hashlib
import io
from pathlib import Path
import struct


def audit(root, scope):
    pairs = []
    for number in range(1, 10):
        folder = root if number == 1 else root / f'ROM{number}'
        suffix = '' if number == 1 else str(number)
        fpath, vpath = folder / f'FTABLE{suffix}.DAT', folder / f'VTABLE{suffix}.DAT'
        if not fpath.exists():
            continue
        ft, vt = fpath.read_bytes(), vpath.read_bytes()
        if len(ft) != 2 * len(vt):
            raise ValueError('Invalid file-table pair')
        pairs.append((number, ft, vt))

    def resolve(slot):
        hits = [(n, struct.unpack_from('<H', ft, 2 * slot)[0])
                for n, ft, vt in pairs if slot < len(vt) and vt[slot] == n]
        if len(hits) != 1:
            raise ValueError(f'Ambiguous/unowned item table {slot}')
        pack, physical = hits[0]
        return f'{"ROM" if pack == 1 else f"ROM{pack}"}/{physical // 128}/{physical % 128}.DAT'

    result = io.StringIO()
    writer = csv.writer(result, delimiter='\t', lineterminator='\n')
    writer.writerow(['body', 'item', 'race_status', 'source_race_mask', 'source_level',
                     'source_slots', 'source_jobs', 'english_path', 'japanese_path',
                     'record_offset', 'english_record_sha256', 'japanese_record_sha256'])
    cache = {}
    rows = list(csv.DictReader(scope.open(), delimiter='\t'))
    seen = set()
    for row in rows:
        body, item = int(row['body']), int(row['item'])
        if body not in (5, 6, 7, 8) or (body, item) in seen:
            raise ValueError('Invalid/duplicate body-item requirement')
        seen.add((body, item))
        if row['origin'] == 'authored':
            if not 40000 <= item <= 40041:
                raise ValueError('Unknown authored equipment identity')
            writer.writerow([body, item, 'authored-policy-required'] + [''] * 9)
            continue
        if row['origin'] != 'owned-item':
            raise ValueError('Unknown item origin')
        if item not in cache:
            if 10240 <= item < 16384:
                slots, base = (76, 7), 10240
            elif 16384 <= item < 23040:
                slots, base = (75, 6), 16384
            else:
                raise ValueError(f'Unsupported owned equipment record {item}')
            offset = (item - base) * 3072
            records, paths = [], [resolve(slot) for slot in slots]
            for path in paths:
                with (root / path).open('rb') as stream:
                    stream.seek(offset)
                    record = stream.read(3072)
                if len(record) != 3072:
                    raise ValueError(f'Truncated equipment record {item}')
                records.append(record)
            normalized = [bytes((v >> 5) | ((v << 3) & 255) for v in r[:24]) for r in records]
            if normalized[0] != normalized[1] or struct.unpack_from('<I', normalized[0])[0] != item:
                raise ValueError(f'Localized equipment header mismatch {item}')
            level, equip_slots, races, jobs = struct.unpack_from('<HHHI', normalized[0], 14)
            cache[item] = (races, level, equip_slots, jobs, paths, offset,
                           [hashlib.sha256(r).hexdigest() for r in records])
        races, level, equip_slots, jobs, paths, offset, hashes = cache[item]
        if int(row['slots'], 16) & ~equip_slots or int(row['jobs'], 16) != jobs & 0x7e:
            raise ValueError(f'Catalog equipment mask disagreement {item}')
        writer.writerow([body, item, 'eligible' if races & (1 << body) else 'ineligible',
                         f'{races:04x}', level, f'{equip_slots:04x}', f'{jobs:08x}',
                         *paths, offset, *hashes])
    if not rows:
        raise ValueError('Empty wardrobe requirements')
    return result.getvalue(), len(cache), len(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('owned_root', type=Path)
    parser.add_argument('requirements', type=Path)
    parser.add_argument('new_output', type=Path)
    args = parser.parse_args()
    root = args.owned_root.resolve(strict=True)
    output = args.new_output.absolute()
    if output.parent.resolve(strict=True).is_relative_to(root):
        parser.error('Evidence output must be outside the owned installation')
    text, items, rows = audit(root, args.requirements)
    with output.open('x') as stream:
        stream.write(text)
    print(f'PASS {items} owned bilingual item headers, {rows} body-item scope rows; authored policy and visual joins remain explicit.')


if __name__ == '__main__':
    main()
