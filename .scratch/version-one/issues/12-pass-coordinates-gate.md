# 12: Pass the coordinates gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, coordinates". Reasons: design ticket [11](../../tsp-solver/issues/11-speed-targets.md).

**What to build:** `solve` is shown to be no worse than the prototype and level with linkern and fast-tsp on coordinates, for round trips and paths.

**Blocked by:** 10, 11

**Status:** ready-for-agent

- [ ] A complete run passes rules 1 to 4 on one core. The results are committed, with the version, the machine and the date.
- [ ] If settings had to be tuned, that was done on generated instances only, never on the benchmark instances. The changed settings and their measured effect are noted under `## Comments`.
- [ ] All tests still pass after any tuning.
- [ ] If a rule cannot be met after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The rules are not relaxed without the user.
- [ ] How far the goals in section 11 are met is noted. They do not block this ticket.
- [ ] No other benchmark or build ran at the same time.

## Comments

**2026-12-24, rule 1 on clustered instances is partly chance.** On a single clustered instance with 10,000 cities, this version and the prototype differ by 0.3 to 0.4 points (standard deviation) in either direction, although they are level over 40 instances (0.249 against 0.235, see ticket 09). Five or ten seeds hardly average this out, because all of them begin with the same starting tour. So C10k.0, C31k.0 and C100k.0 can miss rule 1 without a defect. If one does, compare on many generated instances before tuning, and bring the result to the user. The rule itself is unchanged.

**2026-12-24, started, full gate still to run.** The first full run was stopped shortly after its start, because the user wants it to run overnight. It gave no result. In the short mode at `79695e3`, pcb3038 at 1 s missed rule 1 against the prototype, also on repeat (0.343 against 0.219, then 0.358 against 0.246). On generated instances with 3,000 cities, 1 s and one seed, the two are level: this version minus the prototype is +0.013 ± 0.030% on 15 uniform instances (`portgen 3000`, seeds 41 to 55) and -0.013 ± 0.074% on 15 circuit-like ones (`circuit.py 3000`, same seeds). So nothing was tuned.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `gate-coordinates`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.
