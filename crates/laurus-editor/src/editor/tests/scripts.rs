use std::{fs, os::unix::fs::MetadataExt, path::PathBuf, slice, thread, time::Duration};

use egui::Pos2;
use laurus_platform::{Button, Key, Press, Size};

use super::{Driven, button, id, looks::WINDOWS, moved};
use crate::{
    bench::Ask,
    dialog::Dialog,
    editor::THE_SCRIPTS_BESIDE,
    layout::written,
    panels::{
        inspector::OPENS_THE_SCRIPT,
        scripts::{CLOSES_A_SCRIPT, THE_REFERENCE},
    },
};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.cart]
script.file = \"scripts/cart.rhai\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const CART: &str = "scripts/cart.rhai";
const GOES: &str = "let speed = 1.0;

fn each_frame(seconds) {
    me.place = #{ at: vec(speed, 0, 0) };
}
";
const LONGEST: Duration = Duration::from_secs(10);
const BETWEEN_FRAMES: Duration = Duration::from_millis(20);

impl Driven {
    fn with_a_cart(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::create_dir_all(folder.join("scripts")).expect("a folder");
            fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
            fs::write(folder.join(CART), GOES).expect("a script");
        })
    }

    fn opened_scripts(&self) -> Vec<PathBuf> {
        let tabs = &self.editor.bench.scripts.tabs;

        tabs.iter().map(|tab| tab.path.clone()).collect()
    }

    fn lowest(&self, text: &str) -> Option<Pos2> {
        let said = &self.editor.face.said;
        let lowest = said
            .iter()
            .filter(|(said, _)| said == text)
            .max_by(|one, other| one.1.center().y.total_cmp(&other.1.center().y));

        lowest.map(|(_, within)| within.center())
    }

    fn right_click(&mut self, at: Pos2) {
        self.frame(&[moved(at)]);
        self.frame(&[button(Button::Right, Press::Pressed)]);
        self.frame(&[button(Button::Right, Press::Released)]);
        self.frame(&[]);
    }

    fn waits_until(&mut self, holds: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..LONGEST.as_millis() / BETWEEN_FRAMES.as_millis() {
            if holds(self) {
                return true;
            }

            thread::sleep(BETWEEN_FRAMES);
            self.frame(&[]);
        }

        holds(self)
    }

    fn writes_in_the_script(&mut self, over: &str, text: &str) {
        let first_line = GOES.lines().next().unwrap_or_default();
        let code = self
            .editor
            .face
            .said
            .iter()
            .find(|(said, _)| said.starts_with(first_line));
        let at = code
            .map(|(_, within)| within.center())
            .expect("the script shown");

        self.click(at);

        let tab = self.editor.bench.scripts.front_mut().expect("a script");
        let from = tab.text.find(over).expect("what is written over");

        tab.selects = Some(from..from + over.len());

        self.frame(&[]);
        self.frame(&[]);
        self.types(text);
    }

    fn cart_is_at(&self) -> Option<f64> {
        self.stage.standing_of(&id("cart")).map(|cart| cart.at.x)
    }
}

#[test]
fn a_script_is_opened_from_the_files_pane_and_from_the_inspector() {
    let Some(mut driven) = Driven::with_a_cart("script-opens") else {
        return;
    };

    let path = driven.folder.join(CART);

    let filter = driven
        .lowest("Scripts")
        .expect("the scripts among the files");

    driven.click(filter);

    assert!(driven.waits_until(|driven| driven.finds("scripts").is_some()));

    driven.opens_among_the_files("scripts");

    assert!(driven.waits_until(|driven| driven.finds("cart.rhai").is_some()));

    driven.right_click(driven.finds("cart.rhai").expect("the script"));
    driven.click(driven.lowest("Open").expect("a way to open it"));
    driven.frame(&[]);

    assert_eq!(driven.opened_scripts(), slice::from_ref(&path));
    assert!(driven.finds(CLOSES_A_SCRIPT).is_some());

    driven.click_on(CLOSES_A_SCRIPT);

    assert!(driven.opened_scripts().is_empty());

    driven.editor.choose("cart").expect("a cart");
    driven.frame(&[]);
    driven.click_on(OPENS_THE_SCRIPT);
    driven.frame(&[]);

    assert_eq!(driven.opened_scripts(), [path]);
}

#[test]
fn a_script_opens_beside_the_view_and_the_view_has_the_room_back_once_it_is_closed() {
    let Some(mut driven) = Driven::with_a_cart("script-beside") else {
        return;
    };

    driven.frame(&[]);

    let alone = driven.editor.panels.viewport.shown_in;

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.frame(&[]);

    let beside = driven.editor.panels.viewport.shown_in;
    let closes = driven.finds(CLOSES_A_SCRIPT).expect("the script shown");

    assert!(driven.editor.panels.viewport.is_shown);
    assert!(beside.width() < alone.width() * 0.7);
    assert!(beside.width() > alone.width() * 0.4);
    assert!(closes.x > beside.right());

    driven.click_on(CLOSES_A_SCRIPT);
    driven.frame(&[]);

    assert_eq!(driven.editor.panels.viewport.shown_in, alone);

    driven.click_on("Edit");
    driven.click_on(THE_SCRIPTS_BESIDE);
    driven.frame(&[]);

    assert!(driven.finds("No script open").is_some());
    assert!(driven.editor.panels.viewport.is_shown);
}

#[test]
fn scripts_with_no_room_beside_the_view_are_a_tab_of_it_until_there_is_and_are_kept_beside_it() {
    let Some(mut driven) = Driven::with_a_cart("script-no-room") else {
        return;
    };
    let [narrow, wide] = [(1280, 720), (1920, 1080)].map(|(width, height)| Size { width, height });
    let kept = |driven: &Driven| {
        let dock = driven.editor.dock.as_ref().expect("a dock");
        let kept = driven.editor.panels.where_written.as_it_is_kept(dock);

        written(&kept).expect("a layout")["across"][1]["down"][0]["across"].clone()
    };

    driven.frame_at(&[], narrow, 2.0);
    driven.editor.opens_a_script(CART).expect("a script");

    for _ in 0..3 {
        driven.frame_at(&[], narrow, 2.0);

        assert!(!driven.editor.panels.viewport.is_shown);
        assert!(driven.finds(CLOSES_A_SCRIPT).is_some());
        assert_eq!(kept(&driven).as_array().map(Vec::len), Some(2));
    }

    for _ in 0..3 {
        driven.frame_at(&[], wide, 1.0);
    }

    assert!(driven.editor.panels.viewport.is_shown);
    assert!(driven.finds(CLOSES_A_SCRIPT).is_some());

    driven.frame_at(&[], narrow, 2.0);
    driven.frame_at(&[], narrow, 2.0);
    driven.editor.bench.scripts.closes_all();
    driven.frame_at(&[], narrow, 2.0);
    driven.frame_at(&[], narrow, 2.0);

    assert!(driven.editor.panels.viewport.is_shown);
    assert!(driven.finds(CLOSES_A_SCRIPT).is_none());
}

#[test]
fn a_script_saved_is_written_through_a_rename_and_taken_up_by_the_game_played() {
    let Some(mut driven) = Driven::with_a_cart("script-saves") else {
        return;
    };

    let path = driven.folder.join(CART);
    let before = fs::metadata(&path).expect("a script").ino();

    driven.editor.opens_a_script(CART).expect("a script");
    driven.press(Key::F5);

    assert!(driven.editor.bench.plays);
    assert!(driven.waits_until(|driven| driven.cart_is_at() == Some(1.0)));

    driven.writes_in_the_script("1.0", "2.0");

    assert_eq!(
        driven.editor.bench.scripts.unsaved(),
        slice::from_ref(&path)
    );

    driven.press_with_control(Key::KeyS);

    let written = fs::read_to_string(&path).expect("a script");
    let after = fs::metadata(&path).expect("a script").ino();
    let beside: Vec<_> = fs::read_dir(driven.folder.join("scripts"))
        .expect("a folder")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();

    assert_eq!(written, GOES.replace("1.0", "2.0"));
    assert_ne!(before, after);
    assert_eq!(beside, ["cart.rhai"]);
    assert!(driven.editor.bench.scripts.unsaved().is_empty());
    assert!(
        driven
            .editor
            .bench
            .document
            .as_ref()
            .is_some_and(|document| !document.is_unsaved())
    );
    assert!(driven.waits_until(|driven| driven.cart_is_at() == Some(2.0)));
}

#[test]
fn what_the_game_finds_wrong_is_shown_on_its_line_in_the_file_it_is_written_in_until_that_is_saved()
{
    let Some(mut driven) = Driven::with_a_cart("script-game-faults") else {
        return;
    };

    let helps = "let kept = 1;\n\nfn turns(by) {\n    let most = by / 0;\n}\n";
    let goes =
        "use \"scripts/helps.rhai\";\nlet speed = 1.0;\nfn each_frame(seconds) { turns(3); }\n";

    fs::write(driven.folder.join("scripts/helps.rhai"), helps).expect("a script");
    fs::write(driven.folder.join(CART), goes).expect("a script");
    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);

    assert!(driven.waits_until(|driven| driven.editor.bench.scripts.reached.functions.len() == 1));

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");
    let called = tab.text.find("turns").expect("a call");

    tab.selects = Some(called..called);
    driven.frame(&[]);
    driven.frame(&[]);
    driven.press(Key::F12);
    driven.frame(&[]);
    driven.frame(&[]);

    let front = driven.editor.bench.scripts.front().expect("a script");

    assert!(front.path.ends_with("scripts/helps.rhai"));

    let flaws = |driven: &Driven, file: &str| {
        let scripts = &driven.editor.bench.scripts;
        let tab = scripts.of(&driven.folder.join(file)).expect("it is open");

        tab.flaws(&[])
            .into_iter()
            .map(|flaw| (tab.text[flaw.span].to_owned(), flaw.at.line, flaw.says))
            .collect::<Vec<_>>()
    };
    let says = "Division by zero: 3 / 0, in each_frame of cart".to_owned();

    driven.press(Key::F5);

    assert!(driven.waits_until(|driven| !flaws(driven, "scripts/helps.rhai").is_empty()));
    assert_eq!(
        flaws(&driven, "scripts/helps.rhai"),
        [("/".to_owned(), 4, says.clone())]
    );
    assert!(flaws(&driven, CART).is_empty());

    driven.frame(&[]);

    assert!(driven.finds(&says).is_some());

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");
    let before = tab.text.clone();

    tab.text.insert_str(0, "// turns\n");
    tab.changed_from(before, 0, 0.0, true);
    driven.press(Key::F5);

    assert!(!driven.editor.bench.plays);
    assert_eq!(
        flaws(&driven, "scripts/helps.rhai"),
        [("/".to_owned(), 5, says.clone())]
    );

    driven.press(Key::F5);

    assert!(driven.editor.bench.plays);
    assert!(driven.waits_until(|driven| !flaws(driven, "scripts/helps.rhai").is_empty()));

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");
    let before = tab.text.clone();

    tab.text = before.replace("by / 0", "by / 0 + 1");
    tab.changed_from(before, 0, 0.0, true);
    driven.editor.bench.asks.push(Ask::SaveScript);
    driven.frame(&[]);

    assert!(flaws(&driven, "scripts/helps.rhai").is_empty());
    assert!(driven.waits_until(|driven| !flaws(driven, "scripts/helps.rhai").is_empty()));

    let tab = driven.editor.bench.scripts.front_mut().expect("a script");
    let before = tab.text.clone();

    tab.text = before.replace("by / 0 + 1", "by / 2");
    tab.changed_from(before, 0, 0.0, true);
    driven.editor.bench.asks.push(Ask::SaveScript);

    for _ in 0..40 {
        driven.frame(&[]);
        thread::sleep(BETWEEN_FRAMES);
    }

    assert!(flaws(&driven, "scripts/helps.rhai").is_empty());
}

#[test]
fn work_unsaved_in_a_script_is_asked_about_before_it_is_closed_or_left() {
    let Some(mut driven) = Driven::with_a_cart("script-unsaved") else {
        return;
    };

    let path = driven.folder.join(CART);

    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.writes_in_the_script("1.0", "3.0");
    driven.click_on(CLOSES_A_SCRIPT);

    assert!(matches!(
        &driven.editor.dialog,
        Some(Dialog::ScriptsUnsaved { files, .. }) if *files == [path.clone()]
    ));

    driven.press(Key::Escape);

    assert!(driven.editor.dialog.is_none());
    assert_eq!(driven.opened_scripts(), slice::from_ref(&path));

    driven.editor.is_asked_to_leave();
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(matches!(
        driven.editor.dialog,
        Some(Dialog::ScriptsUnsaved { .. })
    ));

    driven.click_on("Discard");
    driven.frame(&[]);

    assert!(driven.editor.leaves());
    assert_eq!(fs::read_to_string(&path).expect("a script"), GOES);
}

#[test]
fn nothing_said_in_the_scripts_pane_is_cut_short_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::with_a_cart("script-cut-short") else {
        return;
    };

    driven.editor.choose("view").expect("a view");
    driven.editor.opens_a_script(CART).expect("a script");
    driven.frame(&[]);
    driven.click_on(THE_REFERENCE);

    assert!(driven.editor.bench.scripts.shows_the_reference);

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            driven.finds("cart.rhai").is_some(),
            "{:?} at {size:?} times {scale}",
            driven.said()
        );
        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}
