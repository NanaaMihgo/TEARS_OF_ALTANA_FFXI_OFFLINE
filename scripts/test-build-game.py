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
import threading
import types
import unittest

sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location('build_game', Path(__file__).with_name('build-game.py'))
bg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(bg)
bg.load_recipe('full')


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

    @unittest.skipIf(os.name == 'nt', 'the fake viewer is a script, which Windows cannot run as a program')
    def test_a_run_keeps_the_areas_of_the_build_in_place_first(self):
        # No catalog yet (a first build): the engine is not asked.
        calls = Path(self.tmp.name) / 'calls'
        viewer = Path(self.tmp.name) / 'viewer'
        viewer.write_text('#!/usr/bin/env python3\nimport sys\n'
                          f'open({str(calls)!r}, "a").write(" ".join(sys.argv[1:]) + "\\n")\n'
                          'print("kept 2 area(s)")\n')
        viewer.chmod(0o755)
        self.ctx.tool = lambda name: viewer
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            bg.keep_areas(self.ctx)
        self.assertFalse(calls.exists())
        # A build in place: its catalog's areas are kept beside it.
        self.ctx.out.mkdir(parents=True, exist_ok=True)
        (self.ctx.out / 'world.areas').write_text('FFXI_AREAS_V1\n')
        with contextlib.redirect_stdout(out):
            bg.keep_areas(self.ctx)
        self.assertEqual(calls.read_text().split(),
                         ['--keep-areas', str(self.ctx.out / 'world.areas'),
                          str(self.ctx.out / bg.KEPT_AREAS)])
        self.assertIn('kept 2 area(s) of the build in place', out.getvalue())
        # A failing engine is reported; the run goes on.
        viewer.write_text('#!/usr/bin/env python3\nprint("FAIL keep: no")\nraise SystemExit(2)\n')
        with contextlib.redirect_stdout(out):
            bg.keep_areas(self.ctx)
        self.assertIn('were not kept: FAIL keep: no', out.getvalue())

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
        self.assertEqual((self.ctx.out / 'zone.lines').read_text(encoding='utf-8'), 'l')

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
        record = json.loads((self.ctx.state / 'models.json').read_text(encoding='utf-8'))
        self.assertEqual(sorted(record['files']), sorted(files))
        self.assertEqual((self.ctx.out / 'models/sub/b.creature').read_text(encoding='utf-8'), '22')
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

    def test_soft_failures_leave_out_optional_outputs_and_fill_the_compat_report(self):
        def run(ctx, stage):
            (stage / 'models').mkdir(parents=True, exist_ok=True)
            (stage / 'models/a.creature').write_text('a')
            bg.compat_row(ctx, bg.STEPS['rigs'], 'rig', '00000000000000b1', 'off',
                          'models/b.creature: does not convert\tany more')
        bg.step('rigs', 'world', ['models/a.creature', 'models/b.creature'], run,
                optional=['models/b.creature'])
        bg.step('strict', 'world', ['c.txt'], self.writer({}))
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            failed = bg.run_all(self.ctx, {n: bg.STEPS[n] for n in ('rigs', 'strict')}, 2, [])
        self.assertEqual(list(failed), ['strict'])   # a listed output that is not optional
        self.assertIn('did not write c.txt', failed['strict'])
        self.assertIn('off    rigs: rig 00000000000000b1', printed.getvalue())
        record = json.loads((self.ctx.state / 'rigs.json').read_text(encoding='utf-8'))
        self.assertEqual(list(record['files']), ['models/a.creature'])
        self.assertEqual((self.ctx.state / 'compat' / 'rigs.tsv').read_text(encoding='utf-8'),
                         'rig\t00000000000000b1\toff\tmodels/b.creature: does not convert any more\n')
        (self.ctx.state / 'compat' / 'install.tsv').write_text(
            'install\tROM\tok\t1 slots\n'
            'actor-id\tclerk.area 0x0110e001\tresolved\tinstall id 0x0110e002 row 2 name "Clerk"\n',
            encoding='utf-8')
        self.assertEqual(bg.write_compat(self.ctx),
                         {'ok': 1, 'resolved': 1, 'degraded': 0, 'off': 1})
        report = (self.ctx.state / 'compat.tsv').read_text(encoding='utf-8').splitlines()
        self.assertEqual(report[0], 'feature\tkey\tstatus\tdetail')
        self.assertEqual([r.split('\t')[0] for r in report[1:]], ['install', 'actor-id', 'rig'])
        # The actors found again by name, in the build's own resolved-ids.tsv.
        self.assertEqual((self.ctx.state / 'resolved-ids.tsv').read_text(encoding='utf-8'),
                         'area\tid\tfound\nclerk.area\t0x0110e001\t'
                         'install id 0x0110e002 row 2 name "Clerk"\n')
        # Lines that are not five fields with a known status are not rows.
        self.assertEqual(bg._compat_lines('compat\ta\tb\tfine\td\ncompat\ta\tb\toff\td\nother'),
                         ['a\tb\toff\td'])

    def test_a_soft_step_stopped_from_outside_fails_and_runs_again(self):
        attempts = []

        def stopped(ctx, stage):
            attempts.append(1)
            if len(attempts) == 1:
                raise bg.StepInterrupted('tool was stopped (-9)')
            if len(attempts) == 2:
                raise OSError(28, 'No space left on device')
            (stage / 'soft.txt').write_text('s')
        bg.step('fx:soft', 'fx', ['soft.txt'], stopped, soft='fx soft.txt')
        self.assertEqual(list(self.run_all(['fx:soft'])), ['fx:soft'])
        self.assertEqual(list(self.run_all(['fx:soft'])), ['fx:soft'])
        self.assertEqual(bg.left_out_paths(self.ctx), set())
        self.assertEqual(self.run_all(['fx:soft']), {})
        self.assertTrue((self.ctx.out / 'soft.txt').is_file())

    def test_a_tool_ended_by_a_signal_is_an_interruption(self):
        s = bg.step('kill', 'fx', ['k.txt'], None)
        code = 'import os, signal; os.kill(os.getpid(), signal.SIGTERM)'
        if not bg.WINDOWS:
            with self.assertRaises(bg.StepInterrupted):
                self.ctx.sh(s, [sys.executable, '-c', code])
        with self.assertRaises(bg.StepFailed) as failed:
            self.ctx.sh(s, [sys.executable, '-c', 'raise SystemExit(3)'])
        self.assertNotIsInstance(failed.exception, bg.StepInterrupted)

    def test_a_soft_step_that_fails_is_left_out_and_the_build_goes_on(self):
        attempts = []

        def flaky(ctx, stage):
            attempts.append(1)
            if len(attempts) > 1:
                raise bg.StepFailed('fishing body routines\nmore detail')
            (stage / 'ui').mkdir(parents=True, exist_ok=True)
            (stage / 'ui/fishing.sfx').write_text('s')
        bg.step('fx:ui/fishing.sfx', 'fx', ['ui/fishing.sfx'], flaky, soft='fx ui/fishing.sfx')
        bg.step('after', 'fx', ['after.txt'], self.writer({'after.txt': 'a'}),
                deps=['fx:ui/fishing.sfx'])
        bg.step('hard', 'fx', ['hard.txt'], lambda ctx, stage: (_ for _ in ()).throw(
            bg.StepFailed('broken')))
        self.assertEqual(list(self.run_all(['fx:ui/fishing.sfx', 'after', 'hard'])), ['hard'])
        self.assertTrue((self.ctx.out / 'ui/fishing.sfx').is_file())
        # The tool fails on the next run (another install): the file an
        # earlier run wrote goes, an off row says why, dependents still run.
        record = self.ctx.state / f'{bg.slug("fx:ui/fishing.sfx")}.json'
        earlier = json.loads(record.read_text(encoding='utf-8'))
        record.write_text(json.dumps({**earlier, 'key': 'another install'}), encoding='utf-8')
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            failed = bg.run_all(self.ctx, {n: bg.STEPS[n] for n in ('fx:ui/fishing.sfx', 'after')},
                                2, [])
        self.assertEqual(failed, {})
        self.assertFalse((self.ctx.out / 'ui/fishing.sfx').exists())
        self.assertIn('off    fx:ui/fishing.sfx: feature fishing sounds', printed.getvalue())
        done = json.loads(record.read_text(encoding='utf-8'))
        self.assertEqual((done['files'], done['left_out']), ({}, 'fishing body routines'))
        compat = (self.ctx.state / 'compat' / f'{bg.slug("fx:ui/fishing.sfx")}.tsv')
        self.assertEqual(compat.read_text(encoding='utf-8'),
                         'feature\tfishing sounds\toff\t'
                         'fx:ui/fishing.sfx: left out: fishing body routines\n')
        # Left out under its key: up to date until the key changes.
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(bg.run_step(self.ctx, bg.STEPS['fx:ui/fishing.sfx']), 'up to date')
        self.assertEqual(len(attempts), 2)
        # The launch description does not name the left-out file: play.sh
        # and launch.json leave its variable unset, and keep every other.
        self.assertEqual(bg.left_out_paths(self.ctx), {'ui/fishing.sfx'})
        stage = self.ctx.out.parent / 'launch-stage'
        stage.mkdir()
        bg.write_launcher(self.ctx, stage)
        whole = bg.launch_description()
        launch = json.loads((stage / 'launch.json').read_text(encoding='utf-8'))
        self.assertIn('FFXI_FISHING_SOUNDS', whole['env'])
        self.assertEqual(set(whole['env']) - set(launch['env']), {'FFXI_FISHING_SOUNDS'})
        # The game is told what it lacks, in words.
        self.assertEqual(launch['env'][bg.MISSING], 'fishing sounds')
        self.assertNotIn(bg.MISSING, whole['env'])
        self.assertNotIn('FFXI_FISHING_SOUNDS', (stage / 'play.sh').read_text(encoding='utf-8'))
        self.assertIn('FFXI_FISHING_MOTIONS', (stage / 'play.sh').read_text(encoding='utf-8'))
        # A path list keeps its other files; one left with none goes.
        cut = bg.without_left_out({'env': {'A': ['{build}/a', '{build}/b'], 'B': ['{build}/b'],
                                           'C': 'literal'}}, {'b'})
        self.assertEqual(cut['env'], {'A': ['{build}/a'], 'C': 'literal', bg.MISSING: 'b'})
        self.assertEqual(bg.without_left_out({'env': {'C': 'x'}}, set())['env'], {'C': 'x'})

    def test_a_soft_step_that_worked_on_this_install_keeps_its_file(self):
        attempts = []

        def later_broken(ctx, stage):
            attempts.append(1)
            if len(attempts) > 1:
                raise bg.StepFailed(f'tool exited 1: Error: too big for {ctx.out}/ui; see {ctx.logs}/x')
            (stage / 'ui').mkdir(parents=True, exist_ok=True)
            (stage / 'ui/foot.steps').write_text('steps')
        bg.step('fx:ui/foot.steps', 'fx', ['ui/foot.steps'], later_broken, soft='fx ui/foot.steps')
        self.ctx.install = 'mine'
        self.assertEqual(self.run_all(['fx:ui/foot.steps']), {})
        record = self.ctx.state / f'{bg.slug("fx:ui/foot.steps")}.json'

        def newer_tool():
            done = json.loads(record.read_text(encoding='utf-8'))
            record.write_text(json.dumps({**done, 'key': 'an older tool'}), encoding='utf-8')
        newer_tool()
        self.assertEqual(self.run_all(['fx:ui/foot.steps']), {})
        self.assertEqual((self.ctx.out / 'ui/foot.steps').read_text(), 'steps')
        self.assertEqual(bg.left_out_paths(self.ctx), set())
        compat = self.ctx.state / 'compat' / f'{bg.slug("fx:ui/foot.steps")}.tsv'
        self.assertEqual(compat.read_text(encoding='utf-8'),
                         'feature\tfootsteps\tdegraded\tfx:ui/foot.steps: kept from the earlier '
                         'build: tool exited 1: Error: too big for the build/ui\n')
        # Kept under the new key: not tried again until the tool changes.
        self.assertEqual(self.run_all(['fx:ui/foot.steps']), {})
        self.assertEqual(len(attempts), 2)
        # The file of another install goes.
        newer_tool()
        self.ctx.install = 'another'
        self.assertEqual(self.run_all(['fx:ui/foot.steps']), {})
        self.assertFalse((self.ctx.out / 'ui/foot.steps').exists())
        self.assertEqual(bg.left_out_paths(self.ctx), {'ui/foot.steps'})

    def test_a_passing_error_is_an_interruption_and_a_refusal_says_why(self):
        s = bg.step('say', 'fx', ['s.txt'], None)

        def fails(words):
            code = f'import sys; print("GAP one"); print({words!r}, file=sys.stderr); sys.exit(1)'
            with self.assertRaises(bg.StepFailed) as failed:
                self.ctx.sh(s, [sys.executable, '-c', code])
            return failed.exception
        for words in ('Error: "No space left on device (os error 28)"',
                      'Error: "There is not enough space on the disk. (os error 112)"',
                      'Error: "Too many open files (os error 24)"'):
            self.assertIsInstance(fails(words), bg.StepInterrupted, words)
        refused = fails('Error: "Action effects cache exceeds 3 GiB"')
        self.assertNotIsInstance(refused, bg.StepInterrupted)
        self.assertIn('exited 1: Error: "Action effects cache exceeds 3 GiB"; see ', str(refused))

    def test_every_optional_file_has_words_for_the_player(self):
        optional = {p for s in self.saved.values() if s.soft for p in s.outputs}
        self.assertTrue(optional)
        words = [l.split('\t') for l in bg.recipe_lines('features.tsv')]
        self.assertEqual({f for f, _ in words}, optional)
        self.assertEqual(len(words), len(optional))

    def test_the_launch_description_follows_the_soft_steps(self):
        launcher = self.saved['launcher']
        soft = [n for n, s in self.saved.items() if s.soft]
        self.assertEqual(sorted(launcher.after), sorted(soft))
        self.assertEqual(launcher.watch(self.ctx), [])

    def test_a_question_mark_row_in_a_bakes_table_is_soft(self):
        self.assertTrue(any(s.soft for s in self.saved.values()))
        for s in self.saved.values():
            if s.soft:
                self.assertTrue(s.soft.startswith(s.group + ' '), s.name)

    def test_records_keep_the_install_and_a_patched_install_bakes_again(self):
        bg.step('b', 'world', ['b.bin'], self.writer({'b.bin': 'x'}))
        self.ctx.install = 'reference'
        self.assertEqual(self.run_all(['b']), {})
        record = self.ctx.state / 'b.json'
        self.assertEqual(json.loads(record.read_text(encoding='utf-8'))['install'], 'reference')
        self.assertEqual(self.run_all(['b']), {})
        self.assertEqual(len(self.runs), 1)
        self.ctx.install = 'patched'
        self.assertEqual(self.run_all(['b']), {})
        self.assertEqual(len(self.runs), 2)
        # A record from before the builder kept the install is taken as made
        # from this one: up to date, and it keeps the install from now on.
        done = json.loads(record.read_text(encoding='utf-8'))
        del done['install']
        record.write_text(json.dumps(done))
        self.ctx.install = 'later'
        self.assertEqual(self.run_all(['b']), {})
        self.assertEqual(len(self.runs), 2)
        self.assertEqual(json.loads(record.read_text(encoding='utf-8'))['install'], 'later')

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
        rows = (self.ctx.state / 'compare.tsv').read_text(encoding='utf-8').splitlines()
        self.assertEqual([r.split('\t')[:2] for r in rows[1:]],
                         [['a.txt', 'identical'], ['b.txt', 'differs'], ['c.txt', 'new'], ['d.txt', 'missing']])


class ScriptContext(bg.Context):
    """A Context whose tools are Python scripts run by this interpreter, so the
    recipe tests need no shell and run on Windows too."""

    def tool(self, name):
        return self.target / 'release' / ('' if name == 'viewer' else 'examples') / f'{name}.py'

    def sh(self, step, cmd, **kw):
        if str(cmd[0]).endswith('.py'):
            cmd = [sys.executable, *cmd]
        return super().sh(step, cmd, **kw)

    def capture(self, cmd):
        if str(cmd[0]).endswith('.py'):
            cmd = [sys.executable, *cmd]
        return super().capture(cmd)


FAKE = """import sys
from pathlib import Path
a = sys.argv
with open({log!r}, 'a', encoding='utf-8') as f:
    f.write(Path(a[0]).stem + ' ' + ' '.join(a[1:]) + '\\n')
"""


def fake_tools(root):
    """(ScriptContext over root/install -> root/pkg, tool writer, call log)."""
    (root / 'target' / 'release' / 'examples').mkdir(parents=True)
    log = root / 'calls'
    ctx = ScriptContext(types.SimpleNamespace(data=str(root / 'install'), out=str(root / 'pkg')))
    ctx.target = root / 'target'
    ctx.logs.mkdir(parents=True)

    def tool(name, body, logged=True):
        (ctx.tool(name)).write_text((FAKE.format(log=str(log)) if logged else 'import sys\n') + body)
    return ctx, tool, log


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

    @unittest.skipIf(os.name == 'nt', 'play.sh needs a POSIX shell and symlinks')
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


class Install(unittest.TestCase):
    """check_install stops only an install older than the minimum; the rest
    is a report. The rig step leaves out what the install could not give."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.ctx, self.tool, _ = fake_tools(self.root)
        (self.root / 'install').mkdir()
        (self.root / 'install' / 'FTABLE.DAT').write_bytes(b'\0\0')

    def check(self):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            bg.check_install(self.ctx)
        return out.getvalue()

    def test_too_old_stops_and_anything_else_is_reported(self):
        self.tool('check_install', 'print("TOO OLD The install has no ROM9 expansion tables."); sys.exit(1)\n')
        with self.assertRaises(SystemExit), contextlib.redirect_stdout(io.StringIO()) as out:
            bg.check_install(self.ctx)
        self.assertIn('TOO OLD The install has no ROM9', out.getvalue())
        self.tool('check_install',
                  'print("compat\\tinstall\\tROM\\tresolved\\t109401 slots; minimum 102961")\n'
                  'print("compat\\tzone\\t100\\tok\\tROM/0/100.DAT")\n'
                  'print("compat\\tzone\\t101\\tdegraded\\tROM/0/101.DAT: identity 1")\n'
                  'print("install: 109401 slots; zone files: 1 match, 1 differ")\n')
        printed = self.check()
        self.assertIn('a later client than the minimum', printed)
        self.assertIn('1 of 2 zone files differ', printed)
        self.assertNotIn('compat\t', printed)
        rows = (self.ctx.state / 'compat' / 'install.tsv').read_text(encoding='utf-8').splitlines()
        self.assertEqual(len(rows), 3)
        first = self.ctx.install
        self.assertTrue(first)
        # The digest follows the install's tables.
        (self.root / 'install' / 'FTABLE.DAT').write_bytes(b'\1\0')
        self.check()
        self.assertNotEqual(self.ctx.install, first)

    def test_the_tools_install_digest_must_agree(self):
        row = 'compat\\tinstall\\tROM\\tok\\t102961 slots; minimum 102961'
        self.tool('check_install', f'print("{row}")\n')
        self.check()
        ours = self.ctx.install
        self.tool('check_install', f'print("{row}"); print("install-digest\\t{ours}")\n')
        printed = self.check()
        self.assertEqual(self.ctx.install, ours)
        self.assertNotIn('install-digest', printed)
        self.tool('check_install', f'print("{row}"); print("install-digest\\t{"0" * 64}")\n')
        with self.assertRaises(SystemExit) as stop, contextlib.redirect_stdout(io.StringIO()):
            bg.check_install(self.ctx)
        self.assertIn('disagree', str(stop.exception))

    def test_rigs_are_registered_by_key_as_this_install_baked_them(self):
        me = bg.STEPS['world:rigs']
        self.assertIn('models/', me.outputs)
        self.assertIn('rigs.keys', me.outputs)
        g = me.run.__globals__
        registries, keys = g['REGISTRIES'], g['RIG_KEYS']
        # The first world rig does not convert (skipped); the second converts
        # to another fingerprint (a patched model file: still baked, under
        # its own fingerprint); the rest are the reference install's.
        world = [k for k in keys if not k.startswith('events/')]
        skipped, rebuilt = world[0], world[1]
        self.tool('bake_rigs',
                  'from pathlib import Path\n'
                  'rows = [l.split("\\t") for l in Path(sys.argv[3]).read_text().splitlines()\n'
                  '        if l and not l.startswith("#")]\n'
                  'out = ["FFXI_RIG_KEYS_V1"]\n'
                  'for fp, path, source, export in rows:\n'
                  '    key = source + "@" + export\n'
                  f'    if key == {skipped!r}:\n'
                  '        continue\n'
                  f'    actual = "f00000000000000d" if key == {rebuilt!r} else fp\n'
                  '    path = "models/" + actual + ".creature"\n'
                  '    Path(sys.argv[4], path).parent.mkdir(parents=True, exist_ok=True)\n'
                  '    Path(sys.argv[4], path).write_text("rig")\n'
                  '    out.append("\\t".join([key, fp, actual, path]))\n'
                  'Path(sys.argv[4], "rigs.keys").write_text("\\n".join(out) + "\\n")\n',
                  logged=False)
        stage = self.root / 'stage'
        stage.mkdir()
        events = g['EVENT_RIGS']
        for key in events:
            (self.ctx.out / key).parent.mkdir(parents=True, exist_ok=True)
            (self.ctx.out / key).write_text('rig')
        (self.ctx.out / g['EVENT_REGISTRY']).write_text(
            'FFXI_CREATURES_V1\n' + ''.join(f'{keys[k]}\t{k[len("events/creatures/"):]}\n'
                                            for k in events), encoding='utf-8')
        me.run(self.ctx, stage)
        dropped = [r for r, ks in registries.items() if skipped in ks]
        changed = [r for r, ks in registries.items() if rebuilt in ks]
        self.assertTrue(dropped and changed)
        for registry in dropped:
            self.assertNotIn(keys[skipped], (stage / registry).read_text(encoding='utf-8'))
        for registry in changed:
            text = (stage / registry).read_text(encoding='utf-8')
            self.assertIn(f'f00000000000000d\tmodels/f00000000000000d.creature\t{keys[rebuilt]}\n',
                          text)
            self.assertNotIn(f'{keys[rebuilt]}\t', text)
            rows = text.splitlines()[1:]
            self.assertEqual(rows, sorted(rows))
        # A registry naming only reference rigs and event rigs is as before.
        plain = next(r for r, ks in registries.items() if skipped not in ks and rebuilt not in ks
                     and any(k.startswith('events/') for k in ks))
        expected = sorted((keys[k], k if k.startswith('events/') else f'models/{keys[k]}.creature')
                          for k in registries[plain])
        self.assertEqual((stage / plain).read_text(encoding='utf-8'),
                         'FFXI_CREATURES_V1\n' + ''.join(f'{f}\t{p}\n' for f, p in expected))
        log = (self.ctx.logs / f'{bg.slug(me.name)}.log').read_text(encoding='utf-8')
        self.assertEqual(len(bg._compat_lines(log)), len(dropped))

    def test_an_event_rig_a_patch_changed_is_registered_as_this_install_gave_it(self):
        me = bg.STEPS['events:events/creatures/']
        rows = me.run.__globals__['table']('event-creatures.tsv')
        # A fake exporter: the first row's model converts to another identity.
        self.tool('event_creature_export',
                  'from pathlib import Path\n'
                  f'rows = {[(r["key"], r["identity"], r["exported"]) for r in rows]!r}\n'
                  'for i, (key, identity, exported) in enumerate(rows):\n'
                  '    Path(sys.argv[2], exported).write_text("rig")\n'
                  '    print(("f00000000000000e" if i == 0 else identity) + "\\t" + exported)\n',
                  logged=False)
        stage = self.root / 'stage'
        stage.mkdir()
        me.run(self.ctx, stage)
        lines = (stage / 'events/creatures/event-creatures.registry').read_text(
            encoding='utf-8').splitlines()
        self.assertEqual(lines[0], 'FFXI_CREATURES_V1')
        self.assertEqual(lines[1], f'f00000000000000e\t{rows[0]["file"]}\t{rows[0]["identity"]}')
        self.assertEqual(lines[2:], [f'{r["identity"]}\t{r["file"]}' for r in rows[1:]])

    def test_an_event_rig_that_does_not_convert_is_left_out_not_fatal(self):
        me = bg.STEPS['events:events/creatures/']
        rows = me.run.__globals__['table']('event-creatures.tsv')
        # A fake exporter: the second row's model does not convert at all.
        self.tool('event_creature_export',
                  'from pathlib import Path\n'
                  f'rows = {[(r["key"], r["identity"], r["exported"]) for r in rows]!r}\n'
                  'for i, (key, identity, exported) in enumerate(rows):\n'
                  '    if i == 1:\n'
                  '        print("-\\t" + exported)\n'
                  '        continue\n'
                  '    Path(sys.argv[2], exported).write_text("rig")\n'
                  '    print(identity + "\\t" + exported)\n',
                  logged=False)
        stage = self.root / 'stage'
        stage.mkdir()
        me.run(self.ctx, stage)
        lines = (stage / 'events/creatures/event-creatures.registry').read_text(
            encoding='utf-8').splitlines()
        self.assertEqual(lines[1:], [f'{r["identity"]}\t{r["file"]}'
                                     for i, r in enumerate(rows) if i != 1])
        self.assertFalse((stage / 'events/creatures' / rows[1]['file']).exists())
        self.assertTrue((stage / 'events/creatures' / rows[0]['file']).is_file())

        # The area registries leave the missing event rig out (an off row).
        rigs = bg.STEPS['world:rigs']
        g = rigs.run.__globals__
        registries, keys, events = g['REGISTRIES'], g['RIG_KEYS'], g['EVENT_RIGS']
        gone = events[0]
        self.tool('bake_rigs',
                  'from pathlib import Path\n'
                  'Path(sys.argv[4], "rigs.keys").write_text("FFXI_RIG_KEYS_V1\\n")\n',
                  logged=False)
        for key in events[1:]:
            (self.ctx.out / key).parent.mkdir(parents=True, exist_ok=True)
            (self.ctx.out / key).write_text('rig')
        (self.ctx.out / g['EVENT_REGISTRY']).parent.mkdir(parents=True, exist_ok=True)
        (self.ctx.out / g['EVENT_REGISTRY']).write_text(
            'FFXI_CREATURES_V1\n' + ''.join(f'{keys[k]}\t{k[len("events/creatures/"):]}\n'
                                            for k in events[1:]), encoding='utf-8')
        world = self.root / 'world-stage'
        world.mkdir()
        rigs.run(self.ctx, world)
        named = [r for r, ks in registries.items() if gone in ks]
        self.assertTrue(named)
        for registry in named:
            self.assertNotIn(gone, (world / registry).read_text(encoding='utf-8'))
        log = (self.ctx.logs / f'{bg.slug(rigs.name)}.log').read_text(encoding='utf-8')
        self.assertTrue(any(gone in l and '\toff\t' in l for l in bg._compat_lines(log)))

    def test_the_priest_reactions_are_left_out_without_the_priest_rig(self):
        me = bg.STEPS['events:events/priest.reactions']
        self.assertIn('events/priest.reactions', me.optional)
        self.tool('creature_reactions', 'raise SystemExit("must not run")\n', logged=False)
        stage = self.root / 'stage'
        stage.mkdir()
        me.run(self.ctx, stage)
        self.assertFalse((stage / 'events/priest.reactions').exists())
        log = (self.ctx.logs / f'{bg.slug(me.name)}.log').read_text(encoding='utf-8')
        self.assertEqual(bg._compat_lines(log),
                         ['reactions\tpriest\toff\tthe priest rig was not exported; '
                          'its reactions are left out'])



class Bundles(unittest.TestCase):
    """world:<bundle> runs its recipe steps in order over fake tools."""

    def test_steps_chain_keep_an_unchanged_bundle_and_clean_up(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        ctx, tool, log = fake_tools(root)
        tool('viewer', 'Path(a[3]).write_text("raw")\n')
        # bake_zone_water: checks the one catalog row, writes nothing (bundle unchanged)
        tool('bake_zone_water',
             'row = Path(a[1]).read_text().splitlines()[-1].split("\\t")[2]\n'
             f'open({str(log)!r}, "a").write(row + "\\n")\n'
             'Path(a[3]).mkdir(); Path(a[3], "water.tsv").write_text("head\\nrow\\n")\n')
        for name in ('add_cure_visuals', 'add_stone_visuals'):
            tool(name, 'Path(a[5]).write_text(Path(a[1]).read_text() + "+" + Path(a[0]).stem)\n')
        name = next(n for n, s in bg.STEPS.items() if n.startswith('world:') and s.params and
                    s.params.split('\tordinal ')[0].endswith(
                        'add_stone_visuals {in} ROM/11/32.DAT 0x1820 0x1930 {out} ; water --fishing'))
        stage = root / 'stage'
        stage.mkdir()
        bg.STEPS[name].run(ctx, stage)
        bundle = name[len('world:'):]
        self.assertEqual((stage / bundle).read_text(encoding='utf-8'), 'raw+add_cure_visuals+add_stone_visuals')
        self.assertFalse((ctx.state / 'intermediate' / 'bundles' / bundle).exists())
        lines = log.read_text(encoding='utf-8').splitlines()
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
        ctx, tool, log = fake_tools(root)
        tool('world_plan', f'import json; open({str(log)!r}, "w").write(json.dumps(sys.argv[1:]))\n',
             logged=False)
        stage = root / 'stage'
        stage.mkdir()
        s = bg.STEPS['world:west-ronfaure.area']
        self.assertEqual(s.deps, ['world:ronfaure.bin', 'world:rigs'])
        self.assertEqual(s.outputs, ['west-ronfaure.area', 'west-ronfaure.objective',
                                     'west-ronfaure.presentation', 'west-ronfaure.loot',
                                     'west-ronfaure.shop'])
        self.assertIn('scripts/game-recipe/world/west-ronfaure.area-plan', s.inputs)
        s.run(ctx, stage)
        words = json.loads(log.read_text(encoding='utf-8'))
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
        catalog = (bg.RECIPE / 'world' / 'world.areas').read_text(encoding='utf-8').splitlines()[1:]
        named = {l.split('\t')[1] for l in catalog if l and not l.startswith('#')}
        steps = {n[len('world:'):] for n, s in bg.STEPS.items() if s.group == 'world' and n.endswith('.bin')}
        self.assertEqual(steps, named)
        self.assertEqual(len(steps), 235)
        self.assertEqual(set(bg.STEPS['world:bundles'].deps), {f'world:{b}' for b in named})
        self.assertIn('world:bundles', bg.STEPS['world:catalog'].deps)

    def test_every_catalog_row_has_one_step_and_world_holds_only_plans(self):
        catalog = [l.split('\t') for l in (bg.RECIPE / 'world' / 'world.areas').read_text(encoding='utf-8').splitlines()[1:]
                   if l and not l.startswith('#')]
        rows = {f'world:{r[2]}' for r in catalog}
        self.assertEqual(len(rows), 235)
        self.assertTrue(rows <= set(bg.STEPS['world:catalog'].deps))
        files = {p.name for p in (bg.RECIPE / 'world').iterdir()}
        planned = {f'{n}-plan' for r in catalog for n in r[2:7] if n != '-'}
        self.assertEqual(files - planned, {'world.areas', 'rank-ten.connections', 'jungle.connections'})
        self.assertEqual(len(planned), 560)
        self.assertEqual(bg.STEPS['world:areas'].outputs,
                         ['world.areas', 'jungle.connections', 'rank-ten.connections'])


class Portable(unittest.TestCase):
    """What differs between Linux and Windows, checked on whichever runs this."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        # Resolved, as the builder resolves its folders: on Windows the
        # temporary folder can be given by its short (8.3) name.
        self.root = Path(self.tmp.name).resolve()

    def test_tool_and_engine_names_carry_the_executable_suffix(self):
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(self.root / 'pkg')))
        self.assertEqual(bg.EXE, '.exe' if os.name == 'nt' else '')
        self.assertEqual(ctx.tool('viewer').name, 'viewer' + bg.EXE)
        self.assertEqual(ctx.tool('ui_art'), ctx.target / 'release' / 'examples' / f'ui_art{bg.EXE}')
        self.assertEqual(bg.STEPS['engine'].outputs, ['engine' + bg.EXE])
        self.assertTrue(ctx.tmp.is_absolute())

    def test_prebuilt_tools_are_used_without_cargo(self):
        tools = self.root / 'tools'
        tools.mkdir()
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(self.root / 'pkg'),
                                               tools=str(tools)))
        self.assertEqual(ctx.tool('viewer'), tools / f'viewer{bg.EXE}')
        self.assertEqual(ctx.tool('ui_art'), tools / f'ui_art{bg.EXE}')
        # A missing prebuilt tool is named; cargo is never run.
        saved = bg.cargo_examples
        self.addCleanup(lambda: setattr(bg, 'cargo_examples', saved))
        bg.cargo_examples = lambda: self.fail('cargo was asked for')
        with self.assertRaisesRegex(SystemExit, 'lack: ui_art'):
            bg.build_tools(ctx, ['ui_art', 'viewer'])
        for t in ('ui_art', 'viewer'):
            (tools / f'{t}{bg.EXE}').write_bytes(b'')
        bg.build_tools(ctx, ['ui_art', 'viewer'])
        # The preflight asks for ffmpeg only.
        install = self.root / 'install'
        install.mkdir()
        ctx.data = install
        saved_which = bg.shutil.which
        self.addCleanup(lambda: setattr(bg.shutil, 'which', saved_which))
        bg.shutil.which = lambda exe: None if exe == 'cargo' else '/bin/' + exe
        with contextlib.redirect_stdout(io.StringIO()):
            bg.preflight(ctx, {})

    def test_a_release_folder_records_its_version_and_commit(self):
        saved = bg.ROOT
        self.addCleanup(lambda: setattr(bg, 'ROOT', saved))
        bg.ROOT = self.root
        (self.root / 'RELEASE.json').write_text(
            '{"format": 1, "version": "9.9.0", "commit": "abc", "clean": true}', encoding='utf-8')
        self.assertEqual(bg.source_info(), ('9.9.0', 'abc', True))

    def test_records_use_slashes_and_lf_line_ends(self):
        saved = dict(bg.STEPS)
        self.addCleanup(lambda: (bg.STEPS.clear(), bg.STEPS.update(saved)))
        bg.STEPS.clear()
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(self.root / 'pkg')))
        ctx.logs.mkdir(parents=True)

        def run(ctx, stage):
            (stage / 'models/sub').mkdir(parents=True)
            (stage / 'models/sub/b.creature').write_bytes(b'x')
        bg.step('models', 'actors', ['models/'], run)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(bg.run_all(ctx, {'models': bg.STEPS['models']}, 1, []), {})
        record = (ctx.state / 'models.json').read_bytes()
        self.assertNotIn(b'\r', record)
        self.assertEqual(list(json.loads(record)['files']), ['models/sub/b.creature'])

    def test_checks_are_skipped_where_play_sh_cannot_run(self):
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(self.root / 'pkg')))
        saved = bg.WINDOWS
        self.addCleanup(lambda: setattr(bg, 'WINDOWS', saved))
        bg.WINDOWS = True
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertIsNone(bg.run_checks(ctx, None))
        self.assertIn('checks not run', out.getvalue())

    def test_mog_rooms_bake_without_a_shell(self):
        ctx, tool, log = fake_tools(self.root)
        # The script exactly as bake_mog_houses writes it.
        tool('bake_mog_houses', """out = Path(a[1]); (out / 'rooms').mkdir(parents=True)
(out / 'mog.houses').write_text('rooms')
script = ('#!/usr/bin/env bash\\n# bake the Mog House rooms. Usage: bake-rooms.sh <viewer>\\n'
          'set -euo pipefail\\nhere=$(cd -- "$(dirname -- "$0")" && pwd)\\n')
for m, dat in ((257, 'ROM/1/2.DAT'), (258, 'ROM2/3/4.DAT')):
    script += f'"$1" --bake-zone "$FFXI_DATA_DIR/{dat}" "$here/rooms/mh-{m}.bin"\\n'
(out / 'bake-rooms.sh').write_text(script)
""")
        tool('viewer', 'Path(a[3]).write_text("room")\n')
        stage = self.root / 'stage'
        stage.mkdir()
        bg.STEPS['actors:mog/'].run(ctx, stage)
        calls = log.read_text(encoding='utf-8').splitlines()
        self.assertEqual(calls[1:], [
            f'viewer --bake-zone {ctx.data}/ROM/1/2.DAT {stage / "mog" / "rooms/mh-257.bin"}',
            f'viewer --bake-zone {ctx.data}/ROM2/3/4.DAT {stage / "mog" / "rooms/mh-258.bin"}'])
        self.assertEqual((stage / 'mog/rooms/mh-258.bin').read_text(encoding='utf-8'), 'room')
        self.assertFalse((stage / 'mog/bake-rooms.sh').exists())

    def test_certification_runs_the_python_certifier_with_path_lists(self):
        ctx = bg.Context(types.SimpleNamespace(data=str(self.root / 'install'), out=str(self.root / 'pkg')))
        calls = []

        def sh(step, cmd, env=None, **kw):
            calls.append(([str(c) for c in cmd], env))
            raise bg.StepFailed('stop here')
        ctx.sh = sh
        saved = bg.step_key
        self.addCleanup(lambda: setattr(bg, 'step_key', saved))
        bg.step_key = lambda ctx, s: 'k' * 64
        stale = ctx.state / 'intermediate/certify-partial/old'
        stale.mkdir(parents=True)
        with self.assertRaises(bg.StepFailed):
            bg.STEPS['certify:events/strict-scenes.txt'].run(ctx, self.root / 'stage')
        (cmd, env), = calls
        # Verdicts kept for these inputs only; those of other inputs are dropped.
        self.assertEqual(cmd[cmd.index('--resume') + 1],
                         str(ctx.state / 'intermediate/certify-partial' / ('k' * 24)))
        self.assertFalse(stale.exists())
        self.assertEqual(cmd[:2], [sys.executable, str(bg.ROOT / 'scripts' / 'certify-scenes.py')])
        self.assertEqual(cmd[cmd.index('--viewer') + 1], str(ctx.out / bg.ENGINE))
        battle = next(w for w in env['PROBE_EXTRA'].split() if w.startswith('FFXI_BATTLE_EFFECTS='))
        self.assertEqual(len(battle.split('=', 1)[1].split(os.pathsep)), 5)


    def test_certification_says_how_many_scenes_are_checked(self):
        keep = self.root / 'kept'
        keep.mkdir()
        stop = threading.Event()
        steps = iter([lambda: None, lambda: (keep / '230-1.tsv').write_text(''),
                      lambda: None, lambda: (keep / '230-2.tsv').write_text(''), stop.set])

        class Clock:
            def wait(self, seconds):
                next(steps)()
                return stop.is_set()
        bg.PROGRESS = True
        self.addCleanup(lambda: setattr(bg, 'PROGRESS', False))
        with contextlib.redirect_stdout(io.StringIO()) as out:
            bg.STEPS['certify:events/strict-scenes.txt'].run.__globals__['report'](keep, 5, Clock())
        # One line and one event per change, none while nothing changed.
        self.assertEqual(out.getvalue().splitlines(), [
            '  scenes 0 of 5 checked',
            '@progress {"done": 0, "event": "scenes", "step": "certify:events/strict-scenes.txt", "total": 5}',
            '  scenes 1 of 5 checked',
            '@progress {"done": 1, "event": "scenes", "step": "certify:events/strict-scenes.txt", "total": 5}',
            '  scenes 2 of 5 checked',
            '@progress {"done": 2, "event": "scenes", "step": "certify:events/strict-scenes.txt", "total": 5}'])


class Phases(unittest.TestCase):
    """The game is playable (build.json, the checks) before scene
    certification, which then runs as its own resumable phase."""

    LIST = 'events/strict-scenes.txt'

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        out = Path(self.tmp.name) / 'pkg'
        self.ctx = bg.Context(types.SimpleNamespace(data=None, out=str(out)))
        self.ctx.logs.mkdir(parents=True)
        self.ctx.install = 'install-digest'
        saved = dict(bg.STEPS)
        self.addCleanup(lambda: (bg.STEPS.clear(), bg.STEPS.update(saved)))
        bg.STEPS.clear()
        self.events, self.checks, self.fail_certify = [], [], False
        self.seen_at_certify = None

        def game(ctx, stage):
            self.events.append('bake game')
            (stage / 'world.areas').write_text('areas')

        def certify(ctx, stage):
            # The build is already playable while certification runs.
            self.seen_at_certify = json.loads((ctx.state / 'build.json').read_text(encoding='utf-8'))
            self.events.append('certify')
            if self.fail_certify:
                raise bg.StepFailed('a scene run crashed')
            (stage / 'events').mkdir(parents=True, exist_ok=True)
            (stage / self.LIST).write_text('100/3\n')

        def pending(ctx):
            (ctx.out / 'events').mkdir(parents=True, exist_ok=True)
            (ctx.out / self.LIST).write_text('# pending\n')
        bg.step('world:catalog', 'world', ['world.areas'], game)
        bg.step('certify:list', 'certify', [self.LIST], certify, deps=['world:catalog'],
                pending=pending)

        def checks(ctx, reference, reference_checks=None, checks=bg.CHECKS):
            self.events.append(('checks', tuple(checks)))
            (ctx.state / 'checks').mkdir(exist_ok=True)
            return True
        saved_checks = bg.run_checks
        self.addCleanup(lambda: setattr(bg, 'run_checks', saved_checks))
        bg.run_checks = checks
        bg.PROGRESS = True
        self.addCleanup(lambda: setattr(bg, 'PROGRESS', False))

    def build(self, **flags):
        args = dict(only='', certify=False, defer_certify=False, jobs=2, force='', reference=None,
                    reference_checks=None)
        args.update(flags)
        steps = bg.select([n for n in args['only'].split(',') if n]
                          or (list(bg.DEFERRED) if args['certify'] else []))
        out = io.StringIO()
        code = 0
        with contextlib.redirect_stdout(out):
            try:
                bg.build(self.ctx, steps, types.SimpleNamespace(**args))
            except SystemExit as e:
                code = e.code
        progress = [json.loads(l[len('@progress '):]) for l in out.getvalue().splitlines()
                    if l.startswith('@progress ')]
        return code, progress, out.getvalue()

    def record(self):
        return json.loads((self.ctx.state / 'build.json').read_text(encoding='utf-8'))

    def text(self, rel):
        return (self.ctx.out / rel).read_text(encoding='utf-8')

    def test_deferred_build_is_playable_and_certify_resumes_it(self):
        code, progress, said = self.build(defer_certify=True)
        self.assertFalse(code)
        self.assertEqual(self.events, ['bake game', ('checks', bg.CHECKS)])
        record = self.record()
        self.assertEqual((record['playable'], record['certified'], record['pending']),
                         (True, False, ['certify:list']))
        self.assertEqual(record['steps'], ['certify:list', 'world:catalog'])
        self.assertEqual(self.text(self.LIST), '# pending\n')   # the stand-in the game plays with
        self.assertEqual([e['event'] for e in progress], ['plan', 'start', 'done', 'playable', 'finished'])
        self.assertEqual(progress[0]['steps'], ['world:catalog'])
        self.assertEqual(progress[-1], {'event': 'finished', 'ok': True, 'checks': True,
                                        'certified': False})
        self.assertIn('scene certification is pending', said)
        # The later phase: certification only, then the check that reads its list.
        self.events.clear()
        code, progress, _ = self.build(certify=True)
        self.assertFalse(code)
        self.assertEqual(self.events, ['certify', ('checks', ('event-inputs',))])
        self.assertEqual(self.seen_at_certify['certified'], False)
        record = self.record()
        self.assertEqual((record['certified'], record['pending']), (True, []))
        self.assertEqual(record['source_commit'], self.seen_at_certify['source_commit'])
        self.assertEqual(self.text(self.LIST), '100/3\n')
        self.assertEqual(progress[-1]['certified'], True)
        # Nothing left: a further run changes nothing and runs no check.
        self.events.clear()
        self.assertFalse(self.build(certify=True)[0])
        self.assertEqual(self.events, [])
        self.assertEqual(self.text(self.LIST), '100/3\n')

    def test_one_run_marks_the_game_playable_before_it_certifies(self):
        code, progress, _ = self.build()
        self.assertFalse(code)
        self.assertEqual(self.events, ['bake game', ('checks', bg.CHECKS), 'certify',
                                       ('checks', ('event-inputs',))])
        self.assertEqual((self.seen_at_certify['playable'], self.seen_at_certify['certified']),
                         (True, False))
        names = [(e['event'], e.get('step')) for e in progress]
        self.assertLess(names.index(('playable', None)), names.index(('start', 'certify:list')))
        self.assertEqual(progress[0]['steps'], ['world:catalog', 'certify:list'])
        self.assertEqual(self.record()['certified'], True)
        # The same command again: everything up to date, the checks run once.
        self.events.clear()
        code, progress, said = self.build()
        self.assertFalse(code)
        self.assertEqual(self.events, [('checks', bg.CHECKS)])
        self.assertEqual(self.text(self.LIST), '100/3\n')
        self.assertIn('done. Play with', said)

    def test_a_failed_certification_leaves_the_game_playable(self):
        self.fail_certify = True
        code, progress, said = self.build()
        self.assertEqual(code, 1)
        self.assertEqual(progress[-1]['event'], 'finished')
        self.assertFalse(progress[-1]['ok'])
        self.assertIn('The game still plays', said)
        record = self.record()
        self.assertEqual((record['playable'], record['certified']), (True, False))
        self.assertEqual(self.text(self.LIST), '# pending\n')
        self.fail_certify = False
        self.events.clear()
        self.assertFalse(self.build()[0])   # the same command resumes and finishes
        self.assertEqual(self.events, [('checks', bg.CHECKS), 'certify', ('checks', ('event-inputs',))])
        self.assertEqual(self.record()['certified'], True)

    def test_a_list_from_other_inputs_is_pending_again(self):
        self.assertFalse(self.build()[0])
        self.assertEqual(self.text(self.LIST), '100/3\n')
        bg.STEPS['certify:list'].params = 'another certifier'
        self.assertFalse(self.build(defer_certify=True)[0])
        self.assertEqual(self.text(self.LIST), '# pending\n')
        self.assertEqual(self.record()['certified'], False)

    def test_certify_needs_a_playable_build(self):
        with self.assertRaises(SystemExit) as stopped, contextlib.redirect_stdout(io.StringIO()):
            bg.build(self.ctx, bg.select(list(bg.DEFERRED)), types.SimpleNamespace(
                only='', certify=True, defer_certify=False, jobs=1, force='', reference=None,
                reference_checks=None))
        self.assertIn('not a playable build', str(stopped.exception))
        self.assertEqual(self.events, [])

    def test_only_keeps_the_record_and_its_certification_state(self):
        self.assertFalse(self.build()[0])
        self.events.clear()
        code, _, said = self.build(only='world', force='world:catalog')
        self.assertFalse(code)
        self.assertEqual(self.events, ['bake game'])
        self.assertIn('partial build', said)
        self.assertEqual(self.record()['certified'], True)   # same recipe, same key
        bg.STEPS['world:catalog'].params = 'a changed catalog recipe'
        self.assertFalse(self.build(only='world')[0])
        # The catalog was baked from another recipe: the certified list no longer fits it.
        self.assertEqual(self.record()['certified'], False)
        self.assertEqual(self.text(self.LIST), '# pending\n')

    def test_only_into_a_folder_without_a_record_writes_none(self):
        code, _, said = self.build(only='world')
        self.assertFalse(code)
        self.assertIn('partial build', said)
        self.assertFalse((self.ctx.state / 'build.json').exists())

    def test_a_failed_check_leaves_no_finished_record(self):
        passing = bg.run_checks

        def failing(ctx, *a, **k):
            passing(ctx, *a, **k)
            return False
        bg.run_checks = failing
        code, progress, _ = self.build()
        self.assertIn('a check failed', str(code))
        self.assertEqual(progress[-1], {'event': 'finished', 'ok': False, 'checks': False})
        self.assertFalse((self.ctx.state / 'build.json').exists())
        # The same command again, with the cause fixed, finishes the build.
        bg.run_checks = passing
        self.assertFalse(self.build()[0])
        self.assertIs(self.record()['playable'], True)

    def test_build_json_names_the_set_and_a_full_run_keeps_the_starter_playable(self):
        saved_set = bg.SET
        self.addCleanup(setattr, bg, 'SET', saved_set)
        seen = []

        def catalog(rows, pending):
            def run(ctx, stage):
                # What the launcher would read while the catalog is baked.
                record = ctx.state / 'build.json'
                seen.append(json.loads(record.read_text(encoding='utf-8')) if record.exists() else None)
                (stage / 'world.areas').write_text('FFXI_AREAS_V1\n' + 'r\n' * rows)
                if pending is not None:
                    (stage / 'world.pending').write_text('FFXI_AREAS_PENDING_V1\n' + 'p\t1\n' * pending)
            return run
        bg.SET = 'starter'
        bg.STEPS['world:catalog'] = bg.Step('world:catalog', 'world', ['world.areas', 'world.pending'],
                                            catalog(3, 2))
        self.assertFalse(self.build(defer_certify=True)[0])
        record = self.record()
        self.assertEqual((record['set'], record['areas'], record['playable']),
                         ('starter', {'built': 3, 'pending': 2}, True))
        # --certify of another set than the build's is refused.
        bg.SET = 'full'
        with self.assertRaises(SystemExit) as stopped, contextlib.redirect_stdout(io.StringIO()):
            bg.build(self.ctx, bg.select(list(bg.DEFERRED)), types.SimpleNamespace(
                only='', certify=True, defer_certify=False, jobs=1, force='', reference=None,
                reference_checks=None))
        self.assertIn('is a starter build', str(stopped.exception))
        # The full set over it: the starter's record stays until the full game is playable.
        bg.STEPS['world:catalog'] = bg.Step('world:catalog', 'world', ['world.areas'], catalog(5, None))
        self.assertFalse(self.build(defer_certify=True)[0])
        self.assertEqual(seen[-1]['set'], 'starter')
        self.assertTrue(seen[-1]['playable'])
        record = self.record()
        self.assertEqual((record['set'], record['areas'], record['playable']),
                         ('full', {'built': 5, 'pending': 0}, True))
        self.assertFalse((self.ctx.out / 'world.pending').exists())
        # A full run over a full build drops the record first, as before.
        bg.STEPS['world:catalog'].params = 'changed'
        self.assertFalse(self.build(defer_certify=True)[0])
        self.assertIsNone(seen[-1])

    def test_hold_catalog_bakes_all_but_the_catalog_and_keeps_the_record(self):
        saved_set = bg.SET
        self.addCleanup(setattr, bg, 'SET', saved_set)
        bg.STEPS.clear()
        ran = []

        def writer(name, rel, text):
            def run(ctx, stage):
                ran.append(name)
                (stage / rel).parent.mkdir(parents=True, exist_ok=True)
                (stage / rel).write_text(text)
            return run

        def define(set_):
            bg.SET = set_
            bg.STEPS.clear()
            bg.step('world:row', 'world', ['row.area'], writer('world:row', 'row.area', 'row'))
            bg.step('world:areas', 'world', ['world.areas'],
                    writer('world:areas', 'world.areas', set_), after=['world:row'],
                    params=set_)
            bg.step('world:catalog', 'world', [], lambda ctx, stage: None,
                    deps=['world:areas', 'world:row'])
            bg.step('frontend:ui/zone.lines', 'frontend', ['ui/zone.lines'],
                    writer('frontend:ui/zone.lines', 'ui/zone.lines', set_), deps=['world:catalog'])
            bg.step('certify:list', 'certify', [self.LIST], lambda ctx, stage: None,
                    deps=['world:catalog'])
        define('starter')
        self.assertFalse(self.build(defer_certify=True)[0])
        starter = self.record()
        self.assertEqual(starter['set'], 'starter')
        # A held full run: the steps that write or read the catalog wait.
        define('full')
        bg.STEPS['world:row'].params = 'a new row'
        ran.clear()
        self.events.clear()
        code, progress, said = self.build(defer_certify=True, hold_catalog=True)
        self.assertFalse(code)
        self.assertEqual(ran, ['world:row'])
        self.assertEqual(self.events, [])   # no checks
        self.assertEqual(self.record(), starter)
        self.assertEqual(self.text('world.areas'), 'starter')
        self.assertEqual(self.text('ui/zone.lines'), 'starter')
        held = ['certify:list', 'frontend:ui/zone.lines', 'world:areas', 'world:catalog']
        self.assertEqual(progress[0]['held'], held)
        self.assertEqual(progress[0]['steps'], ['world:row'])
        self.assertEqual(progress[-1], {'event': 'finished', 'ok': True, 'partial': True,
                                        'held': held})
        self.assertIn('without --hold-catalog', said)
        # The same command without it puts the catalog in place.
        ran.clear()
        code, progress, _ = self.build(defer_certify=True)
        self.assertFalse(code)
        self.assertEqual(ran, ['world:areas', 'frontend:ui/zone.lines'])
        self.assertEqual(self.text('world.areas'), 'full')
        self.assertEqual((self.record()['set'], self.record()['playable']), ('full', True))
        self.assertIn(('checks', bg.CHECKS), self.events)

    def test_a_full_run_that_fails_after_the_catalog_puts_the_starter_game_back(self):
        saved_set = bg.SET
        self.addCleanup(setattr, bg, 'SET', saved_set)
        broken = [True]

        def writer(rel, text, fails=False):
            def run(ctx, stage):
                if fails and broken[0]:
                    raise bg.StepFailed('the tool refused the catalog')
                (stage / rel).parent.mkdir(parents=True, exist_ok=True)
                (stage / rel).write_text(text)
            return run

        def define(set_):
            bg.SET = set_
            bg.STEPS.clear()
            bg.step('world:areas', 'world', ['world.areas'], writer('world.areas', set_),
                    params=set_)
            bg.step('world:catalog', 'world', [], lambda ctx, stage: None, deps=['world:areas'])
            bg.step('frontend:ui/zone.lines', 'frontend', ['ui/zone.lines'],
                    writer('ui/zone.lines', set_), deps=['world:catalog'])
            bg.step('events:scenes', 'events', ['events/scenes.providers'],
                    writer('events/scenes.providers', set_, fails=set_ == 'full'),
                    deps=['world:catalog'])
        define('starter')
        self.assertFalse(self.build(defer_certify=True)[0])
        starter = self.record()
        # The full run writes the catalog, then a step that reads it fails.
        define('full')
        code, _, said = self.build(defer_certify=True)
        self.assertTrue(code)
        self.assertIn('start towns stay playable', said)
        self.assertEqual(self.record(), starter)
        for rel in ('world.areas', 'ui/zone.lines', 'events/scenes.providers'):
            self.assertEqual(self.text(rel), 'starter', rel)
        self.assertFalse((self.ctx.state / bg.KEPT).exists())
        # A run that was killed left the copy behind: the next run starts from it.
        bg.keep_starter(self.ctx, bg.STEPS)
        (self.ctx.out / 'world.areas').write_text('full')
        code, _, _ = self.build(defer_certify=True)
        self.assertTrue(code)
        self.assertEqual(self.text('world.areas'), 'starter')
        # Once the cause is fixed the full set goes in and nothing is kept.
        broken[0] = False
        self.assertFalse(self.build(defer_certify=True)[0])
        for rel in ('world.areas', 'ui/zone.lines', 'events/scenes.providers'):
            self.assertEqual(self.text(rel), 'full', rel)
        self.assertEqual((self.record()['set'], self.record()['playable']), ('full', True))
        self.assertFalse((self.ctx.state / bg.KEPT).exists())

    def test_the_real_recipe_defers_only_certification(self):
        later = [s for s in self.saved_steps().values() if s.group in bg.DEFERRED]
        self.assertEqual([s.name for s in later], ['certify:events/strict-scenes.txt'])
        self.assertIsNotNone(later[0].pending)
        self.assertFalse([s.name for s in self.saved_steps().values()
                          if any(d == later[0].name for d in s.deps)])
        # The stand-in is comments only: the engine reads it as no scene certified.
        stand_in = [l for l in later[0].pending.__globals__['PENDING'].splitlines()]
        self.assertTrue(stand_in and all(l.startswith('#') for l in stand_in))

    def saved_steps(self):
        spec = importlib.util.spec_from_file_location('build_game_fresh',
                                                      Path(__file__).with_name('build-game.py'))
        fresh = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(fresh)
        return fresh.load_recipe('full')


def catalog_rows():
    lines = (bg.RECIPE / 'world' / 'world.areas').read_text(encoding='utf-8').splitlines()[1:]
    return [l.split('\t') for l in lines if l and not l.startswith('#')]


def recipe_keys(set_, root):
    """{step: key} of a set's whole recipe, each computed from its deps' keys
    (records written under root as a run would), with one digest per tool name."""
    steps = dict(bg.load_recipe(set_))
    ctx = bg.Context(types.SimpleNamespace(data=None, out=str(root / set_)))
    ctx.state.mkdir(parents=True)
    saved = bg.tool_digest
    bg.tool_digest = lambda ctx, s: ','.join(s.tools)
    keys = {}

    def key(name):
        if name not in keys:
            for d in steps[name].deps:
                key(d)
            keys[name] = bg.step_key(ctx, steps[name])
            (ctx.state / f'{bg.slug(name)}.json').write_text(json.dumps({'key': keys[name]}))
        return keys[name]
    try:
        for name in steps:
            key(name)
    finally:
        bg.tool_digest = saved
    return keys


class StarterSet(unittest.TestCase):
    """--set starter: the areas of starter.areas, the rest in world.pending,
    every other step shared with the full set."""

    def setUp(self):
        self.addCleanup(bg.load_recipe, 'full')
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def starter(self):
        names = bg.recipe_lines('starter.areas')
        return {n for n in names if n.endswith('.area')}, {n for n in names if n.endswith('.bin')}

    def test_the_starter_builds_its_rows_their_bundles_and_the_title_bundles_only(self):
        rows, extra = self.starter()
        title = {Path(l.split('\t')[1]).name for l in bg.recipe_lines('title.scenery')[1:]}
        self.assertEqual(len(title), 6)
        self.assertEqual(extra, title - {r[1] for r in catalog_rows() if r[2] in rows})
        steps = bg.load_recipe('starter')
        self.assertEqual(bg.SET, 'starter')
        built_rows = {n[len('world:'):] for n in steps if n.endswith('.area')}
        bundles = {n[len('world:'):] for n in steps if n.startswith('world:') and n.endswith('.bin')}
        self.assertEqual(built_rows, rows)
        self.assertEqual(bundles, {r[1] for r in catalog_rows() if r[2] in rows} | title)
        self.assertTrue(title <= bundles)
        self.assertEqual(set(steps['world:bundles'].deps), {f'world:{b}' for b in bundles})
        self.assertEqual({d for d in steps['world:catalog'].deps if d.endswith('.area')},
                         {f'world:{r}' for r in rows})
        # The start towns of the three campaigns are in it.
        for town in ('southern-san-doria.area', 'bastok-markets.area', 'windurst-woods.area'):
            self.assertIn(town, rows)
        # Every other group is the full set's.
        full = bg.load_recipe('full')
        self.assertEqual({n for n in full if not n.startswith('world:')},
                         {n for n in steps if not n.startswith('world:')})

    def test_world_pending_is_the_exact_complement_and_full_writes_none(self):
        steps = bg.load_recipe('starter')
        me = steps['world:areas']
        self.assertEqual(me.outputs, ['world.areas', 'jungle.connections', 'rank-ten.connections',
                                      'world.pending'])
        stage = self.root / 'starter'
        stage.mkdir()
        me.run(None, stage)
        areas = (stage / 'world.areas').read_text(encoding='utf-8').splitlines()
        pending = (stage / 'world.pending').read_text(encoding='utf-8').splitlines()
        self.assertEqual(areas[0], 'FFXI_AREAS_V1')
        self.assertEqual(pending[0], 'FFXI_AREAS_PENDING_V1')
        rows, _ = self.starter()
        kept = [l.split('\t') for l in areas[1:]]
        self.assertEqual({r[2] for r in kept}, rows)
        catalog = catalog_rows()
        self.assertEqual(kept, [r for r in catalog if r[2] in rows])   # rows as they are, in order
        ordinal = me.run.__globals__['_ordinal']
        self.assertEqual([l.split('\t') for l in pending[1:]],
                         [[r[0], str(ordinal(r[2]))] for r in catalog if r[2] not in rows])
        self.assertEqual(len(kept) + len(pending) - 1, len(catalog))
        for name in ('jungle.connections', 'rank-ten.connections'):
            self.assertEqual((stage / name).read_bytes(), (bg.RECIPE / 'world' / name).read_bytes())
        # The full set copies the catalog as it is and writes no world.pending.
        full = bg.load_recipe('full')['world:areas']
        self.assertEqual(full.outputs, ['world.areas', 'jungle.connections', 'rank-ten.connections'])
        self.assertIsNone(full.params)
        stage = self.root / 'full'
        stage.mkdir()
        full.run(None, stage)
        self.assertEqual((stage / 'world.areas').read_bytes(), (bg.RECIPE / 'world/world.areas').read_bytes())
        self.assertFalse((stage / 'world.pending').exists())

    def test_shared_steps_have_the_same_keys_in_both_sets(self):
        starter, full = recipe_keys('starter', self.root), recipe_keys('full', self.root)
        differ = {n for n in starter if starter[n] != full[n]}
        # Only the catalog's own steps and the steps that read the catalog.
        self.assertEqual(differ, {'world:areas', 'world:bundles', 'world:catalog',
                                  'frontend:ui/zone.lines', 'frontend:ui/title.scenery',
                                  'events:events/scenes.providers', 'certify:events/strict-scenes.txt'})
        self.assertTrue(all(n in full for n in starter))
        shared = [n for n in starter if n not in differ]
        self.assertTrue({'world:rigs', 'world:ronfaure.bin', 'world:west-ronfaure.area',
                         'world:rulude-raw.bin', 'engine', 'events:events/events.cache'} <= set(shared))
        # --hold-catalog holds exactly the steps whose files differ (world:bundles
        # writes none): what a full run over a starter build would replace.
        self.assertEqual(bg.held_steps(bg.load_recipe('full')), differ - {'world:bundles'})

    def test_full_over_starter_keeps_finished_steps_and_removes_world_pending(self):
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(self.root / 'pkg')))
        ctx.logs.mkdir(parents=True)
        saved = bg.tool_digest
        self.addCleanup(setattr, bg, 'tool_digest', saved)
        bg.tool_digest = lambda ctx, s: ','.join(s.tools)
        names = ['world:areas', 'events:events/creatures/', 'world:ronfaure.bin', 'world:rigs',
                 'world:west-ronfaure.area']
        ran = []

        def fake(steps):
            for n in names[1:]:
                outputs = steps[n].outputs[:1]
                steps[n].optional = set(steps[n].outputs) - set(outputs)
                steps[n].run = (lambda n, out: lambda ctx, stage: (
                    ran.append(n), (stage / out).parent.mkdir(parents=True, exist_ok=True),
                    (stage / out).write_text(n)))(n, outputs[0] + ('x' if outputs[0].endswith('/') else ''))
            return {n: steps[n] for n in names}

        def run(steps):
            with contextlib.redirect_stdout(io.StringIO()):
                return bg.run_all(ctx, steps, 2, [])
        self.assertEqual(run(fake(bg.load_recipe('starter'))), {})
        self.assertEqual(sorted(ran), sorted(names[1:]))
        self.assertTrue((ctx.out / 'world.pending').is_file())
        ran.clear()
        self.assertEqual(run(fake(bg.load_recipe('full'))), {})
        self.assertEqual(ran, [])   # the shared steps are up to date
        self.assertFalse((ctx.out / 'world.pending').exists())
        self.assertEqual((ctx.out / 'world.areas').read_bytes(),
                         (bg.RECIPE / 'world/world.areas').read_bytes())

    def test_the_full_catalog_replaces_the_starters_after_every_row(self):
        steps = bg.load_recipe('full')
        after = set(steps['world:areas'].after)
        self.assertEqual(after, {n for n in steps if n.startswith('world:')
                                 and n.endswith(('.bin', '.area'))})
        self.assertNotIn('world:areas', {d for n in after for d in steps[n].deps})

    def test_after_orders_without_a_dependency(self):
        saved = dict(bg.STEPS)
        self.addCleanup(lambda: (bg.STEPS.clear(), bg.STEPS.update(saved)))
        bg.STEPS.clear()
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(self.root / 'pkg')))
        ctx.logs.mkdir(parents=True)
        order = []

        def writer(name, fail=False):
            def run(ctx, stage):
                order.append(name)
                if fail:
                    raise bg.StepFailed('no')
                (stage / f'{name}.txt').write_text(name)
            return run
        bg.step('last', 'g', ['last.txt'], writer('last'), after=['first', 'absent'])
        bg.step('first', 'g', ['first.txt'], writer('first'))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(bg.run_all(ctx, dict(bg.STEPS), 4, []), {})
        self.assertEqual(order, ['first', 'last'])
        key = bg.step_key(ctx, bg.STEPS['last'])
        bg.STEPS['last'].after = []
        self.assertEqual(bg.step_key(ctx, bg.STEPS['last']), key)
        # Over a failed step, it does not run (a starter catalog stays).
        bg.STEPS['last'].after = ['first']
        bg.STEPS['first'].run = writer('first', fail=True)
        order.clear()
        with contextlib.redirect_stdout(io.StringIO()):
            failed = bg.run_all(ctx, dict(bg.STEPS), 4, ['first', 'last'])
        self.assertEqual(order, ['first'])
        self.assertEqual(failed['last'], 'skipped: a step it needs failed')

    def test_starter_certifies_the_start_towns_only(self):
        for set_, zones in (('starter', '230,235,241'), ('full', None)):
            steps = bg.load_recipe(set_)
            ctx = bg.Context(types.SimpleNamespace(data=str(self.root / 'install'),
                                                   out=str(self.root / set_)))
            calls = []

            def sh(step, cmd, env=None, **kw):
                calls.append([str(c) for c in cmd])
                raise bg.StepFailed('stop here')
            ctx.sh = sh
            saved = bg.step_key
            bg.step_key = lambda ctx, s: 'k' * 64
            try:
                with self.assertRaises(bg.StepFailed):
                    steps['certify:events/strict-scenes.txt'].run(ctx, self.root / 'stage')
            finally:
                bg.step_key = saved
            cmd, = calls
            self.assertEqual(cmd[cmd.index('--zones') + 1] if '--zones' in cmd else None, zones)
            self.assertEqual(cmd[-2:], [str(ctx.out / 'events'), str(ctx.out)])

    def test_preflight_sizes_the_disk_warning_by_set(self):
        self.assertEqual(bg.DISK_GB, {'full': 45, 'starter': 15})
        self.assertEqual(set(bg.DISK_GB), set(bg.SETS))

    def test_an_unknown_set_is_refused(self):
        with self.assertRaises(SystemExit):
            bg.load_recipe('tiny')


class Pending(unittest.TestCase):
    """Engine PENDING lines (areas a build has not built yet) are counted and
    reported, never a failure."""

    def test_counts_and_reference_comparison(self):
        text = 'PASS a 1\nPENDING area "Valkurm Dunes" 3\nGAP g\nPENDINGx\nINFO PASS\n'
        self.assertEqual(bg.verdict_counts(text), {'PASS': 1, 'GAP': 1, 'PENDING': 2, 'FAIL': 0})
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        ref = Path(tmp.name) / 'catalog.out'
        ref.write_text('PASS a 1\nPASS area "Valkurm Dunes" 9\nPASS area "Jugner Forest" 2\n')
        with contextlib.redirect_stdout(io.StringIO()) as said:
            # A reference PASS whose subject is pending here is not lost.
            self.assertTrue(bg.compare_check(ref, 'PASS a 1\nPENDING area "Valkurm Dunes" 3\n'
                                                  'PENDING area "Jugner Forest" 1\n'))
            self.assertFalse(bg.compare_check(ref, 'PASS a 1\nPENDING area "Valkurm Dunes" 3\n'))
            self.assertFalse(bg.compare_check(ref, 'PASS a 1\nPENDING area "Valkurm Dunes" 3\n'
                                                   'PENDING area "Jugner Forest" 1\nFAIL x\n'))
        self.assertIn('2 pending (not built yet)', said.getvalue())

    def test_reference_lines_about_a_pending_area_are_not_lost(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        ref = Path(tmp.name) / 'content.out'
        ref.write_text('PASS a 1\n'
                       'PASS area="Valkurm Dunes" scene=687abf25c0e09539 actors=320\n'
                       'PASS walking arrival source=0665d6aeb5ff364f destination=687abf25c0e09539\n'
                       'PASS mission door/handle arrival actor=0x01067002; no quest/items changed\n'
                       'PASS area="Jugner Forest" scene=e6fb37a00ae36096 actors=2\n')
        pending = 'PENDING area ordinal=103 name="Valkurm Dunes" scene=687abf25c0e09539: not built yet\n'
        with contextlib.redirect_stdout(io.StringIO()) as said:
            # The area's own lines, a line naming its scene and one naming an
            # actor of its zone (0x01067002: zone 0x067 = 103) are pending.
            self.assertFalse(bg.compare_check(ref, 'PASS a 1\n' + pending))
            self.assertIn('lost: PASS area="Jugner Forest"', said.getvalue())
            self.assertNotIn('lost: PASS area="Valkurm Dunes"', said.getvalue())
            self.assertNotIn('lost: PASS walking', said.getvalue())
            self.assertNotIn('lost: PASS mission door', said.getvalue())
            self.assertTrue(bg.compare_check(
                ref, 'PASS a 1\n' + pending + 'PASS area="Jugner Forest" scene=e6fb37a00ae36096 actors=2\n'))
        self.assertIn('3 reference PASS lines about pending areas', said.getvalue())
        # Without a PENDING area line nothing is excused.
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertFalse(bg.compare_check(
                ref, 'PASS a 1\nPASS area="Jugner Forest" scene=e6fb37a00ae36096 actors=2\n'))

    @unittest.skipIf(os.name == 'nt', 'the fake play.sh needs a POSIX shell')
    def test_run_checks_passes_with_pending_lines(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        ctx = bg.Context(types.SimpleNamespace(data=None, out=str(Path(tmp.name) / 'pkg')))
        ctx.state.mkdir(parents=True)
        play = ctx.out / 'play.sh'
        for lines, ok in (('PASS one\\nPENDING area 103\\nPENDING area 104', True),
                          ('PASS one\\nPENDING area 103\\nFAIL two', False)):
            play.write_text(f'#!/bin/sh\nprintf "{lines}\\n"\n')
            play.chmod(0o755)
            bg.PROGRESS = True
            try:
                with contextlib.redirect_stdout(io.StringIO()) as said:
                    self.assertIs(bg.run_checks(ctx, None, checks=('catalog',)), ok)
            finally:
                bg.PROGRESS = False
            self.assertIn('2 pending' if ok else '1 pending', said.getvalue())
            event = [json.loads(l[len('@progress '):]) for l in said.getvalue().splitlines()
                     if l.startswith('@progress ') and '"checked"' in l][0]
            self.assertEqual(event['pending'], 2 if ok else 1)


_cert_spec = importlib.util.spec_from_file_location(
    'certify_scenes', Path(__file__).with_name('certify-scenes.py'))
cs = importlib.util.module_from_spec(_cert_spec)
_cert_spec.loader.exec_module(cs)


class Certify(unittest.TestCase):
    """scripts/certify-scenes.py (the port of the shell certifier)."""

    def test_verdicts_come_from_the_report_else_the_panic(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        out, log = Path(tmp.name) / 'run', Path(tmp.name) / 'run.log'
        out.mkdir()
        log.write_bytes(b'a\nthread panicked at x\nreason one\npanicked again\nreason ' + b'z' * 300 + b'\n')
        self.assertEqual(cs.verdict(out, log), 'reason ' + 'z' * 193)
        (out / 'report.txt').write_bytes(b'PASS ' + b'p' * 200 + b'\nsecond\n')
        self.assertEqual(cs.verdict(out, log), 'PASS ' + 'p' * 135)
        self.assertEqual(cs.verdict(Path(tmp.name) / 'none', Path(tmp.name) / 'none.log'), '')
        self.assertEqual([cs.number(t) for t in ('12', '1e9', '0.25', 'x', '')], [12, 1e9, 0.25, 0, 0])

    @unittest.skipIf(os.name == 'nt', 'the fake viewer is a script, which Windows cannot run as a program')
    def test_every_candidate_runs_and_passing_scenes_sort_numerically(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for d in ('bake', 'pkg', 'data', 'out'):
            (root / d).mkdir()
        (root / 'data' / 'FTABLE.DAT').write_bytes(b'')
        viewer = root / 'viewer'
        viewer.write_text(f"""#!{sys.executable}
import os, sys
a = sys.argv[1:]
i = a.index('--check-event')
out, zone = a[i + 1], int(a[i + 3])
os.mkdir(out)
if os.environ.get('FFXI_AUDIO_DEVICE') == 'null' and os.environ.get('FOO') == 'bar' and zone % 2 == 0:
    open(os.path.join(out, 'report.txt'), 'w').write('PASS scene\\n')
else:
    print('thread main panicked at here'); print('why'); sys.exit(101)
""")
        viewer.chmod(0o755)
        (root / 'bake' / 'runs.tsv').write_text(
            '# zone\tevent\tcampaign\tparams\n12\t5\tsandoria\t-\n4\t300\tbastok\t1 2\n\n'
            '9\t1\twindurst\t-\n100\t20\tsandoria\t-\n100\t3\tsandoria\t-\n')
        saved = os.environ.get('PROBE_EXTRA')
        os.environ['PROBE_EXTRA'] = 'FOO=bar'
        self.addCleanup(lambda: os.environ.pop('PROBE_EXTRA') if saved is None
                        else os.environ.__setitem__('PROBE_EXTRA', saved))
        with contextlib.redirect_stdout(io.StringIO()) as said, contextlib.redirect_stderr(io.StringIO()):
            cs.main(['-P', '2', '--data-dir', str(root / 'data'), '--viewer', str(viewer),
                     '--out', str(root / 'out'), str(root / 'bake'), str(root / 'pkg')])
        self.assertEqual(said.getvalue(), 'certified 4 of 5\n')
        rows = [l.split('\t') for l in (root / 'out' / 'results.tsv').read_text(encoding='utf-8').splitlines()]
        self.assertEqual([(r[0], r[1], r[2], r[3]) for r in rows],
                         [('12', '5', '0', 'PASS scene'), ('4', '300', '0', 'PASS scene'),
                          ('9', '1', '101', 'why'), ('100', '20', '0', 'PASS scene'),
                          ('100', '3', '0', 'PASS scene')])
        self.assertEqual((root / 'out' / 'strict-scenes.txt').read_text(encoding='utf-8'), '4/300\n12/5\n100/3\n100/20\n')
        self.assertEqual(len((root / 'out' / 'timings.tsv').read_text(encoding='utf-8').splitlines()), 5)
        self.assertFalse((root / 'out' / 'runs' / '12-5-saves').exists())

    def test_zones_select_candidates(self):
        lines = ['# zone\tevent', '230\t503\tsandoria\t-', '100\t3\tsandoria\t-', '',
                 '235\t0\tbastok\t-', '2300\t1\tsandoria\t-']
        self.assertEqual(len(cs.select(lines)), 4)
        self.assertEqual(cs.select(lines, '230,235,241'), ['230\t503\tsandoria\t-', '235\t0\tbastok\t-'])
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            cs.parse(['--zones', '230,x', 'a', 'b'])

    @unittest.skipIf(os.name == 'nt', 'the fake viewer is a script, which Windows cannot run as a program')
    def test_zones_certify_only_their_scenes(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for d in ('bake', 'pkg', 'data'):
            (root / d).mkdir()
        (root / 'data' / 'FTABLE.DAT').write_bytes(b'')
        viewer = root / 'viewer'
        viewer.write_text(f"""#!{sys.executable}
import os, sys
a = sys.argv[1:]
out = a[a.index('--check-event') + 1]
os.mkdir(out)
open(os.path.join(out, 'report.txt'), 'w').write('PASS scene\\n')
""")
        viewer.chmod(0o755)
        (root / 'bake' / 'runs.tsv').write_text('230\t503\tsandoria\t-\n100\t3\tsandoria\t-\n'
                                                '241\t367\twindurst\t-\n')
        with contextlib.redirect_stdout(io.StringIO()) as said, contextlib.redirect_stderr(io.StringIO()):
            cs.main(['-P', '1', '--data-dir', str(root / 'data'), '--viewer', str(viewer),
                     '--zones', '230,235,241', '--out', str(root / 'out'),
                     str(root / 'bake'), str(root / 'pkg')])
        self.assertEqual(said.getvalue(), 'certified 2 of 2\n')
        self.assertEqual((root / 'out' / 'strict-scenes.txt').read_text(), '230/503\n241/367\n')
        self.assertEqual(len((root / 'out' / 'results.tsv').read_text().splitlines()), 2)
        self.assertFalse((root / 'out' / 'runs' / '100-3').exists())

    @unittest.skipIf(os.name == 'nt', 'the fake viewer is a script, which Windows cannot run as a program')
    def test_resume_takes_kept_verdicts_and_runs_the_rest(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for d in ('bake', 'pkg', 'data'):
            (root / d).mkdir()
        (root / 'data' / 'FTABLE.DAT').write_bytes(b'')
        ran = root / 'ran'
        viewer = root / 'viewer'
        viewer.write_text(f"""#!{sys.executable}
import os, sys
a = sys.argv[1:]
i = a.index('--check-event')
out, zone = a[i + 1], a[i + 3]
open({str(ran)!r}, 'a').write(zone + '\\n')
os.mkdir(out)
open(os.path.join(out, 'report.txt'), 'w').write('PASS scene\\n')
""")
        viewer.chmod(0o755)
        (root / 'bake' / 'runs.tsv').write_text('1\t1\tsandoria\t-\n2\t1\tsandoria\t-\n3\t1\tsandoria\t-\n')
        keep = root / 'keep'

        def certify(out):
            with contextlib.redirect_stdout(io.StringIO()) as said, \
                    contextlib.redirect_stderr(io.StringIO()):
                cs.main(['-P', '1', '--data-dir', str(root / 'data'), '--viewer', str(viewer),
                         '--out', str(root / out), '--resume', str(keep),
                         str(root / 'bake'), str(root / 'pkg')])
            return said.getvalue()
        self.assertEqual(certify('a'), 'certified 3 of 3\n')
        self.assertEqual(sorted(p.name for p in keep.iterdir()), ['1-1.tsv', '2-1.tsv', '3-1.tsv'])
        # Stopped part-way: one verdict lost, one cut short while written.
        (keep / '2-1.tsv').unlink()
        (keep / '3-1.tsv').write_text('3\t1\t0\tPASS scene\n')
        ran.write_text('')
        self.assertEqual(certify('b'), 'certified 3 of 3\n')
        self.assertEqual(sorted(ran.read_text().split()), ['2', '3'])
        self.assertEqual((root / 'a' / 'results.tsv').read_text(), (root / 'b' / 'results.tsv').read_text())
        self.assertEqual((root / 'b' / 'strict-scenes.txt').read_text(), '1/1\n2/1\n3/1\n')


class AwayFromTheSourceTree(unittest.TestCase):
    """A released tool runs on a player's machine, where the folder it was
    compiled from does not exist. The first release's tools resolved that
    folder at their start and failed there (os error 2)."""

    # Tools that name the source tree only for a development default (no
    # --output-root given) or in their own tests; the recipe always passes
    # --output-root.
    DEFAULT_ONLY = {'bake_avatar', 'bake_elvaan_avatars', 'bake_puppetmaster_appearance'}

    def test_no_recipe_tool_needs_the_folder_it_was_compiled_from(self):
        tools = sorted({t for s in bg.STEPS.values() for t in s.tools} - {'viewer'})
        self.assertGreater(len(tools), 40)
        for tool in tools:
            crates = Path(__file__).resolve().parents[1] / 'crates'
            found = [*crates.glob(f'*/examples/{tool}.rs'),
                     *crates.glob(f'*/examples/{tool}/main.rs')]
            self.assertEqual(len(found), 1, tool)
            text = found[0].read_text(encoding='utf-8')
            if tool in self.DEFAULT_ONLY:
                continue
            self.assertNotIn('CARGO_MANIFEST_DIR', text,
                             f'{tool}: use asset_cache::local_path::in_source_tree')


if __name__ == '__main__':
    unittest.main()
