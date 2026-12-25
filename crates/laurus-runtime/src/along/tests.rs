use std::{
    collections::BTreeSet,
    env, fs, process,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_asset::{Block, Library, Wanted};
use laurus_physics::Groundwork;
use laurus_scene::{Id, Moulding, Place, Point, Profile, Registry, Scene, Standing};

use super::{Along, Coming, Grounds, Waited, ahead::LaidAcross, all_asked};
use crate::{Error, block_into, roots::Roots, watch::Watcher};

const LONGER_THAN_A_DROP_TAKES: Duration = Duration::from_millis(100);
const RAILED: &str = r#"
laurus = "scene"
version = 1

[entities.rail]
moulding = { model = "beam.glb", first = "beam.glb" }
profile = {}

[entities.rail-1]
parent = "rail"
place.at = [0.0, 0.0, 0.0]
point.rank = 1

[entities.rail-2]
parent = "rail"
place = { at = [40.0, 2.0, -10.0], roll = 20.0 }
point.rank = 2

[entities.rail-3]
parent = "rail"
place.at = [70.0, 0.0, 10.0]
point.rank = 3
"#;

#[test]
fn nothing_is_still_brought_once_what_is_laid_is_let_go_of() {
    let is_done = Arc::new(AtomicBool::new(false));
    let mut along = Along::kept_in(
        (env::temp_dir(), env::temp_dir()),
        Roots::of(&env::temp_dir(), None, &env::temp_dir()),
        &Watcher::default(),
        Wanted::default(),
    );

    along.coming = Some(Coming {
        thread: thread::spawn({
            let is_done = Arc::clone(&is_done);

            move || {
                thread::sleep(LONGER_THAN_A_DROP_TAKES);
                is_done.store(true, Ordering::Release);

                vec![Err(Error::NoDataFolder)]
            }
        }),
        waited: vec![(Entity::PLACEHOLDER, Waited::Parts(Vec::new()))],
    });

    drop(along);

    assert!(is_done.load(Ordering::Acquire));
}

#[test]
fn what_is_cooked_ahead_bears_the_names_of_what_is_laid_as_it_is_played() {
    let folder = env::temp_dir().join(format!("laurus-laid-ahead-{}", process::id()));
    let beam = Block {
        size: [2.0, 0.2, 0.1],
        is_round: false,
        colour: [150, 110, 70],
        top: None,
        glows: 0.0,
    };

    fs::create_dir_all(&folder).expect("a scratch folder");
    block_into(&folder.join("beam.glb"), &beam).expect("a beam");

    let scene = Scene::read(RAILED, &Registry::default()).expect("a scene");
    let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
    let library = Library::in_folder(folder.join("library"));

    let mut written = LaidAcross::default();

    written.takes(&scene, std::slice::from_ref(&roots));

    let ahead: BTreeSet<_> = written.laid[0]
        .drawn(&library)
        .expect("what is laid")
        .expect("something laid")
        .parts()
        .iter()
        .map(|part| part.name)
        .collect();

    let mut world = World::new();

    world.init_resource::<Groundwork>();

    let rail = &scene.entities[&Id::new("rail").expect("an id")];
    let laid = world
        .spawn((
            rail.part::<Moulding>().expect("a moulding"),
            rail.part::<Profile>().expect("a profile"),
            Standing::default(),
        ))
        .id();

    for point in ["rail-1", "rail-2", "rail-3"] {
        let held = &scene.entities[&Id::new(point).expect("an id")];

        world.spawn((
            held.part::<Point>().expect("a point"),
            held.part::<Place>().expect("a place"),
            ChildOf(laid),
        ));
    }

    let mut along = Along::kept_in(
        (folder.join("library"), folder.join("library")),
        roots,
        &Watcher::default(),
        Wanted::default(),
    );

    let all = all_asked(&mut world, &along.stocks);

    assert!(along.brings_the_stock_at_once(&all));

    let all = all_asked(&mut world, &along.stocks);
    let grounds = Grounds::of(&[], &world);

    let plan = all[0].asked.planned(&all[0].standing, &grounds);
    let played: BTreeSet<_> = plan
        .drawn
        .expect("something drawn")
        .parts()
        .iter()
        .map(|part| part.name)
        .collect();

    assert!(ahead.len() > 2);
    assert_eq!(ahead, played);
    assert_eq!(plan.rows.len(), 1);

    fs::remove_dir_all(folder).ok();
}
