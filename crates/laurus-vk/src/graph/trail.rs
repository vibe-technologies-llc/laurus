use super::{
    placing::Lying,
    state::{Done, UNDONE},
};

#[derive(Clone, Copy, Debug)]
struct Trace {
    from: u64,
    to: u64,
    done: Done,
}

#[derive(Clone, Debug, Default)]
pub struct Trail {
    traces: Vec<Trace>,
}

impl Trail {
    pub fn over(&self, lying: Lying) -> Done {
        self.traces
            .iter()
            .filter(|trace| trace.from < lying.end() && lying.offset < trace.to)
            .fold(UNDONE, |(stages, writes), trace| {
                (stages | trace.done.0, writes | trace.done.1)
            })
    }

    pub fn marks(&mut self, lying: Lying, done: Done) {
        let (from, to) = (lying.offset, lying.end());

        self.traces = self
            .traces
            .iter()
            .flat_map(|trace| {
                [
                    Trace {
                        to: trace.to.min(from),
                        ..*trace
                    },
                    Trace {
                        from: trace.from.max(to),
                        ..*trace
                    },
                ]
            })
            .filter(|trace| trace.from < trace.to)
            .chain([Trace { from, to, done }])
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use ash::vk;

    use super::{Lying, Trail};
    use crate::graph::state::{Done, UNDONE};

    const BYTES: u64 = 64;
    const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
    const INCREMENT: u64 = 1_442_695_040_888_963_407;

    const fn lying(offset: u64, bytes: u64) -> Lying {
        Lying {
            stretch: 0,
            offset,
            bytes,
        }
    }

    const fn done(bits: u64) -> Done {
        (
            vk::PipelineStageFlags2::from_raw(bits),
            vk::AccessFlags2::from_raw(bits),
        )
    }

    #[test]
    fn who_takes_bytes_over_hears_of_everyone_who_used_any_of_them_and_of_no_one_else() {
        let mut trail = Trail::default();

        trail.marks(lying(0, 16), done(1));
        trail.marks(lying(16, 16), done(2));
        trail.marks(lying(40, 8), done(4));

        assert_eq!(trail.over(lying(8, 16)), done(1 | 2));
        assert_eq!(trail.over(lying(32, 8)), UNDONE);

        trail.marks(lying(8, 16), done(8));

        assert_eq!(trail.over(lying(0, 8)), done(1));
        assert_eq!(trail.over(lying(8, 16)), done(8));
        assert_eq!(trail.over(lying(24, 8)), done(2));
        assert_eq!(trail.over(lying(0, BYTES)), done(1 | 2 | 4 | 8));
    }

    #[test]
    fn marks_left_at_random_are_what_a_mark_on_each_byte_would_be() {
        let mut trail = Trail::default();
        let mut bytes = [0; BYTES as usize];
        let mut state = 0x1234_5678_9abc_def0_u64;

        let mut next = move || {
            state = state.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
            state >> 33
        };

        for _ in 0..4000 {
            let offset = next() % BYTES;
            let lying = lying(offset, 1 + next() % (BYTES - offset));
            let mark = 1 << (next() % 40);

            let covered = offset as usize..lying.end() as usize;
            let left = bytes[covered.clone()].iter().fold(0, |all, one| all | one);

            assert_eq!(trail.over(lying), done(left));

            trail.marks(lying, done(mark));
            bytes[covered].fill(mark);

            assert!(trail.traces.len() <= BYTES as usize);
        }
    }
}
