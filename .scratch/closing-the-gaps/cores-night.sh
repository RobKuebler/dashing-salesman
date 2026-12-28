#!/bin/bash
# Ticket 10, one night of 6.5 to 7.5 hours: ways to use four cores. SMOKE=1 makes tiny runs.
# Finished runs are skipped, so the same call goes on after a stop. A new cores binary needs new names for the results.
set -u
G=/home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps
W=$G/../tsp-solver/bench/work
N=$W/gaps-night${SMOKE:+-smoke}
[ -x $W/gaps-night/cores ] || { echo "FAILED: $W/gaps-night/cores is missing"; exit 1; }
cd $G
RUN="$W/gaps-night/cores {file} {budget} {seed} {out}"
FAST="$W/venv/bin/python $G/fast_tsp_cores.py {file} {budget} {seed} {out}"
FOUR="taskset -c 0-3"  # one thread per physical core; it undoes the pin of measure.py
# searches, threads for each, rounds, what they take over
declare -A WAYS=(
  [pieces]="$FOUR $RUN 1 4 5 none" [one]="$RUN 1 1 1 none" [independent]="$FOUR $RUN 4 1 1 none"
  [best10]="$FOUR $RUN 4 1 10 best" [best100]="$FOUR $RUN 4 1 100 best" [best1000]="$FOUR $RUN 4 1 1000 best"
  [now10]="$FOUR $RUN 4 1 10 current" [now100]="$FOUR $RUN 4 1 100 current" [now1000]="$FOUR $RUN 4 1 1000 current"
  [mix]="$FOUR $RUN 2 2 5 none" [mixbest]="$FOUR $RUN 2 2 5 best" [mixnow]="$FOUR $RUN 2 2 5 current"
  [solve]="$RUN solve" [fast1]="$FAST 1" [fast4]="$FOUR $FAST 4")

run() {  # cities budget "ways" file...
  local n=$1 budget=$2 way args=(); shift 2
  for way in $1; do args+=(--variant "$way=${WAYS[$way]}"); done; shift
  [ -n "${SMOKE:-}" ] && { budget=$SMOKE; set -- "$1"; }
  uv run --offline --no-project --python 3.14 --with numpy measure.py --results $N/cores-$n-$budget.jsonl --budget $budget --seeds 1-1 "$@" "${args[@]}" \
    || echo "FAILED: $n $budget"
}
for n in 1000 3000 10000; do bash night.sh make $n 821 822 823; done
bash night.sh make 31623 821 822; bash night.sh make 100000 821

# The first one is the base of the report. "solve" combines tours from 3 ms per city on, and is the same as "one" below.
LARGE="pieces one independent best100 now100 mix mixbest mixnow"
SMALL="$LARGE best10 best1000 now10 now1000 fast1 fast4"
I=$N/inst
run 1000 1 "$SMALL" $I/[ECG]1000.82?.tsp;   run 1000 5 "$SMALL solve" $I/[ECG]1000.82?.tsp
run 3000 3 "$SMALL" $I/[ECG]3000.82?.tsp;   run 3000 15 "$SMALL solve" $I/[ECG]3000.82?.tsp
run 10000 8 "$SMALL" $I/[ECG]10000.82?.tsp; run 10000 40 "$SMALL solve" $I/[ECG]10000.82?.tsp
for b in 30 100; do run 31623 $b "$LARGE" $I/[ECG]31623.82[12].tsp; done
for b in 60 250; do run 100000 $b "$LARGE" $I/[ECG]100000.821.tsp; done
echo "ticket 10 done $(date)"
