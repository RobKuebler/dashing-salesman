#!/bin/bash
# Night runs: "night.sh eax" for ticket 06 (when does EAX pay off), "night.sh eax2" for its four changes from the papers, "night.sh gate" for ticket 01. SMOKE=1: tiny runs.
set -u
R=/home/robert/Projects/dashing-salesman
B=$R/.scratch/tsp-solver/bench
G=$R/.scratch/closing-the-gaps
W=$B/work
N=$W/gaps-night${SMOKE:+-smoke}
P=$R/.claude/worktrees/gaps-t02-t03-search-f443a1/.scratch/tsp-solver/prototype-core-search/target/release/proto
WHEEL=$R/.claude/worktrees/gaps-t01/target/gate-wheel/dashing_salesman-1.0.0-cp311-abi3-manylinux_2_35_x86_64.whl
mkdir -p $N/inst
cd $G
[ -x $N/venv/bin/python ] || { uv venv --offline --python 3.14 $N/venv && uv pip install --offline -p $N/venv $WHEEL numpy; } || echo "FAILED: venv"

make() {  # size seed...
  local n=$1 i; shift
  for i; do
    [ -s $N/inst/E$n.$i.tsp ] || $W/codes/portgen $n $i > $N/inst/E$n.$i.tsp
    [ -s $N/inst/C$n.$i.tsp ] || $W/codes/portcgen $n $i > $N/inst/C$n.$i.tsp
    [ -s $N/inst/G$n.$i.tsp ] || $W/venv/bin/python $B/circuit.py $n $i grid > $N/inst/G$n.$i.tsp
  done
}
FLAGS="--cand 8 --quad 2 --breadth 8,8,3 --kick walk --steps 10 --aim 8 --runs 1 --ascent 100 --step 1 --decay 0.01 --hop 0.6 --repair 0 --hoptemp 4"
ONE="prlimit --as=8500000000 $P {file} --budget {budget} --seed {seed} --out {out} $FLAGS"
PLAIN="plain=$ONE --temp {temp}"
EAX="eax=$ONE --temp 1 --eax 1"
# Ticket 06, the changes after reading the papers. Later options win, so "--breadth 8" makes the local search plain 2-opt.
NEW="prlimit --as=8500000000 $N/proto-eax2 {file} --budget {budget} --seed {seed} --out {out} $FLAGS --temp 1 --eax 1"
declare -A OPTIONS=([old]="" [block2]="--block2 1" [twoopt]="--breadth 8" [keepall]="--keepall 1" [four]="--block2 1 --breadth 8 --keepall 1 --grow 1"
  [grow]="--grow 1" [growlist]="--grow 1 --list 1" [large]="--grow 1 --list 1 --block2 1 --breadth 8")
# The library with every core; taskset undoes the pin of measure.py.
ALL="all=taskset -c 0-7 $N/venv/bin/python -I $G/all_cores.py {file} {budget} {seed} {out}"

measure() {  # results budget measure.py-arguments...
  local out=$1 budget=$2 seeds=$3; shift 3
  uv run --offline --no-project --python 3.14 --with numpy measure.py --results $N/$out.jsonl --budget ${SMOKE:-$budget} --seeds $seeds "$@" || echo "FAILED: $out $budget"
}

# run NAME VARIANTS BUDGETS SEEDS FILE...: one results file per NAME. SMOKE: only the first budget, seed and file.
run() {
  local name=$1 variants=$2 budgets=$3 seeds=$4 t v args=(); shift 4
  for v in $variants; do case $v in lib) args+=(--variant "$ALL");; plain) args+=(--variant "$PLAIN");; eax) args+=(--variant "$EAX");; *) args+=(--variant "$v=$NEW ${OPTIONS[$v]}");; esac; done
  [ -n "${SMOKE:-}" ] && { budgets=${budgets%% *}; seeds=1-1; set -- "$1"; }
  for t in $budgets; do measure $name-$t $t $seeds "${args[@]}" "$@"; done
}
eax() {
for n in 200 500 1000 2000 3000 5000 10000 30000 100000; do make $n 801 802 803; done
# Below 10,000 cities the library uses one core, so "lib" is the plain search there. The first variant is the base.
for n in 200 500 1000 2000; do run n$n "lib eax" "0.5 1 2 5 10" 1-1 $N/inst/[ECG]$n.80?.tsp; done
for n in 3000 5000; do run n$n "lib eax" "2 5 10 20 60" 1-1 $N/inst/[ECG]$n.80?.tsp; done
run n10000 "lib plain eax" "10 30 60 300" 1-1 $N/inst/[ECG]10000.80?.tsp
run real "lib eax" "2 10 60" 1-3 $W/inst/{pcb3038,fnl4461}.tsp
run real-large "lib plain eax" "10 60 300" 1-3 $W/inst/xmc10150.tsp
run real-large2 "lib plain eax" "60 300" 1-1 $W/inst/{d18512,pla33810}.tsp
run n30000 "lib plain eax" "30 60 300" 1-1 $N/inst/[ECG]30000.80?.tsp
# Last, because it may run out of memory, which would be a result too.
run n100000 "lib plain eax" "300" 1-1 $N/inst/[ECG]100000.801.tsp
echo "ticket 06 done $(date)"
}
# "old" is the EAX of the night before in the new program, and the base. 6 to 7.5 hours. "--grow" changes nothing up to 10,000 cities. A new proto-eax2 needs new names for
# the results, because finished runs are skipped.
eax2() {
[ -x $N/proto-eax2 ] || { echo "FAILED: $N/proto-eax2 is missing"; return; }
for n in 1000 3000 5000 10000; do make $n 811 812 813; done; make 30000 811 812
local all="old block2 twoopt keepall four"
run v2-n1000 "$all" 3 1-3 $N/inst/[ECG]1000.81?.tsp
run v2-n3000 "$all" "10 30" 1-2 $N/inst/[ECG]3000.81?.tsp
run v2-n5000 "$all lib" 15 1-1 $N/inst/[ECG]5000.81?.tsp
run v2-n10000 "$all" "30 100" 1-1 $N/inst/[ECG]10000.81?.tsp
run v2-real "$all" 60 1-3 $W/inst/{pcb3038,fnl4461}.tsp
run v2-real-large "$all" 150 1-3 $W/inst/xmc10150.tsp
run v2-n30000 "old grow growlist large lib" "100 300" 1-1 $N/inst/[ECG]30000.81[12].tsp
echo "ticket 06, changes from the papers, done $(date)"
}
gate() {
flock /home/robert/.cache/dashing-salesman-build.lock uv run --offline --no-project --python 3.14 --with numpy $B/gate.py \
  --wheel $WHEEL --part coordinates --data $W --work $B/gate-work/gaps-night${SMOKE:+-smoke} ${SMOKE:+--short}
echo "gate exit $? $(date)"
}
"$@"
