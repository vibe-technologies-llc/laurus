mod measured;

use std::collections::BTreeSet;

use super::{Followed, Garbled, MOST_BLOCKS_TOLD, SAYS_ITS_PARTS, Seen, Telling, WHOLE, Wire};
use crate::{
    id::Id,
    part::Part,
    parts::{KnownAs, Lamp, Murk, Place, Tilemap},
    registry::Registry,
    scene::{DEEPEST, Parts, Scene, Written},
    tiles::{Tiles, Unlaid, WrittenTiles},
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
            .with(&KnownAs {
                names: vec!["post".to_owned(), "street-furniture".to_owned()],
            })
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

fn wall(tiles: impl Into<WrittenTiles>) -> Written {
    let mut written = Written::default().with(&Tilemap::default());

    written.lay(Tilemap::NAME, "tiles", tiles.into());
    written
}

fn grid(text: &str) -> WrittenTiles {
    Tiles::read(text).expect("a grid").into()
}

#[test]
fn a_grid_is_told_by_the_cells_that_changed_and_spelt_by_nobody() {
    let registry = registry();
    let of = id("wall");
    let mut tiles = Tiles::empty(500, 400);
    let mut seen = Seen::default();

    tiles.put([3, 3], Some(8));

    let mut before = wall(tiles.clone());

    hears(
        &registry,
        &mut seen,
        &[Telling::Comes {
            number: 1,
            id: &of,
            written: &before,
        }],
    )
    .expect("it is read");

    let grown = {
        let mut grown = Tiles::empty(501, 80);

        grown.put([3, 3], Some(8));
        grown.put([500, 79], Some(9));
        grown
    };

    tiles.put([499, 399], Some(7));
    tiles.put([3, 3], None);

    for (now, most) in [(tiles, 24), (grown, 24)] {
        let now = wall(now);
        let changes = [Telling::Changes {
            number: 1,
            before: &before,
            after: &now,
        }];
        let bytes = told(&registry, &changes);

        hears(&registry, &mut seen, &changes).expect("it is read");

        let there = seen.written(&of).expect("seen");

        assert!(bytes.len() <= most, "{}", bytes.len());
        assert!(there == &now);
        assert!([&now, there].iter().all(|written| {
            written
                .grid(Tilemap::NAME, "tiles")
                .is_some_and(|tiles| !tiles.is_spelt())
        }));

        before = now;
    }
}

#[test]
fn tiles_that_are_no_grid_are_told_as_they_are_written_and_a_grid_again_after_them() {
    let registry = registry();
    let of = id("wall");
    let mut seen = Seen::default();
    let mut before = Written::default();

    hears(
        &registry,
        &mut seen,
        &[Telling::Comes {
            number: 1,
            id: &of,
            written: &before,
        }],
    )
    .expect("it is read");

    for now in [
        wall("1 what 2"),
        wall(grid("1 2")),
        wall(""),
        wall(grid("1 2\n3 4")),
        Written::default().with(&Tilemap::default()),
        Written::default().with(&Tilemap {
            tiles: "1 2".into(),
            ..Tilemap::default()
        }),
        wall(grid("1 3")),
        Written::default(),
    ] {
        hears(
            &registry,
            &mut seen,
            &[Telling::Changes {
                number: 1,
                before: &before,
                after: &now,
            }],
        )
        .expect("it is read");

        let there = seen.written(&of).expect("seen");

        assert_eq!(there.in_text(), now.in_text());
        assert_eq!(there.part::<Tilemap>(), now.part::<Tilemap>());

        before = now;
    }
}

#[test]
fn a_grid_laid_where_none_can_be_and_more_tiles_than_may_be_told_are_refused() {
    let registry = registry();
    let blocks_along = 64;
    let of_blocks = |many: usize| {
        let mut tiles = Tiles::empty(many * blocks_along, 64);

        for block in 0..many {
            tiles.put([block * blocks_along, 0], Some(1));
        }

        tiles
    };

    let mut seen = Seen::default();
    let changes_what_is_no_grid = told(
        &registry,
        &[
            Telling::Comes {
                number: 1,
                id: &id("wall"),
                written: &Written::default().with(&Tilemap::default()),
            },
            Telling::Changes {
                number: 1,
                before: &wall(of_blocks(1)),
                after: &wall({
                    let mut tiles = of_blocks(1);

                    tiles.put([1, 1], Some(4));
                    tiles
                }),
            },
        ],
    );
    let wire = Wire::of(&registry);

    assert!(matches!(
        wire.unpacked(&changes_what_is_no_grid, &mut seen),
        Err(Garbled::Grid {
            part: "tilemap",
            field: "tiles",
            source: Unlaid::NoGridToLayThemIn
        })
    ));
    assert!(seen.is_empty());

    let comes = told(
        &registry,
        &[Telling::Comes {
            number: 1,
            id: &id("wall"),
            written: &wall(of_blocks(1)),
        }],
    );
    let says_its_parts = comes
        .windows(2)
        .position(|two| two == [SAYS_ITS_PARTS, 1])
        .expect("its parts");
    let mut in_the_whole = vec![WHOLE];

    in_the_whole.extend_from_slice(&comes[says_its_parts + 1..]);

    assert_eq!(
        wire.unpacked(&in_the_whole, &mut seen),
        Err(Garbled::LaidInTheWhole)
    );

    let large = wall(of_blocks(3000));
    let told_of = |number: u32| {
        told(
            &registry,
            &[Telling::Comes {
                number,
                id: &id(&format!("wall-{number}")),
                written: &large,
            }],
        )
    };

    for number in 1..=5 {
        wire.unpacked(&told_of(number), &mut seen)
            .expect("it is read");
    }

    assert_eq!(
        wire.unpacked(&told_of(6), &mut seen),
        Err(Garbled::TooManyTiles {
            most: MOST_BLOCKS_TOLD
        })
    );
    assert_eq!(seen.len(), 5);

    hears(&registry, &mut seen, &[Telling::Goes { number: 2 }]).expect("it is read");
    wire.unpacked(&told_of(6), &mut seen).expect("it is read");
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
