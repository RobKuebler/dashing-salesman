# 24: Quick benchmark

**Spec:** [section 11](../../tsp-solver/spec.md), "Quick benchmark". Reasons: design ticket [22](../../tsp-solver/issues/22-tests-benchmarks.md).

**What to build:** One command compares the speed and peak memory of two versions side by side in about 5 minutes and warns about slowdowns. Before the first release there is no older version, so it takes any two builds.

**Blocked by:** 18, 21

**Status:** ready-for-agent

- [ ] It covers the six cases in section 11: uniform and clustered cities, a symmetric matrix, an asymmetric matrix that tries both searches, `lower_bound` at 100,000 cities, and one exact solve that finishes.
- [ ] It uses one core, fixed kicks and the fastest of three runs, alternating between the two versions.
- [ ] It can reach the fixed-kicks mode without making it part of the public API.
- [ ] It warns from 10% slower per kick, or per run where there are no kicks, and never reports failure because of speed.
- [ ] Peak memory is recorded for every case.
- [ ] Comparing a build with itself gives no warning, and a build slowed down on purpose gives one.
- [ ] It refuses to start while another benchmark is running.
