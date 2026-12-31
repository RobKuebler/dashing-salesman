# 20: Compare with GA-EAX

**What to build:** `solve` against [GA-EAX](https://github.com/nagata-yuichi/GA-EAX) on the public instances. The public code has one thread, so four copies with different seeds run at once and the best tour counts.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Population and offspring settings are chosen in favour of GA-EAX for each time limit, not only its recommended 300 and 30, which may be too large to finish in time.
- [ ] The best tour found so far counts when the time is up. If the program only writes it at the end, change that and record the change.
- [ ] Short and long time limits, including longer than 60 s, where GA-EAX should be strong.
- [ ] The version for little memory is used where the normal one does not fit (about 5.3 GB at 25,000 cities).
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31:** GA-EAX is built in `.scratch/tsp-solver/bench/work/ga-eax/GA-EAX-main/GA_EAX_1.0/{Normal,Large}/jikken`.
