# Events group (events/): the event scripts and the actors, doors, sub-areas,
# stages and rigs their cutscenes use. Loaded by scripts/build-game.py. Every
# tool reads the install from FFXI_DATA_DIR; the argument lists come from the
# recipe files named beside each step.

G = 'events'


def tool_run(name, tool, *args, cwd=None, stdout=None):
    ctx, words = args[0], [str(a) for a in args[1:]]
    ctx.sh(STEPS[name], [ctx.tool(tool), *words], env=ctx.env(), cwd=cwd, stdout=stdout)


def recipe(name):
    return f'scripts/game-recipe/{name}'


def table(name):
    """Rows of a recipe .tsv as dicts (its first non-comment line names the columns)."""
    lines = [l.split('\t') for l in recipe_lines(name)]
    return [dict(zip(lines[0], row)) for row in lines[1:]]


def one_bake(output, tool, lead, list_file, memory_gb=1, expand=None):
    """A step running `tool <lead...> <out> <one argument per line of list_file>`."""
    name = f'{G}:{output}'

    def run(ctx, stage):
        lines = recipe_lines(list_file)
        args = [a for l in lines for a in expand(l)] if expand else lines
        tool_run(name, tool, ctx, *[ctx.data if a == '{install}' else a for a in lead],
                 stage / output, *args)

    step(name, G, [output], run, inputs=[recipe(list_file)], tools=[tool], memory_gb=memory_gb)


def zone_range(line):
    first, _, last = line.partition('-')
    return [str(z) for z in range(int(first), int(last or first) + 1)]


# The events baker writes zones in argument order: events.zones is in file order.
one_bake('events/events.cache', 'events', ['bake', '{install}'], 'events.zones', memory_gb=3)
one_bake('events/actors.effects', 'bake_actor_effects', ['{install}'], 'event-actors.specs')
one_bake('events/event.doors', 'bake_event_doors', [], 'event-doors.bindings')
one_bake('events/event.subareas', 'bake_event_subareas', [], 'event-subareas.args', memory_gb=3)
one_bake('events/field.doors', 'bake_field_doors', [], 'field-doors.zones', expand=zone_range)
one_bake('events/zone.lifts', 'bake_lifts', [], 'lifts.zones')


def scenes(ctx, stage):
    # bake_package_events reads the catalog's rows relative to the package
    # root, so it runs there; its runs.tsv (the scene candidates) is kept for
    # the certification step.
    work = stage / 'scenes'
    name = 'events:events/scenes.providers'
    tool_run(name, 'bake_package_events', ctx, 'bake', ctx.data, 'world.areas',
             ctx.out / 'events/events.cache', work, cwd=ctx.out)
    os.replace(work / 'scenes.providers', stage / 'events/scenes.providers')
    keep = ctx.state / 'intermediate/events/runs.tsv'
    keep.parent.mkdir(parents=True, exist_ok=True)
    os.replace(work / 'runs.tsv', keep)


step('events:events/scenes.providers', G, ['events/scenes.providers'], scenes,
     deps=['events:events/events.cache', 'world:catalog'], tools=['bake_package_events'],
     memory_gb=2, intermediates=['events/runs.tsv'])


def creatures(ctx, stage):
    # The exporter names a rig <family>-<model>.creature; the package names
    # are load-bearing (the catalog's .creatures rows name them), so each is
    # renamed to the table's `file`.
    name = 'events:events/creatures/'
    rows = table('event-creatures.tsv')
    export, out = stage / 'export', stage / 'events/creatures'
    export.mkdir()
    out.mkdir(parents=True, exist_ok=True)
    listing = stage / 'exported.txt'
    tool_run(name, 'event_creature_export', ctx, ctx.data, export, *[r['key'] for r in rows],
             stdout=listing)
    # The table's identity is the reference install's: a patched model file
    # gives another (the exporter wrote a degraded compat row), and the
    # registry names the rig by what this install gave. A model that does not
    # convert at all is printed as `-` (an off compat row): the registry
    # leaves it out, and so do the area registries (world:rigs) and the
    # scenes it plays in (events:events/scenes.providers).
    printed = [l.split('\t') for l in listing.read_text(encoding='utf-8').splitlines() if l.strip()]
    for row, got in zip(rows, printed):
        if len(got) != 2 or got[1] != row['exported']:
            raise StepFailed(f'event_creature_export gave {got} for {row["key"]}, '
                             f'expected {row["exported"]}')
    if len(printed) != len(rows):
        raise StepFailed(f'event_creature_export wrote {len(printed)} rigs, expected {len(rows)}')
    kept = [(r, got) for r, got in zip(rows, printed) if got[0] != '-']
    for row, _ in kept:
        os.replace(export / row['exported'], out / row['file'])
    # A rig with another identity keeps the recorded one in a third column,
    # by which the game's tables still find it (creature_registry).
    (out / 'event-creatures.registry').write_text(
        'FFXI_CREATURES_V1\n' + ''.join(
            f'{got[0]}\t{r["file"]}\n' if got[0] == r['identity']
            else f'{got[0]}\t{r["file"]}\t{r["identity"]}\n'
            for r, got in kept), **TEXT)
    shutil.rmtree(export)


step('events:events/creatures/', G, ['events/creatures/'], creatures,
     inputs=[recipe('event-creatures.tsv')], tools=['event_creature_export'])


def priest(ctx, stage):
    name = 'events:events/priest.reactions'
    rig = ctx.out / 'events/creatures/priest.creature'
    if not rig.is_file():
        # The events group could not give the priest's rig on this install.
        compat_row(ctx, STEPS[name], 'reactions', 'priest', 'off',
                   'the priest rig was not exported; its reactions are left out')
        return
    tool_run(name, 'creature_reactions', ctx, ctx.data, 'yagudo', 'ROM/6/92.DAT', rig,
             stage / 'events/priest.reactions')


step('events:events/priest.reactions', G, ['events/priest.reactions'], priest,
     deps=['events:events/creatures/'], tools=['creature_reactions'],
     optional=['events/priest.reactions'])


def battle(ctx, stage):
    tool_run('events:events/battle.reactions', 'creature_reactions', ctx, ctx.data, 'battle',
             stage / 'events/battle.reactions')


step('events:events/battle.reactions', G, ['events/battle.reactions'], battle,
     tools=['creature_reactions'])


STAGES = table('event-stages.tsv')


def stages(ctx, stage):
    name = 'events:events/event.stages'
    plan = stage / 'empty.plan'
    plan.write_text('# An event stage has no area actors.\n', **TEXT)
    for r in STAGES:
        bundle, area = stage / 'events' / r['bundle'], stage / 'events' / r['area']
        ctx.sh(STEPS[name], [ctx.tool('viewer'), '--bake-zone', ctx.data / r['source'], bundle])
        tool_run(name, 'area_content', ctx, 'bake', bundle, r['area_ordinal'], r['entity_slot'],
                 plan, area, '--spawn', r['spawn_x'], r['spawn_y'], r['spawn_z'])
    (stage / 'events/event.stages').write_text(
        'FFXI_EVENT_STAGES_V1\n'
        '# Event-only stages: areas a certified cutscene switches to (op 0x34)\n'
        '# that are not in the walkable world catalog. Drawn landscapes only.\n'
        + ''.join(f'{r["name"]}\t{r["bundle"]}\t{r["area"]}\n' for r in STAGES), **TEXT)


step('events:events/event.stages', G,
     ['events/event.stages'] + [f'events/{r[k]}' for r in STAGES for k in ('bundle', 'area')],
     stages, inputs=[recipe('event-stages.tsv')], tools=['viewer', 'area_content'])
