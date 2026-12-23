use glam::{DVec2, Vec2, Vec3};
use laurus_core::sea::{Sea, surf::Over};
use laurus_physics::{Body, Fluid, Moving, Solid, Walker, Walking};
use laurus_scene::{Place, Tide, Water, Whole, Wind};

use crate::yard::{A_SECOND, Yard, at, slab};

fn of_density(size: [f64; 3], density: f32) -> Solid {
    Solid {
        density,
        ..slab(size)
    }
}

#[test]
fn what_is_lighter_than_water_floats_as_deep_as_it_is_heavy_and_what_is_heavier_sinks() {
    let mut yard = Yard::empty();

    yard.put((at([0.0, -10.5, 0.0]), slab([100.0, 1.0, 100.0])));
    yard.put((
        at([0.0, -5.0, 0.0]),
        slab([50.0, 10.0, 50.0]),
        Fluid::default(),
    ));

    let wood = yard.put((
        Place {
            pitch: 20.0,
            ..at([0.0, 1.0, 0.0])
        },
        of_density([2.0, 1.0, 2.0], 600.0),
        Body::default(),
    ));
    let stone = yard.put((
        at([10.0, 1.0, 0.0]),
        of_density([1.0; 3], 2500.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 20);

    let floats = yard.place(wood).clone();

    assert!((floats.at[1] + 0.1).abs() < 0.05, "{floats:?}");
    assert!(floats.pitch.abs() < 3.0, "{floats:?}");
    assert!((yard.at(stone).y + 9.5).abs() < 0.05, "{}", yard.at(stone));
}

#[test]
fn what_floats_goes_down_with_water_that_grows_shallower_a_little_each_step() {
    const METRES_A_STEP: f64 = 0.01;

    let mut yard = Yard::empty();

    yard.put((at([0.0, -10.5, 0.0]), slab([100.0, 1.0, 100.0])));

    let water = yard.put((
        at([0.0, -5.0, 0.0]),
        slab([50.0, 10.0, 50.0]),
        Fluid::default(),
    ));
    let wood = yard.put((
        at([0.0, 0.0, 0.0]),
        of_density([2.0, 1.0, 2.0], 600.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 10);

    let floated = yard.at(wood).y;

    for _ in 0..A_SECOND * 5 {
        let mut water = yard.world.entity_mut(water);

        water.get_mut::<Solid>().expect("it is filled").size[1] -= METRES_A_STEP;
        water.get_mut::<Place>().expect("it stands").at[1] -= METRES_A_STEP / 2.0;
        yard.steps(1);
    }

    let sank = floated - yard.at(wood).y;
    let level = METRES_A_STEP * (A_SECOND * 5) as f64;

    assert!((sank - level).abs() < 0.1, "{sank} and {level}");
}

#[test]
fn a_stream_carries_what_floats_in_it_the_way_it_faces() {
    let mut yard = Yard::empty();

    yard.put((
        Place {
            bearing: 90.0,
            ..at([0.0, -1.0, 0.0])
        },
        slab([50.0, 2.0, 500.0]),
        Fluid {
            speed: 2.0,
            ..Fluid::default()
        },
    ));

    let raft = yard.put((
        at([0.0, 0.0, 0.0]),
        of_density([2.0, 0.4, 2.0], 400.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 20);

    let velocity = yard.world.get::<Moving>(raft).expect("moving").velocity;

    assert!(
        (velocity - Vec3::new(2.0, 0.0, 0.0)).length() < 0.2,
        "{velocity}"
    );
}

#[test]
fn wind_blows_a_light_thing_off_and_leaves_a_heavy_one() {
    let mut yard = Yard::with_ground();

    yard.put((
        at([0.0, 5.0, 0.0]),
        slab([100.0, 10.0, 100.0]),
        Fluid {
            density: 1.2,
            speed: 15.0,
            ..Fluid::default()
        },
    ));

    let paper = yard.put((
        at([0.0, 0.25, 0.0]),
        of_density([0.5; 3], 5.0),
        Body::default(),
    ));
    let crate_ = yard.put((
        at([5.0, 0.25, 0.0]),
        of_density([0.5; 3], 700.0),
        Body::default(),
    ));

    yard.steps(A_SECOND * 3);

    assert!(yard.at(paper).z < -3.0, "{}", yard.at(paper));
    assert!(yard.at(crate_).z.abs() < 0.01, "{}", yard.at(crate_));
}

const SECONDS_TO_SETTLE: usize = 6;

pub fn blown(speed: f32) -> (Whole, Wind) {
    (
        Whole,
        Wind {
            toward: 90.0,
            speed,
        },
    )
}

pub fn lake(yard: &mut Yard, ripples: f32) {
    let sheet = yard.put((
        at([0.0; 3]),
        Water {
            ripples,
            ..Water::default()
        },
    ));

    yard.put_in(
        sheet,
        (
            at([0.0, -10.0, 0.0]),
            slab([400.0, 20.0, 400.0]),
            Fluid::default(),
        ),
    );
}

#[test]
fn a_light_board_lies_on_the_waves_and_leans_as_they_do() {
    let mut yard = Yard::empty();
    let sea = Sea::raised_by(Vec2::X, 12.0);

    yard.put(blown(12.0));
    lake(&mut yard, 1.0);

    let board = yard.put((
        at([20.0, 0.0, 7.0]),
        of_density([0.8, 0.2, 0.8], 500.0),
        Body::default(),
    ));
    let mut farthest_off: f64 = 0.0;
    let mut squares_off: f64 = 0.0;
    let mut highest: f64 = 0.0;
    let mut most_leant: f32 = 0.0;

    yard.steps(A_SECOND * SECONDS_TO_SETTLE);

    for _ in 0..A_SECOND * 20 {
        yard.steps(1);

        let place = yard.place(board).clone();
        let seconds = yard.world.resource::<Tide>().stepped;

        let face =
            sea.at(seconds)
                .lifted(DVec2::new(place.at[0], place.at[2]), 0.0, &Over::open(1.0));

        let off = (place.at[1] - face.height).abs();

        squares_off += off * off;
        farthest_off = farthest_off.max(off);
        highest = highest.max(face.height.abs());
        most_leant = most_leant.max(place.pitch.abs()).max(place.roll.abs());
    }

    let mostly_off = (squares_off / (A_SECOND * 20) as f64).sqrt();

    assert!(highest > 0.4, "{highest}");
    assert!(mostly_off < 0.1 * highest, "{mostly_off} of {highest}");
    assert!(farthest_off < 0.4 * highest, "{farthest_off} of {highest}");
    assert!((4.0..45.0).contains(&most_leant), "{most_leant}");
}

#[test]
fn a_calm_sheet_or_one_without_ripples_moves_nothing_and_lets_it_sleep() {
    for (speed, ripples) in [(0.0, 1.0), (12.0, 0.0)] {
        let mut yard = Yard::empty();

        yard.put(blown(speed));
        lake(&mut yard, ripples);

        let raft = yard.put((
            at([0.0, 0.0, 0.0]),
            of_density([2.0, 0.4, 2.0], 500.0),
            Body::default(),
        ));

        yard.steps(A_SECOND * 30);

        let before = yard.at(raft);

        yard.steps(A_SECOND);

        assert!(before.length() < 0.01, "{before}");
        assert_eq!(before, yard.at(raft));
    }
}

#[test]
fn a_swimmer_goes_up_and_down_with_the_waves() {
    let mut yard = Yard::empty();
    let sea = Sea::raised_by(Vec2::X, 12.0);

    yard.put(blown(12.0));
    lake(&mut yard, 1.0);

    let swimmer = yard.put((at([5.0, -1.4, 5.0]), Walker::default()));
    let mut depths = [f64::INFINITY, f64::NEG_INFINITY];
    let mut heights = [f64::INFINITY, f64::NEG_INFINITY];

    yard.steps(A_SECOND * SECONDS_TO_SETTLE);

    for _ in 0..A_SECOND * 20 {
        yard.steps(1);

        let feet = yard.at(swimmer);
        let seconds = yard.world.resource::<Tide>().stepped;

        let face = sea
            .at(seconds)
            .lifted(DVec2::new(feet.x, feet.z), 0.0, &Over::open(1.0));

        for (span, now) in [(&mut depths, face.height - feet.y), (&mut heights, feet.y)] {
            *span = [span[0].min(now), span[1].max(now)];
        }
    }

    assert!(yard.world.get::<Walking>(swimmer).is_some());
    assert!(heights[1] - heights[0] > 0.5, "{heights:?}");
    assert!(
        depths[1] - depths[0] < 0.6 * (heights[1] - heights[0]),
        "{depths:?}"
    );
}
