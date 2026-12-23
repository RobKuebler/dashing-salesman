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

Settled by ticket 05:

- Three metrics for coordinates: Euclidean (default), rounded to nearest, rounded up.
- `NaN`, infinite and negative costs raise an error.
- Matrices are held as `f64`, so other number types are always copied; the borrow question concerns `f64` input only.
- The docs must cover latitude and longitude, matrix memory, and what proven optimal means.
- Non-finite coordinates raise an error too.

Settled by ticket 12:

- Six named heuristics are public and separate from the default solve: nearest city, cheapest insertion, k-regret insertion, greedy edge matching, swap and 2-opt. Its answer lists their options and errors; their names and signatures are decided here.
- The default solve has no option for its starting tour.

Open, raised by ticket 12: can users pass their own tour to the default solve, to improve it?

Open, raised by ticket 05: is the matrix diagonal ignored during validation? `inf` or `NaN` there is a common idiom that would otherwise be rejected.
