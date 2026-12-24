# Decide how the asymmetric search is picked

Type: grilling
Status: resolved
Blocked by: none
Map: ../map.md

## Answer

**Changed by [version-one ticket 27](../../version-one/issues/27-choice-with-service-times.md):** the 7% were replaced by a difference that service times do not change.

Decided with the user on 2026-12-23:

1. **The rule no longer decides alone.** Where the assignment bound is more than 7% below the 1-tree bound, `solve` runs both searches for a tenth of the remaining time each, then the better one continues from its tour (`--mode mix`). Elsewhere nothing changes: the search without reversals, and the symmetric search where one price per city makes the matrix symmetric.
2. **The same in every endpoint mode.** Measured since for fixed and free ends, where it works as well ([ticket 26](26-mix-endpoint-modes.md)).

Ticket 14's speed target now compares against the prototype version that contains `--mode mix`. That is commit `dc9f9aa`.

## Question

Should `solve` try both asymmetric searches briefly instead of trusting ticket 14's rule alone?

You chose the rule in ticket 14, when trying both had not been measured. Ticket 20 has measured it, and the rule fails badly on small instances.

- **Today's rule:** if the assignment bound is more than 7% below the 1-tree bound, use the search with reversals, otherwise the one without.
- **Alternative** (`--mode mix` in the prototype): up to 7%, nothing changes. Above 7%, both searches run for a tenth of the remaining time each, then the better one continues from its tour.

| | Rule | Alternative |
|---|---|---|
| 750 instances of 15 to 60 cities, 0.1 s, two runs each: optimum missed | 28% | 3% |
| The same: mean and worst excess | 3.92%, 187% | 0.01%, 1.3% |
| 52 instances of 48 to 1,000 cities, 1 s: mean and worst excess | 0.30%, 3.97% | 0.15%, 2.71% |
| 18 of them, 10 s: mean and worst excess | 0.23%, 2.33% | 0.11%, 0.64% |

**What speaks against it**

- About 40 more lines, and the matrix has to be rewritten in place up to twice, or held twice in memory.
- Where the rule was right, up to a fifth of the time is lost. At 10,000 cities the result was between 0.8% better and 0.5% worse (4 instances, one run each).

A third option is never to use reversals, except where one price per city makes the matrix symmetric. It is the simplest and still better than the rule: 5% missed and 0.04% mean on the small instances, 0.22% on the 52 larger ones. Where the bounds differ by more than 7%, it is behind the alternative (0.38% against 0.26%, the rule 0.66%), and up to 1.0% off on made-up streets at 1,000 cities.

**Recommendation:** the alternative.
