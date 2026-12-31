"""Ticket 18: checks the two rules for merging on the results of tune.py.

usage: PYTHON merge_rules.py RESULTS.jsonl [CHECK.jsonl]   (CHECK: groups over the limit, measured again with 10 new seeds)

Each number is the mean percent against `main` over instances (each the mean of its seeds) ± standard error; below 0 is shorter.
"""
import json
import statistics
import sys
from collections import defaultdict

LIMIT = 0.02


def size(name):
    return int(name[1:].split(".")[0]) if name[0] in "ECGRX" and name[1].isdigit() else 0


def kind(name):
    if not size(name):
        return "matrices"
    return {"E": "uniform", "C": "clustered", "X": "tiny clusters"}.get(name[0], "other")


def differences(file):
    """{(large, kind, step): {way: {name: mean percent against main}}}, only seeds that both have"""
    cost = {}
    for r in map(json.loads, open(file)):
        cost[r["variant"].split(":")[0], r["name"], r["step"], r["seed"]] = r["cost"]
    seeds = defaultdict(list)
    for (way, name, step, seed), c in cost.items():
        if way != "main" and ("main", name, step, seed) in cost:
            seeds[way, name, step].append(100 * (c / cost["main", name, step, seed] - 1))
    groups = defaultdict(lambda: defaultdict(dict))
    for (way, name, step), d in seeds.items():
        groups[size(name) if size(name) >= 100_000 else 0, kind(name), step][way][name] = statistics.mean(d)
    return groups


def mean(values):
    values = list(values)
    error = statistics.stdev(values) / len(values) ** 0.5 if len(values) > 1 else float("nan")
    return statistics.mean(values), error


def report(groups, title):
    ways = sorted({way for group in groups.values() for way in group})
    print(f"{title}\n\n| Cities | Instances | Time per city |", " | ".join(ways), "|\n|---|---|---|" + "---|" * len(ways))
    for (large, name, step), group in sorted(groups.items()):
        cells = []
        for way in ways:
            if way not in group:
                cells.append("-")
                continue
            m, error = mean(group[way].values())
            over = m > LIMIT and large < 1_000_000 and name != "other"
            cells.append(f"{m:+.3f} ± {error:.3f}" + (" OVER" if over else ""))
        print(f"| {large or 'below 100,000'} | {name} | {step:g} |", " | ".join(cells), "|")
    for label, sizes in [("below 100,000", [0]), ("100,000", [100_000]), ("1,000,000", [1_000_000])]:
        cells = []
        for way in ways:
            values = [d for (large, *_), group in groups.items() if large in sizes for d in group.get(way, {}).values()]
            cells.append("{:+.4f} ± {:.4f} ({:.1f} errors)".format(*(m := mean(values)), m[0] / m[1]) if len(values) > 1 else "-")
        print(f"| all {label} | | |", " | ".join(cells), "|")
    print()


if __name__ == "__main__":
    for file, title in zip(sys.argv[1:], ["Measured", "Measured again"]):
        report(differences(file), title)
