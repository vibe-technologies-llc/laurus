use super::{CalledAnew, MOST_CALLED_ANEW};
use crate::{Error, Id, Merge, Registry, Scene};

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn pairs(text: &str) -> Vec<[Id; 2]> {
    text.split_whitespace()
        .map(|pair| {
            let (from, to) = pair.split_once('>').expect("two ids");

            [id(from), id(to)]
        })
        .collect()
}

fn called(text: &str) -> CalledAnew {
    CalledAnew(pairs(text))
}

fn now(text: &str, name: &str) -> Option<String> {
    called(text).becomes().get(&id(name)).map_or_else(
        || Some(name.to_owned()),
        |now| now.as_ref().map(Id::to_string),
    )
}

#[test]
fn what_entities_were_called_is_a_line_each_in_the_text_of_a_scene_and_nothing_where_none_was() {
    let registry = Registry::default();
    let text = "laurus = \"scene\"
version = 1
called_anew = [
    [\"lamp\", \"lantern\"],
    [\"lantern\", \"porch-lantern\"],
]

[entities.porch-lantern]
";

    let scene = Scene::read(text, &registry).expect("a scene");
    let without = Scene::read("laurus = \"scene\"\nversion = 1\n", &registry).expect("a scene");

    assert_eq!(
        scene.called_anew,
        called("lamp>lantern lantern>porch-lantern")
    );
    assert_eq!(scene.written(&registry), text);
    assert_eq!(without.called_anew, CalledAnew::default());
    assert_eq!(
        without.written(&registry),
        "laurus = \"scene\"\nversion = 1\n"
    );
}

#[test]
fn what_is_no_pair_of_ids_one_of_them_the_scenes_own_is_refused_by_its_number() {
    let read = |said: &str| {
        Scene::read(
            &format!("laurus = \"scene\"\nversion = 1\ncalled_anew = {said}\n"),
            &Registry::default(),
        )
        .map(|scene| scene.called_anew)
    };
    let refused_at = |said: &str| match read(said) {
        Err(Error::NotCalledAnew { number }) => Some(number),
        _ => None,
    };
    let many = |count: usize| format!("[{}]", "[\"a\", \"b\"], ".repeat(count));

    assert_eq!(refused_at("4"), Some(1));
    assert_eq!(refused_at("[[\"a\", \"b\"], [\"a\"]]"), Some(2));
    assert_eq!(refused_at("[[\"a\", \"b\", \"c\"]]"), Some(1));
    assert_eq!(refused_at("[[\"a\", \"A lamp\"]]"), Some(1));
    assert_eq!(refused_at("[[\"a\", \"a\"]]"), Some(1));
    assert_eq!(refused_at("[[\"hut/lamp\", \"hut/lantern\"]]"), Some(1));
    assert_eq!(
        read("[[\"hut/lamp\", \"hut-lamp\"], [\"lamp\", \"hut/lamp\"]]").ok(),
        Some(called("hut/lamp>hut-lamp lamp>hut/lamp"))
    );
    assert!(read(&many(MOST_CALLED_ANEW)).is_ok());
    assert!(matches!(
        read(&many(MOST_CALLED_ANEW + 1)),
        Err(Error::TooManyCalledAnew { .. })
    ));
}

#[test]
fn a_name_becomes_what_it_was_called_last_however_often_it_changed_and_no_ring_goes_on() {
    let twice = "lamp>lantern lantern>porch";
    let back = "lamp>lantern lantern>lamp";
    let swapped = "door>aside gate>door aside>gate";
    let ring = "a>b b>c c>a";

    assert_eq!(now(twice, "lamp").as_deref(), Some("porch"));
    assert_eq!(now(twice, "lantern"), None);
    assert_eq!(now(twice, "porch"), None);
    assert_eq!(now(twice, "other").as_deref(), Some("other"));
    assert_eq!(now(back, "lamp").as_deref(), Some("lamp"));
    assert_eq!(now(back, "lantern"), None);
    assert_eq!(now(swapped, "door").as_deref(), Some("gate"));
    assert_eq!(now(swapped, "gate").as_deref(), Some("door"));
    assert_eq!(now(ring, "a").as_deref(), Some("a"));
}

#[test]
fn what_came_since_is_told_from_what_was_known_and_never_guessed_at() {
    let since = |all: &str, known: &str| called(all).since(&called(known));

    assert_eq!(since("a>b c>d", ""), Some(called("a>b c>d")));
    assert_eq!(since("a>b c>d", "a>b"), Some(called("c>d")));
    assert_eq!(since("a>b c>d", "a>b c>d"), Some(called("")));
    assert_eq!(since("a>b b>a a>b", "a>b"), Some(called("b>a a>b")));
    assert_eq!(since("a>b c>d", "c>d"), Some(called("a>b")));
    assert_eq!(since("c>d", "a>b"), Some(called("c>d")));
    assert_eq!(since("", "a>b"), Some(called("")));

    assert_eq!(since("a>c", "a>b"), None);
    assert_eq!(since("a>b b>c", "b>c"), None);
    assert_eq!(since("b>c", "a>b"), None);
}

#[test]
fn only_one_that_was_there_before_is_said_to_have_been_called_otherwise() {
    let after = |begun: &str, called_since: &str| {
        called(begun).and_since(&pairs(called_since), |id| {
            ["lamp", "door", "gate"].contains(&id.as_str())
        })
    };

    assert_eq!(after("a>b", "lamp>lantern"), called("a>b lamp>lantern"));
    assert_eq!(after("", "new>newer newer>newest"), called(""));
    assert_eq!(after("", "lamp>one one>two"), called("lamp>one one>two"));
    assert_eq!(after("", "lamp>lantern lamp>bulb"), called("lamp>lantern"));
    assert_eq!(
        after("", "door>aside gate>door aside>gate"),
        called("door>aside gate>door aside>gate")
    );
}

#[test]
fn a_name_that_left_a_prefab_or_went_into_one_is_followed_with_all_inside_it() {
    let across = |text: &str, name: &str| {
        called(text)
            .takes_across(&id(name))
            .map(|now| now.map(|now| now.to_string()))
    };
    let to = |name: &str| Some(Some(name.to_owned()));
    let parted = "hut>shed shed/lamp>shed-lamp shed-lamp>light";

    assert_eq!(across(parted, "hut/lamp"), to("light"));
    assert_eq!(across(parted, "hut/lamp/bulb"), to("light/bulb"));
    assert_eq!(across(parted, "shed/lamp"), None);
    assert_eq!(across(parted, "hut/door"), None);
    assert_eq!(across(parted, "hut"), None);
    assert_eq!(across("lamp>hut/lamp", "lamp"), to("hut/lamp"));
    assert_eq!(across("lamp>hut/lamp hut>shed", "lamp"), to("shed/lamp"));
    assert_eq!(across("hut/a>hut-a b>hut-a", "hut/a"), Some(None));
}

#[test]
fn what_left_a_prefab_called_anew_since_is_said_and_what_was_never_there_is_not() {
    let after = |called_since: &str| {
        called("").and_since(&pairs(called_since), |id| {
            ["hut", "hut/lamp"].contains(&id.as_str())
        })
    };

    assert_eq!(
        after("hut>shed shed/lamp>shed-lamp"),
        called("hut>shed shed/lamp>shed-lamp")
    );
    assert_eq!(after("new/lamp>new-lamp"), called(""));
    assert_eq!(after("hut/bell>hut-bell"), called(""));
    assert_eq!(
        called("hut>shed shed/a>shed-a").since(&called("shed/a>shed-a")),
        None
    );
}

#[test]
fn past_as_many_as_a_scene_may_hold_the_first_are_let_go() {
    let full = called(&"a>b ".repeat(MOST_CALLED_ANEW));

    let after = full.and_since(&pairs("lamp>lantern"), |_| true);

    assert_eq!(after.0.len(), MOST_CALLED_ANEW);
    assert_eq!(after.0.last(), Some(&[id("lamp"), id("lantern")]));
    assert!(CalledAnew::read(&after.written()).is_ok_and(|read| read == after));
}

#[test]
fn two_who_each_called_something_anew_keep_what_both_did_once_their_scenes_are_merged() {
    let registry = Registry::default();
    let scene = |entities: [&str; 2], called_so: &str| Scene {
        called_anew: called(called_so),
        entities: entities
            .map(|text| (id(text), crate::Written::default()))
            .into(),
        ..Scene::default()
    };

    let merge = Merge::of(
        &scene(["door", "lamp"], "a>b"),
        &scene(["door", "lantern"], "a>b lamp>lantern"),
        &scene(["gate", "lamp"], "a>b door>gate"),
        &registry,
    )
    .expect("a merge");
    let settled = merge.settled(&[], &registry).expect("a scene");

    assert_eq!(
        settled.scene.called_anew,
        called("a>b lamp>lantern door>gate")
    );
    assert_eq!(
        CalledAnew::merged(&called("a>b"), &called("a>b c>d"), &called("a>b c>d")),
        called("a>b c>d")
    );
    assert_eq!(
        CalledAnew::merged(&called("a>b"), &called(""), &called("a>b c>d")),
        called("c>d")
    );
}
