# 06: EAX as an option for long runs

**Spec:** [spec.md](../spec.md). Reasons: [research on newer heuristics](../research.md#newer-heuristics).

**Question:** Does combining several of our own tours with edge assembly crossover (EAX) give clearly shorter tours when the user has minutes instead of seconds?

**What to build:** A prototype in `tsp-solver/prototype-core-search/`, 400 to 600 lines, for symmetric round trips. Our search makes the first tours, EAX combines them, and the best tour so far is always kept.

**Blocked by:** 02, 03

**Status:** resolved

- [x] The original paper (Nagata and Kobayashi, 2013) is read. That happened only after the build, on 2026-12-28. Published papers only, no source code.
- [x] The first tours differ enough. All our runs start from the same greedy tour, which already hurt when we tried to merge tours, so they need different starts.
- [x] Measured at 1, 5 and 10 minutes against our plain search with the same total time, one core, on fresh generated instances (uniform, clustered, circuit) with 3,000 and 10,000 cities. Then once against LKH on pcb3038, fnl4461 and xmc10150.
- [x] **Dropped** if it does not at least halve the excess of the plain search after 10 minutes at 3,000 to 5,000 cities. If it only fails at 10,000, the option gets a size limit.
- [x] The report names the shortest budget at which it pays off, by size.
- [x] With these numbers the user decides how it is switched on, and what happens with asymmetric instances, paths and several cores.

## Comments

**2026-12-26, opened.** The user wants the library to be fast and good by default, and always to have the option to go the extra mile. So EAX is **never on by default**, whatever the numbers say. It waits for tickets 02 and 03, because better tours from the plain search change both its start and what it has to beat.

**2026-12-27, code ready, nothing measured.** `--eax 1` in `tsp-solver/prototype-core-search/` (`src/eax.rs`), off by default. The numbers below come from single trial runs of up to 30 s and only show that it works.

### Sources

The 2013 paper of Nagata and Kobayashi is behind a paywall, its supplement too, so **that box stays open**. No source code was read. Used instead:

| Paper | What it gives |
|---|---|
| Honda, Nagata, Ono, [A parallel GA with EAX for 100,000-city scale TSPs](https://math.uwaterloo.ca/tsp/data/art/tours/GA_tsp_art.pdf), CEC 2013 | AB-cycles, single strategy, generations, who gets replaced, entropy rule, 300 tours and 30 children |
| Zheng et al., [arXiv 2107.06870](https://arxiv.org/abs/2107.06870) | how subtours are merged, when a stage ends |
| Heins, Whitley, Kerschke, [arXiv 2505.00803](https://arxiv.org/abs/2505.00803) | second stage: AB-cycles that share cities, tabu search with 20 steps for few subtours |
| Zou, Hao, Wu, [arXiv 2403.14405](https://arxiv.org/abs/2403.14405) | block strategy: a centre and all AB-cycles that share a city with it |

The arXiv papers were read as extracts. None of them gives all rules of the original block strategy ("Block2"), so the second stage is our own version of it.

### Choices

- **First tours:** the first starts from the greedy tour like the plain search, all others from a random order (`--first nearest`: nearest neighbour from a random city). Our local search improves each, without kicks. They get at most half of the time.
- **Shared edges:** two of these tours have 75 to 76% of their edges in common, on uniform and clustered cities, pcb3038 and with 3,000 or 10,000 cities, and 79% on a circuit with 10,000. With `--first nearest` it is 80%, and the one trial run with it ended with a longer tour. That random starts differ enough shows on pcb3038, where the crossover reached the known optimum.
- **Population (`--pop`):** 300 as in the papers, less if the time is short: budget / (50 microseconds x cities), at least 20. That is 300 for 3,000 cities from 45 s and for 10,000 from 150 s, and 120 for 10,000 cities at 60 s.
- **Children (`--kids`):** 30 per pair, as in the papers. A child that gains nothing before its subtours are merged is given up at once. That is not in the papers.
- **Stage 1, single strategy:** a child gets one random AB-cycle of its pair.
- **Stage 2, block strategy** (`--stages 1` leaves it out): a random AB-cycle and all that share a city with it. A tabu search of up to 20 steps then adds or drops single ones until one tour or few subtours are left. Each step compares 10 random changes, and a change stays for 5 steps. Those two numbers are our own.
- **Merging:** the smallest subtour first, by the cheapest exchange of two edges with a city among the search's 8 candidates (the papers use the 10 nearest). If there is none, the child is dropped. That never happened in the trial runs (`unmerged: 0`).
- **Diversity:** the child with the largest gain per lost entropy of the edges replaces its first parent, and only if it is shorter. So no tour ever gets longer, and the best one is always kept.
- **Stop:** a stage ends when the best tour has not improved for 50 generations (1500 / children) or a tenth of the stage's generations, if that is more. The run ends after stage 2, when all tours are the same, or when the time is up. **It does not start again, so it often ends long before the budget.**
- **Memory:** 145 MB at 10,000 cities with 116 tours, nearly all of it for the local search from a random order. With `--first nearest`, 300 tours need 40 MB in total, so 300 random ones should stay below 200 MB.

`--hoptemp 4` gives the plain search the library's temperature for route kicks from ticket 01. EAX makes no kicks and ignores it.

### Commands

```bash
W=/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work
P=/home/robert/Projects/dashing-salesman/.claude/worktrees/gaps-t02-t03-search-f443a1/.scratch/tsp-solver/prototype-core-search/target/release/proto
```

```bash
proto() {
  local f=$1 t=$2 s=$3 temp=$4; shift 4
  flock /home/robert/.cache/dashing-salesman-build.lock taskset -c 2 prlimit --as=1500000000 $P $f --budget $t --seed $s --out ${OUT:-/dev/null} \
    --cand 8 --quad 2 --breadth 8,8,3 --kick walk --steps 10 --temp $temp --aim 8 --runs 1 --ascent 100 --step 1 --decay 0.01 --hop 0.6 --repair 0 "$@"
}
```

Fresh instances, seeds 31 to 33, run from `.scratch/tsp-solver/bench`, with DIR as you like:

```bash
for N in 3000 10000; do for I in 31 32 33; do $W/codes/portgen $N $I > $DIR/E$N.$I.tsp; $W/codes/portcgen $N $I > $DIR/C$N.$I.tsp; python circuit.py $N $I grid > $DIR/G$N.$I.tsp; done; done
```

**Plain search**, once per budget, because it cools down over the whole budget. TEMP is 0.1 per millisecond per city, at most 1. That is 0.6 for 10,000 cities at 60 s, and 1 for all others:

```bash
for N in 3000 10000; do for K in E C G; do for I in 31 32 33; do for S in 1 2; do for T in 60 300 600; do
  TEMP=1; [ $N$T = 1000060 ] && TEMP=0.6
  echo "plain $K$N.$I $T $S"; proto $DIR/$K$N.$I.tsp $T $S $TEMP --hoptemp 4
done; done; done; done; done 2>&1 | tee plain.log
```

**EAX**, one run for all three budgets:

```bash
for N in 3000 10000; do for K in E C G; do for I in 31 32 33; do for S in 1 2; do
  echo "eax $K$N.$I 600 $S"; proto $DIR/$K$N.$I.tsp 600 $S 1 --eax 1
done; done; done; done 2>&1 | tee eax.log
```

A mark shows what a run with this population has reached by then, and **a run with a smaller budget would take fewer tours** if that budget is below 45 s at 3,000 cities or 150 s at 10,000. So 10,000 cities need runs of their own at 60 s, and so does any budget below 45 s at 3,000 cities when looking for the shortest one that pays off:

```bash
for K in E C G; do for I in 31 32 33; do for S in 1 2; do
  echo "eax ${K}10000.$I 60 $S"; proto $DIR/${K}10000.$I.tsp 60 $S 1 --eax 1
done; done; done 2>&1 | tee eax60.log
```

At 3,000 cities EAX stops after about half a minute, so its result at 300 and 600 s is the one at 30 s. Whether a larger population makes use of more time (about two minutes for 1,000 tours):

```bash
for K in E C G; do for I in 31 32 33; do for S in 1 2; do
  echo "eax1000 ${K}3000.$I 600 $S"; proto $DIR/${K}3000.$I.tsp 600 $S 1 --eax 1 --pop 1000
done; done; done 2>&1 | tee eax1000.log
```

**Against LKH:** the same `proto` lines with `$W/inst/pcb3038.tsp`, `$W/inst/fnl4461.tsp` and `$W/inst/xmc10150.tsp`. LKH at 60 s is already in [results.md](../../tsp-solver/bench/results.md): 0.00, 0.00 and 0.05% excess in the median. For 600 s, from `.scratch/tsp-solver/bench` of the main checkout, where `work/` is:

```bash
for F in pcb3038 fnl4461 xmc10150; do flock /home/robert/.cache/dashing-salesman-build.lock work/venv/bin/python -c "import bench, json; print(json.dumps(bench.run('lkh-large', '$F', 600, 1)))"; done | tee lkh.log
```

### Reading the output

On stderr, for example:

```
eax start pop=300 shared=0.7599 t=3.947 stage=0 gen=0 best=40287934 avg=40732526.6
eax mark=10 t=10.000 stage=1 gen=78 best=39764415 avg=39889491.9
eax switch t=21.288 stage=1 gen=328 best=39670168 avg=39685009.3
eax end t=24.664 stage=2 gen=379 best=39670168 avg=39681021.1
n=3000 cost=39670168 wall=24.664 stopped: no better tour, pop: 300, children: 1262514, unmerged: 0
```

- **`mark=`** lines come at 1, 2, 5, 10, 20, 30, 60, 120, 300, 600, 1200 and 3600 s, as far as they lie within the budget. The time counts everything from the start of the program. If the run ended before, the later marks repeat its result, with the time at which it ended.
- **`stage=0`** means that the first tours are still being made.
- **Final cost:** `cost=` in the last line, as for the plain search.

**2026-12-27, measured: EAX passes, at 3,000 and at 10,000 cities.** One core, one run at a time, nine new instances per size (three uniform, three clustered, three circuits on a grid; seeds 501 to 503), one seed each. The plain search ran with `--hoptemp 4`. Mean excess in percent over the best tour of all runs, which is not proven optimal:

| Budget | 3,000: plain | 3,000: EAX | 10,000: plain | 10,000: EAX |
|---|---|---|---|---|
| 5 s | 0.077 | 0.068 | - | - |
| 10 s | 0.050 | 0.027 | - | - |
| 20 s | 0.053 | 0.009 | - | - |
| 30 s | - | - | 0.185 | 0.061 |
| 60 s | 0.050 | 0.002 | 0.082 | 0.007 |
| 300 s | 0.023 | 0.002 | 0.043 | 0.001 |
| 600 s | 0.034 | 0.002 | 0.090 | 0.001 |

- **The test:** the excess after 10 minutes had to be halved at 3,000 to 5,000 cities. It is about a fifteenth. EAX needs no size limit up to 10,000 cities; larger instances were not measured.
- **Shortest budget that pays off:** about 10 s for 3,000 cities (nearly halved, level at 5 s). For 10,000 cities 30 s, the shortest one measured, cuts the excess to a third.
- **It stops by itself** after 10 to 25 s at 3,000 cities and 84 to 168 s at 10,000. More time then changes nothing.
- **More tours:** with `--pop 1000`, 3,000 cities end within 0.001% of the best tour on all nine instances, after 33 to 128 s.
- **Memory:** 148 MB at 10,000 cities with 245 tours.

**Against LKH,** one run each with 600 s allowed, excess over the optimum or best known tour:

| Instance | Plain, 600 s | EAX | LKH, 600 s |
|---|---|---|---|
| pcb3038 | 0.000 | 0.000 (17 s) | 0.000 |
| fnl4461 | 0.013 | 0.008 (31 s) | 0.000 |
| xmc10150 | 0.085 | 0.021 (70 s) | 0.007 |

LKH stays slightly ahead on two of the three. EAX stops much earlier, but LKH's 60 s runs in [results.md](../../tsp-solver/bench/results.md) were already at 0.00, 0.00 and 0.05%. So on these three, the two are close at about one minute.

**Not covered:** the original paper (its box stays open), several seeds per instance, more than 10,000 cities, matrices, paths and several cores.

**For the user:** EAX is never the default, so what is left to decide is whether it goes into the library and how it is switched on. I recommend yes, as a switch on `solve`, for symmetric round trips on one core. Everything else would raise an error at first, instead of silently using the plain search.

**2026-12-27, the user asks why it should be off by default.** Counted over the same runs, EAX is shorter than the plain search in 5 of 9 cases at 5 s with 3,000 cities, 16 of 18 at 10 and 20 s, and 25 of 27 from 60 s on, where the other two are equal. With 10,000 cities it is shorter in 35 of 36, and 0.005% longer in one. So the new recommendation is no switch: `solve` picks EAX by itself for symmetric round trips given as coordinates, if there are at least about 3 ms per city. Before that, three things have to be measured: fewer than 3,000 cities, more than 10,000, and EAX on one core against the plain search on all cores, which `solve` uses by default from 10,000 cities on.

**2026-12-27, the user says "Build it".** Built on the branch `eax-in-solve`, not merged. `solve` combines tours (`dashing-salesman/src/crossover.rs`) for symmetric round trips given as coordinates, with 5 to 100,000 cities and at least 3 ms per city, on one core. Everything else is as before.

Different from the prototype:

- When the tours no longer get better, it starts again with the best one and new ones, because `solve` promises to use the whole budget. The number of tours then goes by the time that is left.
- The first tours really end after half of the time. A single tour from a random order takes over a second at 20,000 cities, and one that is not finished is dropped.
- It looks at the clock within a pair too. With 50,000 cities and very different tours, one pair took 10 s.

**Left:**

- [x] The night of measurements, `~/.cache/dashing-gaps/eax-night.sh` on the user's laptop: done, see below.
- Moved to [ticket 12](12-update-the-performance-table.md): the table in `docs/performance.md` was measured before combining. Its rows from pcb3038 to E10k.0 and C10k.0 need new runs at night, at 60 s, and pcb3038 also at 10 s.

**2026-12-28, measured at night.** [Results](../results/2026-12-28-eax.md), of the prototype and of the version built into `solve` on `eax-in-solve`. That branch is **not ready to merge**: at 31,623 cities it is 0.33 to 0.52% longer than the search on four cores, and at 100,000 cities it needs more than 9 GB. Up to 10,000 cities it is on average never longer. Nothing between 10,000 and 31,623 cities was measured. Left for the user: the size limit, or leaving the branch unmerged.

**2026-12-28, size limit set to 10,000 cities.** By the rule above (merged only where it is not worse), `solve` combines tours with 5 to 10,000 cities and at least 3 ms per city. That gives up what was not measured between 10,000 and 31,623 cities. The limit of 3 ms per city stays: the built version was on average never longer at that time per city. Raising the size limit needs runs between 10,000 and 31,623 cities. The built version was not measured between 3,000 and 10,000 cities either; the prototype at 5,000 was longer on clustered cities and circuits at 10 s (2 ms per city) and shorter at 20 s.

- Moved to ticket 09: paths and asymmetric instances do not combine tours yet; the user wants new features to cover them where possible.

**2026-12-28, merged into `main`** with that limit. The tests passed on GitHub.

**2026-12-28, both original papers read:** Nagata and Kobayashi 2013 ([doi](https://doi.org/10.1287/ijoc.1120.0506)), and Nagata 2007 on the fast single strategy (Japanese, Trans. JSAI 22(5), 542-552). The user has the PDFs; they stay out of the repo. The supplement of the 2013 paper was not read. For the authors' program code, see the next comment.

**Same as ours:** 300 tours and 30 children, one random AB-cycle per child in stage 1, only the first parent gets replaced and only by a shorter child, gain per lost entropy, smallest subtour merged first, and practically the same rule for ending a stage. The 2007 paper finds the subtours from the stretches between the cuts, as we do.

**Different:**

| | Paper | Ours |
|---|---|---|
| First tours | plain 2-opt; about 32% of the edges differ between two parents (usa13509) | local search with up to 4 edges; 21 to 25% differ |
| Stage 2 aims for | few cities where an edge of one parent meets an edge of the other (`#C`), so few long stretches of each parent | few subtours, counted exactly |
| Stage 2 centre | the largest AB-cycles, in descending order | random ones |
| Stage 2 start | the centre and a random choice of the smaller cycles that touch it | the centre and all that touch it |
| Stage 2 step | the best of all cycles, constant time each, from precomputed contact counts | the best of 10 random ones nearby, each a full exchange |
| Stage 2 end | 20 steps in a row without a better `#C` | 20 steps in total, or one tour |
| A changed cycle rests for | 0 to 10 steps, random | 5 steps |
| Merging looks at | the 10 nearest cities | the 8 candidates |
| Child without a gain before merging | not mentioned | given up |

**What this suggests, nothing measured:**

1. **Stage 2 should follow the paper.** The paper is at 0.0000% on fnl4461 and 0.0007% on xmc10150 (averages of 10 runs), we at 0.008 and 0.021% (one run each). Its table 2 shows stage 2 with this strategy bringing fnl4461 from 0.0014 to 0. Its tabu search matters little below 25,000 cities, so the goal `#C` should be what counts.
2. **Stage 2 cannot be the whole gap:** on fnl4461, the paper's stage 1 alone is already better than our final result. Less different first tours are one suspect, so 2-opt starts are worth a run.
3. **The number of tours is probably wrong for large instances.** We assume 50 microseconds per tour and city at every size. In the 2007 paper, the time of a whole run grows with about the square of the number of cities (exponent 2.0 to 2.2), so the time per tour and city grows with the size. If that holds for us, 31,623 cities got about three times too many tours for their time, and stopped long before they were done. So the loss there may come from this rule and not from EAX. The same goes for the fixed 3 ms per city.
4. **Fewer children for short budgets:** with 10 instead of 30, the paper's tours get shorter faster at first, but end slightly longer.
5. **Lattices are a weak spot in the paper too** (pla7397, pla33810, pla85900): too many equally good tours for the population to agree on.

**2026-12-28, the authors' code read.** Nagata published it as [GA-EAX](https://github.com/nagata-yuichi/GA-EAX), with an MIT licence for the whole repository (2021). The README of 2012 inside it still says "for research use" and "reserves all rights". The user allowed taking ideas from it if the licence is permissive. Because of that old README we **copy no code** without asking the author, and write everything ourselves.

What it does that the paper does not say, or says less clearly ("Normal" version):

1. **No copies of the second parent.** A child counts only if its cost differs from the second parent's, or if it exchanges fewer than half of the edges in which the parents differ. **We have no such rule.** In stage 2, our blocks can turn the first parent into a copy of the second one, which wastes a tour of the population.
2. **Stage 2 only adds cycles that touch the block,** and compares all of them, plus dropping any but the centre. It keeps going after it finds a single tour, because it minimizes `#C`.
3. **Shared edges belong to cycles.** Stretches that both parents share next to a cycle count as part of it when contacts are counted. So two cycles joined by a shared stretch do touch. For us they do not.
4. **Children without a gain before merging are not given up.** All get merged and rated. How often that finds something is easy to count.
5. **Stage 1 stops looking for cycles once it has as many as children.** We always look for all.
6. **Merging** falls back to the 50 nearest cities, then to any city. We drop the child, which never happened in the trial runs.
7. **First tours** are plain 2-opt from random orders, as in the paper.
8. **It ends** when all tours cost nearly the same, even if they differ.
9. **Memory:** 5.3 GB at 25,000 cities, or 730 MB with a version that is 1.3 to 1.5 times slower.

**Next, for the prototype,** each as its own option: stage 2 as in the paper with points 1 to 3, 2-opt starts, a number of tours that fits large instances, and merging children without a gain (point 4).

**2026-12-28, the four changes are built into the prototype, not measured.** All are off by default, in `tsp-solver/prototype-core-search/`. The library is unchanged.

| Option | What it does |
|---|---|
| `--block2 1` | stage 2 as in the paper: few cities where edges of different parents meet, largest cycles first, shared stretches count, no copies of the second parent |
| `--breadth 8` | plain 2-opt for the first tours; this option existed already |
| `--grow 1` | above 10,000 cities, the time per tour and city grows with the size, so there are fewer tours: 67 instead of 200 for 30,000 cities and 300 s |
| `--keepall 1` | also merges children that gain nothing before that |
| `--list 1` | uses the two-level list for the first tours, which should make them faster on large instances |

- **Different from the paper:** a block may not end with 0 cities where edges of different parents meet, because that is always a full copy of the second parent. In small instances nearly every block ended there.
- **A changed cycle rests** for 1 to 10 steps, as in the authors' program. The paper says 0 to 10.
- **First impression only:** on nine uniform instances with 1,500 cities and 30 tours, `--block2 1` ended shorter than the old stage 2 on 6 and level on 3.
- **Correction to the comparison above:** at 31,623 cities the first tours may also have been too slow to reach the planned number in half of the time. The logs did not say. `measure.py` now keeps those lines (`eax start pop=`), and also whether stage 2 was reached (`eax switch`), `late` (children that only gained by merging) and `copies`.

**Night run,** 6 to 7.5 hours, when the user says so:

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/night.sh eax2`

It compares each change alone and all together with the old EAX: 1,000 to 10,000 cities, pcb3038, fnl4461 and xmc10150, and 30,000 cities also with the library on all cores. At 5,000 cities and 3 ms per city it includes the library too, which nobody has measured yet. If a block2 run has no `eax switch` line, it never reached stage 2 and says nothing about it. At 30,000 cities there are only two instances per kind.

**2026-12-29, the four changes are measured.** [Results](../results/2026-12-28-eax-changes.md). No run failed.

- **Take `--block2`:** never longer in 57 comparisons, shorter in 32. The gain is small on average (0.01% at 10,000 cities), but fnl4461 goes from 0.012 to 0.000% and xmc10150 from 0.021 to 0.007%.
- **Drop `--breadth 8` (2-opt starts) and `--keepall`:** the first is clearly longer from 3,000 cities on, the second gains nothing reliable and costs time.
- **`--grow --list` is promising for larger instances:** at 30,000 cities and 10 ms per city, EAX on one core is 0.05% shorter than the library on four cores (5 of 6 instances). At 3 ms per city it is 0.24% longer. So the size limit of 10,000 cities stays until sizes between 10,000 and 30,000 are measured.

**Left for the user:** whether `block2` goes into the library.

**2026-12-29, the user says "Build block2".** It replaces the old stage 2 in `solve` (`dashing-salesman/src/crossover.rs`), and nothing else changed: no 2-opt starts, no `--keepall`, no `--grow`, same limits.

- **Checked with a fixed amount of work,** old against new from the same 40 tours after the same stage 1: 1,000 and 2,500 cities, uniform and clustered, four seeds each. Shorter in 5 of 16, equal in 11, never longer, on average 0.003%. Stage 2 took 1.2 s in total instead of 2.5 s.
- **Not measured:** the whole `solve` with a time budget against the version before.
- `the_first_tours_leave_time_to_combine_them` fails on the user's laptop, before this change too (3.6 to 4.9 s instead of 0.8 s, in a debug build). The likely reason is the undo log of the first tours, see ticket 11. Not looked into.

**2026-12-29, the user decides:** no night run of the new `solve` against the one before.

**2026-12-29, closed by the user.** EAX is in `solve`, with the second stage from the paper. What was left is in tickets 09 and 12.
