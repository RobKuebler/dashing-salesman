# 11: EAX on several cores

**Question:** Does one EAX run spread over four cores pay off earlier than 3 ms per city, and above 10,000 cities? And does it stay within a sensible amount of memory?

**Blocked by:** 06 (its night run may change EAX). The first box is not blocked.

**Status:** ready-for-agent

- [ ] **Memory first, on one core.** Find out what needs more than 9 GB at 100,000 cities, and fix it. See below for the main suspect. Peak memory before and after at 10,000, 31,623 and 100,000 cities.
- [ ] A prototype, outside the library, that spreads one EAX run over several threads:
  - **First tours:** every thread makes its own from random orders.
  - **Pairs:** the pairs of a generation are shared out among the threads.
- [ ] Measured on four cores against EAX on one core, and against what `solve` does today: 1,000 to 31,623 cities, uniform, clustered and circuit, from 1 ms per city on. 100,000 cities only if the memory allows it. Peak memory too.
- [ ] The report names the shortest time per city and the largest size at which it pays off. The user decides what goes into the library.

## Why

Ticket 10, preliminary (one seed, last table still open): with 4 to 5 ms per city, EAX on one core beat every way to use four cores at 3,000 and 10,000 cities, and was level at 1,000. Below 3 ms per city, where `solve` does not use EAX, four cores gain only 0.04 to 0.12%.

Four separate EAX runs with the best one winning are not worth building first: with enough time, runs end close together, and each would still need the full time.

## Memory

- **Known:** 158 MB at 10,000 cities. At 100,000, the built version was killed at 3 GB and again at 9 GB, and the prototype asked for 15.9 GB at once ([results](../results/2026-12-28-eax.md)).
- **It is not the tours.** All threads share them, and 300 tours need 8 bytes per city each: 24 MB at 10,000 cities, 240 MB at 100,000.
- **Main suspect, from reading the code, not tested:** the undo log of the local search that makes the first tours. In `improve_all` (`dashing-salesman/src/search.rs`), `keep` empties it only after a city has no move left. From a random order, one city may make very many moves in a row, and each can write up to half of the tour. So the log could grow with the square of the number of cities, which would fit the numbers above. The fix would be to call `keep` after every move there.
- **With several threads,** the part that grows is what each thread holds for itself. If the first tours keep their log, four threads need about four times as much for it: roughly 600 MB at 10,000 cities. If the log is gone, a thread needs little more than a few arrays with one entry per city.

## What to watch out for

- **Edge counts:** the best child of a pair is chosen by how many tours have each edge, and every replacement changes that. Threads could use the counts from the start of the generation and update them at its end. That changes the algorithm, so compare the tours at equal numbers of generations too.
- **Parents:** a pair reads the next tour in line, which another thread may be replacing. Read all parents from the start of the generation.
- **The planned number of tours** assumes 50 microseconds per tour and city on one core.
- **The limits** of 3 ms per city and 10,000 cities were set for one core.
- **Not included:** paths, matrices and asymmetric instances (ticket 09).
