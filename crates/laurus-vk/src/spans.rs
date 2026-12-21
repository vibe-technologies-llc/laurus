const MOSTLY_EMPTY_UNDER_ONE_IN: u64 = 4;

#[derive(Debug, PartialEq, Eq)]
pub struct Span {
    offset: u64,
    bytes: u64,
}

impl Span {
    pub const NOWHERE: Self = Self {
        offset: 0,
        bytes: 0,
    };

    pub const fn offset(&self) -> u64 {
        self.offset
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    const fn end(&self) -> u64 {
        self.offset + self.bytes
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Spans {
    bytes: u64,
    free: Vec<Span>,
}

impl Spans {
    pub fn of(bytes: u64) -> Self {
        Self {
            bytes,
            free: vec![Span { offset: 0, bytes }],
        }
    }

    pub fn holding_first(bytes: u64, first: u64) -> (Self, Span) {
        let mut spans = Self::of(bytes);
        let first = first.min(bytes);

        spans.free.retain(|free| free.bytes > first);

        if let Some(rest) = spans.free.first_mut() {
            rest.offset = first;
            rest.bytes -= first;
        }

        (
            spans,
            Span {
                offset: 0,
                bytes: first,
            },
        )
    }

    pub fn free_bytes(&self) -> u64 {
        self.free.iter().map(Span::bytes).sum()
    }

    pub fn used_bytes(&self) -> u64 {
        self.bytes - self.free_bytes()
    }

    pub fn is_mostly_empty(&self) -> bool {
        let used = self.used_bytes();

        used > 0 && used < self.bytes / MOSTLY_EMPTY_UNDER_ONE_IN
    }

    pub fn trial(&self) -> Self {
        Self {
            bytes: self.bytes,
            free: self
                .free
                .iter()
                .map(|free| Span {
                    offset: free.offset,
                    bytes: free.bytes,
                })
                .collect(),
        }
    }

    pub fn is_whole(&self) -> bool {
        self.free_bytes() == self.bytes
    }

    pub fn take(&mut self, bytes: u64, alignment: u64) -> Option<Span> {
        if bytes == 0 || alignment == 0 {
            return None;
        }

        let (index, offset) = self.free.iter().enumerate().find_map(|(index, free)| {
            let offset = free.offset.checked_next_multiple_of(alignment)?;
            let end = offset.checked_add(bytes)?;

            (end <= free.end()).then_some((index, offset))
        })?;
        let whole = self.free.remove(index);

        let before = Span {
            offset: whole.offset,
            bytes: offset - whole.offset,
        };
        let after = Span {
            offset: offset + bytes,
            bytes: whole.end() - (offset + bytes),
        };

        self.free.splice(
            index..index,
            [before, after].into_iter().filter(|left| left.bytes > 0),
        );

        Some(Span { offset, bytes })
    }

    pub fn give_back(&mut self, span: Span) {
        if span.bytes == 0 {
            return;
        }

        let index = self.free.partition_point(|free| free.offset < span.offset);

        self.free.insert(index, span);

        if index + 1 < self.free.len() && self.free[index].end() == self.free[index + 1].offset {
            let after = self.free.remove(index + 1);

            self.free[index].bytes += after.bytes;
        }

        if index > 0 && self.free[index - 1].end() == self.free[index].offset {
            let joined = self.free.remove(index);

            self.free[index - 1].bytes += joined.bytes;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Span, Spans};

    const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
    const INCREMENT: u64 = 1_442_695_040_888_963_407;

    fn overlap(left: &Span, right: &Span) -> bool {
        left.offset() < right.offset() + right.bytes()
            && right.offset() < left.offset() + left.bytes()
    }

    #[test]
    fn a_fresh_block_is_whole_and_gives_its_first_bytes_first() {
        let mut spans = Spans::of(1024);

        let first = spans.take(100, 1).expect("room");
        let second = spans.take(100, 1).expect("room");

        assert_eq!((first.offset(), first.bytes()), (0, 100));
        assert_eq!(second.offset(), 100);
        assert_eq!(spans.free_bytes(), 824);
        assert!(!spans.is_whole());
    }

    #[test]
    fn a_block_made_holding_its_first_span_is_as_if_that_span_were_taken() {
        let (made, first) = Spans::holding_first(1024, 100);
        let mut taken_from = Spans::of(1024);

        assert_eq!(taken_from.take(100, 1), Some(first));
        assert_eq!(made, taken_from);

        let (full, all) = Spans::holding_first(64, 64);
        let (clamped, most) = Spans::holding_first(64, 100);
        let (untouched, nothing) = Spans::holding_first(64, 0);

        assert_eq!((full.free_bytes(), all.bytes()), (0, 64));
        assert_eq!((clamped.free_bytes(), most.bytes()), (0, 64));
        assert!(untouched.is_whole());

        let mut returned = full;

        returned.give_back(all);
        returned.give_back(nothing);

        assert_eq!(returned, Spans::of(64));
    }

    #[test]
    fn a_block_is_mostly_empty_while_something_and_less_than_a_quarter_of_it_is_used() {
        let mut spans = Spans::of(400);

        let empty = spans.is_mostly_empty();
        let small = spans.take(99, 1).expect("room");
        let with_a_little = spans.is_mostly_empty();
        let more = spans.take(1, 1).expect("room");

        assert!(!empty);
        assert!(with_a_little);
        assert!(!spans.is_mostly_empty());
        assert_eq!(spans.used_bytes(), 100);

        spans.give_back(small);
        spans.give_back(more);

        assert_eq!(spans.used_bytes(), 0);
    }

    #[test]
    fn a_trial_is_divided_as_its_block_and_what_is_taken_from_it_leaves_the_block_alone() {
        let mut spans = Spans::of(400);

        let held = spans.take(100, 1).expect("room");
        let mut trial = spans.trial();

        assert_eq!(trial, spans);
        assert!(trial.take(300, 1).is_some());
        assert_eq!(spans.free_bytes(), 300);
        assert_eq!(trial.free_bytes(), 0);

        spans.give_back(held);

        assert!(spans.is_whole());
    }

    #[test]
    fn a_span_starts_on_the_alignment_asked_for_and_wastes_nothing_before_it() {
        let mut spans = Spans::of(1024);

        let odd = spans.take(3, 1).expect("room");
        let aligned = spans.take(64, 256).expect("room");
        let between = spans.take(200, 1).expect("room");

        assert_eq!(odd.offset(), 0);
        assert_eq!(aligned.offset(), 256);
        assert_eq!(between.offset(), 3);
        assert_eq!(spans.free_bytes(), 1024 - 3 - 64 - 200);
    }

    #[test]
    fn what_does_not_fit_is_not_given_and_nothing_is_lost_by_asking() {
        let mut spans = Spans::of(256);

        let most = spans.take(200, 1).expect("room");

        assert_eq!(spans.take(57, 1), None);
        assert_eq!(spans.take(8, 128), None);
        assert_eq!(spans.take(0, 1), None);
        assert_eq!(spans.take(8, 0), None);
        assert_eq!(spans.take(u64::MAX, 1), None);
        assert_eq!(spans.free_bytes(), 56);

        spans.give_back(most);

        assert!(spans.is_whole());
    }

    #[test]
    fn spans_given_back_in_any_order_join_into_one() {
        for order in [
            [0, 1, 2],
            [2, 1, 0],
            [1, 0, 2],
            [0, 2, 1],
            [1, 2, 0],
            [2, 0, 1],
        ] {
            let mut spans = Spans::of(300);

            let mut taken: Vec<Option<Span>> = (0..3).map(|_| spans.take(100, 1)).collect();

            for index in order {
                spans.give_back(taken[index].take().expect("a span taken once"));
            }

            assert_eq!(spans, Spans::of(300), "{order:?}");
        }
    }

    #[test]
    fn a_hole_left_in_the_middle_is_filled_before_the_end() {
        let mut spans = Spans::of(400);

        let first = spans.take(100, 1).expect("room");
        let second = spans.take(100, 1).expect("room");
        let third = spans.take(100, 1).expect("room");

        spans.give_back(second);

        let refilled = spans.take(60, 1).expect("room");

        assert_eq!(refilled.offset(), 100);
        assert!(!overlap(&refilled, &first) && !overlap(&refilled, &third));
    }

    #[test]
    fn spans_taken_and_given_back_at_random_never_overlap_and_all_come_back() {
        let mut spans = Spans::of(1 << 20);
        let mut held: Vec<Span> = Vec::new();
        let mut state = 0x1234_5678_9abc_def0_u64;

        let mut next = move || {
            state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
            state >> 33
        };

        for _ in 0..4000 {
            if next() % 3 != 0 || held.is_empty() {
                let alignment = 1 << (next() % 9);

                if let Some(span) = spans.take(1 + next() % 5000, alignment) {
                    assert_eq!(span.offset() % alignment, 0);
                    assert!(held.iter().all(|other| !overlap(other, &span)));

                    held.push(span);
                }
            } else {
                let index = (next() as usize) % held.len();

                spans.give_back(held.swap_remove(index));
            }

            let in_use: u64 = held.iter().map(Span::bytes).sum();

            assert_eq!(spans.free_bytes() + in_use, 1 << 20);
        }

        for span in held {
            spans.give_back(span);
        }

        assert_eq!(spans, Spans::of(1 << 20));
    }
}
