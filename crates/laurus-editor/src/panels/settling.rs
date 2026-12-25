use std::{collections::BTreeSet, mem, sync::Arc};

use egui::Pos2;
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_render::{Met, Plumb, Plumbs, Sounded};
use laurus_runtime::{InThePlane, Stage};
use laurus_scene::{Decal, Id, Particles, Standing, Written};
use tracing::Level;

use super::viewport::{Viewport, corners_of, where_it_stands};
use crate::{
    bench::Bench,
    camera::{Camera, Ray},
    catching::{Boxed, caught},
    document::{Document, Hand, Stood},
    handles::{Change, Grip},
    in_the_game::{waits, writes_what_stands_in_the_game},
    in_the_plane::{Flatness, flatness_of, gathered, let_down, nearest},
    setting_down::{Falling, Fell, Leans, Sounding, turned_about, upmost_of},
    timing::Keying,
};

const FRAMES_UNTIL_ASKED_AGAIN: u32 = 12;
const FRAMES_UNTIL_GIVEN_UP: u32 = 240;
const FRAMES_WAITED_TO_LAND: u32 = 30;
const FARTHEST_FOLLOWED: f32 = 5000.0;
const POINTS_CAUGHT_WITHIN: f32 = 10.0;
const MOST_LINES_LAID_IN_THE_AIR: usize = 32;
const MOST_CAUGHT_BY: usize = 1 << 16;
const MOST_THAT_CATCH: usize = 64;
const RADIANS_AS_GOOD_AS_NOT_TURNED: f32 = 1e-4;
const SEEN_FROM_ABOVE_NOTHING_IS_SET_DOWN: &str =
    "A flat scene seen from above has no down, so nothing is set down";
pub const SETS_DOWN: &str = "set down";

pub struct SetDown {
    pub leans: Leans,
    pub climbs: f32,
    pub named: &'static str,
    pub hand: Hand,
    pub grip: Option<Grip>,
}

#[derive(Default)]
pub struct CameDown<'a> {
    pub to: Vec<Stood>,
    pub lie_on_nothing: Vec<&'a Id>,
}

struct Waiting {
    asks: Arc<Plumbs>,
    frames: u32,
}

struct Settling {
    waiting: Waiting,
    how: SetDown,
    falling: Vec<Falling>,
    stood: Vec<Stood>,
    sounding: Sounding,
    is_turned: bool,
    revision: u64,
}

#[derive(Default)]
pub struct Settler {
    numbers: u64,
    settling: Option<Settling>,
    ahead: Option<Arc<Plumbs>>,
}

struct Looked {
    number: u64,
    at: Pos2,
    along: Ray,
}

#[derive(Clone, Copy)]
struct Landed {
    on: DVec3,
    facing: Vec3,
}

struct Steady {
    upmost: Vec3,
    facing: Vec3,
    turn: Quat,
}

pub struct Following {
    plane: Option<Vec<InThePlane>>,
    steady: Option<Steady>,
    things: Vec<u32>,
    dragged: Vec<Boxed>,
    corners: Vec<DVec3>,
    others: Vec<Boxed>,
    looked: Vec<Looked>,
    heard_at: Option<Pos2>,
    landed: Option<Landed>,
    let_go: Option<Pos2>,
    waited: u32,
}

fn has_no_body(written: &Written) -> bool {
    written.part::<Decal>().is_some() || written.part::<Particles>().is_some()
}

pub fn boxes_of(
    document: &Document,
    stage: &Stage,
    ids: impl IntoIterator<Item = Id>,
) -> Vec<Boxed> {
    let entities = &document.scene().entities;

    ids.into_iter()
        .filter(|id| {
            entities
                .get(id)
                .is_some_and(|written| !has_no_body(written))
        })
        .filter_map(|id| stage.reach_of(&id))
        .map(|reach| Boxed::of(corners_of(&reach)))
        .collect()
}

pub fn falling(document: &Document, stage: &Stage, stood: &[Stood]) -> Vec<Falling> {
    stood
        .iter()
        .map(|stood| {
            let itself = document.with_all_below([stood.id.clone()]);

            Falling {
                stands: stood.at,
                things: stage.things_with_all_below([stood.id.clone()]),
                corners: boxes_of(document, stage, itself)
                    .iter()
                    .flat_map(|boxed| boxed.corners)
                    .collect(),
            }
        })
        .collect()
}

pub fn came_down<'a>(stood: &'a [Stood], fell: &[Fell]) -> CameDown<'a> {
    let mut came_down = CameDown::default();

    for (stood, fell) in stood.iter().zip(fell) {
        match *fell {
            Fell::ToWhereItStands(at) => came_down.to.push(Stood {
                at,
                ..stood.clone()
            }),
            Fell::Nowhere => came_down.lie_on_nothing.push(&stood.id),
        }
    }

    came_down
}

fn told_of(document: &Document, lie_on_nothing: &[&Id]) -> Option<String> {
    let called = |id: &Id| {
        document
            .scene()
            .entities
            .get(id)
            .and_then(|written| written.name.clone())
            .unwrap_or_else(|| id.as_str().to_owned())
    };

    match lie_on_nothing {
        [] => None,
        [alone] => Some(format!("Nothing lies under {}, so it stays", called(alone))),
        [first, others @ ..] => Some(format!(
            "Nothing lies under {} and {} more, so they stay",
            called(first),
            others.len()
        )),
    }
}

impl Waiting {
    fn new(asks: Plumbs) -> Self {
        Self {
            asks: Arc::new(asks),
            frames: 0,
        }
    }

    fn asks_now(&mut self) -> Option<Arc<Plumbs>> {
        let is_time = self.frames.is_multiple_of(FRAMES_UNTIL_ASKED_AGAIN);

        self.frames += 1;
        is_time.then(|| Arc::clone(&self.asks))
    }
}

fn stands_what_came_down(
    bench: &mut Bench,
    stage: &Stage,
    how: &SetDown,
    (stood, fell): (&[Stood], &[Fell]),
) {
    let plays = bench.plays;
    let Some(document) = &mut bench.document else {
        return;
    };
    let CameDown { to, lie_on_nothing } = came_down(stood, fell);

    if how.grip.is_none()
        && let Some(said) = told_of(document, &lie_on_nothing)
    {
        bench.messages.say(Level::INFO, said);
    }

    let grip = how.grip.unwrap_or(Grip::Across(1));

    match stage.moment().filter(|_| !plays) {
        Some(moment) => {
            Keying::begins(document, moment, grip, stood).stands(document, how.hand, &to);
        }

        None if plays => {
            writes_what_stands_in_the_game(document, (how.named, how.hand), stood, &to);
        }

        None => document.stand(how.named, how.hand, &to),
    }
}

impl Settling {
    fn stands(&self, bench: &mut Bench, stage: &Stage, met: &[Met]) {
        let fell = self.sounding.fell(&self.falling, met);

        stands_what_came_down(bench, stage, &self.how, (&self.stood, &fell));
    }
}

impl Steady {
    fn turns_onto(&mut self, facing: Vec3, is_in_the_plane: bool) {
        let facing = facing.normalize_or(self.facing);

        self.turn = if facing.angle_between(self.upmost) < RADIANS_AS_GOOD_AS_NOT_TURNED {
            Quat::IDENTITY
        } else if is_in_the_plane {
            let angle = self.upmost.truncate().angle_to(facing.truncate());

            Quat::from_rotation_z(angle)
        } else if facing.angle_between(self.facing) < RADIANS_AS_GOOD_AS_NOT_TURNED {
            self.turn
        } else {
            (Quat::from_rotation_arc(self.facing, facing) * self.turn).normalize()
        };

        self.facing = facing;
    }
}

impl SetDown {
    pub fn asked(bench: &mut Bench, leans: Leans) -> Self {
        bench.another_gesture();

        Self {
            leans,
            climbs: 0.0,
            named: SETS_DOWN,
            hand: bench.hand(),
            grip: None,
        }
    }
}

impl Settler {
    pub(super) fn number(&mut self) -> u64 {
        self.numbers += 1;
        self.numbers
    }

    fn asks(&mut self, falling: &[Falling], sounding: &Sounding) -> Waiting {
        Waiting::new(Plumbs {
            number: self.number(),
            things: falling.iter().map(|one| one.things.clone()).collect(),
            lines: sounding.lines.clone(),
        })
    }

    fn lets_down(
        &mut self,
        how: SetDown,
        (falling, stood): (Vec<Falling>, Vec<Stood>),
        revision: u64,
    ) {
        let sounding = Sounding::under(&falling, None, how.climbs);

        self.settling = (!falling.is_empty()).then(|| Settling {
            waiting: self.asks(&falling, &sounding),
            how,
            falling,
            stood,
            sounding,
            is_turned: false,
            revision,
        });
    }

    fn hears(&mut self, bench: &mut Bench, stage: &Stage, sounded: &[Sounded]) {
        let revision = bench.document.as_ref().map(Document::revision);
        let Some(mut settling) = self.settling.take().filter(|settling| {
            Some(settling.revision) == revision && waits(bench.plays, stage).is_none()
        }) else {
            return;
        };
        let answered = sounded
            .iter()
            .find(|sounded| sounded.number == settling.waiting.asks.number);

        let Some(answered) = answered else {
            if settling.waiting.frames < FRAMES_UNTIL_GIVEN_UP {
                self.settling = Some(settling);
            } else if settling.how.grip.is_none() {
                bench.messages.say(
                    Level::WARN,
                    "Nothing is set down while the view is not shown".to_owned(),
                );
            }

            return;
        };

        if settling.how.leans == Leans::WithTheSlope && !settling.is_turned {
            let turns = settling
                .sounding
                .turned_with_the_slope(&settling.falling, &answered.met);

            settling.sounding =
                Sounding::under(&settling.falling, Some(turns), settling.how.climbs);
            settling.waiting = self.asks(&settling.falling, &settling.sounding);
            settling.is_turned = true;
            self.settling = Some(settling);

            return;
        }

        settling.stands(bench, stage, &answered.met);
    }
}

impl Following {
    pub fn begins(document: &Document, stage: &Stage, stood: &[Stood]) -> Self {
        let below: BTreeSet<Id> =
            document.with_all_below(stood.iter().map(|stood| stood.id.clone()));
        let others = document
            .scene()
            .entities
            .keys()
            .filter(|id| !below.contains(*id))
            .take(MOST_CAUGHT_BY)
            .cloned();
        let dragged = boxes_of(document, stage, below.iter().cloned());

        let plane = (flatness_of(document) == Flatness::FromTheSide).then(|| {
            document
                .scene()
                .entities
                .keys()
                .filter(|id| !below.contains(*id))
                .filter_map(|id| stage.in_the_plane(id))
                .collect()
        });

        Self {
            plane,
            steady: None,
            things: stage.things_with_all_below(stood.iter().map(|stood| stood.id.clone())),
            corners: dragged.iter().flat_map(|boxed| boxed.corners).collect(),
            others: boxes_of(document, stage, others),
            dragged: dragged.into_iter().take(MOST_THAT_CATCH).collect(),
            looked: Vec::new(),
            heard_at: None,
            landed: None,
            let_go: None,
            waited: 0,
        }
    }

    #[must_use]
    pub fn turning(mut self, foremost: Option<&Id>, stood: &[Stood]) -> Self {
        let first = stood
            .iter()
            .find(|stood| foremost == Some(&stood.id))
            .or_else(|| stood.first());

        self.steady = first.map(|stood| {
            let upmost = upmost_of(stood.at.turned);

            Steady {
                upmost,
                facing: upmost,
                turn: Quat::IDENTITY,
            }
        });
        self
    }

    fn lands(&mut self, landed: Option<Landed>) {
        self.landed = landed;

        if let (Some(steady), Some(landed)) = (&mut self.steady, landed) {
            steady.turns_onto(landed.facing, self.plane.is_some());
        }
    }

    pub fn lands_in_the_plane(&mut self, camera: &Camera, at: Pos2) -> bool {
        let Some(outlines) = &self.plane else {
            return false;
        };
        let landed = camera
            .ray(at)
            .meets_plane(DVec3::ZERO, Vec3::Z)
            .and_then(|pointed| nearest(outlines, pointed.truncate()))
            .map(|against| Landed {
                on: against.on.extend(0.0),
                facing: against.out.extend(0.0).as_vec3(),
            });

        self.heard_at = Some(at);
        self.lands(landed);
        true
    }

    pub fn hears(&mut self, sounded: &[Sounded]) {
        for sounded in sounded {
            let Some(which) = self
                .looked
                .iter()
                .position(|looked| looked.number == sounded.number)
            else {
                continue;
            };
            let Looked { at, along, .. } = self.looked.remove(which);

            self.looked.retain(|looked| looked.number > sounded.number);
            self.heard_at = Some(at);

            let landed = sounded.met.first().and_then(|met| match *met {
                Met::Something { gap, facing, .. } => Some(Landed {
                    on: along.point(gap),
                    facing,
                }),
                Met::Nothing | Met::IsNotThere => None,
            });

            self.lands(landed);
        }
    }

    pub fn is_let_go_at(&mut self, at: Pos2) -> bool {
        let at = *self.let_go.get_or_insert(at);

        self.waited += 1;

        self.heard_at == Some(at) || self.waited > FRAMES_WAITED_TO_LAND
    }

    pub const fn has_heard(&self) -> bool {
        self.heard_at.is_some()
    }

    pub fn follows_to(&self, pointer: Pos2) -> Pos2 {
        self.let_go.unwrap_or(pointer)
    }

    pub fn change(&self, from: DVec3, camera: &Camera) -> Option<Dragged> {
        let Landed { on, facing, .. } = self.landed?;
        let turn = self
            .steady
            .as_ref()
            .map_or(Quat::IDENTITY, |steady| steady.turn);
        let outward = facing.as_dvec3();

        let off_the_surface = self
            .corners
            .iter()
            .map(|corner| (from - turned_about(from, turn, *corner)).dot(outward))
            .reduce(f64::max)
            .unwrap_or(0.0);

        let by = self.kept_in_the_plane(on + outward * off_the_surface - from);

        let reach = f64::from(camera.metres_a_point_at(on) * POINTS_CAUGHT_WITHIN);
        let dragged: Vec<Boxed> = self
            .dragged
            .iter()
            .map(|boxed| {
                let turned = boxed.corners.map(|corner| turned_about(from, turn, corner));

                Boxed::of(turned).moved(by)
            })
            .collect();

        let caught = caught(&dragged, &self.others, facing, reach);
        let pulled = caught.map_or(DVec3::ZERO, |caught| self.kept_in_the_plane(caught.by));

        Some(Dragged {
            change: Change::Moved(by + pulled),
            turn,
            caught: caught.map(|caught| caught.at),
        })
    }

    fn kept_in_the_plane(&self, by: DVec3) -> DVec3 {
        if self.plane.is_some() {
            by.with_z(0.0)
        } else {
            by
        }
    }

    pub fn caught_after(&self, by: DVec3, within: f64) -> Option<DVec3> {
        let dragged: Vec<Boxed> = self.dragged.iter().map(|boxed| boxed.moved(by)).collect();

        caught(&dragged, &self.others, Vec3::Y, within).map(|caught| caught.by)
    }
}

impl Viewport {
    pub fn sets_down(&mut self, bench: &mut Bench, stage: &Stage, leans: Leans) {
        if let Some(wait) = waits(bench.plays, stage) {
            bench.messages.say(Level::INFO, wait.to_string());

            return;
        }

        let plays = bench.plays;
        let how = SetDown::asked(bench, leans);
        let Some(document) = &bench.document else {
            return;
        };
        let flatness = flatness_of(document);

        if flatness == Flatness::FromAbove {
            bench
                .messages
                .say(Level::INFO, SEEN_FROM_ABOVE_NOTHING_IS_SET_DOWN.to_owned());

            return;
        }

        let (movable, stays) = bench
            .kept_back
            .movable(document, document.outermost(&bench.chosen));

        if let Some(stays) = stays {
            bench.messages.say(Level::WARN, stays.to_string());
        }

        let stood: Vec<Stood> = movable
            .into_iter()
            .filter(|id| !plays || stage.hangs_as_written(id))
            .filter_map(|id| where_it_stands(document, stage, id))
            .collect();

        if flatness == Flatness::FromTheSide {
            let gathered = gathered(document, &stood, stage);
            let fell = let_down(&gathered.cuts, &gathered.bearers, how.leans);

            stands_what_came_down(bench, stage, &how, (&stood, &fell));

            return;
        }

        let falling = falling(document, stage, &stood);

        self.settler
            .lets_down(how, (falling, stood), document.revision());
    }

    pub fn lets_down_what_moved(
        &mut self,
        document: &Document,
        how: SetDown,
        moved: (Vec<Falling>, Vec<Stood>),
    ) {
        self.settler.lets_down(how, moved, document.revision());
    }

    pub fn hears_what_was_met(&mut self, bench: &mut Bench, stage: &Stage, sounded: &[Sounded]) {
        self.settler.hears(bench, stage, sounded);
        self.hears_what_was_behind(bench, stage, sounded);

        if let Some(following) = self.following_mut() {
            following.hears(sounded);
        }
    }

    pub fn asks_what_is_met(&mut self) -> Option<Arc<Plumbs>> {
        let settling = self
            .settler
            .settling
            .as_mut()
            .and_then(|settling| settling.waiting.asks_now());

        settling
            .or_else(|| mem::take(&mut self.settler.ahead))
            .or_else(|| self.passing.asks())
    }

    pub(super) fn looks_past_what_is_dragged(&mut self, camera: &Camera, at: Pos2) {
        let number = self.settler.number();
        let along = camera.ray(at);
        let Some(following) = self.following_mut() else {
            return;
        };

        if following.looked.len() == MOST_LINES_LAID_IN_THE_AIR {
            following.looked.remove(0);
        }

        let asks = Plumbs {
            number,
            things: vec![following.things.clone()],
            lines: vec![Plumb {
                from: along.from,
                toward: along.toward,
                farthest: FARTHEST_FOLLOWED,
                climbs: 0.0,
                itself: None,
                passes: 0,
            }],
        };

        following.looked.push(Looked { number, at, along });
        self.settler.ahead = Some(Arc::new(asks));
    }
}

pub struct Dragged {
    pub change: Change,
    pub turn: Quat,
    pub caught: Option<DVec3>,
}

impl Dragged {
    pub fn stands(&self, standing: &Standing, around: DVec3) -> Standing {
        let turned = Standing {
            at: turned_about(around, self.turn, standing.at),
            turned: Mat3::from_quat(self.turn) * standing.turned,
        };

        self.change.made_to(&turned, around)
    }
}

pub fn moved_with(falling: Vec<Falling>, change: Change, around: DVec3) -> Vec<Falling> {
    let point = |at: DVec3| {
        change
            .made_to(
                &Standing {
                    at,
                    ..Standing::default()
                },
                around,
            )
            .at
    };

    falling
        .into_iter()
        .map(|falling| Falling {
            stands: change.made_to(&falling.stands, around),
            corners: falling.corners.into_iter().map(point).collect(),
            ..falling
        })
        .collect()
}

#[cfg(test)]
mod tests;
