# Test the default solve with fixed and free ends

Type: prototype
Status: open
Blocked by: 07
Map: ../map.md

## Question

Do locked edges plus a dummy city work for all endpoint modes in the default heuristic solve, and what has to change in the search?

The map names this only as an idea, and no prototype has run an endpoint mode. From ticket 12:

- All edges of a dummy city cost nothing, so "the cheapest few" is meaningless as its candidate set, and it is a candidate for every city. What should its candidates be?
- Greedy edge matching would take those free edges first and fix the ends at random. Ticket 12 builds a path directly instead; check that this works as the start here.
- Do city prices, quadrant candidates, kicks and route kicks still work with a dummy city that has no coordinates?
- How much worse is a path than a round trip at the same time budget? Compare against LKH, and against brute force on tiny instances.

Symmetric instances first; asymmetric ones depend on ticket 14. Plain round trips must not get slower. The exact solve has the same question in ticket 16.
