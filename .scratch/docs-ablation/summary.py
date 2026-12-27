"""Prints the mean excess of every variant over the best tour in any run. usage: summary.py RESULTS.jsonl"""

import json
import sys
from collections import defaultdict

runs = [json.loads(line) for line in open(sys.argv[1])]
best = defaultdict(lambda: float("inf"))
for run in runs:
    best[run["instance"]] = min(best[run["instance"]], run["cost"])
excess, kicks = defaultdict(list), defaultdict(list)
for run in runs:
    key = (run["seconds"], run["off"], run["instance"].rstrip("0123456789"))
    excess[key].append(100 * (run["cost"] / best[run["instance"]] - 1))
    kicks[key].append([int(part.split("=")[1]) for part in run["log"] if part[:5] in ("local", "route")])
for key, values in sorted(excess.items()):
    mean = lambda numbers: sum(numbers) / len(numbers)
    print(*key, f"mean={mean(values):.2f} from {min(values):.2f} to {max(values):.2f}", [round(mean(k)) for k in zip(*kicks[key])])
