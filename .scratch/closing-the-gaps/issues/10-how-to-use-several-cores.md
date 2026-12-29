# 10: How to use several cores

**Question:** Is there a better way to use the cores than cutting the tour into one piece per thread, for some sizes and budgets? The user suggested whole searches side by side as in fast-tsp, or a mix: two independent searches with two threads each.

**Blocked by:** none (ticket 06 decides what EAX does in `solve`)

**Status:** resolved

- [x] A prototype, outside the library, with these ways on four cores:
  - **Pieces** (now): one tour, one piece per thread.
  - **Independent:** four whole searches with their own seeds, the best tour wins.
  - **Shared best**, as fast-tsp does it: whole searches that publish every better tour and take it over before a kick.
  - **Mix:** two searches of two piece-threads each, with and without sharing.
- [x] Measured against pieces and against one core on fresh uniform, clustered and circuit instances: 1,000, 3,000, 10,000, 31,623 and 100,000 cities, at several budgets. Peak memory too.
- [x] fast-tsp with `max_threads=4` against us on the same four cores. So far it was only run with one.
- [x] The report names the best way by size and budget. The user decides what goes into the library.

## What both do today

- **We:** from 10,000 cities with coordinates, one tour is cut into one piece per thread for three quarters of each of 5 rounds, then one thread searches the whole tour ([spec section 6](../../tsp-solver/spec.md)). Everything else uses one core.
- **fast-tsp** (read from its `main` branch on 2026-12-28, `src/tsp/local_search.rs`; we benchmark 0.2.3, not checked there): every thread searches the whole instance from the same nearest-neighbour start with its own random numbers. They are not independent: a better tour goes into a shared slot at once, and each thread takes it over before its next kick. One thread is the default.

## Expectations, nothing measured

- **Below 10,000 cities** we leave three cores idle, so anything that helps is pure gain. Shared best is the simplest candidate.
- **Large instances:** pieces should stay ahead, because four threads make four times the kicks on one tour. Independent searches each make only as many as one core does.
- **Mix:** halves the kicks per tour. It should pay off only where the two tours end up different in useful places and can be combined, not just compared.
- **EAX** needs many different tours to start from. Making them on four cores, and breeding on four, may be worth more than any of the above.

## Comments

**2026-12-28, prototype and night script ready, nothing measured.** It did not have to wait for ticket 06: it only needs a night of its own. The prototype is `prototype-cores/`. It compiles the library's own files, so it measures the real search, and the library is unchanged. With a fixed number of kicks, its "one core" and "pieces" give exactly the library's tours.

| Name in the results | What it is |
|---|---|
| `pieces`, `one` | what the library does today, on four cores and on one, without combining tours |
| `independent` | four searches, the best tour wins |
| `best10`, `best100`, `best1000` | the same, but that many times per run, all with a longer tour take over the best one any search had at the end of a round |
| `now10`, `now100`, `now1000` | the same with the best of the tours they have at that moment |
| `mix`, `mixbest`, `mixnow` | two searches of two piece-threads, sharing nothing or after each of the 5 rounds |
| `solve` | the library on one core, which combines tours (EAX) from 3 ms per city on. Up to 10,000 cities, and only at the longer budget |
| `fast1`, `fast4` | fast-tsp 0.2.3 with one and four threads |

- **Different from fast-tsp:** it takes over a better tour before every kick, we up to 1,000 times per run. Our search accepts worse tours at first, and always going back to the best one could switch that off. That is why there are both `best` and `now`. In a single trial with 3,000 cities and 3 s, 1,000 times cost about 10% of the kicks, and 100 times nearly none.
- **All searches share one start** (prices, candidates, first local search), because it does not depend on the seed.
- **fast-tsp** only takes whole distances up to 65,535, so it gets larger instances scaled down. It runs up to 10,000 cities, because its matrix would need 2 GB at 31,623. Rounding may cost it a little on short edges, most in clustered instances. How much is not measured.
- **Not covered:** paths, matrices, and EAX on several cores. The last one should wait for ticket 06, because its night run may change EAX.
- **What counts as "today":** `pieces` only from 10,000 cities on. Below that it is `one`, and `solve` from 3 ms per city on, up to 10,000 cities.

**Night run,** about 7 hours, not in the same night as ticket 06:

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/cores-night.sh`

One seed each. Up to 10,000 cities there are nine instances per size, at 31,623 six, and at 100,000 only three. So only clear differences count. `cores_report.py` prints every way against `pieces` and against `one`, over all kinds of instances and for each, with the peak memory.

**2026-12-29, measured.** [Results](../results/2026-12-28-cores.md), with the best way by size and budget. No run failed.

- **From 3 ms per city up to 10,000 cities,** EAX on one core, which `solve` does today, is at least level with every way to use four cores.
- **With less time,** four independent searches gain 0.12% at 1,000 cities and 0.04% at 3,000. At 10,000 nothing is clear.
- **Above 10,000 cities** nothing is clearly better than pieces. Independent searches are 0.03 to 0.04% shorter at 31,623 cities, within the noise, and longer at 100,000.
- **fast-tsp with four threads** is ahead at 1,000 cities and 1 s (0.03% ahead of our best way), level at 5 s, and behind `solve` at 10,000 cities.

**Recommendation:** leave the library as it is, no sharing and no mix. Put the cores into EAX instead (ticket 11). **Left for the user:** whether to follow that.

**2026-12-29, the user decides:** the library keeps using the cores as it does today. EAX on several cores is ticket 11.
