# Set the speed targets

Type: grilling
Status: open
Blocked by: 06, 07, 13
Map: ../map.md

## Question

Which measurable targets define "extremely fast": which instances, time budgets, rivals and margins?

Direction from the user (2026-12-22): win from 5,000 to 100,000 cities given as coordinates; match fast-tsp below that.

From ticket 06: use its table as the bar. Which rival leads depends on the budget: linkern when time is short, LKH with large-instance settings otherwise. So decide whether the target is the better of the two at each budget, or one of them.

From ticket 07: the first prototype is about level with linkern up to about 18,500 cities, except on xmc10150, and behind LKH at most budgets from 10 s. Targets wait for ticket 13, so that they are not set too low.

From ticket 13: use its table, solver `proto-price`, as the current state. fast-tsp is ahead on xmc10150 at every budget measured. Clustered instances of 10,000 cities are still far behind LKH; ticket 15 looks into that, so decide whether their target waits for it.

From ticket 09: the array implementation is faster now, so the prototype's rows in `bench/results.md` are out of date and targets based on them would be too low. Rerun the coordinate instances with the current prototype first (about 30 minutes, more than the 10 minutes the user allows per benchmark, so ask or split it). Quick check at 60 s, two seeds: about 0.47% on pla85900, 0.23% on E100k.0, 0.70% on C100k.0.
