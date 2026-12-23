use std::fs;

use egui::accesskit::{Action, ActionRequest, NodeId, Role};
use laurus_platform::{Event, Key, Press, TreeUpdate, Trees, WHAT_IS_PLAYED};

use super::{
    Driven, SIZE,
    aloud::{labels, one_that_starts},
    id,
};
use crate::bench::Ask;

const OF_A_MENU: &str = "laurus = \"scene\"
version = 1

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}

[entities.menu]
panel = { within = 20.0, gap = 10.0 }
script.file = \"menu.rhai\"

[entities.ring]
parent = \"menu\"
panel = { rank = 1, wide = 200.0, high = 60.0 }
words.says = \"Ring the bell\"
button.tells = \"ring\"

[entities.settings]
parent = \"menu\"
panel = { rank = 2, wide = 200.0, high = 60.0 }
words.says = \"How it is played\"
button.tells = \"settings\"
";
const RINGS: &str = "fn told(what, with_it) {
    if what == \"settings\" {
        open_settings();
    } else {
        with_it.words.says = \"The bell rang\";
    }
}
";

impl Driven {
    pub fn of_a_menu(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), OF_A_MENU).expect("a scene");
            fs::write(folder.join("menu.rhai"), RINGS).expect("a script");
        })
    }

    fn begins_to_be_played(named: &str) -> Option<Self> {
        let mut driven = Self::of_a_menu(named)?;

        driven.press(Key::F5);

        assert!(driven.editor.bench.plays);

        Some(driven)
    }

    fn reads_both(&mut self) -> Trees {
        self.reads();

        self.frame(&[]).tells.expect("the editor tells itself")
    }

    fn reads_the_game(&mut self) -> TreeUpdate {
        self.reads_both().within.expect("the game is told")
    }

    fn asks_of_the_game(&mut self, starts: &str, action: Action) {
        let told = self.reads_the_game();
        let (target_node, _) = one_that_starts(&told, starts);

        self.asked_aloud = Some(vec![ActionRequest {
            action,
            target_tree: WHAT_IS_PLAYED,
            target_node,
            data: None,
        }]);
        self.frame(&[]);
        self.asked_aloud = Some(Vec::new());
        self.frame(&[]);
    }
}

fn graft(whole: &TreeUpdate) -> Option<NodeId> {
    whole
        .nodes
        .iter()
        .find(|(_, node)| node.tree_id() == Some(WHAT_IS_PLAYED))
        .map(|(id, _)| *id)
}

#[test]
fn a_game_that_plays_hangs_under_the_view_and_is_gone_once_it_stops() {
    let Some(mut driven) = Driven::of_a_menu("played-hangs") else {
        return;
    };

    let before = driven.reads_both();

    assert_eq!((graft(&before.whole), before.within), (None, None));

    driven.press(Key::F5);

    let told = driven.reads_both();
    let game = told.within.expect("the game is told");
    let hangs = graft(&told.whole).expect("it hangs in the editor's tree");
    let (_, view) = one_that_starts(&told.whole, "View, playing");
    let (_, bell) = one_that_starts(&game, "Ring the bell");

    assert_eq!(game.tree_id, WHAT_IS_PLAYED);
    assert_eq!(view.children().last(), Some(&hangs));
    assert_eq!(bell.role(), Role::Button);
    assert!(
        !labels(&told.whole).contains(&"Ring the bell"),
        "{:?}",
        labels(&told.whole)
    );

    driven.press(Key::Escape);
    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);

    let after = driven.reads_both();

    assert_eq!((graft(&after.whole), after.within), (None, None));
}

#[test]
fn a_game_that_plays_is_not_told_while_nobody_listens() {
    let Some(mut driven) = Driven::begins_to_be_played("played-unheard") else {
        return;
    };

    assert_eq!(driven.frame(&[]).tells, None);

    driven.reads_the_game();
    driven.asked_aloud = None;
    driven.frame(&[]);

    assert_eq!(driven.frame(&[]).tells, None);
}

#[test]
fn a_reader_stands_in_the_game_while_it_has_the_keys_and_in_the_editor_once_they_are_given_back() {
    let Some(mut driven) = Driven::begins_to_be_played("played-stood-in") else {
        return;
    };

    let played = driven.reads_both().whole;

    assert_eq!(Some(played.focus), graft(&played));

    driven.press(Key::Escape);

    let given_back = driven.reads_both().whole;

    assert!(driven.editor.bench.plays);
    assert!(graft(&given_back).is_some_and(|graft| graft != given_back.focus));

    driven.asks_of("View, playing", Action::Focus);
    driven.press(Key::Enter);

    let gone_into = driven.reads_both().whole;

    assert!(driven.editor.is_in_the_game);
    assert_eq!(Some(gone_into.focus), graft(&gone_into));
}

#[test]
fn what_a_reader_asks_of_a_game_goes_to_the_game() {
    let Some(mut driven) = Driven::begins_to_be_played("played-asked") else {
        return;
    };

    driven.press(Key::Escape);
    driven.asks_of_the_game("How it", Action::Focus);

    let stood = driven.reads_the_game();

    assert!(driven.editor.is_in_the_game);
    assert_eq!(stood.focus, one_that_starts(&stood, "How it").0);

    driven.press(Key::Escape);
    driven.asks_of_the_game("Ring", Action::Click);

    let rung = driven.reads_the_game();

    assert!(driven.editor.is_in_the_game);

    one_that_starts(&rung, "The bell rang");
}

#[test]
fn what_was_asked_of_a_game_that_has_stopped_is_let_go() {
    let Some(mut driven) = Driven::begins_to_be_played("played-late") else {
        return;
    };

    let game = driven.reads_the_game();
    let (target_node, _) = one_that_starts(&game, "Ring");

    driven.press(Key::Escape);
    driven.press(Key::Escape);

    driven.asked_aloud = Some(vec![ActionRequest {
        action: Action::Click,
        target_tree: WHAT_IS_PLAYED,
        target_node,
        data: None,
    }]);
    driven.frame(&[]);

    assert!(!driven.editor.bench.plays && !driven.editor.is_in_the_game);
}

#[test]
fn settings_a_game_asks_for_take_the_keys_from_it() {
    let Some(mut driven) = Driven::begins_to_be_played("played-settings") else {
        return;
    };

    driven.asks_of_the_game("How it", Action::Click);
    driven.frame(&[]);

    assert!(driven.editor.settings.open);
    assert!(driven.editor.bench.plays && !driven.editor.is_in_the_game);
}

#[test]
fn the_panels_of_a_game_are_told_where_they_are_seen_at_every_scale() {
    let Some(mut driven) = Driven::begins_to_be_played("played-placed") else {
        return;
    };

    for scale in [1.0, 2.0] {
        driven.asked_aloud = Some(Vec::new());

        for _ in 0..4 {
            driven.frame_at(&[], SIZE, scale);
        }

        let overseen = driven.frame_at(&[], SIZE, scale);
        let game = overseen
            .tells
            .and_then(|told| told.within)
            .expect("the game is told");

        let root = game.tree.as_ref().expect("a tree").root;
        let (_, top) = game
            .nodes
            .iter()
            .find(|(id, _)| *id == root)
            .expect("a root");
        let [a_pixel, _, _, down, left, above] = top.transform().expect("it is placed").as_coeffs();
        let bell = one_that_starts(&game, "Ring").1.bounds().expect("bounds");

        let shown = driven.editor.panels.viewport.shown_in;
        let points = 1.0 / f64::from(scale);
        let (right, below) = (left + bell.x1 * a_pixel, above + bell.y1 * down);

        assert_eq!([a_pixel, down], [points; 2]);
        assert!((left - f64::from(shown.left())).abs() < points, "{left}");
        assert!((above - f64::from(shown.top())).abs() < points, "{above}");
        assert!(
            bell.x0 >= 0.0 && right <= f64::from(shown.right()),
            "{bell:?}"
        );
        assert!(
            bell.y0 >= 0.0 && below <= f64::from(shown.bottom()),
            "{bell:?}"
        );
    }
}

#[test]
fn the_console_of_a_game_is_opened_on_what_is_chosen_and_has_escape_until_it_is_closed() {
    let Some(mut driven) = Driven::begins_to_be_played("played-console") else {
        return;
    };

    driven.press(Key::Escape);
    driven.editor.bench.choose(&id("ring"), false);
    driven.editor.bench.asks.push(Ask::OpenTheConsole);
    driven.frame(&[]);

    assert!(driven.editor.is_in_the_game);

    let view = driven.view;

    assert!(driven.stage.opens_its_console_as_wished(&driven.gpu, &view));

    let told = driven.reads_the_game();

    one_that_starts(&told, "A line for ring");

    let heard = driven.press(Key::Escape);

    assert!(driven.editor.bench.plays && driven.editor.is_in_the_game);
    assert!(heard.heard.contains(&Event::Key {
        key: Key::Escape,
        press: Press::Pressed
    }));

    driven
        .stage
        .its_console_hears(&heard.heard, heard.world_in, &|_| None);

    assert!(!driven.stage.is_its_console_open());

    let after = driven.press(Key::Escape);

    assert!(driven.editor.bench.plays && !driven.editor.is_in_the_game);
    assert!(after.heard.iter().all(|event| !matches!(
        event,
        Event::Key {
            key: Key::Escape,
            ..
        }
    )));
}
