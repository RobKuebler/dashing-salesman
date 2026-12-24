# Find out why the search gets stuck on clustered cities

Type: prototype
Status: resolved
Blocked by: 13
Map: ../map.md

## Question

What keeps the search about 1.3% above the best known tour on 10,000 clustered cities, and what fixes it cheaply?

On C10k.0 the version from ticket 13 gives 1.42% at 10 s and 1.29% at 60 s (LKH 0.48 and 0.13). All 60 s runs end between 1.21 and 1.34, merged ones included. Without prices, ticket 07 ranged from 0.40 to 1.41. So more time does not help, and the tours probably share a wrong route between clusters (not confirmed).

- First compare a stuck tour with LKH's: are the differences a few long edges between clusters, or many small ones?
- Every run starts from the same greedy tour. Try starts that differ from run to run. Starting from the nearest-city tour did not help in tuning.
- Which of ticket 13's changes made 60 s worse: prices, kicks or temperature? They were only benchmarked together.

Tune on several generated clustered instances and seeds, not on C10k.0. Keep the 1.5 GB memory cap, and do not make uniform instances worse.

## Answer

Decided with the user on 2026-12-23: **version one gets route kicks.** Besides the local kicks, the search repeatedly takes 2 to 4 long tour edges that lie close together, reconnects them another way, improves the tour as usual, and keeps or undoes the result under the normal acceptance rule. How much time they get (60% here) is a tuning detail, not part of the decision.

The loss on pla85900 is accepted for now and stays open on the map. The cheaper alternative, not chosen, is a much higher starting temperature: no new code, but only 0.37% against 0.21% on the clustered tuning instances (2 seeds), and never checked on uniform ones.

## Findings (2026-12-23)

Code: [prototype-core-search](../prototype-core-search/), `hop()` in `search.rs`, about 60 lines. All runs: [bench/results.md](../bench/results.md), solver `proto-route`.

**Cause: the route between clusters.** Only about 30 to 45 edges of a 10,000-city tour are longer than 10 mean edges. In stuck tours typically 10 to 20 of them differ from LKH's, and most of the excess sits in one connected group of differences. The short edges are about as good as LKH's. linkern shows the same pattern on C10k.0. The likely reason (not measured) is that a local kick rarely changes several long edges at once.

Benchmark, median % above the optimal or best known tour (3 seeds, 2 above 85,000 cities):

| Instance | Budget | Ticket 13 | With route kicks | LKH | linkern |
|---|---|---|---|---|---|
| C10k.0 | 1 / 10 / 60 s | 1.70 / 1.42 / 1.29 | 0.64 / 0.81 / 0.28 | 8.44 / 0.48 / 0.13 | 2.19 / 1.37 / 1.26 |
| C100k.0 | 10 / 60 s | 1.77 / 0.97 | 1.50 / 0.73 | 6.11 / 1.04 | 2.25 / 1.34 |
| pla85900 | 10 / 60 s | 0.96 / 0.48 | 1.10 / 0.60 | 1.40 / 0.22 | 0.34 / 0.22 |
| E10k.0 | 1 / 10 / 60 s | 0.35 / 0.20 / 0.11 | 0.44 / 0.22 / 0.09 | 1.29 / 0.09 / 0.02 | 0.49 / 0.23 / 0.14 |
| E100k.0 | 10 / 60 s | 0.50 / 0.25 | 0.52 / 0.26 | 1.01 / 0.21 | 0.56 / 0.26 |
| xmc10150 | 1 / 10 / 60 s | 0.79 / 0.24 / 0.13 | 0.75 / 0.26 / 0.13 | 1.63 / 0.10 / 0.05 | 0.67 / 0.37 / 0.27 |

pcb3038, fnl4461 and d18512 stay within 0.02 of ticket 13.

Tuning, five clustered instances of 10,000 cities (C10000.11 to .15), 30 s, mean % above the best tour seen in any run:

| Variant | Excess | Seeds |
|---|---|---|
| Ticket 13 | 0.59 | 5 |
| Final route kicks, up to 60% of the time | 0.21 | 3 |
| The same, up to 30% of the time | 0.32 | 3 |
| Earlier version, 30% of the kicks | 0.24 | 5 |
| Earlier version, 10% / 60% of the kicks | 0.30 / 0.25 | 2 |
| Earlier version, 100 local repair kicks before accepting | 0.25 | 2 |
| Without city prices, without / with route kicks | 0.63 / 0.51 | 2 |
| Higher starting temperature (1 / 3 instead of 0.3), no route kicks | 0.51 / 0.37 | 2 |
| Started from LKH's tour, no route kicks | 0.05 | 2 |

What this says about the questions:

- **Trapped, not drifting:** started from LKH's tour, the search stays there.
- **Missing candidates are not the main cause:** forcing in LKH's edges did not help (1 seed).
- **Ticket 13's changes:** at 60 s they were not worse overall (0.48 against 0.60 for ticket 07, 6 instances, 3 seeds), so the setback was specific to C10k.0. Prices alone made no difference at 30 s without route kicks (0.61 against 0.63), but help together with them. Kicks were not separated without route kicks; with them, aiming made no clear difference.
- **Repair before accepting is not needed.** This was the original idea for the fix and turned out to be wrong.

Caveats:

- **pla85900 gets worse** (0.48 to 0.60 at 60 s; back to back at 10 s 0.97 to 1.14, 3 seeds), although the generated 80,000-city circuit instance did not (0.72 both, 10 s). Route kicks more than halve the local kicks there (about 27,000 to 12,000). Part of that may be the prototype rescanning all cities after every accepted change (not tested).
- **C10k.0 is only partly fixed at 10 s** (0.81, LKH 0.48), and worse there than at 1 s (0.64).
- E10k.0 at 1 s looks worse in the table, but is level back to back (0.42 without, 0.40 with, 8 seeds). The machine was busier than on the day of ticket 13's runs.
- An earlier build was benchmarked first. Its slowdown on uniform and circuit instances led to the time cap, and its rows were replaced.
- Gaps between route kick settings are mostly within noise. LKH still leads on C10k.0 from 10 s.
- Two traps for the real implementation: scanning for long edges when there are none cost up to half of the kicks, and a pure time cap starved local kicks on uniform cities. The prototype stops rescanning for a while when it finds none, and always follows a route kick with a local one.
- Starts that differ from run to run were not tested. Asymmetric and matrix instances were not measured with route kicks.
- C10000.13 to .15 are new (`portcgen 10000 SEED`). The runner `exp.py`, the tour comparison `cmp.py` and all tours are in `bench/work/t15/` (Git-ignored).
