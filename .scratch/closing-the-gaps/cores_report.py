"""Tickets 9 to 11: every way to solve against others: cores_report.py [--against pieces,one] RESULTS.jsonl ..."""
import argparse, json, re
from pathlib import Path

from measure import compare


def report(runs, bases=("pieces", "one")):
    """Mean difference in percent with its standard error, negative is shorter, and on how many instances it is."""
    kinds = sorted({re.match("[A-Za-z]*", r["instance"])[0] for r in runs})
    lines = [f"| Way | {' | '.join([f'against {b}' for b in bases] + [f'{k} against {bases[0]}' for k in kinds])} | peak MB |", "|---" * (len(kinds) + len(bases) + 2) + "|"]
    pooled = [{**r, "instance": f"all-{r['instance']}"} for r in runs]

    def cell(table, kind, way, count):
        found = [group for key, group in table.items() if (key[0], key[2]) == (kind, way)]
        if not found:
            return "-"
        differences, error = found[0]["differences"], found[0]["error"]
        text = f"{found[0]['mean']:+.3f}" + (f" ± {error:.3f}" if len(differences) > 1 else "")
        return text + f" ({sum(d < 0 for d in differences)} of {len(differences)})" * count

    against = {base: compare(pooled, base) for base in bases}
    by_kind = compare(runs, bases[0])
    for way in dict.fromkeys(r["variant"] for r in runs):
        peak = max(int(m[1]) for r in runs if r["variant"] == way for m in re.finditer(r"VmHWM:(\d+)kB", " ".join(r["log"])))
        cells = [cell(against[base], "all", way, True) for base in against] + [cell(by_kind, kind, way, False) for kind in kinds]
        lines.append(f"| {way} | {' | '.join(cells)} | {round(peak / 1024)} |")
    return "\n".join(lines)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--against", default="pieces,one")
    p.add_argument("files", nargs="+")
    a = p.parse_args()
    for path in a.files:
        print(f"\n{Path(path).stem}\n\n{report([json.loads(line) for line in open(path)], a.against.split(','))}")
