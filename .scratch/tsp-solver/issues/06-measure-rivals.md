# Measure the rivals on this machine

Type: task
Status: resolved
Blocked by: 01
Map: ../map.md

## Question

What tour quality do the chosen rivals reach at fixed time budgets on this machine?

- Ask the user before installing anything.
- One core, pinned, repeated runs; watch for laptop throttling.
- Record scripts, versions and raw results so they can be rerun.

From ticket 01: fast-tsp must be one of the rivals. Include instances from 10,000 to 100,000 cities, where it publishes few or no results.

Rivals, settings and fairness rules: see the answer to ticket 01. Check whether linkern builds without a linear programming library.

From ticket 05: all solvers optimise the same rounded distances (`EUC_2D`, `CEIL_2D`), scored by our own scorer. Leave fast-tsp out where a distance exceeds 65,535 or its matrix does not fit in memory.

## Answer

Measured on 2026-12-22 on the dev laptop: 251 runs, one at a time, pinned to one core, at 4.2 to 4.5 GHz throughout. Full table: [results.md](../bench/results.md); raw data: [results.jsonl](../bench/results.jsonl); rerun with [setup.sh](../bench/setup.sh) and [bench.py](../bench/bench.py).

Median percent above the optimal (`*`: best known) tour. "LKH" is LKH-2.0.11 with Taillard and Helsgaun's settings for large instances. "-": not run, because distances exceed fast-tsp's limit or its matrix does not fit.

| Instance | Budget | LKH | linkern | fast-tsp |
|---|---|---|---|---|
| pcb3038 | 1 / 10 / 60 s | 0.09 / 0.01 / 0.00 | 0.27 / 0.07 / 0.02 | 0.28 / 0.07 / 0.00 |
| fnl4461 | 1 / 10 / 60 s | 0.05 / 0.01 / 0.00 | 0.21 / 0.10 / 0.07 | 0.37 / 0.06 / 0.05 |
| xmc10150 | 1 / 10 / 60 s | 1.63 / 0.10 / 0.05 | 0.67 / 0.37 / 0.27 | 0.61 / 0.17 / 0.10 |
| E10k.0* | 1 / 10 / 60 s | 1.29 / 0.09 / 0.02 | 0.49 / 0.23 / 0.14 | - |
| C10k.0* | 1 / 10 / 60 s | 8.44 / 0.48 / 0.13 | 2.19 / 1.37 / 1.26 | - |
| d18512 | 1 / 10 / 60 s | no tour / 0.13 / 0.06 | 0.52 / 0.18 / 0.11 | 1.40 / 0.41 / 0.09 |
| pla85900 | 10 / 60 / 300 s | 1.40 / 0.22 / 0.12 | 0.34 / 0.22 / 0.14 | - |
| E100k.0* | 10 / 60 / 300 s | 1.01 / 0.21 / 0.18 | 0.56 / 0.26 / 0.17 | - |
| C100k.0* | 10 / 60 / 300 s | 6.11 / 1.04 / 0.58 | 2.25 / 1.34 / 0.97 | - |

What this means:

- **LKH with large-instance settings is the rival to beat from 10 s at up to 18,512 cities:** the best median, or tied for it, on all six instances at 10 and 60 s. Ticket 01 expected fast-tsp to be the bar there.
- **linkern leads at short budgets on large instances:** at 1 s on E10k.0, C10k.0 and d18512, and at 10 s on all three instances above 85,000. At 60 s and more the two are close, except on clustered cities, where LKH is ahead.
- **Clustered cities are the hardest** for both, at every size. linkern hardly improves on C10k.0 after 10 s.
- **fast-tsp** is close to linkern at 3,000 to 5,000 cities and ahead of it on xmc10150 from 10 s. On d18512 it is behind at 1 and 10 s, and slightly ahead at 60 s.
- **LKH with default settings** returned no tour within 60 s on any instance from 10,000 cities, nor within 600 s on E100k.0. Where it did finish at 60 s (pcb3038, fnl4461) it was as good as the large-instance settings.
- **OR-Tools** was 13 to 18% above optimal on pcb3038 and fnl4461.
- **Asymmetric, 10 s:** LKH was within 0.01% on ftv170, rbg443, disk1000.20 and super1000.20 (but took up to 15.5 s), 0.95% above on rtilt1000.20, and returned no tour within 20 s on shop1000.20. OR-Tools was 1.3 to 114% above.
- **linkern builds without a linear programming library.**

Caveats:

- Three seeds, not the five suggested in ticket 01. One run only at 300 s and for OR-Tools, so differences of a few hundredths there mean little.
- fast-tsp and OR-Tools got their distance matrix for free; LKH and linkern read their input inside the measured time. Building the matrix took our Python code 0.2 s (pcb3038) to 6.4 s (d18512), recorded as `prep`.
- LKH and linkern were compiled for this CPU (`-march=native`); fast-tsp and OR-Tools are the published portable wheels.
- LKH overran its budget by up to 11% at 60 s; the `Wall s` column in results.md has the actual times.
- One OR-Tools setting was tried: cheapest-arc start with guided local search.
