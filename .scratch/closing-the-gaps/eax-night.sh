#!/bin/bash
# Ticket 06, one night: solve with EAX (lib-eax) against solve without it (lib-new, the same solver as main), on fresh instances.
# Percent against the first variant, negative is shorter. Finished runs are skipped, so the same call goes on after a stop.
set -e
W=~/.cache/dashing-gaps; I=$W/inst; B=/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench; T=/home/robert/Projects/dashing-salesman/.claude/worktrees/gaps-t07/.scratch
for n in 20 50 100 200 500 1000 3000 10000 31623 100000; do for s in 701 702 703 704; do
  [ -s $I/E$n-$s.tsp ] || $B/work/codes/portgen $n $s > $I/E$n-$s.tsp || true
  # portcgen puts 100 cities in a cluster, portcgen10 only 10.
  [ -s $I/C$n-$s.tsp ] || $B/work/codes/portcgen$([ $n -lt 1000 ] && echo 10) $n $s > $I/C$n-$s.tsp || true
  [ -s $I/G$n-$s.tsp ] || uv run -q --no-project --with numpy $T/tsp-solver/bench/circuit.py $n $s grid > $I/G$n-$s.tsp
done; done
[ "$1" = instances ] && exit
M() { uv run -q --no-project --with numpy $T/closing-the-gaps/measure.py --results $W/results/eax-night.jsonl "$@"; }
one() { echo "$1=env THREADS=1 $W/$2 {file} tour {budget} {seed} {out}"; }
all() { echo "$1=taskset -c 0-7 env THREADS=4 $W/$2 {file} tour {budget} {seed} {out}"; }
S=$SHORT  # a trial with one instance and little time
kinds() { if [ -n "$S" ]; then echo $I/E$1-701.tsp; else echo $I/{E,C,G}$1-70$2.tsp; fi; }
for n in 20 50 100 200 500 1000 3000; do for ms in 3 10; do
  b=$(python3 -c "print(max(0.05, $n * $ms / 1000))"); echo "== $n cities, $ms ms per city"
  M --budget $b --seeds 1-$([ -n "$S" ] && echo 1 || echo 2) --variant "$(one plain lib-new)" --variant "$(one eax lib-eax)" $(kinds $n '[1-4]')
done; done
[ -n "$S" ] && exit
for b in 30 60; do echo "== 10,000 cities, $b s"
  M --budget $b --seeds 1-1 --variant "$(all plain4 lib-new)" --variant "$(one plain lib-new)" --variant "$(one eax lib-eax)" $(kinds 10000 '[1-3]'); done
echo "== 31,623 cities, 95 s"; M --budget 95 --seeds 1-1 --variant "$(all plain4 lib-new)" --variant "$(one eax lib-eax)" $(kinds 31623 '[1-2]')
echo "== 100,000 cities, 300 s"; M --budget 300 --seeds 1-1 --variant "$(all plain4 lib-new)" --variant "$(one eax lib-eax)" $(kinds 100000 1)
echo "== 10,000 cities, 300 s"; M --budget 300 --seeds 1-1 --variant "$(all plain4 lib-new)" --variant "$(one eax lib-eax)" $(kinds 10000 '[1-2]')
echo "== memory in KB"; for f in "$I/E10000-701.tsp tour 150" "$I/E100000-701.tsp tour 300"; do
  flock ~/.cache/dashing-salesman-build.lock flock /tmp/dashing-salesman-bench.lock taskset -c 2 /usr/bin/time -f "$f: %M" $W/lib-eax $f 1; done
