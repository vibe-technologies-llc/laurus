use super::Place;

const FEWEST_TRIANGLES: usize = 128;
const COSTS_TO_ENTER: f64 = 16.0;
const SLICES: usize = 32;
const MOST_CUTS_DEEP: u32 = 24;

#[derive(Clone, Copy)]
struct Around {
    least: Place,
    most: Place,
    triangles: usize,
}

struct Slicing {
    axis: usize,
    least: i32,
    reach: i64,
}

impl Around {
    const NOTHING: Self = Self {
        least: [i16::MAX; 3],
        most: [i16::MIN; 3],
        triangles: 0,
    };

    fn and(self, other: Self) -> Self {
        Self {
            least: [0, 1, 2].map(|axis| self.least[axis].min(other.least[axis])),
            most: [0, 1, 2].map(|axis| self.most[axis].max(other.most[axis])),
            triangles: self.triangles + other.triangles,
        }
    }

    fn one(places: &[Place], triangle: &[u32; 3]) -> Self {
        let corners = triangle.map(|corner| places[corner as usize]);
        let along = |axis: usize| corners.map(|place| place[axis]);

        Self {
            least: [0, 1, 2].map(|axis| along(axis).into_iter().fold(i16::MAX, i16::min)),
            most: [0, 1, 2].map(|axis| along(axis).into_iter().fold(i16::MIN, i16::max)),
            triangles: 1,
        }
    }

    fn all(places: &[Place], triangles: &[[u32; 3]]) -> Self {
        triangles.iter().fold(Self::NOTHING, |all, triangle| {
            all.and(Self::one(places, triangle))
        })
    }

    fn twice_the_middle(&self, axis: usize) -> i32 {
        i32::from(self.least[axis]) + i32::from(self.most[axis])
    }

    fn area(&self) -> f64 {
        let [x, y, z] = [0, 1, 2]
            .map(|axis| (f64::from(self.most[axis]) - f64::from(self.least[axis])).max(0.0));

        x * y + y * z + z * x
    }

    fn costs_a_ray(&self) -> f64 {
        COSTS_TO_ENTER + (self.triangles.max(1) as f64).log2()
    }
}

impl Slicing {
    fn of(around: &Around, axis: usize) -> Option<Self> {
        let least = i32::from(around.least[axis]) * 2;
        let reach = i64::from(i32::from(around.most[axis]) * 2 - least);

        (reach > 0).then_some(Self { axis, least, reach })
    }

    fn slice_of(&self, one: &Around) -> usize {
        let along = i64::from(one.twice_the_middle(self.axis) - self.least);

        ((along * SLICES as i64 / self.reach) as usize).min(SLICES - 1)
    }
}

fn best_cut(places: &[Place], triangles: &[[u32; 3]]) -> Option<(Slicing, usize)> {
    let whole = Around::all(places, triangles);
    let mut least = whole.area() * whole.costs_a_ray();
    let mut best = None;

    for axis in 0..3 {
        let Some(slicing) = Slicing::of(&whole, axis) else {
            continue;
        };
        let mut slices = [Around::NOTHING; SLICES];

        for triangle in triangles {
            let one = Around::one(places, triangle);
            let slice = &mut slices[slicing.slice_of(&one)];

            *slice = slice.and(one);
        }

        let mut above = [Around::NOTHING; SLICES];
        let mut gathered = Around::NOTHING;

        for (slice, above) in slices.iter().zip(&mut above).rev() {
            gathered = gathered.and(*slice);
            *above = gathered;
        }

        let mut under = Around::NOTHING;
        let mut cut = None;

        for at in 1..SLICES {
            under = under.and(slices[at - 1]);

            if under.triangles.min(above[at].triangles) < FEWEST_TRIANGLES {
                continue;
            }

            let costs =
                under.area() * under.costs_a_ray() + above[at].area() * above[at].costs_a_ray();

            if costs < least {
                least = costs;
                cut = Some(at);
            }
        }

        if let Some(at) = cut {
            best = Some((slicing, at));
        }
    }

    best
}

pub fn clumped(places: &[Place], triangles: Vec<[u32; 3]>) -> Vec<Vec<[u32; 3]>> {
    let mut whole = Vec::new();
    let mut waiting = vec![(triangles, 0)];

    while let Some((triangles, deep)) = waiting.pop() {
        let cut = if deep < MOST_CUTS_DEEP {
            best_cut(places, &triangles)
        } else {
            None
        };
        let Some((slicing, at)) = cut else {
            whole.push(triangles);
            continue;
        };

        let (under, above) = triangles
            .into_iter()
            .partition(|triangle| slicing.slice_of(&Around::one(places, triangle)) < at);

        waiting.extend([(above, deep + 1), (under, deep + 1)]);
    }

    whole
}
