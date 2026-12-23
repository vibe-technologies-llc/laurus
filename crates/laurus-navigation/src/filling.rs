use glam::{DVec2, DVec3};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub triangles: Vec<[DVec3; 3]>,
    pub filled_with: Vec<Vec<DVec2>>,
    pub is_filled: bool,
    pub is_climbed: bool,
    pub is_passed_from_below: bool,
    pub is_in_front: bool,
    pub is_loose: bool,
}

fn crossed_at(triangles: &[[DVec3; 3]], x: f64) -> Vec<DVec2> {
    let mut crossed = Vec::new();

    for corners in triangles {
        for (one, other) in
            [(0, 1), (1, 2), (2, 0)].map(|(one, other)| (corners[one], corners[other]))
        {
            let (before, after) = (one.x - x, other.x - x);

            if before == 0.0 {
                crossed.push(DVec2::new(one.z, one.y));
            }

            if before * after < 0.0 {
                let at = one.lerp(other, before / (before - after));

                crossed.push(DVec2::new(at.z, at.y));
            }
        }
    }

    crossed
}

fn hull_of(mut points: Vec<DVec2>) -> Vec<DVec2> {
    points.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.y.total_cmp(&other.y)));
    points.dedup_by(|one, other| one.distance_squared(*other) < 1e-18);

    if points.len() < 3 {
        return points;
    }

    let mut hull: Vec<DVec2> = Vec::with_capacity(points.len() * 2);

    for pass in [
        &points[..],
        &points.iter().rev().copied().collect::<Vec<_>>()[..],
    ] {
        let start = hull.len();

        for point in pass {
            while hull.len() >= start + 2 {
                let (before, last) = (hull[hull.len() - 2], hull[hull.len() - 1]);

                if (last - before).perp_dot(*point - before) > 0.0 {
                    break;
                }

                hull.pop();
            }

            hull.push(*point);
        }

        hull.pop();
    }

    hull
}

pub(crate) fn slices(shape: &Shape, across: f64, least: f64, most: f64) -> Vec<[DVec3; 3]> {
    let (low, high) = shape
        .triangles
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at.x), high.max(at.x))
        });

    let (low, high) = (low.max(least), high.min(most));

    if !shape.is_filled || low > high {
        return Vec::new();
    }

    let first = ((low - least) / across - 0.5).ceil().max(0.0) as u64;
    let last = ((high - least) / across - 0.5).floor().max(0.0) as u64;

    (first..=last)
        .map(|cell| least + (cell as f64 + 0.5) * across)
        .filter(|x| *x >= low && *x <= high)
        .flat_map(|x| {
            let hull = hull_of(crossed_at(&shape.triangles, x));
            let at = |point: DVec2| DVec3::new(x, point.y, point.x);

            (1..hull.len().saturating_sub(1))
                .map(|index| [at(hull[0]), at(hull[index]), at(hull[index + 1])])
                .collect::<Vec<_>>()
        })
        .collect()
}
