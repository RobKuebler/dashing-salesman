# 13: Several cores for round trips

**Spec:** [section 6](../../tsp-solver/spec.md) and [section 13](../../tsp-solver/spec.md) (thread limit). Reasons: design ticket [19](../../tsp-solver/issues/19-several-cores.md).

**What to build:** For round trips given as coordinates with at least 10,000 cities, `solve` uses all physical cores by default, or as many as `threads` says, and finds better tours in the same time.

**Blocked by:** 10

**Status:** resolved

- [x] The time after setup is split into 5 rounds with new cuts every time. For three quarters of a round, each thread searches its piece as a path with fixed ends. In the last quarter, one thread searches the whole tour.
- [x] All pieces share one cooling schedule, and each has its own random seed.
- [x] The default is the number of physical cores, with at most one thread per 1,000 cities.
- [x] `threads` below 1 is rejected. Matrices, smaller instances and, until ticket 14, paths accept `threads` and use one core.
- [x] The result is always a valid tour with the right cost, and a fixed number of kicks and threads gives the same result twice.
- [x] Ctrl-C and the time budget work with several threads.
- [x] On a generated instance of 100,000 cities and a 10 s budget, 4 threads give a lower median cost than 1. The numbers are noted under `## Comments`.

## Comments

**2026-12-24, how it works.** `pieces.rs` holds the 5 rounds. In each, the tour is cut into one piece per thread, starting at a random city. Each thread copies only the coordinates, prices and candidates of its own piece, and searches it as a path with fixed ends. One thread then searches the whole tour for the last quarter.

**Decided here:**

- **A fixed number of kicks stands for the time**, as everywhere in the search. Every thread makes as many kicks as one thread alone would make in the same step. So with `T` threads there are `0.75 T + 0.25` times as many kicks in total.
- **All pieces measure in mean edges of the whole tour**: temperature, long edges and tolerance. Otherwise a piece within a dense cluster would be searched colder than one outside.
- **Candidates outside of a piece** are replaced by the cities visited right before and after. Each city needs 8, and the random walks need a way on. A piece needs at least 10 cities for that, and `solve` never cuts below 1,000.
- **The best tour between two steps is kept**, because a step can end with a worse tour than it began with.
- **A panic on one thread** ends the others after their current kick, and then the call panics. If the system has no thread left, the piece stays as it is.
- **Counting physical cores** uses the `num_cpus` crate, as section 13 of the spec says. It ignores the limits of containers, so the default is never more than the logical cores that the standard library reports. The user agreed to the download on 2026-12-24.

**One thread is unchanged.** 12,488 runs with fixed kicks give the same order as `2e4a620`: 2 generated instances with 10,000 cities, in all three metrics and all path modes, matrices with up to 1,667 cities, and small instances of every kind.

**Do the threads help?** Counted in kicks, not measured in time. 3 threads with 40,000 or 160,000 kicks each, against one thread with as many as one of them. Generated instances with 10,000 cities, one seed, in % of the cost:

| | Kicks per thread | Instances | 3 threads minus 1 |
|---|---|---|---|
| Uniform | 40,000 | 8 | -0.02 ± 0.01 |
| Clustered | 40,000 | 20 | +0.06 ± 0.05 |
| Clustered | 160,000 | 12 | -0.00 ± 0.07 |

So at 10,000 clustered cities, 3 threads were no better than one. In single cases they were up to 0.9% worse, because the route between the clusters got stuck. Searching the whole tour at the beginning of a round instead of at its end gave +0.01 ± 0.02 and -0.02 ± 0.02, with fewer bad cases. The difference to the order above is within the noise, so the order in section 6 stays.

**2026-12-24, 4 threads against 1.** `fdd54e6`, E100000.11 (100,000 uniform cities), 10 s, on an i5-10300H with 4 physical cores and nothing else building or measuring:

| Seed | 1 thread | 4 threads | Difference |
|---|---|---|---|
| 1 | 227,098,115 | 226,902,412 | -0.09% |
| 2 | 227,198,187 | 226,829,077 | -0.16% |
| 3 | 227,187,880 | 226,889,714 | -0.13% |
| Median | 227,187,880 | 226,889,714 | -0.13% |

**Clustered cities, 10,000 each,** the smallest size that uses several threads: 12 instances (`portcgen 10000`, seeds 81 to 92), 10 s, one seed. 4 threads minus 1 is +0.02 ± 0.04% on average, from -0.19% to +0.24%, and 4 threads are better on 7 of 12.
