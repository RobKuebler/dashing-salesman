#!/bin/bash
# Ticket 18: the groups below 100,000 cities where "finish" was over the limit, again with 10 new seeds.
cd "$(dirname "$0")" || exit 1
export FIRST_SEED=11
run() { ~/.cache/dashing-salesman-notebook-venv/bin/python tune.py work/t18-again.jsonl "$1" 10 \
    main:BIN=t18proto,TOURS=main finish:BIN=t18proto,TOURS=finish -- $2 || exit 1; }
run 0.03,0.1 "C200.21 C1000.21 C3000.11 C3000.12 C10000.11 C10000.12 C30000.11"
run 0.3,1 "random500 random1500 arandom500 arandom1500 plane500 wind500 wind1500 road1000 road3000 disk.21 super.21 rtilt.21 shop.21"
run 0.05 "X600.1 X600.2 $(echo X600.{11..28})"
echo all done
