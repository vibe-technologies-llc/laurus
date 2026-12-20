use laurus_platform::Size;
use laurus_vk::{Account, Canvas, Compute, Format, Graph, Picture, Pipeline, Reading, Recorder};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{self, Adding, Step, flat, follow, summed},
};

const FRAMES: u8 = 8;
const WIDE: Size = Size {
    width: 300,
    height: 60,
};
const TALL: Size = Size {
    width: 70,
    height: 210,
};
const SMALL: Size = Size {
    width: 33,
    height: 17,
};
const COUNT: u32 = 5000;
const BYTES_OF_SUMS: u64 = 4 * COUNT as u64;
const COUNTED: Size = Size {
    width: COUNT,
    height: 1,
};
const SPOILT: u32 = 0x4141_4141;

struct Tools {
    halves: Pipeline,
    floats: Pipeline,
    one: Pipeline,
    follow: Compute,
    add: Compute,
    start: Compute,
}

impl Tools {
    fn of(bench: &Bench) -> Self {
        let filling = |format| {
            Pipeline::filling(
                &Canvas::of_pictures(&bench.device, format),
                &flat::PROGRAM,
                &flat::VERTEX_MAIN,
                &flat::FRAGMENT_MAIN,
            )
            .expect("a pipeline")
        };
        let computing = |program, entry| Compute::new(&bench.device, program, entry);

        Self {
            halves: filling(Format::FourHalves),
            floats: filling(Format::FourFloats),
            one: filling(Format::OneFloat),
            follow: computing(&follow::PROGRAM, &follow::COMPUTE_MAIN).expect("a pipeline"),
            add: computing(&summed::PROGRAM, &summed::ADD_MAIN).expect("a pipeline"),
            start: computing(&summed::PROGRAM, &summed::START_MAIN).expect("a pipeline"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Read {
    AsItIsMade,
    OnceAllAreMade,
}

struct Made<'a> {
    graph: Graph<'a>,
    read: Read,
    to_be_read: Vec<(usize, Picture)>,
    readings: Vec<Option<Reading>>,
}

impl<'a> Made<'a> {
    fn new(read: Read) -> Self {
        Self {
            graph: Graph::new(),
            read,
            to_be_read: Vec::new(),
            readings: Vec::new(),
        }
    }

    fn take(&mut self, picture: Picture) -> Picture {
        let reading = match self.read {
            Read::AsItIsMade => Some(self.graph.read(picture)),

            Read::OnceAllAreMade => {
                self.to_be_read.push((self.readings.len(), picture));

                None
            }
        };

        self.readings.push(reading);

        picture
    }

    fn fill(&mut self, with: &'a Pipeline, format: Format, size: Size, colour: f32) -> Picture {
        let blank = self.graph.picture(size, format);
        let colour = shaders::Flat {
            colour: [colour; 4],
        };

        let filled = self.graph.fill(blank, with, &colour.bytes()).picture();

        self.take(filled)
    }

    fn follow(&mut self, with: &'a Compute, format: Format, size: Size, from: Picture) -> Picture {
        let blank = self.graph.picture(size, format);
        let mut pass = self
            .graph
            .compute(with, size, &Step { by: [1.0; 4] }.bytes());

        pass.reads(follow::bound::BEFORE, from);

        let followed = pass.writes(follow::bound::AFTER, blank);

        self.take(followed)
    }

    fn sum(&mut self, tools: &'a Tools, by: u32) {
        let adding = Adding { count: COUNT, by }.bytes();
        let blank = self.graph.records(BYTES_OF_SUMS);

        let started = self
            .graph
            .compute(&tools.start, COUNTED, &adding)
            .writes_records(summed::bound::SUMS, blank);
        let added = self
            .graph
            .compute(&tools.add, COUNTED, &adding)
            .writes_upon_records(summed::bound::SUMS, started);

        self.readings.push(Some(self.graph.read_records(added)));
    }

    fn run(mut self, recorder: &mut Recorder) -> (Vec<Vec<u8>>, usize) {
        for (at, picture) in self.to_be_read {
            self.readings[at] = Some(self.graph.read(picture));
        }

        self.graph.is_accounted_for();

        let ran = recorder.run(self.graph).expect("a graph that ran");
        let read = self
            .readings
            .iter()
            .flatten()
            .map(|reading| ran.bytes(*reading).to_vec())
            .collect();

        (read, ran.made_anew())
    }
}

fn frame_of(tools: &Tools, read: Read, number: u8) -> Made<'_> {
    let mut made = Made::new(read);
    let colour = f32::from(number);

    let wide = made.fill(&tools.floats, Format::FourFloats, WIDE, colour);
    let wide = made.follow(&tools.follow, Format::FourHalves, WIDE, wide);

    made.follow(&tools.follow, Format::OneFloat, WIDE, wide);
    made.sum(tools, u32::from(number) + 3);

    let tall = made.fill(&tools.halves, Format::FourHalves, TALL, colour + 20.0);
    let tall = made.follow(&tools.follow, Format::FourFloats, TALL, tall);

    made.follow(&tools.follow, Format::FourHalves, TALL, tall);
    made.sum(tools, u32::from(number) + 5);

    let small = made.fill(&tools.one, Format::OneFloat, SMALL, colour + 40.0);

    made.follow(&tools.follow, Format::TwoHalves, SMALL, small);

    made
}

fn pairs_that_lie_over_one_another(account: &Account) -> usize {
    (0..account.things.len())
        .map(|thing| account.shares_with(thing).count())
        .sum::<usize>()
        / 2
}

#[test]
fn what_lies_over_other_things_is_drawn_as_what_lies_apart_frame_after_frame() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let tools = Tools::of(&bench);
    let [mut sharing, mut apart] =
        [(); 2].map(|()| Recorder::new(&bench.device).expect("a recorder"));

    for number in 1..=FRAMES {
        let (shared, _) = frame_of(&tools, Read::AsItIsMade, number).run(&mut sharing);
        let (alone, _) = frame_of(&tools, Read::OnceAllAreMade, number).run(&mut apart);

        assert_eq!(shared.len(), alone.len());

        for (index, (one, other)) in shared.iter().zip(&alone).enumerate() {
            assert!(one == other, "frame {number}, thing {index}");
            assert!(one.iter().any(|byte| *byte != 0));
        }
    }

    let [sharing, apart] = [&mut sharing, &mut apart].map(|recorder| {
        recorder
            .waits_for_the_account_of_the_last()
            .expect("a clock that is read")
            .expect("an account")
    });
    let is_over_a_picture = sharing
        .things
        .iter()
        .enumerate()
        .filter(|(_, thing)| !thing.what.is_a_picture())
        .all(|(index, _)| {
            sharing
                .shares_with(index)
                .any(|other| sharing.things[other].what.is_a_picture())
        });

    assert!(is_over_a_picture);
    assert!(
        pairs_that_lie_over_one_another(&sharing) > pairs_that_lie_over_one_another(&apart) + 10
    );
    assert!(sharing.bytes() * 2 < apart.bytes());

    drop(tools);
    bench.heard_nothing();
}

#[test]
fn a_steady_frame_makes_nothing_and_a_changed_one_only_what_it_needs() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let tools = Tools::of(&bench);
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");

    let mut run = |read, number| frame_of(&tools, read, number).run(&mut recorder).1;

    assert!(run(Read::AsItIsMade, 0) > 0);
    assert_eq!(
        [1, 2, 3].map(|number| run(Read::AsItIsMade, number)),
        [0; 3]
    );

    let used = bench.device.memory().used;

    assert!(run(Read::OnceAllAreMade, 4) > 0);
    assert_eq!(run(Read::OnceAllAreMade, 5), 0);
    assert!(run(Read::AsItIsMade, 6) > 0);
    assert_eq!(run(Read::AsItIsMade, 7), 0);
    assert_eq!(bench.device.memory().used, used);

    drop(recorder);
    drop(tools);
    bench.heard_nothing();
}

#[test]
fn a_pass_that_comes_and_goes_finds_the_places_of_both_frames_still_there() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let tools = Tools::of(&bench);
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");

    let made: Vec<usize> = (0..FRAMES)
        .map(|number| {
            let mut made = frame_of(&tools, Read::AsItIsMade, number);

            if number % 2 == 1 {
                made.fill(&tools.one, Format::OneFloat, SMALL, 1.0);
            }

            made.run(&mut recorder).1
        })
        .collect();

    assert_eq!(made[2..], [0; FRAMES as usize - 2]);

    drop(recorder);
    drop(tools);
    bench.heard_nothing();
}

#[test]
fn what_is_spoilt_as_it_is_taken_over_shows_where_no_pass_wrote_and_nowhere_else() {
    if gpu_is_skipped() {
        return;
    }

    const WRITTEN: usize = 16 * 100;

    let bench = Bench::set_up();
    let tools = Tools::of(&bench);
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");

    recorder.spoils_what_is_taken_over(Some(SPOILT));

    for number in 0..FRAMES {
        let mut made = frame_of(&tools, Read::AsItIsMade, number);

        let unspoilt = frame_of(&tools, Read::AsItIsMade, number);
        let blank = made.graph.records(BYTES_OF_SUMS);
        let partly = made
            .graph
            .compute(
                &tools.start,
                Size {
                    width: WRITTEN as u32,
                    height: 1,
                },
                &Adding {
                    count: COUNT,
                    by: 7,
                }
                .bytes(),
            )
            .writes_records(summed::bound::SUMS, blank);

        made.readings.push(Some(made.graph.read_records(partly)));

        let (mut read, _) = made.run(&mut recorder);
        let partly = read.pop().expect("what was partly written");

        let (words, _) = partly.as_chunks::<4>();
        let (written, rest) = words.split_at(WRITTEN);

        assert!(written.iter().all(|word| u32::from_ne_bytes(*word) == 7));
        assert!(rest.iter().all(|word| u32::from_ne_bytes(*word) == SPOILT));

        recorder.spoils_what_is_taken_over(None);

        assert!(unspoilt.run(&mut recorder).0 == read, "frame {number}");

        recorder.spoils_what_is_taken_over(Some(SPOILT));
    }

    drop(recorder);
    drop(tools);
    bench.heard_nothing();
}
