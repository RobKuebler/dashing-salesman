# Dashing Salesman

A traveling salesman problem solver written in Rust and used from Python. It finds very good tours fast, and can prove a tour optimal on small instances.

## Language

### Problem

**City**:
A location that must be visited exactly once.
_Avoid_: Node, point, stop

**Instance**:
One concrete problem to solve: a set of cities, the cost of travelling between each pair, and an endpoint mode.
_Avoid_: Problem, graph

**Symmetric instance**:
An instance where travelling from A to B always costs the same as from B to A.

**Asymmetric instance**:
An instance where travelling from A to B may cost something different than from B to A.
_Avoid_: Directed instance

**Arc**:
The direct connection from one city to another, in that direction only. In an asymmetric instance, the arc from A to B and the arc from B to A may cost different amounts.
_Avoid_: Directed edge

**Tour**:
A closed round trip that visits every city exactly once.
_Avoid_: Route, solution, cycle

**Path**:
An open trip that visits every city exactly once and does not return to its first city.
_Avoid_: Open tour, route

**Order**:
The city numbers of a tour or path, listed as they are visited. For a tour, the first city is not repeated at the end.
_Avoid_: Sequence, permutation

**Endpoint mode**:
Which ends of the trip are prescribed: round trip, fixed start and end, fixed start with free end, or both ends free.

**Locked edge**:
An edge that every tour of the instance must contain.
_Avoid_: Fixed edge, forced edge

**Forbidden edge**:
An edge that no tour of the instance may contain.
_Avoid_: Excluded edge, infinite edge

**Dummy city**:
An invented city that costs nothing to travel to or from, added so that a tour can stand in for a path with a free end. It never appears in the result.
_Avoid_: Virtual city, depot

### Solving

**Heuristic solve**:
A search for the best tour it can find within a time budget, without a proof that the tour is optimal.
_Avoid_: Approximate solve

**Constructive heuristic**:
A method that builds a tour from nothing but the cities.
_Avoid_: Initializer, tour builder

**Improvement heuristic**:
A method that takes an existing tour and makes it cheaper through small changes.

**Crossover**:
Combining two tours into a new one that has nearly only edges that one of them has. The heuristic solve does this with a whole population of tours, and later with the copies that the threads have kicked.
_Avoid_: Merge, recombination

**Initial city**:
The city a constructive heuristic begins building from. In a path it may end up anywhere, unlike a fixed start.
_Avoid_: Starting city, start

**Cheapest insertion**:
A constructive heuristic that repeatedly adds the city that makes the tour grow least, at the position where it does so.
_Avoid_: Greedy insertion

**Greedy edge matching**:
A constructive heuristic that repeatedly takes the cheapest edge that can still be part of a tour, joining pieces until one tour is left.
_Avoid_: Greedy

**Regret**:
How much more a city's k-th best insertion position costs than its best one.

**Exact solve**:
A branch-and-bound search that ends with a proof that its tour is optimal, if it is given enough time.
_Avoid_: Optimal solve

**Proven optimal**:
Said of a tour when an exact solve has shown that no cheaper one exists. With fractional costs, it means none is cheaper by more than one billionth of the tour's cost.
_Avoid_: Exact, best

**Candidate set**:
The few cities that a search considers joining directly to a given city.
_Avoid_: Neighbour list

**City price**:
An amount added to the cost of every edge at a city to guide the search. It changes the cost of every tour equally, so the best tour stays the same. In an asymmetric instance, leaving and entering a city have separate prices.
_Avoid_: Penalty, pi value, multiplier

**Time budget**:
The wall-clock time a solve may use before it must return its best tour.
_Avoid_: Timeout, limit

**Incumbent**:
The best tour found so far during a solve. Its cost is the upper bound in an exact solve.
_Avoid_: Current best, best solution

**Lower bound**:
A cost that no tour of the instance can beat.

**Gap**:
How far the incumbent's cost is above the lower bound, as a percentage of the lower bound.
_Avoid_: Error

**Excess**:
How far a tour's cost is above that of the optimal tour, or of the best known one where the optimum is unknown, as a percentage of the latter. Used to compare solvers.
_Avoid_: Gap, error
