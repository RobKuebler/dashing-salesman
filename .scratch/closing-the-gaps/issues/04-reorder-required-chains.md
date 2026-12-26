# 04: Drop parts whose required edges can be reordered more cheaply

**Spec:** [spec.md](../spec.md). Reasons: [research on Concorde](../research.md#concorde).

**Question:** How much faster does the exact solve get with this check, and does it prove more?

**What to build:** In a branch, 100 to 150 lines. In every part of the search, look at each chain of required edges. If the same cities can be visited more cheaply between the same two ends (3-opt), no optimal tour contains the chain, and the part is dropped.

**Blocked by:** none. Comes after tickets 01 to 03.

**Status:** wontfix

- [x] **Never a wrong proof:**
  - The other order may use any edge of the instance, not only the short list.
  - It must be cheaper by more than the rounding error, for fractional costs too.
  - Locked edges stay in the chain.
  - Asymmetric instances only use orders that keep every stretch's direction.
- [x] All existing tests pass, and small instances agree with dynamic programming in all endpoint modes, from bad starting tours too.
- [ ] Measured with and without the check in the same night: the exact gate's instances at 10 s, its goals at 60 s.
- [x] **Dropped** if kroA200 is still open after 60 s and kroB150 is not at least twice as fast.
- [x] The user decides whether it goes into the library. (The user left this to the agent on 2026-12-26; the rule above decides it.)

## Comments

**2026-12-26, opened.** The user agreed to "dropped if both kroB150 and kroA200 stay unproven after 60 s". But kroB150 is already proven after 54 to 58 s today ([gate runs](../../version-one/results/2026-12-25-gate-exact.md)), so that condition would always pass. The one above replaces it.

**2026-12-26, built, not measured.** On branch `claude/gaps-t04-chains-6dd13e`, in `dashing-salesman/src/chains.rs`. The reason why no proof is lost stands at the top of that file. The measuring boxes stay open.

- **Tests:** each of these breaks makes a test fail: no rounding margin, an equal cost is enough, the locked edge is ignored or not passed on, arcs are reversed, cycles are allowed, old chains are looked at again, the search ignores the check. The missing margin is only caught by the tests of the check itself.
- **Parts without and with the check** (debug build, one run each, up to 18 s): ry48p 99 and 55, kroA100 243 and 179, C75.3 27 and 25, kroC100 55 and 57, kroB100 335 and 357, all proven. pr76 stayed open with the same bound after 1,524 and 1,382. So the gain is uneven, and says nothing about time.
- **Not known:** kroB150 and kroA200 were not tried. The check has no look at the clock. Its time grows with the cube of a chain's length at worst, though the gain rule normally prunes that.
- **If it is dropped,** step 7 in section 8 of the version one spec goes too, if it was merged.

**To measure,** one after the other, with `without` and `with` as WHEEL. It runs all instances at 10 s, then the goals that are still open (kroB150, kroA200, pr76 and the asymmetric ones) at 60 s:

```bash
WHEEL=without; systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel /home/robert/Projects/dashing-salesman/.claude/worktrees/gaps-t04-chains-6dd13e/target/ticket04/$WHEEL/*abi3-*.whl --part exact --data /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work --work /home/robert/Projects/dashing-salesman/.claude/worktrees/gaps-t04-chains-6dd13e/target/ticket04/gate-$WHEEL
```

**2026-12-26, measured and dropped.** One run each, on one core, alone on the machine, `without` and `with` the check right after each other. kroA200 is still open after 60 s, and kroB150 is 1.34 times as fast, not 2 times. So the rule above drops it. The code stays on `claude/gaps-t04-chains-6dd13e` (`cea3ab3`) and is not in the library.

| Instance | Without | With |
|---|---|---|
| kroA200, 60 s | open, bound 29065 | open, bound 29065 |
| kroB150, 60 s | proven, 57.2 s | proven, 42.6 s |
| kroA150 | 1.46 s | 1.10 s |
| kroE100 | 1.09 s | 1.01 s |
| kroB100 | 0.46 s | 0.51 s |
| ry48p | 0.09 s | 0.24 s |

15 more instances with 70 to 159 cities (kroA100, ch130, ch150, pr124, u159, rat99, ftv70, kro124p, E100.3, E100.4, E150.3, C100.3, C100.4, C150.3, M100.3) are all proven in both, within 0.08 s of each other. No proof was wrong. The other instances of the exact gate and its asymmetric goals were not run, because they cannot change the decision; so the third box stays open.
