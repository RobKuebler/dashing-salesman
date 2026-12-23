# Decide how to use several cores

Type: grilling
Status: claimed
Blocked by: none
Map: ../map.md

## Question

What does `threads` do, and what is its default?

- Which methods take it: `solve`, `solve_exact`, `lower_bound`, the named heuristics?
- What does a second core buy in the heuristic solve: a shorter start (candidates, city prices), independent searches, or splitting a large instance into parts?
- Are results with a fixed number of kicks still repeatable with several threads?

Comparisons with rivals use one core (map), so no speed target depends on the answer.
