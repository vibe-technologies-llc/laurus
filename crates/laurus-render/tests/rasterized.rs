use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Effort, Exposure, Lit as Lighting, Sky, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, Square, floor, matt, mean_nits},
};

const PICTURE: Size = Size {
    width: 64,
    height: 64,
};
const FRAMES: usize = 16;
const PIXELS_ABOUT_A_POINT: i32 = 2;
const SHARE_THE_SHADOW_MAY_MISS_THE_SUN_BY: f32 = 0.02;
const SHARE_LIVE_AND_SETTLED_MAY_DIFFER_BY: f32 = 0.02;
const SHARE_TRACED_AND_RASTERIZED_MAY_DIFFER_BY_IN_FULL_SUN: f32 = 0.05;
const IN_THE_SHADOW: DVec3 = DVec3::new(-1.0, 0.0, 0.0);
const IN_THE_SUN: DVec3 = DVec3::new(-4.0, 0.0, 0.0);

const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
const LIVE_AND_RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};
const SUN_ALONE: Effort = Effort {
    bounces: 0,
    ..Effort::REFERENCE
};
const SUN_AND_SKY: Effort = Effort {
    bounces: 1,
    ..Effort::REFERENCE
};

fn morning() -> Sky {
    Sky {
        toward_the_sun: Vec3::new(1.0, 1.0, 0.0).normalize(),
        ..Sky::default()
    }
}

fn from_above() -> View {
    View {
        position: DVec3::new(0.0, 10.0, 0.0),
        toward: Vec3::NEG_Y,
        up: Vec3::Z,
        vertical_field: 1.0,
        exposure: Exposure::Held { stops: 14.0 },
        white: None,
        flat: None,
    }
}

fn roof() -> Square {
    Square {
        centre: Vec3::new(2.0, 3.0, 0.0),
        right: Vec3::X,
        up: Vec3::NEG_Z,
        material: matt(0.5, 0.0),
    }
}

fn about(light: &[[f32; 4]], place: DVec3) -> f32 {
    let at = from_above()
        .on_screen(place, PICTURE)
        .expect("a place in view")
        .at
        .map(|part| part as i32);
    let around = -PIXELS_ABOUT_A_POINT..=PIXELS_ABOUT_A_POINT;

    let pixels: Vec<[f32; 4]> = around
        .clone()
        .flat_map(|down| {
            around
                .clone()
                .map(move |across| [at[0] + across, at[1] + down])
        })
        .map(|[x, y]| light[(y * PICTURE.width as i32 + x) as usize])
        .collect();

    mean_nits(&pixels).y
}

fn filmed(lit: &mut Lit, effort: Effort) -> Vec<[f32; 4]> {
    lit.filmed(&[], morning(), effort, repeat_n(from_above(), FRAMES))
}

#[test]
fn the_shadow_of_a_roof_takes_the_sun_away_and_leaves_the_sky() {
    if gpu_is_skipped() {
        return;
    }

    let mut open = Lit::of(&[floor(0.5)]).seen_at(PICTURE);
    let mut roofed = Lit::of(&[floor(0.5), roof()]).seen_at(PICTURE);

    let sun = about(&filmed(&mut open, SUN_ALONE), IN_THE_SHADOW);
    let unshaded = about(&filmed(&mut open, RASTERIZED), IN_THE_SHADOW);
    let rasterized = filmed(&mut roofed, RASTERIZED);
    let live = filmed(&mut roofed, LIVE_AND_RASTERIZED);

    let [shaded, sunlit] = [IN_THE_SHADOW, IN_THE_SUN].map(|place| about(&rasterized, place));
    let [shaded_live, sunlit_live] = [IN_THE_SHADOW, IN_THE_SUN].map(|place| about(&live, place));

    assert!(sun > 0.0 && shaded > 0.0, "{sun} {shaded}");
    assert!(
        (unshaded - shaded - sun).abs() <= sun * SHARE_THE_SHADOW_MAY_MISS_THE_SUN_BY,
        "the shadow took {} of a sun of {sun}",
        unshaded - shaded
    );
    assert!(
        (sunlit - unshaded).abs() <= unshaded * SHARE_THE_SHADOW_MAY_MISS_THE_SUN_BY,
        "{sunlit} in the sun beside a roof and {unshaded} under none"
    );
    assert!(
        (shaded_live - shaded).abs() <= shaded * SHARE_LIVE_AND_SETTLED_MAY_DIFFER_BY
            && (sunlit_live - sunlit).abs() <= sunlit * SHARE_LIVE_AND_SETTLED_MAY_DIFFER_BY,
        "{shaded_live} and {sunlit_live} live against {shaded} and {sunlit}"
    );

    open.heard_nothing();
    roofed.heard_nothing();
}

#[test]
fn ground_in_full_sun_is_as_bright_rasterized_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut roofed = Lit::of(&[floor(0.5), roof()]).seen_at(PICTURE);

    let traced = about(&filmed(&mut roofed, SUN_AND_SKY), IN_THE_SUN);
    let rasterized = about(&filmed(&mut roofed, RASTERIZED), IN_THE_SUN);

    assert!(
        (rasterized - traced).abs()
            <= traced * SHARE_TRACED_AND_RASTERIZED_MAY_DIFFER_BY_IN_FULL_SUN,
        "{rasterized} rasterized against {traced} traced"
    );

    roofed.heard_nothing();
}
