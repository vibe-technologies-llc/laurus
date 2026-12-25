use std::{fmt, mem};

use egui::{Key, Painter, Pos2, Rect, RichText, Stroke, Ui};
use glam::{DVec3, Vec3};
use laurus_runtime::Stage;
use laurus_scene::{Block, Id, Part};
use tracing::Level;

use super::{
    guided::{Guided, Led, Walked},
    settling::boxes_of,
    shaping::Pointed,
    viewport::Sight,
};
use crate::{
    aloud::{self, Pressed, Steps},
    bench::Bench,
    camera::{Camera, Ray},
    catching::Boxed,
    document::Document,
    look,
    rooms::{
        Climbs, Cuts, Does, Drawn, Face, Ground, Hold, Lays, Rooms, boxes_beside, drawing::Drawing,
        highest_under, stretching::Stretching, wall_of,
    },
};

const LAYS: [Key; Lays::ALL.len()] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
const POINTS_CAUGHT_WITHIN: f32 = 10.0;
const POINTS_UNTIL_IT_IS_A_DRAG: f32 = 6.0;
const REACHES_A_HOLD: f32 = 10.0;
const ACROSS_A_HOLD: f32 = 5.0;
const HEAD_ON: f32 = 0.97;
const FRAMES_UNTIL_GIVEN_UP: u32 = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Beneath {
    pub at: DVec3,
    pub on: Option<(Id, Vec3)>,
}

struct Pressing {
    at: Pos2,
    beneath: Option<Beneath>,
    frames: u32,
}

enum Work {
    Pressed(Pressing),
    Draws(Box<Drawing>),
    Stretches {
        stretching: Box<Stretching>,
        led_from: Option<DVec3>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    NoWall,
    NoWallIsChosen,
}

#[derive(Clone, Copy, Default)]
struct Nudged {
    moves: Steps,
    stretches: Steps,
    lifts: i32,
}

#[derive(Default)]
pub struct Roomwork {
    work: Option<Work>,
    looks_at: Option<Pos2>,
    nudged: Nudged,
    refused: Option<Refused>,
    caught: Option<DVec3>,
    is_a_press_of_its_own: bool,
}

struct Held {
    pressed: bool,
    down: bool,
    stops: bool,
    snaps: bool,
}

struct Floor<'a> {
    document: &'a Document,
    level: Option<f64>,
    metres: f64,
    eye: f64,
    middle: DVec3,
}

struct Pole {
    foot: DVec3,
    metres: f64,
}

struct Wall<'a>(&'a Drawn, f64);

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoWall => "Openings are cut through boxes that were drawn, and that is none",
            Self::NoWallIsChosen => "Select the box to cut an opening through first",
        })
    }
}

impl Held {
    fn now(ui: &Ui) -> Self {
        ui.input(|input| Self {
            pressed: input.pointer.primary_pressed() && !input.modifiers.alt,
            down: input.pointer.primary_down(),
            stops: input.key_pressed(Key::Escape),
            snaps: input.modifiers.command,
        })
    }

    const fn by_keys(led: Led) -> Self {
        Self {
            pressed: led.begins,
            down: led.is_down,
            stops: led.gives_up,
            snaps: true,
        }
    }
}

fn along_the_ground(camera: &Camera) -> [DVec3; 2] {
    let right = if camera.right.x.abs() >= camera.right.z.abs() {
        DVec3::X * f64::from(camera.right.x.signum())
    } else {
        DVec3::Z * f64::from(camera.right.z.signum())
    };

    [right, DVec3::Y.cross(right)]
}

impl Floor<'_> {
    fn at(&self, point: DVec3) -> DVec3 {
        let high = self
            .level
            .or_else(|| highest_under(self.document, point, self.eye))
            .unwrap_or_default();

        point.with_y(high)
    }
}

impl Walked for Floor<'_> {
    fn under(&self, ray: Ray) -> Option<DVec3> {
        let through = DVec3::Y * self.level.unwrap_or_default();

        Some(self.at(ray.meets_plane(through, Vec3::Y)?))
    }

    fn middle(&self) -> Option<DVec3> {
        Some(self.at(self.middle))
    }

    fn gone(&self, from: DVec3, by: Steps, camera: &Camera) -> Option<DVec3> {
        let [right, ahead] = along_the_ground(camera);

        let gone = right * f64::from(by.right) - ahead * f64::from(by.down);
        let on_a_step = |metres: f64| (metres / self.metres).round() * self.metres;

        Some(self.at((from + gone * self.metres).map(on_a_step)))
    }
}

impl Walked for Pole {
    fn under(&self, ray: Ray) -> Option<DVec3> {
        Some(self.foot + DVec3::Y * ray.nearest_along(self.foot, Vec3::Y)?.max(0.0))
    }

    fn middle(&self) -> Option<DVec3> {
        Some(self.foot)
    }

    fn gone(&self, from: DVec3, by: Steps, _camera: &Camera) -> Option<DVec3> {
        let high = from.y - self.foot.y + f64::from(by.right - by.down) * self.metres;

        Some(self.foot + DVec3::Y * high.max(self.metres))
    }
}

impl Wall<'_> {
    fn along(&self) -> Face {
        let size = self.0.size();

        Face {
            axis: if size.x >= size.z { 0 } else { 2 },
            is_outward: true,
        }
    }
}

impl Walked for Wall<'_> {
    fn under(&self, _ray: Ray) -> Option<DVec3> {
        self.middle()
    }

    fn middle(&self) -> Option<DVec3> {
        Some(self.0.middle())
    }

    fn gone(&self, from: DVec3, by: Steps, camera: &Camera) -> Option<DVec3> {
        let along = self.0.toward(self.along());
        let along = along * along.dot(camera.right).signum();
        let up = self.0.toward(Face::TOP);

        let gone = along * by.right as f32 - up * by.down as f32;

        Some(from + gone.as_dvec3() * self.1)
    }
}

fn beside(document: &Document, stage: &Stage, itself: Option<&Id>) -> Vec<Boxed> {
    let itself = document.with_all_below(itself.cloned());
    let others = document
        .scene()
        .entities
        .iter()
        .filter(|(id, written)| !itself.contains(*id) && !written.parts.contains_key(Block::NAME))
        .map(|(id, _)| id.clone());
    let mut boxes = boxes_beside(document, &itself);

    boxes.extend(boxes_of(document, stage, others));
    boxes
}

fn stays(bench: &Bench, id: &Id) -> bool {
    let why = bench
        .document
        .as_ref()
        .and_then(|document| bench.kept_back.why_it_stays(document, id));

    if let Some(why) = &why {
        bench.messages.say(Level::WARN, why.to_string());
    }

    why.is_some()
}

fn chosen(bench: &Bench) -> Option<Drawn> {
    Drawn::of(bench.document.as_ref()?, bench.foremost.as_ref()?)
}

fn wall_chosen(bench: &Bench) -> Option<Drawn> {
    wall_of(bench.document.as_ref()?, bench.foremost.as_ref()?)
}

fn holds_shown<'a>(
    drawn: &'a Drawn,
    camera: &'a Camera,
) -> impl Iterator<Item = (Hold, Pos2)> + 'a {
    drawn
        .holds()
        .into_iter()
        .filter(|(hold, at)| match hold {
            Hold::Slides => true,

            Hold::Face(face) => {
                let seen_along = (*at - camera.at).as_vec3().normalize_or(camera.toward);
                let is_beneath =
                    *face == Face::FOOT && !drawn.is_an_opening() && camera.at.y > at.y;

                !is_beneath && drawn.toward(*face).dot(seen_along).abs() < HEAD_ON
            }
        })
        .filter_map(|(hold, at)| Some((hold, camera.shows(at)?)))
}

fn sizes(size: [f64; 3]) -> String {
    let [wide, high, deep] = size.map(aloud::written);

    format!("{wide} m wide, {high} m high, {deep} m deep")
}

impl Roomwork {
    pub const fn is_at_work(&self) -> bool {
        self.work.is_some()
    }

    const fn is_making(&self) -> bool {
        matches!(self.work, Some(Work::Draws(_) | Work::Stretches { .. }))
    }

    pub const fn looks_at(&mut self) -> Option<Pos2> {
        self.looks_at.take()
    }

    pub fn hears_what_is_beneath(&mut self, beneath: Beneath) {
        if let Some(Work::Pressed(pressing)) = &mut self.work {
            pressing.beneath = Some(beneath);
        }
    }

    pub fn hears_the_keys(&mut self, bench: &mut Bench, pressed: &mut Pressed) {
        self.nudged = Nudged::default();

        if self.is_at_work() {
            return;
        }

        if chosen(bench).is_some() {
            self.nudged = Nudged {
                moves: mem::take(&mut pressed.moves),
                stretches: mem::take(&mut pressed.stretches),
                lifts: mem::take(&mut pressed.lifts),
            };
        } else {
            self.nudged.lifts = mem::take(&mut pressed.lifts);
        }
    }

    pub fn let_go(&mut self, bench: &mut Bench) {
        self.refused = None;
        self.caught = None;
        self.looks_at = None;
        self.settles(bench);
    }

    fn settles(&mut self, bench: &mut Bench) {
        let made = match self.work.take() {
            None | Some(Work::Pressed(_)) => return,

            Some(Work::Draws(drawing)) => {
                if !drawing.is_there() {
                    return;
                }

                if drawing.is_raised() {
                    bench.rooms.keeps(drawing.climbs, drawing.high());
                }

                bench.rooms.level = None;
                drawing.id
            }

            Some(Work::Stretches { stretching, .. }) => stretching.id().clone(),
        };

        if let Some(document) = &mut bench.document {
            document.lets_go();
        }

        if bench.foremost.as_ref() != Some(&made) {
            bench.choose(&made, false);
            bench.scrolls_to_the_foremost = true;
        }
    }

    fn gives_up(&mut self, document: &mut Document) {
        match self.work.take() {
            None | Some(Work::Pressed(_)) => {}
            Some(Work::Draws(drawing)) => drawing.gives_up(document),
            Some(Work::Stretches { stretching, .. }) => stretching.gives_up(document),
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        sight: &Sight<'_>,
        (camera, within, below): (&Camera, Rect, Rect),
        (pointed, guided): (&Pointed, &mut Guided),
    ) -> bool {
        self.caught = None;
        self.is_nudged(bench, camera);

        let led = self.is_led(bench, camera, guided);
        let held = led.map_or_else(|| Held::now(ui), |(_, led)| Held::by_keys(led));
        let was_at_work = self.is_at_work();
        let was_making = self.is_making();

        let hold = chosen(bench)
            .filter(|_| led.is_none() && !was_at_work)
            .zip(pointed.at.filter(|_| pointed.is_over_it))
            .and_then(|(drawn, pointer)| {
                holds_shown(&drawn, camera)
                    .map(|(hold, at)| (hold, at.distance(pointer)))
                    .filter(|(_, off)| *off <= REACHES_A_HOLD)
                    .min_by(|(_, one), (_, other)| one.total_cmp(other))
                    .map(|(hold, _)| hold)
            });

        if held.stops {
            if let Some(document) = &mut bench.document {
                self.gives_up(document);
            }
        } else {
            match led {
                Some((at, _)) => self.goes_by_keys(bench, at, &held, guided),
                None => self.goes_by_the_pointer(bench, sight, camera, (pointed, hold), &held),
            }
        }

        let does = bench.rooms.lays.does();
        let is_cut_there =
            matches!(does, Does::Cuts(_)) && pointed.is_over_it && !pointed.is_on_a_mark;

        self.is_a_press_of_its_own |= hold.is_some() && held.down || was_making || self.is_making();

        let takes_the_press = self.is_a_press_of_its_own || is_cut_there;

        if !held.down {
            self.is_a_press_of_its_own = false;
        }

        self.is_said(ui, bench, led.map(|(at, _)| at), guided);
        self.paint(bench, camera, hold, &ui.painter_at(within));

        if let Some((at, _)) = led
            && !self.is_at_work()
            && let Some(at) = camera.shows(at)
        {
            ui.painter_at(within).circle(
                at,
                ACROSS_A_HOLD,
                look::ACCENT.gamma_multiply(0.5),
                Stroke::new(look::RULE, look::ACCENT),
            );
        }

        self.bar(ui, bench, below);

        takes_the_press
    }

    fn is_led(&self, bench: &Bench, camera: &Camera, guided: &mut Guided) -> Option<(DVec3, Led)> {
        let document = bench.document.as_ref()?;
        let floor = Floor {
            document,
            level: bench.rooms.level,
            metres: bench.steps.metres,
            eye: camera.at.y,
            middle: bench.ahead,
        };

        match (&self.work, bench.rooms.lays.does()) {
            (Some(Work::Draws(drawing)), _) if drawing.is_raised() => {
                guided.waits();

                guided.goes_over(
                    &Pole {
                        foot: drawing.foot_of_its_height(),
                        metres: bench.steps.metres,
                    },
                    camera,
                )
            }

            (Some(Work::Draws(drawing)), _) => {
                let level = Floor {
                    level: Some(drawing.ground().from.y),
                    ..floor
                };

                guided.goes_over(&level, camera)
            }

            (Some(Work::Stretches { stretching, .. }), _) => {
                let wall = wall_of(document, stretching.id())?;

                guided.goes_over(&Wall(&wall, bench.steps.metres), camera)
            }

            (_, Does::Cuts(_)) => match wall_chosen(bench) {
                Some(wall) => {
                    let (at, led) = guided.goes_over(&Wall(&wall, bench.steps.metres), camera)?;
                    let [least, most] = wall.reach();

                    let local = wall.local(at).clamp(least, most);

                    Some((wall.point(local.with_y(local.y.max(0.0))), led))
                }

                None => guided.goes_over(&floor, camera),
            },

            (_, Does::Draws(_)) => guided
                .goes_over(&floor, camera)
                .map(|(at, led)| (floor.at(at), led)),
        }
    }

    fn goes_by_keys(&mut self, bench: &mut Bench, at: DVec3, held: &Held, guided: &mut Guided) {
        let hand = bench.hand();

        match &mut self.work {
            Some(Work::Draws(drawing)) if drawing.is_raised() => {
                let high = at.y - drawing.ground().from.y;

                if let Some(document) = &mut bench.document {
                    drawing.is_raised_to(document, high, (true, 0.0));
                }

                if held.pressed {
                    self.settles(bench);
                }
            }

            Some(Work::Draws(drawing)) => {
                let usual = bench.rooms.high(drawing.climbs);
                let Some(document) = &mut bench.document else {
                    return;
                };

                drawing.goes(document, at, (true, 0.0));

                if held.down {
                    return;
                }

                if drawing.is_let_go(document, usual) {
                    guided.stands_at(drawing.foot_of_its_height() + DVec3::Y * usual);
                    guided.waits();
                } else {
                    self.work = None;
                }
            }

            Some(Work::Stretches {
                stretching,
                led_from,
            }) => {
                let from = *led_from.get_or_insert(at);

                if let Some(document) = &mut bench.document
                    && at != from
                {
                    stretching.goes_by_steps(document, at - from);
                }

                if !held.down {
                    self.settles(bench);
                }
            }

            _ if held.pressed => {
                self.refused = None;

                match bench.rooms.lays.does() {
                    Does::Draws(climbs) => {
                        let ground = Ground::level(at.y);
                        let drawing = bench.document.as_ref().and_then(|document| {
                            Drawing::begun(
                                document,
                                (climbs, hand, bench.steps.metres),
                                ground,
                                Vec::new(),
                                (at, true, 0.0),
                            )
                        });

                        self.work = drawing.map(|drawing| Work::Draws(Box::new(drawing)));
                    }

                    Does::Cuts(cuts) => match wall_chosen(bench) {
                        Some(wall) => self.cuts(bench, cuts, &wall, (at, None), Some(at)),
                        None => self.refused = Some(Refused::NoWallIsChosen),
                    },
                }
            }

            _ => self.work = None,
        }
    }

    fn cuts(
        &mut self,
        bench: &mut Bench,
        cuts: Cuts,
        wall: &Drawn,
        spot: (DVec3, Option<Vec3>),
        led_from: Option<DVec3>,
    ) {
        if stays(bench, &wall.id) {
            return;
        }

        let hand = bench.hand();
        let metres = bench.steps.metres;

        let cut = bench
            .document
            .as_mut()
            .and_then(|document| Stretching::cut(document, (hand, metres), (cuts, wall), spot));

        if let Some(cut) = cut {
            bench.choose(cut.id(), false);
            bench.scrolls_to_the_foremost = true;
            self.work = Some(Work::Stretches {
                stretching: Box::new(cut),
                led_from,
            });
        }
    }

    fn begins(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        camera: &Camera,
        (pointed, hold): (&Pointed, Option<Hold>),
    ) {
        let Some(at) = pointed.at.filter(|_| pointed.is_over_it) else {
            return;
        };

        self.refused = None;

        if let Some((hold, (drawn, document))) =
            hold.zip(chosen(bench).zip(bench.document.as_ref()))
        {
            if stays(bench, &drawn.id) {
                return;
            }

            let others = beside(document, stage, Some(&drawn.id));

            self.work =
                Stretching::begun(document, (bench.hand(), bench.steps.metres), drawn, hold).map(
                    |stretching| Work::Stretches {
                        stretching: Box::new(stretching.beside(others).pressed_at(camera, at)),
                        led_from: None,
                    },
                );

            return;
        }

        let is_on_another =
            matches!(bench.rooms.lays.does(), Does::Cuts(_)) && pointed.is_on_a_mark;

        if !is_on_another {
            self.looks_at = Some(at);
            self.work = Some(Work::Pressed(Pressing {
                at,
                beneath: None,
                frames: 0,
            }));
        }
    }

    fn goes_by_the_pointer(
        &mut self,
        bench: &mut Bench,
        sight: &Sight<'_>,
        camera: &Camera,
        (pointed, hold): (&Pointed, Option<Hold>),
        held: &Held,
    ) {
        if self.work.is_none() && held.pressed {
            self.begins(bench, sight.stage, camera, (pointed, hold));

            return;
        }

        match &mut self.work {
            None => {}

            Some(Work::Pressed(pressing)) => {
                pressing.frames += 1;

                let is_dragged = pointed
                    .at
                    .is_some_and(|at| at.distance(pressing.at) > POINTS_UNTIL_IT_IS_A_DRAG);
                let is_given_up = pressing.frames > FRAMES_UNTIL_GIVEN_UP;
                let beneath = pressing.beneath.clone();
                let pressed = pressing.at;

                match (bench.rooms.lays.does(), beneath) {
                    (Does::Draws(_), _) if !held.down => self.work = None,

                    (Does::Draws(climbs), Some(beneath)) if is_dragged => {
                        self.draws(bench, sight.stage, camera, climbs, &beneath, held.snaps);
                    }

                    (Does::Cuts(cuts), Some(beneath)) => {
                        self.work = None;
                        self.cuts_what_is_beneath(bench, cuts, beneath);

                        if let Some(Work::Stretches { stretching, .. }) = &mut self.work {
                            **stretching = stretching.as_ref().clone().pressed_at(camera, pressed);
                        }
                    }

                    _ if is_given_up => self.work = None,
                    _ => {}
                }
            }

            Some(Work::Draws(drawing)) => {
                let usual = bench.rooms.high(drawing.climbs);
                let Some((document, ray)) = bench
                    .document
                    .as_mut()
                    .zip(pointed.at.map(|at| camera.ray(at)))
                else {
                    return;
                };
                let reach = |at: DVec3| {
                    let points = camera.metres_a_point_at(at) * POINTS_CAUGHT_WITHIN;

                    (held.snaps, f64::from(points))
                };

                if drawing.is_raised() {
                    let near = reach(drawing.foot_of_its_height());

                    drawing.is_raised_by(document, ray, near);

                    if held.pressed {
                        self.settles(bench);
                    }

                    return;
                }

                if let Some(at) = drawing.ground().under(ray) {
                    drawing.goes(document, at, reach(at));
                }

                if !held.down && !drawing.is_let_go(document, usual) {
                    self.work = None;
                }
            }

            Some(Work::Stretches { stretching, .. }) => {
                if let Some((document, to)) = bench.document.as_mut().zip(pointed.at) {
                    self.caught =
                        stretching.goes(document, (camera, to), held.snaps, POINTS_CAUGHT_WITHIN);
                }

                if !held.down {
                    self.settles(bench);
                }
            }
        }
    }

    fn draws(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        camera: &Camera,
        climbs: Climbs,
        beneath: &Beneath,
        snaps: bool,
    ) {
        let Some(document) = &bench.document else {
            return;
        };
        let ground = beneath
            .on
            .as_ref()
            .and_then(|(id, facing)| {
                Some(Ground::upon(&Drawn::of(document, id)?, beneath.at, *facing))
            })
            .unwrap_or(Ground::level(beneath.at.y));
        let reach = f64::from(camera.metres_a_point_at(beneath.at) * POINTS_CAUGHT_WITHIN);

        let drawing = Drawing::begun(
            document,
            (climbs, bench.hand(), bench.steps.metres),
            ground,
            beside(document, stage, None),
            (beneath.at, snaps, reach),
        );

        self.work = drawing.map(|drawing| Work::Draws(Box::new(drawing)));
    }

    fn cuts_what_is_beneath(&mut self, bench: &mut Bench, cuts: Cuts, beneath: Beneath) {
        let wall = beneath.on.as_ref().and_then(|(id, facing)| {
            let wall = wall_of(bench.document.as_ref()?, id)?;

            Some((wall, *facing))
        });

        match wall {
            Some((wall, facing)) => {
                self.cuts(bench, cuts, &wall, (beneath.at, Some(facing)), None);
            }

            None => self.refused = Some(Refused::NoWall),
        }
    }

    fn is_nudged(&mut self, bench: &mut Bench, camera: &Camera) {
        let nudged = mem::take(&mut self.nudged);
        let hand = bench.hand();
        let metres = bench.steps.metres;

        let Some(drawn) = chosen(bench) else {
            if nudged.lifts != 0 {
                let level = bench.rooms.level.unwrap_or_default();

                bench.rooms.level = Some(level + f64::from(nudged.lifts) * bench.steps.metres);
            }

            return;
        };

        if stays(bench, &drawn.id) {
            return;
        }

        let Some(document) = &mut bench.document else {
            return;
        };
        let [right, ahead] = along_the_ground(camera);

        let toward = |steps: Steps| {
            if steps.right != 0 {
                Some((
                    right.as_vec3() * steps.right.signum() as f32,
                    steps.right.abs(),
                ))
            } else if steps.down != 0 {
                let sign = -steps.down.signum() as f32;

                Some((ahead.as_vec3() * sign, steps.down.abs()))
            } else {
                None
            }
        };
        let mut goes = |hold: Hold, by: Vec3| {
            let begun = Stretching::begun(document, (hand, metres), drawn.clone(), hold);

            if let Some(mut stretching) = begun {
                stretching.goes_by_steps(document, by.as_dvec3() * metres);
            }
        };

        if drawn.is_an_opening() {
            let up = drawn.toward(Face::TOP);

            if nudged.moves.right != 0 {
                goes(Hold::Slides, right.as_vec3() * nudged.moves.right as f32);
            } else if nudged.moves.down != 0 {
                goes(Hold::Face(Face::TOP), up * -nudged.moves.down as f32);
            } else if nudged.lifts != 0 {
                goes(Hold::Face(Face::FOOT), up * nudged.lifts as f32);
            } else if nudged.stretches.right != 0
                && let Some(face) = drawn.nearest_face(right.as_vec3())
            {
                goes(
                    Hold::Face(face),
                    drawn.toward(face) * nudged.stretches.right as f32,
                );
            }

            return;
        }

        if nudged.lifts != 0 {
            goes(
                Hold::Face(Face::TOP),
                drawn.toward(Face::TOP) * nudged.lifts as f32,
            );
        } else if let Some((wanted, by)) = toward(nudged.moves)
            && let Some(face) = drawn.nearest_face(wanted)
        {
            goes(Hold::Face(face), drawn.toward(face) * by as f32);
        } else if let Some((wanted, by)) = toward(nudged.stretches)
            && let Some(face) = drawn.nearest_face(wanted)
        {
            goes(Hold::Face(face), drawn.toward(face) * -by as f32);
        }
    }

    fn is_said(&self, ui: &Ui, bench: &Bench, at: Option<DVec3>, guided: &mut Guided) {
        let Some(at) = at else {
            return;
        };

        guided.is_said_to_be(ui, || {
            let [x, y, z] = at.to_array().map(aloud::written);
            let lays = bench.rooms.lays.said().to_lowercase();

            match &self.work {
                Some(Work::Draws(drawing)) => drawing.size().map_or_else(
                    || format!("{x}, {y}, {z}, nothing drawn yet"),
                    |size| {
                        let next = if drawing.is_raised() {
                            ", up and down for its height, Space once it is right"
                        } else {
                            ""
                        };

                        format!("{x}, {y}, {z}, {lays} {}{next}", sizes(size))
                    },
                ),

                _ => {
                    let refused = self
                        .refused
                        .map(|refused| format!(", {refused}"))
                        .unwrap_or_default();
                    let size = chosen(bench)
                        .map(|drawn| format!(", what is selected is {}", sizes(drawn.block.size)))
                        .unwrap_or_default();

                    format!("{x}, {y}, {z}, {lays}{size}{refused}")
                }
            }
        });
    }

    fn paint(&self, bench: &Bench, camera: &Camera, hold: Option<Hold>, painter: &Painter) {
        let hold = match &self.work {
            Some(Work::Stretches { stretching, .. }) => Some(stretching.hold()),
            _ => hold,
        };
        let under = Stroke::new(look::RULE + 2.0, look::UNDER_ALL.gamma_multiply(0.5));
        let over = Stroke::new(look::RULE, look::ACCENT);
        let drawn = match &self.work {
            Some(Work::Draws(drawing)) => bench
                .document
                .as_ref()
                .and_then(|document| Drawn::of(document, &drawing.id)),
            _ => chosen(bench),
        };
        let Some(drawn) = drawn else {
            return;
        };

        let corners = drawn.corners();

        for stroke in [under, over] {
            for from in 0..corners.len() {
                for axis in (0..3).filter(|axis| from >> axis & 1 == 0) {
                    let ends = camera.shows_line(corners[from], corners[from | 1 << axis]);

                    if let Some(ends) = ends {
                        painter.line_segment(ends, stroke);
                    }
                }
            }
        }

        if matches!(self.work, Some(Work::Draws(_))) {
            return;
        }

        for (shown, at) in holds_shown(&drawn, camera) {
            let (filled, stroke) = if hold == Some(shown) {
                (look::ACCENT, look::UNDER_ALL)
            } else {
                (look::UNDER_ALL, look::ACCENT)
            };

            painter.circle(at, ACROSS_A_HOLD, filled, Stroke::new(look::RULE, stroke));
        }

        if let Some(at) = self.caught.and_then(|caught| camera.shows(caught)) {
            painter.circle(
                at,
                look::PAD * 0.5,
                look::ACCENT,
                look::hairline(painter.ctx(), look::UNDER_ALL),
            );
        }
    }

    fn bar(&self, ui: &mut Ui, bench: &mut Bench, within: Rect) {
        let size = match &self.work {
            Some(Work::Draws(drawing)) => drawing.size(),
            _ => chosen(bench).map(|drawn| drawn.block.size),
        };

        look::over_the_view(ui, "rooms", within, false, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    lays(ui, &mut bench.rooms);

                    if let Some(size) = size {
                        ui.add_space(look::SPACE);

                        let [wide, high, deep] = size.map(aloud::written);

                        ui.label(RichText::new(format!("{wide} × {high} × {deep} m")));
                    }
                });

                let (said, colour) = self.refused.map_or_else(
                    || (bench.rooms.lays.hint().to_owned(), look::QUIET),
                    |refused| (refused.to_string(), look::WARNING),
                );

                ui.add(egui::Label::new(RichText::new(said).color(colour)).wrap());
            });
        });
    }
}

pub fn shortcuts(bench: &mut Bench, pressed: impl Fn(Key) -> bool) {
    for (lays, key) in Lays::ALL.into_iter().zip(LAYS) {
        if pressed(key) {
            bench.rooms.lays = lays;
        }
    }
}

fn lays(ui: &mut Ui, rooms: &mut Rooms) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    for (lays, key) in Lays::ALL.into_iter().zip(LAYS) {
        if lays == Lays::Doorway {
            ui.add_space(look::PAD);
        }

        if look::icon_toggle(ui, lays.icon(), lays.said(), lays == rooms.lays)
            .on_hover_text(format!(
                "{} ({}). {}. Ctrl snaps. By keys, arrows lead it and Space is held",
                lays.said(),
                key.symbol_or_name(),
                lays.hint()
            ))
            .clicked()
        {
            rooms.lays = lays;
        }
    }

    ui.spacing_mut().item_spacing.x = look::GAP;
}
