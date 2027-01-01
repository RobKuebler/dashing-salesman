"""The benchmark tables mark their winners.

After changing numbers, `python tests/test_tables.py` marks them anew.
"""

import re
from pathlib import Path

PAGE = Path(__file__).parent.parent / "docs/performance.md"
LABELS = {"Instance", "Cities", "Time", "Reference"}


def cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def mark(values):
    """Bold the smallest value, ties too, unless all are equal. Returns the texts and which won."""
    plain = [value.strip("*") for value in values]
    # "no tour" and "no path" lose, "-" did not run.
    numbers = [None if v == "-" else float("inf") if v.startswith("no ") else float(v) for v in plain]
    run = [n for n in numbers if n is not None]
    all_equal = len(run) > 1 and len(set(run)) == 1
    won = [not all_equal and n is not None and n == min(run) for n in numbers]
    return [f"**{v}**" if w else v for v, w in zip(plain, won)], won


def marked_table(lines):
    head = cells(lines[0])
    rows = [row for row in map(cells, lines[2:]) if row[0] != "Rows won"]
    contestants = [i for i, name in enumerate(head) if name not in LABELS]
    # Either each cell holds "a / b", or each column is a contestant of its own.
    combined = " / " in rows[0][contestants[0]]
    if not (combined or "`solve`" in head or "3.0.15, threads" in head):
        return lines
    counts = {}
    for row in rows:
        for group in [[i] for i in contestants] if combined else [contestants]:
            if combined and row[group[0]] == "-":
                continue
            values = row[group[0]].split(" / ") if combined else [row[i] for i in group]
            texts, won = mark(values)
            total = counts.setdefault(group[0], [0] * len(won))
            counts[group[0]] = [t + w for t, w in zip(total, won)]
            if combined:
                row[group[0]] = " / ".join(texts)
            else:
                for i, text in zip(group, texts):
                    row[i] = text
    won = ["Rows won"] + [""] * (len(head) - 1)
    for first, total in counts.items():
        if combined:
            won[first] = " / ".join(map(str, total))
        else:
            for i, count in zip(contestants, total):
                won[i] = str(count)
    return lines[:2] + ["| " + " | ".join(row) + " |" for row in rows + [won]]


def marked(text):
    return re.sub(r"(?:^\|.*\n)+", lambda table: "\n".join(marked_table(table[0].splitlines())) + "\n", text, flags=re.MULTILINE)


def test_winners_are_marked():
    text = PAGE.read_text(encoding="utf-8")
    assert marked(text) == text


def test_a_dash_for_the_whole_cell_does_not_shorten_the_count():
    table = ["| Instance | 1 s |", "|---|---|", "| a | 1 / 2 |", "| b | - |"]
    assert marked_table(table)[-1] == "| Rows won | 1 / 0 |"


def test_mark():
    assert mark(["0.00", "**0.17**", "0.00", "no tour", "-"])[0] == ["**0.00**", "0.17", "**0.00**", "no tour", "-"]
    assert mark(["**0.00**", "0.00"])[0] == ["0.00", "0.00"]
    assert mark(["2.059", "no tour"])[0] == ["**2.059**", "no tour"]


if __name__ == "__main__":
    PAGE.write_text(marked(PAGE.read_text(encoding="utf-8")), encoding="utf-8")
