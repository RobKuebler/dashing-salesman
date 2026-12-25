# 24: Quick benchmark

**Spec:** [section 11](../../tsp-solver/spec.md), "Quick benchmark". Reasons: design ticket [22](../../tsp-solver/issues/22-tests-benchmarks.md).

**What to build:** One command compares the speed and peak memory of two versions side by side in about 5 minutes and warns about slowdowns. Before the first release there is no older version, so it takes any two builds.

**Blocked by:** 18, 21

**Status:** resolved

- [x] It covers the six cases in section 11: uniform and clustered cities, a symmetric matrix, an asymmetric matrix that tries both searches, `lower_bound` at 100,000 cities, and one exact solve that finishes.
- [x] It uses one core, fixed kicks and the fastest of three runs, alternating between the two versions.
- [x] It can reach the fixed-kicks mode without making it part of the public API.
- [x] It warns from 10% slower per kick, or per run where there are no kicks, and never reports failure because of speed.
- [x] Peak memory is recorded for every case.
- [x] Comparing a build with itself gives no warning, and a build slowed down on purpose gives one.
- [x] It refuses to start while another benchmark is running.

## Comments

**2026-12-24, script written.** `bench/quick_benchmark.py BEFORE AFTER` takes two commits. It adds `bench/quick_benchmark.rs` to the tests of both, so the fixed-kicks mode stays private. Its comparison is tested by `bench/test_quick_benchmark.py`. Only tried on tiny instances with debug builds. The open box needs a real run.

- **Instances:** read from `bench/work/` of the main checkout: E10k.0, C10k.0, E100k.0 and pr152 (exact solve).
- **Exact solve:** the first tour comes from fixed kicks, because `solve_exact()` takes it by the clock. That pr152 finishes in a few seconds is only known from the prototype (5 s). `--exact FILE` takes another instance. If it is not proven within 120 s, the table shows `inf` and a warning says so.
- **Lock:** the gate's two, its own and the older scripts' `bench/work/bench.lock`. The other measurement scripts in `bench/` take no lock, so it does not notice them.
- **Time:** the kick counts aim at 5 to 8 s per run. With 36 runs and two release builds, one comparison should take about 5 minutes. The slowed build adds about 2. Nothing was timed.

**To run tonight,** on an idle machine, from the main checkout with this merged into `main`. Two comparisons, about 12 minutes together.

A build with itself, which should give no warning:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 python3 .scratch/tsp-solver/bench/quick_benchmark.py main main
```

Make a slowed-down build: a commit on no branch with an empty loop of 500,000 rounds after every local kick. It touches neither the checkout nor the stash list:

```bash
git worktree add --detach ~/.cache/dashing-salesman-slow main
```

```bash
sed -i 's/^            self\.kick(random);$/&\n            for i in 0..500_000u32 { std::hint::black_box(i); }/' ~/.cache/dashing-salesman-slow/dashing-salesman/src/search.rs
```

```bash
slow=$(git -C ~/.cache/dashing-salesman-slow stash create) && git worktree remove --force ~/.cache/dashing-salesman-slow && echo "$slow"
```

Compare with it, which should warn for the four cases with kicks:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 python3 .scratch/tsp-solver/bench/quick_benchmark.py main "$slow"
```

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `quick-with-itself` and `quick-with-slowed`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet. The script no longer built, because ticket 19 gave `Choice::new` one more argument. That is fixed.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). A build against itself: no warning, all cases within 0.5%. Against the slowed build: warnings for all four cases with kicks (+45 to +378%), none for the lower bound and the exact solve.
