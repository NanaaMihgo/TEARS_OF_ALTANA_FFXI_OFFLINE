#!/usr/bin/env python3
"""Unit tests for the game builder's step runner (scripts/build-game.py).
Run: python3 -B scripts/test-build-game.py"""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import types
import unittest

sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location('build_game', Path(__file__).with_name('build-game.py'))
bg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(bg)


class Runner(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        out = Path(self.tmp.name) / 'pkg'
        self.ctx = bg.Context(types.SimpleNamespace(data=None, out=str(out)))
        self.ctx.logs.mkdir(parents=True)
        self.saved = dict(bg.STEPS)
        bg.STEPS.clear()
        self.runs = []

    def tearDown(self):
        bg.STEPS.clear()
        bg.STEPS.update(self.saved)
        self.tmp.cleanup()

    def writer(self, files):
        def run(ctx, stage):
            self.runs.append(sorted(files))
            for rel, text in files.items():
                (stage / rel).parent.mkdir(parents=True, exist_ok=True)
                (stage / rel).write_text(text)
        return run

    def run_all(self, steps):
        with contextlib.redirect_stdout(io.StringIO()):
            return bg.run_all(self.ctx, {n: bg.STEPS[n] for n in steps}, 2, [])

    def test_dep_outside_selection_needs_its_record(self):
        bg.step('world:catalog', 'world', ['world.areas'], self.writer({'world.areas': 'a'}))
        bg.step('lines', 'front', ['zone.lines'], self.writer({'zone.lines': 'l'}), deps=['world:catalog'])
        bg.step('later', 'front', ['later.txt'], self.writer({'later.txt': 'x'}), deps=['lines'])
        bg.step('free', 'front', ['free.txt'], self.writer({'free.txt': 'f'}))
        failed = self.run_all(['lines', 'later', 'free'])
        self.assertIn('needs world:catalog', failed['lines'])
        self.assertEqual(failed['later'], 'skipped: a step it needs failed')
        self.assertNotIn('free', failed)
        self.assertEqual(self.runs, [['free.txt']])
        self.assertEqual(self.run_all(['world:catalog']), {})
        self.assertEqual(self.run_all(['lines', 'later', 'free']), {})
        self.assertEqual((self.ctx.out / 'zone.lines').read_text(), 'l')

    def test_undefined_dep_fails_the_step_not_the_build(self):
        bg.step('scenes', 'events', ['scenes.providers'], self.writer({'scenes.providers': 's'}),
                deps=['world:catalog'])
        failed = self.run_all(['scenes'])
        self.assertEqual(list(failed), ['scenes'])
        self.assertIn('needs world:catalog', failed['scenes'])

    def test_folder_output_records_every_file_and_drops_stale_ones(self):
        files = {'models/a.creature': '1', 'models/sub/b.creature': '22', 'models/models.list': '3'}
        bg.step('models', 'actors', ['models/'], lambda ctx, stage: self.writer(files)(ctx, stage))
        self.assertEqual(self.run_all(['models']), {})
        record = json.loads((self.ctx.state / 'models.json').read_text())
        self.assertEqual(sorted(record['files']), sorted(files))
        self.assertEqual((self.ctx.out / 'models/sub/b.creature').read_text(), '22')
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(bg.run_step(self.ctx, bg.STEPS['models']), 'up to date')
        del files['models/a.creature']
        files['models/c.creature'] = '4'
        record['key'] = 'from an earlier recipe'
        (self.ctx.state / 'models.json').write_text(json.dumps(record))
        self.assertEqual(self.run_all(['models']), {})
        self.assertFalse((self.ctx.out / 'models/a.creature').exists())
        self.assertTrue((self.ctx.out / 'models/c.creature').exists())

    def test_empty_folder_output_fails(self):
        bg.step('empty', 'actors', ['models/'], self.writer({}))
        failed = self.run_all(['empty'])
        self.assertIn('wrote nothing in models/', failed['empty'])

    def test_params_are_part_of_the_key(self):
        bg.step('b', 'world', ['b.bin'], self.writer({'b.bin': 'x'}), params='ROM/1/1.DAT\tbake-zone')
        self.assertEqual(self.run_all(['b']), {})
        self.assertEqual(self.run_all(['b']), {})
        self.assertEqual(len(self.runs), 1)
        bg.STEPS['b'].params = 'ROM/1/1.DAT\tbake-zone ; water --fishing'
        self.assertEqual(self.run_all(['b']), {})
        self.assertEqual(len(self.runs), 2)

    def test_compare_check_pairs_lines_whose_numbers_changed(self):
        ref = Path(self.tmp.name) / 'content.out'
        ref.write_text('INFO x\nPASS metadata area="A" actors=5\nPASS gone\nGAP g 1\n')
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertTrue(bg.compare_check(ref, 'PASS metadata area="A" actors=7\nPASS gone\nPASS new\n'))
            self.assertFalse(bg.compare_check(ref, 'PASS metadata area="A" actors=7\n'))
            self.assertFalse(bg.compare_check(ref, 'PASS metadata area="A" actors=5\nPASS gone\nFAIL x\n'))
            self.assertTrue(bg.compare_check(Path(self.tmp.name) / 'none.out', ''))
        self.assertIn('lost: PASS gone', out.getvalue())

    def test_compare_files_against_a_manifest(self):
        bg.step('s', 'core', ['a.txt', 'b.txt', 'c.txt'],
                self.writer({'a.txt': 'same', 'b.txt': 'mine', 'c.txt': 'new'}))
        self.assertEqual(self.run_all(['s']), {})
        ref = Path(self.tmp.name) / 'ref'
        ref.mkdir()
        sha = lambda t: bg.hashlib.sha256(t.encode()).hexdigest()
        (ref / 'manifest.json').write_text(json.dumps({'files': [
            {'path': 'a.txt', 'bytes': 4, 'sha256': sha('same')},
            {'path': 'b.txt', 'bytes': 5, 'sha256': sha('their')},
            {'path': 'd.txt', 'bytes': 1, 'sha256': sha('d')}]}))
        with contextlib.redirect_stdout(io.StringIO()):
            counts = bg.compare_files(self.ctx, ref)
        self.assertEqual(counts, {'identical': 1, 'differs': 1, 'new': 1, 'missing': 1})
        rows = (self.ctx.state / 'compare.tsv').read_text().splitlines()
        self.assertEqual([r.split('\t')[:2] for r in rows[1:]],
                         [['a.txt', 'identical'], ['b.txt', 'differs'], ['c.txt', 'new'], ['d.txt', 'missing']])


class Launch(unittest.TestCase):
    """launch.json and play.sh, both from scripts/game-recipe/launch.json."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def resolve(self, value, build):
        if isinstance(value, list):
            return ':'.join(self.resolve(v, build) for v in value)
        return str(build / value[len('{build}/'):]) if value.startswith('{build}/') else value

    def test_play_sh_runs_the_engine_as_launch_json_says(self):
        stage = self.root / 'stage'
        stage.mkdir()
        bg.write_launcher(None, stage)
        launch = json.loads((stage / 'launch.json').read_text())
        self.assertEqual(launch, bg.launch_description())
        self.assertEqual(launch['format'], 1)
        # A fake engine that prints its arguments and environment.
        (stage / 'engine').write_text('#!/bin/sh\nfor a in "$@"; do echo "ARG $a"; done\n'
                                      'env | grep ^FFXI_ | sort\n')
        (stage / 'engine').chmod(0o755)
        link = self.root / 'link'
        link.symlink_to(stage)   # play.sh resolves its folder without symlinks
        env = {'PATH': os.environ.get('PATH', '/usr/bin:/bin'), 'HOME': str(self.root / 'home')}
        want_env = {k: self.resolve(v, stage) for k, v in launch['env'].items()}
        want_env['FFXI_SAVE_DIR'] = str(self.root / 'home/.local/share/ffxi-new-engine/saves')
        modes = [([], launch['args'])] + [([f'--check-{c}'], a) for c, a in launch['checks'].items()]
        self.assertEqual([m[0] for m in modes[1:]],
                         [['--check-catalog'], ['--check-content'], ['--check-event-inputs']])
        for argv, args in modes:
            out = bg.subprocess.run([str(link / 'play.sh'), *argv], env=env, capture_output=True,
                                    text=True, check=True).stdout.splitlines()
            self.assertEqual([l[4:] for l in out if l.startswith('ARG ')],
                             [self.resolve(a, stage) for a in args])
            got = dict(l.split('=', 1) for l in out if l.startswith('FFXI_'))
            self.assertEqual(got, want_env)
        self.assertTrue((self.root / 'home/.local/share/ffxi-new-engine/saves').is_dir())
        bad = bg.subprocess.run([str(link / 'play.sh'), '--bogus'], env=env, capture_output=True)
        self.assertEqual(bad.returncode, 2)
        extra = bg.subprocess.run([str(link / 'play.sh'), '--check-content', 'x'], env=env,
                                  capture_output=True)
        self.assertNotEqual(extra.returncode, 0)
        usage = bg.subprocess.run([str(link / 'play.sh'), '--help'], env=env, capture_output=True,
                                  text=True).stdout
        self.assertTrue(usage.startswith('Start Tears of Altana Offline'))

    def test_the_engine_name_follows_the_platform_and_values_are_checked(self):
        self.assertEqual(bg.launch_description(windows=True)['engine'], 'engine.exe')
        self.assertEqual(bg.launch_description(windows=False)['engine'], 'engine')
        self.assertEqual(bg._sh_value("it's"), "'it'\\''s'")
        self.assertEqual(bg._sh_value(['{build}/a', '{build}/b/c']), '"$here/a:$here/b/c"')
        for bad in ('{build}/../x', '{build}/a b', '{build}/$(x)', 'x{build}/a'):
            with self.assertRaises(bg.StepFailed):
                bg._sh_value(bad)

    def test_progress_json_events(self):
        tmp = Runner('test_empty_folder_output_fails')
        tmp.setUp()
        self.addCleanup(tmp.tearDown)
        bg.step('ok', 'core', ['a.txt'], tmp.writer({'a.txt': 'a'}))
        bg.step('bad', 'core', ['models/'], tmp.writer({}))
        out = io.StringIO()
        bg.PROGRESS = True
        try:
            with contextlib.redirect_stdout(out):
                bg.run_all(tmp.ctx, dict(bg.STEPS), 1, [])
        finally:
            bg.PROGRESS = False
        lines = out.getvalue().splitlines()
        events = [json.loads(l[len('@progress '):]) for l in lines if l.startswith('@progress ')]
        self.assertEqual([(e['event'], e['step']) for e in events],
                         [('start', 'ok'), ('done', 'ok'), ('start', 'bad'), ('failed', 'bad')])
        self.assertIn('wrote nothing', events[-1]['error'])
        # The text lines are the same as without the option.
        self.assertEqual([l for l in lines if not l.startswith('@progress ')][0], '  start  ok')


class Bundles(unittest.TestCase):
    """world:<bundle> runs its recipe steps in order over fake tools."""

    def test_steps_chain_keep_an_unchanged_bundle_and_clean_up(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        tools = root / 'target' / 'release'
        (tools / 'examples').mkdir(parents=True)
        log = root / 'calls'

        def tool(path, body):
            path.write_text('#!/bin/sh\necho "$(basename $0) $*" >> ' + str(log) + '\n' + body)
            path.chmod(0o755)
        tool(tools / 'viewer', 'printf raw > "$3"\n')
        # bake_zone_water: checks the one catalog row, writes nothing (bundle unchanged)
        tool(tools / 'examples' / 'bake_zone_water',
             'tail -n 1 "$1" | cut -f 3 >> ' + str(log) + '\n'
             'mkdir "$3"; printf "head\\nrow\\n" > "$3/water.tsv"\n')
        for name in ('add_cure_visuals', 'add_stone_visuals'):
            tool(tools / 'examples' / name, 'cat "$1" > "$5"; printf +%s "$(basename $0)" >> "$5"\n')
        ctx = bg.Context(types.SimpleNamespace(data=str(root / 'install'), out=str(root / 'pkg')))
        ctx.target = root / 'target'
        ctx.logs.mkdir(parents=True)
        name = next(n for n, s in bg.STEPS.items() if n.startswith('world:') and s.params and
                    s.params.split('\tordinal ')[0].endswith(
                        'add_stone_visuals {in} ROM/11/32.DAT 0x1820 0x1930 {out} ; water --fishing'))
        stage = root / 'stage'
        stage.mkdir()
        bg.STEPS[name].run(ctx, stage)
        bundle = name[len('world:'):]
        self.assertEqual((stage / bundle).read_text(), 'raw+add_cure_visuals+add_stone_visuals')
        self.assertFalse((ctx.state / 'intermediate' / 'bundles' / bundle).exists())
        lines = log.read_text().splitlines()
        calls = [l.split()[0] for l in lines[:-1]]
        self.assertEqual(calls, ['viewer', 'add_cure_visuals', 'add_stone_visuals', 'bake_zone_water'])
        self.assertIn('--fishing', lines[-2])
        # The water step's catalog row names the zone's ordinal, from the
        # row's population plan (no .area exists before the bundle).
        self.assertEqual(lines[-1], 'ordinal:' + bg.STEPS[name].params.split('\tordinal ')[1])

    def test_a_catalog_row_bakes_its_files_from_their_plans(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / 'target' / 'release' / 'examples').mkdir(parents=True)
        log = root / 'calls'
        tool = root / 'target' / 'release' / 'examples' / 'world_plan'
        tool.write_text('#!/bin/sh\necho "$*" > ' + str(log) + '\n')
        tool.chmod(0o755)
        ctx = bg.Context(types.SimpleNamespace(data=str(root / 'install'), out=str(root / 'pkg')))
        ctx.target = root / 'target'
        ctx.logs.mkdir(parents=True)
        stage = root / 'stage'
        stage.mkdir()
        s = bg.STEPS['world:west-ronfaure.area']
        self.assertEqual(s.deps, ['world:ronfaure.bin', 'world:rigs'])
        self.assertEqual(s.outputs, ['west-ronfaure.area', 'west-ronfaure.objective',
                                     'west-ronfaure.presentation', 'west-ronfaure.loot',
                                     'west-ronfaure.shop'])
        self.assertIn('scripts/game-recipe/world/west-ronfaure.area-plan', s.inputs)
        s.run(ctx, stage)
        words = log.read_text().split()
        self.assertEqual(words[0], 'bake')
        self.assertEqual(words[1:4], [str(ctx.out / 'ronfaure.bin'), str(bg.RECIPE / 'world'), str(stage)])
        self.assertEqual(words[6:], [str(ctx.out / 'west-ronfaure.creatures'), 'west-ronfaure.area',
                                     'west-ronfaure.objective', 'west-ronfaure.presentation',
                                     'west-ronfaure.loot', 'west-ronfaure.shop'])
        # A row without objective or loot passes - for them.
        row = bg.STEPS['world:southern-san-doria.area']
        self.assertEqual(row.outputs, ['southern-san-doria.area', 'southern-san-doria.presentation',
                                       'southern-san-doria.shop'])

    def test_every_catalog_bundle_has_one_step(self):
        catalog = (bg.RECIPE / 'world' / 'world.areas').read_text().splitlines()[1:]
        named = {l.split('\t')[1] for l in catalog if l and not l.startswith('#')}
        steps = {n[len('world:'):] for n, s in bg.STEPS.items() if s.group == 'world' and n.endswith('.bin')}
        self.assertEqual(steps, named)
        self.assertEqual(len(steps), 186)
        self.assertEqual(set(bg.STEPS['world:bundles'].deps), {f'world:{b}' for b in named})
        self.assertIn('world:bundles', bg.STEPS['world:catalog'].deps)

    def test_every_catalog_row_has_one_step_and_world_holds_only_plans(self):
        catalog = [l.split('\t') for l in (bg.RECIPE / 'world' / 'world.areas').read_text().splitlines()[1:]
                   if l and not l.startswith('#')]
        rows = {f'world:{r[2]}' for r in catalog}
        self.assertEqual(len(rows), 186)
        self.assertTrue(rows <= set(bg.STEPS['world:catalog'].deps))
        files = {p.name for p in (bg.RECIPE / 'world').iterdir()}
        planned = {f'{n}-plan' for r in catalog for n in r[2:7] if n != '-'}
        self.assertEqual(files - planned, {'world.areas', 'rank-ten.connections', 'jungle.connections'})
        self.assertEqual(len(planned), 462)
        self.assertEqual(bg.STEPS['world:areas'].outputs,
                         ['world.areas', 'jungle.connections', 'rank-ten.connections'])


if __name__ == '__main__':
    unittest.main()
