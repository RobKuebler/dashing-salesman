# Try the lower bound's price steps in the heuristic solve

Type: prototype
Status: open
Blocked by: none
Map: ../map.md

## Question

Do ticket 18's price steps for whole clusters also help `solve` on clustered cities, its weak spot? It still uses ticket 13's steps.

In the same place: cities that share an x or y make the search for candidates slow (`geo.rs:59`, ticket 18).
