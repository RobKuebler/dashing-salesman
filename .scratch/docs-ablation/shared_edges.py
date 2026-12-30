"""How many edges two locally optimal tours share, and how many of those are in the best tour.
For docs/solve/many-tours.md. usage, from the repo root: python .scratch/docs-ablation/shared_edges.py CITIES SEED"""
import random
import sys

sys.path.insert(0, "docs/figures")
import dashing_salesman as ds
import draw
import model

cities, seed = map(int, sys.argv[1:])
xy = draw.uniform(cities, seed)
exact = ds.Instance.from_coordinates(xy).solve_exact(time_budget=40)
best = model.edges_of([int(city) for city in exact.order])
tours = draw.raise_population(model.prepared(xy)[0], 30, seed)
pairs = list(zip(tours, tours[1:] + tours[:1]))
shared = sum(len(a & b) for a, b in pairs)
apart = sum(len(a - b) for a, b in pairs)
print(cities, seed, "proven" if exact.proven_optimal else "NOT PROVEN", f"shared {100 * shared / (shared + apart):.1f}%",
      f"of them in the best tour {100 * sum(len(a & b & best) for a, b in pairs) / shared:.1f}%",
      f"of the others {100 * sum(len((a - b) & best) for a, b in pairs) / apart:.1f}%")
