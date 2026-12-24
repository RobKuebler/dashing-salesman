use super::cases::Random;
use crate::running_sums::RunningSums;

/// Whole numbers add up without rounding, so every sum has to be exactly right.
#[test]
fn match_a_full_recalculation_after_every_update() {
    // Around the block size of 128, and several blocks.
    for count in [1, 3, 127, 128, 129, 1_000] {
        let mut random = Random(count as u64);
        let mut new = || random.whole(2_001) - 1_000.0;
        let mut values: Vec<_> = (0..count).map(|_| new()).collect();
        let mut random = Random(1);
        let mut sums = RunningSums::new(count, |i| values[i]);
        for update in 0..300 {
            let mut expected = 0.0;
            for (i, value) in values.iter().enumerate() {
                assert_eq!(sums.first(i), expected, "{count} values, update {update}");
                expected += value;
            }
            assert_eq!(sums.first(count), expected);
            assert_eq!(sums.total(), expected);

            // Also none, all, and beyond the end.
            let (first, changed) = (random.whole(count), random.whole(count + 1));
            let (first, changed) = (first as usize, changed as usize);
            for i in first..first + changed {
                values[i % count] = random.whole(2_001) - 1_000.0;
            }
            sums.update(first, changed, |i| values[i]);
        }
    }
}

/// A value of 1e9 leaves an error of up to 1e-7 in every sum after it. It must not stay for ever.
#[test]
fn rounding_errors_do_not_pile_up() {
    let mut random = Random(1);
    let mut values: Vec<_> = (0..300).map(|_| random.up_to(1.0)).collect();
    let mut sums = RunningSums::new(300, |i| values[i]);
    for update in 0..100_000 {
        let i = update % 300;
        // In the end, all values are small again.
        let large = update % 7 == 0 && update < 99_000;
        values[i] = random.up_to(if large { 1e9 } else { 1.0 });
        sums.update(i, 1, |i| values[i]);
    }
    let expected: f64 = values.iter().sum();
    assert!((sums.total() - expected).abs() < 1e-11 * expected);
}
