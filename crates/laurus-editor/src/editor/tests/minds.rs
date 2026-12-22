use std::fs;

use egui::{Color32, Pos2, accesskit::Action, vec2};
use laurus_platform::{Event, Key, Scroll};
use laurus_runtime::{Intent, Mind, Turn};
use laurus_scene::{Id, Known, Place};

use super::{Driven, id, looks::WINDOWS, moved, touch::is_of};
use crate::{
    dock::Pane,
    look,
    minding::Chart,
    panels::{
        canvas::side::CONDITION,
        mind::{MAKES_A_MIND, MAKES_A_STATE, STOPS_TRYING, TRIES},
    },
};

const YARD: &str = "laurus = \"scene\"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.guard]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = { watches = \"thief\", sight = 12.0, hearing = 5.0 }

[entities.guard-watches]
parent = \"guard\"
intent = { name = \"watches\", begins = true, x = 0.0, y = 0.0 }

[entities.guard-chases]
parent = \"guard\"
intent = { name = \"chases\", does = \"follow\", within = 1.5, x = 260.0, y = 0.0 }

[entities.guard-returns]
parent = \"guard\"
intent = { name = \"returns\", does = \"go\", to = [0.0, 0.0, 0.0], then = \"watches\", x = 130.0, y = 110.0 }

[entities.guard-spots]
parent = \"guard\"
turn = { to = \"chases\", when = \"sees\" }

[entities.guard-loses]
parent = \"guard\"
turn = { from = \"chases\", to = \"returns\", when = \"unseen > 0.5\" }

[entities.guard-heeds]
parent = \"guard\"
turn = { from = \"watches\", to = \"returns\", when = \"whistle\" }

[entities.thief]
place.at = [0.0, 0.02, 6.0]
walker = {}

[entities.view]
place = { at = [0.0, 6.0, 14.0], pitch = -20.0 }
view = {}
";

impl Driven {
    fn with_a_guard(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), YARD).expect("a scene");
        })?;

        driven.editor.brings_up(Some(Pane::Mind));
        driven.chooses_in_the_graph("guard");

        Some(driven)
    }

    fn mind_chart(&self) -> Chart {
        Chart::of(self.document(), &id("guard"))
    }

    fn state_of_the_mind(&self) -> Option<&str> {
        self.editor.panels.mind.current()
    }

    fn on_the_row(&self, label: &str, held: &str) -> Pos2 {
        let row = self.bounds_of(label).center();
        let mut said = self.editor.face.said.iter();

        said.find(|(text, within)| text == held && (within.center().y - row.y).abs() < 2.0)
            .map(|(_, within)| within.center())
            .expect("it is on the row")
    }

    fn scrolls_down_over(&mut self, said: &str) {
        let scrolled = Event::Scrolled(Scroll {
            notches_down: 10.0,
            ..Scroll::default()
        });

        self.frame(&[moved(self.bounds_of(said).center()), scrolled]);
        self.settles();
    }

    fn has_ink(&self, colour: Color32) -> bool {
        self.stands_in_the_world()
            .iter()
            .any(|seen| is_of(&seen.corner, colour))
    }
}

#[test]
fn a_state_of_a_mind_made_named_moved_joined_and_deleted_is_a_deed_each_that_is_undone() {
    let Some(mut driven) = Driven::with_a_guard("mind-deeds") else {
        return;
    };

    let before = driven.document().scene().clone();

    driven.click_on(MAKES_A_STATE);

    let made: Id = driven.editor.bench.foremost.clone().expect("a state made");

    assert_eq!(made, id("guard-state"));
    assert_eq!(driven.document().can_undo(), Some("make a state"));

    driven.frame(&[]);
    driven.click(driven.on_the_row("Name", "state"));
    driven.press_with_control(Key::KeyA);
    driven.types("rests");
    driven.press(Key::Enter);

    assert_eq!(driven.part_of::<Intent>("guard-state").name, "rests");
    assert_eq!(driven.document().can_undo(), Some("rename a state"));

    driven.frame(&[]);

    let placed = driven.part_of::<Intent>("guard-state");
    let at = driven.bounds_of("rests").left_center() + vec2(12.0, 0.0);

    driven.drag(at, at + vec2(30.0, 24.0));
    driven.frame(&[]);

    let moved = driven.part_of::<Intent>("guard-state");

    assert!(
        moved.x > placed.x && moved.y > placed.y,
        "{placed:?} {moved:?}"
    );
    assert_eq!(driven.document().can_undo(), Some("move a state"));

    let from = driven.bounds_of("returns").right_center();
    let to = driven.bounds_of("rests").left_center() + vec2(12.0, 0.0);

    driven.drag(from, to);
    driven.frame(&[]);

    let joined: Vec<Turn> = driven
        .mind_chart()
        .turns
        .into_iter()
        .map(|(_, turn)| turn)
        .filter(|turn| turn.from == "returns" && turn.to == "rests")
        .collect();

    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].when, "done");
    assert_eq!(driven.document().can_undo(), Some("draw a turn"));

    driven.chooses_in_the_graph("guard-state");
    driven.click_on("Delete state");

    assert_eq!(driven.document().can_undo(), Some("delete a state"));
    assert_eq!(driven.mind_chart().turns.len(), 3);

    for undoes in [
        "delete a state",
        "draw a turn",
        "move a state",
        "rename a state",
        "make a state",
    ] {
        assert_eq!(driven.document().can_undo(), Some(undoes));

        driven.press_with_control(Key::KeyZ);
    }

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn a_turn_of_a_mind_is_changed_and_deleted_beside_the_graph_and_a_fault_in_it_is_refused() {
    let Some(mut driven) = Driven::with_a_guard("mind-turns") else {
        return;
    };

    driven.chooses_in_the_graph("guard-loses");

    let before = driven.document().scene().clone();

    driven.writes_over(CONDITION, "unseen >");
    driven.press(Key::Enter);

    assert_eq!(driven.document().scene(), &before);
    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("is no value"))
    );

    driven.press_with_control(Key::KeyA);
    driven.types("unseen > 4 and not hears");
    driven.press(Key::Enter);

    assert_eq!(
        driven.part_of::<Turn>("guard-loses").when,
        "unseen > 4 and not hears"
    );
    assert_eq!(driven.document().can_undo(), Some("change a turn"));

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);
    driven.chooses_in_the_graph("guard-loses");
    driven.click_on("Delete turn");

    assert_eq!(driven.mind_chart().turns.len(), 2);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn a_walker_is_given_a_mind_in_the_pane_and_one_undo_takes_it_away() {
    let Some(mut driven) = Driven::with_a_guard("mind-made") else {
        return;
    };

    driven.chooses_in_the_graph("thief");

    let before = driven.document().scene().clone();

    driven.click_on(MAKES_A_MIND);

    assert_eq!(driven.part_of::<Mind>("thief"), Mind::default());
    assert!(driven.part_of::<Intent>("thief-waits").begins);

    driven.frame(&[]);

    assert!(driven.finds("waits").is_some(), "{:?}", driven.said());

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn a_mind_tried_by_hand_walks_its_graph_and_leaves_the_scene_and_the_world_as_they_were() {
    let Some(mut driven) = Driven::with_a_guard("mind-tried") else {
        return;
    };

    let scene = driven.document().scene().clone();
    let stood = driven.stage.standing_of(&id("guard")).expect("a guard");

    assert_eq!(driven.state_of_the_mind(), None);

    driven.click_on(TRIES);
    driven.frames(5);

    assert!(driven.editor.panels.mind.tries());
    assert_eq!(driven.state_of_the_mind(), Some("watches"));

    driven.click_on("Sees");
    driven.frames(2);

    assert_eq!(driven.state_of_the_mind(), Some("chases"));

    driven.click_on("Sees");
    driven.frames(40);

    assert_eq!(driven.state_of_the_mind(), Some("returns"));

    driven.click_on("Fire done");
    driven.frames(2);

    assert_eq!(driven.state_of_the_mind(), Some("watches"));

    driven.scrolls_down_over("Senses");
    driven.click_on("Fire whistle");
    driven.frames(2);

    assert_eq!(driven.state_of_the_mind(), Some("returns"));

    let at = driven.bounds_of("watches").center();

    driven.double_click(at);

    assert_eq!(driven.state_of_the_mind(), Some("watches"));
    assert_eq!(driven.document().scene(), &scene);
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.stage.standing_of(&id("guard")), Some(stood));

    driven.chooses_in_the_graph("guard");
    driven.click_on(STOPS_TRYING);
    driven.frame(&[]);

    assert_eq!(driven.state_of_the_mind(), None);
}

#[test]
fn the_pane_and_the_view_follow_a_mind_while_a_game_plays() {
    let Some(mut driven) = Driven::with_a_guard("mind-live") else {
        return;
    };

    assert!(driven.has_ink(look::ACCENT));
    assert!(!driven.has_ink(look::SUCCESS));

    driven.press(Key::F5);
    driven.press(Key::Escape);
    driven.frames(10);

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.state_of_the_mind(), Some("watches"));
    assert!(driven.finds("beginning in it").is_some());

    let thief = driven
        .stage
        .game
        .world
        .resource::<Known>()
        .entity(&id("thief"))
        .expect("a thief");

    driven
        .stage
        .game
        .world
        .get_mut::<Place>(thief)
        .expect("a place")
        .at = [0.0, 0.02, -6.0];
    driven.frames(10);

    assert_eq!(driven.state_of_the_mind(), Some("chases"));
    assert!(
        driven.finds("sees, from watches").is_some(),
        "{:?}",
        driven.said()
    );
    assert!(driven.has_ink(look::SUCCESS));

    driven.press(Key::F5);
    driven.frames(3);

    assert_eq!(driven.state_of_the_mind(), None);
}

#[test]
fn nothing_said_in_the_mind_pane_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::with_a_guard("mind-cut-short") else {
        return;
    };

    for (chosen, tries) in [
        ("guard", false),
        ("guard-spots", false),
        ("guard-returns", false),
        ("guard", true),
        ("thief", false),
    ] {
        driven.chooses_in_the_graph(chosen);

        if tries {
            driven.click_on(TRIES);
        }

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} of {chosen} at {size:?} times {scale}"
            );
        }
    }
}

#[test]
fn states_and_turns_of_a_mind_are_said_gone_through_and_moved_by_keys() {
    let Some(mut driven) = Driven::with_a_guard("mind-by-keys") else {
        return;
    };
    let foremost = |driven: &Driven| driven.editor.bench.foremost.clone();

    driven.asks_of("States of the mind", Action::Focus);
    driven.press(Key::ArrowRight);

    assert_eq!(foremost(&driven), Some(id("guard-watches")));
    assert_eq!(driven.stands_on(), "watches, waits, where it begins");

    driven.press(Key::ArrowRight);

    assert_ne!(foremost(&driven), Some(id("guard-watches")));

    driven.press(Key::Home);

    assert_eq!(foremost(&driven), Some(id("guard-chases")));

    driven.press(Key::ArrowDown);

    assert_eq!(foremost(&driven), Some(id("guard-loses")));
    assert_eq!(
        driven.stands_on(),
        "From chases to returns when unseen > 0.5"
    );

    driven.press(Key::Home);
    driven.press(Key::PageDown);

    assert_eq!(foremost(&driven), Some(id("guard-returns")));

    driven.press(Key::PageUp);
    driven.press_with_control(Key::ArrowDown);
    driven.press_with_control(Key::ArrowRight);

    let moved = driven.part_of::<Intent>("guard-chases");

    assert_eq!((moved.x, moved.y), (Some(268.0), Some(8.0)));

    driven.press_with_control(Key::KeyZ);

    let undone = driven.part_of::<Intent>("guard-chases");

    assert_eq!((undone.x, undone.y), (Some(260.0), Some(8.0)));

    driven.asks_of("From watches to returns when whistle", Action::Click);

    assert_eq!(foremost(&driven), Some(id("guard-heeds")));

    driven.press(Key::Delete);

    assert_eq!(driven.mind_chart().turns.len(), 2);

    driven.stops_only_at_what_has_a_name("a mind");
}

#[test]
fn what_is_stood_on_in_a_graph_is_brought_into_view_and_drawn_larger_by_keys() {
    let Some(mut driven) = Driven::with_a_guard("mind-zoomed") else {
        return;
    };

    driven.asks_of("watches, waits", Action::Click);

    let before = driven.bounds_of("watches");

    for _ in 0..4 {
        driven.press(Key::Equal);
    }

    let larger = driven.bounds_of("watches");

    assert!(larger.width() > before.width(), "{before:?} {larger:?}");

    driven.press(Key::End);
    driven.press(Key::Home);
    driven.press(Key::PageDown);

    let canvas = driven.bounds_of("States of the mind");

    assert!(canvas.contains_rect(driven.bounds_of("chases")));
}
