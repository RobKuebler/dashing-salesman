"""Runs the patched solver with single parts switched off, three runs at a time. Leave the computer
alone meanwhile, because the runs go by the clock. Takes about 11 minutes with 4 cores.

usage: ablation.py PROGRAM OUT.jsonl [timed | reference | clustered]
"""

import json
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

program, out, *part = sys.argv[1:]
CITIES = 10_000
VARIANTS = ["", "prices", "route", "temperature", "aim", "4-opt", "4-opt,3-opt", "kicks", "search"]


def instance(kind, number):
    random = np.random.default_rng(100 + number)
    if kind == "uniform":
        return 1e6 * random.random((CITIES, 2))
    centers = 1e6 * random.random((100, 2))
    return centers[random.integers(0, 100, CITIES)] + random.normal(0, 1e4, (CITIES, 2))


def run(job):
    file, off, seconds, seed = job
    done = subprocess.run(
        [program, file, str(seconds), str(seed)], env=os.environ | {"OFF": off}, capture_output=True, text=True, check=True
    )
    return dict(instance=Path(file).stem, off=off, seconds=seconds, seed=seed, cost=float(done.stdout), log=done.stderr.split())


with tempfile.TemporaryDirectory() as folder, open(out, "w") as results, ThreadPoolExecutor(3) as pool:
    files = []
    more = part == ["clustered"]
    for kind in ["clustered"] if more else ["uniform", "clustered"]:
        for number in range(3, 11) if more else range(3):
            files.append(f"{folder}/{kind}{number}.txt")
            np.savetxt(files[-1], instance(kind, number))
    jobs = [(file, off, 10, seed) for seed in [1, 2] for file in files for off in VARIANTS]
    # What the excess is measured against, together with all other runs.
    reference = [(file, "", 60, seed) for seed in [3, 4] for file in files]
    # Differences on clustered instances need more of them.
    paired = [(file, off, 10, seed) for seed in [1, 2] for file in files for off in ["", "prices", "4-opt"]]
    jobs = {"timed": jobs, "reference": reference, "clustered": paired}[part[0]] if part else jobs + reference
    for result in pool.map(run, jobs):
        print(json.dumps(result), file=results, flush=True)
