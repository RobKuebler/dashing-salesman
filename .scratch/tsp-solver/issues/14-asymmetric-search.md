# Find a better heuristic search for asymmetric instances

Type: prototype
Status: open
Blocked by: 07
Map: ../map.md

## Question

Which search should the spec use for heuristic solves of asymmetric instances?

The search from ticket 07, run on converted instances for 10 s, is 28% above the best known tour on rtilt1000.20, 14% on shop1000.20 and 3% on disk1000.20. LKH is within 1% wherever it returns a tour. A fourth edge per move added nothing over three there.

- Why does it fail on these three, and not on ftv170, rbg443 and super1000.20? Candidates, starting tour and move set are the suspects.
- Is conversion still the right route, or should the search work on the original matrix with moves that never reverse a stretch? The map currently says conversion; a different result changes that note and ticket 09.
- Do candidates ranked by an assignment or 1-tree bound help? (Ticket 03 covers bounds without conversion.)

Tune on generated instances, and keep the 1.5 GB memory cap. Plain symmetric solves must not get slower.

From ticket 13: prices from spanning trees helped symmetric coordinate instances and are now part of the design. They are untested on matrices and asymmetric instances, so try them here.
