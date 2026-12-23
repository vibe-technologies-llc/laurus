use std::collections::BTreeMap;

use glam::{DVec3, Mat3, Vec2, Vec3};
use laurus_core::{Besides, Coding};
use laurus_platform::Size;
use laurus_render::{
    Cut, Error, Lamp, Lent, Loader, Material, MeshId, Placing, Placings, Stillness, Texels,
    TextureId, Textured, Tiling, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{
        Chamber, Dressing, Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, dressed, floor, held,
        loaded, matt, near,
    },
};

const NITS: f32 = 20.0;
const DARK: u8 = 51;
const LIGHT: u8 = 204;
const SHARE_OF_THE_DARK: f32 = 0.2;
const SHARE_OF_THE_LIGHT: f32 = 0.8;
const IN_THE_DARK_HALF: Dressing<'static> = Dressing {
    laid: |_| [0.25, 0.5],
    besides: Besides::NOTHING,
};
const HALF_A_PICTURE_ON: Tiling = Tiling {
    times: Vec2::ONE,
    moved: Vec2::new(0.5, 0.0),
};
const THRICE_ACROSS: Tiling = Tiling {
    times: Vec2::new(3.0, 1.0),
    moved: Vec2::ZERO,
};

fn of_two_texels(loader: &mut Loader, texels: [[u8; 4]; 2]) -> TextureId {
    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: 2,
                height: 1,
            },
            levels: &[texels.concat()],
        })
        .expect("a texture")
}

fn glowing_by(texture: TextureId, laid: Tiling) -> Material {
    Material {
        nits: Textured {
            factor: Vec3::splat(NITS),
            texture: Some(texture),
        },
        laid,
        ..matt(0.0, 0.0)
    }
}

fn a_lamp_over(x: f64) -> Lamp {
    Lamp {
        at: DVec3::new(x, 4.0, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(400.0),
        radius: 0.001,
        cone: None,
        pattern: None,
    }
}

#[test]
fn a_material_lays_its_pictures_as_often_and_as_far_on_as_it_says() {
    if gpu_is_skipped() {
        return;
    }

    let laid = [
        (Tiling::AS_THE_CORNERS_SAY, SHARE_OF_THE_DARK),
        (HALF_A_PICTURE_ON, SHARE_OF_THE_LIGHT),
        (THRICE_ACROSS, SHARE_OF_THE_LIGHT),
    ];

    for (laid, share) in laid {
        let mut lit = Lit::with(|loader| {
            let texture = of_two_texels(
                loader,
                [DARK, LIGHT].map(|grey| [grey, grey, grey, u8::MAX]),
            );
            let ground = Square {
                material: glowing_by(texture, laid),
                ..floor(0.0)
            };
            let wall = Square {
                centre: Vec3::new(0.0, 2.0, -3.0),
                right: Vec3::X * 4.0,
                up: Vec3::Y * 4.0,
                material: matt(0.5, 0.0),
            };

            vec![
                (
                    dressed(loader, &ground, &IN_THE_DARK_HALF).expect("a floor"),
                    ground.centre,
                ),
                (loaded(loader, &wall), wall.centre),
            ]
        });
        let at_the_wall = held(DVec3::new(0.0, 1.0, 0.0), Vec3::NEG_Z, Vec3::Y, NO_STOPS);

        let straight = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 2);
        let upon_another = lit.nits(&[], NIGHT, at_the_wall, 64);

        assert!(
            near(straight, NITS * share, 0.01),
            "{straight} for {laid:?}"
        );
        assert!(
            upon_another.y > NITS * share * 0.05 && upon_another.y < NITS * share * 0.5,
            "{upon_another} for {laid:?}"
        );

        lit.heard_nothing();
    }
}

#[test]
fn holes_are_where_a_material_lays_the_picture_they_are_cut_by() {
    if gpu_is_skipped() {
        return;
    }

    for (laid, is_open) in [
        (Tiling::AS_THE_CORNERS_SAY, true),
        (HALF_A_PICTURE_ON, false),
        (THRICE_ACROSS, false),
    ] {
        let mut lit = Lit::with(|loader| {
            let texture = of_two_texels(loader, [0, u8::MAX].map(|alpha| [255, 255, 255, alpha]));
            let leaf = Square {
                centre: Vec3::Y * 2.0,
                right: Vec3::X * 2.0,
                up: Vec3::Z * 2.0,
                material: Material {
                    cut: Cut::Below(0.5),
                    colour: Textured {
                        factor: [0.0, 0.0, 0.0, 1.0],
                        texture: Some(texture),
                    },
                    laid,
                    ..matt(0.0, 0.0)
                },
            };
            let ground = floor(0.5);

            vec![
                (
                    dressed(loader, &leaf, &IN_THE_DARK_HALF).expect("a leaf"),
                    leaf.centre,
                ),
                (loaded(loader, &ground), ground.centre),
            ]
        });
        let from = |y: f64| held(DVec3::new(0.0, y, 0.0), Vec3::NEG_Y, Vec3::Z, NO_STOPS);

        for (view, seen) in [(from(1.0), "shone upon"), (from(3.0), "seen through")] {
            let found = lit.nits(&[a_lamp_over(0.0)], NIGHT, view, 2);

            assert_eq!(found.y > 1.0, is_open, "{seen}: {found} for {laid:?}");
        }

        lit.heard_nothing();
    }
}

#[test]
fn what_a_picture_says_is_shut_off_from_the_light_is_darker_by_as_much_as_it_counts() {
    if gpu_is_skipped() {
        return;
    }

    let of = |picture: bool, occlusion: f32| {
        let mut lit = Lit::with(|loader| {
            let texture = of_two_texels(loader, [[DARK, u8::MAX, u8::MAX, u8::MAX]; 2]);
            let ground = Square {
                material: Material {
                    occlusion: Textured {
                        factor: occlusion,
                        texture: picture.then_some(texture),
                    },
                    ..matt(0.5, 0.0)
                },
                ..floor(0.0)
            };

            vec![(
                dressed(loader, &ground, &IN_THE_DARK_HALF).expect("a floor"),
                ground.centre,
            )]
        });

        let found = lit.nits(&[a_lamp_over(0.0)], NIGHT, down_at_the_floor(NO_STOPS), 2);

        lit.heard_nothing();

        found.y
    };

    let open = of(false, 1.0);

    assert!((of(true, 0.0) / open - 1.0).abs() < 0.02);
    assert!((of(true, 1.0) / open - SHARE_OF_THE_DARK).abs() < 0.02);
    assert!((of(true, 0.5) / open - 0.6).abs() < 0.02);
}

#[test]
fn a_mesh_wears_a_material_of_another_parcel_as_long_as_that_is_there() {
    if gpu_is_skipped() {
        return;
    }

    const OWN: f32 = 3.0;
    const LENT: f32 = 6.0;
    const LENT_AFTER: f32 = 1.0;

    let chamber = Chamber {
        half: 2.0,
        material: matt(0.0, OWN),
    }
    .squares();
    let view: View = held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS);
    let mut lit = Lit::of(&[floor(0.5)]);

    let mut loader = lit.world.loader();

    let own: Vec<MeshId> = chamber
        .iter()
        .map(|square| loaded(&mut loader, square))
        .collect();
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");

    let mut loader = lit.world.loader();

    let material = loader.material(&matt(0.0, LENT)).expect("a material");
    let lender = loader.parcel().expect("a parcel");
    let by = lit.world.take_in(lender).expect("it is taken in");

    let everywhere: Vec<(usize, Lent)> = (0..chamber.len())
        .map(|side| (side, Lent { by, material }))
        .collect();
    let stood = |instead: &BTreeMap<MeshId, MeshId>| -> Placings {
        (0..)
            .zip(own.iter().zip(&chamber))
            .map(|(whose, (mesh, square))| Placing {
                whose,
                mesh: *instead.get(mesh).unwrap_or(mesh),
                turned: Mat3::IDENTITY,
                at: square.centre.as_dvec3(),
                pose: None,
                stillness: Stillness::Moves,
            })
            .collect()
    };

    let fitted = lit
        .world
        .puts_on_what_is_lent(parcel, &everywhere)
        .expect("an outfit");

    lit.placings = stood(&fitted.instead);

    let worn = lit.nits(&[], NIGHT, view, 4);

    lit.world
        .redress(by, &[matt(0.0, LENT_AFTER)])
        .expect("it is redressed");

    let altered = lit.nits(&[], NIGHT, view, 4);

    lit.placings = stood(&BTreeMap::new());

    let of_the_others = lit.nits(&[], NIGHT, view, 4);

    lit.placings = stood(&fitted.instead);
    lit.world.let_go(by);

    let with_nothing_lent = lit.nits(&[], NIGHT, view, 4);
    let of_nobody = lit.world.puts_on_what_is_lent(parcel, &everywhere);

    assert_eq!(fitted.instead.len(), own.len());
    assert!(near(worn, LENT, 0.01), "{worn}");
    assert!(near(altered, LENT_AFTER, 0.01), "{altered}");
    assert!(near(of_the_others, OWN, 0.01), "{of_the_others}");
    assert!(near(with_nothing_lent, OWN, 0.01), "{with_nothing_lent}");
    assert!(matches!(of_nobody, Err(Error::NotOfThisWorld { .. })));

    lit.world.takes_off(fitted.id);
    lit.world.let_go(parcel);
    lit.heard_nothing();
}
