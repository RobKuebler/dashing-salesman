# How distances are represented

Type: grilling
Status: open
Blocked by: none
Map: ../map.md

## Question

Are costs integers or floating point, and are they computed on demand or stored?

- Which number types does the user pass, and which does the search use internally?
- What does "proven optimal" mean when costs are floating point?
- How are forbidden edges and locked edges represented without overflow?
- How does a dummy city work with coordinate input and candidate sets, given that it has no coordinates?
- Do rivals need integer costs, and does a fair comparison therefore need the same rounding? (See ticket 01.)
- Which coordinate metrics are supported?

Raised by ticket 01:

- Must the search optimise TSPLIB's rounded integer distances natively? Without that, results cannot be compared with published optima.
- What is the size limit for matrix input, and therefore for asymmetric instances? At 100,000 cities a matrix takes 20 GB at 16 bits and 40 GB at 32 bits.
- How are candidate sets built for matrix input, where there is no geometry to use?
