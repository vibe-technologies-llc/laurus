use laurus_runtime::Gpu;

use crate::{
    gpu_is_skipped,
    murk::{ACROSS, pictured},
    staging::gpu,
};

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.ground]
static = {}
place.at = [0.0, -0.5, 0.0]
block.size = [40.0, 1.0, 40.0]

[entities.eyes]
place = { at = [0.0, 10.0, 0.0], pitch = -90.0 }
view = { field = 60.0 }
"#;

const THE_LEFT_OF_IT: &str = r#"
[entities.drift]
place = { at = [-2.0, 0.0, 0.0], scale = 2.0 }
"#;

fn left_over_right(gpu: &Gpu, patch: &str) -> f32 {
    let pixels = pictured(gpu, &format!("{A_YARD}{THE_LEFT_OF_IT}{patch}"));
    let [left, right] = [ACROSS / 4, ACROSS * 3 / 4]
        .map(|column| f32::from(pixels[(ACROSS / 2 * ACROSS + column) * 3 + 1]));

    left / right
}

#[test]
fn a_patch_a_scene_asks_for_wets_and_whitens_the_ground_where_its_entity_stands() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    let dry = left_over_right(&gpu, "patch = {}\n");
    let wet = left_over_right(
        &gpu,
        "patch = { half = [1.0, 0.5, 4.0], wet = 1.0, fades = 0.0 }\n",
    );
    let white = left_over_right(
        &gpu,
        "patch = { half = [1.0, 0.5, 4.0], lies = 0.5, fades = 0.0 }\n",
    );

    assert!((dry - 1.0).abs() < 0.05, "{dry}");
    assert!(wet < 0.85, "{wet}");
    assert!(white > 1.15, "{white}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
