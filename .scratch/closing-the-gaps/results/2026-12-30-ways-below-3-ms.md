# Several cores below 3 ms per city, 2026-12-30

Ticket [15](../issues/15-use-cores-better-below-3-ms.md), branch `all-cores-proto`, i5-10300H, four threads, one run at a time, by day on an otherwise idle laptop. No run failed or went more than 2 ms over its time.

- **today:** each thread kicks its own tour. **share10, share100:** the same, but all take over the best tour 10 or 100 times per run.
- **mix:** one thread kicks, three combine tours, the better result wins. **combine:** all four combine.
- **pieces:** each thread searches a piece of one tour, as from 10,000 cities on.

## Tour length

[ways.py](../ways.py). Percent above the optimum (TSPLIB) or above the best tour of any run here: mean (worst). TSPLIB: five seeds. Uniform and clustered: four instances with 2,000 and 5,000 cities, one seed. Tiny clusters: four instances with 600 and 2,000 cities, three seeds, 12 clusters a thousandth as wide as the map.

| Instances | Time | today | share10 | share100 | pieces | mix | combine |
|---|---|---|---|---|---|---|---|
| pr1002 | 0.2 s | 0.064 (0.15) | 0.073 (0.21) | 0.224 (0.42) | 0.213 (0.38) | 0.037 (0.10) | 0.045 (0.07) |
| pr1002 | 2 s | 0.000 (0.00) | 0.000 (0.00) | 0.000 (0.00) | 0.060 (0.15) | 0.000 (0.00) | 0.000 (0.00) |
| pcb3038 | 0.2 s | 0.481 (0.60) | 0.449 (0.57) | 0.487 (0.64) | 0.488 (0.63) | 0.611 (0.87) | 0.755 (0.94) |
| pcb3038 | 2 s | 0.252 (0.29) | 0.293 (0.31) | 0.280 (0.34) | 0.310 (0.37) | 0.029 (0.04) | 0.008 (0.02) |
| pcb3038 | 10 s | 0.000 (0.00) | 0.187 (0.25) | 0.206 (0.25) | 0.195 (0.24) | 0.000 (0.00) | 0.000 (0.00) |
| fnl4461 | 0.2 s | 0.464 (0.57) | 0.468 (0.50) | 0.419 (0.47) | 0.392 (0.44) | 0.480 (0.58) | 1.081 (1.27) |
| fnl4461 | 2 s | 0.187 (0.19) | 0.187 (0.20) | 0.192 (0.23) | 0.202 (0.22) | 0.073 (0.09) | 0.038 (0.05) |
| fnl4461 | 10 s | 0.074 (0.09) | 0.082 (0.11) | 0.097 (0.11) | 0.098 (0.11) | 0.002 (0.00) | 0.001 (0.00) |
| uniform | 0.5 ms/city | 0.189 (0.25) | 0.175 (0.21) | 0.171 (0.21) | 0.255 (0.28) | 0.037 (0.07) | 0.026 (0.05) |
| uniform | 1 ms/city | 0.149 (0.22) | 0.129 (0.19) | 0.110 (0.16) | 0.217 (0.37) | 0.002 (0.01) | 0.003 (0.01) |
| uniform | 2 ms/city | 0.078 (0.11) | 0.097 (0.14) | 0.128 (0.17) | 0.163 (0.22) | 0.002 (0.01) | 0.001 (0.00) |
| clustered | 0.5 ms/city | 0.243 (0.48) | 0.316 (0.81) | 0.228 (0.45) | 0.522 (1.71) | 0.113 (0.42) | 0.090 (0.32) |
| clustered | 1 ms/city | 0.057 (0.09) | 0.312 (0.82) | 0.212 (0.44) | 0.380 (1.05) | 0.004 (0.01) | 0.006 (0.01) |
| clustered | 2 ms/city | 0.155 (0.35) | 0.032 (0.05) | 0.092 (0.34) | 0.302 (0.78) | 0.001 (0.00) | 0.000 (0.00) |
| tiny clusters | 0.5 ms/city | 0.011 (0.02) | 0.010 (0.02) | 0.005 (0.01) | 0.013 (0.02) | 0.001 (0.00) | 0.000 (0.00) |
| tiny clusters | 1 ms/city | 0.010 (0.02) | 0.009 (0.02) | 0.007 (0.01) | 0.440 (5.12) | 0.000 (0.00) | 0.000 (0.00) |
| tiny clusters | 1.7 ms/city | 0.008 (0.01) | 0.009 (0.02) | 0.007 (0.02) | 0.010 (0.02) | 0.000 (0.00) | 0.000 (0.00) |
| tiny clusters | 2.8 ms/city | 0.006 (0.01) | 0.006 (0.01) | 0.006 (0.01) | 0.011 (0.02) | 0.000 (0.00) | 0.000 (0.00) |

## Against fast-tsp with four threads

Medians of five seeds. The runs of fast-tsp are those of [ticket 14](2026-12-30-all-cores.md), one to two hours earlier.

| Instance | Time | today | mix | fast-tsp |
|---|---|---|---|---|
| pr1002 | 0.2 s | 0.01 | 0.03 | 0.23 |
| pcb3038 | 0.2 s | 0.45 | 0.61 | 0.29 |
| fnl4461 | 0.2 s | 0.48 | 0.47 | 0.50 |
| pcb3038 | 2 s | 0.25 | 0.02 | 0.11 |
| fnl4461 | 2 s | 0.19 | 0.07 | 0.09 |
| pcb3038 | 10 s | 0.00 | 0.00 | 0.03 |
| fnl4461 | 10 s | 0.07 | 0.00 | 0.03 |

pr1002 at 0.2 s varies a lot from batch to batch: today's way had 0.16 in ticket 14.

## Does it find the route between the tiniest clusters?

[tiny_clusters.py](../tiny_clusters.py), the maps of the test `finds_the_best_route_between_clusters`, a millionth as wide as the map. Runs that miss the best route, over 0.5 and 1 ms per city, and 2.8 for the round trips with 600 cities:

| Instances | today | mix, 4 threads | mix, 2 threads | combine, 4 threads | combine, 1 thread |
|---|---|---|---|---|---|
| 600 cities, round trip | 0 of 60 | 0 of 60 | 0 of 60 | 0 of 60 | 0 of 60 |
| 600 cities, path | 0 of 20 | 0 of 20 | 0 of 20 | 0 of 20 | 0 of 20 |
| 2,000 cities, round trip | 0 of 16 | 0 of 16 | 0 of 16 | 0 of 16 | 3 of 16, up to 1.2% longer |

The failures of ticket 11 at 600 cities did not show up again. At 2,000 cities they do, with one thread that only combines.

## Not measured

Matrices, tour length of paths, the mix on two threads apart from the route, 5,000 to 10,000 cities, and between 0.07 and 0.45 ms per city only pr1002 at 0.2 ms.
