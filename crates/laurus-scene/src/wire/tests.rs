use std::collections::BTreeSet;

use super::{Followed, Garbled, Seen, Telling, Wire};
use crate::{
    id::Id,
    parts::{Lamp, Murk, Place},
    registry::Registry,
    scene::{DEEPEST, Parts, Scene, Written},
    value::{Kind, Value},
};

crate::part! {
    "sign" => Sign says "A sign for the tests." {
        says: String = String::new(), Kind::Text, "What it says.";
        size: f32 = 24.0, Kind::number(1.0, 100.0, ""), "How large it is.";
        wide: Option<f64> = None, Kind::number(-1e12, 1e12, ""), "How wide it is.";
        hangs: String = "left".to_owned(), Kind::OneOf(&["left", "right"]), "Where it hangs.";
        is_lit: bool = true, Kind::Flag, "Whether it is lit.";
    },
    looks: [size, wide]
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn registry() -> Registry {
    Registry::default().with::<Sign>()
}

fn hung(from: Option<&str>) -> Written {
    Written {
        parent: from.map(id),
        ..Written::default()
    }
}

fn told(registry: &Registry, tellings: &[Telling<'_>]) -> Vec<u8> {
    let wire = Wire::of(registry);
    let mut bytes = Vec::new();

    for telling in tellings {
        wire.packed(*telling, &mut bytes);
    }

    bytes
}

fn hears(
    registry: &Registry,
    seen: &mut Seen,
    tellings: &[Telling<'_>],
) -> Result<Followed, Garbled> {
    Wire::of(registry).unpacked(&told(registry, tellings), seen)
}

#[test]
fn what_is_told_is_seen_as_it_was_written_down_to_the_last_field() {
    let registry = registry();
    let sign = Sign {
        says: "näher\n".to_owned(),
        size: 24.1,
        wide: Some(-0.0),
        hangs: "right".to_owned(),
        is_lit: false,
    };
    let post = id("street/post");
    let first = Written {
        name: Some("A post".to_owned()),
        from: Some("post.toml".to_owned()),
        ..Written::default()
            .with(&sign)
            .with(&Place {
                at: [0.1, -3.0, 1.0 / 3.0],
                bearing: 359.9,
                ..Place::default()
            })
            .with(&Murk::default())
    };
    let after = Written {
        parent: Some(id("street")),
        order: Some(id("street/b-7")),
        from: None,
        ..Written::default()
            .with(&Sign {
                size: 30.0,
                wide: Some(1.0e11 + 0.5),
                ..sign
            })
            .with(&Lamp::default())
    };
    let whole: Parts = [(
        "sky".to_owned(),
        [("haze".to_owned(), 4.5.into())].into_iter().collect(),
    )]
    .into();
    let mut seen = Seen::default();

    let came = hears(
        &registry,
        &mut seen,
        &[
            Telling::Whole {
                before: &Parts::new(),
                after: &whole,
            },
            Telling::Comes {
                number: 300,
                id: &post,
                written: &first,
            },
            Telling::Comes {
                number: 1,
                id: &id("street"),
                written: &Written::default(),
            },
        ],
    )
    .expect("it is read");

    assert!(came.whole);
    assert_eq!(came.changed, BTreeSet::from([id("street"), post.clone()]));
    assert_eq!(seen.written(&post), Some(&first));
    assert_eq!(seen.whole(), &whole);

    let changed = hears(
        &registry,
        &mut seen,
        &[Telling::Changes {
            number: 300,
            before: &first,
            after: &after,
        }],
    )
    .expect("it is read");

    assert!(!changed.whole);
    assert_eq!(changed.changed, BTreeSet::from([post.clone()]));
    assert_eq!(changed.placed, BTreeSet::from([post.clone()]));
    assert_eq!(seen.written(&post), Some(&after));

    hears(
        &registry,
        &mut seen,
        &[
            Telling::Whole {
                before: &whole,
                after: &Parts::new(),
            },
            Telling::Goes { number: 300 },
            Telling::Goes { number: 1 },
        ],
    )
    .expect("it is read");

    assert_eq!(seen, Seen::default());
}

#[test]
fn a_look_said_as_the_engine_has_it_is_told_as_said() {
    let registry = registry();
    let read = Scene::read(
        "laurus = \"scene\"\nversion = 1\n\n[entities.said]\nsign = { size = 24.0, wide = { nothing = true } }\n",
        &registry,
    )
    .expect("a scene");
    let said = id("said");
    let mut seen = Seen::default();

    hears(
        &registry,
        &mut seen,
        &[Telling::Comes {
            number: 1,
            id: &said,
            written: &read.entities[&said],
        }],
    )
    .expect("it is read");

    assert_eq!(seen.written(&said), read.entities.get(&said));
}

#[test]
fn one_step_of_a_place_is_told_in_a_few_bytes() {
    let registry = Registry::default();
    let at = |x| {
        Written::default().with(&Lamp::default()).with(&Place {
            at: [x, 0.0, 2.5],
            ..Place::default()
        })
    };

    let bytes = told(
        &registry,
        &[Telling::Changes {
            number: 90,
            before: &at(1.1),
            after: &at(1.2),
        }],
    );

    assert!(bytes.len() <= 17, "{}", bytes.len());
}

#[test]
fn what_comes_again_by_an_id_there_is_takes_its_place_and_the_first_goes_unheard() {
    let registry = registry();
    let door = id("door");
    let mut seen = Seen::default();

    let comes = |number, written| Telling::Comes {
        number,
        id: &door,
        written,
    };
    let unlit = Written::default();
    let lit = Written::default().with(&Lamp::default());

    hears(&registry, &mut seen, &[comes(1, &unlit)]).expect("it is read");
    hears(
        &registry,
        &mut seen,
        &[comes(2, &lit), Telling::Goes { number: 1 }],
    )
    .expect("it is read");

    assert_eq!(seen.written(&door), Some(&lit));
    assert_eq!(seen.id(2), Some(&door));
    assert_eq!(seen.id(1), None);
}

#[test]
fn what_hangs_from_nothing_from_itself_or_too_deep_is_refused_and_nothing_of_it_kept() {
    let registry = registry();
    let names: Vec<Id> = (0..=DEEPEST + 1)
        .map(|deep| id(&format!("a{deep}")))
        .collect();
    let [free, below, stray] = [None, Some("a0"), Some("nowhere")].map(hung);
    let mut seen = Seen::default();

    let comes = |number: usize, written| Telling::Comes {
        number: number as u32,
        id: &names[number],
        written,
    };

    hears(&registry, &mut seen, &[comes(0, &free), comes(1, &below)]).expect("it is read");

    let before = seen.clone();

    let nowhere = hears(&registry, &mut seen, &[comes(2, &free), comes(3, &stray)]);
    let round = hears(
        &registry,
        &mut seen,
        &[Telling::Changes {
            number: 0,
            before: &free,
            after: &hung(Some("a1")),
        }],
    );
    let behind = hears(&registry, &mut seen, &[Telling::Goes { number: 0 }]);
    let twice = hears(&registry, &mut seen, &[comes(1, &free)]);
    let never = hears(
        &registry,
        &mut seen,
        &[Telling::Changes {
            number: 9,
            before: &free,
            after: &below,
        }],
    );

    assert!(matches!(nowhere, Err(Garbled::NoSuchParent { .. })));
    assert!(matches!(round, Err(Garbled::TooDeep { .. })));
    assert!(matches!(behind, Err(Garbled::LeavesSomething { .. })));
    assert_eq!(twice, Err(Garbled::ComesTwice(1)));
    assert_eq!(never, Err(Garbled::NeverCame(9)));
    assert_eq!(seen, before);

    let chain: Vec<Written> = (0..names.len())
        .map(|deep| hung(deep.checked_sub(1).map(|above| names[above].as_str())))
        .collect();
    let deep = |most: usize| -> Vec<Telling<'_>> {
        (0..=most).map(|deep| comes(deep, &chain[deep])).collect()
    };

    assert!(hears(&registry, &mut Seen::default(), &deep(DEEPEST)).is_ok());
    assert!(matches!(
        hears(&registry, &mut Seen::default(), &deep(DEEPEST + 1)),
        Err(Garbled::TooDeep { .. })
    ));
}

#[test]
fn a_part_that_says_what_it_cannot_is_refused() {
    let registry = registry();
    let far = Written {
        parts: [(
            "place".to_owned(),
            [(
                "at".to_owned(),
                Value::Three([1.0e9, 0.0, 0.0]).written().expect("written"),
            )]
            .into_iter()
            .collect(),
        )]
        .into(),
        ..Written::default()
    };

    let heard = hears(
        &registry,
        &mut Seen::default(),
        &[Telling::Comes {
            number: 1,
            id: &id("far"),
            written: &far,
        }],
    );

    assert!(matches!(heard, Err(Garbled::Wrong { part: "place", .. })));
}

#[test]
fn a_registry_of_other_parts_has_another_digest() {
    let [plain, with_a_sign] = [Registry::default(), registry()];

    let digest = |registry: &Registry| Wire::of(registry).digest();

    assert_eq!(digest(&plain), digest(&Registry::default()));
    assert_ne!(digest(&plain), digest(&with_a_sign));
}
