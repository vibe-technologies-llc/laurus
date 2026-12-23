use image_webp::{ColorType, WebPEncoder};
use imgio::{
    Format, Surface,
    basis::{BasisCodec, BasisEncodeOptions},
    ktx2::{BasisKtx2Options, encode_basis},
};
use laurus_asset::{
    Edged, Error, Model, Part, Picture, Role, Surface as Finished, Texture, Unsupported,
    as_small_webp, decoded,
};
use laurus_core::{Edge, Edges, Filter, Sampling};
use serde_json::{Value, json};

use crate::importing::{Bench, drawn, picture, square};

const CLAMPED: u32 = 33_071;
const MIRRORED: u32 = 33_648;
const REPEATED: u32 = 10_497;
const CLAMPED_AS_LONG_AGO: u32 = 10_496;
const NEAREST: u32 = 9_728;
const SMOOTHED: u32 = 9_729;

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

fn used(model: &Model, place: Option<u32>) -> Edged {
    let place = place.expect("a texture") as usize;

    match place.checked_sub(model.textures.len()) {
        Some(edged) => model.edged[edged],

        None => Edged {
            texture: place as u32,
            sampling: Sampling::SMOOTH_AND_REPEATED,
        },
    }
}

#[test]
fn each_use_of_a_texture_goes_on_past_its_edges_as_its_sampler_says() {
    let bench = Bench::set_up();
    let samplers = json!([
        { "wrapS": CLAMPED, "wrapT": MIRRORED, "magFilter": SMOOTHED },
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

    let material = model.materials[0];

    assert_eq!(
        used(&model, material.colour.texture).sampling,
        Sampling {
            edges: held_and_mirrored,
            filter: Filter::Smooth,
        }
    );
    assert_eq!(
        used(&model, material.glow.texture).sampling,
        Sampling {
            edges: held_down,
            filter: Filter::Smooth,
        }
    );
    assert_eq!(model.edged.len(), 2);
    assert_eq!(model.textures, alike.textures);
    assert!(alike.edged.is_empty());
}

#[test]
fn a_texture_whose_sampler_magnifies_it_to_the_nearest_texel_is_read_nearest_and_kept_once() {
    let bench = Bench::set_up();
    let samplers = json!([
        { "magFilter": NEAREST, "minFilter": 9_986 },
        { "magFilter": SMOOTHED },
        { "magFilter": NEAREST, "wrapS": CLAMPED },
    ]);

    let model = bench
        .model(&wrapped(samplers.clone(), [Some(0), Some(2), Some(1)]))
        .expect("a model");
    let smooth = bench
        .model(&wrapped(samplers, [Some(1), None, None]))
        .expect("a model");

    let material = model.materials[0];
    let colour = used(&model, material.colour.texture);
    let glow = used(&model, material.glow.texture);
    let Finished::MetalAndRoughness {
        texture: Some((surface, _)),
        ..
    } = material.surface
    else {
        panic!("{:?}", material.surface);
    };
    let surface = used(&model, Some(surface));

    assert_eq!(
        colour.sampling,
        Sampling {
            edges: Edges::REPEATED,
            filter: Filter::Nearest,
        }
    );
    assert_eq!(glow.sampling, Sampling::SMOOTH_AND_REPEATED);
    assert_eq!(
        surface.sampling,
        Sampling {
            edges: Edges {
                across: Edge::Held,
                down: Edge::Repeated,
            },
            filter: Filter::Nearest,
        }
    );
    assert_eq!(
        colour.texture,
        used(&smooth, smooth.materials[0].colour.texture).texture
    );
    assert_eq!(model.edged.len(), 2);
    assert_eq!(model.textures, smooth.textures);
    assert!(smooth.edged.is_empty());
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

const HELD_IN: [(&str, &str); 2] = [
    ("KHR_texture_basisu", "a picture.ktx2"),
    ("EXT_texture_webp", "a picture.webp"),
];

const fn faded(texel: usize) -> u8 {
    200 + (texel % 50) as u8
}

fn as_webp(bytes: &[u8]) -> Vec<u8> {
    let picture = decoded(bytes).expect("a picture");
    let mut webp = Vec::new();

    WebPEncoder::new(&mut webp)
        .encode(
            picture.pixels.as_flattened(),
            picture.width,
            picture.height,
            ColorType::Rgba8,
        )
        .expect("a WebP file");

    webp
}

fn as_ktx2(bytes: &[u8]) -> Vec<u8> {
    let picture = decoded(bytes).expect("a picture");
    let surface = Surface::new(
        Format::Rgba8Srgb,
        picture.width,
        picture.height,
        picture.pixels.as_flattened(),
    )
    .expect("a surface");
    let options = BasisEncodeOptions {
        codec: BasisCodec::UastcLdr4x4,
        threads: 1,
        ..BasisEncodeOptions::default()
    };

    encode_basis(&[surface], &options, &BasisKtx2Options::default())
        .expect("a KTX2 file")
        .to_vec()
}

fn held_by(extensions: &Value, has_a_fallback: bool) -> String {
    square(|document| {
        let mut texture = json!({ "extensions": extensions });

        if has_a_fallback {
            texture["source"] = json!(0);
        }

        document["textures"][0] = texture;
        document["images"] = json!([
            { "uri": "a%20picture.png" },
            { "uri": "a%20picture.ktx2" },
            { "uri": "a%20picture.webp" },
        ]);
        document["materials"][0]["alphaMode"] = json!("OPAQUE");
        document["extensionsRequired"] = json!(
            extensions
                .as_object()
                .expect("extensions")
                .keys()
                .collect::<Vec<_>>()
        );
    })
}

#[test]
fn a_texture_in_ktx2_or_webp_is_read_before_what_stands_in_for_it() {
    let bench = Bench::set_up();
    let drawn = picture(faded);

    for ((_, name), bytes) in HELD_IN.into_iter().zip([as_ktx2(&drawn), as_webp(&drawn)]) {
        bench.scratch.write(name, &bytes);
    }

    let colour_of = |extensions: Value, has_a_fallback| {
        let text = held_by(&extensions, has_a_fallback);
        let model = bench.model(&text).expect("a model");
        let place = model.materials[0].colour.texture.expect("a texture");

        bench
            .library
            .texture(&model.textures[place as usize])
            .expect("the texture on its shelf")
    };
    let cooked = |name: &str| {
        let bytes = std::fs::read(bench.scratch.path(name)).expect("its bytes");

        Texture::from_source(&bytes, Role::Colour).expect("a texture")
    };

    let [(basis, ktx2), (webp, lossless)] = HELD_IN;

    for has_a_fallback in [false, true] {
        assert_eq!(
            colour_of(json!({ basis: { "source": 1 } }), has_a_fallback),
            cooked(ktx2)
        );
        assert_eq!(
            colour_of(json!({ webp: { "source": 2 } }), has_a_fallback),
            cooked(lossless)
        );
    }

    assert_eq!(
        colour_of(
            json!({ webp: { "source": 2 }, basis: { "source": 1 } }),
            true
        ),
        cooked(ktx2)
    );
    assert_eq!(
        cooked(lossless),
        Texture::from_source(&drawn, Role::Colour).expect("a texture")
    );
}

const TILTS: [[u8; 4]; 2] = [[190, 128, 239, 255], [66, 128, 239, 255]];

fn over_a_relief(changed: impl FnOnce(&mut Value)) -> String {
    square(|document| {
        document["images"] = json!([{ "uri": "a%20picture.png" }, { "uri": "relief.png" }]);
        document["textures"] = json!([{ "source": 0 }, { "source": 1 }]);
        document["materials"][0] = json!({
            "pbrMetallicRoughness": { "metallicRoughnessTexture": { "index": 0 } },
            "normalTexture": { "index": 1 },
        });
        changed(&mut document["materials"][0]);
    })
}

#[test]
fn a_finish_is_cooked_over_the_relief_of_its_material_only_where_both_are_laid_alike() {
    let bench = Bench::set_up();

    bench
        .scratch
        .write("relief.png", &drawn(|texel| TILTS[texel % 2]));

    let finish_of = |text: String| {
        let model = bench.model(&text).expect("a model");

        let Finished::MetalAndRoughness {
            texture: Some((surface, _)),
            ..
        } = model.materials[0].surface
        else {
            panic!("{:?}", model.materials[0].surface);
        };

        model.textures[surface as usize]
    };

    let alone = finish_of(over_a_relief(|material| {
        material["normalTexture"] = Value::Null;
    }));
    let over = finish_of(over_a_relief(|_| {}));

    let as_it_is_alone: [fn(&mut Value); 3] = [
        |material| material["normalTexture"]["scale"] = json!(0.0),
        |material| material["normalTexture"]["texCoord"] = json!(1),
        |material| {
            material["normalTexture"]["extensions"] =
                json!({ "KHR_texture_transform": { "scale": [2.0, 2.0] } });
        },
    ];

    assert_ne!(over, alone);
    assert_ne!(
        over,
        finish_of(over_a_relief(|material| {
            material["normalTexture"]["scale"] = json!(0.5);
        }))
    );

    for changed in as_it_is_alone {
        assert_eq!(finish_of(over_a_relief(changed)), alone);
    }

    let [over, alone] = [over, alone].map(|name| bench.library.texture(&name).expect("a finish"));

    assert_eq!(over.levels[0], alone.levels[0]);
    assert_ne!(over.levels[1..], alone.levels[1..]);
}

#[test]
fn a_picture_made_small_is_read_back_about_as_it_was() {
    const OFF_AT_MOST: u8 = 12;

    let whole = Picture {
        width: 64,
        height: 48,
        pixels: (0..64 * 48)
            .map(|texel| {
                let across = (texel % 64) as u8 * 3;
                let down = (texel / 64) as u8 * 4;

                [across, down, 90, 255]
            })
            .collect(),
    };

    let small = as_small_webp(&whole, 90).expect("a WebP file");
    let read = decoded(&small).expect("a picture");

    let furthest = whole
        .pixels
        .iter()
        .flatten()
        .zip(read.pixels.iter().flatten())
        .map(|(was, is)| was.abs_diff(*is))
        .max();

    assert_eq!((read.width, read.height), (whole.width, whole.height));
    assert!(small.len() < whole.pixels.len());
    assert!(
        furthest.is_some_and(|off| off <= OFF_AT_MOST),
        "{furthest:?}"
    );
}
