# 13: Several cores for round trips

**Spec:** [section 6](../../tsp-solver/spec.md) and [section 13](../../tsp-solver/spec.md) (thread limit). Reasons: design ticket [19](../../tsp-solver/issues/19-several-cores.md).

**What to build:** For round trips given as coordinates with at least 10,000 cities, `solve` uses all physical cores by default, or as many as `threads` says, and finds better tours in the same time.

**Blocked by:** 10

**Status:** ready-for-agent

- [ ] The time after setup is split into 5 rounds with new cuts every time. For three quarters of a round, each thread searches its piece as a path with fixed ends. In the last quarter, one thread searches the whole tour.
- [ ] All pieces share one cooling schedule, and each has its own random seed.
- [ ] The default is the number of physical cores, with at most one thread per 1,000 cities.
- [ ] `threads` below 1 is rejected. Matrices, smaller instances and, until ticket 14, paths accept `threads` and use one core.
- [ ] The result is always a valid tour with the right cost, and a fixed number of kicks and threads gives the same result twice.
- [ ] Ctrl-C and the time budget work with several threads.
- [ ] On a generated instance of 100,000 cities and a 10 s budget, 4 threads give a lower median cost than 1. The numbers are noted under `## Comments`.
