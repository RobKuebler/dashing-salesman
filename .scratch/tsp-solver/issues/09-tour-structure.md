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
