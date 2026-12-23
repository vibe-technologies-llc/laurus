use laurus_platform::Size;
use laurus_vk::{
    BYTES_OF_A_WRITTEN_DRAW, Clip, Compute, Counted, Format, Graph, IndicesIn, Kept, Landed, Over,
    Picture, Raster, Records, Shared,
};

use crate::{
    clustered::Clustered,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    painter::shows_the_world_from,
    shaders::{
        self, Blanking, Drawing, Looking, Parting, Tallying, cast, compacted, cut, early, farther,
        farthest, holed, joined, late, parted, pierced, thrown, undrawn, visible,
    },
    world::World,
};

pub(crate) const SLOTS_OF_A_GROUP: u32 = 64;
const GROUPS_OF_A_BLOCK: u32 = 64;
const GROUPS_ACROSS: u32 = 1024;
const BYTES_OF_A_WORD: u64 = 4;
const WORDS_OF_A_GROUP_SEEN: u32 = 2;
const COUNTS: u32 = 13;
const COUNTS_OF_A_PASS: u32 = 2;
const SUMS_OF_A_BLOCK: u32 = 3;
const WORDS_BEFORE_THE_PILES: u32 = 4;
const COUNTS_OF_THE_CLUSTERS_FROM: u32 = 2;
const WORDS_OF_A_PILE: u32 = 2;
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
const FOR_WHAT_IS_NOT_HIDDEN: u32 = 5;
const FOR_WHAT_WAS_NOT_HIDDEN: u32 = 6;
const MOST_LOOKS_AT_ONCE: u32 = 64;
const MOST_DRAWS_LISTED_AT_ONCE: u32 = 1 << 18;
const MOST_SPRIGS_LISTED_AT_ONCE: u32 = 1 << 22;
const LEAST_WORTH_HIDING: u64 = 100_000;
const PAGE_OF_WHAT_IS_CUT: u32 = 1 << 31;
const LEAST_WORTH_CUTTING: u64 = 100_000;
pub(crate) const THE_TALLY: u64 = 0;
const NOTHING_SEEN: [u8; 4] = [0; 4];
const NOTHING_FARTHEST: [u8; 4] = [0; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Culls {
    Nothing,
    Outside,
    OutsideAndHidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cuts {
    Nothing,
    EveryHierarchy,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Culled {
    pub drawn: u32,
    pub outside: u32,
    pub hidden: u32,
    pub clusters: CulledClusters,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CulledClusters {
    pub drawn: u32,
    pub outside: u32,
    pub hidden: u32,
    pub triangles: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sorted {
    pub solid: u32,
    pub cut: u32,
    pub triangles: u64,
    pub clustered: Clusters,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clusters {
    pub pages: u32,
    pub solid: u32,
    pub cut: u32,
    pub triangles: u64,
}

pub(crate) struct Judging {
    pub culls: Option<Culls>,
    pub cuts: Option<Cuts>,
    pub most_listed_apart: Option<u32>,
    pub a_metre_away: f32,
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
    pub parted: [Option<Parted>; PASSES as usize],
}

#[derive(Clone, Copy)]
pub(crate) struct Parted {
    pub tasks: Records,
    pub dispatched: Records,
    pub taken: Records,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DrawnCluster {
    pub placing: u32,
    pub cluster: u32,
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
    tasks: Records,
    dispatched: Records,
    parted: Option<Parted>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stretch {
    first: u32,
    most: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stretches {
    alone: Stretch,
    clusters: Stretch,
}

#[derive(Clone, Copy)]
enum Kind {
    Solid,
    Cut,
}

#[derive(Clone, Copy)]
struct Fineness {
    a_metre_away: f32,
    anywhere: f32,
}

pub struct Culler {
    undrawn: Compute,
    early: Compute,
    compacted: Compute,
    farthest: Compute,
    farther: Compute,
    late: Compute,
    parted: Compute,
    joined: Compute,
    visible: Raster,
    cut: Raster,
    cast: Raster,
    holed: Raster,
    thrown: Raster,
    pierced: Raster,
}

#[derive(Default)]
pub(crate) struct Remembered {
    seen: Kept,
    farthest: Kept,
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
    fineness: Fineness,
    piles: u32,
    words: u32,
}

impl DrawnCluster {
    pub(crate) fn each_of(
        tasks: &[u8],
        dispatched: &[u8],
        taken: &[u8],
    ) -> impl Iterator<Item = Self> {
        let pages = dispatched
            .as_chunks::<{ BYTES_OF_A_WORD as usize }>()
            .0
            .last()
            .map_or(0, |pages| u32::from_ne_bytes(*pages));
        let in_twos = |bytes: &[u8]| -> Vec<[u32; 2]> {
            let words: Vec<u32> = bytes
                .as_chunks::<{ BYTES_OF_A_WORD as usize }>()
                .0
                .iter()
                .map(|word| u32::from_ne_bytes(*word))
                .collect();

            words.as_chunks::<2>().0.to_vec()
        };

        in_twos(tasks)
            .into_iter()
            .zip(in_twos(taken).into_iter().step_by(2))
            .take(pages as usize)
            .flat_map(|([placing, page], [low, high])| {
                let mask = u64::from(high) << u32::BITS | u64::from(low);

                (0..SLOTS_OF_A_GROUP)
                    .filter(move |bit| mask >> bit & 1 != 0)
                    .map(move |bit| Self {
                        placing,
                        cluster: (page & !PAGE_OF_WHAT_IS_CUT) * SLOTS_OF_A_GROUP + bit,
                    })
            })
    }
}

impl Culled {
    pub(crate) fn landed(landed: &[Landed]) -> Option<Self> {
        let tally = landed.iter().find(|landed| landed.named == THE_TALLY)?;

        Self::read(tally.bytes())
    }

    pub(crate) fn read(tally: &[u8]) -> Option<Self> {
        let (words, _) = tally.as_chunks::<{ BYTES_OF_A_WORD as usize }>();
        let [
            drawn,
            outside,
            hidden,
            clusters,
            clusters_outside,
            clusters_hidden,
            triangles,
        ] = words
            .get(COUNTED_DRAWN..)?
            .first_chunk()?
            .map(u32::from_ne_bytes);

        Some(Self {
            drawn,
            outside,
            hidden,
            clusters: CulledClusters {
                drawn: clusters,
                outside: clusters_outside,
                hidden: clusters_hidden,
                triangles,
            },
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

    pub fn counts_clusters(&mut self, is_cut: bool, of: &Clustered, draws: u32) {
        let Clusters {
            pages,
            solid,
            cut,
            triangles,
        } = &mut self.clustered;

        let clusters = if is_cut { cut } else { solid };

        *pages = pages.saturating_add(of.pages.saturating_mul(draws));
        *clusters = clusters.saturating_add(of.clusters.saturating_mul(draws));
        *triangles += u64::from(of.indices / 3) * u64::from(draws);
    }
}

impl Clusters {
    fn room(&self, clusters: u32, looks: u32, most_apart: Option<u32>) -> u32 {
        if clusters == 0 {
            return 0;
        }

        let apart = (clusters / 2).saturating_add(self.pages);

        apart
            .min(most_apart.unwrap_or(MOST_DRAWS_LISTED_AT_ONCE))
            .max(self.pages)
            .saturating_mul(looks)
    }
}

impl Stretch {
    const fn past(&self) -> u32 {
        self.first + self.most
    }
}

impl Stretches {
    fn of(judging: &Judging, looks: u32) -> [Self; 2] {
        let Sorted { solid, cut, .. } = judging.most;
        let clustered = judging.clustered();

        let after = |first: u32, alone: u32, clusters: u32| {
            let alone = Stretch {
                first,
                most: alone * looks,
            };

            Self {
                alone,
                clusters: Stretch {
                    first: alone.past(),
                    most: clustered.room(clusters, looks, judging.most_listed_apart),
                },
            }
        };

        let solid = after(0, solid, clustered.solid);
        let cut = after(solid.clusters.past(), cut, clustered.cut);

        [solid, cut]
    }

    const fn is_empty(&self) -> bool {
        self.alone.most == 0 && self.clusters.most == 0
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

const fn words_of_the_piles(pages: u32) -> u32 {
    WORDS_BEFORE_THE_PILES + pages.div_ceil(GROUPS_OF_A_BLOCK) * WORDS_OF_A_PILE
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
    pub(crate) fn cuts_through(&self) -> bool {
        let Clusters {
            pages, triangles, ..
        } = self.most.clustered;

        pages > 0
            && match self.cuts {
                Some(cuts) => cuts == Cuts::EveryHierarchy,
                None => triangles >= LEAST_WORTH_CUTTING,
            }
    }

    fn clustered(&self) -> Clusters {
        if self.cuts_through() {
            self.most.clustered
        } else {
            Clusters::default()
        }
    }

    const fn groups(&self) -> u32 {
        self.slots.div_ceil(SLOTS_OF_A_GROUP)
    }

    const fn details(&self) -> u32 {
        (self.details.len() / size_of::<shaders::Detailed>()) as u32
    }

    pub(crate) fn looks_at_once(&self) -> usize {
        let placings = self.most.solid + self.most.cut;
        let draws =
            MOST_DRAWS_LISTED_AT_ONCE / placings.saturating_add(self.clustered().pages).max(1);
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
            parted: Compute::new(device, &parted::PROGRAM, &parted::COMPUTE_MAIN)?,
            joined: Compute::new(device, &joined::PROGRAM, &joined::COMPUTE_MAIN)?,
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
        (size, strays): (Size, f32),
    ) -> Picture {
        let culling = Culling {
            fineness: Fineness {
                a_metre_away: 0.0,
                anywhere: strays,
            },
            ..Culling::of(self, world, (readied, frame), boxes)
        };

        let tally = culling.blanked(graph);
        let judged = culling.early(graph, tally, FOR_WHAT_IS_IN_VIEW, None);
        let listed = culling.compacted(graph, When::Early, judged, None);
        let listed = culling.parted(
            graph,
            When::Early,
            listed,
            (FOR_WHAT_IS_IN_VIEW, None),
            None,
        );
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
        let listed = culling.compacted(graph, When::Early, judged, None);
        let listed = culling.parted(
            graph,
            When::Early,
            listed,
            (FOR_WHAT_LAMPS_LOOK_AT, None),
            None,
        );

        culling.thrown(graph, listed, (atlas, over), looks.clips)
    }

    pub(crate) fn seen<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        remembered: &'a Remembered,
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
            parted: [None; PASSES as usize],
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
            fineness: Fineness {
                a_metre_away: readied.judging.a_metre_away,
                anywhere: 0.0,
            },
            piles: 0,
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

        let piles = COUNTS + (blocks * SUMS_OF_A_BLOCK + details * looks) * PASSES;
        let pages = judging.clustered().pages;
        let [_, cut] = Stretches::of(judging, looks);

        Self {
            piles,
            words: piles + words_of_the_piles(pages * looks) * PASSES,
            tallying: Tallying {
                groups,
                details,
                first_cut: cut.alone.first,
                first_listed: judging.slots_of_the_placings,
                asks: FOR_NOTHING,
                looks,
                listed: judging.listed,
            },
            ..self
        }
    }

    fn stretches(&self) -> [Stretches; 2] {
        Stretches::of(&self.readied.judging, self.tallying.looks)
    }

    fn pages(&self) -> u32 {
        self.readied.judging.clustered().pages * self.tallying.looks
    }

    fn piles_of(&self, when: When) -> u32 {
        self.piles + words_of_the_piles(self.pages()) * when as u32
    }

    fn counted(&self, when: When, kind: Kind) -> Vec<Counted> {
        let Stretches { alone, clusters } = self.stretches()[kind as usize];

        [
            (alone, when.counts_at(), IndicesIn::Words),
            (
                clusters,
                self.piles_of(when) + COUNTS_OF_THE_CLUSTERS_FROM,
                IndicesIn::HalfWords,
            ),
        ]
        .into_iter()
        .filter(|(stretch, ..)| stretch.most > 0)
        .map(|(Stretch { first, most }, count_at, indices)| Counted {
            first,
            most,
            count_at: count_at + kind as u32,
            indices,
        })
        .collect()
    }

    fn draws_any(&self, kind: Kind) -> bool {
        !self.stretches()[kind as usize].is_empty()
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

    fn bytes_of_the_farthest(&self) -> u64 {
        u64::from(tiles_over(self.readied.size)) * BYTES_OF_A_WORD
    }

    fn farthest(&self, graph: &mut Graph<'a>, depth: Picture) -> Records {
        let size = self.readied.size;
        let blank = graph.records(self.bytes_of_the_farthest());
        let mut pass = graph.compute(&self.by.farthest, tiled(size, PIXELS_OF_A_TILE), &[]);

        pass.shares(farthest::bound::FRAME, self.frame)
            .reads(farthest::bound::DEPTH, depth);

        let near = pass.writes_records(farthest::bound::FARTHEST, blank);
        let over = tiled(size, PIXELS_OF_THE_TILES_HALVED_AGAIN);
        let mut pass = graph.compute(&self.by.farther, over, &[]);

        pass.shares(farther::bound::FRAME, self.frame);
        pass.writes_upon_records(farther::bound::FARTHEST, near)
    }

    fn compacted(
        &self,
        graph: &mut Graph<'a>,
        when: When,
        judged: Judged,
        listed_earlier: Option<Records>,
    ) -> Listed {
        let [_, cut] = self.stretches();

        let blank = room_for(graph, cut.clusters.past(), BYTES_OF_A_WRITTEN_DRAW);
        let details = self.tallying.details * self.tallying.looks;

        let pages = self.pages();
        let tasks = match listed_earlier {
            Some(tasks) => tasks,
            None => room_for(graph, pages, size_of::<shaders::Task>() as u64),
        };
        let dispatched = graph.records(size_of::<shaders::Dispatched>() as u64);
        let over = over_groups(self.groups() + details.div_ceil(SLOTS_OF_A_GROUP));
        let mut pass = graph.compute(&self.by.compacted, over, &self.pushed(when as u32));

        pass.reads_records(compacted::bound::BOXES, self.boxes)
            .is_given(compacted::bound::DETAILS, &self.details())
            .reads_records(compacted::bound::VERDICTS, judged.verdicts);

        Listed {
            draws: pass.writes_records(compacted::bound::DRAWN, blank),
            tally: pass.writes_upon_records(compacted::bound::TALLY, judged.tally),
            listed: judged.listed,
            tasks: match listed_earlier {
                Some(_) => pass.writes_upon_records(compacted::bound::TASKS, tasks),
                None => pass.writes_records(compacted::bound::TASKS, tasks),
            },
            dispatched: pass.writes_records(compacted::bound::DISPATCHED, dispatched),
            parted: None,
        }
    }

    fn parted(
        &self,
        graph: &mut Graph<'a>,
        when: When,
        listed: Listed,
        (asks, farthest): (u32, Option<Records>),
        earlier: Option<Records>,
    ) -> Listed {
        if !self.readied.judging.cuts_through() {
            return listed;
        }

        let pages = self.pages();
        let [solid, cut] = self.stretches();

        let parting = Parting {
            asks,
            when: when as u32,
            piles: self.piles_of(when),
            first_of_the_solid: solid.clusters.first,
            first_of_the_cut: cut.clusters.first,
            room_for_the_solid: solid.clusters.most,
            room_for_the_cut: cut.clusters.most,
            a_metre_away: self.fineness.a_metre_away,
            anywhere: self.fineness.anywhere,
        }
        .bytes();
        let taken = room_for(graph, pages, size_of::<shaders::Taken>() as u64);
        let groups = (listed.dispatched, 0);

        let mut pass = graph.compute_as_written(&self.by.parted, groups, &parting);

        shows_the_world_from(&mut pass, self.world, self.readied, self.frame);
        pass.reads_records(parted::bound::TASKS, listed.tasks)
            .reads_records(parted::bound::DISPATCHED, listed.dispatched)
            .shares(parted::bound::LOOKING, &self.looking);

        match farthest {
            Some(farthest) => pass.reads_records(parted::bound::FARTHEST, farthest),
            None => pass.is_given(parted::bound::FARTHEST, &NOTHING_FARTHEST),
        };

        match earlier {
            Some(earlier) => pass.reads_records(parted::bound::EARLIER, earlier),
            None => pass.is_given(parted::bound::EARLIER, &shaders::Taken::ZEROED.bytes()),
        };

        let tally = pass.writes_upon_records(parted::bound::TALLY, listed.tally);
        let taken = pass.writes_records(parted::bound::TAKEN, taken);
        let mut pass = graph.compute_as_written(&self.by.joined, groups, &parting);

        shows_the_world_from(&mut pass, self.world, self.readied, self.frame);
        pass.reads_records(joined::bound::TASKS, listed.tasks)
            .reads_records(joined::bound::DISPATCHED, listed.dispatched)
            .reads_records(joined::bound::TAKEN, taken);

        Listed {
            tally: pass.writes_upon_records(joined::bound::TALLY, tally),
            draws: pass.writes_upon_records(joined::bound::DRAWN, listed.draws),
            parted: Some(Parted {
                tasks: listed.tasks,
                dispatched: listed.dispatched,
                taken,
            }),
            ..listed
        }
    }

    fn at_once(&self, graph: &mut Graph<'a>, asks: u32, nothing: Seen) -> Seen {
        let judged = self.early(graph, nothing.tally, asks, None);
        let listed = self.compacted(graph, When::Early, judged, None);
        let listed = self.parted(graph, When::Early, listed, (asks, None), None);

        self.rastered(graph, When::Early, listed, nothing)
    }

    fn rastered(&self, graph: &mut Graph<'a>, when: When, listed: Listed, over: Seen) -> Seen {
        let Self {
            by, world, readied, ..
        } = *self;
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
            .draws_as_counted(listed.draws, listed.tally, &self.counted(when, Kind::Solid));

        let mut parted = over.parted;

        parted[when as usize] = listed.parted;

        let seen = Seen {
            seen: pass.draws_onto(over.seen, onto),
            depth: pass.tests_depth_in(over.depth, onto),
            tally: listed.tally,
            parted,
        };

        if !self.draws_any(Kind::Cut) {
            return seen;
        }

        let mut pass = graph.raster(
            world.holes().map_or(&by.cut, |holes| &holes.cut),
            &world.heap,
            Vec::new(),
            &drawing.bytes(),
        );

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(cut::bound::LISTED, listed.listed)
            .draws_as_counted(listed.draws, listed.tally, &self.counted(when, Kind::Cut));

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
        let drawing = Drawing {
            placings: readied.judging.slots_of_the_placings,
        };

        let mut pass = graph.raster(&by.cast, &world.heap, Vec::new(), &drawing.bytes());

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(cast::bound::LISTED, listed.listed)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                &self.counted(When::Early, Kind::Solid),
            );

        let depth = pass.tests_depth_in(depth, Over::Nothing);

        if !self.draws_any(Kind::Cut) {
            return depth;
        }

        let mut pass = graph.raster(
            world.holes().map_or(&by.holed, |holes| &holes.holed),
            &world.heap,
            Vec::new(),
            &drawing.bytes(),
        );

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(holed::bound::LISTED, listed.listed)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                &self.counted(When::Early, Kind::Cut),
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
                &self.counted(When::Early, Kind::Solid),
            );

        let atlas = pass.tests_depth_in(atlas, over);

        if !self.draws_any(Kind::Cut) {
            return atlas;
        }

        let mut pass = graph.raster(
            world.holes().map_or(&by.pierced, |holes| &holes.pierced),
            &world.heap,
            Vec::new(),
            &drawing.bytes(),
        );

        shows_the_world_from(&mut pass, world, readied, self.frame);
        pass.reads_records(pierced::bound::LISTED, listed.listed)
            .shares(pierced::bound::LOOKING, &self.looking)
            .draws_as_counted(
                listed.draws,
                listed.tally,
                &self.counted(When::Early, Kind::Cut),
            );

        pass.tests_depth_in(atlas, Over::WhatIsThere)
    }

    fn in_two(&self, graph: &mut Graph<'a>, remembered: &'a Remembered, nothing: Seen) -> Seen {
        let seen_before = graph.records_left_in(&remembered.seen, self.bytes_seen());
        let farthest_before = graph
            .records_left_in(&remembered.farthest, self.bytes_of_the_farthest())
            .filter(|_| self.readied.size == self.readied.size_before);
        let asks = seen_before.map_or(FOR_NOTHING, |_| FOR_WHAT_WAS_SEEN);

        let asks_of_the_clusters =
            farthest_before.map_or(FOR_WHAT_IS_IN_VIEW, |_| FOR_WHAT_WAS_NOT_HIDDEN);

        let judged = self.early(graph, nothing.tally, asks, seen_before);
        let listed = self.compacted(graph, When::Early, judged, None);
        let listed = self.parted(
            graph,
            When::Early,
            listed,
            (asks_of_the_clusters, farthest_before),
            None,
        );
        let seen = self.rastered(graph, When::Early, listed, nothing);
        let farthest = self.farthest(graph, seen.depth);

        graph.keep_records(farthest, &remembered.farthest);

        let earlier = listed.parted.map(|parted| (parted.tasks, parted.taken));

        let judged = self.late(graph, listed, judged.verdicts, farthest, &remembered.seen);
        let listed = self.compacted(graph, When::Late, judged, earlier.map(|(tasks, _)| tasks));
        let listed = self.parted(
            graph,
            When::Late,
            listed,
            (FOR_WHAT_IS_NOT_HIDDEN, Some(farthest)),
            earlier.map(|(_, taken)| taken),
        );

        self.rastered(graph, When::Late, listed, seen)
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::{
        Clusters, Culled, CulledClusters, Culls, Cuts, Judging, LEAST_WORTH_CUTTING,
        MOST_DRAWS_LISTED_AT_ONCE, Sorted, Stretches, groups_dispatched_for, over_groups,
        tiles_over,
    };

    fn judging(cuts: Option<Cuts>, clustered: Clusters) -> Judging {
        Judging {
            culls: None,
            cuts,
            most_listed_apart: None,
            a_metre_away: 1e-3,
            slots: 64,
            slots_of_the_placings: 64,
            most: Sorted {
                clustered,
                ..Sorted::default()
            },
            details: Vec::new(),
            listed: 0,
        }
    }

    #[test]
    fn hierarchies_are_cut_only_where_there_is_enough_to_spare_unless_told() {
        let of = |cuts, pages, triangles| {
            judging(
                cuts,
                Clusters {
                    pages,
                    solid: pages * 64,
                    cut: 0,
                    triangles,
                },
            )
            .cuts_through()
        };

        assert!(!of(None, 1, LEAST_WORTH_CUTTING - 1));
        assert!(of(None, 1, LEAST_WORTH_CUTTING));
        assert!(!of(None, 0, LEAST_WORTH_CUTTING));

        assert!(of(Some(Cuts::EveryHierarchy), 1, 1));
        assert!(!of(Some(Cuts::EveryHierarchy), 0, 1));
        assert!(!of(Some(Cuts::Nothing), 1, u64::MAX));
    }

    #[test]
    fn there_is_a_draw_for_every_page_however_many_there_are() {
        for (pages, clusters) in [(1, 3), (40, 2560), (1 << 20, 1 << 26)] {
            let room = Clusters {
                pages,
                solid: clusters,
                ..Clusters::default()
            }
            .room(clusters, 1, None);

            assert!(room >= pages, "{pages}: {room}");
            assert!(
                room <= pages.max(MOST_DRAWS_LISTED_AT_ONCE),
                "{pages}: {room}"
            );
        }

        assert_eq!(Clusters::default().room(0, 1, None), 0);
    }

    #[test]
    fn whole_meshes_and_clusters_of_both_kinds_are_listed_apart() {
        let of = |cuts| {
            let mut judging = judging(
                Some(cuts),
                Clusters {
                    pages: 40,
                    solid: 900,
                    cut: 100,
                    triangles: 1,
                },
            );

            judging.most.solid = 7;
            judging.most.cut = 5;

            Stretches::of(&judging, 2)
                .map(|Stretches { alone, clusters }| [alone, clusters])
                .as_flattened()
                .iter()
                .map(|stretch| (stretch.first, stretch.most))
                .collect::<Vec<_>>()
        };

        assert_eq!(
            of(Cuts::EveryHierarchy),
            [(0, 14), (14, 980), (994, 10), (1004, 180)]
        );
        assert_eq!(of(Cuts::Nothing), [(0, 14), (14, 0), (14, 10), (24, 0)]);
    }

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
        let words: Vec<u8> = (0_u32..13).flat_map(u32::to_ne_bytes).collect();

        assert_eq!(
            Culled::read(&words),
            Some(Culled {
                drawn: 4,
                outside: 5,
                hidden: 6,
                clusters: CulledClusters {
                    drawn: 7,
                    outside: 8,
                    hidden: 9,
                    triangles: 10
                }
            })
        );
        assert_eq!(Culled::read(&[0; 40]), None);
        assert_eq!(Culled::read(&[]), None);
    }
}
