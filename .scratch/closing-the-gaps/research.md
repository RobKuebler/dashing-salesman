# Why other solvers are better, and what we can use

Research of 2026-12-26 by five agents: the source of fast-tsp 0.2.3 (MIT), and papers on LKH, linkern, Concorde and newer heuristics. No solver was run.

How to read it:

- **[own]**: checked in our code or logs.
- **[paper]**: reported by a paper, as read by the agent. The numbers were not checked a second time.
- **[guess]**: our own conclusion. All expected gains are guesses.

## Answer

| Solver | Main reason | Certainty |
|---|---|---|
| fast-tsp | on xmc10150 partly our own route kicks; also more candidates and deeper moves. pcb3038 is not explained. | medium |
| linkern, LKH | they search on where we stop at 4 edges | plausible, never measured on its own |
| Concorde | cuts, which close most of the gap that the Held-Karp bound leaves | high |

EAX is the newer heuristic that beats LKH, but only after minutes to hours.

## fast-tsp

- **Route kicks take up to 60% of our time even with 2 or 3 long edges** [own]. The prototype needs three long edges, measured with prices; the library needs two, without prices. Prototype runs on xmc10150 at 10 s (`bench/work/t21/runs.jsonl`):

  | Rule | Seed | Local kicks | Route kicks | Excess |
  |---|---|---|---|---|
  | with prices | 1 / 2 | 187,000 / 189,000 | 9 / 4 | 0.34 / 0.33 |
  | without prices | 1 / 2 | 74,000 / 74,000 | 7,795 / 8,669 | 0.47 / 0.49 |

  In seed 3 only two long edges were left, so the prototype stopped its route kicks and lost nothing. Ticket 12 of version one ruled this cause out on generated circuits, but those have roughly 90 long edges, xmc10150 about 14 (estimated from rough tours).
- **Candidates:** up to 25 per city, 20 nearest and 5 by alpha; we use 8. On xmc10150 the 8th and 9th nearest cities are equally far away for 59% of the cities, on pcb3038 for 8%.
- **Moves:** chains of up to 50 moves of three edges, following only the best continuation.
- **Acceptance:** up to 0.1 mean edges above the best tour of the current walk, restarts from the best tour when stuck. We cool down linearly to 0.
- **Not a reason:** its `u16` matrix, how it handles ties, its kicks. Its start (nearest city) and its writing of trial moves are worse than ours.

## linkern

Applegate, Cook and Rohe, "Chained Lin-Kernighan for large traveling salesman problems" (2003); Applegate, Bixby, Chvátal and Cook, "Finding Tours in the TSP" (1999).

- **On pla85900 it gets more out of each kick, not more kicks** [paper, own]. It reaches 0.29% after about 39,000 kicks. We stay near 0.45% even after 400,000 to 750,000. A faster tour structure would not help.
- **Depth:** the time to reach 0.5% on usa13509 falls from 38 s at a depth of 5 to 22 s at 25 [paper].
- **Kick reach:** random walks of 25 / 50 / 100 steps end at 0.36 / 0.17 / 0.17% in long runs [paper]. We walk 10 steps.
- **Why circuit boards** [guess, about 65%]: at least two thirds of our tour's edges on pla85900 have the same length, the grid distance. A gain has to pass through many equal swaps before it reaches the next defect.
- **Also:** steps from the other end of the chain (Mak-Morton) and waking the neighbours of a kick helped them a little.

## LKH

Helsgaun, "An effective implementation of the Lin-Kernighan traveling salesman heuristic" (2000) and "General k-opt submoves for the Lin-Kernighan TSP heuristic" (2009).

- **Not its candidates:** our benchmark runs LKH without prices (`SUBGRADIENT = NO` in `bench.py`), because with its default settings it found no tour at all within 60 s from 10,000 cities on [own].
- **A strong single descent** [paper]: with steps of 4 edges it reaches 0.23% on E10k.0 in about 1 s. We need 10 s for 0.22%. If no step of 4 edges gains, it applies the most promising one and searches on from there, once and with full breadth.
- **Moves of 5 edges instead of 4** gain only 0.004 points in long runs and take 35% more time [paper]. Our decision against them holds.
- **Our `--tail` in the prototype is not the same** [own]: it starts a narrow chain at every dead end.
- **Moves that join separate cycles** help on 100,000 uniform cities, and hardly at 10,000 [paper].

## Concorde

Applegate, Bixby, Chvátal and Cook, "Implementing the Dantzig-Fulkerson-Johnson algorithm for large TSPs" (2003); Grötschel and Holland (1991).

- **A linear program with subtour constraints alone gives exactly our Held-Karp bound.** Everything beyond that comes from further cuts.
- **Gap on 100,000 random cities** [paper]: 0.72% with subtours, 0.31% with simple blossoms, 0.17% with adapted cuts and combs, 0.10% with local cuts. On kroA100 to kroE100, cuts closed 86 to 100% of it.
- **Without cuts, the practical limit is about 200 cities** [paper]: rd400 took the best 1-tree code 12,352 s and Concorde 21 s.
- **Proofs can stay ours:** with multipliers of at least 0, a cut only changes edge costs and adds a constant. So we could take multipliers from anywhere and compute the bound with our 1-tree. The rounding margin would have to cover them, and its asymmetric version uses that costs are never negative.
- **Without cuts:** dropping parts whose required edges can be reordered more cheaply made a 1-tree code about 3 times faster: kroB150 263 to 22 s, kroA200 401 to 68 s (Isoart and Régin) [paper].
- **LP solvers that would fit:** microlp (Apache-2.0, pure Rust, needs Rust 1.88, we promise 1.85) or HiGHS (MIT, needs CMake and a C++ compiler, about 2 MB per wheel).
- **p43** would stay hard: cuts do not raise its bound at the root.

## Newer heuristics

- **EAX,** edge assembly crossover: Nagata and Kobayashi, "A powerful genetic algorithm using edge assembly crossover for the traveling salesman problem" (2013). It takes two tours apart into cycles that alternate between them, and applies these one at a time.
  - 32 instances with 10,000 to 40,000 cities, one core: 0.004% after 1 h, LKH 0.024% (arXiv 2501.14285) [paper].
  - Slow at first: 628 s on fnl4461 where LKH takes 38 s for the same quality (arXiv 2107.06870) [paper].
  - Started from Lin-Kernighan tours it was ahead of LKH after 300 s on 4 of 6 instances (github.com/fontanf/travelingsalesmansolver, pull request 16). Weak evidence: one seed, no review.
  - Unlike the partition crossover we dropped, it does not need cleanly separated differences.
- **No published method** was found that beats LKH on one core within 60 s.
- **Small ideas:** cooling to 1% of the start temperature instead of to 0 (FILO2, arXiv 2306.14205, vehicle routing), and allowing one step without a gain (arXiv 2401.16149, LKH 13% faster on large instances, 21% slower on pla85900).
- **Not for us:** neural heatmaps (behind LKH at equal time on the same CPU, arXiv 2406.03503), NeuroLKH (needs a trained model), ant colonies (0.6 to 1.0% on 8 cores), GPX2 (too few separate parts on uniform and clustered instances).

## Not read

- The original EAX paper, Padberg and Rinaldi, the 2006 Concorde book, Taillard 2022, the 2018 chapter by Tinós, Helsgaun and Whitley.
- Several results are known only from other papers that quote them.
