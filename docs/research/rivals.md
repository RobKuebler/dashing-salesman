# Rivals: which solvers to compare against, and how to do it fairly

Checked 2026-12-22 from project pages, source code and package metadata. No solver was installed or run. "Unverified" marks what could not be confirmed. The LKH host timed out, so LKH pages are cited from the Internet Archive.

## Answer

Compare with four solvers: **LKH-2** (quality reference), **linkern** (speed reference on large instances), **fast-tsp** (the direct competitor) and **OR-Tools** (what most Python users already have). For asymmetric instances use LKH-2 and OR-Tools only.

Run every solver on one core, measure wall time from outside the solver, and score every tour with one scorer of our own using TSPLIB's rounded distances.

## The four rivals

| | LKH-2.0.11 | linkern (Concorde 03.12.19) | fast-tsp 0.2.3 | OR-Tools 9.15 routing |
|---|---|---|---|---|
| Licence | Academic and non-commercial [1]; README says "research use" [2] | Academic research; other uses by arrangement [3] | MIT [4] | Apache-2.0 [5] |
| Maintained | Yes, page updated August 2026 [1] | Source release from December 2003 [3] | Yes, released 2026-11-28 [4] | Yes, released 2026-01-14 [5] |
| Install | Tarball, `make` [1] | Tarball, `configure`, `make` [6] | `pip install fast-tsp` [4] | `pip install ortools` [5] |
| Call | Parameter file plus TSPLIB file [2] | Command line plus TSPLIB file [7] | `find_tour(matrix, duration_seconds=…)` [8] | Routing model with one vehicle [9] |
| Time limit | `TIME_LIMIT`, `TOTAL_TIME_LIMIT`: CPU time [2] | `-t`: CPU time [7] | Wall time for the whole call [8] | `time_limit` [9] |
| Costs | Stored as integers; reads decimals and rounds [2] | Integers [10] | Integers 0 to 65,535 [8] | Integers (int64) [9][11] |
| Input | Coordinates or matrix [2] | Coordinates or matrix [7][10] | Matrix only [8] | Matrix or callback [11] |
| Asymmetric | Yes [1] | No, Concorde is symmetric only [3] | No [8] | Yes, cost is a function of (from, to) [11] |
| Open paths | Hamiltonian path type [1], up to 20,000 cities [2] | Not on the command line [7] | No option documented [8] | Separate start and end [12] |
| Size | Tours published up to 10 million cities [13] | Timed on instances from 1,000 to 10 million [14] | Limited by the n² matrix; its authors test up to 18,512 [4] | No stated limit found; its docs point to Concorde for very large TSPs [15] |

Notes:

- **LKH version.** Helsgaun recommends LKH-2 over LKH-3 for plain symmetric, asymmetric and path problems, because constraint handling adds overhead [16]. LKH-3 is at 3.0.14 (June 2026) [16].
- **LKH-2 download.** The live host did not respond. The archived 2.0.11 tarball works [2], but its README is dated June 2025 and the page says August 2026, so the current file may differ.
- **linkern build.** The README asks for a linear programming library only to build the `concorde` exact solver [6]. That linkern builds without one on a current compiler is unverified.
- **OR-Tools time limit.** Whether it counts wall or CPU time was not checked. fast-tsp's authors saw it stay within about half a second of a wall budget [17].

## The LKH licence claim

**Confirmed.** Both LKH pages say: "The code is distributed for academic and non-commercial use. The author reserves all rights to the code." [1][16] The bundled README is worded differently ("distributed for research use") [2].

What this means for us:

- **Benchmarking.** We found no clause about benchmarking or publishing results, for or against. A non-commercial open-source comparison looks consistent with the wording, but that is our reading and not legal advice. If the work has a commercial purpose, ask Helsgaun first.
- **Distribution.** Do not put LKH source or binaries in our repository, wheels or CI images. The benchmark script should take a path to a copy the user obtained.
- **Code.** Do not copy or translate it. Reimplementing from the papers is what fast-tsp says it did [4].
- **Wrappers carry the same limit.** elkai states this itself [18]. `lkh-rs` declares MIT but includes the LKH 3.0.14 source [19]; do not rely on that label.

Concorde and linkern need the same handling: they are free for academic research only [3].

## The integer-cost claim

**OR-Tools: confirmed.** "The routing solver does all computations with integers" [9]; callbacks return `int64_t` [11].

**LKH: true inside, but it accepts decimals.** It reads matrix entries as real numbers, then stores `round(Scale * w)` as an `int`. Coordinate distances are rounded the same way [2]. `SCALE`, or `EXACT_2D` (which means `SCALE = 1000`), keeps some decimals [1]. Costs are also multiplied by `PRECISION` (default 100) internally, so large scaled costs can overflow a 32-bit integer. LKH reports this when it holds a cost matrix [2]; for larger coordinate instances no such check was found.

**fast-tsp is the tightest:** 16-bit, so costs above 65,535 must be scaled down [8]. That loses precision on instances with long edges.

## Other packages

Version and dates from PyPI and crates.io.

| Package | What it is | Use as rival? |
|---|---|---|
| elkai 2.0.1 (2023) [18] | LKH 3.0.8 inside Python; no time limit in its API, only `runs` [20] | No, LKH covers it |
| lkh 2.0.0 (2023) [21] | Runs an LKH binary you install | Possible harness, not a rival |
| python-tsp 0.5.0 (2024) [22] | Pure Python; 1,457% above optimal on pcb3038 after 10 s [17] | No |
| tsp-solver2 0.4.1 (2020) [23] | Greedy; 7 to 12% above optimal [17] | No |
| tsp-ils 0.2.0 (July 2026) [24] | Rust, Apache-2.0, coordinates only, 2-opt and Or-opt, multi-core | Optional: the only other active Rust heuristic found that targets 100,000+ points |
| arborstone-tsp 0.0.1 (Nov 2026) [25] | Name reservation, no API. Plans Lin-Kernighan, Held-Karp bounds and branch and cut | Watch it |
| pyconcorde [26] | Wraps Concorde's exact solver; installs from GitHub, builds Concorde | Only to check exact answers |

The package search was by keyword, so a small package may be missing.

**fast-tsp matters most.** It is a Rust core with Python bindings under MIT, and its October 2026 releases added Lin-Kernighan moves and LKH-style candidate lists [4]. What it lacks: coordinate input, asymmetric instances, endpoint modes, decimal costs, and exact solving beyond 20 cities [8].

## Instance sets

| Set | Sizes in our range | Reference values |
|---|---|---|
| TSPLIB symmetric [27] | 1,000 to 85,900 | All optimal |
| National TSPs [28] | 1,621 to 71,009 | All optimal except bm33708 (gap 0.031%) and ch71009 (0.024%) |
| VLSI [29] | 1,083 to 59,296, then 104,815 and up | Optimal up to 13,584; above that best known, many without a bound |
| DIMACS random, E uniform and C clustered [30] | 1,000 to 100,000 | Optimal at 1,000 and 3,162; above that Held-Karp bounds [31] and LKH's best tours [13] |
| Mona Lisa [32] | 100,000 | Best known 5,757,191 |
| TSPLIB asymmetric [33] | None: the largest has 443 cities | Listed as best known |
| DIMACS asymmetric generators [34] | 1,000 and 3,162 | Optimal for most classes at 1,000; Held-Karp bounds at 3,162 |
| Helsgaun's asymmetric set, 588 instances [1] | Up to 23,102 | LKH's best tours, not proven optimal. The file could not be fetched, so contents are unverified |

**Terms.** The TSPLIB, National, VLSI and DIMACS pages we read state no licence or redistribution terms [27][28][29][30]. Treat that as "no permission given": download at benchmark time, cite the source, do not commit the files. For CI, generate our own random instances.

**There is no good asymmetric set above 3,162 cities with proven optima.** Report those results as a gap to the best known tour or to a bound.

## Published numbers for a sanity check

**DIMACS Challenge, uniform random instances.** Averages computed for this note from the raw files [35] against optimal tours [31], or LKH's best tours for 10,000 and up [13]. Times are seconds on machines from around 2000, and the rows used different machines, so use the quality columns and ignore small time differences.

| Method | 1,000 | 10,000 | 100,000 | Time at 100,000 |
|---|---|---|---|---|
| 2-opt with neighbour lists (JM) | 4.4% | 4.1% | 4.1% | 12 s |
| 3-opt (JM) | 2.4% | 2.4% | 2.3% | 14 s |
| Lin-Kernighan (JM) | 1.2% | 1.3% | 1.3% | 28 s |
| linkern, N kicks | 0.24% | 0.23% | 0.27% | 1,967 s |
| linkern, 10N kicks | 0.17% | 0.16% | 0.17% | 37,791 s |
| LKH, N/10 trials | 0.01% | 0.02% | not reported | |

**linkern on a newer machine.** Taillard and Helsgaun fitted its default run time on uniform instances as 1.66·10⁻⁵ · n^1.21 seconds on one core of a 2010 Intel i7 930 [14]. That gives about 19 s at 100,000 cities. Combined with the table above, a rough bar is **0.3% above best known at 100,000 cities in about 20 s on one 2010 core**. Joining the two sources is our inference; ticket 06 should measure it.

**LKH against linkern.** Given the same CPU time and tuned settings, LKH was slightly better on all but one of 49 DIMACS instances [14].

**LKH near its defaults is very slow at 100,000.** One study measured 803,160 to 843,327 s per run (over 9 days) on E100k with LKH 3.0.8 [36].

**fast-tsp's own table** (its authors' run, Apple M5 Pro, one thread, percent above optimal; LKH is 3.0.13) [17]:

| Instance | Budget | fast-tsp | LKH default | LKH, no ascent | OR-Tools |
|---|---|---|---|---|---|
| pr1002 | 2 s | 0.00 | 0.00 | 1.03 | 9.47 |
| pcb3038 | 2 s | 0.24 | no tour | 0.10 | 16.64 |
| fnl4461 | 2 s | 0.11 | no tour | 0.02 | 22.13 |
| fnl4461 | 10 s | 0.07 | 0.02 | 0.02 | 17.31 |

No independent numbers for fast-tsp were found, and none above 18,512 cities.

## What makes the comparison fair

1. **One clock.** Measure wall time outside the process, from input ready to tour returned, including preprocessing. LKH and linkern count their own CPU time, and LKH's preprocessing runs outside its limit, so it can overshoot and return no tour [2][7][17]. Record the real time used, and record "no tour" as a result.
2. **Several budgets.** For example 1, 10 and 60 s, plus 300 s at 100,000 cities. One budget can favour either side.
3. **One core** for everyone, pinned, on the same machine. Compile LKH and linkern with `-O3` for that CPU.
4. **Two LKH settings,** both reported: default, and a large-instance setting. Taillard and Helsgaun's is a good start: `CANDIDATE_SET_TYPE = DELAUNAY PURE`, `EXTRA_CANDIDATES = 4`, `INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA`, `SUBGRADIENT = NO` [14]. Otherwise LKH looks worse than it is. For OR-Tools use guided local search, as its docs suggest [9].
5. **Same distances.** Optima hold only for each file's own rounding (`EUC_2D` nearest, `CEIL_2D` up). TSPLIB warns that unrounded distances define a different problem [37]. This matters most on VLSI, where edges average about 3 units (tour length divided by cities, from [29]).
6. **One scorer.** Recompute every tour's cost from the instance file and check that it is a valid tour. Do not trust reported costs.
7. **Repeat with different seeds:** at least 5, report median and spread.
8. **Do not tune on the test set.** Fix our settings on generated instances first.

fast-tsp cannot take part at 100,000 cities in practice: a 16-bit matrix alone needs 20 GB. Compare with it up to about 20,000 (0.8 GB), and say so rather than show an empty cell as a win.

## Recommendation

- **Ticket 06:** measure LKH-2.0.11 (two settings), linkern, fast-tsp and OR-Tools.
- **Symmetric instances:** pr2392, pcb3038, fnl4461, pla7397, usa13509, d18512, sw24978, pla33810, pla85900, plus E10k.0, C10k.0, E100k.0 and C100k.0. This covers structured, geographic, uniform and clustered cases.
- **Asymmetric instances:** rbg443, ftv170 and the DIMACS 1,000 and 3,162 generators, against LKH-2 and OR-Tools.
- **Bar to clear:** beat fast-tsp up to 20,000 cities, and beat linkern at equal wall time up to 100,000. Treat LKH as the quality ceiling at long budgets. OR-Tools is a familiar baseline, not a bar.
- **Our solver must be able to use TSPLIB's rounded distances,** or its results cannot be compared with published optima.

## Sources

1. LKH-2 page, archived: http://web.archive.org/web/20260918141022/http://webhotel4.ruc.dk/~keld/research/LKH/
2. LKH-2.0.11 source, archived (`README.txt`, `SRC/ReadParameters.c`, `ReadProblem.c`, `GetTime.c`, `FindTour.c`): http://web.archive.org/web/20251030153648/http://webhotel4.ruc.dk/~keld/research/LKH/LKH-2.0.11.tgz
3. Concorde: https://www.math.uwaterloo.ca/tsp/concorde/index.html and https://www.math.uwaterloo.ca/tsp/concorde/downloads/downloads.htm
4. fast-tsp: https://pypi.org/project/fast-tsp/ and https://github.com/shmulvad/fast-tsp
5. OR-Tools: https://pypi.org/project/ortools/ and https://github.com/google/or-tools/blob/stable/LICENSE
6. Concorde README: https://www.math.uwaterloo.ca/tsp/concorde/DOC/README.html
7. linkern options and timer, from a GitHub mirror: https://github.com/matthelb/concorde/blob/HEAD/LINKERN/lk_main.c, https://github.com/matthelb/concorde/blob/HEAD/LINKERN/linkern.c, https://github.com/matthelb/concorde/blob/HEAD/UTIL/zeit.c
8. fast-tsp usage: https://github.com/shmulvad/fast-tsp/blob/main/docs/usage.rst
9. OR-Tools TSP guide: https://developers.google.com/optimization/routing/tsp
10. Concorde edge lengths, mirror: https://github.com/matthelb/concorde/blob/HEAD/UTIL/edgelen.c
11. OR-Tools routing header: https://github.com/google/or-tools/blob/stable/ortools/constraint_solver/routing.h
12. OR-Tools index manager: https://github.com/google/or-tools/blob/stable/ortools/constraint_solver/routing_index_manager.h
13. LKH results on DIMACS instances, archived: http://web.archive.org/web/2026/http://webhotel4.ruc.dk/~keld/research/LKH/DIMACS_results.html
14. Taillard and Helsgaun, POPMUSIC for the TSP (preprint): https://rucforsk.ruc.dk/ws/files/75890828/popmusic_for_the_travelling_salesman_problem.pdf
15. OR-Tools routing overview: https://developers.google.com/optimization/routing
16. LKH-3 page, archived: http://web.archive.org/web/20260811030037/http://webhotel4.ruc.dk/~keld/research/LKH-3/
17. fast-tsp comparisons: https://github.com/shmulvad/fast-tsp/blob/main/docs/comparisons.rst
18. elkai: https://pypi.org/project/elkai/ and https://github.com/fikisipi/elkai/blob/HEAD/LICENSE
19. lkh-rs: https://pypi.org/project/lkh-rs/ and https://github.com/Euraxluo/LKH-rs
20. elkai API: https://github.com/fikisipi/elkai/blob/HEAD/elkai/types.py
21. lkh: https://pypi.org/project/lkh/ and https://github.com/ben-hudson/pylkh
22. python-tsp: https://pypi.org/project/python-tsp/
23. tsp-solver2: https://pypi.org/project/tsp-solver2/
24. tsp-ils: https://crates.io/crates/tsp-ils and https://github.com/TurtIeSocks/tsp-mt
25. arborstone-tsp: https://crates.io/crates/arborstone-tsp
26. pyconcorde: https://github.com/jvkersch/pyconcorde
27. TSPLIB: https://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/ and optima, archived: http://web.archive.org/web/2026/http://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/STSP.html
28. National TSPs: https://www.math.uwaterloo.ca/tsp/world/countries.html and status: https://www.math.uwaterloo.ca/tsp/world/summary.html
29. VLSI: https://www.math.uwaterloo.ca/tsp/vlsi/index.html and status: https://www.math.uwaterloo.ca/tsp/vlsi/summary.html
30. DIMACS downloads: http://dimacs.rutgers.edu/archive/Challenges/TSP/download.html
31. DIMACS bounds and optima: http://dimacs.rutgers.edu/archive/Challenges/TSP/opts.html
32. TSP Art: https://www.math.uwaterloo.ca/tsp/data/art/index.html
33. TSPLIB asymmetric values, archived: http://web.archive.org/web/20241120105726/http://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/ATSP.html
34. DIMACS asymmetric page and generator archive (`optvals`, `hkbounds`): http://dimacs.rutgers.edu/archive/Challenges/TSP/atsp.html
35. DIMACS raw results (`2opt-JM-20.Alpha.d`, `3opt-JM-20.Alpha.d`, `LK-JM-20.Alpha.d`, `CLK-ABCC-N.Sparc.d`, `CLK-ABCC-10N.d`, `Helsgaun-.1N.d`): http://dimacs.rutgers.edu/archive/Challenges/TSP/results.html
36. Ammann et al., tables 7 and 8: https://arxiv.org/pdf/2401.16149
37. TSPLIB FAQ, archived: http://web.archive.org/web/2026/http://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/TSPFAQ.html
