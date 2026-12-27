"""Draws the pictures and animations of the docs into docs/_static.

usage: draw.py [NAME ...]   (all of them without a name; needs matplotlib and ffmpeg)
"""

import math
import subprocess
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.animation import FFMpegWriter
from matplotlib.collections import LineCollection

import model

OUT = Path(__file__).parent.parent / "_static"
INK, MUTED, FAINT = "#191919", "#666666", "#d5d5d5"
BLUE, ORANGE, AQUA, VIOLET = "#257de0", "#f47230", "#00b894", "#6a4ce2"
plt.rcParams |= {
    "font.family": "sans-serif", "font.size": 11, "text.color": INK, "axes.labelcolor": MUTED,
    "axes.edgecolor": FAINT, "xtick.color": MUTED, "ytick.color": MUTED, "axes.titlesize": 11,
    "axes.titlelocation": "left", "axes.spines.top": False, "axes.spines.right": False,
    "svg.hashsalt": "docs", "svg.fonttype": "path",
}  # fmt: skip


def save(figure, name):
    figure.savefig(OUT / f"{name}.svg", bbox_inches="tight", metadata={"Date": None})
    plt.close(figure)


class Film:
    """An animation. `show()` adds the figure as it is, for some seconds."""

    FPS = 20

    def __init__(self, figure, name):
        self.figure, self.file = figure, OUT / f"{name}.mp4"
        self.writer = FFMpegWriter(self.FPS, codec="libx264", extra_args=["-pix_fmt", "yuv420p", "-crf", "24", "-movflags", "+faststart"])
        self.writer.setup(figure, self.file, dpi=160)

    def show(self, seconds):
        for _ in range(max(1, round(seconds * self.FPS))):
            self.writer.grab_frame()

    def end(self):
        self.show(2)
        self.writer.finish()
        # Browsers show this until the animation is started.
        poster = ["-frames:v", "1", "-vf", "scale=iw*0.75:-1", self.file.with_suffix(".jpg")]
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", "5", "-i", self.file, *poster], check=True)
        plt.close(self.figure)


def map_axes(ax, xy, margin=0.04):
    low, high = xy.min(0), xy.max(0)
    pad = margin * (high - low).max()
    ax.set(xlim=(low[0] - pad, high[0] + pad), ylim=(low[1] - pad, high[1] + pad), aspect="equal")
    ax.axis("off")


def dots(ax, xy, size=9, color=INK, **more):
    return ax.scatter(*xy.T, s=size, color=color, zorder=3, linewidths=0, **more)


def lines(ax, xy, edges, color=BLUE, width=1.6, **more):
    segments = [xy[list(edge)] for edge in edges]
    return ax.add_collection(LineCollection(segments, colors=color, linewidths=width, capstyle="round", **more))


def uniform(n=200, seed=1):
    return 100 * np.random.default_rng(seed).random((n, 2))


def clustered(seed, clusters=22, each=8):
    random = np.random.default_rng(seed)
    centers = []
    while len(centers) < clusters:
        new = random.random(2) * 100
        if all(np.hypot(*(new - old)) > 13 for old in centers):
            centers.append(new)
    return np.concatenate([center + random.normal(0, 1.1, (each, 2)) for center in centers])


def finish(search):
    for _ in search.local_search():
        pass


def annealed(search, kicks, start):
    """Yields (left, search, accepted) after every kick."""
    for done in range(kicks):
        left = 1 - done / kicks
        before = (list(search.order), search.length())
        search.kick()
        finish(search)
        yield left, before, search.accept(before, start * left)


def pipeline():
    xy = uniform()
    search, _, start = model.prepared(xy)
    stages = [("1. Cities", [], None), ("2. Greedy start", start, search.length())]
    finish(search)
    stages.append(("3. After the local search", search.edges(), search.length()))
    temperature = 0.3 * search.length() / len(xy)
    for _ in annealed(search, 600, temperature):
        pass
    stages.append(("4. After 600 kicks", search.edges(), search.length()))
    best = stages[-1][2]
    figure, axes = plt.subplots(2, 2, figsize=(8, 8.6))
    for ax, (title, edges, length) in zip(axes.flat, stages):
        map_axes(ax, xy)
        lines(ax, xy, edges)
        dots(ax, xy, 6)
        more = "" if length is None else f"\nlength {length:.0f}" + (f" (+{100 * (length / best - 1):.1f}%)" if length > best + 1e-6 else "")
        ax.set_title(title + (more or "\n "))
    save(figure, "pipeline")


def tree_colors(degrees):
    return [ORANGE if degree == 1 else VIOLET if degree > 2 else FAINT for degree in degrees]


def draw_tree(ax, xy, tree):
    lines(ax, xy, tree.edges, MUTED, 1.4)
    odd = tree.degrees != 2
    dots(ax, xy[~odd], 7, MUTED)
    ax.scatter(*xy[odd].T, s=26, c=np.array(tree_colors(tree.degrees))[odd], zorder=4, linewidths=0)


def tree_legend(figure):
    marks = [plt.Line2D([], [], marker="o", ls="", color=color, ms=6) for color in (ORANGE, VIOLET)]
    figure.legend(marks, ["1 edge (price falls)", "3 or more edges (price rises)"], loc="lower center", ncol=2, frameon=False)


def prices():
    xy = uniform(120, 4)
    d = model.distances(xy)
    rounds = list(model.price_rounds(d))
    figure, ax = plt.subplots(figsize=(6, 6.6))
    figure.subplots_adjust(0.02, 0.07, 0.98, 0.9)
    film = Film(figure, "prices")
    best = -math.inf
    for number, (_, tree) in enumerate(rounds):
        best = max(best, tree.value)
        ax.clear()
        map_axes(ax, xy)
        draw_tree(ax, xy, tree)
        good = (tree.degrees == 2).mean()
        ax.set_title(f"Round {number}: {100 * good:.0f}% of the cities have two edges\nscore {tree.value:.0f}, best so far {best:.0f}")
        figure.legends.clear()
        tree_legend(figure)
        film.show(1.5 if number == 0 else 0.25 if number < 12 else 0.1)
    film.end()

    figure, axes = plt.subplots(1, 2, figsize=(10, 5.4))
    chosen = max(rounds, key=lambda one: one[1].value)[1]
    for ax, title, tree in zip(axes, ["Without prices", "With the best prices"], [rounds[0][1], chosen]):
        map_axes(ax, xy)
        draw_tree(ax, xy, tree)
        ax.set_title(f"{title}: {100 * (tree.degrees == 2).mean():.0f}% have two edges")
    tree_legend(figure)
    save(figure, "trees")


def price_example():
    """Four cities whose cheapest tree is a star. A price of 1 on the hub turns it into a part of the best tour."""
    xy = np.array([(0, 0), (1.6, 2.4), (4.4, 0.2), (2.4, 1)])
    names = "ABCH"
    d = np.round(model.distances(xy), 1)
    star = [(3, 0), (3, 1), (3, 2)]
    path = [(0, 1), (1, 3), (3, 2)]
    prices = np.array([0, 0, 0, 1.0])
    assert {frozenset(e) for e in model.Tree(d, 0 * prices).edges} == {frozenset(e) for e in star}
    assert {frozenset(e) for e in model.Tree(d, prices).edges} == {frozenset(e) for e in path}
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 3.6))
    panels = [
        ("No prices: the tree is a star", star, 0 * prices),
        ("H costs 1 extra: no more junction", path, prices),
        ("One more edge, and it is the best tour", [*path, (0, 2)], None),
    ]
    for ax, (title, edges, price) in zip(axes, panels):
        map_axes(ax, xy, 0.12)
        for a in range(4):
            for b in range(a):
                used = (a, b) in edges or (b, a) in edges
                lines(ax, xy, [(a, b)], BLUE if used else FAINT, 2.6 if used else 1.2)
                extra = 0 if price is None else price[a] + price[b]
                if used or price is not None:
                    ax.text(*xy[[a, b]].mean(0), f"{d[a, b] + extra:.1f}", ha="center", va="center", color=INK if used else MUTED, bbox=dict(color="white", pad=1.5), zorder=4)
        dots(ax, xy, 40)
        for city, (dx, dy) in enumerate([(-0.25, 0), (-0.25, 0.1), (0.25, 0), (0.12, 0.27)]):
            ax.text(*(xy[city] + (dx, dy)), names[city], ha="center", va="center", fontweight="bold", zorder=5)
        ax.set_title(title)
    save(figure, "price-example")


def price_map():
    xy = uniform(120, 4)
    prices, tree = max(model.price_rounds(model.distances(xy)), key=lambda one: one[1].value)
    prices = prices - prices.mean()  # only the differences matter
    figure, ax = plt.subplots(figsize=(7, 5.6))
    map_axes(ax, xy)
    lines(ax, xy, tree.edges, FAINT, 1.4)
    for sign, color, label in [(1, ORANGE, "more expensive than average"), (-1, BLUE, "cheaper than average")]:
        chosen = sign * prices > 0
        ax.scatter(*xy[chosen].T, s=22 * np.abs(prices[chosen]) + 4, color=color, zorder=3, linewidths=0.8, edgecolors="white", label=label)
    legend = ax.legend(frameon=False, loc="upper center", bbox_to_anchor=(0.5, 0.0), ncol=2)
    for handle in legend.legend_handles:
        handle.set_sizes([50])
    save(figure, "price-map")


def candidates():
    # A city at the edge of a dense cluster, with a few others around.
    random = np.random.default_rng(3)
    xy = np.concatenate([random.normal((30, 50), 3.5, (28, 2)), random.random((26, 2)) * (62, 80) + (42, 10)])
    d = model.distances(xy)
    prices, tree = max(model.price_rounds(d), key=lambda one: one[1].value)
    rows = model.candidates(xy, d, tree, prices)
    city = int(xy[:28, 0].argmax())
    alpha = np.lexsort((d[city], tree.alpha[city]))[:5].tolist()
    nearest = [other for other in d[city].argsort().tolist() if other != city][:8]
    figure, axes = plt.subplots(1, 2, figsize=(10.5, 4.8))
    for ax, title in zip(axes, ["The 8 nearest cities", "The 8 that solve would choose"]):
        map_axes(ax, xy)
        ax.set_title(title)
        dots(ax, xy, 14, MUTED)
        dots(ax, xy[[city]], 70, INK)
    lines(axes[0], xy, [(city, other) for other in nearest], MUTED)
    for others, color, label in [(alpha, BLUE, "5 closest to the tree"), ([o for o in rows[city] if o not in alpha], ORANGE, "3 more, by quadrant")]:
        lines(axes[1], xy, [(city, other) for other in others], color, 2, label=label)
    axes[1].legend(frameon=False, loc="lower left", bbox_to_anchor=(0, -0.12), ncol=2)
    save(figure, "candidates")


def bounds():
    """The numbers are those of the example on the page: 100 cities, seed 0."""
    bound, best, nearest = 7836, 7872, 10133
    figure, ax = plt.subplots(figsize=(10, 2.7))
    ax.set(xlim=(7050, 10500), ylim=(-1.25, 1.5))
    ax.axis("off")
    ax.fill_between([7050, bound], -0.16, 0.16, color=FAINT, lw=0)
    ax.fill_between([bound, nearest], -0.16, 0.16, color=BLUE, alpha=0.25, lw=0)
    ax.annotate("", (10500, 0), (7050, 0), arrowprops=dict(arrowstyle="-|>", color=MUTED, lw=1.4))
    for x, color, text, to, y, align in [
        (bound, INK, "lower bound 7,836", bound - 40, 0.75, "right"),
        (best, ORANGE, "best tour 7,872", best + 40, 0.75, "left"),
        (nearest, BLUE, "nearest city 10,133", nearest, 0.75, "center"),
    ]:
        ax.plot([x, x], [-0.3, 0.6], color=color, lw=2.4)
        ax.text(to, y, text, ha=align)
    ax.text((7050 + bound) / 2, -0.75, "no tour is this short", ha="center", color=MUTED)
    ax.text((bound + nearest) / 2, -0.75, "the best tour must be in here", ha="center", color=MUTED)
    ax.text(10500, -0.42, "length", ha="right", color=MUTED)
    save(figure, "bounds")


def alpha():
    xy = np.array([(0, 0), (1.1, 0.9), (2.3, 0.7), (4.2, 1.1), (5.2, 0.4), (6.2, 1.0), (2.6, 2.0), (4.7, 2.3)])
    d = model.distances(xy)
    tree = model.Tree(d, np.zeros(len(xy)))
    figure, ax = plt.subplots(figsize=(7, 3.1))
    map_axes(ax, xy, 0.08)
    lines(ax, xy, tree.edges, MUTED, 1.8)
    new = (6, 7)
    way = tree.alpha[new] * -1 + d[new]
    dearest = next(edge for edge in tree.edges if abs(d[edge] - way) < 1e-9)
    lines(ax, xy, [new], BLUE, 2.4)
    lines(ax, xy, [dearest], ORANGE, 2.4)
    dots(ax, xy, 40)
    for edge, text, color, up in [(new, f"new edge, {d[new]:.1f}", BLUE, 0.22), (dearest, f"has to go, {d[dearest]:.1f}", ORANGE, -0.75)]:
        ax.text(*(xy[list(edge)].mean(0) + (0, up)), text, ha="center")
    ax.set_title(f"alpha = {d[new]:.1f} − {d[dearest]:.1f} = {tree.alpha[new]:.1f}")
    save(figure, "alpha")


def start():
    xy = uniform()
    _, _, edges = model.prepared(xy)
    figure, ax = plt.subplots(figsize=(6, 6.3))
    figure.subplots_adjust(0.02, 0.02, 0.98, 0.93)
    map_axes(ax, xy)
    dots(ax, xy)
    film = Film(figure, "start")
    drawn = lines(ax, xy, [])
    for count in range(0, len(edges) + 1, 2):
        segments = [xy[list(edge)] for edge in edges[:count]]
        drawn.set(segments=segments, colors=[BLUE] * max(0, count - 2) + [ORANGE] * 2)
        ax.set_title(f"{count} of {len(edges)} edges")
        film.show(0.05 if count < len(edges) - 24 else 0.3)
    drawn.set(colors=BLUE)
    film.end()


def two_opt():
    angles = np.radians([200, 150, 105, 60, 20, -30, -80, -125])
    xy = np.c_[np.cos(angles) * 1.5, np.sin(angles)]
    before = [0, 1, 5, 4, 3, 2, 6, 7]
    after = [0, 1, 2, 3, 4, 5, 6, 7]
    figure, axes = plt.subplots(1, 2, figsize=(8.5, 3.2))
    for ax, order, special, color, title in [
        (axes[0], before, [(1, 5), (2, 6)], ORANGE, "Take out two edges ..."),
        (axes[1], after, [(1, 2), (5, 6)], BLUE, "... and join the ends the other way"),
    ]:
        map_axes(ax, xy, 0.08)
        edges = list(zip(order, order[1:] + order[:1]))
        lines(ax, xy, [edge for edge in edges if edge not in special], MUTED, 1.8)
        lines(ax, xy, special, color, 2.6)
        dots(ax, xy, 34)
        ax.set_title(title)
    save(figure, "two-opt")


def adds_up(d, out, new):
    """Whether readers who add up the rounded numbers in the picture get the totals shown there."""
    exact = rounded = 0
    for edge, back in zip(out, new):
        for change in [d[edge], -d[back]]:
            exact, rounded = exact + change, rounded + round(change, 1)
            if round(exact, 1) != round(rounded, 1):
                return False
    return True


def move():
    """A move of the first local search that exchanges four edges, step by step."""
    xy = uniform(60, 14)
    for seed in range(14, 200):
        xy = uniform(60, seed)
        search, _, _ = model.prepared(xy)
        for _ in search.local_search():
            out, new = search.last
            if len(out) == 4 and len({c for edge in out for c in edge}) == 8 and adds_up(search.d, out, new):
                break
        else:
            continue
        break
    after = set(map(frozenset, search.edges()))
    rest = [edge for edge in after if edge not in set(map(frozenset, new))]
    near = xy[[c for edge in out for c in edge]]
    figure, axes = plt.subplots(2, 3, figsize=(11, 6))
    axes[1, 2].axis("off")
    axes = axes.flat[:5]
    gain = 0
    d = search.d
    for step, ax in enumerate(axes):
        map_axes(ax, near, 0.25)
        if step < 4:
            gain += d[out[step]] - (d[new[step - 1]] if step else 0)
            title = f"{'①②③④'[step]} out {d[out[step]]:.1f}" if not step else f"{'①②③④'[step]} in {d[new[step - 1]]:.1f}, out {d[out[step]]:.1f}"
            title += f"\ngain so far {gain:.1f}"
            lines(ax, xy, out[step + 1 :], MUTED, 1.3)
            lines(ax, xy, out[: step + 1], ORANGE, 1.8, linestyles=(0, (2, 2)))
            lines(ax, xy, new[:step], BLUE, 2.2)
            ax.plot(*xy[out[step][1]], "o", ms=11, mfc="none", mec=BLUE, mew=1.8, zorder=5)
        else:
            gain -= d[new[3]]
            title = f"close with {d[new[3]]:.1f}\nthe tour is {gain:.1f} shorter"
            lines(ax, xy, new, BLUE, 2.2)
        ax.set_title(title)
        lines(ax, xy, rest, MUTED, 1.3)
        dots(ax, xy, 16)
        ax.plot(*xy[out[0][0]], "s", ms=7, color=INK, zorder=6)
    save(figure, "move")


def local_search():
    xy = uniform()
    search, _, _ = model.prepared(xy)
    figure, ax = plt.subplots(figsize=(6, 6.4))
    figure.subplots_adjust(0.02, 0.02, 0.98, 0.91)
    map_axes(ax, xy)
    dots(ax, xy)
    film = Film(figure, "local-search")
    tour = lines(ax, xy, search.edges(), MUTED, 1.3)
    out_lines = lines(ax, xy, [], ORANGE, 2.4, linestyles=(0, (2, 2)))
    new_lines = lines(ax, xy, [], BLUE, 2.4)
    title = lambda moves: ax.set_title(f"{moves} moves, length {search.length():.0f}\nout: orange, in: blue")
    title(0)
    film.show(1)
    moves = 0
    for _ in search.local_search():
        moves += 1
        out, new = search.last
        tour.set_segments([xy[list(edge)] for edge in search.edges()])
        out_lines.set_segments([xy[list(edge)] for edge in out])
        new_lines.set_segments([xy[list(edge)] for edge in new])
        title(moves)
        film.show(0.35)
    out_lines.set_segments([])
    new_lines.set_segments([])
    film.end()


def double_bridge():
    figure, axes = plt.subplots(1, 2, figsize=(8, 3.9))
    colors = [MUTED, BLUE, ORANGE, AQUA]
    gap = 9
    arcs = [(90 - 90 * i - gap, 90 - 90 * (i + 1) + gap) for i in range(4)]
    point = lambda angle: np.array([math.cos(math.radians(angle)), math.sin(math.radians(angle))])
    for ax, order, title in zip(axes, [(0, 1, 2, 3), (0, 3, 2, 1)], ["Before: 1, 2, 3, 4", "After: 1, 4, 3, 2"]):
        for number, (one, two) in enumerate(arcs):
            angles = np.radians(np.linspace(one, two, 40))
            ax.plot(np.cos(angles), np.sin(angles), color=colors[number], lw=4, solid_capstyle="round")
            middle = point((one + two) / 2 - 8)
            ahead = point((one + two) / 2 + 2)
            ax.annotate("", middle, ahead, arrowprops=dict(arrowstyle="-|>", color=colors[number], lw=0, mutation_scale=22))
            ax.text(*(1.2 * point((one + two) / 2)), str(number + 1), ha="center", va="center")
        for one, two in zip(order, order[1:] + order[:1]):
            a, b = point(arcs[one][1]), point(arcs[two][0])
            ax.plot(*zip(a, b), color=INK, lw=1.6, ls="-" if order[1] == 3 else (0, (2, 2)))
        ax.set(aspect="equal", xlim=(-1.35, 1.35), ylim=(-1.35, 1.35), title=title)
        ax.axis("off")
    save(figure, "double-bridge")


def half_bridge():
    """The double bridge as two exchanges, of which the first leaves two circles."""
    angles = np.radians(90 - 22.5 - 45 * np.arange(8))
    xy = np.c_[np.cos(angles), np.sin(angles)]
    figure, axes = plt.subplots(1, 3, figsize=(12, 4.1))
    ring = [(i, (i + 1) % 8) for i in range(8)]
    first, second = [(1, 2), (5, 6)], [(3, 4), (7, 0)]
    panels = [
        ("A tour: ABCDEFGH", ring, []),
        ("First exchange: two circles", [e for e in ring if e not in first], [(1, 6), (5, 2)]),
        ("Second exchange: a tour again, ABGHEFCD", [e for e in ring if e not in first + second], [(1, 6), (5, 2), (7, 4), (3, 0)]),
    ]
    for number, (ax, (title, old, new)) in enumerate(zip(axes, panels)):
        map_axes(ax, xy, 0.14)
        lines(ax, xy, old, MUTED, 2)
        cut = [first, second, []][number]
        lines(ax, xy, cut, "white", 2.6)
        lines(ax, xy, cut, ORANGE, 2.4, linestyles=(0, (2, 2)))
        lines(ax, xy, new, BLUE, 2.4)
        dots(ax, xy, 40)
        for city in range(8):
            ax.text(*(1.16 * xy[city]), "ABCDEFGH"[city], ha="center", va="center", fontweight="bold")
        ax.set_title(title)
    save(figure, "half-bridge")


def landscape():
    x = np.linspace(0, 10, 500)
    height = lambda x: 2.6 + 0.045 * (x - 7.2) ** 2 + 0.75 * np.cos(2.1 * x + 0.9)
    y = height(x)
    low = [i for i in range(1, 499) if y[i] < y[i - 1] and y[i] < y[i + 1]]
    here, there = low[1], low[2]
    top = here + int(y[here:there].argmax())
    figure, ax = plt.subplots(figsize=(8.5, 3.4))
    ax.fill_between(x, 0.9, y, color="#eeeeee", lw=0)
    ax.plot(x, y, color=MUTED, lw=2)
    for place, color in [(here, INK), (top + 14, ORANGE), (there, BLUE)]:
        ax.plot(x[place], y[place] + 0.1, "o", ms=13, color=color)
    arrow = dict(arrowstyle="-|>", lw=1.8, shrinkA=9, shrinkB=9, mutation_scale=14)
    ax.annotate("", (x[top + 14], y[top + 14] + 0.1), (x[here], y[here] + 0.1), arrowprops=arrow | dict(color=ORANGE, connectionstyle="arc3,rad=-0.45"))
    ax.annotate("", (x[there], y[there] + 0.1), (x[top + 14], y[top + 14] + 0.1), arrowprops=arrow | dict(color=BLUE, connectionstyle="arc3,rad=-0.15"))
    ax.text(x[here], y[here] - 0.3, "stuck", ha="center", va="top")
    ax.text(x[top] - 0.3, y[top] + 0.62, "kick", ha="center")
    ax.text(x[there] - 0.35, y[there] + 1.45, "local search", ha="left")
    ax.set(xlabel="all possible tours", ylabel="length of the tour", xticks=[], yticks=[], ylim=(0.9, y.max() + 0.2))
    save(figure, "landscape")


def slow_kicks():
    """Single kicks in slow motion: one that leads back, one that is worse, and one that helps."""
    same = lambda edges: set(map(frozenset, edges))
    wanted = ["same", "worse", "better"]
    for seed in range(1, 60):
        xy = uniform(70, seed)
        search, _, _ = model.prepared(xy, 3)
        finish(search)
        base = (list(search.order), search.length())
        stories = {}
        for _ in range(300):
            search.set(base[0])
            search.queue = []
            old = search.edges()
            search.kick()
            steps = [(old, search.last[0], ORANGE, "Cut four edges close together"), (search.edges(), search.last[1], ORANGE, "Kick: connect the parts in another order")]
            for _ in search.local_search():
                steps.append((search.edges(), search.last[1], BLUE, f"Repair, move {len(steps) - 1}"))
            change = round(search.length(), 1) - round(base[1], 1)
            kind = "same" if abs(change) < 1e-6 else "better" if change < 0 else "worse"
            if kind not in stories and (kind == "same" or abs(change) > 1) and 4 <= len(steps) <= 7:
                stories[kind] = (steps, change)
        if len(stories) == 3:
            break
    figure, ax = plt.subplots(figsize=(6, 6.5))
    figure.subplots_adjust(0.02, 0.02, 0.98, 0.9)
    map_axes(ax, xy)
    dots(ax, xy, 14)
    film = Film(figure, "slow-kicks")
    tour, special = lines(ax, xy, search.edges(), MUTED, 1.6), lines(ax, xy, [], ORANGE, 2.8)
    for number, kind in enumerate(wanted, 1):
        steps, change = stories[kind]
        for edges, marked, color, text in steps:
            length = sum(search.d[edge] for edge in edges)
            tour.set_segments([xy[list(edge)] for edge in edges if frozenset(edge) not in same(marked)])
            special.set(segments=[xy[list(edge)] for edge in marked], colors=color)
            ax.set_title(f"Kick {number}. {text}\nlength {length:.1f}")
            film.show(1.5)
        special.set_segments([])
        tour.set_segments([xy[list(edge)] for edge in steps[-1][0]])
        verdict = {"same": "Back at the old tour. Next try!", "worse": f"{change:.1f} longer: most likely undone", "better": f"{-change:.1f} shorter: keep it!"}[kind]
        ax.set_title(f"Kick {number}. {verdict}\nlength {base[1] + change:.1f}, before the kick {base[1]:.1f}")
        film.show(2.2)
    film.end()


def kick():
    xy = uniform()
    search, _, _ = model.prepared(xy)
    finish(search)
    # The first kick that leads to a shorter tour, changes only a small area, and has four cuts that can
    # be told apart.
    same = lambda edges: set(map(frozenset, edges))
    base, old = (list(search.order), search.length()), search.edges()
    while True:
        search.set(base[0])
        search.queue = []
        search.kick()
        out, new = search.last
        kicked = (search.edges(), search.length())
        finish(search)
        changed = [edge for edge in search.edges() if frozenset(edge) not in same(old)]
        cuts = np.array([xy[list(edge)].mean(0) for edge in out])
        apart = model.distances(cuts)[np.triu_indices(4, 1)].min() > 4 and min(search.d[edge] for edge in out) > 2.5
        area = np.ptp(xy[[c for edge in [*out, *changed] for c in edge]], axis=0).max()
        if search.length() < base[1] - 0.3 and apart and area < 40:
            break
    near = xy[[c for edge in [*out, *new, *changed] for c in edge]]
    figure, axes = plt.subplots(1, 3, figsize=(12, 4.6))
    for ax, edges, special, color, title in [
        (axes[0], old, out, ORANGE, f"Locally optimal, length {base[1]:.1f}\ncut at four places close together"),
        (axes[1], kicked[0], new, ORANGE, f"Kicked, length {kicked[1]:.1f}\nthe stretches change places"),
        (axes[2], search.edges(), changed, BLUE, f"Repaired, length {search.length():.1f}\nblue edges are new"),
    ]:
        map_axes(ax, near, 0.3)
        lines(ax, xy, [edge for edge in edges if frozenset(edge) not in same(special)], MUTED, 1.4)
        lines(ax, xy, special, color, 2.4)
        dots(ax, xy, 14)
        ax.set_title(title)
    save(figure, "kick")


def cooling():
    xy = uniform(200, 1)
    search, _, _ = model.prepared(xy)
    finish(search)
    first = search.length()
    kicks = 600
    temperature = 0.3 * first / len(xy)
    figure, (ax, curve) = plt.subplots(1, 2, figsize=(10, 5.2), width_ratios=[1, 1])
    figure.subplots_adjust(0.02, 0.12, 0.97, 0.9, wspace=0.16)
    map_axes(ax, xy)
    dots(ax, xy)
    tour = lines(ax, xy, search.edges(), MUTED, 1.4)
    new_lines = lines(ax, xy, [], BLUE, 2.2)
    lengths, best = [first], [first]
    (line,) = curve.plot([], [], color=BLUE, lw=2, label="current tour")
    (low,) = curve.plot([], [], color=MUTED, lw=1.4, ls=(0, (2, 2)), label="shortest so far")
    curve.set(xlim=(0, kicks), xlabel="kicks", title="Length of the tour")
    curve.legend(frameon=False, loc="upper right")
    curve.grid(axis="y", color="#eeeeee")
    film = Film(figure, "cooling")
    history = [(set(map(frozenset, search.edges())), search.edges())]
    for left, _, _ in annealed(search, kicks, temperature):
        lengths.append(search.length())
        best.append(min(best[-1], lengths[-1]))
        history.append((set(map(frozenset, search.edges())), search.edges()))
    curve.set_ylim(min(lengths) - 1, max(lengths) + 3)
    for done in range(0, kicks + 1, 4):
        now, edges = history[done]
        tour.set_segments([xy[list(edge)] for edge in edges])
        old = history[max(0, done - 4)][0]
        new_lines.set_segments([xy[list(edge)] for edge in edges if frozenset(edge) not in old])
        line.set_data(range(done + 1), lengths[: done + 1])
        low.set_data(range(done + 1), best[: done + 1])
        ax.set_title(f"Kick {done}, temperature {0.3 * (1 - done / kicks):.2f} mean edges")
        film.show(0.1)
    new_lines.set_segments([])
    film.end()


def route():
    """The first route kick that helps where 60 local kicks did not find a better route. Most seeds have
    none, because so few cities are easy."""
    xy = clustered(2)
    search, _, _ = model.prepared(xy, 1)
    finish(search)
    for _ in annealed(search, 60, 0.0):
        pass
    limit = 5 * search.length() / len(xy)
    while True:
        before = (list(search.order), search.length())
        frames = [(search.edges(), search.length())]
        assert search.route_kick(limit)
        out, new = search.last
        frames.append((search.edges(), search.length()))
        finish(search)
        frames.append((search.edges(), search.length()))
        if search.length() < before[1] - 1e-6:
            break
        search.accept(before, 0)
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 4.7))
    for ax, (edges, length), title in zip(axes, frames, ["After 60 local kicks", "Kicked: long edges reconnected", "Repaired"]):
        map_axes(ax, xy)
        is_long = lambda edge: search.d[edge] > limit
        special = set(map(frozenset, new)) if ax is axes[1] else set(map(frozenset, out)) if ax is axes[0] else set()
        lines(ax, xy, [e for e in edges if not is_long(e)], MUTED, 1.1)
        lines(ax, xy, [e for e in edges if is_long(e) and frozenset(e) not in special], BLUE, 2)
        lines(ax, xy, [e for e in edges if frozenset(e) in special], ORANGE, 2.4, linestyles=(0, (2, 1.5)) if ax is axes[0] else "-")
        dots(ax, xy, 5)
        ax.set_title(f"{title}\nlength {length:.0f}")
    save(figure, "route-kick")


def pieces():
    xy = uniform(400, 9)
    d = model.distances(xy)
    rows = [[o for o in d[c].argsort().tolist() if o != c][:8] for c in range(len(xy))]
    search = model.Search(xy, d, np.zeros(len(xy)), rows, model.order_of(model.greedy(d, d)))
    finish(search)
    order = search.order
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 4.5))
    colors = [BLUE, ORANGE, AQUA, VIOLET]
    for ax, shift, title in zip(axes, [0, 57, None], ["One round: four threads, four pieces", "Next round: cut at other places", "In between: one thread, the whole tour"]):
        map_axes(ax, xy)
        ax.set_title(title)
        if shift is None:
            lines(ax, xy, search.edges(), MUTED, 1.8)
        else:
            turned = order[shift:] + order[:shift]
            for piece, color in enumerate(colors):
                part = turned[piece * 100 : (piece + 1) * 100]
                lines(ax, xy, zip(part, part[1:]), color, 2)
                dots(ax, xy[[part[0], part[-1]]], 34, color)
                if piece < 4:
                    after = turned[((piece + 1) * 100) % 400]
                    lines(ax, xy, [(part[-1], after)], FAINT, 1.4)
        dots(ax, xy, 4)
    save(figure, "pieces")


def hilbert():
    xy = uniform(400, 9)

    def place(x, y):
        x, y, result = int(x / 100 * 65535), int(y / 100 * 65535), 0
        for bit in range(15, -1, -1):
            quarter = {(0, 0): 0, (0, 1): 1, (1, 1): 2, (1, 0): 3}[(x >> bit) & 1, (y >> bit) & 1]
            result = result * 4 + quarter
            if quarter == 0:
                x, y = y, x
            elif quarter == 3:
                x, y = 65535 - y, 65535 - x
        return result

    order = sorted(range(len(xy)), key=lambda city: place(*xy[city]))
    figure, axes = plt.subplots(1, 2, figsize=(9, 4.6))
    ramp = matplotlib.colors.LinearSegmentedColormap.from_list("blue", ["#9dc8f7", "#0e3d7e"])
    for ax, order, title in [(axes[0], range(len(xy)), "Cities 0, 1, 2, ... as you pass them"), (axes[1], order, "Renumbered along a Hilbert curve")]:
        map_axes(ax, xy)
        order = list(order)
        ax.add_collection(LineCollection([xy[[a, b]] for a, b in zip(order, order[1:])], colors=ramp(np.linspace(0, 1, len(xy))), linewidths=1))
        ax.set_title(title)
    save(figure, "hilbert")


def one_way():
    figure, axes = plt.subplots(1, 2, figsize=(10, 2.7))
    x = np.arange(10)
    for ax, title, order in [(axes[0], "Reversing a stretch", [0, 1, 6, 5, 4, 3, 2, 7, 8, 9]), (axes[1], "Swapping two stretches", [0, 1, 5, 6, 2, 3, 4, 7, 8, 9])]:
        for a, b in zip(order, order[1:]):
            turned = b < a and abs(a - b) == 1
            new = abs(a - b) != 1
            bend = 0 if not new else (-0.45 if b > a else -0.55)
            color = ORANGE if turned else BLUE if new else MUTED
            ax.annotate("", (b, 0), (a, 0), arrowprops=dict(arrowstyle="-|>", color=color, lw=2, shrinkA=6, shrinkB=6, mutation_scale=13, connectionstyle=f"arc3,rad={bend}"))
        ax.scatter(x, 0 * x, s=44, color=INK, zorder=3)
        ax.set(xlim=(-0.5, 9.5), ylim=(-2.2, 2.2), title=title)
        ax.axis("off")
    marks = [plt.Line2D([], [], color=color, lw=2) for color in (BLUE, ORANGE, MUTED)]
    figure.legend(marks, ["new arc", "same pair, other direction: its cost changes", "unchanged"], loc="lower center", ncol=3, frameon=False)
    save(figure, "one-way")


PICTURES = [pipeline, bounds, prices, price_example, price_map, candidates, alpha, start, two_opt, move, local_search, double_bridge, half_bridge, landscape, slow_kicks, kick, cooling, route, pieces, hilbert, one_way]

if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    for picture in PICTURES:
        if len(sys.argv) == 1 or picture.__name__ in sys.argv[1:]:
            picture()
            print(picture.__name__, flush=True)
