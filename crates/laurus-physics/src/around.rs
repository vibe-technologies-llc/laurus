use glam::DVec3;
use rapier3d_f64::{
    parry::{bounding_volume::Aabb, shape::TypedShape},
    prelude::{ColliderHandle, QueryPipeline, Vector},
};

use crate::{
    form::vector,
    physics::{is_a_platform, wide},
    plane::within_the_plane,
};

const TRIES_TO_MEET: usize = 12;
const SIDES_OF_A_CYLINDER: u32 = 24;
const MET_WITHIN: f64 = 1e-6;
const LEAST_FACED_WITHIN_A_PLANE: f64 = 0.1;
const LEAST_RISE_OF_WHAT_A_PLATFORM_FACES: f64 = 0.5;
const SUNK_INTO_A_PLATFORM_AT_MOST: f64 = 1e-3;
const TOUCHED_WITHIN: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub low: DVec3,
    pub high: DVec3,
    pub round: f64,
}

#[derive(Clone, Copy, Debug)]
struct Obstacle {
    corners: [DVec3; 3],
    round: f64,
    least: DVec3,
    most: DVec3,
    solid: ColliderHandle,
    is_passed: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
pub struct Treads {
    pub from: Bar,
    pub stands_on: Option<ColliderHandle>,
    pub drops: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    pub solid: ColliderHandle,
    pub far: f64,
    pub facing: DVec3,
    pub at: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Apart {
    on_the_bar: DVec3,
    on_the_obstacle: DVec3,
}

#[derive(Default)]
pub struct Around {
    obstacles: Vec<Obstacle>,
    is_in_a_plane: bool,
}

impl Bar {
    pub fn upright(at: DVec3, half_its_height: f64, round: f64) -> Self {
        let reach = DVec3::Y * (half_its_height - round);

        Self {
            low: at - reach,
            high: at + reach,
            round,
        }
    }

    fn moved(&self, by: DVec3) -> Self {
        Self {
            low: self.low + by,
            high: self.high + by,
            round: self.round,
        }
    }

    fn least(&self) -> DVec3 {
        self.low.min(self.high) - self.round
    }

    fn most(&self) -> DVec3 {
        self.low.max(self.high) + self.round
    }
}

impl Apart {
    fn squared(&self) -> f64 {
        self.on_the_bar.distance_squared(self.on_the_obstacle)
    }

    fn nearer(self, other: Self) -> Self {
        if other.squared() < self.squared() {
            other
        } else {
            self
        }
    }
}

fn each_of(
    (points, triangles): (Vec<Vector>, Vec<[u32; 3]>),
    mut sees: impl FnMut([Vector; 3], f64),
) {
    for corners in triangles {
        sees(corners.map(|corner| points[corner as usize]), 0.0);
    }
}

fn facing_of([a, b, c]: [DVec3; 3]) -> DVec3 {
    (b - a).cross(c - a).normalize_or_zero()
}

fn nearest_on_a_triangle(point: DVec3, [a, b, c]: [DVec3; 3]) -> DVec3 {
    let (ab, ac, ap) = (b - a, c - a, point - a);

    let (d1, d2) = (ab.dot(ap), ac.dot(ap));

    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }

    let bp = point - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));

    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }

    let vc = d1 * d4 - d3 * d2;

    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }

    let cp = point - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));

    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }

    let vb = d5 * d2 - d1 * d6;

    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }

    let va = d3 * d6 - d5 * d4;

    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }

    let whole = va + vb + vc;

    a + ab * (vb / whole) + ac * (vc / whole)
}

fn between_lines([p, q]: [DVec3; 2], [a, b]: [DVec3; 2]) -> Apart {
    let (along, edge, from) = (q - p, b - a, p - a);

    let (long, wide, f) = (along.dot(along), edge.dot(edge), edge.dot(from));
    let (c, skew) = (along.dot(from), along.dot(edge));

    let spread = long * wide - skew * skew;

    let s = if spread > f64::EPSILON * long * wide {
        ((skew * f - c * wide) / spread).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = if wide > 0.0 {
        ((skew * s + f) / wide).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let s = if long > 0.0 {
        ((skew * t - c) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };

    Apart {
        on_the_bar: p + along * s,
        on_the_obstacle: a + edge * t,
    }
}

impl Obstacle {
    fn new(corners: [DVec3; 3], round: f64, solid: ColliderHandle) -> Self {
        let [a, b, c] = corners;

        Self {
            corners,
            round,
            least: a.min(b).min(c) - round,
            most: a.max(b).max(c) + round,
            solid,
            is_passed: None,
        }
    }

    fn of_a_platform(corners: [DVec3; 3], solid: ColliderHandle) -> Option<Self> {
        let faces_up = facing_of([corners[0], corners[1], corners[2]]).y;

        (faces_up >= LEAST_RISE_OF_WHAT_A_PLATFORM_FACES).then(|| Self {
            is_passed: Some(true),
            ..Self::new(corners, 0.0, solid)
        })
    }

    fn is_beside(&self, feet: DVec3, round: f64) -> bool {
        nearest_on_a_triangle(feet, self.corners).distance(feet) <= round + TOUCHED_WITHIN
    }

    fn is_trodden(&self, treads: &Treads, rose_by: f64) -> bool {
        let Bar { low, round, .. } = treads.from;

        if treads.drops && self.is_beside(low, round) {
            return false;
        }

        let facing = facing_of(self.corners);
        let above = (low - self.corners[0]).dot(facing);
        let nearest = low - nearest_on_a_triangle(low, self.corners);

        let is_rolled_off = || {
            treads.stands_on == Some(self.solid)
                && self.is_beside(low, round)
                && nearest.length() >= round - SUNK_INTO_A_PLATFORM_AT_MOST
                && nearest.y >= nearest.length() * LEAST_RISE_OF_WHAT_A_PLATFORM_FACES
        };

        above + rose_by * facing.y >= round - SUNK_INTO_A_PLATFORM_AT_MOST || is_rolled_off()
    }

    fn stops(&self, facing: DVec3) -> bool {
        match self.is_passed {
            None => true,
            Some(is_passed) => !is_passed && facing.y >= LEAST_RISE_OF_WHAT_A_PLATFORM_FACES,
        }
    }

    fn is_within(&self, least: DVec3, most: DVec3) -> bool {
        self.least.cmple(most).all() && self.most.cmpge(least).all()
    }

    fn pierced_by(&self, bar: &Bar) -> Option<DVec3> {
        let [a, b, c] = self.corners;

        let normal = (b - a).cross(c - a);
        let (above, below) = (normal.dot(bar.low - a), normal.dot(bar.high - a));

        if above * below > 0.0 || above == below {
            return None;
        }

        let at = bar.low.lerp(bar.high, above / (above - below));
        let inside = [[a, b], [b, c], [c, a]]
            .iter()
            .all(|[from, to]| (*to - *from).cross(at - *from).dot(normal) >= 0.0);

        inside.then_some(at)
    }

    fn apart_from(&self, bar: &Bar) -> Apart {
        let [a, b, c] = self.corners;
        let line = [bar.low, bar.high];
        let under = |end: DVec3| Apart {
            on_the_bar: end,
            on_the_obstacle: nearest_on_a_triangle(end, self.corners),
        };

        if let Some(at) = self.pierced_by(bar) {
            return Apart {
                on_the_bar: at,
                on_the_obstacle: at,
            };
        }

        under(bar.low)
            .nearer(under(bar.high))
            .nearer(between_lines(line, [a, b]))
            .nearer(between_lines(line, [b, c]))
            .nearer(between_lines(line, [c, a]))
    }

    fn faced_from(&self, other: DVec3) -> DVec3 {
        let [a, b, c] = self.corners;

        let normal = (b - a).cross(c - a).normalize_or(DVec3::Y);

        if normal.dot(other) < 0.0 {
            -normal
        } else {
            normal
        }
    }

    fn facing_of(&self, apart: &Apart, toward: DVec3) -> DVec3 {
        let between = apart.on_the_bar - apart.on_the_obstacle;
        let length = between.length();

        if length > f64::EPSILON {
            between / length
        } else {
            self.faced_from(-toward)
        }
    }

    fn is_closed_on(&self, bar: &Bar, toward: DVec3) -> bool {
        let facing = self.facing_of(&self.apart_from(bar), toward);

        -facing.dot(toward) > MET_WITHIN
    }

    fn met_by(
        &self,
        bar: &Bar,
        toward: DVec3,
        from: f64,
        farthest: f64,
        kept: f64,
    ) -> Option<Meeting> {
        let mut far = from;

        for _ in 0..TRIES_TO_MEET {
            let apart = self.apart_from(&bar.moved(toward * far));
            let length = (apart.on_the_bar - apart.on_the_obstacle).length();

            let facing = self.facing_of(&apart, toward);
            let closes_by = -facing.dot(toward);
            let left = length - self.round - bar.round - kept;

            if closes_by <= MET_WITHIN {
                return None;
            }

            if left <= MET_WITHIN {
                if far < 0.0 && !self.is_closed_on(bar, toward) {
                    return None;
                }

                return Some(Meeting {
                    solid: self.solid,
                    far,
                    facing,
                    at: apart.on_the_obstacle + facing * self.round,
                });
            }

            far += left / closes_by;

            if far > farthest {
                return None;
            }
        }

        None
    }
}

impl Around {
    pub fn within(
        queries: &QueryPipeline<'_>,
        [least, most]: [DVec3; 2],
        is_in_a_plane: bool,
    ) -> Self {
        let region = Aabb::new(vector(least), vector(most));
        let mut obstacles = Vec::new();

        for (solid, collider) in queries.intersect_aabb_conservative(region) {
            let pose = *collider.position();
            let is_a_platform = is_a_platform(collider.user_data);

            let mut sees = |corners: [Vector; 3], round: f64| {
                let corners = corners.map(|corner| wide(pose * corner));
                let obstacle = if is_a_platform {
                    Obstacle::of_a_platform(corners, solid)
                } else {
                    Some(Obstacle::new(corners, round, solid))
                };

                obstacles.extend(obstacle.filter(|obstacle| obstacle.is_within(least, most)));
            };

            match collider.shape().as_typed_shape() {
                TypedShape::TriMesh(mesh) => {
                    let within = region.transform_by(&pose.inverse());

                    for index in mesh.bvh().intersect_aabb(&within) {
                        let corners = mesh.indices()[index as usize];

                        sees(corners.map(|corner| mesh.vertices()[corner as usize]), 0.0);
                    }
                }

                TypedShape::HeightField(ground) => {
                    let within = region.transform_by(&pose.inverse());

                    ground.map_elements_in_local_aabb(&within, &mut |_, triangle| {
                        sees([triangle.a, triangle.b, triangle.c], 0.0);
                    });
                }

                TypedShape::Cuboid(cuboid) => each_of(cuboid.to_trimesh(), sees),
                TypedShape::ConvexPolyhedron(hull) => each_of(hull.to_trimesh(), sees),

                TypedShape::Cylinder(cylinder) => {
                    each_of(cylinder.to_trimesh(SIDES_OF_A_CYLINDER), sees);
                }

                TypedShape::Ball(ball) => sees([Vector::ZERO; 3], ball.radius),

                TypedShape::Capsule(capsule) => {
                    let [low, high] = [capsule.segment.a, capsule.segment.b];

                    sees([low, high, high], capsule.radius);
                }

                _ => {}
            }
        }

        Self {
            obstacles,
            is_in_a_plane,
        }
    }

    pub fn has_tops(&mut self, tops: impl IntoIterator<Item = ([DVec3; 3], ColliderHandle)>) {
        self.obstacles.extend(
            tops.into_iter()
                .filter_map(|(corners, solid)| Obstacle::of_a_platform(corners, solid)),
        );
    }

    pub fn treads(&mut self, treads: &Treads, rose_by: impl Fn(ColliderHandle) -> f64) {
        for obstacle in &mut self.obstacles {
            if obstacle.is_passed.is_some() {
                obstacle.is_passed =
                    Some(!obstacle.is_trodden(treads, rose_by(obstacle.solid).max(0.0)));
            }
        }
    }

    pub fn passes_every_platform(&mut self) {
        for obstacle in &mut self.obstacles {
            obstacle.is_passed = obstacle.is_passed.map(|_| true);
        }
    }

    pub fn is_among_platforms(&self, bar: &Bar) -> bool {
        self.obstacles
            .iter()
            .any(|obstacle| obstacle.is_passed.is_some() && obstacle.is_beside(bar.low, bar.round))
    }

    fn faced(&self, facing: DVec3) -> Option<DVec3> {
        if self.is_in_a_plane {
            let within = within_the_plane(facing);

            (within.length() > LEAST_FACED_WITHIN_A_PLANE).then(|| within.normalize())
        } else {
            Some(facing)
        }
    }

    pub fn met(
        &self,
        bar: &Bar,
        toward: DVec3,
        from: f64,
        farthest: f64,
        kept: f64,
    ) -> Option<Meeting> {
        let (start, end) = (bar.moved(toward * from), bar.moved(toward * farthest));

        let least = start.least().min(end.least()) - kept;
        let most = start.most().max(end.most()) + kept;
        let mut first: Option<Meeting> = None;

        for obstacle in &self.obstacles {
            if !obstacle.is_within(least, most) {
                continue;
            }

            let farthest = first.map_or(farthest, |first| first.far);

            if let Some(met) = obstacle.met_by(bar, toward, from, farthest, kept)
                && first.is_none_or(|first| met.far < first.far)
                && obstacle.stops(met.facing)
                && let Some(facing) = self.faced(met.facing)
            {
                first = Some(Meeting { facing, ..met });
            }
        }

        first
    }

    pub fn deepest(&self, bar: &Bar) -> Option<(DVec3, f64)> {
        let (least, most) = (bar.least(), bar.most());

        self.obstacles
            .iter()
            .filter(|obstacle| obstacle.is_within(least, most))
            .filter_map(|obstacle| {
                let apart = obstacle.apart_from(bar);
                let between = apart.on_the_bar - apart.on_the_obstacle;
                let length = between.length();
                let middle = bar.low.midpoint(bar.high);

                let facing = if length > f64::EPSILON {
                    between / length
                } else {
                    obstacle.faced_from(middle - obstacle.corners[0])
                };

                let depth = bar.round + obstacle.round - length;

                (depth > 0.0 && obstacle.stops(facing)).then_some((self.faced(facing)?, depth))
            })
            .max_by(|(_, one), (_, other)| one.total_cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use rapier3d_f64::prelude::ColliderHandle;

    use super::{Around, Bar, Obstacle};

    const KEPT: f64 = 0.01;

    fn around(corners: [[f64; 3]; 3]) -> Around {
        rounded(corners, 0.0)
    }

    fn rounded(corners: [[f64; 3]; 3], round: f64) -> Around {
        Around {
            obstacles: vec![Obstacle::new(
                corners.map(DVec3::from),
                round,
                ColliderHandle::invalid(),
            )],
            is_in_a_plane: false,
        }
    }

    fn met(around: &Around, from: [f64; 3], toward: [f64; 3]) -> Option<(f64, DVec3)> {
        let bar = Bar::upright(DVec3::from(from), 0.9, 0.25);

        around
            .met(&bar, DVec3::from(toward), 0.0, 10.0, KEPT)
            .map(|met| (met.far, met.facing))
    }

    fn nearly((far, facing): (f64, DVec3), wanted: f64, faces: [f64; 3]) -> bool {
        (far - wanted).abs() < 1e-5 && (facing - DVec3::from(faces)).length() < 1e-3
    }

    #[test]
    fn a_face_an_edge_and_a_corner_are_met_where_they_are() {
        let floor = around([[-5.0, 0.0, -5.0], [0.0, 0.0, 5.0], [5.0, 0.0, -5.0]]);
        let wall = around([[3.0, -5.0, -5.0], [3.0, -5.0, 5.0], [3.0, 5.0, 0.0]]);
        let edge = around([[3.0, 0.1, -5.0], [3.0, 0.1, 5.0], [9.0, 0.1, 0.0]]);
        let spike = around([[0.0, 0.0, 0.0], [0.1, -5.0, 0.0], [0.0, -5.0, 0.1]]);

        let on_the_floor = met(&floor, [0.0, 3.0, 0.0], [0.0, -1.0, 0.0]).expect("a floor");
        let at_the_wall = met(&wall, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).expect("a wall");
        let at_the_edge = met(&edge, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).expect("an edge");
        let on_the_spike = met(&spike, [0.0, 2.0, 0.0], [0.0, -1.0, 0.0]).expect("a spike");

        assert!(nearly(on_the_floor, 3.0 - 0.9 - KEPT, [0.0, 1.0, 0.0]));
        assert!(nearly(at_the_wall, 3.0 - 0.25 - KEPT, [-1.0, 0.0, 0.0]));
        assert!(nearly(at_the_edge, 3.0 - 0.25 - KEPT, [-1.0, 0.0, 0.0]));
        assert!(nearly(on_the_spike, 2.0 - 0.9 - KEPT, [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_ball_and_a_rod_are_met_at_their_round() {
        let ball = rounded([[3.0, 0.0, 0.0]; 3], 0.5);
        let rod = rounded([[3.0, 0.5, -4.0], [3.0, 0.5, 4.0], [3.0, 0.5, 4.0]], 0.5);

        let at_the_ball = met(&ball, [0.0; 3], [1.0, 0.0, 0.0]).expect("a ball");
        let at_the_rod = met(&rod, [0.0; 3], [1.0, 0.0, 0.0]).expect("a rod");
        let on_the_ball = met(&ball, [3.0, 4.0, 0.0], [0.0, -1.0, 0.0]).expect("a ball");

        assert!(nearly(at_the_ball, 2.25 - KEPT, [-1.0, 0.0, 0.0]));
        assert!(nearly(at_the_rod, 2.25 - KEPT, [-1.0, 0.0, 0.0]));
        assert!(nearly(on_the_ball, 4.0 - 0.9 - 0.5 - KEPT, [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_face_already_gone_past_is_not_met_behind_who_goes_on() {
        let side = around([[3.0, -5.0, 0.0], [0.0, 0.0, 0.0], [-3.0, -5.0, 0.0]]);
        let sunk = Bar::upright(DVec3::new(0.0, 0.9 + KEPT - 1e-4, -0.001), 0.9, 0.25);
        let short = Bar::upright(DVec3::new(0.0, 0.9 + KEPT - 1e-3, 0.02), 0.9, 0.25);

        let on = |bar: &Bar| side.met(bar, DVec3::NEG_Z, -0.02, 1.0, KEPT);

        assert!(on(&sunk).is_none());
        assert!(on(&short).is_some());
    }

    #[test]
    fn what_is_gone_along_or_away_from_is_not_met() {
        let floor = around([[-50.0, 0.0, -50.0], [0.0, 0.0, 50.0], [50.0, 0.0, -50.0]]);

        assert_eq!(met(&floor, [0.0, 0.9 + KEPT, 0.0], [1.0, 0.0, 0.0]), None);
        assert_eq!(met(&floor, [0.0, 0.9, 0.0], [0.0, 1.0, 0.0]), None);
        assert_eq!(met(&floor, [0.0, 20.0, 0.0], [0.0, -1.0, 0.0]), None);
    }

    #[test]
    fn how_deep_it_is_in_is_said_with_the_way_out() {
        let wall = around([[0.2, -5.0, -5.0], [0.2, -5.0, 5.0], [0.2, 5.0, 0.0]]);
        let bar = Bar::upright(DVec3::ZERO, 0.9, 0.25);

        let (facing, depth) = wall.deepest(&bar).expect("it is in the wall");

        assert!((depth - 0.05).abs() < 1e-9, "{depth}");
        assert!((facing - DVec3::NEG_X).length() < 1e-9, "{facing}");
        assert_eq!(wall.deepest(&Bar::upright(DVec3::NEG_X, 0.9, 0.25)), None);
    }
}
