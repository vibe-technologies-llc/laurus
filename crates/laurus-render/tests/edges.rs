use std::{ops::Range, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Coding, Edge, Edges};
use laurus_platform::Size;
use laurus_render::{
    Area, Cover, Cut, Effort, Lamp, Lined, Loader, Material, Outlined, Outlines, Scene, Shot,
    Texels, TextureId, Textured, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{
        Dressing, Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, dressed, floor, held, loaded,
        matt, near,
    },
};

const NITS: f32 = 20.0;
const DARK: f32 = 0.2;
const BRIGHT: f32 = 0.8;
const ONCE_PAST: f32 = 1.25;
const TWICE_PAST: f32 = 2.25;

fn of_two(loader: &mut Loader, is_across: bool, texels: [[u8; 4]; 2]) -> TextureId {
    let (width, height) = if is_across { (2, 1) } else { (1, 2) };

    loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size { width, height },
            levels: &[texels.concat()],
        })
        .expect("a texture")
}

const fn along(is_across: bool, edge: Edge) -> Edges {
    if is_across {
        Edges {
            across: edge,
            down: Edge::Repeated,
        }
    } else {
        Edges {
            across: Edge::Repeated,
            down: edge,
        }
    }
}

const fn laid_at(is_across: bool, is_twice_past: bool) -> Dressing<'static> {
    Dressing {
        laid: match (is_across, is_twice_past) {
            (true, false) => |_| [ONCE_PAST, 0.5],
            (true, true) => |_| [TWICE_PAST, 0.5],
            (false, false) => |_| [0.5, ONCE_PAST],
            (false, true) => |_| [0.5, TWICE_PAST],
        },
        besides: Besides::NOTHING,
    }
}

const WHAT_IS_SEEN_PAST_AN_EDGE: [(Edge, [f32; 2]); 3] = [
    (Edge::Repeated, [DARK, DARK]),
    (Edge::Held, [BRIGHT, BRIGHT]),
    (Edge::Mirrored, [BRIGHT, DARK]),
];

fn each_way() -> impl Iterator<Item = (bool, bool, Edge, f32)> {
    [true, false].into_iter().flat_map(|is_across| {
        WHAT_IS_SEEN_PAST_AN_EDGE
            .into_iter()
            .flat_map(move |(edge, shares)| {
                [false, true]
                    .into_iter()
                    .zip(shares)
                    .map(move |(is_twice_past, share)| (is_across, is_twice_past, edge, share))
            })
    })
}

#[test]
fn a_texture_goes_on_past_its_edges_as_asked_and_still_does_once_it_is_coarser() {
    if gpu_is_skipped() {
        return;
    }

    for (is_across, is_twice_past, edge, share) in each_way() {
        let mut lit = Lit::with(|loader| {
            let greys = [51, 204].map(|grey| [grey, grey, grey, 255]);
            let half_as_fine = |of: usize| {
                greys
                    .map(|texel| {
                        if is_across {
                            texel.repeat(of)
                        } else {
                            texel.repeat(of * of * 2)
                        }
                    })
                    .concat()
                    .repeat(if is_across { of * 2 } else { 1 })
            };
            let texture = loader
                .texture(&Texels {
                    coding: Coding::FourBytes,
                    size: Size {
                        width: 256,
                        height: 256,
                    },
                    levels: &[half_as_fine(128), half_as_fine(64)],
                })
                .expect("a texture")
                .past_its_edges(along(is_across, edge));
            let ground = Square {
                material: Material {
                    nits: Textured {
                        factor: Vec3::splat(NITS),
                        texture: Some(texture),
                    },
                    ..matt(0.0, 0.0)
                },
                ..floor(0.0)
            };

            vec![(
                dressed(loader, &ground, &laid_at(is_across, is_twice_past)).expect("a floor"),
                ground.centre,
            )]
        });

        let whole = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 1);
        let freed = lit
            .world
            .sheds_textures_over(128 * 128 * 4)
            .expect("a coarser texture");
        let coarser = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 1);

        assert!(freed > 0);

        for found in [whole, coarser] {
            assert!(
                near(found, NITS * share, 0.01),
                "{edge:?}, across {is_across}, twice {is_twice_past}: {found}"
            );
        }

        lit.heard_nothing();
    }
}

#[test]
fn what_is_cut_past_the_edge_of_its_texture_is_cut_for_the_eye_and_for_the_light_alike() {
    if gpu_is_skipped() {
        return;
    }

    let lamp = Lamp {
        at: DVec3::new(0.0, 4.0, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(1000.0),
        radius: 0.01,
        cone: None,
        pattern: None,
    };

    for (is_across, is_twice_past, edge, share) in each_way() {
        let mut lit = Lit::with(|loader| {
            let texture = of_two(
                loader,
                is_across,
                [[255, 255, 255, 0], [255, 255, 255, 255]],
            )
            .past_its_edges(along(is_across, edge));
            let leaf = Square {
                centre: Vec3::Y * 2.0,
                right: Vec3::X * 2.0,
                up: Vec3::Z * 2.0,
                material: Material {
                    colour: Textured {
                        factor: [0.0, 0.0, 0.0, 1.0],
                        texture: Some(texture),
                    },
                    cut: Cut::Below(0.5),
                    ..matt(0.0, 0.0)
                },
            };
            let ground = floor(0.5);

            vec![
                (
                    dressed(loader, &leaf, &laid_at(is_across, is_twice_past)).expect("a leaf"),
                    leaf.centre,
                ),
                (loaded(loader, &ground), ground.centre),
            ]
        });
        let is_there = share == BRIGHT;
        let from = |y: f64| held(DVec3::new(0.0, y, 0.0), Vec3::NEG_Y, Vec3::Z, NO_STOPS);

        for above_the_ground in [1.0, 3.0] {
            let found = lit.nits(&[lamp], NIGHT, from(above_the_ground), 2);

            assert_eq!(
                found == Vec3::ZERO,
                is_there,
                "{edge:?}, across {is_across}, twice {is_twice_past}, from {above_the_ground}: {found}"
            );
        }

        lit.heard_nothing();
    }
}

#[test]
fn the_outline_of_what_is_cut_past_the_edge_of_its_texture_goes_round_what_is_left() {
    const WHOLE: Size = Size {
        width: 64,
        height: 32,
    };

    if gpu_is_skipped() {
        return;
    }

    let half_of_it = |edge| -> Option<Range<u32>> {
        let mut lit = Lit::with(|loader| {
            let texture = of_two(loader, true, [[255; 4], [255, 255, 255, 0]])
                .past_its_edges(along(true, edge));
            let leaf = Square {
                centre: Vec3::NEG_Z * 4.0,
                right: Vec3::X,
                up: Vec3::Y,
                material: Material {
                    colour: Textured {
                        factor: [0.0, 0.0, 0.0, 1.0],
                        texture: Some(texture),
                    },
                    cut: Cut::Below(0.5),
                    ..matt(0.0, 0.0)
                },
            };
            let dressing = Dressing {
                laid: |[x, y]| [x + 1.0, y],
                besides: Besides::NOTHING,
            };

            vec![(
                dressed(loader, &leaf, &dressing).expect("a leaf"),
                leaf.centre,
            )]
        });

        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                lamps: &[],
                sky: NIGHT,
                fog: None,
                ..Scene::default()
            },
            view: View {
                vertical_field: 1.0,
                ..held(DVec3::ZERO, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
            },
            effort: Effort::REFERENCE,
            size: WHOLE,
            since_the_last: Duration::MAX,
            reveals: None,
        };
        let cover = Cover {
            world_in: Area::whole(WHOLE),
            overlays: &[],
            outlines: Outlines {
                lines: &[Lined {
                    colour: [0, 255, 0, 255],
                    behind: 0.3,
                }],
                of: &[Outlined {
                    placing: 0,
                    outline: 0,
                }],
                wide: 1.0,
            },
            helped: None,
            glances: &[],
        };

        let shown = lit
            .studio
            .filmed_under(
                &lit.world,
                [shot],
                &ImageDescription::UNDESCRIBED,
                Some((&cover, WHOLE)),
            )
            .expect("a picture")
            .developed;
        let lined: Vec<u32> = (0..WHOLE.width)
            .filter(|x| shown[(WHOLE.height / 2 * WHOLE.width + x) as usize][1] > 0.02)
            .collect();

        lit.heard_nothing();

        Some(*lined.first()?..*lined.last()?)
    };
    let middle = WHOLE.width / 2;

    let repeated = half_of_it(Edge::Repeated).expect("the left half");
    let mirrored = half_of_it(Edge::Mirrored).expect("the right half");

    assert!(
        repeated.start < middle - 4 && repeated.end <= middle + 1,
        "{repeated:?}"
    );
    assert!(
        mirrored.start >= middle - 2 && mirrored.end > middle + 4,
        "{mirrored:?}"
    );
    assert_eq!(half_of_it(Edge::Held), None);
}
