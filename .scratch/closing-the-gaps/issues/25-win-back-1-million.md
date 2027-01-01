# 25: Win back the loss at 1 million cities

**What to build:** With 1 million cities and less than 0.1 ms per city, `solve` returns tours at least as short as before ticket 17 (it lost 0.16% to 1.89% on two instances, at 20 s and 60 s).

**Blocked by:** 18

**Status:** wontfix

- [ ] First log where the time goes at this size, and check what ticket 18 already won back.
- [ ] Against the version before ticket 17 (the parent of commit `4b9f640`): uniform and clustered at 1 million cities are no longer.
- [ ] Below 100,000 cities nothing gets worse, by the rule of ticket 18.
- [ ] Built test-first and reviewed before merging.
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2027-01-01, user:** "really make sure to not make smaller instances worse again. I enjoy the lead that we have there." The fix should act only at the large size where possible, so that smaller instances run the same code as before. Smaller sizes are measured against `main` anyway, including between 100,000 and 1 million cities. If any of them gets longer beyond seed noise, the fix is not merged.

**2027-01-01, stopped by the user:** "Ok let's stop 25, i think it won't matter much". Nothing is merged. The measurement is unfinished.

- **The fix:** from 500,000 cities on, with coordinates and several threads, `solve` searches in pieces again after the first local search (the code from before ticket 17), instead of making and combining tours. Smaller instances and matrices run the same path as before. About 360 changed lines outside the tests and 520 lines of tests.
- **Where it is:** local branch `claude/amazing-lichterman-9d97c2`, WIP commit `d8fbe44`, not pushed. The commits before it hold a temporary time log that would have to go. Its tests and clippy passed on this machine, the full test suite never ran.
- **Where the time goes at 1 million cities** (log, `main`, 20 and 60 s): the first tour is ready after 17 to 25 s. Kicks on the whole tour are slow then. At 60 s, E1000000.11 spent 12 s on 4 tours that were not finished, and C1000000.11 spent 21 s combining 5 tours, so no kicks followed.
- **Pieces against `main`**, length in percent, below 0 is shorter. One seed, four cores, 0.02 ms per city, forced to cut at every size:

| Cities | uniform | clustered |
|---|---|---|
| 100,000 | -0.60 | -0.95 |
| 200,000 | -0.53 | -1.96 |
| 500,000 | -0.54 | -1.99 |
| 1,000,000 | -0.17 | -1.95 |

  Also C1000000.11 after 60 s, one run: -1.46.
- **Not measured:** more time per city, other seeds, below 100,000 cities, against the version before ticket 17.
