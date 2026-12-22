use std::{env, fs, process};

use bevy_ecs::{entity::Entity, query::With};
use laurus_net::Key;
use laurus_scene::Scene;
use laurus_script::{Said, Script, Scripts, Telling, Told};

use super::{Net, Role, both_until};
use crate::{game::Game, record::Record, stage::Folders};

const RECORDS: &str = r#"
fn begins() { record("visits", if recorded("visits") == () { 1 } else { recorded("visits") + 1 }); }

fn told(what, with_it) { record(what, with_it); }
"#;

fn folders(named: &str) -> Folders {
    let folder = env::temp_dir().join(format!("laurus-recorded-over-{named}-{}", process::id()));

    fs::remove_dir_all(&folder).ok();

    Folders {
        sources: folder.join("sources"),
        library: folder.join("library"),
        settings: folder.join("settings"),
        saves: folder.join("saves"),
        upscalers: folder.clone(),
        packs: folder.join("packs"),
    }
}

fn recorded(game: &Game, name: &str) -> Option<Said> {
    game.world.resource::<Record>().of(name).cloned()
}

fn one_run_by(folders: &Folders, net: Option<Net>) -> Game {
    let mut game = Game::default();

    if let Some(net) = net {
        game.world.insert_resource(net);
    }

    game.keeps_the_record_of_this_person(&folders.upscalers.join("scene.toml"), folders);
    game.world
        .resource_mut::<Scripts>()
        .read("records.rhai", RECORDS)
        .expect("a script");
    game.world.spawn(Script {
        file: "records.rhai".to_owned(),
        ..Script::default()
    });
    game.begin(&Scene::default()).expect("a scene");

    game
}

fn is_told(game: &mut Game, what: &str, with_it: Said) {
    let mut scripted = game.world.query_filtered::<Entity, With<Script>>();

    let to = scripted.single(&game.world).expect("one script");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it,
    });
}

#[test]
fn who_joined_finds_what_the_host_recorded_and_their_own_record_stays_as_it_was() {
    let [here, there] = ["host", "joined"].map(folders);

    drop(one_run_by(&here, None));
    drop(one_run_by(&here, None));
    drop(one_run_by(&there, None));

    let hosting = Net::of(Role::Hosts { port: 0 }, Key::new().expect("a key")).expect("hosting");
    let port = hosting.address().expect("an address").port();
    let joining = Net::of(
        Role::Joins {
            at: ([127, 0, 0, 1], port).into(),
            expects: None,
        },
        Key::new().expect("a key"),
    )
    .expect("joining");

    let mut host = one_run_by(&here, Some(hosting));
    let mut joined = one_run_by(&there, Some(joining));

    assert_eq!(recorded(&joined, "visits"), None);

    let long = Said::Text("\u{1}".repeat(30_000));

    is_told(&mut host, "best", Said::Number(41.5));
    is_told(&mut host, "one", long.clone());
    is_told(&mut host, "other", long.clone());

    let is_there = both_until(&mut host, &mut joined, |_, joined| {
        recorded(joined, "best").is_some()
            && recorded(joined, "one").as_ref() == Some(&long)
            && recorded(joined, "other").as_ref() == Some(&long)
    });

    assert!(is_there);
    assert_eq!(recorded(&joined, "visits"), Some(Said::Count(3)));

    is_told(&mut joined, "best", Said::Number(1.0));
    is_told(&mut host, "one", Said::Nothing);
    is_told(&mut host, "best", Said::Number(40.0));

    let is_followed = both_until(&mut host, &mut joined, |_, joined| {
        recorded(joined, "one").is_none() && recorded(joined, "best") == Some(Said::Number(40.0))
    });

    assert!(is_followed);

    drop(joined);
    drop(host);

    let by_themselves = one_run_by(&there, None);

    assert_eq!(recorded(&by_themselves, "visits"), Some(Said::Count(2)));
    assert_eq!(recorded(&by_themselves, "best"), None);

    drop(by_themselves);

    for folders in [here, there] {
        fs::remove_dir_all(folders.upscalers).expect("a folder");
    }
}
