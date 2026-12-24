"""The quick benchmark's comparison and warning, with made-up numbers, and its refusal to start:

    python -m unittest discover -s .scratch/tsp-solver/bench -p test_quick_benchmark.py
"""
import fcntl, tempfile, unittest
from pathlib import Path
from unittest import mock

import quick_benchmark
from quick_benchmark import compare


def warnings(before, after, case="uniform cities"):
    runs = {(case, v): [(value, 1.0, 10, "x") for value in values]
            for v, values in (("before", before), ("after", after))}
    return compare(runs)[1]


class Compare(unittest.TestCase):
    def test_warns_from_10_percent(self):
        self.assertEqual(warnings([10, 10, 10], [10.9, 10.9, 10.9]), [])
        self.assertEqual(warnings([10, 10, 10], [11, 11, 11]), ["uniform cities is 10.0% slower"])
        self.assertEqual(len(warnings([2.0], [3.0], "lower bound")), 1)

    def test_only_the_fastest_run_counts(self):
        self.assertEqual(warnings([14, 10, 12], [30, 25, 10.5]), [])
        self.assertEqual(len(warnings([14, 10, 12], [30, 25, 12])), 1)

    def test_faster_is_no_warning(self):
        self.assertEqual(warnings([10], [5]), [])

    def test_says_when_the_exact_solve_did_not_finish(self):
        self.assertEqual(warnings([1.0], [float("inf")], "exact solve"), ["exact solve did not finish"])

    def test_shows_different_results_and_peak_memory(self):
        runs = {("exact solve", "before"): [(1.0, 0, 20, "x")], ("exact solve", "after"): [(1.0, 0, 30, "y")]}
        line, = compare(runs)[0]
        self.assertIn("peak 20 / 30 MB", line)
        self.assertIn("different results", line)


class Refusal(unittest.TestCase):
    """Holds a lock as another benchmark would. The script's own is moved, so that a real benchmark is left alone."""

    def refusal(self, held):
        with tempfile.TemporaryDirectory() as data:
            lock, older = Path(data, "lock"), Path(data, "bench.lock")
            older.touch()
            with open(Path(data, held), "a") as f:
                fcntl.flock(f, fcntl.LOCK_EX)
                argv = ["quick_benchmark.py", "HEAD", "HEAD", "--data", data]
                with mock.patch.object(quick_benchmark, "LOCK", lock), mock.patch("sys.argv", argv):
                    with self.assertRaises(SystemExit) as refused:
                        quick_benchmark.main()
        return str(refused.exception)

    def test_refuses_while_the_gate_or_another_quick_benchmark_runs(self):
        self.assertIn("Another benchmark is running", self.refusal("lock"))

    def test_refuses_while_an_older_script_runs(self):
        self.assertIn("Another benchmark is running", self.refusal("bench.lock"))


if __name__ == "__main__":
    unittest.main()
