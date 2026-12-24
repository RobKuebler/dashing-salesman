# Decide on tests and quick benchmarks

Type: grilling
Status: resolved
Blocked by: 19
Map: ../map.md

## Answer

Decided with the user on 2026-12-24, all as recommended:

1. **The prototypes' checks become the package's normal tests,** with the gaps under "What has no test" filled and a limit on how often the search may miss the optimum on small instances. The comparison with the two-level list goes.
2. **These tests run on GitHub on every push,** in at most 5 minutes, with fixed seeds. A version with many more instances runs by hand before a release. No speed is measured on GitHub.
3. **Python tests run against the finished wheels on all four platforms** before each release, and on Linux x86-64 alone on every push.
4. **A quick benchmark compares the new version with the last release** side by side on the user's machine and warns from 10% slower, as described in round 1. It never blocks a release.
5. **A release must show that several cores help:** E100k.0 and pla85900, 10 s, three seeds, median excess lower with 4 threads than with 1.

6. **A test on small instances fails** when the search misses the optimum more than twice as often as when the test was written, or any tour is more than 5% too long. At least 1 miss in 100 cases is always allowed.

The asymmetric release gate was decided in [ticket 27](27-asymmetric-gate.md).

## Question

Which automated tests does the package have, and which quick benchmarks catch slowdowns between releases?

The release check itself is ticket 11. Repeatable runs use the core's fixed-kicks mode (ticket 10).

## Facts

Read from the tickets and the prototype code on 2026-12-23; nothing was run.

**What is checked today.** Only commands inside the prototypes, started by hand. There are no `cargo test` tests, no Python tests and nothing on GitHub Actions.

| Command | What it checks | Time |
|---|---|---|
| Core `selftest` | Coordinates, 3 to 199 cities, plus converted matrices: every move and undo rescored, array and two-level list give the same tour. Never compared with an optimum | about 1.5 min in four parts (ticket 14) |
| Core `asymtest` | Asymmetric round trips, all searches including `mix`: 8 to 11 cities against dynamic programming, 60 cities for valid moves only | part of the above |
| Core `pathtest` | All four endpoint modes, coordinates and matrices: 12 to 14 cities against dynamic programming, 60 to 99 for valid moves only | about 80 s (log of ticket 26) |
| Exact `selftest` | 14 kinds of matrix, up to 14 cities, against dynamic programming; paths up to 11 | 5 s in ticket 08; it has grown since, and the last log spans about 5 min |
| Lower bound `selftest` | 24,000 bounds, up to 10 cities, never above the optimum in any endpoint mode; the check of all pairs on 1,500 instances; 10 published instances | under 1 min for each of three parts |

- Core `selftest` stops with "undo record too small" unless built with tiny blocks. The cause is the two-level list, which version one does not have.
- `asymtest` and `pathtest` print how often the optimum was missed, but do not fail because of it. A search that got much worse on small instances would pass.

**Already decided:** named heuristics are tested against corrected copies of your notebook functions, and by brute force on tiny instances (ticket 12). Dynamic programming and exact solve test each other (ticket 16). Tickets 11, 14, 16 and 18 set release gates; ticket 11's takes over 3.5 hours and is never automatic. [Ticket 27](27-asymmetric-gate.md) asks whether the asymmetric gate changes.

**What has no test**

- Several threads: no self-test uses them, and all release checks use one core, although the default is all physical cores (ticket 19).
- The six named heuristics as decided in ticket 12, and dynamic programming that returns the order of a path.
- The Python side: input checks, error messages, Ctrl-C, the wheels.
- The "rounded up" metric in the core search, and coordinates in the exact solve.
- All cities in one place: made the search hang until ticket 17, tried by hand only.

**Slowdowns**

- Tickets 14, 17, 20 and 26 already compared an old and a new version side by side with a fixed number of kicks (`speed.py`, Git-ignored). With the same tour, any difference is pure speed.
- The old version alone varied by about 8% between runs. The fastest of three runs differed by at most 4% where no slowdown was expected.
- Fixed kicks alone do not make a run repeatable: the number of price rounds and the tenth of the time for trying both searches also depend on the clock. The fixed-kicks mode has to fix those too.

## Round 1

1. **Should the prototypes' checks become the package's normal tests, with the gaps above filled?** That means: small random instances compared with dynamic programming in all endpoint modes, every move rescored, and no lower bound above the optimum. New are the items under "What has no test", and a limit on how often the search may miss the optimum on small instances. The comparison with the two-level list goes.
   *Recommendation: yes.*

2. **Should these tests run automatically on GitHub for every push, in at most 5 minutes?** Random instances use fixed seeds, so a failure can be repeated. The same tests with many more instances run by hand before a release. No speed is measured on GitHub, because its shared machines are probably too uneven for that.
   *Recommendation: yes.*

3. **Should the Python tests run against the finished wheels on all four platforms, before each release?** They install the wheel as a user would and check inputs, errors, tiny instances, Ctrl-C and one short solve per method. That covers Linux x86-64 and ARM64, macOS ARM64 and Windows, with both wheels each (ticket 04).
   *Recommendation: yes. On every push, Linux x86-64 alone is enough.*

4. **Should the quick benchmark compare the new version with the last release, side by side on your machine, and warn from 10% slower?**
   - Started by hand, before a release or after changes to the search. Fastest of three runs, one core, fixed kicks, about 5 minutes (estimated).
   - Cases: uniform and clustered cities, a symmetric matrix, an asymmetric one that tries both searches, `lower_bound` at 100,000 cities, and one exact solve that finishes. Peak memory is recorded too.
   - It only warns; blocking a release stays with the gates. If the search was changed on purpose, the tours differ, so it compares time per kick, and quality is left to ticket 11.

   *Recommendation: yes. Below 10%, false alarms become likely.*

5. **Should a release also have to show that several cores help?** E100k.0 and pla85900, 10 s, three seeds, 1 against 4 threads: the median excess with 4 threads must be lower. About 2 minutes. The prototype got 0.31% instead of 0.43%, and 0.53% instead of 0.88% (ticket 19, two seeds). Otherwise nothing checks the default setting.
   *Recommendation: yes.*

## Round 2

6. **Should a test fail when the search misses the optimum more than twice as often as when the test was written, or any tour is more than 5% too long?** At least 1 miss in 100 cases is always allowed. With fixed seeds and kicks the count only changes when the code changes. For comparison, ticket 20's and 26's trying both missed 3% of 15 to 60 cities at 0.1 s, the worst tour 2.8% too long.
   *Recommendation: yes.*
