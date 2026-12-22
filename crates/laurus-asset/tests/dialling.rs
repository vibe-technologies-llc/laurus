use laurus_asset::{Cut, Error, Light, Model, OfALamp, OfAMaterial, Part, Playing, Turns};
use serde_json::{Value, json};

use crate::importing::Bench;

const DIALLED: &str = include_str!("dialled.gltf");

fn dialled(changed: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(DIALLED).expect("a document");

    changed(&mut document);

    document.to_string()
}

fn pointed_at(channel: usize, pointer: &str) -> String {
    dialled(|document| {
        document["animations"][0]["channels"][channel]["target"]["extensions"]["KHR_animation_pointer"]
            ["pointer"] = json!(pointer);
    })
}

fn at(model: &Model, seconds: f32) -> impl Fn(Turns) -> f32 {
    let said = model.rig.dials_under(
        &[Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }],
        &[],
    );
    let turns: Vec<Turns> = model.rig.dials.iter().map(|dial| dial.turns).collect();

    move |asked| {
        said[turns
            .iter()
            .position(|turns| *turns == asked)
            .expect("a dial")]
    }
}

const fn of(material: u32, what: OfAMaterial) -> Turns {
    Turns::Material { material, what }
}

const fn shines(lamp: u32, what: OfALamp) -> Turns {
    Turns::Lamp { lamp, what }
}

#[test]
fn a_clip_moves_what_its_pointers_name() {
    let model = Bench::set_up().model(DIALLED).expect("a model");

    let clip = &model.rig.clips[0];
    let half_way = at(&model, 0.5);
    let last = at(&model, 2.0);

    assert_eq!([clip.tracks.len(), clip.weighings.len()], [1, 0]);
    assert!((clip.seconds - 2.0).abs() < f32::EPSILON);

    for (turns, expected) in [
        (of(0, OfAMaterial::Colour(0)), 0.5),
        (of(0, OfAMaterial::Colour(3)), 0.625),
        (of(0, OfAMaterial::Metalness), 0.5),
        (of(0, OfAMaterial::Glow(1)), 0.25),
        (of(0, OfAMaterial::GlowsTimes), 4.0),
        (of(0, OfAMaterial::Transmission), 0.5),
        (of(1, OfAMaterial::CutBelow), 0.5),
        (of(1, OfAMaterial::StandsOut), 1.0),
        (shines(0, OfALamp::Strength), 50.0),
        (shines(1, OfALamp::Strength), 50.0),
        (shines(1, OfALamp::Colour(2)), 0.5),
    ] {
        assert!((half_way(turns) - expected).abs() < 1e-5, "{turns:?}");
    }

    assert!((last(of(0, OfAMaterial::Roughness)) - 0.25).abs() < 1e-5);
    assert!(last(of(1, OfAMaterial::StandsOut)).abs() < 1e-5);
}

#[test]
fn a_material_is_turned_to_what_its_dials_say_and_no_farther_than_it_may_go() {
    let model = Bench::set_up().model(DIALLED).expect("a model");
    let playing = [Playing {
        clip: 0,
        seconds: 1.0,
        share: 1.0,
    }];

    let turned = model.turned_materials(&model.rig.dials_under(&playing, &[]));
    let too_far = model.turned_materials(&vec![9.0; model.rig.dials.len()]);
    let at_rest = model.turned_materials(&model.rig.dials_at_rest());
    let farthest = model.materials_at_their_farthest();

    let [(0, sign), (1, cut)] = &turned[..] else {
        panic!("{turned:?}");
    };

    assert_eq!(sign.colour.factor, [0.0, 0.5, 1.0, 0.25]);
    assert_eq!(sign.glow.factor, [4.0, 2.0, 1.0]);
    assert_eq!(cut.cut, Cut::Below(0.75));
    assert_eq!(too_far[0].1.colour.factor, [1.0; 4]);
    assert_eq!(too_far[1].1.cut, Cut::Below(1.0));
    assert!(
        at_rest
            .iter()
            .all(|(number, material)| *material == model.materials[*number])
    );
    assert!(farthest[0].glow.factor[0] > 0.0 && farthest[0].transmission > 0.0);
}

#[test]
fn what_no_clip_moves_stays_as_the_document_says() {
    let model = Bench::set_up().model(DIALLED).expect("a model");

    let still = model.rig.dials_under(&[], &[]);

    assert_eq!(still, model.rig.dials_at_rest());
    assert_eq!(model.rig.dials.len(), 11 + 2 + 2 * 4);
}

#[test]
fn a_lamp_that_is_out_until_a_clip_lights_it_is_kept() {
    let bench = Bench::set_up();
    let moved = bench.model(DIALLED).expect("a model");
    let still = bench
        .model(&dialled(|document| {
            document["animations"] = json!([]);
        }))
        .expect("a model");

    assert_eq!(moved.lamps.len(), 2);
    assert!(
        moved
            .lamps
            .iter()
            .all(|lamp| lamp.light == Light::Lamp { candela: [0.0; 3] })
    );
    assert!(still.lamps.is_empty());
}

#[test]
fn a_material_a_clip_makes_clearer_is_not_taken_for_a_solid_one() {
    let bench = Bench::set_up();
    let cuts = |text: &str| {
        let model = bench.model(text).expect("a model");

        [0, 1].map(|material: usize| model.materials[material].cut)
    };

    assert_eq!(cuts(DIALLED), [Cut::ByChance, Cut::Below(0.5)]);
    assert_eq!(
        cuts(&dialled(|document| {
            document["animations"] = json!([]);
        })),
        [Cut::Nothing; 2]
    );
}

#[test]
fn a_pointer_at_what_the_document_does_not_have_is_refused_by_its_part() {
    let refused = |text: &str| Bench::set_up().model(text).expect_err("a wrong pointer");

    let no_material = refused(&pointed_at(1, "/materials/7/emissiveFactor"));
    let no_light = refused(&pointed_at(
        1,
        "/extensions/KHR_lights_punctual/lights/7/color",
    ));
    let no_pointer = refused(&dialled(|document| {
        document["animations"][0]["channels"][1]["target"]["extensions"] = json!({});
    }));

    assert!(
        matches!(
            no_material,
            Error::Missing {
                part: Part::Material,
                index: 7
            }
        ),
        "{no_material:?}"
    );
    assert!(
        matches!(
            no_light,
            Error::Missing {
                part: Part::Light,
                index: 7
            }
        ),
        "{no_light:?}"
    );
    assert!(
        matches!(no_pointer, Error::PointsNowhere { sampler: 1 }),
        "{no_pointer:?}"
    );
}

#[test]
fn a_pointer_at_what_is_not_moved_is_passed_over() {
    let whole = Bench::set_up().model(DIALLED).expect("a model");

    for pointer in [
        "",
        "/",
        "/materials",
        "/materials/0",
        "/materials/-1/emissiveFactor",
        "/materials/+0/emissiveFactor",
        "/materials/0/extensions/KHR_materials_ior/ior",
        "/materials/0/pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/offset",
        "/materials/0/alphaCutoff",
        "/materials/0/normalTexture/scale",
        "/nodes/0/extensions/KHR_node_visibility/visible",
        "/extensions/KHR_lights_punctual/lights/0/range",
    ] {
        let model = Bench::set_up()
            .model(&pointed_at(1, pointer))
            .unwrap_or_else(|error| panic!("{pointer}: {error}"));

        assert_eq!(
            model.rig.dials.len() + 4,
            whole.rig.dials.len(),
            "{pointer}"
        );
    }
}

#[test]
fn keys_that_are_not_one_for_every_moment_are_refused() {
    let text = dialled(|document| {
        let samplers = &mut document["animations"][0]["samplers"];

        samplers[1]["input"] = samplers[1]["output"].take();
        samplers[1]["output"] = json!(4);
    });

    assert!(Bench::set_up().model(&text).is_err());
}
