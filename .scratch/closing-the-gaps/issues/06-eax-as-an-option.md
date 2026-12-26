# 06: EAX as an option for long runs

**Spec:** [spec.md](../spec.md). Reasons: [research on newer heuristics](../research.md#newer-heuristics).

**Question:** Does combining several of our own tours with edge assembly crossover (EAX) give clearly shorter tours when the user has minutes instead of seconds?

**What to build:** A prototype in `tsp-solver/prototype-core-search/`, 400 to 600 lines, for symmetric round trips. Our search makes the first tours, EAX combines them, and the best tour so far is always kept.

**Blocked by:** 02, 03

**Status:** ready-for-agent

- [ ] The original paper (Nagata and Kobayashi, 2013) is read first. Nobody has yet. Published papers only, no source code.
- [ ] The first tours differ enough. All our runs start from the same greedy tour, which already hurt when we tried to merge tours, so they need different starts.
- [ ] Measured at 1, 5 and 10 minutes against our plain search with the same total time, one core, on fresh generated instances (uniform, clustered, circuit) with 3,000 and 10,000 cities. Then once against LKH on pcb3038, fnl4461 and xmc10150.
- [ ] **Dropped** if it does not at least halve the excess of the plain search after 10 minutes at 3,000 to 5,000 cities. If it only fails at 10,000, the option gets a size limit.
- [ ] The report names the shortest budget at which it pays off, by size.
- [ ] With these numbers the user decides how it is switched on, and what happens with asymmetric instances, paths and several cores.

## Comments

**2026-12-26, opened.** The user wants the library to be fast and good by default, and always to have the option to go the extra mile. So EAX is **never on by default**, whatever the numbers say. It waits for tickets 02 and 03, because better tours from the plain search change both its start and what it has to beat.
