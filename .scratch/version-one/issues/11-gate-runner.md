# 11: Gate runner for coordinates

**Spec:** [section 11](../../tsp-solver/spec.md), "Release gate" and "Work on the benchmark scripts". Reasons: design tickets [01](../../tsp-solver/issues/01-rivals.md) and [11](../../tsp-solver/issues/11-speed-targets.md).

**What to build:** One command measures an installed wheel against the prototype and the rivals on the coordinate instances, applies the rules of the gate, and says for each rule whether it passed. The existing benchmark script is the starting point. Tickets 14, 15, 20 and 23 add their own checks to it.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] The version under test is a wheel, installed in a clean environment, not a local build.
- [ ] Runs are fresh instead of skipped when `results.jsonl` already has them. Five seeds, `threads=1`, and the instances and budgets from section 11.
- [ ] The prototype is built from the commits listed in section 11, and the script fails clearly if one no longer builds.
- [ ] Rules 1, 2 and 3 are evaluated automatically, with their exemptions, and rule 4 repeats a miss once with ten new seeds for both sides.
- [ ] Path modes can be run for the version under test and for the prototype. Until ticket 10 is done, they are reported as not available instead of failing the script.
- [ ] Only one benchmark runs at a time: a second start refuses to run while the first is going.
- [ ] A short mode with one small instance and one short budget runs through every step in a few minutes. Its output is noted under `## Comments`.
- [ ] Instances and rivals are downloaded by the setup script, never committed.
