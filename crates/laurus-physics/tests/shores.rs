use std::{thread, time::Duration};

use bevy_ecs::{
    entity::Entity,
    schedule::{IntoScheduleConfigs, Schedule},
};
use glam::DVec2;
use laurus_core::sea::shore::{Shoals, Shored};
use laurus_physics::{
    Body, Fluid, Groundwork, Shores, Walker, groundwork_is_laid, shores_are_sounded_at_rest,
};
use laurus_scene::{Place, Water, Whole, Wind};

use crate::yard::{A_SECOND, Yard, at, slab};

const FALLS: f32 = 6.0;

fn blown(speed: f32) -> (Whole, Wind) {
    (
        Whole,
        Wind {
            toward: 90.0,
            speed,
        },
    )
}

fn a_bay(yard: &mut Yard) -> Entity {
    yard.put((
        Place {
            roll: FALLS,
            ..at([0.0, -3.0, 0.0])
        },
        slab([120.0, 1.0, 60.0]),
    ));

    let sheet = yard.put((
        at([0.0; 3]),
        Water {
            wide: 60.0,
            long: 40.0,
            ..Water::default()
        },
    ));

    yard.put_in(
        sheet,
        (
            at([0.0, -10.0, 0.0]),
            slab([60.0, 20.0, 40.0]),
            Fluid::default(),
        ),
    );
    sheet
}

fn deep_and_near(yard: &Yard, sheet: Entity, at: DVec2) -> (f32, f32) {
    let shores = yard.world.resource::<Shores>();
    let shore = shores.of(sheet).expect("a shore");

    let shored = shore.at(at);

    (shored.deep, shored.near)
}

#[test]
fn a_shore_is_known_as_soon_as_what_stands_there_is_and_only_where_a_wind_blows() {
    for (speed, is_known) in [(8.0, true), (0.0, false)] {
        let mut yard = Yard::empty();

        yard.put(blown(speed));

        let sheet = a_bay(&mut yard);

        yard.steps(2);

        assert_eq!(
            yard.world.resource::<Shores>().of(sheet).is_some(),
            is_known
        );
    }
}

#[test]
fn a_shore_is_as_deep_as_what_stands_still_beneath_it_and_leaves_what_moves_out() {
    let mut yard = Yard::empty();

    yard.put(blown(8.0));

    let sheet = a_bay(&mut yard);

    yard.put((at([0.0, 0.0, 0.0]), Walker::default()));
    yard.steps(2);

    let slope = f64::from(FALLS).to_radians().tan();
    let top = 0.5 / f64::from(FALLS).to_radians().cos() - 3.0;

    for x in [-20.0, 0.0, 15.0] {
        let (deep, _) = deep_and_near(&yard, sheet, DVec2::new(x, 4.0));

        assert!(
            (f64::from(deep) + top - slope * x).abs() < 0.03,
            "{deep} at {x}"
        );
    }

    let (_, near) = deep_and_near(&yard, sheet, DVec2::ZERO);

    assert!(near > 7.0, "{near}");
}

#[test]
fn what_comes_to_stand_in_the_water_is_met_by_the_waves_soon_after_and_always_as_soon() {
    let steps_until_it_is_near = || {
        let mut yard = Yard::empty();

        yard.put(blown(8.0));

        let sheet = a_bay(&mut yard);

        yard.steps(A_SECOND);
        yard.put((at([-10.0, 0.0, 0.0]), slab([1.0, 20.0, 1.0])));

        (0..A_SECOND * 4).find(|_| {
            yard.steps(1);

            deep_and_near(&yard, sheet, DVec2::new(-10.0, 0.0)).1 < 0.1
        })
    };

    let first = steps_until_it_is_near();

    assert!(first.is_some_and(|steps| steps < A_SECOND * 2), "{first:?}");
    assert_eq!(first, steps_until_it_is_near());
}

#[test]
fn a_shore_is_sounded_in_a_world_that_takes_no_step_as_it_is_in_one_that_plays() {
    let mut played = Yard::empty();

    played.put(blown(8.0));

    let sheet = a_bay(&mut played);

    played.steps(2);

    let mut at_rest = Yard::empty();
    let mut rests = Schedule::default();

    at_rest.world.init_resource::<Groundwork>();
    rests.add_systems((groundwork_is_laid, shores_are_sounded_at_rest).chain());
    at_rest.put(blown(8.0));

    let left = a_bay(&mut at_rest);

    at_rest.put((at([0.0; 3]), slab([1.0, 20.0, 1.0]), Body::default()));
    rests.run(&mut at_rest.world);

    let sounded = |yard: &Yard, sheet| {
        let shores = yard.world.resource::<Shores>();

        shores.of(sheet).map(|shore| shore.as_ref().clone())
    };
    let as_played = sounded(&played, sheet);

    assert!(as_played.is_some());
    assert!(sounded(&at_rest, left) == as_played);

    at_rest.put((at([-10.0, 0.0, 0.0]), slab([1.0, 20.0, 1.0])));

    let is_met = (0..200).any(|_| {
        rests.run(&mut at_rest.world);
        thread::sleep(Duration::from_millis(10));

        deep_and_near(&at_rest, left, DVec2::new(-10.0, 0.0)).1 < 0.1
    });

    assert!(is_met);
}

#[test]
fn a_sheet_too_large_to_be_sounded_whole_has_a_shore_wherever_land_comes_up_through_it() {
    let mut yard = Yard::empty();

    yard.put(blown(8.0));

    let sheet = yard.put((
        at([0.0; 3]),
        Water {
            wide: 9000.0,
            long: 9000.0,
            ..Water::default()
        },
    ));

    yard.put((at([0.0, -20.0, 0.0]), slab([9000.0, 1.0, 9000.0])));

    let an_island = |yard: &mut Yard, x: f64| {
        yard.put((
            Place {
                roll: FALLS,
                ..at([x, -3.0, 700.0])
            },
            slab([120.0, 1.0, 60.0]),
        ));
    };
    let near = |yard: &Yard, x: f64| {
        yard.world
            .resource::<Shores>()
            .coast_of(sheet)
            .map(|coast| coast.shored_at(DVec2::new(x, 700.0)))
    };

    an_island(&mut yard, 3000.0);
    yard.steps(2);

    assert!(yard.world.resource::<Shores>().of(sheet).is_none());

    let [beach, open] = [3010.0, -2000.0].map(|x| near(&yard, x).expect("a coast"));

    assert!(beach.deep < 4.0 && beach.leans[0] > 0.1, "{beach:?}");
    assert_eq!(open, Shored::OPEN);

    an_island(&mut yard, -2000.0);
    yard.steps(A_SECOND * 2);

    let shallow = near(&yard, -1990.0).expect("a coast");

    assert!((shallow.deep - beach.deep).abs() < 0.1, "{shallow:?}");
}
