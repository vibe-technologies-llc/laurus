use laurus_asset::{Edged, Error, Part, Unsupported};
use laurus_core::{Edge, Edges};
use serde_json::{Value, json};

use crate::importing::{Bench, DOCUMENT};

const CLAMPED: u32 = 33_071;
const MIRRORED: u32 = 33_648;
const REPEATED: u32 = 10_497;
const CLAMPED_AS_LONG_AGO: u32 = 10_496;

fn square(changed: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(DOCUMENT).expect("a document");

    changed(&mut document);

    document.to_string()
}

fn wrapped(samplers: Value, of_each: [Option<usize>; 3]) -> String {
    square(|document| {
        document["samplers"] = samplers;
        document["textures"] = of_each
            .map(|sampler| match sampler {
                Some(sampler) => json!({ "source": 0, "sampler": sampler }),
                None => json!({ "source": 0 }),
            })
            .to_vec()
            .into();
        document["materials"][0]["pbrMetallicRoughness"]["metallicRoughnessTexture"]["index"] =
            json!(1);
        document["materials"][0]["emissiveTexture"] = json!({ "index": 2 });
    })
}

#[test]
fn each_use_of_a_texture_goes_on_past_its_edges_as_its_sampler_says() {
    let bench = Bench::set_up();
    let samplers = json!([
        { "wrapS": CLAMPED, "wrapT": MIRRORED, "magFilter": 9728 },
        { "wrapS": REPEATED },
        { "wrapT": CLAMPED },
    ]);
    let held_and_mirrored = Edges {
        across: Edge::Held,
        down: Edge::Mirrored,
    };
    let held_down = Edges {
        across: Edge::Repeated,
        down: Edge::Held,
    };

    let model = bench
        .model(&wrapped(samplers.clone(), [Some(0), Some(1), Some(2)]))
        .expect("a model");
    let alike = bench
        .model(&wrapped(samplers, [Some(1), None, Some(1)]))
        .expect("a model");

    let of = |place: Option<u32>| {
        let place = place.expect("a texture") as usize;

        match place.checked_sub(model.textures.len()) {
            Some(edged) => model.edged[edged],

            None => Edged {
                texture: place as u32,
                edges: Edges::REPEATED,
            },
        }
    };
    let material = model.materials[0];

    assert_eq!(of(material.colour.texture).edges, held_and_mirrored);
    assert_eq!(of(material.glow.texture).edges, held_down);
    assert_eq!(model.edged.len(), 2);
    assert_eq!(model.textures, alike.textures);
    assert!(alike.edged.is_empty());
}

#[test]
fn a_texture_used_past_its_edges_in_two_ways_is_kept_once() {
    let bench = Bench::set_up();
    let text = square(|document| {
        document["samplers"] = json!([{ "wrapS": CLAMPED }]);
        document["textures"] = json!([{ "source": 0 }, { "source": 0, "sampler": 0 }]);
        document["materials"][0]["emissiveTexture"] = json!({ "index": 0 });
        document["materials"][0]["extensions"]["KHR_materials_specular"] =
            json!({ "specularTexture": { "index": 1 } });
    });

    let model = bench.model(&text).expect("a model");
    let material = model.materials[0];

    let plain = material.glow.texture.expect("a texture");
    let [edged] = model.edged[..] else {
        panic!("{:?}", model.edged);
    };

    assert_eq!(edged.texture, plain);
    assert_eq!(
        material.reflects.strength.texture,
        Some(model.textures.len() as u32)
    );
}

#[test]
fn a_sampler_that_is_not_there_or_wraps_by_no_known_way_is_refused() {
    let bench = Bench::set_up();
    let refused = |samplers, of_each| bench.model(&wrapped(samplers, of_each)).err();

    assert!(matches!(
        refused(json!([{}]), [None, None, Some(1)]),
        Some(Error::Missing {
            part: Part::TextureSampler,
            index: 1
        })
    ));
    assert!(matches!(
        refused(
            json!([{ "wrapT": CLAMPED_AS_LONG_AGO }]),
            [None, Some(0), None]
        ),
        Some(Error::Unsupported(Unsupported::Wrap(CLAMPED_AS_LONG_AGO)))
    ));
}
