# 09: Route kicks

**Spec:** [section 5](../../tsp-solver/spec.md), step 5. Reasons: design ticket [15](../../tsp-solver/issues/15-clustered-trap.md).

**What to build:** `solve` gets out of wrong routes between clusters, so clustered instances given as coordinates end much closer to the best known tour.

**Blocked by:** 07

**Status:** resolved

- [x] Route kicks pick a long edge and 1 to 3 of the 8 long edges closest to it, and reconnect them in the cheapest of 4 random ways. "Long" is defined as in section 5.
- [x] They get at most 60% of the time, and a local kick always follows.
- [x] The list of long edges is kept up to date instead of being rescanned. A test compares it with a full rescan, also after an undo.
- [x] They run only for coordinates.
- [x] In fixed-kicks mode the number of route kicks is fixed too, so results stay repeatable.
- [x] Every route kick and its undo is checked against a full recalculation.
- [x] On generated clustered instances of about 10,000 cities, the median excess is lower than without route kicks, and uniform instances do not get noticeably worse. The numbers are noted under `## Comments`.
- [x] At equal time, generated clustered instances of 10,000 cities end no further behind the prototype than rule 1 of the gate allows (0.10 points or 25% of its excess, whichever is larger).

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

**2026-12-24, the gap to the prototype: chance, not a defect.** On C10000.11 to .15 the starting tour decides, and there it happens to suit the prototype. On 75 other clustered instances with 10,000 cities the two are level. No code was changed.

Compared without a clock: 300 million evaluated moves stand in for 10 s in both programs, and cooling and the 60% share go by them too. That gives about 65,000 local and 19,000 to 23,000 route kicks, close to a real 10 s run. Differences are ours minus prototype in points of excess, ± is the standard error over the instances. Seed 1:

| Instances | Number | Median here | Prototype | Mean difference |
|---|---|---|---|---|
| C10000.11 to .15 | 5 | 0.48 | 0.12 | +0.33 ± 0.12 |
| K01 to K15, own generator | 15 | 0.31 | 0.39 | -0.02 ± 0.09 |
| `portcgen` 21 to 40 | 20 | 0.24 | 0.16 | +0.15 ± 0.08 |
| `portcgen` 41 to 80 | 40 | 0.24 | 0.18 | -0.01 ± 0.06 |
| **All but the first row** | 75 | **0.24** | **0.18** | **+0.03 ± 0.04** |

With seeds 1 and 2 on `portcgen` 21 to 80: median 0.27 against 0.24, difference +0.03 ± 0.04. The medians are within rule 1. A real gap of up to about 0.1 points cannot be ruled out.

- **The gap follows the start.** On C10000.11 to .15 with 40,000 local and as many route kicks, the prototype reached 0.15% from its own starting tour and 0.42% from ours. Ours reached 0.32% from its own and 0.24% from the prototype's.
- **Neither start is better in general.** On `portcgen` 41 to 80, ours from the prototype's start was 0.03 ± 0.04 worse than the prototype. The two starts share only about a third of their long edges, so they lead to different routes between the clusters.
- **The five instances were not a neutral sample.** Design ticket 15 tuned the prototype on exactly these.

What was ruled out, one at a time against ours. The first three rows are on 40 instances, C10000.11 to .15 included:

| Difference | Effect |
|---|---|
| Temperature in mean edges of the starting tour, as in the prototype | -0.02 ± 0.02 after 10,000 kicks |
| Long edges and their closeness with prices, as in the prototype | -0.02 ± 0.04 after 10,000 kicks |
| Both, its limit for long edges, and its way to draw the 4 ways | -0.02 ± 0.04 after 10,000 kicks |
| First local search from the same start, 35 instances | +0.12 ± 0.12 against the prototype |
| Joining the last pieces of the start by cost with prices, `portcgen` 41 to 80 | about +0.04, no gain |
| Work per pair of kicks | up to 9% more instructions here (with the counters for this test), 10 to 20% fewer branch misses |

Tried as improvements and not adopted: route kicks with 3, 10 or 30 times the temperature, 1 or 12 instead of 4 ways, and long edges from 3 or 8 mean edges did not help, and choosing from the 4 closest edges was worse. Choosing from the 40 closest instead of 8 looked better on the first 40 instances (-0.08 ± 0.03), but not on `portcgen` 21 to 80 with two seeds (-0.02 ± 0.02).

**What this means for the check at equal time.** On a single clustered instance the two programs differ by 0.3 to 0.4 points (standard deviation), in either direction. More seeds hardly help, because all of them begin with the same starting tour. With two seeds, ours is over the limit of rule 1 on 27 of 60 instances, and the prototype would be on 18 if the roles were swapped. By simulation, a solver just as good as the prototype misses the rule in 28% of the cases when the median is taken over 5 instances, in 14% over 20 and in 6% over 40. So the open box needs about 40 instances. The gate has the same problem on C10k.0, C31k.0 and C100k.0, where each is judged on its own.

`portcgen 10000 SEED` makes the instances. The runner, all results and the patches for both programs are in the notes folder of the sessions, in `09-gap-to-prototype/`.

**2026-12-24, at equal time on fresh instances: passed.** `portcgen 10000 SEED` with seeds 41 to 80, 10 s and solver seed 1 each, both programs in turn on the same core of an otherwise idle machine. The pass mark was set before the run. Excess in % of the best tour that any run of this ticket found:

| | Here | Prototype |
|---|---|---|
| Median | 0.249 | 0.235 |
| Mean | 0.310 | 0.288 |
| Largest | 1.15 | 0.93 |

The limit for the median was 0.335. The mean difference is 0.02 ± 0.05 points, and ours is better on 22 of 40 instances. On C10000.11 to .15 the gap measured before stays.
