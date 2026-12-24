use std::iter;

use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{
    Body, Cast, Embodied, Fluid, Form, Forms, Moving, Physics, Rope, SleepsOn, Solid,
};
use laurus_scene::{Model, Place};

use crate::yard::{A_SECOND, Yard, at, slab};

const SECONDS_TILL_ALL_SLEEP: usize = 30;
const LATE: [&str; 2] = ["models/late.glb", "models/later.glb"];
const STEPS_TILL_THE_NEXT_IS_MADE: usize = 40;

fn is_asleep(yard: &Yard, entity: Entity) -> bool {
    let embodied = yard.world.get::<Embodied>(entity).expect("a body");

    yard.world.resource::<Physics>().is_asleep(embodied)
}

fn dragged() -> Body {
    Body {
        drag: 1.0,
        spin_drag: 1.0,
        ..Body::default()
    }
}

fn a_crate_on_a_crate(yard: &mut Yard) -> Vec<Entity> {
    yard.put((at([0.0, -0.5, 0.0]), slab([100.0, 1.0, 100.0])));

    [0.5, 1.5]
        .map(|high| yard.put((at([0.0, high, 0.0]), slab([1.0; 3]), Body::default())))
        .to_vec()
}

fn a_raft_in_a_calm(yard: &mut Yard) -> Vec<Entity> {
    yard.put((
        at([0.0, -5.0, 0.0]),
        slab([50.0, 10.0, 50.0]),
        Fluid::default(),
    ));

    vec![yard.put((
        at([0.0, -0.1, 0.0]),
        Solid {
            density: 600.0,
            ..slab([2.0, 1.0, 2.0])
        },
        Body::default(),
    ))]
}

fn a_bucket_on_a_rope(yard: &mut Yard) -> Vec<Entity> {
    let rope = yard.put((
        at([0.0, 4.0, 0.0]),
        Rope {
            length: 1.0,
            ..Rope::default()
        },
    ));

    vec![yard.put_in(rope, (at([0.0, -1.0, 0.0]), slab([0.3; 3]), dragged()))]
}

fn a_crate_on_a_lift(yard: &mut Yard) -> Vec<Entity> {
    yard.put((
        at([0.0, 2.0, 0.0]),
        slab([4.0, 0.2, 4.0]),
        Body::default().led(),
    ));

    vec![yard.put((at([0.0, 2.6, 0.0]), slab([1.0; 3]), Body::default()))]
}

fn a_stone_nothing_pulls_down(yard: &mut Yard) -> Vec<Entity> {
    vec![yard.put((
        at([0.0, 9.0, 0.0]),
        slab([1.0; 3]),
        Body {
            gravity: 0.0,
            ..Body::default()
        },
    ))]
}

fn loaded_asleep(
    lies: impl Fn(&mut Yard) -> Vec<Entity>,
    places: impl IntoIterator<Item = Place>,
) -> (Yard, Vec<Entity>) {
    let mut yard = Yard::empty();

    let all = lies(&mut yard);

    for (entity, place) in all.iter().zip(places) {
        yard.world.entity_mut(*entity).insert((place, SleepsOn));
    }

    (yard, all)
}

#[test]
fn what_slept_sleeps_on_whatever_bears_it_and_does_not_stir() {
    for lies in [
        a_crate_on_a_crate,
        a_raft_in_a_calm,
        a_bucket_on_a_rope,
        a_crate_on_a_lift,
        a_stone_nothing_pulls_down,
    ] {
        let mut yard = Yard::empty();

        let all = lies(&mut yard);
        let slept_after = (0..SECONDS_TILL_ALL_SLEEP * A_SECOND).find(|_| {
            yard.steps(1);
            all.iter().all(|one| is_asleep(&yard, *one))
        });
        let lay: Vec<Place> = all.iter().map(|one| yard.place(*one).clone()).collect();

        assert!(slept_after.is_some(), "{lay:?}");

        let (mut yard, all) = loaded_asleep(lies, lay.clone());

        for _ in 0..A_SECOND * 5 {
            yard.steps(1);

            assert!(all.iter().all(|one| is_asleep(&yard, *one)), "{lay:?}");
        }

        assert!(
            all.iter()
                .zip(&lay)
                .all(|(one, lay)| yard.place(*one) == lay)
        );
    }
}

#[test]
fn what_slept_on_a_lift_goes_up_with_it_as_it_leaves() {
    let mut yard = Yard::empty();

    let on_it = a_crate_on_a_lift(&mut yard)[0];
    let lift = yard
        .world
        .query::<(Entity, &Body)>()
        .iter(&yard.world)
        .find_map(|(entity, body)| body.is_led().then_some(entity))
        .expect("a lift");

    yard.world.entity_mut(on_it).insert(SleepsOn);
    yard.steps(1);

    let slept = is_asleep(&yard, on_it);

    for _ in 0..A_SECOND {
        yard.world.get_mut::<Place>(lift).expect("a place").at[1] += 0.02;
        yard.steps(1);
    }

    let went = yard.at(on_it).y - 2.6;

    assert!(slept);
    assert!((went - 1.2).abs() < 0.05, "{went}");
}

#[test]
fn what_nothing_bears_any_longer_falls_with_all_that_lay_on_it() {
    let on_one_another = |yard: &mut Yard| {
        [5.5, 6.5]
            .map(|high| yard.put((at([0.0, high, 0.0]), slab([1.0; 3]), Body::default())))
            .to_vec()
    };
    let (mut yard, all) =
        loaded_asleep(on_one_another, [5.5, 6.5].map(|high| at([0.0, high, 0.0])));

    yard.steps(A_SECOND);

    let fell: Vec<f64> = all.iter().map(|one| yard.at(*one).y).collect();

    assert!(fell[0] < 1.0 && fell[1] < 2.0, "{fell:?}");
}

#[test]
fn what_slept_and_is_sent_off_before_the_first_step_goes() {
    let mut yard = Yard::empty();

    let all = a_crate_on_a_crate(&mut yard);

    for one in &all {
        yard.world.entity_mut(*one).insert(SleepsOn);
    }

    yard.world.entity_mut(all[1]).insert(Moving {
        velocity: Vec3::X * 5.0,
        ..Moving::default()
    });
    yard.steps(A_SECOND / 4);

    assert!(yard.at(all[1]).x > 0.5, "{}", yard.at(all[1]));
}

fn is_made(yard: &mut Yard, file: &str) {
    let corners = [-0.5, 0.5]
        .into_iter()
        .flat_map(|x| [-0.5, 0.5].map(|y| [-0.5, 0.5].map(|z| [x, y, z])))
        .flatten();

    yard.world
        .resource_mut::<Forms>()
        .keep(file.to_owned(), Cast::Hull, Form::of_a_piece(corners));
}

fn of_a_model(file: &str) -> (Solid, Model) {
    (
        Solid {
            shape: "hull".to_owned(),
            ..Solid::default()
        },
        Model {
            file: file.to_owned(),
            ..Model::default()
        },
    )
}

fn a_stack_of_several_models(yard: &mut Yard, stands_at: f64) -> Vec<Entity> {
    let high = |nth: u32| at([0.0, stands_at + 0.5 + f64::from(nth), 0.0]);
    let [late, later] = LATE;

    vec![
        yard.put((high(0), slab([1.0; 3]), Body::default())),
        yard.put((high(1), of_a_model(late), Body::default())),
        yard.put((high(2), slab([1.0; 3]), Body::default())),
        yard.put((high(3), of_a_model(later), Body::default())),
        yard.put((high(4), slab([1.0; 3]), Body::default())),
    ]
}

fn a_stack_of_several_models_that_lay(yard: &mut Yard, lay: &[Place]) -> Vec<Entity> {
    let all = a_stack_of_several_models(yard, 0.0);

    for (one, lay) in iter::zip(&all, lay) {
        yard.world.entity_mut(*one).insert((lay.clone(), SleepsOn));
    }

    all
}

fn where_a_stack_of_several_models_fell_asleep() -> Vec<Place> {
    let mut yard = Yard::with_ground();

    for file in LATE {
        is_made(&mut yard, file);
    }

    let all = a_stack_of_several_models(&mut yard, 0.0);

    yard.steps(SECONDS_TILL_ALL_SLEEP * A_SECOND);

    assert!(all.iter().all(|one| is_asleep(&yard, *one)));

    all.iter().map(|one| yard.place(*one).clone()).collect()
}

fn lie(yard: &Yard, all: &[Entity]) -> Vec<Place> {
    all.iter().map(|one| yard.place(*one).clone()).collect()
}

#[test]
fn what_slept_in_one_heap_sleeps_on_whichever_of_its_models_is_made_last() {
    let lay = where_a_stack_of_several_models_fell_asleep();

    for made in [LATE, [LATE[1], LATE[0]]] {
        let mut yard = Yard::with_ground();

        let all = a_stack_of_several_models_that_lay(&mut yard, &lay);

        for file in made {
            yard.steps(STEPS_TILL_THE_NEXT_IS_MADE);
            is_made(&mut yard, file);
        }

        for _ in 0..A_SECOND * 5 {
            yard.steps(1);

            assert!(all.iter().all(|one| is_asleep(&yard, *one)), "{made:?}");
        }

        assert!(lie(&yard, &all) == lay, "{made:?}");
    }
}

#[test]
fn what_nothing_bears_any_longer_falls_once_the_last_of_its_heap_is_made() {
    let mut yard = Yard::empty();

    let all = a_stack_of_several_models(&mut yard, 5.0);

    for one in &all {
        yard.world.entity_mut(*one).insert(SleepsOn);
    }

    for file in LATE {
        yard.steps(STEPS_TILL_THE_NEXT_IS_MADE);
        is_made(&mut yard, file);
    }

    let hung = lie(&yard, &all);

    yard.steps(A_SECOND);

    let lies = lie(&yard, &all);

    assert!(
        iter::zip(&hung, &lies).all(|(hung, lies)| lies.at[1] < hung.at[1] - 3.0),
        "{lies:?}"
    );
}

#[test]
fn what_is_sent_off_while_others_of_its_heap_are_awaited_is_not_halted_as_they_come() {
    let lay = where_a_stack_of_several_models_fell_asleep();
    let mut yard = Yard::with_ground();

    let all = a_stack_of_several_models_that_lay(&mut yard, &lay);
    let on_top = all[4];

    yard.steps(STEPS_TILL_THE_NEXT_IS_MADE);
    yard.world.entity_mut(on_top).insert(Moving {
        velocity: Vec3::new(8.0, 4.0, 0.0),
        ..Moving::default()
    });
    yard.steps(12);

    let went = yard.at(on_top);

    for file in LATE {
        is_made(&mut yard, file);
    }

    yard.steps(5);

    let goes_on = yard.at(on_top);

    assert!(!is_asleep(&yard, on_top));
    assert!(goes_on.x > went.x + 0.5, "{went} {goes_on}");
    assert!(all[..4].iter().all(|one| is_asleep(&yard, *one)));
}
