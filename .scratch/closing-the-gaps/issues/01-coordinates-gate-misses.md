# 01: The coordinates gate misses 10 cases

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, coordinates". Comes from [ticket 12](../../version-one/issues/12-pass-coordinates-gate.md).

**What to build:** A complete run of the coordinates gate passes rules 1 to 4.

**Blocked by:** none

**Status:** ready-for-agent

- [ ] **Route kicks:** the library is measured on xmc10150 at 10 s, five seeds, as it is, without route kicks, and with their share of the time scaled by the number of long edges. The number of long edges is logged, also on pcb3038 and d18512.
- [ ] **Unlucky setup:** pcb3038 is measured at 10 s, five seeds, as it is and with x and y swapped, for us and for fast-tsp. If our median moves by about 0.1 points, the setup is a cause.
- [ ] The cause of the misses is found, or what was ruled out is written down.
- [ ] `circuit.py` can make instances with 2 to 10 long edges. Every number in the fix is set on generated instances, not on xmc10150.
- [ ] What is confirmed is fixed in the library. Uniform and clustered instances lose at most 0.02 points.
- [ ] A complete run passes rules 1 to 4 on one core. Rules are not relaxed without the user.

A release needs its own yes from the user.

## Comments

**2026-12-26, opened.** The user accepted the misses for now: they do not block ticket 12. Missed twice in the [last run](../../version-one/results/2026-12-26-gate-coordinates.md) on `7f3e3cf`:

| Rule | Cases |
|---|---|
| 1, against the prototype | pcb3038 10 s, xmc10150 10 s, C31k.0 10 and 60 s, C100k.0 60 s |
| 2, against linkern and fast-tsp | pcb3038 1 and 10 s (fast-tsp), xmc10150 1 s (linkern) |
| 3, paths | C10k.0 fixed start and end 1 s, C10k.0 fixed start 10 s |

Ticket 12's comments list what was tried. Its suspected cause, not proven: every seed of an instance starts from the same tour, so a single instance can sit a few tenths above or below the prototype.

**2026-12-26, moved** from version one, where it was ticket 29, and extended after the [research](../research.md#fast-tsp). Main suspect for xmc10150: route kicks use up to 60% of the time although hardly any long edge is left. Ticket 12 ruled that out, but on circuits with far more long edges. A possible share is `min(0.6, 0.015 x number of long edges)`, which leaves C10k.0 with its roughly 40 long edges unchanged. The user allowed the fix in the library, because it repairs a regression.
