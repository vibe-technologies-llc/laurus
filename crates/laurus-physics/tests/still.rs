use glam::DVec3;
use laurus_physics::{Body, Felt, Past, Physics, Solid, Stood, Walker};
use laurus_scene::Place;

use crate::yard::{Yard, at, slab};

const LEAST: DVec3 = DVec3::new(-10.0, -10.0, -10.0);
const MOST: DVec3 = DVec3::new(10.0, 10.0, 10.0);

fn still(yard: &Yard, past: &str) -> usize {
    yard.world
        .resource::<Physics>()
        .still_between(
            LEAST,
            MOST,
            Past {
                one: None,
                others: &[],
                layers: past,
            },
        )
        .len()
}

fn kept(yard: &Yard) -> u64 {
    yard.world
        .resource::<Physics>()
        .still_as_it_was(LEAST, MOST, Past::default())
}

#[test]
fn what_stands_still_is_felt_whole_and_what_moves_is_not() {
    let mut yard = Yard::with_ground();

    let crate_ = yard.put((at([2.0, 0.5, 0.0]), slab([1.0, 1.0, 1.0])));

    yard.put((at([-2.0, 0.5, 0.0]), slab([1.0, 1.0, 1.0]), Body::default()));
    yard.put((at([0.0, 0.0, 3.0]), Walker::default()));
    yard.put((
        at([0.0, 0.5, -3.0]),
        Solid {
            lets_through: true,
            ..slab([1.0, 1.0, 1.0])
        },
    ));
    yard.put((
        at([0.0, 0.5, 5.0]),
        Solid {
            layer: "ghosts".to_owned(),
            ..slab([1.0, 1.0, 1.0])
        },
    ));
    yard.steps(1);

    let felt: Vec<Felt> = yard
        .world
        .resource::<Physics>()
        .still_between(LEAST, MOST, Past::default())
        .iter()
        .filter_map(Stood::felt)
        .collect();
    let before = kept(&yard);

    assert_eq!(felt.len(), 3);
    assert!(
        felt.iter()
            .all(|felt| felt.is_filled && felt.triangles.len() == 12)
    );
    assert_eq!(still(&yard, "ghosts"), 2);
    assert_eq!(before, kept(&yard));

    yard.world.get_mut::<Place>(crate_).expect("a place").at = [3.0, 0.5, 0.0];
    yard.steps(1);

    assert_ne!(before, kept(&yard));
}
