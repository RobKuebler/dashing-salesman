# Prototype the core search

Type: prototype
Status: open
Blocked by: 02, 05
Map: ../map.md

## Question

Which search should the spec commit to, and how good is it at fixed time budgets?

- Tune for symmetric round trips first. Moves needed by converted instances must not dictate the symmetric move set.
- Locked edges are also used by fixed endpoints on symmetric instances, so lock checks must compile out of the plain path too.
- Compare starting tours: nearest city, greedy insertion, k-regret insertion, and whatever ticket 02 recommends.

From ticket 02:

- Decide whether a move is evaluated fully before it is written to the tour. This determines how much the tour structure matters, so settle it here, before ticket 09.
- Test uniform and clustered instances. Include greedy edge matching as a starting tour.
