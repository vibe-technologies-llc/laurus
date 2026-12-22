use std::{iter::once, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Culls, Effort, Eye, Placing, Placings, Scene, Shot, Sighting, View};

use crate::{
    culled::{Frame, PICTURE, Yard, from, standing},
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, matt},
};

const AWAY: f64 = 5.0;

struct Dice(u64);

impl Dice {
    fn under(&mut self, most: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        ((self.0 >> 33) % u64::from(most)) as u32
    }
}

fn frame(placings: &Placings, view: View) -> Frame {
    Frame {
        placings: placings.clone(),
        crowds: Vec::new(),
        view,
        size: PICTURE,
        seconds: 0.0,
    }
}

fn told_as_if_never_before(placings: &Placings, filler: &Placing) -> Placings {
    let mut again: Placings = (0..placings.slots())
        .map(|slot| placings.get(slot).unwrap_or(filler).clone())
        .collect();

    for slot in (0..placings.slots()).filter(|slot| placings.get(*slot).is_none()) {
        again.leave(slot);
    }

    again
}

pub(crate) fn of_a_half(bits: u16) -> f32 {
    let [sign, power, share] = [bits >> 15, bits >> 10 & 31, bits & 1023].map(f32::from);

    let size = if power > 0.0 {
        (1.0 + share / 1024.0) * (power - 15.0).exp2()
    } else {
        share * (-24.0_f32).exp2()
    };

    size * (1.0 - 2.0 * sign)
}

fn motion_of(sighting: &Sighting, slot: u32) -> Vec<[f32; 2]> {
    sighting
        .seen
        .iter()
        .zip(&sighting.motion_in_halves)
        .filter(|(seen, _)| seen[0] == slot + 1)
        .map(|(_, motion)| [motion[0], motion[1]].map(of_a_half))
        .collect()
}

#[test]
fn a_frame_sends_only_what_came_went_or_moved_and_nothing_where_all_stands_still() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();
    let mut eye = Eye::new();

    let mut placings: Placings = once(yard.floor()).chain(yard.blocks(300)).collect();

    let view = |number: u32| {
        from(
            DVec3::new(f64::from(number), 2.0, 2.0),
            Vec3::new(0.0, -0.1, -1.0),
        )
    };
    let block = placings.get(7).expect("a block").clone();

    let mut sent =
        |placings: &Placings, number| yard.sighted(&mut eye, &frame(placings, view(number))).sent;

    assert_eq!([0, 1, 2].map(|number| sent(&placings, number)), [301, 0, 0]);

    placings.change(
        7,
        Placing {
            at: block.at + DVec3::Y,
            ..block.clone()
        },
    );
    placings.leave(9);

    let after_a_change = [3, 4].map(|number| sent(&placings, number));

    placings.stand(Placing { whose: 1, ..block });

    let after_one_came = [5, 6].map(|number| sent(&placings, number));

    assert_eq!(after_a_change, [2, 0]);
    assert_eq!(after_one_came, [1, 0]);
    assert_eq!(yard.gpu.complaints().heard, 0);
}

#[test]
fn however_they_come_and_go_a_slot_shows_what_stands_in_it_and_never_what_did() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();
    let mut dice = Dice(7);

    let mut eyes = [(); 2].map(|()| {
        let mut eye = Eye::new();

        eye.culls(Culls::OutsideAndHidden);

        eye
    });
    let filler = yard.floor();
    let blocks: Vec<Placing> = yard.blocks(300).collect();

    let mut placings: Placings = once(yard.floor())
        .chain(blocks.iter().take(50).cloned())
        .collect();
    let mut whose = 1000;

    for number in 0..40 {
        let grows = if number % 10 < 6 { 25 } else { 2 };
        let goes = if number % 10 < 6 { 5 } else { 60 };

        for _ in 0..dice.under(grows) {
            let turn = whose as f32;
            let at = blocks[dice.under(300) as usize].at + DVec3::splat(whose as f64 * 1.37e-4);

            whose += 1;
            placings.stand(if dice.under(4) == 0 {
                yard.posed(whose, at + DVec3::Y, turn)
            } else {
                Placing {
                    whose,
                    at,
                    ..blocks[dice.under(3) as usize].clone()
                }
            });
        }

        for _ in 0..dice.under(goes) {
            placings.leave(1 + dice.under(placings.slots().max(1)));
        }

        for _ in 0..dice.under(6) {
            let slot = 1 + dice.under(placings.slots());
            let moved = placings.get(slot).map(|had| Placing {
                at: had.at + DVec3::new(0.3, 0.1, 0.0),
                turned: Mat3::from_rotation_y(0.2) * had.turned,
                pose: had
                    .pose
                    .as_ref()
                    .and_then(|_| yard.posed(0, DVec3::ZERO, number as f32).pose),
                ..had.clone()
            });

            if let Some(moved) = moved {
                placings.change(slot, moved);
            }
        }

        let view = from(
            DVec3::new(f64::from(number) * 0.2 - 3.0, 2.5, 4.0),
            Vec3::new(0.0, -0.15, -1.0),
        );
        let afresh = told_as_if_never_before(&placings, &filler);

        let [followed, told] = [&placings, &afresh];

        let [followed, told] = [(0, followed), (1, told)]
            .map(|(eye, placings)| yard.sighted(&mut eyes[eye], &frame(placings, view)));

        assert!(followed.seen == told.seen, "frame {number}");
        assert!(followed.depth == told.depth, "frame {number}");
        assert_eq!(told.sent, placings.slots());
        assert!(number == 0 || followed.sent < 110, "{}", followed.sent);
    }

    assert_eq!(yard.gpu.complaints().heard, 0);
}

#[test]
fn what_moved_is_seen_to_have_moved_and_to_stand_once_it_stands() {
    if gpu_is_skipped() {
        return;
    }

    let mut yard = Yard::new();
    let mut eye = Eye::new();

    let view = from(DVec3::ZERO, Vec3::NEG_Z);
    let fin = |whose, x: f64| {
        standing(
            whose,
            yard.of.fin,
            DVec3::new(x, 0.0, -AWAY),
            Vec3::new(2.0, 2.0, 1.0),
        )
    };
    let [first, second] = [fin(1, 0.0), fin(2, 0.4)];
    let moved = |x: f64| Placing {
        at: DVec3::new(x, 0.0, -AWAY),
        ..first.clone()
    };
    let behind: Vec<Placing> = yard.blocks(300).collect();
    let bodies = [0.0, 0.9].map(|turn| yard.posed(3, DVec3::new(0.0, 0.0, -AWAY), turn));

    let mut placings: Placings = [first.clone()].into_iter().collect();
    let Size { height, .. } = PICTURE;
    let pixels_a_metre = height as f32 * 0.5 / ((view.vertical_field * 0.5).tan() * AWAY as f32);

    let mut looks = |placings: &Placings, slot| {
        motion_of(&yard.sighted(&mut eye, &frame(placings, view)), slot)
    };
    let went = |motion: &[[f32; 2]], metres: f32| {
        assert!(motion.len() > 300, "{}", motion.len());

        for [x, y] in motion {
            assert!((x + metres * pixels_a_metre).abs() < 0.02, "{x} {metres}");
            assert!(y.abs() < 0.02, "{y}");
        }
    };

    went(&looks(&placings, 0), 0.0);
    placings.change(0, moved(0.25));
    went(&looks(&placings, 0), 0.25);
    went(&looks(&placings, 0), 0.0);

    placings.change(0, moved(0.1));
    placings.extend(behind.iter().map(|block| Placing {
        at: DVec3::new(block.at.x, block.at.y, 50.0),
        ..block.clone()
    }));
    went(&looks(&placings, 0), -0.15);
    went(&looks(&placings, 0), 0.0);

    placings.change(0, moved(0.2));

    for slot in 1..placings.slots() {
        placings.leave(slot);
    }

    went(&looks(&placings, 0), 0.1);

    placings.leave(0);
    placings.stand(second);
    went(&looks(&placings, 0), 0.0);

    placings.leave(0);
    placings.stand(bodies[0].clone());
    went(&looks(&placings, 0), 0.0);
    placings.change(0, bodies[1].clone());

    let bent = looks(&placings, 0);

    assert!(bent.iter().any(|motion| motion[0].hypot(motion[1]) > 2.0));

    went(&looks(&placings, 0), 0.0);

    assert_eq!(yard.gpu.complaints().heard, 0);
}

#[test]
fn lights_that_move_are_followed_as_if_they_were_told_afresh() {
    if gpu_is_skipped() {
        return;
    }

    let glowing = |x: f32, nits| Square {
        centre: Vec3::new(x, 3.0, 0.0),
        right: Vec3::X * 0.2,
        up: Vec3::Z * 0.2,
        material: matt(0.0, nits),
    };
    let mut lit = Lit::of(&[
        floor(0.5),
        glowing(-2.0, 400.0),
        glowing(0.0, 200.0),
        glowing(2.0, 900.0),
    ]);

    let view = View {
        vertical_field: 1.0,
        ..held(DVec3::Y * 2.5, Vec3::NEG_Y, Vec3::NEG_Z, NO_STOPS)
    };
    let filler = lit.placings.get(0).expect("the floor").clone();

    let followed: Vec<Placings> = (0..8)
        .map(|frame| {
            let slot = 1 + frame % 3;
            let light = lit.placings.get(slot).expect("a light").clone();

            lit.placings.change(
                slot,
                Placing {
                    at: light.at + DVec3::new(1.0, -0.4, 0.7),
                    ..light
                },
            );

            lit.placings.clone()
        })
        .collect();
    let told: Vec<Placings> = followed
        .iter()
        .map(|placings| told_as_if_never_before(placings, &filler))
        .collect();

    let mut filmed = |frames: &[Placings]| {
        let shots = frames.iter().map(|placings| Shot {
            scene: Scene {
                placings,
                sky: NIGHT,
                ..Scene::default()
            },
            view,
            effort: Effort::REFERENCE,
            size: PICTURE,
            since_the_last: Duration::MAX,
            reveals: None,
        });

        lit.studio
            .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light
    };

    let [followed, told] = [followed, told].map(|frames| filmed(&frames));

    assert!(followed.iter().any(|pixel| pixel[1] > 0.1));
    assert!(followed == told);
}
