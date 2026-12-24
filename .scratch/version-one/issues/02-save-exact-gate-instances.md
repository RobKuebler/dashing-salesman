# 02: Save the exact gate's instances

**Spec:** [section 11](../../tsp-solver/spec.md), "Work on the benchmark scripts". Background: design tickets [16](../../tsp-solver/issues/16-exact-speed.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** Anyone with a fresh clone can recreate the 143 instances of the exact gate and look up their reference costs. Today the list, the generator commands and the references exist only in the Git-ignored `bench/work/` on one machine.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] The list of the 143 instances and the commands that generate them are in Git (sources: `t16/final`, `t16/gen.sh`).
- [x] Every instance has a reference: the costs of the 45 generated symmetric ones (`t16/refs.json`), and for the others the published optimum or the proven cost from `t16/final.jsonl` and design ticket 20's runs. Each entry says where its value comes from.
- [x] The clustered instances come from `portcgen` with `CLUSTERFACTOR` set to 10, patched by the setup script.
- [x] No downloaded or third-party file is committed, neither instances nor generator sources.
- [x] Recreating the instances into an empty folder gives the same files as the existing ones, confirmed by checksums that are committed too.
- [x] Nothing in `bench/work/` is deleted or changed.

## Comments

**2026-12-24.** All in [bench](../../tsp-solver/bench/):

- `exact.tsv`: the 143 instances with cities, reference cost, whether that cost is optimal, and its source.
- `setup.sh`: downloads the 40 TSPLIB files, patches `portcgen` and writes the instances to `work/exact/`. `matrix.py` turns TSPLIB matrices into the `.mat` format that `bench.py` reads.
- `EXACT.sha256`: checksums of the existing files, which `setup.sh` checks at the end. The TSPLIB downloads are in `SHA256SUMS`.

**Checked:** the whole `setup.sh` ran in an empty folder, with the files already downloaded and new downloads blocked. All 143 instances are byte for byte the existing ones. The group sizes match the table in section 11. The TSPLIB downloads in `setup.sh` were not tried.

**For ticket 23:**

- **E200.4 and C200.4 have no known optimum.** Their references are LKH's best of 10 runs. A proof below one of them is not wrong by itself, but a lower bound above one is, because a tour with that cost exists. Both have 200 cities, so they are in no group with a minimum.
- The other 43 generated symmetric references are LKH costs too, but the exact prototype has proven each one. The remaining 98 are published optima. No proof in ticket 16's or 20's final runs contradicts any of them.
- `t16/` and `t20/` in the source column are folders of the original, Git-ignored `bench/work/`.
