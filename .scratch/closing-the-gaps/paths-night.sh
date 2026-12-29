#!/bin/bash
# Ticket 09, one night of about 5 hours: which tricks of symmetric round trips help paths and matrices. SMOKE=1 makes tiny runs.
# "paths-night.sh sizes": the second night, about 5 hours, on up to how many cities EAX pays off for matrices.
# Finished runs are skipped, so the same call goes on after a stop. A new paths09 binary needs new names for the results.
set -u
G=/home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps
W=$G/../tsp-solver/bench/work
N=$W/gaps-night${SMOKE:+-smoke}
I=$N/inst
A=$W/atsp/atspgens
BIN=$W/gaps-night/paths09  # built from the branch gaps-t09-paths-asymmetric, see the ticket
[ -x $BIN ] || { echo "FAILED: $BIN is missing"; exit 1; }
cd $G
PY="uv run --offline --no-project --python 3.14 --with numpy python"
LIMIT="systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0"  # for each run, so that only this one gets killed

# "base" is what the library does today, with the same program. EAX runs at any budget here, to see from where on it pays off.
declare -A SWITCHES=(
  [base]="TSP_LOG=1" [cores]="TSP_LOG=1"
  [eax]="TSP_LOG=1 TSP_COMBINE_MS=0" [eax2]="TSP_LOG=1 TSP_COMBINE_MS=0 TSP_TOURS=2"
  [route]="TSP_LOG=1 TSP_ROUTE=1" [aim]="TSP_LOG=1 TSP_AIM=1" [renumber]="TSP_LOG=1 TSP_RENUMBER=1")

# One call per run, so that a crash loses only that run. Every file begins with another way, so that none always runs
# on a laptop that is still hot from the same one.
run() {  # name mode budgets "ways" file...
  local name=$1 mode=$2 budgets=$3 names=($4) budget file way i first pin threads results against=base; shift 4
  [[ " ${names[*]} " = *" cores "* ]] && against=base,cores
  [ -n "${SMOKE:-}" ] && { budgets=$SMOKE; set -- "$1"; }
  for budget in $budgets; do
    results=$N/paths09-$name-$mode-$budget.jsonl
    first=0
    for file; do
      for i in "${!names[@]}"; do
        way=${names[(i + first) % ${#names[@]}]}
        pin=""; threads=1
        [ $way = cores ] && { pin="taskset -c 0-3"; threads=4; }  # undoes the pin of measure.py
        $PY measure.py --results $results --budget $budget --seeds 1-1 --mode $mode \
          --variant "$way=$pin $LIMIT env ${SWITCHES[$way]} $BIN {file} $mode {budget} {seed} {out} $threads" $file > /dev/null || echo "FAILED: $way $file $mode $budget"
      done
      first=$((first + 1))
    done
    $PY cores_report.py --against $against $results
  done
}

matrix() {  # kind cities seed command...
  local file=$I/$1$2.$3.mat cities=$2; shift 3
  [ -s $file ] && return
  "$@" > $file.new  # the exit code of the old generators means nothing, so count the numbers. Some add their parameters at the end
  if [ $(wc -w < $file.new) -ge $((cities * cities + 2)) ]; then mv $file.new $file; else echo "FAILED: $file"; fi
}
if [ "${1:-}" = sizes ]; then
  SEEDS="851 852 853 854 855 856"; [ -n "${SMOKE:-}" ] && SEEDS=851
  for n in 50 100 200 500 1000 1500 2000; do bash night.sh make $n $SEEDS; done
  for n in 200 500 1000 1500 2000; do for s in $SEEDS; do
    root=$(awk "BEGIN { print int(sqrt($n) + 0.5) }")  # the parameters of cranes and coins grow with it, as in the generators' "commands"
    matrix SE $n $s $PY matrices.py symmetric $I/E$n.$s.tsp
    matrix SC $n $s $PY matrices.py symmetric $I/C$n.$s.tsp
    matrix smat $n $s $A/smatgen $n $s 1000000
    matrix RE $n $s $PY matrices.py roads $I/E$n.$s.tsp $s
    matrix RC $n $s $PY matrices.py roads $I/C$n.$s.tsp $s
    matrix amat $n $s $A/amatgen $n $s 1000000
    matrix stilt $n $s $A/stiltgen $n $s 2 1 4 1000000
    matrix rtilt $n $s $A/rtiltgen $n $s 1 0 2 1000000
    matrix crane $n $s $A/cranegen $n $s $root 1000000
    matrix coin $n $s $A/coingen $n $s $((root * 10)) 10
    matrix shop $n $s $A/shopgen $n $s 50 1000 1.000
  done; done
  # name mode budgets ways files, with the budgets in ms per city
  sizes() { local name=$1 mode=$2 n=$3 ms=$4; shift 4; run sizes-$name$n $mode "$(for m in $ms; do awk "BEGIN { print $n * $m / 1000 }"; done | xargs)" "base eax" "$@"; }
  for n in 200 500 1000 1500 2000; do
    echo "== $n cities"
    sizes symmetric tour $n "3 10" $I/{SE,SC,smat}$n.85?.mat
    sizes asymmetric tour $n "5 10" $I/{RE,RC,amat,stilt,rtilt,crane,coin,shop}$n.85?.mat
  done
  for mode in fixed start free; do
    echo "== paths, $mode"
    for n in 200 1000 2000; do
      sizes symmetric $mode $n 3 $I/{SE,SC,smat}$n.85?.mat
      sizes asymmetric $mode $n 10 $I/{RE,RC,amat,stilt}$n.85?.mat
    done
    for n in 50 100 200 500; do sizes coordinates $mode $n 3 $I/[ECG]$n.85?.tsp; done
  done
  echo "ticket 09, sizes done $(date)"
  exit
fi

SEEDS="841 842 843"; [ -n "${SMOKE:-}" ] && SEEDS=841
for n in 1000 3000 10000; do bash night.sh make $n $SEEDS; done
for n in 1000 3000; do for s in $SEEDS; do
  matrix SE $n $s $PY matrices.py symmetric $I/E$n.$s.tsp   # the same cities as with coordinates
  matrix SC $n $s $PY matrices.py symmetric $I/C$n.$s.tsp
  matrix smat $n $s $A/smatgen $n $s 1000000                # random costs
  matrix RE $n $s $PY matrices.py roads $I/E$n.$s.tsp $s
  matrix RC $n $s $PY matrices.py roads $I/C$n.$s.tsp $s
  matrix stilt $n $s $A/stiltgen $n $s 2 1 4 1000000
  matrix amat $n $s $A/amatgen $n $s 1000000
  matrix rtilt $n $s $A/rtiltgen $n $s 1 0 2 1000000
  matrix disk $n $s $A/diskgen $n $s 10 10.0000 1000000
  matrix shop $n $s $A/shopgen $n $s 50 1000 1.000
done; done
for s in $SEEDS; do
  matrix tmat 1000 $s $A/tmatgen 1000 $s 1000000
  matrix crane 1000 $s $A/cranegen 1000 $s 32 1000000
  matrix coin 1000 $s $A/coingen 1000 $s 316 10
  matrix super 1000 $s $A/supergen 1000 $s 20 2
done

echo "== paths with coordinates, 1 to 10 ms per city"
for mode in fixed start free; do
  run coordinates1000 $mode "1 3 10" "base eax" $I/[ECG]1000.84?.tsp
  run coordinates3000 $mode "9 30" "base eax" $I/[ECG]3000.84?.tsp
done
echo "== symmetric matrices"
run symmetric1000 tour "1 3 10" "base eax route aim renumber" $I/{SE,SC,smat}1000.84?.mat
run symmetric3000 tour "9 30" "base eax route renumber" $I/{SE,SC,smat}3000.84?.mat
echo "== asymmetric round trips"
run asymmetric1000 tour "1 3 10" "base eax eax2 route aim renumber" $I/{RE,RC,stilt,amat,tmat,rtilt,crane,disk,coin,shop,super}1000.84?.mat
run asymmetric3000 tour "9 30" "base eax eax2 route renumber" $I/{RE,RC,stilt,amat,rtilt,disk,shop}3000.841.mat
echo "== paths over matrices"
for mode in fixed start free; do
  run symmetric1000 $mode "3" "base eax route aim renumber" $I/{SE,SC}1000.84?.mat
  run asymmetric1000 $mode "3 10" "base eax" $I/{RC,stilt,amat,shop}1000.84?.mat
  run asymmetric1000-kicks $mode "3" "base route aim renumber" $I/{RC,stilt,amat,shop}1000.84?.mat
done
echo "== paths with 10,000 cities, where the library uses several cores"
for mode in fixed start free; do run coordinates10000 $mode "30 100" "base cores eax" $I/[ECG]10000.841.tsp; done
echo "ticket 09 done $(date)"
