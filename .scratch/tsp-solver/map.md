# TSP solver

Label: wayfinder:map

## Destination

A build-ready spec (`.scratch/tsp-solver/spec.md`) for a public, MIT/Apache-2.0 TSP solver in Rust with Python bindings. It has a heuristic solve that aims for the best tour per time budget, and an exact solve using branch and bound. Risky performance questions are answered by throwaway prototypes before the spec commits to them.

## Notes

- Tracker: local Markdown. Tickets are `issues/NN-slug.md`; `Blocked by:` lists ticket numbers. Claim by setting `Status: claimed`, resolve with an `## Answer` section and `Status: resolved`.
- Vocabulary: `GLOSSARY.md`. Skills for discussion tickets: grilling, domain-modeling.
- Performance claims need a source or a measurement. Dev machine: i5-10300H laptop, 4 cores / 8 threads, 8 MB L3.

Settled with the user while charting (2026-12-22):

- **Own package, not an extension of fast-tsp.** What sets it apart: large coordinate instances, asymmetric costs, endpoint modes, lower bounds and proofs. See the comments in ticket 01.
- **Size:** tuned for 5,000 to 100,000 cities given as coordinates, usable to about 1 million. Below 5,000, matching fast-tsp is enough. Correct for tiny inputs. Matrix input is tuned up to 10,000 cities (ticket 05).
- **Input:** 2D coordinates or a full distance matrix. A full `f64` matrix takes 800 MB at 10,000 cities and 80 GB at 100,000, so the upper size range applies to coordinates only.
- **Tour structure:** array only in version one. The search touches a tour only through `next`, `prev`, positions, one call that applies a whole move, and undo, resolved at compile time, so the structure can be swapped later (ticket 09).
- **Symmetric is never slowed by asymmetric support.** Symmetric instances get their own compiled path. Asymmetric solves, heuristic and exact, work on the original matrix without conversion (tickets 03, 14).
- **Endpoint modes:** round trip, fixed start and end, fixed start with free end, both ends free. Symmetric: a locked edge and a dummy city. Asymmetric search without reversals: a round trip on a changed matrix, without locks (ticket 17).
- **Exact solve:** branch and bound, no linear programming. The heuristic supplies the incumbent. When the time budget runs out it returns the incumbent, lower bound and gap, marked as not proven optimal. No promised maximum size. Coordinates never become a matrix; if too many edges remain after the root, it stops there with a lower bound, even without a time budget (ticket 16).
- **Named heuristics:** nearest city, cheapest insertion (the articles' greedy insertion), k-regret insertion, greedy edge matching, swap and 2-opt are in the library; convex hull is not (ticket 12).
- **Cores:** a `threads` setting, only on `solve`; its default is all physical cores (ticket 19). Only coordinates with at least 10,000 cities, round trips and paths, use more than one (ticket 24). Comparisons with rivals use one core.
- **Code:** our own algorithm code. Do not copy from sources whose licence is incompatible with MIT/Apache-2.0.

## Decisions so far

- [Fastest known local search techniques](issues/02-local-search.md): prototype one chained Lin-Kernighan-style search with local kicks, started from greedy edge matching; the array-versus-list question is more open than assumed.
- [Which rivals to compare against, and how to do it fairly](issues/01-rivals.md): LKH-2, linkern, fast-tsp and OR-Tools; wall time measured from outside on one core; public instances downloaded, never committed.
- [Lower bounds without linear programming](issues/03-lower-bounds.md): Held-Karp 1-trees for both kinds of instance, without conversion for asymmetric; branching rules need comparing.
- [Packaging Rust for Python](issues/04-packaging.md): PyO3 + maturin, a pure-Rust core with a thin binding crate, two abi3 wheels per platform, portable builds only.
- [How distances are represented](issues/05-distances.md): `f64` throughout; Euclidean plus two rounded metrics; matrices tuned to 10,000 cities; proofs exact for whole-number costs, within one billionth otherwise.
- [Measure the rivals on this machine](issues/06-measure-rivals.md): LKH with large-instance settings is the bar from 10 s up to about 18,500 cities; linkern leads at short budgets on large instances; both are weakest on clustered cities.
- [Prototype the core search](issues/07-core-search.md): moves of up to 4 edges evaluated before writing, on an array, with random-walk kicks and greedy edge matching as the start; about level with linkern, not yet with LKH, and weak on asymmetric instances.
- [Close the gap to LKH](issues/13-close-gap-to-lkh.md): add city prices from spanning trees, leave out tour merging and deeper moves; closer to LKH on most instances, but 10,000 clustered cities remain unsolved.
- [Find out why the search gets stuck on clustered cities](issues/15-clustered-trap.md): it is trapped in a wrong route between clusters; add route kicks that reconnect nearby long edges. C10k.0 falls from 1.29% to 0.28% at 60 s, pla85900 gets slightly worse.
- [Prototype exact solve and see what sizes it proves](issues/08-exact-solve.md): one branch and bound with 1-trees on the original matrix for both kinds of instance, with a safety margin against rounding; correct on very small instances, speed and provable sizes are ticket 16.
- [Compare array and two-level list, and measure conversion](issues/09-tour-structure.md): array only; the list pays off clearly only well above 100,000 cities. A better array implementation more than doubles the kicks on pla85900. Lock checks cost symmetric solves nothing; conversion costs more than 30 times the time.
- [Set the speed targets](issues/11-speed-targets.md): release gate is no worse than the prototype and level with linkern and fast-tsp, with pla85900 exempt; matching LKH at 10 and 60 s is a goal, not a condition.
- [Which named heuristics users can choose](issues/12-named-heuristics.md): six public methods separate from the default solve, exact rules at every size, for symmetric and asymmetric instances in all endpoint modes; the default solve always starts from greedy edge matching.
- [Design the Python API](issues/10-python-api.md): an `Instance` object with `solve`, `solve_exact`, `lower_bound` and the six named heuristics as methods; matrices always copied; `solve` needs a time budget; up to 14 cities are solved by dynamic programming (ticket 16).
- [Find a better heuristic search for asymmetric instances](issues/14-asymmetric-search.md): no conversion; city prices from an assignment and 1-trees, then a search without reversals (3 and 5 edges) or, for nearly symmetric costs, the symmetric search with exact reversal costs. A rule picks one and is the weakest part (changed by ticket 25). Excess on rtilt1000.20 falls from 28% to 0.03% at 10 s.
- [Make exact solve fast](issues/16-exact-speed.md): 1-trees on a short list of edges with trial branching; within 10 s usually proves symmetric instances to about 150 cities and asymmetric ones to about 60 (80 since ticket 20); up to 14 cities `solve` uses dynamic programming.
- [Test the default solve with fixed and free ends](issues/17-endpoint-modes.md): locked edge plus dummy city, which is a candidate for every city and is skipped by kicks; without reversals the matrix is changed instead. Correct in all modes from 12 cities on and about as good as round trips, except that clustered instances with a fixed start can get trapped 1.5% off.
- [Measure lower bounds for large instances](issues/18-large-lower-bound.md): 100 rounds of ascent with extra steps for whole clusters, then a check of all pairs with the k-d tree; 5 to 6 s at 100,000 cities, 70 s at 1 million, gap mostly 0.5 to 0.85%, but useless for cities along a line; no time budget.
- [Measure the untested asymmetric cases](issues/20-asymmetric-gaps.md): ticket 14's rule misses the optimum in 28% of the runs at 15 to 60 cities, trying both searches in 3% (adopted in ticket 25); 10,000 cities need 0.8 GB and 2 to 8 s of setup; exact solve usually proves asymmetric instances to about 80 cities. No real road matrix without a download.
- [Choose the package name](issues/23-package-name.md): `dashing-salesman` on PyPI and crates.io, imported as `dashing_salesman`.
- [Decide how the asymmetric search is picked](issues/25-asymmetric-pick.md): where the bounds differ by more than 7%, try both searches for a tenth of the time each and continue with the better one, in every endpoint mode. The 7% were replaced in [version-one ticket 27](../version-one/issues/27-choice-with-service-times.md).
- [Decide how to use several cores](issues/19-several-cores.md): `solve` searches pieces of the tour in parallel, with part of the time on the whole tour; `threads` defaults to all physical cores and only `solve` takes it.
- [Try the lower bound's price steps in the heuristic solve](issues/21-clustered-prices.md): not adopted, `solve` keeps ticket 13's steps because the better prices do not reliably give better tours; candidates for 50,000 cities on a line are ready after 1.5 s instead of 21.6 s.
- [Measure trying both asymmetric searches with fixed and free ends](issues/26-mix-endpoint-modes.md): works as well as on round trips (optimum missed in 3% of small paths, 27% with the old rule), with one matrix rewritten in place, 0.8 GB at 10,000 cities.
- [Decide whether the asymmetric release gate changes](issues/27-asymmetric-gate.md): two more instances that try both searches, as round trips and in the three path modes, only required to be no worse than the prototype.
- [Decide on tests and quick benchmarks](issues/22-tests-benchmarks.md): the prototypes' checks become the package's tests and run on GitHub on every push; Python tests on all four platforms before a release; a side-by-side speed benchmark that only warns; several cores must beat one.
- [Assemble the spec](issues/24-assemble-spec.md): [spec.md](spec.md) is written; several cores only for coordinates from 10,000 cities on.

## Not yet specified

Nothing. The way to the spec is clear.

## Out of scope

- **Reminder from the user: try more cores everywhere** after version one: matrices, asymmetric instances, fewer than 10,000 cities, and the other methods ([spec.md](spec.md), section 16)
- Manhattan and maximum metrics for coordinates: postponed by the user (ticket 24)
- A real road matrix was never measured: it needs the user's permission for a download (ticket 20)
- Around 1 million cities: no target; what is known about memory and route kicks is in the spec, section 15
- Fixing large circuit layouts before the spec: pla85900 stays far behind linkern (0.49% against 0.22% at 60 s), cause unknown. It is exempt from the release gate and remains a goal (ticket 11)
- Extending fast-tsp: its core is built around a full matrix, so coordinate input would be a deep change
- Linear programming (cutting planes): ruled out for now by the user
- Time windows, multiple vehicles and other routing constraints
- Convex hull heuristic: the user considers it unnecessary
- Splay trees in version one; the tour interface keeps them possible later
- Great-circle distance in version one: users project latitude and longitude first or pass a matrix (ticket 05)
