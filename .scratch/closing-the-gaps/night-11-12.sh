#!/bin/bash
# Tickets 11 and 12, one night of about 4.5 hours. SMOKE=1 makes tiny runs.
# 11: the library with EAX on several threads (branch eax-cores) against main, on four cores, with three seeds of instances
#     per kind, a size between 10,000 and 31,623, paths, and clusters so tiny that only the route between them matters.
# 12: the numbers on asymmetric matrices in docs/performance.md, one core, now that matrices combine tours.
# Finished runs are skipped, so the same call goes on after a stop. New binaries need new names for the results.
set -u
G=/home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps
W=$G/../tsp-solver/bench/work
N=$W/gaps-night${SMOKE:+-smoke}
I=$N/inst
BIN=$W/gaps-night  # lib11-main and lib11-new, built from lib-run/ on main and on eax-cores
for b in lib11-main lib11-new; do [ -x $BIN/$b ] || { echo "FAILED: $BIN/$b is missing"; exit 1; }; done
mkdir -p $I
cd $G
PY="uv run --offline --no-project --python 3.14 --with numpy python"
LIMIT="systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0"  # for each run, so that only this one gets killed

THREADS=4
# One call per run, so that a crash loses only that run. Every file begins with the other version.
run() {  # name mode cities "ms per city" seeds file...
  local name=$1 mode=$2 n=$3 ms=$4 seeds=$5 m budget file first=0 way ways; shift 5
  [ -n "${SMOKE:-}" ] && { seeds=1-1; set -- "$1"; }
  for m in $ms; do
    budget=${SMOKE:-$((n * m / 1000))}
    for file; do
      ways="main new"; [ $((first++ % 2)) = 1 ] && ways="new main"
      for way in $ways; do
        $PY measure.py --results $N/t11-$name-$mode$n-$budget.jsonl --budget $budget --seeds $seeds --mode $mode \
          --variant "$way=taskset -c 0-$((THREADS - 1)) $LIMIT $BIN/lib11-$way {file} $mode {budget} {seed} {out} $THREADS" $file > /dev/null || echo "FAILED: $way $file $mode $budget"
      done
    done
    $PY cores_report.py --against main $N/t11-$name-$mode$n-$budget.jsonl
  done
}

clusters() {  # cities seed: 12 clusters of width 1,000 on a square of 1,000,000, as in the test that failed
  local file=$I/X$1.$2.tsp
  [ -s $file ] && return
  python3 -c '
import random, sys
n, seed = int(sys.argv[1]), int(sys.argv[2])
r = random.Random(seed)
centers = [(r.uniform(0, 1e6), r.uniform(0, 1e6)) for _ in range(12)]
print(f"NAME: X{n}.{seed}\nTYPE: TSP\nDIMENSION: {n}\nEDGE_WEIGHT_TYPE: EUC_2D\nNODE_COORD_SECTION")
for i in range(n):
    x, y = centers[i % 12]
    print(i + 1, round(x + r.uniform(0, 1000)), round(y + r.uniform(0, 1000)))
print("EOF")' $1 $2 > $file
}

for n in 10000 20000; do bash night.sh make $n 861 862 863; clusters $n 1; clusters $n 2; done
bash night.sh make 31623 861 862

echo "== 11: clusters first, because they decide whether less than 3 ms per city is safe"
for n in 10000 20000; do run clusters tour $n "1 3" 1-2 $I/X$n.[12].tsp; done
echo "== 11: round trips"
for n in 10000 20000; do run round tour $n "1 3 10" 1-1 $I/[ECG]$n.86?.tsp; done
run round tour 31623 "1 3 10" 1-1 $I/[ECG]31623.86[12].tsp
echo "== 11: two threads, because only four were measured"
THREADS=2
run two tour 10000 "1 3" 1-1 $I/[ECG]10000.861.tsp
run two tour 31623 "1 3" 1-1 $I/[ECG]31623.861.tsp
THREADS=4
echo "== 11: paths"
for mode in fixed free; do for n in 10000 20000; do run paths $mode $n "1 3" 1-1 $I/[ECG]$n.861.tsp; done; done

echo "== 12: asymmetric matrices"
matrix() {  # budget seeds name...
  local budget=${SMOKE:-$1} seeds=$2 name; shift 2
  [ -n "${SMOKE:-}" ] && seeds=1-1
  for name; do
    $PY measure.py --results $N/t12-matrices-$budget.jsonl --budget $budget --seeds $seeds \
      --variant "solve=$LIMIT $BIN/lib11-new {file} tour {budget} {seed} {out} 1" $W/inst/$name.mat > /dev/null || echo "FAILED: $name $budget"
  done
}
for b in 1 10; do matrix $b 1-5 ftv170 rbg443 rtilt1000.20 disk1000.20 shop1000.20 super1000.20 stilt1000.20; done
matrix 10 11-20 stilt1000.20
$PY - $N/t12-matrices-*.jsonl <<'P'
import json, statistics, sys
sys.path.append("../tsp-solver/bench")
import bench
runs = [json.loads(line) for file in sys.argv[1:] for line in open(file)]
for name, budget, other in dict.fromkeys((r["instance"], r["budget"], r["seed"] > 10) for r in runs):
    costs = [r["cost"] for r in runs if (r["instance"], r["budget"], r["seed"] > 10) == (name, budget, other)]
    best = min(bench.REF.get(name, float("inf")), *(r["cost"] for r in runs if r["instance"] == name))
    print(f"{name}, {budget:g} s{', ten other seeds' * other}: median {100 * (statistics.median(costs) / best - 1):.3f}% above {best}, {len(costs)} seeds")
P
echo "tickets 11 and 12 done $(date)"
