# 05: Swap and 2-opt

**Spec:** [section 10](../../tsp-solver/spec.md). Reasons: design ticket [12](../../tsp-solver/issues/12-named-heuristics.md).

**What to build:** A user passes an order to `swap` or `two_opt` and gets back an improved one that no further swap or reversal can improve.

**Blocked by:** 03

**Status:** resolved

- [x] Both work on symmetric and asymmetric instances in all endpoint modes, without a size or step limit.
- [x] `move="best"` takes the best move per step, `"first"` the first improving one. Every possible move is checked, including those the user's notebooks skip.
- [x] A move counts only if it gains more than the tolerance in section 4, so both methods always end.
- [x] Fixed cities never move, and `two_opt` can also reverse everything up to a free end.
- [x] On asymmetric round trips, `two_opt` checks reversing a stretch and reversing the rest.
- [x] An `order` that does not fit the instance or its endpoint mode raises an error that names the problem.
- [x] On symmetric round trips with whole-number costs, results match corrected copies of the user's notebook functions. Everything else is checked by brute force on tiny instances: no improving move is left at the end.
- [x] 1 to 4 cities, all special cases and Ctrl-C are tested.

## Comments

**2026-12-24, decisions the spec leaves open**

- **Rust:** `swap` and `two_opt` take the order as `&[usize]` and a `Move`, which is `Best` or `First`.
- **`"first"`** continues its scan after each move, and ends after a whole scan without an improving one.
- **`order` in Python** must have a whole-number type. Floats are a `TypeError`, even if their values are whole.
- **Largest cost in the tolerance:** for coordinates, the diagonal of the box around all cities stands in for it, as in ticket 03's overflow check.
- **Notebook reference:** the test code follows the notebooks' loops but checks every pair of positions and recalculates the whole cost.
- **Running totals** for asymmetric `two_opt` gather rounding errors that grow with the total cost. This could matter against the tolerance only for very many cities and very uneven costs (marked `shortcut:` in the code).

**2026-12-24, times.** Uniform cities, starting from the `nearest_city` tour, release build on the laptop, one core, nothing else running, one run each:

| Method | 500 cities, best / first | 1,000 cities, best / first |
|---|---|---|
| `two_opt` | 0.12 / 0.01 s | 0.90 / 0.05 s |
| `swap` | 0.09 / 0.01 s | 0.87 / 0.05 s |
