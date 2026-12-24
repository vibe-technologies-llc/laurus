use rapier3d_f64::{
    parry::shape::ConvexPolyhedron,
    prelude::{SharedShape, Vector},
};

const MOST_LEFT_UNFELT: f64 = 0.02;
const SHARE_OF_THE_LONGEST_SIDE_LEFT_UNFELT: f64 = 0.02;
const SHARE_OF_THE_NARROWEST_SIDE_LEFT_UNFELT: f64 = 0.1;

fn left_unfelt(points: &[Vector]) -> f64 {
    let (least, most) = points.iter().fold(
        (Vector::INFINITY, Vector::NEG_INFINITY),
        |(least, most), point| (least.min(*point), most.max(*point)),
    );

    let sides = most - least;

    (sides.max_element() * SHARE_OF_THE_LONGEST_SIDE_LEFT_UNFELT)
        .min(sides.min_element() * SHARE_OF_THE_NARROWEST_SIDE_LEFT_UNFELT)
        .min(MOST_LEFT_UNFELT)
}

fn farthest(points: &[Vector], by: impl Fn(Vector) -> f64) -> Option<(Vector, f64)> {
    points
        .iter()
        .map(|point| (*point, by(*point)))
        .max_by(|(_, one), (_, other)| one.total_cmp(other))
}

fn four_far_apart(points: &[Vector], unfelt: f64) -> Option<Vec<Vector>> {
    let (first, _) = farthest(points, |point| point.x)?;
    let (second, _) = farthest(points, |point| point.distance(first))?;

    let along = (second - first).try_normalize()?;

    let (third, _) = farthest(points, |point| (point - first).cross(along).length())?;

    let across = along.cross(third - first).try_normalize()?;

    let (fourth, apart) = farthest(points, |point| (point - first).dot(across).abs())?;

    (apart > unfelt).then(|| vec![first, second, third, fourth])
}

fn stands_out_of(hull: &ConvexPolyhedron, point: Vector) -> f64 {
    hull.faces()
        .iter()
        .map(|facet| {
            let corner = hull.vertices_adj_to_face()[facet.first_vertex_or_edge as usize];

            facet.normal.dot(point - hull.points()[corner as usize])
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

fn within_what_is_felt(whole: &ConvexPolyhedron) -> Option<SharedShape> {
    let points = whole.points();
    let unfelt = left_unfelt(points);

    let mut kept = four_far_apart(points, unfelt)?;

    while kept.len() < points.len() {
        let felt = SharedShape::convex_hull(&kept)?;
        let hull = felt.as_convex_polyhedron()?;
        let (point, stands_out) = farthest(points, |point| stands_out_of(hull, point))?;

        if stands_out <= unfelt {
            return Some(felt);
        }

        kept.push(point);
    }

    None
}

pub fn hull_felt_around(points: &[Vector]) -> Option<SharedShape> {
    let whole = SharedShape::convex_hull(points)?;
    let felt = whole.as_convex_polyhedron().and_then(within_what_is_felt);

    Some(felt.unwrap_or(whole))
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use rapier3d_f64::prelude::Vector;

    use super::{MOST_LEFT_UNFELT, hull_felt_around, stands_out_of};

    fn a_board_whose_corners_are_rounded() -> Vec<Vector> {
        const CORNERS: [[f64; 2]; 4] = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];
        const HALF: Vector = Vector::new(0.4, 0.3, 0.02);
        const ROUNDED_BY: f64 = 0.004;

        CORNERS
            .iter()
            .flat_map(|[right, up]| {
                (0..8).flat_map(move |step| {
                    let (sin, cos) = (f64::from(step) / 8.0 * TAU).sin_cos();

                    [-HALF.z, HALF.z].map(|deep| {
                        Vector::new(
                            right * HALF.x + cos * ROUNDED_BY,
                            up * HALF.y + sin * ROUNDED_BY,
                            deep,
                        )
                    })
                })
            })
            .collect()
    }

    #[test]
    fn a_hull_felt_has_fewer_corners_and_nothing_stands_far_out_of_it() {
        let points = a_board_whose_corners_are_rounded();

        let felt = hull_felt_around(&points).expect("a hull");
        let hull = felt.as_convex_polyhedron().expect("a hull");

        let stands_out = points
            .iter()
            .map(|point| stands_out_of(hull, *point))
            .fold(0.0, f64::max);

        assert!(hull.points().len() <= 12, "{}", hull.points().len());
        assert!(stands_out <= MOST_LEFT_UNFELT / 5.0, "{stands_out}");
    }

    #[test]
    fn every_corner_felt_is_one_that_was_given() {
        let points = a_board_whose_corners_are_rounded();

        let felt = hull_felt_around(&points).expect("a hull");
        let hull = felt.as_convex_polyhedron().expect("a hull");

        assert!(hull.points().iter().all(|corner| points.contains(corner)));
    }

    #[test]
    fn what_has_no_depth_is_left_as_it_is_and_nothing_is_no_hull() {
        let flat = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .map(|[right, up]| Vector::new(right, up, 0.0));

        assert!(hull_felt_around(&[]).is_none());
        assert!(hull_felt_around(&flat).is_some());
    }
}
