/// How many sums share one shift.
const BLOCK: usize = 128;

/// The sums of the first 0, 1, 2, ... values of a list whose values change all the time.
///
/// If a value changes, all later sums do too. So the sums stand in blocks, and what changes for a
/// whole block is only written down once.
#[derive(Default)]
pub(crate) struct RunningSums {
    /// Each sum without the shift of its block.
    sums: Vec<f64>,
    shifts: Vec<f64>,
    /// How many updates there were since everything was last added up from the beginning.
    updates: usize,
}

impl RunningSums {
    /// For `count` values that are `value(0)`, `value(1)` and so on.
    pub(crate) fn new(count: usize, value: impl Fn(usize) -> f64) -> Self {
        let mut sums = Self {
            sums: vec![0.0; count + 1],
            shifts: vec![0.0; count / BLOCK + 1],
            updates: 0,
        };
        sums.add_up(0, count, value);
        sums
    }

    /// The sum of the first `count` values.
    #[inline]
    pub(crate) fn first(&self, count: usize) -> f64 {
        self.sums[count] + self.shifts[count / BLOCK]
    }

    pub(crate) fn total(&self) -> f64 {
        self.first(self.sums.len() - 1)
    }

    /// Has to be called after `count` values from number `first` on have changed, where value 0 comes
    /// after the last one.
    pub(crate) fn update(&mut self, first: usize, count: usize, value: impl Fn(usize) -> f64) {
        let values = self.sums.len() - 1;
        self.updates += 1;
        // Every update leaves rounding errors behind. Once in a while, starting over costs next to
        // nothing.
        if self.updates > values {
            self.updates = 0;
            self.shifts.fill(0.0);
            self.add_up(0, values, value);
            return;
        }
        let end = first + count;
        if end > values {
            self.add_up(0, end - values, &value);
        }
        self.add_up(first, end.min(values), value);
    }

    /// Adds up the values from `begin` to before `end` again, and shifts all later sums.
    fn add_up(&mut self, begin: usize, end: usize, value: impl Fn(usize) -> f64) {
        let before = self.first(end);
        let mut sum = self.first(begin);
        for i in begin..end {
            sum += value(i);
            self.sums[i + 1] = sum - self.shifts[(i + 1) / BLOCK];
        }
        let change = sum - before;
        let rest = end + 1..self.sums.len();
        let next_block = rest.start.next_multiple_of(BLOCK).min(rest.end);
        for sum in &mut self.sums[rest.start..next_block] {
            *sum += change;
        }
        for shift in &mut self.shifts[next_block.div_ceil(BLOCK)..] {
            *shift += change;
        }
    }
}
