use std::{collections::BTreeSet, time::Duration};

use egui::{FontId, Rect, vec2};
use laurus_platform::{Key, Modifiers, PadModel, Size, WiredPad};
use laurus_runtime::{
    Namer, Template, Tie, Where,
    settings::{NETWORK, Page},
};
use laurus_scene::{Material, Part as _, Registry};
use tracing::Level;

use super::{Driven, id, looks::WINDOWS, moved};
use crate::{
    bar::FINDS_ANYTHING,
    bench::Ask,
    bringing::Copying,
    commands::CLEAR_PARENT,
    deleting::{Deleting, Goes, NamedBy},
    dialog::{Dialog, Sought, ToMod},
    dock::{Pane, workspaces::Workspace},
    handles::Tool,
    look,
    palette::{FINDS_NOTHING, SOUGHT},
    panels::{inspector::labels_of, messages::CLEARS},
    settings::Section,
};

const ANOTHER_PANE: &str = "Show another pane here";
const NARROW: Size = Size {
    width: 1280,
    height: 720,
};

impl Driven {
    fn seeks(&mut self, text: &str) {
        self.press_with_control(Key::KeyP);
        self.frame(&[]);
        self.types(text);
        self.frame(&[]);
    }

    fn goes_to(&mut self, text: &str) {
        self.seeks(text);
        self.press(Key::Enter);
        self.frame(&[]);
        self.frame(&[]);
    }

    fn part_says(&self, of: &str, part: &str, field: &str) -> bool {
        self.document().scene().entities[&id(of)].parts[part].contains_key(field)
    }

    fn undone(&self) -> Option<&str> {
        self.document().can_undo()
    }
}

#[test]
fn an_entity_a_command_a_pane_and_a_setting_are_gone_to_by_a_few_letters() {
    let Some(mut driven) = Driven::new("palette-goes") else {
        return;
    };

    driven.goes_to("oth");

    assert_eq!(driven.foremost(), Some("other"));
    assert!(driven.finds(SOUGHT).is_none());

    driven.goes_to("dupl");

    assert_eq!(driven.undone(), Some("duplicate"));

    driven.goes_to("profiler");

    assert!(driven.finds("Costliest").is_some(), "{:?}", driven.said());

    driven.goes_to("settings");

    assert!(driven.finds("Accessibility").is_some());
}

#[test]
fn the_palette_is_opened_from_the_bar_too_moved_in_by_the_arrows_and_given_up_at_escape() {
    let Some(mut driven) = Driven::new("palette-keys") else {
        return;
    };

    driven.click_on(FINDS_ANYTHING);
    driven.frame(&[]);

    assert!(driven.finds(SOUGHT).is_some(), "{:?}", driven.said());

    driven.types("workspace");
    driven.frame(&[]);
    driven.press(Key::ArrowDown);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.editor.docks.now(), Workspace::ALL[1]);

    driven.seeks("no such thing anywhere");

    assert!(driven.finds(FINDS_NOTHING).is_some(), "{:?}", driven.said());

    driven.press(Key::Escape);
    driven.frame(&[]);

    assert!(driven.finds(FINDS_NOTHING).is_none());
    assert_eq!(driven.foremost(), None);
}

#[test]
fn letters_typed_into_the_palette_are_no_shortcuts_of_the_view() {
    let Some(mut driven) = Driven::new("palette-letters") else {
        return;
    };
    let tool = driven.editor.bench.tool;

    driven.press_with_control(Key::KeyP);
    driven.frame(&[]);

    for key in [Key::Digit3, Key::Delete, Key::KeyF] {
        driven.press(key);
    }

    assert_eq!(driven.editor.bench.tool, tool);
    assert_eq!(driven.undone(), None);
    assert_ne!(tool, Tool::Shape);
}

#[test]
fn each_workspace_brings_its_own_panes_and_keeps_what_was_changed_in_it() {
    let Some(mut driven) = Driven::new("workspaces") else {
        return;
    };

    assert!(driven.finds("Costs").is_none());

    driven.press_with_control(Key::Digit4);
    driven.frame(&[]);

    assert_eq!(driven.editor.docks.now(), Workspace::Measure);
    assert!(driven.finds("Costs").is_some());
    assert!(driven.finds("Entities").is_none());

    driven.click_on("Build");
    driven.frame(&[]);

    assert!(driven.finds("Costs").is_none());
    assert!(driven.finds("Git").is_some());

    driven.right_click(driven.finds("Git").expect("a tab"));
    driven.click_on("Close the pane");
    driven.frame(&[]);

    assert!(driven.finds("Git").is_none());

    driven.click_on("Script");
    driven.frame(&[]);

    assert!(driven.finds("Git").is_some());

    driven.click_on("Build");
    driven.frame(&[]);

    assert!(driven.finds("Git").is_none());

    driven.click_on(ANOTHER_PANE);
    driven.click_on("Git");
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.finds("Git").is_some());
}

#[test]
fn a_pane_not_among_those_of_a_workspace_is_brought_up_in_the_one_it_belongs_to() {
    let Some(mut driven) = Driven::new("workspaces-pane") else {
        return;
    };

    driven.brings_up(Pane::Timeline);

    assert_eq!(driven.editor.docks.now(), Workspace::Animate);
    assert!(driven.finds("Timeline").is_some());

    driven.brings_up(Pane::Files);

    assert_eq!(driven.editor.docks.now(), Workspace::Animate);
}

#[test]
fn what_lies_over_the_view_is_pressed_and_not_the_world_under_it() {
    let Some(mut driven) = Driven::new("over-the-view") else {
        return;
    };
    let turn = driven.finds("Turn").expect("a tool");
    let within = driven.editor.panels.viewport.shown_in;

    assert!(within.contains(turn));

    driven.frame(&[moved(turn)]);
    driven.click(turn);

    assert_eq!(driven.editor.bench.tool, Tool::Turn);
    assert_eq!(driven.frame(&[]).asks_what_is_at, None);

    driven.click(turn + vec2(0.0, 12.0));

    assert_eq!(driven.frame(&[]).asks_what_is_at, None);
}

#[test]
fn no_workspace_and_no_menu_cuts_what_it_says_short_in_any_window() {
    let Some(mut driven) = Driven::new("workspaces-cut-short") else {
        return;
    };

    for workspace in Workspace::ALL {
        driven.editor.turns_to(Some(workspace));

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} in {workspace:?} at {size:?} times {scale}"
            );
        }
    }

    driven.editor.turns_to(Some(Workspace::Build));
    driven.frame_at(&[], NARROW, 2.0);
    driven.editor.looks_for(Some("s"));

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(driven.finds("Commands").is_some());
        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}

impl Driven {
    fn places_of(&self, text: &str) -> Vec<Rect> {
        let said = &self.editor.face.said;

        said.iter()
            .filter(|(said, _)| said == text)
            .map(|(_, within)| *within)
            .collect()
    }

    fn cuts_nothing_short(&mut self, of: &str) {
        for (size, scale) in WINDOWS {
            self.frame_at(&[], size, scale);
            self.frame_at(&[], size, scale);

            let cut_short = &self.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} in {of} at {size:?} times {scale}"
            );
        }
    }
}

#[test]
fn no_pane_cuts_what_it_says_short_in_any_window() {
    let Some(mut driven) = Driven::new("panes-cut-short") else {
        return;
    };

    driven
        .editor
        .bench
        .messages
        .say(Level::WARN, "a model is missing, ".repeat(40));

    for pane in Pane::ALL {
        driven.brings_up(pane);
        driven.cuts_nothing_short(pane.title());
    }
}

#[test]
fn no_dialog_and_no_page_of_the_settings_cuts_what_it_says_short_in_any_window() {
    let Some(mut driven) = Driven::new("dialogs-cut-short") else {
        return;
    };

    for section in Section::all() {
        driven.editor.settings.opens_at(section);
        driven.cuts_nothing_short(section.title());
    }

    driven.press(Key::Escape);

    let folder = driven.folder.clone();
    let typed = || "scenes/start.toml".to_owned();
    let deletes = |named_by| {
        let goes = |file: &str| Goes {
            file: file.to_owned(),
            path: folder.join(file),
        };

        Dialog::Delete(Deleting {
            goes: vec![goes("models/fox.glb")],
            along: vec![goes("models/fox.clips")],
            named_by,
        })
    };

    let dialogs = [
        Dialog::to_open(&folder, [folder.as_path()]),
        Dialog::to_begin(Template::Walk, Some(&folder)),
        Dialog::New { typed: typed() },
        Dialog::NewMod(ToMod {
            why_not: Some("Walk takes no mods".to_owned()),
            ..ToMod::default()
        }),
        Dialog::WhereTheGameIs(Sought {
            folder: folder.clone(),
            then: folder.clone(),
            of: "Walk".to_owned(),
            game: String::new(),
            why: None,
        }),
        Dialog::PackTheMod { typed: typed() },
        Dialog::SaveAs { typed: typed() },
        Dialog::Export {
            typed: typed(),
            program: Some("Packs the program bin/game".to_owned()),
            one_file: false,
        },
        Dialog::Exported {
            sizes: Box::default(),
            runs_on: None,
        },
        Dialog::NewBranch { typed: typed() },
        Dialog::Cut {
            across: 100.0,
            seen_from: 150.0,
            of: BTreeSet::from([laurus_scene::Id::new("box").expect("an id")]),
            only_these: false,
        },
        Dialog::Unsaved { then: Ask::Leave },
        Dialog::ScriptsUnsaved {
            files: vec![folder.join("door.rhai"), folder.join("lift.rhai")],
            then: Ask::Leave,
        },
        deletes(NamedBy::Awaited),
        deletes(NamedBy::NobodyKnows),
        deletes(NamedBy::These(Vec::new())),
        deletes(NamedBy::These(
            ["lamp", "other"]
                .map(|entity| Namer {
                    at: Where {
                        file: typed(),
                        line: Some(12),
                        entity: Some(id(entity)),
                    },
                    tie: Tie::Names,
                })
                .to_vec(),
        )),
    ];

    for dialog in dialogs {
        let said = format!("{dialog:?}");
        let is_a_report = matches!(dialog, Dialog::Exported { .. });

        driven.editor.dialog = Some(dialog);
        driven.cuts_nothing_short(&said);

        if is_a_report {
            assert!(driven.places_of("Close").len() > 1, "{said}");
        } else {
            assert!(driven.finds("Cancel").is_some(), "{said}");
        }
    }
}

#[test]
fn a_pad_the_system_does_not_know_is_named_within_the_settings_in_any_window() {
    const BESIDE: &str = "Accessibility";
    const AROUND_THE_PAGE: [&str; 2] = ["Restore defaults", BESIDE];

    let Some(mut driven) = Driven::new("pads-cut-short") else {
        return;
    };

    let pads = ["Plain Stick", &"A stick of a long name, ".repeat(8)].map(|name| WiredPad {
        model: PadModel {
            vendor: 1,
            product: name.len() as u16,
            version: 0,
        },
        name: name.to_owned(),
        is_known: false,
    });

    driven.stage.pads_are_there(&pads);
    driven
        .editor
        .settings
        .opens_at(Section::Game(Page::Controls));
    driven.frame(&[]);
    driven.scrolls_between(AROUND_THE_PAGE, "At the wheel");
    driven.cuts_nothing_short("the pads");

    assert!(driven.finds("Pads unknown to the system").is_some());

    let buttons = driven.places_of("Name its buttons");
    let rail = driven.places_of(BESIDE);

    assert_eq!(buttons.len(), 2);
    assert_eq!(buttons[0].left(), buttons[1].left());

    driven.editor.settings.names(pads[1].clone());
    driven.cuts_nothing_short("a pad being named");

    assert_eq!(driven.places_of(BESIDE), rail, "the settings grew");

    driven.press(Key::Escape);
    driven.scrolls_between(AROUND_THE_PAGE, "Space");
    driven.click_on("Space");
    driven.cuts_nothing_short("a key being asked for");

    let asks = driven
        .said()
        .iter()
        .any(|said| said.contains("Esc cancels"));

    assert!(asks, "{:?}", driven.said());

    assert_eq!(driven.places_of(BESIDE), rail, "the settings grew");
}

#[test]
fn the_status_bar_says_whole_who_has_the_keys_of_a_game_that_plays_and_lays_nothing_over_it() {
    let Some(mut driven) = Driven::new("playing-told") else {
        return;
    };

    driven.press(Key::F5);

    for who_has_them in ["Esc releases", "Click the view or"] {
        driven.cuts_nothing_short(who_has_them);

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let said = &driven.editor.face.said;
            let (_, told) = said
                .iter()
                .find(|(said, _)| said.starts_with(who_has_them))
                .expect("it is said");

            let over_it = said
                .iter()
                .filter(|(_, within)| within != told && within.shrink(1.0).intersects(*told))
                .collect::<Vec<_>>();

            assert!(over_it.is_empty(), "{over_it:?} at {size:?} times {scale}");
        }

        driven.press(Key::Escape);
    }

    assert!(!driven.editor.bench.plays);
}

#[test]
fn what_is_copied_is_told_in_the_status_bar_and_leaves_the_rest_of_it_whole() {
    let Some(mut driven) = Driven::new("copying-told") else {
        return;
    };

    driven.editor.bench.bringing.is_seen_to_copy(Copying {
        file: "A long walk over the hills at dawn, ".repeat(6),
        copied: 1,
        of: 4,
    });
    driven.cuts_nothing_short("what is copied");

    let begins = |with: &str| driven.said().iter().any(|said| said.starts_with(with));

    assert!(begins("Copying A long walk"), "{:?}", driven.said());
    assert!(begins("GPU"), "{:?}", driven.said());
}

#[test]
fn a_scene_not_saved_as_the_editor_stopped_is_asked_about_whole_in_any_window() {
    let Some(mut driven) = Driven::new("left-cut-short") else {
        return;
    };

    driven
        .editor
        .stopped_before(Duration::from_hours(50))
        .expect("a scene as text");

    assert!(matches!(driven.editor.dialog, Some(Dialog::Left(_))));

    driven.cuts_nothing_short("the question after a crash");

    assert!(driven.finds("Recover").is_some());
    assert!(driven.finds("Discard").is_some());
}

#[test]
fn only_what_hangs_from_something_is_offered_to_hang_from_nothing() {
    let Some(mut driven) = Driven::new("clears-a-parent") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");

    assert!(!CLEAR_PARENT.is_possible(&driven.editor.bench));

    let document = driven.editor.bench.document.as_mut().expect("a scene");

    document.hang(&[id("other")].into(), Some(&id("lamp")));
    driven.editor.chooses_too("other").expect("another lamp");

    assert!(CLEAR_PARENT.is_possible(&driven.editor.bench));
}

#[test]
fn messages_are_told_apart_by_what_they_are_sought_and_copied() {
    let Some(mut driven) = Driven::new("messages") else {
        return;
    };
    let messages = driven.editor.bench.messages.clone();

    messages.clear();
    messages.say(Level::WARN, "a model is missing".to_owned());
    messages.say(Level::ERROR, "the door has no hinge".to_owned());
    driven.brings_up(Pane::Messages);

    assert!(driven.finds("the door has no hinge").is_some());
    assert!(driven.finds("a model is missing").is_some());

    driven.click_on("Warnings");
    driven.frame(&[]);

    assert!(driven.finds("the door has no hinge").is_some());
    assert!(driven.finds("a model is missing").is_none());

    driven.click_on("Errors");
    driven.frame(&[]);

    assert!(driven.finds("No message like that").is_some());

    driven.click_on("Errors");
    driven.click_on("Warnings");
    driven.frame(&[]);
    driven.click_on(CLEARS);
    driven.frame(&[]);

    assert_eq!(messages.count(), 0);
    assert!(driven.finds("Nothing to tell").is_some());
}

#[test]
fn nothing_slides_once_less_motion_is_asked_for() {
    let Some(mut driven) = Driven::new("less-motion") else {
        return;
    };
    let takes = |driven: &Driven| driven.editor.face.context.global_style().animation_time;

    assert!(takes(&driven) > 0.0);

    driven.editor.settings.opens_at(Section::General);
    driven.settles();
    driven.click_on("Less motion");
    driven.frame(&[]);

    assert_eq!(takes(&driven), 0.0);
}

#[test]
fn the_network_a_joined_game_goes_over_is_chosen_among_the_settings_of_the_game_and_put_back() {
    let Some(mut driven) = Driven::new("network-chosen") else {
        return;
    };

    driven.editor.settings.opens_at(Section::Network);
    driven.settles();

    assert!(
        driven
            .finds("0 ms each way, 0 ms more or less, 0% lost, 0% twice")
            .is_some()
    );

    driven.click_on("Poor");
    driven.settles();

    assert_eq!(driven.stage.setting(NETWORK), 2.0);
    assert!(
        driven
            .finds("60 ms each way, 25 ms more or less, 3% lost, 0.5% twice")
            .is_some()
    );

    driven.click_on("Restore defaults");
    driven.settles();

    assert_eq!(driven.stage.setting(NETWORK), NETWORK.default);
}

#[test]
fn a_field_set_is_put_back_to_what_it_is_unset_in_one_deed() {
    let Some(mut driven) = Driven::new("inspector-resets") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);

    driven.editor.bench.document.as_mut().expect("a scene").set(
        &[id("lamp")].into(),
        "lamp",
        "radius",
        &laurus_scene::Value::Number(0.5),
        None,
    );
    driven.frame(&[]);

    assert!(driven.part_says("lamp", "lamp", "radius"));

    driven.click_on("Reset Source size");
    driven.frame(&[]);

    assert!(!driven.part_says("lamp", "lamp", "radius"));
    assert!(driven.finds("Reset Source size").is_none());

    driven.press_with_control(Key::KeyZ);

    assert!(driven.part_says("lamp", "lamp", "radius"));
}

#[test]
fn a_part_is_found_by_what_it_does_and_added_by_enter() {
    let Some(mut driven) = Driven::new("inspector-adds") else {
        return;
    };

    driven.editor.choose("other").expect("an entity");
    driven.frame(&[]);
    driven.click_on("Add part");
    driven.frame(&[]);
    driven.types("walks it");
    driven.frame(&[]);

    assert!(driven.finds("No part of that name").is_some());

    driven.press_with_control(Key::KeyA);
    driven.types("spo");
    driven.frame(&[]);
    driven.press(Key::Enter);
    driven.frame(&[]);

    let parts = &driven.document().scene().entities[&id("other")].parts;

    assert!(parts.contains_key("spot"), "{parts:?}");
}

#[test]
fn a_group_of_fields_is_folded_and_stands_open_where_one_of_them_is_set() {
    let sky = "laurus = \"scene\"
version = 1

[sky]
moon_height = 20.0

[entities.eye]
view = {}
";
    let Some(mut driven) = Driven::with_a_scene("inspector-groups", sky) else {
        return;
    };

    driven.frame(&[]);

    let heights = |driven: &Driven| {
        let said = driven.said();

        said.iter().filter(|said| **said == "Height").count()
    };

    assert_eq!(heights(&driven), 2, "{:?}", driven.said());
    assert_eq!(
        driven
            .said()
            .iter()
            .filter(|said| **said == "Stars")
            .count(),
        1
    );

    driven.click_on("Moon");
    driven.settles();

    assert_eq!(heights(&driven), 1);
}

#[test]
fn every_label_of_every_part_is_whole_in_the_narrowest_window() {
    let Some(mut driven) = Driven::new("inspector-labels") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame_at(&[], NARROW, 1.0);
    driven.frame_at(&[], NARROW, 1.0);

    let [label, value] = driven.columns_of("Bearing");

    let room = value - label - look::GAP - look::SMALL;

    let wide = |said: String| {
        driven.editor.face.context.fonts_mut(|fonts| {
            let font = FontId::proportional(look::BODY);

            fonts.layout_no_wrap(said, font, look::TEXT).size().x
        })
    };

    let of_a_material = Registry::default().with::<Material>();

    let cut = driven
        .document()
        .registry()
        .parts()
        .chain(of_a_material.part(Material::NAME))
        .flat_map(|part| labels_of(part).map(move |label| (part.name, label)))
        .filter(|(_, label)| wide(label.clone()) > room)
        .collect::<Vec<_>>();

    assert!(cut.is_empty(), "wider than {room}: {cut:#?}");
}

#[test]
fn a_text_of_several_lines_is_shown_and_typed_in_as_lines() {
    let flat = "laurus = \"scene\"
version = 1

[entities.grid]
place = {}
tilemap.tiles = \"0 1\\n2 3\"

[entities.eye]
view = {}
";
    let Some(mut driven) = Driven::with_a_scene("inspector-lines", flat) else {
        return;
    };

    driven.editor.choose("grid").expect("a grid");
    driven.settles();

    let held = "0 1\n2 3";
    let shown = driven.place_of(held);

    assert!(shown.height() > 2.0 * look::SMALL_TYPE, "{shown:?}");

    driven.click_on(held);
    driven.press_with_control(Key::End);
    driven.press(Key::Enter);
    driven.types("4 5");
    driven.press(Key::Escape);
    driven.frame(&[]);

    let tiles = &driven.document().scene().entities[&id("grid")].parts["tilemap"]["tiles"];

    assert_eq!(tiles.as_str(), Some("0 1\n2 3\n4 5"));
}

#[test]
fn a_second_line_is_begun_where_the_caret_stands_in_a_text_that_may_be_of_lines() {
    let flat = "laurus = \"scene\"
version = 1

[entities.grid]
place = {}
flipbook = { clips = \"stand 0 4\", clip = \"stand\" }

[entities.eye]
view = {}
";
    let Some(mut driven) = Driven::with_a_scene("inspector-second-line", flat) else {
        return;
    };
    let said = |driven: &Driven, field: &str| {
        driven.document().scene().entities[&id("grid")].parts["flipbook"][field]
            .as_str()
            .map(str::to_owned)
    };

    driven.editor.choose("grid").expect("a grid");
    driven.settles();
    driven.click_on("stand 0 4");
    driven.press_with_control(Key::Home);
    driven.press_with(
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
        Key::Enter,
    );
    driven.types("walk 1 8");
    driven.press(Key::Enter);
    driven.press(Key::Escape);
    driven.frame(&[]);

    assert_eq!(
        said(&driven, "clips").as_deref(),
        Some("\nwalk 1 8\nstand 0 4")
    );

    driven.press_with_control(Key::KeyZ);
    driven.frame(&[]);

    assert_eq!(said(&driven, "clips").as_deref(), Some("stand 0 4"));

    driven.click_on("stand");
    driven.press_with(
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
        Key::Enter,
    );
    driven.press(Key::Escape);
    driven.frame(&[]);

    assert_eq!(said(&driven, "clip").as_deref(), Some("stand"));
}

#[test]
fn a_folder_is_gone_to_by_the_tree_beside_the_files_and_unfolded_in_it() {
    let Some(mut driven) = Driven::with_a_scene("files-tree", "laurus = \"scene\"\nversion = 1\n")
    else {
        return;
    };

    for folder in ["deep/er", "shallow"] {
        let folder = driven.folder.join(folder);

        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("hum.ogg"), []).expect("a file");
    }

    driven.click_on("Look for files again");

    let count = |driven: &Driven, word: &str| {
        let said = driven.said();

        said.iter().filter(|said| **said == word).count()
    };

    for _ in 0..200 {
        if count(&driven, "deep") == 2 {
            break;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
        driven.frame(&[]);
    }

    assert_eq!(count(&driven, "deep"), 2, "{:?}", driven.said());
    assert_eq!(count(&driven, "er"), 0);

    driven.click_on("Unfold");
    driven.frame(&[]);

    assert_eq!(count(&driven, "er"), 1);

    driven.click_on("er");
    driven.frame(&[]);

    assert_eq!(count(&driven, "hum.ogg"), 1, "{:?}", driven.said());
}
