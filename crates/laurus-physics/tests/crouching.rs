use laurus_physics::{Doing, Solid, Touches, Walker};

use crate::yard::{A_SECOND, Yard, at, slab};

const ALONG: [f32; 3] = [1.5, 0.0, 0.0];

#[test]
fn a_low_passage_is_gone_through_crouched_and_not_stood_up_in() {
    let mut yard = Yard::with_ground();

    yard.put((at([3.0, 1.7, 0.0]), slab([3.0, 1.0, 4.0])));

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.walks(walker, ALONG, A_SECOND * 2);

    assert!(yard.at(walker).x < 1.3, "{}", yard.at(walker));

    yard.crouches(walker, true);
    yard.walks(walker, ALONG, A_SECOND);

    assert!(yard.is_low(walker));
    assert!(yard.at(walker).x > 2.0, "{}", yard.at(walker));

    yard.crouches(walker, false);
    yard.walks(walker, [0.0; 3], A_SECOND);

    let stays = yard.at(walker);

    assert!(yard.is_low(walker));
    assert!((0.0..0.03).contains(&stays.y), "{stays}");

    yard.walks(walker, ALONG, A_SECOND * 2);

    let through = yard.at(walker);

    assert!(through.x > 4.75, "{through}");
    assert!(!yard.is_low(walker));
    assert_eq!(yard.does(walker), Doing::OnFoot);
}

#[test]
fn feet_stay_where_they_are_and_what_it_stands_in_hears_nothing_of_it() {
    let mut yard = Yard::with_ground();

    yard.put((
        at([0.0, 1.0, 0.0]),
        Solid {
            lets_through: true,
            ..slab([2.0; 3])
        },
    ));

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.steps(A_SECOND);

    let stood = yard.at(walker);

    for crouches in [true, false] {
        yard.crouches(walker, crouches);

        for _ in 0..10 {
            yard.steps(1);

            let touches = yard.world.resource::<Touches>();

            assert!(touches.began.is_empty() && touches.ended.is_empty());
            assert!(yard.at(walker).distance(stood) < 1e-6);
        }

        assert_eq!(yard.is_low(walker), crouches);
    }
}

#[test]
fn who_is_crouched_goes_along_an_edge_and_not_over_it() {
    let went = |crouches: bool| {
        let mut yard = Yard::with_ground();

        yard.put((at([0.0, 1.0, 0.0]), slab([4.0, 2.0, 20.0])));

        let walker = yard.put((
            at([0.0, 2.02, 0.0]),
            Walker {
                crouches,
                ..Walker::default()
            },
        ));

        yard.walks(walker, [1.0, 0.0, 1.0], A_SECOND * 5);
        yard.at(walker)
    };

    let (upright, crouched) = (went(false), went(true));

    assert!(upright.y < 0.1, "{upright}");
    assert!(crouched.y > 1.85, "{crouched}");
    assert!(crouched.z > 2.5, "{crouched}");
}

#[test]
fn who_is_crouched_goes_down_stairs_and_over_a_crack() {
    let mut yard = Yard::empty();

    yard.put((at([-2.0, -0.5, 0.0]), slab([4.0, 1.0, 4.0])));
    yard.put((at([2.05, -0.5, 0.0]), slab([4.0, 1.0, 4.0])));

    for step in 0..5 {
        yard.put((
            at([
                4.25 + 0.4 * f64::from(step),
                -0.68 - 0.18 * f64::from(step),
                0.0,
            ]),
            slab([0.4, 1.0, 4.0]),
        ));
    }

    let walker = yard.put((
        at([-1.0, 0.02, 0.0]),
        Walker {
            crouches: true,
            ..Walker::default()
        },
    ));

    yard.walks(walker, ALONG, A_SECOND * 6);

    let ends = yard.at(walker);

    assert!((ends.y + 0.9).abs() < 0.1, "{ends}");
}
