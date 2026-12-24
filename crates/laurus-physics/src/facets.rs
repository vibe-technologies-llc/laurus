use rapier3d_f64::{
    parry::{
        query::{
            ClosestPoints, Contact, ContactManifold, ContactManifoldsWorkspace,
            DefaultQueryDispatcher, NonlinearRigidMotion, PersistentQueryDispatcher,
            QueryDispatcher, ShapeCastHit, ShapeCastOptions, ShapeDistance, ShapeIntersection,
            TrackedContact, Unsupported,
            details::{
                NormalConstraints, contact_manifolds_heightfield_shape_shapes,
                contact_manifolds_trimesh_shape_shapes,
            },
        },
        shape::{ConvexPolyhedron, PackedFeatureId, PolygonalFeature, Shape, ShapeType},
    },
    prelude::{Pose, Vector},
};

const LEAST_COSINE_A_FACET_FACES_BY: f64 = 0.1;
const LEAST_COSINE_A_CONTACT_TURNS_BY: f64 = 0.999_85;
const LEAST_CORNERS_OF_A_FACET: usize = 3;
const MOST_CORNERS_PARRY_LOOKS_AT: usize = 4;
const METRES_A_CONTACT_STAYS_WITHIN: f64 = 1e-3;
const TIMES_THE_DEEPEST_A_CORNER_MAY_LIE: f64 = 5.0;
const LEAST_DEPTH_JUDGED: f64 = 1e-3;
const DEPTH_NEVER_MISSED: f64 = 1e-4;

#[derive(Clone, Copy, Debug)]
pub(crate) struct WholeFacets;

struct Facet {
    is: PackedFeatureId,
    corners: Vec<Vector>,
    faces: Vector,
}

impl Facet {
    fn of(shape: &dyn Shape, posed: &Pose, towards: Vector, near: Vector) -> Option<Self> {
        let towards_in_its_own = posed.rotation.inverse() * towards;

        let its_own = match shape.as_convex_polyhedron() {
            Some(hull) => Self::of_a_hull(hull, towards_in_its_own),
            None => Self::of_a_plain_shape(
                shape,
                towards_in_its_own,
                posed.inverse_transform_point(near),
            ),
        }?;
        let faces = posed.rotation * its_own.faces;

        (faces.dot(towards) > LEAST_COSINE_A_FACET_FACES_BY).then(|| Self {
            is: its_own.is,
            corners: its_own
                .corners
                .iter()
                .map(|corner| posed.transform_point(*corner))
                .collect(),
            faces,
        })
    }

    fn of_a_hull(hull: &ConvexPolyhedron, towards: Vector) -> Option<Self> {
        let (nth, facet) = hull
            .faces()
            .iter()
            .enumerate()
            .max_by(|(_, one), (_, other)| {
                one.normal
                    .dot(towards)
                    .total_cmp(&other.normal.dot(towards))
            })?;

        let first = facet.first_vertex_or_edge as usize;
        let corners = first..first + facet.num_vertices_or_edges as usize;

        Some(Self {
            is: PackedFeatureId::face(nth as u32),
            corners: hull.vertices_adj_to_face()[corners]
                .iter()
                .map(|corner| hull.points()[*corner as usize])
                .collect(),
            faces: facet.normal,
        })
    }

    fn of_a_plain_shape(shape: &dyn Shape, towards: Vector, near: Vector) -> Option<Self> {
        let (plain, rounded_by) = shape.as_polygonal_feature_map()?;
        let mut feature = PolygonalFeature::default();

        plain.local_support_feature_toward(towards, near, &mut feature);

        let mut corners = feature.vertices[..feature.num_vertices].to_vec();

        if rounded_by > 0.0 || corners.len() < LEAST_CORNERS_OF_A_FACET {
            return None;
        }

        let faces = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .try_normalize()?;

        if faces.dot(towards) >= 0.0 {
            return Some(Self {
                is: feature.fid,
                corners,
                faces,
            });
        }

        corners.reverse();

        Some(Self {
            is: feature.fid,
            corners,
            faces: -faces,
        })
    }

    fn sides(&self) -> impl Iterator<Item = (Vector, Vector)> {
        let next = self.corners.iter().cycle().skip(1);

        self.corners.iter().copied().zip(next.copied())
    }

    fn within(&self, other: &Self, along: Vector) -> Vec<Vector> {
        other
            .sides()
            .fold(self.corners.clone(), |corners, (from, to)| {
                let outwards = (to - from).cross(along);

                cut(&corners, |corner| (corner - from).dot(outwards))
            })
    }

    fn above(&self, at: Vector, along: Vector) -> f64 {
        (at - self.corners[0]).dot(self.faces) / along.dot(self.faces)
    }
}

fn cut(corners: &[Vector], beyond: impl Fn(Vector) -> f64) -> Vec<Vector> {
    let next = corners.iter().cycle().skip(1);

    corners
        .iter()
        .zip(next)
        .flat_map(|(corner, next)| {
            let (here, there) = (beyond(*corner), beyond(*next));

            let crosses = here * there < 0.0;

            [
                (here <= 0.0).then_some(*corner),
                crosses.then(|| corner.lerp(*next, here / (here - there))),
            ]
        })
        .flatten()
        .collect()
}

fn squared_between<C>(before: &TrackedContact<C>, now: &TrackedContact<C>) -> f64 {
    let ours = before.local_p1.distance_squared(now.local_p1);
    let theirs = before.local_p2.distance_squared(now.local_p2);

    ours.min(theirs)
}

fn goes_on_from<C: Copy>(before: &mut Vec<TrackedContact<C>>, met: &mut TrackedContact<C>) {
    let within = METRES_A_CONTACT_STAYS_WITHIN * METRES_A_CONTACT_STAYS_WITHIN;
    let nearest = before
        .iter()
        .enumerate()
        .filter(|(_, before)| (before.fid1, before.fid2) == (met.fid1, met.fid2))
        .map(|(nth, before)| (nth, squared_between(before, met)))
        .filter(|(_, squared)| *squared < within)
        .min_by(|(_, one), (_, other)| one.total_cmp(other));

    if let Some((nth, _)) = nearest {
        met.data = before.swap_remove(nth).data;
    }
}

fn is_met_by_whole_facets<M, C: Default + Copy>(
    manifold: &mut ContactManifold<M, C>,
    mut before: Vec<TrackedContact<C>>,
    [ours, theirs]: [&dyn Shape; 2],
    placed: &Pose,
    foreseen: f64,
) {
    let along = manifold.local_n1;

    let Some(deepest) = manifold
        .points
        .iter()
        .min_by(|one, other| one.dist.total_cmp(&other.dist))
        .copied()
    else {
        return;
    };
    let (Some(ours), Some(theirs)) = (
        Facet::of(ours, &Pose::IDENTITY, along, deepest.local_p1),
        Facet::of(theirs, placed, -along, deepest.local_p1),
    ) else {
        return;
    };

    if [&ours, &theirs]
        .iter()
        .all(|facet| facet.corners.len() <= MOST_CORNERS_PARRY_LOOKS_AT)
    {
        return;
    }

    let deepest_believed =
        (deepest.dist * TIMES_THE_DEEPEST_A_CORNER_MAY_LIE).min(-LEAST_DEPTH_JUDGED);
    let met: Vec<TrackedContact<C>> = theirs
        .within(&ours, along)
        .into_iter()
        .map(|corner| (corner, ours.above(corner, along)))
        .filter(|(_, apart)| (deepest_believed..foreseen).contains(apart))
        .map(|(corner, apart)| {
            TrackedContact::new(
                corner - along * apart,
                placed.inverse_transform_point(corner),
                ours.is,
                theirs.is,
                apart,
            )
        })
        .collect();

    let Some(deepest_met) = met
        .iter()
        .map(|met| met.dist)
        .min_by(|one, other| one.total_cmp(other))
    else {
        return;
    };

    let missed = (deepest.dist < deepest_met - DEPTH_NEVER_MISSED).then_some(deepest);

    manifold.points.clear();
    manifold.points.extend(missed.into_iter().chain(met));

    for met in &mut manifold.points {
        goes_on_from(&mut before, met);
    }
}

fn is_a_hull(shape: &dyn Shape) -> bool {
    shape.shape_type() == ShapeType::ConvexPolyhedron
}

impl QueryDispatcher for WholeFacets {
    fn intersection_test(
        &self,
        placed: &Pose,
        ours: &dyn Shape,
        theirs: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(placed, ours, theirs)
    }

    fn distance(
        &self,
        placed: &Pose,
        ours: &dyn Shape,
        theirs: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(placed, ours, theirs)
    }

    fn contact(
        &self,
        placed: &Pose,
        ours: &dyn Shape,
        theirs: &dyn Shape,
        foreseen: f64,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(placed, ours, theirs, foreseen)
    }

    fn closest_points(
        &self,
        placed: &Pose,
        ours: &dyn Shape,
        theirs: &dyn Shape,
        farthest: f64,
    ) -> Result<ClosestPoints, Unsupported> {
        DefaultQueryDispatcher.closest_points(placed, ours, theirs, farthest)
    }

    fn cast_shapes(
        &self,
        placed: &Pose,
        velocity: Vector,
        ours: &dyn Shape,
        theirs: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes(placed, velocity, ours, theirs, options)
    }

    fn cast_shapes_nonlinear(
        &self,
        our_way: &NonlinearRigidMotion,
        ours: &dyn Shape,
        their_way: &NonlinearRigidMotion,
        theirs: &dyn Shape,
        from: f64,
        to: f64,
        stops_where_already_touching: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            our_way,
            ours,
            their_way,
            theirs,
            from,
            to,
            stops_where_already_touching,
        )
    }
}

impl<M, C> PersistentQueryDispatcher<M, C> for WholeFacets
where
    M: Default + Clone + Send + Sync,
    C: Default + Copy + Send + Sync,
{
    fn contact_manifolds(
        &self,
        placed: &Pose,
        ours: &dyn Shape,
        theirs: &dyn Shape,
        foreseen: f64,
        manifolds: &mut Vec<ContactManifold<M, C>>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        let against_a_hull = match (is_a_hull(ours), is_a_hull(theirs)) {
            (true, _) => theirs.shape_type(),
            (_, true) => ours.shape_type(),

            (false, false) => {
                return DefaultQueryDispatcher
                    .contact_manifolds(placed, ours, theirs, foreseen, manifolds, workspace);
            }
        };

        match against_a_hull {
            ShapeType::TriMesh => contact_manifolds_trimesh_shape_shapes(
                self, placed, ours, theirs, foreseen, manifolds, workspace,
            ),
            ShapeType::HeightField => contact_manifolds_heightfield_shape_shapes(
                self, placed, ours, theirs, foreseen, manifolds, workspace,
            ),

            ShapeType::ConvexPolyhedron
            | ShapeType::Cuboid
            | ShapeType::Triangle
            | ShapeType::Cylinder => {
                if manifolds.is_empty() {
                    manifolds.push(ContactManifold::new());
                }

                self.contact_manifold_convex_convex(
                    placed,
                    ours,
                    theirs,
                    None,
                    None,
                    foreseen,
                    &mut manifolds[0],
                )?;
            }

            _ => {
                DefaultQueryDispatcher
                    .contact_manifolds(placed, ours, theirs, foreseen, manifolds, workspace)?;
            }
        }

        Ok(())
    }

    fn contact_manifold_convex_convex(
        &self,
        placed: &Pose,
        ours: &dyn Shape,
        theirs: &dyn Shape,
        our_constraints: Option<&dyn NormalConstraints>,
        their_constraints: Option<&dyn NormalConstraints>,
        foreseen: f64,
        manifold: &mut ContactManifold<M, C>,
    ) -> Result<(), Unsupported> {
        let holds_a_hull = is_a_hull(ours) || is_a_hull(theirs);
        let within = METRES_A_CONTACT_STAYS_WITHIN * METRES_A_CONTACT_STAYS_WITHIN;

        if holds_a_hull
            && manifold.try_update_contacts_eps(placed, LEAST_COSINE_A_CONTACT_TURNS_BY, within)
        {
            return Ok(());
        }

        let before = manifold.points.to_vec();

        DefaultQueryDispatcher.contact_manifold_convex_convex(
            placed,
            ours,
            theirs,
            our_constraints,
            their_constraints,
            foreseen,
            manifold,
        )?;

        if holds_a_hull {
            is_met_by_whole_facets(manifold, before, [ours, theirs], placed, foreseen);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use rapier3d_f64::{
        parry::query::{ContactManifold, DefaultQueryDispatcher, PersistentQueryDispatcher},
        prelude::{Pose, SharedShape, Vector},
    };

    use super::WholeFacets;

    const SIDES: usize = 8;
    const HALF_AS_HIGH: f64 = 0.5;
    const ACROSS: f64 = 0.3;
    const FORESEEN: f64 = 0.02;
    const SUNK: f64 = 1e-3;

    fn a_column() -> SharedShape {
        let corners: Vec<Vector> = (0..SIDES)
            .flat_map(|side| {
                let (sin, cos) = (side as f64 / SIDES as f64 * TAU).sin_cos();

                [-HALF_AS_HIGH, HALF_AS_HIGH].map(|up| Vector::new(cos * ACROSS, up, sin * ACROSS))
            })
            .collect();

        SharedShape::convex_hull(&corners).expect("a hull")
    }

    fn plain_ground() -> SharedShape {
        SharedShape::cuboid(4.0, 0.5, 4.0)
    }

    fn ground_of_triangles() -> SharedShape {
        let corners = [[-4.0, -4.0], [4.0, -4.0], [4.0, 4.0], [-4.0, 4.0]]
            .map(|[x, z]| Vector::new(x, 0.5, z));

        SharedShape::trimesh(corners.to_vec(), vec![[0, 2, 1], [0, 3, 2]]).expect("a mesh")
    }

    fn met(
        by: &dyn PersistentQueryDispatcher<(), ()>,
        ground: &SharedShape,
        placed: &Pose,
    ) -> Vec<Vector> {
        let mut manifolds: Vec<ContactManifold<(), ()>> = Vec::new();

        by.contact_manifolds(
            placed,
            &**ground,
            &*a_column(),
            FORESEEN,
            &mut manifolds,
            &mut None,
        )
        .expect("they are met");

        manifolds
            .iter()
            .flat_map(|manifold| &manifold.points)
            .map(|point| point.local_p2)
            .collect()
    }

    fn stands_within(points: &[Vector]) -> bool {
        (0..360).all(|degrees| {
            let (sin, cos) = f64::from(degrees).to_radians().sin_cos();

            points
                .iter()
                .any(|point| point.x * cos + point.z * sin > ACROSS / 2.0)
        })
    }

    fn standing() -> Pose {
        Pose::translation(0.1, 0.5 + HALF_AS_HIGH - SUNK, 0.2)
    }

    #[test]
    fn a_column_of_eight_sides_is_held_up_all_around_and_not_by_four_corners_of_one_half() {
        let four_corners = met(&DefaultQueryDispatcher, &plain_ground(), &standing());

        assert!(!stands_within(&four_corners), "{four_corners:?}");

        for ground in [plain_ground(), ground_of_triangles()] {
            let whole = met(&WholeFacets, &ground, &standing());

            assert!(stands_within(&whole), "{whole:?}");
            assert!(whole.iter().all(|point| point.y < 0.0), "{whole:?}");
        }
    }

    #[test]
    fn a_column_half_over_an_edge_is_held_up_by_what_lies_on_the_ground_alone() {
        let over_the_edge = Pose::translation(4.0, 0.5 + HALF_AS_HIGH - SUNK, 0.0);

        let points = met(&WholeFacets, &plain_ground(), &over_the_edge);

        assert!(points.len() >= 4, "{points:?}");
        assert!(points.iter().all(|point| point.x <= 1e-9), "{points:?}");
        assert!(points.iter().any(|point| point.x > -1e-9), "{points:?}");
    }

    #[test]
    fn what_is_far_apart_does_not_meet() {
        let above = Pose::translation(0.0, 2.0, 0.0);

        assert!(met(&WholeFacets, &plain_ground(), &above).is_empty());
    }
}
