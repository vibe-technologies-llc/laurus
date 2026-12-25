use std::{collections::BTreeMap, fs, sync::Arc, time::Duration};

use laurus_fuzz::Scratch;
use laurus_scene::{Id, Known};
use laurus_script::{Faults, Later, Said, Scripts, script_keeps_the};

use crate::{
    course::Kept,
    game::Game,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{Saved, taken},
    stage::begun_or_come_back,
};

const SCENE: &str = "scene.toml";
const SCRIPT: &str = "a.rhai";
const A_FRAME: Duration = Duration::from_millis(100);
const HELD: &str = r#"laurus = "scene"
version = 1

[entities.box]
place = { at = [0, 0, 0] }
script = { file = "a.rhai" }
"#;
const WAITS: &str = r#"let heard = [];
let ticking = ();
let next = ();
let called = ();

fn begins() {
    ticking = every(0.25, "tick", #{ by: me, count: 3 });
    after(1.0, "once", [1, 2]);
}

fn comes_back() {
    next = after(100.0, "far");
}

fn told(what, with_it) {
    if what == "tick" {
        heard.push([what, with_it.by.id, with_it.count]);
    } else {
        heard.push([what, with_it]);
    }
}

fn each_frame(seconds) {
    if seconds_since_the_start() > 1.6 && called == () {
        called = call_off(ticking);
    }
}
"#;

pub(super) struct Playing {
    pub(super) game: Game,
    pub(super) scratch: Scratch,
}

impl Playing {
    pub(super) fn begun(save: Option<&str>, script: &str) -> Self {
        Self::begun_in(HELD, save, script)
    }

    pub(super) fn begun_in(scene: &str, save: Option<&str>, script: &str) -> Self {
        let scratch = Scratch::made();

        scratch.write(SCENE, scene.as_bytes());
        scratch.write(SCRIPT, script.as_bytes());

        let mut game = Game::default();
        let mut files =
            PrefabFiles::within(Roots::of(&scratch.path(SCENE), None, scratch.folder()))
                .leaving_regions_folded();

        game.world
            .resource_mut::<Scripts>()
            .read(SCRIPT, script)
            .expect("a script");

        let began = files
            .opened_with_regions(&scratch.path(SCENE), game.registry())
            .expect("a scene");
        let save =
            save.map(|save| Saved::understood(save, game.registry()).expect("a save is read"));

        begun_or_come_back(&mut game, &began, files, save).expect("a game");

        Self { game, scratch }
    }

    pub(super) fn plays(mut self, frames: usize) -> Self {
        for _ in 0..frames {
            self.game.advance(A_FRAME);
        }

        assert!(self.game.world.resource::<Faults>().0.is_empty());
        self
    }

    pub(super) fn keeps(&self, variable: &str) -> Said {
        let held = Id::new("box").expect("an id");
        let entity = self
            .game
            .world
            .resource::<Known>()
            .entity(&held)
            .expect("it is there");

        script_keeps_the(&self.game.world, entity, variable).expect("it is kept")
    }

    pub(super) fn saves(&mut self) -> String {
        self.saves_saying(None)
    }

    pub(super) fn saves_saying(&mut self, says: Option<&BTreeMap<String, Said>>) -> String {
        let path = self.scratch.path("save.toml");
        let mut files = PrefabFiles::within(Roots::of(
            &self.scratch.path(SCENE),
            None,
            self.scratch.folder(),
        ));

        let began = Arc::new(
            files
                .opened_with_regions(&self.scratch.path(SCENE), self.game.registry())
                .expect("a scene"),
        );
        let taken = with_the_regions(&mut self.game.world, |regions, world| {
            taken(world, regions, SCENE, &began, &Kept::default())
        });

        taken.saying(says).written_to(&path).expect("a save");
        fs::read_to_string(path).expect("a save")
    }
}

#[test]
fn what_waits_comes_back_from_a_save_with_its_handles_what_is_beside_and_its_beat() {
    let through = Playing::begun(None, WAITS).plays(25);

    let save = Playing::begun(None, WAITS).plays(7).saves();
    let back = Playing::begun(Some(&save), WAITS).plays(18);

    assert_eq!(back.keeps("heard"), through.keeps("heard"));
    assert_eq!(back.keeps("called"), Said::Flag(true));
    assert_eq!(back.keeps("next"), Said::Count(3));
    assert_eq!(back.game.world.resource::<Later>().waiting.len(), 1);
}

#[test]
fn a_save_from_before_waits_had_handles_still_tells_what_waited() {
    let save = r#"laurus = "save"
version = 1
scene = "scene.toml"
later = [[0.25, "box", "once", { table = { a = 1 } }]]

[changes]
"#;
    let back = Playing::begun(Some(save), WAITS).plays(5);
    let Said::List(heard) = back.keeps("heard") else {
        panic!("it keeps what it heard");
    };

    assert_eq!(
        heard.first(),
        Some(&Said::List(vec![
            Said::Text("once".to_owned()),
            Said::Table([("a".to_owned(), Said::Count(1))].into()),
        ]))
    );
}
