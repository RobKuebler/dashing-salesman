# 15: Use several cores better below 3 ms per city

**Question:** With four threads, `solve` is behind fast-tsp on pcb3038 at 0.2 and 2 s and on fnl4461 at 2 and 10 s (ticket 14). Which way to use the cores closes that, without going wrong on tiny far-apart clusters (ticket 11)?

**Blocked by:** nothing

**Status:** ready-for-agent

- [ ] **Mix:** one thread kicks, the others combine tours, and the better result wins. The kicking one is the safety net for the clusters.
- [ ] **Sharing:** all threads kick and take over the best tour 10 or 100 times per run.
- [ ] For comparison: today's way, pieces, and combining on all four threads without a safety net.
- [ ] Measured on pr1002, pcb3038 and fnl4461 at fast-tsp's time limits, on generated uniform and clustered instances, and on tiny clusters with 600 and 2,000 cities.
- [ ] The report names the best way. The user decides what goes into the library.

## Known

- The prototype is the branch `all-cores-proto`: `DS_WAY` picks the way. [ways.py](../ways.py) measures.
- On fnl4461, everything up to the end of the first local search takes 0.204 s on one core, pcb3038 0.055 s. So at 0.2 s no way to kick or combine can help fnl4461. Only faster first steps could.
