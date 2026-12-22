# Which rivals to compare against, and how to do it fairly

Type: research
Status: resolved
Blocked by: none
Map: ../map.md

## Question

Which existing solvers should ours be compared with, and what makes the comparison fair?

- Candidates: LKH, OR-Tools, Concorde's linkern, and the TSP packages already on PyPI and crates.io (the direct competitors).
- For each: licence, maintenance state, how to install and call it, whether it takes a time limit, whether it accepts only integer costs, which instance types and sizes it supports.
- Which public instance sets with known optimal or best-known tours fit 1,000 to 100,000 cities, symmetric and asymmetric, and under what terms can they be used?
- Published quality-versus-time numbers worth using as a sanity check.

## Comments

**fast-tsp 0.2.3 is the closest rival** (2026-12-22, read from its source and docs; its numbers are the author's own on an Apple M5 Pro, not reproduced here). https://github.com/shmulvad/fast-tsp, MIT.

- Rust core (rewritten in 0.2.0), PyO3 0.30, abi3 wheels, time budget, seed, several threads, Ctrl-C.
- Search: array tour with position index, Lin-Kernighan with a sequential 3-opt basis move, don't-look queue, local double-bridge kicks with undo, nearest or alpha-nearness candidates.
- Its docs: 1 thread, 2 s: optimal up to pr1002, 0.24% above on pcb3038, 0.11% on fnl4461. LKH-3 is better at 10 s on those two.
- Input is only a full symmetric matrix stored as `u16` (integers 0 to 65535). That is 2n^2 bytes: 0.8 GB at 20,000 cities, 20 GB at 100,000. Building candidates is O(n^2). Largest instance in its repository: 18,512 cities.
- No coordinates, asymmetric instances, endpoint modes, lower bound or gap. Exact solve is dynamic programming up to 25 cities.

## Answer

Full findings with sources: branch `research/rivals`, read with `git show research/rivals:docs/research/rivals.md`. Nothing was installed or run.

- **Rivals:** LKH-2 (quality), Concorde's linkern (speed on large instances), fast-tsp (direct competitor), OR-Tools (popular baseline). Asymmetric: LKH-2 and OR-Tools.
- **Licences:** LKH is for academic and non-commercial use, Concorde for academic research. Neither may be shipped or copied; the user obtains them. No clause on benchmarking was found; this is a reading, not legal advice.
- **Integer costs:** OR-Tools int64 only; LKH rounds to int, with `SCALE` for precision; fast-tsp 0 to 65,535.
- **Fairness:** measure wall time from outside, one core, several budgets and seeds, our own scorer. LKH and linkern count CPU time, and LKH's preprocessing can overshoot its limit and return no tour. Test LKH with default and with large-instance settings.
- **Instances:** TSPLIB, National, VLSI, DIMACS. No licence terms stated, so download at benchmark time and do not commit them. Asymmetric sets are weak: TSPLIB stops at 443 cities, DIMACS has optima for most classes at 1,000 but only bounds at 3,162.
- **Rough bar at 100,000 cities:** 0.3% above best known in about 20 s on one 2010 core (linkern), inferred from two sources; ticket 06 should measure it.
