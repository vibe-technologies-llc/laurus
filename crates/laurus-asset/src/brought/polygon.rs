use glam::{Vec2, Vec3};

const MOST_CLIPPED: usize = 8192;

pub type Triangle = [u32; 3];

pub fn facing(places: &[Vec3]) -> Vec3 {
    let Some(first) = places.first() else {
        return Vec3::ZERO;
    };

    places
        .windows(2)
        .map(|pair| (pair[0] - first).cross(pair[1] - first))
        .sum()
}

fn seen_along(normal: Vec3, places: &[Vec3]) -> Vec<Vec2> {
    let (across, up) = normal.any_orthonormal_pair();

    places
        .iter()
        .map(|place| *place - places[0])
        .map(|place| Vec2::new(place.dot(across), place.dot(up)))
        .collect()
}

fn turn(from: Vec2, over: Vec2, to: Vec2) -> f32 {
    (over - from).perp_dot(to - over)
}

fn holds([a, b, c]: [Vec2; 3], point: Vec2) -> bool {
    point != a
        && point != b
        && point != c
        && turn(a, b, point) >= 0.0
        && turn(b, c, point) >= 0.0
        && turn(c, a, point) >= 0.0
}

fn fanned(corners: u32, triangles: &mut Vec<Triangle>) {
    triangles.extend((2..corners).map(|corner| [0, corner - 1, corner]));
}

struct Ring<'a> {
    points: &'a [Vec2],
    after: Vec<u32>,
    before: Vec<u32>,
    left: usize,
}

impl<'a> Ring<'a> {
    fn of(points: &'a [Vec2]) -> Self {
        let count = points.len() as u32;

        Self {
            points,
            after: (0..count).map(|corner| (corner + 1) % count).collect(),
            before: (0..count)
                .map(|corner| (corner + count - 1) % count)
                .collect(),
            left: points.len(),
        }
    }

    fn around(&self, corner: u32) -> Triangle {
        [
            self.before[corner as usize],
            corner,
            self.after[corner as usize],
        ]
    }

    fn turn_at(&self, corner: u32) -> f32 {
        let [from, over, to] = self.around(corner).map(|at| self.points[at as usize]);

        turn(from, over, to)
    }

    fn is_an_ear(&self, corner: u32, turning_in: &[u32]) -> bool {
        let triangle = self.around(corner).map(|at| self.points[at as usize]);

        self.turn_at(corner) > 0.0
            && !turning_in
                .iter()
                .any(|other| holds(triangle, self.points[*other as usize]))
    }

    fn clip(&mut self, corner: u32) -> Triangle {
        let [before, _, after] = self.around(corner);

        self.after[before as usize] = after;
        self.before[after as usize] = before;
        self.left -= 1;

        [before, corner, after]
    }

    fn clipped(mut self, triangles: &mut Vec<Triangle>) {
        let mut turning_in: Vec<u32> = (0..self.points.len() as u32)
            .filter(|corner| self.turn_at(*corner) <= 0.0)
            .collect();
        let mut at = 0;
        let mut passed_over = 0;

        while self.left > 3 {
            let is_ear = self.is_an_ear(at, &turning_in);

            if !is_ear && passed_over < self.left {
                at = self.after[at as usize];
                passed_over += 1;

                continue;
            }

            let triangle = self.clip(at);
            let [before, corner, after] = triangle;

            triangles.push(triangle);
            turning_in.retain(|other| {
                *other != corner
                    && (![before, after].contains(other) || self.turn_at(*other) <= 0.0)
            });
            passed_over = 0;
            at = self.after[after as usize];
        }

        triangles.push(self.around(at));
    }
}

fn cut_across(points: &[Vec2], triangles: &mut Vec<Triangle>) {
    let from_first = [[0, 1, 2], [0, 2, 3]];
    let from_second = [[1, 2, 3], [1, 3, 0]];

    let worst = |two: &[Triangle; 2]| {
        two.map(|[a, b, c]| turn(points[a as usize], points[b as usize], points[c as usize]))
            .into_iter()
            .fold(f32::INFINITY, f32::min)
    };
    let [first, second] = [worst(&from_first), worst(&from_second)];
    let is_shorter = points[0].distance_squared(points[2]) <= points[1].distance_squared(points[3]);

    let by_the_first = if first > 0.0 && second > 0.0 {
        is_shorter
    } else {
        first >= second
    };

    triangles.extend(if by_the_first {
        from_first
    } else {
        from_second
    });
}

pub fn cut(places: &[Vec3], triangles: &mut Vec<Triangle>) {
    let corners = places.len() as u32;

    if corners < 4 {
        return fanned(corners, triangles);
    }

    let Some(normal) = facing(places).try_normalize() else {
        return fanned(corners, triangles);
    };
    let points = seen_along(normal, places);

    if corners == 4 {
        return cut_across(&points, triangles);
    }

    let ring = Ring::of(&points);

    if places.len() > MOST_CLIPPED || (0..corners).all(|corner| ring.turn_at(corner) > 0.0) {
        return fanned(corners, triangles);
    }

    ring.clipped(triangles);
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec2, Vec3};

    use super::{Triangle, cut, turn};

    const LEANT: Vec3 = Vec3::new(0.3, -1.1, 0.7);

    fn leant(points: &[Vec2]) -> Vec<Vec3> {
        let turned = Quat::from_scaled_axis(LEANT);

        points
            .iter()
            .map(|point| turned * point.extend(0.0) + Vec3::splat(5.0))
            .collect()
    }

    fn area_of(points: &[Vec2]) -> f32 {
        let around = points.iter().zip(points.iter().cycle().skip(1));

        around.map(|(one, other)| one.perp_dot(*other)).sum::<f32>() * 0.5
    }

    fn covers(points: &[Vec2]) -> Vec<Triangle> {
        let mut triangles = Vec::new();

        cut(&leant(points), &mut triangles);

        let areas: Vec<f32> = triangles
            .iter()
            .map(|triangle| triangle.map(|corner| points[corner as usize]))
            .map(|[a, b, c]| turn(a, b, c) * 0.5)
            .collect();
        let whole = area_of(points);

        assert_eq!(triangles.len(), points.len() - 2);
        assert!(areas.iter().all(|area| *area > -1e-4), "{areas:?}");
        assert!(
            (areas.iter().sum::<f32>() - whole).abs() < whole * 1e-3,
            "{areas:?} of {whole}"
        );

        triangles
    }

    #[test]
    fn a_polygon_of_any_shape_is_cut_into_triangles_that_cover_it_once_and_no_more() {
        let at = |points: &[[f32; 2]]| points.iter().map(|at| Vec2::from(*at)).collect::<Vec<_>>();
        let dart = at(&[[0.0, 0.0], [2.0, 1.0], [0.0, 2.0], [0.5, 1.0]]);
        let comb = at(&[
            [0.0, 0.0],
            [5.0, 0.0],
            [5.0, 3.0],
            [4.0, 3.0],
            [4.0, 1.0],
            [3.0, 1.0],
            [3.0, 3.0],
            [2.0, 3.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [0.0, 3.0],
        ]);
        let with_a_hole = at(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
            [0.0, 0.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [3.0, 3.0],
            [3.0, 1.0],
            [1.0, 1.0],
        ]);
        let star: Vec<Vec2> = (0..400)
            .map(|spike| {
                let angle = spike as f32 / 400.0 * std::f32::consts::TAU;
                let far = [3.0, 1.0 + (spike % 7) as f32 * 0.2][spike % 2];

                Vec2::from_angle(angle) * far
            })
            .collect();

        for start in 0..4 {
            let mut turned = dart.clone();

            turned.rotate_left(start);
            covers(&turned);
        }

        covers(&comb);
        covers(&with_a_hole);
        covers(&star);
    }

    #[test]
    fn a_square_is_cut_across_its_shorter_way_and_what_has_no_face_ends_all_the_same() {
        let kite = [[0.0, 0.0], [1.0, -2.0], [2.0, 0.0], [1.0, 2.0]].map(Vec2::from);
        let mut flat = Vec::new();

        assert_eq!(covers(&kite), [[0, 1, 2], [0, 2, 3]]);

        cut(&[Vec3::ONE; 7], &mut flat);

        assert_eq!(flat.len(), 5);
    }
}
