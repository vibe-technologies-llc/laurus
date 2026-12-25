use egui::{Key, Modifiers};
use laurus_scene::{Id, Place};

use super::Deeds;
use crate::{
    bench::Bench,
    graphing::tests::Scratch,
    popup::tests::{SCENE, Screen, a_bench},
};

fn moved(bench: &mut Bench, named: &'static str, to: f64) {
    let post = Id::new("post").expect("an id");

    bench
        .document
        .as_mut()
        .expect("a scene")
        .edit(named, None, |editing| {
            let written = editing.entity(&post).expect("a post");

            written.parts.insert(
                "place".to_owned(),
                toml::from_str(&format!("at = [{to}, 0.0, 0.0]")).expect("a place"),
            );
        });
}

fn stands_at(bench: &Bench) -> f64 {
    let post = Id::new("post").expect("an id");

    bench.document.as_ref().expect("a scene").scene().entities[&post]
        .part::<Place>()
        .expect("a place")
        .at[0]
}

fn shows(screen: &mut Screen, deeds: &mut Deeds, bench: &mut Bench) {
    screen.settles(|ui| deeds.show(ui.ctx(), bench));
}

#[test]
fn the_list_goes_back_and_forward_by_keys_alone_and_tells_each_row_done_or_undone() {
    let scratch = Scratch::new("deeds-by-keys");
    let mut bench = a_bench("deeds-by-keys");
    let mut deeds = Deeds::default();
    let mut screen = Screen::new();

    bench.document = Some(scratch.opened(SCENE));
    moved(&mut bench, "first", 2.0);
    moved(&mut bench, "second", 3.0);
    moved(&mut bench, "third", 4.0);
    deeds.opens(&bench);
    shows(&mut screen, &mut deeds, &mut bench);

    for said in [
        "third, done, where the scene stands",
        "second, done",
        "first, done",
        "As the scene was opened, done, saved",
    ] {
        assert!(
            screen.labels().contains(&said),
            "{said}: {:?}",
            screen.labels()
        );
    }

    for _ in 0..2 {
        screen.presses(Modifiers::NONE, Key::ArrowDown, |ui| {
            deeds.show(ui.ctx(), &mut bench);
        });
    }

    screen.presses(Modifiers::NONE, Key::Enter, |ui| {
        deeds.show(ui.ctx(), &mut bench);
    });

    assert!(!deeds.is_open());
    assert_eq!(stands_at(&bench), 2.0);

    deeds.opens(&bench);
    shows(&mut screen, &mut deeds, &mut bench);

    assert!(screen.labels().contains(&"third, undone"));
    assert!(
        screen
            .labels()
            .contains(&"first, done, where the scene stands")
    );

    screen.presses(Modifiers::NONE, Key::Home, |ui| {
        deeds.show(ui.ctx(), &mut bench);
    });
    screen.presses(Modifiers::NONE, Key::Enter, |ui| {
        deeds.show(ui.ctx(), &mut bench);
    });

    assert_eq!(stands_at(&bench), 4.0);
}

#[test]
fn escape_leaves_the_list_and_the_scene_as_it_was() {
    let scratch = Scratch::new("deeds-escape");
    let mut bench = a_bench("deeds-escape");
    let mut deeds = Deeds::default();
    let mut screen = Screen::new();

    bench.document = Some(scratch.opened(SCENE));
    moved(&mut bench, "first", 2.0);
    deeds.opens(&bench);
    shows(&mut screen, &mut deeds, &mut bench);

    screen.presses(Modifiers::NONE, Key::ArrowDown, |ui| {
        deeds.show(ui.ctx(), &mut bench);
    });
    screen.presses(Modifiers::NONE, Key::Escape, |ui| {
        deeds.show(ui.ctx(), &mut bench);
    });

    assert!(!deeds.is_open());
    assert_eq!(stands_at(&bench), 2.0);
}
