use glam::{DVec2, DVec3, Vec3};

pub type Corners = [DVec3; 8];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boxed {
    pub corners: Corners,
    around: [DVec3; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caught {
    pub by: DVec3,
    pub at: DVec3,
}

type OffBy = (f64, Caught);

struct Flattened {
    across: [DVec3; 2],
}

fn around(corners: &Corners) -> [DVec3; 2] {
    [
        corners.iter().copied().fold(corners[0], DVec3::min),
        corners.iter().copied().fold(corners[0], DVec3::max),
    ]
}

fn edges() -> impl Iterator<Item = [usize; 2]> {
    (0..8).flat_map(|from| {
        (0..3)
            .filter(move |axis| from >> axis & 1 == 0)
            .map(move |axis| [from, from | 1 << axis])
    })
}

fn nearest_on([from, to]: [DVec2; 2], point: DVec2) -> Option<DVec2> {
    let along = to - from;
    let long = along.length_squared();

    (long > f64::EPSILON).then(|| from + along * ((point - from).dot(along) / long).clamp(0.0, 1.0))
}

impl Boxed {
    pub fn of(corners: Corners) -> Self {
        Self {
            around: around(&corners),
            corners,
        }
    }

    #[must_use]
    pub fn moved(&self, by: DVec3) -> Self {
        Self {
            corners: self.corners.map(|corner| corner + by),
            around: self.around.map(|corner| corner + by),
        }
    }

    fn is_within(&self, other: &Self, reach: f64) -> bool {
        let [least, most] = self.around;
        let [low, high] = other.around;

        (least - reach).cmple(high).all() && (most + reach).cmpge(low).all()
    }
}

impl Flattened {
    fn seen_along(facing: Vec3) -> Self {
        let (one, other) = facing.normalize_or(Vec3::Y).any_orthonormal_pair();

        Self {
            across: [one, other].map(|axis| axis.as_dvec3().normalize()),
        }
    }

    fn flat(&self, point: DVec3) -> DVec2 {
        DVec2::from(self.across.map(|axis| axis.dot(point)))
    }

    fn lifted(&self, by: DVec2) -> DVec3 {
        self.across[0] * by.x + self.across[1] * by.y
    }

    fn corner_by_corner(&self, one: &Boxed, other: &Boxed) -> Option<OffBy> {
        let theirs = other.corners.map(|corner| (corner, self.flat(corner)));

        one.corners
            .iter()
            .flat_map(|corner| {
                let from = self.flat(*corner);

                theirs.map(|(at, to)| {
                    let caught = Caught {
                        by: self.lifted(to - from),
                        at,
                    };

                    (from.distance(to), caught)
                })
            })
            .min_by(|(near, _), (far, _)| near.total_cmp(far))
    }

    fn corners_by_edges(
        &self,
        corners: &Boxed,
        edged: &Boxed,
        is_the_edge_that_goes: bool,
    ) -> Option<OffBy> {
        let flat = edged.corners.map(|corner| self.flat(corner));

        corners
            .corners
            .iter()
            .flat_map(|corner| {
                let from = self.flat(*corner);

                edges().filter_map(move |edge| {
                    let on = nearest_on(edge.map(|end| flat[end]), from)?;
                    let by = self.lifted(on - from);
                    let caught = if is_the_edge_that_goes {
                        Caught {
                            by: -by,
                            at: *corner,
                        }
                    } else {
                        Caught {
                            by,
                            at: *corner + by,
                        }
                    };

                    Some((from.distance(on), caught))
                })
            })
            .min_by(|(near, _), (far, _)| near.total_cmp(far))
    }
}

pub fn caught(dragged: &[Boxed], others: &[Boxed], facing: Vec3, reach: f64) -> Option<Caught> {
    let flattened = Flattened::seen_along(facing);
    let near: Vec<(&Boxed, &Boxed)> = dragged
        .iter()
        .flat_map(|one| {
            others
                .iter()
                .filter(move |other| one.is_within(other, reach))
                .map(move |other| (one, other))
        })
        .collect();
    let nearest = |found: &dyn Fn(&Boxed, &Boxed) -> Option<OffBy>| {
        near.iter()
            .filter_map(|(one, other)| found(one, other))
            .filter(|(off, _)| *off <= reach)
            .min_by(|(near, _), (far, _)| near.total_cmp(far))
            .map(|(_, caught)| caught)
    };

    nearest(&|one, other| flattened.corner_by_corner(one, other)).or_else(|| {
        nearest(&|one, other| {
            [
                flattened.corners_by_edges(one, other, false),
                flattened.corners_by_edges(other, one, true),
            ]
            .into_iter()
            .flatten()
            .min_by(|(near, _), (far, _)| near.total_cmp(far))
        })
    })
}

pub fn caught_along(
    (at, axis): (DVec3, Vec3),
    dragged: &Boxed,
    others: &[Boxed],
    reach: f64,
) -> Option<Caught> {
    let axis = axis.as_dvec3();

    others
        .iter()
        .filter(|other| dragged.is_within(other, reach))
        .flat_map(|other| other.corners)
        .map(|corner| ((corner - at).dot(axis), corner))
        .filter(|(off, _)| off.abs() <= reach)
        .min_by(|(near, _), (far, _)| near.abs().total_cmp(&far.abs()))
        .map(|(off, corner)| Caught {
            by: axis * off,
            at: corner,
        })
}

#[cfg(test)]
mod tests;
