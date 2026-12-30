"""PROTOTYPE for ticket 17: EAX with less time and more cities than today, with and without the crossed tour. About 50 minutes.

usage: as crossing.py, which does the work

mix is what solve does from 0.4 ms per city up to 10,000 cities, here without these limits. feedN kicks and crosses for
N percent of the time on all threads, then combines on all of them, beginning with the result.
The generated instances set the limits. TSPLIB only shows where we are.
"""
import sys

import crossing

crossing.WAYS = ["today", "cross3", "mix", "feed10", "feed30", "fast-tsp"]
crossing.TSPLIB = {"pcb3038": [0.2, 0.5, 1], "fnl4461": [0.2, 1], "xmc10150": [1, 3, 10], "d18512": [2, 10]}
crossing.GENERATED = {
    "uniform, 3,000": ["E3000.11", "E3000.12"],
    "uniform, 10,000": ["E10000.11", "E10000.12"],
    "uniform, 30,000": ["E30000.11"],
    "clustered, 3,000": ["C3000.11", "C3000.12"],
    "clustered, 10,000": ["C10000.11", "C10000.12"],
    "clustered, 30,000": ["C30000.11"],
}
crossing.PER_CITY = [0.1, 0.2, 0.3, 0.5, 1]

if __name__ == "__main__":
    mode, file = sys.argv[1:]
    crossing.report(file) if mode == "report" else crossing.run(file, mode == "smoke")
