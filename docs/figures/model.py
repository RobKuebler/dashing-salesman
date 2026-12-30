"""A small, slow model of `solve` for round trips given as coordinates, only used to draw the pictures.

It follows the rules and constants of the Rust code (search.rs, candidates.rs, city_prices.rs,
crossover.rs) but leaves out everything that is only there for speed, and the second stage of the
crossover. It compares all pairs of cities, so keep it to a few hundred.
"""

import math
import random as rnd
from collections import Counter

import numpy as np

BREADTH = [8, 8, 3]


def distances(xy):
    return np.hypot(*(xy[:, None] - xy[None]).transpose(2, 0, 1))


class Tree:
    """A cheapest spanning tree under city prices."""

    def __init__(self, d, prices):
        n = len(d)
        priced = d + prices[:, None] + prices[None]
        dearest = np.full((n, n), -np.inf)  # on the way between two cities
        inside, self.edges = [0], []
        best = priced[0].copy()
        near = np.zeros(n, int)
        best[0] = np.inf
        while len(inside) < n:
            city = int(best.argmin())
            up = near[city]
            self.edges.append((int(up), city))
            way = np.maximum(dearest[up, inside], priced[up, city])
            dearest[city, inside] = dearest[inside, city] = way
            inside.append(city)
            best[city] = np.inf
            closer = priced[city] < best
            closer[inside] = False
            best[closer], near[closer] = priced[city][closer], city
        self.degrees = np.bincount(np.ravel(self.edges), minlength=n)
        self.value = sum(priced[a, b] for a, b in self.edges) - 2 * prices.sum()
        self.alpha = priced - dearest
        np.fill_diagonal(self.alpha, np.inf)


def price_rounds(d, rounds=100):
    """Yields (prices, tree) of every round."""
    prices = np.zeros(len(d))
    tree = Tree(d, prices)
    first = step = tree.value / len(d)
    before = np.full(len(d), 2)
    yield prices.copy(), tree
    for done in range(rounds):
        if done:
            step *= (0.01 * first / step) ** (1 / (rounds - done))
        prices += step * (0.7 * tree.degrees + 0.3 * before - 2)
        before = tree.degrees
        tree = Tree(d, prices)
        yield prices.copy(), tree


def by_quadrant(xy, d, city, count):
    dx, dy = (xy - xy[city]).T
    chosen = []
    for quadrant in [(dx > 0) & (dy >= 0), (dx <= 0) & (dy > 0), (dx < 0) & (dy <= 0), (dx >= 0) & (dy < 0)]:
        there = np.flatnonzero(quadrant)
        chosen += there[d[city, there].argsort()][:count].tolist()
    return sorted(chosen, key=lambda other: d[city, other])


def candidates(xy, d, tree, prices):
    """Per city: 5 with the smallest alpha, then the nearest two per quadrant, 8 in all."""
    rows = []
    for city in range(len(xy)):
        chosen = np.lexsort((d[city], tree.alpha[city]))[:5].tolist()
        nearest = [other for other in d[city].argsort().tolist() if other != city]
        for other in by_quadrant(xy, d, city, 2) + nearest:
            if len(chosen) < 8 and other not in chosen:
                chosen.append(other)
        rows.append(sorted(chosen, key=lambda other: d[city, other] + prices[other]))
    return rows


def greedy(d, cost, rows=()):
    """Greedy edge matching. Yields the edges as they are taken: first those between candidates by
    `cost`, then the rest by distance."""
    n = len(d)
    first = {(min(a, b), max(a, b)) for a, row in enumerate(rows) for b in row}
    rest = [(a, b) for a in range(n) for b in range(a + 1, n) if (a, b) not in first]
    part, degree, taken = list(range(n)), [0] * n, 0

    def find(a):
        while part[a] != a:
            a = part[a]
        return a

    for a, b in sorted(first, key=lambda e: cost[e]) + sorted(rest, key=lambda e: d[e]):
        if degree[a] < 2 and degree[b] < 2 and (find(a) != find(b) or taken == n - 1):
            part[find(a)] = find(b)
            degree[a] += 1
            degree[b] += 1
            taken += 1
            yield a, b


def order_of(edges):
    joined = {}
    for a, b in edges:
        joined.setdefault(a, []).append(b)
        joined.setdefault(b, []).append(a)
    order, before = [0], None
    while len(order) < len(joined):
        a, b = joined[order[-1]]
        before, following = order[-1], (b if a == before else a)
        order.append(following)
    return order


class Search:
    def __init__(self, xy, d, prices, rows, order, seed=0):
        self.xy, self.d, self.rows = xy, d, rows
        self.cost = (d + prices[:, None] + prices[None]).tolist()
        self.random = rnd.Random(seed)
        self.set(order)
        self.queue = list(order)
        self.last = None  # the edges the last move took out and put in

    def set(self, order):
        self.order = list(order)
        self.place = {city: place for place, city in enumerate(order)}

    def length(self):
        return sum(self.d[a, b] for a, b in self.edges())

    def edges(self):
        return list(zip(self.order, self.order[1:] + self.order[:1]))

    def beside(self, city, forwards):
        return self.order[(self.place[city] + (1 if forwards else -1)) % len(self.order)]

    def rejoin(self, out, new):
        """The order after exchanging edges, or None if that makes several tours."""
        n = len(self.order)
        cuts = sorted(self.place[a] if self.beside(a, True) == b else self.place[b] for a, b in out)
        joined = {}
        for a, b in new:
            joined.setdefault(a, []).append(b)
            joined.setdefault(b, []).append(a)
        pieces = []
        for one, two in zip(cuts, cuts[1:] + [cuts[0] + n]):
            pieces.append([self.order[place % n] for place in range(one + 1, two + 1)])
        ends = {}
        for piece in pieces:
            ends.setdefault(piece[0], []).append((piece, 1))
            ends.setdefault(piece[-1], []).append((piece, -1))
        order, left = list(pieces[0]), {k: list(v) for k, v in joined.items()}
        done = {id(pieces[0])}
        while len(done) < len(pieces):
            tail = order[-1]
            if not left.get(tail):
                return None
            to = left[tail].pop()
            left[to].remove(tail)
            way = [(piece, sign) for piece, sign in ends[to] if id(piece) not in done]
            if not way:
                return None
            piece, sign = way[0]
            done.add(id(piece))
            order += piece[::sign]
        return order

    def improve(self, city):
        """Carries out the first move found that begins at `city` and helps."""
        for forwards in [True, False]:
            far = self.beside(city, forwards)
            if self.extend([(city, far)], [], self.cost[city][far]):
                return True
        return False

    def extend(self, out, new, gain):
        first, start = out[0][0], out[-1][1]
        for to in self.rows[start][: BREADTH[len(out) - 1]]:
            rest = gain - self.cost[start][to]
            if rest <= 1e-9:
                break
            if to in (self.beside(start, True), self.beside(start, False)):
                continue
            for forwards in [True, False]:
                far = self.beside(to, forwards)
                if any({to, far} == set(edge) for edge in out):
                    continue
                more = rest + self.cost[to][far]
                removed, added = [*out, (to, far)], [*new, (start, to)]
                if far != first and more - self.cost[far][first] > 1e-9:
                    order = self.rejoin(removed, [*added, (far, first)])
                    if order:
                        self.apply(order, removed, [*added, (far, first)])
                        return True
                if len(removed) < 4 and self.extend(removed, added, more):
                    return True
        return False

    def apply(self, order, out, new):
        self.last = (out, new)
        self.set(order)
        for city in dict.fromkeys(city for edge in out for city in edge):
            if city not in self.queue:
                self.queue.append(city)

    def local_search(self):
        """Yields after each move."""
        while self.queue:
            city = self.queue.pop(0)
            while self.improve(city):
                yield city

    def detour(self, city):
        return self.cost[city][self.beside(city, True)] - self.cost[city][self.rows[city][0]]

    def kick(self, first=None):
        """A double bridge at four places that lie close together. Returns the places."""
        n = len(self.order)
        if first is None:
            first = self.random.randrange(n)
            if self.random.random() < 0.5:
                first = max([first, *(self.random.randrange(n) for _ in range(7))], key=self.detour)
        places = [first]
        for _ in range(3):
            city, steps = first, 0
            while steps < 10 or city in places:
                city = self.random.choice(self.rows[city])
                steps += 1
            places.append(city)
        a, b, c, e = sorted(self.place[city] for city in places)
        o = self.order
        out = [(o[p], o[(p + 1) % n]) for p in (a, b, c, e)]
        new = [(o[a], o[c + 1]), (o[e], o[b + 1]), (o[c], o[a + 1]), (o[b], o[(e + 1) % n])]
        self.apply(o[: a + 1] + o[c + 1 : e + 1] + o[b + 1 : c + 1] + o[a + 1 : b + 1] + o[e + 1 :], out, new)
        return places

    def long_edges(self, limit):
        cheapest = {city: min(self.d[city, other] for other in row) for city, row in enumerate(self.rows)}
        return [(a, b) for a, b in self.edges() if self.d[a, b] - max(cheapest[a], cheapest[b]) > limit]

    def route_kick(self, limit):
        """Reconnects 2 to 4 long edges that lie close together."""
        edges = self.long_edges(limit)
        if len(edges) < 2:
            return False
        first = edges.pop(self.random.randrange(len(edges)))
        edges.sort(key=lambda edge: min(self.d[a, b] for a in first for b in edge))
        out = [first, *self.random.sample(edges[:8], min(self.random.randint(1, 3), len(edges)))]
        ways = []
        while len(ways) < 4:
            ends = [city for edge in out for city in edge]
            self.random.shuffle(ends)
            new = list(zip(ends[::2], ends[1::2]))
            if {frozenset(edge) for edge in new} == {frozenset(edge) for edge in out}:
                continue
            if any(a == b for a, b in new):
                continue
            order = self.rejoin(out, new)
            if order:
                ways.append((sum(self.d[edge] for edge in new), order, new))
        _, order, new = min(ways)
        self.apply(order, out, new)
        return True

    def accept(self, before, temperature):
        """Keeps the tour, or goes back to `before`."""
        change = self.length() - before[1]
        if change <= 1e-9 or temperature > 0 and self.random.random() < math.exp(-change / temperature):
            return True
        self.set(before[0])
        self.queue = []
        return False


def prepared(xy, seed=0):
    """Everything up to the starting tour. Returns the search and what led there."""
    d = distances(xy)
    rounds = list(price_rounds(d))
    prices, tree = max(rounds, key=lambda one: one[1].value)
    rows = candidates(xy, d, tree, prices)
    start = list(greedy(d, d + prices[:, None] + prices[None], rows))
    return Search(xy, d, prices, rows, order_of(start), seed), rounds, start


def edges_of(order):
    """The edges of a tour, without a direction."""
    return {frozenset(edge) for edge in zip(order, order[1:] + order[:1])}


def ends_of(edges):
    """For each city, the other ends of its edges."""
    ends = {}
    for a, b in edges:
        ends.setdefault(a, []).append(b)
        ends.setdefault(b, []).append(a)
    return ends


def loops(first, second, random):
    """Splits the edges that only one of two tours has into loops, at random. A loop is a list of cities.
    Its first edge is from the first tour, the next one from the second, and so on in turns."""
    left = [ends_of(sorted(map(sorted, first - second))), ends_of(sorted(map(sorted, second - first)))]
    starts, found = list(left[0]), []
    random.shuffle(starts)
    for start in starts:
        while left[0][start]:
            walk = [start]
            while walk:
                city, ends = walk[-1], left[(len(walk) - 1) % 2]
                to = random.choice(ends[city])
                ends[city].remove(to)
                ends[to].remove(city)
                parity = len(walk) % 2
                place = next((i for i in range(parity, len(walk), 2) if walk[i] == to), None)
                if place is None:
                    walk.append(to)
                    continue
                # We left this city over an edge of the same tour before, so the way since then is a loop.
                loop, walk = walk[place:], walk[:place]
                found.append(loop[parity:] + loop[:parity])
                if place:
                    walk.append(to)
    return found


def swapped(loop):
    """The edges that a loop takes out of the first tour, and those that it puts in."""
    steps = [frozenset(step) for step in zip(loop, loop[1:] + loop[:1])]
    return set(steps[::2]), set(steps[1::2])


def circles(edges):
    """The separate circles that the edges form, as sets of cities."""
    ends, left, found = ends_of(edges), set(range(len(edges))), []
    while left:
        circle, todo = set(), [min(left)]
        while todo:
            city = todo.pop()
            if city not in circle:
                circle.add(city)
                todo += ends[city]
        found.append(circle)
        left -= circle
    return found


def merge(d, rows, edges):
    """Joins the smallest circle with another one in the cheapest way, until one is left. Yields the edges
    that go out and in, and the result."""
    while len(parts := circles(edges)) > 1:
        ends, small = ends_of(edges), min(parts, key=len)
        ways = [(d[a, c] + d[b, e] - d[a, b] - d[c, e], a, b, c, e) for a in small for c in rows[a] if c not in small for b in ends[a] for e in ends[c]]
        if not ways:
            return
        _, a, b, c, e = min(ways)
        out, new = {frozenset((a, b)), frozenset((c, e))}, {frozenset((a, c)), frozenset((b, e))}
        edges = edges - out | new
        yield out, new, edges


def total(d, edges):
    return sum(d[tuple(edge)] for edge in edges)


def child(d, rows, parent, loop):
    """The first parent with the edges of a loop exchanged and all circles merged, or None if it is not
    shorter then."""
    out, new = swapped(loop)
    edges = parent - out | new
    if total(d, edges) >= total(d, parent) - 1e-9:
        return None
    for _, _, edges in merge(d, rows, edges):
        pass
    return edges if len(circles(edges)) == 1 and total(d, edges) < total(d, parent) - 1e-9 else None


def lost_variety(counts, tours, parent, edges):
    """How much less the tours differ (as entropy) if a child replaces its first parent."""
    share = lambda count: -count / tours * math.log(count / tours) if count else 0
    lost = sum(share(counts[edge]) - share(counts[edge] - 1) for edge in parent - edges)
    return lost + sum(share(counts[edge]) - share(counts[edge] + 1) for edge in edges - parent)


def generations(d, rows, tours, seed=0, children=30):
    """Changes the tours, given as sets of edges, and yields after each generation."""
    random, counts = rnd.Random(seed), Counter(edge for tour in tours for edge in tour)
    changed = True
    while changed:
        changed = False
        random.shuffle(tours)
        for i in range(len(tours)):
            parent, other = tours[i], tours[(i + 1) % len(tours)]
            found = loops(parent, other, random)
            random.shuffle(found)
            born = [edges for loop in found[:children] if (edges := child(d, rows, parent, loop))]
            if born:
                value = lambda edges: (total(d, parent) - total(d, edges)) / max(1e-9, lost_variety(counts, len(tours), parent, edges))
                tours[i] = max(born, key=value)
                counts.subtract(parent - tours[i])
                counts.update(tours[i] - parent)
                changed = True
        yield tours
