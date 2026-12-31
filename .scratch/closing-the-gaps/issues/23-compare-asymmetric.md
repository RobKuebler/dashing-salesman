# 23: Compare asymmetric matrices with other solvers

**What to build:** Asymmetric matrices, `solve` against LKH and any other solver that accepts them (or through the standard conversion to a symmetric instance, if that helps the other solver).

**Blocked by:** 19

**Status:** ready-for-agent

- [ ] Public instances and the generated types that are already on the performance page.
- [ ] Current version of `solve` (the public numbers there are from an earlier one, on one core).
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31, phase 1:** [asymmetric.py](../asymmetric.py) is ready, nothing is measured yet.

- Instances: ftv170, rbg443, rtilt, disk, shop, super and stilt (the crane of the performance page), the last five with 1,000 cities. Budgets 1, 10 and 60 s, three seeds.
- Solvers: `solve` (current code, four cores), LKH (the matrix as it is), linkern and fast-tsp (converted to 2,000 symmetric cities), OR-Tools (one core, once).
- Left out: cuOpt and GA-EAX. The user chose on 2026-12-31 to remove both from the comparisons; they may still be mentioned with their problems. Here: GA-EAX only reads coordinates. cuOpt takes asymmetric matrices and ran in a small run, needing about 6 s of process time for a 1 s limit; its tours there were 15% (stilt) and 76% (disk) above the best found.
- A solver without a tour within twice the budget plus 5 s shows as "no tour" and is not tried again.
- For the performance page (ticket 26): LKH's time includes reading the file and preprocessing. linkern's `-t` and the clock of `solve` and fast-tsp start later.

- Checked by small runs, not measurements: every remaining solver gave a valid tour on at least one instance. LKH wrote no tour at 1 s on stilt and disk (preparation alone took about 4.5 s).
- The conversion penalises a broken city pair only slightly. A stronger penalty made linkern's tours 3 to 6% longer at 10 s. The price: at 1 s some linkern copies return no valid tour.

**2027-01-01, phase 2:** ticket 19's LKH (3.0.15, `THREADS = 4`, `RUNS = 4`), with ticket 22's matrix settings chosen on generated instances of seed 21 that are not measured (`results/asymmetric23-lkh-settings.jsonl`). "In time" is now ticket 19's rule, 1.1 times the limit plus 1 s, and linkern gets `-t` at 90%. About 3.5 hours, after building `lib-run`:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python asymmetric.py results/asymmetric23.jsonl > results/2027-01-01-asymmetric.md
```
