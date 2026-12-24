# 02: Save the exact gate's instances

**Spec:** [section 11](../../tsp-solver/spec.md), "Work on the benchmark scripts". Background: design tickets [16](../../tsp-solver/issues/16-exact-speed.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** Anyone with a fresh clone can recreate the 143 instances of the exact gate and look up their reference costs. Today the list, the generator commands and the references exist only in the Git-ignored `bench/work/` on one machine.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The list of the 143 instances and the commands that generate them are in Git (sources: `t16/final`, `t16/gen.sh`).
- [ ] Every instance has a reference: the costs of the 45 generated symmetric ones (`t16/refs.json`), and for the others the published optimum or the proven cost from `t16/final.jsonl` and design ticket 20's runs. Each entry says where its value comes from.
- [ ] The clustered instances come from `portcgen` with `CLUSTERFACTOR` set to 10, patched by the setup script.
- [ ] No downloaded or third-party file is committed, neither instances nor generator sources.
- [ ] Recreating the instances into an empty folder gives the same files as the existing ones, confirmed by checksums that are committed too.
- [ ] Nothing in `bench/work/` is deleted or changed.
