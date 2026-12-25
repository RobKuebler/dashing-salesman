# 22: Exact solve for asymmetric instances and paths

**Spec:** [section 8](../../tsp-solver/spec.md). Reasons: design tickets [08](../../tsp-solver/issues/08-exact-solve.md), [16](../../tsp-solver/issues/16-exact-speed.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** `solve_exact` works for every kind of instance and every endpoint mode.

**Blocked by:** 19, 21

**Status:** resolved

- [x] The same branch and bound handles asymmetric instances on the original costs, without conversion, starting from the assignment's prices.
- [x] Paths use a locked edge that is required from the start at cost 0, and a dummy city with cost 0 to all others. Neither appears in cost, bound or gap, nor in the tolerance for fractional costs.
- [x] The start comes from the heuristic solve for that kind of instance and endpoint mode.
- [x] Symmetric and asymmetric instances are told apart at compile time, so ticket 21's proofs do not get slower beyond measuring noise.
- [x] Tests compare with dynamic programming for symmetric and asymmetric instances in all endpoint modes, and half of the cases start from a deliberately bad tour.
- [x] 1 to 4 cities and all special cases from section 11 work in every mode. The temporary error from ticket 21 is gone.

## Comments

**2026-12-24, built.** One box is open:

- **The start** comes from `solve` for every kind and mode, also for asymmetric paths with more than 14 cities since ticket 19 is merged (`proves_asymmetric_paths_from_the_heuristic_start`).
- **The speed of ticket 21's proofs** is not measured yet. Both kinds are told apart at compile time. On 924 symmetric round trips with 4 to 60 cities, all starting from a bad tour, the tours, costs, bounds and the total number of parts are exactly those of `main` without this ticket.

**Where things are,** all in `dashing-salesman/src/`:

- `one_tree.rs`: `OneTree<SYMMETRIC>`. In asymmetric instances, each arc is an edge of its own in the list. The spanning tree takes arcs whichever way they lead. The city that is left out gets the cheapest arc out and the cheapest arc in that lead to two different cities.
- `branch_and_bound.rs`: `Ends` holds the endpoint mode, the locked edge and the dummy city. `useful_edges` adds their edges to the list at cost 0, the locked one as required. `first_prices` gives the dummy city prices with which the first 1-tree proves the same as the root.
- `exact_solve.rs`: `search_exactly` turns a path into its round trip and back with `path.rs`.

**Decisions**

- **The root's bound for paths** needs neither a locked edge nor a dummy city, as in section 9. Both only come in with the short list.
- **Whole-number costs:** a fractional cost that no path can pay does not count, such as one from the end back to the start. `lower_bound()` follows the same rule now, so it rounds up in these cases.
- **Only one trip:** if the round trip has at most 3 cities, counting the dummy city, and there is only one, it is returned as proven at once.

It does not differ from the spec.

**Checked:** the same optimum as dynamic programming for all kinds of instances in all endpoint modes, up to 7 cities and with 13, from a very bad start and from an optimal one, and stopped after 0, 1 and 4 parts. Also with extreme costs. Paths with 16 and 25 cities cost as much as the same problem written as an asymmetric round trip by hand. Asymmetric round trips with 20 to 40 cities are symmetric ones plus an amount for leaving and entering each city, so their optimum is known. Excluding and requiring arcs is compared with every possible tour. All 24 bugs planted by hand were caught, 3 of them only after adding tests or a debug check for them.

**To measure on an idle machine:** ticket 21's proofs before and after this ticket, on one core, at most 10 s each. Run it in the main checkout after the merge. The commands are not tried yet. The instances come from `setup.sh`.

```bash
MERGE=$(git log --merges --grep='ticket 22' --format=%h -1 main) && git worktree add --detach ../t22-before $MERGE^1 && git worktree add --detach ../t22-after $MERGE
```

```bash
for side in before after; do (cd ../t22-$side && systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist); done
```

```bash
for run in 1 2 3; do for side in before after; do echo "$run $side"; systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --with numpy --with ../t22-$side/dist/dashing_salesman-*.whl python .scratch/tsp-solver/bench/exact_time_and_memory.py .scratch/tsp-solver/bench/work/exact/{kroA100,kroB100,rd100,E100.3,C100.3}.tsp .scratch/tsp-solver/bench/work/exact/M100.3.mat; done; done
```

The start depends on the clock, so single times vary. Compare the medians.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `exact-before-and-after`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet. It compares with the version under test instead of this ticket's merge.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). The six proofs of about 100 cities take the same time before (`a84b867`) and after, three runs each, within 0.02 s.
