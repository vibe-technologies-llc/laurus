use laurus_color::Transfer;
use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Picture, Ran, Reading};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    overlay::unsignalled,
    painter::Painted,
    shaders::{Display, Grade, Graining, grained},
    world::World,
};

const PIXELS_ACROSS_A_BLOCK: u32 = 8;
const FRAMES_THAT_COVER_A_PIXEL: u32 = 36;
const SHARE_THAT_IS_HELD_TO_IT: f32 = 0.99;
const LEAST_GROWN_BETWEEN_LOOKS: f32 = 1.25;
const LEAST_GROWN_BEFORE_THE_LAST: f32 = 1.1;
const MOST_GROWN_BETWEEN_LOOKS: f32 = 2.0;
const FURTHER_THAN_IT_NEEDS: f32 = 1.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Until {
    pub frames: u32,
    pub grain: Option<f32>,
}

pub(crate) struct Grained {
    blocks: Compute,
}

pub(crate) struct Looks {
    until: Until,
    had: Kept,
    after: u32,
    left: Option<f32>,
}

pub(crate) struct Looked {
    settled: u32,
    blocks: Option<Reading>,
}

const fn in_blocks(size: Size) -> Size {
    Size {
        width: size.width.div_ceil(PIXELS_ACROSS_A_BLOCK),
        height: size.height.div_ceil(PIXELS_ACROSS_A_BLOCK),
    }
}

fn as_steps_are_counted(display: &Display) -> Display {
    Display {
        transfer: Transfer::Srgb.in_a_shader(),
        ..unsignalled(display)
    }
}

fn grown_to_the_whole(before: u32, now: u32) -> f32 {
    (before as f32 / now.saturating_sub(before).max(1) as f32).sqrt()
}

fn held_by_nearly_all(mut blocks: Vec<f32>) -> Option<f32> {
    let last = blocks.len().checked_sub(1)?;
    let at = (blocks.len() as f32 * SHARE_THAT_IS_HELD_TO_IT) as usize;

    let (_, held, _) = blocks.select_nth_unstable_by(at.min(last), f32::total_cmp);

    Some(*held)
}

impl Until {
    pub const fn after(frames: u32) -> Self {
        Self {
            frames,
            grain: None,
        }
    }
}

impl Looks {
    pub fn new(until: Until) -> Self {
        Self {
            until,
            had: Kept::new(),
            after: 0,
            left: None,
        }
    }

    pub const fn left(&self) -> Option<f32> {
        self.left
    }

    pub fn is_clean(&self) -> bool {
        self.left
            .zip(self.until.grain)
            .is_some_and(|(left, wanted)| left <= wanted)
    }

    fn next(&self, last: u32) -> u32 {
        if self.after == 0 {
            return FRAMES_THAT_COVER_A_PIXEL.min(last / 2);
        }

        let grows =
            self.left
                .zip(self.until.grain)
                .map_or(MOST_GROWN_BETWEEN_LOOKS, |(left, wanted)| {
                    ((left / wanted).powi(2) * FURTHER_THAN_IT_NEEDS)
                        .clamp(LEAST_GROWN_BETWEEN_LOOKS, MOST_GROWN_BETWEEN_LOOKS)
                });
        let next = ((self.after as f32 * grows) as u32).next_multiple_of(FRAMES_THAT_COVER_A_PIXEL);
        let leaves_too_few = next as f32 * LEAST_GROWN_BEFORE_THE_LAST > last as f32;

        if leaves_too_few { last } else { next }
    }

    pub fn is_due(&mut self, settled: u32, still_to_come: u32) -> bool {
        if settled <= self.after {
            self.after = 0;
            self.left = None;
        }

        let last = settled + still_to_come;

        last > 1 && settled == self.next(last)
    }

    pub fn compares<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        by: &'a Grained,
        painted: &Painted,
        (world, readied): (&'a World, &Readied),
        display: &Display,
        settled: u32,
    ) -> Looked {
        let size = readied.shown;
        let before = Some(self.after)
            .filter(|after| *after > 0)
            .and_then(|after| {
                let had = graph.picture_left_in(&self.had, size, Format::FourFloats)?;

                Some((had, after))
            });

        let graining = Graining {
            display: as_steps_are_counted(display),
            size: [size.width, size.height],
            grown: before.map_or(0.0, |(_, after)| grown_to_the_whole(after, settled)),
        };
        let blank: [Picture; 2] = [
            graph.picture(size, Format::FourFloats),
            graph.picture(in_blocks(size), Format::OneFloat),
        ];
        let mut pass = graph.compute(&by.blocks, size, &graining.bytes());

        pass.reads(grained::bound::MEAN, painted.light)
            .reads(
                grained::bound::MEAN_BEFORE,
                before.map_or(painted.light, |(had, _)| had),
            )
            .reads(grained::bound::METERED, painted.metered)
            .is_given(
                grained::bound::GRADE,
                &readied.grade().unwrap_or(&Grade::ZEROED).bytes(),
            )
            .reads_heap(grained::bound::HEAP, &world.heap);

        let kept = pass.writes(grained::bound::KEPT, blank[0]);
        let blocks = pass.writes(grained::bound::GRAIN, blank[1]);

        graph.keep_picture(kept, &self.had);

        Looked {
            settled,
            blocks: before.map(|_| graph.read(blocks)),
        }
    }

    pub fn saw(&mut self, looked: &Looked, ran: &Ran) {
        self.after = looked.settled;
        self.left = looked.blocks.and_then(|blocks| {
            let (blocks, _) = ran.bytes(blocks).as_chunks::<4>();

            held_by_nearly_all(blocks.iter().copied().map(f32::from_ne_bytes).collect())
        });
    }
}

impl Grained {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device().compiling_once_used();

        Ok(Self {
            blocks: Compute::new(&device, &grained::PROGRAM, &grained::COMPUTE_MAIN)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Looks, Until, grown_to_the_whole, held_by_nearly_all};

    fn looked_at(until: Until, left_after: impl Fn(u32) -> f32) -> (Vec<u32>, u32) {
        let mut looks = Looks::new(until);
        let mut seen = Vec::new();

        for filmed in 1..until.frames {
            if looks.is_due(filmed, until.frames - 1 - filmed) {
                looks.left = (looks.after > 0).then(|| left_after(filmed));
                looks.after = filmed;
                seen.push(filmed);
            }

            if looks.is_clean() {
                return (seen, filmed + 1);
            }
        }

        (seen, until.frames)
    }

    fn until_clean(frames: u32) -> Until {
        Until {
            frames,
            grain: Some(1.0),
        }
    }

    #[test]
    fn what_a_few_blocks_have_is_not_heeded_and_what_a_corner_has_is() {
        let with = |noisy: usize| {
            let mut blocks = vec![0.5; 10_000];

            blocks[..noisy].fill(20.0);

            held_by_nearly_all(blocks).expect("some blocks")
        };

        assert_eq!(with(20), 0.5);
        assert_eq!(with(400), 20.0);
        assert_eq!(held_by_nearly_all(vec![3.0]), Some(3.0));
        assert_eq!(held_by_nearly_all(Vec::new()), None);
    }

    #[test]
    fn a_mean_that_took_in_as_many_again_moved_by_as_much_as_it_is_still_off() {
        assert_eq!(grown_to_the_whole(72, 144), 1.0);
        assert_eq!(grown_to_the_whole(144, 180), 2.0);
    }

    #[test]
    fn grain_is_looked_for_ever_more_seldom_and_no_later_than_it_needs() {
        let falls_from = |first: f32| move |settled: u32| first / (settled as f32).sqrt();

        let (clean, clean_after) = looked_at(until_clean(2048), falls_from(5.0));
        let (noisy, noisy_after) = looked_at(until_clean(2048), falls_from(30.0));

        assert_eq!((clean.as_slice(), clean_after), (&[36, 72][..], 73));
        assert_eq!(noisy, [36, 72, 144, 288, 576, 972]);
        assert_eq!(noisy_after, 973);
    }

    #[test]
    fn what_never_comes_clean_is_looked_at_once_more_before_the_last_frame_of_the_most() {
        let (seen, after) = looked_at(until_clean(2048), |_| 9.0);

        assert_eq!(seen, [36, 72, 144, 288, 576, 1152, 2047]);
        assert_eq!(after, 2048);
    }

    #[test]
    fn a_count_asked_for_is_taken_to_the_letter_however_clean_it_is() {
        for frames in [1, 2, 3, 4, 8, 64, 100, 256] {
            let (seen, after) = looked_at(Until::after(frames), |_| 0.0);

            assert_eq!(after, frames);
            assert_eq!(
                seen.last().copied(),
                (frames > 2).then_some(frames - 1),
                "{frames}"
            );
        }
    }

    #[test]
    fn a_view_that_starts_over_is_looked_at_anew() {
        let mut looks = Looks::new(until_clean(2048));

        looks.after = 144;
        looks.left = Some(3.0);

        assert!(!looks.is_due(1, 1000));
        assert_eq!((looks.after, looks.left()), (0, None));
        assert!(looks.is_due(36, 1000));
    }
}
