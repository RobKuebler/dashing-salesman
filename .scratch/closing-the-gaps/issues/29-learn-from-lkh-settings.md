# 29: See whether LKH's winning settings teach us something

**What to build:** A short look at which of LKH's 8 matrix settings (`CANDIDATE_SET_TYPE`, `SUBGRADIENT`, `INITIAL_TOUR_ALGORITHM`) win in the setting choices of tickets 22, 23, 27 and 28. A clear, consistent winner that `solve` does not already do becomes a proposal with its own ticket.

**Blocked by:** 27, 28

**Status:** ready-for-agent

- [ ] Table: winner per size, time limit and kind, with the margin to the other settings. Only recorded runs, nothing new is measured.
- [ ] A verdict: worth trying in the library, or not.
- [ ] LKH's source is not read. Ideas come from published papers only.

## Comments

**2027-01-01, user:** asked whether we can learn from LKH's parameters and wanted this as an issue. Where LKH is ahead so far: stilt at 10 and 60 s (0.03 to 0.06%) and 1 million uniform cities at 500 s (about 0.11%), which may come from its search moves rather than settings (not tested).
