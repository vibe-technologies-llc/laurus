use std::collections::BTreeMap;

use glam::{DVec2, DVec3};
use laurus_vk::{Compute, Graph, Kept, Records, Structure};

use crate::{
    culling::{SLOTS_OF_A_GROUP, over_groups},
    error::Result,
    eye::Readied,
    gpu::Gpu,
    painter::shows_the_world,
    placings::{Edition, Placings},
    shaders::{Dousing, Exposed, Opened, Roofing, doused, roofed},
    world::World,
};

const TEXELS_ACROSS: u32 = 512;
const TEXELS_ACROSS_WHAT_MOVES: u32 = 128;
const THINGS_KNOWN: u32 = 1024;
const BITS_OF_A_THING_KNOWN: u32 = 10;
const PLACES_A_THING_MAY_HAVE: u32 = 4;
const SCATTERS: u32 = 2_654_435_769;
const METRES_NEAR: f64 = 0.25;
const METRES_FAR: f64 = 2.0;
const TURNS_TO_LOOK_AT_ALL: u32 = 32;
const SECONDS_TO_BE_SNOWED_IN: f64 = 20.0;
const METRES_A_SECOND_AT_REST: f64 = 0.05;
const NO_THING: u32 = u32::MAX;
const TEXELS_OF_WHAT_STANDS: u32 = TEXELS_ACROSS * TEXELS_ACROSS * 2;
const TEXELS_OF_WHAT_MOVES: u32 = TEXELS_ACROSS_WHAT_MOVES * TEXELS_ACROSS_WHAT_MOVES;
const BYTES_OF_A_TEXEL: u64 = 4;
const BYTES_OF_THE_ROOFS: u64 =
    (TEXELS_OF_WHAT_STANDS + TEXELS_OF_WHAT_MOVES) as u64 * BYTES_OF_A_TEXEL;
const BYTES_OF_THE_OPENED: u64 = THINGS_KNOWN as u64 * size_of::<Opened>() as u64;
const FARTHEST_A_WINDOW_IS_FOLLOWED: f64 = TEXELS_ACROSS as f64;

pub(crate) struct Roofer {
    stands: Compute,
    moves: Compute,
    things: Compute,
}

#[derive(Default)]
pub(crate) struct Roofs {
    pub(crate) heights: Kept,
    pub(crate) opened: Kept,
    seen_from: Option<DVec3>,
    seconds: f64,
    places: BTreeMap<u32, u32>,
    turn: u32,
    moving: BTreeMap<u32, DVec3>,
    eases_until: f64,
    stands_as: Option<Edition>,
    turns_behind: u32,
}

pub(crate) struct Lookout {
    from: DVec3,
    moved: Option<[[i32; 2]; 2]>,
    seconds: f64,
    since: f32,
    places: BTreeMap<u32, u32>,
    exposed: Vec<u8>,
    turn: u32,
    moving: BTreeMap<u32, DVec3>,
    eases_until: f64,
    stands_as: Edition,
    turns_behind: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Roofed {
    pub heights: Records,
    pub opened: Records,
}

fn cells(eye: DVec3, metres: f64) -> DVec2 {
    (DVec2::new(eye.x, eye.z) / metres).floor()
}

pub(super) fn eye_over(eye: DVec3) -> [[f32; 2]; 2] {
    [METRES_NEAR, METRES_FAR].map(|metres| {
        (DVec2::new(eye.x, eye.z) / metres)
            .rem_euclid(DVec2::splat(f64::from(TEXELS_ACROSS)))
            .as_vec2()
            .to_array()
    })
}

fn place_of(thing: u32, turn: u32) -> u32 {
    (thing.wrapping_mul(SCATTERS) >> (32 - BITS_OF_A_THING_KNOWN)).wrapping_add(turn) % THINGS_KNOWN
}

fn placed(had: &BTreeMap<u32, u32>, moving: &BTreeMap<u32, DVec3>) -> BTreeMap<u32, u32> {
    let mut places: BTreeMap<u32, u32> = had
        .iter()
        .filter(|(thing, _)| moving.contains_key(thing))
        .map(|(thing, place)| (*thing, *place))
        .collect();
    let mut taken = vec![false; THINGS_KNOWN as usize];

    for place in places.values() {
        taken[*place as usize] = true;
    }

    for thing in moving.keys() {
        if places.contains_key(thing) {
            continue;
        }

        let free = (0..PLACES_A_THING_MAY_HAVE)
            .map(|turn| place_of(*thing, turn))
            .find(|place| !taken[*place as usize]);

        if let Some(place) = free {
            taken[place as usize] = true;
            places.insert(*thing, place);
        }
    }

    places
}

impl Lookout {
    pub fn things(&self) -> u32 {
        self.places.len() as u32
    }

    pub fn is_changing(&self) -> bool {
        self.turns_behind > 0 || (self.since > 0.0 && self.seconds < self.eases_until)
    }
}

impl Roofs {
    fn rests(&self, thing: u32, at: DVec3, seconds: f64) -> bool {
        self.moving.get(&thing).is_some_and(|before| {
            at.distance(*before) <= METRES_A_SECOND_AT_REST * (seconds - self.seconds).max(0.0)
        })
    }

    pub fn looks_up(&self, placings: &Placings, eye: DVec3, seconds: f64) -> Lookout {
        let mut moving: BTreeMap<u32, DVec3> = BTreeMap::new();

        for placing in placings.moving() {
            moving.entry(placing.thing()).or_insert(placing.at);
        }

        let places = placed(&self.places, &moving);
        let mut exposed = vec![
            Exposed {
                at: [0.0; 3],
                thing: NO_THING,
                is_known: 0,
                rests: 0,
            };
            THINGS_KNOWN as usize
        ];

        for (thing, place) in &places {
            exposed[*place as usize] = Exposed {
                at: (moving[thing] - eye).as_vec3().to_array(),
                thing: *thing,
                is_known: self.places.contains_key(thing).into(),
                rests: self.rests(*thing, moving[thing], seconds).into(),
            };
        }

        let moved = self.seen_from.and_then(|from| {
            let moved =
                [METRES_NEAR, METRES_FAR].map(|metres| cells(eye, metres) - cells(from, metres));

            moved
                .iter()
                .all(|moved| moved.abs().max_element() < FARTHEST_A_WINDOW_IS_FOLLOWED)
                .then(|| moved.map(|moved| moved.to_array().map(|cells| cells as i32)))
        });

        let stands_as = placings.edition();
        let turns_behind = match (&self.stands_as, moved) {
            (Some(before), Some(_)) if *before != stands_as => TURNS_TO_LOOK_AT_ALL,
            (Some(_), Some(_)) => self.turns_behind.saturating_sub(1),
            _ => 0,
        };
        let eases_until = if moving == self.moving && seconds >= self.seconds {
            self.eases_until
        } else {
            seconds + SECONDS_TO_BE_SNOWED_IN
        };

        Lookout {
            from: eye,
            moved,
            seconds,
            since: (seconds - self.seconds).clamp(0.0, 1.0) as f32,
            places,
            exposed: exposed.iter().flat_map(Exposed::bytes).collect(),
            turn: self.turn,
            moving,
            eases_until,
            stands_as,
            turns_behind,
        }
    }

    pub fn saw(&mut self, lookout: Option<Lookout>) {
        let Some(lookout) = lookout else {
            *self = Self::default();

            return;
        };

        self.seen_from = Some(lookout.from);
        self.seconds = lookout.seconds;
        self.places = lookout.places;
        self.turn = lookout.turn.wrapping_add(1);
        self.moving = lookout.moving;
        self.eases_until = lookout.eases_until;
        self.stands_as = Some(lookout.stands_as);
        self.turns_behind = lookout.turns_behind;
    }
}

impl Roofer {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            stands: Compute::new(device, &roofed::PROGRAM, &roofed::COMPUTE_MAIN)?,
            moves: Compute::new(device, &roofed::PROGRAM, &roofed::MOVING_MAIN)?,
            things: Compute::new(device, &doused::PROGRAM, &doused::COMPUTE_MAIN)?,
        })
    }

    pub fn roofed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, roofs): (&'a World, &'a Roofs),
        readied: &Readied,
        lookout: &Lookout,
        structure: Structure,
    ) -> Roofed {
        let had = lookout.moved.and_then(|moved| {
            Some((
                moved,
                graph.records_staying_in(&roofs.heights, BYTES_OF_THE_ROOFS)?,
            ))
        });
        let [moved_near, moved_far] = had.map_or([[0; 2]; 2], |(moved, _)| moved);

        let roofing = Roofing {
            moved_near,
            moved_far,
            is_fresh: had.is_none().into(),
            turn: lookout.turn,
        }
        .bytes();

        let (stands, moves) = world.holes().map_or((&self.stands, &self.moves), |holes| {
            (&holes.roofs_that_stand, &holes.roofs_that_move)
        });

        let texels = [
            (stands, TEXELS_OF_WHAT_STANDS),
            (moves, TEXELS_OF_WHAT_MOVES),
        ];
        let mut heights = had.map(|(_, heights)| heights);

        for (looks, texels) in texels {
            let blank = heights.is_none().then(|| graph.records(BYTES_OF_THE_ROOFS));
            let mut pass = graph.compute(
                looks,
                over_groups(texels.div_ceil(SLOTS_OF_A_GROUP)),
                &roofing,
            );

            shows_the_world(&mut pass, world, readied);
            pass.traces(roofed::bound::TRACED, structure);
            heights = match (heights, blank) {
                (Some(heights), _) => {
                    Some(pass.writes_upon_records(roofed::bound::WRITTEN, heights))
                }

                (None, Some(blank)) => Some(pass.writes_records(roofed::bound::WRITTEN, blank)),
                (None, None) => None,
            };

            if lookout.things() == 0 {
                break;
            }
        }

        let heights = heights.unwrap_or_else(|| graph.records(BYTES_OF_THE_ROOFS));

        graph.keep_records(heights, &roofs.heights);

        Roofed {
            heights,
            opened: self.opened(graph, roofs, (readied, lookout), heights),
        }
    }

    fn opened<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        roofs: &'a Roofs,
        (readied, lookout): (&Readied, &Lookout),
        heights: Records,
    ) -> Records {
        let had = graph.records_staying_in(&roofs.opened, BYTES_OF_THE_OPENED);
        let blank = had.unwrap_or_else(|| graph.records(BYTES_OF_THE_OPENED));
        let mut pass = graph.compute(
            &self.things,
            over_groups(THINGS_KNOWN.div_ceil(SLOTS_OF_A_GROUP)),
            &Dousing {
                seconds: lookout.since,
            }
            .bytes(),
        );

        pass.shares(doused::bound::FRAME, &readied.frame)
            .reads_records(doused::bound::ROOFS, heights)
            .is_given(doused::bound::EXPOSED, &lookout.exposed);

        let opened = if had.is_some() {
            pass.writes_upon_records(doused::bound::OPENED_NOW, blank)
        } else {
            pass.writes_records(doused::bound::OPENED_NOW, blank)
        };

        graph.keep_records(opened, &roofs.opened);

        opened
    }
}
