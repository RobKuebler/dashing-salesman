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
- The run takes about 2.5 hours.

**Before measuring:** rebase on `main` and take ticket 19's LKH setup (`rivals.command`, and `LKH_COPIES` in `asymmetric.py`). Then, from `.scratch/closing-the-gaps/`:

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 cargo build --release --manifest-path lib-run/Cargo.toml
```

The script takes the three benchmark locks itself, so no `flock` around it. It goes on after a stop.

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python asymmetric.py results/2026-12-31-asymmetric.jsonl > results/2026-12-31-asymmetric.md
```
