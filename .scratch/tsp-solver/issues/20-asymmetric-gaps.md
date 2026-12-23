# Measure the untested asymmetric cases

Type: prototype
Status: resolved
Blocked by: none
Map: ../map.md

## Question

What do tickets 14, 16 and 17 leave unmeasured for asymmetric instances, and does any result change a decision?

- Exact solve with ticket 14's search as the start: then settle the docs wording and the gate (ticket 16).
- A real road matrix, not measured in any ticket.
- Time and memory of the heuristic solve at 10,000 cities.
- Does ticket 14's rule miss the optimum at 15 to 60 cities, as it does at 12 to 14?

## Answer

Decided on 2026-12-23 **without the user**, who was away and asked for the prototype work to go ahead. Everything under "Decided" can be overturned. The one real choice, how the search is picked, went to [ticket 25](25-asymmetric-pick.md), which the user has since decided.

**Two results change earlier decisions: ticket 14's rule fails on small instances, and exact solve proves more asymmetric instances than ticket 16 found.** 10,000 cities fit in memory, but need 2 to 8 s of setup. A real road matrix is still missing.

| Question | Result |
|---|---|
| Exact solve with ticket 14's search as the start | Within 10 s, 37 of 58 asymmetric instances proven instead of 28, 39 with prices carried over |
| Real road matrix | Not measured: it needs a download, which needs the user's permission. Made-up streets instead |
| 10,000 cities | 0.8 GB. Setup 1.8 to 8.2 s after a repair, before that up to 45 s |
| Does the rule miss the optimum at 15 to 60 cities? | Yes, in 28% of the runs, by up to 187%. Trying both searches briefly: 3%, by up to 1.3% |

**Decided**

1. **Assignment prices:** use the repaired method below. It gives the same bound and also helps `lower_bound()` (ticket 18). Never cut it short: with a limit of 1 to 2 s, tours at 10,000 cities were 5 to 66% worse.
2. **10,000 cities:** one copy of the matrix, rewritten in place, as ticket 14 assumed. A budget shorter than the setup is overrun, as ticket 10 already allows. The docs should say that 10,000 cities as a matrix need up to about 10 s before the search starts.
3. **Exact solve carries prices over** from the last part handled instead of the parent's.
4. **Docs wording** (ticket 16, point 10): "usually proven within 10 s: symmetric up to about 150 cities, asymmetric up to about 80, often up to 100. No promise." The named exceptions stay: pr76 and p43.
5. **Gate for asymmetric exact solve** (ticket 16): at least 10 of the 13 instances up to 60 cities (now 11), 20 of the 26 with 61 to 107 (now 22, was 15 required), and 4 of the 6 with 253 to 443 (now 5, new). The symmetric gate is unchanged.
6. **Report the rescored cost of the final tour,** not the running total: with missing connections at 1e9 the total drifts by about 0.00001.

**Decided by the user** in ticket 25, from these numbers: the rule stays up to a 7% difference between the bounds; above that both searches are tried (`mix` below).

**What is needed for a real road matrix** (either would do)

- Permission to download the [Amazon last-mile data](https://registry.opendata.aws/amazon-last-mile-challenges): 9,184 delivery routes with travel times between all stops. The licence is CC BY-NC 4.0, so for our own measurements only, never committed. Routes are small; the total size was not checked.
- Or an OpenStreetMap extract of one city, with travel times computed by ourselves. That also gives 1,000 to 10,000 stops.

## Findings (2026-12-23)

Code: `--mode both`, `--mode mix` and `.bin` input in `main.rs`, the assignment repair in `asym.rs`, block-wise sums in `search.rs`, the generator `roadgen.rs`, all in [prototype-core-search](../prototype-core-search/); `AUTO`, `MODE` and `SHORT` in `run16.py` of the exact prototype. Scripts, instances and raw runs: `bench/work/t20/` (Git-ignored). One pinned core, one run at a time under the shared lock.

### The rule at 15 to 60 cities

750 instances: 15 kinds (nine DIMACS families, made-up streets with 10, 30 and 60% one-way, and ticket 17's three random kinds), 5 sizes, 10 seeds. 0.1 s, 2 runs each. All 750 optima are proven by the exact solve.

| Optimum missed | 15 | 20 | 30 | 40 | 60 cities | Mean excess | Worst |
|---|---|---|---|---|---|---|---|
| Ticket 14's rule | 16% | 27% | 29% | 34% | 33% | 3.92% | 187% |
| Never reversals | 2% | 2% | 2% | 6% | 12% | 0.04% | 3.3% |
| Always reversals | 16% | 26% | 42% | 53% | 66% | 5.28% | 187% |
| Both for a tenth each | 1% | 0% | 0.3% | 2% | 9% | 0.01% | 1.6% |
| Both, but only if the bounds differ by more than 7% (`mix`) | 1% | 1% | 0.3% | 3% | 10% | 0.01% | 1.3% |

- **The rule picks reversals far too often.** With few cities the assignment falls apart into small circles whatever the costs are, so its bound is low even for random costs. On those the search with reversals is useless: 89 of 100 runs miss, and the mean excess is 42%.
- **More time does not help:** at 1 s on 150 of them the rule still misses in 22% of the runs (mean 2.4%), `mix` in one.
- **Below 7% the rule is right:** there the search with reversals was never the better one. Above 7% it was better on 32 instances and worse on 219.

**Larger instances**, 48 to 1,000 cities: DIMACS families, the real ones from ticket 14, made-up streets. Mean of 2 seeds, excess in %:

| | Rule | Never reversals | Both | `mix` |
|---|---|---|---|---|
| 52 instances, 1 s: mean | 0.30 | 0.30 | 0.13 | 0.15 |
| Worst | 3.97 (atex8) | 2.57 (amat) | 2.03 (amat) | 2.71 (amat) |
| 18 instances, 10 s: mean | 0.23 | - | 0.11 | 0.11 |

- On code253, where ticket 14 found the wrong pick, `mix` reaches 0.00.
- On ticket 14's six test instances `mix` still meets the gate at 1 s (ftv170: 0.33 on average against 0.35 allowed) and at 10 s (at most 0.02), with 2 seeds instead of 5.

### Made-up streets instead of a road matrix

`roadgen.rs`: a shaken grid with missing streets, faster main roads and one-way streets; travel times along shortest paths. **This is not real data**, and it was written for this ticket, so it only shows what one plausible model does.

- The bounds differ by 9 to 14%, so the rule always picks reversals, as ticket 14 expected for roads.
- That is right with few one-way streets (1,000 cities, none one-way, 1 s: 0.06 against 1.03 without reversals) and wrong with many (60% one-way: 0.50 against 0.03). Both searches stay within about 1%.
- Exact solve finds them hard: at 80 and 100 cities 4 of 12 were proven within 10 s, against 42 of 48 for the other kinds.

### 10,000 cities

Ten generated instances, seed 40, one run each. Setup is everything before the first move; loading the matrix is not counted.

| | Assignment before | after | Setup after | Excess at 10 s | at 60 s |
|---|---|---|---|---|---|
| shop | 41.9 s | 6.3 s | 8.2 s | 0.05* | 0.03* |
| disk | 7.2 s | 3.8 s | 5.7 s | 1.33* | 0.39* |
| stilt | 3.0 s | 1.5 s | 5.7 s | 0.91 | 0.00 |
| super | - | 1.6 s | 3.6 s | 2.49* | 2.42* |
| streets, 10 and 30% one-way | 1.0 s | 0.7 s | 4.8 s | 0.47 and 1.17 | 0.00 and 0.14 |
| coin | - | 0.7 s | 5.0 s | 0.72 | 0.21 |
| crane | - | 0.8 s | 2.7 s | 0.09 | 0.00 |
| amat | - | 0.8 s | 2.6 s | 23.2* | 10.1* |
| rtilt | not needed | not needed | 1.8 s | 0.10 | 0.00 |

\* Above the assignment bound, which even an optimal tour exceeds. The others are above the best tour of the four runs (rule and both, 10 and 60 s), so their true excess is larger.

- **Memory:** at most 796 MiB, of which the matrix is 763. The copies ticket 14 worried about are gone. A caller's own matrix comes on top.
- **Setup:** besides the assignment, about 1.4 s for the ascent, and 1 to 2.5 s for candidates of the search with reversals.
- **amat stays far off,** as in ticket 14: its greedy start is much too expensive.
- **Before the repairs**, disk was 8.8% above the bound at 10 s instead of 1.3%, because nearly all the time went into setup.

**The repair, three parts**

1. The assignment works on a few arcs per city. Where many cities want the same few partners, those arcs held no full matching, and a very dear forbidden arc filled the gap. That sent prices far off, and 31 rounds were needed. Now a full matching is built first and its arcs are added.
2. Jonker and Volgenant's row reduction runs before the searches.
3. The scans for the cheapest arcs skip most of the matrix, and rewriting it goes tile by tile.

With reversals, the running sums are now kept in blocks of 128, as ticket 14 suggested. That gives about 1.1 to 1.2 times the kicks per second.

### Exact solve

Ticket 16's instances, same binary and limit (10 s, start included), one run each, all on this day. The old start reproduces ticket 16's numbers exactly.

| Asymmetric, proven within 10 s | Old start | Rule | `mix` | `mix`, prices carried over | The same, 60 s |
|---|---|---|---|---|---|
| up to 60 cities (13) | 11 | 11 | 11 | 11 | 11 |
| 61 to 107 (26) | 17 | 21 | 21 | 22 | 24 |
| 108 to 160 (8) | 0 | 0 | 0 | 1 | 5 |
| 161 to 200 (5) | 0 | 0 | 0 | 0 | 1 |
| 253 to 443 (6) | 0 | 5 | 5 | 5 | 5 |

- **The start was optimal** on 26 of 58 instances before, on 48 with `mix`.
- **The large ones** that are now proven (four rbg, td316.10) are done at the root, in under 1 s.
- **Fresh instances:** 298 of 300 with 40 and 60 cities, 28 of 30 with 80, 18 of 30 with 100. The first with prices carried over, the last two without.
- **Prices carried over:** also 52 instead of 49 of ticket 16's 59 symmetric coordinate instances. On the 49 that both prove it takes a third longer in total (21 s against 16 s).
- **A quarter of the starting time** proves as many (37 of 58) and saves 0.08 s on small instances, so the start can be shorter below about 100 cities.
- **Symmetric matrices** gain from ticket 14's search as well: the old start converted them and was 0.6 to 7.5% off on average, depending on size, the new one at most 0.2%. All were proven either way, except si175.
- No wrong proof and no bound above a known optimum.

### Checks

- `asymtest` (all modes, every move rescored, dynamic programming up to 11 cities) and `pathtest` pass. New in `asymtest`: `both`, `mix`, and the matrix surviving its rewriting.
- **The symmetric search is not slower:** same tours, -1.0%, +0.2% and +0.5% on three cases.

### Not measured, and caveats

- **A real road matrix,** see above.
- **`mix` for paths** with fixed or free ends was not covered here. [Ticket 26](26-mix-endpoint-modes.md) has measured it since: it works as well as on round trips, and 10,000 cities with fixed ends stay at 0.8 GB.
- One run per instance at 10,000 cities and in exact solve; 2 seeds elsewhere. LKH was not run.
- The share of a tenth and the limit of 7% were not tuned.
- code198 (198 cities, missing connections at 1e9) ends 14% off at 0.4 s even without reversals, not explained. One exact run had no start there, because a check in the prototype was too strict; fixed since.
- **Repeated measurement:** one early series at 10,000 cities overlapped with a leftover process of mine. It was deleted and run again; nothing from it is used here.
