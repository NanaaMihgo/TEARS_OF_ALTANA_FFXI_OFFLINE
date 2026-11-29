#!/usr/bin/env python3
"""Synthetic checks for the reference data boundary; never executes Lua."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('candidate_audit', Path(__file__).with_name('audit-retail-model-candidates.py'))
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class LiteralBoundary(unittest.TestCase):
    EMPTY = b'models.main["None"] = { name = "empty", model = 24576 }\n'
    ROW = b'models.main[100] = { name = "Example", model = 24577 }\n'

    def test_records_offsets_and_does_not_infer_zero_is_a_real_model(self):
        rows = audit.literals(self.EMPTY + self.ROW, 'main')
        self.assertEqual(rows[100], (24577, 'Example', 2))
        self.assertEqual(rows[None][0], 24576)

    def test_rejects_duplicate_expressions_wrong_table_and_missing_none(self):
        for data in [self.EMPTY + self.ROW + self.ROW,
                     self.ROW,
                     self.EMPTY + self.ROW.replace(b'24577', b'24576 + 1'),
                     self.EMPTY + self.ROW.replace(b'24577', b'os.execute("anything")'),
                     self.EMPTY + self.ROW.replace(b'models.main[100]', b'models.sub[100]'),
                     self.EMPTY + self.ROW.replace(b'24577', b'65536')]:
            with self.assertRaises(ValueError):
                audit.literals(data, 'main')

    def test_preserves_bad_slot_and_blank_values_for_explicit_quarantine(self):
        rows = audit.literals(self.EMPTY + self.ROW.replace(b'24577', b'1'), 'main')
        self.assertEqual(rows[100][0], 1)
        rows = audit.literals(self.EMPTY + self.ROW.replace(b'24577', b"' '"), 'main')
        self.assertIsNone(rows[100][0])


if __name__ == '__main__':
    unittest.main()
