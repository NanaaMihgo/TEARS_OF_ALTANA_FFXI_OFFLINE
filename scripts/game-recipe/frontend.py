# Front-end steps a one-tool-per-output table cannot express (loaded by
# scripts/build-game.py after frontend.bakes): a bake with two outputs, the
# creation previews (a folder) and their sounds, the zone lines (read the area
# catalog) and the title scenery (names the catalog's bundles).

G = 'frontend'


def tool_run(name, tool, *args, data_env=True, cwd=None):
    ctx, words = args[0], [str(a) for a in args[1:]]
    env = ctx.env() if data_env else {k: v for k, v in ctx.env().items() if k != 'FFXI_DATA_DIR'}
    ctx.sh(STEPS[name], [ctx.tool(tool), *words], env=env, cwd=cwd)


# zone_music holds about 3.3 GB while it decodes.
STEPS['frontend:ui/zone.music'].memory_gb = 4
STEPS['frontend:ui/event.music'].memory_gb = 4


def combat(ctx, stage):
    tool_run('frontend:ui/battle.messages', 'ui_combat', ctx, 'bake', ctx.data,
             stage / 'ui/battle.messages', stage / 'ui/name.colours', data_env=False)


step('frontend:ui/battle.messages', G, ['ui/battle.messages', 'ui/name.colours'], combat,
     tools=['ui_combat'])


def preview(ctx, stage):
    # creation_preview makes the folder itself (it must be new).
    tool_run('frontend:ui/preview/', 'creation_preview', ctx, 'bake', ctx.data, stage / 'ui/preview',
             data_env=False)


step('frontend:ui/preview/', G, ['ui/preview/'], preview, tools=['creation_preview'])


def creation_sounds(ctx, stage):
    tool_run('frontend:ui/creation.sounds', 'creation_sounds', ctx, 'bake', ctx.data,
             ctx.out / 'ui/preview', stage / 'ui/creation.sounds', data_env=False)


step('frontend:ui/creation.sounds', G, ['ui/creation.sounds'], creation_sounds,
     deps=['frontend:ui/preview/'], tools=['creation_sounds'])


def zone_lines(ctx, stage):
    # bake_zone_lines writes a new folder of audit tables beside zone.lines;
    # only zone.lines is shipped.
    work = stage / 'zone-lines'
    tool_run('frontend:ui/zone.lines', 'bake_zone_lines', ctx, work, ctx.out / 'world.areas',
             ctx.out / 'rank-ten.connections')
    os.replace(work / 'zone.lines', stage / 'ui/zone.lines')


step('frontend:ui/zone.lines', G, ['ui/zone.lines'], zone_lines, deps=['world:catalog'],
     tools=['bake_zone_lines'], memory_gb=2)


def title_scenery(ctx, stage):
    missing = []
    for line in recipe_lines('title.scenery')[1:]:
        bundle = line.split('\t')[1]
        if not (ctx.out / 'ui' / bundle).resolve().is_file():
            missing.append(bundle)
    if missing:
        raise StepFailed('title.scenery names bundles the catalog did not write: ' + ', '.join(missing))
    shutil.copyfile(RECIPE / 'title.scenery', stage / 'ui/title.scenery')


step('frontend:ui/title.scenery', G, ['ui/title.scenery'], title_scenery, deps=['world:catalog'],
     inputs=['scripts/game-recipe/title.scenery'])
