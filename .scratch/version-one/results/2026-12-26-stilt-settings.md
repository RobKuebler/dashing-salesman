# stilt1000: settings of the search without reversals, 2026-12-26

Tuned on generated instances only: `stiltgen 1000 SEED 2 1 4 1000000` with seeds 101 to 104 (the benchmark's is 20). Round trips of 10 s, seeds 1 to 5 on each, on one core, one run at a time, with the lock held so that nothing compiled. The load average at the start of each block was 1.3 to 2.3, so the machine was not fully idle. Percent against `cf7ca47`, mean ± standard error over the 20 pairs; positive is worse.

**The prototype** (`dc9f9aa`, `--mode mix`) is level with `cf7ca47`: `cf7ca47` +0.017 ± 0.080%, worse in 8 of 20. Per instance: -0.29, -0.13, +0.09 and +0.40%.

**One setting changed at a time**, in a throwaway build:

| Setting (now) | Tried | Against `cf7ca47` | Worse in |
|---|---|---|---|
| Starting temperature (0.1) | 0.05 | -0.011 ± 0.050% | 9 of 20 |
| | 0.2 | +0.066 ± 0.074% | 13 |
| Most cities in a kick (50) | 30 | +0.084 ± 0.064% | 13 |
| | 100 | +0.005 ± 0.061% | 9 |
| Candidates per city and direction (8) | 6 | +0.026 ± 0.057% | 12 |
| | 12 | +0.076 ± 0.060% | 10 |
| Breadth (5,5,3,3) | 5,3,3,3 | +0.078 ± 0.073% | 11 |
| | 5,8,3,3 | -0.020 ± 0.055% | 11 |
| Half of the kicks at the worst placed of 8 cities (no) | yes | +0.012 ± 0.058% | 12 |
| Time of each trial of the two searches (a tenth) | a twentieth | +0.020 ± 0.042% | 7 |

Nothing gains by more than its standard error, so nothing was changed.

**Prices everywhere, on generated instances.** The rule that leaves the prices out (ticket 20, first comment of 2026-12-26) was chosen from runs on the benchmark's stilt1000.20, which is not for tuning. So it was checked on the four generated instances: with prices everywhere, as before the fix, against `cf7ca47`, the tours are +0.112 ± 0.060% worse, in 14 of 20 runs. The generated instances alone lead to the same rule.
