use glam::{DVec2, DVec3, Vec3};
use laurus_scene::Standing;

const SHUTS_WITHIN: f64 = 0.03;
const MOST_STRIPS: usize = 32;
const STRIPS_BESIDE_A_SLANT: usize = 16;
const LEAST_STRIP: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mouth {
    pub middle: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub ahead: DVec3,
    pub half: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strip {
    pub from: f64,
    pub to: f64,
    pub wide: f64,
    pub aside: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outline(Vec<DVec2>);

fn turns_left(from: DVec2, over: DVec2, to: DVec2) -> bool {
    (over - from).perp_dot(to - from) > 0.0
}

impl Outline {
    fn around(points: impl IntoIterator<Item = DVec2>) -> Self {
        let mut points: Vec<DVec2> = points
            .into_iter()
            .flat_map(|point| {
                [
                    DVec2::new(-SHUTS_WITHIN, -SHUTS_WITHIN),
                    DVec2::new(SHUTS_WITHIN, -SHUTS_WITHIN),
                    DVec2::new(-SHUTS_WITHIN, SHUTS_WITHIN),
                    DVec2::splat(SHUTS_WITHIN),
                ]
                .map(|aside| point + aside)
            })
            .collect();

        points.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.y.total_cmp(&other.y)));

        let half_round = |points: &mut dyn Iterator<Item = DVec2>| {
            let mut round: Vec<DVec2> = Vec::new();

            for point in points {
                while let [.., from, over] = round[..]
                    && !turns_left(from, over, point)
                {
                    round.pop();
                }

                round.push(point);
            }

            round.pop();
            round
        };
        let mut around = half_round(&mut points.iter().copied());

        around.extend(half_round(&mut points.iter().rev().copied()));

        Self(around)
    }

    fn has_a_slant(&self) -> bool {
        let ends = self.0.iter().zip(self.0.iter().cycle().skip(1));

        ends.map(|(from, to)| (*to - *from).abs())
            .any(|along| along.min_element() > LEAST_STRIP)
    }

    fn across_at(&self, up: f64) -> Option<[f64; 2]> {
        let ends = self.0.iter().zip(self.0.iter().cycle().skip(1));

        ends.filter(|(from, to)| (from.y <= up) != (to.y <= up))
            .map(|(from, to)| from.x + (to.x - from.x) * (up - from.y) / (to.y - from.y))
            .fold(None, |across: Option<[f64; 2]>, at| {
                Some(across.map_or([at; 2], |[least, most]| [least.min(at), most.max(at)]))
            })
    }
}

impl Mouth {
    pub fn of(standing: &Standing, wide: f64, high: f64) -> Self {
        let scale = f64::from(standing.scale());
        let [right, up, ahead] =
            [Vec3::X, Vec3::Y, Vec3::NEG_Z].map(|axis| standing.toward(axis).as_dvec3());

        Self {
            middle: standing.at,
            right,
            up,
            ahead,
            half: DVec2::new(wide, high) * scale * 0.5,
        }
    }

    pub fn height_at(&self, up: f64) -> f64 {
        self.middle.y + self.up.y * up
    }

    pub fn shut_by(
        &self,
        points: impl Iterator<Item = DVec3>,
        [least, most]: [f64; 2],
    ) -> Option<Outline> {
        let mut nearest = [f64::INFINITY, f64::NEG_INFINITY];

        let seen: Vec<DVec2> = points
            .map(|point| {
                let from = point - self.middle;
                let along = from.dot(self.ahead);

                nearest = [nearest[0].min(along), nearest[1].max(along)];
                DVec2::new(from.dot(self.right), from.dot(self.up))
            })
            .collect();
        let is_in_the_way = nearest[0] < most && nearest[1] > least;

        is_in_the_way.then(|| Outline::around(seen))
    }

    fn evenly(&self, strips: usize) -> impl Iterator<Item = f64> {
        let high = self.half.y;

        (0..=strips).map(move |border| high * (2.0 * border as f64 / strips as f64 - 1.0))
    }

    fn borders(&self, shut_by: &[Outline]) -> Vec<f64> {
        let mut borders: Vec<f64> = shut_by
            .iter()
            .flat_map(|outline| &outline.0)
            .map(|corner| corner.y)
            .filter(|up| up.abs() < self.half.y)
            .chain([-self.half.y, self.half.y])
            .collect();

        if shut_by.iter().any(Outline::has_a_slant) {
            borders.extend(self.evenly(STRIPS_BESIDE_A_SLANT));
        }

        borders.sort_by(f64::total_cmp);
        borders.dedup_by(|one, other| (*one - *other).abs() < LEAST_STRIP);

        if borders.len() <= MOST_STRIPS + 1 {
            return borders;
        }

        self.evenly(MOST_STRIPS).collect()
    }

    fn free_at(&self, up: f64, shut_by: &[Outline]) -> (f64, f64) {
        let mut shut: Vec<[f64; 2]> = shut_by
            .iter()
            .filter_map(|outline| outline.across_at(up))
            .map(|across| across.map(|at| at.clamp(-self.half.x, self.half.x)))
            .collect();

        shut.sort_by(|[one, _], [other, _]| one.total_cmp(other));

        let (mut from, mut wide, mut weighed) = (-self.half.x, 0.0, 0.0);

        for [least, most] in shut.into_iter().chain([[self.half.x; 2]]) {
            if least > from {
                wide += least - from;
                weighed += (least * least - from * from) * 0.5;
            }

            from = most.max(from);
        }

        (wide, weighed)
    }

    pub fn strips(&self, shut_by: &[Outline], open: f64) -> Vec<Strip> {
        self.borders(shut_by)
            .windows(2)
            .filter_map(|border| {
                let [from, to] = [border[0], border[1]];

                let (wide, weighed) = self.free_at((from + to) * 0.5, shut_by);

                (wide * open > LEAST_STRIP).then_some(Strip {
                    from,
                    to,
                    wide: wide * open,
                    aside: weighed / wide,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};

    use super::{Mouth, Strip};

    const IN_THE_WAY: [f64; 2] = [-0.5, 0.5];

    fn a_door() -> Mouth {
        Mouth {
            middle: DVec3::new(0.0, 1.0, 0.0),
            right: DVec3::X,
            up: DVec3::Y,
            ahead: DVec3::NEG_Z,
            half: DVec2::new(0.5, 1.0),
        }
    }

    fn a_leaf(least: DVec3, most: DVec3) -> impl Iterator<Item = DVec3> {
        (0..8).map(move |corner| {
            DVec3::select(
                glam::BVec3::new(corner & 1 == 0, corner & 2 == 0, corner & 4 == 0),
                least,
                most,
            )
        })
    }

    fn square_metres(strips: &[Strip]) -> f64 {
        strips
            .iter()
            .map(|strip| strip.wide * (strip.to - strip.from))
            .sum()
    }

    fn left_open(leaf: impl Iterator<Item = DVec3>) -> Vec<Strip> {
        let door = a_door();
        let shut_by: Vec<_> = door.shut_by(leaf, IN_THE_WAY).into_iter().collect();

        door.strips(&shut_by, 1.0)
    }

    #[test]
    fn a_leaf_as_large_as_its_opening_shuts_it_though_it_fits_with_a_little_play() {
        let leaf = a_leaf(DVec3::new(-0.48, 0.02, -0.02), DVec3::new(0.48, 1.98, 0.02));

        assert_eq!(left_open(leaf), []);
    }

    #[test]
    fn a_sluice_drawn_up_leaves_its_foot_open_and_a_door_that_slides_its_side() {
        let drawn_up = left_open(a_leaf(
            DVec3::new(-0.6, 0.43, 0.1),
            DVec3::new(0.6, 2.5, 0.2),
        ));
        let slid = left_open(a_leaf(
            DVec3::new(-0.17, -0.1, 0.1),
            DVec3::new(1.0, 2.1, 0.2),
        ));

        assert_eq!(drawn_up.len(), 1, "{drawn_up:?}");
        assert!((square_metres(&drawn_up) - 0.4).abs() < 1e-9);
        assert!((drawn_up[0].from + 1.0).abs() < 1e-9, "{drawn_up:?}");
        assert!((square_metres(&slid) - 0.6).abs() < 1e-9, "{slid:?}");
        assert!((slid[0].aside + 0.35).abs() < 1e-9, "{slid:?}");
    }

    #[test]
    fn a_door_that_stands_open_or_was_carried_off_shuts_no_more_than_its_edge() {
        let swung = left_open(a_leaf(
            DVec3::new(-0.52, 0.0, 0.0),
            DVec3::new(-0.48, 2.0, 1.0),
        ));
        let carried_off = left_open(a_leaf(
            DVec3::new(-0.5, 0.0, 3.0),
            DVec3::new(0.5, 2.0, 3.1),
        ));

        assert!((square_metres(&swung) - 1.9).abs() < 1e-9, "{swung:?}");
        assert!((square_metres(&carried_off) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_leaf_that_hangs_askew_leaves_the_corners_it_does_not_reach() {
        let door = a_door();
        let askew = [
            DVec3::new(0.0, -0.1, 0.0),
            DVec3::new(1.2, 1.0, 0.0),
            DVec3::new(0.0, 2.1, 0.0),
            DVec3::new(-1.2, 1.0, 0.0),
        ];

        let shut_by: Vec<_> = door
            .shut_by(askew.into_iter(), IN_THE_WAY)
            .into_iter()
            .collect();
        let open = square_metres(&door.strips(&shut_by, 1.0));

        assert!((0.18..0.21).contains(&open), "{open}");
    }
}
