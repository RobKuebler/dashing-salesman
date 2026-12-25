# stilt1000.20: which part of ticket 27 costs quality, 2026-12-25

Temporary instrumented builds, not committed: `45719ec` (before), `97bdad5` (now) and `97bdad5` with the `add_prices` call before the search with reversals skipped (no-prices). Seeds 1 to 10, one core, one run each. Cost against before, mean ± standard error; positive is worse. The machine was not reserved for this, but the variants alternate inside each seed.

```
tour 1 s: now against before +0.179 ± 0.085%
tour 1 s: no-prices against before +0.008 ± 0.124%
tour 10 s: now against before +0.096 ± 0.097%
tour 10 s: no-prices against before -0.011 ± 0.065%
fixed 10 s: now against before +0.176 ± 0.076%
fixed 10 s: no-prices against before +0.001 ± 0.043%
```

Both before and now try both searches on this instance.
