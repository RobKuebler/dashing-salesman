# 29: The coordinates gate misses 10 cases

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, coordinates". Comes from [ticket 12](12-pass-coordinates-gate.md).

**What to build:** A complete run of the coordinates gate passes rules 1 to 4.

**Blocked by:** none

**Status:** ready-for-agent

- [ ] The cause of the misses is found, or what was ruled out is written down. pcb3038 against fast-tsp and xmc10150 at 1 s have not been looked into.
- [ ] A complete run passes rules 1 to 4 on one core. Tuning is done on generated instances only, and rules are not relaxed without the user.

## Comments

**2026-12-26, opened.** The user accepted the misses for now: they do not block ticket 12. Missed twice in the [last run](../results/2026-12-26-gate-coordinates.md) on `7f3e3cf`:

| Rule | Cases |
|---|---|
| 1, against the prototype | pcb3038 10 s, xmc10150 10 s, C31k.0 10 and 60 s, C100k.0 60 s |
| 2, against linkern and fast-tsp | pcb3038 1 and 10 s (fast-tsp), xmc10150 1 s (linkern) |
| 3, paths | C10k.0 fixed start and end 1 s, C10k.0 fixed start 10 s |

Ticket 12's comments list what was tried. Its suspected cause, not proven: every seed of an instance starts from the same tour, so a single instance can sit a few tenths above or below the prototype.
