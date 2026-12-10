# Strict scenes: the builder's deferred phase, run after the game is
# playable (build-game.py DEFERRED). Every scene candidate the events bake
# found (runs.tsv) is played to its end by the package's own engine against
# the package's own catalog (scripts/certify-scenes.py); the scenes that pass
# are events/strict-scenes.txt, the cutscenes the game plays on the strict
# named-motion path (every other scene plays on the non-strict path). Until
# the step is done, `pending` writes a stand-in list that certifies no scene.
# The per-scene verdicts (certification.tsv) are kept in
# DIR/.build/intermediate/events/ as evidence and not shipped. Verdicts of an
# unfinished run are kept in DIR/.build/intermediate/certify-partial/<key>/,
# so a stopped run resumes with the same inputs and is discarded with others.
# The step takes many minutes and its tool prints nothing meanwhile, so the
# step says how many scenes are checked as it goes (`report`).
# Loaded by scripts/build-game.py.
#
# In the starter set (EXPERIMENTAL) only the start towns' scenes are
# certified (--zones); the rest play on the non-strict path.

NAME = 'certify:events/strict-scenes.txt'
UI_FX = ['actions.effects', 'action.motions', 'monster.skill.motions', 'combat.effects',
         'defense.effects', 'battle.effects', 'ranged.effects', 'species.effects', 'effect.models']
DEPS = (['engine', 'world:catalog', 'frontend:ui/zone.lines', 'effects:ui/world.weather',
         'events:events/events.cache', 'events:events/scenes.providers', 'events:events/creatures/',
         'events:events/actors.effects', 'events:events/priest.reactions', 'events:events/event.doors',
         'events:events/event.subareas', 'events:events/event.stages', 'events:events/field.doors',
         'actors:npc-models/', 'actors:mog/', 'actors:avatars/', 'actors:avatars/face.clips']
        + [f'effects:ui/{f}' for f in UI_FX])


# The start towns of the three campaigns (world_core::campaign::STARTS):
# Southern San d'Oria, Bastok Markets, Windurst Woods.
START_ZONES = '230,235,241'
ZONES = START_ZONES if SET == 'starter' else ''


REPORT_EVERY = 15   # seconds between the step's progress lines


def scene_candidates(runs):
    """The runs.tsv rows this build certifies."""
    return [l for l in runs.read_text(encoding='utf-8').splitlines() if l.strip() and not l.startswith('#')
            and (not ZONES or l.split('\t')[0] in ZONES.split(','))]


def report(keep, total, stop, every=REPORT_EVERY):
    """Until `stop` is set, print the number of scenes checked so far (the
    verdicts kept in `keep`) each time it has changed: a line for a reader
    and the launcher's status line, and a `scenes` --progress-json event."""
    seen = None
    while not stop.wait(every):
        done = sum(1 for _ in keep.glob('*.tsv')) if keep.is_dir() else 0
        if done != seen:
            seen = done
            say(f'  scenes {done} of {total} checked')
            progress('scenes', step=NAME, done=done, total=total)


def certify(ctx, stage):
    pkg, u = ctx.out, ctx.out / 'ui'
    # The package's own engine; it reads ui/world.weather beside its binary.
    # A list variable: the engine splits it as a PATH (':' here, ';' on Windows).
    battle = os.pathsep.join(str(u / f) for f in ('combat.effects', 'defense.effects', 'battle.effects',
                                           'ranged.effects', 'species.effects'))
    # The environment of the historical recertification (it omits readies.effects
    # and battle.reactions; the script passes priest.reactions alone).
    probe = ' '.join([
        f'FFXI_ZONE_LINES={u}/zone.lines', f'FFXI_ACTION_EFFECTS={u}/actions.effects',
        f'FFXI_ACTION_MOTIONS={u}/action.motions', f'FFXI_MONSTER_SKILL_MOTIONS={u}/monster.skill.motions',
        f'FFXI_BATTLE_EFFECTS={battle}', f'FFXI_FIELD_DOORS={pkg}/events/field.doors',
        f'FFXI_EFFECT_MODELS={u}/effect.models', f'FFXI_NPC_MODELS={pkg}/npc-models/npc.models',
        f'FFXI_MOG_HOUSES={pkg}/mog/mog.houses'])
    if ' ' in str(pkg):
        raise StepFailed('certification needs a package path without spaces (PROBE_EXTRA is word-split)')
    out = stage / 'out'
    runs = ctx.state / 'intermediate/events/runs.tsv'
    jobs = os.environ.get('CERTIFY_P', '8')
    # The step's key names everything the verdicts depend on (the engine, the
    # caches, the catalog): verdicts kept under another key are stale.
    partials = ctx.state / 'intermediate' / 'certify-partial'
    keep = partials / step_key(ctx, STEPS[NAME])[:24]
    if partials.is_dir():
        for old in partials.iterdir():
            if old != keep:
                shutil.rmtree(old, ignore_errors=True)
    stop = threading.Event()
    if runs.is_file():
        threading.Thread(target=report, args=(keep, len(scene_candidates(runs)), stop),
                         daemon=True).start()
    try:
        ctx.sh(STEPS[NAME], [
            sys.executable, ROOT / 'scripts/certify-scenes.py', '-P', jobs, '--data-dir', ctx.data,
            '--viewer', pkg / ENGINE, '--avatars', pkg / 'avatars/avatars.registry',
            '--catalog', pkg / 'world.areas', '--connections', pkg / 'rank-ten.connections',
            '--runs', runs, '--out', out, '--resume', keep]
            + (['--zones', ZONES] if ZONES else []) + [pkg / 'events', pkg],
            env=ctx.env(PROBE_EXTRA=probe))
    finally:
        stop.set()
    results = out / 'results.tsv'
    candidates = scene_candidates(runs)
    if not results.is_file() or len(results.read_text(encoding='utf-8').splitlines()) != len(candidates):
        raise StepFailed(f'certification did not report every one of the {len(candidates)} scenes')
    if not (out / 'strict-scenes.txt').read_text(encoding='utf-8').strip():
        raise StepFailed('certification passed no scene; see the step log')
    os.replace(out / 'strict-scenes.txt', stage / 'events/strict-scenes.txt')
    evidence = ctx.state / 'intermediate/events/certification.tsv'
    evidence.parent.mkdir(parents=True, exist_ok=True)
    os.replace(results, evidence)
    shutil.rmtree(partials, ignore_errors=True)


# The stand-in while certification is pending: a list (the engine's format)
# that certifies no scene, so every cutscene plays on the non-strict path.
PENDING = ('# Scene certification has not finished for this build: no scene is certified\n'
           '# yet, so every cutscene plays on the non-strict path. scripts/build-game.py\n'
           '# replaces this file when certification ends.\n')


def pending(ctx):
    path = ctx.out / 'events' / 'strict-scenes.txt'
    path.parent.mkdir(parents=True, exist_ok=True)
    partial = path.with_name(path.name + '.new')
    partial.write_text(PENDING, **TEXT)
    os.replace(partial, path)


# About 1.1 GB per engine run, CERTIFY_P (default 8) at a time.
step(NAME, 'certify', ['events/strict-scenes.txt'], certify, deps=DEPS,
     inputs=['scripts/certify-scenes.py'], memory_gb=10, params=f'zones {ZONES}' if ZONES else None,
     intermediates=['events/certification.tsv'], pending=pending)
