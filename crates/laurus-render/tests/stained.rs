use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Grading, Inside, Lamp, Lens, Lit as Lighting, Material, Shutter, Sky,
    Textured, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, floor, matt, mean_nits},
    probed::compared_in,
    shafted::{AS_TRACED, DUSTY, aside, lamp, roof},
};

const PICTURE: Size = Size {
    width: 256,
    height: 256,
};
const FRAMES: usize = 16;
const SHARE_THE_LIGHT_PAST_GLASS_MAY_DIFFER_BY: f32 = 0.03;
const TRACED: Effort = Effort {
    bounces: 0,
    ..Effort::REFERENCE
};
const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..TRACED
};
const LIVE: Effort = Effort {
    lit: Lighting::Rasterized,
    bounces: 0,
    ..Effort::LIVE
};
const COLOURED: Vec3 = Vec3::new(0.9, 0.4, 0.1);
const PAST_THE_GLASS: DVec3 = DVec3::new(-2.0, 0.0, 0.0);
const BESIDE_IT: DVec3 = DVec3::new(-2.0, 0.0, 4.5);
const BEFORE_IT: DVec3 = DVec3::new(2.0, 0.0, 1.0);

fn glass(inside: Inside) -> Material {
    Material {
        colour: Textured {
            factor: COLOURED.extend(1.0).to_array(),
            texture: None,
        },
        transmission: 1.0,
        inside,
        ..matt(0.0, 0.0)
    }
}

fn standing(at: f32, material: Material) -> Square {
    Square {
        centre: Vec3::new(at, 1.0, 0.0),
        right: Vec3::Z * 3.0,
        up: Vec3::Y,
        material,
    }
}

fn turned_about(square: Square) -> Square {
    Square {
        right: -square.right,
        ..square
    }
}

fn from_above(stops: f32) -> View {
    View {
        position: DVec3::new(0.0, 10.0, 0.0),
        toward: Vec3::NEG_Y,
        up: Vec3::Z,
        vertical_field: 1.0,
        exposure: Exposure::Held { stops },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn about(light: &[[f32; 4]], view: &View, place: DVec3) -> Vec3 {
    let at = view
        .on_screen(place, PICTURE)
        .expect("a place in view")
        .at
        .map(|part| part as i32);
    let pixels: Vec<[f32; 4]> = (-2..=2)
        .flat_map(|down| (-2..=2).map(move |across| [at[0] + across, at[1] + down]))
        .map(|[x, y]| light[(y * PICTURE.width as i32 + x) as usize])
        .collect();

    mean_nits(&pixels)
}

fn lets_through_as_traced(
    (glazed, walled): (&[Square], &[Square]),
    (lamps, sky): (&[Lamp], Sky),
    stops: f32,
) {
    let view = from_above(stops);
    let seen = |effort: Effort| {
        let [with, without] = [glazed, walled].map(|squares| {
            let mut lit = Lit::of(squares).seen_at(PICTURE);

            let light = lit.filmed(lamps, sky, effort, repeat_n(view, FRAMES));

            lit.heard_nothing();

            [PAST_THE_GLASS, BESIDE_IT, BEFORE_IT].map(|place| about(&light, &view, place))
        });

        [with[0] - without[0], with[1], with[2]]
    };

    let traced = seen(TRACED);
    let coloured = traced[0] / traced[0].x;

    assert!(
        coloured.y < 0.6 && coloured.z < 0.3,
        "{traced:?} takes no colour"
    );

    for effort in [RASTERIZED, LIVE] {
        for (found, wanted) in seen(effort).into_iter().zip(traced) {
            assert!(
                (found - wanted).abs().max_element()
                    <= wanted.x * SHARE_THE_LIGHT_PAST_GLASS_MAY_DIFFER_BY,
                "{found} rasterized against {wanted} traced"
            );
        }
    }
}

#[test]
fn what_lies_past_coloured_glass_is_lit_in_its_colour_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let wall = || standing(1.0, matt(0.0, 0.0));
    let filled = Inside::Filled {
        left: Vec3::new(0.8, 0.5, 0.2),
        after_metres: 0.2,
    };
    let lamp = Lamp {
        at: DVec3::new(3.0, 3.0, 0.0),
        radius: 0.02,
        ..lamp()
    };

    lets_through_as_traced(
        (
            &[floor(0.5), standing(1.0, glass(Inside::Nothing))],
            &[floor(0.5), wall()],
        ),
        (&[lamp], NIGHT),
        5.0,
    );
    lets_through_as_traced(
        (
            &[
                floor(0.5),
                standing(1.1, glass(filled)),
                turned_about(standing(1.0, glass(filled))),
            ],
            &[floor(0.5), wall()],
        ),
        (&[lamp], NIGHT),
        5.0,
    );
}

#[test]
fn the_sun_falls_through_coloured_glass_in_its_colour_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let noon = Sky {
        toward_the_sun: Vec3::new(1.0, 1.0, 0.0).normalize(),
        ..Sky::default()
    };
    let over = |material: Material| Square {
        centre: Vec3::new(-1.0, 3.0, 0.0),
        right: Vec3::X,
        up: Vec3::NEG_Z,
        material,
    };

    let view = from_above(14.0);
    let seen = |effort: Effort| {
        let [with, without] = [glass(Inside::Nothing), matt(0.0, 0.0)].map(|material| {
            let mut lit = Lit::of(&[floor(0.5), over(material)]).seen_at(PICTURE);

            let light = lit.filmed(&[], noon, effort, repeat_n(view, FRAMES));

            lit.heard_nothing();

            about(&light, &view, DVec3::new(-4.0, 0.0, 0.0))
        });

        with - without
    };

    let traced = seen(TRACED);

    assert!(
        traced.y < traced.x * 0.6 && traced.z < traced.x * 0.3,
        "{traced}"
    );

    for effort in [RASTERIZED, LIVE] {
        let found = seen(effort);

        assert!(
            (found - traced).abs().max_element()
                <= traced.x * SHARE_THE_LIGHT_PAST_GLASS_MAY_DIFFER_BY,
            "{found} rasterized against {traced} traced"
        );
    }
}

#[test]
fn shafts_of_light_through_dust_are_coloured_by_the_glass_before_them_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let noon = Sky {
        toward_the_sun: Vec3::new(0.2, 1.0, 0.0).normalize(),
        ..Sky::default()
    };

    for (light, stops) in [((&[][..], noon), 13.0), ((&[lamp()][..], NIGHT), 4.0)] {
        let mut lit = Lit::of(&[
            floor(0.3),
            Square {
                material: glass(Inside::Nothing),
                ..roof()
            },
        ]);

        lit.fog = Some(DUSTY);

        compared_in(lit, light, aside(stops)).is_within(&AS_TRACED);
    }
}
