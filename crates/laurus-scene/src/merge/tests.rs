use bevy_ecs::component::Component;
use toml::{Table, Value};

use super::{Conflict, Merge, Over, Settled, Stand, Whose};
use crate::{
    error::Error,
    id::Id,
    part::{Part, Wrong},
    parts::{Fog, Lamp, Place},
    registry::Registry,
    scene::Scene,
    value::{Field, Step, Value as Held},
};

const MOST_IN_A_BASKET: usize = 2;

#[derive(Clone, Debug, Default, PartialEq, Component)]
struct Basket {
    held: Vec<(String, Held)>,
}

impl Part for Basket {
    const NAME: &'static str = "basket";
    const SAYS: &'static str = "A basket, for the tests of what two sides cannot both have.";
    const FIELDS: &'static [Field] = &[];
    const STEPS: &'static [Step] = &[];

    fn get(&self, _: &str) -> Option<Held> {
        None
    }

    fn set(&mut self, field: &str, value: &Held) -> Result<(), Wrong> {
        if self.held.len() == MOST_IN_A_BASKET {
            return Err(Wrong::NoSuchField {
                field: field.to_owned(),
            });
        }

        self.held.push((field.to_owned(), value.clone()));

        Ok(())
    }

    fn written(&self) -> Table {
        self.held
            .iter()
            .filter_map(|(field, value)| Some((field.clone(), value.written()?)))
            .collect()
    }
}

crate::part! {
    "gauge" => Gauge says "A gauge, for the tests of what an older game wrote." {
        level: f32 = 1.0, crate::Kind::number(0.0, 10.0, ""), "How high it stands.";
        limit: f32 = 5.0, crate::Kind::number(0.0, 10.0, ""), "How high it may stand.";
    },
    steps: &[|mut table| {
        if let Some(high) = table.remove("high") {
            table.insert("level".to_owned(), high);
        }

        table
    }]
}

fn registry() -> Registry {
    Registry::default().with::<Basket>().with::<Gauge>()
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn read(body: &str) -> Scene {
    let text = format!("laurus = \"scene\"\nversion = 1\n{body}");

    Scene::read(&text, &registry()).unwrap_or_else(|error| panic!("{error:?} in {body}"))
}

fn merge(base: &str, ours: &str, theirs: &str) -> Merge {
    Merge::of(&read(base), &read(ours), &read(theirs), &registry()).expect("a merge")
}

fn settled(merge: &Merge, answers: &[Whose]) -> Settled {
    merge.settled(answers, &registry()).expect("a scene")
}

fn all(merge: &Merge, whose: Whose) -> Scene {
    settled(merge, &vec![whose; merge.conflicts.len()]).scene
}

fn asked(merge: &Merge) -> Vec<(String, String)> {
    merge
        .conflicts
        .iter()
        .map(|conflict| {
            let entity = conflict.entity.as_ref().map(Id::to_string);
            let over = match &conflict.over {
                Over::Entity => "entity".to_owned(),
                Over::Ring => "ring".to_owned(),
                Over::Name => "name".to_owned(),
                Over::Parent => "parent".to_owned(),
                Over::Order => "order".to_owned(),
                Over::From => "from".to_owned(),
                Over::Part(part) => part.clone(),
                Over::Field { part, field } => format!("{part}.{field}"),
            };

            (entity.unwrap_or_default(), over)
        })
        .collect()
}

struct Case {
    says: &'static str,
    base: &'static str,
    ours: &'static str,
    theirs: &'static str,
    asks: &'static [(&'static str, &'static str)],
    with_ours: &'static str,
    with_theirs: &'static str,
}

const CASES: &[Case] = &[
    Case {
        says: "different entities changed on each side",
        base: "[entities.a]\nlamp.lumens = 1.0\n[entities.b]\nlamp.lumens = 1.0\n[entities.c]",
        ours: "[entities.a]\nlamp.lumens = 2.0\n[entities.b]\nlamp.lumens = 1.0\n[entities.c]\n[entities.d]",
        theirs: "[entities.a]\nlamp.lumens = 1.0\n[entities.b]\nlamp.lumens = 3.0\n[entities.e]",
        asks: &[],
        with_ours: "[entities.a]\nlamp.lumens = 2.0\n[entities.b]\nlamp.lumens = 3.0\n[entities.d]\n[entities.e]",
        with_theirs: "[entities.a]\nlamp.lumens = 2.0\n[entities.b]\nlamp.lumens = 3.0\n[entities.d]\n[entities.e]",
    },
    Case {
        says: "different fields of one entity changed on each side",
        base: "[entities.a]\nplace.at = [1, 0, 0]\nlamp = { lumens = 1, kelvin = 2000 }",
        ours: "[entities.a]\nplace.at = [1, 0, 0]\nlamp = { lumens = 5, kelvin = 2000 }",
        theirs: "[entities.a]\nname = \"The lamp\"\nplace = { at = [1, 0, 0], bearing = 9 }\nlamp = { lumens = 1.0 }",
        asks: &[],
        with_ours: "[entities.a]\nname = \"The lamp\"\nplace = { at = [1.0, 0.0, 0.0], bearing = 9.0 }\nlamp.lumens = 5.0",
        with_theirs: "[entities.a]\nname = \"The lamp\"\nplace = { at = [1.0, 0.0, 0.0], bearing = 9.0 }\nlamp.lumens = 5.0",
    },
    Case {
        says: "one entity moved on both sides, to two places",
        base: "[entities.a]\nplace.at = [1, 0, 0]\nlamp = {}",
        ours: "[entities.a]\nplace.at = [2, 0, 0]\nlamp = {}",
        theirs: "[entities.a]\nplace.at = [3, 0, 0]\nlamp.lumens = 7",
        asks: &[("a", "place.at")],
        with_ours: "[entities.a]\nplace.at = [2.0, 0.0, 0.0]\nlamp.lumens = 7.0",
        with_theirs: "[entities.a]\nplace.at = [3.0, 0.0, 0.0]\nlamp.lumens = 7.0",
    },
    Case {
        says: "the same change, written by hand on one side and by the editor on the other",
        base: "[entities.a]\nplace.at = [1, 0, 0]",
        ours: "[entities.a]\nplace = { at = [2, 0, 0], bearing = 0 }",
        theirs: "[entities.a]\nplace.at = [2.0, 0.0, 0.0]",
        asks: &[],
        with_ours: "[entities.a]\nplace.at = [2.0, 0.0, 0.0]",
        with_theirs: "[entities.a]\nplace.at = [2.0, 0.0, 0.0]",
    },
    Case {
        says: "a name, a parent and a prefab changed on both sides",
        base: "[entities.a]\nname = \"A\"\nfrom = \"one.toml\"\n[entities.b]\n[entities.c]",
        ours: "[entities.a]\nname = \"B\"\nfrom = \"two.toml\"\nparent = \"b\"\n[entities.b]\n[entities.c]",
        theirs: "[entities.a]\nfrom = \"three.toml\"\nparent = \"c\"\n[entities.b]\n[entities.c]",
        asks: &[("a", "name"), ("a", "parent"), ("a", "from")],
        with_ours: "[entities.a]\nname = \"B\"\nfrom = \"two.toml\"\nparent = \"b\"\n[entities.b]\n[entities.c]",
        with_theirs: "[entities.a]\nfrom = \"three.toml\"\nparent = \"c\"\n[entities.b]\n[entities.c]",
    },
    Case {
        says: "siblings added to one list on both sides, two of them at one place",
        base: "[entities.a]\n[entities.m]\norder = \"b\"\n[entities.z]",
        ours: "[entities.a]\n[entities.m]\norder = \"b\"\n[entities.x]\norder = \"c\"\n[entities.z]",
        theirs: "[entities.a]\n[entities.k]\norder = \"c\"\n[entities.m]\norder = \"b\"\n[entities.w]\n[entities.z]",
        asks: &[],
        with_ours: "[entities.a]\n[entities.k]\norder = \"c\"\n[entities.m]\norder = \"b\"\n[entities.w]\n[entities.x]\norder = \"c\"\n[entities.z]",
        with_theirs: "[entities.a]\n[entities.k]\norder = \"c\"\n[entities.m]\norder = \"b\"\n[entities.w]\n[entities.x]\norder = \"c\"\n[entities.z]",
    },
    Case {
        says: "a row moved on one side and edited on the other",
        base: "[entities.a]\nlamp.lumens = 1\n[entities.b]",
        ours: "[entities.a]\norder = \"c\"\nlamp.lumens = 1\n[entities.b]",
        theirs: "[entities.a]\nname = \"A\"\nlamp.lumens = 2\n[entities.b]",
        asks: &[],
        with_ours: "[entities.a]\nname = \"A\"\norder = \"c\"\nlamp.lumens = 2.0\n[entities.b]",
        with_theirs: "[entities.a]\nname = \"A\"\norder = \"c\"\nlamp.lumens = 2.0\n[entities.b]",
    },
    Case {
        says: "one row moved to two places",
        base: "[entities.a]\n[entities.b]\n[entities.c]\norder = \"0\"",
        ours: "[entities.a]\norder = \"d\"\n[entities.b]\n[entities.c]\norder = \"1\"",
        theirs: "[entities.a]\norder = \"bb\"\n[entities.b]\n[entities.c]",
        asks: &[("a", "order"), ("c", "order")],
        with_ours: "[entities.a]\norder = \"d\"\n[entities.b]\n[entities.c]\norder = \"1\"",
        with_theirs: "[entities.a]\norder = \"bb\"\n[entities.b]\n[entities.c]",
    },
    Case {
        says: "a row hung elsewhere on one side and moved where it was on the other",
        base: "[entities.a]\n[entities.b]\n[entities.c]",
        ours: "[entities.a]\nparent = \"c\"\norder = \"q\"\n[entities.b]\n[entities.c]",
        theirs: "[entities.a]\norder = \"bb\"\n[entities.b]\n[entities.c]",
        asks: &[],
        with_ours: "[entities.a]\nparent = \"c\"\norder = \"q\"\n[entities.b]\n[entities.c]",
        with_theirs: "[entities.a]\nparent = \"c\"\norder = \"q\"\n[entities.b]\n[entities.c]",
    },
    Case {
        says: "a row hung from two things, each with its place there",
        base: "[entities.a]\n[entities.b]\n[entities.c]",
        ours: "[entities.a]\nparent = \"b\"\norder = \"q\"\n[entities.b]\n[entities.c]",
        theirs: "[entities.a]\nparent = \"c\"\n[entities.b]\n[entities.c]",
        asks: &[("a", "parent")],
        with_ours: "[entities.a]\nparent = \"b\"\norder = \"q\"\n[entities.b]\n[entities.c]",
        with_theirs: "[entities.a]\nparent = \"c\"\n[entities.b]\n[entities.c]",
    },
    Case {
        says: "an entity deleted on one side and changed on the other",
        base: "[entities.a]\nlamp.lumens = 1\n[entities.b]\nlamp.lumens = 1",
        ours: "[entities.b]\nlamp.lumens = 2",
        theirs: "[entities.a]\nlamp.lumens = 2",
        asks: &[("a", "entity"), ("b", "entity")],
        with_ours: "[entities.b]\nlamp.lumens = 2.0",
        with_theirs: "[entities.a]\nlamp.lumens = 2.0",
    },
    Case {
        says: "what hung together deleted on one side and one of it changed on the other",
        base: "[entities.post]\n[entities.hat]\nparent = \"post\"\nlamp.lumens = 1\n[entities.nail]\nparent = \"hat\"",
        ours: "",
        theirs: "[entities.post]\n[entities.hat]\nparent = \"post\"\nlamp.lumens = 2\n[entities.nail]\nparent = \"hat\"",
        asks: &[("post", "entity")],
        with_ours: "",
        with_theirs: "[entities.post]\n[entities.hat]\nparent = \"post\"\nlamp.lumens = 2.0\n[entities.nail]\nparent = \"hat\"",
    },
    Case {
        says: "a parent deleted on one side and hung from on the other",
        base: "[entities.post]\n[entities.wall]\n[entities.coat]\nparent = \"wall\"",
        ours: "[entities.wall]\n[entities.coat]\nparent = \"wall\"",
        theirs: "[entities.post]\n[entities.wall]\n[entities.coat]\nparent = \"post\"\n[entities.hat]\nparent = \"post\"",
        asks: &[("post", "entity")],
        with_ours: "[entities.wall]\n[entities.coat]\nparent = \"wall\"\n[entities.hat]",
        with_theirs: "[entities.post]\n[entities.wall]\n[entities.coat]\nparent = \"post\"\n[entities.hat]\nparent = \"post\"",
    },
    Case {
        says: "an entity deleted on both sides",
        base: "[entities.a]\n[entities.b]",
        ours: "[entities.b]",
        theirs: "[entities.b]",
        asks: &[],
        with_ours: "[entities.b]",
        with_theirs: "[entities.b]",
    },
    Case {
        says: "two entities added under one id",
        base: "",
        ours: "[entities.lamp]\nplace.at = [1, 0, 0]\nlamp = {}",
        theirs: "[entities.lamp]\nplace.at = [2, 0, 0]\nmodel.file = \"lamp.glb\"",
        asks: &[("lamp", "entity")],
        with_ours: "[entities.lamp]\nplace.at = [1.0, 0.0, 0.0]\nlamp = {}",
        with_theirs: "[entities.lamp]\nplace.at = [2.0, 0.0, 0.0]\nmodel.file = \"lamp.glb\"",
    },
    Case {
        says: "one entity added alike on both sides",
        base: "",
        ours: "[entities.lamp]\nfrom = \"lamp.toml\"\n[entities.\"lamp/flame\"]\nlamp.lumens = 5",
        theirs: "[entities.lamp]\nfrom = \"lamp.toml\"\n[entities.\"lamp/flame\"]\nlamp.lumens = 5.0",
        asks: &[],
        with_ours: "[entities.lamp]\nfrom = \"lamp.toml\"\n[entities.\"lamp/flame\"]\nlamp.lumens = 5.0",
        with_theirs: "[entities.lamp]\nfrom = \"lamp.toml\"\n[entities.\"lamp/flame\"]\nlamp.lumens = 5.0",
    },
    Case {
        says: "two entities each hung from the other",
        base: "[entities.a]\n[entities.b]\n[entities.c]",
        ours: "[entities.a]\nparent = \"b\"\n[entities.b]\n[entities.c]",
        theirs: "[entities.a]\n[entities.b]\nparent = \"c\"\n[entities.c]\nparent = \"a\"",
        asks: &[("a", "ring")],
        with_ours: "[entities.a]\nparent = \"b\"\n[entities.b]\n[entities.c]",
        with_theirs: "[entities.a]\n[entities.b]\nparent = \"c\"\n[entities.c]\nparent = \"a\"",
    },
    Case {
        says: "a ring through what a prefab holds",
        base: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.cart]",
        ours: "[entities.gate]\nfrom = \"gate.toml\"\nparent = \"cart\"\n[entities.cart]",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.cart]\nparent = \"gate/hook\"",
        asks: &[("cart", "ring")],
        with_ours: "[entities.gate]\nfrom = \"gate.toml\"\nparent = \"cart\"\n[entities.cart]",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.cart]\nparent = \"gate/hook\"",
    },
    Case {
        says: "a part taken away on one side and changed on the other",
        base: "[entities.a]\nlamp.lumens = 1\nplace = {}",
        ours: "[entities.a]\nplace.bearing = 5",
        theirs: "[entities.a]\nlamp.lumens = 2\nplace = {}",
        asks: &[("a", "lamp")],
        with_ours: "[entities.a]\nplace.bearing = 5.0",
        with_theirs: "[entities.a]\nlamp.lumens = 2.0\nplace.bearing = 5.0",
    },
    Case {
        says: "one part added on both sides with one field in common",
        base: "[entities.a]",
        ours: "[entities.a]\nlamp = { lumens = 1, kelvin = 2000 }",
        theirs: "[entities.a]\nlamp = { lumens = 2 }",
        asks: &[("a", "lamp.lumens")],
        with_ours: "[entities.a]\nlamp = { kelvin = 2000.0, lumens = 1.0 }",
        with_theirs: "[entities.a]\nlamp = { kelvin = 2000.0, lumens = 2.0 }",
    },
    Case {
        says: "a field put back to what it is unsaid and changed",
        base: "[entities.a]\nlamp.lumens = 1",
        ours: "[entities.a]\nlamp = {}",
        theirs: "[entities.a]\nlamp.lumens = 2",
        asks: &[("a", "lamp.lumens")],
        with_ours: "[entities.a]\nlamp = {}",
        with_theirs: "[entities.a]\nlamp.lumens = 2.0",
    },
    Case {
        says: "two halves that make no sense together",
        base: "[entities.a]\nbasket.apple = 1",
        ours: "[entities.a]\nbasket = { apple = 1, pear = 1 }",
        theirs: "[entities.a]\nbasket = { apple = 1, plum = 1 }",
        asks: &[("a", "basket")],
        with_ours: "[entities.a]\nbasket = { apple = 1.0, pear = 1.0 }",
        with_theirs: "[entities.a]\nbasket = { apple = 1.0, plum = 1.0 }",
    },
    Case {
        says: "the parts of the scene as a whole",
        base: "[sky]\nsun_height = 10\n[fog]\nvisibility = 100",
        ours: "[sky]\nsun_height = 20\nlux = 5\n[fog]\nvisibility = 100\n[wind]\nspeed = 3",
        theirs: "[sky]\nsun_height = 30\n[clouds]",
        asks: &[("", "sky.sun_height")],
        with_ours: "[sky]\nlux = 5.0\nsun_height = 20.0\n[wind]\nspeed = 3.0\n[clouds]",
        with_theirs: "[sky]\nlux = 5.0\nsun_height = 30.0\n[wind]\nspeed = 3.0\n[clouds]",
    },
    Case {
        says: "what changes in a prefab, a field said on one side and taken away on the other",
        base: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 1",
        ours: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp = { lumens = 1, kelvin = 1900 }\n[entities.\"gate/hook\"]\nplace.bearing = 0",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nwithout = [\"lamp.kelvin\", \"name\"]\nlamp.lumens = 2",
        asks: &[("gate/flame", "lamp.kelvin")],
        with_ours: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nwithout = [\"name\"]\nlamp = { lumens = 2.0, kelvin = 1900.0 }\n[entities.\"gate/hook\"]\nplace.bearing = 0.0",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nwithout = [\"lamp.kelvin\", \"name\"]\nlamp.lumens = 2.0\n[entities.\"gate/hook\"]\nplace.bearing = 0.0",
    },
    Case {
        says: "a change in a prefab taken back on one side and changed further on the other",
        base: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 1",
        ours: "[entities.gate]\nfrom = \"gate.toml\"",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2",
        asks: &[("gate/flame", "lamp.lumens")],
        with_ours: "[entities.gate]\nfrom = \"gate.toml\"",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2.0",
    },
    Case {
        says: "a part a prefab has taken away on one side and changed on the other",
        base: "[entities.gate]\nfrom = \"gate.toml\"",
        ours: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nwithout = [\"lamp\"]",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2",
        asks: &[("gate/flame", "lamp")],
        with_ours: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nwithout = [\"lamp\"]",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2.0",
    },
    Case {
        says: "what a prefab holds deleted on one side and changed further in on the other",
        base: "[entities.gate]\nfrom = \"gate.toml\"",
        ours: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/arm\"]\ngone = true",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/arm/hand\"]\nlamp.lumens = 2\n[entities.sign]\nparent = \"gate/arm\"",
        asks: &[("gate/arm", "entity")],
        with_ours: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/arm\"]\ngone = true\n[entities.sign]\nparent = \"gate/arm\"",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/arm/hand\"]\nlamp.lumens = 2.0\n[entities.sign]\nparent = \"gate/arm\"",
    },
    Case {
        says: "a prefab deleted on one side and changed within on the other",
        base: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 1",
        ours: "",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2",
        asks: &[("gate", "entity")],
        with_ours: "",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2.0",
    },
    Case {
        says: "an entity no longer a prefab on one side and changed within on the other",
        base: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 1",
        ours: "[entities.gate]\nmodel.file = \"gate.glb\"",
        theirs: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2\n[entities.sign]\nparent = \"gate/hook\"",
        asks: &[("gate", "from")],
        with_ours: "[entities.gate]\nmodel.file = \"gate.glb\"\n[entities.sign]",
        with_theirs: "[entities.gate]\nfrom = \"gate.toml\"\nmodel.file = \"gate.glb\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2.0\n[entities.sign]\nparent = \"gate/hook\"",
    },
    Case {
        says: "a part nothing here knows",
        base: "[entities.a]\nswing = { by = \"the wind\", times = [1, nan], since = 1 }",
        ours: "[entities.a]\nswing = { by = \"a hand\", times = [1, nan], since = 1 }",
        theirs: "[entities.a]\nswing = { by = \"a foot\", times = [1, nan], since = 2 }",
        asks: &[("a", "swing.by")],
        with_ours: "[entities.a]\nswing = { by = \"a hand\", times = [1, nan], since = 2 }",
        with_theirs: "[entities.a]\nswing = { by = \"a foot\", times = [1, nan], since = 2 }",
    },
];

#[test]
fn what_one_side_changed_is_taken_and_what_both_did_is_asked_about() {
    for case in CASES {
        let merge = merge(case.base, case.ours, case.theirs);
        let registry = registry();

        let expected: Vec<(String, String)> = case
            .asks
            .iter()
            .map(|(entity, over)| ((*entity).to_owned(), (*over).to_owned()))
            .collect();

        assert_eq!(asked(&merge), expected, "{}", case.says);

        for (whose, comes_to) in [
            (Whose::Ours, case.with_ours),
            (Whose::Theirs, case.with_theirs),
        ] {
            assert_eq!(
                all(&merge, whose).written(&registry),
                read(comes_to).written(&registry),
                "{} with {whose:?}",
                case.says
            );
        }
    }
}

#[test]
fn a_merge_looked_at_from_the_other_side_asks_the_same_and_comes_to_the_same() {
    let registry = registry();

    for case in CASES {
        let one = merge(case.base, case.ours, case.theirs);
        let other = merge(case.base, case.theirs, case.ours);

        assert_eq!(asked(&one), asked(&other), "{}", case.says);
        assert_eq!(one.alone.len(), other.alone.len(), "{}", case.says);

        for whose in Whose::BOTH {
            assert_eq!(
                all(&one, whose).written(&registry),
                all(&other, whose.other()).written(&registry),
                "{}",
                case.says
            );
        }
    }
}

#[test]
fn a_side_that_changed_nothing_leaves_the_other_as_it_is_and_asks_nothing() {
    let registry = registry();

    for case in CASES {
        for side in [case.ours, case.theirs] {
            let merge = merge(case.base, case.base, side);
            let plain = Merge::of(&read(side), &read(side), &read(side), &registry);
            let plain = all(&plain.expect("a merge"), Whose::Ours);

            assert_eq!(merge.conflicts, [], "{}", case.says);
            assert!(
                merge
                    .alone
                    .iter()
                    .all(|alone| alone.by == Some(Whose::Theirs))
            );
            assert_eq!(
                all(&merge, Whose::Ours).written(&registry),
                plain.written(&registry),
                "{}",
                case.says
            );
        }
    }
}

#[test]
fn each_conflict_is_answered_apart_and_says_what_each_side_has() {
    let merge = merge(
        "[entities.a]\nplace = { at = [1, 0, 0], bearing = 1 }\n[entities.b]\nlamp.lumens = 1",
        "[entities.a]\nplace = { at = [2, 0, 0], bearing = 2 }\n[entities.b]\nlamp.lumens = 2",
        "[entities.a]\nplace = { at = [3, 0, 0], bearing = 3 }\n[entities.b]\nlamp = {}",
    );

    let scene = settled(&merge, &[Whose::Ours, Whose::Theirs, Whose::Theirs]).scene;
    let place: Place = scene.entities[&id("a")].part().expect("a place");
    let lamp: Lamp = scene.entities[&id("b")].part().expect("a lamp");

    assert_eq!(
        asked(&merge)
            .iter()
            .map(|(_, over)| over.as_str())
            .collect::<Vec<_>>(),
        ["place.at", "place.bearing", "lamp.lumens"]
    );
    assert_eq!((place.at, place.bearing), ([2.0, 0.0, 0.0], 3.0));
    assert_eq!(lamp, Lamp::default());
    assert_eq!(merge.conflicts[1].ours, Stand::Said(Value::Float(2.0)));
    assert_eq!(merge.conflicts[2].stand(Whose::Theirs), &Stand::Unsaid);
}

#[test]
fn what_is_merged_by_itself_is_told_with_who_changed_it() {
    let merge = merge(
        "[fog]\nvisibility = 9\n[entities.a]\nlamp.lumens = 1\n[entities.b]\n[entities.c]",
        "[fog]\nvisibility = 9\n[entities.a]\nname = \"A\"\nlamp.lumens = 2\n[entities.c]",
        "[fog]\nvisibility = 8\n[entities.a]\nname = \"A\"\nlamp.lumens = 1\n[entities.b]\n[entities.c]\nlamp = {}",
    );

    let told: Vec<_> = merge
        .alone
        .iter()
        .map(|alone| {
            let entity = alone.entity.as_ref().map(Id::to_string);

            (entity.unwrap_or_default(), alone.over.clone(), alone.by)
        })
        .collect();
    let field = |part: &str, field: &str| Over::Field {
        part: part.to_owned(),
        field: field.to_owned(),
    };
    let fog: Fog = all(&merge, Whose::Ours).part().expect("fog");

    assert_eq!(merge.conflicts, []);
    assert_eq!(
        told,
        [
            (
                String::new(),
                field("fog", "visibility"),
                Some(Whose::Theirs)
            ),
            ("a".to_owned(), Over::Name, None),
            ("a".to_owned(), field("lamp", "lumens"), Some(Whose::Ours)),
            ("b".to_owned(), Over::Entity, Some(Whose::Ours)),
            (
                "c".to_owned(),
                Over::Part("lamp".to_owned()),
                Some(Whose::Theirs)
            ),
        ]
    );
    assert_eq!(merge.alone[3].becomes, Stand::TakenAway);
    assert_eq!(fog.visibility.to_bits(), 8.0_f32.to_bits());
}

#[test]
fn what_hung_from_what_is_deleted_is_let_go_of_and_told() {
    let merge = merge(
        "[entities.post]",
        "",
        "[entities.post]\n[entities.hat]\nparent = \"post\"",
    );
    let Conflict { because, .. } = &merge.conflicts[0];

    assert_eq!(because, &[id("hat")].into());
    assert_eq!(settled(&merge, &[Whose::Ours]).let_go, [id("hat")].into());
    assert_eq!(settled(&merge, &[Whose::Theirs]).let_go, [].into());
}

#[test]
fn what_would_hang_from_itself_once_let_go_of_hangs_from_nothing() {
    let merge = merge(
        "[entities.a]\n[entities.b]\nparent = \"a\"\n[entities.post]",
        "[entities.a]\nparent = \"post\"\n[entities.b]\n[entities.post]",
        "[entities.a]\nparent = \"b\"\n[entities.b]\n[entities.c]",
    );
    let answers: Vec<Vec<Whose>> = (0..1 << merge.conflicts.len())
        .map(|bits: usize| {
            (0..merge.conflicts.len())
                .map(|at| Whose::BOTH[bits >> at & 1])
                .collect()
        })
        .collect();

    assert!(merge.conflicts.len() > 1, "{:?}", asked(&merge));

    for answers in answers {
        settled(&merge, &answers);
    }
}

#[test]
fn changes_that_wait_for_what_their_prefab_no_longer_has_are_merged_as_the_rest() {
    let registry = registry();
    let with_a_stray = |lumens: &str| {
        let mut scene = read(&format!(
            "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/old\"]\nlamp.lumens = {lumens}"
        ));

        let stray = scene.entities.remove(&id("gate/old")).expect("a change");

        scene.strays.insert(id("gate/old"), stray);
        scene
    };

    let merged = |ours: &Scene, theirs: &Scene| {
        Merge::of(&with_a_stray("1"), ours, theirs, &registry).expect("a merge")
    };

    let by_one = merged(&with_a_stray("1"), &with_a_stray("2"));
    let by_both = merged(&with_a_stray("3"), &with_a_stray("2"));
    let kept = all(&by_one, Whose::Ours);

    assert_eq!(asked(&by_one), []);
    assert_eq!(
        kept.entities[&id("gate/old")].parts["lamp"]["lumens"].as_float(),
        Some(2.0)
    );
    assert_eq!(
        asked(&by_both),
        [("gate/old".to_owned(), "lamp.lumens".to_owned())]
    );
}

#[test]
fn a_side_written_by_an_older_game_is_brought_up_to_date_before_it_is_compared() {
    let registry = registry();
    let merge = merge(
        "[entities.a]\ngauge = { high = 2, limit = 3 }",
        "[entities.a]\ngauge = { high = 2, limit = 4 }",
        "[versions]\ngauge = 2\n[entities.a]\ngauge = { level = 6, limit = 3 }",
    );
    let gauge: Gauge = all(&merge, Whose::Ours).entities[&id("a")]
        .part()
        .expect("a gauge");

    assert_eq!(merge.conflicts, []);
    assert_eq!(
        gauge,
        Gauge {
            level: 6.0,
            limit: 4.0
        }
    );
    assert!(
        all(&merge, Whose::Theirs)
            .written(&registry)
            .contains("[versions]\ngauge = 2")
    );
}

#[test]
fn a_merge_that_comes_to_no_scene_whatever_is_answered_is_refused() {
    const LONG: usize = 25;

    let chain = |named: &str, from: Option<&str>| {
        (0..LONG)
            .map(|at| {
                let from = match at {
                    0 => from.map(|from| format!("{from}-{}", LONG - 1)),
                    at => Some(format!("{named}-{}", at - 1)),
                };
                let parent = from.map_or_else(String::new, |from| format!("parent = \"{from}\"\n"));

                format!("[entities.{named}-{at}]\n{parent}")
            })
            .collect::<String>()
    };
    let scene = |a: Option<&str>, b: Option<&str>| {
        read(&(chain("a", a) + &chain("b", b) + &chain("c", None)))
    };

    let refused = Merge::of(
        &scene(None, None),
        &scene(Some("b"), None),
        &scene(None, Some("c")),
        &registry(),
    );

    assert!(matches!(refused, Err(Error::TooDeep { .. })));
}
