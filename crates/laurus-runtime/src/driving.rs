use std::{collections::BTreeSet, iter, time::Duration};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{Has, Or, With},
    system::{Query, Res, ResMut},
    world::World,
};
use glam::{DVec3, Mat3, Vec3};
use laurus_input::{Context, Input, Player, Reads, Source};
use laurus_physics::{
    Boat, Driving, Flattened, Hands, Physics, Plane, Rolling, Rudder, Screw, Seating, Vehicle,
    Walker, Wheel, is_driven, stuff_met, turned_as_seen, wheels_of,
};
use laurus_platform::{Key, PadButton, Rumble, Side};
use laurus_scene::{Between, Clock, Part, Place, Standing, View, truly_standing};
use laurus_script::{Call, Deed, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_did};

use crate::{
    behind::VIEW_BEHIND,
    companions::{Companions, who_is_played_here},
    game::{Asked, Bound, Seat},
    net::{input::Gets, leading::Led},
    person::{ON_FOOT, Person},
    rumble::Rumbling,
    walk::{AIM, SWIVEL, aims, swivels},
};

pub const DRIVING: &str = "at-the-wheel";
pub const GETS_IN: &str = "get-in";

const GETS_OUT: &str = "get-out";
const THROTTLE: &str = "throttle";
const STEER: &str = "steer";
const HANDBRAKE: &str = "handbrake";
const SHIFTS_UP: &str = "shift-up";
const SHIFTS_DOWN: &str = "shift-down";
const LOOK: &str = "look";

pub const METRES_A_SEAT_IS_REACHED_FROM: f64 = 2.5;
const SLIP_FELT_FROM: f64 = 1.5;
const SLIP_FELT_WHOLLY_AT: f64 = 4.0;
const STRONGEST_RUMBLE_OF_A_SLIDE: f32 = 0.6;
const RUMBLE_OF_A_SLIDE_LASTS: Duration = Duration::from_millis(100);

const EACH_WHEEL: Gives = Gives::Table(&[
    ("wheel", Gives::Entity),
    ("touches", Gives::Flag),
    ("on", Gives::OrNothing(&Gives::Entity)),
    ("at", Gives::OrNothing(&Gives::Vector)),
    ("load", Gives::OrNothing(&Gives::Number)),
    ("slides_along", Gives::OrNothing(&Gives::Number)),
    ("slides_across", Gives::OrNothing(&Gives::Number)),
    ("made_of", Gives::OrNothing(&Gives::Text)),
]);
const CAR: (&str, Takes) = ("car", Takes::Entity);
const BOAT: (&str, Takes) = ("boat", Takes::Entity);
const CAR_OR_BOAT: (&str, Takes) = ("vehicle", Takes::Entity);
const SOMEONE: (&str, Takes) = ("person", Takes::Entity);

pub fn gets_in() -> Reads {
    gets_in_or_out()
}

fn gets_in_or_out() -> Reads {
    Reads::button([Source::from(Key::KeyE), PadButton::West.into()])
}

pub fn driving() -> Context {
    let [left, right, ..] = Source::four_ways_of(Side::Left);

    Context::default()
        .with(LOOK, Reads::Push { times: 1.0 })
        .with(SWIVEL, swivels())
        .with(AIM, aims(Vec::new()))
        .with(
            THROTTLE,
            Reads::between(
                [
                    Source::from(Key::KeyS),
                    Key::ArrowDown.into(),
                    Source::Trigger(Side::Left),
                ],
                [
                    Source::from(Key::KeyW),
                    Key::ArrowUp.into(),
                    Source::Trigger(Side::Right),
                ],
            ),
        )
        .with(
            STEER,
            Reads::between(
                [Source::from(Key::KeyA), Key::ArrowLeft.into(), left],
                [Source::from(Key::KeyD), Key::ArrowRight.into(), right],
            ),
        )
        .with(
            HANDBRAKE,
            Reads::button([Source::from(Key::Space), PadButton::South.into()]),
        )
        .with(
            SHIFTS_UP,
            Reads::button([Source::from(Key::KeyR), PadButton::RightShoulder.into()]),
        )
        .with(
            SHIFTS_DOWN,
            Reads::button([Source::from(Key::KeyF), PadButton::LeftShoulder.into()]),
        )
        .with(GETS_OUT, gets_in_or_out())
        .with(
            VIEW_BEHIND,
            Reads::button([Source::from(Key::KeyV), PadButton::RightStick.into()]),
        )
}

pub fn standing(world: &World, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
}

fn above(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    iter::successors(world.get::<ChildOf>(entity), |above| {
        world.get::<ChildOf>(above.parent())
    })
    .map(ChildOf::parent)
}

fn below(world: &World, entity: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut to_see = vec![entity];

    while let Some(entity) = to_see.pop() {
        for child in world.get::<Children>(entity).into_iter().flatten() {
            found.push(*child);
            to_see.push(*child);
        }
    }

    found
}

fn eyes_of(world: &World, person: Entity) -> Option<Entity> {
    below(world, person)
        .into_iter()
        .find(|below| world.get::<View>(*below).is_some())
}

pub fn vehicle_above(world: &World, seat: Entity) -> Option<Entity> {
    above(world, seat).find(|above| is_driven(world, *above))
}

pub fn seat_of(world: &World, person: Entity) -> Option<Entity> {
    world
        .get::<ChildOf>(person)
        .map(ChildOf::parent)
        .filter(|seat| world.get::<Seating>(*seat).is_some())
}

pub fn vehicle_driven_by(world: &World, person: Entity) -> Option<Entity> {
    seat_of(world, person)
        .filter(|seat| {
            world
                .get::<Seating>(*seat)
                .is_some_and(|seating| seating.drives)
        })
        .and_then(|seat| vehicle_above(world, seat))
}

pub fn driver_of(world: &World, vehicle: Entity) -> Option<Entity> {
    if !is_driven(world, vehicle) {
        return None;
    }

    below(world, vehicle).into_iter().find(|below| {
        world.get::<Person>(*below).is_some() && vehicle_driven_by(world, *below) == Some(vehicle)
    })
}

fn is_taken(world: &World, seat: Entity) -> bool {
    world
        .get::<Children>(seat)
        .into_iter()
        .flatten()
        .any(|below| world.get::<Walker>(*below).is_some())
}

pub fn nearest_free_seat(world: &mut World, person: Entity, reach: f64) -> Option<Entity> {
    let from = standing(world, eyes_of(world, person).unwrap_or(person)).at;
    let mut seats = world.query_filtered::<Entity, With<Seating>>();

    seats
        .iter(world)
        .filter(|seat| !is_taken(world, *seat))
        .map(|seat| (seat, standing(world, seat).at.distance(from)))
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|(_, near), (_, far)| near.total_cmp(far))
        .map(|(seat, _)| seat)
}

fn is_put(world: &mut World, entity: Entity, place: Place) {
    if let Some(mut between) = world.get_mut::<Between>(entity) {
        between.before = place.clone();
    }

    world.entity_mut(entity).insert(place);
}

fn bearing_of(standing: &Standing) -> f32 {
    let ahead = standing.toward(Vec3::NEG_Z);

    ahead.x.atan2(-ahead.z).to_degrees()
}

pub fn sits_down(world: &mut World, person: Entity, seat: Entity) -> bool {
    if is_taken(world, seat) || seat_of(world, person).is_some() {
        return false;
    }

    let scale = world.get::<Place>(person).map_or(1.0, |place| place.scale);
    let eyes = eyes_of(world, person);
    let is_seen_whole = Plane::of_the_world(world).is_some();
    let from_the_feet = eyes.filter(|_| !is_seen_whole).map_or(DVec3::ZERO, |eyes| {
        let feet = standing(world, person);

        DVec3::from(feet.place_of(&standing(world, eyes)).at)
    });

    if let Some(eyes) = eyes
        && let Some(place) = world.get::<Place>(eyes).cloned()
    {
        is_put(
            world,
            eyes,
            Place {
                bearing: 0.0,
                pitch: 0.0,
                roll: 0.0,
                ..place
            },
        );
    }

    if let Some(mut walker) = world.get_mut::<Walker>(person) {
        walker.crouches = false;
        walker.is_low = false;
    }

    world.entity_mut(person).insert(ChildOf(seat));
    is_put(
        world,
        person,
        Place {
            at: (-from_the_feet * f64::from(scale)).to_array(),
            scale,
            ..Place::default()
        },
    );

    true
}

pub fn stands_up(world: &mut World, person: Entity) -> bool {
    let Some(seat) = seat_of(world, person) else {
        return false;
    };

    let out = world
        .get::<Seating>(seat)
        .map_or([0.0; 3], |seating| seating.out);
    let seated = standing(world, seat);

    let feet = seated.with(&Place {
        at: out,
        ..Place::default()
    });
    let car = vehicle_above(world, seat);
    let under = car.and_then(|car| world.get::<ChildOf>(car).map(ChildOf::parent));
    let scale = world.get::<Place>(person).map_or(1.0, |place| place.scale);
    let standing_under = under.map_or_else(Standing::default, |under| standing(world, under));

    let stood = standing_under.place_of(&Standing {
        at: feet.at,
        turned: standing_under.turned,
    });

    if let Some(eyes) = eyes_of(world, person)
        && let Some(place) = world.get::<Place>(eyes).cloned()
    {
        is_put(
            world,
            eyes,
            Place {
                bearing: (place.bearing + bearing_of(&seated)).rem_euclid(360.0),
                ..place
            },
        );
    }

    match under {
        Some(under) => {
            world.entity_mut(person).insert(ChildOf(under));
        }

        None => {
            world.entity_mut(person).remove::<ChildOf>();
        }
    }

    is_put(
        world,
        person,
        Place {
            at: stood.at,
            scale,
            ..Place::default()
        },
    );

    if let Some(mut driving) = car.and_then(|car| world.get_mut::<Driving>(car)) {
        driving.lets_go();
    }

    true
}

pub fn people_get_in_and_out(world: &mut World) {
    for (player, person) in who_is_played_here(world) {
        gets_in_or_out_as_asked(world, player, person);
    }
}

fn seat_within_reach(world: &mut World, person: Entity) -> Option<Entity> {
    nearest_free_seat(world, person, METRES_A_SEAT_IS_REACHED_FROM)
}

pub fn getting_in_is_passed_over_where_no_seat_is_in_reach(world: &mut World) {
    let without_a_seat: BTreeSet<Player> = who_is_played_here(world)
        .into_iter()
        .filter(|(_, person)| {
            seat_of(world, *person).is_none() && seat_within_reach(world, *person).is_none()
        })
        .map(|(player, _)| player)
        .collect();

    world
        .resource_mut::<Bound>()
        .0
        .pass_over_for(ON_FOOT, GETS_IN, &without_a_seat);
}

fn gets_in_or_out_as_asked(world: &mut World, player: Player, person: Entity) {
    let asked = world.resource::<Asked>().0.of(player);
    let [wants_in, wants_out] = [GETS_IN, GETS_OUT].map(|action| asked.pressed(action));

    if !wants_in && !wants_out {
        return;
    }

    let gets = if seat_of(world, person).is_some() {
        (wants_out && stands_up(world, person)).then_some(Gets::Out)
    } else if wants_in && let Some(seat) = seat_within_reach(world, person) {
        sits_down(world, person, seat).then_some(Gets::In)
    } else {
        None
    };

    let mut led = world.resource_mut::<Led>();

    if gets.is_some() && led.own.is_some() {
        led.gets = gets;
    }
}

pub fn hands_of(asked: &Input) -> Hands {
    Hands {
        throttle: asked.along(THROTTLE),
        steer: asked.along(STEER),
        handbrake: asked.held(HANDBRAKE),
        shifts: i8::from(asked.pressed(SHIFTS_UP)) - i8::from(asked.pressed(SHIFTS_DOWN)),
    }
}

pub(crate) type People<'w, 's> = Query<'w, 's, (), With<Person>>;
pub(crate) type IsDriven = Or<(With<Vehicle>, With<Boat>)>;
type Vehicles<'w, 's> = Query<'w, 's, (), IsDriven>;

pub(crate) fn driven_by_who_is_played(
    seat: &Seat,
    above: &Query<'_, '_, &ChildOf>,
    people: &People<'_, '_>,
    seats: &Query<'_, '_, &Seating>,
    vehicles: &Vehicles<'_, '_>,
) -> Option<Entity> {
    let eyes = seat.watches?;
    let person = above
        .iter_ancestors(eyes)
        .find(|above| people.contains(*above))?;

    driven_by(person, above, seats, vehicles)
}

fn driven_by(
    person: Entity,
    above: &Query<'_, '_, &ChildOf>,
    seats: &Query<'_, '_, &Seating>,
    vehicles: &Vehicles<'_, '_>,
) -> Option<Entity> {
    let seated = above
        .get(person)
        .ok()
        .map(ChildOf::parent)
        .filter(|seat| seats.get(*seat).is_ok_and(|seating| seating.drives))?;

    above
        .iter_ancestors(seated)
        .find(|above| vehicles.contains(*above))
}

pub fn the_driver_drives(
    (asked, seat, companions): (Res<'_, Asked>, Res<'_, Seat>, Res<'_, Companions>),
    above: Query<'_, '_, &ChildOf>,
    (people, seats, vehicles): (People<'_, '_>, Query<'_, '_, &Seating>, Vehicles<'_, '_>),
    mut cars: Query<'_, '_, (Option<&Vehicle>, &mut Driving), IsDriven>,
) {
    let by_the_first = driven_by_who_is_played(&seat, &above, &people, &seats, &vehicles)
        .map(|car| (Player::FIRST, car));
    let by_others = companions.people().filter_map(|(player, person)| {
        Some((player, driven_by(person, &above, &seats, &vehicles)?))
    });

    for (player, car) in by_the_first.into_iter().chain(by_others) {
        if let Ok((vehicle, mut driving)) = cars.get_mut(car) {
            driving.is_handled(&hands_of(asked.0.of(player)), vehicle);
        }
    }
}

pub fn the_driver_feels_the_road(
    (seat, companions): (Res<'_, Seat>, Res<'_, Companions>),
    above: Query<'_, '_, &ChildOf>,
    (people, seats, vehicles): (People<'_, '_>, Query<'_, '_, &Seating>, Vehicles<'_, '_>),
    wheels: Wheels<'_, '_>,
    mut rumbling: ResMut<'_, Rumbling>,
) {
    let by_the_first = driven_by_who_is_played(&seat, &above, &people, &seats, &vehicles)
        .map(|car| (Player::FIRST, car));
    let by_others = companions.people().filter_map(|(player, person)| {
        Some((player, driven_by(person, &above, &seats, &vehicles)?))
    });

    for (player, car) in by_the_first.into_iter().chain(by_others) {
        if let Some(rumble) = felt_of_the_road(car, &above, &vehicles, &wheels) {
            rumbling.is_felt_by(player, rumble);
        }
    }
}

type Wheels<'w, 's> = Query<'w, 's, (Entity, &'static Rolling), With<Wheel>>;

fn felt_of_the_road(
    car: Entity,
    above: &Query<'_, '_, &ChildOf>,
    vehicles: &Vehicles<'_, '_>,
    wheels: &Wheels<'_, '_>,
) -> Option<Rumble> {
    let slip = wheels
        .iter()
        .filter(|(wheel, rolling)| {
            rolling.touches
                && above
                    .iter_ancestors(*wheel)
                    .find(|above| vehicles.contains(*above))
                    == Some(car)
        })
        .map(|(_, rolling)| rolling.slip)
        .fold(0.0, f64::max);
    let share = ((slip - SLIP_FELT_FROM) / (SLIP_FELT_WHOLLY_AT - SLIP_FELT_FROM)).clamp(0.0, 1.0);

    (share > 0.0).then_some(Rumble {
        low: STRONGEST_RUMBLE_OF_A_SLIDE * share as f32,
        high: 0.5 * STRONGEST_RUMBLE_OF_A_SLIDE * share as f32,
        lasts: RUMBLE_OF_A_SLIDE_LASTS,
    })
}

type Turning<'a> = (
    Entity,
    &'a Rolling,
    &'a Place,
    Option<&'a Between>,
    &'a ChildOf,
    Has<Screw>,
);
type IsTurned = Or<(With<Wheel>, With<Screw>, With<Rudder>)>;

fn as_shown(rolling: &Rolling, share: f64) -> (f64, f64, f64) {
    let between = |was: f64, is: f64| was + (is - was) * share;

    (
        between(rolling.was_sunk, rolling.sunk),
        between(rolling.was_steered, rolling.steered),
        rolling.turned - rolling.turned_last * (1.0 - share),
    )
}

pub fn wheels_turn(
    clock: Res<'_, Clock>,
    flattened: Flattened<'_, '_>,
    wheels: Query<'_, '_, Turning<'_>, IsTurned>,
    below: Query<'_, '_, &Children>,
    places: Query<'_, '_, (&Place, Option<&Between>)>,
    mut stood: Query<'_, '_, &mut Standing>,
) {
    let share = clock.share_of_a_step;
    let plane = flattened.plane();
    let turned_about =
        |axis: DVec3, radians: f64| Mat3::from_quat(turned_as_seen(plane, axis, radians).as_quat());

    for (entity, rolling, place, between, above, is_a_screw) in &wheels {
        let Ok(under) = stood.get(above.parent()).copied() else {
            continue;
        };

        let hub = under.with_what_is_shown(place, between, share);
        let (sunk, steered, turned) = as_shown(rolling, f64::from(share));

        let spins_about = if is_a_screw { DVec3::Z } else { DVec3::X };

        let shown = Standing {
            at: hub.at + hub.toward(Vec3::Y).as_dvec3() * sunk,
            turned: hub.turned
                * turned_about(DVec3::Y, steered)
                * turned_about(spins_about, -turned),
        };
        let mut to_stand = vec![(entity, shown)];

        while let Some((entity, stands)) = to_stand.pop() {
            if let Ok(mut standing) = stood.get_mut(entity)
                && *standing != stands
            {
                *standing = stands;
            }

            for child in below.get(entity).into_iter().flatten() {
                let stands = places.get(*child).map_or(stands, |(place, between)| {
                    stands.with_what_is_shown(place, between, share)
                });

                to_stand.push((*child, stands));
            }
        }
    }
}

fn with_a<P: Part>(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let entity = call.entity(0)?;
    let found = world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    if found.get::<P>().is_none() {
        return Err(Refusal::Without { part: P::NAME });
    }

    Ok(entity)
}

fn of_a_car_or_a_boat(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    with_a::<Boat>(world, call).or_else(|_| with_a::<Vehicle>(world, call))
}

fn driving_of(world: &World, call: &Call<'_>) -> Result<Driving, Refusal> {
    let driven = of_a_car_or_a_boat(world, call)?;

    Ok(world.get::<Driving>(driven).copied().unwrap_or_default())
}

fn touching<P: Part>(world: &World, call: &Call<'_>) -> Result<Said, Refusal> {
    let driven = with_a::<P>(world, call)?;
    let touching = world
        .get::<Driving>(driven)
        .map_or(0, |driving| driving.touching);

    Ok(Said::Count(i64::from(touching)))
}

fn wheels(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let car = with_a::<Vehicle>(world, call)?;
    let is_flat = world
        .get_resource::<Physics>()
        .is_some_and(|physics| physics.plane().is_some());

    Ok(Said::List(
        wheels_of(world, car)
            .into_iter()
            .map(|(wheel, rolling)| said_of_a_wheel(world, wheel, rolling, is_flat))
            .collect(),
    ))
}

fn said_of_a_wheel(world: &World, wheel: Entity, rolling: Rolling, is_flat: bool) -> Said {
    let mut said = vec![
        ("wheel", Said::Entity(wheel)),
        ("touches", Said::Flag(rolling.touches)),
    ];

    if rolling.touches {
        let depth = is_flat.then(|| standing(world, wheel).at.z);
        let at = rolling.met_at.with_z(depth.unwrap_or(rolling.met_at.z));
        let ground = rolling
            .stands_on
            .filter(|ground| world.get_entity(*ground).is_ok());

        let made_of = ground
            .and_then(|ground| stuff_met(world, ground, rolling.met_at))
            .map(|sounds| ("made_of", Said::Text(sounds.name().to_owned())));

        said.extend(ground.map(|ground| ("on", Said::Entity(ground))));
        said.extend(made_of);
        said.extend([
            ("at", Said::Vector(at)),
            ("load", Said::Number(rolling.load)),
            ("slides_along", Said::Number(rolling.slides_along)),
            ("slides_across", Said::Number(rolling.slides_across)),
        ]);
    }

    Said::Table(
        said.into_iter()
            .map(|(name, said)| (name.to_owned(), said))
            .collect(),
    )
}

fn between_ends(call: &Call<'_>, index: usize, least: f64) -> Result<f32, Refusal> {
    let number = call.number(index)?;

    if number.is_finite() {
        Ok(number.clamp(least, 1.0) as f32)
    } else {
        Err(call.refusal(index, Takes::Number))
    }
}

fn drive(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let car = of_a_car_or_a_boat(world, call)?;
    let throttle = between_ends(call, 1, -1.0)?;
    let steer = between_ends(call, 2, -1.0)?;
    let brake = between_ends(call, 3, 0.0)?;
    let handbrake = if call.count() > 4 {
        Some(call.flag(4)?)
    } else {
        None
    };

    let mut car = world.entity_mut(car);

    let mut driving = car.entry::<Driving>().or_default();

    let mut driving = driving.get_mut();

    driving.throttle = throttle;
    driving.steer = steer;
    driving.brake = brake;
    driving.handbrake = handbrake.unwrap_or(driving.handbrake && throttle <= 0.0);

    Ok(Said::Nothing)
}

fn shift(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let car = with_a::<Vehicle>(world, call)?;
    let gear = call.number(1)?;

    if !gear.is_finite() {
        return Err(call.refusal(1, Takes::Number));
    }

    let Some(vehicle) = world.get::<Vehicle>(car).cloned() else {
        return Err(Refusal::Gone);
    };
    let mut car = world.entity_mut(car);

    let mut driving = car.entry::<Driving>().or_default();

    driving
        .get_mut()
        .shifts_to(&vehicle, gear.round().clamp(-1.0, 1000.0) as i32);

    Ok(Said::Nothing)
}

fn driver(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let car = of_a_car_or_a_boat(world, call)?;

    Ok(driver_of(world, car).map_or(Said::Nothing, Said::Entity))
}

fn a_walker(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    with_a::<Walker>(world, call)
}

fn get_in(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let person = a_walker(world, call)?;
    let seat = call.entity(1)?;

    if world.get_entity(seat).is_err() {
        return Err(Refusal::Gone);
    }

    if world.get::<Seating>(seat).is_none() {
        return Err(Refusal::Without {
            part: Seating::NAME,
        });
    }

    let sits = sits_down(world, person, seat);

    if sits {
        a_script_did(world, Deed::HungElsewhere(person));
    }

    Ok(Said::Flag(sits))
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "drive",
        takes: &[
            CAR_OR_BOAT,
            ("throttle", Takes::Number),
            ("steer", Takes::Number),
            ("brake", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Drives a vehicle: the throttle from -1 to 1, below 0 braking and then backing, the steer from -1, wholly left, to 1, wholly right, and the brake from 0 to 1; what is asked holds until it is asked again, and a throttle lets the handbrake go. A boat is driven alike, its throttle below 0 turning its screws the other way, and has no brake.",
        example: "drive(find(\"car\"), 1.0, 0.0, 0.0);",
        does: drive,
    },
    Verb {
        name: "drive",
        takes: &[
            CAR_OR_BOAT,
            ("throttle", Takes::Number),
            ("steer", Takes::Number),
            ("brake", Takes::Number),
            ("handbrake", Takes::Flag),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Drives a vehicle as the four taking one does, with the handbrake pulled or let go.",
        example: "drive(find(\"car\"), 0.0, 0.0, 0.0, true);",
        does: drive,
    },
    Verb {
        name: "gear",
        takes: &[CAR_OR_BOAT],
        gives: Gives::Count,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The gear a vehicle is in: -1 backs, 0 is none and 1 is the lowest ahead, the only one of a boat.",
        example: "let gear = gear(find(\"car\"));",
        does: |world, call| Ok(Said::Count(i64::from(driving_of(world, call)?.gear))),
    },
    Verb {
        name: "shift",
        takes: &[CAR, ("gear", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Shifts a vehicle into a gear, from -1 to its highest; one that shifts by itself goes on choosing its gear after.",
        example: "shift(find(\"car\"), 2);",
        does: shift,
    },
    Verb {
        name: "rpm",
        takes: &[CAR_OR_BOAT],
        gives: Gives::Number,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How fast the engine of a vehicle or a boat turns, in turns a minute.",
        example: "let revs = rpm(find(\"car\"));",
        does: |world, call| Ok(Said::Number(f64::from(driving_of(world, call)?.rpm))),
    },
    Verb {
        name: "speed",
        takes: &[CAR_OR_BOAT],
        gives: Gives::Number,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How fast a vehicle or a boat goes ahead, in metres a second, below 0 backing.",
        example: "if speed(find(\"car\")) > 20.0 {\n    print(\"too fast\");\n}",
        does: |world, call| Ok(Said::Number(f64::from(driving_of(world, call)?.speed))),
    },
    Verb {
        name: "wheels_touching",
        takes: &[CAR],
        gives: Gives::Count,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How many of a vehicle's wheels touch the ground.",
        example: "let flying = wheels_touching(find(\"car\")) == 0;",
        does: |world, call| touching::<Vehicle>(world, call),
    },
    Verb {
        name: "wheels",
        takes: &[CAR],
        gives: Gives::List(&EACH_WHEEL),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Each wheel of a vehicle, front to back and left to right: the wheel and whether it touches, and of one that does what it stands on and what that sounds like, where, the newtons it carries, and how fast it slides along, forward of its rolling, and across, to the right, in metres a second.",
        example: "for wheel in wheels(find(\"car\")) {\n    if wheel.touches && wheel.slides_across.abs() > 2.0 {\n        print(wheel.load);\n    }\n}",
        does: wheels,
    },
    Verb {
        name: "screws_under_water",
        takes: &[BOAT],
        gives: Gives::Count,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How many of a boat's screws are under water, where alone they push.",
        example: "let aground = screws_under_water(find(\"boat\")) == 0;",
        does: |world, call| touching::<Boat>(world, call),
    },
    Verb {
        name: "driver",
        takes: &[CAR_OR_BOAT],
        gives: Gives::OrNothing(&Gives::Entity),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Who sits in a seat that drives the vehicle or the boat, or () where nobody does.",
        example: "let nobody_drives = driver(find(\"car\")) == ();",
        does: driver,
    },
    Verb {
        name: "get_in",
        takes: &[SOMEONE, ("seat", Takes::Entity)],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Sits a walker in a seat, its eyes where the seat is; false where the seat is taken or the walker already sits.",
        example: "get_in(find(\"guard\"), find(\"seat\"));",
        does: get_in,
    },
    Verb {
        name: "get_out",
        takes: &[SOMEONE],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Stands a walker up out of the seat it sits in, where the seat says, the vehicle left with its handbrake pulled; false where it sat nowhere.",
        example: "get_out(find(\"guard\"));",
        does: |world, call| {
            let person = a_walker(world, call)?;

            let stands = stands_up(world, person);

            if stands {
                a_script_did(world, Deed::HungElsewhere(person));
            }

            Ok(Said::Flag(stands))
        },
    },
];

#[cfg(test)]
mod afloat;
#[cfg(test)]
mod flat;
#[cfg(test)]
mod following;
#[cfg(test)]
mod telling;
#[cfg(test)]
mod tests;
