# 12: Update the table in docs/performance.md

**What to build:** New numbers for the rows of the table in `docs/performance.md` that were measured before `solve` combined tours (ticket 06).

**Blocked by:** 11 (may change the numbers again)

**Status:** ready-for-agent

- [x] The rows from pcb3038 to E10k.0 and C10k.0 measured again at 60 s, and pcb3038 also at 10 s. At night, with nothing else running.
- [ ] If ticket 11 changes more sizes or budgets, those rows too.
- [x] The sentence "The table above was measured before this" is gone from the page, and the text around the table fits the new numbers.

## Comments

**2026-12-29, the first box is measured in the coming night, before ticket 11 is decided.** It only takes about 25 minutes, and the numbers hold for the library as it is now. If ticket 11 changes these rows, they are measured again with the same script.

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/table-night.sh`

`solve` on one core, five seeds: pcb3038 at 10 and 60 s, fnl4461, E10k.0 and C10k.0 at 60 s. linkern and fast-tsp keep their numbers.

**2026-12-30, measured and entered.** Five seeds, median percent above the best known tour: pcb3038 0.00 at 10 and 60 s, fnl4461 0.00, E10k.0 0.01, C10k.0 0.04 at 60 s. The text about where linkern and fast-tsp are ahead fits these numbers. The second box waits for the decision on ticket 11.

**2026-12-30:** matrices combine tours now too (ticket 09). The page says that its numbers on asymmetric matrices were measured before this. New ones are still to be measured, at night.

- [ ] The numbers on matrices in `docs/performance.md` measured again, and that sentence gone.
