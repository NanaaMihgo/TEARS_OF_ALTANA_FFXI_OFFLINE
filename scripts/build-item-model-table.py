#!/usr/bin/env python3
"""Write the engine's authored item -> model table (Gate S4a).

The engine is its own server: item -> model links are its own database
mapping, keyed by its item IDs (user decision 2026-11-07). The client-side
assets and public appearance lists were the visual reference. This script
turns the owned-model candidate study (`v64-retail-model-candidates-v3`)
and the engine's wardrobe requirement rows into the reviewed content file
`crates/world-core/content/wardrobe/item-models.tsv`.

Rules, per (item, slot):
1. a nonempty explicit-list ordinal is taken (viewer agreement noted);
2. else a viewer lead is taken;
3. else an explicit empty entry draws nothing in that slot (`none`);
4. else (Gate S4c) an accessory or ammunition slot is recorded as never
   drawn (`none`, basis `invisible:accessory-slot`): the original PC gear
   tables have only Face/Head/Body/Hands/Legs/Feet/Main/Sub/Ranged;
5. else (Gate S4c) a visible slot takes the engine-authored assignment in
   ENGINE_AUTHORED (basis `engine-authored:<confidence>:<evidence>`), chosen
   by rendering candidate ordinals from the owned files
   (`preview_wardrobe --candidates`, <scratch-dir>/s4c);
6. else the current fallback is kept (`fallback`) and the row is listed.
Two list/viewer conflicts are settled by the rendered review recorded in
REVIEWED. Hand-to-hand main models are drawn on both hands (PAIRED), as
the artifact cesti already are. The existing authored artifact and
terminal-item visuals are carried over unchanged.

Inputs are read as bounded data; nothing is executed.
usage: build-item-model-table.py <candidates-dir> <wardrobe-rows.tsv> <output.tsv>
(wardrobe-rows.tsv: `cargo run -p world-core --example wardrobe_rows`)
"""
import csv
import sys
from collections import defaultdict
from pathlib import Path

SLOT = {'Main': 'main', 'Sub': 'sub', 'Range': 'ranged', 'Ammo': 'ammo',
        'Head': 'head', 'Body': 'body', 'Hands': 'hands', 'Legs': 'legs',
        'Feet': 'feet', 'Neck': 'neck', 'Waist': 'waist',
        'EarLeft': 'ear-left', 'EarRight': 'ear-right',
        'RingLeft': 'ring-left', 'RingRight': 'ring-right', 'Back': 'back'}
BODY = {'5': 'tarutaru-male', '6': 'tarutaru-female', '7': 'mithra',
        '8': 'galka'}
# Settled by rendering both ordinals on the body beside the same ordinal on
# the other bodies (Gate S4a review, <scratch-dir>/s4a-review-2).
# (item, slot, body) -> (model, note)
REVIEWED = {
    # Mithra 124 is the thin multi-blade claw the other bodies draw for 124;
    # the viewer's 125 is a single long curved blade.
    ('16412', 'main', 'mithra'): ('124', 'list-ordinal-matches-other-bodies-125-is-a-curved-blade'),
    # Mithra 252 has the dark cross guard of 252 on the other bodies; the
    # viewer's 269 has a gold guard and pommel (another sword).
    ('16567', 'main', 'mithra'): ('252', 'list-ordinal-matches-other-bodies-269-has-a-gold-guard'),
}
# Hand-to-hand main models: the same ordinal is drawn on the sub hand.
PAIRED = {'119', '121', '124', '126', '130', '132', '138', '139', '141'}
# Existing authored visuals (asset-cache original_gear / original_weapon /
# original_wardrobe), carried over unchanged.
ARTIFACT_ARMOR = {'Warrior': 64, 'Monk': 66, 'WhiteMage': 68,
                  'BlackMage': 70, 'RedMage': 72, 'Thief': 74}
ARTIFACT_WEAPON = {'Warrior': 79, 'Monk': 130, 'WhiteMage': 112,
                   'BlackMage': 220, 'RedMage': 251, 'Thief': 161}
AUTHORED = {('40036', 'back'): 'none', ('40037', 'waist'): 'none',
            ('40038', 'neck'): 'none', ('40039', 'ear-left'): 'none',
            ('40041', 'ranged'): '33'}
VISIBLE = {'head', 'body', 'hands', 'legs', 'feet', 'main', 'sub', 'ranged'}
FEMALE = ('hume-female', 'elvaan-female', 'tarutaru-female', 'mithra')

# Gate S4c engine-authored assignments for visible slots without a list or
# viewer lead. Item -> (model, confidence, evidence[, female-body model]).
# Evidence slugs (renders in <scratch-dir>/s4c):
#   af-64+2n: the artifact armor sets share one ordinal over all five slots,
#     64 + 2 * job index (WAR 64 ... THF 74 already authored); rendered
#     76 Gallant circlet/white surcoat, 78 Chaos horned black, 80 Beast ram
#     helm, 82 Choral red roundlet, 84 Hunter's green feathered beret, 86
#     Myochin kabuto, 88 Ninja headband/black chainmail, 90 Drachen purple
#     armet, 92 Evoker's headband/green doublet; the odd ordinal after each
#     is its recolored +1.
#   toau-af: rendered 165 blue veiled turban + blue/white jubbah (Magus),
#     167 tricorne + red/white frilled frac (Corsair), 169 black cap +
#     red/purple-sashed tobe (Puppetry); 166/168/170 their recolors.
#   dancer-m210-f211: gender-specific pair, 210 draws only on male bodies
#     (gold circlet, red ruffled lace-up casaque), 211 only on female bodies
#     (rose tiara, red ruffled crop top); each draws a placeholder on the
#     other gender.
#   scholar-214: mortarboard with glasses, brown gown with jabot, loafers.
#   family:<x>: the same look family as the mapped item x (same class).
#   look:<x>: picked among the rendered models of the weapon's motion class
#     (info byte 3) for look x; low confidence, freely re-assignable.
AF = {}
for model, items in [
    (76, '40043 40044 40045 40046 40047'),  # Gallant (Paladin)
    (78, '40111 40112 40113 40114 40115'),  # Chaos (Dark Knight)
    (80, '40142 40143 40144 40145 40146'),  # Beast (Beastmaster)
    (82, '13857 12647 13970 14223 14098'),  # Choral (Bard)
    (84, '40117 40118 40119 40120 40121'),  # Hunter's (Ranger)
    (86, '40123 40124 40125 40126 40127'),  # Myochin (Samurai)
    (88, '13869 13782 13973 14226 14101'),  # Ninja
    (90, '40148 40149 40150 40151 40152'),  # Drachen (Dragoon)
    (92, '40154 40155 40156 40157 40158'),  # Evoker's (Summoner)
]:
    for item in items.split():
        AF[item] = (model, 'high', 'af-64+2n')
for model, conf, items in [
    (165, 'high', '15265 14521 14928 15600 15684'),  # Magus
    (167, 'high', '15266 14522 14929 15601 15685'),  # Corsair's
    (169, 'medium', '40159 40160 40161 40162 40163'),  # Puppetry
]:
    for item in items.split():
        AF[item] = (model, conf, 'toau-af')
for item in '16138 14578 15002 15659 15746'.split():
    AF[item] = (210, 'high', 'dancer-m210-f211', 211)
for item in '16140 14580 15004 16311 15748'.split():
    AF[item] = (214, 'high', 'scholar-214')
for item in '40066 40067 40068 40069 40070'.split():
    AF[item] = (26, 'low', 'look:full-scale-armor-set-for-a-65-tier')
for item in '40071 40072 40073 40074 40075'.split():
    AF[item] = (55, 'low', 'look:full-blue-gold-ornate-set-for-a-75-tier')
ENGINE_AUTHORED = dict(AF)
ENGINE_AUTHORED.update({
    # Terminal weapons reuse the top mapped model of their family.
    '40076': (126, 'medium', 'family:Cesti'),
    '40077': (158, 'medium', 'family:Darksteel-Knife'),
    '40078': (273, 'medium', 'family:Cermet-Sword'),
    '40079': (67, 'medium', 'family:Mythril-Claymore'),
    '40080': (84, 'medium', 'family:Darksteel-Axe'),
    '40081': (95, 'medium', 'family:Greataxe'),
    '40082': (200, 'medium', 'family:Mythril-Zaghnal'),
    '40083': (204, 'medium', 'family:Partisan'),
    '40084': (103, 'medium', 'family:Darksteel-Mace'),
    '40085': (304, 'medium', 'family:Mahogany-Pole'),
    '40086': (34, 'medium', 'family:Great-Bow'),
    '40087': (52, 'medium', 'family:Heavy-Crossbow'),
    '40088': (60, 'medium', "family:Bandit's-Gun"),
    '40089': (25, 'medium', 'family:Boomerang'),
    '40094': (57, 'low', 'look:ornate-silver-kite-shield'),
    '12294': (46, 'low', 'look:round-brown-hide-shield'),
    '12311': (35, 'low', 'look:round-studded-metal-shield'),
    # Katana (class 7) and great katana (class 6) tiers, plain to ornate.
    '40100': (310, 'low', 'look:katana-plain-brown-wrap'),
    '40101': (312, 'low', 'look:katana-brown-wrap'),
    '40102': (309, 'low', 'look:katana-gold-fittings'),
    '40103': (311, 'low', 'look:katana-silver-guard-blue-wrap'),
    '40104': (313, 'low', 'look:katana-serrated-dark'),
    '40105': (145, 'low', 'look:great-katana-plain'),
    '40106': (146, 'low', 'look:great-katana-light-blade'),
    '40107': (147, 'low', 'look:great-katana-pale-blade'),
    '40108': (153, 'low', 'look:great-katana-gold-guard'),
    '40109': (155, 'low', 'look:great-katana-ornate-dark-hilt'),
    # Artifact weapons of the later jobs.
    '40042': (288, 'low', 'look:silver-longsword'),
    '40110': (372, 'medium', 'look:black-scythe'),
    '40116': (86, 'low', 'look:red-black-recurve-bow'),
    '40122': (144, 'low', 'look:great-katana-blue-blade'),
    '40141': (85, 'low', 'look:gold-engraved-axe'),
    '40147': (378, 'low', 'look:red-tasselled-lance'),
    '40153': (416, 'low', 'look:red-gold-staff'),
    '18311': (371, 'low', 'look:jewelled-dark-katana'),
    '17717': (375, 'low', 'look:pale-curved-scimitar'),
    '18754': (121, 'low', 'look:gold-edged-claws'),
    '16766': (395, 'low', 'look:slender-letter-knife'),
    '18702': (90, 'low', 'look:red-gold-ornate-gun'),
    '19203': (28, 'low', 'look:black-gold-hoop'),
})


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    folder, rows_path, out = map(Path, sys.argv[1:])
    with open(folder / 'candidates.tsv', newline='') as f:
        cand = list(csv.DictReader(f, delimiter='\t'))
    with open(folder / 'viewer-cross-check.tsv', newline='') as f:
        view = list(csv.DictReader(f, delimiter='\t'))
    listed = defaultdict(dict)
    for r in cand:
        listed[(r['item'], r['equip_slot'])][r['body']] = r
    viewer = defaultdict(dict)
    for r in view:
        if r['viewer_ordinal']:
            viewer[(r['item'], r['slot'])][r['body']] = r['viewer_ordinal']
    wardrobe = []
    with open(rows_path) as f:
        for line in f:
            item, label, slot, _authored, artifact, _weapon = line.rstrip('\n').split('\t')
            wardrobe.append((item, label, SLOT[slot], artifact))
    lines = []
    for item, label, slot, artifact in wardrobe:
        key = (item, slot)
        if artifact:
            chain, piece = artifact.split('/')
            model = ARTIFACT_WEAPON[chain] if piece == 'Weapon' else ARTIFACT_ARMOR[chain]
            lines.append((item, label, slot, 'all', str(model), 'artifact'))
            if piece == 'Weapon' and chain == 'Monk':
                lines.append((item, label, 'sub', 'all', str(model), 'paired'))
            continue
        if key in AUTHORED:
            lines.append((item, label, slot, 'all', AUTHORED[key], 'authored'))
            continue
        rows = listed.get(key, {})
        leads = viewer.get(key, {})
        ordinals = {r['model_ordinal'] for r in rows.values()
                    if r['candidate_status'] == 'owned-model-candidate'}
        empty = any(r['candidate_status'] == 'matches-explicit-empty-placeholder'
                    for r in rows.values())
        if len(ordinals) > 1:
            raise SystemExit(f'{label}: explicit list differs between bodies')
        if ordinals:
            model = ordinals.pop()
            agree = leads and all(v == model for v in leads.values())
            lines.append((item, label, slot, 'all', model,
                          'list+viewer' if agree else 'list'))
            overrides = []
            for body, lead in sorted(leads.items()):
                if lead != model:
                    chosen, note = REVIEWED[(item, slot, BODY[body])]
                    # Recorded as an explicit body row even when the list
                    # ordinal is kept.
                    overrides.append((BODY[body], chosen, f'review:{note}'))
            for body, chosen, basis in overrides:
                lines.append((item, label, slot, body, chosen, basis))
            if slot == 'main' and model in PAIRED:
                lines.append((item, label, 'sub', 'all', model, 'paired'))
                for body, chosen, basis in overrides:
                    lines.append((item, label, 'sub', body, chosen, basis))
        elif leads:
            values = set(leads.values())
            if len(values) != 1:
                raise SystemExit(f'{label}: viewer leads differ between bodies')
            lines.append((item, label, slot, 'all', values.pop(), 'viewer'))
        elif empty:
            lines.append((item, label, slot, 'all', 'none', 'list-empty'))
        elif slot not in VISIBLE:
            lines.append((item, label, slot, 'all', 'none', 'invisible:accessory-slot'))
        elif item in ENGINE_AUTHORED:
            model, conf, evidence, *female = ENGINE_AUTHORED[item]
            basis = f'engine-authored:{conf}:{evidence}'
            lines.append((item, label, slot, 'all', str(model), basis))
            for body in FEMALE if female else ():
                lines.append((item, label, slot, body, str(female[0]), basis))
            if slot == 'main' and str(model) in PAIRED:
                lines.append((item, label, 'sub', 'all', str(model), 'paired'))
        else:
            lines.append((item, label, slot, 'all', 'fallback', 'no-candidate'))
    header = [
        '# FFXI New Engine: authored item -> model table (Gates S4a and S4c, 2026-11-07).',
        '# ENGINE-AUTHORED CONTENT. The engine is its own server; these links are its',
        "# own database mapping, keyed by the engine's item IDs (user decision",
        '# 2026-11-07, superseding the "verified retail join only" policy). Built by',
        '# scripts/build-item-model-table.py from the owned-model candidate study',
        '# v64-retail-model-candidates-v3 (client-side assets and public appearance',
        '# lists used as visual references only) and reviewed.',
        '# Columns: item  label  slot  bodies  model  basis',
        '#   slot   head body hands legs feet main sub ranged (drawn) or an',
        '#          accessory/ammo slot (never drawn).',
        '#   bodies "all" or one body key; a body row overrides "all" for that body.',
        '#   model  the slot gear table ordinal of the body family; "none" draws',
        '#          nothing in the slot; "fallback" keeps the current presentation.',
        '#   basis  list (explicit-list ordinal) | list+viewer (viewer agrees) |',
        '#          viewer (viewer lead only) | list-empty (explicit empty entry) |',
        '#          review:<note> (conflict settled by rendering both) | artifact /',
        '#          authored (existing engine visuals) | paired (hand-to-hand drawn',
        '#          on the sub hand too) | invisible:accessory-slot (accessory or',
        '#          ammunition: the original PC gear tables draw no such slot) |',
        '#          engine-authored:<confidence>:<evidence> (S4c: chosen by rendering',
        '#          candidate ordinals of the owned files; confidence high/medium/low;',
        '#          evidence af-64+2n, toau-af, dancer-m210-f211, scholar-214,',
        '#          family:<mapped item>, look:<rendered look>; see the build script) |',
        '#          no-candidate (fallback kept).',
    ]
    with open(out, 'w') as f:
        f.write('\n'.join(header) + '\n')
        for line in lines:
            f.write('\t'.join(line) + '\n')
    counts = defaultdict(int)
    for line in lines:
        counts[line[5].split(':')[0]] += 1
    print(len(lines), dict(counts))


if __name__ == '__main__':
    main()
