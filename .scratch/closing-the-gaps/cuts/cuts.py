"""Throwaway: how much of the root gap do cuts close? (ticket 05)

    python cuts.py NAME.tsp ROOT_BOUND

The LP starts with all pairs of cities as columns. After the subtour step it keeps the edges left: those
whose reduced cost is within the gap, so no tour as cheap as the optimal one uses another.
An x is a dict from an edge (i, j), i < j, to its value. A cut says lhs >= rhs.
"""

import csv
import math
import pickle
import sys
from itertools import combinations
from pathlib import Path
from typing import NamedTuple

import networkx as nx

BENCH = Path(__file__).parents[2] / "tsp-solver/bench"
# The instances are not in git, only in the main checkout.
DATA = Path("/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/exact")
EPS = 1e-4


class Cut(NamedTuple):
    coefficients: dict
    rhs: float
    sets: tuple  # the set of a subtour cut; a blossom's handle; a comb's handle and teeth


def edge(i, j):
    return (i, j) if i < j else (j, i)


def lhs(coefficients, x):
    return sum(c * x.get(e, 0.0) for e, c in coefficients.items())


def delta(n, s):
    return [edge(i, j) for i in s for j in range(n) if j not in s]


def weight(x, s):
    return sum(v for (i, j), v in x.items() if (i in s) != (j in s))


def graph(n, x, capacity):
    g = nx.Graph()
    g.add_nodes_from(range(n))
    g.add_edges_from((i, j, {"capacity": capacity(v)}) for (i, j), v in x.items() if capacity(v) > 1e-9)
    return g


def tree_sides(g):
    """One side of each cut in the Gomory-Hu tree of g."""
    tree = nx.gomory_hu_tree(g)
    for a, b in list(tree.edges):
        weight_ = tree[a][b]["weight"]
        tree.remove_edge(a, b)
        yield frozenset(nx.node_connected_component(tree, a))
        tree.add_edge(a, b, weight=weight_)


def subtours(n, x):
    """Exact: x(delta(S)) >= 2."""
    g = graph(n, x, lambda v: v)
    parts = [frozenset(p) for p in nx.connected_components(g)]
    sides = parts if len(parts) > 1 else [s for s in tree_sides(g) if weight(x, s) < 2 - EPS]
    return [Cut(dict.fromkeys(delta(n, s), 1), 2, (s,)) for s in sides]


def blossoms(n, x):
    """Exact (Letchford, Reinelt, Theis 2008): x(delta(H) - F) - x(F) >= 1 - |F| with |F| odd."""
    found = []
    for h in tree_sides(graph(n, x, lambda v: min(v, 1 - v))):
        around = [e for e in x if (e[0] in h) != (e[1] in h)]
        if not around:
            continue
        f = {e for e in around if x[e] > 0.5}
        if len(f) % 2 == 0:
            f ^= {min(around, key=lambda e: abs(2 * x[e] - 1))}
        if sum(1 - x[e] if e in f else x[e] for e in around) < 1 - EPS:
            coefficients = {e: -1 if e in f else 1 for e in delta(n, h)}
            found.append(Cut(coefficients, 1 - len(f), (h,)))
    return found


def grown(n, x, largest=12):
    """Sets grown from each city by always adding the city with the most x into the set."""
    near = [{} for _ in range(n)]
    for (i, j), v in x.items():
        near[i][j] = near[j][i] = v
    for start in range(n):
        s, links = {start}, dict(near[start])
        while links and len(s) < min(largest, n - 2):
            u = max(links, key=links.get)
            s.add(u)
            del links[u]
            for w, v in near[u].items():
                if w not in s:
                    links[w] = links.get(w, 0) + v
            yield frozenset(s)


def combs(n, x):
    """Heuristic, simple teeth: x(delta(H)) + sum of x(delta(T)) >= 3 t + 1 with t >= 3 odd."""
    x = {e: v for e, v in x.items() if v > 1e-9}
    pool = set(grown(n, x)) | {frozenset(e) for e in x} | set(tree_sides(graph(n, x, lambda v: v)))
    teeth = sorted(((weight(x, t), sorted(t), t) for t in pool if 2 <= len(t) <= n - 2), key=lambda c: c[:2])
    teeth = [(w, t) for w, _, t in teeth if w < 3 - EPS]

    handles = set(tree_sides(graph(n, x, lambda v: min(v, 1 - v)))) | set(grown(n, x))
    fractional = {e: v for e, v in x.items() if EPS < v < 1 - EPS}
    for least, among in [(0, fractional), (0.3, fractional), (0.15, x), (0.3, x), (0.45, x)]:
        g = graph(n, {e: v for e, v in among.items() if v > least}, lambda v: v)
        handles |= {frozenset(p) for p in nx.connected_components(g) if len(p) > 2}
    near = graph(n, x, lambda v: v)
    handles |= {h ^ {u} for h in list(handles) for u in {w for v in h for w in near[v]}}

    found = {}
    for h in handles:
        if not 3 <= len(h) <= n - 3:
            continue
        chosen, used = [], set()
        for w, t in teeth:  # disjoint, smallest first: each one lowers the left side minus 3 t
            inside = len(t & h)
            if inside and inside < len(t) and (inside == 1 or len(t) - inside == 1) and used.isdisjoint(t):
                chosen.append((w, t))
                used |= t
        if len(chosen) % 2 == 0:
            chosen = chosen[:-1]
        if len(chosen) < 3:
            continue
        slack = weight(x, h) + sum(w - 3 for w, _ in chosen) - 1
        if slack < -EPS:
            found[h] = (slack, [t for _, t in chosen])
    cuts = []
    for h, (_, chosen) in sorted(found.items(), key=lambda c: (c[1][0], sorted(c[0])))[:100]:
        coefficients = {}
        for s in (h, *chosen):
            for e in delta(n, s):
                coefficients[e] = coefficients.get(e, 0) + 1
        cuts.append(Cut(coefficients, 3 * len(chosen) + 1, (h, *chosen)))
    return cuts


class Relaxation:
    def __init__(self, cost, n, tour):
        import highspy

        self.n, self.tour = n, tour
        self.edges = list(combinations(range(n), 2))
        self.column = {e: k for k, e in enumerate(self.edges)}
        self.lp = highspy.Highs()
        self.lp.setOptionValue("output_flag", False)
        self.lp.setOptionValue("threads", 1)
        self.lp.addVars(len(self.edges), [0.0] * len(self.edges), [1.0] * len(self.edges))
        for k, e in enumerate(self.edges):
            self.lp.changeColCost(k, cost(*e))
        for i in range(n):
            self.add(Cut(dict.fromkeys(delta(n, {i}), 1), 2, ()), upper=2)
        self.added = []

    def add(self, cut, upper=math.inf):
        assert lhs(cut.coefficients, self.tour) >= cut.rhs - 1e-9, f"the optimal tour violates {cut.sets}"
        index, values = [], []
        for e, c in cut.coefficients.items():
            if e in self.column:
                index.append(self.column[e])
                values.append(c)
        self.lp.addRow(cut.rhs, upper, len(index), index, values)

    def keep(self, edges):
        """Drops the other columns."""
        drop = [k for k, e in enumerate(self.edges) if e not in edges]
        self.lp.deleteCols(len(drop), drop)
        self.edges = [e for e in self.edges if e in edges]
        self.column = {e: k for k, e in enumerate(self.edges)}

    def useful(self, optimum):
        """The edges a tour as cheap as the optimal one can have, by their reduced costs."""
        reduced = self.lp.getSolution().col_dual
        most = optimum - self.lp.getObjectiveValue() + 1e-6
        return {e for k, e in enumerate(self.edges) if reduced[k] <= most or e in self.tour}

    def solve(self, *separators, after_round=lambda: None):
        """Adds cuts until none of the separators finds one. Returns the bound."""
        while True:
            self.lp.run()
            assert self.lp.modelStatusToString(self.lp.getModelStatus()) == "Optimal"
            values = self.lp.getSolution().col_value
            x = {e: values[k] for k, e in enumerate(self.edges) if values[k] > 1e-9}
            for separate in separators:
                cuts = separate(self.n, x)
                if cuts:
                    break
            else:
                return self.lp.getObjectiveValue()
            for cut in cuts:
                self.add(cut)
            self.added += [(separate.__name__, cut) for cut in cuts]
            after_round()


def main(name, root):
    import dashing_salesman

    text = (DATA / name).read_text().split("NODE_COORD_SECTION")[1].split("EOF")[0]
    xy = [[float(v) for v in line.split()[1:]] for line in text.strip().splitlines()]
    with open(BENCH / "exact.tsv") as table:
        optimum = next(float(r[2]) for r in csv.reader(table, delimiter="\t") if r[0] == name)
    instance = dashing_salesman.Instance.from_coordinates(xy, metric="rounded")
    for seed in range(8):
        trip = instance.solve(5, seed=seed, threads=1)
        if trip.cost == optimum:
            break
    assert trip.cost == optimum, f"the search found {trip.cost}, the optimum is {optimum}"
    order = trip.order.tolist()
    tour = {edge(a, b): 1.0 for a, b in zip(order, order[1:] + order[:1])}

    relaxation = Relaxation(lambda i, j: int(math.dist(xy[i], xy[j]) + 0.5), len(xy), tour)
    print(f"{name}: optimum {optimum:.0f}, root {root:.2f}, gap {100 * (optimum / root - 1):.3f}%", flush=True)
    saved = Path(__file__).parent / ".venv" / f"{name}.cuts"
    # shortcut: saved cuts outlive code changes; delete the .cuts files after changing a separation.
    saved.parent.mkdir(exist_ok=True)
    done, kept = 0, None
    if saved.exists():
        done, kept, added = pickle.loads(saved.read_bytes())
        if kept:
            relaxation.keep(kept)
        for _, cut in added:
            relaxation.add(cut)
        relaxation.added = added

    def save():
        saved.write_bytes(pickle.dumps((done, kept, relaxation.added)))

    for number, (step, separators) in enumerate([
        ("subtours", [subtours]),
        ("blossoms", [subtours, blossoms]),
        ("combs", [subtours, blossoms, combs]),
    ]):
        if number < done:
            continue
        bound = relaxation.solve(*separators, after_round=save)
        assert bound <= optimum + 1e-6, f"{bound} is above the optimum"
        counts = {k: sum(1 for kind, _ in relaxation.added if kind == k) for k in ("subtours", "blossoms", "combs")}
        print(f"  {step}: bound {bound:.2f}, gap {100 * (optimum / bound - 1):.3f}%, cuts so far {counts}", flush=True)
        if step == "subtours":
            print(f"  LP - root = {bound - root:.2f} ({100 * (bound / root - 1):.4f}%)")
            assert -1e-6 * root <= bound - root <= 1e-4 * root, "the subtour bound is not the root bound"
            kept = relaxation.useful(optimum)
            relaxation.keep(kept)
            print(f"  edges left: {len(kept)} of {len(xy) * (len(xy) - 1) // 2}")
        done = number + 1
        save()


if __name__ == "__main__":
    main(sys.argv[1], float(sys.argv[2]))
