# 26: Update the performance page

**What to build:** The performance page shows all new comparisons, including where `solve` loses, and states only the claim they support.

**Blocked by:** 19, 20, 21, 22, 23, 24, 25, 27

**Status:** ready-for-agent

- [ ] Versions, settings, hardware and number of cores for every solver.
- [ ] The claim about speed is worded to match the results. "Fastest" only if the numbers show it.

## Comments

**2026-12-31, user:** show LKH from its best side: put its best numbers on the page, or several LKH columns, so that readers see that different setups were tried (ticket 19).

**2026-12-31, from ticket 19:** the page says that LKH only uses one core. It has a threaded build, and four threads in one LKH beat four copies ([results](../results/2026-12-31-lkh-cores.md)). linkern has no parallel mode.

**2026-12-31, user:** cuOpt and GA-EAX are left out of the other comparisons (paths, asymmetric matrices and on). The page still mentions them and says what the problems were (tickets 20 and 21).

**2026-12-31, user:** the page should say that `solve` ran with its defaults (nothing to tune: cities and a time limit), while several other solvers needed settings picked for them, and that the built-in values of `solve` were tuned during development on generated instances.
