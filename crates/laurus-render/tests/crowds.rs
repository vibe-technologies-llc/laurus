use std::{iter::repeat_n, time::Duration};

use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Beside, Besides, packed_tint};
use laurus_platform::Size;
use laurus_render::{
    BedId, Crowd, Detail, Details, Effort, Error, Gpu, Lamp, Lit, Loader, MeshId, Placing,
    Placings, Scene, Shot, Sky, Sprig, Stillness, Studio, Trod, Validation, View, Wind, World,
};

use crate::{
    gpu_is_skipped,
    lighting::{Dressing, NIGHT, NO_STOPS, Square, dressed, floor, held, loaded, matt},
};

const PICTURE: Size = Size {
    width: 96,
    height: 64,
};
const FRAMES: usize = 8;
const BESIDE: DVec3 = DVec3::new(3.0, 0.0, -2.0);
const FULLY_GROWN: f32 = 0.0;

struct Field {
    gpu: Gpu,
    studio: Studio,
    world: World,
    floor: MeshId,
    fin: MeshId,
    pale: MeshId,
    bed: BedId,
    sky: Sky,
    lamps: Vec<Lamp>,
    trod: Vec<Trod>,
}

fn fins(goes_at: impl Fn(usize) -> f32) -> Vec<Sprig> {
    (0..60)
        .map(|number| {
            let along = number as f32;

            Sprig {
                at: Vec3::new(
                    (along * 2.399).cos() * along.sqrt() * 0.5,
                    (along * 1.7).sin() * 0.2,
                    (along * 2.399).sin() * along.sqrt() * 0.5,
                ),
                up: Vec3::Y,
                turn: along * 0.77,
                size: 0.6 + 0.4 * (along * 0.9).sin().abs(),
                goes_at: goes_at(number),
            }
        })
        .collect()
}

impl Field {
    fn of(sprigs: &[Sprig]) -> Self {
        let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
            .expect("a device that can trace rays")
            .compiling_once_used();
        let mut loader = Loader::new(&gpu).expect("a loader");

        let floor = loaded(&mut loader, &floor(0.5));
        let half_as_pale = packed_tint([0.5, 0.5, 0.5, 1.0]).repeat(4);
        let fin = dressed(
            &mut loader,
            &Square {
                centre: Vec3::ZERO,
                right: Vec3::X * 0.2,
                up: Vec3::Y * 0.5,
                material: matt(0.4, 0.0),
            },
            &Dressing {
                laid: |across| across,
                besides: Besides {
                    what: Beside {
                        is_tinted: true,
                        sets: 0,
                    },
                    bytes: &half_as_pale,
                },
            },
        )
        .expect("a fin");
        let pale = loaded(
            &mut loader,
            &Square {
                centre: Vec3::ZERO,
                right: Vec3::X * 0.2,
                up: Vec3::Y * 0.5,
                material: matt(0.8, 0.0),
            },
        );
        let bed = loader.bed(sprigs).expect("a bed");

        Self {
            studio: Studio::new(&gpu).expect("a studio"),
            world: loader.finish().expect("a world"),
            gpu,
            floor,
            fin,
            pale,
            bed,
            sky: Sky {
                toward_the_sun: Vec3::new(0.5, 0.8, 0.4).normalize(),
                ..Sky::default()
            },
            lamps: Vec::new(),
            trod: Vec::new(),
        }
    }

    fn crowd(&self, turned: Mat3) -> Crowd {
        Crowd {
            whose: 7,
            bed: self.bed,
            details: Details::of(self.fin, []),
            turned,
            at: BESIDE,
            all_within: 1000.0,
            widens_to: 1.0,
            bows: 0.0,
            yields: 0.0,
        }
    }

    fn filmed(
        &mut self,
        fins: &[Placing],
        crowds: &[Crowd],
        winds: impl IntoIterator<Item = Option<Wind>>,
        view: View,
        effort: Effort,
    ) -> Vec<[f32; 4]> {
        let placings: Placings = [Placing {
            whose: 0,
            mesh: self.floor,
            turned: Mat3::IDENTITY,
            at: DVec3::ZERO,
            pose: None,
            stillness: Stillness::Moves,
        }]
        .into_iter()
        .chain(fins.iter().cloned())
        .collect();

        let shots = winds.into_iter().map(|wind| Shot {
            scene: Scene {
                placings: &placings,
                crowds,
                wind,
                sky: self.sky,
                lamps: &self.lamps,
                trod: &self.trod,
                ..Scene::default()
            },
            view,
            effort,
            size: PICTURE,
            since_the_last: Duration::from_millis(16),
            reveals: None,
        });

        self.studio
            .filmed(&self.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light
    }

    fn still(&mut self, fins: &[Placing], crowds: &[Crowd], view: View) -> Vec<[f32; 4]> {
        self.filmed(
            fins,
            crowds,
            repeat_n(None, FRAMES),
            view,
            Effort::REFERENCE,
        )
    }

    fn heard_nothing(&self) {
        let complaints = self.gpu.complaints();

        assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
    }
}

fn from_above(metres: f64) -> View {
    let position = BESIDE + DVec3::new(-0.4, 0.5, 0.6) * metres;

    View {
        vertical_field: 0.7,
        ..held(
            position,
            (BESIDE - position).as_vec3().normalize(),
            Vec3::Y,
            NO_STOPS,
        )
    }
}

fn apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    let between: f32 = one
        .iter()
        .zip(other)
        .map(|(one, other)| (one[1] - other[1]).abs())
        .sum();
    let all: f32 = one.iter().map(|pixel| pixel[1]).sum();

    between / all
}

#[test]
fn a_crowd_stands_and_shades_as_each_of_it_placed_alone_would() {
    if gpu_is_skipped() {
        return;
    }

    let sprigs = fins(|_| FULLY_GROWN);
    let mut field = Field::of(&sprigs);

    let turned = Mat3::from_rotation_y(0.7) * 1.4;
    let crowd = field.crowd(turned);
    let alone: Vec<Placing> = sprigs
        .iter()
        .zip(100..)
        .map(|(sprig, whose)| Placing {
            whose,
            mesh: field.fin,
            turned: turned * Mat3::from_rotation_y(sprig.turn) * sprig.size,
            at: BESIDE + (turned * sprig.at).as_dvec3(),
            pose: None,
            stillness: Stillness::Moves,
        })
        .collect();

    let view = from_above(8.0);
    let bare = field.still(&[], &[], view);
    let one_by_one = field.still(&alone, &[], view);
    let together = field.still(&[], &[crowd], view);

    assert!(
        apart(&one_by_one, &bare) > 0.15,
        "{}",
        apart(&one_by_one, &bare)
    );
    assert!(
        apart(&one_by_one, &together) < 0.02,
        "{}",
        apart(&one_by_one, &together)
    );

    field.heard_nothing();
}

#[test]
fn a_crowd_thins_with_distance_and_what_is_left_of_it_stands_wider() {
    if gpu_is_skipped() {
        return;
    }

    const LEFT: usize = 20;

    let sprigs = fins(|number| if number < LEFT { 0.0 } else { 0.9 });
    let mut field = Field::of(&sprigs);

    let crowd = Crowd {
        all_within: 6.0,
        widens_to: 1.5,
        ..field.crowd(Mat3::IDENTITY)
    };
    let left: Vec<Placing> = sprigs[..LEFT]
        .iter()
        .zip(100..)
        .map(|(sprig, whose)| Placing {
            whose,
            mesh: field.fin,
            turned: Mat3::from_rotation_y(sprig.turn)
                * Mat3::from_diagonal(Vec3::new(1.5, 1.0, 1.5) * sprig.size),
            at: BESIDE + sprig.at.as_dvec3(),
            pose: None,
            stillness: Stillness::Moves,
        })
        .collect();

    let far = View {
        vertical_field: 0.35,
        ..from_above(14.0)
    };
    let expected = field.still(&left, &[], far);
    let thinned = field.still(&[], &[crowd], far);
    let whole = field.still(&[], &[field.crowd(Mat3::IDENTITY)], far);

    assert!(
        apart(&expected, &thinned) < 0.02,
        "{}",
        apart(&expected, &thinned)
    );
    assert!(
        apart(&expected, &whole) > 0.05,
        "{}",
        apart(&expected, &whole)
    );

    field.heard_nothing();
}

#[test]
fn each_of_a_crowd_is_drawn_and_traced_as_coarse_as_its_distance_asks() {
    if gpu_is_skipped() {
        return;
    }

    let mut field = Field::of(&fins(|_| FULLY_GROWN));

    let dark = field.crowd(Mat3::IDENTITY);
    let pale = Crowd {
        details: Details::of(field.pale, []),
        ..dark
    };
    let pale_from = |from| Crowd {
        details: Details::of(
            field.fin,
            [Detail {
                mesh: field.pale,
                from,
            }],
        ),
        ..dark
    };

    let crowds = [dark, pale, pale_from(100.0), pale_from(0.1)];
    let view = from_above(8.0);

    let [dark, pale, near, far] = crowds.map(|crowd| field.still(&[], &[crowd], view));

    assert!(apart(&dark, &pale) > 0.04, "{}", apart(&dark, &pale));
    assert!(apart(&dark, &near) < 0.01, "{}", apart(&dark, &near));
    assert!(apart(&pale, &far) < 0.01, "{}", apart(&pale, &far));

    field.heard_nothing();
}

#[test]
fn a_crowd_bows_in_the_wind_and_is_remembered_where_it_stood() {
    if gpu_is_skipped() {
        return;
    }

    const LIVE_FRAMES: usize = 60;

    let mut field = Field::of(&fins(|_| FULLY_GROWN));

    let crowd = Crowd {
        bows: 1.0,
        ..field.crowd(Mat3::IDENTITY)
    };
    let view = from_above(8.0);
    let wind = |frame: usize| {
        Some(Wind {
            toward: Vec2::new(0.6, 0.8),
            metres_a_second: 8.0,
            blown: DVec2::new(0.6, 0.8) * 8.0 * (100.0 + frame as f64 / 60.0),
            seconds: 100.0 + frame as f64 / 60.0,
        })
    };
    let last = wind(LIVE_FRAMES - 1);

    let mut settled =
        |wind| field.filmed(&[], &[crowd], repeat_n(wind, 32), view, Effort::REFERENCE);

    let calm = settled(None);
    let blown = settled(last);
    let later = settled(wind(LIVE_FRAMES + 60));

    let mut lived = |winds: &mut dyn Iterator<Item = Option<Wind>>| {
        field.filmed(&[], &[crowd], winds, view, Effort::LIVE)
    };

    let while_it_moves = lived(&mut (0..LIVE_FRAMES).map(wind));
    let once_it_stands = lived(&mut repeat_n(last, LIVE_FRAMES));

    let [moving, standing] = [&while_it_moves, &once_it_stands].map(|live| apart(live, &blown));

    assert!(apart(&calm, &blown) > 0.1, "{}", apart(&calm, &blown));
    assert!(apart(&later, &blown) > 0.03, "{}", apart(&later, &blown));
    assert!(moving < standing * 1.6 + 0.01, "{moving} {standing}");

    field.heard_nothing();
}

#[test]
fn what_is_trodden_lies_down_there_alone_and_stands_as_before_once_it_has_risen() {
    if gpu_is_skipped() {
        return;
    }

    let mut field = Field::of(&fins(|_| FULLY_GROWN));

    let view = from_above(8.0);
    let yields = Crowd {
        yields: 1.0,
        ..field.crowd(Mat3::IDENTITY)
    };
    let stands = field.crowd(Mat3::IDENTITY);
    let trod_at = |at: DVec3, risen: f32| {
        vec![Trod {
            from: at - DVec3::X * 2.0,
            to: at + DVec3::X * 2.0,
            radius: 1.5,
            risen: [risen; 2],
        }]
    };
    let mut seen = |crowd: Crowd, trod: Vec<Trod>| {
        field.trod = trod;
        field.still(&[], &[crowd], view)
    };

    let untrodden = seen(yields, Vec::new());
    let trodden = seen(yields, trod_at(BESIDE, 0.0));
    let half_risen = seen(yields, trod_at(BESIDE, 0.5));
    let risen = seen(yields, trod_at(BESIDE, 1.0));
    let trodden_elsewhere = seen(yields, trod_at(BESIDE + DVec3::X * 20.0, 0.0));
    let passed_overhead = seen(yields, trod_at(BESIDE + DVec3::Y * 3.0, 0.0));
    let of_wood = seen(stands, trod_at(BESIDE, 0.0));

    let [lies, rises] = [&trodden, &half_risen].map(|seen| apart(seen, &untrodden));

    assert!(lies > 0.1, "{lies}");
    assert!(
        rises > 0.02 && apart(&half_risen, &trodden) > 0.02,
        "{rises}"
    );
    assert_eq!(risen, untrodden);
    assert_eq!(trodden_elsewhere, untrodden);
    assert_eq!(passed_overhead, untrodden);
    assert_eq!(of_wood, untrodden);

    field.heard_nothing();
}

#[test]
fn an_empty_bed_and_a_crowd_of_a_bed_that_is_gone_are_refused() {
    if gpu_is_skipped() {
        return;
    }

    let mut field = Field::of(&fins(|_| FULLY_GROWN));

    let mut loader = field.world.loader();

    assert!(matches!(loader.bed(&[]), Err(Error::NothingGrowsInTheBed)));

    let bed = loader.bed(&fins(|_| FULLY_GROWN)[..3]).expect("a bed");
    let parcel = field
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("what was loaded");
    let crowd = Crowd {
        bed,
        ..field.crowd(Mat3::IDENTITY)
    };

    field.still(&[], &[crowd], from_above(8.0));
    field.world.let_go(parcel);

    let gone = field.studio.filmed(
        &field.world,
        [Shot {
            scene: Scene {
                crowds: &[crowd],
                ..Scene::default()
            },
            view: from_above(8.0),
            effort: Effort::LIVE,
            size: PICTURE,
            since_the_last: Duration::ZERO,
            reveals: None,
        }],
        &ImageDescription::UNDESCRIBED,
    );

    assert!(matches!(gone, Err(Error::NotOfThisWorld { .. })));

    field.heard_nothing();
}

#[test]
fn the_shadow_of_a_crowd_in_the_light_of_a_lamp_is_that_of_each_alone_and_bows_with_it() {
    if gpu_is_skipped() {
        return;
    }

    let rasterized = Effort {
        lit: Lit::Rasterized,
        ..Effort::REFERENCE
    };
    let sprigs = fins(|_| FULLY_GROWN);
    let mut field = Field::of(&sprigs);

    field.sky = NIGHT;
    field.lamps = vec![Lamp {
        at: BESIDE + DVec3::new(2.5, 1.5, -2.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(100.0),
        radius: 0.02,
        cone: None,
        pattern: None,
    }];

    let crowd = Crowd {
        bows: 1.0,
        ..field.crowd(Mat3::IDENTITY)
    };
    let alone: Vec<Placing> = sprigs
        .iter()
        .zip(100..)
        .map(|(sprig, whose)| Placing {
            whose,
            mesh: field.fin,
            turned: Mat3::from_rotation_y(sprig.turn) * sprig.size,
            at: BESIDE + sprig.at.as_dvec3(),
            pose: None,
            stillness: Stillness::Moves,
        })
        .collect();
    let wind = Some(Wind {
        toward: Vec2::new(0.6, 0.8),
        metres_a_second: 8.0,
        blown: DVec2::new(480.0, 640.0),
        seconds: 100.0,
    });

    let mut seen = |fins: &[Placing], crowds: &[Crowd], calm: usize, windy: usize| {
        let winds = repeat_n(None, calm).chain(repeat_n(wind, windy));

        field.filmed(fins, crowds, winds, from_above(8.0), rasterized)
    };

    let bare = seen(&[], &[], 24, 0);
    let one_by_one = seen(&alone, &[], 24, 0);
    let together = seen(&[], &[crowd], 24, 0);
    let blown = seen(&[], &[crowd], 0, 24);
    let as_it_blew = seen(&[], &[crowd], 2, 24);

    assert!(
        apart(&one_by_one, &bare) > 0.15,
        "{}",
        apart(&one_by_one, &bare)
    );
    assert!(
        apart(&one_by_one, &together) < 0.02,
        "{}",
        apart(&one_by_one, &together)
    );
    assert!(
        apart(&blown, &together) > 0.05,
        "{}",
        apart(&blown, &together)
    );
    assert!(
        apart(&as_it_blew, &blown) < 0.02,
        "{}",
        apart(&as_it_blew, &blown)
    );

    field.heard_nothing();
}
