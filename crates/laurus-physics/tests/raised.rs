use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::DVec3;
use laurus_physics::{Body, Fluid, Solid, rests};
use laurus_scene::{Flat, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const FLOOR: f64 = -3.0;
const SHEET: [f64; 3] = [24.0, 2.0, 24.0];
const BELOW_THE_FLOOR: DVec3 = DVec3::new(0.0, FLOOR - 1.5, 0.0);
const A_POND: DVec3 = DVec3::new(0.0, FLOOR + 0.9, 0.0);
const TOP: f64 = SHEET[1] / 2.0;
const FLOATS_WITHIN: f64 = 0.03;
const LIES_AT: f64 = FLOOR + 0.3;
const LONGEST_TO_REST: usize = 60;
const RAFT: f32 = 400.0;
const STONE: f32 = 2500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    WaterFirst,
    ThingsFirst,
    ThingsBackwards,
}

impl Order {
    const ALL: [Self; 3] = [Self::WaterFirst, Self::ThingsFirst, Self::ThingsBackwards];
}

struct Pond {
    yard: Yard,
    water: Entity,
    rafts: Vec<Entity>,
    stones: Vec<Entity>,
}

fn thing(density: f32, stands: [f64; 3]) -> (Place, Solid, Body) {
    (
        at(stands),
        Solid {
            density,
            ..slab([0.6; 3])
        },
        Body::default(),
    )
}

impl Pond {
    fn with_its_sheet_at(sheet: DVec3, order: Order) -> Self {
        let mut yard = Yard::empty();

        yard.put((at([0.0, FLOOR - 0.5, 0.0]), slab([80.0, 1.0, 80.0])));

        let water =
            |yard: &mut Yard| yard.put((at(sheet.to_array()), slab(SHEET), Fluid::default()));
        let first = (order == Order::WaterFirst).then(|| water(&mut yard));

        let mut across: Vec<f64> = (-2..=2).map(|nth| f64::from(nth) * 2.0).collect();

        if order == Order::ThingsBackwards {
            across.reverse();
        }

        let mut lined_up = |density: f32, deep: f64| -> Vec<Entity> {
            across
                .iter()
                .map(|across| yard.put(thing(density, [*across, FLOOR + 0.35, deep])))
                .collect()
        };

        let rafts = lined_up(RAFT, -2.0);
        let stones = lined_up(STONE, 2.0);

        let water = first.unwrap_or_else(|| water(&mut yard));
        let mut pond = Self {
            yard,
            water,
            rafts,
            stones,
        };

        pond.comes_to_rest();
        pond
    }

    fn awake(&self) -> usize {
        self.rafts
            .iter()
            .chain(&self.stones)
            .filter(|one| !rests(&self.yard.world, **one))
            .count()
    }

    fn comes_to_rest(&mut self) {
        let rested = (0..LONGEST_TO_REST).any(|_| {
            self.yard.steps(A_SECOND);
            self.awake() == 0
        });

        assert!(rested, "{} never slept", self.awake());
    }

    fn moves_its_sheet_to(&mut self, stands: DVec3) {
        self.yard
            .world
            .get_mut::<Place>(self.water)
            .expect("it stands")
            .at = stands.to_array();
    }

    fn heights_of(&self, things: &[Entity]) -> Vec<f64> {
        things.iter().map(|one| self.yard.at(*one).y).collect()
    }
}

fn all_are_about(heights: &[f64], height: f64) -> bool {
    heights
        .iter()
        .all(|one| (one - height).abs() < FLOATS_WITHIN)
}

fn floating_in(sheet: DVec3) -> f64 {
    sheet.y + TOP + 0.3 - 0.6 * f64::from(RAFT) / 1000.0
}

#[test]
fn a_sheet_raised_by_its_place_alone_lifts_what_slept_dry_and_lets_go_of_it_once_it_sinks_again() {
    for order in Order::ALL {
        let mut pond = Pond::with_its_sheet_at(BELOW_THE_FLOOR, order);

        let dry = pond.heights_of(&pond.rafts);

        pond.moves_its_sheet_to(A_POND);
        pond.comes_to_rest();

        let [afloat, sunk] = [&pond.rafts, &pond.stones].map(|things| pond.heights_of(things));

        pond.moves_its_sheet_to(A_POND - DVec3::Y * 0.4);
        pond.comes_to_rest();

        let lower = pond.heights_of(&pond.rafts);

        pond.moves_its_sheet_to(BELOW_THE_FLOOR);
        pond.comes_to_rest();

        let dry_again = pond.heights_of(&pond.rafts);

        assert!(all_are_about(&dry, LIES_AT), "{order:?}: {dry:?}");
        assert!(
            all_are_about(&afloat, floating_in(A_POND)),
            "{order:?}: {afloat:?}"
        );
        assert!(all_are_about(&sunk, LIES_AT), "{order:?}: {sunk:?}");
        assert!(
            all_are_about(&lower, floating_in(A_POND) - 0.4),
            "{order:?}: {lower:?}"
        );
        assert!(
            all_are_about(&dry_again, LIES_AT),
            "{order:?}: {dry_again:?}"
        );
    }
}

#[test]
fn a_sheet_taken_aside_lets_go_of_what_it_leaves_and_lifts_what_it_comes_to_alone() {
    for order in Order::ALL {
        let mut pond = Pond::with_its_sheet_at(A_POND, order);

        let aside = A_POND + DVec3::X * (SHEET[0] / 2.0 + 1.0);

        pond.moves_its_sheet_to(aside);
        pond.yard.steps(2);

        let is_left: Vec<bool> = pond
            .rafts
            .iter()
            .map(|raft| pond.yard.at(*raft).x < 0.5)
            .collect();
        let woken: Vec<bool> = pond
            .rafts
            .iter()
            .map(|raft| !rests(&pond.yard.world, *raft))
            .collect();

        pond.comes_to_rest();

        let heights = pond.heights_of(&pond.rafts);
        let expected: Vec<f64> = is_left
            .iter()
            .map(|is_left| {
                if *is_left {
                    LIES_AT
                } else {
                    floating_in(A_POND)
                }
            })
            .collect();

        assert_eq!(woken, is_left, "{order:?}");
        assert!(
            heights
                .iter()
                .zip(&expected)
                .all(|(height, expected)| (height - expected).abs() < FLOATS_WITHIN),
            "{order:?}: {heights:?} and {expected:?}"
        );
    }
}

#[test]
fn a_sheet_moved_every_step_leaves_asleep_what_it_neither_reaches_nor_leaves() {
    const METRES_A_STEP: f64 = 0.01;

    for order in Order::ALL {
        let mut pond = Pond::with_its_sheet_at(A_POND, order);
        let mut woken = 0;

        for step in 1..=A_SECOND * 3 {
            pond.moves_its_sheet_to(A_POND + DVec3::X * METRES_A_STEP * step as f64);
            pond.yard.steps(1);
            woken += pond.awake();
        }

        assert_eq!(woken, 0, "{order:?}");
    }
}

#[test]
fn water_that_rises_over_what_it_covers_already_wakes_what_floats_in_it_and_no_stone_under_it() {
    for order in Order::ALL {
        let mut pond = Pond::with_its_sheet_at(A_POND, order);

        pond.moves_its_sheet_to(A_POND + DVec3::Y * 0.05);
        pond.yard.steps(2);

        let [rafts, stones] = [&pond.rafts, &pond.stones].map(|things| {
            things
                .iter()
                .filter(|one| !rests(&pond.yard.world, **one))
                .count()
        });

        assert_eq!([rafts, stones], [pond.rafts.len(), 0], "{order:?}");
    }
}

#[test]
fn a_sheet_borne_by_what_is_moved_lifts_what_slept_dry() {
    for order in Order::ALL {
        let mut pond = Pond::with_its_sheet_at(BELOW_THE_FLOOR, order);

        let bearer = pond.yard.put(at([0.0; 3]));

        pond.yard
            .world
            .entity_mut(pond.water)
            .insert(ChildOf(bearer));
        pond.comes_to_rest();

        pond.yard
            .world
            .get_mut::<Place>(bearer)
            .expect("it stands")
            .at = (A_POND - BELOW_THE_FLOOR).to_array();
        pond.comes_to_rest();

        let afloat = pond.heights_of(&pond.rafts);

        assert!(
            all_are_about(&afloat, floating_in(A_POND)),
            "{order:?}: {afloat:?}"
        );
    }
}

#[test]
fn what_floated_asleep_falls_once_its_water_is_taken_away_or_grows_shallower_at_once() {
    type Change = fn(&mut Pond);

    let taken_away: Change = |pond| {
        pond.yard.world.despawn(pond.water);
    };
    let grown_shallower: Change = |pond| {
        pond.yard
            .world
            .get_mut::<Solid>(pond.water)
            .expect("it is filled")
            .size[1] = 0.1;
        pond.moves_its_sheet_to(BELOW_THE_FLOOR);
    };

    for order in Order::ALL {
        for changes in [taken_away, grown_shallower] {
            let mut pond = Pond::with_its_sheet_at(A_POND, order);

            changes(&mut pond);
            pond.comes_to_rest();

            let fallen = pond.heights_of(&pond.rafts);

            assert!(all_are_about(&fallen, LIES_AT), "{order:?}: {fallen:?}");
        }
    }
}

#[test]
fn a_pool_of_tiles_raised_by_its_place_alone_lifts_what_slept_dry() {
    const WIDE: usize = 24;

    let mut yard = Yard::empty();

    yard.put((Whole, Flat::default()));
    yard.put((at([0.0, FLOOR - 0.5, 0.0]), slab([80.0, 1.0, 1.0])));

    let pool = yard.put((
        at([-(WIDE as f64) / 2.0, FLOOR - 0.5, 0.0]),
        Tilemap {
            tiles: vec!["1 ".repeat(WIDE); 2].join("\n").as_str().into(),
            ..Tilemap::default()
        },
        Solid {
            shape: "mesh".to_owned(),
            ..Solid::default()
        },
        Fluid::default(),
    ));
    let rafts: Vec<Entity> = (-3..=3)
        .map(|nth| yard.put(thing(RAFT, [f64::from(nth) * 2.0, LIES_AT + 0.05, 0.0])))
        .collect();

    yard.steps(A_SECOND * 10);

    let slept_dry = rafts.iter().all(|raft| rests(&yard.world, *raft));

    yard.world.get_mut::<Place>(pool).expect("it stands").at[1] = FLOOR + 1.9;
    yard.steps(A_SECOND * 20);

    let afloat: Vec<f64> = rafts.iter().map(|raft| yard.at(*raft).y).collect();

    assert!(slept_dry);
    assert!(all_are_about(&afloat, floating_in(A_POND)), "{afloat:?}");
}
