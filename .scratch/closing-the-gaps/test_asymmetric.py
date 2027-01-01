"""uv run --no-project --with numpy --with pytest pytest -q test_asymmetric.py"""
from itertools import permutations

import numpy as np
import pytest

import asymmetric


def cost(matrix, tour):
    return sum(int(matrix[a][b]) for a, b in zip(tour, tour[1:] + tour[:1]))


@pytest.mark.parametrize("strong", [False, True])
@pytest.mark.parametrize("seed", range(5))
def test_the_best_symmetric_tour_is_the_best_directed_one(seed, strong):
    costs = np.random.default_rng(seed).integers(1, 1000, (4, 4))
    np.fill_diagonal(costs, 0)
    symmetric = asymmetric.convert(costs, strong=strong)
    assert (symmetric == symmetric.T).all()
    best = min(([0, *rest] for rest in permutations(range(1, 8))), key=lambda t: cost(symmetric, t))
    assert cost(costs, asymmetric.back(best)) == min(cost(costs, [0, *rest]) for rest in permutations(range(1, 4)))


def test_a_symmetric_tour_can_be_read_in_either_direction():
    # City i is i where the tour arrives and i + 3 where it leaves: 0, 3, 1, 4, 2, 5 goes 0 -> 1 -> 2.
    assert asymmetric.back([0, 3, 1, 4, 2, 5]) == [0, 1, 2]
    assert asymmetric.back([5, 2, 4, 1, 3, 0]) == [0, 1, 2]


def test_a_tour_that_parts_a_city_from_itself_is_no_tour():
    with pytest.raises(ValueError):
        asymmetric.back([0, 1, 3, 4, 2, 5])


@pytest.mark.parametrize("largest", [65535, (2**31 - 1) // 1000])
def test_converted_costs_fit_into_the_solvers_numbers(largest):
    costs = np.random.default_rng(1).integers(1, 3_000_000, (1000, 1000))
    symmetric = asymmetric.convert(costs, largest)
    assert symmetric.min() >= 0 and symmetric.max() <= largest


def test_the_table_shows_medians_above_the_best_tour_anyone_found():
    found = {("solve", "a", 1, 1): 101, ("solve", "a", 1, 2): 103, ("solve", "a", 1, 3): 102,
             ("lkh", "a", 1, 1): 100, ("lkh", "a", 1, 2): None, ("lkh", "a", 1, 3): 100,
             ("or-tools", "a", 1, 1): 150}
    assert asymmetric.table(found, ["a"], [1], {"a": 110}) == (
        "| Instance | Best known | Time | solve | lkh | or-tools |\n"
        "|---|---|---|---|---|---|\n"
        "| a | 100 | 1 s | 2.000 | no tour | 50.000 |")


def test_a_program_that_broke_down_is_not_shown_as_too_slow():
    found = {("solve", "a", 1, 1): None, ("lkh", "a", 1, 1): 100}
    assert "| failed | 0.000 |" in asymmetric.table(found, ["a"], [1], {}, [("solve", "a", 1, 1)])


def test_the_strict_conversion_only_fills_runs_without_a_valid_tour():
    cost = {("linkern", "a", 1, 1): None, ("linkern-strong", "a", 1, 1): 120,
            ("linkern", "a", 1, 2): 101, ("linkern-strong", "a", 1, 2): 99}
    assert asymmetric.filled(cost) == ({("linkern", "a", 1, 1): 120, ("linkern", "a", 1, 2): 101}, [("linkern", "a", 1, 1)])
