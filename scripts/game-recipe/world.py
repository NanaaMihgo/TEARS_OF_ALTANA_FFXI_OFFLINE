# World group: the area catalog, its row files, connections, creature rigs and
# registries (loaded by scripts/build-game.py; contract in WORLD-STEPS.md).
#
#   world:areas   copies the catalog text from scripts/game-recipe/world/ into the
#                 package root: world.areas, rank-ten.connections, jungle.connections.
#   world:rigs    bakes the catalog's creature rigs from the install by their keys
#                 (world-rigs.tsv, `bake_rigs bake`) into models/ and rigs.keys (what
#                 each key gave on this install), and writes every <area>.creatures
#                 registry the catalog names from world-creatures.tsv: the header, then
#                 one `<fingerprint>\t<path>` row per rig, sorted by fingerprint (a rig
#                 this install gave another fingerprint than the recorded one adds
#                 `\t<recorded>`, by which the game's tables still find it). A
#                 world-creatures.tsv row names its rig by key: a world rig's
#                 fingerprint and path come from rigs.keys, an event rig's
#                 (events/creatures/<file>) from the events group's registry. The
#                 committed fingerprints are the reference install's; a patched model
#                 file gives another, and the rig is still baked and registered.
#   world:<bundle> one step per zone bundle (world-bundles.tsv: the zone file and
#                 the bake steps); its intermediates live under
#                 DIR/.build/intermediate/bundles/<bundle>/ and are removed when it ends.
#   world:bundles done when every bundle step is.
#   world:<area>  one step per catalog row (named after its .area file): bakes the
#                 row's .area, .objective, .presentation, .loot and .shop from their
#                 text plans (world/<file>-plan; `world_plan bake`), the install's name
#                 tables, the row's bundle and the rigs its registry names. The plans
#                 hold only authored fields (asset_cache::world_plan).
#   world:catalog the step other groups depend on: done when all of the above are.
#
# The set (SET, from build-game.py --set): `full` builds every catalog row and
# bundle. `starter` (EXPERIMENTAL) builds only the rows and bundles
# starter.areas names; world:areas then writes the catalog filtered to them
# and world.pending, one `name<TAB>ordinal` row per row left out. Every
# world:<bundle>, world:<area> and world:rigs step is the same in both sets
# (same key, same bytes); only world:areas, world:bundles and world:catalog
# differ, and the steps that read the catalog.

WORLD = RECIPE / 'world'


def _table(name):
    rows = []
    for line in recipe_lines(name):
        fields = line.split('\t')
        if fields[0] in ('registry', 'identity', 'fingerprint'):
            continue  # header row
        rows.append(fields)
    return rows


def _catalog_rows():
    lines = (WORLD / 'world.areas').read_text(encoding='utf-8').splitlines()
    if lines[0] != 'FFXI_AREAS_V1':
        raise SystemExit('world/world.areas: expected FFXI_AREAS_V1')
    return [l.split('\t') for l in lines[1:] if l and not l.startswith('#')]


# The catalog text the package carries as it is; every other row file is baked
# from its plan.
TEXT_FILES = ['world.areas', 'jungle.connections', 'rank-ten.connections']
ROW_FILES = (2, 3, 4, 5, 6)   # catalog columns: area, objective, presentation, loot, shop


def _plan(name):
    return WORLD / f'{name}-plan'


def _rig_keys():
    """{rig key: the reference install's fingerprint}: a world-rigs.tsv row by
    `<source>@<export>` (asset_cache::rig_recipe::Row::key), an
    event-creatures.tsv row by `events/creatures/<file>`."""
    keys = {f'{r[2]}@{r[3]}': r[0] for r in _table('world-rigs.tsv')}
    for r in _table('event-creatures.tsv'):
        keys[f'events/creatures/{r[1]}'] = r[0]
    return keys


RIG_KEYS = _rig_keys()


def _registries():
    """{registry file: [rig key]} in the reference install's fingerprint
    order, checked against the catalog and the rig tables."""
    named = {r[7] for r in _catalog_rows() if len(r) > 7 and r[7] != '-'}
    out = {}
    for row in _table('world-creatures.tsv'):
        if len(row) != 3:
            raise SystemExit(f'world-creatures.tsv: expected registry, fingerprint, rig: {row}')
        registry, fingerprint, key = row
        if key not in RIG_KEYS:
            raise SystemExit(f'world-creatures.tsv: {registry} names rig {key}, '
                             'which neither world-rigs.tsv nor event-creatures.tsv provides')
        if RIG_KEYS[key] != fingerprint:
            raise SystemExit(f'world-creatures.tsv: {registry} {key}: fingerprint {fingerprint}, '
                             f'the rig tables record {RIG_KEYS[key]}')
        out.setdefault(registry, []).append(key)
    if set(out) != named:
        raise SystemExit('world-creatures.tsv and world/world.areas disagree on the registries: '
                         + ', '.join(sorted(set(out) ^ named)))
    return {k: sorted(v, key=RIG_KEYS.get) for k, v in sorted(out.items())}


def _check_catalog():
    files = {p.name for p in WORLD.iterdir() if p.is_file()}
    wanted = set(TEXT_FILES)
    for row in _catalog_rows():
        if len(row) != 8:
            raise SystemExit(f'world/world.areas: {row[0]}: expected 8 columns')
        for i in ROW_FILES:
            if row[i] != '-':
                wanted.add(_plan(row[i]).name)
                if not _plan(row[i]).is_file():
                    raise SystemExit(f'world/world.areas: {row[0]} names {row[i]}, '
                                     f'and world/ has no {_plan(row[i]).name}')
    if files != wanted:
        raise SystemExit('world/ holds files the catalog does not name: '
                         + ', '.join(sorted(files - wanted)))


def _ordinal(area):
    """The area ordinal a population plan names."""
    for line in _plan(area).read_text(encoding='utf-8').splitlines():
        if line.startswith('ordinal '):
            return int(line.split()[1])
    raise SystemExit(f'world/{_plan(area).name} names no ordinal')


def _check_presentation_rigs(registries):
    """Every `creature:` / `npc-creature:` reference of a presentation plan
    names a rig its row's registry lists, by its key (asset_cache::world_plan::Rigs:
    a world-rigs.tsv row by `<source>@<rule>`, an event-creatures.tsv row by
    `events/creatures/<file>`). A rig both tables give is registered by its
    world-rigs.tsv key, so a plan must name it by `<source>@<rule>`."""
    faults = []
    for row in _catalog_rows():
        if row[4] == '-':
            continue
        listed = set(registries.get(row[7], []))
        lines = _plan(row[4]).read_text(encoding='utf-8').splitlines()
        for n, line in enumerate(lines, 1):
            words = line.split()
            if line.startswith('#') or len(words) < 2:
                continue
            kind, _, reference = words[1].partition(':')
            if kind not in ('creature', 'npc-creature') or not reference:
                continue
            if reference not in RIG_KEYS:
                faults.append(f'{_plan(row[4]).name}: line {n}: no rig row is {reference}')
            elif reference not in listed:
                faults.append(f'{_plan(row[4]).name}: line {n}: {row[7]} does not list {reference}')
    if faults:
        raise SystemExit('world plans: ' + '; '.join(faults[:5])
                         + (f'; and {len(faults) - 5} more' if len(faults) > 5 else ''))


_check_catalog()
REGISTRIES = _registries()
_check_presentation_rigs(REGISTRIES)
EVENT_RIGS = sorted({k for keys in REGISTRIES.values() for k in keys if k.startswith('events/')})
# The events group's registry: the fingerprint each event rig has on this install.
EVENT_REGISTRY = 'events/creatures/event-creatures.registry'


def _starter():
    """(the catalog rows' .area files, the extra bundles) starter.areas names."""
    names = [l.strip() for l in recipe_lines('starter.areas')]
    areas = {r[2] for r in _catalog_rows()}
    bundles = {r[1] for r in _catalog_rows()}
    faults = [n for n in names if not (n in areas or n in bundles)]
    faults += sorted({n for n in names if names.count(n) > 1})
    if faults:
        raise SystemExit('starter.areas: not a catalog .area or .bin, or named twice: '
                         + ', '.join(faults))
    rows = [n for n in names if n.endswith('.area')]
    row_bundles = {r[1] for r in _catalog_rows() if r[2] in rows}
    extra = [n for n in names if n.endswith('.bin')]
    if set(extra) & row_bundles:
        raise SystemExit('starter.areas: a bundle its rows already build is named again: '
                         + ', '.join(sorted(set(extra) & row_bundles)))
    return rows, extra


PENDING_HEADER = 'FFXI_AREAS_PENDING_V1'
if SET == 'starter':
    SET_ROWS, EXTRA_BUNDLES = _starter()
    SET_ROWS = set(SET_ROWS)
else:
    SET_ROWS, EXTRA_BUNDLES = {r[2] for r in _catalog_rows()}, []
# The catalog rows this set leaves out (world.pending): (name, ordinal).
PENDING = [(r[0], _ordinal(r[2])) for r in _catalog_rows() if r[2] not in SET_ROWS]


def copy_world(ctx, stage):
    for name in TEXT_FILES:
        shutil.copyfile(WORLD / name, stage / name)
    if SET != 'starter':
        return
    lines = (WORLD / 'world.areas').read_text(encoding='utf-8').splitlines()
    kept = [l for l in lines[1:] if not l or l.startswith('#') or l.split('\t')[2] in SET_ROWS]
    (stage / 'world.areas').write_text('\n'.join([lines[0]] + kept) + '\n', **TEXT)
    (stage / 'world.pending').write_text(
        PENDING_HEADER + '\n' + ''.join(f'{n}\t{o}\n' for n, o in PENDING), **TEXT)


# The full set keeps the key world:areas always had (no params); the starter
# set's catalog is another file, so its step is another step.
if SET == 'starter':
    step('world:areas', 'world', TEXT_FILES + ['world.pending'], copy_world,
         inputs=[f'scripts/game-recipe/world/{n}' for n in TEXT_FILES]
         + ['scripts/game-recipe/starter.areas'], params='set starter')
else:
    step('world:areas', 'world', TEXT_FILES, copy_world,
         inputs=[f'scripts/game-recipe/world/{n}' for n in TEXT_FILES])


RIG_KEYS_HEADER = 'FFXI_RIG_KEYS_V1'


def read_rig_keys(path):
    """{rig key: (fingerprint, path)} of a package's rigs.keys
    (asset_cache::rig_recipe::Keys): what each key gave on this install."""
    lines = path.read_text(encoding='utf-8').splitlines()
    if not lines or lines[0] != RIG_KEYS_HEADER:
        raise StepFailed(f'{path.name}: expected {RIG_KEYS_HEADER}')
    out = {}
    for line in lines[1:]:
        key, _recorded, actual, rel = line.split('\t')
        out[key] = (actual, rel)
    return out


def read_event_registry(path):
    """{events/creatures/<file>: fingerprint} of the events group's registry."""
    lines = path.read_text(encoding='utf-8').splitlines()
    if not lines or lines[0] != 'FFXI_CREATURES_V1':
        raise StepFailed(f'{path.name}: expected FFXI_CREATURES_V1')
    return {f'events/creatures/{f}': i for i, f in (l.split('\t') for l in lines[1:] if l)}


def bake_rigs(ctx, stage):
    me = STEPS['world:rigs']
    ctx.sh(me, [ctx.tool('bake_rigs'), 'bake', ctx.data, RECIPE / 'world-rigs.tsv', stage])
    # A rig the install gave with another fingerprint was still baked (a
    # degraded compat row); one it could not give was skipped (an off row):
    # the registries leave it out, and the areas that show it leave its
    # actors out (world_plan bake).
    baked = read_rig_keys(stage / 'rigs.keys')
    if EVENT_RIGS:
        # An event rig the events group could not give (an off compat row
        # there) is left out of the registries like a world rig.
        events = read_event_registry(ctx.out / EVENT_REGISTRY)
        baked.update({k: (events[k], k) for k in EVENT_RIGS
                      if k in events and (ctx.out / k).is_file()})
    for registry, keys in REGISTRIES.items():
        # A rig this install gave another fingerprint keeps the recorded one
        # in a third column, by which the game's tables still find it.
        kept = sorted(baked[k] + (RIG_KEYS[k],) for k in keys if k in baked)
        for k in keys:
            if k not in baked:
                compat_row(ctx, me, 'registry', f'{registry} {k}', 'off',
                           f'rig {k} was not baked; the registry leaves it out')
        (stage / registry).write_text(
            'FFXI_CREATURES_V1\n' + ''.join(f'{f}\t{p}\n' if f == r else f'{f}\t{p}\t{r}\n'
                                           for f, p, r in kept), **TEXT)


_event_rig_step = [n for n, s in STEPS.items()
                   if any(p == o or o.endswith('/') and p.startswith(o)
                          for p in EVENT_RIGS for o in s.outputs)]
step('world:rigs', 'world', ['models/', 'rigs.keys'] + list(REGISTRIES), bake_rigs,
     deps=sorted(set(_event_rig_step)),
     inputs=['scripts/game-recipe/world-rigs.tsv', 'scripts/game-recipe/world-creatures.tsv',
             'scripts/game-recipe/event-creatures.tsv'],
     tools=['bake_rigs'], memory_gb=2)


# --------------------------------------------------------------------------
# The zone bundles (world-bundles.tsv): one step per bundle, world:<bundle>.

def _bundle_rows():
    rows = []
    for line in recipe_lines('world-bundles.tsv'):
        fields = line.split('\t')
        if len(fields) != 3:
            raise SystemExit(f'world-bundles.tsv: expected 3 tab-separated columns: {line!r}')
        bundle, dat, steps = fields
        rows.append((bundle, dat, [s.split() for s in steps.split(' ; ')]))
    return rows


BUNDLE_AREA = {}   # bundle -> the first catalog row's .area (its ordinal names the zone file)
for _row in _catalog_rows():
    BUNDLE_AREA.setdefault(_row[1], _row[2])
BUNDLES = _bundle_rows()
if [b for b, _, _ in BUNDLES] != list(BUNDLE_AREA):
    _ours, _cat = {b for b, _, _ in BUNDLES}, set(BUNDLE_AREA)
    raise SystemExit('world-bundles.tsv and world/world.areas disagree on the bundles '
                     '(one row each, in catalog order): '
                     + (', '.join(sorted(_ours ^ _cat)) or 'order or duplicates'))


def _bundle_tools(steps):
    tools = set()
    for words in steps:
        tools.add({'bake-zone': 'viewer', 'water': 'bake_zone_water'}.get(words[0], words[0]))
    return sorted(tools)


def bake_bundle(bundle, dat, steps):
    """Run a bundle's steps under DIR/.build/intermediate/bundles/<bundle>/,
    each reading the previous result; the last result is the package file.
    The folder is removed once the bundle is in the stage."""
    def run(ctx, stage):
        me = STEPS[f'world:{bundle}']
        work = ctx.state / 'intermediate' / 'bundles' / bundle
        if work.exists():
            shutil.rmtree(work)
        work.mkdir(parents=True)
        try:
            current = None
            for n, words in enumerate(steps):
                out = work / f'{n}.bin'
                verb, args = words[0], words[1:]
                if verb == 'bake-zone':
                    ctx.sh(me, [ctx.tool('viewer'), '--bake-zone', ctx.data / dat, out, *args])
                elif verb == 'water':
                    catalog = work / f'{n}.areas'
                    catalog.write_text('FFXI_AREAS_V1\n' + '\t'.join(
                        [bundle, str(current), f'ordinal:{_ordinal(BUNDLE_AREA[bundle])}']
                        + ['-'] * 5) + '\n', **TEXT)
                    dest = work / f'{n}.water'
                    ctx.sh(me, [ctx.tool('bake_zone_water'), catalog, '--out', dest, *args])
                    report = (dest / 'water.tsv').read_text(encoding='utf-8').splitlines()[1:]
                    if len(report) != 1:   # the tool skips a bundle whose zone file differs
                        raise StepFailed(f'bake_zone_water did not check {bundle}; see the log')
                    written = dest / current.name
                    if written.is_file():
                        os.replace(written, out)
                    else:
                        out = current   # unchanged: the tool writes only bundles it changes
                    shutil.rmtree(dest)
                else:
                    ctx.sh(me, [ctx.tool(verb)] + [str(current) if a == '{in}' else str(out) if a == '{out}'
                                                   else a for a in args])
                if not out.is_file():
                    raise StepFailed(f'{" ".join(words)} did not write {bundle}')
                if current is not None and current != out:
                    current.unlink()
                current = out
            os.replace(current, stage / bundle)
        finally:
            shutil.rmtree(work, ignore_errors=True)
    return run


SET_BUNDLES = [b for b, _, _ in BUNDLES
               if b in EXTRA_BUNDLES or any(r[1] == b and r[2] in SET_ROWS for r in _catalog_rows())]
for _bundle, _dat, _steps in BUNDLES:
    if _bundle not in SET_BUNDLES:
        continue
    # The water step reads the zone's ordinal (it checks the bundle against the
    # zone file the ordinal names); it is part of the step's key.
    _water = any(w[0] == 'water' for w in _steps)
    step(f'world:{_bundle}', 'world', [_bundle], bake_bundle(_bundle, _dat, _steps),
         tools=_bundle_tools(_steps), memory_gb=4,
         params=f'{_dat}\t' + ' ; '.join(' '.join(w) for w in _steps)
         + (f'\tordinal {_ordinal(BUNDLE_AREA[_bundle])}' if _water else ''))


def world_done(ctx, stage):
    pass


step('world:bundles', 'world', [], world_done, deps=[f'world:{b}' for b in SET_BUNDLES])


# --------------------------------------------------------------------------
# The row files: one step per catalog row, world:<area>.

def bake_row(row):
    bundle, files, registry = row[1], [row[i] for i in ROW_FILES], row[7]

    def run(ctx, stage):
        ctx.sh(STEPS[f'world:{files[0]}'], [
            ctx.tool('world_plan'), 'bake', ctx.out / bundle, WORLD, stage,
            ctx.out / 'rigs.keys', RECIPE / 'event-creatures.tsv',
            ctx.out / registry if registry != '-' else '-', *files])
    return run


AREA_STEPS = []
for _row in _catalog_rows():
    if _row[2] not in SET_ROWS:
        continue
    _files = [_row[i] for i in ROW_FILES if _row[i] != '-']
    AREA_STEPS.append(f'world:{_row[2]}')
    step(AREA_STEPS[-1], 'world', _files, bake_row(_row),
         deps=[f'world:{_row[1]}', 'world:rigs'],
         inputs=[f'scripts/game-recipe/world/{_plan(f).name}' for f in _files]
         + ['scripts/game-recipe/world-rigs.tsv', 'scripts/game-recipe/event-creatures.tsv'],
         tools=['world_plan'], memory_gb=2)


# The catalog is replaced last: over a starter build, a full run's new
# world.areas names no row before every row is built.
STEPS['world:areas'].after = [f'world:{b}' for b in SET_BUNDLES] + AREA_STEPS
step('world:catalog', 'world', [], world_done,
     deps=['world:areas', 'world:rigs'] + (['world:bundles'] if 'world:bundles' in STEPS else [])
     + AREA_STEPS)
