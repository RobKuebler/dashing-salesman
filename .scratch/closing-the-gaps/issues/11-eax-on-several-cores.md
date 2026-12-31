# 11: EAX on several cores

**Question:** Does one EAX run spread over four cores pay off earlier than 3 ms per city, and above 10,000 cities? And does it stay within a sensible amount of memory?

**Blocked by:** 06 (its night run may change EAX). The first box is not blocked.

**Status:** resolved

**Outdated since 2026-12-31:** [ticket 17](17-cross-the-kicked-tours.md) replaced the ways described here with one search for all instances.

- [x] **Memory first, on one core.** Find out what needs more than 9 GB at 100,000 cities, and fix it. See below for the main suspect. Peak memory before and after at 10,000, 31,623 and 100,000 cities.
- [x] A prototype, outside the library, that spreads one EAX run over several threads:
  - **First tours:** every thread makes its own from random orders.
  - **Pairs:** the pairs of a generation are shared out among the threads.
- [x] Measured on four cores against EAX on one core, and against what `solve` does today: 1,000 to 31,623 cities, uniform, clustered and circuit, from 1 ms per city on. 100,000 cities only if the memory allows it. Peak memory too.
- [x] The report names the shortest time per city and the largest size at which it pays off. The user decides what goes into the library.

## Why

Ticket 10, preliminary (one seed, last table still open): with 4 to 5 ms per city, EAX on one core beat every way to use four cores at 3,000 and 10,000 cities, and was level at 1,000. Below 3 ms per city, where `solve` does not use EAX, four cores gain only 0.04 to 0.12%.

Four separate EAX runs with the best one winning are not worth building first: with enough time, runs end close together, and each would still need the full time.

## Memory

- **Known:** 158 MB at 10,000 cities. At 100,000, the built version was killed at 3 GB and again at 9 GB, and the prototype asked for 15.9 GB at once ([results](../results/2026-12-28-eax.md)).
- **It is not the tours.** All threads share them, and 300 tours need 8 bytes per city each: 24 MB at 10,000 cities, 240 MB at 100,000.
- **Main suspect, from reading the code, not tested:** the undo log of the local search that makes the first tours. In `improve_all` (`dashing-salesman/src/search.rs`), `keep` empties it only after a city has no move left. From a random order, one city may make very many moves in a row, and each can write up to half of the tour. So the log could grow with the square of the number of cities, which would fit the numbers above. The fix would be to call `keep` after every move there.
- **With several threads,** the part that grows is what each thread holds for itself. If the first tours keep their log, four threads need about four times as much for it: roughly 600 MB at 10,000 cities. If the log is gone, a thread needs little more than a few arrays with one entry per city.

## What to watch out for

- **Edge counts:** the best child of a pair is chosen by how many tours have each edge, and every replacement changes that. Threads could use the counts from the start of the generation and update them at its end. That changes the algorithm, so compare the tours at equal numbers of generations too.
- **Parents:** a pair reads the next tour in line, which another thread may be replacing. Read all parents from the start of the generation.
- **The planned number of tours** assumes 50 microseconds per tour and city on one core.
- **The limits** of 3 ms per city and 10,000 cities were set for one core.
- **Not included:** paths, matrices and asymmetric instances (ticket 09).

## Comments

**2026-12-29, the memory is fixed, the prototype and the night script are ready. Nothing is measured yet.**

- **Memory:** the suspicion was right. From a random order through 3,000 cities, a single city's moves filled the undo log with 2.1 million entries, and that grows with the square of the number of cities. `improve_all` now calls `keep` after every move. A test makes sure that the log never holds more than one move.
- **Time:** the same loop did not look at the clock between the moves of one city. Now it does, and `the_first_tours_leave_time_to_combine_them` passes on the user's laptop (see ticket 06).
- **The prototype** is in `prototype-cores/src/crossover/spread.rs`, the library's EAX is unchanged. Threads make the first tours and share out the pairs of a generation. All pairs see the tours and edge counts from the start of the generation, and children take their places at its end. So the result is the same on any number of threads, unless the time runs out.
- **Price:** until the end of a generation, the new tours are kept next to the old ones. That can double the memory for tours, to about 480 MB at 100,000 cities.

| Name in the results | What it is |
|---|---|
| `solve` | what the library does today with four threads: EAX on one core from 3 ms per city up to 10,000 cities, otherwise pieces from 10,000 cities on and one core below |
| `one` | the library's EAX on one core, also where `solve` does not use it |
| `four`, `fewer` | EAX on four cores with four times or twice as many tours as on one, but at most 300: `four` reaches that at 3.75 ms per city, `fewer` at 7.5 |
| `grown1`, `grown4` | EAX on one and four cores, with fewer tours above 10,000 cities (as `--grow` in ticket 06). `grown1` is the prototype on one thread |

**Night run,** about 6.5 hours, when the user says so:

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/eax-cores-night.sh`

It measures 1,000 to 31,623 cities from 1 ms per city on, 100,000 cities at 3 ms, the peak memory before and after the fix, and both kinds of EAX for the same number of generations. Mostly one seed, so only clear differences count. "Before" at 100,000 cities is not run again: it needed over 9 GB (ticket 06). **Not covered:** sizes between 10,000 and 31,623.

**2026-12-30, measured.** [Results](../results/2026-12-30-eax-cores.md). No run failed.

- **Shortest time:** 1 ms per city, the shortest measured, at 1,000 to 31,623 cities.
- **Largest size:** 31,623 cities, on four cores with fewer tours. Not at 100,000.
- **Memory:** fixed, at most 189 MB.

**Recommendation:** lower the limit of 3 ms per city to 1 ms, which needs no new code. Build EAX on several cores for coordinates from 10,000 up to 31,623 cities, with fewer tours above 10,000. Below 10,000 cities it gains too little for the extra code, except at 10,000 with less than 3 ms. Before that: more seeds, and a size between 10,000 and 31,623.

**Left for the user:** what goes into the library.

**2026-12-30, the user decides: the limit for coordinates stays at 3 ms per city.** 1 ms was tried and is not in the library. With 600 cities in 12 tiny far-apart clusters, `solve` with 1 ms per city missed the best route by up to 8% (1 s) and, in most tries at 1.7 s, by 3 to 9%, where the long search of today finds it. One instance, three seeds, by day. The generated clustered instances of this ticket do not show it. The attempt is on the local branch `eax-1ms`.

Before anyone tries a lower limit again: a test with such clusters, at several sizes, has to pass. EAX on several cores is still open. It needs more seeds and a size between 10,000 and 31,623 first.

**2026-12-30, built on the branch `eax-cores`, not merged yet.** `solve` combines tours on all its threads for coordinates from 10,000 to 31,623 cities, from 1 ms per city on, with fewer tours above 10,000. The night run decides:

- [x] `bash .scratch/closing-the-gaps/night-11-12.sh`, together with the matrix numbers of ticket 12.
- [x] Merge if it gains as the prototype did and the tiny clusters are not worse than on `main`. If they are worse below 3 ms per city, that limit becomes 3 ms.

**2026-12-30, measured and merged with 3 ms per city,** as the user decided. [Results](../results/2026-12-30-eax-library.md).

| Against `main`, four threads | 1 ms per city | 3 ms | 10 ms |
|---|---|---|---|
| 10,000 cities | -0.188% | -0.025% | -0.004% |
| 20,000 cities | -0.140% | -0.125% | -0.103% |
| 31,623 cities | -0.088% | -0.211% | -0.145% |

- Paths gain as much or more, and two threads work too (31,623 cities, 3 ms: -0.178%).
- At 1 ms, one of four runs on tiny clusters with 20,000 cities was about 1% longer. So the limit stays 3 ms per city, and only the largest size grows: 31,623 cities with more than one thread.
- **Not covered:** more than two seeds on the clusters, so 3 ms is not proven safe, only not seen to fail.
