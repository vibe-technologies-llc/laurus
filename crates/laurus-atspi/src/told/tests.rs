use accesskit::{
    Action, ActionData, ActionRequest, Live, Node, NodeId, Role, TextDirection, Toggled, TreeId,
    TreeUpdate,
};
use laurus_core::{Asking, Asks, Is, Read, ReadId, Reading, Slid, Typed};

use super::{WINDOW, asked_by, run_of, tree_of};

fn part(id: u64, is: Is, name: &str, says: &str) -> Read {
    Read {
        id: ReadId(id),
        is,
        name: name.to_owned(),
        says: says.to_owned(),
        described: String::new(),
        at: [10.0, 20.0],
        size: [30.0, 40.0],
        holds: Vec::new(),
        speaks_up: false,
        is_off: false,
    }
}

fn reading(parts: Vec<Read>) -> Reading {
    Reading {
        title: "A game".to_owned(),
        language: "ar".to_owned(),
        runs_left: true,
        size: [800.0, 600.0],
        tops: parts.iter().map(|part| part.id).collect(),
        stands_on: parts.first().map(|part| part.id),
        parts,
    }
}

fn node(update: &TreeUpdate, id: NodeId) -> &Node {
    &update
        .nodes
        .iter()
        .find(|(one, _)| *one == id)
        .expect("a node")
        .1
}

#[test]
fn the_window_holds_the_tops_and_says_its_title_its_language_and_the_way_it_runs() {
    let told = tree_of(&reading(vec![part(7, Is::Button, "Play", "")]), None);
    let window = node(&told, WINDOW);

    assert_eq!(window.role(), Role::Window);
    assert_eq!(window.label(), Some("A game"));
    assert_eq!(window.language(), Some("ar"));
    assert_eq!(window.text_direction(), Some(TextDirection::RightToLeft));
    assert_eq!(window.children(), &[NodeId(7)]);
    assert_eq!(told.focus, NodeId(7));
}

#[test]
fn nothing_stood_on_leaves_the_window_in_focus() {
    let told = tree_of(&Reading::default(), None);

    assert_eq!(told.focus, WINDOW);
    assert_eq!(told.nodes.len(), 1);
}

#[test]
fn a_button_is_named_by_its_setting_and_what_that_says_now() {
    let told = tree_of(
        &reading(vec![
            part(1, Is::Button, "Shadows", "Soft"),
            part(2, Is::Tick { is_ticked: true }, "Full screen", ""),
            part(3, Is::Tab { is_open: true }, "Sound", ""),
        ]),
        None,
    );
    let [button, tick, tab] = [1, 2, 3].map(|id| node(&told, NodeId(id)));

    assert_eq!(button.label(), Some("Shadows: Soft"));
    assert!(button.supports_action(Action::Click));
    assert_eq!(tick.label(), Some("Full screen"));
    assert_eq!(tick.toggled(), Some(true.into()));
    assert_eq!(tab.is_selected(), Some(true));
}

#[test]
fn a_change_of_what_one_stands_on_is_spoken_and_coming_to_it_is_not() {
    let setting = reading(vec![
        part(1, Is::Button, "Shadows", "Soft"),
        part(2, Is::Button, "Bloom", "On"),
    ]);
    let live = |told: &TreeUpdate, id| node(told, NodeId(id)).live();

    let come_to = tree_of(&setting, Some(ReadId(2)));
    let stayed_on = tree_of(&setting, Some(ReadId(1)));

    assert_eq!(live(&come_to, 1), None);
    assert_eq!(live(&stayed_on, 1), Some(Live::Polite));
    assert_eq!(live(&stayed_on, 2), None);
}

#[test]
fn what_speaks_up_is_spoken_wherever_one_stands() {
    let words = Read {
        speaks_up: true,
        ..part(5, Is::Words, "Not enough coins", "")
    };
    let told = tree_of(&reading(vec![part(1, Is::Button, "Buy", ""), words]), None);
    let words = node(&told, NodeId(5));

    assert_eq!(words.value(), Some("Not enough coins"));
    assert_eq!(words.live(), Some(Live::Polite));
}

#[test]
fn a_slider_says_how_far_it_reaches_and_what_it_is_shown_as() {
    let slid = Slid {
        at: 0.5,
        least: 0.0,
        most: 2.0,
        step: 0.1,
    };
    let told = tree_of(
        &reading(vec![part(1, Is::Slider(slid), "Loudness", "50 %")]),
        None,
    );
    let slider = node(&told, NodeId(1));

    assert_eq!(slider.label(), Some("Loudness"));
    assert_eq!(slider.description(), Some("50 %"));
    assert_eq!(slider.numeric_value(), Some(0.5));
    assert_eq!(slider.max_numeric_value(), Some(2.0));
    assert!(slider.supports_action(Action::SetValue));
}

#[test]
fn a_box_tells_its_text_letter_by_letter_and_what_of_it_is_chosen() {
    let typed = |is_secret| {
        Is::Field(Typed {
            hint: String::new(),
            chosen: [0, "é".len()],
            is_of_lines: false,
            is_secret,
        })
    };
    let told = tree_of(
        &reading(vec![
            part(1, typed(false), "Name", "éa"),
            part(2, typed(true), "Password", "••"),
        ]),
        None,
    );
    let field = node(&told, NodeId(1));
    let run = node(&told, run_of(ReadId(1), 0));
    let chosen = field.text_selection().expect("what is chosen");

    assert_eq!(field.role(), Role::TextInput);
    assert_eq!(run.character_lengths(), &[2, 1]);
    assert_eq!(
        [chosen.anchor, chosen.focus].map(|end| end.character_index),
        [0, 1]
    );
    assert_eq!(node(&told, NodeId(2)).role(), Role::PasswordInput);
}

#[test]
fn a_box_of_several_lines_tells_each_as_a_run_and_where_among_them_one_stands() {
    let says = "one\ntwo\n";
    let typed = |chosen| {
        Is::Field(Typed {
            hint: String::new(),
            chosen,
            is_of_lines: true,
            is_secret: false,
        })
    };

    let told = tree_of(
        &reading(vec![
            part(1, typed([1, 5]), "Note", says),
            part(2, typed([says.len(); 2]), "Another", says),
            part(3, typed([0; 2]), "Empty", ""),
        ]),
        None,
    );
    let field = node(&told, NodeId(1));
    let stands = |of: u64| node(&told, NodeId(of)).text_selection().expect("a caret");

    let runs: Vec<_> = field
        .children()
        .iter()
        .map(|run| node(&told, *run).value().expect("a line"))
        .collect();

    assert_eq!(field.role(), Role::MultilineTextInput);
    assert_eq!(runs, ["one\n", "two\n", ""]);
    assert_eq!(stands(1).anchor.node, run_of(ReadId(1), 0));
    assert_eq!(stands(1).anchor.character_index, 1);
    assert_eq!(stands(1).focus.node, run_of(ReadId(1), 1));
    assert_eq!(stands(1).focus.character_index, 1);
    assert_eq!(stands(2).focus.node, run_of(ReadId(2), 2));
    assert_eq!(stands(3).focus.node, run_of(ReadId(3), 0));
}

#[test]
fn what_menus_are_made_of_is_told_as_what_it_is_and_set_as_it_is() {
    let told = tree_of(
        &reading(vec![
            part(1, Is::Tab { is_open: true }, "Sound", ""),
            part(
                2,
                Is::Option {
                    is_chosen: true,
                    is_in_a_list: true,
                },
                "Hard",
                "",
            ),
            part(
                3,
                Is::Option {
                    is_chosen: false,
                    is_in_a_list: false,
                },
                "Easy",
                "",
            ),
            part(4, Is::Opens { is_open: true }, "Difficulty", "Hard"),
            part(5, Is::Place { takes: Some(false) }, "Head", ""),
            part(6, Is::Place { takes: Some(true) }, "Hand", ""),
            Read {
                described: "It is sharp.".to_owned(),
                ..part(7, Is::Button, "Knife", "")
            },
        ]),
        None,
    );
    let of = |id| node(&told, NodeId(id));

    assert_eq!(
        [1, 2, 3, 4].map(|id| of(id).role()),
        [
            Role::Tab,
            Role::ListBoxOption,
            Role::RadioButton,
            Role::ComboBox
        ]
    );
    assert_eq!([1, 2].map(|id| of(id).is_selected()), [Some(true); 2]);
    assert_eq!(of(3).toggled(), Some(Toggled::False));
    assert_eq!(of(4).is_expanded(), Some(true));
    assert!(of(5).is_disabled() && !of(6).is_disabled());
    assert_eq!(of(7).description(), Some("It is sharp."));
}

#[test]
fn what_a_reader_does_is_asked_of_the_part_and_what_makes_no_sense_is_not() {
    let request = |target, action, data| ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(target),
        data,
    };
    let asked = |action, data| asked_by(request(9, action, data)).map(|asking| asking.what);

    assert_eq!(
        asked_by(request(9, Action::Click, None)),
        Some(Asking {
            of: ReadId(9),
            what: Asks::ChoosesIt,
        })
    );
    assert_eq!(
        asked(Action::SetValue, Some(ActionData::NumericValue(0.25))),
        Some(Asks::SetsItTo(0.25))
    );
    assert_eq!(
        asked(Action::SetValue, Some(ActionData::Value("Ada".into()))),
        Some(Asks::Writes("Ada".to_owned()))
    );
    assert_eq!(
        asked(Action::SetValue, Some(ActionData::NumericValue(f64::NAN))),
        None
    );
    assert_eq!(asked(Action::SetValue, None), None);
    assert_eq!(asked_by(request(WINDOW.0, Action::Click, None)), None);
}

#[test]
fn a_dialog_holds_the_reader_and_what_is_off_is_told_as_unavailable() {
    let off = Read {
        is_off: true,
        ..part(2, Is::Button, "Load", "")
    };
    let told = tree_of(
        &reading(vec![part(1, Is::Dialog, "Really quit?", ""), off]),
        None,
    );
    let dialog = node(&told, NodeId(1));
    let button = node(&told, NodeId(2));

    assert_eq!(dialog.role(), Role::Dialog);
    assert!(dialog.is_modal());
    assert!(button.is_disabled());
    assert!(!button.supports_action(Action::Click));
    assert!(!button.supports_action(Action::Focus));
}
