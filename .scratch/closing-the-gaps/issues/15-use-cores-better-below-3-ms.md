# 15: Use several cores better below 3 ms per city

**Question:** With four threads, `solve` is behind fast-tsp on pcb3038 at 0.2 and 2 s and on fnl4461 at 2 and 10 s (ticket 14). Which way to use the cores closes that, without going wrong on tiny far-apart clusters (ticket 11)?

**Blocked by:** nothing

**Status:** resolved

**Outdated since 2026-12-31:** [ticket 17](17-cross-the-kicked-tours.md) replaced the ways described here with one search for all instances.

- [x] **Mix:** one thread kicks, the others combine tours, and the better result wins. The kicking one is the safety net for the clusters.
- [x] **Sharing:** all threads kick and take over the best tour 10 or 100 times per run.
- [x] For comparison: today's way, pieces, and combining on all four threads without a safety net.
- [x] Measured on pr1002, pcb3038 and fnl4461 at fast-tsp's time limits, on generated uniform and clustered instances, and on tiny clusters with 600 and 2,000 cities.
- [x] The report names the best way. The user decides what goes into the library.

## Known

- The prototype is the branch `all-cores-proto`: `DS_WAY` picks the way. [ways.py](../ways.py) measures.
- **Corrected on 2026-12-30:** at 0.2 s, everything up to the end of the first local search takes 63 ms on fnl4461 and 55 ms on pcb3038 ([ticket 16](16-first-steps-on-several-cores.md)). This said 0.204 s for fnl4461 before, but that was with 1 s of time: the price rounds take up to a fifth of it.

## Comments

**2026-12-30, measured.** [Results](../results/2026-12-30-ways-below-3-ms.md).

- **Mix** is ahead of fast-tsp with four threads on pcb3038 and fnl4461 at 2 and 10 s. It never missed the best route between tiny clusters.
- **Sharing** gains nothing reliable.
- At 0.07 ms per city (pcb3038, 0.2 s) the mix is worse than today's way, and both are behind fast-tsp.

**Recommendation:** the mix for coordinates up to 10,000 cities from 0.4 to 3 ms per city, with at least two threads. Then the first steps on several cores.

**Left for the user:** whether the mix goes into the library.

**2026-12-30, the user decides: the mix goes into the library.** Built, reviewed and [measured](../results/2026-12-30-mix.md) as recommended: coordinates up to 10,000 cities, from 0.4 to 3 ms per city, at least two threads.

- **Against `main`:** shorter on uniform cities and paths with four threads in every case. Level on clusters with 2,000 cities. On clustered instances with 10,000 cities shorter on average in 10 of 12 cases, and 0.27% longer in two, within the noise.
- **Against fast-tsp with four threads:** ahead on pcb3038 and fnl4461 at 2 and 10 s, behind on pcb3038 at 0.2 s.
- **Accepted:** if a bug makes one thread panic, the call only ends when the time is up.
- **Next:** the first steps on several cores, [ticket 16](16-first-steps-on-several-cores.md).
