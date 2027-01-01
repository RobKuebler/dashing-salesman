# 28: Give back only the reading time in the path comparison

**What to build:** The 5,000-city runs of [ticket 22](22-compare-paths.md) give linkern and LKH back only the time for reading their input, as [ticket 24](24-compare-1-million.md) does. The rerun of 2027-01-01 also gave them time for work on the tour, which is solving.

**Blocked by:** 27 (done last, user, 2027-01-01)

**Status:** needs-triage

- [ ] The allowance contains only reading, measured per program.
- [ ] The affected 5,000-city runs and LKH's setting choice for that size are measured again, everything else is reused. Check OR-Tools for the same mistake.
- [ ] Measured with one benchmark at a time, every command with a memory limit.

## Comments

**2027-01-01:** Parse-only, linkern needs 0.8 s and got 1.07 to 1.27 s (0.3 to 0.5 s too much). LKH needs 1.3 s and got 2.22 s (0.9 s too much). The error favours linkern and LKH, and `solve` was ahead in those rows anyway. Unless this ticket is done first, the performance page states the extra time.
