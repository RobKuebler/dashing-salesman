#!/bin/bash
# Ticket 18: all variants against main, one run at a time on four cores, about 3.5 hours. Goes on after a stop.
# usage: finish_tours.sh RESULTS.jsonl [smoke]     needs work/t18proto, built with the prototype's switches
cd "$(dirname "$0")" || exit 1
P=~/.cache/dashing-salesman-notebook-venv/bin/python
V=(main finish both est); V=("${V[@]/%/:BIN=t18proto,TOURS=}")
for i in "${!V[@]}"; do V[i]+=${V[i]%%:*}; done
SMALL="E200.21 E1000.11 E1000.12 E3000.11 E3000.12 E10000.11 E10000.12 E30000.11 C200.21 C1000.21 C3000.11 C3000.12 C10000.11 C10000.12 C30000.11 G1000.15 G3000.12 G10000.11 R3000.13 R10000.14"
TINY="X600.1 X600.2 $(seq -f X600.%g 11 28)"
MATRICES="random500 random1500 arandom500 arandom1500 plane500 wind500 wind1500 road1000 road3000 disk.21 super.21 rtilt.21 shop.21"
run() { $P tune.py "$FILE" "$1" "$2" "${V[@]}" -- $3 || exit 1; }
FILE=$1
[ "$2" = smoke ] && { run 0.03 1 "E200.21 X600.1 random500"; exit; }
run 0.03,0.05,0.1,0.3,1 4 "$SMALL"
run 0.03,0.05,0.1,0.2,0.5 3 "$TINY"
run 0.3,1,3 2 "$MATRICES"
run 0.03,0.05,0.1,0.3 3 "E100000.11 E100000.12 C100000.11 C100000.12"
run 0.04,0.06,0.1 3 "E1000000.11 C1000000.11"
echo all done
