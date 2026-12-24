use std::{
    iter::repeat_n,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use glam::{DVec3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::Coding;
use laurus_platform::Size;
use laurus_render::{
    Aspect, CodeId, ColoursIn, Effort, EyeId, Eyes, Finish, Glance, HeldFor, Loader, Material,
    MeshId, PictureHolds, PicturedSky, Reveal, Scene, Shot, Sky, Stored, Streamed, Texels,
    TextureId, Value, View, Works,
};

use crate::{
    coded::{code_of, laid_in},
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, loaded, matt, near},
};

const ACROSS: u32 = 1024;
const LEVELS: u32 = 5;
const TAIL: u32 = 2;
const NITS: f32 = 100.0;
const DIM_ENOUGH_TO_COUNT_WHOLE_IN_A_MIRROR: f32 = 0.2;
const A_FRAME: Duration = Duration::from_millis(16);
const LONG_ENOUGH_TO_FADE: u32 = 60;
const FRAMES_LOOKED: u32 = 24;
const A_SLOW_FRAME: Duration = Duration::from_millis(75);
const FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN: u32 = 60;
const FARTHER_THAN_A_TEXEL_A_PIXEL: f64 = 1.4;
const MEGABYTE: u64 = 1 << 20;
const GLOWS_BY_A_PICTURE: &str = include_str!("slang/glowing.slang");

struct Greys {
    greys: [u8; LEVELS as usize],
    is_gone: bool,
    reads: AtomicU32,
}

fn across(level: u32) -> u32 {
    ACROSS >> level
}

fn square_of(across: u32) -> Size {
    Size {
        width: across,
        height: across,
    }
}

impl Greys {
    fn darker_the_coarser() -> Arc<Self> {
        Self::of([250, 200, 150, 100, 50])
    }

    fn of(greys: [u8; LEVELS as usize]) -> Arc<Self> {
        Arc::new(Self {
            greys,
            is_gone: false,
            reads: AtomicU32::new(0),
        })
    }

    fn since(&self, level: u32) -> Vec<Vec<u8>> {
        (level..LEVELS)
            .map(|level| {
                let grey = self.greys[level as usize];

                [grey, grey, grey, 255].repeat((across(level) * across(level)) as usize)
            })
            .collect()
    }

    fn nits(&self, level: u32) -> f32 {
        NITS * f32::from(self.greys[level as usize]) / 255.0
    }
}

impl Stored for Greys {
    fn levels_since(&self, level: u32) -> Option<Vec<Vec<u8>>> {
        self.reads.fetch_add(1, Ordering::Relaxed);

        (!self.is_gone).then(|| self.since(level))
    }
}

fn streamed(loader: &mut Loader, from: &Arc<Greys>, left_out: u32) -> TextureId {
    let levels = from.since(left_out);
    let from: Arc<Greys> = Arc::clone(from);

    loader
        .streamed(&[Streamed {
            tail: Texels {
                coding: Coding::FourBytes,
                size: square_of(across(left_out)),
                levels: &levels,
            },
            size: square_of(ACROSS),
            left_out,
            from,
        }])
        .expect("a texture")[0]
}

fn glowing(texture: TextureId, nits: f32) -> Material {
    let mut material = matt(0.0, nits);

    material.nits.texture = Some(texture);
    material
}

fn floor_of(loader: &mut Loader, centre: Vec3, from: &Arc<Greys>, left_out: u32) -> MeshId {
    let texture = streamed(loader, from, left_out);

    loaded(
        loader,
        &Square {
            centre,
            right: Vec3::X * 20.0,
            up: Vec3::NEG_Z * 20.0,
            material: glowing(texture, NITS),
        },
    )
}

fn one_floor(from: &Arc<Greys>) -> Lit {
    Lit::with(|loader| vec![(floor_of(loader, Vec3::ZERO, from, TAIL), Vec3::ZERO)])
}

fn down_at(x: f64, height: f64) -> View {
    held(
        DVec3::new(x, height, 0.0),
        Vec3::NEG_Y,
        Vec3::NEG_Z,
        NO_STOPS,
    )
}

fn streams(lit: &mut Lit, passed: Duration) {
    if let Some(raise) = lit.world.streams(passed).expect("what streams") {
        lit.world.takes_up(raise.brought()).expect("finer levels");
    }
}

fn looks_and_brings(lit: &mut Lit, view: View) {
    looks_and_brings_under(lit, NIGHT, view);
}

fn looks_and_brings_under(lit: &mut Lit, sky: Sky, view: View) {
    for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
        lit.nits(&[], sky, view, 1);
        streams(lit, A_SLOW_FRAME);
    }
}

fn under_a_sky_of(lit: &mut Lit, greys: &Arc<Greys>) -> Sky {
    let mut loader = lit.world.loader();

    let seen = streamed(&mut loader, greys, TAIL);
    let from_afar = streamed(&mut loader, greys, 0);
    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("room for a sky");

    Sky {
        picture: Some(PicturedSky {
            picture: lit
                .world
                .sky_picture(parcel, seen, from_afar)
                .expect("a picture of the sky"),
            nits: NITS,
            turned: 0.0,
            sun: None,
        }),
        ..NIGHT
    }
}

#[test]
fn a_texture_shows_its_tail_until_pixels_ask_for_more_and_then_as_much_as_they_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let mut lit = one_floor(&greys);
    let near_enough_for = |level: u32| {
        let texels_a_metre = f64::from(across(level)) / 40.0;

        down_at(
            0.0,
            FARTHER_THAN_A_TEXEL_A_PIXEL * 48.0 / texels_a_metre / 0.1,
        )
    };

    let tail = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(near(tail, greys.nits(TAIL), 0.02), "{tail}");

    looks_and_brings(&mut lit, near_enough_for(1));

    let asked = lit.world.streaming();
    let second = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(near(second, greys.nits(1), 0.02), "{second}");
    assert_eq!(asked.textures.held, asked.textures.wanted);

    looks_and_brings(&mut lit, down_at(0.0, 1.0));

    let finest = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(near(finest, greys.nits(0), 0.02), "{finest}");
    assert_eq!(greys.reads.load(Ordering::Relaxed), 2);

    lit.heard_nothing();
}

#[test]
fn what_each_of_two_eyes_looks_at_is_brought_and_neither_takes_it_from_the_other() {
    const APART: f32 = 50.0;

    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let mut lit = Lit::with(|loader| {
        [0.0, APART]
            .map(|aside| {
                let centre = Vec3::X * aside;

                (floor_of(loader, centre, &greys, TAIL), centre)
            })
            .into()
    });
    let views = [0.0, APART].map(|aside| down_at(f64::from(aside), 1.0));
    let mut others = Eyes::new();

    let glance = |(eye, view): (u64, View)| Glance {
        eye: EyeId(eye),
        world: None,
        shot: Shot {
            scene: Scene {
                sky: NIGHT,
                ..Scene::default()
            },
            view,
            effort: Effort::LIVE,
            size: square_of(48),
            since_the_last: A_SLOW_FRAME,
            reveals: None,
        },
        one_frame_in: 1,
        rests_after: None,
    };

    for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
        let glances = [(1, views[0]), (2, views[1])].map(glance).map(|glance| {
            let shot = Shot {
                scene: Scene {
                    placings: &lit.placings,
                    ..glance.shot.scene
                },
                ..glance.shot
            };

            Glance { shot, ..glance }
        });

        lit.studio
            .sees_beside(
                &lit.world,
                &mut others,
                &glances,
                &ImageDescription::UNDESCRIBED,
            )
            .expect("what others see");
        streams(&mut lit, A_SLOW_FRAME);
    }

    for view in views {
        let seen = lit.nits(&[], NIGHT, view, 1);

        assert!(near(seen, greys.nits(0), 0.02), "{seen}");
    }

    lit.heard_nothing();
}

#[test]
fn what_only_rays_reach_is_asked_for_by_them() {
    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let ceiling_in_a_mirror = |left_out: u32| {
        Lit::with(|loader| {
            let above = Vec3::Y * 4.0;
            let texture = streamed(loader, &greys, left_out);

            let ceiling = Square {
                centre: above,
                right: Vec3::X * 200.0,
                up: Vec3::Z * 200.0,
                material: glowing(texture, NITS * DIM_ENOUGH_TO_COUNT_WHOLE_IN_A_MIRROR),
            };
            let mirror = Square {
                centre: Vec3::ZERO,
                right: Vec3::X * 20.0,
                up: Vec3::NEG_Z * 20.0,
                material: Material {
                    finish: Finish::MetalAndRoughness {
                        metalness: 1.0,
                        roughness: 0.0,
                        texture: None,
                    },
                    ..matt(1.0, 0.0)
                },
            };

            [ceiling, mirror]
                .map(|square| (loaded(loader, &square), square.centre))
                .into()
        })
    };
    let view = down_at(0.0, 1.0);
    let mut lit = ceiling_in_a_mirror(TAIL);

    let whole = ceiling_in_a_mirror(0).nits(&[], NIGHT, view, 4);
    let before = lit.nits(&[], NIGHT, view, 4);

    looks_and_brings(&mut lit, view);

    let after = lit.nits(&[], NIGHT, view, 4);

    assert!(
        near(
            before,
            greys.nits(TAIL) * DIM_ENOUGH_TO_COUNT_WHOLE_IN_A_MIRROR,
            0.03
        ),
        "{before}"
    );
    assert!(whole.x > before.x * 1.5, "{whole} {before}");
    assert!(near(after, whole.x, 0.03), "{after} {whole}");

    lit.heard_nothing();
}

#[test]
fn the_picture_of_a_sky_is_brought_as_finely_as_it_is_seen_or_mirrored_and_goes_when_room_is_short()
{
    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let mut lit = Lit::with(|loader| {
        [0.0, 1.0]
            .map(|smoothness| {
                let mut floor = floor(0.0);

                floor.centre = Vec3::X * (smoothness * 100.0);
                floor.material.finish = Finish::MetalAndRoughness {
                    metalness: smoothness,
                    roughness: 1.0 - smoothness,
                    texture: None,
                };
                floor.material.colour.factor = [smoothness, smoothness, smoothness, 1.0];

                (loaded(loader, &floor), floor.centre)
            })
            .into()
    });

    let sky = under_a_sky_of(&mut lit, &greys);

    let up = held(DVec3::Y, Vec3::Y, Vec3::NEG_Z, NO_STOPS);
    let [at_what_is_rough, at_a_mirror] = [0.0, 100.0].map(|x| down_at(x, 1.0));

    let tail = lit.nits(&[], sky, up, 1);

    assert!(near(tail, greys.nits(TAIL), 0.02), "{tail}");

    looks_and_brings_under(&mut lit, sky, at_what_is_rough);

    let unseen = lit.nits(&[], sky, up, 1);

    assert!(near(unseen, greys.nits(TAIL), 0.02), "{unseen}");

    looks_and_brings_under(&mut lit, sky, up);

    let seen = lit.nits(&[], sky, up, 1);

    assert!(near(seen, greys.nits(0), 0.02), "{seen}");

    lit.world.gives_what_is_streamed(Some(0));
    looks_and_brings_under(&mut lit, sky, at_what_is_rough);

    let with_no_room = lit.nits(&[], sky, up, 1);

    assert!(near(with_no_room, greys.nits(TAIL), 0.02), "{with_no_room}");

    lit.world.gives_what_is_streamed(None);
    looks_and_brings_under(&mut lit, sky, at_a_mirror);

    let once_mirrored = lit.nits(&[], sky, up, 1);

    assert!(near(once_mirrored, greys.nits(0), 0.02), "{once_mirrored}");

    lit.heard_nothing();
}

#[test]
fn as_one_walks_what_is_looked_at_is_whole_and_the_room_given_is_never_passed() {
    const FLOORS: u32 = 6;
    const APART: f32 = 50.0;

    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let room = 12 * MEGABYTE;
    let mut lit = Lit::with(|loader| {
        (0..FLOORS)
            .map(|floor| {
                let centre = Vec3::X * (floor as f32 * APART);

                (floor_of(loader, centre, &greys, TAIL), centre)
            })
            .collect()
    });
    let textures_hold = |lit: &Lit| {
        lit.gpu
            .memory_held()
            .into_iter()
            .find(|(what, _)| *what == HeldFor::Textures)
            .expect("the textures")
            .1
    };

    let besides = textures_hold(&lit) - lit.world.streaming().textures.held;

    lit.world.gives_what_is_streamed(Some(room));

    for floor in (0..FLOORS).chain((0..FLOORS).rev()) {
        let view = down_at(f64::from(floor) * f64::from(APART), 1.0);

        for _ in 0..FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN {
            lit.nits(&[], NIGHT, view, 1);
            streams(&mut lit, A_SLOW_FRAME);

            let held = textures_hold(&lit) - besides;

            assert!(held <= room, "{held} of {room}");
            assert!(lit.world.streaming().textures.held <= room);
        }

        let seen = lit.nits(&[], NIGHT, view, 1);

        assert!(near(seen, greys.nits(0), 0.02), "floor {floor}: {seen}");
    }

    lit.world.gives_what_is_streamed(Some(0));

    looks_and_brings(&mut lit, down_at(0.0, 1.0));

    let with_no_room = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(near(with_no_room, greys.nits(TAIL), 0.02), "{with_no_room}");

    lit.world.gives_what_is_streamed(None);

    looks_and_brings(&mut lit, down_at(0.0, 1.0));

    let with_room_again = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(
        near(with_room_again, greys.nits(0), 0.02),
        "{with_room_again}"
    );

    lit.heard_nothing();
}

#[test]
fn a_level_that_comes_is_faded_in_and_one_that_goes_is_faded_out() {
    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let mut lit = one_floor(&greys);
    let view = down_at(0.0, 1.0);

    let seen_while_it_changes = |lit: &mut Lit| -> Vec<f32> {
        (0..LONG_ENOUGH_TO_FADE)
            .map(|_| {
                streams(lit, A_FRAME);

                lit.nits(&[], NIGHT, view, 1).x
            })
            .collect()
    };

    lit.nits(&[], NIGHT, view, FRAMES_LOOKED);

    let comes = seen_while_it_changes(&mut lit);

    lit.world.gives_what_is_streamed(Some(0));

    let goes = seen_while_it_changes(&mut lit);

    let largest_step = |seen: &[f32]| {
        seen.windows(2)
            .map(|two| (two[1] - two[0]).abs())
            .fold(0.0, f32::max)
    };
    let whole = greys.nits(0) - greys.nits(TAIL);

    assert!(
        (comes[comes.len() - 1] - greys.nits(0)).abs() < 1.0,
        "{comes:?}"
    );
    assert!(
        (goes[goes.len() - 1] - greys.nits(TAIL)).abs() < 1.0,
        "{goes:?}"
    );
    assert!(largest_step(&comes) < whole * 0.15, "{comes:?}");
    assert!(largest_step(&goes) < whole * 0.15, "{goes:?}");

    lit.heard_nothing();
}

#[test]
fn what_of_a_texture_is_held_against_what_is_wanted_is_shown_by_the_colour_of_its_material() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = one_floor(&Greys::darker_the_coarser());
    let view = down_at(0.0, 1.0);

    let looks = |lit: &mut Lit| {
        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NIGHT,
                ..Scene::default()
            },
            view,
            effort: Effort::LIVE,
            size: square_of(48),
            since_the_last: A_SLOW_FRAME,
            reveals: Some(Reveal::of(Aspect::TexturesHeld)),
        };
        let shown = lit
            .studio
            .filmed(&lit.world, [shot], &ImageDescription::UNDESCRIBED)
            .expect("a frame that ran")
            .developed;

        shown[shown.len() / 2]
    };

    lit.world.gives_what_is_streamed(Some(0));
    looks_and_brings(&mut lit, view);

    let [red, green, blue, _] = looks(&mut lit);

    assert!(red > green && green > blue, "{red} {green} {blue}");

    lit.world.gives_what_is_streamed(None);
    looks_and_brings(&mut lit, view);

    let [red, green, blue, _] = looks(&mut lit);

    assert!(green > red && green > blue, "{red} {green} {blue}");

    lit.heard_nothing();
}

#[test]
fn what_can_no_longer_be_read_is_left_at_its_tail_and_not_read_over_and_over() {
    if gpu_is_skipped() {
        return;
    }

    let greys = Arc::new(Greys {
        greys: [250, 200, 150, 100, 50],
        is_gone: true,
        reads: AtomicU32::new(0),
    });
    let mut lit = one_floor(&greys);

    for _ in 0..3 {
        looks_and_brings(&mut lit, down_at(0.0, 1.0));
    }

    let seen = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(near(seen, greys.nits(TAIL), 0.02), "{seen}");
    assert_eq!(greys.reads.load(Ordering::Relaxed), 1);

    lit.heard_nothing();
}

#[test]
fn a_picture_taken_once_all_it_wants_was_brought_is_as_with_everything_resident() {
    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let taken = |left_out: u32| {
        let mut lit = Lit::with(|loader| {
            let floor = floor_of(loader, Vec3::ZERO, &greys, left_out);

            let lit_by_it = Square {
                centre: Vec3::Y * 3.0 + Vec3::X * 1.0,
                right: Vec3::X,
                up: Vec3::Z * 0.4,
                material: matt(0.8, 0.0),
            };

            vec![
                (floor, Vec3::ZERO),
                (loaded(loader, &lit_by_it), lit_by_it.centre),
            ]
        });

        let shot = Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: NIGHT,
                ..Scene::default()
            },
            view: View {
                vertical_field: 1.2,
                ..held(
                    DVec3::new(0.0, 1.5, 3.0),
                    Vec3::new(0.1, 0.0, -1.0),
                    Vec3::Y,
                    NO_STOPS,
                )
            },
            effort: Effort::REFERENCE,
            size: square_of(96),
            since_the_last: Duration::MAX,
            reveals: None,
        };

        lit.studio
            .brings_what_is_wanted(&mut lit.world, &[shot])
            .expect("the textures");

        let light = lit
            .studio
            .filmed(
                &lit.world,
                repeat_n(shot, 8),
                &ImageDescription::UNDESCRIBED,
            )
            .expect("a picture")
            .light;

        lit.heard_nothing();
        light
    };

    let whole = taken(0);
    let brought = taken(TAIL);
    let again = taken(TAIL);

    assert_eq!(brought, again);
    assert!(brought == whole);
}

#[test]
fn what_the_code_of_a_material_reads_is_asked_for_as_pixels_need_it() {
    if gpu_is_skipped() {
        return;
    }

    let greys = Greys::darker_the_coarser();
    let code = CodeId::of(&code_of(GLOWS_BY_A_PICTURE));

    let mut lit = Lit::with(|loader| {
        let texture = streamed(loader, &greys, TAIL);
        let values = [
            Value::Picture {
                texture: Some(texture),
                holds: PictureHolds::Colour(ColoursIn::Bt709),
            },
            Value::Word(NITS.to_bits()),
        ];
        let material = loader
            .coded(
                &matt(0.0, 0.0),
                Works {
                    code: &code,
                    values: &values,
                },
            )
            .expect("a material");

        vec![(laid_in(loader, &floor(0.0), material), Vec3::ZERO)]
    });

    lit.world.finishes_its_codes().expect("code that joins");

    let tail = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);

    assert!(near(tail, greys.nits(TAIL), 0.02), "{tail}");

    looks_and_brings(&mut lit, down_at(0.0, 1.0));

    let finest = lit.nits(&[], NIGHT, down_at(0.0, 1.0), 1);
    let streaming = lit.world.streaming();

    assert!(near(finest, greys.nits(0), 0.02), "{finest}");
    assert_eq!(streaming.textures.held, streaming.textures.wanted);

    lit.heard_nothing();
}
