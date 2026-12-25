use std::{env, fs, path::Path, process};

use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::Id;

use crate::{
    bench::Ask,
    dialog::{Answer, Dialog},
    document::Document,
    editor::Editor,
    log::Messages,
};

const TOWN: &str = "laurus = \"scene\"
version = 1

[entities.south]
from = \"gate.toml\"
";
const GATE: &str = "laurus = \"scene\"
version = 1

[entities.left]
from = \"lantern.toml\"

[entities.bell]
";
const LANTERN: &str = "laurus = \"scene\"
version = 1

[entities.flame]
lamp.lumens = 900
";

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn is_opened(editor: &mut Editor, path: &Path) {
    let folders = editor.bench.folders.clone();
    let registry = Game::default().registry().clone();
    let mut prefabs = PrefabFiles::beside(path, &folders);

    let written = prefabs.opened(path, &registry).expect("a scene");

    editor.opens(path);
    editor.bench.document = Some(Document::of(path, written, prefabs, registry));
    editor.bench.chooses_what_was_gone_to(path);
}

fn asks_are_done(editor: &mut Editor) {
    for ask in std::mem::take(&mut editor.bench.asks) {
        editor.does(ask, None);
    }

    if let Some(path) = editor.take_what_to_open() {
        is_opened(editor, &path);
    }
}

fn goes_into_the_prefab_of(editor: &mut Editor, chosen: &str) {
    editor.bench.choose(&id(chosen), false);
    editor.bench.asks_to_go_into_its_prefab();
    asks_are_done(editor);
}

fn stands_at(editor: &Editor, folder: &Path, scene: &str, chosen: Option<&str>) {
    let document = editor.bench.document.as_ref().expect("a scene");

    assert_eq!(document.path(), folder.join(scene));
    assert_eq!(
        editor.bench.chosen,
        chosen.map(id).into_iter().collect(),
        "{scene}"
    );
}

#[test]
fn a_prefab_is_opened_at_what_was_chosen_and_each_way_back_leads_to_where_one_was() {
    let folder = env::temp_dir().join(format!("laurus-editor-goes-into-{}", process::id()));
    let folders = Folders {
        sources: folder.join("sources"),
        library: folder.join("library"),
        settings: folder.join("settings"),
        saves: folder.join("saves"),
        upscalers: folder.join("data"),
        packs: folder.join("packs"),
    };

    fs::create_dir_all(&folder).expect("a folder");

    for (file, text) in [
        ("town.toml", TOWN),
        ("gate.toml", GATE),
        ("lantern.toml", LANTERN),
    ] {
        fs::write(folder.join(file), text).expect("a scene");
    }

    let mut editor = Editor::new(Messages::default(), folders);

    is_opened(&mut editor, &folder.join("town.toml"));
    goes_into_the_prefab_of(&mut editor, "south/bell");
    stands_at(&editor, &folder, "gate.toml", Some("bell"));
    goes_into_the_prefab_of(&mut editor, "left");
    stands_at(&editor, &folder, "lantern.toml", None);

    if let Some(document) = &mut editor.bench.document {
        document.rename(&id("flame"), "Changed", crate::document::Hand(1));
    }

    editor.does(Ask::GoBack, None);

    assert!(matches!(
        &editor.dialog,
        Some(Dialog::Unsaved { then: Ask::GoBack })
    ));

    editor.answered(Answer::LoseThen(Ask::GoBack));
    asks_are_done(&mut editor);
    stands_at(&editor, &folder, "gate.toml", Some("left"));

    if let Some(document) = &mut editor.bench.document {
        document.rename(&id("bell"), "Changed", crate::document::Hand(1));
    }

    goes_into_the_prefab_of(&mut editor, "left/flame");

    let Some(Dialog::Unsaved { then }) = editor.dialog.take() else {
        panic!("nothing is asked");
    };

    editor.answered(Answer::LoseThen(then));
    asks_are_done(&mut editor);
    stands_at(&editor, &folder, "lantern.toml", Some("flame"));

    for (scene, chosen) in [("gate.toml", "left/flame"), ("town.toml", "south/bell")] {
        editor.does(Ask::GoBack, None);
        asks_are_done(&mut editor);
        stands_at(&editor, &folder, scene, Some(chosen));
    }

    assert!(editor.bench.came_from.is_empty());

    goes_into_the_prefab_of(&mut editor, "south");
    stands_at(&editor, &folder, "gate.toml", None);
    editor.does(Ask::OpenThis(folder.join("lantern.toml")), None);
    asks_are_done(&mut editor);

    assert!(editor.bench.came_from.is_empty());

    fs::remove_dir_all(&folder).ok();
}
