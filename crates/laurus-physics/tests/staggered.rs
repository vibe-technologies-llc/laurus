use bevy_ecs::entity::Entity;
use glam::{DVec2, DVec3, Vec3};
use laurus_physics::{Body, Fluid, Moving, Past, Physics, Solid};
use laurus_scene::{Flat, Lattice, Place, Tilemap, Tiles, Weave, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const NO_SQUARES: [Weave; 3] = [Weave::Isometric, Weave::Hexagons, Weave::HexagonsFlat];
const LONG: usize = 150;
const ROUND: f64 = 0.3;
const STEPS_BETWEEN_LOOKS: usize = 4;

struct Dice(u64);

impl Dice {
    fn under(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

fn seen_from(falls: bool) -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls,
            ..Flat::default()
        },
    ));
    yard
}

fn icy(shape: &str) -> Solid {
    Solid {
        shape: shape.to_owned(),
        friction: 0.0,
        ..Solid::default()
    }
}

fn map_of(weave: Weave, tiles: &Tiles) -> Tilemap {
    Tilemap {
        tiles: tiles.clone().into(),
        grid: weave.name().to_owned(),
        ..Tilemap::default()
    }
}

fn all_whole(wide: usize, high: usize) -> Tiles {
    Tiles::read(&vec!["1 ".repeat(wide); high].join("\n")).expect("a grid")
}

fn met(yard: &Yard, from: DVec2, toward: Vec3) -> Option<DVec3> {
    yard.world
        .resource::<Physics>()
        .ray(from.extend(0.0), toward, 100.0, Past::default())
        .map(|met| met.at)
}

struct Slid {
    along: Vec<f64>,
    off: Vec<f64>,
}

fn slid_along(weave: Weave, tiles: &Tiles, from: DVec2, along: DVec2, speed: f64) -> Slid {
    let mut yard = seen_from(false);
    let into = -along.perp();
    let velocity = (along * speed + into).extend(0.0).as_vec3();

    yard.put((at([0.0; 3]), map_of(weave, tiles), icy("mesh")));

    let body = yard.put((
        at([from.x, from.y, 0.0]),
        Solid {
            size: [ROUND * 2.0; 3],
            ..icy("ball")
        },
        Body::default(),
    ));

    let places: Vec<DVec2> = (0..A_SECOND)
        .map(|_| {
            yard.world.entity_mut(body).insert(Moving {
                velocity,
                spin: Vec3::ZERO,
            });
            yard.steps(1);
            yard.at(body).truncate() - from
        })
        .collect();

    Slid {
        along: places.iter().map(|place| place.dot(along)).collect(),
        off: places.iter().map(|place| place.dot(along.perp())).collect(),
    }
}

#[test]
fn what_is_pressed_along_a_wall_of_diamonds_slides_over_its_seams_and_borders_without_a_catch() {
    let lattice = Lattice::plain(Weave::Isometric);
    let tiles = all_whole(LONG, 1);

    for (first, speed) in [(1, 3.0), (60, 12.0), (55, 25.0)] {
        let [_, _, to, from] = <[DVec2; 4]>::try_from(lattice.corners([first, 0])).expect("four");

        let along = (to - from).normalize();
        let starts = from.midpoint(to) + along.perp() * (ROUND + 0.01);

        let slid = slid_along(Weave::Isometric, &tiles, starts, along, speed);

        assert!(slid.along[A_SECOND - 1] > speed * 0.97, "{speed}");
        assert!(
            slid.off[2..].iter().all(|off| (off + 0.01).abs() < 3e-3),
            "{speed} {:?}",
            slid.off
        );
    }
}

#[test]
fn what_is_pressed_along_a_wall_of_hexagons_follows_it_and_is_never_stopped() {
    for weave in [Weave::Hexagons, Weave::HexagonsFlat] {
        let lattice = Lattice::plain(weave);
        let (tiles, from, along) = match weave {
            Weave::Hexagons => (all_whole(LONG, 2), [2, 0], DVec2::X),
            _ => (all_whole(2, LONG), [1, 2], DVec2::NEG_Y),
        };

        let starts = lattice.middle(from) + along.perp() * (ROUND + 0.7);

        let slid = slid_along(weave, &tiles, starts, along, 6.0);

        for looks in slid.along.windows(STEPS_BETWEEN_LOOKS).skip(10) {
            assert!(looks[STEPS_BETWEEN_LOOKS - 1] > looks[0], "{weave:?}");
        }

        assert!(slid.along[A_SECOND - 1] > 3.0, "{weave:?}");
        assert!(slid.off.iter().all(|off| (-0.5..0.1).contains(off)));
    }
}

#[test]
fn a_ray_meets_the_first_whole_cell_on_its_way_at_its_very_outline() {
    let mut dice = Dice(41);

    for weave in NO_SQUARES {
        let lattice = Lattice::plain(weave);
        let mut tiles = all_whole(90, 90);

        for _ in 0..5000 {
            tiles.put([dice.under(90), dice.under(90)], None);
        }

        let mut yard = seen_from(true);

        yard.put((at([0.0; 3]), map_of(weave, &tiles), icy("mesh")));
        yard.steps(1);

        let is_whole = |at: DVec2| {
            let [column, row] = lattice.cell_at(at);

            usize::try_from(column)
                .ok()
                .zip(usize::try_from(row).ok())
                .is_some_and(|(column, row)| tiles.at(column, row).is_some())
        };
        let [least, most] = lattice.bounds([90, 90]);

        for step in 1..80 {
            let across = least.x + (most.x - least.x) * (f64::from(step) + 0.137) / 80.0;
            let from = DVec2::new(across, most.y + 1.0);

            let expected = (0..200_000)
                .map(|down| from - DVec2::Y * f64::from(down) * 5e-4)
                .take_while(|at| at.y > least.y)
                .find(|at| is_whole(*at));
            let found = met(&yard, from, Vec3::NEG_Y).filter(|at| at.y > least.y - 0.5);

            match (expected, found) {
                (Some(expected), Some(found)) => {
                    assert!((expected.y - found.y).abs() < 2e-3, "{weave:?} {across}");
                }

                (expected, found) => assert_eq!(expected.is_some(), found.is_some(), "{weave:?}"),
            }
        }
    }
}

#[test]
fn a_map_of_any_grid_painted_again_and_again_is_felt_as_one_put_there_afresh() {
    let mut dice = Dice(7);

    for weave in NO_SQUARES {
        let mut tiles = all_whole(90, 80);
        let mut yard = seen_from(true);

        let map: Entity = yard.put((Place::default(), map_of(weave, &tiles), icy("mesh")));

        for round in 0..8 {
            for _ in 0..30 {
                let cell = [dice.under(90), dice.under(80)];
                let tile = (dice.under(3) == 0).then_some(1);

                for column in cell[0]..(cell[0] + 5).min(90) {
                    tiles.put([column, cell[1]], tile);
                }
            }

            yard.world.get_mut::<Tilemap>(map).expect("a map").tiles = tiles.clone().into();
            yard.steps(1);

            let mut afresh = seen_from(true);

            afresh.put((Place::default(), map_of(weave, &tiles), icy("mesh")));
            afresh.steps(1);

            let looks = |yard: &Yard| -> Vec<Option<[i64; 2]>> {
                (0..60)
                    .flat_map(|step| {
                        let away = f64::from(step) * 2.3 - 60.0;

                        [
                            (DVec2::new(away, 30.0), Vec3::NEG_Y),
                            (DVec2::new(-60.0, -away * 0.5 - 20.0), Vec3::X),
                        ]
                    })
                    .map(|(from, toward)| {
                        met(yard, from, toward)
                            .map(|at| [at.x, at.y].map(|at| (at * 1e5).round() as i64))
                    })
                    .collect()
            };

            assert_eq!(looks(&yard), looks(&afresh), "{weave:?} {round}");
        }
    }
}

#[test]
fn a_map_of_no_squares_told_to_be_water_holds_none_and_lets_what_is_in_it_fall() {
    for weave in NO_SQUARES {
        let mut yard = seen_from(true);

        let map = yard.put((
            at([0.0, 0.0, 0.0]),
            map_of(weave, &all_whole(12, 12)),
            icy("mesh"),
            Fluid::default(),
        ));
        let middle = Lattice::plain(weave).middle([5, 5]);
        let body = yard.put((
            at([middle.x, middle.y, 0.0]),
            Solid {
                density: 100.0,
                ..slab([0.3; 3])
            },
            Body::default(),
        ));

        yard.steps(A_SECOND / 2);

        let other = all_whole(12, 12).written().replacen('1', "2", 3);

        yard.world.get_mut::<Tilemap>(map).expect("a map").tiles =
            Tiles::read(&other).expect("a grid").into();
        yard.steps(A_SECOND / 2);

        assert!(yard.at(body).y < middle.y - 4.0, "{weave:?}");
    }
}
