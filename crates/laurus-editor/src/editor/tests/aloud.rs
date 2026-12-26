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

mod inspected {
    use std::{env, fs, path::PathBuf, process};

    use egui::{Context, Pos2, RawInput, Rect, Ui, vec2};
    use laurus_runtime::{Folders, Game, PrefabFiles, SoundGroups};
    use laurus_scene::{Kind, Value};

    use super::{id, without_a_name};
    use crate::{
        aloud::is_read_from_now, bench::Bench, document::Document, log::Messages, look,
        panels::inspector, pictured::Pictured,
    };

    const SCRIPT: &str = "script";
    const BARE: &str = "laurus = \"scene\"
version = 1

[entities.thing]
";
    const SCREEN: egui::Vec2 = vec2(420.0, 6000.0);
    const WIDE_SCREEN: egui::Vec2 = vec2(2400.0, 6000.0);
    const SETTLES_IN: usize = 3;
    const HELD_FILES: [&str; 3] = ["", "a.glb", "a.glb | b.glb"];

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn filled(kind: Kind, turn: usize) -> Value {
        match kind {
            Kind::Flag => Value::Flag(turn == 0),
            Kind::Number { least, most, .. } => Value::Number(1.0_f64.clamp(least, most)),
            Kind::Place | Kind::Turn | Kind::Size | Kind::Colour => Value::Three([1.0; 3]),
            Kind::Channels { least, most } => Value::Three([1.0_f64.clamp(least, most); 3]),
            Kind::Keys => Value::Text(String::new()),
            Kind::Names => Value::Texts(vec!["one".to_owned(); turn]),

            Kind::OneOf(choices) | Kind::Group(choices) => {
                Value::Text(choices[turn % choices.len()].to_owned())
            }

            Kind::Text | Kind::Entity | Kind::Entities | Kind::Files => {
                Value::Text(HELD_FILES[turn % HELD_FILES.len()].to_owned())
            }
        }
    }

    fn variables() -> [(&'static str, Value); 4] {
        [
            ("opened", Value::Flag(true)),
            ("speed", Value::Number(2.0)),
            ("aim", Value::Three([1.0; 3])),
            ("greeting", Value::Text("hello".to_owned())),
        ]
    }

    fn turns_of(kind: Kind) -> usize {
        match kind {
            Kind::OneOf(choices) | Kind::Group(choices) => choices.len(),
            _ => HELD_FILES.len(),
        }
    }

    fn nameless_in(mut shows: impl FnMut(&mut Ui)) -> Vec<String> {
        let context = told_context();
        let mut told = None;

        for turn in 0..SETTLES_IN {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
                time: Some(turn as f64 * 0.5),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, &mut shows);

            output.textures_delta.clear();
            told = output.platform_output.accesskit_update.take().or(told);
        }

        let told = told.expect("the inspector tells itself");

        without_a_name(&told)
            .into_iter()
            .map(|node| format!("{:?} {:?} {:?}", node.role(), node.value(), node.bounds()))
            .collect()
    }

    fn told_context() -> Context {
        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);
        context
    }

    fn over_a_thing(named: &str) -> (Folder, Bench) {
        let folder = env::temp_dir().join(format!("laurus-inspected-{named}-{}", process::id()));
        let path = folder.join("scene.toml");
        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(&path, BARE).expect("a scene");

        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&path, scene, prefabs, registry));
        bench.choose(&id("thing"), false);

        (Folder(folder), bench)
    }

    #[test]
    fn the_inspector_offers_the_groups_of_the_project_after_the_five() {
        let (_folder, mut bench) = over_a_thing("grouped");
        let chosen = bench.chosen.clone();
        let document = bench.document.as_mut().expect("a document");
        let said = [("radio", "voices"), ("horn", "effects")]
            .map(|(name, of)| (name.to_owned(), of.to_owned()));

        document.knows_the_sound_groups(SoundGroups::of(&said.into_iter().collect()));
        document.put_part(&chosen, "sound");

        let context = told_context();
        let mut pictured = Pictured::default();
        let mut told = None;

        for turn in 0..SETTLES_IN {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WIDE_SCREEN)),
                time: Some(turn as f64 * 0.5),
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                inspector::show(ui, &mut bench, None, &mut pictured);
            });

            output.textures_delta.clear();
            told = output.platform_output.accesskit_update.take().or(told);
        }

        let told = told.expect("the inspector tells itself");
        let groups = [
            "Effects",
            "Music",
            "Voices",
            "Ambience",
            "Cutscenes",
            "Horn",
            "Radio",
        ];

        let mut offered: Vec<(f64, &str)> = told
            .nodes
            .iter()
            .filter_map(|(_, node)| {
                let label = node.label().or_else(|| node.value())?;
                let group = groups.into_iter().find(|group| *group == label)?;

                Some((node.bounds()?.x0, group))
            })
            .collect();

        offered.sort_by(|(one, _), (other, _)| one.total_cmp(other));

        let offered: Vec<&str> = offered.into_iter().map(|(_, group)| group).collect();

        assert_eq!(offered, groups);
    }

    #[test]
    fn a_field_nothing_names_is_found() {
        let mut typed = String::new();

        let found = nameless_in(|ui| {
            ui.text_edit_singleline(&mut typed);
        });

        assert_eq!(found.len(), 1, "{found:#?}");
    }

    #[test]
    fn every_field_of_every_part_in_the_inspector_has_a_name() {
        let game = Game::default();
        let parts: Vec<(&str, Vec<(&str, Kind)>)> = game
            .registry()
            .parts()
            .map(|part| {
                let fields = part.fields.iter().map(|field| (field.name, field.kind));

                (part.name, fields.collect())
            })
            .collect();
        let mut nameless = Vec::new();

        for (number, (part, fields)) in parts.iter().enumerate() {
            let turns = fields
                .iter()
                .map(|(_, kind)| turns_of(*kind))
                .max()
                .unwrap_or(1);

            for turn in 0..turns {
                let (_folder, mut bench) = over_a_thing(&format!("{number}-{turn}"));
                let chosen = bench.chosen.clone();
                let document = bench.document.as_mut().expect("a document");

                document.put_part(&chosen, part);

                for (field, kind) in fields {
                    document.set(&chosen, part, field, &filled(*kind, turn), None);
                }

                if *part == SCRIPT {
                    for (name, value) in variables() {
                        document.set(&chosen, part, name, &value, None);
                    }
                }

                let mut pictured = Pictured::default();

                let found = nameless_in(|ui| inspector::show(ui, &mut bench, None, &mut pictured));

                nameless.extend(
                    found
                        .into_iter()
                        .map(|node| format!("{part} at turn {turn}: {node}")),
                );
            }
        }

        nameless.sort();
        nameless.dedup();

        assert!(nameless.is_empty(), "{nameless:#?}");
    }
}
