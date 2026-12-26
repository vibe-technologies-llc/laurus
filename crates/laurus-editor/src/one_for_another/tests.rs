use std::{env, fs, path::PathBuf, process};

use egui::{
    Context, Event, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, TreeId, TreeUpdate},
    vec2,
};
use laurus_runtime::{Folders, Game, PrefabFiles};

use crate::{
    aloud::is_read_from_now,
    bench::Bench,
    dialog::{Answer, Dialog},
    document::Document,
    files::{Files, Kind},
    log::Messages,
    look,
};

const YARD: &str = r#"laurus = "scene"
version = 1

[entities.tall]
model.file = "chair.glb"

[entities.short]
model.file = "chair.glb"
"#;

const SETTLES_IN: usize = 3;

struct Asked {
    context: Context,
    bench: Bench,
    dialog: Dialog,
    told: Option<TreeUpdate>,
    folder: PathBuf,
}

impl Drop for Asked {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

impl Asked {
    fn about(named: &str, file: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-for-another-{named}-{}", process::id()));
        let path = folder.join("yard.toml");

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(&path, YARD).expect("a scene");

        for model in ["chair.glb", "stool.glb", "bench.glb"] {
            fs::write(folder.join(model), b"here").expect("a model");
        }

        let folders = Folders {
            sources: folder.clone(),
            library: folder.clone(),
            settings: folder.clone(),
            saves: folder.clone(),
            upscalers: folder.clone(),
            packs: folder.join("packs"),
        };
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);
        let context = Context::default();

        bench.document = Some(Document::of(&path, scene, prefabs, registry));
        bench.files = Files::within(&[&folder]);
        look::dressed(&context);
        is_read_from_now(&context, true);

        let asked = bench
            .would_ask_to_replace(Some(file))
            .expect("it may be asked");
        let mut asked = Self {
            context,
            bench,
            dialog: Dialog::OneFileForAnother(Box::new(asked)),
            told: None,
            folder,
        };

        asked.settles();
        asked
    }

    fn frame(&mut self, events: Vec<Event>) -> Option<Answer> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 900.0))),
            focused: true,
            events,
            ..RawInput::default()
        };
        let mut answer = None;

        if let Dialog::OneFileForAnother(asked) = &mut self.dialog {
            self.bench.looks_through_for(asked);
        }

        let mut output = self.context.run_ui(input, |ui| {
            answer = self.dialog.show(ui.ctx(), &[]);
        });

        output.textures_delta.clear();

        if let Some(told) = output.platform_output.accesskit_update.take() {
            self.told = Some(told);
        }

        answer
    }

    fn settles(&mut self) {
        for _ in 0..SETTLES_IN {
            self.frame(Vec::new());
        }
    }

    fn labels(&self) -> Vec<&str> {
        self.told
            .iter()
            .flat_map(|told| &told.nodes)
            .filter_map(|(_, node)| node.label().or(node.value()))
            .collect()
    }

    fn presses(&mut self, said: &str) -> Option<Answer> {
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
        })])
    }
}

#[test]
fn what_would_change_is_told_by_name_before_another_file_takes_its_place() {
    let mut asked = Asked::about("told", "chair.glb");

    for said in [
        "Replace",
        "With",
        "Replace it",
        "Cancel",
        "It would change 2 fields, of 2 entities",
    ] {
        assert!(
            asked.labels().contains(&said),
            "{said}: {:?}",
            asked.labels()
        );
    }

    let Dialog::OneFileForAnother(to) = &mut asked.dialog else {
        panic!("it asks which");
    };
    let others = to.found.as_ref().expect("it was looked for").others.clone();

    assert_eq!(others, ["bench.glb", "stool.glb"]);
    assert_eq!(to.named, [("chair.glb".to_owned(), Kind::Model)]);

    to.by = Some("stool.glb".to_owned());
    asked.settles();

    let answer = asked.presses("Replace it");

    assert_eq!(
        answer,
        Some(Answer::ReplacesAFile {
            of: "chair.glb".to_owned(),
            by: "stool.glb".to_owned(),
        })
    );

    asked.bench.replaces_a_file("chair.glb", "stool.glb");

    let document = asked.bench.document.as_ref().expect("a scene");

    assert_eq!(document.how_many_deeds(), 1);
}

#[test]
fn a_file_nothing_in_the_scene_names_is_said_to_be_so() {
    let asked = Asked::about("nothing", "bench.glb");

    assert!(
        asked.labels().contains(&"Nothing in the scene names it"),
        "{:?}",
        asked.labels()
    );
}
