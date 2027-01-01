# Performance and limits

In these tests, dashing-salesman found a tour as short as the best other solver's or shorter in most comparisons, most clearly with little time. It is not ahead everywhere: see [where other solvers are better](#where-other-solvers-are-better). The measurements are of the current main branch, which is newer than release 1.0.0.

In every benchmark table, **bold** marks the best result. All that tie for it are bold, and none is if all are equal. The last row counts how often each one was bold.

## What ran

All runs were on one laptop: Intel i5-10300H (four cores, eight threads), about 15 GB of RAM, and an NVIDIA GeForce GTX 1650 with 4 GB for cuOpt. One measurement ran at a time.

| Solver | Version | Cores used | Settings |
|---|---|---|---|
| dashing-salesman | main branch | all four | none picked: cities or a matrix and a time limit |
| [LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/) | 3.0.15, 2.0.12, 2.0.11 | all four | picked for the comparison, see below |
| [linkern](https://www.math.uwaterloo.ca/tsp/concorde.html) (Concorde) | 03.12.19 | four copies with different seeds, best tour counts | its time limit and as many kicks as fit |
| [fast-tsp](https://pypi.org/project/fast-tsp/) | 0.2.3 | four threads | its defaults |
| [OR-Tools](https://developers.google.com/optimization/routing) | 9.15 | one | guided local search |
| [GA-EAX](https://github.com/nagata-yuichi/GA-EAX) | GA_EAX_1.0, public code | four copies with different seeds | best population setting, picked afterwards |
| [cuOpt](https://github.com/NVIDIA/cuopt) | 26.10.1 | the GPU and all cores | time limit and one vehicle |

dashing-salesman ran with its defaults. Its built-in values were chosen during development, on generated instances. Several other solvers needed settings picked for them. Unless noted, a number is how many percent a tour is longer than a reference tour, as the median of three seeds or more. OR-Tools takes no seed and ran once everywhere. An LKH column without a version is 3.0.15, except in the first table and the one on short times, where it is the best of all setups.

## How close dashing-salesman comes

These are common public test instances. The reference is the shortest known published tour, except for E10k.0, C10k.0, E100k.0 and C100k.0, where it is the best tour LKH has found in our runs. A dash means not run.

| Instance | Time | dashing-salesman | LKH | linkern | fast-tsp |
|---|---:|---:|---:|---:|---:|
| pcb3038 (circuit board) | 1 s | **0.01** | 0.02 | 0.16 | 0.17 |
| pcb3038 (circuit board) | 10 s | **0.00** | **0.00** | 0.05 | 0.06 |
| pcb3038 (circuit board) | 60 s | **0.00** | **0.00** | 0.02 | **0.00** |
| fnl4461 (map) | 1 s | 0.04 | **0.02** | 0.15 | 0.23 |
| fnl4461 (map) | 10 s | **0.00** | **0.00** | 0.06 | 0.04 |
| fnl4461 (map) | 60 s | 0.01 | **0.00** | 0.04 | 0.01 |
| xmc10150 (integrated circuit) | 1 s | **0.14** | 0.49 | 0.66 | 0.43 |
| xmc10150 (integrated circuit) | 10 s | **0.02** | 0.08 | 0.33 | 0.18 |
| xmc10150 (integrated circuit) | 60 s | **0.01** | 0.02 | 0.23 | 0.12 |
| E10k.0 (uniform) | 1 s | **0.14** | 0.22 | 0.44 | 0.53 |
| E10k.0 (uniform) | 10 s | **0.02** | **0.02** | 0.17 | 0.14 |
| E10k.0 (uniform) | 60 s | **0.01** | **0.01** | 0.08 | 0.06 |
| C10k.0 (clustered) | 1 s | **0.25** | 3.81 | 2.12 | 6.98 |
| C10k.0 (clustered) | 10 s | **0.05** | 0.10 | 1.33 | 0.66 |
| C10k.0 (clustered) | 60 s | 0.04 | **0.01** | 1.09 | 0.57 |
| d18512 (map) | 10 s | **0.06** | 0.08 | 0.20 | 0.27 |
| d18512 (map) | 60 s | **0.01** | **0.01** | 0.11 | 0.08 |
| pla85900 (circuit board) | 10 s | **0.12** | 1.79 | 0.34 | - |
| pla85900 (circuit board) | 60 s | **0.09** | 0.20 | 0.20 | - |
| E100k.0 (uniform) | 10 s | **0.34** | 1.23 | 0.67 | - |
| E100k.0 (uniform) | 60 s | 0.33 | **0.17** | 0.28 | - |
| C100k.0 (clustered) | 10 s | **0.65** | 6.68 | 2.58 | - |
| C100k.0 (clustered) | 60 s | **0.50** | 1.10 | 1.30 | - |
| Rows won |  | 19 | 10 | 0 | 1 |

The LKH number is the best median of all setups tried for that cell, picked afterwards, which favours LKH. dashing-salesman and LKH 3.0.15 had to have a tour within 1.1 times the limit plus 1 s. fast-tsp, linkern and the older LKH runs had until twice the limit plus 5 s (fast-tsp longer), which favours them. fast-tsp takes whole distances up to 65,535, so larger ones were rounded for it, and building its matrix was not timed.

### How LKH was set up

We tried LKH 3.0.15 and 2.0.12 as four copies, as four copies whose tours were then merged, and as one LKH with four threads, each with and without its prices, and LKH 2.0.11 as four copies. One LKH with four threads and without prices did best overall. With prices, which is its default, it had no tour in time in any of these tests with 4,461 cities or more. Apart from 3.0.15 with four threads and 2.0.11, the setups were only compared on seven combinations of instance and time, so a better one may be missing elsewhere, which would be against LKH. Some of them, without prices unless noted:

| Instance | Time | 3.0.15, threads | 2.0.12, threads | 3.0.15, copies | 2.0.12, copies | 2.0.12, threads, with prices |
|---|---:|---:|---:|---:|---:|---:|
| pcb3038 | 1 s | 0.027 | **0.023** | 0.047 | 0.030 | no tour |
| pcb3038 | 10 s | **0.000** | **0.000** | **0.000** | **0.000** | 0.020 |
| fnl4461 | 10 s | **0.001** | **0.001** | 0.007 | 0.006 | no tour |
| E10k.0 | 10 s | **0.017** | **0.017** | 0.039 | 0.036 | no tour |
| E10k.0 | 60 s | **0.015** | **0.015** | 0.017 | 0.017 | no tour |
| C10k.0 | 10 s | **0.097** | **0.097** | 0.175 | 0.160 | no tour |
| E100k.0 | 60 s | 0.190 | **0.166** | 0.210 | 0.202 | no tour |
| Rows won |  | 5 | 7 | 1 | 1 | 0 |

## Short times

These are instances and time limits of [fast-tsp's own comparison](https://fast-tsp.readthedocs.io/en/latest/comparisons.html). The reference is the optimal tour. fast-tsp has the median of five seeds, dashing-salesman and LKH of three.

| Instance | Time | dashing-salesman | LKH | fast-tsp | OR-Tools |
|---|---:|---:|---:|---:|---:|
| pr1002 | 0.2 s | **0.00** | 0.08 | 0.21 | 19.41 |
| pcb3038 | 0.2 s | **0.09** | 0.47 | 0.36 | no tour |
| fnl4461 | 0.2 s | **0.50** | 0.54 | 0.55 | no tour |
| pcb3038 | 2 s | **0.00** | **0.00** | 0.15 | 21.92 |
| fnl4461 | 2 s | 0.03 | **0.01** | 0.08 | 24.11 |
| pcb3038 | 10 s | **0.00** | **0.00** | 0.06 | 15.45 |
| fnl4461 | 10 s | **0.00** | **0.00** | 0.04 | 18.97 |
| Rows won |  | 6 | 4 | 0 | 0 |

Differences of a few hundredths can be luck with so few seeds. An earlier run of dashing-salesman on fnl4461 at 0.2 s gave 0.28, so that number varies a lot.

## Paths

One uniform (E) and one clustered (C) instance of each size, three seeds. No optimum is known, so the reference is the best path any run found. `no path`: at least one seed had none within 1.1 times the limit plus 1 s. linkern and fast-tsp do not take paths, so they got an added city; so did LKH and OR-Tools with free ends. LKH ran as one program with four threads. With free ends, its candidates and prices were chosen per size and time on other instances. linkern got 0.9 times the limit as its own limit, as did LKH.

With 5,000 and 10,000 cities, reading the converted matrix was not charged: linkern got 0.87 and 3.26 s more, LKH (free ends) 1.3 and 5.2 s, and OR-Tools' clock started after it had the matrix. This favours those three. With 200 and 1,000 cities, reading counted against linkern and against LKH with free ends.

### Fixed ends

| Instance | Time | dashing-salesman | LKH | linkern | fast-tsp | OR-Tools |
|---|---:|---:|---:|---:|---:|---:|
| E200 | 0.2 s | **0.00** | **0.00** | **0.00** | **0.00** | 6.24 |
| E200 | 1 s | **0.00** | **0.00** | **0.00** | **0.00** | 4.15 |
| E1000 | 1 s | **0.00** | **0.00** | **0.00** | **0.00** | 14.22 |
| E1000 | 10 s | **0.00** | **0.00** | **0.00** | **0.00** | 7.05 |
| E5000 | 1 s | **0.08** | 0.12 | 0.32 | 0.26 | 24.76 |
| E5000 | 10 s | **0.02** | **0.02** | 0.17 | 0.04 | 20.91 |
| E5000 | 60 s | 0.02 | **0.00** | 0.10 | 0.04 | 18.37 |
| E10000 | 1 s | **0.13** | 0.22 | 0.38 | 0.42 | no path |
| E10000 | 10 s | **0.01** | 0.02 | 0.14 | 0.10 | 23.07 |
| E10000 | 60 s | **0.00** | 0.01 | 0.09 | 0.09 | 18.19 |
| C200 | 0.2 s | **0.00** | **0.00** | **0.00** | **0.00** | 5.40 |
| C200 | 1 s | **0.00** | **0.00** | **0.00** | **0.00** | 3.86 |
| C1000 | 1 s | 0.03 | 0.03 | 2.47 | **0.00** | 19.93 |
| C1000 | 10 s | 0.01 | 0.01 | 0.03 | **0.00** | 6.38 |
| C5000 | 1 s | **0.02** | 0.35 | 5.50 | 0.80 | 33.08 |
| C5000 | 10 s | **0.00** | **0.00** | 3.82 | 0.62 | 29.66 |
| C5000 | 60 s | **0.00** | **0.00** | 1.35 | **0.00** | 28.85 |
| C10000 | 1 s | **0.16** | 4.67 | 3.51 | 3.56 | no path |
| C10000 | 10 s | **0.01** | 0.05 | 2.80 | 1.28 | 33.60 |
| C10000 | 60 s | **0.00** | **0.00** | 2.58 | 0.76 | 29.00 |
| Rows won |  | 17 | 11 | 6 | 9 | 0 |

### Free ends

| Instance | Time | dashing-salesman | LKH | linkern | fast-tsp | OR-Tools |
|---|---:|---:|---:|---:|---:|---:|
| E200 | 0.2 s | **0.00** | **0.00** | **0.00** | **0.00** | 3.78 |
| E200 | 1 s | **0.00** | **0.00** | **0.00** | **0.00** | 2.12 |
| E1000 | 1 s | **0.00** | 0.02 | 0.11 | **0.00** | 19.90 |
| E1000 | 10 s | **0.00** | **0.00** | 0.02 | **0.00** | 9.13 |
| E5000 | 1 s | **0.08** | 12.07 | 0.98 | 0.59 | no path |
| E5000 | 10 s | **0.00** | 0.29 | 0.46 | 0.09 | 22.32 |
| E5000 | 60 s | **0.00** | 0.06 | 0.28 | 0.04 | 21.73 |
| E10000 | 1 s | **0.15** | no path | 1.29 | 1.82 | no path |
| E10000 | 10 s | **0.02** | 12.14 | 0.81 | 0.09 | 24.30 |
| E10000 | 60 s | **0.00** | 0.35 | 0.44 | 0.09 | 23.69 |
| C200 | 0.2 s | **0.00** | 0.13 | 0.02 | **0.00** | 5.61 |
| C200 | 1 s | **0.00** | **0.00** | **0.00** | **0.00** | 5.06 |
| C1000 | 1 s | **0.00** | 0.11 | 0.74 | **0.00** | 32.52 |
| C1000 | 10 s | **0.00** | 0.01 | 0.03 | **0.00** | 8.64 |
| C5000 | 1 s | **0.05** | 14.90 | 2.95 | 1.61 | no path |
| C5000 | 10 s | **0.00** | 5.04 | 1.40 | 0.12 | 27.00 |
| C5000 | 60 s | **0.00** | 0.09 | 0.52 | 0.12 | 26.61 |
| C10000 | 1 s | **0.29** | no path | 5.58 | 4.42 | no path |
| C10000 | 10 s | **0.00** | 17.07 | 2.62 | 0.31 | 27.84 |
| C10000 | 60 s | **0.00** | 2.40 | 1.33 | 0.14 | 27.79 |
| Rows won |  | 20 | 4 | 3 | 8 | 0 |

## Asymmetric matrices

Public instances (ftv170, rbg443) and generated ones of the types rtilt, disk, shop, super and stilt, which imitate practical problems such as reading a disk, scheduling jobs or moving a crane. The reference is the published optimum for ftv170 and rbg443, otherwise the best tour found: ftv170 2755, rbg443 2720, rtilt1000.20 29224170, disk1000.20 46662510, shop1000.20 1269796, super1000.20 5518, stilt1000.20 45917180. LKH's time includes reading the matrix; the clocks of dashing-salesman and fast-tsp, and linkern's own limit, start later, which is against LKH. linkern and fast-tsp got the matrix converted to a symmetric one of twice the size. LKH ran as one program with four threads, with settings chosen per size and time on other generated instances. A tour had to be there within 1.1 times the limit plus 1 s; `no tour`: none in time, or a converted solver's tour was not a valid one.

| Instance | Time | dashing-salesman | LKH | linkern | fast-tsp | OR-Tools |
|---|---:|---:|---:|---:|---:|---:|
| ftv170 | 1 s | **0.000** | **0.000** | **0.000** | **0.000** | 23.848 |
| ftv170 | 10 s | **0.000** | **0.000** | **0.000** | **0.000** | 13.358 |
| ftv170 | 60 s | **0.000** | **0.000** | **0.000** | **0.000** | 6.134 |
| rbg443 | 1 s | **0.000** | no tour | 0.294 | 0.110 | 16.287 |
| rbg443 | 10 s | **0.000** | **0.000** | 0.110 | 0.110 | 1.324 |
| rbg443 | 60 s | **0.000** | **0.000** | **0.000** | 0.147 | 0.588 |
| rtilt1000.20 | 1 s | **0.025** | 25.363 | no tour | 13.431 | 23.125 |
| rtilt1000.20 | 10 s | **0.025** | 0.226 | 160.270 | 2.841 | 12.325 |
| rtilt1000.20 | 60 s | **0.025** | 0.151 | 108.785 | 2.652 | 6.586 |
| disk1000.20 | 1 s | **0.000** | 1.570 | 18.131 | 2.557 | 121.464 |
| disk1000.20 | 10 s | **0.000** | 0.012 | 6.780 | 2.287 | 113.667 |
| disk1000.20 | 60 s | **0.000** | **0.000** | 4.185 | 2.060 | 74.127 |
| shop1000.20 | 1 s | **0.002** | 9.671 | 29.348 | 9.006 | 13.027 |
| shop1000.20 | 10 s | **0.001** | 0.095 | 26.879 | 10.505 | 12.671 |
| shop1000.20 | 60 s | **0.000** | **0.000** | 24.437 | 7.507 | 5.857 |
| super1000.20 | 1 s | **0.000** | 0.381 | 1.124 | 0.145 | 10.855 |
| super1000.20 | 10 s | **0.000** | 0.272 | 0.652 | 0.036 | 9.804 |
| super1000.20 | 60 s | **0.000** | **0.000** | 0.417 | **0.000** | 9.478 |
| stilt1000.20 | 1 s | **0.552** | 13.424 | 39.505 | 4.248 | 19.524 |
| stilt1000.20 | 10 s | 0.135 | **0.106** | 15.169 | 2.461 | 15.847 |
| stilt1000.20 | 60 s | 0.084 | **0.022** | 6.057 | 1.397 | 10.826 |
| Rows won |  | 19 | 10 | 4 | 4 | 0 |

## Road matrix of Germany

Driving times between 10,743 German municipalities, each at the point the [Federal Statistical Office](https://www.destatis.de/DE/Themen/Laender-Regionen/Regionales/Gemeindeverzeichnis/) gives as its centre. The times are whole seconds from [OSRM](https://project-osrm.org/) on the [Geofabrik extract](https://download.geofabrik.de/europe/germany.html) of OpenStreetMap from 1 January 2027 (ODbL), with its car profile. Nearly every pair differs a little between the two directions. Eight places without a road connection by car are left out: Helgoland, Juist, Langeoog, Spiekeroog, Wangerooge, Baltrum, Hiddensee and Gröde. All streets did not fit into 7 GB of memory, so the roads are those from motorways down to unclassified ones, plus all streets around ferry and car train terminals.

The solvers, their setup and the deadline of 1.1 times the limit plus 1 s are those of [asymmetric matrices](#asymmetric-matrices). Parsing the matrix file was not charged: dashing-salesman, LKH and linkern got 3, 12 and 17 s more. fast-tsp and OR-Tools got the finished matrix. LKH's settings were chosen on a second matrix, with every place moved by up to about 3 km, which is closer to the measured one than elsewhere and favours LKH. The reference is the best tour of all runs. `no tour`: none by the deadline; no run ran out of memory.

| Instance | Time | dashing-salesman | LKH | linkern | fast-tsp | OR-Tools |
|---|---:|---:|---:|---:|---:|---:|
| Germany | 1 s | **3.30** | no tour | no tour | 5.48 | no tour |
| Germany | 10 s | **0.81** | 1.08 | no tour | 3.70 | 22.06 |
| Germany | 60 s | **0.04** | 0.37 | 1.55 | 2.06 | 18.72 |
| Rows won |  | 3 | 0 | 0 | 0 | 0 |

At 1 s there is no time to prepare a matrix of this size, so dashing-salesman searches from each city's cheapest connections right away. Its numbers at 1 s were measured after the others. One of linkern's three runs at 60 s was cut off; it got a second run, with the stricter conversion, and that tour counts.

## 1 million cities

One uniform (E) and one clustered (C) instance, three seeds. The reference is the best tour of all runs. Reading the file was not charged to any solver. linkern and LKH got 0.9 times the limit as their own limit and were stopped at 1.1 times the limit plus 1 s. LKH ran as one program with four threads and without prices, linkern as four copies. LKH needed up to 3.8 GB of memory, dashing-salesman up to 1.4 GB, linkern 1.1 GB.

| Instance | Time | dashing-salesman | LKH 3.0.15 | LKH 2.0.12 | linkern |
|---|---:|---:|---:|---:|---:|
| E1000000.11 | 20 s | **2.059** | no tour | no tour | no tour |
| E1000000.11 | 50 s | **1.363** | no tour | no tour | no tour |
| E1000000.11 | 100 s | **0.583** | no tour | no tour | 0.736 |
| E1000000.11 | 200 s | **0.292** | no tour | no tour | 0.416 |
| E1000000.11 | 500 s | 0.112 | 0.011 | **0.001** | 0.167 |
| C1000000.11 | 20 s | **6.768** | no tour | no tour | no tour |
| C1000000.11 | 50 s | **2.531** | no tour | no tour | no tour |
| C1000000.11 | 100 s | **0.868** | no tour | no tour | 2.450 |
| C1000000.11 | 200 s | **0.707** | no tour | no tour | 1.633 |
| C1000000.11 | 500 s | **0.062** | 0.472 | 0.405 | 0.881 |
| Rows won |  | 9 | 0 | 1 | 0 |

## GA-EAX and cuOpt

These two were only compared on round trips with cities given as coordinates.

**GA-EAX** is very good given time. With one seed only, and its best population setting picked afterwards (`no tour`: none within the limit):

| Instance | Time | dashing-salesman | GA-EAX |
|---|---:|---:|---:|
| pcb3038 | 1 s | **0.004** | 3.015 |
| pcb3038 | 10 s | **0.004** | 0.033 |
| pcb3038 | 60 s | 0.004 | **0.000** |
| pcb3038 | 300 s | 0.004 | **0.000** |
| fnl4461 | 1 s | **0.047** | no tour |
| fnl4461 | 10 s | **0.003** | 0.211 |
| fnl4461 | 60 s | **0.004** | 0.064 |
| fnl4461 | 300 s | 0.002 | **0.000** |
| xmc10150 | 1 s | **0.137** | no tour |
| xmc10150 | 10 s | **0.025** | 3.357 |
| xmc10150 | 60 s | **0.011** | 0.123 |
| xmc10150 | 300 s | 0.007 | **0.004** |
| E10k.0 | 1 s | **0.147** | no tour |
| E10k.0 | 10 s | **0.018** | 5.489 |
| E10k.0 | 60 s | **0.008** | 0.195 |
| E10k.0 | 300 s | **0.006** | 0.067 |
| C10k.0 | 1 s | **0.271** | no tour |
| C10k.0 | 10 s | **0.018** | 46.451 |
| C10k.0 | 60 s | **0.015** | 3.463 |
| C10k.0 | 300 s | **0.003** | 0.067 |
| d18512 | 1 s | **0.259** | no tour |
| d18512 | 10 s | **0.056** | no tour |
| d18512 | 60 s | **0.008** | 3.229 |
| d18512 | 300 s | **0.007** | 0.073 |
| pla85900 | 10 s | **0.125** | no tour |
| pla85900 | 60 s | **0.073** | no tour |
| pla85900 | 300 s | **0.005** | no tour |
| E100k.0 | 10 s | **0.324** | no tour |
| E100k.0 | 60 s | **0.318** | no tour |
| E100k.0 | 300 s | **0.071** | no tour |
| C100k.0 | 10 s | **0.520** | no tour |
| C100k.0 | 60 s | **0.503** | no tour |
| C100k.0 | 300 s | **0.034** | no tour |
| Rows won |  | 29 | 4 |

Its preparation takes long, and four copies of its normal version did not fit into the free memory from 18,512 cities on, where its slower low-memory version ran. Its time included reading the file, that of dashing-salesman did not. It only reads coordinates.

**cuOpt** got the finished distance matrix, and building it was not timed. At 1 to 60 s it was 0.00 to 0.21% above the best known tour on 52 and 200 cities. It needed 60 s for 0.14% on 442 cities, and 300 s for 0.24% on 1,002. From 3,038 cities, its tours were about 40 times too long or there was none, and at 10,000 cities every run failed to allocate memory. The long tours most likely come from a limit of the small card, which we read from cuOpt's code but did not observe. Which memory ran out is not known. A larger card would very likely change these results. cuOpt offers no other settings to pick, and the run was stopped before all sizes were done.

## Cores

`solve` uses all physical cores by default, for every kind of input. **If you run several `solve` calls at the same time,** one per core for example, pass `threads=1`. Otherwise they take the cores away from each other. [What the cores do](solve/index.md#all-cores-at-once) does not depend on the instance.

LKH also has a threaded version, used above. linkern has no parallel mode, and GA-EAX and OR-Tools ran on one core per copy.

More cores help most if there is little time. These are the averages over seven generated instances with 1,000 to 10,000 cities, one seed each, measured shortly before the final code. "Excess" is how much longer the tours were:

| Time per city | Excess with 1 core instead of 4 | Excess of fast-tsp, both on 1 core |
|---:|---:|---:|
| 0.1 ms | 0.25% | 1.59% |
| 0.3 ms | 0.06% | 1.49% |
| 1 ms | 0.02% | 0.33% |
| 3 ms | 0.01% | 0.11% |

Most of the lead over fast-tsp comes from clustered cities. On uniform ones it is much smaller.

## Where other solvers are better

- **LKH** was ahead on fnl4461 at 1 s and more (by 0.03 points or less, which at 10 s and more shows as a tie), on C10k.0 at 60 s (0.01 against 0.04), on E100k.0 at 60 s (0.17 against 0.33), on 1 million uniform cities at 500 s (0.001 against 0.11), on the crane matrix (stilt) at 10 and 60 s (0.02 against 0.08 at 60 s), and on the path through 5,000 uniform cities with fixed ends at 60 s (0.00 against 0.02). It was also ahead by less than 0.003 points in a few places that show as ties. Given a lot of time, it is hard to beat.
- **GA-EAX** was ahead on pcb3038 at 60 s, and on pcb3038, fnl4461 and xmc10150 at 300 s, by at most 0.004 points.
- **linkern** was ahead on E100k.0 at 60 s (0.28 against 0.33).
- **fast-tsp** was ahead on the path through 1,000 clustered cities with fixed ends (by 0.03 points at 1 s and 0.01 at 10 s). On generated instances with 1,000 to 10,000 cities, it was ahead in 1 of 35 cases on four cores: 1,000 cities with 0.05 s (two seeds, measured shortly before the final code).
- **[Concorde](https://www.math.uwaterloo.ca/tsp/concorde.html)** proves far larger symmetric instances optimal. `solve_exact` is no match for it.

## Known limits

- **Clustered cities** can trap the search into visiting the clusters in a poor order, most of all with a fixed start. Another seed often does not help.
- **Tiny clusters far apart with very little time:** with 0.05 ms per city, 7 of 20 such instances with 600 cities ended in a poor route between the clusters. With 0.2 ms on four cores, or 0.5 ms on one, none did.
- **Large matrices with a few seconds:** on the road matrix of Germany, 3.4 s gave a longer tour than 1 s (about 8% above the best against 3%), because only then is there time to start preparing the matrix, but not enough to search afterwards.
- **Distances from coordinates:** only the three metrics in the [guide](guide.md#coordinates-or-a-matrix). For any other, pass a matrix.
- **Not there:** time windows, several vehicles, passing a tour to `solve`, progress callbacks and city labels.
