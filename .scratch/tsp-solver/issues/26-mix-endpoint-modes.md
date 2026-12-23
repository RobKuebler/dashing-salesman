# Measure trying both asymmetric searches with fixed and free ends

Type: prototype
Status: open
Blocked by: 20
Map: ../map.md

## Question

Does trying both searches (ticket 25) work as well on asymmetric paths as on round trips?

- The search without reversals runs on a changed matrix, the one with reversals on the original with a locked edge or dummy city (ticket 17). `--mode mix` does not combine them: `atsp` hands the changed matrix to `both`, which ignores the other path.
- Compare the rule and trying both in all three path modes, on small instances (15 to 60 cities) and larger ones.
- How much memory do the two matrices take if rewritten in place?
