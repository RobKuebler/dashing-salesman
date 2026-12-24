# Assemble the spec

Type: task
Status: resolved
Blocked by: 19, 20, 21, 22, 23, 26, 27
Map: ../map.md

## Question

Write `spec.md` from the resolved tickets, build-ready.

## Comments

2026-12-24, user: `solve` splits the tour between threads from 10,000 cities on; below that nothing was measured (closes ticket 19's open point).

2026-12-24, user: several cores only for coordinates, round trips and paths. Matrices, and so all asymmetric instances, use one core in version one. The parallel search in ticket 19's prototype only runs on round trips given as coordinates, so paths are new work, and the release check must show that they gain too.

2026-12-24, user: keep a reminder to try more cores everywhere (spec, section 16). Manhattan and maximum metrics are not added yet.

## Answer

Written: [spec.md](../spec.md). Section 13 lists the points no ticket decided, section 15 what is still unmeasured, and section 16 what comes after version one. Nothing was built or measured for it.
