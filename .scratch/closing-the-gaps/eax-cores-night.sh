#!/bin/bash
# Ticket 11, one night of about 6.5 hours: one EAX run on four cores against EAX on one and against what solve does. SMOKE=1 makes tiny runs.
# Finished runs are skipped, so the same call goes on after a stop. A new cores11 binary needs new names for the results.
set -u
G=/home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps
W=$G/../tsp-solver/bench/work
N=$W/gaps-night${SMOKE:+-smoke}
I=$N/inst
for binary in cores11 cores11-before; do [ -x $W/gaps-night/$binary ] || { echo "FAILED: $W/gaps-night/$binary is missing"; exit 1; }; done
cd $G
LIMIT="systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0"  # for each run, so that only this one gets killed
RUN="$LIMIT $W/gaps-night/cores11 {file} {budget} {seed} {out}"
FOUR="taskset -c 0-3"  # one thread per physical core; it undoes the pin of measure.py

declare -A WAYS
ways() {  # cities: the ways, with the planned microseconds per tour and city where they depend on the size
  WAYS=(
    [solve]="$FOUR $RUN solve 4"      # what the library does today: EAX on one core from 3 ms per city up to 10,000 cities
    [one]="$RUN eax library"          # the library's EAX at any size and budget
    [four]="$FOUR $RUN eax 4 12.5"    # four times as many tours in the same time, but at most 300
    [fewer]="$FOUR $RUN eax 4 25"     # twice as many
    # Above 10,000 cities a tour takes longer per city, so there are fewer (as --grow in ticket 06).
    [grown1]="$RUN eax 1 $((50 * $1 / 10000))" [grown4]="$FOUR $RUN eax 4 $((25 * $1 / 20000))")
}

report() { uv run --offline --no-project --python 3.14 --with numpy cores_report.py --against $1 $2; }
measure() {  # results budget seeds way file
  uv run --offline --no-project --python 3.14 --with numpy measure.py --results $1 --budget $2 --seeds $3 \
    --variant "$4=${WAYS[$4]}" $5 > /dev/null || echo "FAILED: $4 $5 $2"
}
# One call per run, so that a crash loses only that run. Every file begins with another way, so that none always runs
# on a laptop that is still hot from the same one.
run() {  # cities budget seeds "ways" file...
  local n=$1 budget=$2 seeds=$3 names=($4) file i first=0; shift 4
  [ -n "${SMOKE:-}" ] && { budget=$SMOKE; seeds=1-1; set -- "$1"; }
  ways $n
  for file; do
    for i in "${!names[@]}"; do measure $N/eaxcores-$n-$budget.jsonl $budget $seeds ${names[(i + first) % ${#names[@]}]} $file; done
    first=$((first + 1))
  done
  local bases=solve
  for i in one grown1; do [[ " ${names[*]} " == *" $i "* ]] && bases+=,$i; done
  report $bases $N/eaxcores-$n-$budget.jsonl
}

for n in 1000 3000 10000; do bash night.sh make $n 831 832 833; done
bash night.sh make 31623 831 832; bash night.sh make 100000 831

echo "== the same number of generations from the same tours, the library's EAX against the spread one"
for n in 1000 3000; do for file in $I/[ECG]$n.83?.tsp; do
  result=$N/eaxcores-compare-$(basename $file .tsp).txt
  [ -s $result ] || flock ~/.cache/dashing-salesman-build.lock flock /tmp/dashing-salesman-bench.lock $LIMIT $W/gaps-night/cores11 $file 3600 1 - compare 100 ${SMOKE:-60} 4 > $result || { rm -f $result; echo "FAILED: compare $file"; }
  echo "$(basename $file)"; cat $result
  [ -n "${SMOKE:-}" ] && break
done; done

echo "== peak memory of EAX on one core, before and after the fix. Before, 100,000 cities needed over 9 GB (ticket 06)"
for n in 10000 31623 100000; do
  WAYS=([after]="$RUN eax library" [before]="${RUN/cores11/cores11-before} eax library")
  WAYS[before]=${WAYS[before]/MemoryMax=3G/MemoryMax=6G}
  for way in after $([ $n -lt 100000 ] && echo before); do measure $N/eaxcores-memory-$n.jsonl ${SMOKE:-$((n * 3 / 1000))} 1-1 $way $I/E$n.831.tsp; done
  report after $N/eaxcores-memory-$n.jsonl
done

# From 3 ms per city on, "solve" is the same as "one" up to 10,000 cities.
for b in 1 2; do run 1000 $b 1-2 "solve one four fewer" $I/[ECG]1000.83?.tsp; done
# At 10 ms, "four" and "fewer" would both start with the most tours there can be, 300.
for b in 3 5; do run 1000 $b 1-2 "solve four fewer" $I/[ECG]1000.83?.tsp; done
run 1000 10 1-2 "solve four" $I/[ECG]1000.83?.tsp
for b in 3 6; do run 3000 $b 1-1 "solve one four fewer" $I/[ECG]3000.83?.tsp; done
for b in 9 15; do run 3000 $b 1-1 "solve four fewer" $I/[ECG]3000.83?.tsp; done
run 3000 30 1-1 "solve four" $I/[ECG]3000.83?.tsp
for b in 10 20; do run 10000 $b 1-1 "solve one four fewer" $I/[ECG]10000.83?.tsp; done
for b in 30 50; do run 10000 $b 1-1 "solve four fewer" $I/[ECG]10000.83?.tsp; done
run 10000 100 1-1 "solve four" $I/[ECG]10000.83?.tsp
for b in 32 95 316; do run 31623 $b 1-1 "solve grown1 four grown4" $I/[ECG]31623.83[12].tsp; done
run 100000 300 1-1 "solve grown1 grown4" $I/[ECG]100000.831.tsp
echo "ticket 11 done $(date)"
