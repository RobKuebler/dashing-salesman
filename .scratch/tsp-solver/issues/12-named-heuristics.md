# Which named heuristics users can choose

Type: grilling
Status: resolved
Blocked by: 02
Map: ../map.md

## Question

The user wants these heuristics in the library, as described in their own articles:

- Constructive: nearest city, greedy (cheapest) insertion, k-regret insertion (default k = 2). Each has a variant that tries every starting city and keeps the best. ([simple heuristics](https://robert-kuebler.de/writing/simple-heuristics-for-the-traveling-salesman-problem-in-python/), [regret](https://robert-kuebler.de/writing/regret-heuristics/))
- Improvement: swap (exchange two cities) and 2-opt, each taking the best move per step until none helps. ([improvement heuristics](https://robert-kuebler.de/writing/improvement-heuristics-for-the-traveling-salesman-problem-in-python/))
- Not wanted: convex hull. The articles also mention random tours (as a comparison), 3-opt and Lin-Kernighan.

To decide:

- Can users select each one by name, or are they only internal building blocks of the default solve?
- Which can produce the starting tour of the default solve? (Quality and speed are measured in ticket 07.)
- As written, the insertion methods take O(n^3) time or slightly more, and trying every start adds a factor n. Do we need versions that scale to 100,000 cities, and may those give slightly different tours?
- Best move per step as in the articles, or a faster rule such as first improvement with neighbour lists?
- Do they run directly on asymmetric instances? Insertion does; 2-opt does if the cost of the reversed stretch is recomputed.

The user's own slow Python implementations, usable as a reference for tests on small instances: [RobKuebler/algorithms](https://github.com/RobKuebler/algorithms/tree/main) (the simple, improvement and regret notebooks). The repository has no licence file, but the user is its author.

Use them as a reference for symmetric instances only. On asymmetric ones, `swap_step` counts the edge between two neighbouring cities twice, so its length is off by d(j,i) - d(i,j), and `two_opt_step` needs its two commented-out lines.

From ticket 02: k-regret cannot in practice scale to 100,000 cities, swap adds nothing after 2-opt + Or-opt, and greedy edge matching is the best start for the default solve. So the open choice is whether the user's heuristics ship as selectable methods next to it.

From ticket 07: the default solve starts from greedy edge matching. No starting tour gave a consistently better final tour. Build times at 10,000 cities: nearest city about 4 ms, 2-regret insertion 2.5 to 2.9 s, cheapest insertion 28 s or more. The insertion versions there cache positions and take about O(n^2).

Checked in this ticket on 2026-12-23 (own throwaway tests):

- **The notebooks' 2-opt and swap skip some moves.** `two_opt_step` never removes the edge that closes the tour, and `swap_step` never moves the starting city. On 200 random instances (20 cities, whole-number costs, random starting tour), a full neighbourhood still found an improving 2-opt move after 167 runs, and an improving swap after 131.
- **2-regret depends on how ties are broken.** On a symmetric instance the third city always ties: both positions cost the same, so every regret is 0 and the notebook takes whichever city comes first. Renumbering the cities changed the tour's cost on 86 of the 200 instances.
- **Build time and quality,** prototype code, one generated uniform instance per size, one random start, cost compared with 2 s of the search from ticket 07 (without city prices or route kicks):

| Method | 1,000 cities | 5,000 cities |
|---|---|---|
| Nearest city | +23%, under 1 ms | +23%, about 2 ms |
| Greedy edge matching | +14%, under 1 ms | +17%, about 2 ms |
| Cheapest insertion | +21%, 0.12 s | +20%, 6.3 s |
| 2-regret insertion | +7%, 0.02 s | +9%, 0.6 s |

Second set of tests, same day (throwaway Rust code; single runs, several at once, so times are rough):

- **Cheapest insertion:** if each tour edge caches its cheapest outside city, 10,000 cities take 5 s (uniform) or 13 s (clustered). Caching per city took 36 s and 62 s. The tour cost matched the plain method on 199 of 199 small instances. 2-regret took 4 to 5 s.
- **Trying every start,** compared with an average start: 4.5 to 7.4% cheaper for nearest city, 1.0 to 2.2% for cheapest insertion, 2.0 to 3.0% for 2-regret. At 500 cities all starts took 0.5 s, 11 to 20 s (per-city caching) and 5 s.
- **Improvement from a nearest-city tour,** uniform, best move per step: 2-opt 0.2 s, 1.6 s and 15 s at 500, 1,000 and 2,000 cities; swap 0.2 s, 1 s and 10 s. First improvement for 2-opt took 0.04 s, 0.15 s and 0.85 s, with tours 1.7 to 2.6% more expensive.
- **2-regret tie rule:** cheapest city first is no better than lowest number first (0.03 to 0.18% more expensive on average over 300 instances of 200 cities).

- **100,000 uniform cities,** prototype: nearest city and greedy edge matching each take about 0.25 s including the candidate set, and cost 22% and 13% more than 10 s of the ticket 07 search.

## Answer

Decided with the user on 2026-12-23.

**What ships:** six public named heuristics that run on their own, next to the default solve. They are for teaching, comparing and following the user's articles; the docs point to the default solve for good tours. Their names in the API belong to ticket 10.

| Constructive (instance in, tour out) | Improvement (tour in, cheaper tour out) |
|---|---|
| Nearest city | Swap |
| Cheapest insertion | 2-opt |
| k-regret insertion, any whole k from 2, default 2 | |
| Greedy edge matching | |

"Cheapest insertion" is what the articles call greedy insertion; the docs say so.

**Default solve:** always starts from greedy edge matching, with no option.

**Rules:**

- Each method follows its exact rule at every size. No approximate versions and no size limit; the docs give rough times and point to the default solve above them.
- Cheapest insertion caches the cheapest outside city per tour edge, which is far faster than caching per city.
- k-regret: equal regrets go to the city that is cheapest to insert, then to the lowest city number. While there are fewer than k positions, it takes the cheapest insertion, as in the article.
- Initial city: users can pass one for nearest city and both insertion methods, for round trips and when both ends are free; the default is the first city. If the start is fixed, building begins there, and passing an initial city is an error. Greedy edge matching has none. Trying every initial city is an explicit choice.
- 2-opt and swap check every possible move, unlike the notebooks, and run until none helps, with no step limit. The user chooses best move per step (default) or first improving move.

**Instances:** symmetric and asymmetric, worked on directly without conversion, in all four endpoint modes:

- Nearest city begins at a fixed start and visits a fixed end last.
- Insertion never inserts before a fixed start or after a fixed end. At a free end a city can also be added outside, for the cost of the one new edge.
- Greedy edge matching stops when one path is left. A fixed start or end gets one edge, and the two are never joined to each other too early. It must not run on a dummy city: its free edges would be taken first and fix the ends at random.
- 2-opt and swap never move a fixed city. At a free end, 2-opt can also reverse everything up to that end.
- A tour or path passed to 2-opt or swap that does not fit the endpoint mode raises an error naming the mismatch.

**Follows from these decisions, not discussed separately:**

- On an asymmetric round trip, reversing a stretch and reversing the rest give different tours, so 2-opt checks both. Running totals of the cost in both directions keep each check cheap.
- On asymmetric instances, greedy edge matching gives each city at most one edge in and one out.
- Tests compare against corrected copies of the notebook functions, on symmetric round trips with whole-number costs. Other modes and asymmetric instances need brute-force checks on tiny instances.

**Not tested:** endpoint modes and asymmetric instances, for any of these methods. How the default solve handles endpoint modes is ticket 17.
