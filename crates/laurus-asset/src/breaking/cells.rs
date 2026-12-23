use std::cmp::Ordering;

use glam::DVec3;

const SPREAD_OF_WHAT_MAY_BE_NEAREST: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cornered {
    pub at: DVec3,
    pub shares: DVec3,
}

pub type Polygon = Vec<Cornered>;

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub through: DVec3,
    pub toward: DVec3,
}

pub struct Cells {
    pub sites: Vec<DVec3>,
    pub across: f64,
}

pub struct Face {
    pub between: [usize; 2],
    pub plane: Plane,
    pub outline: Polygon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keeps {
    Before,
    Beyond,
}

#[derive(Clone, Copy, Debug)]
struct Border {
    plane: Plane,
    keeps: Keeps,
}

#[derive(Clone, Debug, Default)]
pub struct Room(Vec<Border>);

fn in_order(one: DVec3, other: DVec3) -> Ordering {
    one.x
        .total_cmp(&other.x)
        .then(one.y.total_cmp(&other.y))
        .then(one.z.total_cmp(&other.z))
}

impl Cornered {
    pub const fn bare(at: DVec3) -> Self {
        Self {
            at,
            shares: DVec3::ZERO,
        }
    }
}

impl Plane {
    fn halfway(one: DVec3, other: DVec3) -> Self {
        Self {
            through: one.midpoint(other),
            toward: (other - one).normalize_or(DVec3::X),
        }
    }

    pub fn beyond(&self, at: DVec3) -> f64 {
        (at - self.through).dot(self.toward)
    }

    pub fn is_beyond(&self, at: DVec3) -> bool {
        self.beyond(at) >= 0.0
    }

    pub fn crossed_between(&self, one: &Cornered, other: &Cornered) -> Cornered {
        let [first, second] = match in_order(one.at, other.at) {
            Ordering::Greater => [other, one],
            _ => [one, other],
        };

        let from = self.beyond(first.at);
        let share = (from / (from - self.beyond(second.at))).clamp(0.0, 1.0);

        Cornered {
            at: first.at.lerp(second.at, share),
            shares: first.shares.lerp(second.shares, share),
        }
    }

    fn keeps(&self, at: DVec3, keeps: Keeps) -> bool {
        self.is_beyond(at) == (keeps == Keeps::Beyond)
    }

    fn cut(&self, polygon: &Polygon, keeps: Keeps) -> Polygon {
        let is_kept = |corner: &Cornered| self.keeps(corner.at, keeps);
        let mut kept = Polygon::with_capacity(polygon.len() + 1);

        for (index, corner) in polygon.iter().enumerate() {
            let next = &polygon[(index + 1) % polygon.len()];

            if is_kept(corner) {
                kept.push(*corner);
            }

            if is_kept(corner) != is_kept(next) {
                kept.push(self.crossed_between(corner, next));
            }
        }

        if kept.len() < 3 {
            kept.clear();
        }

        kept
    }
}

impl Room {
    pub fn within(&self, faces: &[Face], cell: usize) -> Self {
        let between = faces.iter().filter_map(|face| {
            let keeps = match face.between {
                [one, _] if one == cell => Keeps::Before,
                [_, other] if other == cell => Keeps::Beyond,
                _ => return None,
            };

            Some(Border {
                plane: face.plane,
                keeps,
            })
        });

        Self(self.0.iter().copied().chain(between).collect())
    }

    pub fn holds(&self, at: DVec3) -> bool {
        self.0
            .iter()
            .all(|border| border.plane.keeps(at, border.keeps))
    }

    pub fn left_of(&self, polygon: Polygon) -> Polygon {
        self.0.iter().fold(polygon, |left, border| {
            border.plane.cut(&left, border.keeps)
        })
    }
}

impl Cells {
    fn plane_of(&self, one: usize, other: usize) -> Plane {
        Plane::halfway(self.sites[one.min(other)], self.sites[one.max(other)])
    }

    fn cut_to(&self, polygon: Polygon, cell: usize, beside: usize) -> Polygon {
        let keeps = if cell < beside {
            Keeps::Before
        } else {
            Keeps::Beyond
        };

        self.plane_of(cell, beside).cut(&polygon, keeps)
    }

    pub fn within(
        &self,
        polygon: Polygon,
        cell: usize,
        besides: impl Iterator<Item = usize>,
    ) -> Polygon {
        let mut left = polygon;

        for beside in besides.filter(|beside| *beside != cell) {
            if left.is_empty() {
                break;
            }

            left = self.cut_to(left, cell, beside);
        }

        left
    }

    pub fn parts_of(&self, triangle: [DVec3; 3]) -> Vec<(usize, Polygon)> {
        let middle = triangle.iter().sum::<DVec3>() / 3.0;
        let round = triangle
            .iter()
            .map(|corner| corner.distance(middle))
            .fold(0.0, f64::max);

        let nearest = self
            .sites
            .iter()
            .map(|site| site.distance(middle))
            .fold(f64::INFINITY, f64::min);
        let near: Vec<usize> = (0..self.sites.len())
            .filter(|site| {
                self.sites[*site].distance(middle)
                    <= nearest + round * SPREAD_OF_WHAT_MAY_BE_NEAREST + self.across * f64::EPSILON
            })
            .collect();

        let whole: Polygon = triangle
            .into_iter()
            .zip(DVec3::AXES)
            .map(|(at, shares)| Cornered { at, shares })
            .collect();

        near.iter()
            .map(|cell| {
                (
                    *cell,
                    self.within(whole.clone(), *cell, near.iter().copied()),
                )
            })
            .filter(|(_, polygon)| !polygon.is_empty())
            .collect()
    }

    pub fn each_part_of(&self, polygon: &Polygon) -> Vec<(usize, Polygon)> {
        (0..self.sites.len())
            .map(|cell| {
                (
                    cell,
                    self.within(polygon.clone(), cell, 0..self.sites.len()),
                )
            })
            .filter(|(_, polygon)| !polygon.is_empty())
            .collect()
    }

    pub fn faces(&self) -> Vec<Face> {
        let mut faces = Vec::new();

        for one in 0..self.sites.len() {
            for other in one + 1..self.sites.len() {
                let plane = self.plane_of(one, other);
                let (right, up) = plane.toward.any_orthonormal_pair();

                let square = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                    .map(|[x, y]| {
                        Cornered::bare(plane.through + (right * x + up * y) * self.across)
                    })
                    .to_vec();

                let others = (0..self.sites.len()).filter(|cell| *cell != other);
                let outline = self.within(square, one, others);

                if !outline.is_empty() {
                    faces.push(Face {
                        between: [one, other],
                        plane,
                        outline,
                    });
                }
            }
        }

        faces
    }
}
