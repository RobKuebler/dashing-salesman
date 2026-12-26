# 05: Measure what cuts would bring

**Spec:** [spec.md](../spec.md). Reasons: [research on Concorde](../research.md#concorde).

**Question:** How much of the gap at the root would cuts close on the instances that are hard for us?

**What to build:** A throwaway script outside the library, about 200 lines of Python with `highspy`. It reads the edges left after our root, solves the linear program with subtour constraints, then adds blossoms, then simple combs, and reports the bound after each step.

**Blocked by:** none. Comes after tickets 01 to 03.

**Status:** resolved

- [x] `highspy` goes into the benchmark environment only. It is not a dependency of the library.
- [x] **Self-check:** with subtour constraints alone, the bound equals our root bound up to rounding.
- [x] Measured on pr76, pr136, kroB150, kroA200 and two generated instances with 200 cities.
- [x] **Result:**
  - kroA200's gap falls from 1.04% to 0.3% or less with blossoms alone: suggest cuts inside our 1-tree, without an LP solver.
  - Only combs get it there: suggest a small solver with cuts on microlp or HiGHS, and ask the user about the dependency.
  - It stays above 0.3%: cuts are dropped.

## Comments

**2026-12-26, opened.** The user accepts an LP solver in principle, but decides only with these numbers. Not covered: how fast a real solver with cuts would be, and asymmetric instances.

**2026-12-26, measured.** Script and tests: [cuts/](../cuts/). kroA200's gap is 0.335% with all blossoms and 0.216% with simple combs on top. So **only combs get it to 0.3% or less**: the rule suggests a small solver with cuts on microlp or HiGHS, and the user has to decide about that dependency. Nothing is built into the solver.

Gap at the root in percent above the lower bound:

| Instance | Optimum | Root bound | Root | Subtours | + blossoms | + combs |
|---|---|---|---|---|---|---|
| pr76 | 108159 | 105118.63 | 2.892 | 2.891 | 1.427 | 0.913 |
| pr136 | 96772 | 95934.07 | 0.873 | 0.873 | 0.549 | 0.458 |
| kroB150 | 26130 | 25732.25 | 1.546 | 1.545 | 0.436 | 0.212 |
| kroA200 | 29368 | 29064.88 | 1.043 | 1.042 | 0.335 | 0.216 |
| E200.3 | 10288632 | 10237677.14 | 0.498 | 0.497 | 0.192 | 0.089 |
| C200.3 | 10191064 | 10140984.51 | 0.494 | 0.494 | 0.099 | 0.053 |

How it was measured:

- **Separation:** subtours and blossoms are exact (Gomory-Hu trees; blossoms after Letchford, Reinelt and Theis 2008), so "+ blossoms" is what all blossom inequalities give, also those that are not simple. Combs are searched heuristically and only with simple teeth, so better separation could only lower the last column.
- **Edges:** after the subtour step the script keeps the edges whose reduced cost is within the gap (849 to 1773 of them), a superset of those a tour as good as the optimum can use. It does this from the LP over all pairs, instead of reading the list out of the library.
- **Combs vary:** the heuristic depends on which optimal LP solution it gets. An earlier run with all pairs as columns gave 0.342 on pr136 and 0.327 on kroB150. Its subtour and blossom figures were the same as here on all six.
- **Root bound:** printed by a temporary `eprintln!` after the root's ascent in `branch_and_bound.rs`, not committed. The subtour bound is at most 0.0013% above it on all six (the script allows 0.01%).
- **Checks that passed:** no cut is violated by an optimal tour, no bound is above the optimum, and one test per separation on a hand-made fractional solution (`python test_cuts.py`).
- **Run:** `.venv/bin/python cuts.py kroA200.tsp 29064.88` in `cuts/`, with a virtual environment holding `highspy` 1.16.1, `networkx` 3.7 and the Python package (`uv venv .venv`, `uv pip install -p .venv highspy==1.16.1 networkx==3.7`, `uv pip install -p .venv <repo root>`); the benchmark setup is unchanged. It reads the instances from the main checkout and saves its cuts in `.venv/`, so a run that is cut off goes on where it was.

Not covered: how fast a real solver with cuts would be (this script takes minutes on kroA200, which says nothing about that), cuts without an LP solver beyond the blossom figure, and asymmetric instances.

**2026-12-26, the user decided: no LP solver for now.** The library stays light, so no solver with cuts is built. The figures above stay here in case this comes up again.
