use std::{collections::BTreeSet, time::Duration};

use laurus_platform::{Event, Key, Press, ScreenNamed, Size};
use laurus_render::Area;
use laurus_scene::Scene;
use laurus_script::{Faults, Said, Script, Scripts};

use super::{BoundAnew, settings::AsSet};
use crate::{
    course::Kept,
    game::{Bound, Game},
    preferences::Volumes,
    screen::ScreensToFill,
    settings::{CROUCH, KEEPS_TO_THE_KEYBOARD, ON_SCREEN, Page, VOICE_LANGUAGE},
};

const A_FRAME: Duration = Duration::from_millis(16);
const SOME_SECONDS: Duration = Duration::from_secs(11);
const WORLD_IN: Area = Area::whole(Size {
    width: 1920,
    height: 1080,
});

struct Played(Game);

impl Played {
    fn of(script: &str) -> Self {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", script)
            .expect("a script");
        game.world.spawn(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        game.begin(&Scene::default()).expect("it begins");

        let mut played = Self(game);

        played.frames(1);
        played
    }

    fn frames(&mut self, frames: usize) {
        for _ in 0..frames {
            self.0.advance(A_FRAME);
        }

        let faults = &self.0.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn hears(&mut self, events: &[Event]) {
        self.0.hear(events, WORLD_IN, &|_| None);
        self.frames(1);
    }

    fn taps(&mut self, key: Key) {
        for press in [Press::Pressed, Press::Released] {
            self.hears(&[Event::Key { key, press }]);
        }
    }

    fn kept(&self, name: &str) -> String {
        match self.0.world.resource::<Kept>().0.get(name) {
            Some(Said::Text(text)) => text.clone(),
            Some(said) => format!("{said:?}"),
            None => String::new(),
        }
    }
}

const ON_A_PRESS: &str = r#"
fn begins() {
    asks("go", "KeyG");
}

fn each_frame(seconds) {
    if pressed("go") { does(); }
}
"#;

fn pressing(does: &str) -> Played {
    Played::of(&format!("{ON_A_PRESS}\nfn does() {{ {does} }}"))
}

fn declared() -> BTreeSet<String> {
    Page::ALL
        .into_iter()
        .flat_map(Page::settings)
        .filter(|setting| ![VOICE_LANGUAGE, KEEPS_TO_THE_KEYBOARD, ON_SCREEN].contains(setting))
        .map(|setting| setting.key.to_owned())
        .collect()
}

#[test]
fn every_declared_setting_that_means_something_is_listed_read_and_set() {
    let mut played = pressing(
        r#"
        let listed = [];

        for one in settings() {
            let again = setting(one.id);

            if again.id != one.id || again.title == "" || again.shown == "" { throw one.id; }

            set_setting(one.id, again.value);
            listed.push(one.id);
        }

        keep("listed", listed);
        "#,
    );

    played.taps(Key::KeyG);

    let Some(Said::List(listed)) = played.0.world.resource::<Kept>().0.get("listed").cloned()
    else {
        panic!("what was listed");
    };
    let listed: BTreeSet<String> = listed
        .into_iter()
        .map(|said| match said {
            Said::Text(id) => id,
            other => panic!("{other:?}"),
        })
        .collect();

    assert_eq!(listed, declared());
}

#[test]
fn a_script_reads_the_screens_there_are_and_chooses_one_by_its_name() {
    let there = [
        ScreenNamed::said("Dell", "U2720Q", "DP-1"),
        ScreenNamed::said("", "", "HDMI-A-1"),
    ];

    let mut played = pressing(
        r#"
        let before = setting("screen");

        set_setting("screen", "HDMI-A-1");

        let after = setting("screen");

        keep("said", `${before.value}, ${before.choices}, then ${after.value}`);
        "#,
    );

    played
        .0
        .world
        .resource_mut::<AsSet>()
        .has_the_screens(ScreensToFill::among(&there, None));
    played.taps(Key::KeyG);

    let said = played.kept("said");
    let wished = played
        .0
        .world
        .resource::<AsSet>()
        .wished
        .get("screen")
        .copied();

    assert_eq!(
        said,
        r#"As the desktop chooses, ["As the desktop chooses", "Dell U2720Q", "HDMI-A-1"], then HDMI-A-1"#
    );
    assert_eq!(wished, Some((ON_SCREEN, 2.0)));
}

#[test]
fn a_setting_is_read_as_it_was_just_set_and_a_range_is_held() {
    let mut played = pressing(
        r#"
        set_setting("subtitles", false);
        set_setting("larger_words", "150%");
        set_setting("sensitivity", 100);
        set_setting("music", 0.25);
        keep("subtitles", setting("subtitles").value);
        keep("words", setting("larger_words").shown);
        keep("speed", setting("sensitivity").value);
        keep("music", volume("music"));
        "#,
    );

    played.taps(Key::KeyG);

    let kept = &played.0.world.resource::<Kept>().0;

    assert_eq!(kept["subtitles"], Said::Flag(false));
    assert_eq!(kept["words"], Said::Text("150%".to_owned()));
    assert_eq!(kept["speed"], Said::Number(4.0));
    assert_eq!(kept["music"], Said::Number(0.25));
    assert_eq!(played.0.world.resource::<Volumes>().of("music"), Some(0.25));
}

#[test]
fn what_is_not_a_setting_or_a_choice_of_it_is_refused_naming_the_nearest() {
    let mut played = pressing(
        r#"
        try { set_setting("subtitle", true); } catch (e) { keep("name", `${e}`); }
        try { set_setting("larger_words", "151%"); } catch (e) { keep("choice", `${e}`); }
        try { set_setting("subtitles", 1); } catch (e) { keep("kind", `${e}`); }
        try { setting("colour"); } catch (e) { keep("read", `${e}`); }
        try { set_setting("voice_language", "fr"); } catch (e) { keep("meaningless", `${e}`); }
        "#,
    );

    played.taps(Key::KeyG);

    assert!(played.kept("name").contains("subtitles"));
    assert!(played.kept("choice").contains("150%"));
    assert!(played.kept("kind").contains("value"));
    assert!(played.kept("read").contains("nearest"));
    assert!(!played.kept("meaningless").is_empty());
}

#[test]
fn a_person_playing_with_others_has_the_setting_of_the_first_listed() {
    let mut played = Played::of(
        r#"
        fn begins() { asks_for_players(2); }
        fn each_frame(seconds) {
            keep("listed", settings().filter(|one| one.id == "first_keeps_to_the_keyboard").len());
        }
        "#,
    );

    played.frames(2);

    assert_eq!(played.kept("listed"), format!("{:?}", Said::Count(1)));
}

#[test]
fn nothing_is_set_as_a_scene_loads_or_without_a_press_of_the_last_second() {
    let mut played = Played::of(
        r#"
        fn begins() {
            asks("go", "KeyG");
            try { set_setting("subtitles", false); } catch (e) { keep("loading", `${e}`); }
        }

        fn each_frame(seconds) {
            if pressed("go") { after(2.0, "late"); }
        }

        fn told(what, with_it) {
            if what == "late" {
                try { set_setting("subtitles", false); } catch (e) { keep("late", `${e}`); }
            }
        }
        "#,
    );

    assert!(played.kept("loading").contains("press"));

    played.taps(Key::KeyG);
    played.frames(200);

    assert!(played.kept("late").contains("press"));
}

const BINDING: &str = r#"
fn begins() {
    asks("go", "KeyG");
    asks("jump", "KeyJ, PadSouth");
    asks("duck", "KeyC");
}

fn each_frame(seconds) {
    if pressed("go") { bind("scripted/jump"); }
    if pressed("take") { settle_clash("take"); }
    if pressed("share") { settle_clash("share"); }
    if pressed("leave") { settle_clash("leave"); }
    if pressed("stop") { give_up_binding(); }
    if pressed("back") { restore_actions(); }
}

fn told(what, with_it) {
    keep("told", what);
    keep("id", with_it.id);
    if what == "binding clashes" { keep("others", with_it.others); }
}
"#;

fn binding() -> Played {
    Played::of(BINDING).with_settling_keys()
}

impl Played {
    fn with_settling_keys(mut self) -> Self {
        self.0
            .world
            .resource_mut::<Scripts>()
            .read(
                "keys.rhai",
                r#"fn begins() { asks("take", "KeyT"); asks("share", "KeyS"); asks("leave", "KeyL"); asks("stop", "KeyQ"); asks("back", "KeyB"); }"#,
            )
            .expect("a script");
        self.0.world.spawn(Script {
            file: "keys.rhai".to_owned(),
            ..Script::default()
        });
        self.frames(2);
        self
    }

    fn bound_to(&self, action: &str) -> Vec<String> {
        self.0
            .world
            .resource::<crate::game::Bound>()
            .0
            .bindings()
            .into_iter()
            .filter(|binding| binding.action == action)
            .flat_map(|binding| binding.sources)
            .map(|source| source.to_string())
            .collect()
    }
}

#[test]
fn a_press_listened_for_binds_the_action_in_place_of_what_it_had_of_that_kind() {
    let mut played = binding();

    played.taps(Key::KeyG);
    played.taps(Key::KeyK);
    played.frames(2);

    assert_eq!(played.kept("told"), "bound");
    assert_eq!(played.kept("id"), "scripted/jump");
    assert_eq!(played.bound_to("jump"), ["KeyK", "PadSouth"]);

    played.taps(Key::KeyB);

    assert_eq!(played.bound_to("jump"), ["KeyJ", "PadSouth"]);
}

#[test]
fn listening_ends_by_escape_by_the_settings_key_by_giving_up_by_time_and_with_the_script() {
    let mut played = binding();

    for gives_up in [Key::Escape, Key::F10] {
        played.taps(Key::KeyG);
        played.taps(gives_up);
        played.frames(2);

        assert_eq!(played.kept("told"), "binding given up", "{gives_up}");
        assert_eq!(played.bound_to("jump"), ["KeyJ", "PadSouth"]);
    }

    played.taps(Key::KeyG);
    played.hears(&[Event::Focused(false)]);
    played.frames(2);
    played.taps(Key::KeyK);

    assert_eq!(played.bound_to("jump"), ["KeyJ", "PadSouth"]);

    played.taps(Key::KeyG);
    played.0.advance(SOME_SECONDS);
    played.frames(2);
    played.taps(Key::KeyK);

    assert_eq!(played.bound_to("jump"), ["KeyJ", "PadSouth"]);

    played.taps(Key::KeyG);

    let asker = played
        .0
        .world
        .query::<(bevy_ecs::entity::Entity, &Script)>()
        .iter(&played.0.world)
        .find(|(_, script)| script.file == "a.rhai")
        .map(|(entity, _)| entity)
        .expect("the asker");

    played.0.world.entity_mut(asker).despawn();
    played.frames(2);
    played.taps(Key::KeyK);

    assert_eq!(played.bound_to("jump"), ["KeyJ", "PadSouth"]);
}

#[test]
fn a_clash_waits_to_be_taken_shared_or_left() {
    for (settles, jump, duck) in [
        (Key::KeyT, "KeyC", ""),
        (Key::KeyS, "KeyC", "KeyC"),
        (Key::KeyL, "KeyJ", "KeyC"),
    ] {
        let mut played = binding();

        played.taps(Key::KeyG);
        played.taps(Key::KeyC);
        played.frames(2);

        assert_eq!(played.kept("told"), "binding clashes");
        assert!(played.kept("others").contains("scripted/duck"));
        assert_eq!(played.bound_to("jump"), ["KeyJ", "PadSouth"]);

        played.taps(settles);
        played.frames(2);

        assert_eq!(played.bound_to("jump")[0], jump, "{settles}");
        assert_eq!(played.bound_to("duck").join(","), duck, "{settles}");
    }
}

#[test]
fn the_actions_are_listed_with_what_binds_them_and_what_they_clash_with() {
    let mut played = Played::of(
        r#"
        fn begins() { asks("jump", "KeyJ, PadSouth"); asks("duck", "KeyJ"); }
        fn each_frame(seconds) {
            for one in actions() {
                if one.id == "scripted/jump" {
                    keep("keys", one.keyboard);
                    keep("pad", one.pad);
                    keep("held", one.held);
                    keep("clashes", one.clashes);
                }
            }
        }
        "#,
    );

    played.frames(2);

    assert_eq!(played.kept("keys"), "J");
    assert!(!played.kept("pad").is_empty());
    assert_eq!(played.kept("held"), "hold");
    assert!(played.kept("clashes").contains("scripted/duck"));
}

#[test]
fn an_action_is_set_to_pressed_once_and_back_and_behaves_so() {
    let mut played = Played::of(
        r#"
        fn begins() {
            asks("go", "KeyG");
            asks("back", "KeyB");
            asks("jump", "KeyJ");
        }

        fn held_of(id) {
            for one in actions() {
                if one.id == id { return one.held; }
            }
        }

        fn each_frame(seconds) {
            if pressed("go") {
                hold_action("scripted/jump", "once");
                keep("once", held_of("scripted/jump"));
            }

            if pressed("back") {
                hold_action("scripted/jump", "hold");
                keep("back", held_of("scripted/jump"));
            }

            keep("held", held("jump"));
        }
        "#,
    );

    played.taps(Key::KeyG);

    assert_eq!(played.kept("once"), "once");

    played.taps(Key::KeyJ);
    played.frames(1);

    assert_eq!(played.kept("held"), format!("{:?}", Said::Flag(true)));

    played.taps(Key::KeyJ);
    played.frames(1);

    assert_eq!(played.kept("held"), format!("{:?}", Said::Flag(false)));

    played.taps(Key::KeyB);

    assert_eq!(played.kept("back"), "hold");

    played.taps(Key::KeyJ);
    played.frames(1);

    assert_eq!(played.kept("held"), format!("{:?}", Said::Flag(false)));
}

#[test]
fn crouching_sets_the_crouch_setting_as_set_setting_does() {
    let mut played = Played::of(
        r#"
        fn begins() {
            asks("go", "KeyG");
            asks("back", "KeyB");
        }

        fn held_of(id) {
            for one in actions() {
                if one.id == id { return one.held; }
            }
        }

        fn each_frame(seconds) {
            if pressed("go") {
                hold_action("on-foot/crouch", "once");
                keep("setting_once", setting("crouch").value);
                keep("action_once", held_of("on-foot/crouch"));
            }

            if pressed("back") {
                hold_action("on-foot/crouch", "hold");
                keep("setting_hold", setting("crouch").value);
                keep("action_hold", held_of("on-foot/crouch"));
            }
        }
        "#,
    );

    played.taps(Key::KeyG);

    assert_eq!(played.kept("setting_once"), "Press once");
    assert_eq!(played.kept("action_once"), "once");
    assert_eq!(
        played
            .0
            .world
            .resource::<AsSet>()
            .wished
            .get("crouch")
            .copied(),
        Some((CROUCH, 1.0))
    );
    assert!(!played.0.world.resource::<BoundAnew>().0);

    played.taps(Key::KeyB);

    assert_eq!(played.kept("setting_hold"), "Hold");
    assert_eq!(played.kept("action_hold"), "hold");
    assert_eq!(
        played
            .0
            .world
            .resource::<AsSet>()
            .wished
            .get("crouch")
            .copied(),
        Some((CROUCH, 0.0))
    );
}

#[test]
fn hold_action_refuses_without_a_press_unknown_binding_unknown_way_and_unchangeable_action() {
    let mut played = Played::of(
        r#"
        fn begins() {
            asks("go", "KeyG");
            asks("jump", "KeyJ");
            try { hold_action("scripted/jump", "once"); } catch (e) { keep("loading", `${e}`); }
        }

        fn each_frame(seconds) {
            if pressed("go") {
                try { hold_action("scripted/jum", "once"); } catch (e) { keep("missing", `${e}`); }
                try { hold_action("scripted/jump", "toggle"); } catch (e) { keep("way", `${e}`); }
                try { hold_action("interface/choose", "once"); } catch (e) { keep("unchangeable", `${e}`); }
                after(2.0, "late");
            }
        }

        fn told(what, with_it) {
            if what == "late" {
                try { hold_action("scripted/jump", "once"); } catch (e) { keep("late", `${e}`); }
            }
        }
        "#,
    );

    assert!(played.kept("loading").contains("press"));

    played.taps(Key::KeyG);

    assert!(played.kept("missing").contains("scripted/jump"));
    assert!(played.kept("way").contains("hold"));
    assert!(played.kept("way").contains("once"));
    assert!(played.kept("unchangeable").contains("interface/choose"));

    played.frames(200);

    assert!(played.kept("late").contains("press"));
}

#[test]
fn a_pressed_once_choice_is_written_to_press_once_and_read_back() {
    let read_held = |changes: &str| {
        let mut again = Played::of(
            r#"
            fn begins() { asks("jump", "KeyJ"); }
            fn each_frame(seconds) {
                for one in actions() {
                    if one.id == "scripted/jump" { keep("held", one.held); }
                }
            }
            "#,
        );

        again
            .0
            .world
            .resource_mut::<Bound>()
            .0
            .bind_as_written(changes)
            .expect("kept bindings");
        again.frames(1);

        again.kept("held")
    };

    let mut played = Played::of(
        r#"
        fn begins() {
            asks("go", "KeyG");
            asks("back", "KeyB");
            asks("jump", "KeyJ");
        }

        fn each_frame(seconds) {
            if pressed("go") { hold_action("scripted/jump", "once"); }
            if pressed("back") { hold_action("scripted/jump", "hold"); }
        }
        "#,
    );

    played.taps(Key::KeyG);

    let bound_anew = played.0.world.resource::<BoundAnew>().0;
    let changes = played.0.world.resource::<Bound>().0.changes();
    let written = played.0.world.resource::<Bound>().0.written();

    assert!(bound_anew);
    assert!(changes.contains("[press-once]"));
    assert!(changes.contains("jump"));
    assert!(written.contains("[press-once]"));
    assert_eq!(read_held(&changes), "once");

    played.taps(Key::KeyB);

    let cleared = played.0.world.resource::<Bound>().0.changes();

    assert!(!cleared.contains("press-once"));
    assert_eq!(read_held(&cleared), "hold");
}
