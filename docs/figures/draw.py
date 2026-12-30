"""Draws the pictures and animations of the docs into docs/_static.

usage: draw.py [NAME ...]   (all of them without a name; needs matplotlib and ffmpeg)
"""

import math
import random as rnd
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


def raise_population(search, size, seed=0):
    """Tours after the local search from random orders, as sets of edges."""
    random, tours = rnd.Random(seed), []
    for _ in range(size):
        order = list(range(len(search.xy)))
        random.shuffle(order)
        search.set(order)
        search.queue = order
        finish(search)
        tours.append(model.edges_of(search.order))
    return tours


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
    """The first route kick that helps where 60 local kicks did not find a better route, and that puts in
    only new edges. Most seeds have none, because so few cities are easy."""
    same = lambda edges: set(map(frozenset, edges))
    for seed in range(2, 1000):
        xy = clustered(seed)
        search, _, _ = model.prepared(xy, 1)
        finish(search)
        for _ in annealed(search, 60, 0.0):
            pass
        limit = 5 * search.length() / len(xy)
        base = (list(search.order), search.length())
        for _ in range(30):
            search.set(base[0])
            search.queue = []
            frames = [(search.edges(), search.length())]
            if not search.route_kick(limit):
                break
            out, new = search.last
            frames.append((search.edges(), search.length()))
            finish(search)
            frames.append((search.edges(), search.length()))
            if search.length() < base[1] - 1e-6 and not same(out) & same(new):
                break
        else:
            continue
        if len(frames) == 3:
            break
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
    marks = [plt.Line2D([], [], color=color, lw=2, ls=style) for color, style in [(BLUE, "-"), (MUTED, "-"), (ORANGE, (0, (2, 1.5))), (ORANGE, "-")]]
    figure.legend(marks, ["counts as long", "too short to count", "removed by the kick", "put in by the kick"], loc="lower center", ncol=4, frameon=False)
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


HUB = np.array([(0, 0), (1.6, 2.4), (4.4, 0.2), (2.4, 1)])  # the four cities of `price_example`: A, B, C and H


def name_hub_cities(ax):
    for city, (dx, dy) in enumerate([(-0.25, 0), (-0.25, 0.1), (0.25, 0), (0.12, 0.27)]):
        ax.text(*(HUB[city] + (dx, dy)), "ABCH"[city], ha="center", va="center", fontweight="bold", zorder=5)


def write_length(ax, xy, edge, text, at=0.5):
    ax.text(*(xy[edge[0]] + at * (xy[edge[1]] - xy[edge[0]])), text, ha="center", va="center", bbox=dict(color="white", pad=1.5), zorder=4)


def tour_apart():
    d = np.round(model.distances(HUB), 1)
    path, longest = [(0, 1), (1, 3), (3, 2)], (0, 2)
    tree = sum(d[edge] for edge in path)
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 3.4))
    panels = [(f"A tour, length {tree + d[longest]:.1f}", True, True), (f"= a spanning tree, {tree:.1f}", True, False), (f"+ its longest edge, {d[longest]:.1f}", False, True)]
    for ax, (title, with_path, with_longest) in zip(axes, panels):
        map_axes(ax, HUB, 0.12)
        shown = [(edge, BLUE) for edge in path if with_path] + [(longest, ORANGE)] * with_longest
        for edge, color in shown:
            lines(ax, HUB, [edge], color, 2.8)
            write_length(ax, HUB, edge, f"{d[edge]:.1f}")
        dots(ax, HUB, 40)
        name_hub_cities(ax)
        ax.set_title(title)
    save(figure, "tour-apart")


def two_edges():
    """All ways in which a tour can visit C."""
    d = np.round(model.distances(HUB), 1)
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 3.4))
    for ax, used in zip(axes, [(3, 1), (3, 0), (1, 0)]):
        map_axes(ax, HUB, 0.12)
        longer = max(used, key=lambda city: d[2, city])
        for city in (0, 1, 3):
            color = ORANGE if city == longer else BLUE if city in used else FAINT
            lines(ax, HUB, [(2, city)], color, 2.8 if city in used else 1.2)
            write_length(ax, HUB, (2, city), f"{d[2, city]:.1f}", 0.7 if city == 1 else 0.5)
        dots(ax, HUB, 40)
        name_hub_cities(ax)
        ax.set_title(f"C–{'ABCH'[used[0]]} and C–{'ABCH'[used[1]]}: the longer one has {d[2, longer]:.1f}")
    save(figure, "two-edges")


def two_worlds():
    """The three tours of the example without prices, and with a price of 1 for H."""
    real, bound, prices = np.array([11.1, 11.3, 12.2]), 10.3, 2
    figure, ax = plt.subplots(figsize=(10, 3.5))
    ax.set(xlim=(8.0, 14.7), ylim=(-0.75, 2.1))
    ax.axis("off")
    for y, shift, name in [(1.3, prices, "priced world"), (0, 0, "real world")]:
        ax.plot([9.7, 14.5], [y, y], color=FAINT, lw=1.5, zorder=1)
        ax.text(9.55, y, name, ha="right", va="center", fontweight="bold")
        ax.scatter(real + shift, 0 * real + y, s=70, color=BLUE, zorder=3)
        ax.plot([bound + shift] * 2, [y - 0.2, y + 0.2], color=ORANGE, lw=3.4, zorder=3)
        side = 1 if shift else -1
        ax.text(bound + shift + 0.1, y + 0.4 * side, f"bound {bound + shift:.1f}", ha="right", va="center")
        for x, dx, align in zip(real, (-0.05, 0.05, 0), ("right", "left", "center")):
            ax.text(x + shift + dx, y + 0.4 * side, f"{x + shift:.1f}", ha=align, va="center")
    for x in [bound, *real]:
        ax.annotate("", (x, 0.12), (x + prices, 1.18), arrowprops=dict(arrowstyle="-|>", color=MUTED, lw=1, shrinkA=4, shrinkB=4))
    ax.text(9.75, 0.68, "everything moves\nby exactly 2", ha="left", va="center", color=MUTED)
    marks = [plt.Line2D([], [], color=BLUE, marker="o", ls="", ms=8), plt.Line2D([], [], color=ORANGE, lw=3.4)]
    figure.legend(marks, ["the three tours", "lower bound"], loc="lower center", ncol=2, frameon=False)
    save(figure, "two-worlds")


def paths():
    """The three kinds of paths, and the round trips that `solve` looks for instead."""
    from itertools import permutations

    xy = np.array([(0, 1.2), (1, 2.3), (1.4, 0.2), (2.3, 1.3), (3.2, 2.5), (3.7, 0.4), (4.6, 1.7)])
    d, start, end = model.distances(xy), 0, 4
    length = lambda order: sum(d[a, b] for a, b in zip(order, order[1:]))
    orders = list(permutations(range(len(xy))))
    fixed = min((o for o in orders if o[0] == start and o[-1] == end), key=length)
    free = min(orders, key=length)
    half = min((o for o in orders if o[0] == start), key=length)
    dummy = np.array([3.6, 3.9])
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 4.2))
    panels = [("Both ends fixed: a rope", fixed, None), ("Both ends free: a dummy city", free, False), ("Only the start fixed: both", half, True)]
    for ax, (title, order, rope) in zip(axes, panels):
        map_axes(ax, np.vstack([xy, dummy]), 0.08)
        lines(ax, xy, zip(order, order[1:]), BLUE, 2.4)
        dots(ax, xy, 40)
        first, last = xy[order[0]], xy[order[-1]]
        if rope is None:
            ax.plot(*np.array([first, last]).T, color=ORANGE, lw=3)
        else:
            ax.plot(*np.array([dummy, first]).T, color=ORANGE if rope else MUTED, lw=3 if rope else 1.6, ls="-" if rope else (0, (2, 2)))
            ax.plot(*np.array([dummy, last]).T, color=MUTED, lw=1.6, ls=(0, (2, 2)))
            ax.scatter(*dummy, s=110, facecolor="white", edgecolor=INK, linewidths=1.6, zorder=4)
        if rope is not False:
            ax.text(first[0] + 0.12, first[1] - 0.25, "start")
        if rope is None:
            ax.text(last[0] + 0.1, last[1] + 0.12, "end")
        ax.set_title(title)
    marks = [
        plt.Line2D([], [], color=BLUE, lw=2.4), plt.Line2D([], [], color=ORANGE, lw=3), plt.Line2D([], [], color=MUTED, lw=1.6, ls=(0, (2, 2))),
        plt.Line2D([], [], marker="o", ls="", ms=9, mfc="white", mec=INK),
    ]  # fmt: skip
    figure.legend(marks, ["the path", "rope: never cut", "costs nothing", "dummy city"], loc="lower center", ncol=4, frameon=False)
    save(figure, "paths")


def spread_out():
    """How a city chooses candidates without knowing directions. Shaded: closer to a chosen city than to this one."""
    here = np.array([0.0, 0.0])
    others = np.array([(0.8, 0.25), (1.15, 0.6), (1.3, 0.05), (1.6, 0.45), (1.75, -0.2), (-0.6, 1.3), (-0.95, 1.6), (-0.2, 1.75), (-1.1, -1.2), (-1.7, -0.9), (0.5, -1.75)])
    low, high = np.array([-2.2, -2.2]), np.array([2.3, 2.2])
    xs, ys = np.meshgrid(np.linspace(low[0], high[0], 400), np.linspace(low[1], high[1], 400))
    left, chosen, stages = list(range(len(others))), [], []
    while left:
        chosen.append(min(left, key=lambda city: np.hypot(*others[city])))
        left = [city for city in left if city != chosen[-1] and np.hypot(*(others[city] - others[chosen[-1]])) >= np.hypot(*others[city])]
        stages.append((list(chosen), list(left)))
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 4.6))
    for ax, (chosen, left), title in zip(axes, [stages[0], stages[1], stages[-1]], ["Take the nearest city", "Take the nearest of the rest", f"In the end: {len(stages)} cities all around"]):
        map_axes(ax, np.array([low, high]), 0)
        for city in chosen:
            closer = np.hypot(xs - others[city][0], ys - others[city][1]) < np.hypot(xs, ys)
            ax.contourf(xs, ys, closer, levels=[0.5, 1.5], colors=[BLUE], alpha=0.12)
            ax.plot(*np.array([here, others[city]]).T, color=BLUE, lw=2.4)
        gone = [city for city in range(len(others)) if city not in chosen and city not in left]
        dots(ax, others[gone], 34, "#a8a8a8") if gone else None
        dots(ax, others[left], 34) if left else None
        dots(ax, others[chosen], 60, BLUE)
        ax.scatter(*here, s=150, color=INK, zorder=4)
        ax.set_title(title)
    marks = [plt.Line2D([], [], marker="o", ls="", color=color, ms=size) for color, size in [(INK, 11), (BLUE, 8), ("#a8a8a8", 6), (INK, 6)]]
    figure.legend(marks, ["our city", "chosen", "ignored: closer to a chosen city", "still to look at"], loc="lower center", ncol=4, frameon=False)
    save(figure, "spread-out")


def assignment():
    """The cheapest assignment, and the cheapest tree without prices, for the same one-way costs."""
    from itertools import permutations

    xy = np.array([(0, 2), (0.9, 2.5), (0.7, 1.3), (3.2, 2.4), (4.2, 2.1), (1.9, 0.2), (3, 0.5), (3.9, 0.1)])
    n = len(xy)
    # The first costs for which not all circles go back and forth between two cities.
    for seed in range(100):
        d = model.distances(xy) * np.random.default_rng(seed).uniform(1, 2, (n, n))
        best = min((o for o in permutations(range(n)) if all(a != b for a, b in enumerate(o))), key=lambda o: sum(d[a, b] for a, b in enumerate(o)))
        back = sum(best[best[city]] == city for city in range(n))
        if back == 2:
            break
    part, tree = list(range(n)), []
    for _, a, b in sorted((d[a, b], a, b) for a in range(n) for b in range(n) if a != b):
        if part[a] != part[b]:
            tree.append((a, b))
            part = [part[a] if p == part[b] else p for p in part]
    figure, axes = plt.subplots(1, 2, figsize=(10, 3.9))
    for ax, arcs, color, title in [(axes[0], list(enumerate(best)), BLUE, "Cheapest assignment: several circles"), (axes[1], tree, ORANGE, "Cheapest tree: connected, but no circle")]:
        map_axes(ax, xy, 0.1)
        for a, b in arcs:
            bend = 0.25 if (b, a) in arcs else 0
            ax.annotate("", xy[b], xy[a], arrowprops=dict(arrowstyle="-|>", color=color, lw=2.2, shrinkA=7, shrinkB=7, mutation_scale=15, connectionstyle=f"arc3,rad={bend}"))
        dots(ax, xy, 60)
        ax.set_title(title)
    save(figure, "assignment")


def running_sums():
    """What turning a stretch around costs, as the difference of two running sums."""
    there, back = [4, 3, 5, 2, 6], [5, 4, 4, 6, 3]
    sums = np.cumsum([0, *np.subtract(back, there)])
    figure, ax = plt.subplots(figsize=(10, 3.6))
    ax.set(xlim=(-1.9, 5.4), ylim=(-2.0, 1.35))
    ax.axis("off")
    ax.fill_between([0.85, 4.15], -1.85, 1.2, color=BLUE, alpha=0.1, lw=0)
    for arc, (one, two) in enumerate(zip(there, back)):
        for a, b, cost, y, color in [(arc, arc + 1, one, 0.62, BLUE), (arc + 1, arc, two, -0.62, ORANGE)]:
            ax.annotate("", (b, 0), (a, 0), arrowprops=dict(arrowstyle="-|>", color=color, lw=2, shrinkA=8, shrinkB=8, mutation_scale=13, connectionstyle="arc3,rad=-0.35"))
            ax.text(arc + 0.5, y, cost, ha="center", va="center", fontweight="bold")
        ax.text(arc + 0.5, -1.12, f"{two - one:+d}".replace("-", "−"), ha="center", va="center")
    ax.scatter(np.arange(6), np.zeros(6), s=70, color=INK, zorder=3)
    for city, total in enumerate(sums):
        ends = city in (1, 4)
        ax.text(city, -1.62, total, ha="center", va="center", fontweight="bold" if ends else None, bbox=dict(boxstyle="circle,pad=0.3", fc="white", ec=INK) if ends else None)
    for y, text in [(0.62, "there"), (-0.62, "back"), (-1.12, "back − there"), (-1.62, "running sum")]:
        ax.text(-0.45, y, text, ha="right", va="center", color=MUTED)
    save(figure, "running-sums")


def score():
    """The score of each price round for the cities of `prices`, and the length of their best tour."""
    import dashing_salesman as ds

    xy = uniform(120, 4)
    scores = [tree.value for _, tree in model.price_rounds(model.distances(xy))]
    best = ds.Instance.from_coordinates(xy).solve_exact(time_budget=60)
    assert best.proven_optimal
    top = int(np.argmax(scores))
    figure, ax = plt.subplots(figsize=(8.5, 3.8))
    ax.axhline(best.cost, color=ORANGE, lw=2)
    ax.plot(scores, color=BLUE, lw=2)
    ax.plot(top, scores[top], "o", color=BLUE, ms=8)
    ax.text(0, best.cost + 6, f"length of the best tour: {best.cost:.0f}")
    ax.text(top, scores[top] - 22, f"best score: {scores[top]:.0f}, in round {top}", ha="right")
    ax.text(0.8, scores[0] + 10, f"no prices: {scores[0]:.0f}")
    ax.text(6, min(scores) + 2, "the first steps are too large", color=MUTED)
    ax.set(xlabel="round", ylabel="score", xlim=(-1, 102), ylim=(min(scores) - 15, best.cost + 32))
    save(figure, "score")


def circles():
    """Exchanging arcs without turning anything around: one circle, two circles, one circle."""
    angles = np.radians(90 - 40 * np.arange(9))
    xy = np.c_[np.cos(angles), np.sin(angles)]
    first = [(i, (i + 1) % 9) for i in range(9)]
    second = [arc for arc in first if arc not in [(2, 3), (5, 6)]] + [(2, 6), (5, 3)]
    third = [arc for arc in second if arc not in [(5, 3), (7, 8)]] + [(5, 8), (7, 3)]
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 4.5))
    panels = [("A tour: 1 circle", first, [], [(2, 3), (5, 6)]), ("After 2 arcs: 2 circles", second, [(2, 6), (5, 3)], [(5, 3), (7, 8)]), ("After 3 arcs: 1 circle again", third, [(2, 6), (5, 8), (7, 3)], [])]
    for ax, (title, arcs, new, cut) in zip(axes, panels):
        map_axes(ax, xy, 0.13)
        for a, b in arcs:
            color = ORANGE if (a, b) in cut else BLUE if (a, b) in new else MUTED
            style = (0, (2, 1.5)) if (a, b) in cut else "-"
            ax.annotate("", xy[b], xy[a], arrowprops=dict(arrowstyle="-", color=color, lw=2.4, ls=style, shrinkA=7, shrinkB=9))
            ax.annotate("", xy[b], xy[a] + 0.75 * (xy[b] - xy[a]), arrowprops=dict(arrowstyle="-|>", color=color, lw=2.4, shrinkA=0, shrinkB=6, mutation_scale=15))
        dots(ax, xy, 50)
        for city in range(9):
            ax.text(*(1.15 * xy[city]), "ABCDEFGHI"[city], ha="center", va="center", fontweight="bold")
        ax.set_title(title)
    marks = [plt.Line2D([], [], color=color, lw=2.4, ls=style) for color, style in [(ORANGE, (0, (2, 1.5))), (BLUE, "-"), (MUTED, "-")]]
    figure.legend(marks, ["cut next", "new", "unchanged"], loc="lower center", ncol=3, frameon=False)
    save(figure, "circles")


def account():
    """The bank account of a closed chain, two times around. From its lowest point on, it never goes into debt."""
    changes = [1, -3, 5]
    total = np.cumsum([0, *changes, *changes])
    low = int(np.argmin(total))
    minus = lambda text: text.replace("-", "−")
    figure, axes = plt.subplots(1, 2, figsize=(12.5, 4.2))
    for ax, begin, title in zip(axes, [0, low], ["Start anywhere: we go into debt", "Start at the lowest point: no debts"]):
        balance = total - total[begin]
        ax.axhline(0, color=ORANGE, lw=1.5, ls=(0, (2, 2)), zorder=1)
        ax.plot(balance, color=FAINT, lw=2.5, zorder=2)
        ax.plot(range(begin, begin + 4), balance[begin : begin + 4], color=BLUE, lw=3, zorder=2)
        for step, change in enumerate(2 * changes):
            ours = begin <= step < begin + 3
            down = change < 0
            ax.text(step + (0.55 if down else 0.38), balance[step : step + 2].mean() + (0.8 if down else 0.3), minus(f"{change:+d}"), ha="left" if down else "right", color=INK if ours else MUTED)
        for step, height in enumerate(balance):
            ours = begin <= step < begin + 4
            ax.plot(step, height, "o", ms=21, mfc="white", mec=BLUE if ours else FAINT, mew=2.5, zorder=3)
            ax.text(step, height, minus(str(height)), ha="center", va="center", color=INK if ours else MUTED, fontweight="bold" if ours else None, zorder=4)
        ax.text(begin, -1.4, "start", ha="center")
        ax.set(title=title, xlim=(-0.4, 6.4), ylim=(balance.min() - 1.6, balance.max() + 1))
        ax.axis("off")
    marks = [plt.Line2D([], [], color=color, lw=width, ls=style) for color, width, style in [(BLUE, 3, "-"), (FAINT, 2.5, "-"), (ORANGE, 1.5, (0, (2, 2)))]]
    figure.legend(marks, ["our move", "the same chain, two times around", "an empty account"], loc="lower center", ncol=3, frameon=False)
    figure.subplots_adjust(bottom=0.12, wspace=0.08)
    save(figure, "account")


def boxes():
    """How one city rules out many edges at once: no city in a box can be closer than the box itself."""
    random = np.random.default_rng(3)
    here, limit = np.array([1.5, 2.0]), 1.3
    corners = [(0, 0), (4, 0), (8, 0), (0, 2.9), (4, 2.9), (8, 2.9)]
    figure, ax = plt.subplots(figsize=(10, 5.2))
    ax.set(xlim=(-0.2, 12.2), ylim=(-0.2, 6), aspect="equal")
    ax.axis("off")
    for corner in np.array(corners):
        xy = corner + (0.2, 0.2) + random.random((14, 2)) * (3.4, 2.3)
        nearest = np.clip(here, corner, corner + (3.8, 2.7))
        far = np.hypot(*(nearest - here)) > limit
        ax.add_patch(plt.Rectangle(corner, 3.8, 2.7, fc="#f1f1f1" if far else "white", ec=MUTED if far else BLUE, lw=1.2 if far else 2.4))
        dots(ax, xy, 18, "#a8a8a8" if far else INK)
        if far:
            ax.plot(*np.array([here, nearest]).T, color=ORANGE, lw=1.8, ls=(0, (2, 2)), zorder=3)
    ax.add_patch(plt.Circle(here, limit, fc=BLUE, alpha=0.13, lw=0))
    ax.scatter(*here, s=130, color=INK, zorder=4)
    marks = [
        plt.Line2D([], [], marker="o", ls="", ms=10, color=INK), plt.Line2D([], [], marker="o", ls="", ms=13, color=BLUE, alpha=0.2),
        plt.Line2D([], [], color=ORANGE, lw=1.8, ls=(0, (2, 2))), plt.Line2D([], [], marker="s", ls="", ms=11, mfc="#f1f1f1", mec=MUTED),
    ]  # fmt: skip
    figure.legend(marks, ["our city", "short enough", "shortest way to a box", "dismissed box"], loc="lower center", ncol=4, frameon=False)
    figure.subplots_adjust(bottom=0.1)
    save(figure, "boxes")


def auction():
    """Prices for entering and leaving, for two cities A and B that both want C as their successor."""
    costs = np.array([[2, 5], [3, 9]])
    enter, leave = np.array([4, 0]), np.array([-5, -7])
    where = {"A": (0, 1), "B": (0, 0), "C": (2, 1), "D": (2, 0)}
    panels = [
        ("1. Both want C", costs, [0, 0], {}),
        ("2. Entering C costs 4 more: A takes D", costs + enter, [1, 0], {"C": "+4"}),
        ("3. Discounts for leaving", costs + enter + leave[:, None], [1, 0], {"A": "−5", "B": "−7", "C": "+4"}),
    ]
    figure, axes = plt.subplots(1, 3, figsize=(12.5, 3.6))
    for ax, (title, shown, picks, prices) in zip(axes, panels):
        ax.set(xlim=(-0.65, 2.65), ylim=(-0.35, 1.45))
        ax.axis("off")
        for one in (0, 1):
            for two in (0, 1):
                a, b = np.array(where["AB"[one]], float), np.array(where["CD"[two]], float)
                chosen = picks[one] == two
                ax.annotate("", b, a, arrowprops=dict(arrowstyle="-|>", color=BLUE if chosen else FAINT, lw=3 if chosen else 1.6, shrinkA=13, shrinkB=13, mutation_scale=16), zorder=2 if chosen else 1)
                ax.text(*(a + 0.3 * (b - a)), shown[one, two], ha="center", va="center", fontweight="bold" if chosen else None, bbox=dict(color="white", pad=1.5), zorder=3)
        for name, (x, y) in where.items():
            ax.plot(x, y, "o", ms=23, mfc="white", mec=INK, mew=1.6, zorder=4)
            ax.text(x, y, name, ha="center", va="center", fontweight="bold", zorder=5)
            if name in prices:
                ax.text(x + (0.24 if x else -0.24), y, prices[name], ha="left" if x else "right", va="center", bbox=dict(boxstyle="round,pad=0.25", fc="#fde3d6", ec=ORANGE), zorder=5)
        ax.set_title(title)
    marks = [plt.Line2D([], [], color=BLUE, lw=3), plt.Line2D([], [], color=FAINT, lw=1.6), plt.Line2D([], [], marker="s", ls="", ms=11, mfc="#fde3d6", mec=ORANGE)]
    figure.legend(marks, ["the cheapest choice of A and of B", "other arcs", "price"], loc="lower center", ncol=3, frameon=False)
    figure.subplots_adjust(bottom=0.14)
    save(figure, "auction")


def stretches():
    """Whether new edges give one tour: jump from stretch to stretch and count."""
    figure, axes = plt.subplots(1, 2, figsize=(12.5, 3.5))
    parts, colors = [(0, 3), (4, 7), (8, 11)], [BLUE, AQUA, VIOLET]
    panels = [("One tour: we visit all 3 parts", [(3, 8), (11, 4), (7, 0)]), ("Circles: we are back after 1 part", [(3, 0), (7, 11), (8, 4)])]
    for ax, (title, new) in zip(axes, panels):
        ax.set(xlim=(-0.6, 11.6), ylim=(-1.5, 3.3))
        ax.axis("off")
        for (begin, end), color in zip(parts, colors):
            ax.plot([begin, end], [0, 0], color=color, lw=5, zorder=1)
            ax.plot(range(begin, end + 1), [0] * 4, "o", color=color, ms=7)
            ax.plot([begin, end], [0, 0], "o", ms=13, mfc="white", mec=color, mew=2.5, zorder=3)
        for city in range(12):
            loose = city % 4 in (0, 3)
            ax.text(city, -0.75, city, ha="center", va="center", fontweight="bold" if loose else None, color=INK if loose else "#a8a8a8")
        for a, b in new:
            x = np.linspace(0, np.pi, 60)
            height = 0.32 * abs(a - b)
            ax.plot((a + b) / 2 - (b - a) / 2 * np.cos(x), 0.3 + height * np.sin(x), color=ORANGE, lw=2.4)
        ax.set_title(title)
    marks = [plt.Line2D([], [], color=BLUE, lw=5), plt.Line2D([], [], marker="o", ls="", ms=11, mfc="white", mec=INK, mew=2), plt.Line2D([], [], color=ORANGE, lw=2.4)]
    figure.legend(marks, ["part that stays together", "loose end", "new edge"], loc="lower center", ncol=3, frameon=False)
    save(figure, "stretches")


def flow():
    """What `solve` does, step by step, and the two ways to spend the rest of the time."""
    figure, ax = plt.subplots(figsize=(10, 5.6))
    ax.set(xlim=(0, 10), ylim=(0, 5.6))
    ax.axis("off")

    def box(x, y, width, text, color=MUTED, height=0.74, fill="white"):
        ax.add_patch(matplotlib.patches.FancyBboxPatch((x - width / 2, y - height / 2), width, height, boxstyle="round,pad=0,rounding_size=0.1", fc=fill, ec=color, lw=1.8))
        ax.text(x, y, text, ha="center", va="center", linespacing=1.4)

    def arrow(*points, color=MUTED):
        ax.plot(*np.array(points[:-1]).T, color=color, lw=1.8) if len(points) > 2 else None
        ax.annotate("", points[-1], points[-2], arrowprops=dict(arrowstyle="-|>", color=color, lw=1.8, shrinkA=0, shrinkB=0, mutation_scale=15))

    ax.text(0.15, 5.4, "Preparation", color=MUTED)
    for x, text in [(1.15, "1. Renumber\nthe cities"), (3.1, "2. Prices"), (4.95, "3. Candidates")]:
        box(x, 4.8, 1.6, text)
    ax.text(6.0, 5.4, "One good tour", color=MUTED)
    box(6.9, 4.8, 1.6, "4. Greedy tour", INK)
    box(8.9, 4.8, 1.6, "5. Local\nsearch", INK)
    for one, two in [(1.95, 2.3), (3.9, 4.15), (5.75, 6.1), (7.7, 8.1)]:
        arrow((one, 4.8), (two, 4.8))
    arrow((8.9, 4.43), (8.9, 3.95), (5, 3.95), (5, 3.62))
    box(5, 3.25, 3.9, "Enough time for this many cities?", INK, fill="#f3f3f3")
    arrow((3.05, 3.25), (2.3, 3.25), (2.3, 2.62), color=BLUE)
    arrow((6.95, 3.25), (7.7, 3.25), (7.7, 2.62), color=ORANGE)
    ax.text(2.6, 3.36, "no", ha="center")
    ax.text(7.4, 3.36, "yes", ha="center")
    box(2.3, 2.1, 3.9, "6a. Kick one tour per core\nbreak, repair, keep or undo", BLUE, 1.04)
    box(7.7, 2.1, 3.9, "6b. Combine many tours\nup to 300 tours have children", ORANGE, 1.04)
    for x, color in [(2.3, BLUE), (7.7, ORANGE)]:
        side = -1 if x < 5 else 1
        edge = x + side * 1.95
        arrow((edge, 1.85), (edge + side * 0.25, 1.85), (edge + side * 0.25, 2.35), (edge, 2.35), color=color)
        arrow((x, 1.58), (x, 0.55), (5 + side * 1.0, 0.55), color=color)
        ax.text(x + side * 0.12, 1.05, "time is up", ha="right" if side < 0 else "left", va="center", color=MUTED)
    ax.text(5, 2.1, "almost, and\nseveral cores:\nboth", ha="center", va="center", linespacing=1.4, color=MUTED)
    box(5, 0.55, 2.0, "The tour", INK)
    save(figure, "flow")


def best_of_both():
    """Eight cities in a ring. One parent has a mistake on the left, the other one on the right."""
    angles = np.radians(90 - 22.5 - 45 * np.arange(8))
    xy = np.c_[1.35 * np.cos(angles), np.sin(angles)] * 3
    d = np.round(model.distances(xy), 1)
    first, second = model.edges_of([0, 1, 2, 3, 4, 6, 5, 7]), model.edges_of([0, 2, 1, 3, 4, 5, 6, 7])
    found = sorted(model.loops(first, second, rnd.Random(0)), key=min)
    assert [set(loop) for loop in found] == [{0, 1, 2, 3}, {4, 5, 6, 7}]
    good, bad = [(first - out) | new for out, new in map(model.swapped, reversed(found))]
    assert good == model.edges_of(list(range(8)))
    length = lambda edges: f"length {model.total(d, edges):.1f}"
    figure, axes = plt.subplots(1, 5, figsize=(16, 2.9))
    panels = [
        (f"Parent 1\n{length(first)}", [(first, BLUE)]),
        (f"Parent 2\n{length(second)}", [(second, ORANGE)]),
        ("Where they differ:\ntwo loops", [(first & second, FAINT), (first - second, BLUE), (second - first, ORANGE)]),
        (f"Parent 1, left loop swapped\n{length(good)}", [(good & first, BLUE), (good - first, ORANGE)]),
        (f"Parent 1, right loop swapped\n{length(bad)}", [(bad & first, BLUE), (bad - first, ORANGE)]),
    ]
    for ax, (title, groups) in zip(axes, panels):
        map_axes(ax, xy, 0.12)
        for edges, color in groups:
            lines(ax, xy, edges, color, 2.6)
        dots(ax, xy, 40)
        for city in range(8):
            ax.text(*(xy[city] + np.array([0.5, 0.65]) * (np.cos(angles[city]), np.sin(angles[city]))), "ABCDEFGH"[city], ha="center", va="center", fontweight="bold")
        ax.set_title(title)
    marks = [plt.Line2D([], [], color=color, lw=2.6) for color in (BLUE, ORANGE, FAINT)]
    figure.legend(marks, ["from parent 1", "from parent 2", "in both"], loc="lower center", ncol=3, frameon=False, bbox_to_anchor=(0.5, -0.08))
    save(figure, "best-of-both")


def birth():
    """How two tours get a child, in slow motion: a loop that leaves two circles, which are then merged."""
    for seed in range(1, 500):
        xy = uniform(60, seed)
        search, _, _ = model.prepared(xy)
        d, (first, second) = search.d, raise_population(search, 2, seed)
        random = rnd.Random(seed)
        for loop in model.loops(first, second, random):
            out, new = model.swapped(loop)
            apart = first - out | new
            steps = list(model.merge(d, search.rows, apart))
            if not (8 <= len(loop) <= 14 and len(set(loop)) == len(loop) and len(model.circles(apart)) == 2 and len(steps) == 1):
                continue
            merged_out, merged_new, result = steps[0]
            small = min(model.circles(apart), key=len)
            if len(small) >= 6 and model.total(d, result) < min(model.total(d, first), model.total(d, second)) - 1:
                break
        else:
            continue
        break
    figure, ax = plt.subplots(figsize=(6, 6.5))
    figure.subplots_adjust(0.02, 0.02, 0.98, 0.9)
    film = Film(figure, "birth")

    def scene(title, groups, seconds):
        ax.clear()
        map_axes(ax, xy)
        for edges, color, width, style in groups:
            lines(ax, xy, map(tuple, edges), color, width, linestyles=style)
        dots(ax, xy)
        ax.set_title(title)
        film.show(seconds)

    dashed = (0, (2, 1.5))
    length = lambda edges: f"length {model.total(d, edges):.0f}"
    both = first & second
    scene(f"Parent 1\n{length(first)}", [(first, BLUE, 2, "-")], 2.5)
    scene(f"Parent 2\n{length(second)}", [(second, ORANGE, 2, "-")], 2.5)
    apart_groups = [(both, FAINT, 2, "-"), (first - second, BLUE, 2, "-"), (second - first, ORANGE, 2, "-")]
    scene("Both at once. Gray: they agree\nblue: only in parent 1, orange: only in parent 2", apart_groups, 3.5)
    walk = [frozenset(step) for step in zip(loop, loop[1:] + loop[:1])]
    for count in range(1, len(walk) + 1):
        steps_done = walk[:count]
        shown = [(first | second, FAINT, 1.4, "-"), (steps_done[::2], BLUE, 3, "-"), (steps_done[1::2], ORANGE, 3, "-")]
        scene(f"Walk along a loop: blue, orange, blue, orange ...\nstep {count} of {len(walk)}", shown, 0.6 if count < len(walk) else 2)
    scene("Take the blue edges of the loop out of parent 1 ...\n ", [(first - out, MUTED, 1.6, "-"), (out, BLUE, 2.4, dashed)], 2.5)
    scene(f"... and put the orange ones in\ntwo circles, {length(apart)}", [(apart - new, MUTED, 1.6, "-"), (new, ORANGE, 2.8, "-")], 3)
    scene("The cheapest way to join them: these two edges go ...\n ", [(apart - merged_out, MUTED, 1.6, "-"), (merged_out, VIOLET, 2.4, dashed)], 2.5)
    scene(f"... and these two come in. A child is born!\n{length(result)}", [(result - merged_new, MUTED, 1.6, "-"), (merged_new, VIOLET, 2.8, "-")], 2)
    film.end()


def population():
    """Thirty tours on top of each other, generation by generation, until they agree."""
    xy = uniform()
    search, _, _ = model.prepared(xy)
    d, tours = search.d, raise_population(search, 30)
    lengths = [[model.total(d, tour) for tour in tours]]
    history = [[set(tour) for tour in tours]]
    for tours in model.generations(d, search.rows, tours):
        history.append([set(tour) for tour in tours])
        lengths.append([model.total(d, tour) for tour in tours])
    last = len(history) - 1
    figure, (ax, curve) = plt.subplots(1, 2, figsize=(10, 5.2))
    figure.subplots_adjust(0.02, 0.12, 0.97, 0.88, wspace=0.18)
    film = Film(figure, "population")
    mean, best = [np.mean(row) for row in lengths], [min(row) for row in lengths]
    for number, tours in enumerate(history):
        counts = model.Counter(edge for tour in tours for edge in tour)
        everywhere = [edge for edge, count in counts.items() if count == len(tours)]
        ax.clear()
        map_axes(ax, xy)
        for edge, count in counts.items():
            if count < len(tours):
                lines(ax, xy, [tuple(edge)], ORANGE, 1.8, alpha=0.15 + 0.85 * count / len(tours))
        lines(ax, xy, map(tuple, everywhere), BLUE, 1.8)
        dots(ax, xy, 7)
        ax.set_title(f"Generation {number}: {len(counts)} different edges\nblue: in all 30 tours, orange: only in some")
        curve.clear()
        for generation in range(number + 1):
            curve.plot([generation] * len(tours), lengths[generation], ".", color=FAINT, ms=5, zorder=1)
        curve.plot(mean[: number + 1], color=ORANGE, lw=2, label="average tour")
        curve.plot(best[: number + 1], color=BLUE, lw=2, label="best tour")
        curve.set(xlim=(-0.4, last + 0.4), ylim=(min(best) - 3, max(lengths[0]) + 3), xlabel="generation", title="Length of the tours (gray: each of the 30)")
        curve.legend(frameon=False, loc="upper right")
        curve.grid(axis="y", color="#eeeeee")
        film.show(2.5 if number == 0 else 0.8)
    film.end()


def halves():
    """Two halves per city turn one-way costs into an instance where directions take care of themselves."""
    figure, axes = plt.subplots(1, 2, figsize=(10.5, 3.9))
    centers = np.array([(0, 0), (2.6, 0), (2.6, 1.9), (0, 1.9)])
    towards = np.array([(1, 0), (0, 1), (-1, 0), (0, -1)])  # where the arc out of each city goes
    for ax, title in zip(axes, ["Four cities with one-way arcs", "The same tour through eight halves"]):
        ax.set(xlim=(-0.95, 3.55), ylim=(-0.75, 2.65), aspect="equal", title=title)
        ax.axis("off")
    for city in range(4):
        after = (city + 1) % 4
        axes[0].annotate("", centers[after], centers[city], arrowprops=dict(arrowstyle="-|>", color=BLUE, lw=2.4, shrinkA=15, shrinkB=15, mutation_scale=17))
        axes[0].plot(*centers[city], "o", ms=25, mfc="white", mec=INK, mew=1.6)
        axes[0].text(*centers[city], "ABCD"[city], ha="center", va="center", fontweight="bold")
    enter = centers - 0.38 * np.roll(towards, 1, axis=0)
    leave = centers + 0.38 * towards
    for city in range(4):
        axes[1].plot(*np.array([enter[city], leave[city]]).T, color=ORANGE, lw=4, zorder=1)
        axes[1].plot(*np.array([leave[city], enter[(city + 1) % 4]]).T, color=BLUE, lw=2.4, zorder=1)
        for place, color in [(enter[city], "#dcebfb"), (leave[city], "white")]:
            axes[1].plot(*place, "o", ms=17, mfc=color, mec=INK, mew=1.4, zorder=2)
        outside = centers[city] + 0.2 * np.sign(centers[city] - centers.mean(0))
        axes[1].text(*outside, "ABCD"[city], ha="center", va="center", fontweight="bold")
    marks = [plt.Line2D([], [], marker="o", ls="", ms=11, mfc=color, mec=INK) for color in ("#dcebfb", "white")]
    marks += [plt.Line2D([], [], color=ORANGE, lw=4), plt.Line2D([], [], color=BLUE, lw=2.4)]
    figure.legend(marks, ["entering half", "leaving half", "rope: never cut", "costs as much as the arc"], loc="lower center", ncol=4, frameon=False, bbox_to_anchor=(0.5, -0.04))
    save(figure, "halves")


PICTURES = [pipeline, bounds, prices, price_example, price_map, candidates, alpha, start, two_opt, move, local_search, double_bridge, half_bridge, landscape, slow_kicks, kick, cooling, route, pieces, hilbert, one_way, tour_apart, two_edges, two_worlds, paths, spread_out, assignment, running_sums, score, circles, account, boxes, auction, stretches, flow, best_of_both, birth, population, halves]

if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    for picture in PICTURES:
        if len(sys.argv) == 1 or picture.__name__ in sys.argv[1:]:
            picture()
            print(picture.__name__, flush=True)
