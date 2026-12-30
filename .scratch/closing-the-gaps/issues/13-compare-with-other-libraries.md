# 13: Compare with the libraries Python users would pick

**What to build:** A small comparison of `solve`, fast-tsp and OR-Tools on the six instances and three time limits of [fast-tsp's comparison page](https://fast-tsp.readthedocs.io/en/latest/comparisons.html), for the docs.

**Blocked by:** nothing

**Status:** resolved

- Instances: berlin52, kroA200, pcb442, pr1002, pcb3038, fnl4461. Limits: 0.2, 2 and 10 s.
- Run everything on our laptop: their numbers come from an Apple M5 Pro and cannot be reused.
- Leave out python-tsp and the other weak ones.
- `docs/performance.md` already compares with fast-tsp and linkern on one core. New here are OR-Tools and very short limits.
- A four-thread column would show a weak spot: fast-tsp gains from threads from about 1,000 cities, while `solve` uses several cores only from 10,000.
- Measure at night, and nothing else at the same time.

## Comments

**2026-12-30.** The user asked whether this is worthwhile. Answer: yes, but small and mainly for the docs. They said not now.

**2026-12-30, later: the user said yes, by day.** Measured with [libraries.py](../libraries.py): [before ticket 14](../results/2026-12-30-libraries.md) and [with all cores](../results/2026-12-30-all-cores.md). The second one is in `docs/performance.md`.
