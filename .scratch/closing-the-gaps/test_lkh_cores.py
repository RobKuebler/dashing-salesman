"""uv run --no-project --with numpy --with pytest pytest -q test_lkh_cores.py   (needs the LKH builds in work/)"""
import pytest

from lkh_cores import SETUPS, cost_of, measure, strongest


@pytest.mark.parametrize("setup", SETUPS)
def test_every_setup_finds_the_optimum_of_berlin52(setup):
    found = measure(setup, "berlin52", 1, 1)
    assert found["cost"] == 7542 and not found["failed"]  # the known optimum


def test_fewer_runs_without_a_tour_beat_shorter_tours_and_then_the_shortest_mean_wins():
    cost = {  # (setup, instance, seconds, seed): cost; pcb3038's best known tour is 137694
        ("short", "pcb3038", 1, 1): 137694, ("short", "pcb3038", 10, 1): None,
        ("long", "pcb3038", 1, 1): 139071, ("long", "pcb3038", 10, 1): 139071,
        ("longer", "pcb3038", 1, 1): 140448, ("longer", "pcb3038", 10, 1): 140448,
    }
    assert strongest(cost) == ["long", "longer", "short"]


def test_a_tour_that_a_kill_cut_off_is_no_tour(tmp_path):
    (tmp_path / "cut").write_text("TYPE : TOUR\nTOUR_SECTION\n1\n2\n")
    assert cost_of(None, "lkh", tmp_path / "cut") is None
    assert cost_of(None, "lkh", tmp_path / "never written") is None
