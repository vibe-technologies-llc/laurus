use std::{env, fs, mem, path::PathBuf, process};

use egui::{
    Context, Event, Key, Modifiers, OutputCommand, Panel, PointerButton, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, Node, TreeId, TreeUpdate},
    pos2, vec2,
};
use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::{Id, Lamp};

use crate::{
    aloud::is_read_from_now,
    bench::{Ask, Bench},
    commands::{GOES_BACK, OF_ITS_PREFAB, PARTS_FROM_ITS_PREFAB, TAKES_BACK_WHAT_DIFFERS},
    document::Document,
    log::Messages,
    look,
    panels::{inspector, tree::Tree},
    pictured::Pictured,
    placed::Stood,
    shortcuts::shortcuts,
};

const GATE: &str = "laurus = \"scene\"
version = 1

[entities.bell]
place.at = [0, 3, 0]

[entities.flame]
name = \"A flame\"
parent = \"bell\"
lamp = { lumens = 900, kelvin = 2000 }
";
const TOWN: &str = "laurus = \"scene\"
version = 1

[entities.north]
from = \"gate.toml\"

[entities.south]
from = \"gate.toml\"

[entities.\"south/flame\"]
name = \"The flame\"
lamp.lumens = 70

[entities.sign]
parent = \"south/bell\"
";
const TAKES_BACK_THE_LUMENS: &str = "Take back lumens, which differs from the prefab";
const SETTLES_IN: usize = 3;
const MOST_STOPS: usize = 200;

struct Panes {
    context: Context,
    tree: Tree,
    pictured: Pictured,
    bench: Bench,
    told: Option<TreeUpdate>,
    copied: Option<String>,
    folder: PathBuf,
    time: f64,
}

impl Drop for Panes {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

impl Panes {
    fn over_the_town(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-origin-{named}-{}", process::id()));
        let town = folder.join("town.toml");

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("gate.toml"), GATE).expect("a prefab");
        fs::write(&town, TOWN).expect("a scene");

        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&town, &folders);

        let written = prefabs.opened(&town, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&town, written, prefabs, registry));

        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);

        Self {
            context,
            tree: Tree::default(),
            pictured: Pictured::default(),
            bench,
            told: None,
            copied: None,
            folder,
            time: 0.0,
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 1600.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let types = self.context.egui_wants_keyboard_input();
        let Self {
            context,
            tree,
            pictured,
            bench,
            ..
        } = self;

        let mut output = context.run_ui(input, |ui| {
            shortcuts(ui, bench, types);
            Panel::left("tree").show(ui, |ui| tree.show(ui, bench));
            inspector::show(ui, bench, None, pictured);
        });

        output.textures_delta.clear();

        for command in mem::take(&mut output.platform_output.commands) {
            if let OutputCommand::CopyText(text) = command {
                self.copied = Some(text);
            }
        }

        for ask in mem::take(&mut self.bench.asks) {
            match ask {
                Ask::WriteIntoItsPrefab { placed, pieces } => {
                    self.bench.writes_differences_in(&placed, &pieces, None);
                }

                Ask::PartFromItsPrefab(placed) => self.bench.parts_from_its_prefab(&placed, None),
                ask => self.bench.asks.push(ask),
            }
        }

        if let Some(told) = output.platform_output.accesskit_update.take() {
            self.told = Some(told);
        }
    }

    fn settles(&mut self) {
        for _ in 0..SETTLES_IN {
            self.frame(Vec::new());
        }
    }

    fn chooses(&mut self, chosen: &str) {
        self.bench.choose(&id(chosen), false);
        self.bench.scrolls_to_the_foremost = true;
        self.settles();
    }

    fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.told
            .iter()
            .flat_map(|told| &told.nodes)
            .map(|(_, node)| node)
    }

    fn labels(&self) -> Vec<&str> {
        self.nodes()
            .filter_map(|node| node.label().or(node.value()))
            .collect()
    }

    fn is_told(&self, said: &str) -> bool {
        self.labels().contains(&said)
    }

    fn clicks(&mut self, said: &str) {
        let target = self
            .told
            .iter()
            .flat_map(|told| &told.nodes)
            .find(|(_, node)| node.label() == Some(said) && node.supports_action(Action::Click))
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("nothing to press is called {said}: {:?}", self.labels()));

        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: target,
            data: None,
        })]);
        self.settles();
    }

    fn presses(&mut self, modifiers: Modifiers, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }

    fn stood_on(&self) -> Option<&Node> {
        let told = self.told.as_ref()?;

        told.nodes
            .iter()
            .find(|(id, _)| *id == told.focus)
            .map(|(_, node)| node)
    }

    fn tabs_to(&mut self, said: &str) {
        for _ in 0..MOST_STOPS {
            self.presses(Modifiers::NONE, Key::Tab);
            self.settles();

            if self.stood_on().and_then(Node::label) == Some(said) {
                return;
            }
        }

        panic!("{said} is never reached");
    }

    fn asks_for_the_menu_of_what_is_stood_on(&mut self) {
        let bounds = self
            .stood_on()
            .and_then(Node::bounds)
            .expect("something is stood on");
        let at = pos2(
            (bounds.x0 + bounds.x1) as f32 * 0.5,
            (bounds.y0 + bounds.y1) as f32 * 0.5,
        );
        let pressed = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };

        self.frame(vec![Event::PointerMoved(at), pressed(true), pressed(false)]);
        self.settles();
    }

    fn document(&self) -> &Document {
        self.bench.document.as_ref().expect("a scene")
    }

    fn lumens(&self, of: &str) -> f32 {
        self.document().scene().entities[&id(of)]
            .part::<Lamp>()
            .expect("a lamp")
            .lumens
    }
}

#[test]
fn a_field_that_differs_is_marked_and_pressing_the_mark_takes_it_alone_back() {
    let mut panes = Panes::over_the_town("a-field");

    panes.chooses("north/flame");

    assert!(!panes.is_told(TAKES_BACK_THE_LUMENS));

    panes.chooses("south/flame");

    assert!(panes.is_told("Take back name"), "{:?}", panes.labels());
    assert!(!panes.is_told("Take back kelvin, which differs from the prefab"));

    panes.clicks(TAKES_BACK_THE_LUMENS);

    assert_eq!(panes.lumens("south/flame"), 900.0);
    assert!(!panes.is_told(TAKES_BACK_THE_LUMENS));
    assert!(panes.is_told("Take back name"));
}

#[test]
fn a_mark_is_reached_by_tab_and_pressed_by_enter() {
    let mut panes = Panes::over_the_town("by-keys");
    let mut stops = 0;

    panes.chooses("south/flame");

    let is_reached = |panes: &Panes| {
        let told = panes.told.as_ref().expect("a tree");
        let stood = told.nodes.iter().find(|(id, _)| *id == told.focus);

        stood.is_some_and(|(_, node)| node.label() == Some(TAKES_BACK_THE_LUMENS))
    };

    while !is_reached(&panes) {
        panes.presses(Modifiers::NONE, Key::Tab);
        panes.settles();
        stops += 1;

        assert!(stops < 200, "it is never reached");
    }

    panes.presses(Modifiers::NONE, Key::Enter);

    assert_eq!(panes.lumens("south/flame"), 900.0);
}

#[test]
fn what_places_a_prefab_lists_what_differs_inside_it_and_each_is_gone_to_or_taken_back() {
    let mut panes = Panes::over_the_town("listed");

    panes.chooses("north");

    assert!(!panes.is_told(super::DIFFERS));

    panes.chooses("south");

    assert!(panes.is_told(super::DIFFERS));
    assert!(panes.is_told("sign: added"), "{:?}", panes.labels());

    panes.clicks("Take back sign");

    assert!(!panes.document().scene().entities.contains_key(&id("sign")));

    panes.clicks("flame: name, lamp lumens");

    assert_eq!(panes.bench.chosen, [id("south/flame")].into());
}

#[test]
fn a_row_of_the_tree_says_that_it_differs_or_was_added() {
    let mut panes = Panes::over_the_town("rows");

    panes.chooses("south/flame");
    panes.chooses("sign");

    let labels = panes.labels();
    let row = |begins: &str| {
        labels
            .iter()
            .find(|label| label.starts_with(begins))
            .unwrap_or_else(|| panic!("{begins} is not among {labels:?}"))
    };

    assert!(row("south, ").contains("differs from its prefab"));
    assert!(row("The flame, ").contains("differs from its prefab"));
    assert!(row("sign, ").contains("added to its prefab"));
    assert!(!row("north, ").contains("prefab"));
    assert!(!row("bell, ").contains("prefab"));
}

#[test]
fn a_mark_in_the_tree_follows_a_change_its_undo_and_a_prefab_that_is_written_into() {
    let mut panes = Panes::over_the_town("follows");
    let differs = |panes: &Panes, placed: &str| {
        let document = panes.document();

        !panes
            .bench
            .differed
            .within(document, &id(placed))
            .is_empty()
    };

    assert!(!differs(&panes, "north") && differs(&panes, "south"));

    panes.chooses("north/flame");

    if let Some(document) = &mut panes.bench.document {
        document.rename(&id("north/flame"), "Another", crate::document::Hand(1));
    }

    assert!(differs(&panes, "north"));

    if let Some(document) = &mut panes.bench.document {
        document.undo();
    }

    assert!(!differs(&panes, "north"));

    panes
        .bench
        .writes_differences_in(&id("south"), &[laurus_scene::Piece::Everything], None);

    assert!(!differs(&panes, "north") && !differs(&panes, "south"));
    assert_eq!(panes.lumens("north/flame"), 70.0);

    if let Some(document) = &mut panes.bench.document {
        document.undo();
    }

    assert!(!differs(&panes, "north") && differs(&panes, "south"));
}

#[test]
fn all_that_is_done_with_a_prefab_is_beside_where_it_is_from_and_only_where_it_can_be() {
    let mut panes = Panes::over_the_town("commands");

    panes.chooses("south/flame");

    for command in OF_ITS_PREFAB {
        assert!(panes.is_told(command.said), "{}", command.said);
    }

    assert!(!PARTS_FROM_ITS_PREFAB.is_possible(&panes.bench));

    panes.chooses("north");

    assert!(!TAKES_BACK_WHAT_DIFFERS.is_possible(&panes.bench));
    assert!(PARTS_FROM_ITS_PREFAB.is_possible(&panes.bench));

    panes.clicks(PARTS_FROM_ITS_PREFAB.said);

    let entities = &panes.document().scene().entities;

    assert!(entities.contains_key(&id("north-flame")));
    assert_eq!(entities[&id("north")].from, None);
}

#[test]
fn what_was_chosen_stays_chosen_as_it_goes_into_the_prefab_or_out_of_it() {
    let mut panes = Panes::over_the_town("stays-chosen");

    panes.chooses("sign");
    panes.clicks("Write what differs into its prefab");

    assert_eq!(panes.bench.chosen, [id("south/sign")].into());

    panes.chooses("north");

    if let Some(document) = &mut panes.bench.document {
        assert!(document.scene().entities.contains_key(&id("north/sign")));
    }

    panes.bench.parts_from_its_prefab(&id("south"), None);

    assert!(
        panes
            .document()
            .scene()
            .entities
            .contains_key(&id("south-sign"))
    );
}

#[test]
fn the_way_back_is_shown_beside_the_scene_and_asked_for_by_keys() {
    let mut panes = Panes::over_the_town("way-back");

    panes.settles();

    assert!(!GOES_BACK.is_possible(&panes.bench));
    assert!(!panes.is_told("Back to village.toml"));

    panes.bench.came_from.push(Stood {
        scene: panes.folder.join("village.toml"),
        chosen: None,
    });
    panes.settles();
    panes.clicks("Back to village.toml");

    assert_eq!(panes.bench.asks, [Ask::GoBack]);

    panes.bench.asks.clear();
    panes.presses(Modifiers::ALT, Key::ArrowLeft);

    assert_eq!(panes.bench.asks, [Ask::GoBack]);
}

#[test]
fn a_parts_menu_is_asked_for_by_keys_and_copies_pastes_and_puts_back_by_name() {
    let mut panes = Panes::over_the_town("menu");

    panes.chooses("south/flame");
    panes.tabs_to("Lamp");
    panes.asks_for_the_menu_of_what_is_stood_on();

    for said in ["Copy part", "Paste part", "Put back as made"] {
        assert!(panes.is_told(said), "{said}: {:?}", panes.labels());
    }

    panes.clicks("Copy part");

    let copied = panes.copied.clone().expect("the lamp is copied");

    panes.tabs_to("Lamp");
    panes.asks_for_the_menu_of_what_is_stood_on();
    panes.clicks("Put back as made");

    assert_eq!(panes.lumens("south/flame"), 900.0);

    panes.tabs_to("Lamp");
    panes.asks_for_the_menu_of_what_is_stood_on();

    assert!(!panes.is_told("Put back as made"));

    panes.clicks("Paste part");
    panes.frame(vec![Event::Paste(copied)]);
    panes.settles();

    assert_eq!(panes.lumens("south/flame"), 70.0);
}

#[test]
fn a_part_copied_is_pasted_by_the_paste_keys_onto_what_is_chosen() {
    let mut panes = Panes::over_the_town("paste-keys");

    panes.chooses("south/flame");

    let copied = panes
        .document()
        .copied_part(Some(&id("south/flame")), "lamp")
        .expect("it has one");

    panes.chooses("sign");
    panes.frame(vec![Event::Paste(copied)]);
    panes.settles();

    assert_eq!(panes.lumens("sign"), 70.0);
}
