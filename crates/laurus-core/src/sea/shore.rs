use std::{cmp::Ordering, collections::BinaryHeap, fmt::Debug};

use glam::{DVec2, DVec3};

use super::smoothly;

const FINEST: f64 = 0.5;
const MOST_ACROSS: f64 = 512.0;
const COARSEST: f64 = 6.0;
const PULLS_DOWN: f32 = 9.81;
const DEEPEST: f64 = 60.0;
const LAND_LIES_AT: f32 = -2.0;
const SHALLOWEST: f32 = 0.05;
const FASTEST: f32 = 6.0;
const LONGEST_ON_THE_WAY: f32 = 240.0;
const NEAR_WITHIN: f32 = 8.0;
const SQUARE_METRES_OF_LAND: f64 = 30.0;
const SQUARE_METRES_WAVES_NEED: f64 = 900.0;
const SMOOTHED: usize = 3;
const NOWHERE: usize = usize::MAX;
const BESIDE: [[isize; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shored {
    pub arrives: f32,
    pub deep: f32,
    pub near: f32,
    pub leans: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shore {
    pub from: DVec2,
    pub apart: f64,
    pub across: usize,
    pub along: usize,
    pub places: Vec<Shored>,
}

pub trait Shoals: Debug + Send + Sync {
    fn shored_at(&self, from_the_middle: DVec2) -> Shored;
}

struct WorkedOut {
    places: Vec<Shored>,
    is_land: Vec<bool>,
}

#[derive(Clone, Copy)]
struct Crossed {
    height: f32,
    is_a_floor: bool,
}

pub struct Soundings {
    from: DVec2,
    apart: f64,
    across: usize,
    along: usize,
    above: Vec<Crossed>,
    below: Vec<Crossed>,
    stands: Vec<bool>,
}

struct Next {
    at: usize,
    arrives: f32,
}

pub fn goes_as_fast_as(deep: f32) -> f32 {
    (PULLS_DOWN * deep.max(SHALLOWEST)).sqrt().min(FASTEST)
}

impl PartialEq for Next {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Next {}

impl PartialOrd for Next {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Next {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .arrives
            .total_cmp(&self.arrives)
            .then(other.at.cmp(&self.at))
    }
}

impl Soundings {
    fn apart_over(half: DVec2) -> f64 {
        FINEST.max(2.0 * half.max_element() / MOST_ACROSS)
    }

    pub fn are_too_far_apart_over(half: DVec2) -> bool {
        Self::apart_over(half) > COARSEST
    }

    pub fn over(half: DVec2) -> Option<Self> {
        Self::as_fine_as(half, Self::apart_over(half))
    }

    pub fn as_fine_as(half: DVec2, apart: f64) -> Option<Self> {
        if !(half.min_element() > 0.0 && half.is_finite() && apart <= COARSEST) {
            return None;
        }

        let [across, along] = (half * 2.0)
            .to_array()
            .map(|side| (side / apart).ceil() as usize + 1);

        let many = across * along;

        Some(Self {
            from: -DVec2::new(across as f64 - 1.0, along as f64 - 1.0) * 0.5 * apart,
            apart,
            across,
            along,
            above: vec![
                Crossed {
                    height: f32::INFINITY,
                    is_a_floor: false,
                };
                many
            ],
            below: vec![
                Crossed {
                    height: f32::NEG_INFINITY,
                    is_a_floor: true,
                };
                many
            ],
            stands: vec![false; many],
        })
    }

    pub const fn deepest() -> f64 {
        DEEPEST
    }

    fn cells(
        &self,
        along: impl Iterator<Item = f64> + Clone,
        from: f64,
        count: usize,
    ) -> [usize; 2] {
        let [least, most] = [
            along.clone().fold(f64::INFINITY, f64::min),
            along.fold(f64::NEG_INFINITY, f64::max),
        ];

        [
            ((least - from) / self.apart).ceil().max(0.0) as usize,
            (((most - from) / self.apart).floor() + 1.0).clamp(0.0, count as f64) as usize,
        ]
    }

    pub fn meets(&mut self, corners: [DVec3; 3], is_ground: bool) {
        if corners.iter().any(|corner| !corner.is_finite()) {
            return;
        }

        self.stands_where_it_comes_through(&corners);

        let [a, b, c] = corners;

        let normal = (b - a).cross(c - a);

        if normal.y.abs() <= f64::EPSILON * normal.length() {
            return;
        }

        let is_a_floor = is_ground || normal.y > 0.0;
        let [left, right] = self.cells(corners.iter().map(|at| at.x), self.from.x, self.across);
        let [near, far] = self.cells(corners.iter().map(|at| at.z), self.from.y, self.along);
        let way = normal.y.signum();
        let is_within = |at: DVec2| {
            [(a, b), (b, c), (c, a)].into_iter().all(|(one, other)| {
                let side = DVec2::new(other.x - one.x, other.z - one.z);

                side.perp_dot(at - DVec2::new(one.x, one.z)) * way <= 0.0
            })
        };

        for down in near..far {
            for over in left..right {
                let at = self.from + DVec2::new(over as f64, down as f64) * self.apart;

                if !is_within(at) {
                    continue;
                }

                let height = a.y - (normal.x * (at.x - a.x) + normal.z * (at.y - a.z)) / normal.y;
                let crossed = Crossed {
                    height: height as f32,
                    is_a_floor,
                };
                let place = down * self.across + over;

                if height > 0.0 && crossed.height < self.above[place].height {
                    self.above[place] = crossed;
                } else if height <= 0.0 && crossed.height > self.below[place].height {
                    self.below[place] = crossed;
                }
            }
        }
    }

    fn stands_where_it_comes_through(&mut self, corners: &[DVec3; 3]) {
        let [a, b, c] = *corners;

        let through: Vec<DVec2> = [(a, b), (b, c), (c, a)]
            .into_iter()
            .filter(|(one, other)| (one.y > 0.0) != (other.y > 0.0))
            .map(|(one, other)| one.lerp(other, one.y / (one.y - other.y)))
            .map(|at| DVec2::new(at.x, at.z))
            .collect();
        let [from, to] = through[..] else {
            return;
        };

        let steps = ((to - from).length() / self.apart).ceil().max(1.0);

        if steps > MOST_ACROSS * 4.0 {
            return;
        }

        for step in 0..=steps as usize {
            let at = (from.lerp(to, step as f64 / steps) - self.from) / self.apart;
            let at = at.round();

            if at.x >= 0.0 && at.y >= 0.0 && at.x < self.across as f64 && at.y < self.along as f64 {
                self.stands[at.y as usize * self.across + at.x as usize] = true;
            }
        }
    }

    fn deep(&self, place: usize) -> f32 {
        let (above, below) = (&self.above[place], &self.below[place]);

        let is_dry = (above.height.is_finite() && above.is_a_floor)
            || (below.height.is_finite() && !below.is_a_floor);

        match (is_dry, above.is_a_floor && above.height.is_finite()) {
            (true, true) => (-above.height).max(LAND_LIES_AT),
            (true, false) => LAND_LIES_AT,
            (false, _) => (-below.height).min(DEEPEST as f32),
        }
    }

    pub fn is_dry_at(&self, at: DVec2) -> bool {
        let on = ((at - self.from) / self.apart).round();

        if on.min_element() < 0.0 {
            return false;
        }

        let [over, down] = [on.x as usize, on.y as usize];

        if over >= self.across || down >= self.along {
            return false;
        }

        let place = down * self.across + over;

        self.stands[place] || self.deep(place) < 0.0
    }

    fn beside(&self, place: usize) -> impl Iterator<Item = usize> + use<> {
        let (across, along) = (self.across, self.along);

        BESIDE.into_iter().filter_map(move |[x, z]| {
            let over = (place % across).checked_add_signed(x)?;
            let down = (place / across).checked_add_signed(z)?;

            (over < across && down < along).then_some(down * across + over)
        })
    }

    fn at_least(&self, square_metres: f64, of: &[bool]) -> Vec<bool> {
        let least = square_metres / (self.apart * self.apart);
        let mut piece_of = vec![NOWHERE; of.len()];
        let mut is_large = vec![false; of.len()];
        let mut piece = Vec::new();

        for first in 0..of.len() {
            if !of[first] || piece_of[first] != NOWHERE {
                continue;
            }

            piece.clear();
            piece.push(first);
            piece_of[first] = first;

            let mut looked_at = 0;

            while let Some(place) = piece.get(looked_at).copied() {
                looked_at += 1;

                for beside in self.beside(place) {
                    if of[beside] && piece_of[beside] == NOWHERE {
                        piece_of[beside] = first;
                        piece.push(beside);
                    }
                }
            }

            if piece.len() as f64 >= least {
                for place in &piece {
                    is_large[*place] = true;
                }
            }
        }

        is_large
    }

    fn marched(&self, from: &[bool], slowness: impl Fn(usize) -> f32, most: f32) -> Vec<f32> {
        let mut arrives = vec![most; from.len()];
        let mut is_done = vec![false; from.len()];
        let mut coming = BinaryHeap::new();

        for (at, _) in from.iter().enumerate().filter(|(_, begins)| **begins) {
            arrives[at] = 0.0;
            coming.push(Next { at, arrives: 0.0 });
        }

        while let Some(Next { at, .. }) = coming.pop() {
            if is_done[at] {
                continue;
            }

            is_done[at] = true;

            for beside in self.beside(at) {
                if is_done[beside] {
                    continue;
                }

                let takes = slowness(beside) * self.apart as f32;
                let found = self.arrives_from_beside(&arrives, &is_done, beside, takes);

                if found < arrives[beside] {
                    arrives[beside] = found;
                    coming.push(Next {
                        at: beside,
                        arrives: found,
                    });
                }
            }
        }

        arrives
    }

    fn arrives_from_beside(
        &self,
        arrives: &[f32],
        is_done: &[bool],
        place: usize,
        takes: f32,
    ) -> f32 {
        let mut soonest = [f32::INFINITY; 2];

        for beside in self.beside(place).filter(|beside| is_done[*beside]) {
            let is_aside = beside / self.across == place / self.across;
            let one = &mut soonest[usize::from(is_aside)];

            *one = one.min(arrives[beside]);
        }

        let [first, second] = soonest;

        let (sooner, later) = (first.min(second), first.max(second));

        let apart = later - sooner;

        if apart >= takes {
            sooner + takes
        } else {
            0.5 * (sooner + later + (2.0 * takes * takes - apart * apart).max(0.0).sqrt())
        }
    }

    fn smoothed(&self, of: &[f32]) -> Vec<f32> {
        let clamped = |over: usize, down: usize, x: isize, z: isize| {
            let over = over.saturating_add_signed(x).min(self.across - 1);
            let down = down.saturating_add_signed(z).min(self.along - 1);

            of[down * self.across + over]
        };

        (0..of.len())
            .map(|place| {
                let (over, down) = (place % self.across, place / self.across);

                let row = |z: isize| {
                    0.25 * clamped(over, down, -1, z)
                        + 0.5 * clamped(over, down, 0, z)
                        + 0.25 * clamped(over, down, 1, z)
                };

                0.25 * row(-1) + 0.5 * row(0) + 0.25 * row(1)
            })
            .collect()
    }

    pub fn shore(&self) -> Option<Shore> {
        Some(Shore {
            from: self.from,
            apart: self.apart,
            across: self.across,
            along: self.along,
            places: self.worked_out()?.places,
        })
    }

    pub(super) fn shore_near_land(&self, eased: [f32; 2], margin: f64) -> Option<Shore> {
        let WorkedOut { places, is_land } = self.worked_out()?;
        let away = self.marched(&is_land, |_| 1.0, f32::INFINITY);
        let left_out = (margin / self.apart).round() as usize;

        let [across, along] = [self.across, self.along].map(|many| many - 2 * left_out);
        let [from, over] = eased.map(f64::from);

        let places = (0..across * along)
            .map(|place| {
                let place = (place / across + left_out) * self.across + place % across + left_out;
                let shored = places[place];
                let is_open = smoothly(from, over, f64::from(away[place])) as f32;

                Shored {
                    deep: shored.deep + (DEEPEST as f32 - shored.deep) * is_open,
                    ..shored
                }
            })
            .collect();

        Some(Shore {
            from: self.from + left_out as f64 * self.apart,
            apart: self.apart,
            across,
            along,
            places,
        })
    }

    pub(super) fn is_wet_anywhere(&self) -> bool {
        (0..self.above.len()).any(|place| self.deep(place) >= 0.0)
    }

    fn worked_out(&self) -> Option<WorkedOut> {
        let deep: Vec<f32> = (0..self.above.len()).map(|at| self.deep(at)).collect();
        let is_dry: Vec<bool> = deep
            .iter()
            .zip(&self.stands)
            .map(|(deep, stands)| *deep < 0.0 || *stands)
            .collect();
        let is_wet: Vec<bool> = is_dry.iter().map(|is_dry| !is_dry).collect();
        let is_land = self.at_least(SQUARE_METRES_OF_LAND, &is_dry);
        let is_a_puddle: Vec<bool> = self
            .at_least(SQUARE_METRES_WAVES_NEED, &is_wet)
            .into_iter()
            .zip(&is_wet)
            .map(|(is_large, is_wet)| *is_wet && !is_large)
            .collect();

        if !is_dry.contains(&true) {
            return None;
        }

        let near = self.marched(&is_dry, |_| 1.0, f32::INFINITY);
        let mut arrives = self.marched(
            &is_land,
            |place| goes_as_fast_as(deep[place]).recip(),
            LONGEST_ON_THE_WAY,
        );

        for _ in 0..SMOOTHED {
            arrives = self.smoothed(&arrives);
        }

        let slope = |place: usize, step: usize, at: usize, count: usize| {
            let before = if at > 0 { place - step } else { place };
            let after = if at + 1 < count { place + step } else { place };

            let between = (after - before) / step;

            (arrives[after] - arrives[before]) / (between.max(1) as f32 * self.apart as f32)
        };
        let places = (0..deep.len())
            .map(|place| Shored {
                arrives: arrives[place],
                deep: deep[place],
                near: near[place].min(NEAR_WITHIN),
                leans: if is_a_puddle[place] {
                    [0.0; 2]
                } else {
                    [
                        slope(place, 1, place % self.across, self.across),
                        slope(place, self.across, place / self.across, self.along),
                    ]
                },
            })
            .collect();

        Some(WorkedOut { places, is_land })
    }
}

impl Shored {
    pub const LAND: Self = Self {
        arrives: 0.0,
        deep: LAND_LIES_AT,
        near: 0.0,
        leans: [0.0; 2],
    };
    pub const OPEN: Self = Self {
        arrives: 0.0,
        deep: DEEPEST as f32,
        near: NEAR_WITHIN,
        leans: [0.0; 2],
    };

    fn weighed(self, share: f32) -> Self {
        Self {
            arrives: self.arrives * share,
            deep: self.deep * share,
            near: self.near * share,
            leans: self.leans.map(|lean| lean * share),
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            arrives: self.arrives + other.arrives,
            deep: self.deep + other.deep,
            near: self.near + other.near,
            leans: [
                self.leans[0] + other.leans[0],
                self.leans[1] + other.leans[1],
            ],
        }
    }
}

impl Shore {
    pub fn at(&self, from_the_middle: DVec2) -> Shored {
        let last = DVec2::new(self.across as f64 - 1.0, self.along as f64 - 1.0);
        let at = ((from_the_middle - self.from) / self.apart).clamp(DVec2::ZERO, last);

        let low = at.floor().min(last - 1.0).max(DVec2::ZERO);
        let share = (at - low).as_vec2();
        let first = low.y as usize * self.across + low.x as usize;
        let place = |x: usize, z: usize| {
            self.places[(first + z * self.across + x).min(self.places.len() - 1)]
        };

        [
            (place(0, 0), (1.0 - share.x) * (1.0 - share.y)),
            (place(1, 0), share.x * (1.0 - share.y)),
            (place(0, 1), (1.0 - share.x) * share.y),
            (place(1, 1), share.x * share.y),
        ]
        .into_iter()
        .map(|(place, weighs)| place.weighed(weighs))
        .fold(Shored::default(), Shored::and)
    }
}

impl Shoals for Shore {
    fn shored_at(&self, from_the_middle: DVec2) -> Shored {
        self.at(from_the_middle)
    }
}
