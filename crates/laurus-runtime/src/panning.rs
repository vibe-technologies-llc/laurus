mod asked;
mod edges;
mod stands;

use bevy_ecs::{component::Component, entity::Entity, hierarchy::ChildOf, world::World};
use glam::DVec2;
use laurus_physics::Walker;
use laurus_render::{Flat, View};
use laurus_scene::{self as scene, AnyOf, Clock, Curve, Id, Kind, Known, Place, truly_standing};
use laurus_script::{Gives, Refuses, Said, Takes, Verb};
use toml::{Table, Value};

pub use self::asked::{CutsAsked, MOST_CUTS_TOLD_AT_ONCE, cuts_as_told_by_the_host};
use self::{
    asked::cuts_as_asked_here,
    edges::Edges,
    stands::{Eased, Stands, middle_of},
};
use crate::{
    companions::who_is_played_here, game::STEP, interface::Pointing, net::righting::Taken,
    regions::where_it_truly_is, stage::flat_of,
};

const SHARE_OF_THE_HEIGHT_THAT_IS_A_JUMP: f64 = 0.5;
const SECONDS_TO_TURN_TO_ANOTHER: f64 = 0.6;
const LEAST_METRES_A_SECOND_LOOKED_AHEAD_OF: f64 = 0.3;
const SHARE_OF_THE_MARGIN_NEVER_GIVEN_UP: f64 = 0.5;
const MOST_OF_HALF_A_PICTURE_KEPT_CLEAR: f64 = 0.5;
const MOST_EDGES_LEFT: usize = 4;
const LEAST_ASPECT: f64 = 1e-3;
const FARTHEST: f64 = 1e7;

const METRES: Kind = Kind::number(0.0, 1e4, "m");
const SECONDS: Kind = Kind::number(0.0, 10.0, "s");
const SIDE: Kind = Kind::number(-FARTHEST, FARTHEST, "m");

const TOWARD: &str = "toward";
const HELD: &str = "held";
const MIDDLE: &str = "middle";
const AHEAD: &str = "ahead";
const APART: &str = "apart";

scene::part! {
    "pans" => Pans says "Makes a view of a flat scene follow at its ease: whom it follows has room to move, it comes up to them softly, may look ahead the way they go and shows nothing past the edges of a level." {
        follows: String = String::new(), Kind::Entities, "Whom it follows, one a line and all of them in one picture; nothing follows whoever plays at this screen, or what it hangs from while nobody does.";
        room_across: f32 = 1.0, METRES, "How far whom it follows goes to either side before it goes along, in metres.";
        room_up: f32 = 1.0, METRES, "How far whom it follows goes up or down before it goes along, in metres.";
        after: f32 = 0.2, SECONDS, "How many seconds it stays behind to either side; 0 goes along at once.";
        after_up: f32 = 0.2, SECONDS, "How many seconds it stays behind up and down; 0 goes along at once.";
        ahead: f32 = 0.0, METRES, "How far it looks ahead to the side whom it follows goes to, in metres, and goes on looking there once they stand.";
        ahead_up: f32 = 0.0, METRES, "How far it looks ahead up or down, whichever way whom it follows goes, in metres.";
        turns: f32 = 0.5, SECONDS, "How many seconds it stays behind as it looks the other way once they turn.";
        draws_back: Option<f32> = None, Kind::number(0.01, 1e5, "m"), "The most metres it shows from bottom to top to have all it follows in one picture; nothing keeps to the height it has.";
        margin: f32 = 1.0, METRES, "How much room it leaves around whom it follows as it draws back, in metres; half of that is left however fast they go.";
        within: String = String::new(), Kind::Entity, "The entity whose box it shows nothing past: a tilemap, a shape or a solid, as wide and high as it says; nothing sets no edges but those said here.";
        left: Option<f64> = None, SIDE, "Where the level ends to the left, in metres across the world; nothing leaves it to the box.";
        right: Option<f64> = None, SIDE, "Where the level ends to the right, in metres across the world; nothing leaves it to the box.";
        bottom: Option<f64> = None, SIDE, "Where the level ends at the bottom, in metres up the world; nothing leaves it to the box.";
        top: Option<f64> = None, SIDE, "Where the level ends at the top, in metres up the world; nothing leaves it to the box.";
    },
    shown: {
        "" [
            follows as "Follows",
        ]
        "Room to move" [
            room_across as "Across" in 0.0 .. 10.0,
            room_up as "Up" in 0.0 .. 10.0,
        ]
        "Lag" [
            after as "Across" in 0.0 .. 2.0,
            after_up as "Up" in 0.0 .. 2.0,
        ]
        "Look ahead" [
            ahead as "Across" in 0.0 .. 10.0,
            ahead_up as "Up" in 0.0 .. 10.0,
            turns as "Turns over" in 0.0 .. 2.0,
        ]
        "Several in one picture" [
            draws_back as "Height at most" in 1.0 .. 50.0,
            margin as "Around them" in 0.0 .. 5.0,
        ]
        "Edges" [
            within as "Within",
            left,
            right,
            bottom,
            top,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomToPan {
    pub moves_in: [DVec2; 2],
    pub least: [Option<f64>; 2],
    pub most: [Option<f64>; 2],
}

struct Followed {
    each: Vec<(Entity, DVec2)>,
    offset: DVec2,
    about: [DVec2; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Strays {
    by: [DVec2; 2],
    offset: DVec2,
    since: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Left {
    edges: Edges,
    since: f64,
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Panned {
    before: Stands,
    now: Stands,
    toward: DVec2,
    of: Vec<(Entity, DVec2)>,
    about: [DVec2; 2],
    offset: DVec2,
    strays: Option<Strays>,
    edges: Edges,
    left: Vec<Left>,
    cuts: u32,
    is_to_cut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goes {
    On,
    OverToOthers,
    ToWhereTheyJumped,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    middle: DVec2,
    high: f64,
}

impl Pans {
    fn room(&self) -> DVec2 {
        DVec2::new(self.room_across.into(), self.room_up.into())
    }

    fn after(&self) -> [f64; 2] {
        [self.after, self.after_up].map(f64::from)
    }

    fn looks_ahead(&self) -> DVec2 {
        DVec2::new(self.ahead.into(), self.ahead_up.into())
    }
}

fn is_over(since: f64) -> bool {
    since >= SECONDS_TO_TURN_TO_ANOTHER
}

fn turned_by(since: f64) -> f64 {
    Curve::InOut.at((since / SECONDS_TO_TURN_TO_ANOTHER).clamp(0.0, 1.0))
}

fn box_of(each: &[(Entity, DVec2)]) -> [DVec2; 2] {
    let places = || each.iter().map(|(_, at)| *at);

    [
        places().fold(DVec2::INFINITY, DVec2::min),
        places().fold(DVec2::NEG_INFINITY, DVec2::max),
    ]
}

fn kept_in((at, half): (f64, f64), [least, most]: [f64; 2]) -> f64 {
    let [leftmost, rightmost] = [most - half, least + half];

    if leftmost > rightmost {
        f64::midpoint(least, most)
    } else {
        at.clamp(leftmost, rightmost)
    }
}

impl Strays {
    fn left(&self) -> ([DVec2; 2], DVec2) {
        let left = 1.0 - turned_by(self.since);

        (self.by.map(|by| by * left), self.offset * left)
    }
}

impl Panned {
    fn begun(followed: Followed, edges: Edges, cuts: u32) -> Self {
        let stands = Stands::begun(box_of(&followed.each), followed.offset);

        Self {
            before: stands,
            now: stands,
            toward: DVec2::ZERO,
            of: followed.each,
            about: followed.about,
            offset: followed.offset,
            strays: None,
            edges,
            left: Vec::new(),
            cuts,
            is_to_cut: false,
        }
    }

    fn comes_back(&self, followed: Followed, edges: Edges, (room, high): (DVec2, f64)) -> Self {
        let left_behind =
            (middle_of(box_of(&followed.each)) - self.now.held).abs() - room - DVec2::splat(high);

        if left_behind.max_element() > 0.0 {
            return Self::begun(followed, edges, self.cuts);
        }

        let now = Stands {
            places: box_of(&followed.each),
            ..self.now
        };

        Self {
            before: now,
            now,
            of: followed.each,
            about: followed.about,
            offset: followed.offset,
            edges,
            ..self.clone()
        }
    }

    fn goes(&self, each: &[(Entity, DVec2)], high: f64) -> Goes {
        let far = high * SHARE_OF_THE_HEIGHT_THAT_IS_A_JUMP;
        let went = each.iter().filter_map(|(entity, at)| {
            let (_, was) = self.of.iter().find(|(was, _)| was == entity)?;

            Some(at.distance(*was))
        });

        let of_both = went.clone().count();
        let jumped = went.filter(|went| *went > far).count();
        let is_beside = || middle_of(box_of(each)).distance(middle_of(self.now.places)) <= high;

        if self.is_to_cut {
            Goes::ToWhereTheyJumped
        } else if of_both == 0 && is_beside() {
            Goes::OverToOthers
        } else if jumped == of_both {
            Goes::ToWhereTheyJumped
        } else if jumped > 0 || of_both != self.of.len() || of_both != each.len() {
            Goes::OverToOthers
        } else {
            Goes::On
        }
    }

    fn leaves(&self, edges: &Edges, seconds: f64) -> Vec<Left> {
        let leaves = edges.leap_from(&self.edges).then_some(Left {
            edges: self.edges,
            since: 0.0,
        });
        let mut left: Vec<Left> = self
            .left
            .iter()
            .copied()
            .chain(leaves)
            .map(|left| Left {
                since: left.since + seconds,
                ..left
            })
            .collect();

        let last_over = left.iter().rposition(|left| is_over(left.since));
        let too_many = left.len().saturating_sub(MOST_EDGES_LEFT);

        left.drain(..last_over.map_or(0, |last| last + 1).max(too_many));
        left
    }

    fn a_step_on(
        &self,
        (followed, edges): (Followed, Edges),
        pans: &Pans,
        goes: Goes,
        seconds: f64,
    ) -> Self {
        let truly = box_of(&followed.each);
        let strays = if goes == Goes::OverToOthers {
            Some(Strays {
                by: [0, 1].map(|end| self.now.places[end] - truly[end]),
                offset: self.offset - followed.offset,
                since: seconds,
            })
        } else {
            self.strays
                .map(|strays| Strays {
                    since: strays.since + seconds,
                    ..strays
                })
                .filter(|strays| !is_over(strays.since))
        };

        let (left, offset) = strays.map_or(Default::default(), |strays| strays.left());
        let offset = followed.offset + offset;
        let places = [0, 1].map(|end| truly[end] + left[end]);
        let middle = middle_of(places);
        let held = self
            .now
            .held
            .clamp(middle - pans.room(), middle + pans.room());

        let went = held - self.now.held;
        let least = LEAST_METRES_A_SECOND_LOOKED_AHEAD_OF * seconds;

        let toward = DVec2::from_array([0, 1].map(|axis| {
            if strays.is_none() && went[axis].abs() >= least {
                went[axis].signum()
            } else {
                self.toward[axis]
            }
        }));

        let after = pans.after();
        let turns = [f64::from(pans.turns); 2];

        let now = Stands {
            places,
            held,
            middle: self.now.middle.toward(held + offset, after, seconds),
            ahead: self
                .now
                .ahead
                .toward(toward * pans.looks_ahead(), turns, seconds),
            apart: self.now.apart.toward(places[1] - places[0], after, seconds),
        };

        Self {
            before: self.now,
            now,
            toward,
            of: followed.each,
            about: followed.about,
            offset,
            strays,
            left: self.leaves(&edges, seconds),
            edges,
            cuts: self.cuts,
            is_to_cut: false,
        }
    }

    fn shows(&self, pans: &Pans, (high, aspect): (f64, f64), share: f64) -> Shown {
        let stands = self.before.toward(&self.now, share);
        let aspect = aspect.max(LEAST_ASPECT);
        let margin = f64::from(pans.margin);
        let [below, above] = self.about;

        let high_for = |apart: DVec2, margin: f64| {
            let room = apart + below + above + DVec2::splat(2.0 * margin);

            room.y.max(room.x / aspect)
        };
        let most = pans.draws_back.map_or(high, f64::from).max(high);

        let high = high
            .max(high_for(stands.apart.at, margin))
            .max(high_for(
                stands.places[1] - stands.places[0],
                margin * SHARE_OF_THE_MARGIN_NEVER_GIVEN_UP,
            ))
            .min(most);

        let half = DVec2::new(high * aspect, high) * 0.5;
        let clear = DVec2::splat(margin * SHARE_OF_THE_MARGIN_NEVER_GIVEN_UP)
            .min(half * MOST_OF_HALF_A_PICTURE_KEPT_CLEAR);
        let kept = [stands.places[0] - below, stands.places[1] + above];
        let wanted = stands.middle.at + stands.ahead.at;

        let holds_them = DVec2::from_array([0, 1].map(|axis| {
            kept_in(
                (wanted[axis], half[axis] - clear[axis]),
                [kept[0][axis], kept[1][axis]],
            )
        }));

        let until_now = (1.0 - share) * STEP.as_secs_f64();
        let mut within = self
            .left
            .iter()
            .map(|left| left.edges)
            .chain([self.edges])
            .map(|edges| edges.keeps(holds_them, half));

        let first = within.next().unwrap_or(holds_them);

        let middle = self
            .left
            .iter()
            .zip(within)
            .fold(first, |from, (left, to)| {
                from.lerp(to, turned_by(left.since - until_now))
            });

        Shown { middle, high }
    }

    pub fn read(value: &Value) -> Option<Self> {
        let table = value.as_table()?;
        let numbers = |key: &str| -> Option<Vec<f64>> {
            table
                .get(key)?
                .as_array()?
                .iter()
                .map(|number| number.as_float().filter(|number| number.abs() <= FARTHEST))
                .collect()
        };
        let two = |key: &str| Some(DVec2::from_array(numbers(key)?.try_into().ok()?));
        let eased = |key: &str| {
            let [x, y, goes_x, goes_y, to_x, to_y] = numbers(key)?.try_into().ok()?;

            Some(Eased {
                at: DVec2::new(x, y),
                goes: DVec2::new(goes_x, goes_y),
                to: DVec2::new(to_x, to_y),
            })
        };

        let now = Stands {
            places: [DVec2::ZERO; 2],
            held: two(HELD)?,
            middle: eased(MIDDLE)?,
            ahead: eased(AHEAD)?,
            apart: eased(APART)?,
        };

        Some(Self {
            before: now,
            now,
            toward: two(TOWARD)?.clamp(DVec2::NEG_ONE, DVec2::ONE),
            of: Vec::new(),
            about: [DVec2::ZERO; 2],
            offset: DVec2::ZERO,
            strays: None,
            edges: Edges::default(),
            left: Vec::new(),
            cuts: 0,
            is_to_cut: false,
        })
    }

    pub fn written(&self) -> Value {
        let two = |of: DVec2| Value::from(of.to_array().to_vec());
        let eased = |of: Eased| {
            Value::from(
                [of.at, of.goes, of.to]
                    .into_iter()
                    .flat_map(|of| of.to_array())
                    .collect::<Vec<_>>(),
            )
        };

        Table::from_iter([
            (TOWARD.to_owned(), two(self.toward)),
            (HELD.to_owned(), two(self.now.held)),
            (MIDDLE.to_owned(), eased(self.now.middle)),
            (AHEAD.to_owned(), eased(self.now.ahead)),
            (APART.to_owned(), eased(self.now.apart)),
        ])
        .into()
    }
}

fn above(world: &World, entity: Entity) -> Option<Entity> {
    world.get::<ChildOf>(entity).map(ChildOf::parent)
}

fn whom_it_follows(world: &World, eyes: Entity, pans: &Pans) -> Vec<Entity> {
    let named = AnyOf::read(pans.follows.trim());

    if !named.is_empty() {
        let known = world.resource::<Known>();
        let asking = world.get::<Id>(eyes);

        return named
            .each()
            .filter_map(|named| known.found_from(asking, &Id::new(named)?))
            .collect();
    }

    let played: Vec<Entity> = who_is_played_here(world)
        .into_iter()
        .map(|(_, person)| person)
        .collect();

    if played.is_empty() {
        above(world, eyes).into_iter().collect()
    } else {
        played
    }
}

fn where_it_is_shown_to_be(world: &World, entity: Entity) -> DVec2 {
    let is_put_right = world
        .get_resource::<Taken>()
        .map_or(glam::DVec3::ZERO, |taken| {
            std::iter::successors(Some(entity), |entity| above(world, *entity))
                .map(|entity| taken.is_eased_by(entity))
                .sum()
        });

    (where_it_truly_is(world, entity) + is_put_right).truncate()
}

fn placed_from_whom_it_follows(world: &World, eyes: Entity, followed: &[Entity]) -> DVec2 {
    let hangs_from_one = std::iter::successors(above(world, eyes), |entity| above(world, *entity))
        .any(|above| followed.contains(&above));

    if !hangs_from_one {
        return DVec2::ZERO;
    }

    truly_standing(
        eyes,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| above(world, entity).filter(|above| !followed.contains(above)),
    )
    .at
    .truncate()
}

fn how_far_they_reach(world: &World, followed: &[Entity], stands_up: bool) -> [DVec2; 2] {
    let reaches = |entity: &Entity| {
        world
            .get::<Walker>(*entity)
            .map_or([DVec2::ZERO; 2], |walker| {
                let half = f64::from(walker.width) * 0.5;

                if stands_up {
                    [
                        DVec2::new(half, 0.0),
                        DVec2::new(half, walker.height.into()),
                    ]
                } else {
                    [DVec2::splat(half); 2]
                }
            })
    };

    followed
        .iter()
        .map(reaches)
        .fold([DVec2::ZERO; 2], |all, one| {
            [all[0].max(one[0]), all[1].max(one[1])]
        })
}

fn followed_by(world: &World, eyes: Entity, pans: &Pans, stands_up: bool) -> Option<Followed> {
    let followed = whom_it_follows(world, eyes, pans);

    (!followed.is_empty()).then(|| Followed {
        each: followed
            .iter()
            .map(|entity| (*entity, where_it_is_shown_to_be(world, *entity)))
            .collect(),
        offset: placed_from_whom_it_follows(world, eyes, &followed),
        about: how_far_they_reach(world, &followed, stands_up),
    })
}

fn all_pan(world: &mut World, seconds: f64) {
    let Some(flat) = flat_of(world) else {
        return;
    };
    let views: Vec<(Entity, Pans, f64)> = world
        .query::<(Entity, &Pans, &scene::View)>()
        .iter(world)
        .map(|(eyes, pans, view)| {
            let high = f64::from(view.high.unwrap_or(flat.high));

            (eyes, pans.clone(), high)
        })
        .collect();

    for (eyes, pans, high) in views {
        let Some(seen) = followed_by(world, eyes, &pans, flat.falls) else {
            if let Some(mut panned) = world.get_mut::<Panned>(eyes) {
                panned.before = panned.now;
            }

            continue;
        };

        let edges = Edges::of(world, eyes, &pans);

        let now = match world.get::<Panned>(eyes) {
            None => Panned::begun(seen, edges, 0),
            Some(was) if was.of.is_empty() => was.comes_back(seen, edges, (pans.room(), high)),

            Some(was) => match was.goes(&seen.each, high) {
                Goes::ToWhereTheyJumped => Panned::begun(seen, edges, was.cuts.wrapping_add(1)),
                goes if seconds > 0.0 => was.a_step_on((seen, edges), &pans, goes, seconds),
                Goes::On | Goes::OverToOthers => continue,
            },
        };

        world.entity_mut(eyes).insert(now);
    }
}

pub fn room_to_pan(world: &World, eyes: Entity) -> Option<RoomToPan> {
    flat_of(world)?;

    let pans = world.get::<Pans>(eyes)?;
    let each: Vec<(Entity, DVec2)> = whom_it_follows(world, eyes, pans)
        .into_iter()
        .map(|entity| (entity, where_it_is_shown_to_be(world, entity)))
        .collect();
    let middle = if each.is_empty() {
        where_it_truly_is(world, eyes).truncate()
    } else {
        middle_of(box_of(&each))
    };
    let edges = Edges::of(world, eyes, pans);

    Some(RoomToPan {
        moves_in: [middle - pans.room(), middle + pans.room()],
        least: edges.least,
        most: edges.most,
    })
}

pub fn views_pan(world: &mut World) {
    all_pan(world, world.resource::<Clock>().passed.as_secs_f64());
}

pub fn views_go_where_whom_they_follow_jumped(world: &mut World) {
    all_pan(world, 0.0);
}

pub fn aspect_of([wide, high]: [f64; 2]) -> f64 {
    wide.max(1.0) / high.max(1.0)
}

pub fn as_it_pans(world: &World, eyes: Entity, view: View, aspect: f64) -> View {
    let (Some(flat), Some(pans)) = (flat_of(world), world.get::<Pans>(eyes)) else {
        return view;
    };

    let gone_so_far = world
        .get::<Panned>(eyes)
        .filter(|panned| !panned.of.is_empty())
        .cloned();
    let as_it_begins = || {
        let followed = followed_by(world, eyes, pans, flat.falls)?;

        Some(Panned::begun(followed, Edges::of(world, eyes, pans), 0))
    };

    let Some(panned) = gone_so_far.or_else(as_it_begins) else {
        return view;
    };

    let high = view.flat.map_or(flat.high, |flat| flat.high);
    let share = f64::from(world.resource::<Clock>().share_of_a_step);

    let shown = panned.shows(pans, (high.into(), aspect), share);

    View {
        position: shown.middle.extend(view.position.z),
        flat: Some(Flat {
            high: shown.high as f32,
        }),
        ..view
    }
}

pub fn as_it_pans_on_the_screen(world: &World, eyes: Entity, view: View) -> View {
    let screen = world
        .get_resource::<Pointing>()
        .map_or_else(|| Pointing::default().screen, |pointing| pointing.screen);

    as_it_pans(world, eyes, view, aspect_of(screen.map(f64::from)))
}

pub fn times_it_cut(world: &World, eyes: Entity) -> u32 {
    world.get::<Panned>(eyes).map_or(0, |panned| panned.cuts)
}

pub const VERBS: &[Verb] = &[Verb {
    name: "cut_to",
    takes: &[("view", Takes::Entity)],
    gives: Gives::Nothing,
    refuses: &[Refuses::Gone],
    says: "Stands a view with pans right where it is on its way to, as a cut and not a pan, for one that was just told to follow another or stay within another level.",
    example: "let eyes = find(\"eyes\");\n\neyes.pans.follows = \"boss\";\ncut_to(eyes);",
    does: |world, call| {
        let eyes = call.entity(0)?;

        if world.get::<Pans>(eyes).is_some() {
            cuts_as_asked_here(world, eyes);
        }

        Ok(Said::Nothing)
    },
}];

#[cfg(test)]
mod tests;
