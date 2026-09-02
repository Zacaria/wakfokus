import importlib.util
from pathlib import Path
import unittest


MODULE_PATH = Path(__file__).with_name("run_bounded_macos_probe.py")
SPEC = importlib.util.spec_from_file_location("run_bounded_macos_probe", MODULE_PATH)
assert SPEC and SPEC.loader
PROBE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PROBE)


class ProbePidTrackingTests(unittest.TestCase):
    def test_keeps_tracking_the_current_process(self) -> None:
        self.assertEqual(PROBE.select_active_pid(41, [41]), 41)

    def test_follows_a_single_replacement_process(self) -> None:
        self.assertEqual(PROBE.select_active_pid(41, [42]), 42)

    def test_waits_when_no_process_is_visible(self) -> None:
        self.assertIsNone(PROBE.select_active_pid(41, []))

    def test_refuses_an_ambiguous_replacement(self) -> None:
        with self.assertRaises(RuntimeError):
            PROBE.select_active_pid(41, [42, 43])


if __name__ == "__main__":
    unittest.main()
