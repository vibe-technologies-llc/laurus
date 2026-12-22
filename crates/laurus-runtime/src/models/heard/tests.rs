use std::{
    env, fs, process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_asset::{Library, Model, Placing, Plain, imported};
use laurus_physics::{Barrier, Barriers, Drawn, Hearing, Physics};
use laurus_scene::Standing;

use super::{MOST_TRIANGLES, barrier_of};

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

fn model_of(plain: Plain) -> Model {
    let folder = env::temp_dir().join(format!(
        "laurus-heard-{}-{}",
        process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    let path = folder.join("plain.glb");

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(&path, plain.as_glb()).expect("a model");

    let model = imported(&path, &Library::in_folder(folder.join("library")))
        .expect("a model")
        .it;

    fs::remove_dir_all(&folder).ok();

    model
}

fn boxes(placed: &[([f32; 3], [f32; 3])]) -> Model {
    let mut model = model_of(Plain::Box);

    let first = model.placings[0];

    model.placings = placed
        .iter()
        .map(|([x, y, z], [wide, high, deep])| Placing {
            rows: [
                [*wide, 0.0, 0.0, *x],
                [0.0, *high, 0.0, *y],
                [0.0, 0.0, *deep, *z],
            ],
            ..first
        })
        .collect();

    model
}

fn middle_of(model: &Model) -> DVec3 {
    let [x, y, z] = model.meshes[0].grid.centre;

    DVec3::new(f64::from(x), f64::from(y), f64::from(z))
}

fn met_at(barrier: Barrier, from: DVec3, toward: DVec3) -> Option<f64> {
    let physics = Physics::default();
    let mut barriers = Barriers::default();

    barriers.stands(
        Entity::from_raw_u32(1).expect("an entity"),
        &Arc::new(barrier),
        &Standing::default(),
    );
    barriers.settles();

    let hearing = Hearing {
        physics: &physics,
        drawn: Some(Drawn {
            barriers: &barriers,
            is_felt: &|_| false,
        }),
        of: None,
    };

    hearing
        .first_met(from, toward, 100.0)
        .map(|stopped| stopped.met.distance)
}

#[test]
fn a_house_is_heard_as_it_stands_with_its_doorway_open() {
    let house = || {
        let walls = boxes(&[
            ([-3.0, 1.5, 0.0], [5.0, 3.0, 0.2]),
            ([3.0, 1.5, 0.0], [5.0, 3.0, 0.2]),
            ([0.0, 2.6, 0.0], [1.0, 0.8, 0.2]),
        ]);

        barrier_of(&walls).expect("a barrier")
    };
    let before = |x: f64, y: f64| DVec3::new(x, y, 5.0);

    let lowest = |x: f64| met_at(house(), before(x, 0.8), DVec3::NEG_Z);

    assert_eq!(lowest(0.0), None);
    assert!(lowest(-2.0).is_some_and(|gone| (gone - 4.9).abs() < 0.11));
    assert!(lowest(2.0).is_some_and(|gone| (gone - 4.9).abs() < 0.11));
    assert!(met_at(house(), before(0.0, 2.8), DVec3::NEG_Z).is_some());
}

#[test]
fn a_ball_is_heard_by_fewer_triangles_than_it_is_drawn_by_and_where_it_is_drawn() {
    let ball = model_of(Plain::Ball);
    let drawn = ball.meshes[0].indices.len() / 3;

    let barrier = barrier_of(&ball).expect("a barrier");
    let triangles = barrier.triangles();
    let gone = met_at(
        barrier,
        DVec3::new(5.0, 0.03, 0.02) + middle_of(&ball),
        DVec3::NEG_X,
    )
    .expect("the ball");

    assert!(
        triangles > 50 && triangles < drawn / 2,
        "{triangles} of {drawn}"
    );
    assert!((gone - 4.5).abs() < 0.05, "{gone}");
}

#[test]
fn what_follows_joints_and_what_light_goes_through_is_no_wall() {
    let figure = model_of(Plain::Figure);
    let mut pane = boxes(&[([0.0; 3], [4.0, 4.0, 0.1])]);

    assert!(barrier_of(&pane).is_some());

    pane.materials
        .iter_mut()
        .for_each(|material| material.transmission = 1.0);

    assert!(barrier_of(&pane).is_none());
    assert!(barrier_of(&figure).is_none());
}

#[test]
fn a_model_of_more_than_can_be_traced_is_heard_coarser_and_not_left_out() {
    let mut model = model_of(Plain::Ball);

    let ball = model.placings[0];

    model.placings = (0..400)
        .map(|number| {
            let mut placing = ball;

            placing.rows[0][3] += (number % 20) as f32 * 3.0;
            placing.rows[2][3] += (number / 20) as f32 * 3.0;
            placing
        })
        .collect();

    let barrier = barrier_of(&model).expect("a barrier");

    assert!(barrier.triangles() <= MOST_TRIANGLES);
    assert!(barrier.triangles() > 400);
}
