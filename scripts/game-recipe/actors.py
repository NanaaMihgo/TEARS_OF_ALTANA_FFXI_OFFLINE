# Actors group: the player bodies (avatars/), the alter egos' and the town
# people's models, the Mog House rooms and the Puppetmaster's automatons.
# Loaded by scripts/build-game.py. Every tool reads the install from
# FFXI_DATA_DIR (and some also take it as an argument).

import re

G = 'actors'


def tool_run(name, tool, *args):
    ctx, words = args[0], [str(a) for a in args[1:]]
    ctx.sh(STEPS[name], [ctx.tool(tool), *words])


def models(folder, tool, list_name):
    """`<tool> bake <install> <new folder>`: the folder holds <list_name> and its rigs."""
    name = f'{G}:{folder}/'

    def run(ctx, stage):
        tool_run(name, tool, ctx, 'bake', ctx.data, stage / folder)
        if not (stage / folder / list_name).is_file():
            raise StepFailed(f'{tool} did not write {folder}/{list_name}')

    step(name, G, [f'{folder}/'], run, tools=[tool])


models('trust-models', 'trust_models', 'trust.models')
models('npc-models', 'npc_models', 'npc.models')


def trust_motions(ctx, stage):
    tool_run('actors:trust-models/trust.skill.motions', 'monster_skill_motions', ctx,
             stage / 'trust-models/trust.skill.motions', '--trusts')


step('actors:trust-models/trust.skill.motions', G, ['trust-models/trust.skill.motions'],
     trust_motions, tools=['monster_skill_motions'])


def trust_casts(ctx, stage):
    tool_run('actors:trust-models/trust.cast.motions', 'trust_cast_motions', ctx,
             stage / 'trust-models/trust.cast.motions')


step('actors:trust-models/trust.cast.motions', G, ['trust-models/trust.cast.motions'],
     trust_casts, tools=['trust_cast_motions'])


# One room line of bake-rooms.sh: "$1" --bake-zone "$FFXI_DATA_DIR/<dat>" "$here/<bundle>".
ROOM = re.compile(r'^"\$1" --bake-zone "\$FFXI_DATA_DIR/([^"]+)" "\$here/(rooms/[^"/]+)"$')


def mog(ctx, stage):
    # bake_mog_houses writes mog.houses and a shell script that bakes each
    # room it names with the engine's zone bake. The builder runs the same
    # bakes itself, so no shell is needed; the script is not shipped.
    name = 'actors:mog/'
    tool_run(name, 'bake_mog_houses', ctx, stage / 'mog')
    script = stage / 'mog/bake-rooms.sh'
    rooms = []
    for line in script.read_text(encoding='utf-8').splitlines():
        if line.startswith('"'):
            room = ROOM.match(line)
            if not room:
                raise StepFailed(f'bake-rooms.sh: unexpected line {line!r}')
            rooms.append(room.groups())
    if not rooms:
        raise StepFailed('bake_mog_houses named no room')
    for dat, bundle in rooms:
        ctx.sh(STEPS[name], [ctx.tool('viewer'), '--bake-zone', f'{ctx.data}/{dat}',
                             stage / 'mog' / bundle])
    script.unlink()


step('actors:mog/', G, ['mog/'], mog, tools=['bake_mog_houses', 'viewer'])


def puppetmaster(ctx, stage):
    # --parent-registry writes puppetmaster.appearances beside the folder,
    # with rows naming puppetmaster/automaton-N.bin.
    tool_run('actors:puppetmaster/', 'bake_puppetmaster_appearance', ctx, '--output-root', stage,
             '--parent-registry', ctx.data, stage / 'puppetmaster')


step('actors:puppetmaster/', G, ['puppetmaster/', 'puppetmaster.appearances'], puppetmaster,
     tools=['bake_puppetmaster_appearance'])


def avatars(ctx, stage):
    # Each stage of the avatar chain reads the registry the one before wrote,
    # into a new folder; only the last (the wardrobes) is shipped. The two
    # last stages decode voice waves with ffmpeg.
    name = 'actors:avatars/'
    work = stage / 'work'
    work.mkdir()
    tool_run(name, 'bake_avatar', ctx, '--output-root', work, ctx.data, work / 'a1')
    tool_run(name, 'bake_elvaan_avatars', ctx, '--output-root', work, ctx.data,
             work / 'a1/avatars.registry', work / 'a2')
    tool_run(name, 'bake_original_avatars', ctx, ctx.data, work / 'a2/avatars.registry', work / 'v3')
    tool_run(name, 'bake_original_avatars', ctx, '--v4', ctx.data, work / 'v3/avatars.registry',
             work / 'v4')
    tool_run(name, 'bake_original_avatars', ctx, '--v6', ctx.data, work / 'v4/avatars.registry',
             work / 'v6')
    tool_run(name, 'bake_original_avatars', ctx, '--wardrobe', ctx.data,
             work / 'v6/avatars.registry', stage / 'avatars')
    shutil.rmtree(work)
    (stage / 'avatars/manifest.sha256').unlink(missing_ok=True)   # not shipped


step('actors:avatars/', G, ['avatars/'], avatars,
     tools=['bake_avatar', 'bake_elvaan_avatars', 'bake_original_avatars'], memory_gb=3)


def face_clips(ctx, stage):
    tool_run('actors:avatars/face.clips', 'bake_face_clips', ctx, stage / 'avatars/face.clips')


step('actors:avatars/face.clips', G, ['avatars/face.clips'], face_clips, tools=['bake_face_clips'])
