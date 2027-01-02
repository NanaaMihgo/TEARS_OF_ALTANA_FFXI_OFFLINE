#!/usr/bin/env python3
"""Isolated checks for cache safety and timing/failure reporting; no real cache deletion."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
import unittest.mock
import fcntl

HERE = Path(__file__).resolve().parent

def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE/file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

cache = load('cache', 'build-cache.py')
dev = load('dev', 'dev-check.py')
release_notes = load('release_notes', 'release-notes.py')
fetch_release = load('fetch_release', 'fetch-release.py')
triggers = load('triggers', 'compare-triggers.py')


class Tools(unittest.TestCase):
    def test_cache_budget_preserves_packages_tools_hardlinks_and_recent_cache(self):
        with tempfile.TemporaryDirectory() as temp:
            target = Path(temp)/'target'
            deps = target/'debug/deps'; deps.mkdir(parents=True)
            packages = target/'owned-zone-discovery'; packages.mkdir()
            tool = target/'debug/viewer'; tool.write_bytes(b'x'*8192)
            asset = packages/'owned.asset'; asset.write_bytes(b'a'*8192)
            os.link(tool, deps/'viewer-0123456789abcdef')
            os.link(asset, deps/'protected-package')
            old = deps/'old.rlib'; old.write_bytes(b'o'*8192); os.utime(old, ns=(1, 1))
            new = deps/'new.rlib'; new.write_bytes(b'n'*8192)
            bound = new.stat().st_blocks*512
            before = {p:p.read_bytes() for p in (tool, asset, new)}
            report = cache.trim(target, bound, apply=False)
            self.assertTrue(report['over_budget']); self.assertTrue(old.exists())
            report = cache.locked_trim(target, bound, apply=True)
            self.assertFalse(old.exists()); self.assertFalse(report['over_budget'])
            for path, data in before.items(): self.assertEqual(path.read_bytes(), data)
            self.assertTrue((deps/'protected-package').exists())
            # Under-budget maintenance must not discard the retained cache.
            report = cache.locked_trim(target, bound, apply=True)
            self.assertEqual(report['reclaimed_bytes'], 0)

    def test_cache_trims_an_incremental_session_whole_or_not_at_all(self):
        with tempfile.TemporaryDirectory() as temp:
            target = Path(temp)/'target'
            old = target/'debug/incremental/formats-0123/s-old'; old.mkdir(parents=True)
            new = target/'debug/incremental/formats-0123/s-new'; new.mkdir(parents=True)
            for name in ('a.bc', 'b.o', 'dep-graph.bin'):
                (old/name).write_bytes(b'o'*8192)
                (new/name).write_bytes(b'n'*8192)
            # The old session's files have mixed ages; one is as new as the
            # new session, so trimming file by file would split the session.
            os.utime(old/'a.bc', ns=(1, 1)); os.utime(old/'b.o', ns=(2, 2))
            for name in ('a.bc', 'b.o', 'dep-graph.bin'):
                os.utime(new/name, ns=(10, 10))
            os.utime(old/'dep-graph.bin', ns=(5, 5))
            bound = sum((new/n).stat().st_blocks*512 for n in ('a.bc', 'b.o', 'dep-graph.bin'))
            report = cache.locked_trim(target, bound, apply=True)
            self.assertFalse(old.exists())
            for name in ('a.bc', 'b.o', 'dep-graph.bin'):
                self.assertTrue((new/name).exists())
            self.assertFalse(report['over_budget'])
            # A budget below one session removes it whole too, never in part.
            report = cache.locked_trim(target, bound - 1, apply=True)
            self.assertFalse(new.exists())

    def test_cache_refuses_active_cargo_lock_and_symlinked_cache(self):
        with tempfile.TemporaryDirectory() as temp:
            target = Path(temp)/'target'; base = target/'debug'; base.mkdir(parents=True)
            with open(base/'.cargo-lock', 'a+') as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                with self.assertRaises(BlockingIOError): cache.locked_trim(target, 0, True)
            outside = Path(temp)/'outside'; outside.mkdir()
            (outside/'keep').write_text('safe')
            (base/'deps').symlink_to(outside, target_is_directory=True)
            with self.assertRaises(ValueError): cache.locked_trim(target, 0, True)
            self.assertEqual((outside/'keep').read_text(), 'safe')

    def test_runner_preserves_failure_and_records_separate_build_timing(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root/'crates').mkdir(); (root/'scripts').mkdir()
            for file in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml'):
                (root/file).write_text('fixture')
            cargo = root/'cargo'
            cargo.write_text('#!/usr/bin/env python3\nimport json,sys\nprint(json.dumps({"reason":"build-finished","success":True}))\nprint("test result: FAILED. fixture")\nsys.exit(7)\n')
            cargo.chmod(0o755)
            with contextlib.redirect_stdout(io.StringIO()):
                code = dev.run([str(cargo), 'test'], 'fixture-failure', root)
            self.assertEqual(code, 7)
            reports = list((root/'target/dev-tools').glob('*fixture-failure.json'))
            self.assertEqual(len(reports), 1)
            report = json.loads(reports[0].read_text())
            self.assertEqual(report['exit_code'], 7)
            self.assertIsNotNone(report['compile_seconds'])
            self.assertIsNotNone(report['post_build_seconds'])
            self.assertTrue(report['source_unchanged'])
            self.assertIn('--offline', report['command'])
            self.assertIn('--message-format=json-render-diagnostics', report['command'])


    def test_runner_does_not_certify_source_changed_during_successful_check(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root/'crates').mkdir(); (root/'scripts').mkdir()
            for file in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml'):
                (root/file).write_text('fixture')
            command = ['python3', '-c', "from pathlib import Path;Path('crates/changed.rs').write_text('changed')"]
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(dev.run(command, 'source-changed', root), 2)
            report = json.loads(next((root/'target/dev-tools').glob('*source-changed.json')).read_text())
            self.assertFalse(report['source_unchanged'])
            self.assertEqual(report['exit_code'], 2)
            self.assertEqual(report['child_exit_code'], 0)
            self.assertIsNone(report['compile_seconds'])

    def test_owned_env_cargo_keeps_audit_input_and_separate_timing(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root/'crates').mkdir(); (root/'scripts').mkdir()
            for file in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml'):
                (root/file).write_text('fixture')
            cargo = root/'cargo'
            cargo.write_text('#!/usr/bin/env python3\nimport json,os,sys\nassert os.environ["FFXI_DATA_DIR"] == "/fixture-owned"\nassert "--offline" in sys.argv\nassert "--message-format=json-render-diagnostics" in sys.argv\nprint(json.dumps({"reason":"build-finished","success":True}))\n')
            cargo.chmod(0o755)
            command = ['env', 'FFXI_DATA_DIR=/fixture-owned', str(cargo), 'test']
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(dev.run(command, 'owned-env', root), 0)
            report = json.loads(next((root/'target/dev-tools').glob('*owned-env.json')).read_text())
            self.assertEqual(report['command'][:3], command[:3])
            self.assertIsNotNone(report['compile_seconds'])
            self.assertIsNotNone(report['post_build_seconds'])
            self.assertTrue(report['source_unchanged'])

    def test_env_cargo_cannot_override_managed_target_or_timing(self):
        for command in [
            ['env', 'CARGO_TARGET_DIR=/other', 'cargo', 'test'],
            ['env', 'FFXI_DATA_DIR=/fixture', 'cargo', 'test', '--target-dir=/other'],
            ['env', 'FFXI_DATA_DIR=/fixture', 'cargo', 'test', '--message-format=json'],
        ]:
            with self.subTest(command=command), self.assertRaises(ValueError):
                dev.prepare_command(command)


pets = load('field_pets', 'field-pets.py')


def insert(table, *values):
    def sql(v):
        return "'" + v.replace("'", "\\'") + "'" if isinstance(v, str) else str(v)
    return f"INSERT INTO `{table}` VALUES ({','.join(sql(v) for v in values)});\n"


def pool(pool_id, job, look, spells=0):
    # poolid name packet_name family modelid mJob sJob, then fields up to
    # spellList (index 21) and past it.
    fields = [pool_id, f'Pool_{pool_id}', f'Pool_{pool_id}', 1]
    head = insert('mob_pools', *fields)
    model = f'0x0000{look & 0xff:02X}{look >> 8:02X}' + '00' * 16
    rest = [job, job] + [0] * 14 + [spells] + [0] * 4
    return head[:-3] + f',{model},' + ','.join(map(str, rest)) + ');\n'


class FieldPets(unittest.TestCase):
    """scripts/field-pets.py on a made-up LandSandBoat tree and repository."""

    def fixture(self, temp):
        lsb, repo = Path(temp)/'lsb', Path(temp)/'repo'
        (lsb/'sql').mkdir(parents=True)
        z = lambda zone, index: 0x01000000 | zone << 12 | index
        # Zone 100: a beastmaster, two summoners (one with no summoning
        # spell), two dragoons (one without the job special mixin), a master
        # the engine does not place. Zone 101: no room for its pet.
        masters = [
            (z(100, 0x10), 9, 'Goblin_Tamer', 1),
            (z(100, 0x20), 15, 'Yagudo_Caller', 2),
            (z(100, 0x30), 15, 'Mute_Caller', 3),
            (z(100, 0x40), 14, 'Kindred_Lancer', 4),
            (z(100, 0x50), 14, 'Plain_Lancer', 4),
            (z(100, 0x60), 9, 'Unplaced_Tamer', 1),
            (z(101, 0x10), 9, 'Crowded_Tamer', 1),
        ]
        sql = {'mob_pets': '', 'mob_spawn_points': '', 'mob_groups': '', 'mob_pools': '',
               'mob_spell_lists': '', 'zone_settings': ''}
        for master, job, name, group in masters:
            sql['mob_pets'] += insert('mob_pets', master, 1, job, name, 'Pet')
            sql['mob_spawn_points'] += insert('mob_spawn_points', master, name, name.replace('_', ' '), group, 1.0, 2.0, 3.0, 0)
            sql['mob_spawn_points'] += insert('mob_spawn_points', master + 1, 'Its_Pet', "Goblin's Bat", 9, 10.5, -2.25, 30.0, 0)
        for zone in (100, 101):
            for group, pool_id in ((1, 1), (2, 2), (3, 3), (4, 4)):
                sql['mob_groups'] += insert('mob_groups', group, pool_id, zone, 'G', 0, 0, 0, 0, 0, 10, 12, 0)
            sql['mob_groups'] += insert('mob_groups', 9, 10, zone, 'Pet', 0, 0, 0, 0, 0, 20, 22, 0)
            sql['zone_settings'] += insert('zone_settings', zone, 2, '127.0.0.1', 54230, f'Zone_{zone}', 0)
        sql['mob_pools'] = (pool(1, 9, 256) + pool(2, 15, 256, spells=5) + pool(3, 15, 256)
                            + pool(4, 14, 256) + pool(10, 1, 256))
        sql['mob_spell_lists'] = insert('mob_spell_lists', 'Caller', 5, 290, 1, 99)
        for table, text in sql.items():
            (lsb/'sql'/f'{table}.sql').write_text(text, encoding='utf-8')
        mobs = lsb/'scripts'/'zones'/'Zone_100'/'mobs'; mobs.mkdir(parents=True)
        (mobs/'Kindred_Lancer.lua').write_text("mixins = { require('scripts/mixins/job_special') }\n", encoding='utf-8')
        (mobs/'Plain_Lancer.lua').write_text('local entity = {}\n', encoding='utf-8')
        # The repository's tables.
        for path in (pets.MOB_PETS, pets.QUEST_SPAWNS, pets.MONSTER_MODELS, pets.FIELD_SPAWNS,
                     pets.FISHING_MOBS):
            (repo/path).parent.mkdir(parents=True, exist_ok=True)
        field = 'FFXI_FIELD_SPAWNS 4\n' + ''.join(
            f'{m >> 12 & 0xfff}\t0x{m:08x}\t{m & 0xfff}\t{n.replace("_", " ")}\t11\n'
            for m, _, n, _ in masters if n != 'Unplaced_Tamer')
        (repo/pets.FIELD_SPAWNS).write_text(field, encoding='utf-8')
        (repo/pets.MOB_PETS).write_text('FFXI_MOB_PETS 2\n# held\n01064900\t01064901\tstays\t0/60\n', encoding='utf-8')
        (repo/pets.QUEST_SPAWNS).write_text('# quest\n100\t17189121\tX\t1\t2\t3\t5\t5\t256\tpet\n', encoding='utf-8')
        (repo/pets.MONSTER_MODELS).write_text(
            '# models\nlsb-model:256\tbat\t256\tROM/1/1.DAT\towned\t1.00\t00000000000000aa\tmedium\tbat\n',
            encoding='utf-8')
        (repo/pets.FISHING_MOBS).write_text('# none\n', encoding='utf-8')
        (repo/pets.PLANS).mkdir(parents=True)
        (repo/pets.PLANS/'a.area-plan').write_text('FFXI_AREA_PLAN 1\nordinal 100\n1 2 3 4 5 6 7\nfield-spawns\n', encoding='utf-8')
        crowd = ''.join(f'{i} 2 3 4 5 6 7\n' for i in range(pets.MAX_ACTORS - pets.MARGIN - 1))
        (repo/pets.PLANS/'b.area-plan').write_text(f'ordinal 101\n{crowd}', encoding='utf-8')
        return lsb, repo

    def test_masters_call_by_their_jobs_and_the_bound_holds(self):
        with tempfile.TemporaryDirectory() as temp:
            lsb, repo = self.fixture(temp)
            tables, report = pets.generate(pets.Lsb(lsb), repo)
            _, mp, _ = tables[pets.MOB_PETS]
            self.assertEqual([l for l in mp if not l.startswith('#')], [
                '01064010\t01064011\tstays\t0/70',
                '01064020\t01064021\tfalls\t0/70',
                '01064040\t01064041\tstays\t2/-@50',
            ])
            _, qs, _ = tables[pets.QUEST_SPAWNS]
            self.assertEqual(qs[0], "100\t17186833\tGoblin's Bat\t10.500\t-2.250\t30.000\t20\t22\t256\tpet\ttroop")
            _, mm, _ = tables[pets.MONSTER_MODELS]
            self.assertTrue(mm[0].startswith('entity:01064011\tbat\t256\tROM/1/1.DAT\towned\t1.00\t00000000000000aa\tmedium\t'))
            left = {l.split('\t')[0]: l.split('\t')[2] for l in report[1:]}
            self.assertEqual(report[0], '3 field masters carried, 3 left out')
            self.assertIn('no summoning spell', left['01064030'])
            self.assertIn('job_special', left['01064050'])
            self.assertIn('actor bound', left['01065010'])

    def test_check_compares_the_committed_blocks_and_out_is_a_new_folder(self):
        with tempfile.TemporaryDirectory() as temp:
            lsb, repo = self.fixture(temp)
            args = ['--lsb', str(lsb), '--repo', str(repo)]
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(pets.main(args + ['--check']), 1)
                out = Path(temp)/'out'
                self.assertEqual(pets.main(args + ['--out', str(out)]), 0)
                with self.assertRaises(SystemExit):
                    pets.main(args + ['--out', str(out)])
                for path in (pets.MOB_PETS, pets.QUEST_SPAWNS, pets.MONSTER_MODELS):
                    text = (out/path.name).read_text(encoding='utf-8')
                    self.assertIn(pets.BEGIN, text)
                    (repo/path).write_text(text, encoding='utf-8')
                self.assertEqual(pets.main(args + ['--check']), 0)
                # The rows outside the block are kept as they were.
                self.assertIn('01064900\t01064901\tstays\t0/60\n', (repo/pets.MOB_PETS).read_text(encoding='utf-8'))
                text = (repo/pets.MOB_PETS).read_text(encoding='utf-8').replace('0/70', '0/71', 1)
                (repo/pets.MOB_PETS).write_text(text, encoding='utf-8')
                self.assertEqual(pets.main(args + ['--check']), 1)


class CompareTriggers(unittest.TestCase):
    # Made up for this test, in the shape of the scripts the tool reads.
    SCRIPT = """
local quest = Quest:new(xi.questLog.NORTH, xi.quest.id.north.A_TEST)
local handOver = function(player, npc, trade)
    if npcUtil.tradeHasExactly(trade, xi.item.PEBBLE) then
        if player:getFameLevel(1) > 2 then
            return quest:progressEvent(12)
        end
    end
end
quest.sections = {
    {
        check = function(player, status) return status == 0 end,
        [xi.zone.TOWN] = {
            ['Somebody'] = { onTrade = handOver, onTrigger = quest:event(11) },
            ['Other'] = quest:progressEvent(13, 0, 5),
            onZoneIn = function(player) return 14 end,
            onEventFinish = {
                [12] = function(player) quest:complete(player) end,
                [15] = function(player) quest:begin(player) end,
            },
        },
        [xi.zone.FIELD] = { ['A_Beast'] = { onMobDeath = function(mob) quest:setVar(1) end } },
    },
}
"""

    def checkout(self, root):
        for name, text in {
            'enum/zone.lua': 'TOWN = 1,\nFIELD = 2,\n', 'enum/item.lua': 'PEBBLE = 77,\n',
            'enum/key_item.lua': 'NOTE = 3,\n', 'enum/quest_log.lua': 'NORTH = 0,\n',
            'globals/quests.lua': '    [xi.quest.area[xi.questLog.NORTH]] =\n    {\n        A_TEST = 4,\n    },\n',
            'quests/north/A_Test.lua': self.SCRIPT,
        }.items():
            path = root/'scripts'/name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding='utf-8')
        (root/'scripts/missions').mkdir()

    def test_a_script_is_read_by_its_nesting(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.checkout(root)
            names = {'zone': {'TOWN': 1, 'FIELD': 2}, 'item': {'PEBBLE': 77}, 'key': {}}
            s = triggers.Script(root/'scripts/quests/north/A_Test.lua', names)
        self.assertEqual(s.rows, [(1, 'Somebody', 'onTrade', 12, True), (1, 'Somebody', 'onTrigger', 11, False),
                                  (1, 'Other', 'onTrigger', 13, True), (1, '-', 'onZoneIn', 14, True)])
        self.assertEqual(dict(s.finish), {(1, 12): {'complete'}, (1, 15): {'begin'}})
        self.assertEqual((s.asks, s.kills), ({77}, {(2, 'A_Beast')}))

    def test_what_the_game_lacks_is_listed(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            self.checkout(root)
            ours = root/'ours.tsv'
            ours.write_text('step\tquest:0:4\tend\t1\tNobody\t12\ttalk\t-\t-\n'
                            'step\tquest:0:4\tbegin\t1\tOther\t13\ttalk\t-\t-\n', encoding='utf-8')
            argv = ['compare-triggers.py', '--lsb', str(root), '--ours', str(ours), '--out', str(root/'out')]
            with unittest.mock.patch('sys.argv', argv), contextlib.redirect_stdout(io.StringIO()):
                triggers.main()
            rows = [line.split('\t') for line in (root/'out/missing.tsv').read_text().splitlines()[1:]]
            self.assertEqual([(r[0], r[6]) for r in rows], [('carries on', '15'), ('scene', '14'), ('says', '11')])
            self.assertIn('\tSomebody\tnobody', (root/'out/who.tsv').read_text())
            self.assertIn('\t77\t-', (root/'out/items.tsv').read_text())


class PublicTree(unittest.TestCase):
    def test_a_quoted_message_line_is_flagged_and_a_cited_number_is_not(self):
        tree = load('public_tree', 'check-public-tree.py')
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root/'quoted.rs').write_text(
                'evidence: "237/503 msgs 7530-7543 \'take this to the far cave now\'",\n',
                encoding='utf-8')
            (root/'cited.rs').write_text(
                'evidence: "237/503 msgs 7530-7543 (the cave named); quest \'Two Words\'",\n'
                '// msg 12 \'four words quoted here\' as LandSandBoat quotes it\n',
                encoding='utf-8')
            found = tree.check(root)
            self.assertEqual([w for w, _ in found], ['quoted.rs:1'])
            self.assertIn('quoted message text', found[0][1])


class ReleaseNotes(unittest.TestCase):
    def tree(self, version, changelog):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        root = Path(d.name)
        (root / 'Cargo.toml').write_text(f'[workspace.package]\nversion = "{version}"\n', encoding='utf-8')
        (root / 'CHANGELOG.md').write_text(changelog, encoding='utf-8')
        return root

    def test_notes_are_the_versions_section_and_the_tag_must_match(self):
        root = self.tree('1.2.0', '# Changelog\n\n## 1.2.0\n\nNew.\n\n## 1.1.0\n\nOld.\n')
        self.assertEqual(release_notes.notes('v1.2.0', root), 'New.\n')
        with self.assertRaises(SystemExit):
            release_notes.notes('v1.1.0', root)
        with self.assertRaises(SystemExit):
            release_notes.notes('v1.2.0', self.tree('1.2.0', '## 1.1.0\n\nOld.\n'))

    def test_a_release_candidate_uses_its_own_section_else_its_releases(self):
        root = self.tree('1.3.0-rc2', '# Changelog\n\n## 1.3.0\n\nComing.\n\n## 1.2.0\n\nOld.\n')
        self.assertEqual(release_notes.notes('v1.3.0-rc2', root), 'Coming.\n')
        own = self.tree('1.3.0-rc2', '## 1.3.0-rc2\n\nThis candidate.\n\n## 1.3.0\n\nComing.\n')
        self.assertEqual(release_notes.notes('v1.3.0-rc2', own), 'This candidate.\n')
        with self.assertRaises(SystemExit):
            release_notes.notes('v1.3.0', root)
        with self.assertRaises(SystemExit):
            release_notes.notes('v1.3.0-rc2', self.tree('1.3.0-rc2', '## 1.2.0\n\nOld.\n'))
        self.assertTrue(release_notes.prerelease('v1.3.0-rc2'))
        self.assertFalse(release_notes.prerelease('v1.3.0'))

    def test_repository_links_point_at_the_tag_on_a_release_page(self):
        root = self.tree('1.2.0', '## 1.2.0\n\nSee [status](docs/STATUS.md), [site](https://example.org/a) and [top](#top).\n')
        self.assertEqual(
            release_notes.notes('v1.2.0', root, repo='owner/name'),
            'See [status](https://github.com/owner/name/blob/v1.2.0/docs/STATUS.md), '
            '[site](https://example.org/a) and [top](#top).\n')
        self.assertIn('(docs/STATUS.md)', release_notes.notes('v1.2.0', root))

    def test_the_repository_changelog_covers_its_version(self):
        version = release_notes.workspace_version()
        self.assertTrue(release_notes.notes(f'v{version}').strip())


class FetchRelease(unittest.TestCase):
    """fetch-release.py against a releases API served from this machine."""

    def serve(self, releases, files):
        import http.server
        import threading

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(handler):
                path = handler.path.split('?')[0]
                if path == '/repos/x/y/releases':
                    body = json.dumps(releases(self.base)).encode()
                elif path.lstrip('/') in files:
                    body = files[path.lstrip('/')]
                else:
                    handler.send_error(404)
                    return
                handler.send_response(200)
                handler.send_header('Content-Length', str(len(body)))
                handler.end_headers()
                handler.wfile.write(body)

        server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.base = f'http://127.0.0.1:{server.server_address[1]}'
        return self.base + '/repos/x/y'

    def archive(self, name, extra=None):
        """A release archive for this system: (file name, bytes)."""
        import tarfile
        import zipfile
        members = {f'{name}/{fetch_release.LAUNCHER}': b'launcher',
                   f'{name}/RELEASE.json': b'{}', **(extra or {})}
        out = io.BytesIO()
        if fetch_release.WINDOWS:
            with zipfile.ZipFile(out, 'w') as z:
                for path, data in members.items():
                    z.writestr(path, data)
        else:
            with tarfile.open(fileobj=out, mode='w:gz') as t:
                for path, data in members.items():
                    info = tarfile.TarInfo(path)
                    info.size, info.mode = len(data), 0o755
                    t.addfile(info, io.BytesIO(data))
        return name + ('.zip' if fetch_release.WINDOWS else '.tar.gz'), out.getvalue()

    def release(self, tag, file, digest=None, prerelease=False):
        import hashlib
        name, data = file
        sums = (digest or hashlib.sha256(data).hexdigest()) + f'  {name}\n'
        files = {name: data, name + '.sha256': sums.encode()}
        row = lambda base: {'tag_name': tag, 'prerelease': prerelease, 'draft': False, 'assets': [
            {'name': n, 'size': len(d), 'browser_download_url': f'{base}/{n}'} for n, d in files.items()]}
        return row, files

    def run_tool(self, *argv):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            fetch_release.main(list(argv))
        return [json.loads(l[len('@update '):]) for l in out.getvalue().splitlines()
                if l.startswith('@update ')]

    def stem(self, version):
        return f'tears-of-altana-offline-v{version}-x86_64-' + ('windows' if fetch_release.WINDOWS else 'linux')

    def test_versions_order_with_prereleases_before_their_release(self):
        key = fetch_release.version_key
        self.assertLess(key('0.140.1'), key('v0.140.2-rc1'))
        self.assertLess(key('0.140.2-rc1'), key('0.140.2-rc2'))
        self.assertLess(key('0.140.2-rc10'), key('0.140.2'))
        self.assertLess(key('0.140.9'), key('0.141.0'))
        self.assertIsNone(key('nightly'))

    def test_check_names_the_newest_release_and_skips_prereleases_unless_asked(self):
        old, f1 = self.release('v1.2.0', self.archive(self.stem('1.2.0')))
        new, f2 = self.release('v1.3.0', self.archive(self.stem('1.3.0')))
        rc, f3 = self.release('v1.4.0-rc1', self.archive(self.stem('1.4.0-rc1')), prerelease=True)
        api = self.serve(lambda base: [old(base), rc(base), new(base)], {**f1, **f2, **f3})
        [latest] = self.run_tool('--api', api, 'check', '--current', '1.2.0')
        self.assertEqual((latest['version'], latest['newer'], latest['prerelease']), ('1.3.0', True, False))
        [same] = self.run_tool('--api', api, 'check', '--current', '1.3.0')
        self.assertFalse(same['newer'])
        [pre] = self.run_tool('--api', api, 'check', '--current', '1.3.0', '--prerelease')
        self.assertEqual((pre['version'], pre['newer'], pre['prerelease']), ('1.4.0-rc1', True, True))

    def test_fetch_unpacks_a_checked_archive_once(self):
        row, files = self.release('v1.3.0', self.archive(self.stem('1.3.0')))
        api = self.serve(lambda base: [row(base)], files)
        with tempfile.TemporaryDirectory() as d:
            events = self.run_tool('--api', api, 'fetch', '--into', d)
            folder = Path(d) / self.stem('1.3.0')
            self.assertEqual(events[-1]['event'], 'unpacked')
            self.assertEqual((events[-1]['folder'], events[-1]['fresh']), (str(folder), True))
            self.assertEqual((folder / fetch_release.LAUNCHER).read_bytes(), b'launcher')
            self.assertEqual(sorted(p.name for p in Path(d).iterdir()), [folder.name])
            again = self.run_tool('--api', api, 'fetch', '--into', d)
            self.assertEqual([(e['event'], e['fresh']) for e in again], [('unpacked', False)])

    def test_fetch_refuses_a_wrong_checksum_and_an_archive_that_leaves_its_folder(self):
        bad, f1 = self.release('v1.3.0', self.archive(self.stem('1.3.0')), digest='0' * 64)
        api = self.serve(lambda base: [bad(base)], f1)
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(SystemExit, 'checksum'):
                self.run_tool('--api', api, 'fetch', '--into', d)
            self.assertEqual(list(Path(d).iterdir()), [])
        out, f2 = self.release('v1.3.0', self.archive(self.stem('1.3.0'), {'../escaped': b'x'}))
        api = self.serve(lambda base: [out(base)], f2)
        with tempfile.TemporaryDirectory() as d:
            inner = Path(d) / 'in'
            inner.mkdir()
            with self.assertRaisesRegex(SystemExit, 'unsafe'):
                self.run_tool('--api', api, 'fetch', '--into', str(inner))
            self.assertEqual(list(inner.iterdir()), [])
            self.assertFalse((Path(d) / 'escaped').exists())

    def test_only_the_projects_release_addresses_are_asked(self):
        ok = lambda url: fetch_release.allowed(url, fetch_release.API)
        self.assertTrue(ok(fetch_release.API + '/releases?per_page=30'))
        self.assertTrue(ok(fetch_release.DOWNLOADS + 'v1.0.0/a.tar.gz'))
        self.assertFalse(ok('https://example.org/a.tar.gz'))
        self.assertFalse(ok('https://github.com/somebody/else/releases/download/v1/a.tar.gz'))
        self.assertFalse(ok(fetch_release.DOWNLOADS.replace('https', 'http') + 'v1.0.0/a.tar.gz'))
        self.assertFalse(ok('file:///etc/passwd'))
        redirect = fetch_release.HttpsOnly()
        with self.assertRaises(fetch_release.urllib.error.URLError):
            redirect.redirect_request(None, None, 302, '', {}, 'http://example.org/a')

    def test_a_download_larger_than_the_release_says_is_stopped(self):
        name, data = self.archive(self.stem('1.3.0'))
        row, files = self.release('v1.3.0', (name, data))
        small = lambda base: {**row(base), 'assets': [{**a, 'size': 10} for a in row(base)['assets']]}
        api = self.serve(lambda base: [small(base)], files)
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(SystemExit, 'larger'):
                self.run_tool('--api', api, 'fetch', '--into', d)
            self.assertEqual(list(Path(d).iterdir()), [])


if __name__ == '__main__':
    unittest.main()
