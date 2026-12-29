#!/bin/bash
# Ticket 12, about 25 minutes: the rows of the table in docs/performance.md where solve combines tours by now. SMOKE=1 makes tiny runs.
# Finished runs are skipped, so the same call goes on after a stop. One core and five seeds, as in the table.
set -u
G=/home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps
W=$G/../tsp-solver/bench/work
N=$W/gaps-night${SMOKE:+-smoke}
BIN=$W/gaps-night/paths09  # without switches: round trips as on main since ticket 06
[ -x $BIN ] || { echo "FAILED: $BIN is missing"; exit 1; }
cd $G
PY="uv run --offline --no-project --python 3.14 --with numpy python"
run() {  # budget instance...
  local budget=${SMOKE:-$1} seeds=1-5 name; shift
  [ -n "${SMOKE:-}" ] && seeds=1-1
  for name; do
    $PY measure.py --results $N/table12-$budget.jsonl --budget $budget --seeds $seeds \
      --variant "solve=systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 $BIN {file} tour {budget} {seed} {out} 1" $W/inst/$name.tsp > /dev/null || echo "FAILED: $name $budget"
  done
  $PY - $N/table12-$budget.jsonl <<'P'
import json, statistics, sys
sys.path.append("../tsp-solver/bench")
import bench
runs = [json.loads(line) for line in open(sys.argv[1])]
for name in dict.fromkeys(r["instance"] for r in runs):
    excess = [100 * (r["cost"] / bench.REF[name] - 1) for r in runs if r["instance"] == name]
    print(f"{name}, {runs[0]['budget']:g} s: median {statistics.median(excess):.3f}% above the best known tour, {len(excess)} seeds, {min(excess):.3f} to {max(excess):.3f}")
P
}
run 10 pcb3038
run 60 pcb3038 fnl4461 E10k.0 C10k.0
echo "ticket 12 done $(date)"
