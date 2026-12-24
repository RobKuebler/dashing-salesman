"""The night run's order, its check before the start and its memory limits. The last class starts real systemd services:

    python -m unittest discover -s .scratch/tsp-solver/bench -p test_night.py
"""
import tempfile, unittest
from pathlib import Path
from unittest import mock

import night
from night import Step, problems, run_all

READY = dict(on_mains=True, free_gb=11.0, disk_gb=70.0, busy=[], missing=[])


class RunAll(unittest.TestCase):
    def run_all(self, steps, enough=lambda step: True, fails=()):
        """The names in the order they ran, and the outcome of each."""
        ran = []

        def execute(step):
            ran.append(step.name)
            return "exit code 1" if step.name in fails else "done"

        outcomes = run_all(steps, execute, enough)
        return ran, outcomes

    def test_goes_on_after_a_failure(self):
        steps = [Step(name, "", "", "") for name in "abc"]
        ran, outcomes = self.run_all(steps, fails="b")
        self.assertEqual(ran, ["a", "b", "c"])
        self.assertEqual(outcomes, {"a": "done", "b": "exit code 1", "c": "done"})

    def test_a_step_without_enough_memory_gets_a_second_chance_at_the_end(self):
        steps, asked = [Step(name, "", "", "") for name in "abc"], []

        def enough(step):
            asked.append(step.name)
            return step.name != "a" or asked.count("a") > 1

        ran, outcomes = self.run_all(steps, enough)
        self.assertEqual(ran, ["b", "c", "a"])
        self.assertEqual(outcomes["a"], "done")

    def test_a_step_that_never_gets_enough_memory_is_skipped_and_reported(self):
        ran, outcomes = self.run_all([Step(name, "", "", "") for name in "ab"], lambda step: step.name != "a")
        self.assertEqual(ran, ["b"])
        self.assertEqual(outcomes["a"], "SKIPPED, not enough free memory")


class Problems(unittest.TestCase):
    def test_none_on_a_ready_machine(self):
        self.assertEqual(problems(**READY), [])

    def test_names_everything_that_is_wrong(self):
        for change, word in [(dict(on_mains=False), "charger"), (dict(free_gb=4.1), "4.1 GB"),
                             (dict(disk_gb=2.0), "disk"), (dict(busy=["chrome uses 40% of a core"]), "chrome"),
                             (dict(missing=["wheel"]), "wheel")]:
            found = problems(**{**READY, **change})
            self.assertEqual(len(found), 1, change)
            self.assertIn(word, found[0])

    def test_the_free_memory_covers_the_largest_step(self):
        largest = max(step.memory_gb for step in night.STEPS)
        self.assertEqual(len(problems(**{**READY, "free_gb": float(largest)})), 1)


class Hold(unittest.TestCase):
    def test_says_whether_someone_else_holds_a_lock(self):
        with tempfile.TemporaryDirectory() as folder:
            locks = [Path(folder) / "a", Path(folder) / "b"]
            held = night.hold(locks[1:])
            self.assertTrue(held)
            self.assertIsNone(night.hold(locks))
            held[0].close()
            self.assertTrue(night.hold(locks))


class Steps(unittest.TestCase):
    def test_names_are_unique_and_the_longest_comes_last(self):
        names = [step.name for step in night.STEPS]
        self.assertEqual(len(set(names)), len(names))
        self.assertEqual(names[-1], "gate-coordinates")


class Execute(unittest.TestCase):
    """Real services with small limits."""

    def execute(self, command, **limits):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(night, "LOCK", f"{folder}/lock"):
            step = Step("test", "", command, "", **limits)
            outcome = night.execute(step, command, Path(folder), {})
            return outcome, (Path(folder) / "test.log").read_text()

    def test_reports_success_and_the_exit_code(self):
        self.assertEqual(self.execute("echo hello")[0], "done")
        outcome, log = self.execute("echo hello; exit 3")
        self.assertEqual(outcome, "exit code 3")
        self.assertIn("hello", log)

    def test_a_missed_rule_is_not_mistaken_for_a_crash(self):
        self.assertEqual(self.execute("echo Saved as x.md; exit 1")[0], "finished, a rule is NOT MET")
        self.assertEqual(self.execute("echo Traceback; exit 1")[0], "exit code 1")

    def test_a_failure_in_the_middle_counts(self):
        self.assertEqual(self.execute("false | cat; echo later")[0], "exit code 1")

    def test_only_the_program_over_the_limit_dies(self):
        hungry = """python3 -c 'x = bytearray(300 << 20)' || echo "killed with $?"; echo survived"""
        outcome, log = self.execute(hungry, memory_gb=0.1)
        self.assertEqual(outcome, "done, BUT a program ran out of memory")
        self.assertIn("killed with 137", log)
        self.assertIn("survived", log)

    def test_a_step_that_hangs_is_stopped(self):
        self.assertEqual(self.execute("sleep 60", minutes=0.02)[0], "STOPPED after 0.02 minutes")


class OneAtATime(unittest.TestCase):
    def test_a_step_does_not_run_beside_another_benchmark(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(night, "LOCK", f"{folder}/lock"):
            held = night.hold([Path(folder) / "lock"])
            self.assertEqual(night.execute(Step("test", "", "", ""), "echo hello", Path(folder), {}), "exit code 1")
            self.assertNotIn("hello", (Path(folder) / "test.log").read_text())
            held[0].close()


if __name__ == "__main__":
    unittest.main()
