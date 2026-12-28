# Closing the gaps to other solvers

Other solvers still find shorter tours on some instances, and Concorde proves far larger ones. This effort finds out which of their ideas help this library. All new work on the solver happens here; [version one](../tsp-solver/spec.md) stays the spec of what is built.

- Reasons and sources: [research.md](research.md).
- Words are used as in [GLOSSARY.md](../../GLOSSARY.md).

## Goal

A library that is fast and good by default, with an option to go the extra mile when time does not matter.

## Decisions (user, 2026-12-26)

- **Order:** first the misses of the coordinates gate, because one of them looks like our own mistake. Then circuit layouts, long runs (10 to 60 s) and exact solving.
- **Prototypes first.** The library changes only in ticket 01, which repairs a regression. For everything else the user decides after the measurements. The public API stays as it is until then.
- **EAX needs no switch** (changed on 2026-12-27, before that it was never to be the default): `solve` picks it by itself where there is enough time. It goes into `main` only if a night of measurements confirms it ([ticket 06](issues/06-eax-as-an-option.md)).
- **What a gain may cost:** at most 0.02 points in the median on uniform and clustered instances. A change that costs more is dropped or used only where it helps.
- **Linear programming:** acceptable in principle, only for `solve_exact`, with a permissive licence and all wheels still building. Decided after ticket 05.

## Rules

- **Tuning on generated instances only.** Benchmark instances may show a cause, but never set a number. `V*` from `circuit.py` hid two problems: it has too many long edges and no regular grid. Ticket 01 adds circuits with 2 to 10 long edges, ticket 02 circuits on a grid.
- **pla33810** only checks results. The heuristic gate does not use it.
- **Sources:** papers for LKH, linkern and Concorde. Never read or copy their code, their licences forbid it. fast-tsp is MIT and may be read, and so may [GA-EAX](https://github.com/nagata-yuichi/GA-EAX) (user, 2026-12-28), but its code is not copied ([ticket 06](issues/06-eax-as-an-option.md)).
- **Measurements run at night,** one at a time, and only when the user says so. Each ticket is prepared by day, with its exact command in its comments.
- "Points" are percentage points of excess.

## Tickets

| Ticket | Blocked by | Dropped if |
|---|---|---|
| [01 Gate misses](issues/01-coordinates-gate-misses.md) | - | not dropped |
| [02 Search on after 4 edges](issues/02-search-on-after-four-edges.md) | - | under 0.1 points gained on pla33810 at 60 s |
| [03 Small changes for long runs](issues/03-small-changes-for-long-runs.md) | 01 | each one: under 0.02 points gained |
| [04 Reorder required chains](issues/04-reorder-required-chains.md) | - | kroA200 still open after 60 s, and kroB150 not at least twice as fast |
| [05 Measure cuts](issues/05-measure-cuts.md) | - | gap of kroA200 at the root stays above 0.3% |
| [06 EAX as an option](issues/06-eax-as-an-option.md) | 02, 03 | excess after 10 minutes not at least halved |
| [07 Stilt paths with fixed ends](issues/07-stilt-fixed-ends.md) | - | not dropped |

Tickets 04 and 05 come after 01 to 03 although nothing blocks them. Ticket 07 has no priority.
