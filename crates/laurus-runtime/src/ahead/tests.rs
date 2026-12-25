use std::{
    cell::Cell,
    path::Path,
    sync::{Arc, mpsc::channel},
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_render::Room;
use laurus_scene::Scene;
use laurus_script::{Faults, Said, Script, Scripts};

use super::{
    Ahead, HowReady, Meant, WhyNotReady, could_not_open,
    readying::{Coming, LettingGo, MakesDo, Readying, Taken, waits_for_room},
};
use crate::{
    course::{Kept, Wish, Wished},
    error::{Error, Result},
    game::Game,
};

const A_FRAME: Duration = Duration::from_millis(16);
const LONGEST_WAITED: Duration = Duration::from_secs(20);
const A_LOOK: Duration = Duration::from_millis(1);

fn plays(script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", script)
        .expect("a script");
    game.world.spawn(Script {
        file: "a.rhai".to_owned(),
        ..Script::default()
    });
    game.begin(&Scene::default()).expect("it begins");

    game
}

fn goes_on(game: &mut Game) -> Vec<Wish> {
    game.advance(A_FRAME);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    std::mem::take(&mut game.world.resource_mut::<Wished>().0)
}

fn kept(game: &Game, name: &str) -> Said {
    let kept = &game.world.resource::<Kept>().0;

    kept.get(name).cloned().unwrap_or_default()
}

fn makes_ready(scene: &str) -> Wish {
    Wish::MakeReady {
        scene: scene.to_owned(),
    }
}

fn settled<T: Send + 'static>(mut readying: Readying<T>) -> Result<Readying<T>> {
    let began = Instant::now();

    loop {
        let (follows, stands) = readying.follows()?;

        if stands == HowReady::Ready {
            return Ok(follows);
        }

        assert!(began.elapsed() < LONGEST_WAITED);

        sleep(A_LOOK);
        readying = follows;
    }
}

#[test]
fn a_scene_asked_for_twice_is_asked_for_once_and_another_takes_its_place() {
    let mut game = plays(
        r#"
        let frames = 0;

        fn each_frame(seconds) {
            frames += 1;

            switch frames {
                1 => { make_ready("cellar.toml"); make_ready("cellar.toml"); }
                2 => make_ready("cellar.toml"),
                3 => make_ready("attic.toml"),
                4 => let_scene_go("cellar.toml"),
                5 => let_scene_go("attic.toml"),
            }

            keep("cellar", how_ready("cellar.toml") != ());
            keep("attic", how_ready("attic.toml") != ());
        }
        "#,
    );
    let known = |game: &Game| ["cellar", "attic"].map(|name| kept(game, name) == Said::Flag(true));

    let begun = std::mem::take(&mut game.world.resource_mut::<Wished>().0);

    assert_eq!(begun, [makes_ready("cellar.toml")]);
    assert_eq!(known(&game), [true, false]);

    assert_eq!(goes_on(&mut game), []);
    assert_eq!(known(&game), [true, false]);

    assert_eq!(goes_on(&mut game), [makes_ready("attic.toml")]);
    assert_eq!(known(&game), [false, true]);

    assert_eq!(goes_on(&mut game), []);
    assert_eq!(known(&game), [false, true]);

    assert_eq!(goes_on(&mut game), [Wish::LetSceneGo]);
    assert_eq!(known(&game), [false, false]);
}

#[test]
fn a_script_is_told_how_far_a_scene_is_that_it_is_ready_and_why_it_failed() {
    let mut game = plays(
        r#"
        fn begins() { make_ready("cellar.toml"); }

        fn each_frame(seconds) {
            let cellar = how_ready("cellar.toml");

            keep("said", `${cellar.share} ${cellar.is_ready} ${cellar.has_failed} ${cellar.why}`);
        }
        "#,
    );

    let mut said_once = |stands| {
        Ahead::stands(&mut game.world, stands);
        goes_on(&mut game);

        kept(&game, "said")
    };
    let text = |said: &str| Said::Text(said.to_owned());

    assert_eq!(
        said_once(HowReady::Coming { share: 0.5 }),
        text("0.5 false false ")
    );
    assert_eq!(said_once(HowReady::Ready), text("1.0 true false "));
    assert_eq!(
        said_once(HowReady::Failed(WhyNotReady::NoRoom)),
        text("1.0 true false ")
    );

    Ahead::is_lost(&mut game.world, WhyNotReady::NoRoom);
    goes_on(&mut game);

    assert_eq!(kept(&game, "said"), text("0.0 false true no-room"));
}

#[test]
fn a_game_nobody_makes_a_scene_ready_for_is_told_so() {
    let mut game = plays("fn begins() { make_ready(\"cellar.toml\"); }");

    Ahead::is_not_to_be_had(&mut game.world);

    assert_eq!(
        game.world.resource::<Ahead>().how("cellar.toml"),
        Some(HowReady::Failed(WhyNotReady::NotToBeHad))
    );
}

#[test]
fn what_is_opened_on_its_thread_is_ready_once_it_is_done() {
    let (goes, waits) = channel();
    let readying = Readying::begins(
        Path::new("cellar.toml"),
        LettingGo::default(),
        move |_, _| {
            waits.recv().ok();

            Ok("the cellar")
        },
    )
    .expect("a thread");

    let (readying, stands) = readying.follows().expect("nothing failed");

    assert_eq!(stands, HowReady::Coming { share: 0.0 });

    goes.send(()).expect("it waits");

    match settled(readying).expect("it opens").taken() {
        Taken::Here(here) => assert_eq!(*here, "the cellar"),
        Taken::Coming(_) => panic!("it is still coming"),
    }
}

#[test]
fn what_is_gone_to_before_it_is_ready_goes_on_with_the_opening_and_the_share_it_has() {
    let (goes, waits) = channel();
    let (steps, has_stepped) = channel();

    let readying = Readying::begins(
        Path::new("cellar.toml"),
        LettingGo::default(),
        move |_, tidings| {
            tidings.progress.has_read_the_scene(0);
            steps.send(()).ok();
            waits.recv().ok();

            Ok(7)
        },
    )
    .expect("a thread");

    has_stepped.recv().expect("it began");

    let (readying, _) = readying.follows().expect("nothing failed");
    let Taken::Coming(Coming { opens, share, .. }) = readying.taken() else {
        panic!("it is here already");
    };

    assert!(share > 0.0 && share < 1.0, "{share}");

    goes.send(()).expect("it waits");

    assert_eq!(opens.join().expect("no panic").expect("it opens"), 7);
}

#[test]
fn what_fails_as_it_is_opened_is_told_by_its_kind() {
    let fails = |error: Error| {
        let readying = Readying::<()>::begins(
            Path::new("cellar.toml"),
            LettingGo::default(),
            move |_, _| Err(error),
        );

        let failed = settled(readying.expect("a thread"))
            .err()
            .expect("it fails");

        HowReady::failed("cellar.toml", &failed)
    };

    assert_eq!(
        fails(Error::NoRoomToMakeReady),
        HowReady::Failed(WhyNotReady::NoRoom)
    );
    assert_eq!(
        fails(Error::NoSuchFile {
            path: "cellar.toml".into()
        }),
        HowReady::Failed(WhyNotReady::NoSuchScene)
    );
    assert_eq!(
        fails(Error::NotToBeNamed),
        HowReady::Failed(WhyNotReady::NotOpened)
    );
}

#[test]
fn what_is_let_go_gives_up_and_frees_its_thread_and_the_next_begins_only_then() {
    let held = Arc::new(());
    let is_held = Arc::downgrade(&held);
    let mut letting_go = LettingGo::default();

    let first = Readying::begins(
        Path::new("cellar.toml"),
        LettingGo::default(),
        move |wanted, _| {
            while !wanted.is_given_up() {
                sleep(A_LOOK);
            }

            Ok(held)
        },
    )
    .expect("a thread");

    first.lets_go(&mut letting_go);

    let next = Readying::begins(Path::new("attic.toml"), letting_go.taken(), move |_, _| {
        Ok(is_held.upgrade().is_none())
    })
    .expect("a thread");

    match settled(next).expect("it opens").taken() {
        Taken::Here(was_free) => assert!(*was_free),
        Taken::Coming(_) => panic!("it is still coming"),
    }
}

#[test]
fn a_scene_waits_for_room_and_fails_where_none_comes() {
    let looks = Cell::new(0);
    let gets_room = || {
        looks.set(looks.get() + 1);

        Room {
            most: 1600,
            used: if looks.get() < 3 { 1550 } else { 1500 },
        }
    };
    let never = || Room {
        most: 1600,
        used: 1501,
    };

    assert!(waits_for_room(|| true, gets_room, LONGEST_WAITED).is_ok());
    assert_eq!(looks.get(), 3);

    assert!(matches!(
        waits_for_room(|| true, never, Duration::ZERO),
        Err(Error::NoRoomToMakeReady)
    ));
    assert!(waits_for_room(|| false, never, LONGEST_WAITED).is_ok());
}

#[test]
fn a_scene_gone_over_to_gives_way_to_nobody() {
    let never = || Room {
        most: 1600,
        used: 1600,
    };
    let began = Instant::now();

    let readying = Readying::begins(
        Path::new("cellar.toml"),
        LettingGo::default(),
        move |_, tidings| {
            let gives_way = tidings.gives_way.as_ref().expect("one is played meanwhile");

            gives_way.waits_for_room(never)
        },
    )
    .expect("a thread");

    let Taken::Coming(Coming { opens, .. }) = readying.taken() else {
        panic!("it is here already");
    };

    assert!(opens.join().expect("no panic").is_ok());
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn the_one_played_is_robbed_once_it_makes_do_with_less_than_before() {
    let before = MakesDo {
        levels_coarser: 1,
        regions_shut_out: 2,
    };
    let coarser = MakesDo {
        levels_coarser: 2,
        ..before
    };
    let smaller = MakesDo {
        regions_shut_out: 3,
        ..before
    };

    assert!(!before.is_worse_than(before));
    assert!(!MakesDo::default().is_worse_than(before));
    assert!(coarser.is_worse_than(before));
    assert!(smaller.is_worse_than(before));
}

#[test]
fn a_tape_tells_scripts_again_when_a_scene_was_ready() {
    const COUNTS: &str = r#"
    let waited = 0;

    fn begins() { make_ready("cellar.toml"); }

    fn each_frame(seconds) {
        if !how_ready("cellar.toml").is_ready { waited += 1; }

        keep("waited", waited);
    }
    "#;

    let mut played = plays(COUNTS);
    let mut replayed = plays(COUNTS);

    played.record();

    for frame in 0..6 {
        if frame == 4 {
            Ahead::stands(&mut played.world, HowReady::Ready);
        }

        played.advance(A_FRAME);
    }

    for taped in played.recorded() {
        replayed.replay(&taped);
    }

    assert_eq!(kept(&played, "waited"), Said::Count(5));
    assert_eq!(kept(&replayed, "waited"), Said::Count(5));
}

#[test]
fn a_scene_that_fails_as_it_opens_leaves_the_game_that_plays_and_says_why() {
    let mut game = plays(
        r#"
        fn each_frame(seconds) {
            if kept("asked") == () {
                keep("asked", true);
                make_ready("cellar.toml");
            }

            let how = how_ready("cellar.toml");

            if how != () && how.has_failed { keep("why", how.why); }
        }
        "#,
    );

    let wished = goes_on(&mut game);

    Ahead::stands(&mut game.world, HowReady::Ready);

    could_not_open(
        &mut game.world,
        &Meant::Wished(Wish::GoTo {
            scene: "attic.toml".to_owned(),
        }),
        &Error::NoRoomToMakeReady,
    );
    goes_on(&mut game);

    assert_eq!(wished, [makes_ready("cellar.toml")]);
    assert_eq!(kept(&game, "why"), Said::Nothing);

    could_not_open(
        &mut game.world,
        &Meant::Wished(Wish::GoTo {
            scene: "cellar.toml".to_owned(),
        }),
        &Error::NoRoomToMakeReady,
    );
    goes_on(&mut game);

    assert_eq!(kept(&game, "why"), Said::Text("no-room".to_owned()));
    assert_eq!(game.why_no_longer_with_others(), None);

    could_not_open(&mut game.world, &Meant::Joining, &Error::NoRoomToMakeReady);

    assert_eq!(game.why_no_longer_with_others(), Some("not-opened"));
}
