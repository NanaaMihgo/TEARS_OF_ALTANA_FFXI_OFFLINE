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
import fcntl

HERE = Path(__file__).resolve().parent

def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE/file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module

cache = load('cache', 'build-cache.py')
dev = load('dev', 'dev-check.py')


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


if __name__ == '__main__':
    unittest.main()
