use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Pass, Picture, Records, Sampler, Shared};

use crate::{
    crested::Crester,
    culling::{Culler, over_groups, room_for},
    error::Result,
    eye::{Basis, Readied, written_lamps},
    gpu::Gpu,
    heavens::knows_the_heavens,
    kindled::{Kindled, Kindler, written},
    lampward::{Mapped, Maps, Shines, Wanting, lit_by, spread_of},
    lasting::{Given, knows_the_surfaces},
    painter::{shows_the_world, shows_the_world_and_its_decals},
    patterned::{Patterned, Spared},
    probes::{Atlases, Probed, Prober, Probes, knows_the_probes},
    scene::Lamp,
    shaders::{
        Airing, Cascade, Celling, Gleam, Shining, Side, aired, beyond, celled, followed, glimpsed,
        risen, shafted, shone, skyward, sunk, surfaced,
    },
    stained::Stainer,
    stood::{Ball, Moved},
    sunward::{CASCADES, MAP, Sunward},
    uncommonly::Uncommonly,
    wanted::room_for_what_no_one_heeds,
    world::World,
};

pub(crate) const MOST_LAMPS_SHONE: usize = 4096;
const LEAST_LIGHT_A_LAMP_REACHES: f32 = 1e-3;
const REACHES_FARTHER_THAN_IT_MATTERS_BY: f32 = 8.0;
const PIXELS_OF_A_CELL: u32 = 32;
const SLICES: u32 = 64;
const LAMPS_OF_A_WORD: u32 = 32;
const SHARE_OF_ITS_REACH_NEARBY: f32 = 0.25;
const BYTES_OF_A_WORD: u64 = 4;
const NEAREST_SLICE: f32 = 0.1;
const FEWEST_DOUBLINGS_SLICED: f32 = 1.0;
const TERMS_OF_THE_SKY: u64 = 11;
const BYTES_OF_A_TERM: u64 = 16;
const THREADS_OVER_THE_SKY: Size = Size {
    width: 64,
    height: 1,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LampsLit {
    pub lit: u32,
    pub left_out: u32,
    pub with_maps: u32,
    pub without_room: u32,
    pub waiting: u32,
    pub maps_drawn: u32,
}

pub(crate) struct Lamplit {
    pub lamps: Shared,
    pub gleams: Shared,
    pub celling: Celling,
}

#[derive(Clone, Copy)]
pub(crate) struct Lit {
    pub light: Picture,
    pub harmonics: Records,
    pub cells: Records,
    pub probes: Option<Atlases>,
    pub lamps: Option<Records>,
}

pub(crate) struct Shone {
    pub lamplit: Lamplit,
    pub kindlings: Option<Shared>,
    pub sides: Shared,
    pub mapped: Mapped,
    pub moved: Moved,
    pub told: LampsLit,
    pub sunward: Option<Sunward>,
}

pub(crate) struct Looked<'a> {
    pub basis: &'a Basis,
    pub eye: DVec3,
    pub exposure: f32,
    pub angle_of_a_pixel: f32,
}

struct Lights<'a> {
    harmonics: Records,
    cells: Records,
    lampward: Picture,
    cast: [Picture; CASCADES],
    stains: [Picture; 2],
    crests: Picture,
    probed: Option<(&'a Probed, Atlases)>,
    lamps: Option<Records>,
}

#[derive(Clone, Copy)]
struct Mirrored {
    glimpsed: Picture,
    followed: Picture,
}

pub(crate) struct ByGlass {
    pub without: Compute,
    pub with: Compute,
}

pub struct Shiner {
    skyward: Compute,
    celled: Compute,
    beyond: Spared<ByGlass>,
    shone: Uncommonly<Patterned<ByGlass>>,
    sunk: ByGlass,
    risen: Compute,
    surfaced: Compute,
    shafted: Patterned<ByGlass>,
    glimpsed: Patterned<Compute>,
    followed: Spared<Compute>,
    aired: Compute,
    prober: Prober,
    stainer: Stainer,
    crester: Crester,
    kindler: Kindler,
}

impl ByGlass {
    const fn stained(&self, is_stained: bool) -> &Compute {
        if is_stained {
            &self.with
        } else {
            &self.without
        }
    }
}

fn reach_of(lamp: &Lamp, exposure: f32) -> f32 {
    (lamp.candela.max_element().max(0.0) * exposure / LEAST_LIGHT_A_LAMP_REACHES).sqrt()
}

pub(crate) const fn matters_within(reach: f32) -> f32 {
    reach / REACHES_FARTHER_THAN_IT_MATTERS_BY
}

pub(crate) fn may_be_seen(centre: Vec3, reach: f32, basis: &Basis) -> bool {
    let ahead = centre.dot(basis.forward);
    let sides = [
        basis.right - basis.forward * basis.tangents.x,
        -basis.right - basis.forward * basis.tangents.x,
        basis.down - basis.forward * basis.tangents.y,
        -basis.down - basis.forward * basis.tangents.y,
    ];

    ahead >= -reach
        && sides
            .iter()
            .all(|side| centre.dot(side.normalize_or_zero()) <= reach)
}

impl Looked<'_> {
    pub(crate) fn wants(&self, lamp: &Lamp) -> Wanting {
        let reach = reach_of(lamp, self.exposure);
        let lit = lit_by(lamp, reach);
        let matters = matters_within(reach);
        let away = (lamp.at - self.eye).as_vec3().length();

        let metres_of_a_pixel = away.max(matters) * self.angle_of_a_pixel;

        Wanting {
            is_seen: reach > 0.0
                && may_be_seen((lit.centre - self.eye).as_vec3(), lit.radius, self.basis),
            importance: matters * matters
                / (matters * matters + away * away).max(f32::MIN_POSITIVE),
            texels_across: 2.0 * matters * spread_of(lamp)
                / metres_of_a_pixel.max(f32::MIN_POSITIVE),
            reach,
        }
    }

    fn slices(&self, lit: &[Ball]) -> (f32, f32) {
        let (nearest, farthest) = lit
            .iter()
            .map(|ball| {
                let ahead = (ball.centre - self.eye).as_vec3().dot(self.basis.forward);

                (ahead - ball.radius, ahead + ball.radius)
            })
            .fold((f32::INFINITY, 0.0_f32), |had, one| {
                (had.0.min(one.0), had.1.max(one.1))
            });

        let nearest = if nearest.is_finite() {
            nearest.max(NEAREST_SLICE)
        } else {
            NEAREST_SLICE
        };
        let doublings = (farthest / nearest).max(1.0).log2();

        (
            nearest,
            SLICES as f32 / doublings.max(FEWEST_DOUBLINGS_SLICED),
        )
    }
}

fn those_lit(wanting: &[Wanting], shines: &[Shines]) -> (Vec<usize>, usize) {
    let mut lit: Vec<usize> = (0..wanting.len())
        .filter(|lamp| wanting[*lamp].is_seen && shines[*lamp] != Shines::NotYet)
        .collect();

    let left_out = lit.len().saturating_sub(MOST_LAMPS_SHONE);

    if left_out > 0 {
        lit.sort_by(|one, other| {
            wanting[*other]
                .importance
                .total_cmp(&wanting[*one].importance)
        });
        lit.truncate(MOST_LAMPS_SHONE);
        lit.sort_unstable();
    }

    (lit, left_out)
}

impl Lamplit {
    fn of(
        (world, looked): (&World, &Looked<'_>),
        lamps: &[Lamp],
        wanting: &[Wanting],
        lit: &[usize],
        mut sides_of: impl FnMut(usize) -> (u32, u32),
    ) -> Result<Self> {
        let balls: Vec<Ball> = lit
            .iter()
            .map(|lamp| lit_by(&lamps[*lamp], wanting[*lamp].reach))
            .collect();
        let (nearest, slices_a_doubling) = looked.slices(&balls);
        let mut gleams = Vec::with_capacity(lit.len().max(1) * size_of::<Gleam>());

        for (lamp, ball) in lit.iter().zip(&balls) {
            let (first_side, sides) = sides_of(*lamp);
            let reach = wanting[*lamp].reach;
            let at = lamps[*lamp].at;
            let nearby = at + (ball.centre - at) * f64::from(SHARE_OF_ITS_REACH_NEARBY);

            gleams.extend(
                Gleam {
                    centre: (ball.centre - looked.eye).as_vec3().to_array(),
                    radius: ball.radius,
                    nearby: (nearby - looked.eye).as_vec3().to_array(),
                    over_its_reach_squared: 1.0 / (reach * reach).max(f32::MIN_POSITIVE),
                    first_side,
                    sides,
                }
                .bytes(),
            );
        }

        if gleams.is_empty() {
            gleams.extend(Gleam::ZEROED.bytes());
        }

        Ok(Self {
            lamps: Shared::of(&written_lamps(
                world,
                lit.iter().map(|lamp| &lamps[*lamp]),
                looked.eye,
                looked.exposure,
            )?),
            gleams: Shared::of(&gleams),
            celling: Celling {
                lamps: lit.len() as u32,
                nearest,
                slices_a_doubling,
            },
        })
    }

    pub(crate) fn lights(&self, pass: &mut Pass<'_, '_>, kindled: Option<Records>) {
        match kindled {
            Some(lamps) => pass.reads_records(shone::bound::LAMPS, lamps),
            None => pass.shares(shone::bound::LAMPS, &self.lamps),
        };
    }

    pub(crate) fn by_every_lamp(
        world: &World,
        looked: &Looked<'_>,
        lamps: &[Lamp],
    ) -> Result<Self> {
        let wanting: Vec<Wanting> = lamps.iter().map(|lamp| looked.wants(lamp)).collect();
        let (lit, _) = those_lit(&wanting, &vec![Shines::ThroughEverything; lamps.len()]);

        Self::of((world, looked), lamps, &wanting, &lit, |_| (0, 0))
    }
}

impl Shone {
    pub(crate) fn of(
        (world, looked): (&World, &Looked<'_>),
        (lamps, kindled): (&[Lamp], &[Kindled]),
        wanting: &[Wanting],
        (mapped, moved): (Mapped, Moved),
        sunward: Option<Sunward>,
    ) -> Result<Self> {
        let (lit, left_out) = those_lit(wanting, &mapped.shines);
        let are_lamps = lamps.len() - kindled.len();

        let is_any_kindled = lit.iter().any(|lamp| *lamp >= are_lamps);
        let mut sides = Vec::new();
        let mut count = 0;

        let lamplit = Lamplit::of((world, looked), lamps, wanting, &lit, |lamp| {
            let first_side = count;

            if mapped.shines[lamp] == Shines::ByItsMap {
                for side in mapped.sides(lamp, looked.eye) {
                    sides.extend(side.bytes());
                    count += 1;
                }
            }

            (first_side, count - first_side)
        })?;

        if sides.is_empty() {
            sides.extend(Side::ZEROED.bytes());
        }

        let counted = |shines: Shines| {
            wanting
                .iter()
                .zip(&*mapped.shines)
                .filter(|(wanting, one)| wanting.is_seen && **one == shines)
                .count() as u32
        };

        Ok(Self {
            lamplit,
            kindlings: is_any_kindled.then(|| {
                written(lit.iter().map(|lamp| {
                    lamp.checked_sub(are_lamps)
                        .map(|kindling| kindled[kindling])
                }))
            }),
            sides: Shared::of(&sides),
            told: LampsLit {
                lit: lit.len() as u32,
                left_out: left_out as u32,
                with_maps: counted(Shines::ByItsMap),
                without_room: counted(Shines::ThroughEverything),
                waiting: counted(Shines::NotYet),
                maps_drawn: mapped.maps_drawn(),
            },
            mapped,
            moved,
            sunward,
        })
    }
}

impl Lights<'_> {
    fn light(&self, pass: &mut Pass<'_, '_>, (shone, given): (&Shone, &Given)) {
        self.light_by_all_but_the_lamps(pass, (shone, given));
        shone.lamplit.lights(pass, self.lamps);
    }

    fn light_by_all_but_the_lamps(
        &self,
        pass: &mut Pass<'_, '_>,
        (shone, given): (&Shone, &Given),
    ) {
        let cascades = shone.sunward.as_ref().map_or_else(
            || Cascade::ZEROED.bytes().to_vec(),
            |sunward| sunward.cascades.clone(),
        );
        let [nearest, near, far, farthest] = self.cast;
        let [sunward_stains, lampward_stains] = self.stains;

        pass.samples_with(shone::bound::EXACT, Sampler::ExactHeldAtTheEdge)
            .shares(shone::bound::GLEAMS, &shone.lamplit.gleams)
            .shares(shone::bound::SIDES, &shone.sides)
            .reads_records(shone::bound::CELLS, self.cells)
            .reads(shone::bound::LAMPWARD, self.lampward)
            .reads(shone::bound::CRESTS, self.crests)
            .reads(shone::bound::DIFFUSE, given.surfaces.diffuse)
            .reads(shone::bound::SPECULAR, given.surfaces.specular)
            .reads(shone::bound::GLOW, given.surfaces.glow)
            .reads(shone::bound::FACING, given.surfaces.facing)
            .reads(shone::bound::AWAY, given.surfaces.away)
            .reads(shone::bound::SHEENS, given.surfaces.sheens)
            .reads(shone::bound::SEEPINGS, given.surfaces.seepings)
            .reads(shone::bound::POLISHES, given.surfaces.polishes)
            .reads_records(shone::bound::HARMONICS, self.harmonics)
            .is_given(shone::bound::CASCADES, &cascades)
            .reads(shone::bound::NEAREST_CASCADE, nearest)
            .reads(shone::bound::NEAR_CASCADE, near)
            .reads(shone::bound::FAR_CASCADE, far)
            .reads(shone::bound::FARTHEST_CASCADE, farthest)
            .reads(shone::bound::SUNWARD_STAINS, sunward_stains)
            .reads(shone::bound::LAMPWARD_STAINS, lampward_stains);
        knows_the_heavens(pass, &given.charts);
        knows_the_probes(pass, self.probed, given.charts.sky);
    }
}

impl Shiner {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            skyward: Compute::new(device, &skyward::PROGRAM, &skyward::COMPUTE_MAIN)?,
            celled: Compute::new(device, &celled::PROGRAM, &celled::COMPUTE_MAIN)?,
            beyond: Spared::made(|switches| {
                let entered = |entry| Compute::switched(device, &beyond::PROGRAM, entry, switches);

                Ok(ByGlass {
                    without: entered(&beyond::COMPUTE_MAIN)?,
                    with: entered(&beyond::STAINED_MAIN)?,
                })
            })?,
            shone: Uncommonly::made(|sheens| {
                Patterned::made(|patterns| {
                    let entered = |entry| {
                        Compute::switched(device, &shone::PROGRAM, entry, sheens.and(patterns))
                    };

                    Ok(ByGlass {
                        without: entered(&shone::COMPUTE_MAIN)?,
                        with: entered(&shone::STAINED_MAIN)?,
                    })
                })
            })?,
            shafted: Patterned::made(|switches| {
                let entered = |entry| Compute::switched(device, &shafted::PROGRAM, entry, switches);

                Ok(ByGlass {
                    without: entered(&shafted::COMPUTE_MAIN)?,
                    with: entered(&shafted::STAINED_MAIN)?,
                })
            })?,
            sunk: ByGlass {
                without: Compute::new(device, &sunk::PROGRAM, &sunk::COMPUTE_MAIN)?,
                with: Compute::new(device, &sunk::PROGRAM, &sunk::STAINED_MAIN)?,
            },
            risen: Compute::new(device, &risen::PROGRAM, &risen::COMPUTE_MAIN)?,
            surfaced: Compute::new(device, &surfaced::PROGRAM, &surfaced::COMPUTE_MAIN)?,
            glimpsed: Patterned::made(|switches| {
                Ok(Compute::switched(
                    device,
                    &glimpsed::PROGRAM,
                    &glimpsed::COMPUTE_MAIN,
                    switches,
                )?)
            })?,
            followed: Spared::made(|switches| {
                Ok(Compute::switched(
                    device,
                    &followed::PROGRAM,
                    &followed::COMPUTE_MAIN,
                    switches,
                )?)
            })?,
            aired: Compute::new(device, &aired::PROGRAM, &aired::COMPUTE_MAIN)?,
            prober: Prober::new(gpu)?,
            stainer: Stainer::new(gpu)?,
            crester: Crester::new(gpu)?,
            kindler: Kindler::new(gpu)?,
        })
    }

    fn skyward<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, given: &Given) -> Records {
        let blank = graph.records(TERMS_OF_THE_SKY * BYTES_OF_A_TERM);
        let mut pass = graph.compute(&self.skyward, THREADS_OVER_THE_SKY, &[]);

        pass.shares(skyward::bound::FRAME, &readied.frame)
            .samples_with(skyward::bound::REPEATED, Sampler::SmoothRepeated);
        knows_the_heavens(&mut pass, &given.charts);

        pass.writes_records(skyward::bound::HARMONICS, blank)
    }

    pub(crate) fn celled<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        lamplit: &Lamplit,
    ) -> Records {
        let words = lamplit.celling.lamps.div_ceil(LAMPS_OF_A_WORD);
        let tiles = readied.size.width.div_ceil(PIXELS_OF_A_CELL)
            * readied.size.height.div_ceil(PIXELS_OF_A_CELL);
        let cells = tiles + SLICES;

        let blank = room_for(
            graph,
            cells * (2 * words + words.div_ceil(LAMPS_OF_A_WORD)),
            BYTES_OF_A_WORD,
        );
        let mut pass = graph.compute(&self.celled, over_groups(cells), &lamplit.celling.bytes());

        pass.shares(celled::bound::FRAME, &readied.frame)
            .shares(celled::bound::GLEAMS, &lamplit.gleams);

        pass.writes_records(celled::bound::CELLS, blank)
    }

    fn cast<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, culler): (&'a World, &'a Culler),
        readied: &Readied,
        shone: &Shone,
        boxes: Records,
    ) -> Option<[Picture; CASCADES]> {
        let sunward = shone.sunward.as_ref()?;

        Some(std::array::from_fn(|index| {
            culler.cast_from(
                graph,
                world,
                (readied, &sunward.frames[index]),
                boxes,
                (MAP, sunward.strays[index]),
            )
        }))
    }

    pub(crate) fn shone<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, culler): (&'a World, &'a Culler),
        (readied, maps, probes): (&Readied, &'a Maps, &'a Probes),
        given: &Given,
        boxes: Records,
    ) -> Option<Lit> {
        let shone = readied.shone.as_ref()?;

        let harmonics = self.skyward(graph, readied, given);
        let probed = readied.probed.as_ref().map(|probed| {
            let atlases =
                self.prober
                    .lit(graph, world, probes, (readied, probed), (given, harmonics));

            (probed, atlases)
        });
        let cast = self.cast(graph, (world, culler), readied, shone, boxes);
        let cells = self.celled(graph, readied, &shone.lamplit);
        let lampward = shone
            .mapped
            .thrown(graph, (world, culler), (readied, maps), boxes)
            .unwrap_or(given.surfaces.away);
        let drawn = shone.mapped.sides_drawn(readied.from[0]);

        let crests = self
            .crester
            .crested(graph, &drawn, maps, lampward)
            .unwrap_or(given.surfaces.away);
        let stained = readied.stains.then(|| {
            let of_the_sun = shone.sunward.as_ref().zip(cast).map(|cast| {
                self.stainer
                    .of_the_sun(graph, world, (readied, given), cast)
            });
            let of_the_lamps =
                self.stainer
                    .of_the_lamps(graph, world, (readied, given), (&drawn, maps), lampward);

            [of_the_sun, of_the_lamps].map(|stains| stains.unwrap_or(given.charts.sky))
        });

        let shining = Shining {
            celling: shone.lamplit.celling,
            shadowed: cast.is_some().into(),
            starry: (!readied.reconstructs()).into(),
            least_light_of_a_lamp: LEAST_LIGHT_A_LAMP_REACHES,
        };
        let lamps = shone.kindlings.as_ref().map(|kindlings| {
            self.kindler.kindled(
                graph,
                (world, readied),
                (&shone.lamplit.lamps, kindlings, shone.lamplit.celling.lamps),
            )
        });
        let mapped = Lights {
            lamps,
            harmonics,
            cells,
            lampward,
            cast: cast.unwrap_or([given.surfaces.away; CASCADES]),
            crests,
            stains: stained.unwrap_or([given.charts.sky; 2]),
            probed,
        };

        let beheld = self.beyond(graph, world, (readied, shone, given), &shining, &mapped);
        let blank = graph.picture(readied.size, readied.format_of_the_light());
        let blank_ahead = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(
            self.shone.by(readied).by(readied).stained(readied.stains),
            readied.size,
            &shining.bytes(),
        );

        mapped.light(&mut pass, (shone, given));
        pass.shares(shone::bound::FRAME, &readied.frame)
            .samples_with(shone::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(shone::bound::BEHELD, beheld);

        let lit = pass.writes(shone::bound::LIGHT, blank);
        let ahead = pass.writes(shone::bound::AHEAD, blank_ahead);
        let lit = if readied.shows.seeps {
            self.surfaced(
                graph,
                world,
                (readied, shone, given),
                &shining,
                (&mapped, lit),
            )
        } else {
            lit
        };

        let shafts = readied
            .sees_fog()
            .then(|| self.shafted(graph, (readied, shone, given), &shining, &mapped));

        let mirrored = mapped.probed.is_some().then(|| {
            self.mirrored(
                graph,
                world,
                (readied, shone, given),
                &shining,
                (&mapped, lit),
            )
        });

        Some(Lit {
            probes: mapped.probed.map(|(_, atlases)| atlases),
            lamps,
            light: self.aired(
                graph,
                (readied, given),
                (lit, ahead, mirrored),
                (harmonics, shafts),
            ),
            harmonics,
            cells,
        })
    }

    fn surfaced<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, shone, given): (&Readied, &Shone, &Given),
        shining: &Shining,
        (mapped, lit): (&Lights<'_>, Picture),
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(
            world
                .holes()
                .map_or(&self.sunk, |holes| &holes.sunk)
                .stained(readied.stains),
            readied.size,
            &shining.bytes(),
        );

        shows_the_world(&mut pass, world, readied);
        mapped.light(&mut pass, (shone, given));
        pass.traces(sunk::bound::TRACED, given.structure)
            .reads(sunk::bound::SEEN, given.seen);

        let sunk = pass.writes(sunk::bound::SUNK, blank);

        let blank = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(&self.risen, readied.size, &[]);

        shows_the_world(&mut pass, world, readied);
        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.reads(risen::bound::SEEN, given.seen)
            .reads(risen::bound::SUNK, sunk);

        let risen = pass.writes(risen::bound::RISEN, blank);
        let blank = graph.picture(readied.size, readied.format_of_the_light());
        let mut pass = graph.compute(&self.surfaced, readied.size, &[]);

        shows_the_world(&mut pass, world, readied);
        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.reads(surfaced::bound::SEEN, given.seen)
            .reads(surfaced::bound::LIT, lit)
            .reads(surfaced::bound::RISEN, risen);

        pass.writes(surfaced::bound::LIGHT, blank)
    }

    fn beyond<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, shone, given): (&Readied, &Shone, &Given),
        shining: &Shining,
        mapped: &Lights<'_>,
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourHalves);
        let unheeded = room_for_what_no_one_heeds(graph, world);
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.beyond.by(readied), |joint| &joint.beyond)
                .stained(readied.stains),
            readied.size,
            &shining.bytes(),
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        mapped.light(&mut pass, (shone, given));
        pass.traces(beyond::bound::TRACED, given.structure)
            .reads(beyond::bound::SEEN, given.seen);

        if let Some(unheeded) = unheeded {
            pass.writes_records(beyond::bound::WANTED, unheeded);
        }

        pass.writes(beyond::bound::BEHELD, blank)
    }

    fn mirrored<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, shone, given): (&Readied, &Shone, &Given),
        shining: &Shining,
        (mapped, lit): (&Lights<'_>, Picture),
    ) -> Mirrored {
        let blank = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(self.glimpsed.by(readied), readied.size, &shining.bytes());

        mapped.light(&mut pass, (shone, given));
        pass.shares(glimpsed::bound::FRAME, &readied.frame)
            .samples_with(glimpsed::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(glimpsed::bound::LIT, lit);

        let glimpsed = pass.writes(glimpsed::bound::GLIMPSED, blank);

        let over = if readied.reconstructs() {
            readied.fogged_over()
        } else {
            readied.size
        };
        let blank = graph.picture(over, Format::FourHalves);
        let unheeded = room_for_what_no_one_heeds(graph, world);
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.followed.by(readied), |joint| &joint.followed),
            over,
            &shining.bytes(),
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        mapped.light_by_all_but_the_lamps(&mut pass, (shone, given));
        pass.traces(followed::bound::TRACED, given.structure)
            .shares(followed::bound::LIGHTS, &readied.lights)
            .shares(followed::bound::BOUGHS, &readied.boughs)
            .shares(followed::bound::LAMPS, &readied.lamps)
            .reads(followed::bound::LIT, lit)
            .reads(followed::bound::GLIMPSED, glimpsed);

        if let Some(unheeded) = unheeded {
            pass.writes_records(followed::bound::WANTED, unheeded);
        }

        Mirrored {
            glimpsed,
            followed: pass.writes(followed::bound::MIRRORED, blank),
        }
    }

    fn shafted<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (readied, shone, given): (&Readied, &Shone, &Given),
        shining: &Shining,
        mapped: &Lights<'_>,
    ) -> Picture {
        let over = readied.fogged_over();
        let blank = graph.picture(over, Format::FourHalves);
        let mut pass = graph.compute(
            self.shafted.by(readied).stained(readied.stains),
            over,
            &shining.bytes(),
        );

        mapped.light(&mut pass, (shone, given));
        pass.shares(shafted::bound::FRAME, &readied.frame)
            .samples_with(shafted::bound::REPEATED, Sampler::SmoothRepeated);

        pass.writes(shafted::bound::SHAFTS, blank)
    }

    fn aired<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (readied, given): (&Readied, &Given),
        (lit, ahead, mirrored): (Picture, Picture, Option<Mirrored>),
        (harmonics, shafts): (Records, Option<Picture>),
    ) -> Picture {
        let airing = Airing {
            in_floats: (!readied.reconstructs()).into(),
            glances: mirrored.is_some().into(),
        };
        let Mirrored { glimpsed, followed } = mirrored.unwrap_or(Mirrored {
            glimpsed: given.charts.sky,
            followed: given.charts.sky,
        });
        let blank = graph.picture(readied.size, readied.format_of_the_light());
        let mut pass = graph.compute(&self.aired, readied.size, &airing.bytes());

        pass.shares(aired::bound::FRAME, &readied.frame)
            .samples_with(aired::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(aired::bound::DIFFUSE, given.surfaces.diffuse)
            .reads(aired::bound::SPECULAR, given.surfaces.specular)
            .reads(aired::bound::GLOW, given.surfaces.glow)
            .reads(aired::bound::FACING, given.surfaces.facing)
            .reads(aired::bound::AWAY, given.surfaces.away)
            .reads(aired::bound::SHEENS, given.surfaces.sheens)
            .reads(aired::bound::SEEPINGS, given.surfaces.seepings)
            .reads(aired::bound::POLISHES, given.surfaces.polishes)
            .reads(
                aired::bound::CLOUDS_SEEN,
                given.clouded.unwrap_or(given.charts.sky),
            )
            .reads_records(aired::bound::HARMONICS, harmonics)
            .reads(aired::bound::LIT, lit)
            .reads(aired::bound::AHEAD, ahead)
            .reads(aired::bound::MIRRORED, followed)
            .reads(aired::bound::GLIMPSED, glimpsed)
            .reads(aired::bound::SHAFTS, shafts.unwrap_or(given.charts.sky));
        knows_the_heavens(&mut pass, &given.charts);

        pass.writes(aired::bound::LIGHT, blank)
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec2, Vec3};

    use super::{Looked, MOST_LAMPS_SHONE, those_lit};
    use crate::{
        eye::Basis,
        lampward::{Shines, Wanting, lit_by},
        scene::{Cone, Lamp},
    };

    fn ahead() -> Basis {
        Basis {
            forward: Vec3::NEG_Z,
            right: Vec3::X,
            down: Vec3::NEG_Y,
            tangents: Vec2::new(0.8, 0.45),
        }
    }

    fn lamp(at: DVec3, candela: f32) -> Lamp {
        Lamp {
            at,
            toward: Vec3::NEG_Y,
            candela: Vec3::splat(candela),
            radius: 0.05,
            cone: None,
            pattern: None,
        }
    }

    fn looked(basis: &Basis, eye: DVec3) -> Looked<'_> {
        Looked {
            basis,
            eye,
            exposure: 1.0,
            angle_of_a_pixel: 1e-3,
        }
    }

    #[test]
    fn a_lamp_is_wanted_where_its_light_may_reach_what_is_seen_and_more_the_nearer_it_is() {
        let eye = DVec3::new(100.0, 2.0, 100.0);
        let basis = ahead();

        let looked = looked(&basis, eye);

        let [far, behind, near, beside, dark] = [
            (DVec3::new(0.0, 0.0, -30.0), 0.1),
            (DVec3::new(0.0, 0.0, 40.0), 0.1),
            (DVec3::new(0.0, 0.0, -5.0), 0.1),
            (DVec3::new(0.0, 0.0, 3.0), 0.1),
            (DVec3::new(0.0, 0.0, -9.0), 0.0),
        ]
        .map(|(at, candela)| looked.wants(&lamp(eye + at, candela)));

        assert_eq!(
            [far, behind, near, beside, dark].map(|wanting| wanting.is_seen),
            [true, false, true, true, false]
        );
        assert!(near.importance > far.importance && beside.importance > near.importance);
        assert!(near.texels_across > far.texels_across);
    }

    #[test]
    fn a_beam_lights_the_ball_about_its_cone_and_no_more() {
        let cones = [0.1_f32, 0.6, 1.0, 1.4];

        for outer in cones {
            let beam = Lamp {
                cone: Some(Cone { inner: 0.0, outer }),
                ..lamp(DVec3::ZERO, 1.0)
            };
            let ball = lit_by(&beam, 10.0);

            for turned in [0.0, outer * 0.5, outer] {
                let end = Vec3::NEG_Y * turned.cos() * 10.0 + Vec3::X * turned.sin() * 10.0;

                assert!(
                    (end - ball.centre.as_vec3()).length() <= ball.radius * 1.0001,
                    "{outer} {turned}"
                );
            }

            assert!(ball.centre.as_vec3().length() <= ball.radius * 1.0001);
            assert!(ball.radius < 10.0);
        }
    }

    #[test]
    fn past_the_most_lamps_those_that_light_least_of_the_picture_are_left_out() {
        let basis = ahead();
        let looked = looked(&basis, DVec3::ZERO);
        let wanting: Vec<Wanting> = (0..MOST_LAMPS_SHONE + 10)
            .map(|away| looked.wants(&lamp(DVec3::new(0.0, 0.0, -(away as f64) - 1.0), 1e5)))
            .collect();
        let shines = vec![Shines::ThroughEverything; wanting.len()];

        let (lit, left_out) = those_lit(&wanting, &shines);

        assert_eq!(left_out, 10);
        assert_eq!(lit, (0..MOST_LAMPS_SHONE).collect::<Vec<_>>());
    }
}
