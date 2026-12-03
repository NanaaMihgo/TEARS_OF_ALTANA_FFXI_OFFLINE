#!/usr/bin/env python3
"""Generate the field masters' pet rows from LandSandBoat's data tables.

The engine places LandSandBoat's field monsters (content/npc/field-spawns.tsv).
LandSandBoat's sql/mob_pets.sql (retired upstream in October 2025; read it at
commit a1f2e77d54bb319d277a745476b9a6e031594714, as content/lsb/mob-pets.tsv
says) names each master and its pet's id offset. This tool writes, for each
field master the engine places, the generated block of three tables:

* crates/world-core/content/lsb/mob-pets.tsv: the master, its pet, the pet's
  fate and the master's call rule (by the master's main job);
* crates/world-core/content/lsb/quest-spawns.tsv: the pet as a `pet` quest
  monster (LandSandBoat's spawn point, level range and pool look);
* crates/asset-cache/src/monster_models.tsv: the pet's `entity:` look row,
  the rig of a row of the table on the same look model.

It reads the LandSandBoat checkout given by --lsb (sql/mob_pets.sql,
mob_spawn_points.sql, mob_groups.sql, mob_pools.sql, mob_spell_lists.sql,
zone_settings.sql and the masters' scripts under
scripts/zones/) and the repository given by --repo (default: this script's
checkout). It never reads the game install, and it writes only to a new
output folder (--out) or checks the committed blocks (--check).

  python3 scripts/field-pets.py --lsb /path/to/lsb-a1f2e77d --out DIR
  python3 scripts/field-pets.py --lsb /path/to/lsb-a1f2e77d --check

--out writes the three tables with their generated blocks replaced and
report.txt (the masters left out, and why); copy the tables into the tree.
--check exits 1 when a committed block differs from what the tool makes.
"""
import argparse
import os
import re
import sys
from pathlib import Path

BEGIN = '# BEGIN field-pets (scripts/field-pets.py writes this block; do not edit it by hand)'
END = '# END field-pets'

MOB_PETS = Path('crates/world-core/content/lsb/mob-pets.tsv')
QUEST_SPAWNS = Path('crates/world-core/content/lsb/quest-spawns.tsv')
MONSTER_MODELS = Path('crates/asset-cache/src/monster_models.tsv')
FIELD_SPAWNS = Path('crates/world-core/content/npc/field-spawns.tsv')
FISHING_MOBS = Path('crates/world-core/content/lsb/fishing-mobs.tsv')
PLANS = Path('scripts/game-recipe/world')

# The area bound (world_core::area::MAX_ACTORS) and the room kept free for
# what the engine adds beside an area's population, plan, field spawns and
# quest monsters (the field spawn tests keep 16).
MAX_ACTORS = 512
MARGIN = 16

BST, DRG, SMN = 9, 14, 15
# The main jobs' call rules (ENGINE-AUTHORED timings from LandSandBoat's
# behaviour; see content/lsb/mob-pets.tsv): a beastmaster's Call Beast as it
# engages and again 70 seconds after while its pet is not up; a summoner's
# summoning spell likewise (its magic cool-down, 70 seconds; it casts only
# while it has no pet); a dragoon's Call Wyvern once a fight, 2 seconds in at
# the earliest, once it is at half its HP or below.
CALLS = {BST: ('stays', '0/70'), SMN: ('falls', '0/70'), DRG: ('stays', '2/-@50')}
# Summoning spells (spell_list ids): the avatars and the elemental spirits.
SUMMONS = set(range(288, 308)) | {355}

INSERT = re.compile(r"^INSERT INTO `(\w+)` VALUES \((.*)\);")
FIELD = re.compile(r"'((?:[^'\\]|\\.)*)'|([^,]+)")


def sql_rows(path, table):
    """The value rows of `table`'s INSERT lines in `path` (strings unescaped)."""
    out = []
    with open(path, encoding='utf-8') as f:
        for line in f:
            m = INSERT.match(line)
            if not m or m.group(1) != table:
                continue
            row = []
            for q, plain in FIELD.findall(m.group(2)):
                row.append(re.sub(r"\\(.)", r"\1", q) if plain == '' else plain.strip())
            out.append(row)
    return out


def table_lines(path):
    with open(path, encoding='utf-8') as f:
        return f.read().split('\n')


def split_block(lines, path):
    """(before, block, after) of a table's generated block; an absent block
    is empty, placed at the end."""
    if BEGIN not in lines:
        tail = len(lines) - 1 if lines and lines[-1] == '' else len(lines)
        return lines[:tail], [], lines[tail:]
    b = lines.index(BEGIN)
    if END not in lines[b:]:
        raise SystemExit(f'{path}: {BEGIN!r} without {END!r}')
    e = lines.index(END, b)
    return lines[:b], lines[b + 1:e], lines[e + 1:]


def data_rows(lines):
    return [l.split('\t') for l in lines if l and not l.startswith('#')]


class Lsb:
    def __init__(self, root):
        sql = root / 'sql'
        self.pets = [(int(r[0]), int(r[1]), int(r[2])) for r in sql_rows(sql / 'mob_pets.sql', 'mob_pets')]
        self.spawns = {int(r[0]): r for r in sql_rows(sql / 'mob_spawn_points.sql', 'mob_spawn_points')}
        self.groups = {(int(r[2]), int(r[0])): r for r in sql_rows(sql / 'mob_groups.sql', 'mob_groups')}
        self.pools = {int(r[0]): r for r in sql_rows(sql / 'mob_pools.sql', 'mob_pools')}
        self.spell_lists = {}
        for r in sql_rows(sql / 'mob_spell_lists.sql', 'mob_spell_lists'):
            self.spell_lists.setdefault(int(r[1]), set()).add(int(r[2]))
        self.zone_names = {int(r[0]): r[4].replace('_', ' ') for r in sql_rows(sql / 'zone_settings.sql', 'zone_settings')}
        self.scripts = root / 'scripts' / 'zones'
        self.dirs = {}
        if self.scripts.is_dir():
            for d in self.scripts.iterdir():
                self.dirs[re.sub(r'[^A-Z0-9]', '', d.name.upper())] = d.name

    def pool(self, mob):
        """The pool of spawn `mob` (its group's, in the id's zone)."""
        s = self.spawns.get(mob)
        if s is None:
            return None, None
        g = self.groups.get(((mob >> 12) & 0xfff, int(s[3])))
        if g is None:
            return None, None
        return g, self.pools.get(int(g[1]))

    def script(self, mob):
        """The text of spawn `mob`'s script, or ''."""
        s = self.spawns.get(mob)
        name = self.zone_names.get((mob >> 12) & 0xfff, '')
        d = self.dirs.get(re.sub(r'[^A-Z0-9]', '', name.upper()))
        if s is None or d is None:
            return ''
        p = self.scripts / d / 'mobs' / f'{s[1]}.lua'
        return p.read_text(encoding='utf-8') if p.is_file() else ''


def look(pool):
    """A pool's look model (the client model id of its modelid record)."""
    raw = pool[4]
    if raw.startswith('0x'):
        b = bytes.fromhex(raw[2:])
    else:
        b = raw.encode('latin-1')
    return b[2] | b[3] << 8 if len(b) >= 4 and b[0] == 0 else None


def plan_actors(repo):
    """Each area ordinal's authored population size (its plan's actor rows)."""
    out = {}
    for p in sorted((repo / PLANS).glob('*.area-plan')):
        ordinal, count = None, 0
        for line in p.read_text(encoding='utf-8').split('\n'):
            f = line.split()
            if not f or line.startswith('#'):
                continue
            if f[0] == 'ordinal' and len(f) == 2:
                ordinal = int(f[1])
            elif len(f) >= 7:
                count += 1
        if ordinal is not None:
            out[ordinal] = out.get(ordinal, 0) + count
    return out


def generate(lsb, repo):
    """(mob-pets block, quest-spawns block, monster-models block, report)."""
    field = {}
    for f in data_rows(table_lines(repo / FIELD_SPAWNS)):
        if len(f) >= 4 and f[1].startswith('0x'):
            field[int(f[1], 16)] = f
    mp_before, _, mp_after = split_block(table_lines(repo / MOB_PETS), MOB_PETS)
    qs_before, _, qs_after = split_block(table_lines(repo / QUEST_SPAWNS), QUEST_SPAWNS)
    mm_before, _, mm_after = split_block(table_lines(repo / MONSTER_MODELS), MONSTER_MODELS)
    held_masters = {int(r[0], 16) for r in data_rows(mp_before + mp_after) if len(r) == 4}
    held_monsters = {int(r[1]) for r in data_rows(qs_before + qs_after)}
    quest_per_zone = {}
    for r in data_rows(qs_before + qs_after):
        quest_per_zone[int(r[0])] = quest_per_zone.get(int(r[0]), 0) + 1
    for r in data_rows(table_lines(repo / FISHING_MOBS)):
        if len(r) > 2 and r[0].isdigit():
            quest_per_zone[int(r[0])] = quest_per_zone.get(int(r[0]), 0) + 1
    models = [l.split('\t') for l in mm_before + mm_after if l and not l.startswith('#')]
    rig = {}
    for r in sorted(models, key=lambda r: r[0]):
        if r[0].startswith('entity:') or r[2] == '-':
            continue
        if r[4].split('+')[0] in ('owned-interactable', 'owned-npc', 'owned-mammet', 'cache'):
            continue
        rig.setdefault(int(r[2]), r)
    field_per_zone = {}
    for i in field:
        z = (i >> 12) & 0xfff
        field_per_zone[z] = field_per_zone.get(z, 0) + 1
    plans = plan_actors(repo)

    left = []  # (master, reason)
    chosen = []  # (zone, master, pet, fate, call, spawn row, model row, master name)
    for master, offset, job in sorted(lsb.pets):
        pet = master + offset
        if master in held_masters or master not in field:
            continue
        name = field[master][3]
        why = None
        group, pool = lsb.pool(master)
        script = lsb.script(master)
        pg, pp = lsb.pool(pet)
        if master not in lsb.spawns or lsb.spawns[master][2] != name:
            why = 'its LandSandBoat spawn is not the field spawn of its id (the ids moved)'
        elif job not in CALLS:
            why = f'main job {job} calls no pet'
        elif pool is None or int(pool[5]) != job:
            why = 'its pool is not of the pet\'s job'
        elif job == SMN and not lsb.spell_lists.get(int(pool[21]), set()) & SUMMONS:
            why = 'summoner with no summoning spell (LandSandBoat never calls its pet)'
        elif job == DRG and ("mixins/job_special'" not in script or
                             ('jobSpecial.config' in script and 'CALL_WYVERN' not in script)):
            why = 'dragoon without the job_special mixin (LandSandBoat never calls its wyvern)'
        elif pet in field:
            why = 'its pet is a field spawn the engine places'
        elif pet in held_monsters:
            why = 'its pet is a quest monster already'
        elif pet not in lsb.spawns or pp is None:
            why = 'its pet has no spawn row'
        else:
            lo, hi = int(pg[9]), int(pg[10])
            model = look(pp)
            if not (0 < lo <= hi <= 120):
                why = f'its pet\'s levels {lo}-{hi}'
            elif model is None or model not in rig:
                why = f'its pet\'s look {model} has no rig in the monster model table'
        if why:
            left.append((master, name, why))
            continue
        s = lsb.spawns[pet]
        fate, call = CALLS[job]
        chosen.append(((master >> 12) & 0xfff, master, pet, fate, call, s, pg, rig[look(pp)], name))

    # The area bound: an area's plan, its field spawns, its quest monsters
    # and the pets it gains stay within MAX_ACTORS - MARGIN.
    kept = []
    per_zone = {}
    for c in chosen:
        per_zone.setdefault(c[0], []).append(c)
    for zone, rows in sorted(per_zone.items()):
        base = plans.get(zone, 0) + field_per_zone.get(zone, 0) + quest_per_zone.get(zone, 0)
        room = MAX_ACTORS - MARGIN - base
        if zone not in plans:
            for c in rows:
                left.append((c[1], c[8], 'its area has no plan'))
            continue
        for i, c in enumerate(rows):
            if i < room:
                kept.append(c)
            else:
                left.append((c[1], c[8], f'area {zone} would pass its actor bound'))

    mp, qs, mm = [], [], []
    zone = None
    for z, master, pet, fate, call, s, pg, row, name in kept:
        zname = lsb.zone_names.get(z, f'zone {z}')
        if z != zone:
            mp.append(f'# {zname} ({z}).')
            zone = z
        mp.append(f'{master:08x}\t{pet:08x}\t{fate}\t{call}')
        x, y, zz = (float(s[4]), float(s[5]), float(s[6]))
        qs.append(f'{z}\t{pet}\t{s[2]}\t{x:.3f}\t{y:.3f}\t{zz:.3f}\t{pg[9]}\t{pg[10]}\t{row[2]}\tpet\ttroop')
        rest = '\t'.join(row[1:8])
        mm.append(f'entity:{pet:08x}\t{rest}\t{s[2]}, {name}\'s pet in {zname} '
                  f'(world_core::monster_pets, scripts/field-pets.py); LandSandBoat pool look '
                  f'model {row[2]} (the rig of row {row[0]})')
    report = [f'{len(kept)} field masters carried, {len(left)} left out']
    for master, name, why in sorted(left):
        report.append(f'{master:08x}\t{name}\t{why}')
    tables = {
        MOB_PETS: (mp_before, mp, mp_after),
        QUEST_SPAWNS: (qs_before, qs, qs_after),
        MONSTER_MODELS: (mm_before, mm, mm_after),
    }
    return tables, report


def joined(before, block, after):
    return '\n'.join(before + [BEGIN] + block + [END] + after) + ('' if after and after[-1] == '' else '\n')


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('--lsb', required=True, type=Path, help='LandSandBoat checkout at a1f2e77d (sql/, scripts/)')
    p.add_argument('--repo', type=Path, default=Path(__file__).resolve().parent.parent)
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument('--out', type=Path, help='a new folder for the tables and report.txt')
    g.add_argument('--check', action='store_true', help='compare the committed blocks')
    a = p.parse_args(argv)
    tables, report = generate(Lsb(a.lsb), a.repo)
    if a.check:
        bad = 0
        for path, (before, block, after) in tables.items():
            _, held, _ = split_block(table_lines(a.repo / path), path)
            if held != block:
                print(f'DIFFERS {path}: {len(held)} committed lines, {len(block)} generated')
                bad += 1
        print(report[0])
        if bad:
            return 1
        print('PASS the generated blocks match the committed tables')
        return 0
    try:
        a.out.mkdir(parents=True)
    except FileExistsError:
        raise SystemExit(f'{a.out}: must be a new folder')
    for path, parts in tables.items():
        (a.out / path.name).write_text(joined(*parts), encoding='utf-8', newline='\n')
    (a.out / 'report.txt').write_text('\n'.join(report) + '\n', encoding='utf-8', newline='\n')
    print(report[0])
    print(f'wrote {a.out}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
