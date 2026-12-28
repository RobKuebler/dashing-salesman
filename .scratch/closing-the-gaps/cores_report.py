"""Ticket 10: every way to use the cores against "pieces" and against "one": cores_report.py RESULTS.jsonl ..."""
import json, re, sys
from pathlib import Path

from measure import compare


def report(runs):
    """Mean difference in percent, negative is shorter, and on how many instances it is."""
    kinds = sorted({r["instance"][0] for r in runs})
    lines = [f"| Way | against pieces | against one | {' | '.join(f'{k} against pieces' for k in kinds)} | peak MB |", "|---" * (len(kinds) + 4) + "|"]
    pooled = [{**r, "instance": f"all-{r['instance']}"} for r in runs]

    def cell(table, kind, way, count):
        found = [group for key, group in table.items() if (key[0], key[2]) == (kind, way)]
        if not found:
            return "-"
        differences = found[0]["differences"]
        return f"{found[0]['mean']:+.3f}" + f" ({sum(d < 0 for d in differences)} of {len(differences)})" * count

    against = {base: compare(pooled, base) for base in ("pieces", "one")}
    by_kind = compare(runs, "pieces")
    for way in dict.fromkeys(r["variant"] for r in runs):
        peak = max(int(m[1]) for r in runs if r["variant"] == way for m in re.finditer(r"VmHWM:(\d+)kB", " ".join(r["log"])))
        cells = [cell(against[base], "all", way, True) for base in against] + [cell(by_kind, kind, way, False) for kind in kinds]
        lines.append(f"| {way} | {' | '.join(cells)} | {round(peak / 1024)} |")
    return "\n".join(lines)


if __name__ == "__main__":
    for path in sys.argv[1:]:
        print(f"\n{Path(path).stem}\n\n{report([json.loads(line) for line in open(path)])}")
