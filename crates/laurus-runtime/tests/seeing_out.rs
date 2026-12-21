use std::fs;

use laurus_runtime::{Capture, Filming, Game, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const CAR: &str = include_str!("../../../scenes/car.toml");
const BODY: &[u8] = include_bytes!("../../../scenes/models/car.glb");
const TYRE: &[u8] = include_bytes!("../../../scenes/models/tyre.glb");
const SEEN_AT: Size = Size {
    width: 160,
    height: 90,
};
const WAYS: [(&str, f64); 4] = [
    ("ahead", 0.0),
    ("left", 90.0),
    ("behind", 180.0),
    ("right", 270.0),
];
const LIT: u8 = 90;
const SHARE_OF_THE_HORIZON_THE_PILLARS_LEAVE: f64 = 0.75;

#[test]
fn who_sits_in_the_sample_car_sees_out_of_it_every_way() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("seen.png");
    let eyes: String = WAYS
        .iter()
        .map(|(way, bearing)| {
            format!(
                "[entities.{way}]\nparent = \"mine/seat\"\nname = \"{way}\"\n\
                 place = {{ bearing = {bearing:.1} }}\nview = {{}}\n"
            )
        })
        .collect();

    fs::write(scratch.path("car.toml"), CAR).expect("a prefab");
    fs::write(scratch.path("models/car.glb"), BODY).expect("a model");
    fs::write(scratch.path("models/tyre.glb"), TYRE).expect("a model");
    fs::write(
        scratch.path("scene.toml"),
        format!("laurus = \"scene\"\nversion = 1\n[entities.mine]\nfrom = \"car.toml\"\n{eyes}"),
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    for (way, _) in WAYS {
        captured(
            &gpu,
            &mut stage,
            &Capture {
                view: Some(way),
                size: SEEN_AT,
                frames: 8,
                filming: Filming::Settled,
                hdr: false,
                upscalers: None,
                accounts: false,
                counts_rays: false,
                peeks_at: None,
                into: &into,
            },
        )
        .expect("a capture");

        let pixels = shown(&into).1;
        let across = SEEN_AT.width as usize;

        let horizon = &pixels.as_chunks::<3>().0[across * SEEN_AT.height as usize / 2..][..across];
        let lit = horizon
            .iter()
            .filter(|pixel| pixel.iter().any(|part| *part > LIT))
            .count();

        assert!(
            lit as f64 >= across as f64 * SHARE_OF_THE_HORIZON_THE_PILLARS_LEAVE,
            "{way}: {lit} of {across}"
        );
    }
}
