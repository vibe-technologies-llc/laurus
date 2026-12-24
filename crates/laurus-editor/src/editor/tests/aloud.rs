use std::collections::BTreeSet;

use egui::accesskit::{Action, ActionRequest, Live, Node, NodeId, Role, TreeId};
use laurus_platform::{Key, Modifiers, Press, TreeUpdate};
use laurus_runtime::settings::Page;

use super::{CONTROL, Driven, id, key_event};
use crate::{bench::Ask, dock::Pane, settings::Section, shortcuts::HELD};

pub const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    logo: false,
};
const MOST_STOPS: usize = 400;
const FRAMES_A_PANE_SETTLES_IN: usize = 4;

impl Driven {
    pub fn reads(&mut self) -> TreeUpdate {
        self.asked_aloud = Some(Vec::new());
        self.frame(&[]);

        self.frame(&[])
            .tells
            .expect("the editor tells itself")
            .whole
    }

    pub fn asks_of(&mut self, starts: &str, action: Action) {
        let told = self.reads();
        let (target_node, _) = one_that_starts(&told, starts);

        self.asked_aloud = Some(vec![ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        }]);
        self.frame(&[]);
        self.asked_aloud = Some(Vec::new());
        self.frame(&[]);
    }

    pub fn stops_only_at_what_has_a_name(&mut self, within: &str) {
        let mut seen = BTreeSet::new();

        self.reads();

        for stop in 0..MOST_STOPS {
            self.frame(&[key_event(Key::Tab, Press::Pressed)]);

            let told = self
                .frame(&[key_event(Key::Tab, Press::Released)])
                .tells
                .expect("the editor tells itself")
                .whole;
            let stood = node(&told, told.focus);

            assert!(
                is_named(&told, stood),
                "{within}: stop {stop} is {:?} {:?} at {:?}",
                stood.role(),
                stood.value(),
                stood.bounds()
            );

            if !seen.insert(told.focus.0) {
                return;
            }
        }

        panic!("Tab never comes round in {within}");
    }

    pub fn stands_on(&mut self) -> String {
        let told = self.reads();
        let focused = node(&told, told.focus);

        let stood = focused
            .active_descendant()
            .map_or(focused, |stood| node(&told, stood));

        stood.label().unwrap_or_default().to_owned()
    }
}

fn node(told: &TreeUpdate, sought: NodeId) -> &Node {
    told.nodes
        .iter()
        .find(|(id, _)| *id == sought)
        .map(|(_, node)| node)
        .expect("it is told")
}

pub fn labels(told: &TreeUpdate) -> Vec<&str> {
    told.nodes
        .iter()
        .filter_map(|(_, node)| node.label().or(node.value()))
        .collect()
}

pub fn one_that_starts<'a>(told: &'a TreeUpdate, starts: &str) -> (NodeId, &'a Node) {
    let that = |is_it: fn(&str, &str) -> bool| {
        told.nodes.iter().find(|(_, node)| {
            node.label()
                .or(node.value())
                .is_some_and(|said| is_it(said, starts))
        })
    };

    that(|said, starts| said == starts)
        .or_else(|| that(|said, starts| said.starts_with(starts)))
        .map(|(id, node)| (*id, node))
        .unwrap_or_else(|| panic!("nothing starts with {starts} among {:?}", labels(told)))
}

const fn is_an_input(role: Role) -> bool {
    matches!(
        role,
        Role::TextInput
            | Role::MultilineTextInput
            | Role::SpinButton
            | Role::Slider
            | Role::ComboBox
            | Role::CheckBox
            | Role::Switch
            | Role::ColorWell
    )
}

fn is_named(told: &TreeUpdate, node: &Node) -> bool {
    let said = |text: Option<&str>| text.is_some_and(|text| !text.trim().is_empty());

    let is_its_unit = is_an_input(node.role())
        && node.label().is_some_and(|label| {
            node.value()
                .is_some_and(|value| value.trim().ends_with(label.trim()))
        });

    said(node.label()) && !is_its_unit
        || said(node.value()) && !is_an_input(node.role())
        || said(node.placeholder())
        || node.labelled_by().iter().any(|by| {
            let by = self::node(told, *by);

            said(by.label()) || said(by.value())
        })
}

pub fn without_a_name(told: &TreeUpdate) -> Vec<&Node> {
    told.nodes
        .iter()
        .filter(|(_, node)| {
            node.supports_action(Action::Click) || node.supports_action(Action::Focus)
        })
        .filter(|(_, node)| !node.is_hidden() && !is_named(told, node))
        .map(|(_, node)| node)
        .collect()
}

#[test]
fn every_pane_names_all_that_can_be_gone_to_or_pressed_in_it() {
    let Some(mut driven) = Driven::new("names-all") else {
        return;
    };
    let mut nameless = Vec::new();

    driven.editor.choose("lamp").expect("a lamp");

    for pane in Pane::ALL {
        driven.brings_up(pane);

        for _ in 0..FRAMES_A_PANE_SETTLES_IN {
            driven.frame(&[]);
        }

        let told = driven.reads();

        assert!(
            told.nodes
                .iter()
                .any(|(_, node)| node.role() == Role::Pane && node.label() == Some(pane.title())),
            "{pane:?} is no pane among {:?}",
            labels(&told)
        );

        nameless.extend(
            without_a_name(&told)
                .into_iter()
                .map(|node| format!("{pane:?}: {:?} {:?}", node.role(), node.bounds())),
        );
    }

    assert!(nameless.is_empty(), "{nameless:#?}");
}

#[test]
fn tab_stops_at_nothing_that_has_no_name_and_comes_round_again() {
    let Some(mut driven) = Driven::new("tab-stops") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");

    for pane in [
        Pane::Files,
        Pane::Findings,
        Pane::Git,
        Pane::Packs,
        Pane::Profiler,
    ] {
        driven.brings_up(pane);
        driven.stops_only_at_what_has_a_name(pane.title());
    }
}

#[test]
fn what_opens_over_the_editor_names_all_that_is_in_it() {
    let Some(mut driven) = Driven::new("over-it-all") else {
        return;
    };

    for (over, asks) in [
        ("the settings", Ask::Settings),
        ("the palette", Ask::Palette),
        ("a new project", Ask::New),
    ] {
        driven.editor.bench.asks.push(asks);
        driven.frame(&[]);
        driven.stops_only_at_what_has_a_name(over);
        driven.press(Key::Escape);
        driven.frame(&[]);
    }
}

#[test]
fn nothing_is_told_until_somebody_listens_nor_once_nobody_does() {
    let Some(mut driven) = Driven::new("nobody-listens") else {
        return;
    };

    assert!(driven.frame(&[]).tells.is_none());
    assert!(!driven.reads().nodes.is_empty());

    driven.asked_aloud = None;
    driven.frame(&[]);

    assert!(driven.frame(&[]).tells.is_none());
}

#[test]
fn a_button_a_reader_presses_does_what_a_click_on_it_does() {
    let Some(mut driven) = Driven::new("reader-presses") else {
        return;
    };

    driven.asks_of("Scene settings", Action::Click);

    assert!(driven.editor.bench.chosen.is_empty());

    driven.asks_of("lamp, lamp", Action::Click);

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
    assert!(driven.stands_on().starts_with("lamp, lamp"));
}

#[test]
fn entities_are_gone_through_by_arrows_and_each_is_said_as_it_is_chosen() {
    let Some(mut driven) = Driven::new("tree-by-keys") else {
        return;
    };

    driven.asks_of("Entities of the scene", Action::Focus);
    driven.press(Key::Home);

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));

    driven.press(Key::ArrowDown);

    assert_eq!(driven.editor.bench.foremost, Some(id("other")));
    assert!(driven.stands_on().starts_with("other, lamp"));

    let told = driven.reads();
    let (_, stood) = one_that_starts(&told, "other, lamp");

    assert_eq!(stood.live(), Some(Live::Polite));
    assert_eq!(stood.is_selected(), Some(true));

    driven.press_with(SHIFT, Key::ArrowDown);

    assert_eq!(
        driven.editor.bench.chosen,
        [id("other"), id("view")].into_iter().collect()
    );
}

#[test]
fn an_entity_is_hung_from_the_one_above_it_and_let_go_again_by_keys() {
    let Some(mut driven) = Driven::new("hung-by-keys") else {
        return;
    };
    let parent = |driven: &Driven| {
        driven.document().scene().entities[&id("other")]
            .parent
            .clone()
    };

    driven.asks_of("other, lamp", Action::Click);
    driven.press_with(CONTROL, Key::ArrowRight);

    assert_eq!(parent(&driven), Some(id("lamp")));

    driven.press(Key::ArrowLeft);
    driven.press(Key::ArrowLeft);

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));

    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);

    assert_eq!(driven.editor.bench.foremost, Some(id("other")));

    driven.press_with(CONTROL, Key::ArrowLeft);

    assert_eq!(parent(&driven), None);
}

#[test]
fn the_view_says_what_is_chosen_and_where_it_stands_and_arrows_move_it() {
    let Some(mut driven) = Driven::new("view-by-keys") else {
        return;
    };

    driven.asks_of("View, nothing selected", Action::Focus);
    driven.editor.choose("lamp").expect("a lamp");

    let told = driven.reads();

    one_that_starts(
        &told,
        "View, lamp selected, at 0, 1, 0, 6 metres from the eye",
    );

    driven.press_with(CONTROL, Key::ArrowRight);
    driven.press_with(CONTROL, Key::ArrowRight);

    assert_eq!(driven.place("lamp").at, [0.5, 1.0, 0.0]);
    assert!(
        driven
            .stands_on()
            .starts_with("View, lamp selected, at 0.5, 1, 0")
    );

    driven.press_with(CONTROL, Key::PageUp);

    assert_eq!(driven.place("lamp").at, [0.5, 1.25, 0.0]);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.place("lamp").at, [0.5, 1.0, 0.0]);
}

#[test]
fn arrows_turn_the_eye_and_walk_it_while_the_view_is_stood_in() {
    let Some(mut driven) = Driven::new("eye-by-keys") else {
        return;
    };
    let before = driven.view;

    driven.press(Key::ArrowRight);

    assert_eq!(driven.view, before);

    driven.asks_of("View, nothing selected", Action::Focus);
    driven.press(Key::ArrowRight);

    assert!(driven.view.toward.x > before.toward.x);
    assert_eq!(driven.view.position, before.position);

    let turned = driven.view;

    driven.press_with(SHIFT, Key::ArrowUp);

    assert!(driven.view.position.y > turned.position.y);
    assert_eq!(driven.view.toward, turned.toward);

    driven.press(Key::PageUp);

    assert!(driven.view.position.z < turned.position.z);
}

#[test]
fn the_settings_say_the_keys_of_the_view_and_of_a_pane_beside_those_of_the_tools() {
    let Some(mut driven) = Driven::new("keys-said") else {
        return;
    };

    driven
        .editor
        .settings
        .opens_at(Section::Editor(Page::Controls));

    let told = driven.reads();
    let said = labels(&told);

    for (of, keys) in HELD {
        assert!(said.contains(&of), "{of}");

        for (does, keys) in keys {
            assert!(said.contains(does), "{does}");
            assert!(said.contains(keys), "{keys}");
        }
    }
}

#[test]
fn f6_goes_from_pane_to_pane_and_tab_from_there_into_what_is_in_it() {
    let Some(mut driven) = Driven::new("between-panes") else {
        return;
    };

    driven.press(Key::F6);

    let first = driven.stands_on();

    driven.press(Key::F6);

    let second = driven.stands_on();

    assert_ne!(first, second);

    driven.press_with(SHIFT, Key::F6);

    assert_eq!(driven.stands_on(), first);

    driven.press(Key::Tab);

    let within = driven.stands_on();

    assert_ne!(within, first);
    assert_ne!(within, second);

    driven.press(Key::F6);

    assert_eq!(driven.stands_on(), second);
}

#[test]
fn a_menu_is_asked_for_by_a_key_and_what_it_was_asked_of_is_gone_back_to() {
    let Some(mut driven) = Driven::new("menu-by-key") else {
        return;
    };

    driven.asks_of("other, lamp", Action::Click);
    driven.press_with(SHIFT, Key::F10);
    driven.frame(&[]);

    assert!(driven.finds("Duplicate").is_some(), "{:?}", driven.said());

    driven.press(Key::Escape);
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.finds("Duplicate").is_none());
    assert!(driven.stands_on().starts_with("other, lamp"));
}

#[test]
fn the_last_message_is_said_as_it_comes() {
    let Some(mut driven) = Driven::new("message-said") else {
        return;
    };
    let last = driven.editor.bench.messages.last().map(|last| last.said);
    let told = driven.reads();

    let said: Vec<&str> = told
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Status && node.live() == Some(Live::Polite))
        .filter_map(|(_, node)| node.label())
        .collect();

    assert_eq!(said, last.iter().map(String::as_str).collect::<Vec<_>>());
}
