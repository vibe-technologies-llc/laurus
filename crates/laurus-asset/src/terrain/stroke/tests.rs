use std::sync::Arc;

use glam::Vec2;

use super::{Brush, Does, Heights, Limit, Stroke};

const ACROSS: f32 = 200.0;
const BRUSH: Brush = Brush {
    radius: 12.0,
    softness: 0.5,
};
const RAISES: Does = Does::Adds { a_second: 0.2 };

fn rolling() -> Arc<Heights> {
    Arc::new(Heights::made(201, 201, |x, z| {
        0.4 + 0.1 * (x as f32 * 0.2).sin() + 0.1 * (z as f32 * 1.7).cos()
    }))
}

fn drawn(frames: u32, seconds: f32, does: Does) -> Heights {
    let mut stroke = Stroke::over(rolling(), ACROSS, ACROSS);
    let [from, to] = [Vec2::new(30.0, 60.0), Vec2::new(150.0, 100.0)];

    stroke.goes(from, 0.0, &BRUSH, does);

    for frame in 1..=frames {
        let share = frame as f32 / frames as f32;

        stroke.goes(from.lerp(to, share), seconds / frames as f32, &BRUSH, does);
    }

    Heights::clone(stroke.heights())
}

#[test]
fn a_stroke_changes_only_what_is_under_it() {
    let before = rolling();

    for does in [
        RAISES,
        Does::Evens { a_second: 5.0 },
        Does::Levels {
            to: 0.9,
            a_second: 5.0,
        },
    ] {
        let after = drawn(40, 0.66, does);
        let mut changed = 0;

        for z in 0..201 {
            for x in 0..201 {
                let at = Vec2::new(x as f32, z as f32);
                let along = Vec2::new(120.0, 40.0);

                let share = ((at - Vec2::new(30.0, 60.0)).dot(along) / along.length_squared())
                    .clamp(0.0, 1.0);
                let away = at.distance(Vec2::new(30.0, 60.0) + along * share);

                if after.steps_at(x, z) != before.steps_at(x, z) {
                    changed += 1;

                    assert!(away <= BRUSH.radius + 1e-3, "{x} {z}");
                } else if does == RAISES {
                    assert!(away > BRUSH.radius * 0.8, "{x} {z}");
                }
            }
        }

        assert!(changed > 2000, "{changed}");
    }
}

#[test]
fn a_stroke_is_the_same_at_any_number_of_frames_a_second() {
    for does in [RAISES, Does::Evens { a_second: 5.0 }] {
        let wanted = drawn(400, 0.99, does);

        for frames in [4, 30, 59, 144] {
            let other = drawn(frames, 0.99, does);

            for z in 0..201 {
                for x in 0..201 {
                    let off = (other.steps_at(x, z) - wanted.steps_at(x, z)).abs();

                    assert!(off <= 2.0, "{frames}: {off} at {x} {z}");
                }
            }
        }
    }
}

#[test]
fn a_press_alone_is_a_stroke_and_one_lifted_leaves_no_line_behind() {
    let mut stroke = Stroke::over(rolling(), ACROSS, ACROSS);
    let [one, other] = [Vec2::splat(40.0), Vec2::splat(160.0)];

    stroke.goes(one, 0.0, &BRUSH, RAISES);

    assert!(stroke.heights().at(40, 40) > rolling().at(40, 40));

    stroke.lifts();
    stroke.goes(other, 0.1, &BRUSH, RAISES);

    assert!(stroke.heights().at(160, 160) > rolling().at(160, 160));
    assert_eq!(stroke.heights().at(100, 100), rolling().at(100, 100));
}

#[test]
fn what_is_raised_too_slowly_for_one_dab_to_show_rises_all_the_same() {
    let flat = Arc::new(Heights::made(101, 101, |_, _| 0.5));
    let mut stroke = Stroke::over(Arc::clone(&flat), 100.0, 100.0);

    for _ in 0..240 {
        stroke.goes(
            Vec2::splat(50.0),
            1.0 / 60.0,
            &BRUSH,
            Does::Adds { a_second: 1e-4 },
        );
    }

    let risen = stroke.heights().steps_at(50, 50) - flat.steps_at(50, 50);

    assert!((risen - 26.0).abs() <= 1.0, "{risen}");
}

#[test]
fn smoothing_leaves_less_of_what_stands_up_and_flattening_none() {
    let spread = |heights: &Heights| {
        let around = (40..60).flat_map(|z| (40..60).map(move |x| (x, z)));

        let [least, most] = around
            .map(|(x, z)| heights.at(x, z))
            .fold([1.0_f32, 0.0_f32], |[least, most], height| {
                [least.min(height), most.max(height)]
            });

        most - least
    };
    let wide = Brush {
        radius: 30.0,
        softness: 0.2,
    };

    let held = |does: Does| {
        let mut stroke = Stroke::over(rolling(), ACROSS, ACROSS);

        for _ in 0..120 {
            stroke.goes(Vec2::splat(50.0), 1.0 / 60.0, &wide, does);
        }

        spread(stroke.heights())
    };

    let before = spread(&rolling());

    assert!(held(Does::Evens { a_second: 10.0 }) < before * 0.3);
    assert!(
        held(Does::Levels {
            to: 0.6,
            a_second: 10.0
        }) < 1e-3
    );
}

const SIDE: u32 = 201;
const WIDE: Brush = Brush {
    radius: 30.0,
    softness: 0.5,
};
const HELD_FOR: u32 = 120;

fn ground(height: impl Fn(u32, u32) -> f32 + Sync) -> Arc<Heights> {
    Arc::new(Heights::made(SIDE, SIDE, height))
}

fn all() -> impl Iterator<Item = (u32, u32)> {
    (0..SIDE).flat_map(|z| (0..SIDE).map(move |x| (x, z)))
}

fn held_over(mut stroke: Stroke, at: Vec2, brush: &Brush, does: Does) -> Arc<Heights> {
    for _ in 0..HELD_FOR {
        stroke.goes(at, 1.0 / 60.0, brush, does);
    }

    Arc::clone(stroke.heights())
}

fn over(heights: &Arc<Heights>) -> Stroke {
    Stroke::over(Arc::clone(heights), ACROSS, ACROSS)
}

fn moved(before: &Heights, after: &Heights, x: u32, z: u32) -> f32 {
    after.steps_at(x, z) - before.steps_at(x, z)
}

fn cone() -> Arc<Heights> {
    ground(|x, z| {
        let away = Vec2::new(x as f32, z as f32).distance(Vec2::splat(100.0));

        0.2 + (0.6 - away * 0.02).max(0.0)
    })
}

const TERRACES: Does = Does::Terraces {
    step: 0.1,
    a_second: 8.0,
};
const ROUGHENS: Does = Does::Roughens {
    breadth: 9.0,
    from: Vec2::ZERO,
    a_second: 0.02,
};
const WEARS: Does = Does::Wears {
    tall: 40.0,
    a_second: 1.0,
};

#[test]
fn what_shapes_land_goes_alike_at_any_number_of_frames_a_second() {
    for does in [TERRACES, ROUGHENS, WEARS] {
        let wanted = drawn(300, 0.99, does);

        for frames in [30, 240] {
            let other = drawn(frames, 0.99, does);
            let off = all()
                .map(|(x, z)| (other.steps_at(x, z) - wanted.steps_at(x, z)).abs())
                .fold(0.0, f32::max);

            assert!(off <= 2.0, "{does:?} {frames}: {off}");
        }

        assert_ne!(wanted, Heights::clone(&rolling()));
    }
}

#[test]
fn what_shapes_land_keeps_to_the_ground_at_the_edge_of_a_terrain() {
    for does in [TERRACES, ROUGHENS, WEARS, Does::Ramps { from: Vec2::ZERO }] {
        let before = rolling();

        let after = held_over(over(&before), Vec2::new(-10.0, 3.0), &WIDE, does);

        assert_eq!((after.wide(), after.deep()), (SIDE, SIDE), "{does:?}");
        assert_eq!(after.at(150, 150), before.at(150, 150), "{does:?}");
    }
}

#[test]
fn terraces_are_flat_on_each_step_and_counted_from_the_bottom() {
    let slope = ground(|x, _| x as f32 / 200.0);

    let stepped = held_over(over(&slope), Vec2::splat(100.0), &WIDE, TERRACES);

    let flat = (80..=120)
        .filter(|x| {
            let steps = stepped.at(*x, 100) / 0.1;

            (steps - steps.round()).abs() < 0.02
        })
        .count();

    assert!(flat > 28, "{flat}");

    let elsewhere = held_over(over(&slope), Vec2::new(110.0, 100.0), &WIDE, TERRACES);

    for x in 95..=115 {
        assert!(
            (stepped.at(x, 100) - elsewhere.at(x, 100)).abs() < 2e-3,
            "{x}"
        );
    }
}

#[test]
fn two_roughenings_that_overlap_raise_the_same_shapes() {
    let flat = ground(|_, _| 0.5);

    let one = held_over(over(&flat), Vec2::new(90.0, 100.0), &WIDE, ROUGHENS);
    let other = held_over(over(&flat), Vec2::new(115.0, 100.0), &WIDE, ROUGHENS);
    let both = held_over(over(&one), Vec2::new(115.0, 100.0), &WIDE, ROUGHENS);

    let mut shared = 0;

    for (x, z) in all() {
        let [first, second] = [&one, &other].map(|after| moved(&flat, after, x, z));

        assert!(first * second >= -1.0, "{x} {z}: {first} {second}");
        assert!(
            (moved(&flat, &both, x, z) - first - second).abs() <= 2.0,
            "{x} {z}"
        );

        shared += usize::from(first.abs() > 20.0 && second.abs() > 20.0);
    }

    assert!(shared > 100, "{shared}");

    let taken = Does::Roughens {
        breadth: 9.0,
        from: Vec2::ZERO,
        a_second: -0.02,
    };
    let back = held_over(over(&one), Vec2::new(90.0, 100.0), &WIDE, taken);

    for (x, z) in all() {
        assert!(moved(&flat, &back, x, z).abs() <= 2.0, "{x} {z}");
    }
}

#[test]
fn wearing_moves_ground_down_within_the_brush_and_loses_none_of_it() {
    let before = cone();

    let after = held_over(over(&before), Vec2::splat(100.0), &WIDE, WEARS);

    let mut sum = 0.0_f64;
    let mut shifted = 0.0_f64;
    let mut changed = 0_u32;

    for (x, z) in all() {
        let by = f64::from(moved(&before, &after, x, z));

        sum += by;
        shifted += by.abs();
        changed += u32::from(by != 0.0);

        if by != 0.0 {
            let away = Vec2::new(x as f32, z as f32).distance(Vec2::splat(100.0));

            assert!(away <= WIDE.radius + 1e-3, "{x} {z}");
        }
    }

    assert!(after.at(100, 100) < before.at(100, 100));
    assert!(changed > 200 && shifted > 100_000.0, "{changed} {shifted}");
    assert!(sum.abs() <= f64::from(changed), "{sum} over {changed}");
}

#[test]
fn a_ramp_runs_evenly_between_the_heights_at_its_ends_and_is_soft_at_its_sides() {
    let before = ground(|x, z| {
        let rise = if x > 100 { 0.6 } else { 0.2 };

        rise + if (90..=110).contains(&z) { 0.0 } else { 0.1 }
    });
    let [from, to] = [Vec2::new(50.0, 100.0), Vec2::new(150.0, 100.0)];
    let brush = Brush {
        radius: 20.0,
        softness: 0.5,
    };
    let mut stroke = over(&before);

    stroke.goes(to, 0.0, &brush, Does::Ramps { from });

    let ramp = Arc::clone(stroke.heights());

    assert!((ramp.at(50, 100) - 0.2).abs() < 1e-3);
    assert!((ramp.at(100, 100) - 0.4).abs() < 1e-3);
    assert!((ramp.at(150, 100) - 0.6).abs() < 1e-3);
    assert!((ramp.at(100, 105) - 0.4).abs() < 1e-3);

    let side = ramp.at(100, 115);

    assert!(side > before.at(100, 115) + 1e-3 && side < 0.39, "{side}");
    assert_eq!(ramp.at(100, 121), before.at(100, 121));
    assert_eq!(ramp.at(45, 100), before.at(45, 100));

    stroke.goes(from, 0.1, &brush, Does::Ramps { from });

    assert!(Arc::ptr_eq(stroke.heights(), &before));
}

#[test]
fn a_stamp_is_laid_once_as_broad_as_the_brush_and_turned() {
    let flat = ground(|_, _| 0.2);
    let picture = Arc::new(Heights::made(41, 21, |x, _| if x > 20 { 1.0 } else { 0.0 }));
    let brush = Brush {
        radius: 20.0,
        softness: 1.0,
    };

    let pressed = |turned: f32| {
        let mut stroke = over(&flat).stamping(Arc::clone(&picture));

        for _ in 0..HELD_FOR {
            stroke.goes(
                Vec2::splat(100.0),
                1.0 / 60.0,
                &brush,
                Does::Stamps { high: 0.3, turned },
            );
        }

        Arc::clone(stroke.heights())
    };

    let as_it_is = pressed(0.0);
    let turned = pressed(std::f32::consts::FRAC_PI_2);

    assert!((as_it_is.at(115, 100) - 0.5).abs() < 1e-3);
    assert_eq!(as_it_is.at(85, 100), flat.at(85, 100));
    assert_eq!(as_it_is.at(115, 112), flat.at(115, 112));
    assert_eq!(as_it_is.at(125, 100), flat.at(125, 100));
    assert!((turned.at(100, 115) - 0.5).abs() < 1e-3);
    assert_eq!(turned.at(100, 85), flat.at(100, 85));

    let mut without_a_picture = over(&flat);

    without_a_picture.goes(
        Vec2::splat(100.0),
        0.1,
        &brush,
        Does::Stamps {
            high: 0.3,
            turned: 0.0,
        },
    );

    assert!(Arc::ptr_eq(without_a_picture.heights(), &flat));
}

#[test]
fn a_limit_keeps_a_brush_between_two_heights_and_two_slopes() {
    let steps = ground(|x, _| match x {
        0..90 => 0.2,
        90..110 => 0.2 + (x - 90) as f32 * 0.02,
        _ => 0.6,
    });
    let raised = |limit: Limit| {
        let stroke = over(&steps).limited(Some(limit));

        held_over(stroke, Vec2::splat(100.0), &WIDE, RAISES)
    };
    let free = Limit {
        rises: 100.0,
        lowest: 0.0,
        highest: 100.0,
        flattest: 0.0,
        steepest: 90.0,
    };
    let is_raised = |after: &Heights, x: u32| after.at(x, 100) > steps.at(x, 100) + 1e-4;

    let everywhere = raised(free);
    let low = raised(Limit {
        highest: 30.0,
        ..free
    });
    let high = raised(Limit {
        lowest: 50.0,
        ..free
    });
    let flat = raised(Limit {
        steepest: 20.0,
        ..free
    });
    let steep = raised(Limit {
        flattest: 40.0,
        ..free
    });

    assert!([80, 100, 120].iter().all(|x| is_raised(&everywhere, *x)));
    assert!(is_raised(&low, 80) && !is_raised(&low, 120));
    assert!(!is_raised(&high, 80) && is_raised(&high, 120));
    assert!(is_raised(&flat, 80) && !is_raised(&flat, 100));
    assert!(!is_raised(&steep, 80) && is_raised(&steep, 100));
}
