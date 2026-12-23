# Decide whether the asymmetric release gate changes

Type: grilling
Status: resolved
Blocked by: none
Map: ../map.md

## Answer

Decided with the user on 2026-12-24: **option 3.** The asymmetric release gate (ticket 14) also runs code253 and a stilt instance with 1,000 cities, as round trips and in the three path modes, at 1 and 10 s with five seeds. The only rule for them is "no worse than the prototype" (ticket 11's rule). About 15 minutes more.

For these additions "the prototype" is the commit that contains ticket 26's `--mode mix` for paths. It was not committed when this was decided.

## Question

Should the release gate for asymmetric solves also cover trying both searches, and paths?

Ticket 14's gate uses six instances, round trips only: ftv170, rbg443, rtilt1000.20, disk1000.20, shop1000.20 and super1000.20. [Ticket 26](26-mix-endpoint-modes.md) found a gap:

- **None of the six ever tries both searches** (ticket 25). On five the bounds are too close, on rtilt1000.20 the shortcut for hidden symmetry applies. A release that broke this step would pass.
- **None is a path.** The symmetric gate does cover the path modes (ticket 11, rule 4).

**Options**

1. Leave the gate as it is, and rely on tests for correctness.
2. Add two instances that try both, as round trips: code253, where no reversals is right and the optimum is known, and a stilt instance with 1,000 cities, where reversals usually win. About 4 minutes more.
3. Option 2, plus the three path modes on the same two instances, at 1 and 10 s with five seeds. About 15 minutes more in total.

**Recommendation:** option 3, with only the rule "no worse than the prototype". For paths no optimum is known at these sizes, and stilt has none for round trips either. "The prototype" would be the commit that contains ticket 26's `--mode mix` for paths; it is not committed yet.
