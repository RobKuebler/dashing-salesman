"""Ticket 14: variants on asymmetric instances, one run at a time on core 2: asym.py BUDGET INST,INST SEEDS 'flags' 'flags' ...
Prints % above the known optimum (* best seen in any run, + Held-Karp bound) and kicks/s in thousands. Runs are kept in t14/runs.jsonl."""
import json, re, resource, statistics as st, subprocess, sys
from pathlib import Path
H = Path(__file__).resolve().parent
W = H.parent / "bench/work"
T = W / "t14"
G = W / "atsp/atspgens"
def table(f): return {l.split()[0]: float(l.split()[1]) for l in f.read_text().splitlines() if l.strip()}
OPT = {**table(G / "optvals"), **{i.split()[0]: float(i.split()[2]) for i in (W / "real/forftp/optvals").read_text().splitlines() if i.strip() and not i.split()[0] == "s"}, "ftv170": 2755, "rbg443": 2720}
HK = table(G / "hkbounds")
def path(i): return next(p for p in (T / f"inst/{i}.mat", W / f"inst/{i}.mat", W / f"t09/{i}.mat", T / f"real/{i}.mat") if p.exists())
def ref(i):
    if i in OPT: return OPT[i], ""
    seen = [r["raw"] for r in map(json.loads, (T / "runs.jsonl").read_text().splitlines()) if r["inst"] == i]
    return min(seen), "*"
if __name__ == "__main__":
    resource.setrlimit(resource.RLIMIT_AS, (1_500_000_000,) * 2)  # inherited by every run
    budget, insts, seeds, flags = sys.argv[1], sys.argv[2].split(","), int(sys.argv[3]), sys.argv[4:]
    BASE = "--cand 8 --breadth 8,8 --kick walk --steps 10 --temp 0.3"
    res = {}
    for s in range(1, seeds + 1):
        for i in insts:
            for f in flags:
                p = subprocess.run(["taskset", "-c", "2", T / "proto" if (T / "proto").exists() else H / "target/release/proto", path(i), "--budget", budget, "--seed", str(s), *BASE.split(), *f.split(), "--out", T / "tour"], capture_output=True, text=True)
                assert p.returncode == 0, p.stderr[-800:]
                g = dict(re.findall(r"(\w+)[=:] ?([\d.e+-]+)", p.stderr))
                tour = [int(x) for x in (T / "tour").read_text().split()]
                r = dict(inst=i, flags=f, budget=float(budget), seed=s, raw=float(g["cost"]), kicks=int(g["kicks"]), search=float(g["search_s"]), cand=float(g["t_cand"]), n=len(tour), descent=float(g["descent_cost"]))
                assert len(set(tour)) == len(tour)
                res.setdefault((f, i), []).append(r)
                with (T / "runs.jsonl").open("a") as o: o.write(json.dumps(r) + "\n")
    print(f"{budget + ' s, seeds ' + str(seeds):58}" + "".join(f"{i:>15}" for i in insts) + "   mean")
    for f in flags:
        x = [st.median(100 * (r["raw"] / ref(i)[0] - 1) for r in res[f, i]) for i in insts]
        print(f"{f[-58:]:58}" + "".join(f"{v:8.2f}{ref(i)[1]:1}{st.median(r['kicks'] / r['search'] for r in res[f, i]) / 1000:5.0f}k" for v, i in zip(x, insts)) + f"{st.mean(x):7.2f}", flush=True)
