use bevy_ecs::hierarchy::ChildOf;
use glam::DVec3;
use laurus_scene::{Known, Lamp, Model, Name, Order, Place, Value, Whole, Wind};
use laurus_script::{Error, Said, Script, Scripts, Where};

use crate::stood::{Stood, id};

const COUNTS: &str = "
let frames = 0;
let speed = 2.0;

fn begins() {
    me.place.at = vec(0, 1, 0);
}

fn each_frame(seconds) {
    frames += 1;
    me.place.at += vec(speed * seconds, 0, 0);
    me.name = `frame ${frames}`;
}
";

#[test]
fn a_script_moves_what_it_is_on_and_keeps_what_it_counts() {
    let (mut stood, one) = Stood::with(COUNTS);

    stood.frames(10);
    stood.nothing_went_wrong();

    assert!(stood.at(one).distance(DVec3::new(2.0, 1.0, 0.0)) < 1e-9);
    assert_eq!(
        stood.world.get::<Name>(one),
        Some(&Name("frame 10".to_owned()))
    );
}

#[test]
fn what_a_scene_says_of_a_variable_comes_before_what_the_script_does() {
    let mut stood = Stood::default();

    stood.write("a.rhai", COUNTS);

    let usual = stood.put("usual", "a.rhai", &[]);
    let fast = stood.put("fast", "a.rhai", &[("speed", Value::Number(20.0))]);
    let unknown = stood.put("unknown", "a.rhai", &[("sped", Value::Number(20.0))]);
    let another_kind = stood.put("other", "a.rhai", &[("speed", Value::Flag(true))]);

    stood.frames(10);
    stood.nothing_went_wrong();

    assert!((stood.at(usual).x - 2.0).abs() < 1e-9);
    assert!((stood.at(fast).x - 20.0).abs() < 1e-9);
    assert!((stood.at(unknown).x - 2.0).abs() < 1e-9);
    assert!((stood.at(another_kind).x - 2.0).abs() < 1e-9);

    stood
        .world
        .get_mut::<Script>(fast)
        .expect("a script")
        .variables
        .clear();
    stood.frames(10);

    assert!((stood.at(fast).x - 22.0).abs() < 1e-9);
}

#[test]
fn a_script_written_again_goes_on_with_what_it_had_come_to() {
    let (mut stood, one) = Stood::with(COUNTS);

    stood.frames(10);
    stood.write(
        "a.rhai",
        &COUNTS
            .replace("speed = 2.0", "speed = 4.0")
            .replace("`frame", "`picture"),
    );
    stood.frames(10);
    stood.nothing_went_wrong();

    assert!(stood.at(one).distance(DVec3::new(6.0, 1.0, 0.0)) < 1e-9);
    assert_eq!(
        stood.world.get::<Name>(one),
        Some(&Name("picture 20".to_owned()))
    );
}

#[test]
fn a_script_that_is_changed_for_another_begins_anew() {
    let (mut stood, one) = Stood::with(COUNTS);

    stood.write("b.rhai", "fn begins() { me.place.at = vec(0, 9, 0); }");
    stood.frames(1);
    stood.world.get_mut::<Script>(one).expect("a script").file = "b.rhai".to_owned();
    stood.frames(3);

    assert!(stood.at(one).distance(DVec3::new(0.0, 9.0, 0.0)) < 1e-9);

    stood.world.entity_mut(one).remove::<Script>();
    stood.world.get_mut::<Place>(one).expect("placed").at = [0.0; 3];
    stood.frames(3);
    stood.nothing_went_wrong();

    assert_eq!(stood.at(one), DVec3::ZERO);
}

#[test]
fn what_is_inside_something_placed_finds_what_stands_beside_it_first() {
    let mut stood = Stood::default();

    stood.write(
        "a.rhai",
        r#"fn each_frame(seconds) { let lamp = find("lamp"); lamp.place.roll += 1.0; }"#,
    );

    for named in ["lamp", "gate/left/lamp"] {
        stood.world.spawn((id(named), Place::default()));
    }

    for named in ["gate/left", "gate/left/post", "gate/right/post"] {
        stood.put(named, "a.rhai", &[]);
    }

    stood.frames(1);
    stood.nothing_went_wrong();

    let roll = |of: &str| {
        let entity = stood.world.resource::<Known>().entity(&id(of));

        stood
            .world
            .get::<Place>(entity.expect("an entity"))
            .map(|place| place.roll)
    };

    assert_eq!(roll("gate/left/lamp"), Some(2.0));
    assert_eq!(roll("lamp"), Some(1.0));
}

#[test]
fn children_are_given_in_the_order_they_stand_in_the_scene_whenever_they_came() {
    let (mut stood, one) = Stood::with(
        r#"
        fn each_frame(seconds) {
            me.name = "";

            for child in me.children {
                me.name += if child.id == () { "?" } else { child.id };
            }
        }
        "#,
    );

    stood.world.spawn(ChildOf(one));

    for (named, order) in [("c", None), ("a", Some("d")), ("e", None), ("b", None)] {
        let mut child = stood.world.spawn((id(named), ChildOf(one)));

        if let Some(order) = order {
            child.insert(Order(id(order)));
        }
    }

    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(
        stood.world.get::<Name>(one),
        Some(&Name("bcae?".to_owned()))
    );
}

#[test]
fn scripts_make_find_dress_and_remove_entities() {
    let (mut stood, one) = Stood::with(
        r#"
        fn begins() {
            let lamp = make("a-lamp");

            lamp.lamp = #{ lumens: 500, kelvin: 2700 };
            lamp.place = #{ at: vec(0, 2, 0) };
            lamp.parent = me;

            let copy = make();

            copy.lamp = lamp.lamp;
            copy.lamp.lumens = 900.0;
            copy.name = "copy";
            copy.place = me.place;
        }

        fn each_frame(seconds) {
            let lamp = find("a-lamp");

            if lamp == () {
                me.name = `${all_with("lamp").len()} left`;
            } else if stands_at(lamp).y != 2.0 || lamp.parent != me || me.children != [lamp] {
                throw "it does not stand where it was put";
            } else {
                lamp.lamp = ();
                remove(lamp);

                if exists(lamp) {
                    throw "it is still there";
                }
            }
        }
        "#,
    );

    stood.frames(2);
    stood.nothing_went_wrong();

    let mut lamps = stood.world.query::<(&Name, &Lamp)>();

    let (name, lamp) = lamps.single(&stood.world).expect("the copy");

    assert_eq!(name.0, "copy");
    assert!((lamp.lumens - 900.0).abs() < 1e-3);
    assert!((lamp.kelvin - 2700.0).abs() < 1e-3);
    assert_eq!(stood.world.resource::<Known>().entity(&id("a-lamp")), None);
    assert_eq!(
        stood.world.get::<Name>(one),
        Some(&Name("1 left".to_owned()))
    );
}

#[test]
fn entities_tell_each_other_things_now_and_later() {
    let mut stood = Stood::default();

    stood.write(
        "bell.rhai",
        r#"
        fn begins() {
            tell(find("door"), "open", #{ by: 1.5, who: me });
            after(0.35, "close");
        }

        fn told(what, with_it) {
            tell(find("door"), what);
        }
        "#,
    );
    stood.write(
        "door.rhai",
        r#"
        let opened_by = ();

        fn told(what, with_it) {
            if what == "open" {
                me.place.at = vec(with_it.by, 0, 0);
                opened_by = with_it.who;
            }

            if what == "close" {
                me.place.at = vec(0, 0, 0);
                me.name = `closed after ${opened_by.id}`;
            }
        }
        "#,
    );
    stood.put("bell", "bell.rhai", &[]);

    let door = stood.put("door", "door.rhai", &[]);

    stood.frames(2);

    assert!((stood.at(door).x - 1.5).abs() < 1e-9);

    stood.frames(4);
    stood.nothing_went_wrong();

    assert_eq!(stood.at(door), DVec3::ZERO);
    assert_eq!(
        stood.world.get::<Name>(door),
        Some(&Name("closed after bell".to_owned()))
    );
}

#[test]
fn chance_falls_the_same_way_every_time_a_game_is_played() {
    let drawn = || {
        let (mut stood, one) =
            Stood::with("fn each_frame(seconds) { me.place.at.x += random(1, 3); }");

        stood.frames(20);
        stood.nothing_went_wrong();
        stood.at(one).x
    };
    let gone = drawn();

    assert!((25.0..55.0).contains(&gone), "{gone}");
    assert_eq!(gone.to_bits(), drawn().to_bits());
}

#[test]
fn what_a_script_lets_a_scene_say_is_known() {
    let mut scripts = Scripts::default();

    scripts
        .read(
            "a.rhai",
            "const TOP = 3; let speed = 2.0; let is_open = false;",
        )
        .expect("a script");

    assert_eq!(
        scripts.variables("a.rhai"),
        [
            ("speed".to_owned(), Said::Number(2.0)),
            ("is_open".to_owned(), Said::Flag(false))
        ]
    );
}

#[test]
fn what_is_no_script_is_refused_with_where_it_goes_wrong() {
    let mut scripts = Scripts::default();

    let nonsense = scripts.read("a.rhai", "let a = 1;\nlet = 3;").err();
    let another_shape = scripts.read("b.rhai", "fn each_frame() {}").err();
    let too_soon = scripts.read("c.rhai", "let lamp = find(\"lamp\");").err();

    assert!(matches!(
        nonsense,
        Some(Error::NotAScript {
            at: Where { line: 2, .. },
            ..
        })
    ));
    assert_eq!(
        another_shape.map(|error| error.to_string()).as_deref(),
        Some("b.rhai: each_frame takes seconds and is written to take 0")
    );
    assert!(matches!(too_soon, Some(Error::WentWrong { .. })));
}

#[test]
fn a_part_refuses_what_it_does_not_take_and_is_left_as_it_was() {
    let wrong = [
        "me.place.at = true",
        "me.place.height = 3",
        "me.plaice = #{}",
        "me.place = #{ at: \"here\" }",
        "me.lamp = me.place",
        "me.id = \"two\"",
        "me.parent = me",
        "make(\"one\")",
        "make(\"Not An Id\")",
        "stands_at(())",
        "me.model.file = \"a.gltf\"",
    ];

    for line in wrong {
        let (mut stood, one) = Stood::with(&format!("fn begins() {{ {line}; }}"));

        stood.frames(1);

        assert_eq!(stood.faults().len(), 1, "{line}");
        assert_eq!(
            stood.world.get::<Place>(one),
            Some(&Place::default()),
            "{line}"
        );
        assert!(stood.world.get::<Model>(one).is_none(), "{line}");
    }
}

#[test]
fn the_scene_has_parts_even_when_it_began_with_none_and_cannot_be_removed() {
    let (mut stood, one) = Stood::with(
        r#"
        fn begins() {
            let weather = scene();
            weather.wind = #{ speed: 9.0 };
            weather.wind.speed += 3.0;
            try { remove(weather); } catch { me.place.at += vec(1, 0, 0); }
            try { weather.parent = me; } catch { me.place.at += vec(0, 1, 0); }
            try { me.parent = weather; } catch { me.place.at += vec(0, 0, 1); }
        }
    "#,
    );
    let whole = stood.world.spawn(Whole).id();

    stood.frames(1);
    stood.nothing_went_wrong();

    assert_eq!(stood.at(one), DVec3::ONE);
    assert_eq!(stood.world.get::<Wind>(whole).expect("wind").speed, 12.0);
}
