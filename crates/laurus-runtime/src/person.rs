use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{
    change_detection::Mut,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::With,
    resource::Resource,
    system::{Query, Res, ResMut, SystemParam, SystemState},
    world::World,
};
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_input::{Context, Controls, Input, Player, Reads, Source};
use laurus_physics::{Doing, Seating, Walker, Walking};
use laurus_platform::{Key, PadButton, Side};
use laurus_render::View;
use laurus_scene::{
    self as scene, Clock, EvenAtRest, Flat, Id, Kind, Place, Standing, Whole, truly_standing,
};

use crate::{
    behind::{EYES_PITCH_BEHIND, ViewsBehind, afoot::Trails},
    companions::Companions,
    cutscenes::Rollings,
    driving::{DRIVING, GETS_IN, gets_in},
    game::{Asked, Bound, Seat},
    net::leading::Led,
    stories::Stories,
    walk::{AIM, FLYING, SWIVEL, aims, swivelled_and_aimed, swivels, walks},
};

pub const ON_FOOT: &str = "on-foot";

const GOES_ON_FOOT: &str = "go-on-foot";
const FLIES_AGAIN: &str = "fly";
const LOOK: &str = "look";
const WALK: &str = "walk";
const HURRY: &str = "hurry";
pub(crate) const LEAP: &str = "leap";
const CROUCH: &str = "crouch";

const DEGREES_BY_ONE_UNIT: f32 = 0.17;
const HIGHEST_LOOK: f32 = 89.0;
const FALLS_A_SECOND: f32 = 9.81;
const SECONDS_FOR_EYES_TO_FOLLOW: f32 = 0.08;
const METRES_NOT_SEEN: f32 = 1e-3;

scene::part! {
    "person" => Person says "Makes a walker someone a person can be, with a view somewhere below for eyes." {
        pace: f32 = 1.5, Kind::number(0.0, 100.0, "m/s"), "How fast they walk, in metres a second.";
        hurry: f32 = 3.0, Kind::number(1.0, 100.0, "×"), "How many times as fast they go when they hurry.";
        leap: f32 = 0.45, Kind::number(0.0, 100.0, "m"), "How high they leap, in metres.";
        creep: f32 = 0.5, Kind::number(0.0, 1.0, "×"), "How much of the pace they go at crouched.";
        crouch_stays: bool = false, Kind::Flag, "Whether one press of the key crouches until the next.";
        lowered: f32 = 0.0, Kind::number(0.0, 1000.0, "m"), "How far their eyes are lowered, in metres, which a save keeps.";
        is_played: bool = false, Kind::Flag, "Whether the person plays them as the scene begins.";
        player: u32 = 1, Kind::number(1.0, 8.0, ""), "Which player walks as them: 1 is who plays or hosts the game, the others who join it with a pad of their own or over the network.";
    },
    shown: {
        "" [
            is_played as "Is played",
            player,
        ]
        "Speed" [
            pace as "Walks" in 0.0 .. 10.0,
            hurry as "Hurries" in 1.0 .. 5.0,
            creep as "Creeps",
            leap as "Leaps" in 0.0 .. 3.0,
        ]
        "Crouching" [
            crouch_stays as "Stays down",
            lowered as "Eyes lowered",
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct CrouchStays(pub Option<bool>);

fn gets_up_or_down() -> Reads {
    Reads::button([Source::from(Key::KeyF), PadButton::North.into()])
}

pub fn nobody_flies(controls: &mut Controls) {
    controls.forgets(FLYING);
    controls.no_longer_asks(ON_FOOT, FLIES_AGAIN);
}

pub fn goes_on_foot() -> (&'static str, Reads) {
    (GOES_ON_FOOT, gets_up_or_down())
}

pub fn on_foot() -> Context {
    Context::default()
        .with(LOOK, Reads::Push { times: 1.0 })
        .with(WALK, walks())
        .with(SWIVEL, swivels())
        .with(AIM, aims(vec![Source::Trigger(Side::Left)]))
        .with(
            HURRY,
            Reads::button([Source::from(Key::ShiftLeft), PadButton::LeftStick.into()]),
        )
        .with(
            LEAP,
            Reads::button([Source::from(Key::Space), PadButton::South.into()]),
        )
        .with(
            CROUCH,
            Reads::button([
                Source::from(Key::KeyC),
                Key::ControlLeft.into(),
                PadButton::East.into(),
            ]),
        )
        .with(FLIES_AGAIN, gets_up_or_down())
        .with(GETS_IN, gets_in())
}

type IsAPerson = (With<Person>, With<Walker>);
type IsAView = (With<scene::View>, EvenAtRest);

#[derive(SystemParam)]
pub struct People<'w, 's> {
    people: Query<'w, 's, (Entity, Option<&'static Id>, &'static Person), IsAPerson>,
    views: Query<'w, 's, (Entity, Option<&'static Id>), IsAView>,
    above: Query<'w, 's, &'static ChildOf, EvenAtRest>,
    below: Query<'w, 's, &'static Children, EvenAtRest>,
    seats: Query<'w, 's, &'static Seating>,
    flat: Query<'w, 's, &'static Flat, With<Whole>>,
}

impl People<'_, '_> {
    fn walks_in_a_plane(&self) -> bool {
        !self.flat.is_empty()
    }

    fn is_seen_from_the_side(&self) -> bool {
        self.flat.iter().any(|flat| flat.falls)
    }

    fn seat_of(&self, person: Entity) -> Option<&Seating> {
        self.above
            .get(person)
            .ok()
            .and_then(|above| self.seats.get(above.parent()).ok())
    }

    fn who_looks_from(&self, eyes: Entity) -> Option<Entity> {
        self.above
            .iter_ancestors(eyes)
            .find(|above| self.people.contains(*above))
    }

    fn who_are_played(
        &self,
        seat: &Seat,
        companions: &Companions,
    ) -> Vec<(Player, Entity, Option<Entity>)> {
        let first = seat
            .watches
            .and_then(|eyes| Some((Player::FIRST, self.who_looks_from(eyes)?, Some(eyes))));
        let others = companions
            .people()
            .map(|(player, person)| (player, person, self.eyes_below(person)));

        first.into_iter().chain(others).collect()
    }

    fn eyes_below(&self, person: Entity) -> Option<Entity> {
        self.below
            .iter_descendants(person)
            .find(|below| self.views.contains(*below))
    }

    fn eyes_of_the_picture(&self, seat: &Seat) -> Option<Entity> {
        seat.watches.or_else(|| {
            self.views
                .iter()
                .min_by_key(|(_, id)| *id)
                .map(|(eyes, _)| eyes)
        })
    }

    fn eyes_of_the_first(&self, is_one: impl Fn(&Person) -> bool) -> Option<Entity> {
        let mut people: Vec<_> = self
            .people
            .iter()
            .filter(|(.., person)| is_one(person))
            .collect();

        people.sort_by_key(|(_, id, _)| *id);
        people
            .into_iter()
            .find_map(|(person, ..)| self.eyes_below(person))
    }
}

fn is_the_first(person: &Person) -> bool {
    person.player == u32::from(Player::FIRST.number())
}

pub fn who_is_played_takes_the_seat(world: &mut World) {
    let mut people = SystemState::<People<'_, '_>>::new(world);

    let eyes = people.get(world).ok().and_then(|people| {
        people.eyes_of_the_first(|person| person.is_played && is_the_first(person))
    });

    if eyes.is_some() {
        world.insert_resource(Seat {
            watches: eyes,
            holds_the_pointer: true,
        });
    }
}

fn is_heard_apart(
    controls: &mut Controls,
    of_the_first: Option<&'static str>,
    of_others: &BTreeMap<Player, &'static str>,
) {
    for context in [FLYING, ON_FOOT, DRIVING] {
        let hears = |player: &Player| {
            of_others
                .get(player)
                .copied()
                .or(of_the_first)
                .is_some_and(|heard| heard == context)
        };
        let players: BTreeSet<Player> = Player::all().filter(hears).collect();

        if Player::all().all(|player| players.contains(&player)) {
            controls.enter(context);
        } else {
            controls.enter_for(context, &players);
        }
    }
}

#[derive(SystemParam)]
pub struct HeldStill<'w> {
    rollings: Res<'w, Rollings>,
    stories: Res<'w, Stories>,
}

impl HeldStill<'_> {
    fn is_who_plays(&self) -> bool {
        self.rollings.holds_who_plays || self.stories.holds_who_plays
    }
}

pub fn the_seat_is_taken_or_left(
    (asked, held, led, companions): (
        Res<'_, Asked>,
        HeldStill<'_>,
        Res<'_, Led>,
        Res<'_, Companions>,
    ),
    people: People<'_, '_>,
    mut seat: ResMut<'_, Seat>,
    mut bound: ResMut<'_, Bound>,
    mut walking: Query<'_, '_, (&mut Walker, &mut Walking)>,
) {
    let asked = asked.0.of(Player::FIRST);
    let plays = u32::from(led.own.unwrap_or(Player::FIRST).number());
    let sits = seat.watches.and_then(|eyes| people.who_looks_from(eyes));

    if let Some(person) = sits
        && asked.pressed(FLIES_AGAIN)
    {
        *seat = Seat::default();

        if let Ok((mut walker, mut walking)) = walking.get_mut(person) {
            walking.wanted = Vec3::ZERO;

            if walker.crouches {
                walker.crouches = false;
            }
        }
    } else if seat.watches.is_none()
        && asked.pressed(GOES_ON_FOOT)
        && let Some(eyes) = people.eyes_of_the_first(|person| person.player == plays)
    {
        *seat = Seat {
            watches: Some(eyes),
            holds_the_pointer: true,
        };
    }

    let sits = seat.watches.and_then(|eyes| people.who_looks_from(eyes));
    let goes = |person: Entity| {
        if people.seat_of(person).is_some() {
            DRIVING
        } else {
            ON_FOOT
        }
    };

    let of_the_first = if seat.watches.is_none() {
        Some(FLYING)
    } else {
        sits.map(goes)
    };
    let of_others = companions
        .people()
        .map(|(player, person)| (player, goes(person)))
        .collect();

    if held.is_who_plays() {
        is_heard_apart(&mut bound.0, None, &BTreeMap::new());
    } else {
        is_heard_apart(&mut bound.0, of_the_first, &of_others);
    }
}

pub fn eyes_look_around(
    asked: Res<'_, Asked>,
    clock: Res<'_, Clock>,
    (seat, companions, views): (Res<'_, Seat>, Res<'_, Companions>, Res<'_, ViewsBehind>),
    people: People<'_, '_>,
    trailing: Query<'_, '_, &Trails>,
    mut places: Query<'_, '_, &mut Place>,
) {
    if clock.is_paused || people.walks_in_a_plane() {
        return;
    }

    for (player, person, eyes) in people.who_are_played(&seat, &companions) {
        let asked = asked.0.of(player);
        let pushed = asked.toward(LOOK).map(|by| by * DEGREES_BY_ONE_UNIT);
        let turned = swivelled_and_aimed(asked, clock.passed);

        let [right, down] = [pushed[0] + turned[0], pushed[1] + turned[1]];

        if [right, down] == [0.0; 2] {
            continue;
        }

        let Some(mut place) = eyes.and_then(|eyes| places.get_mut(eyes).ok()) else {
            continue;
        };

        let is_behind = views.0
            && people
                .seat_of(person)
                .is_some_and(|seat| seat.drives && seat.behind > 0.0);
        let [least, most] = if is_behind {
            EYES_PITCH_BEHIND
        } else if let Some(trails) = eyes.and_then(|eyes| trailing.get(eyes).ok()) {
            trails.pitches()
        } else {
            [-HIGHEST_LOOK, HIGHEST_LOOK]
        };

        place.bearing = (place.bearing + right).rem_euclid(360.0);
        place.pitch = (place.pitch - down).clamp(least, most);
    }
}

type Lowered<'a> = (Entity, &'a mut Person, &'a Walker);

pub fn eyes_go_down_and_up(
    clock: Res<'_, Clock>,
    mut people: Query<'_, '_, Lowered<'_>>,
    views: Query<'_, '_, Entity, With<scene::View>>,
    below: Query<'_, '_, &Children>,
    flat: Query<'_, '_, &Flat, With<Whole>>,
    mut places: Query<'_, '_, &mut Place>,
) {
    let looks_from_their_eyes = flat.is_empty();
    let follows = 1.0 - (-clock.seconds() / SECONDS_FOR_EYES_TO_FOLLOW).exp();

    for (entity, mut person, walker) in &mut people {
        let to = if walker.is_low && looks_from_their_eyes {
            (walker.height - walker.crouched).max(0.0)
        } else {
            0.0
        };

        if person.lowered == to || follows <= 0.0 {
            continue;
        }

        let eased = person.lowered + (to - person.lowered) * follows;
        let lowered = if (to - eased).abs() < METRES_NOT_SEEN {
            to
        } else {
            eased
        };
        let eyes = below
            .iter_descendants(entity)
            .find(|below| views.contains(*below));

        if let Some(mut place) = eyes.and_then(|eyes| places.get_mut(eyes).ok()) {
            place.at[1] -= f64::from(lowered) - f64::from(person.lowered);
        }

        person.lowered = lowered;
    }
}

pub fn a_person_walks_where_asked(
    (asked, crouch_stays): (Res<'_, Asked>, Res<'_, CrouchStays>),
    (seat, companions): (Res<'_, Seat>, Res<'_, Companions>),
    people: People<'_, '_>,
    places: Query<'_, '_, &Place, EvenAtRest>,
    mut walking: Query<'_, '_, Walks<'_>>,
) {
    for (player, person, eyes) in people.who_are_played(&seat, &companions) {
        let faces = eyes
            .or_else(|| people.eyes_of_the_picture(&seat))
            .map_or_else(Standing::default, |eyes| {
                truly_standing(
                    eyes,
                    |entity| places.get(entity).ok().cloned(),
                    |entity| people.above.get(entity).ok().map(ChildOf::parent),
                )
            });

        if let Ok(walks) = walking.get_mut(person) {
            walks_where_asked(asked.0.of(player), *crouch_stays, &people, &faces, walks);
        }
    }
}

type Walks<'a> = (&'a Person, &'a mut Walker, &'a mut Walking);

fn walks_where_asked(
    asked: &Input,
    crouch_stays: CrouchStays,
    people: &People<'_, '_>,
    faces: &Standing,
    (person, mut walker, mut walking): (&Person, Mut<'_, Walker>, Mut<'_, Walking>),
) {
    let ahead = faces.toward(Vec3::NEG_Z).with_y(0.0).normalize_or(
        faces
            .toward(Vec3::NEG_Y)
            .with_y(0.0)
            .normalize_or(Vec3::NEG_Z),
    );
    let [rightward, forward] = asked.toward(WALK);
    let swims = walking.does() == Doing::Swimming;
    let is_on_a_rope = walking.on_a_rope().is_some();
    let pace = if walker.is_low {
        person.pace * person.creep
    } else if asked.held(HURRY) {
        person.pace * person.hurry
    } else {
        person.pace
    };

    let is_in_a_plane = people.walks_in_a_plane();
    let rises_or_dives = || {
        let [rises, dives] = [LEAP, CROUCH].map(|action| f32::from(asked.held(action)));

        rises - dives
    };
    let rightward = if is_in_a_plane {
        Vec3::X * rightward
    } else {
        ahead.cross(Vec3::Y) * rightward
    };

    let way = if is_in_a_plane && swims {
        rightward + Vec3::Y * (forward + rises_or_dives())
    } else if is_in_a_plane {
        rightward + Vec3::Y * forward
    } else if swims {
        faces.toward(Vec3::NEG_Z) * forward + rightward + Vec3::Y * rises_or_dives()
    } else if is_on_a_rope {
        faces.toward(Vec3::NEG_Z) * forward + rightward - Vec3::Y * f32::from(asked.held(CROUCH))
    } else {
        ahead * forward + rightward
    };

    walking.wanted = if people.is_seen_from_the_side() && !swims {
        each_way_on_its_own(way)
    } else {
        way.clamp_length_max(1.0)
    } * pace;

    if asked.pressed(LEAP) && !swims {
        walking.leaps = speed_of_a_leap(person.leap, &walker);
    }

    let crouches = if is_on_a_rope {
        false
    } else if crouch_stays.0.unwrap_or(person.crouch_stays) {
        walker.crouches != (asked.pressed(CROUCH) && !swims)
    } else {
        asked.held(CROUCH)
    };

    if walker.crouches != crouches {
        walker.crouches = crouches;
    }
}

fn each_way_on_its_own(way: Vec3) -> Vec3 {
    way * (way.length().min(1.0) / way.abs().max_element().max(f32::EPSILON))
}

pub fn speed_of_a_leap(metres: f32, walker: &Walker) -> f32 {
    (2.0 * FALLS_A_SECOND * walker.gravity.max(0.0) * metres).sqrt()
}

fn is_landed(world: &mut World, at: DVec3) {
    let mut led = world.resource_mut::<Led>();

    if led.own.is_some() {
        led.lands = Some(at);
    }
}

fn stands_in_the_plane_where_one_looked(
    world: &mut World,
    person: Entity,
    eyes: Entity,
    view: &View,
) {
    let above_the_feet = world
        .get::<Place>(eyes)
        .map_or(DVec3::ZERO, |place| DVec3::from(place.at));

    if world.get::<ChildOf>(person).is_none()
        && let Some(mut place) = world.get_mut::<Place>(person)
    {
        let at = view.position - above_the_feet * f64::from(place.scale);
        let lands = at.with_z(place.at[2]);

        place.at = lands.to_array();
        is_landed(world, lands);
    }
}

pub fn stands_where_one_flew(world: &mut World, eyes: Entity, view: &View) {
    let Some(person) = world.get::<ChildOf>(eyes).map(ChildOf::parent) else {
        return;
    };

    let is_flat = world
        .query_filtered::<(), (With<Flat>, With<Whole>)>()
        .iter(world)
        .next()
        .is_some();

    if is_flat {
        stands_in_the_plane_where_one_looked(world, person, eyes, view);

        return;
    }

    let toward = view.toward.normalize_or(Vec3::NEG_Z);
    let faces = Mat3::from_quat(Quat::from_rotation_y((-toward.x).atan2(-toward.z)))
        * Mat3::from_rotation_x(toward.y.clamp(-1.0, 1.0).asin());

    let above_the_feet = world
        .get::<Place>(eyes)
        .map_or(DVec3::ZERO, |place| DVec3::from(place.at));

    if let Some(mut place) = world.get_mut::<Place>(eyes) {
        *place = place.clone().turned_to(faces);
    }

    if world.get::<ChildOf>(person).is_none()
        && let Some(mut place) = world.get_mut::<Place>(person)
    {
        *place = Place {
            scale: place.scale,
            ..Standing::default().place_of(&Standing {
                at: view.position - above_the_feet * f64::from(place.scale),
                ..Standing::default()
            })
        };

        let lands = DVec3::from(place.at);

        is_landed(world, lands);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy_ecs::{entity::Entity, query::With};
    use laurus_input::{Acts, Input, Now, Player, TurnsBy};
    use laurus_physics::{Solid, Walker};
    use laurus_platform::{Event, Lean, Motion, PadButton, PadId, Position, Press, Side};
    use laurus_scene::{Flat, Id, Known, Place, Scene, View, Whole, Written};

    use super::{AIM, CrouchStays, Key, Person};
    use crate::game::{Bound, Game, Seat};

    const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

    fn id(id: &str) -> Id {
        Id::new(id).expect("an id")
    }

    fn at(at: [f64; 3]) -> Place {
        Place {
            at,
            ..Place::default()
        }
    }

    fn with_a_person_on_a_floor(is_played: bool) -> Game {
        let mut game = Game::default();
        let scene = Scene {
            entities: [
                (
                    id("floor"),
                    Written::default().with(&at([0.0, -0.5, 0.0])).with(&Solid {
                        size: [50.0, 1.0, 50.0],
                        ..Solid::default()
                    }),
                ),
                (
                    id("someone"),
                    Written::default()
                        .with(&at([0.0; 3]))
                        .with(&Walker::default())
                        .with(&Person {
                            is_played,
                            ..Person::default()
                        }),
                ),
                (
                    id("eyes"),
                    Written {
                        parent: Some(id("someone")),
                        ..Written::default()
                    }
                    .with(&at([0.0, 1.6, 0.0]))
                    .with(&View::default()),
                ),
            ]
            .into(),
            ..Scene::default()
        };

        game.begin(&scene).expect("it begins");
        game
    }

    fn press(game: &mut Game, key: Key, press: Press) {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::Key { key, press });
    }

    fn tap(game: &mut Game, key: Key) {
        press(game, key, Press::Pressed);
        game.advance(A_SIXTIETH);
        press(game, key, Press::Released);
        game.advance(A_SIXTIETH);
    }

    fn place(game: &Game, of: &str) -> Place {
        let entity = game
            .world
            .resource::<Known>()
            .entity(&id(of))
            .expect("it is known");

        game.world.get::<Place>(entity).expect("placed").clone()
    }

    #[test]
    fn a_person_is_taken_walked_and_left_again() {
        let mut game = with_a_person_on_a_floor(false);

        tap(&mut game, Key::KeyF);

        let seat = *game.world.resource::<Seat>();

        assert!(seat.watches.is_some());
        assert!(seat.holds_the_pointer);

        press(&mut game, Key::KeyW, Press::Pressed);

        for _ in 0..60 {
            game.advance(A_SIXTIETH);
        }

        press(&mut game, Key::KeyW, Press::Released);

        let walked = place(&game, "someone").at;

        assert!((-1.6..-1.2).contains(&walked[2]), "{walked:?}");

        tap(&mut game, Key::KeyF);

        assert_eq!(*game.world.resource::<Seat>(), Seat::default());
    }

    #[test]
    fn a_person_is_led_by_the_first_player_and_by_nobody_elses_pad() {
        let walked_by = |pad: PadId| {
            let mut game = with_a_person_on_a_floor(true);

            game.advance(A_SIXTIETH);

            let hears = |game: &mut Game, event: Event| {
                game.world.resource_mut::<Bound>().0.hear(&event);
            };

            game.world
                .resource_mut::<Bound>()
                .0
                .ask_for_players(Player::LAST);

            for pad in [1, 2].map(PadId) {
                for press in [Press::Pressed, Press::Released] {
                    hears(
                        &mut game,
                        Event::PadButton {
                            pad,
                            button: PadButton::Back,
                            press,
                        },
                    );
                }
            }

            hears(
                &mut game,
                Event::PadStick {
                    pad,
                    side: Side::Left,
                    to: Lean {
                        right: 0.0,
                        up: 1.0,
                    },
                },
            );

            for _ in 0..60 {
                game.advance(A_SIXTIETH);
            }

            place(&game, "someone").at[2]
        };

        assert!(walked_by(PadId(1)) < -1.2);
        assert!(walked_by(PadId(2)).abs() < 1e-6);
    }

    #[test]
    fn a_person_says_whether_crouching_is_held_or_pressed_once_whatever_the_game_does() {
        let crouches_after_a_tap = |said: Option<bool>| {
            let mut game = with_a_person_on_a_floor(true);

            game.world.insert_resource(CrouchStays(said));
            game.advance(A_SIXTIETH);
            tap(&mut game, Key::KeyC);
            game.advance(A_SIXTIETH);

            let mut walkers = game.world.query::<&Walker>();

            walkers.single(&game.world).expect("someone").crouches
        };

        assert!(!crouches_after_a_tap(None));
        assert!(!crouches_after_a_tap(Some(false)));
        assert!(crouches_after_a_tap(Some(true)));
    }

    #[test]
    fn who_is_played_sits_where_the_scene_stands_them_from_the_first_frame() {
        let mut game = with_a_person_on_a_floor(false);

        assert_eq!(*game.world.resource::<Seat>(), Seat::default());

        game = with_a_person_on_a_floor(true);
        game.advance(A_SIXTIETH);

        assert!(game.world.resource::<Seat>().watches.is_some());
        assert!(place(&game, "someone").at[2].abs() < 1e-6);
    }

    fn held_for_a_second(falls: bool, keys: &[Key]) -> [Place; 2] {
        let mut game = with_a_person_on_a_floor(true);

        let mut whole = game.world.query_filtered::<Entity, With<Whole>>();

        let whole = whole.single(&game.world).expect("a whole");

        game.world.entity_mut(whole).insert(Flat {
            falls,
            ..Flat::default()
        });
        game.advance(A_SIXTIETH);

        for key in keys {
            press(&mut game, *key, Press::Pressed);
        }

        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PointerPushed {
                by: Position { x: 300.0, y: 200.0 },
            });

        for _ in 0..60 {
            game.advance(A_SIXTIETH);
        }

        [place(&game, "someone"), place(&game, "eyes")]
    }

    #[test]
    fn someone_in_a_flat_scene_walks_across_the_picture_and_looks_straight_at_it() {
        let [across, eyes] = held_for_a_second(true, &[Key::KeyD, Key::KeyW]);
        let [over, _] = held_for_a_second(false, &[Key::KeyD, Key::KeyW]);

        assert!((1.2..1.6).contains(&across.at[0]), "{across:?}");
        assert!(
            across.at[1].abs() < 0.02 && across.at[2] == 0.0,
            "{across:?}"
        );
        assert_eq!((eyes.bearing, eyes.pitch), (0.0, 0.0));

        assert!((0.8..1.1).contains(&over.at[0]), "{over:?}");
        assert!((1.0..1.4).contains(&over.at[1]), "{over:?}");
    }

    #[test]
    fn eyes_turn_with_the_pad_by_the_share_asked_at_any_frame_rate_and_again_as_it_was_taped() {
        const SAMPLE: Duration = Duration::from_millis(4);
        const PAD: PadId = PadId(1);

        let turned = |degrees_a_second: f32| Event::PadMoved {
            pad: PAD,
            motion: Motion {
                radians_a_second: [0.0, -degrees_a_second.to_radians(), 0.0],
                gravity: [0.0, -1.0, 0.0],
                lasts: SAMPLE,
            },
        };

        for frames_a_second in [30, 60, 144] {
            let mut game = with_a_person_on_a_floor(true);
            let mut again = with_a_person_on_a_floor(true);
            let hears = |game: &mut Game, event: Event| {
                game.world.resource_mut::<Bound>().0.hear(&event);
            };

            game.world.resource_mut::<Bound>().0.turns_by(
                AIM,
                TurnsBy {
                    times: [0.5, -1.0],
                    acts: Some(Acts::Always),
                },
            );

            for _ in 0..300 {
                hears(&mut game, turned(0.0));
            }

            game.record();

            let mut heard = Duration::ZERO;
            let frame = Duration::from_secs(1) / frames_a_second;

            for number in 1..=frames_a_second * 2 {
                while heard < frame * number && heard < Duration::from_secs(2) {
                    hears(&mut game, turned(45.0));
                    heard += SAMPLE;
                }

                game.advance(frame);
            }

            for taped in game.recorded() {
                again.replay(&taped);
            }

            let eyes = place(&game, "eyes");
            let replayed = place(&again, "eyes");

            assert!((eyes.bearing - 45.0).abs() < 0.2, "{eyes:?}");
            assert!(eyes.pitch.abs() < 0.05, "{eyes:?}");
            assert_eq!(replayed.bearing, eyes.bearing);
        }
    }

    #[test]
    fn eyes_turn_with_what_the_pointer_does_and_the_walk_follows_them() {
        let mut game = with_a_person_on_a_floor(false);

        tap(&mut game, Key::KeyF);

        let asked = |looks: [f32; 2], walks: [f32; 2]| {
            Input::default()
                .with(
                    "look",
                    Now {
                        by: looks,
                        ..Now::default()
                    },
                )
                .with(
                    "walk",
                    Now {
                        held: true,
                        by: walks,
                        ..Now::default()
                    },
                )
        };
        let frame = |looks, walks| crate::game::Taped {
            passed: A_SIXTIETH,
            steps: vec![asked([0.0; 2], walks)],
            frame: asked(looks, walks),
            ..crate::game::Taped::default()
        };

        game.replay(&frame([90.0 / super::DEGREES_BY_ONE_UNIT, 1e6], [0.0; 2]));

        let eyes = place(&game, "eyes");

        assert!((eyes.bearing - 90.0).abs() < 1e-3, "{eyes:?}");
        assert!((eyes.pitch + super::HIGHEST_LOOK).abs() < 1e-3, "{eyes:?}");

        for _ in 0..60 {
            game.replay(&frame([0.0; 2], [0.0, 1.0]));
        }

        let walked = place(&game, "someone").at;

        assert!((1.2..1.6).contains(&walked[0]), "{walked:?}");
        assert!(walked[2].abs() < 1e-3, "{walked:?}");
    }
}
