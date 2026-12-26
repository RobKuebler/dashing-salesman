"""Each separation routine on a hand-made fractional solution. Run: python test_cuts.py"""

from cuts import blossoms, combs, lhs, subtours


def triangles(path):
    """Two triangles with 0.5 on their edges, joined corner to corner by paths of `path` edges with 1."""
    x = {e: 0.5 for e in [(0, 1), (0, 2), (1, 2), (3, 4), (3, 5), (4, 5)]}
    n = 6
    for a in range(3):
        chain = [a, *range(n, n + path - 1), a + 3]
        n += path - 1
        x.update({tuple(sorted(e)): 1.0 for e in zip(chain, chain[1:])})
    return n, x


def violated(cuts, x):
    assert cuts
    for coefficients, rhs in map(lambda c: (c.coefficients, c.rhs), cuts):
        assert lhs(coefficients, x) < rhs - 1e-6


def test_subtours():
    two = {e: 1.0 for e in [(0, 1), (0, 2), (1, 2), (3, 4), (3, 5), (4, 5)]}
    cuts = subtours(6, two)
    violated(cuts, two)
    assert any(c.sets[0] in ({0, 1, 2}, {3, 4, 5}) for c in cuts)
    assert not subtours(*triangles(1))


def test_blossom():
    n, x = triangles(1)
    violated(blossoms(n, x), x)
    tour = {e: 1.0 for e in [(0, 1), (1, 2), (2, 5), (4, 5), (3, 4), (0, 3)]}
    assert not blossoms(n, tour)


def test_comb():
    n, x = triangles(3)
    found = combs(n, x)
    violated(found, x)
    handle, *teeth = found[0].sets
    assert len(teeth) % 2 == 1 and len(teeth) >= 3
    assert all(len(t & handle) == 1 or len(t - handle) == 1 for t in teeth)


if __name__ == "__main__":
    test_subtours(), test_blossom(), test_comb()
    print("ok")
