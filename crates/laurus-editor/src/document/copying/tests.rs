use std::{collections::BTreeSet, env, fs, path::PathBuf, process};

use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::{CopiedPart, Field, Id, Kind, Registered, Value};
use toml::Table;

use super::PARTS_OF_THE_WHOLE;
use crate::{document::Document, error::Error};

const LANTERN: &str = "
[entities.flame]
place.at = [0, -1, 0]
lamp = { lumens = 900.0, kelvin = 2000.0 }
";

const YARD: &str = "
[fog]
visibility = 500.0

[entities.source]
lamp = { lumens = 77.0, kelvin = 4000.0 }
cable = { to = \"lit\", thick = 45.0 }

[entities.lit]
lamp = { lumens = 40.0, kelvin = 3000.0 }

[entities.bare]
place.at = [1.0, 0.0, 0.0]

[entities.gate]
from = \"lantern.toml\"
";

const ELSEWHERE: &str = "
[entities.alone]
place.at = [1.0, 0.0, 0.0]
";

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

impl Folder {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-copying-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        let folder = Self(folder);

        folder.writes("lantern.toml", LANTERN);
        folder.writes("yard.toml", YARD);
        folder.writes("elsewhere.toml", ELSEWHERE);
        folder
    }

    fn writes(&self, file: &str, text: &str) {
        let text = format!("laurus = \"scene\"\nversion = 1\n{text}");

        fs::write(self.0.join(file), text).expect("a file");
    }

    fn opened(&self, scene: &str) -> Document {
        let path = self.0.join(scene);
        let folders = Folders {
            sources: self.0.clone(),
            library: self.0.clone(),
            settings: self.0.clone(),
            saves: self.0.clone(),
            upscalers: self.0.clone(),
            packs: self.0.join("packs"),
        };
        let registry = Game::default().registry().clone();

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        Document::of(&path, scene, prefabs, registry)
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn ids(of: &[&str]) -> BTreeSet<Id> {
    of.iter().copied().map(id).collect()
}

fn part(document: &Document, of: &str, part: &str) -> Option<Table> {
    document
        .scene()
        .entities
        .get(&id(of))?
        .parts
        .get(part)
        .cloned()
}

fn table(text: &str) -> Option<Table> {
    Some(text.parse().expect("a table"))
}

fn copied(document: &Document, of: &str, part: &str) -> String {
    document
        .copied_part(Some(&id(of)), part)
        .expect("it has one")
}

#[test]
fn a_part_copied_is_pasted_onto_all_that_is_chosen_as_one_deed() {
    let folder = Folder::new("pasted");
    let mut document = folder.opened("yard.toml");

    let text = copied(&document, "source", "lamp");
    let before = document.scene().clone();
    let deeds = document.how_many_deeds();

    let pasted = document
        .pastes_part(&ids(&["lit", "bare", "gate/flame"]), &text)
        .expect("it is pasted");

    let lamp = part(&document, "source", "lamp");

    assert_eq!(pasted.onto, 3);
    assert!(pasted.left_out.is_empty());

    for onto in ["lit", "bare", "gate/flame"] {
        assert_eq!(part(&document, onto, "lamp"), lamp, "{onto}");
    }

    let folded = document.folded().expect("it folds");

    assert!(
        folded.entities[&id("gate/flame")]
            .parts
            .contains_key("lamp")
    );
    assert_eq!(document.how_many_deeds(), deeds + 1);

    document.undo();

    assert_eq!(*document.scene(), before);
}

#[test]
fn a_part_of_the_whole_scene_goes_onto_the_scene_and_onto_no_entity() {
    let folder = Folder::new("whole");
    let mut document = folder.opened("yard.toml");
    let mut other = folder.opened("elsewhere.toml");
    let text = document
        .copied_part(None, "fog")
        .expect("the scene has fog");
    let deeds = document.how_many_deeds();

    let onto_entities = document
        .pastes_part(&ids(&["lit", "bare"]), &text)
        .expect("it is read");
    let onto_a_scene = other
        .pastes_part(&BTreeSet::new(), &text)
        .expect("it is pasted");

    assert_eq!(onto_entities.onto, 0);
    assert_eq!(onto_entities.left_out, [id("bare"), id("lit")]);
    assert_eq!(document.how_many_deeds(), deeds);
    assert_eq!(onto_a_scene.onto, 1);
    assert_eq!(
        other.scene().whole.get("fog"),
        table("visibility = 500.0").as_ref()
    );
}

#[test]
fn what_cannot_be_pasted_is_refused_and_changes_nothing() {
    let folder = Folder::new("refused");
    let mut document = folder.opened("yard.toml");

    let lamp = copied(&document, "source", "lamp");
    let unknown = CopiedPart {
        name: "no-such-part".to_owned(),
        table: Table::new(),
    }
    .written(document.registry());
    let chosen = ids(&["lit"]);

    let of_an_entity = document.pastes_part(&BTreeSet::new(), &lamp);
    let of_no_game = document.pastes_part(&chosen, &unknown);
    let nonsense = document.pastes_part(&chosen, "laurus = \"part\"\nversion = 1\n");

    assert!(matches!(
        of_an_entity,
        Err(Error::PartOfAnEntity { part: "lamp" })
    ));
    assert!(matches!(of_no_game, Err(Error::NoSuchPart { .. })));
    assert!(matches!(nonsense, Err(Error::PastingAPart { .. })));
    assert_eq!(document.how_many_deeds(), 0);
}

#[test]
fn a_part_copied_goes_into_another_scene_and_what_it_names_and_is_not_there_is_left_unsaid() {
    let folder = Folder::new("another");
    let mut document = folder.opened("yard.toml");
    let mut other = folder.opened("elsewhere.toml");
    let text = copied(&document, "source", "cable");

    let here = document
        .pastes_part(&ids(&["bare", "lit"]), &text)
        .expect("it is pasted");
    let there = other
        .pastes_part(&ids(&["alone"]), &text)
        .expect("it is pasted");

    assert!(here.unsaid.is_empty());
    assert_eq!(
        part(&document, "bare", "cable"),
        part(&document, "source", "cable")
    );
    assert_eq!(there.unsaid, ids(&["lit"]));
    assert_eq!(part(&other, "alone", "cable"), table("thick = 45.0"));
}

#[test]
fn a_part_put_back_is_as_the_prefab_gives_it() {
    let folder = Folder::new("prefab");
    let mut document = folder.opened("yard.toml");
    let chosen = ids(&["gate/flame"]);
    let text = copied(&document, "source", "lamp");

    let was_offered = document.differs_as_made(&chosen, "lamp");

    document.pastes_part(&chosen, &text).expect("it is pasted");

    let changed = document.scene().clone();
    let is_offered = document.differs_as_made(&chosen, "lamp");
    let deeds = document.how_many_deeds();

    let put_back = document
        .puts_back_as_made(&chosen, "lamp")
        .expect("it is put back");

    assert!(!was_offered);
    assert!(is_offered);
    assert_eq!(put_back, 1);
    assert_eq!(
        part(&document, "gate/flame", "lamp"),
        table("lumens = 900.0\nkelvin = 2000.0")
    );
    assert!(!document.differs_as_made(&chosen, "lamp"));
    assert!(
        !document
            .folded()
            .expect("it folds")
            .entities
            .contains_key(&id("gate/flame"))
    );
    assert_eq!(document.how_many_deeds(), deeds + 1);

    document.undo();

    assert_eq!(*document.scene(), changed);
}

#[test]
fn a_part_put_back_with_no_prefab_is_as_the_engine_has_it() {
    let folder = Folder::new("plain");
    let mut document = folder.opened("yard.toml");
    let chosen = ids(&["lit", "bare", "gate/flame"]);
    let before = document.scene().clone();
    let deeds = document.how_many_deeds();

    let put_back = document
        .puts_back_as_made(&chosen, "lamp")
        .expect("it is put back");

    assert_eq!(put_back, 1);
    assert_eq!(part(&document, "lit", "lamp"), Some(Table::new()));
    assert_eq!(part(&document, "bare", "lamp"), None);
    assert_eq!(
        part(&document, "gate/flame", "lamp"),
        part(&before_of(&folder), "gate/flame", "lamp")
    );
    assert_eq!(document.how_many_deeds(), deeds + 1);

    let fog = document
        .puts_back_as_made(&BTreeSet::new(), "fog")
        .expect("it is put back");

    assert_eq!(fog, 1);
    assert_eq!(document.scene().whole.get("fog"), Some(&Table::new()));

    document.undo();
    document.undo();

    assert_eq!(*document.scene(), before);
}

fn before_of(folder: &Folder) -> Document {
    folder.opened("yard.toml")
}

fn values_of(kind: Kind) -> Vec<Value> {
    let text = |text: &str| Value::Text(text.to_owned());

    match kind {
        Kind::Flag => vec![Value::Flag(true), Value::Flag(false)],

        Kind::Number { least, most, .. } => [0.25, 2.0, 7.0, least, most]
            .into_iter()
            .map(|number| Value::Number(number.clamp(least, most)))
            .collect(),

        Kind::Place | Kind::Turn | Kind::Size | Kind::Colour => {
            vec![Value::Three([0.5; 3]), Value::Three([2.0; 3])]
        }

        Kind::Channels { least, most } => {
            vec![Value::Three([0.5_f64.clamp(least, most); 3])]
        }

        Kind::Keys => vec![text("0 1\n1 2")],
        Kind::Names => vec![Value::Texts(vec!["one".to_owned()])],

        Kind::OneOf(choices) | Kind::Group(choices) => {
            choices.iter().rev().copied().map(text).collect()
        }

        Kind::Text => vec![text("said otherwise"), text("one")],
        Kind::Entity => vec![text("lit")],
        Kind::Entities => vec![text("lit\nbare")],
        Kind::Files => vec![text("one.ogg\ntwo.ogg")],
    }
}

fn said_otherwise(part: &Registered) -> Table {
    part.fields
        .iter()
        .fold(Table::new(), |table, field: &Field| {
            values_of(field.kind)
                .iter()
                .filter_map(|value| part.with(&table, field.name, value).ok())
                .find(|with| *with != table)
                .unwrap_or(table)
        })
}

#[test]
fn every_part_the_engine_declares_is_copied_pasted_and_put_back_without_loss() {
    let folder = Folder::new("every");
    let parts: Vec<Registered> = Game::default().registry().parts().copied().collect();
    let mut said_nothing_of = Vec::new();

    for known in parts {
        let mut document = folder.opened("yard.toml");
        let is_of_the_whole = PARTS_OF_THE_WHOLE.contains(&known.name);
        let (from, onto) = if is_of_the_whole {
            (BTreeSet::new(), BTreeSet::new())
        } else {
            (ids(&["source"]), ids(&["bare"]))
        };
        let held = said_otherwise(&known);

        if held.is_empty() && !known.fields.is_empty() {
            said_nothing_of.push(known.name);
        }

        let text = CopiedPart {
            name: known.name.to_owned(),
            table: held.clone(),
        }
        .written(document.registry());

        document
            .pastes_part(&from, &text)
            .expect("it is pasted first");

        let of = from.first();
        let copied = document
            .copied_part(of, known.name)
            .expect("it is there to copy");
        let read = CopiedPart::read(&copied, document.registry()).expect("it is read");

        document.take_part(&onto, known.name);
        document.pastes_part(&onto, &copied).expect("it is pasted");

        let is = |document: &Document| match onto.first() {
            Some(id) => document.scene().entities[id].parts.get(known.name).cloned(),
            None => document.scene().whole.get(known.name).cloned(),
        };

        assert_eq!(read.table, held, "{}", known.name);
        assert_eq!(is(&document), Some(held.clone()), "{}", known.name);

        document
            .puts_back_as_made(&onto, known.name)
            .expect("it is put back");

        let put_back = is(&document).expect("it keeps the part");

        assert_eq!(
            known.plain(&put_back),
            known.plain(&Table::new()),
            "{}",
            known.name
        );
        assert!(
            !document.differs_as_made(&onto, known.name),
            "{}",
            known.name
        );
    }

    assert!(said_nothing_of.is_empty(), "{said_nothing_of:?}");
}
