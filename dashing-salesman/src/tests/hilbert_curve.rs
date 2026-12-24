use crate::hilbert_curve::along_hilbert_curve;

/// On a full grid, the curve always goes on to a city right beside the last one.
#[test]
fn neighbours_on_the_curve_lie_side_by_side() {
    let xy: Vec<_> = (0..64 * 64)
        .map(|i| [f64::from(i % 64) - 7.0, f64::from(i / 64) + 3.0])
        .collect();
    let order = along_hilbert_curve(&xy);
    let mut cities = order.clone();
    cities.sort_unstable();
    assert!(cities.into_iter().eq(0..64 * 64));
    for pair in order.windows(2) {
        let ([x1, y1], [x2, y2]) = (xy[pair[0]], xy[pair[1]]);
        assert_eq!((x1 - x2).abs() + (y1 - y2).abs(), 1.0);
    }
}

#[test]
fn works_without_any_width_or_height() {
    assert_eq!(along_hilbert_curve(&[[2.0, 5.0]; 3]), [0, 1, 2]);
    let line: Vec<_> = (0..50).map(|i| [f64::from(i), 0.0]).collect();
    assert!(along_hilbert_curve(&line).into_iter().eq(0..50));
}
