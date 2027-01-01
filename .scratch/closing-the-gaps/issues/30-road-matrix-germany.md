# 30: A real road matrix: all German municipalities

**What to build:** A comparison on a real road matrix of all German municipalities (about 11,000), and two fixes of "Known limits" on the performance page.

**Blocked by:** none

**Status:** resolved

- [x] Municipalities with coordinates from the official list (Destatis). Places without a road connection (islands without a car ferry) are left out and listed.
- [x] Road matrix from a local OSRM on the Germany extract of download.geofabrik.de, through roads only if all streets do not fit in memory. Reproducible by a script in the repo. Sources and licenses are named.
- [x] `solve`, LKH, linkern, fast-tsp and OR-Tools as in tickets 23 and 27, cuOpt and GA-EAX left out. Same fairness rules: only parse time is given back. A solver without a tour in time or out of memory is listed with the reason.
- [x] Measured with one benchmark at a time, every command with a memory limit.
- [x] Performance page: the new results, and "No real road matrix" goes.
- [x] Performance page: the entry "About 1 million cities" goes (it compares with a version that was never released).
- [x] Performance page: "Matrices with random costs": entry removed, not measured again (user, 2027-01-01).

## Comments

**2027-01-01, user:** agreed to the downloads: the Germany extract (about 4 GB), the OSRM container image `ghcr.io/project-osrm/osrm-backend`, `osmium-tool` and the municipality list. Sizes are estimates: check before downloading and ask if much larger. The public OSRM server is not used for this.

**2027-01-01, user:** drop the random-costs case for now. The last checkbox became "entry removed, not measured again".

## Answer

[Results](../results/2027-01-01-germany.md). 10,743 municipalities, through roads plus the streets around ferry terminals, 8 car-free places left out. `solve` is shortest at 10 s and 60 s (0.04% above the best tour at 60 s, LKH 0.37%). At 1 s it only has its first tour (26%), and fast-tsp is far better (5.5%).
