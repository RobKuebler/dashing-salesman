# 31: Zoomable map examples of Germany and Europe in the docs

**What to build:** Two example pages in the docs, each with a tour on a real background map that the reader can zoom: all German municipalities along real roads (ticket 30), and the 10,030 European places with at least 10,000 inhabitants (straight lines).

**Blocked by:** 30 (the Germany road tour; the Europe page does not depend on it)

**Status:** ready-for-agent

- [ ] Both pages follow the style of `docs/germany.md`: short explanation, the code, the map embedded in the page with zoom and names on hover.
- [ ] The background is a street map whose terms allow a public docs site (OpenStreetMap tiles with attribution, not Esri). Country outlines show if the tiles do not load.
- [ ] Data sources and licenses are named (GeoNames, OpenStreetMap, Destatis, Natural Earth).
- [ ] Files stay small enough for the repo (simplified road line, a few MB at most per map).
- [ ] The docs build, and both maps are checked in a browser.

## Comments

**2027-01-01, user:** "I wanna have these concrete examples in the docs as well, including underlaying map of Germany/Europe + ability to zoom". A first version of the Europe tour is in `examples/europe/` of the main checkout (`tour.py`, `europe.csv`, uncommitted): read it, do not change it. Ticket 30 draws the road tour into `examples/germany_roads/`.
