use std::{
    env, fs, iter, process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, Vec3};
use laurus_asset::{
    Between, Clip, Cut, Follows, Joint, Keys, Library, Material, Model, Placing, Plain, Rig, Stuff,
    Track, imported, rows_of,
};
use laurus_physics::{Barrier, Barriers, Drawn, Hearing, Physics, Sounds, Stopped};
use laurus_scene::Standing;

use super::{MOST_TRIANGLES, barrier_of};

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

pub fn model_of(plain: Plain) -> Model {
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

fn met(
    (barrier, joint_at): (Barrier, &dyn Fn(u32) -> Option<Affine3A>),
    from: DVec3,
    toward: DVec3,
) -> Option<Stopped> {
    let entity = Entity::from_raw_u32(1).expect("an entity");
    let physics = Physics::default();
    let mut barriers = Barriers::default();

    barriers.stands(entity, &Arc::new(barrier), &Standing::default());
    barriers.hangs(entity, joint_at);
    barriers.settles();

    let hearing = Hearing {
        physics: &physics,
        drawn: Some(Drawn {
            barriers: &barriers,
            is_felt: &|_| false,
        }),
        of: None,
    };

    hearing.first_met(from, toward, 100.0)
}

fn met_at(barrier: Barrier, from: DVec3, toward: DVec3) -> Option<f64> {
    met((barrier, &|_| None), from, toward).map(|stopped| stopped.met.distance)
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

fn of_stuff(model: &Model, changes: impl Fn(&mut Material)) -> Option<Barrier> {
    let mut model = model.clone();

    model.materials.iter_mut().for_each(changes);

    barrier_of(&model)
}

fn sounds_of(barrier: Option<Barrier>) -> Option<Sounds> {
    met((barrier?, &|_| None), DVec3::Z * 5.0, DVec3::NEG_Z).map(|stopped| stopped.sounds)
}

#[test]
fn a_model_sounds_of_what_its_materials_are_and_of_stone_where_they_say_nothing() {
    let wall = boxes(&[([0.0; 3], [4.0, 4.0, 0.1])]);
    let said = |stuff| {
        sounds_of(of_stuff(&wall, |material| {
            material.said_to_be = Some(stuff);
        }))
    };
    let clear = sounds_of(of_stuff(&wall, |material| material.transmission = 1.0));

    assert_eq!(sounds_of(barrier_of(&wall)), Some(Sounds::Stone));
    assert_eq!(said(Stuff::Metal), Some(Sounds::Metal));
    assert_eq!(said(Stuff::Wood), Some(Sounds::Wood));
    assert_eq!(said(Stuff::Cloth), Some(Sounds::Cloth));
    assert_eq!(clear, Some(Sounds::Glass));
}

#[test]
fn leaves_and_what_is_cut_are_no_wall_nor_is_a_figure() {
    let wall = boxes(&[([0.0; 3], [4.0, 4.0, 0.1])]);

    let leafy = of_stuff(&wall, |material| material.lets_through = 0.5);
    let cut = of_stuff(&wall, |material| material.cut = Cut::Below(0.5));

    assert!(leafy.is_none());
    assert!(cut.is_none());
    assert!(barrier_of(&model_of(Plain::Figure)).is_none());
}

fn a_gate_that_slides(leaves: usize) -> Model {
    let mut placed = vec![([-6.0, 0.0, 0.0], [4.0, 4.0, 0.2])];

    placed.extend((0..leaves).map(|leaf| ([4.0 * leaf as f32, 0.0, 0.0], [4.0, 4.0, 0.2])));

    let mut model = boxes(&placed);
    let joint = |under| Joint {
        name: String::new(),
        under,
        rows: rows_of(&Affine3A::IDENTITY),
    };
    let slides = |joint| Track {
        joint,
        between: Between::Straight,
        seconds: vec![0.0, 1.0],
        keys: Keys::Places(vec![[0.0; 3], [0.0, 8.0, 0.0]]),
    };
    let joints = 1..=leaves as u32;

    model.rig = Arc::new(Rig {
        joints: iter::once(joint(None))
            .chain(joints.clone().map(|_| joint(Some(0))))
            .collect(),
        clips: vec![Clip {
            name: "opens".to_owned(),
            seconds: 1.0,
            tracks: joints.map(slides).collect(),
            weighings: Vec::new(),
            turnings: Vec::new(),
            swappings: Vec::new(),
        }],
        ..Rig::default()
    });

    for (number, placing) in model.placings.iter_mut().enumerate() {
        placing.follows = Follows::Joint(number as u32);
    }

    model
}

#[test]
fn what_a_clip_moves_of_a_model_is_heard_where_its_joint_has_it_and_the_rest_where_it_stands() {
    let gate = a_gate_that_slides(1);
    let risen = Affine3A::from_translation(Vec3::Y * 8.0);

    let ahead = |x: f64, at: &dyn Fn(u32) -> Option<Affine3A>| {
        let barrier = barrier_of(&gate).expect("a barrier");

        assert!(barrier.moves());

        met((barrier, at), DVec3::new(x, 0.0, 5.0), DVec3::NEG_Z).is_some()
    };

    assert!(ahead(0.0, &|_| None));
    assert!(ahead(-6.0, &|_| None));
    assert!(!ahead(0.0, &|_| Some(risen)));
    assert!(ahead(-6.0, &|_| Some(risen)));
}

#[test]
fn a_model_no_clip_moves_is_heard_as_one_that_stands_still() {
    let mut gate = a_gate_that_slides(1);

    Arc::make_mut(&mut gate.rig).clips.clear();

    assert!(barrier_of(&gate).is_some_and(|barrier| !barrier.moves()));
}

#[test]
fn of_more_leaves_than_are_kept_the_widest_are() {
    let mut gate = a_gate_that_slides(Barrier::MOST_LEAVES + 1);
    let narrow = 1;

    gate.placings[narrow].rows[0][0] = 2.0;
    gate.placings[narrow].rows[1][1] = 2.0;

    let heard = |number: usize| {
        let x = f64::from(gate.placings[number].rows[0][3]);
        let barrier = barrier_of(&gate).expect("a barrier");

        met((barrier, &|_| None), DVec3::new(x, 0.0, 5.0), DVec3::NEG_Z).is_some()
    };

    assert!(!heard(narrow));
    assert!((2..gate.placings.len()).all(heard));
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
