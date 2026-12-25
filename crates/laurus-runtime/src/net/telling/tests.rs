use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::Mut};
use glam::DVec3;
use laurus_physics::{Body, Solid};
use laurus_scene::{Id, Known, Place, Region, Registry, Scene, Seen, Standing, Wire, Written};

use super::{REACH, Shared, TIMES_ITS_REACH_WHERE_IT_GOES, Teller, ToldTo};
use crate::game::Game;

const TURNS: usize = 400;
const A_REGION_REACHES: f32 = 60.0;
const A_THING_IS_SHARED_WITHIN: f32 = 40.0;
const ACROSS: f64 = 300.0;

struct Dice(u64);

impl Dice {
    const fn below(&mut self, most: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) % most
    }

    fn somewhere(&mut self) -> [f64; 3] {
        let mut along = || self.below(2000) as f64 / 1000.0 * ACROSS - ACROSS;

        [along(), 0.0, along()]
    }
}

#[derive(Debug, Default)]
struct Heard {
    bytes: usize,
    moves: usize,
    placed: BTreeSet<Id>,
}

struct Told {
    game: Game,
    teller: Teller,
    to: ToldTo,
    seen: Seen,
    ids: BTreeSet<Id>,
    room: usize,
}

impl Told {
    fn of(scene: &Scene) -> Self {
        let mut game = Game::default();

        game.begin(scene).expect("a scene");

        Self {
            game,
            teller: Teller::default(),
            to: ToldTo::default(),
            seen: Seen::default(),
            ids: BTreeSet::new(),
            room: usize::MAX,
        }
    }

    fn hears(&mut self, from: DVec3, arrives: impl FnMut() -> bool) -> usize {
        self.hears_all(from, arrives).bytes
    }

    fn hears_all(&mut self, from: DVec3, mut arrives: impl FnMut() -> bool) -> Heard {
        let world = &mut self.game.world;
        let stir = self.teller.looks(world);
        let mut heard = Heard::default();

        world.resource_scope(|world, registry: Mut<'_, Registry>| {
            let to_tell =
                self.teller
                    .to_tell(world, &registry, &stir, &mut self.to, &[from], self.room);

            heard.moves = to_tell.moves.len();

            for piece in to_tell.pieces {
                if !arrives() {
                    self.to.was_not_told(&piece);

                    continue;
                }

                let followed = Wire::of(&registry)
                    .unpacked(&piece.bytes, &mut self.seen)
                    .expect("what was told is read");

                heard.bytes += piece.bytes.len();
                heard.placed.extend(followed.placed);
                self.to.was_told(piece);

                for id in followed.changed {
                    if self.seen.written(&id).is_some() {
                        self.ids.insert(id);
                    } else {
                        self.ids.remove(&id);
                    }
                }
            }
        });

        heard
    }

    fn entity(&self, id: &str) -> Entity {
        self.game
            .world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known")
    }

    fn stands(&mut self, id: &str, at: [f64; 3]) {
        let entity = self.entity(id);

        self.game.world.entity_mut(entity).insert((
            Place {
                at,
                ..Place::default()
            },
            Standing {
                at: at.into(),
                ..Standing::default()
            },
        ));
    }

    fn knows(&self, id: &str) -> bool {
        self.ids.contains(&Id::new(id).expect("an id"))
    }
}

fn placed(at: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at,
        ..Place::default()
    })
}

fn scene_of(entities: Vec<(String, Written)>) -> Scene {
    Scene {
        entities: entities
            .into_iter()
            .map(|(id, written)| (Id::new(&id).expect("an id"), written))
            .collect(),
        ..Scene::default()
    }
}

fn loose(at: [f64; 3]) -> Written {
    placed(at).with(&Solid::default()).with(&Body::default())
}

fn shared(at: [f64; 3]) -> Written {
    placed(at).with(&Shared {
        within: A_THING_IS_SHARED_WITHIN,
    })
}

fn hangs_from(parent: &str, written: Written) -> Written {
    Written {
        parent: Some(Id::new(parent).expect("an id")),
        ..written
    }
}

#[test]
fn a_loose_thing_comes_as_one_nears_and_goes_as_one_leaves_and_scenery_stays() {
    let mut told = Told::of(&scene_of(vec![
        ("crate".to_owned(), loose([500.0, 0.0, 0.0])),
        ("house".to_owned(), placed([500.0, 0.0, 0.0])),
        ("rule".to_owned(), Written::default()),
    ]));
    let reach = f64::from(REACH);

    told.hears(DVec3::ZERO, || true);

    assert!(!told.knows("crate") && told.knows("house") && told.knows("rule"));

    told.hears(DVec3::X * (500.0 - reach + 1.0), || true);

    assert!(told.knows("crate"));

    told.hears(DVec3::X * (500.0 - reach * 1.05), || true);

    assert!(told.knows("crate"));

    told.hears(DVec3::X * (500.0 - reach * 1.2), || true);

    assert!(!told.knows("crate") && told.knows("house") && told.knows("rule"));
}

#[test]
fn what_changes_far_off_waits_until_one_nears_and_is_told_as_it_is_then() {
    let mut told = Told::of(&scene_of(vec![(
        "house".to_owned(),
        placed([1000.0, 0.0, 0.0]),
    )]));
    let house = Id::new("house").expect("an id");
    let at = |told: &Told| {
        told.seen
            .written(&house)
            .and_then(Written::part::<Place>)
            .expect("a place")
            .at
    };

    told.hears(DVec3::ZERO, || true);
    told.stands("house", [1001.0, 0.0, 0.0]);

    assert_eq!(told.hears(DVec3::ZERO, || true), 0);

    told.stands("house", [1002.0, 0.0, 0.0]);

    assert_eq!(told.hears(DVec3::ZERO, || true), 0);
    assert_eq!(at(&told), [1000.0, 0.0, 0.0]);

    told.hears(DVec3::X * 900.0, || true);

    let mut quiet = 0;

    while at(&told) != [1002.0, 0.0, 0.0] {
        told.hears(DVec3::X * 900.0, || true);
        quiet += 1;

        assert!(quiet < 5);
    }
}

#[test]
fn what_goes_waits_for_room_with_what_was_hung_elsewhere_before_it_went() {
    let mut told = Told::of(&scene_of(vec![
        ("cart".to_owned(), placed([0.0; 3])),
        ("cup".to_owned(), hangs_from("cart", placed([0.0; 3]))),
    ]));

    told.hears(DVec3::ZERO, || true);

    let [cart, cup] = ["cart", "cup"].map(|id| told.entity(id));

    told.game.world.entity_mut(cup).remove::<ChildOf>();
    told.game.world.despawn(cart);
    told.room = 0;

    assert_eq!(told.hears(DVec3::ZERO, || true), 0);

    assert!(told.knows("cart") && told.knows("cup"));

    told.room = usize::MAX;
    told.hears(DVec3::ZERO, || true);

    assert!(!told.knows("cart") && told.knows("cup"));
}

#[test]
fn what_moves_is_told_as_a_move_and_said_to_rest_once_even_where_it_was_told_before() {
    let mut told = Told::of(&scene_of(vec![("door".to_owned(), placed([0.0; 3]))]));
    let door = Id::new("door").expect("an id");

    told.hears(DVec3::ZERO, || true);

    for along in [1.0, 2.0, 1.0, 0.0] {
        told.stands("door", [along, 0.0, 0.0]);

        let heard = told.hears_all(DVec3::ZERO, || true);

        assert_eq!((heard.bytes, heard.moves), (0, 1));
    }

    let rests = told.hears_all(DVec3::ZERO, || true);

    assert_eq!(rests.moves, 0);
    assert!(rests.placed.contains(&door));

    let quiet = told.hears_all(DVec3::ZERO, || true);

    assert_eq!((quiet.bytes, quiet.moves), (0, 0));
}

#[test]
fn what_moves_by_less_than_is_seen_is_told_once_it_has_gone_far_enough_to_be_seen() {
    const A_LITTLE: f64 = 1e-4;

    let mut told = Told::of(&scene_of(vec![("door".to_owned(), placed([0.0; 3]))]));

    told.hears(DVec3::ZERO, || true);

    let mut times = 0;

    for index in 1..=100 {
        told.stands("door", [f64::from(index) * A_LITTLE, 0.0, 0.0]);

        let heard = told.hears_all(DVec3::ZERO, || true);

        assert_eq!(heard.moves, 0);

        times += usize::from(heard.bytes > 0);
    }

    assert!((10..=20).contains(&times), "{times}");
}

fn should_be_told(
    told: &Told,
    written: &BTreeMap<String, Written>,
    id: &str,
    from: DVec3,
    slack: f64,
) -> bool {
    let is_within = |id: &str, reach: f32| {
        let stands = told
            .game
            .world
            .get::<Standing>(told.entity(id))
            .expect("it stands");

        stands.at.distance(from) <= f64::from(reach) * slack
    };
    let mut above = Some(id.to_owned());
    let mut is_itself = true;

    while let Some(id) = above {
        let one = &written[&id];

        let is_near = one
            .part::<Shared>()
            .is_none_or(|shared| is_within(&id, shared.within))
            && one.part::<Body>().is_none_or(|_| is_within(&id, REACH))
            && (is_itself
                || one
                    .part::<Region>()
                    .is_none_or(|region| is_within(&id, region.reach)));

        if !is_near {
            return false;
        }

        is_itself = false;
        above = one.parent.as_ref().map(ToString::to_string);
    }

    true
}

#[test]
fn nothing_near_is_lost_and_nothing_gone_is_kept_however_one_wanders_and_whatever_is_not_sent() {
    let mut dice = Dice(11);
    let mut written: BTreeMap<String, Written> = BTreeMap::new();

    for index in 0..12 {
        let region = format!("region-{index}");
        let inside = format!("inside-{index}");

        written.insert(
            region.clone(),
            placed(dice.somewhere()).with(&Region {
                reach: A_REGION_REACHES,
                ..Region::default()
            }),
        );
        written.insert(format!("on-{index}"), hangs_from(&inside, placed([0.0; 3])));
        written.insert(inside, hangs_from(&region, placed([0.0; 3])));
        written.insert(format!("crate-{index}"), loose(dice.somewhere()));
        written.insert(format!("shared-{index}"), shared(dice.somewhere()));
    }

    let mut told = Told::of(&scene_of(written.clone().into_iter().collect()));

    told.game.advance(std::time::Duration::ZERO);

    let mut from = DVec3::ZERO;
    let mut has_come = 0;
    let mut has_gone = 0;

    for turn in 0..TURNS {
        let ids: Vec<String> = written.keys().cloned().collect();

        if dice.below(4) == 0 {
            from = dice.somewhere().into();
        }

        match dice.below(4) {
            0 => {
                let index = dice.below(12);
                let which = ["crate", "shared"][dice.below(2) as usize];
                let id = format!("{which}-{index}");

                if written.contains_key(&id) {
                    told.stands(&id, dice.somewhere());
                }
            }

            1 if written.len() > 20 => {
                let gone = ids[dice.below(ids.len() as u64) as usize].clone();
                let entity = told.entity(&gone);

                told.game.world.despawn(entity);
                written.retain(|id, _| {
                    told.game
                        .world
                        .resource::<Known>()
                        .entity(&Id::new(id).expect("an id"))
                        .is_some()
                });
            }

            _ => {}
        }

        let before = told.ids.clone();
        let is_lossy = turn % 3 == 0;
        let has_little_room = turn % 3 == 1;

        if has_little_room {
            told.room = dice.below(200) as usize;
        }

        told.hears(from, || !is_lossy || dice.below(2) == 0);

        if is_lossy {
            told.hears(from, || true);
        }

        if has_little_room {
            for _ in 0..2 {
                told.room = dice.below(200) as usize;
                told.hears(from, || true);
            }

            told.room = usize::MAX;
            told.hears(from, || true);
        }

        has_come += told.ids.difference(&before).count();
        has_gone += before.difference(&told.ids).count();

        for id in &told.ids {
            assert!(written.contains_key(&id.to_string()), "{id} is kept");
        }

        for id in written.keys() {
            let must = should_be_told(&told, &written, id, from, 1.0);
            let may = should_be_told(&told, &written, id, from, TIMES_ITS_REACH_WHERE_IT_GOES);

            assert!(!must || told.knows(id), "{id} is lost at {turn}");
            assert!(may || !told.knows(id), "{id} is told from afar at {turn}");
        }
    }

    assert!(has_come > 100 && has_gone > 100, "{has_come} {has_gone}");
}
