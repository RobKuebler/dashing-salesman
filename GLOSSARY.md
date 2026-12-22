# Traveler

A traveling salesman problem solver written in Rust and used from Python. It finds very good tours fast, and can prove a tour optimal on small instances.

## Language

### Problem

**City**:
A location that must be visited exactly once.
_Avoid_: Node, point, stop

**Instance**:
One concrete problem to solve: a set of cities and the cost of travelling between each pair.
_Avoid_: Problem, graph

**Symmetric instance**:
An instance where travelling from A to B always costs the same as from B to A.

**Asymmetric instance**:
An instance where travelling from A to B may cost something different than from B to A.
_Avoid_: Directed instance

**Tour**:
A closed round trip that visits every city exactly once.
_Avoid_: Route, solution, cycle

**Path**:
An open trip that visits every city exactly once and does not return to its first city.
_Avoid_: Open tour, route

**Endpoint mode**:
Which ends of the trip are prescribed: round trip, fixed start and end, fixed start with free end, or both ends free.

**Locked edge**:
An edge that every tour of the instance must contain.
_Avoid_: Fixed edge, forced edge

**Converted instance**:
A symmetric instance with twice the cities that stands in for an asymmetric one, with each city split into an arrival and a departure copy joined by a locked edge.
_Avoid_: Doubled instance, transformed instance

### Solving

**Heuristic solve**:
A search for the best tour it can find within a time budget, without a proof that the tour is optimal.
_Avoid_: Approximate solve

**Constructive heuristic**:
A method that builds a tour from nothing but the cities.
_Avoid_: Initializer, tour builder

**Improvement heuristic**:
A method that takes an existing tour and makes it cheaper through small changes.

**Regret**:
How much more a city's k-th best insertion position costs than its best one.

**Exact solve**:
A branch-and-bound search that ends with a proof that its tour is optimal, if it is given enough time.
_Avoid_: Optimal solve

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
