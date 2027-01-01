"""First tours against a 10 s solve, 10,000 cities. For the table in docs/solve/background.md."""
import time
import numpy as np, dashing_salesman as ds
n=10000
for kind in('uniform','clustered'):
    for s in(1,2):
        r=np.random.default_rng(s)
        xy=r.random((n,2))*1e6 if kind=='uniform' else r.random((100,2))[r.integers(0,100,n)]*1e6+r.normal(size=(n,2))*1e4
        i=ds.Instance.from_coordinates(xy); best=i.solve(time_budget=10,threads=1).cost
        for m in('nearest_city','greedy_edge_matching','regret_insertion','cheapest_insertion'):
            t=time.perf_counter(); c=getattr(i,m)().cost; print(kind,s,m,f'{100*(c/best-1):.1f}% {time.perf_counter()-t:.3f}s',flush=True)
