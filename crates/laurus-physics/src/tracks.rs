use std::collections::{BTreeMap, HashMap, VecDeque};

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DVec3, Vec3Swizzles};
use laurus_scene::{Weather, Whole};
use rapier3d_f64::prelude::{PhysicsWorld, RigidBody};

use crate::{
    hanging::{Hanging, Whereabouts},
    parts::Walker,
    physics::{Embodied, Physics, owner},
    trodden::{Treads, Whose},
    vehicles::{Rolling, Vehicle, Wheel},
    walking::{Doing, Walking},
};

pub const MOST_TRACKS: usize = 4096;
const LEAST_THAT_IS_TRODDEN: f32 = 0.003;
const METRES_THAT_FILL_A_TRACK: f32 = 0.06;
const FARTHEST_GONE_IN_A_STEP: f64 = 3.0;
const WIDEST_KEPT_APART: f64 = 1024.0;
const TRACKS_ARE_APART_BY: f64 = 0.25;
const LONGEST_TRACK: f64 = 4.0;
const STRAYS_FROM_A_LINE: f64 = 0.25;
const RADII_OF_A_STRIDE: f64 = 2.3;
const RADII_BESIDE_THE_MIDDLE: f64 = 0.36;
const RADII_OF_A_FOOT: f64 = 0.19;
const RADII_TO_ITS_HEEL: f64 = 0.27;
const SHARE_OF_A_BODY_THAT_TOUCHES: f64 = 0.8;
const RADII_BEFORE_IT_IS_DRAGGED_ON: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f64,
    pub pressed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaidBy {
    Foot(Entity),
    Wheel(Entity),
    Body(Entity),
    Another,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidTrack {
    pub number: u64,
    pub by: LaidBy,
    pub track: Track,
    pub changed: u64,
}

type Spot = ([i64; 3], u8);

#[derive(Clone, Copy, Debug)]
struct Going {
    last: DVec3,
    ahead: DVec3,
    by_the_left: bool,
    laid: Option<u64>,
}

struct Presses {
    whose: Whose,
    at: DVec3,
    radius: f64,
    by: LaidBy,
}

#[derive(Debug, Default, Resource)]
pub struct Tracks {
    laid: VecDeque<LaidTrack>,
    spots: HashMap<Spot, u64>,
    told: HashMap<u64, u64>,
    going: BTreeMap<Whose, Going>,
    lies: f32,
    next: u64,
    changes: u64,
}

impl Track {
    pub fn is_sound(&self) -> bool {
        self.from.is_finite()
            && self.to.is_finite()
            && self.from.distance(self.to) <= LONGEST_TRACK + FARTHEST_GONE_IN_A_STEP
            && (0.0..WIDEST_KEPT_APART).contains(&self.radius)
            && (0.0..=1e3).contains(&self.pressed)
    }

    fn spot(&self) -> Spot {
        let doublings = (self.radius / TRACKS_ARE_APART_BY)
            .max(1.0)
            .log2()
            .ceil()
            .min(12.0) as u8;
        let apart = TRACKS_ARE_APART_BY * f64::from(1_u32 << doublings);

        (
            (self.from / apart)
                .floor()
                .to_array()
                .map(|cell| cell as i64),
            doublings,
        )
    }

    fn goes_on_to(&self, at: DVec3, ahead: DVec3, lies: f32) -> bool {
        let goes = at - self.from;

        goes.length() <= LONGEST_TRACK
            && (self.pressed - lies).abs() < LEAST_THAT_IS_TRODDEN
            && goes.dot(ahead) >= 0.0
            && goes.reject_from_normalized(ahead).length() < self.radius * STRAYS_FROM_A_LINE
    }
}

impl Tracks {
    pub fn all(&self) -> impl ExactSizeIterator<Item = &Track> {
        self.laid.iter().map(|laid| &laid.track)
    }

    pub fn changed_since(&self, changes: u64) -> impl Iterator<Item = &LaidTrack> {
        self.laid.iter().filter(move |laid| laid.changed > changes)
    }

    pub fn next(&self) -> u64 {
        self.next
    }

    pub fn is_told_of(&mut self, number: u64, track: Track) {
        if let Some(laid_as) = self.told.get(&number)
            && let Ok(place) = self.place_of(*laid_as)
        {
            self.changes += 1;
            self.laid[place].track = track;

            return;
        }

        if self.told.len() >= MOST_TRACKS * 2 {
            let laid = &self.laid;

            self.told
                .retain(|_, laid_as| place_in(laid, *laid_as).is_ok());
        }

        let laid_as = self.lays(track, LaidBy::Another);

        self.told.insert(number, laid_as);
    }

    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn comes_back(&mut self, tracks: impl IntoIterator<Item = Track>) {
        let changes = self.changes;

        *self = Self {
            changes: changes + 1,
            next: self.next,
            ..Self::default()
        };

        for track in tracks.into_iter().filter(Track::is_sound).take(MOST_TRACKS) {
            self.lies = self.lies.max(track.pressed);
            self.lays(track, LaidBy::Another);
        }
    }

    fn lies_as_deep_as(&mut self, lies: f32) {
        let had = self.laid.len();

        if lies < self.lies {
            for LaidTrack { track, .. } in &mut self.laid {
                track.pressed = track.pressed.min(lies);
            }

            self.changes += u64::from(had > 0);
        }

        self.laid.retain(|LaidTrack { track, .. }| {
            track.pressed >= LEAST_THAT_IS_TRODDEN
                && lies - track.pressed < METRES_THAT_FILL_A_TRACK
        });
        self.lies = lies;

        if self.laid.len() < had {
            self.changes += 1;

            let laid = &self.laid;

            self.spots
                .retain(|_, laid_as| place_in(laid, *laid_as).is_ok());
        }
    }

    fn lays(&mut self, track: Track, by: LaidBy) -> u64 {
        let laid_as = self.next;

        self.next += 1;
        self.changes += 1;

        if let Some(before) = self.spots.insert(track.spot(), laid_as)
            && let Ok(before) = self.place_of(before)
        {
            self.laid.remove(before);
        }

        if self.laid.len() >= MOST_TRACKS
            && let Some(oldest) = self.laid.pop_front()
            && self.spots.get(&oldest.track.spot()) == Some(&oldest.number)
        {
            self.spots.remove(&oldest.track.spot());
        }

        self.laid.push_back(LaidTrack {
            number: laid_as,
            by,
            track,
            changed: self.changes,
        });

        laid_as
    }

    fn place_of(&self, laid_as: u64) -> Result<usize, usize> {
        place_in(&self.laid, laid_as)
    }

    fn hears(&mut self, all: impl IntoIterator<Item = Presses>, lies: f32) {
        self.lies_as_deep_as(lies);

        if lies < LEAST_THAT_IS_TRODDEN {
            self.going.clear();

            return;
        }

        let mut going = BTreeMap::new();

        for presses in all {
            let before = self
                .going
                .get(&presses.whose)
                .copied()
                .filter(|going| going.last.distance(presses.at) < FARTHEST_GONE_IN_A_STEP);
            let now = if matches!(presses.by, LaidBy::Foot(_)) {
                self.is_walked_on(&presses, before)
            } else {
                self.is_dragged_over(&presses, before)
            };

            going.insert(presses.whose, now);
        }

        self.going = going;
    }

    fn is_walked_on(&mut self, presses: &Presses, before: Option<Going>) -> Going {
        let &Presses { at, radius, .. } = presses;
        let Some(before) = before else {
            return Going {
                last: at,
                ahead: DVec3::ZERO,
                by_the_left: false,
                laid: None,
            };
        };

        let went = (at - before.last).with_y(0.0);

        if went.length() < radius * RADII_OF_A_STRIDE {
            return before;
        }

        let ahead = went.normalize();
        let aside = ahead.zyx() * DVec3::new(1.0, 0.0, -1.0);
        let side = if before.by_the_left { 1.0 } else { -1.0 };

        let foot = at + aside * (side * radius * RADII_BESIDE_THE_MIDDLE);
        let to_its_heel = ahead * (radius * RADII_TO_ITS_HEEL);

        let track = Track {
            from: foot - to_its_heel,
            to: foot + to_its_heel,
            radius: radius * RADII_OF_A_FOOT,
            pressed: self.lies,
        };
        let laid = self.lays(track, presses.by);

        Going {
            last: at,
            ahead,
            by_the_left: !before.by_the_left,
            laid: Some(laid),
        }
    }

    fn is_dragged_over(&mut self, presses: &Presses, before: Option<Going>) -> Going {
        let &Presses { at, radius, .. } = presses;

        if let Some(before) = before
            && before.last.distance(at) < radius * RADII_BEFORE_IT_IS_DRAGGED_ON
        {
            return before;
        }

        let lies = self.lies;
        let went = before.map_or(DVec3::ZERO, |before| at - before.last);

        let goes_on = before.and_then(|before| {
            let laid = before.laid?;
            let place = self.place_of(laid).ok()?;
            let track = &self.laid[place].track;
            let ahead = if track.from == track.to {
                went.normalize_or_zero()
            } else {
                before.ahead
            };

            (ahead != DVec3::ZERO && track.goes_on_to(at, ahead, lies))
                .then_some((laid, place, ahead))
        });

        let (laid, ahead) = if let Some((laid, place, ahead)) = goes_on {
            self.changes += 1;
            self.laid[place].track.to = at;
            self.laid[place].changed = self.changes;

            (laid, ahead)
        } else {
            let track = Track {
                from: at - went,
                to: at,
                radius,
                pressed: lies,
            };
            let laid = self.lays(track, presses.by);

            (laid, went.normalize_or_zero())
        };

        Going {
            last: at,
            ahead,
            by_the_left: false,
            laid: Some(laid),
        }
    }
}

fn place_in(laid: &VecDeque<LaidTrack>, laid_as: u64) -> Result<usize, usize> {
    laid.binary_search_by_key(&laid_as, |laid| laid.number)
}

fn touches_anything(world: &PhysicsWorld, body: &RigidBody) -> bool {
    body.colliders().iter().any(|solid| {
        world
            .narrow_phase
            .contact_pairs_with(*solid)
            .any(|pair| pair.has_any_active_contact())
    })
}

pub fn snow_is_trodden(
    mut tracks: ResMut<'_, Tracks>,
    physics: Res<'_, Physics>,
    whereabouts: Whereabouts<'_, '_>,
    weathers: Query<'_, '_, &Weather, With<Whole>>,
    walkers: Query<'_, '_, (Entity, &Embodied, &Walking), With<Walker>>,
    vehicles: Query<'_, '_, (), With<Vehicle>>,
    wheels: Query<'_, '_, (Entity, &Wheel, &Rolling), Without<Vehicle>>,
) {
    let lies = weathers.iter().next().map_or(0.0, |weather| weather.lies);

    if lies < LEAST_THAT_IS_TRODDEN && tracks.laid.is_empty() {
        return;
    }

    let world = &physics.world;

    let on_foot = walkers
        .iter()
        .filter(|(.., walking)| walking.does() == Doing::OnFoot)
        .filter_map(|(walker, embodied, _)| {
            let body = world.bodies.get(embodied.body)?;
            let treads = Treads::of(world, body, embodied.body.into_raw_parts())?;

            Some(Presses {
                whose: treads.whose,
                at: treads.at,
                radius: treads.radius,
                by: LaidBy::Foot(walker),
            })
        });
    let loose = world
        .bodies
        .iter()
        .filter(|(_, body)| {
            body.is_dynamic()
                && !owner(body.user_data).is_some_and(|entity| vehicles.contains(entity))
                && touches_anything(world, body)
        })
        .filter_map(|(whose, body)| {
            let treads = Treads::of(world, body, whose.into_raw_parts())?;

            Some(Presses {
                whose: treads.whose,
                at: treads.at,
                radius: treads.radius * SHARE_OF_A_BODY_THAT_TOUCHES,
                by: owner(body.user_data).map_or(LaidBy::Another, LaidBy::Body),
            })
        });
    let rolling =
        wheels
            .iter()
            .filter(|(_, _, rolling)| rolling.touches)
            .map(|(entity, wheel, rolling)| {
                let stands = whereabouts.standing(entity);

                Presses {
                    whose: (entity.index_u32(), u32::MAX),
                    at: stands.at
                        + stands.turned.y_axis.as_dvec3()
                            * (rolling.sunk - f64::from(wheel.radius)),
                    radius: f64::from(wheel.width) * 0.5,
                    by: LaidBy::Wheel(entity),
                }
            });

    tracks.hears(on_foot.chain(loose).chain(rolling), lies);
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use glam::DVec3;

    use super::{LaidBy, MOST_TRACKS, Presses, Track, Tracks};

    const LIES: f32 = 0.1;

    fn walks(tracks: &mut Tracks, whose: u32, at: DVec3, lies: f32) {
        tracks.hears(
            [Presses {
                whose: (whose, 0),
                at,
                radius: 0.3,
                by: LaidBy::Foot(Entity::PLACEHOLDER),
            }],
            lies,
        );
    }

    fn rolls(tracks: &mut Tracks, at: DVec3) {
        tracks.hears(
            [Presses {
                whose: (1, 0),
                at,
                radius: 0.1,
                by: LaidBy::Body(Entity::PLACEHOLDER),
            }],
            LIES,
        );
    }

    fn walked(metres: u32) -> Tracks {
        let mut tracks = Tracks::default();

        for step in 0..=metres * 20 {
            walks(&mut tracks, 0, DVec3::X * f64::from(step) * 0.05, LIES);
        }

        tracks
    }

    #[test]
    fn who_walks_in_snow_leaves_a_foot_a_stride_by_turns_to_either_side() {
        let tracks = walked(7);
        let feet: Vec<&Track> = tracks.all().collect();

        assert_eq!(feet.len(), 10);
        assert!(
            feet.windows(2)
                .all(|two| two[0].from.z * two[1].from.z < 0.0 && two[0].to.x < two[1].from.x)
        );
        assert!(feet.iter().all(|foot| foot.from.z.abs() < 0.2));
    }

    #[test]
    fn what_rolls_straight_leaves_few_long_tracks_with_no_gap_between() {
        let mut tracks = Tracks::default();

        for step in 0..=400 {
            rolls(&mut tracks, DVec3::X * f64::from(step) * 0.05);
        }

        let laid: Vec<&Track> = tracks.all().collect();

        assert!((5..=7).contains(&laid.len()), "{}", laid.len());
        assert!(laid.windows(2).all(|two| two[0].to == two[1].from));
        assert!(laid.last().unwrap().to.x > 19.9);
    }

    #[test]
    fn what_rolls_in_a_ring_leaves_tracks_that_follow_it() {
        let mut tracks = Tracks::default();

        for step in 0..=180 {
            let round = f64::from(step) * 0.0125;

            rolls(&mut tracks, DVec3::new(round.cos(), 0.0, round.sin()) * 5.0);
        }

        assert!(tracks.all().len() > 8);
        assert!(tracks.all().all(|track| {
            let middle = (track.from + track.to) * 0.5;

            (middle.length() - 5.0).abs() < 0.03
        }));
    }

    #[test]
    fn a_track_is_filled_by_new_snow_and_gone_with_the_old() {
        let mut tracks = walked(7);

        walks(&mut tracks, 0, DVec3::X * 7.0, LIES + 0.05);

        assert_eq!(tracks.all().len(), 10);

        walks(&mut tracks, 0, DVec3::X * 7.0, 0.04);

        assert!(tracks.all().all(|track| track.pressed == 0.04));

        walks(&mut tracks, 0, DVec3::X * 7.0, 0.11);

        assert_eq!(tracks.all().len(), 0);

        let mut melted = walked(7);

        walks(&mut melted, 0, DVec3::X * 7.0, 0.0);

        assert_eq!(melted.all().len(), 0);
    }

    #[test]
    fn a_path_gone_over_and_over_and_a_long_way_both_leave_no_more_than_there_is_room_for() {
        let mut tracks = Tracks::default();

        for step in 0..60_000_u32 {
            let round = f64::from(step) * 0.017;

            walks(
                &mut tracks,
                0,
                DVec3::new(round.cos(), 0.0, round.sin()) * 3.0,
                LIES,
            );
        }

        assert!(tracks.all().len() < 350, "{}", tracks.all().len());

        for step in 0..60_000_u32 {
            walks(&mut tracks, 1, DVec3::X * f64::from(step) * 0.8, LIES);
        }

        assert_eq!(tracks.all().len(), MOST_TRACKS);
        assert!(tracks.spots.len() <= MOST_TRACKS);
        assert!(tracks.all().last().unwrap().from.x > 47_990.0);
    }

    #[test]
    fn a_track_told_of_again_is_the_same_one_grown_and_any_number_told_of_is_no_more_than_there_is_room_for()
     {
        let track = |from: f64, to: f64| Track {
            from: DVec3::X * from,
            to: DVec3::X * to,
            radius: 0.2,
            pressed: LIES,
        };
        let mut tracks = Tracks::default();

        tracks.is_told_of(7, track(0.0, 1.0));
        tracks.is_told_of(7, track(0.0, 3.0));

        assert_eq!(tracks.all().collect::<Vec<_>>(), [&track(0.0, 3.0)]);

        for number in 0..MOST_TRACKS as u64 * 5 {
            let from = number as f64 * 2.0;

            tracks.is_told_of(number * 3, track(from, from + 1.0));
        }

        assert_eq!(tracks.all().len(), MOST_TRACKS);
        assert!(tracks.told.len() <= MOST_TRACKS * 2);
    }

    #[test]
    fn a_track_that_grows_has_changed_and_those_laid_before_it_have_not() {
        let mut tracks = Tracks::default();

        for step in 0..=100 {
            rolls(&mut tracks, DVec3::X * f64::from(step) * 0.05);
        }

        let before = tracks.changes();

        rolls(&mut tracks, DVec3::X * 5.05);

        let changed: Vec<u64> = tracks
            .changed_since(before)
            .map(|laid| laid.number)
            .collect();

        assert_eq!(changed, [tracks.next() - 1]);
        assert_eq!(tracks.changed_since(0).count(), tracks.all().len());
    }

    #[test]
    fn who_is_put_elsewhere_drags_no_track_there_and_nothing_unsound_comes_back() {
        let mut tracks = Tracks::default();

        rolls(&mut tracks, DVec3::ZERO);
        rolls(&mut tracks, DVec3::X * 50.0);

        assert!(tracks.all().all(|track| track.from == track.to));

        let sound = *tracks.all().next().unwrap();

        tracks.comes_back([
            sound,
            Track {
                from: DVec3::NAN,
                ..sound
            },
            Track {
                radius: f64::INFINITY,
                ..sound
            },
            Track {
                to: DVec3::X * 1e9,
                ..sound
            },
        ]);

        assert_eq!(tracks.all().collect::<Vec<_>>(), [&sound]);
    }
}
