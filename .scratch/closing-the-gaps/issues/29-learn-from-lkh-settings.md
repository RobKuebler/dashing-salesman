# 29: See whether LKH's winning settings teach us something

**What to build:** A short look at which of LKH's 8 matrix settings (`CANDIDATE_SET_TYPE`, `SUBGRADIENT`, `INITIAL_TOUR_ALGORITHM`) win in the setting choices of tickets 22, 23, 27 and 28. A clear, consistent winner that `solve` does not already do becomes a proposal with its own ticket.

**Blocked by:** 27, 28

**Status:** resolved

- [x] Table: winner per size, time limit and kind, with the margin to the other settings. Only recorded runs, nothing new is measured.
- [x] A verdict: worth trying in the library, or not.
- [x] LKH's source is not read. Ideas come from published papers only.

## Comments

**2027-01-01, user:** asked whether we can learn from LKH's parameters and wanted this as an issue. Where LKH is ahead so far: stilt at 10 and 60 s (0.03 to 0.06%) and 1 million uniform cities at 500 s (about 0.11%), which may come from its search moves rather than settings (not tested).

## Answer

**Verdict (2027-01-01): nothing worth trying in the library.** The winner changes with size and time limit, so there is no single setting to copy:
- Prices (`SUBGRADIENT = YES`) give shorter tours when there is time for them, and no tour at all when there is not. `solve` already computes prices.
- A greedy or a walk start differ little. `solve` already builds a greedy tour.
- `POPMUSIC` candidates beat `ALPHA` in most path trials with a tour from both, but not in the asymmetric ones, where the median difference is 0. It is a cheap stand-in for `ALPHA` on large matrices. `solve` is as short as LKH or shorter in nearly all of these sizes, so there is no gap it would close.

Where LKH is ahead: on stilt with 1,000 cities its chosen setting (prices, walk start) is among the 8 tried, and `ALPHA` or `POPMUSIC` and the start made little or no difference at 10 and 60 s, so no single setting explains the lead. At 1 million cities LKH gets coordinates, where these 8 settings do not apply.

Recorded trials only, one run per cell. Margin: how much longer the second best setting is. `-`: no other setting had a tour.

| Trials | Cities | Time | Kind | Winner | Second | Margin |
|---|---|---|---|---|---|---|
| paths | 200 | 0.2 s | C | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 0.15% |
| paths | 200 | 0.2 s | E | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 0.24% |
| paths | 200 | 1 s | C | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO WALK` | 2.09% |
| paths | 200 | 1 s | E | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 0.24% |
| paths | 1000 | 1 s | C | `POPMUSIC prices=YES WALK` | `POPMUSIC prices=YES GREEDY` | 0.02% |
| paths | 1000 | 1 s | E | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO GREEDY` | 0.01% |
| paths | 1000 | 10 s | C | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO GREEDY` | 8.37% |
| paths | 1000 | 10 s | E | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 0.01% |
| paths | 5000 | 1 s | C | `ALPHA prices=NO GREEDY` | `ALPHA prices=NO WALK` | 114.82% |
| paths | 5000 | 1 s | E | `ALPHA prices=NO GREEDY` | `ALPHA prices=NO WALK` | 41.72% |
| paths | 5000 | 10 s | C | `POPMUSIC prices=NO GREEDY` | `POPMUSIC prices=NO WALK` | 4.29% |
| paths | 5000 | 10 s | E | `POPMUSIC prices=NO WALK` | `POPMUSIC prices=NO GREEDY` | 0.07% |
| paths | 5000 | 60 s | C | `POPMUSIC prices=YES WALK` | `POPMUSIC prices=YES GREEDY` | 0.06% |
| paths | 5000 | 60 s | E | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK` | `POPMUSIC prices=NO GREEDY` | 0.06% |
| paths | 10000 | 1 s | C | - | - | - |
| paths | 10000 | 1 s | E | - | - | - |
| paths | 10000 | 10 s | C | `ALPHA prices=NO GREEDY` | `ALPHA prices=NO WALK` | 108.13% |
| paths | 10000 | 10 s | E | `ALPHA prices=NO GREEDY` | `ALPHA prices=NO WALK` | 47.28% |
| paths | 10000 | 60 s | C | `POPMUSIC prices=NO WALK` | `POPMUSIC prices=NO GREEDY` | 0.39% |
| paths | 10000 | 60 s | E | `POPMUSIC prices=NO WALK` | `POPMUSIC prices=NO GREEDY` | 0.05% |
| asymmetric | 200 | 1 s | disk | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO GREEDY` | 0.60% |
| asymmetric | 200 | 1 s | rtilt | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 1.35% |
| asymmetric | 200 | 1 s | stilt | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO WALK` | 0.06% |
| asymmetric | 200 | 10 s | disk | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO WALK` | 0.20% |
| asymmetric | 200 | 10 s | rtilt | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 0.28% |
| asymmetric | 200 | 10 s | stilt | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO GREEDY` | 0.01% |
| asymmetric | 200 | 60 s | disk | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `ALPHA prices=NO WALK` | 0.13% |
| asymmetric | 200 | 60 s | rtilt | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO GREEDY` | 0.18% |
| asymmetric | 200 | 60 s | stilt | `ALPHA prices=NO GREEDY`, `ALPHA prices=NO WALK`, `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=NO GREEDY`, `POPMUSIC prices=NO WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | - | - |
| asymmetric | 1000 | 1 s | disk | `POPMUSIC prices=NO WALK` | `POPMUSIC prices=NO GREEDY` | 0.23% |
| asymmetric | 1000 | 1 s | rtilt | `POPMUSIC prices=NO WALK` | `POPMUSIC prices=NO GREEDY` | 8.37% |
| asymmetric | 1000 | 1 s | shop | `POPMUSIC prices=NO WALK` | `ALPHA prices=NO GREEDY` | 15.36% |
| asymmetric | 1000 | 1 s | stilt | `POPMUSIC prices=NO WALK` | `ALPHA prices=NO GREEDY` | 5.46% |
| asymmetric | 1000 | 1 s | super | `ALPHA prices=NO WALK` | `ALPHA prices=NO GREEDY` | 0.05% |
| asymmetric | 1000 | 10 s | disk | `ALPHA prices=YES WALK` | `ALPHA prices=YES GREEDY` | 0.00% |
| asymmetric | 1000 | 10 s | rtilt | `POPMUSIC prices=YES GREEDY` | `POPMUSIC prices=YES WALK` | 0.16% |
| asymmetric | 1000 | 10 s | shop | `POPMUSIC prices=YES GREEDY` | `POPMUSIC prices=YES WALK` | 0.01% |
| asymmetric | 1000 | 10 s | stilt | `ALPHA prices=YES WALK`, `POPMUSIC prices=YES WALK` | `ALPHA prices=YES GREEDY` | 0.07% |
| asymmetric | 1000 | 10 s | super | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK` | `ALPHA prices=NO WALK` | 0.07% |
| asymmetric | 1000 | 60 s | disk | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK` | `POPMUSIC prices=YES GREEDY` | 0.01% |
| asymmetric | 1000 | 60 s | rtilt | `ALPHA prices=YES GREEDY` | `POPMUSIC prices=YES GREEDY` | 0.01% |
| asymmetric | 1000 | 60 s | shop | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK` | `POPMUSIC prices=YES GREEDY` | 0.09% |
| asymmetric | 1000 | 60 s | stilt | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK`, `POPMUSIC prices=YES GREEDY`, `POPMUSIC prices=YES WALK` | `POPMUSIC prices=NO WALK` | 1.80% |
| asymmetric | 1000 | 60 s | super | `ALPHA prices=YES GREEDY`, `ALPHA prices=YES WALK` | `ALPHA prices=NO WALK` | 0.04% |
