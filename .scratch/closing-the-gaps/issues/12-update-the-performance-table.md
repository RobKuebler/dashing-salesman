# 12: Update the table in docs/performance.md

**What to build:** New numbers for the rows of the table in `docs/performance.md` that were measured before `solve` combined tours (ticket 06).

**Blocked by:** 11 (may change the numbers again)

**Status:** resolved

- [x] The rows from pcb3038 to E10k.0 and C10k.0 measured again at 60 s, and pcb3038 also at 10 s. At night, with nothing else running.
- [x] If ticket 11 changes more sizes or budgets, those rows too. (It only changes several cores, and the table is measured on one.)
- [x] The sentence "The table above was measured before this" is gone from the page, and the text around the table fits the new numbers.

## Comments

**2026-12-29, the first box is measured in the coming night, before ticket 11 is decided.** It only takes about 25 minutes, and the numbers hold for the library as it is now. If ticket 11 changes these rows, they are measured again with the same script.

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/table-night.sh`

`solve` on one core, five seeds: pcb3038 at 10 and 60 s, fnl4461, E10k.0 and C10k.0 at 60 s. linkern and fast-tsp keep their numbers.

**2026-12-30, measured and entered.** Five seeds, median percent above the best known tour: pcb3038 0.00 at 10 and 60 s, fnl4461 0.00, E10k.0 0.01, C10k.0 0.04 at 60 s. The text about where linkern and fast-tsp are ahead fits these numbers. The second box waits for the decision on ticket 11.

**2026-12-30:** matrices combine tours now too (ticket 09). The page says that its numbers on asymmetric matrices were measured before this. New ones are still to be measured, at night.

- [x] The numbers on matrices in `docs/performance.md` measured again, and that sentence gone.

**2026-12-30, measured and entered,** with `night-11-12.sh` on the branch `eax-cores` (its library is the same as `main` on one core). Five seeds: the worst median of ftv170, rbg443, rtilt, disk, shop and super is 0.25% at 1 s (rtilt) and 0.001% at 10 s. stilt1000.20 is at 0.75% and 0.07% (0.07% with ten other seeds too).
