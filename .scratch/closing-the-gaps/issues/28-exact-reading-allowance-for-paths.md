# 28: Give back only the reading time in the path comparison

**What to build:** The 5,000-city runs of [ticket 22](22-compare-paths.md) give linkern and LKH back only the time for reading their input, as [ticket 24](24-compare-1-million.md) does. The rerun of 2027-01-01 also gave them time for work on the tour, which is solving.

**Blocked by:** 27 (done last, user, 2027-01-01)

**Status:** resolved

- [x] The allowance contains only reading, measured per program.
- [x] The affected 5,000-city runs and LKH's setting choice for that size are measured again, everything else is reused. Check OR-Tools for the same mistake.
- [x] Measured with one benchmark at a time, every command with a memory limit.

## Answer

Done with [ticket 27](27-paths-10000.md), one method for both sizes: linkern and LKH are stopped as soon as they have read the matrix. With 5,000 cities linkern now gets 0.87 s (before 1.27) and LKH 1.3 s (before 2.22). OR-Tools had no such mistake: its clock starts right after it has taken in the matrix, so its runs are reused. `solve` is still behind in the same 3 cells only. [Results](../results/2026-12-31-paths.md).

## Comments

**2027-01-01:** Parse-only, linkern needs 0.8 s and got 1.07 to 1.27 s (0.3 to 0.5 s too much). LKH needs 1.3 s and got 2.22 s (0.9 s too much). The error favours linkern and LKH, and `solve` was ahead in those rows anyway. Unless this ticket is done first, the performance page states the extra time.
