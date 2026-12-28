"""The model's local search from three first tours: python starts_local_search.py CITIES SEED, from the repo root."""
import sys; sys.path.insert(0,'docs/figures')
import draw,model,numpy as np,dashing_salesman as ds
n,seed=int(sys.argv[1]),int(sys.argv[2]); xy=draw.uniform(n,seed); i=ds.Instance.from_coordinates(np.ascontiguousarray(xy,float)); best=i.solve(time_budget=2).cost
q,_,_=model.prepared(xy); first=list(q.order)
for name,o in[('greedy',first),('nearest',i.nearest_city().order),('regret',i.regret_insertion().order)]:
    o=[int(c) for c in o]; q.set(o); q.queue=list(o); a=q.length(); moves=sum(1 for _ in q.local_search()); print(n,seed,name,f'start {100*(a/best-1):.1f} after {100*(q.length()/best-1):.2f} moves {moves}',flush=True)
