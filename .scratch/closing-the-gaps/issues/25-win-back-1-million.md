# 25: Win back the loss at 1 million cities

**What to build:** With 1 million cities and less than 0.1 ms per city, `solve` returns tours at least as short as before ticket 17 (it lost 0.16% to 1.89% on two instances, at 20 s and 60 s).

**Blocked by:** 18

**Status:** ready-for-agent

- [ ] First log where the time goes at this size, and check what ticket 18 already won back.
- [ ] Against the version before ticket 17 (the parent of commit `4b9f640`): uniform and clustered at 1 million cities are no longer.
- [ ] Below 100,000 cities nothing gets worse, by the rule of ticket 18.
- [ ] Built test-first and reviewed before merging.
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2027-01-01, user:** "really make sure to not make smaller instances worse again. I enjoy the lead that we have there." The fix should act only at the large size where possible, so that smaller instances run the same code as before. Smaller sizes are measured against `main` anyway, including between 100,000 and 1 million cities. If any of them gets longer beyond seed noise, the fix is not merged.
