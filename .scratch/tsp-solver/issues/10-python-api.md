# Design the Python API

Type: grilling
Status: open
Blocked by: 04, 05, 12
Map: ../map.md

## Question

What do users call, what do they pass, and what do they get back?

- Heuristic and exact solve, input types, endpoint modes, time budget, threads, seed.
- Result fields: tour, cost, lower bound, gap, proven-optimal flag.
- Validation and errors, tiny instances, interruption.

Raised by ticket 04:

- On Ctrl-C, raise `KeyboardInterrupt` and lose the incumbent, or return the incumbent?
- Borrow matrices (undefined behaviour if the caller changes the array during a solve) or always copy (double the memory)?
- Is Python 3.11 the right minimum version?

Raised by ticket 03:

- Does a large heuristic solve report a lower bound and gap by default, or only on request? It costs extra time, and the gap is not the distance from optimal.
