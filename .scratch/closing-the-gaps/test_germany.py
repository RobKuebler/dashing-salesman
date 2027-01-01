"""uv run --no-project --with numpy --with pytest pytest -q test_germany.py"""
import zipfile

import numpy as np

import asymmetric
import germany
import germany_compare

NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"


def xlsx(path, rows):
    """A workbook whose second sheet has these rows of {column: text}."""
    shared = [text for row in rows for text in row.values()]
    cells, at = [], iter(range(len(shared)))
    for i, row in enumerate(rows, 1):
        cells.append(f"<row>{''.join(f'<c r=\"{column}{i}\" t=\"s\"><v>{next(at)}</v></c>' for column in row)}</row>")
    with zipfile.ZipFile(path, "w") as file:
        file.writestr("xl/sharedStrings.xml", f'<sst xmlns="{NS}">{"".join(f"<si><t>{t}</t></si>" for t in shared)}</sst>')
        file.writestr("xl/worksheets/sheet2.xml", f'<worksheet xmlns="{NS}"><sheetData>{"".join(cells)}</sheetData></worksheet>')


def test_municipalities_are_the_rows_with_a_town_hall_not_the_unincorporated_areas(tmp_path):
    xlsx(tmp_path / "list.xlsx", [
        {"A": "50", "H": "an association"},
        {"A": "60", "B": "64", "C": "01", "D": "0", "E": "51", "F": "5163", "G": "003", "H": "Averlak", "O": "9,182663", "P": "53,941154"},
        {"A": "60", "B": "66", "C": "01", "D": "0", "E": "51", "F": "9999", "G": "105", "H": "a forest", "O": "9,1", "P": "53,9"},
    ])
    assert germany.municipalities(tmp_path / "list.xlsx") == [("010515163003", "Averlak", 9.182663, 53.941154)]


def test_places_far_from_a_road_or_without_a_way_there_and_back_are_left_out():
    # City 0 is the hub. 1 is fine, 2 is far from any road, 3 has no way back, 4 has no way there.
    snapped = [10, 20, 9000, 30, 40]
    there = [0, 100, 100, 100, None]
    back = [0, 100, 100, None, 100]
    assert germany.left_out(snapped, there, back, far=5000) == {2: "9.0 km from the next road by car", 3: "no way by car", 4: "no way by car"}


def test_the_matrix_is_put_together_from_blocks():
    coordinates = [(i, i) for i in range(5)]
    asked = []

    def get(points, sources):
        asked.append((len(points), sources))
        return [[100 * a[0] + b[0] for b in points[sources:]] for a in points[:sources]]

    matrix = germany.matrix_of(coordinates, get, block=2)
    assert matrix.tolist() == [[100 * a + b if a != b else 0 for b in range(5)] for a in range(5)]
    assert len(asked) == 9


def test_durations_are_whole_seconds_and_a_missing_one_is_an_error():
    assert germany.seconds([[1.4, 1.6]]).tolist() == [[1, 2]]
    import pytest
    with pytest.raises(ValueError):
        germany.seconds([[1.0, None]])


def test_the_matrix_file_is_read_back(tmp_path):
    matrix = np.array([[0, 5, 70000], [6, 0, 8], [9, 10, 0]])
    germany.write_matrix(tmp_path / "x.mat", matrix)
    assert (tmp_path / "x.mat").read_text().startswith("3 A\n0 5 70000\n")
    data, metric = germany.load(tmp_path / "x.mat")
    assert metric == "ATSP" and (data == matrix).all()


def test_the_converted_matrix_made_row_by_row_is_that_of_ticket_23():
    costs = np.random.default_rng(3).integers(1, 90_000, (7, 7))
    np.fill_diagonal(costs, 0)
    for strong in (False, True):
        for largest in (65535, 10**6):
            wanted = asymmetric.convert(costs, largest, strong)
            assert (np.array(list(germany.converted(costs, largest, strong))) == wanted).all()


def test_the_solvers_files_hold_the_matrix_and_its_conversion(tmp_path):
    matrix = np.array([[0, 5, 7], [6, 0, 8], [9, 10, 0]], dtype=np.int32)
    np.save(tmp_path / "x.npy", matrix)
    body = lambda file: [line.split() for line in file.read_text().split("EDGE_WEIGHT_SECTION\n")[1].split("\nEOF")[0].split("\n")]
    assert body(germany_compare.file_of(tmp_path, "x", "lkh")) == [[str(v) for v in row] for row in matrix]
    wanted = asymmetric.convert(matrix.astype(np.int64), (2**31 - 1) // 3)
    assert body(germany_compare.file_of(tmp_path, "x", "linkern")) == [[str(v) for v in row[: i + 1]] for i, row in enumerate(wanted)]


def test_the_cells_around_terminals_cover_each_and_do_not_overlap():
    # Two terminals close together share cells; a far one has its own.
    cells = germany.cells_around([(7.151, 53.701), (7.161, 53.701), (11.201, 54.401)])
    assert cells["type"] == "MultiPolygon"
    boxes = [(ring[0][0], ring[0][1], ring[2][0], ring[2][1]) for (ring,) in cells["coordinates"]]
    for lon, lat in [(7.151, 53.701), (7.161, 53.701), (11.201, 54.401), (7.151 + 0.019, 53.701 - 0.019)]:
        assert sum(a <= lon <= c and b <= lat <= d for a, b, c, d in boxes) == 1
    for i, (a, b, c, d) in enumerate(boxes):
        assert all(c < e or g < a or d < f or h < b for e, f, g, h in boxes[i + 1 :])


def test_what_a_generator_writes_after_the_matrix_is_ignored(tmp_path):
    (tmp_path / "x.mat").write_text("2 A\n0\n5\n6\n0\namatgen 2 1 10\n")
    assert germany.load(tmp_path / "x.mat")[0].tolist() == [[0, 5], [6, 0]]
