/// The cities in the order in which a Hilbert curve through the plane passes them. Cities with
/// close places in it lie close together, so numbering them this way keeps what the search needs
/// next in the processor's cache.
pub(crate) fn along_hilbert_curve(xy: &[[f64; 2]]) -> Vec<usize> {
    let mut lowest = [f64::INFINITY; 2];
    let mut highest = [f64::NEG_INFINITY; 2];
    for position in xy {
        for axis in 0..2 {
            lowest[axis] = lowest[axis].min(position[axis]);
            highest[axis] = highest[axis].max(position[axis]);
        }
    }
    let size = (highest[0] - lowest[0]).max(highest[1] - lowest[1]);
    // If all cities are in one place, this is 0 / 0, and the conversion turns NaN into 0.
    let cell = |position: &[f64; 2]| {
        [0, 1].map(|axis| ((position[axis] - lowest[axis]) / size * f64::from(u16::MAX)) as u16)
    };
    let mut order: Vec<_> = xy
        .iter()
        .enumerate()
        .map(|(city, position)| (place_on_curve(cell(position)), city))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, city)| city).collect()
}

/// Where the curve passes a cell of a grid with 2^16 rows and columns.
///
/// It goes through the four quarters of the grid one after the other, and through the quarters of
/// each quarter in the same way, down to single cells. For the first and the last quarter the
/// pattern is mirrored along a diagonal, so that the pieces connect.
fn place_on_curve([mut x, mut y]: [u16; 2]) -> u32 {
    let mut place = 0;
    for bit in (0..u16::BITS).rev() {
        let right = (x >> bit) & 1;
        let up = (y >> bit) & 1;
        let quarter = match (right, up) {
            (0, 0) => 0,
            (0, _) => 1,
            (_, 1) => 2,
            _ => 3,
        };
        place = (place << 2) | quarter;
        match quarter {
            0 => (x, y) = (y, x),
            3 => (x, y) = (!y, !x),
            _ => {}
        }
    }
    place
}
