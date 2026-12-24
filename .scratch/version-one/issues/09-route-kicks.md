# 09: Route kicks

**Spec:** [section 5](../../tsp-solver/spec.md), step 5. Reasons: design ticket [15](../../tsp-solver/issues/15-clustered-trap.md).

**What to build:** `solve` gets out of wrong routes between clusters, so clustered instances given as coordinates end much closer to the best known tour.

**Blocked by:** 07

**Status:** ready-for-agent

- [x] Route kicks pick a long edge and 1 to 3 of the 8 long edges closest to it, and reconnect them in the cheapest of 4 random ways. "Long" is defined as in section 5.
- [x] They get at most 60% of the time, and a local kick always follows.
- [x] The list of long edges is kept up to date instead of being rescanned. A test compares it with a full rescan, also after an undo.
- [x] They run only for coordinates.
- [x] In fixed-kicks mode the number of route kicks is fixed too, so results stay repeatable.
- [x] Every route kick and its undo is checked against a full recalculation.
- [x] On generated clustered instances of about 10,000 cities, the median excess is lower than without route kicks, and uniform instances do not get noticeably worse. The numbers are noted under `## Comments`.
- [ ] At equal time, generated clustered instances of 10,000 cities end no further behind the prototype than rule 1 of the gate allows (0.10 points or 25% of its excess, whichever is larger).

## Comments

**2026-12-24, with and without route kicks.** Generated instances with 10,000 cities and rounded distances, fixed kicks, no prices, same seeds. A route kick evaluates about 3 times as many moves as a local kick, so the version without them got about 4 times the local kicks. Both sides then evaluated about the same number of moves. The excess is the median in %, measured against the best tour that any run in design ticket 15 or 17 found.

| Clustered instance | Short, with | Without | Long, with | Without |
|---|---|---|---|---|
| C10000.11 | 1.23 | 1.39 | 1.06 | 1.25 |
| C10000.12 | 1.28 | 1.22 | 1.21 | 1.29 |
| C10000.13 | 0.72 | 0.86 | 0.26 | 0.95 |
| C10000.14 | 0.41 | 0.62 | 0.28 | 0.72 |
| C10000.15 | 0.73 | 0.96 | 0.64 | 0.77 |
| Median of all runs | **0.80** | **0.96** | **0.64** | **0.95** |

- Short: 20,000 local kicks with route kicks, 85,000 without, 3 seeds, 260 to 310 million evaluated moves. Long: 60,000 and 255,000, 2 seeds, 750 to 900 million.
- **Uniform cities:** no change at all. Five instances with 3 seeds each never had two long edges, so no route kick ran, and all 15 costs were the same with and without.
- **Circuit boards** (V10000.11 and .12, 3 seeds, 180 million evaluated moves): 0.39 and 0.33 with route kicks, 0.63 and 0.53 without. The loss of the prototype on pla85900 was not checked again.
- **Share of the time:** with a budget of 3 s, route kicks took 60.0% on C3000.12, C10000.12 and C100000.11, and 59% on V10000.11.
- The comparison at equal time is still to be done, on an idle machine.

**Against the prototype** with the same settings, 20,000 local kicks and as many route kicks, 3 seeds: median 0.69 there, 0.80 here. The instance decides which one wins: C10000.15 goes to this version (0.73 against 1.12), C10000.11 to the prototype (0.44 against 1.23). On C10000.11, route kicks close only a small part of the distance to the prototype that ticket 07 found.

**Decisions**

- **What counts as long stays fixed** at 5 mean edges of the tour after the first local search. If it followed the tour, any change could make edges long in places it did not touch, and finding them takes a full scan. After the first local search, the tour gets only a few percent cheaper.
- **Fixed kicks:** one route kick precedes every local kick, as long as there are two long edges. That is a larger share of the work than 60%.
- With exactly two long edges, a route kick changes both. The prototype needed three.

The counts of evaluated moves come from counters in a scratch copy, which are not part of the code.

**2026-12-24, reopened: behind the prototype on clustered cities.** Merged with ticket 08, 10 s, one core, nothing else running, prototype `d1d3fbe` with the gate's settings. Distance in % from the best of all six runs, seeds 1 / 2 / 3:

| Instance | Here | Prototype |
|---|---|---|
| C10000.11 | 0.34 / 0.33 / 0.40 | 0.03 / 0.00 / 0.03 |
| C10000.12 | 0.01 / 0.13 / 0.00 | 0.09 / 0.27 / 0.29 |
| C10000.13 | 0.63 / 0.62 / 0.62 | 0.26 / 0.28 / 0.00 |
| C10000.14 | 0.40 / 0.37 / 0.42 | 0.17 / 0.08 / 0.00 |
| C10000.15 | 0.31 / 0.40 / 0.41 | 0.00 / 0.22 / 0.02 |

The median over the instances is 0.40 against 0.08. Uniform cities are level. Here, all seeds of an instance end close together, so the search probably stays on one route. The cause is not known yet.
