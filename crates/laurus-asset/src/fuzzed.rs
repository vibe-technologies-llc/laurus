mod brought;
mod lamps;
mod skies;
mod small;
mod tables;
mod tailored;

use std::{
    fs,
    io::{Cursor, Read as _, Seek as _, SeekFrom},
    path::{Component, Path},
    time::Duration,
};

use imgio::{
    Format,
    basis::BasisCodec,
    ktx2::{Supercompression, WriteOptions},
};
use laurus_core::{BYTES_OF_A_CORNER, Coding, Further, Seen, Through};
use laurus_fuzz::{Fuzzer, Scratch, Verdict};

use crate::{
    aseprite::{self, Film, is_aseprite, laid_in},
    breaking::{Cutting, chipped},
    brought::{imported, links_of},
    cells::{Cells, ReadAs},
    dds,
    files::{self, Opened},
    folder::Folder,
    ktx2::{
        self, Held,
        tests::{ZSTD, around_blocks, by_basis, sloped},
    },
    library::{
        Library, portrait_in,
        shelf::{MODELS, PORTRAITS, SURFACES, TEXTURES},
        sweep::{is_of_an_unfinished_one, named_as_ours},
    },
    loose_sheet::LooseSheet,
    model::{
        Mesh, Model,
        pages::{
            Paged,
            tests::{
                pressed_before_any_had_a_sheen, pressed_before_any_head_was_measured,
                pressed_before_any_was_of_pieces, pressed_before_any_was_polished,
                pressed_before_light_seeped, pressed_before_pieces_broke_further,
                pressed_before_slots_were_named, pressed_before_stuff_was_told,
                with_right_digests as with_right_digests_of_pages,
            },
        },
        tests::{
            BYTES_OF_NO_CHIPS, BYTES_OF_NO_DIALS, BYTES_OF_NO_MORPHS, BYTES_OF_NO_PAGES,
            BYTES_OF_NO_VARIANTS, BYTES_OF_NOTHING_BESIDE, BYTES_OF_TEXTURES_THAT_REPEAT,
            BYTES_OF_THE_CLUMPS, BYTES_SINCE_HIERARCHIES, before_any_came_in_pages,
            before_any_had_dials, before_any_had_variants, before_any_was_cut,
            before_anything_stood_beside, before_edges_were_told_apart, before_meshes_had_morphs,
            one_of_everything, pressed_before_any_came_in_pages, with_a_hierarchy,
        },
    },
    pack::{Layout, Pack, Packing, sealing::with_right_digests},
    packed::Writer,
    picture::{
        Coloured,
        coloured::tests::{
            jpeg_with, of_a_power, of_a_table, of_pieces, profile_of, profile_of_adobe_rgb,
            told_by_codes_and_by_gamma, webp_with, with_a_profile,
        },
        decoded, profile, shown_in_srgb,
        tests::{as_webp, in_a_canvas},
    },
    plain::Plain,
    rig::Playing,
    stored::{BYTES_OF_A_HEADER, Kind, Step, header_of, write_stored},
    terrain::Heights,
    texture::{
        self, Bumps, FinishTimes, Over, Role, Since, Texture,
        apart::tests::{in_one_piece, with_right_digests as with_right_digests_of_levels},
        is_in_blocks, longest_side_of,
    },
    worked::{SurfaceWorked, tests::one_of_each},
};

const SQUARE: &str = include_str!("../tests/square.gltf");
const HELD: &str = include_str!("../tests/held.gltf");
const MORPHED: &str = include_str!("../tests/morphed.gltf");
const VARIED: &str = include_str!("../tests/varied.gltf");
const DIALLED: &str = include_str!("../tests/dialled.gltf");
const JPEGS: [&[u8]; 3] = [
    include_bytes!("../tests/coloured.jpg"),
    include_bytes!("../tests/progressive.jpg"),
    include_bytes!("../tests/grey.jpg"),
];
const LARGEST_PICTURE: u64 = 3 << 30;
const LONG_ENOUGH_FOR_THE_LARGEST_PICTURE: Duration = Duration::from_secs(8);
const BC5: u32 = 83;
const BC7: u32 = 98;

fn png_of(colour: png::ColorType, depth: png::BitDepth, samples: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, 8, 4);

    encoder.set_color(colour);
    encoder.set_depth(depth);

    if colour == png::ColorType::Indexed {
        encoder.set_palette(vec![10, 20, 30, 40, 50, 60]);
        encoder.set_trns(vec![0, 255]);
    }

    let mut writer = encoder.write_header().expect("a header");

    writer.write_image_data(samples).expect("samples");
    drop(writer);
    bytes
}

fn pngs() -> Vec<Vec<u8>> {
    let counted: Vec<u8> = (0..=255).collect();

    vec![
        png_of(png::ColorType::Rgba, png::BitDepth::Eight, &counted[..128]),
        png_of(png::ColorType::Rgb, png::BitDepth::Eight, &counted[..96]),
        png_of(
            png::ColorType::Grayscale,
            png::BitDepth::Sixteen,
            &counted[..64],
        ),
        png_of(
            png::ColorType::GrayscaleAlpha,
            png::BitDepth::Eight,
            &counted[..64],
        ),
        png_of(
            png::ColorType::Indexed,
            png::BitDepth::One,
            &[0xA5, 0x0F, 0, 255],
        ),
    ]
}

fn png_with_right_sums(bytes: &[u8]) -> Vec<u8> {
    const SIGNATURE: usize = 8;
    const AROUND_A_CHUNK: usize = 12;

    let mut whole = bytes.to_vec();
    let mut at = SIGNATURE;

    while let Some(length) = whole.get(at..).and_then(|rest| rest.first_chunk::<4>()) {
        let length = u32::from_be_bytes(*length) as usize;
        let Some(end) = at
            .checked_add(length)
            .and_then(|end| end.checked_add(AROUND_A_CHUNK))
            .filter(|end| *end <= whole.len())
        else {
            break;
        };

        let sum = crc_of(&whole[at + 4..end - 4]);

        whole[end - 4..end].copy_from_slice(&sum.to_be_bytes());
        at = end;
    }

    whole
}

fn crc_of(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xEDB8_8320 & (sum & 1).wrapping_neg())
        })
    })
}

fn dds_of(width: u32, height: u32, format: u32, blocks: usize) -> Vec<u8> {
    let mut bytes = b"DDS ".to_vec();

    bytes.resize(148, 0);

    for (at, number) in [
        (12, height),
        (16, width),
        (28, Coding::most_levels(width, height)),
        (84, u32::from_le_bytes(*b"DX10")),
        (128, format),
        (132, 3),
        (140, 1),
    ] {
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    bytes.extend((0..blocks * 16).map(|byte| byte as u8));
    bytes
}

fn ddses() -> [Vec<u8>; 2] {
    [dds_of(8, 8, BC7, 4 + 1 + 1 + 1), dds_of(4, 4, BC5, 3)]
}

fn sealed(bytes: &[u8], kind: Kind, steps: &[Step]) -> Vec<u8> {
    match bytes.split_at_checked(BYTES_OF_A_HEADER) {
        Some((_, payload)) => [&header_of(kind, steps, payload), payload].concat(),
        None => bytes.to_vec(),
    }
}

fn poses(model: &Model) {
    for clip in 0..=model.rig.clips.len() {
        for seconds in [0.0, 0.7, -1.0, f32::MAX] {
            let playing = [Playing {
                clip,
                seconds,
                share: 1.0,
            }];
            let stands = model.rig.stands(&playing);
            let weights = model.rig.weights_under(&playing, &[]);

            assert_eq!(weights.len(), model.rig.morphs.len());
            assert_eq!(
                model.rig.dials_under(&playing, &[]).len(),
                model.rig.dials.len()
            );

            for skin in 0..=model.rig.skins.len() {
                model.rig.bends(skin, &stands);
            }
        }
    }
}

fn hierarchy_holds(mesh: &Mesh) {
    let corners = mesh.corners.len() / BYTES_OF_A_CORNER;

    for (from, pixels) in [
        ([0.0; 3], 0.0),
        ([5.0, 1.0, -3.0], 1.0),
        ([f32::MAX; 3], 1e9),
    ] {
        let seen = Seen::by_an_eye(from, 1.0, 1080.0, pixels);

        for cluster in mesh.hierarchy.cut(&seen) {
            assert!(
                cluster
                    .indices()
                    .flatten()
                    .all(|corner| (corner as usize) < corners)
            );
        }
    }
}

fn model_holds(model: &Model) {
    let again = Model::unpacked(&model.packed()).expect("what was packed is read again");

    assert_eq!(&again, model);

    for mesh in &model.meshes {
        let corners: usize = mesh.each_clump().map(|clump| clump.corners.len()).sum();

        assert_eq!(corners, mesh.corners.len());

        hierarchy_holds(mesh);
    }

    poses(model);
}

fn pieces_hold(model: &Model) {
    for (through, further) in [
        (None, None),
        (Through::written_as([0.3, -0.2, 0.9]), Further::of(1, 3)),
    ] {
        let cutting = Cutting::into(5, 3)
            .seen_through(through)
            .breaking_further(further);

        let Ok(cut) = chipped(model, cutting) else {
            continue;
        };
        let both = model.clone().beside_its_chips(cut);

        assert_eq!(
            Model::unpacked(&both.packed()).expect("a model beside its pieces"),
            both
        );
    }
}

fn variants_hold(model: &Model) {
    for variant in &model.variants {
        let mut dressed = model.clone();

        assert_eq!(dressed.wears(&variant.name), Ok(()));

        model_holds(&dressed);
    }
}

fn texture_holds(texture: &Texture) {
    let again = Texture::unpacked(&texture.packed()).expect("what was packed is read again");

    assert_eq!(&again, texture);
}

#[test]
fn a_model_of_any_bytes_is_whole_or_refused() {
    let scratch = Scratch::made();
    let block = scratch.write("block.glb", &Plain::Box.as_glb());
    let library = Library::in_folder(scratch.path("library"));

    let closed = imported(&block, &library).expect("a block").it;

    let models = [
        with_a_hierarchy(),
        one_of_everything(),
        Model::default(),
        closed,
    ];

    Fuzzer::of_bytes(models.map(|model| model.packed())).each(|bytes| {
        let read = Model::unpacked(bytes);

        if let Ok(model) = &read {
            model_holds(model);
            pieces_hold(model);
            variants_hold(model);
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_is_pressed_of_any_bytes_comes_out_whole_or_is_refused() {
    let models = [with_a_hierarchy(), one_of_everything(), Model::default()];

    let scratch = Scratch::made();
    let path = scratch.path("pressed");

    Fuzzer::of_bytes(models.map(|model| model.pressed()))
        .sealed_by(with_right_digests_of_pages)
        .each(|bytes| {
            let read = Model::unpressed(bytes);

            fs::write(&path, bytes).expect("a scratch file");

            let paged = Paged::read(&path, 0, bytes.len() as u64)
                .map_err(|_| ())
                .and_then(|paged| paged.map_err(|_| ()));

            if let Ok(model) = &read {
                let again = Model::unpressed(&model.pressed()).expect("what was pressed");

                model_holds(model);

                assert!(again == *model);
                assert!(paged.as_ref().expect("a sound head").whole().ok().as_ref() == Some(model));
            }

            for pages in paged.iter().flat_map(|paged| paged.pages.iter().flatten()) {
                pages.stages();
                pages.count_off_by_at_most(0.1);
            }

            if let Ok(begun) = paged.map(|paged| paged.begun(&|_, _, _| 1))
                && let Ok(begun) = begun
            {
                model_holds(&begun);
            }

            Verdict::of(&read)
        });
}

fn in_cells(png: &[u8]) -> Texture {
    let read_as = ReadAs {
        role: Role::Colour,
        cells: Cells::Frames([2, 2]),
        ..Role::Colour.into()
    };
    let texture = Texture::from_source(png, read_as).expect("a texture");

    assert!(texture.laid.is_some());

    texture
}

#[test]
fn a_texture_of_any_bytes_is_whole_or_refused() {
    let textures = pngs()
        .into_iter()
        .map(|png| Texture::from_source(&png, Role::Colour).expect("a texture"))
        .chain([in_cells(&pngs()[0])])
        .chain(ddses().map(|dds| dds::read(&dds).expect("a texture")));

    Fuzzer::of_bytes(textures.map(|texture| texture.packed()))
        .sealed_by(with_right_digests_of_levels)
        .each(|bytes| {
            let read = Texture::unpacked(bytes);

            for since in [Since::Level(1), Since::SidesOf(1)] {
                let coarser = texture::read(&mut Cursor::new(bytes), bytes.len() as u64, since);

                if let Ok(texture) = &read {
                    assert_eq!(
                        coarser.expect("levels of a whole texture"),
                        texture.clone().since(since)
                    );
                }
            }

            if let Ok(texture) = &read {
                texture_holds(texture);
                texture.least_alpha();
                texture.metalness();

                if let Some(laid) = &texture.laid {
                    laid.corners_of(0);
                    laid.corners_of(u32::MAX);
                }
            }

            Verdict::of(&read)
        });
}

#[test]
fn a_file_on_a_shelf_is_whole_stepped_up_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("stored");

    let pressed = with_a_hierarchy().pressed();
    let png = &pngs()[0];
    let texture = Texture::from_source(png, Role::Colour).expect("a texture");

    let before_hierarchies = before_anything_stood_beside().packed();
    let before_hierarchies =
        &before_hierarchies[..before_hierarchies.len() - BYTES_SINCE_HIERARCHIES];
    let before_edges = before_edges_were_told_apart(with_a_hierarchy()).packed();
    let before_edges = &before_edges[..before_edges.len() - BYTES_OF_TEXTURES_THAT_REPEAT];
    let before_morphs = before_meshes_had_morphs(with_a_hierarchy()).packed();
    let before_morphs = &before_morphs[..before_morphs.len() - BYTES_OF_NO_MORPHS];
    let before_chips = before_any_was_cut(with_a_hierarchy()).packed();
    let before_chips = &before_chips[..before_chips.len() - BYTES_OF_NO_CHIPS];
    let before_variants = before_any_had_variants(with_a_hierarchy()).packed();
    let before_variants = &before_variants[..before_variants.len() - BYTES_OF_NO_VARIANTS];
    let before_dials = before_any_had_dials(with_a_hierarchy()).packed();
    let before_dials = &before_dials[..before_dials.len() - BYTES_OF_NO_DIALS];
    let before_pressed = before_any_came_in_pages(with_a_hierarchy()).packed();
    let before_pressed = &before_pressed[..before_pressed.len() - BYTES_OF_NO_PAGES];
    let before_pages = pressed_before_any_came_in_pages(with_a_hierarchy());
    let before_stuff = pressed_before_stuff_was_told(with_a_hierarchy());
    let before_slots = pressed_before_slots_were_named(with_a_hierarchy());
    let before_levels = pressed_before_pieces_broke_further(with_a_hierarchy());
    let before_sheens = pressed_before_any_had_a_sheen(with_a_hierarchy());
    let before_seepings = pressed_before_light_seeped(with_a_hierarchy());
    let before_polishes = pressed_before_any_was_polished(with_a_hierarchy());
    let before_skulls = pressed_before_any_head_was_measured(with_a_hierarchy());
    let before_pieces = pressed_before_any_was_of_pieces(with_a_hierarchy());
    let before_besides = &before_hierarchies[..before_hierarchies.len() - BYTES_OF_NOTHING_BESIDE];
    let before_clumps = &before_besides[..before_besides.len() - BYTES_OF_THE_CLUMPS];
    let saying_how = |older: &[u8]| [&[1, 0, 0, 0, 2, 0, 0, 0], older].concat();

    let [
        saying_before_besides,
        saying_before_hierarchies,
        saying_before_edges,
        saying_before_morphs,
        saying_before_chips,
        saying_before_variants,
        saying_before_dials,
        saying_before_pressed,
        saying_before_pages,
        saying_before_stuff,
        saying_before_slots,
        saying_before_levels,
        saying_before_sheens,
        saying_before_seepings,
        saying_before_polishes,
        saying_before_skulls,
        saying_before_pieces,
    ] = [
        before_besides,
        before_hierarchies,
        before_edges,
        before_morphs,
        before_chips,
        before_variants,
        before_dials,
        before_pressed,
        &before_pages,
        &before_stuff,
        &before_slots,
        &before_levels,
        &before_sheens,
        &before_seepings,
        &before_polishes,
        &before_skulls,
        &before_pieces,
    ]
    .map(saying_how);

    let mut seeds = Vec::new();

    let mut kept = |write: &dyn Fn()| {
        write();
        seeds.push(fs::read(&path).expect("what was kept"));
    };

    kept(&|| MODELS.keeps(&path, &pressed).expect("a model is kept"));
    kept(&|| {
        TEXTURES
            .keeps(&path, &texture.packed())
            .expect("a texture is kept")
    });

    for (steps, older) in [
        before_clumps,
        before_besides,
        &saying_before_besides,
        &saying_before_hierarchies,
        &saying_before_edges,
        &saying_before_morphs,
        &saying_before_chips,
        &saying_before_variants,
        &saying_before_dials,
        &saying_before_pressed,
        &saying_before_pages,
        &saying_before_stuff,
        &saying_before_slots,
        &saying_before_levels,
        &saying_before_sheens,
        &saying_before_seepings,
        &saying_before_polishes,
        &saying_before_skulls,
        &saying_before_pieces,
    ]
    .into_iter()
    .enumerate()
    {
        kept(&|| {
            write_stored(&path, Kind::Model, &MODELS.steps[..steps], older)
                .expect("an older model is kept");
        });
    }

    let in_one_piece = in_one_piece(&texture);
    let in_one_piece_saying_how = [&[1, 0, 0, 0], &in_one_piece[..]].concat();

    for (steps, older) in [&in_one_piece, &in_one_piece_saying_how]
        .into_iter()
        .enumerate()
    {
        kept(&|| {
            write_stored(&path, Kind::Texture, &TEXTURES.steps[..steps], older)
                .expect("an older texture is kept");
        });
    }

    Fuzzer::of_bytes(seeds)
        .sealed_by(|bytes| {
            let newest = |kind, steps: &[Step]| sealed(bytes, kind, steps);
            let mut whole = if bytes.get(8) == Some(&b'M') {
                newest(Kind::Model, &[])
            } else {
                newest(Kind::Texture, &[])
            };

            if let (Some(version), Some(asked)) = (whole.get_mut(12..16), bytes.get(12..16)) {
                version.copy_from_slice(asked);
            }

            whole
        })
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            MODELS.looks(&path).expect("a file that is there");
            TEXTURES.looks(&path).expect("a file that is there");

            let model = MODELS.looked_into(&path, Model::unpressed);
            let texture = TEXTURES.looked_into(&path, Texture::unpacked);

            let in_pages = MODELS.in_pages(&path).and_then(|paged| paged.whole());

            if let Ok(model) = &model {
                model_holds(model);

                assert!(in_pages.expect("a model read by its pages") == *model);
            }

            if let Ok(texture) = &texture {
                texture_holds(texture);

                for since in [Since::Level(0), Since::Level(1)] {
                    assert_eq!(
                        TEXTURES
                            .texture_since(&path, since)
                            .expect("a texture read by its levels"),
                        texture.clone().since(since)
                    );
                }
            } else {
                TEXTURES.texture_since(&path, Since::Level(0)).ok();
            }

            match (model, texture) {
                (Err(not_a_model), Err(not_a_texture)) => {
                    Verdict::refused_for(&(not_a_model, not_a_texture))
                }

                _ => Verdict::Taken,
            }
        });
}

#[test]
fn a_portrait_of_any_bytes_is_a_picture_or_refused() {
    const BYTES_THAT_SAY_HOW: usize = 4;

    let scratch = Scratch::made();
    let path = scratch.path("portrait");
    let before_the_picture = BYTES_OF_A_HEADER + BYTES_THAT_SAY_HOW;

    let seeds: Vec<Vec<u8>> = pngs()
        .iter()
        .map(|png| {
            PORTRAITS.keeps(&path, png).expect("a portrait is kept");

            fs::read(&path).expect("what was kept")
        })
        .collect();

    Fuzzer::of_bytes(seeds)
        .sealed_by(|bytes| match bytes.split_at_checked(before_the_picture) {
            Some((before, png)) => sealed(
                &[before, &png_with_right_sums(png)].concat(),
                Kind::Portrait,
                &[],
            ),

            None => bytes.to_vec(),
        })
        .within(LARGEST_PICTURE)
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            PORTRAITS.looks(&path).expect("a file that is there");

            let read = PORTRAITS.looked_into(&path, portrait_in);

            if let Ok(picture) = &read {
                assert_eq!(
                    picture.pixels.len(),
                    picture.width as usize * picture.height as usize
                );
            }

            Verdict::of(&read.map(|_| ()))
        });
}

fn pack_before_lengths_were_stored() -> Vec<u8> {
    let inside = b"the only file";
    let mut index = Writer::default();

    index.each(&["only.txt"], |index, name| {
        index.bytes(name.as_bytes());
        index.long(inside.len() as u64);
        index.bytes(blake3::hash(inside).as_bytes());
    });

    let index = index.done();

    [&header_of(Kind::Pack, &[], &index)[..], &index, inside].concat()
}

#[test]
fn a_pack_of_any_bytes_is_read_to_its_end_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("game.laurus");

    let packing = |name: &str, bytes: &[u8]| Packing {
        name: name.to_owned(),
        from: scratch.write(&name.replace('/', "-"), bytes),
    };
    let mut noise = vec![0; 5000];

    blake3::Hasher::new().finalize_xof().fill(&mut noise);

    let packed = [
        packing("project.toml", b"name = \"a game\"\n"),
        packing("sounds/long.wav", &noise),
        packing("empty", b""),
    ];

    Pack::written(&path, &packed).expect("a pack");

    let fresh = fs::read(&path).expect("the pack");
    let changed = [
        packing("project.toml", b"name = \"a game of another name\"\n"),
        packing("sounds/long.wav", &noise),
        packing("sounds/new.wav", &[9; 9000]),
    ];

    Pack::written_after(&path, &changed, Layout::Kept).expect("a pack with holes");

    let holed = fs::read(&path).expect("the pack");

    assert!(Pack::opened(&path).expect("a pack").bytes_in_holes() > 0);

    let seeds = [fresh, holed, pack_before_lengths_were_stored()];

    Fuzzer::of_bytes(seeds)
        .sealed_by(with_right_digests)
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            let read = Pack::opened(&path);

            if let Ok(pack) = &read {
                for name in pack.names() {
                    reads(pack, name);
                }
            }

            Verdict::of(&read)
        });
}

fn reads(pack: &Pack, name: &str) {
    let file = || pack.file(name).expect("a file the pack names");
    let length = file().length();

    assert!(stays_inside(Path::new(name)), "{name}");
    assert_eq!(pack.bytes_of(name), Some(length));

    let Ok(whole) = files::whole(Opened::Packed(file())) else {
        return;
    };

    assert_eq!(whole.len() as u64, length);

    for at in [0, length / 2, length.saturating_sub(1), length, u64::MAX] {
        let mut file = file();
        let mut byte = [0];

        file.seek(SeekFrom::Start(at)).expect("any place");

        let count = file.read(&mut byte).expect("what was whole");

        assert_eq!(count == 1, at < length);
        assert!(count == 0 || byte[0] == whole[at as usize]);
    }
}

#[test]
fn a_png_of_any_bytes_is_a_picture_or_refused() {
    let of_a_profile = with_a_profile(&profile_of_adobe_rgb(&of_a_power(2.2)));
    let seeds = pngs()
        .into_iter()
        .chain(told_by_codes_and_by_gamma())
        .chain([of_a_profile]);

    Fuzzer::of_bytes(seeds)
        .sealed_by(png_with_right_sums)
        .within(LARGEST_PICTURE)
        .each(is_a_picture);
}

#[test]
fn a_jpeg_of_any_bytes_is_a_picture_or_refused() {
    let of_a_profile = jpeg_with(&profile_of_adobe_rgb(&of_a_power(2.2)));

    Fuzzer::of_bytes(JPEGS.map(<[u8]>::to_vec).into_iter().chain([of_a_profile]))
        .within(LARGEST_PICTURE)
        .each(is_a_picture);
}

#[test]
fn a_profile_of_any_bytes_is_a_space_of_finite_colours_or_told_why_not() {
    const LEAST_OF_A_PROFILE: usize = 128;

    let grey = profile_of(b"GRAY", &[(b"kTRC", of_a_table(1.8))]);
    let seeds = [
        of_a_power(2.2),
        of_a_table(1.8),
        of_pieces(3, &[2.4, 0.947_9, 0.052_1, 0.077_4, 0.040_45]),
        of_pieces(4, &[2.4, 0.947_9, 0.052_1, 0.077_4, 0.040_45, 0.01, 0.01]),
    ]
    .map(|curve| profile_of_adobe_rgb(&curve))
    .into_iter()
    .chain([grey]);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = profile::read(bytes);

        if let Ok(space) = &read {
            assert!(bytes.len() > LEAST_OF_A_PROFILE);

            for step in [0.0, 0.2, 0.6, 1.0] {
                let lit = space.working([0, 1, 2].map(|part| space.channel(part, step)));

                assert!(lit.iter().all(|part| part.is_finite()), "{lit:?}");
            }

            assert!(space.taken_into(space.narrowest()).is_some());
        }

        Verdict::of(&read)
    });
}

fn is_a_picture(bytes: &[u8]) -> Verdict {
    const SMALL_ENOUGH_TO_COOK: usize = 64 * 64;

    let read = decoded(bytes);

    if let Ok(picture) = &read {
        assert_eq!(
            picture.pixels.len(),
            picture.width as usize * picture.height as usize
        );

        if picture.pixels.len() <= SMALL_ENOUGH_TO_COOK {
            for role in [Role::Normal, Role::CutColour { below: 128 }] {
                texture_holds(&Texture::from_source(bytes, role).expect("a picture is cooked"));
            }

            let seen = shown_in_srgb(bytes).expect("a picture is seen");

            assert_eq!(seen.pixels.len(), picture.pixels.len());
        }
    }

    Verdict::of(&read.map(|_| ()))
}

fn levels_of_our_own_hold(blocks: &[u8]) {
    if !is_in_blocks(blocks) {
        return;
    }

    for (role, cells) in [
        (Role::Colour, Cells::Frames([2, 1])),
        (Role::Normal, Cells::Adjoining([1, 1])),
    ] {
        let read_as = ReadAs {
            role,
            cells,
            ..role.into()
        };

        texture_holds(&Texture::from_source(blocks, read_as).expect("what was read already"));
    }
}

fn a_finish_holds_over(bytes: &[u8]) {
    let [blocks, _] = ddses();

    for (finish, relief) in [(&blocks[..], bytes), (bytes, &blocks[..])] {
        for times in [FinishTimes::Roughness(1.0), FinishTimes::Gloss(0.5)] {
            let bumps = Bumps::that_stand_out(2.0, times).expect("bumps");
            let over = Some(Over { relief, bumps });

            if let Ok(texture) = Texture::from_source_over(finish, Role::Colour, over) {
                texture_holds(&texture);
            }
        }
    }
}

fn is_held_to_a_side(bytes: &[u8], texture: &Texture) {
    const MOST: u32 = 8;

    let held = texture.clone().held_to(MOST, Role::Colour);

    texture_holds(&held);

    assert_eq!(
        longest_side_of(bytes),
        Some(texture.width.max(texture.height))
    );
    assert!(held.width.max(held.height) <= MOST);
}

#[test]
fn a_dds_of_any_bytes_is_a_texture_or_refused() {
    Fuzzer::of_bytes(ddses()).each(|bytes| {
        let read = dds::read(bytes);

        if let Ok(texture) = &read {
            texture_holds(texture);
            levels_of_our_own_hold(bytes);

            if dds::is_dds(bytes) {
                is_held_to_a_side(bytes, texture);
            }
        }

        a_finish_holds_over(bytes);

        Verdict::of(&read)
    });
}

#[test]
fn a_webp_of_any_bytes_is_a_picture_or_refused() {
    let drawn = sloped(19, 9, true);
    let whole = [false, true].map(|is_lossy| as_webp(&drawn, is_lossy, true));
    let without_alpha = [false, true].map(|is_lossy| as_webp(&drawn, is_lossy, false));
    let around = in_a_canvas(&whole[0], 0, (19, 9));
    let of_a_profile = webp_with(&profile_of_adobe_rgb(&of_a_power(2.2)));

    Fuzzer::of_bytes(
        whole
            .into_iter()
            .chain(without_alpha)
            .chain([around, of_a_profile]),
    )
    .within(LARGEST_PICTURE)
    .no_longer_than(LONG_ENOUGH_FOR_THE_LARGEST_PICTURE)
    .each(is_a_picture);
}

#[test]
fn a_loose_sheet_of_any_picture_is_cut_apart_or_refused() {
    Fuzzer::of_bytes(pngs())
        .sealed_by(png_with_right_sums)
        .within(LARGEST_PICTURE)
        .no_longer_than(LONG_ENOUGH_FOR_THE_LARGEST_PICTURE)
        .each(|bytes| {
            let sheet = LooseSheet::of_a_source(bytes);

            if let Ok(sheet) = &sheet {
                let picture = decoded(bytes).expect("what was cut apart is a picture");
                let laid = sheet.laid(&picture, [0; 4]).expect("its own colour");
                let [wide, high] = [0, 1].map(|axis| sheet.cell[axis] * sheet.grid[axis]);

                assert_eq!([laid.width, laid.height], [wide, high]);
                assert_eq!(laid.pixels.len() as u64, u64::from(wide) * u64::from(high));
                assert!(sheet.count() <= sheet.grid[0] * sheet.grid[1]);
                assert!(sheet.frames.iter().all(|frame| {
                    frame.right <= picture.width
                        && frame.bottom <= picture.height
                        && frame.wide() <= sheet.cell[0]
                        && frame.high() <= sheet.cell[1]
                }));
            }

            Verdict::of(&sheet)
        });
}

#[test]
fn an_aseprite_of_any_bytes_is_a_picture_or_refused() {
    Fuzzer::of_bytes(aseprite::tests::of_every_kind())
        .within(LARGEST_PICTURE)
        .no_longer_than(LONG_ENOUGH_FOR_THE_LARGEST_PICTURE)
        .each(|bytes| {
            let film = Film::read(bytes);

            if let Ok(film) = &film
                && let Ok(laid) = laid_in(bytes, film.grid)
            {
                let [wide, high] = [0, 1].map(|axis| film.size[axis] * film.grid[axis]);

                assert_eq!([laid.width, laid.height], [wide, high]);
                assert_eq!(laid.pixels.len() as u64, u64::from(wide) * u64::from(high));
                assert!(film.frames() <= film.grid[0] * film.grid[1]);
                assert!(film.tags.iter().all(|tag| tag.from <= tag.to));
                assert!(film.tags.iter().all(|tag| tag.to < film.frames()));
                assert!(film.slices.each.iter().all(|slice| {
                    (0..film.frames()).all(|frame| {
                        film.slices
                            .pivot(&slice.name, frame)
                            .is_none_or(|shares| shares.iter().all(|share| share.is_finite()))
                    })
                }));
            }

            if is_aseprite(bytes) {
                is_a_picture(bytes);
            }

            Verdict::of(&film)
        });
}

fn ktx2s() -> Vec<Vec<u8>> {
    let drawn = sloped(18, 9, true);
    let packed = |codec, zstd| by_basis(&drawn, codec, zstd);
    let blocks = |format, bytes: &[usize], supercompression| {
        let levels: Vec<Vec<u8>> = bytes
            .iter()
            .map(|bytes| (0..*bytes).map(|byte| byte as u8 | 0x40).collect())
            .collect();

        around_blocks(
            format,
            (9, 5),
            &levels,
            &WriteOptions {
                supercompression,
                key_values: &[("KTXorientation", b"rd\0")],
            },
        )
    };

    vec![
        packed(BasisCodec::Etc1s, None),
        packed(BasisCodec::UastcLdr4x4, None),
        packed(BasisCodec::UastcLdr4x4, Some(3)),
        blocks(Format::Bc7Srgb, &[96, 16, 16, 16], Supercompression::None),
        blocks(Format::Bc7Unorm, &[96], ZSTD),
        blocks(Format::Bc5Unorm, &[96, 16], ZSTD),
        blocks(Format::Bc3Srgb, &[96, 16], ZSTD),
        blocks(Format::Bc1Unorm, &[48], Supercompression::None),
        blocks(Format::Bc4Unorm, &[48, 8], Supercompression::None),
    ]
}

#[test]
fn a_ktx2_of_any_bytes_is_a_texture_or_refused() {
    Fuzzer::of_bytes(ktx2s())
        .within(LARGEST_PICTURE)
        .no_longer_than(LONG_ENOUGH_FOR_THE_LARGEST_PICTURE)
        .each(|bytes| {
            if !ktx2::is_ktx2(bytes) {
                return Verdict::of(&decoded(bytes).map(|_| ()));
            }

            let read = ktx2::read(bytes);

            match &read {
                Ok(Held::Blocks(texture)) => {
                    texture_holds(texture);
                    levels_of_our_own_hold(bytes);
                    is_held_to_a_side(bytes, texture);
                }

                Ok(Held::Picture(Coloured { picture, .. })) => assert_eq!(
                    picture.pixels.len(),
                    picture.width as usize * picture.height as usize
                ),

                Err(_) => {}
            }

            Verdict::of(&read.map(|_| ()))
        });
}

#[test]
fn heights_of_any_bytes_are_ground_or_refused() {
    let made = Heights::made(9, 5, |x, z| (x + z) as f32 / 20.0);

    Fuzzer::of_bytes(pngs().into_iter().chain([made.as_png()]))
        .sealed_by(png_with_right_sums)
        .within(LARGEST_PICTURE)
        .each(|bytes| {
            let read = Heights::decoded(bytes);

            if let Ok(heights) = &read {
                for (x, z) in [(0.0, 0.0), (-1.0, 1e9), (f32::NAN, f32::INFINITY)] {
                    assert!((0.0..=1.0).contains(&heights.between(x, z)));
                }

                if heights.wide() < 256 && heights.deep() < 256 {
                    let again = Heights::decoded(&heights.as_png()).expect("heights as written");

                    assert_eq!(&again, heights);
                }
            }

            Verdict::of(&read.map(|_| ()))
        });
}

fn with_what_they_name(scratch: &Scratch) {
    let places: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let square: Vec<u8> = places
        .as_flattened()
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .chain([0, 0, 9, 9, 255, 0, 9, 9, 0, 255, 9, 9, 255, 255, 9, 9])
        .chain([0, 0, 1, 0, 2, 0, 3, 0])
        .collect();

    scratch.write("square.bin", &square);
    scratch.write("a picture.png", &pngs()[0]);
    scratch.write("blocks.dds", &ddses()[0]);
}

fn imports(path: &Path, shelved: &Path) -> Verdict {
    fs::remove_dir_all(shelved).ok();

    let links = links_of(path);
    let folder = path.parent().expect("a folder around the document");

    for link in links.iter().flatten() {
        let inside = link.strip_prefix(folder).expect("a link inside the folder");

        assert!(stays_inside(inside), "{}", link.display());
    }

    let library = Library::in_folder(shelved);
    let read = imported(path, &library);

    if let Ok(cooked) = &read {
        model_holds(&cooked.it);

        assert!(cooked.it.rig.pieces_are_whole());
    }

    Verdict::of(&read.map(|_| ()))
}

fn stays_inside(path: &Path) -> bool {
    path.components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

#[test]
fn a_gltf_document_of_any_words_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.gltf");
    let shelved = scratch.path("library");

    with_what_they_name(&scratch);

    let words = [
        "\"JOINTS_1\"",
        "\"KHR_draco_mesh_compression\"",
        "\"variants\": [0]",
        "\"material\": 2",
        "\"MASK\"",
        "\"/materials/0/emissiveFactor\"",
        "\"/materials/9/alphaCutoff\"",
        "\"/extensions/KHR_lights_punctual/lights/0/intensity\"",
        "\"CUBICSPLINE\"",
        "\"STEP\"",
        "\"../up.bin\"",
        "\"data:;base64,AAAA\"",
        "\"extensionsRequired\"",
        "\"normalized\"",
        "\"sparse\"",
        "\"byteStride\"",
        "\"sampler\": 0",
        "\"targets\": [{ \"POSITION\": 0 }]",
        "\"samplers\": [{ \"wrapS\": 33648 }]",
        "\"EXT_mesh_gpu_instancing\": { \"attributes\": { \"TRANSLATION\": 0 } }",
        "5120",
        "5125",
        "true",
        "null",
        "[]",
    ];

    Fuzzer::of_text([SQUARE, HELD, MORPHED, VARIED, DIALLED], words).texts(|text| {
        fs::write(&path, text).expect("a scratch file");

        imports(&path, &shelved)
    });
}

fn glb_of(json: &str, binary: &[u8]) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();

    json.resize(json.len().next_multiple_of(4), b' ');

    let length = 12 + 8 + json.len() + 8 + binary.len();
    let number = |number: usize| (number as u32).to_le_bytes();

    [
        b"glTF",
        &number(2)[..],
        &number(length),
        &number(json.len()),
        b"JSON",
        &json,
        &number(binary.len()),
        b"BIN\0",
        binary,
    ]
    .concat()
}

#[test]
fn a_glb_of_any_bytes_is_a_model_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("scene.glb");
    let shelved = scratch.path("library");

    with_what_they_name(&scratch);

    let square = fs::read(scratch.path("square.bin")).expect("the buffer");
    let inside = SQUARE.replace(r#""uri": "square.bin", "#, "");
    let narrow: String = HELD.split_whitespace().collect();
    let held = narrow
        .split('"')
        .find(|word| word.starts_with("data:"))
        .expect("the document's own data");
    let without = narrow.replace(&format!(r#","uri":"{held}""#), "");
    let held = Folder::holding(&path).fetched(held).expect("its bytes");

    assert_ne!(without, narrow);

    Fuzzer::of_bytes([glb_of(&inside, &square), glb_of(&without, &held)]).each(|bytes| {
        fs::write(&path, bytes).expect("a scratch file");

        imports(&path, &shelved)
    });
}

#[test]
fn a_link_of_any_words_stays_in_its_folder_or_is_refused() {
    let folder = Folder::holding(Path::new("/models/one/scene.gltf"));

    Fuzzer::of_text(
        [
            "a%20picture.png",
            "./textures/stone.png",
            "data:image/png;base64,iVBORw0KGgo=",
        ],
        ["..", "%2E", "%2F", "://", "/etc", "~", "C:\\"],
    )
    .texts(|link| {
        let inside = folder.inside(link);

        if let Ok(path) = &inside {
            let within = path
                .strip_prefix("/models/one")
                .expect("a path in the folder");

            assert!(stays_inside(within), "{link}");
        }

        if link.starts_with("data:") {
            return Verdict::of(&folder.fetched(link));
        }

        Verdict::of(&inside)
    });
}

#[test]
fn a_file_of_any_name_in_a_library_is_ours_only_as_we_name_them() {
    let whole = "0123456789abcdef".repeat(4);
    let unfinished = format!("{whole}.12-3.part");

    Fuzzer::of_text([whole, unfinished], ["a", "é"]).texts(|name| {
        is_of_an_unfinished_one(name);

        if named_as_ours(name).is_none() {
            return Verdict::REFUSED;
        }

        assert!(name.len() >= 64 && name.is_ascii(), "{name}");
        assert!(!name.contains('/'), "{name}");
        Verdict::Taken
    });
}

#[test]
fn a_worked_surface_of_any_bytes_is_whole_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("surface");

    SURFACES
        .keeps(&path, &one_of_each().packed())
        .expect("a surface is kept");

    Fuzzer::of_bytes([fs::read(&path).expect("what was kept")])
        .sealed_by(|bytes| sealed(bytes, Kind::Worked, &[]))
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            let read = SURFACES.looked_into(&path, SurfaceWorked::unpacked);

            for property in read.iter().flat_map(|worked| &worked.properties) {
                assert!(property.kind.is_whole());
                assert!(property.word + property.kind.words() <= 144);
            }

            Verdict::of(&read)
        });
}
