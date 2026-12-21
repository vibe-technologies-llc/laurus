use laurus_platform::Size;
use laurus_vk::{
    BYTES_OF_A_WRITTEN_DRAW, Clip, Compute, Counted, Format, Graph, Kept, Landed, Over, Picture,
    Raster, Records, Shared,
};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    painter::shows_the_world_from,
    shaders::{
        self, Blanking, Drawing, Looking, Tallying, cast, compacted, cut, early, farther, farthest,
        holed, late, pierced, thrown, undrawn, visible,
    },
    world::World,
};

pub(crate) const SLOTS_OF_A_GROUP: u32 = 64;
const GROUPS_OF_A_BLOCK: u32 = 64;
const GROUPS_ACROSS: u32 = 1024;
const BYTES_OF_A_WORD: u64 = 4;
const WORDS_OF_A_GROUP_SEEN: u32 = 2;
const COUNTS: u32 = 8;
const COUNTS_OF_A_PASS: u32 = 2;
const PASSES: u32 = 2;
const COUNTED_DRAWN: usize = 4;
const LEVELS_OF_THE_FARTHEST: u32 = 9;
const PIXELS_OF_A_TILE: u32 = 4;
const PIXELS_OF_THE_TILES_HALVED_AGAIN: u32 = 64;
const FOR_NOTHING: u32 = 0;
const FOR_WHAT_WAS_SEEN: u32 = 1;
const FOR_WHAT_IS_IN_VIEW: u32 = 2;
const FOR_EVERYTHING: u32 = 3;
const FOR_WHAT_LAMPS_LOOK_AT: u32 = 4;
const MOST_LOOKS_AT_ONCE: u32 = 64;
const MOST_DRAWS_LISTED_AT_ONCE: u32 = 1 << 18;
const MOST_SPRIGS_LISTED_AT_ONCE: u32 = 1 << 22;
const LEAST_WORTH_HIDING: u64 = 100_000;
pub(crate) const THE_TALLY: u64 = 0;
const NOTHING_SEEN: [u8; 4] = [0; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Culls {
    Nothing,
    Outside,
    OutsideAndHidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Culled {
    pub drawn: u32,
    pub outside: u32,
    pub hidden: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sorted {
    pub solid: u32,
    pub cut: u32,
    pub triangles: u64,
}

pub(crate) struct Judging {
    pub culls: Option<Culls>,
    pub slots: u32,
    pub slots_of_the_placings: u32,
    pub most: Sorted,
    pub details: Vec<u8>,
    pub listed: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Seen {
    pub seen: Picture,
    pub depth: Picture,
    pub tally: Records,
}

#[derive(Clone, Copy)]
enum When {
    Early,
    Late,
}

#[derive(Clone, Copy)]
struct Judged {
    tally: Records,
    listed: Records,
    verdicts: Records,
}

#[derive(Clone, Copy)]
struct Listed {
    draws: Records,
    tally: Records,
    listed: Records,
}

pub struct Culler {
    undrawn: Compute,
    early: Compute,
    compacted: Compute,
    farthest: Compute,
    farther: Compute,
    late: Compute,
    visible: Raster,
    cut: Raster,
    cast: Raster,
    holed: Raster,
    thrown: Raster,
    pierced: Raster,
}

pub(crate) struct Looks {
    pub looking: Vec<u8>,
    pub clips: Vec<Clip>,
}

struct Culling<'p, 'a> {
    by: &'a Culler,
    world: &'a World,
    readied: &'p Readied,
    frame: &'p Shared,
    looking: Shared,
    boxes: Records,
    tallying: Tallying,
    words: u32,
}

impl Culled {
    pub(crate) fn landed(landed: &[Landed]) -> Option<Self> {
        let tally = landed.iter().find(|landed| landed.named == THE_TALLY)?;

        Self::read(tally.bytes())
    }

    pub(crate) fn read(tally: &[u8]) -> Option<Self> {
        let (words, _) = tally.as_chunks::<{ BYTES_OF_A_WORD as usize }>();
        let [drawn, outside, hidden] = *words.get(COUNTED_DRAWN..)?.first_chunk()?;

        Some(Self {
            drawn: u32::from_ne_bytes(drawn),
            outside: u32::from_ne_bytes(outside),
            hidden: u32::from_ne_bytes(hidden),
        })
    }
}

impl Sorted {
    pub const fn counts(&mut self, is_cut: bool, indices: u32, (draws, each): (u32, u32)) {
        self.triangles += (indices / 3) as u64 * draws as u64 * each as u64;

        if is_cut {
            self.cut += draws;
        } else {
            self.solid += draws;
        }
    }
}

impl Culls {
    const fn worth_it(among: &Sorted) -> Self {
        if among.triangles < LEAST_WORTH_HIDING {
            Self::Outside
        } else {
            Self::OutsideAndHidden
        }
    }
}

impl When {
    const fn counts_at(self) -> u32 {
        self as u32 * COUNTS_OF_A_PASS
    }
}

pub(crate) const fn over_groups(groups: u32) -> Size {
    Size {
        width: if groups < GROUPS_ACROSS {
            groups * SLOTS_OF_A_GROUP
        } else {
            GROUPS_ACROSS * SLOTS_OF_A_GROUP
        },
        height: groups.div_ceil(GROUPS_ACROSS),
    }
}

pub(crate) const fn groups_dispatched_for(groups: u32) -> u32 {
    if groups < GROUPS_ACROSS {
        groups
    } else {
        groups.next_multiple_of(GROUPS_ACROSS)
    }
}

pub(crate) fn room_for(graph: &mut Graph<'_>, count: u32, bytes: u64) -> Records {
    graph.records(u64::from(count.max(1).next_power_of_two()) * bytes)
}

fn tiles_over(size: Size) -> u32 {
    (0..LEVELS_OF_THE_FARTHEST)
        .map(|level| PIXELS_OF_A_TILE << level)
        .map(|across| size.width.div_ceil(across) * size.height.div_ceil(across))
        .sum()
}

const fn tiled(size: Size, across: u32) -> Size {
    Size {
        width: size.width.div_ceil(across),
        height: size.height.div_ceil(across),
    }
}

impl Judging {
    const fn groups(&self) -> u32 {
        self.slots.div_ceil(SLOTS_OF_A_GROUP)
    }

    const fn details(&self) -> u32 {
        (self.details.len() / size_of::<shaders::Detailed>()) as u32
    }

    pub(crate) fn looks_at_once(&self) -> usize {
        let draws = MOST_DRAWS_LISTED_AT_ONCE / (self.most.solid + self.most.cut).max(1);
        let sprigs = MOST_SPRIGS_LISTED_AT_ONCE / self.listed.max(1);

        MOST_LOOKS_AT_ONCE.min(draws).min(sprigs).max(1) as usize
    }
}

impl Culler {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();
        let seen = [Format::TwoUints];

        Ok(Self {
            undrawn: Compute::new(device, &undrawn::PROGRAM, &undrawn::COMPUTE_MAIN)?,
            early: Compute::new(device, &early::PROGRAM, &early::COMPUTE_MAIN)?,
            compacted: Compute::new(device, &compacted::PROGRAM, &compacted::COMPUTE_MAIN)?,
            farthest: Compute::new(device, &farthest::PROGRAM, &farthest::COMPUTE_MAIN)?,
            farther: Compute::new(device, &farther::PROGRAM, &farther::COMPUTE_MAIN)?,
            late: Compute::new(device, &late::PROGRAM, &late::COMPUTE_MAIN)?,
            visible: Raster::new(
                device,
                &visible::PROGRAM,
                [&visible::VERTEX_MAIN, &visible::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            cut: Raster::new(
                device,
                &cut::PROGRAM,
                [&cut::VERTEX_MAIN, &cut::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            cast: Raster::new(
                device,
                &cast::PROGRAM,
                [&cast::VERTEX_MAIN, &cast::FRAGMENT_MAIN],
                &[],
                Some(Format::Depth),
            )?,
            holed: Raster::new(
                device,
                &holed::PROGRAM,
                [&holed::VERTEX_MAIN, &holed::FRAGMENT_MAIN],
                &[],
                Some(Format::Depth),
            )?,
            thrown: Raster::new(
                device,
                &thrown::PROGRAM,
                [&thrown::VERTEX_MAIN, &thrown::FRAGMENT_MAIN],
                &[],
                Some(Format::Depth),
            )?,
            pierced: Raster::new(
                device,
                &pierced::PROGRAM,
                [&pierced::VERTEX_MAIN, &pierced::FRAGMENT_MAIN],
                &[],
                Some(Format::Depth),
            )?,
        })
    }

    pub(crate) fn cast_from<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, frame): (&Readied, &Shared),
        boxes: Records,
        size: Size,
    ) -> Picture {
        let culling = Culling::of(self, world, (readied, frame), boxes);

        let tally = culling.blanked(graph);
        let judged = culling.early(graph, tally, FOR_WHAT_IS_IN_VIEW, None);
        let listed = culling.compacted(graph, When::Early, judged);
        let depth = graph.picture(size, Format::Depth);

        culling.cast(graph, listed, depth)
    }

    pub(crate) fn thrown_onto<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, readied): (&'a World, &Readied),
        looks: Looks,
        boxes: Records,
        (atlas, over): (Picture, Over),
    ) -> Picture {
        let culling = Culling::looking(self, world, readied, (&looks, boxes));

        let tally = culling.blanked(graph);
        let judged = culling.early(graph, tally, FOR_WHAT_LAMPS_LOOK_AT, None);
        let listed = culling.compacted(graph, When::Early, judged);

        culling.thrown(graph, listed, (atlas, over), looks.clips)
    }

    pub(crate) fn seen<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        remembered: &'a Kept,
        readied: &Readied,
        boxes: Records,
    ) -> Seen {
        let judging = &readied.judging;
        let culling = Culling::of(self, world, (readied, &readied.frame), boxes);

        let tally = culling.blanked(graph);
        let nothing = Seen {
            seen: graph.picture(readied.size, Format::TwoUints),
            depth: graph.picture(readied.size, Format::Depth),
            tally,
        };

        let seen = match judging
            .culls
            .unwrap_or_else(|| Culls::worth_it(&judging.most))
        {
            Culls::Nothing => culling.at_once(graph, FOR_EVERYTHING, nothing),
            Culls::Outside => culling.at_once(graph, FOR_WHAT_IS_IN_VIEW, nothing),
            Culls::OutsideAndHidden => culling.in_two(graph, remembered, nothing),
        };

        graph.read_records_once_they_land(seen.tally, THE_TALLY);

        seen
    }
}

impl<'p, 'a> Culling<'p, 'a> {
    fn of(
        by: &'a Culler,
        world: &'a World,
        (readied, frame): (&'p Readied, &'p Shared),
        boxes: Records,
    ) -> Self {
        Self {
            by,
            world,
            readied,
            frame,
            boxes,
            looking: Shared::of(&Looking::ZEROED.bytes()),
            words: 0,
            tallying: Tallying::ZEROED,
        }
        .judging_for(1)
    }

    fn looking(
        by: &'a Culler,
        world: &'a World,
        readied: &'p Readied,
        (looks, boxes): (&Looks, Records),
    ) -> Self {
        Self {
            looking: Shared::of(&looks.looking),
            ..Self::of(by, world, (readied, &readied.frame), boxes)
        }
        .judging_for(looks.clips.len() as u32)
    }

    fn judging_for(self, looks: u32) -> Self {
        let judging = &self.readied.judging;
        let groups = judging.groups();
        let details = judging.details();
        let blocks = (groups * looks).div_ceil(GROUPS_OF_A_BLOCK);

        Self {
            words: COUNTS + (blocks * COUNTS_OF_A_PASS + details * looks) * PASSES,
            tallying: Tallying {
                groups,
                details,
                first_cut: judging.most.solid * looks,
                first_listed: judging.slots_of_the_placings,
                asks: FOR_NOTHING,
                looks,
                listed: judging.listed,
            },
            ..self
        }
    }

    const fn most(&self) -> [u32; 2] {
        let Sorted { solid, cut, .. } = self.readied.judging.most;

        [solid * self.tallying.looks, cut * self.tallying.looks]
    }

    const fn groups(&self) -> u32 {
        self.tallying.groups * self.tallying.looks
    }

    fn pushed(&self, asks: u32) -> Vec<u8> {
        Tallying {
            asks,
            ..self.tallying
        }
        .bytes()
        .to_vec()
    }

    fn details(&self) -> Vec<u8> {
        let details = &self.readied.judging.details;

        if details.is_empty() {
            shaders::Detailed::ZEROED.bytes().to_vec()
        } else {
            details.clone()
        }
    }

    fn blanked(&self, graph: &mut Graph<'a>) -> Records {
        let over = Size {
            width: self.words,
            height: 1,
        };
        let blanking = Blanking { count: self.words };
        let blank = room_for(graph, self.words, BYTES_OF_A_WORD);

        graph
            .compute(&self.by.undrawn, over, &blanking.bytes())
            .writes_records(undrawn::bound::TALLY, blank)
    }

    fn verdicts(&self, graph: &mut Graph<'a>) -> Records {
        room_for(graph, self.groups(), size_of::<shaders::Verdict>() as u64)
    }

    fn early(
        &self,
        graph: &mut Graph<'a>,
        tally: Records,
        asks: u32,
        seen_before: Option<Records>,
    ) -> Judged {
        let words = self.tallying.listed * self.tallying.looks;
        let listed = room_for(graph, words, BYTES_OF_A_WORD);
        let verdicts = self.verdicts(graph);
        let over = over_groups(self.groups());
        let mut pass = graph.compute(&self.by.early, over, &self.pushed(asks));

        pass.shares(early::bound::FRAME, self.frame)
            .reads_records(early::bound::BOXES, self.boxes)
            .shares(early::bound::LOOKING, &self.looking)
            .is_given(early::bound::DETAILS, &self.details());

        match seen_before {
            Some(seen) => pass.reads_records(early::bound::SEEN_BEFORE, seen),
            None => pass.is_given(early::bound::SEEN_BEFORE, &NOTHING_SEEN),
        };

        Judged {
            tally: pass.writes_upon_records(early::bound::TALLY, tally),
            listed: pass.writes_records(early::bound::LISTED, listed),
            verdicts: pass.writes_records(early::bound::VERDICTS, verdicts),
        }
    }

    fn late(
        &self,
        graph: &mut Graph<'a>,
        drawn: Listed,
        earlier: Records,
        farthest: Records,
        remembered: &'a Kept,
    ) -> Judged {
        let verdicts = self.verdicts(graph);
        let seen = graph.records(self.bytes_seen());
        let over = over_groups(self.tallying.groups);
        let mut pass = graph.compute(&self.by.late, over, &self.pushed(FOR_NOTHING));

        pass.shares(late::bound::FRAME, self.frame)
            .reads_records(late::bound::BOXES, self.boxes)
            .is_given(late::bound::DETAILS, &self.details())
            .reads_records(late::bound::EARLIER, earlier)
            .reads_records(late::bound::FARTHEST, farthest);

        let judged = Judged {
            tally: pass.writes_upon_records(late::bound::TALLY, drawn.tally),
            listed: pass.writes_upon_records(late::bound::LISTED, drawn.listed),
            verdicts: pass.writes_records(late::bound::VERDICTS, verdicts),
        };
        let seen = pass.writes_records(late::bound::SEEN, seen);

        graph.keep_records(seen, remembered);

        judged
    }

    fn bytes_seen(&self) -> u64 {
        u64::from((self.tallying.groups * WORDS_OF_A_GROUP_SEEN).next_power_of_two())
            * BYTES_OF_A_WORD
    }

    fn farthest(&self, graph: &mut Graph<'a>, depth: Picture) -> Records {
        let size = self.readied.size;
        let blank = graph.records(u64::from(tiles_over(size)) * BYTES_OF_A_WORD);
        let mut pass = graph.compute(&self.by.farthest, tiled(size, PIXELS_OF_A_TILE), &[]);

        pass.shares(farthest::bound::FRAME, self.frame)
            .reads(farthest::bound::DEPTH, depth);

        let near = pass.writes_records(farthest::bound::FARTHEST, blank);
        let over = tiled(size, PIXELS_OF_THE_TILES_HALVED_AGAIN);
        let mut pass = graph.compute(&self.by.farther, over, &[]);

        pass.shares(farther::bound::FRAME, self.frame);
        pass.writes_upon_records(farther::bound::FARTHEST, near)
    }

    fn compacted(&self, graph: &mut Graph<'a>, when: When, judged: Judged) -> Listed {
        let [solid, cut] = self.most();

        let blank = room_for(graph, solid + cut, BYTES_OF_A_WRITTEN_DRAW);
        let details = self.tallying.details * self.tallying.looks;

        let over = over_groups(self.groups() + details.div_ceil(SLOTS_OF_A_GROUP));
        let mut pass = graph.compute(&self.by.compacted, over, &self.pushed(when as u32));

        pass.reads_records(compacted::bound::BOXES, self.boxes)
            .is_given(compacted::bound::DETAILS, &self.details())
            .reads_records(compacted::bound::VERDICTS, judged.verdicts);

        Listed {
            draws: pass.writes_records(compacted::bound::DRAWN, blank),
            tally: pass.writes_upon_records(compacted::bound::TALLY, judged.tally),
            listed: judged.listed,
        }
    }

    fn at_once(&self, graph: &mut Graph<'a>, asks: u32, nothing: Seen) -> Seen {
        let judged = self.early(graph, nothing.tally, asks, None);
        let listed = self.compacted(graph, When::Early, judged);

        self.rastered(graph, When::Early, listed, nothing)
    }

    fn rastered(&self, graph: &mut Graph<'a>, when: When, listed: Listed, over: Seen) -> Seen {
        let Self {
            by, world, readied, ..
        } = *self;
        let Sorted { solid, cut, .. } = readied.judging.most;
        let drawing = Drawing {
            placings: readied.judging.slots_of_the_placings,
        };
        let onto = match when {
            When::Early => Over::Nothing,
            When::Late => Over::WhatIsThere,
        };

        let mut pass = graph.raster(&by.visible, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(visible::bound::LISTED, listed.listed)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                Counted {
                    first: 0,
                    most: solid,
                    count_at: when.counts_at(),
                },
            );

        let seen = Seen {
            seen: pass.draws_onto(over.seen, onto),
            depth: pass.tests_depth_in(over.depth, onto),
            tally: listed.tally,
        };

        if cut == 0 {
            return seen;
        }

        let mut pass = graph.raster(&by.cut, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(cut::bound::LISTED, listed.listed)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                Counted {
                    first: solid,
                    most: cut,
                    count_at: when.counts_at() + 1,
                },
            );

        Seen {
            seen: pass.draws_onto(seen.seen, Over::WhatIsThere),
            depth: pass.tests_depth_in(seen.depth, Over::WhatIsThere),
            ..seen
        }
    }

    fn cast(&self, graph: &mut Graph<'a>, listed: Listed, depth: Picture) -> Picture {
        let Self {
            by, world, readied, ..
        } = *self;
        let Sorted { solid, cut, .. } = readied.judging.most;
        let drawing = Drawing {
            placings: readied.judging.slots_of_the_placings,
        };

        let mut pass = graph.raster(&by.cast, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(cast::bound::LISTED, listed.listed)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                Counted {
                    first: 0,
                    most: solid,
                    count_at: When::Early.counts_at(),
                },
            );

        let depth = pass.tests_depth_in(depth, Over::Nothing);

        if cut == 0 {
            return depth;
        }

        let mut pass = graph.raster(&by.holed, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(holed::bound::LISTED, listed.listed)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                Counted {
                    first: solid,
                    most: cut,
                    count_at: When::Early.counts_at() + 1,
                },
            );

        pass.tests_depth_in(depth, Over::WhatIsThere)
    }

    fn thrown(
        &self,
        graph: &mut Graph<'a>,
        listed: Listed,
        (atlas, over): (Picture, Over),
        clips: Vec<Clip>,
    ) -> Picture {
        let Self {
            by, world, readied, ..
        } = *self;
        let [solid, cut] = self.most();
        let drawing = Drawing {
            placings: readied.judging.slots_of_the_placings,
        };

        let mut pass = graph.raster(&by.thrown, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(thrown::bound::LISTED, listed.listed)
            .shares(thrown::bound::LOOKING, &self.looking)
            .wipes_the_depth_within(clips)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                Counted {
                    first: 0,
                    most: solid,
                    count_at: When::Early.counts_at(),
                },
            );

        let atlas = pass.tests_depth_in(atlas, over);

        if cut == 0 {
            return atlas;
        }

        let mut pass = graph.raster(&by.pierced, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(pierced::bound::LISTED, listed.listed)
            .shares(pierced::bound::LOOKING, &self.looking)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                Counted {
                    first: solid,
                    most: cut,
                    count_at: When::Early.counts_at() + 1,
                },
            );

        pass.tests_depth_in(atlas, Over::WhatIsThere)
    }

    fn in_two(&self, graph: &mut Graph<'a>, remembered: &'a Kept, nothing: Seen) -> Seen {
        let seen_before = graph.records_left_in(remembered, self.bytes_seen());
        let asks = seen_before.map_or(FOR_NOTHING, |_| FOR_WHAT_WAS_SEEN);

        let judged = self.early(graph, nothing.tally, asks, seen_before);
        let listed = self.compacted(graph, When::Early, judged);
        let seen = self.rastered(graph, When::Early, listed, nothing);
        let farthest = self.farthest(graph, seen.depth);

        let judged = self.late(graph, listed, judged.verdicts, farthest, remembered);
        let listed = self.compacted(graph, When::Late, judged);

        self.rastered(graph, When::Late, listed, seen)
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::{Culled, Culls, Sorted, groups_dispatched_for, over_groups, tiles_over};

    #[test]
    fn what_hides_is_looked_for_only_where_there_is_enough_to_draw() {
        let of = |count| {
            let mut sorted = Sorted::default();

            sorted.counts(false, 3000, (1, count));

            Culls::worth_it(&sorted)
        };

        assert_eq!([0, 99].map(of), [Culls::Outside; 2]);
        assert_eq!(of(100), Culls::OutsideAndHidden);
    }

    #[test]
    fn as_many_groups_are_dispatched_as_there_are_slots_to_judge_and_whole_rows_past_one() {
        let across = |groups| {
            let Size { width, height } = over_groups(groups);

            width.div_ceil(64) * height
        };

        for groups in [1, 7, 1023, 1024, 1025, 262_144] {
            assert_eq!(across(groups), groups_dispatched_for(groups));
            assert!(across(groups) >= groups);
        }
    }

    #[test]
    fn there_is_a_tile_for_every_pixel_at_every_level_whatever_the_size() {
        let of = |width, height| tiles_over(Size { width, height });

        assert_eq!(of(1, 1), 9);
        assert_eq!(of(4, 4), 9);
        assert_eq!(of(5, 4), 2 + 8);
        assert!(of(1921, 1081) > 481 * 271);
    }

    #[test]
    fn what_was_counted_is_read_by_its_place_and_nothing_is_made_of_too_little() {
        let words: Vec<u8> = (0_u32..8).flat_map(u32::to_ne_bytes).collect();

        assert_eq!(
            Culled::read(&words),
            Some(Culled {
                drawn: 4,
                outside: 5,
                hidden: 6
            })
        );
        assert_eq!(Culled::read(&[0; 8]), None);
        assert_eq!(Culled::read(&[]), None);
    }
}
