# Compare array and two-level list, and measure conversion

Type: prototype
Status: open
Blocked by: 07
Map: ../map.md

## Question

Is a two-level list worth having in version one, and how much slower are asymmetric instances?

- Find the size at which the two-level list overtakes the array, inside the real search.
- Verify that asymmetric support adds no overhead to the plain symmetric path.
- Report the slowdown from conversion. Conversion is already decided; the number is for the spec.

From ticket 07:

- The search evaluates a move fully before writing, so only accepted moves, kicks and undos touch the tour. Writing still takes about 50% of the time at 10,000 cities and about 70% at 100,000.
- linkern is ahead above 85,000 cities, which makes this comparison matter more.
- Ticket 14 may replace conversion. If it does, the slowdown from conversion no longer needs reporting.

From ticket 13:

- With prices the search is level with or ahead of linkern on the 100,000-city instances, but still clearly behind on pla85900 (0.48% against 0.22% at 60 s). Measure there first.
- Searching one region at a time on a small array gave more kicks, but only helped uniform cities; on clustered and circuit instances it was far worse.

From ticket 15:

- Use the search with route kicks. They rewrite long stretches of the array, so they may favour a two-level list. On pla85900 they more than halve the local kicks and cost quality (0.48% to 0.60% at 60 s).
