use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_render::{MOST_PLUMBS, Met};
use laurus_scene::Standing;

use super::{Falling, Fell, Sounding};

const GROUND: u32 = 100;

fn a_box(thing: u32, at: DVec3, half: DVec3) -> Falling {
    Falling {
        stands: Standing {
            at,
            ..Standing::default()
        },
        things: vec![thing],
        corners: (0..8)
            .map(|corner| {
                let side = |axis: u32| f64::from(corner >> axis & 1) * 2.0 - 1.0;

                at + DVec3::new(side(0), side(1), side(2)) * half
            })
            .collect(),
    }
}

fn met(thing: u32, gap: f32) -> Met {
    Met::Something {
        thing,
        gap,
        facing: Vec3::Y,
        part: None,
    }
}

fn each_meets(falling: &[Falling], meets: impl Fn(usize, usize) -> Met) -> (Sounding, Vec<Met>) {
    let sounding = Sounding::under(falling, None, 0.0);
    let met = sounding
        .lines_of_each
        .iter()
        .enumerate()
        .flat_map(|(number, lines)| (0..*lines).map(move |line| (number, line)))
        .map(|(number, line)| {
            if line == 0 {
                Met::Nothing
            } else {
                meets(number, line)
            }
        })
        .collect();

    (sounding, met)
}

fn falls_by(falling: &Falling, fell: Fell) -> f64 {
    match fell {
        Fell::ToWhereItStands(at) => falling.stands.at.y - at.at.y,
        Fell::Nowhere => f64::NAN,
    }
}

#[test]
fn what_is_chosen_falls_with_what_is_chosen_under_it_in_whatever_order() {
    let half = DVec3::splat(0.2);
    let [low, high] = [
        a_box(1, DVec3::Y * 2.2, half),
        a_box(2, DVec3::Y * 3.1, half),
    ];

    for upside_down in [false, true] {
        let falling = if upside_down {
            [high.clone(), low.clone()]
        } else {
            [low.clone(), high.clone()]
        };
        let (sounding, met) = each_meets(&falling, |number, _| {
            if falling[number].things == [1] {
                met(GROUND, 2.0)
            } else {
                met(1, 0.5)
            }
        });

        let fell = sounding.fell(&falling, &met);

        for (falling, fell) in falling.iter().zip(fell) {
            let wanted = if falling.things == [1] { 2.0 } else { 2.5 };

            assert!((falls_by(falling, fell) - wanted).abs() < 1e-6, "{fell:?}");
        }
    }
}

#[test]
fn two_that_hang_over_each_other_are_still_answered() {
    let half = DVec3::splat(0.2);
    let falling = [
        a_box(1, DVec3::Y * 2.0, half),
        a_box(2, DVec3::Y * 2.0, half),
    ];
    let (sounding, met) = each_meets(&falling, |number, line| {
        if line % 2 == 0 {
            met(2 - number as u32, 0.5)
        } else {
            met(GROUND, 1.0)
        }
    });

    let fell = sounding.fell(&falling, &met);

    assert!(fell.iter().all(|fell| *fell != Fell::Nowhere));
}

#[test]
fn a_thing_with_no_body_of_its_own_falls_by_its_place_and_one_over_nothing_stays() {
    let bodiless = Falling {
        corners: Vec::new(),
        ..a_box(1, DVec3::Y * 3.0, DVec3::ZERO)
    };
    let falling = [bodiless, a_box(2, DVec3::Y, DVec3::splat(0.1))];
    let sounding = Sounding::under(&falling, None, 0.0);

    assert_eq!(sounding.lines_of_each[0], 1);
    assert_eq!(sounding.lines[0].itself, None);
    assert_eq!(sounding.lines[0].from, DVec3::Y * 3.0);

    let mut met = vec![met(GROUND, 3.0)];

    met.resize(sounding.lines.len(), Met::Nothing);

    let fell = sounding.fell(&falling, &met);

    assert!((falls_by(&falling[0], fell[0]) - 3.0).abs() < 1e-9);
    assert_eq!(fell[1], Fell::Nowhere);
}

#[test]
fn it_leans_with_the_mean_of_what_bears_it_by_whichever_of_its_axes_is_upmost() {
    let slope = Vec3::new(0.3, 1.0, 0.0).normalize();
    let lies_on_its_side = Mat3::from_rotation_x(1.5);
    let mut barrel = a_box(1, DVec3::Y, DVec3::splat(0.3));

    barrel.stands.turned = lies_on_its_side;

    let falling = [barrel];
    let (sounding, met) = each_meets(&falling, |_, line| match line % 4 {
        0 => Met::Something {
            thing: GROUND + 1,
            gap: 1.5,
            facing: Vec3::X,
            part: None,
        },
        1 => Met::Nothing,
        2 => Met::Something {
            thing: GROUND,
            gap: 0.5,
            facing: (slope + Vec3::Z * 0.1).normalize(),
            part: None,
        },
        _ => Met::Something {
            thing: GROUND,
            gap: 0.6,
            facing: (slope - Vec3::Z * 0.1).normalize(),
            part: None,
        },
    });

    let turns = sounding.turned_with_the_slope(&falling, &met);
    let leans = Mat3::from_quat(turns[0]) * lies_on_its_side;

    assert!(leans.z_axis.dot(slope).abs() > 0.999, "{leans:?}");
    assert!(turns[0].angle_between(Quat::IDENTITY) < 0.5);
}

#[test]
fn lines_are_let_down_all_over_what_falls_and_never_more_than_are_heard() {
    let half = DVec3::new(0.3, 0.1, 0.6);
    let turn = Quat::from_rotation_z(0.4);
    let one = a_box(1, DVec3::new(5.0, 2.0, -3.0), half);

    let sounding = Sounding::under(std::slice::from_ref(&one), Some(vec![turn]), 0.0);

    let lowest = sounding.lines[1].from.y;

    assert!(sounding.lines[1..].iter().all(|line| {
        let itself = line.itself.expect("a line of its own");
        let back = one.stands.at + turn.as_dquat() * (itself.from - one.stands.at);

        line.from.y == lowest
            && back.distance(line.from) < 1e-6
            && (turn * itself.toward).distance(Vec3::Y) < 1e-6
    }));

    let many: Vec<Falling> = (0..2000)
        .map(|number| a_box(number, DVec3::X * f64::from(number), DVec3::splat(5.0)))
        .collect();

    assert!(Sounding::under(&many, None, 0.0).lines.len() <= MOST_PLUMBS);
}
