use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_interface::Speech;
use laurus_physics::{Body, Solid, Walker};
use laurus_render::Sightline;
use laurus_scene::{
    Id, Known, KnownAs, MadeFrom, Model, Place, Registry, Scene, Standing, Written,
};
use laurus_script::{Faults, Script, Scripts, script_keeps};

use super::{
    Beheld, How, Ink, MOST_SOLID_LINES, Met, VERBS, Wished, met_by_solids, solid_lines_of, told_of,
};
use crate::game::{Game, STEP};

mod heard;

const FILE: &str = "beheld.rhai";
const A_HAIR: f64 = 1e-6;

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn at(place: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at: place,
        ..Place::default()
    })
}

fn solid(shape: &str) -> Solid {
    Solid {
        shape: shape.to_owned(),
        ..Solid::default()
    }
}

fn played(entities: Vec<(&str, Written)>, script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Beheld>()
        .is_of_a_game_being_made(true);
    game.world
        .resource_mut::<Scripts>()
        .read(FILE, script)
        .expect("a script");

    let scene = Scene {
        entities: entities
            .into_iter()
            .map(|(name, written)| (id(name), written))
            .collect(),
        ..Scene::default()
    };

    game.begin(&scene).expect("a scene");
    game.advance(STEP);
    game
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(name))
        .expect("it stands there")
}

fn lines(game: &mut Game) -> super::SolidLines {
    solid_lines_of(&mut game.world, DVec3::ZERO, &|_| 0.01)
}

fn met(name: &str, how: How) -> Met {
    Met {
        id: id(name),
        how,
        away: Some(2.0),
        slot: None,
    }
}

fn told(game: &Game, met: Option<&Met>) -> Vec<String> {
    told_of(&game.world, met, &Speech::default())
}

#[test]
fn a_box_is_drawn_on_its_surface_and_coloured_by_how_it_moves() {
    let mut game = played(
        vec![
            (
                "still",
                at([10.0, 0.0, 0.0]).with(&Solid {
                    size: [2.0; 3],
                    ..solid("box")
                }),
            ),
            (
                "gate",
                at([-10.0, 0.0, 0.0]).with(&Solid {
                    lets_through: true,
                    ..solid("box")
                }),
            ),
            ("walker", at([0.0, 0.0, 10.0]).with(&Walker::default())),
        ],
        "",
    );

    let drawn = lines(&mut game);
    let of = |ink: Ink| {
        drawn
            .lines
            .iter()
            .filter(move |(_, drawn)| *drawn == ink)
            .flat_map(|(ends, _)| ends.iter().copied())
    };

    assert_eq!(of(Ink::Still).count(), 24);
    assert!(
        of(Ink::Still)
            .all(|at| ((at - DVec3::new(10.0, 0.0, 0.0)).abs() - DVec3::ONE).length() < A_HAIR)
    );
    assert_eq!(of(Ink::LetsThrough).count(), 24);
    assert!(of(Ink::Led).count() > 0);
    assert!(of(Ink::Led).all(|at| (at - DVec3::new(0.0, 0.0, 10.0)).length() < 3.0));
    assert!(!drawn.leaves_some_out);
}

#[test]
fn a_loose_body_is_drawn_as_awake_or_as_asleep() {
    let mut game = played(
        vec![(
            "ball",
            at([0.0, 5.0, 3.0])
                .with(&solid("ball"))
                .with(&Body::default()),
        )],
        "",
    );

    let drawn = lines(&mut game);

    assert!(!drawn.lines.is_empty());
    assert!(drawn.lines.iter().all(|(_, ink)| *ink == Ink::Loose));
}

#[test]
fn no_more_lines_are_drawn_than_the_bound_and_it_is_said_that_more_there_are() {
    let many: Vec<(String, Written)> = (0..200)
        .map(|at_x| {
            (
                format!("ball-{at_x}"),
                at([f64::from(at_x) * 0.2, 0.0, 0.0]).with(&solid("ball")),
            )
        })
        .collect();
    let mut game = played(
        many.iter()
            .map(|(name, written)| (name.as_str(), written.clone()))
            .collect(),
        "",
    );

    let drawn = lines(&mut game);

    assert_eq!(drawn.lines.len(), MOST_SOLID_LINES);
    assert!(drawn.leaves_some_out);
    assert!(
        drawn
            .lines
            .iter()
            .flat_map(|(ends, _)| ends)
            .all(|at| at.x < 30.0),
        "the nearest are drawn first"
    );
}

#[test]
fn a_thing_with_a_script_is_told_with_its_names_parts_solid_and_what_it_keeps() {
    let game = played(
        vec![(
            "door",
            Written {
                name: Some("Front door".to_owned()),
                ..at([0.0, 1.0, -5.0])
            }
            .with(&KnownAs {
                names: vec!["way-in".to_owned()],
            })
            .with(&solid("box"))
            .with(&Script {
                file: FILE.into(),
                ..Script::default()
            }),
        )],
        "let opens = 3;",
    );

    let told = told(&game, Some(&met("door", How::ByWhatIsSolid)));
    let says = |line: &str| told.iter().any(|told| told == line);

    assert!(says("Id: door"), "{told:?}");
    assert!(says("Found by what is solid, 2.00 m away"), "{told:?}");
    assert!(says("Known as: Front door, way-in"), "{told:?}");
    assert!(says("Solid: never moves"), "{told:?}");
    assert!(says("Script: beheld.rhai"), "{told:?}");
    assert!(says("Keeps opens: 3"), "{told:?}");
    assert!(
        told.iter()
            .any(|line| line.starts_with("Parts: ") && line.contains("solid"))
    );
}

#[test]
fn a_child_of_a_prefab_is_told_with_its_file_and_what_it_hangs_from() {
    let mut game = played(
        vec![
            ("house", at([0.0; 3])),
            (
                "lamp",
                Written {
                    parent: Some(id("house")),
                    ..at([0.0, 2.0, 0.0])
                }
                .with(&Model {
                    file: "lamp.glb".to_owned(),
                    wears: "glass: frosted.toml".to_owned(),
                    ..Model::default()
                }),
            ),
        ],
        "",
    );

    let house = entity(&game, "house");

    game.world
        .entity_mut(house)
        .insert(MadeFrom("house.toml".to_owned()));

    let met = Met {
        slot: Some("glass".to_owned()),
        ..met("lamp", How::ByWhatIsDrawn)
    };
    let told = told(&game, Some(&met));
    let says = |line: &str| told.iter().any(|told| told == line);

    assert!(says("From the prefab: house.toml"), "{told:?}");
    assert!(says("Hangs from: house"), "{told:?}");
    assert!(says("Model: lamp.glb"), "{told:?}");
    assert!(says("Material: glass, worn from frosted.toml"), "{told:?}");
    assert!(says("Not solid"), "{told:?}");
}

#[test]
fn a_walker_is_told_as_one_with_its_weight() {
    let game = played(
        vec![("guard", at([0.0, 0.0, -3.0]).with(&Walker::default()))],
        "",
    );

    let told = told(&game, Some(&met("guard", How::ByName)));

    assert!(
        told.iter()
            .any(|line| line.starts_with("Solid: a walker, ")),
        "{told:?}"
    );
}

#[test]
fn nothing_there_is_said_to_be_nothing() {
    let game = played(Vec::new(), "");

    assert_eq!(told(&game, None), ["Nothing there."]);
    assert_eq!(
        told(&game, Some(&met("gone", How::ByName))),
        ["Nothing there."]
    );
}

#[test]
fn a_ray_over_what_is_solid_names_what_it_meets_and_nothing_where_it_meets_none() {
    let game = played(vec![("wall", at([0.0, 0.0, -5.0]).with(&solid("box")))], "");
    let toward = |toward| {
        met_by_solids(
            &game.world,
            Sightline {
                from: DVec3::ZERO,
                toward,
            },
            false,
        )
    };

    let met = toward(Vec3::NEG_Z).expect("the wall");

    assert_eq!(met.id, id("wall"));
    assert_eq!(met.how, How::ByWhatIsSolid);
    assert!((met.away.expect("how far") - 4.5).abs() < 1e-3);
    assert_eq!(toward(Vec3::Z), None);
}

#[test]
fn in_a_flat_scene_what_is_solid_is_found_where_the_sight_meets_the_plane() {
    let game = played(vec![("block", at([2.0, 1.0, 0.0]).with(&solid("box")))], "");
    let sightline = |across: f64| Sightline {
        from: DVec3::new(across, 1.0, 10.0),
        toward: Vec3::NEG_Z,
    };

    let met = met_by_solids(&game.world, sightline(2.2), true).expect("the block");

    assert_eq!(met.id, id("block"));
    assert_eq!(met.away, None);
    assert_eq!(met_by_solids(&game.world, sightline(6.0), true), None);
}

#[test]
fn asking_and_drawing_change_nothing_of_the_game() {
    let mut game = played(
        vec![(
            "crate",
            at([0.0, 5.0, -4.0])
                .with(&solid("box"))
                .with(&Body::default())
                .with(&Script {
                    file: FILE.into(),
                    ..Script::default()
                }),
        )],
        "let touched = 0; fn each_frame(seconds) {}",
    );

    let asked = entity(&game, "crate");
    let stands = |game: &Game| {
        let written = Written::of(&game.world, game.world.resource::<Registry>(), asked);

        (
            written,
            game.world.get::<Standing>(asked).copied(),
            script_keeps(&game.world, asked),
        )
    };
    let before = stands(&game);

    lines(&mut game);
    told(&game, Some(&met("crate", How::ByName)));
    met_by_solids(
        &game.world,
        Sightline {
            from: DVec3::new(0.0, 5.0, 0.0),
            toward: Vec3::NEG_Z,
        },
        false,
    );

    assert_eq!(stands(&game), before);
    assert_eq!(game.world.resource::<Faults>().0.len(), 0);
}

#[test]
fn a_script_asks_only_in_a_game_that_is_being_made() {
    let asks = |is_made: bool, line: &str| {
        let mut game = Game::default();

        game.world
            .resource_mut::<Beheld>()
            .is_of_a_game_being_made(is_made);
        game.world
            .resource_mut::<Scripts>()
            .read(FILE, &format!("fn begins() {{ {line} }}"))
            .expect("a script");

        let scene = Scene {
            entities: [(
                id("me"),
                at([0.0; 3]).with(&Script {
                    file: FILE.into(),
                    ..Script::default()
                }),
            )]
            .into(),
            ..Scene::default()
        };

        game.begin(&scene).expect("a scene");
        game.advance(Duration::ZERO);

        assert_eq!(game.world.resource::<Faults>().0.len(), 0, "{line}");

        let me = entity(&game, "me");

        let mut beheld = game.world.resource_mut::<Beheld>();

        let is_asked_what_is_heard = beheld.takes_the_wish_for_what_is_heard();

        (beheld.takes_what_was_wished(), me, is_asked_what_is_heard)
    };

    for verb in VERBS {
        let (unmade, _, hears_unmade) = asks(false, verb.example);
        let (made, _, hears_made) = asks(true, verb.example);

        assert_eq!((unmade, hears_unmade), (None, false), "{}", verb.example);
        assert!(made.is_some() || hears_made, "{}", verb.example);
    }

    let (wished, me, _) = asks(true, "what_is(me);");

    assert_eq!(wished, Some(Wished::Of(me)));
    assert_eq!(asks(true, "what_is();").0, Some(Wished::InTheView));
}

#[test]
fn a_game_that_is_not_being_made_keeps_nothing_shown() {
    let mut game = Game::default();

    assert!(!game.are_solids_shown());
    assert!(!game.are_sounds_shown());

    game.shows_solids(true);
    game.shows_solids(false);
    game.shows_sounds(true);
    game.shows_sounds(false);

    assert!(!game.are_solids_shown());
    assert!(!game.are_sounds_shown());
}
