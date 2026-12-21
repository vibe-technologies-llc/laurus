use laurus_asset::{
    Cut, Error, Picture, Roughness, Surface, Swatch, cut_out, decoded, imported, rough_and_metal,
};

use crate::importing::{Bench, picture};

fn plain(width: u32, texel: [u8; 4]) -> Picture {
    Picture {
        width,
        height: 2,
        pixels: vec![texel; width as usize * 2],
    }
}

fn swatch() -> Swatch {
    Swatch {
        metres: [2.0, 1.5],
        colour: "colour.png".to_owned(),
        relief: Some("relief.png".to_owned()),
        rough: Some(Roughness::WithMetal("rough_and_metal.png".to_owned())),
        glow: Some("glow.png".to_owned()),
        is_cut: true,
    }
}

fn with_pictures() -> Bench {
    let bench = Bench::set_up();

    for name in ["colour", "relief", "rough_and_metal", "glow"] {
        bench.scratch.write(
            &format!("{name}.png"),
            &picture(|texel| if texel == 0 { 0 } else { 255 }),
        );
    }

    bench
}

#[test]
fn a_swatch_is_imported_as_wide_as_its_pictures_are_and_lies_on_the_ground() {
    let solid = Swatch {
        is_cut: false,
        ..swatch()
    };

    for (swatch, thick) in [(solid, 0.02), (swatch(), 0.0)] {
        lies_on_the_ground(&swatch, thick);
    }
}

fn lies_on_the_ground(swatch: &Swatch, thick: f32) {
    let bench = with_pictures();
    let path = bench
        .scratch
        .write("swatch.glb", &swatch.as_glb("Brick Floor"));

    let model = imported(&path, &bench.library).expect("a model").it;

    let [mesh] = &model.meshes[..] else {
        panic!("a swatch is {} meshes", model.meshes.len());
    };
    let corners: Vec<_> = mesh
        .corners
        .as_chunks()
        .0
        .iter()
        .map(|corner| mesh.grid.unpacked(corner))
        .collect();
    let reaches = |axis: usize| {
        corners
            .iter()
            .map(|corner| corner.position[axis])
            .fold([f32::MAX, f32::MIN], |[least, most], at| {
                [least.min(at), most.max(at)]
            })
    };

    let [across, up, along] = [0, 1, 2].map(reaches);

    for (reached, expected) in [(across, [-1.0, 1.0]), (along, [-0.75, 0.75])] {
        assert!((reached[0] - expected[0]).abs() < 1.0e-3, "{reached:?}");
        assert!((reached[1] - expected[1]).abs() < 1.0e-3, "{reached:?}");
    }

    assert!(
        up[0].abs() < 1.0e-3 && (up[1] - thick).abs() < 1.0e-3,
        "{up:?}"
    );

    let above: Vec<_> = corners
        .iter()
        .filter(|corner| corner.normal[1] > 0.9)
        .collect();

    assert_eq!(above.len(), 4);

    for corner in above {
        let expected = [
            corner.position[0] / 2.0 + 0.5,
            corner.position[2] / 1.5 + 0.5,
        ];

        assert!((corner.at[0] - expected[0]).abs() < 1.0e-3, "{corner:?}");
        assert!((corner.at[1] - expected[1]).abs() < 1.0e-3, "{corner:?}");
    }
}

#[test]
fn a_swatch_wears_every_picture_it_names() {
    let bench = with_pictures();
    let path = bench.scratch.write("swatch.glb", &swatch().as_glb("Metal"));

    let model = imported(&path, &bench.library).expect("a model").it;

    let material = &model.materials[model.meshes[0].material as usize];

    assert!(material.colour.texture.is_some());
    assert!(material.relief.texture.is_some());
    assert!(material.glow.texture.is_some());
    assert_eq!(material.cut, Cut::Below(0.5));
    assert!(matches!(
        material.surface,
        Surface::MetalAndRoughness {
            metalness: 1.0,
            roughness: 1.0,
            texture: Some(_),
        }
    ));
}

#[test]
fn a_swatch_of_a_colour_alone_is_no_metal() {
    let bench = with_pictures();
    let alone = Swatch {
        relief: None,
        rough: None,
        glow: None,
        is_cut: false,
        ..swatch()
    };
    let rough = Swatch {
        rough: Some(Roughness::Alone("rough_and_metal.png".to_owned())),
        ..alone.clone()
    };

    for (swatch, is_textured) in [(alone, false), (rough, true)] {
        let path = bench.scratch.write("swatch.glb", &swatch.as_glb("Plaster"));

        let model = imported(&path, &bench.library).expect("a model").it;
        let material = &model.materials[model.meshes[0].material as usize];

        let Surface::MetalAndRoughness {
            metalness, texture, ..
        } = material.surface
        else {
            panic!("{:?}", material.surface);
        };

        assert_eq!(metalness.to_bits(), 0.0_f32.to_bits());
        assert_eq!(texture.is_some(), is_textured);
        assert_eq!(material.cut, Cut::Nothing);
        assert!(material.relief.texture.is_none());
    }
}

#[test]
fn two_pictures_are_joined_texel_by_texel() {
    let rough = plain(3, [40, 1, 2, 255]);
    let metal = plain(3, [200, 3, 4, 255]);

    let worn = decoded(&rough_and_metal(&rough, &metal).expect("a picture")).expect("a png");
    let cut = decoded(&cut_out(&rough, &metal).expect("a picture")).expect("a png");

    assert_eq!([worn.width, worn.height], [3, 2]);
    assert_eq!(worn.pixels, vec![[255, 40, 200, 255]; 6]);
    assert_eq!(cut.pixels, vec![[40, 1, 2, 200]; 6]);
}

#[test]
fn pictures_of_uneven_sizes_are_not_joined() {
    let one = plain(3, [0; 4]);
    let other = plain(2, [0; 4]);

    assert!(matches!(
        rough_and_metal(&one, &other),
        Err(Error::UnevenPictures {
            size: [3, 2],
            others: [2, 2],
        })
    ));
}
