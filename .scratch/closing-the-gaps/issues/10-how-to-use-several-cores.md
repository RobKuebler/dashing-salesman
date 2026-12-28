# 10: How to use several cores

**Question:** Is there a better way to use the cores than cutting the tour into one piece per thread, for some sizes and budgets? The user suggested whole searches side by side as in fast-tsp, or a mix: two independent searches with two threads each.

**Blocked by:** none (ticket 06 decides what EAX does in `solve`)

**Status:** ready-for-agent

- [ ] A prototype, outside the library, with these ways on four cores:
  - **Pieces** (now): one tour, one piece per thread.
  - **Independent:** four whole searches with their own seeds, the best tour wins.
  - **Shared best**, as fast-tsp does it: whole searches that publish every better tour and take it over before a kick.
  - **Mix:** two searches of two piece-threads each, with and without sharing.
- [ ] Measured against pieces and against one core on fresh uniform, clustered and circuit instances: 1,000, 3,000, 10,000, 31,623 and 100,000 cities, at several budgets. Peak memory too.
- [ ] fast-tsp with `max_threads=4` against us on the same four cores. So far it was only run with one.
- [ ] The report names the best way by size and budget. The user decides what goes into the library.

## What both do today

- **We:** from 10,000 cities with coordinates, one tour is cut into one piece per thread for three quarters of each of 5 rounds, then one thread searches the whole tour ([spec section 6](../../tsp-solver/spec.md)). Everything else uses one core.
- **fast-tsp** (read from its `main` branch on 2026-12-28, `src/tsp/local_search.rs`; we benchmark 0.2.3, not checked there): every thread searches the whole instance from the same nearest-neighbour start with its own random numbers. They are not independent: a better tour goes into a shared slot at once, and each thread takes it over before its next kick. One thread is the default.

## Expectations, nothing measured

- **Below 10,000 cities** we leave three cores idle, so anything that helps is pure gain. Shared best is the simplest candidate.
- **Large instances:** pieces should stay ahead, because four threads make four times the kicks on one tour. Independent searches each make only as many as one core does.
- **Mix:** halves the kicks per tour. It should pay off only where the two tours end up different in useful places and can be combined, not just compared.
- **EAX** needs many different tours to start from. Making them on four cores, and breeding on four, may be worth more than any of the above.
