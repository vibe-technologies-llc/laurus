use std::num::NonZeroU32;

use laurus_platform::{Control, Decorations, Extent, Framing, Lettering, Scale};

use super::{ABOVE, AROUND, Lit, Look, MOST_ACROSS, Painted, Part, painted};

fn extent(width: u32, height: u32) -> Extent {
    Extent::new(
        NonZeroU32::new(width).expect("a width"),
        NonZeroU32::new(height).expect("a height"),
    )
}

fn look() -> Look {
    Look {
        extent: extent(400, 300),
        scale: Scale::ONE,
        framing: Framing {
            decorations: Decorations::ByTheBackend,
            ..Framing::default()
        },
        is_active: true,
        lit: None,
    }
}

fn scaled(parts: u32) -> Look {
    Look {
        scale: Scale::of_parts(NonZeroU32::new(parts).expect("a scale")),
        ..look()
    }
}

fn shown(part: Part, look: &Look) -> Painted {
    painted(part, look, &Lettering::default()).expect("a picture")
}

impl Painted {
    fn at(&self, [across, down]: [u32; 2]) -> [u8; 4] {
        self.pixels[(down * self.size[0] + across) as usize]
    }
}

#[test]
fn a_frame_is_as_many_pixels_as_its_points_at_every_scale() {
    for (parts, [wide, high], side) in [
        (120, [448, 64], 24),
        (150, [560, 80], 30),
        (180, [672, 96], 36),
        (240, [896, 128], 48),
    ] {
        let look = scaled(parts);

        assert_eq!(shown(Part::Top, &look).size, [wide, high]);
        assert_eq!(shown(Part::Bottom, &look).size, [wide, side]);
        assert_eq!(shown(Part::Left, &look).size[0], side);
        assert_eq!(
            shown(Part::Right, &look).size,
            shown(Part::Left, &look).size
        );
    }
}

#[test]
fn a_shadow_ends_in_nothing_at_its_rim_and_is_lighter_behind_others() {
    let behind = Look {
        is_active: false,
        ..look()
    };
    let beside_it = |look: &Look| shown(Part::Left, look).at([AROUND as u32 - 2, 150])[3];

    for part in Part::ALL {
        let picture = shown(part, &look());
        let [wide, high] = picture.size;

        let rim: Vec<[u8; 4]> = match part {
            Part::Top => vec![
                picture.at([0, 0]),
                picture.at([wide - 1, 0]),
                picture.at([wide / 2, 0]),
            ],
            Part::Bottom => vec![picture.at([0, high - 1]), picture.at([wide / 2, high - 1])],
            Part::Left => vec![picture.at([0, high / 2])],
            Part::Right => vec![picture.at([wide - 1, high / 2])],
        };

        assert!(rim.iter().all(|pixel| pixel[3] <= 2), "{part:?}: {rim:?}");
    }

    assert!(beside_it(&look()) > beside_it(&behind));
    assert!(beside_it(&behind) > 10);
}

#[test]
fn a_shadow_goes_on_from_one_side_of_the_frame_into_the_next() {
    for parts in [120, 150, 180, 240] {
        let look = scaled(parts);
        let [top, left, right, bottom] = Part::ALL.map(|part| shown(part, &look));

        let [wide, high] = top.size;
        let from = [
            (0..left.size[0], &left, 0),
            (0..right.size[0], &right, wide - right.size[0]),
        ];

        for (across, side, begins) in from {
            for at in across {
                let above = top.at([begins + at, high - 1])[3];
                let below = bottom.at([begins + at, 0])[3];

                assert!(above.abs_diff(side.at([at, 0])[3]) <= 4);
                assert!(below.abs_diff(side.at([at, side.size[1] - 1])[3]) <= 4);
            }
        }
    }
}

#[test]
fn no_colour_of_the_frame_is_brighter_than_it_covers() {
    for part in Part::ALL {
        for look in [look(), scaled(180)] {
            assert!(
                shown(part, &look)
                    .pixels
                    .iter()
                    .all(|[red, green, blue, alpha]| red.max(green).max(blue) <= alpha)
            );
        }
    }
}

#[test]
fn a_maximized_window_has_its_title_bar_alone_with_square_corners() {
    let maximized = Look {
        framing: Framing {
            is_maximized: true,
            ..look().framing
        },
        ..look()
    };
    let bar = shown(Part::Top, &maximized);

    assert_eq!(bar.size, [400, ABOVE as u32]);
    assert_eq!(bar.at([0, 0])[3], 255);
    assert_eq!(bar.at([399, 0])[3], 255);

    for part in [Part::Left, Part::Right, Part::Bottom] {
        assert_eq!(painted(part, &maximized, &Lettering::default()), None);
    }

    let corner = shown(Part::Top, &look()).at([AROUND as u32, AROUND as u32]);

    assert!(corner[3] < 200, "{corner:?}");
}

#[test]
fn the_control_under_the_pointer_is_lit_and_no_other() {
    let lit = |control, is_pressed| {
        shown(
            Part::Top,
            &Look {
                lit: Some(Lit {
                    control,
                    is_pressed,
                }),
                ..look()
            },
        )
    };
    let nothing = shown(Part::Top, &look());
    let beside_the_icon = |from_the_right: u32| [448 - 24 - from_the_right, 24 + 6];

    let [close, maximize, minimize] = [40, 84, 128].map(beside_the_icon);
    let closes = lit(Control::Close, false);
    let maximizes = lit(Control::Maximize, false);

    assert!(closes.at(close)[0] > 200 && closes.at(close)[2] < 180);
    assert_eq!(closes.at(minimize), nothing.at(minimize));
    assert_eq!(closes.at(maximize), nothing.at(maximize));
    assert_ne!(maximizes.at(maximize), nothing.at(maximize));
    assert_ne!(
        lit(Control::Maximize, true).at(maximize),
        maximizes.at(maximize)
    );
    assert_eq!(maximizes.at(close), nothing.at(close));
}

#[test]
fn the_ground_is_written_as_a_surface_nothing_is_said_of_is_read() {
    let ground = shown(Part::Top, &look()).at([100, 44]);

    assert_eq!(ground, [17, 17, 17, 255]);
}

#[test]
fn a_title_lies_in_the_middle_and_one_too_long_fades_before_the_controls() {
    let lettered = |wide: u32| Lettering {
        size: [wide, 10],
        covered: vec![[255; 4]; wide as usize * 10],
    };
    let written_at = |lettering: &Lettering| -> Vec<u32> {
        let bar = painted(Part::Top, &look(), lettering).expect("a picture");

        (AROUND as u32..448 - AROUND as u32 - 132)
            .filter(|across| bar.at([*across, 44])[0] > 40)
            .map(|across| across - AROUND as u32)
            .collect()
    };

    let short = written_at(&lettered(20));
    let long = written_at(&lettered(900));

    assert_eq!((short.first(), short.last()), (Some(&190), Some(&209)));
    assert_eq!(long.first(), Some(&12));
    assert!(long.last().is_some_and(|last| *last < 268 - 12), "{long:?}");
}

#[test]
fn a_frame_wider_than_any_screen_is_not_drawn() {
    let look = Look {
        extent: extent(MOST_ACROSS, 300),
        ..look()
    };

    assert_eq!(painted(Part::Top, &look, &Lettering::default()), None);
}
