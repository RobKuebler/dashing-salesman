"""uv run --no-project --with numpy --with pytest pytest -q test_cores_report.py"""
from cores_report import report


def test_every_way_is_compared_with_pieces_and_one_core_over_all_kinds():
    costs = {"E1": dict(pieces=100, one=200, mix=99), "C1": dict(pieces=100, one=100, mix=103)}
    runs = [dict(variant=v, instance=i, budget=1, seed=1, cost=c, log=[f"n=5 wall=1.0 VmHWM:{2048 * c}kB"])
            for i, ways in costs.items() for v, c in ways.items()]
    # Percent by hand: against pieces -1 and +3, against one -50.5 and +3, so half of 4 and of 53.5 as errors. The largest peak is 2 MB times 103.
    assert "| mix | +1.000 ± 2.000 (1 of 2) | -23.750 ± 26.750 (1 of 2) | +3.000 | -1.000 | 206 |" in report(runs).splitlines()


def test_other_ways_can_be_the_base():
    runs = [dict(variant=v, instance="E1", budget=1, seed=1, cost=c, log=["n=5 VmHWM:2048kB"]) for v, c in dict(solve=100, four=98).items()]
    lines = report(runs, ["solve"]).splitlines()
    assert lines[0] == "| Way | against solve | E against solve | peak MB |"
    assert "| four | -2.000 (1 of 1) | -2.000 | 2 |" in lines


def test_kinds_have_whole_names():
    runs = [dict(variant=v, instance=f"{kind}1000.1", budget=1, seed=1, cost=c, log=["n=5 VmHWM:2048kB"])
            for kind, eax in (("shop", 99), ("stilt", 98)) for v, c in (("base", 100), ("eax", eax))]
    lines = report(runs, ["base"]).splitlines()
    assert lines[0] == "| Way | against base | shop against base | stilt against base | peak MB |"
    assert "| eax | -1.500 ± 0.500 (2 of 2) | -1.000 | -2.000 | 2 |" in lines
