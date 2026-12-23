use glam::{Vec2, Vec3};
use laurus_scene::{DISC, FlatShape, POLYGON, RECTANGLE};

use super::{Look, reach_of_a_shape, size_of};

fn shape(form: &str, [wide, high]: [f32; 2]) -> FlatShape {
    FlatShape {
        form: form.to_owned(),
        wide,
        high,
        ..FlatShape::default()
    }
}

#[test]
fn a_disc_or_a_sharp_rectangle_of_any_size_is_one_mesh_and_a_rounded_one_is_cut_for_its_size() {
    let rounded = |size| FlatShape {
        round: 0.1,
        ..shape(RECTANGLE, size)
    };

    for form in [DISC, RECTANGLE] {
        let (small, large) = (shape(form, [1.0, 1.0]), shape(form, [4.0, 2.0]));

        assert_eq!(Look::of(&small, None), Look::of(&large, None));
        assert_eq!(size_of(&large), Vec2::new(4.0, 2.0));
    }

    assert_ne!(
        Look::of(&shape(DISC, [1.0; 2]), None),
        Look::of(&shape(RECTANGLE, [1.0; 2]), None)
    );
    assert_ne!(
        Look::of(&rounded([1.0, 1.0]), None),
        Look::of(&rounded([4.0, 2.0]), None)
    );
    assert_eq!(size_of(&rounded([4.0, 2.0])), Vec2::ONE);
}

#[test]
fn a_shape_reaches_as_far_as_what_is_drawn_of_it() {
    let triangle = FlatShape {
        points: "0 0, 2 0, 1 1.5".to_owned(),
        ..shape(POLYGON, [1.0; 2])
    };

    assert_eq!(
        reach_of_a_shape(&shape(RECTANGLE, [4.0, 2.0])),
        Some([Vec3::new(-2.0, -1.0, 0.0), Vec3::new(2.0, 1.0, 0.0)])
    );
    assert_eq!(
        reach_of_a_shape(&triangle),
        Some([Vec3::ZERO, Vec3::new(2.0, 1.5, 0.0)])
    );
    assert_eq!(reach_of_a_shape(&shape(POLYGON, [1.0; 2])), None);
}
