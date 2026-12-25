#[cfg(test)]
mod tests;

use egui::Pos2;
use glam::{Vec2, Vec3};
use laurus_runtime::{Footing, OUTLINE};
use laurus_scene::{Id, Part, Standing};
use tracing::Level;

use crate::{
    aloud::Steps,
    bench::Bench,
    camera::Camera,
    corners::{Cornered, Corners, Does, Lies, Pulling, met, stands, tidied},
    handles::Tool,
};

pub const REACHES_A_CORNER: f32 = 10.0;
pub const REACHES_A_MIDDLE: f32 = 7.0;
const DRAGGED_AT_LEAST: f32 = 4.0;
const KEEPS_AT_LEAST: &str = "An outline keeps at least three corners";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenCorner {
    pub id: Id,
    pub at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Corner(usize),
    Middle(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Reached {
    pub pointer: Option<Pos2>,
    pub is_over_it: bool,
    pub pressed: bool,
    pub down: bool,
    pub stops: bool,
    pub snaps: bool,
}

struct Held {
    id: Id,
    handle: Handle,
    from: Pos2,
    pulling: Option<Pulling>,
}

#[derive(Default)]
pub struct Outlining {
    held: Option<Held>,
}

pub fn outline_of(bench: &Bench, standing: Option<Standing>) -> Option<Cornered> {
    let is_drawn_with = matches!(bench.tool, Tool::Rooms | Tool::Shape);

    if is_drawn_with || bench.plays || bench.clipping.poses() || bench.chosen.len() != 1 {
        return None;
    }

    let id = bench.chosen.first()?;
    let written = bench.document.as_ref()?.scene().entities.get(id)?;

    let footing = written
        .parts
        .contains_key(Footing::NAME)
        .then(|| written.part::<Footing>())
        .flatten()
        .filter(|footing| footing.shape == OUTLINE)?;

    let lies = if bench.edits_a_flat_scene() {
        Lies::Upright
    } else {
        Lies::Level
    };

    Some(Cornered {
        id: id.clone(),
        part: Footing::NAME,
        lies,
        standing: standing?,
        corners: Corners::of_an_outline(&footing.points).ok()?,
    })
}

fn outline_as_written(bench: &Bench) -> Option<Cornered> {
    let id = bench.chosen.first()?;
    let standing = bench.document.as_ref()?.standing(id);

    outline_of(bench, Some(standing))
}

pub fn is_outlined(bench: &Bench) -> bool {
    outline_as_written(bench).is_some()
}

pub fn chosen_corner(bench: &Bench, cornered: &Cornered) -> Option<usize> {
    bench
        .corner
        .as_ref()
        .filter(|chosen| chosen.id == cornered.id && chosen.at < cornered.corners.all().len())
        .map(|chosen| chosen.at)
}

pub fn named(at: usize, count: usize) -> String {
    format!("Corner {} of {count}", at + 1)
}

pub fn middles(corners: &Corners) -> impl Iterator<Item = (usize, Vec2)> {
    let may_be_added = corners.may(Does::Adds(corners.all().len()));

    corners
        .sides()
        .enumerate()
        .filter(move |_| may_be_added)
        .map(|(side, [from, to])| (side + 1, from.midpoint(to)))
}

pub fn handle_under(cornered: &Cornered, camera: &Camera, pointer: Pos2) -> Option<Handle> {
    let off = |corner: Vec2| shown(cornered, camera, corner).map(|shown| shown.distance(pointer));
    let nearest = |among: &mut dyn Iterator<Item = (usize, Vec2)>, reach: f32| {
        among
            .filter_map(|(at, corner)| Some((at, off(corner)?)))
            .filter(|(_, off)| *off <= reach)
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(at, _)| at)
    };

    let all = cornered.corners.all();
    let corner = nearest(&mut all.iter().copied().enumerate(), REACHES_A_CORNER);

    corner
        .map(Handle::Corner)
        .or_else(|| nearest(&mut middles(&cornered.corners), REACHES_A_MIDDLE).map(Handle::Middle))
}

fn stays(bench: &Bench, id: &Id) -> bool {
    let stays = bench
        .document
        .as_ref()
        .and_then(|document| bench.kept_back.why_it_stays(document, id));

    if let Some(stays) = &stays {
        bench.messages.say(Level::WARN, stays.to_string());
    }

    stays.is_some()
}

pub fn choose_a_corner(bench: &mut Bench, id: &Id, at: usize) {
    bench.corner = Some(ChosenCorner { id: id.clone(), at });
}

impl Outlining {
    pub const fn is_at_work(&self) -> bool {
        self.held.is_some()
    }

    pub fn pulls(&self) -> Option<&Pulling> {
        self.held.as_ref()?.pulling.as_ref()
    }

    pub const fn holds(&self) -> Option<Handle> {
        match &self.held {
            Some(held) => Some(held.handle),
            None => None,
        }
    }

    pub fn let_go(&mut self, bench: &mut Bench) {
        if self.held.take().is_some()
            && let Some(document) = &mut bench.document
        {
            document.lets_go();
        }
    }

    pub fn goes(
        &mut self,
        bench: &mut Bench,
        cornered: Option<&Cornered>,
        camera: &Camera,
        reached: Reached,
    ) -> Option<Handle> {
        let Some(cornered) = cornered else {
            self.let_go(bench);
            bench.corner = None;

            return None;
        };

        if bench.corner.is_some() && chosen_corner(bench, cornered).is_none() {
            bench.corner = None;
        }

        let is_gone = self.held.as_ref().is_some_and(|held| {
            let had_a_corner = held.pulling.is_some() || matches!(held.handle, Handle::Corner(_));

            held.id != cornered.id || had_a_corner && bench.corner.is_none()
        });

        if is_gone {
            self.let_go(bench);
        }

        let under = reached
            .pointer
            .filter(|_| reached.is_over_it && self.held.is_none())
            .and_then(|pointer| handle_under(cornered, camera, pointer));

        if reached.pressed && reached.is_over_it && self.held.is_none() {
            self.presses(bench, cornered, under, reached.pointer);
        }

        if reached.stops {
            self.gives_up(bench);
        }

        let holding = self.holds();

        self.drags(bench, cornered, camera, reached);

        self.holds().or(holding).or(under)
    }

    fn presses(
        &mut self,
        bench: &mut Bench,
        cornered: &Cornered,
        under: Option<Handle>,
        pointer: Option<Pos2>,
    ) {
        let Some((handle, from)) = under.zip(pointer) else {
            bench.corner = None;

            return;
        };

        if stays(bench, &cornered.id) {
            return;
        }

        match handle {
            Handle::Corner(at) => choose_a_corner(bench, &cornered.id, at),
            Handle::Middle(_) => bench.corner = None,
        }

        self.held = Some(Held {
            id: cornered.id.clone(),
            handle,
            from,
            pulling: None,
        });
    }

    fn gives_up(&mut self, bench: &mut Bench) {
        let held = self.held.take();

        if let (Some(held), Some(document)) = (held, &mut bench.document)
            && let Some(pulling) = held.pulling
        {
            pulling.gives_up(document);
        }

        bench.corner = None;
    }

    fn drags(&mut self, bench: &mut Bench, cornered: &Cornered, camera: &Camera, reached: Reached) {
        let hand = bench.hand();
        let steps = bench.steps;
        let Some(held) = &mut self.held else {
            return;
        };

        let is_dragged = reached
            .pointer
            .is_some_and(|pointer| pointer.distance(held.from) > DRAGGED_AT_LEAST);
        let standing = held
            .pulling
            .as_ref()
            .map_or(cornered.standing, |pulling| *pulling.standing());
        let lies = cornered.lies;

        let within = |pointer: Pos2| met(&standing, lies, camera.ray(pointer));

        if held.pulling.is_none() && is_dragged {
            let (does, at) = match held.handle {
                Handle::Corner(at) => (Does::Moves(at), within(held.from)),

                Handle::Middle(at) => (
                    Does::Adds(at),
                    middles(&cornered.corners)
                        .find(|(middle, _)| *middle == at)
                        .map(|(_, point)| point),
                ),
            };

            held.pulling = at.and_then(|at| Pulling::begun(cornered, hand, does, at));

            if let (Handle::Middle(at), Some(_)) = (held.handle, &held.pulling) {
                choose_a_corner(bench, &cornered.id, at);
            }
        }

        if let (Some(pulling), Some(document), Some(pointer)) =
            (&mut held.pulling, &mut bench.document, reached.pointer)
        {
            let to = within(pointer).map(|to| (to, reached.snaps));

            pulling.goes(document, to, steps);
        }

        if !reached.down {
            self.let_go(bench);
        }
    }
}

pub fn removes_the_chosen_corner(bench: &mut Bench) -> bool {
    let Some(cornered) = outline_as_written(bench) else {
        return false;
    };
    let Some(at) = chosen_corner(bench, &cornered) else {
        return false;
    };

    if stays(bench, &cornered.id) {
        return true;
    }

    bench.another_gesture();

    let pulled = Pulling::begun(&cornered, bench.hand(), Does::TakesOut(at), Vec2::ZERO);
    let steps = bench.steps;

    let (Some(mut pulling), Some(document)) = (pulled, &mut bench.document) else {
        bench.messages.say(Level::WARN, KEEPS_AT_LEAST.to_owned());

        return true;
    };

    pulling.goes(document, None, steps);
    document.lets_go();
    bench.corner = None;

    true
}

pub fn adds_after_the_chosen(bench: &mut Bench) -> bool {
    let Some(cornered) = outline_as_written(bench) else {
        return false;
    };
    let Some(at) = chosen_corner(bench, &cornered) else {
        return false;
    };

    if stays(bench, &cornered.id) {
        return true;
    }

    let added = middles(&cornered.corners).find(|(middle, _)| *middle == at + 1);

    bench.another_gesture();

    let hand = bench.hand();
    let steps = bench.steps;

    if let Some((added, point)) = added
        && let Some(mut pulling) = Pulling::begun(&cornered, hand, Does::Adds(added), point)
        && let Some(document) = &mut bench.document
    {
        pulling.goes(document, None, steps);
        document.lets_go();
        choose_a_corner(bench, &cornered.id, added);
    }

    true
}

pub fn goes_to_a_corner(bench: &mut Bench, by: i32) -> bool {
    let Some(cornered) = outline_as_written(bench) else {
        return false;
    };
    let count = cornered.corners.all().len() as i32;

    if count == 0 {
        return false;
    }

    let from = chosen_corner(bench, &cornered).map_or(if by > 0 { -1 } else { 0 }, |at| at as i32);

    choose_a_corner(bench, &cornered.id, (from + by).rem_euclid(count) as usize);

    true
}

fn step_within(cornered: &Cornered, camera: &Camera, steps: Steps) -> Option<Vec2> {
    let ahead = match cornered.lies {
        Lies::Upright => Vec3::Y,
        Lies::Level => Vec3::Y.cross(camera.right),
    };
    let (by, wanted) = if steps.right != 0 {
        (steps.right, camera.right)
    } else if steps.down != 0 {
        (-steps.down, ahead)
    } else {
        return None;
    };

    let local = cornered.standing.turned.inverse() * wanted;
    let within = cornered.lies.corner_within(local);

    let toward = if within.x.abs() >= within.y.abs() {
        Vec2::new(within.x.signum(), 0.0)
    } else {
        Vec2::new(0.0, within.y.signum())
    };

    Some(toward * by as f32)
}

pub fn nudges_the_chosen(bench: &mut Bench, camera: &Camera, steps: Steps) -> bool {
    let Some(cornered) = outline_as_written(bench) else {
        return false;
    };
    let Some(at) = chosen_corner(bench, &cornered) else {
        return false;
    };

    if stays(bench, &cornered.id) {
        return true;
    }

    let Some(step) = step_within(&cornered, camera, steps) else {
        return true;
    };

    let from = cornered.corners.all()[at];
    let snap = bench.steps;

    let to = tidied(from + step * snap.metres as f32, (false, snap));
    let hand = bench.hand();

    if let Some(mut pulling) = Pulling::begun(&cornered, hand, Does::Moves(at), from)
        && let Some(document) = &mut bench.document
    {
        pulling.goes(document, Some((to, false)), snap);
    }

    true
}

pub fn told(bench: &Bench) -> Option<String> {
    let cornered = outline_as_written(bench)?;
    let at = chosen_corner(bench, &cornered)?;

    Some(named(at, cornered.corners.all().len()))
}

pub fn shown(cornered: &Cornered, camera: &Camera, corner: Vec2) -> Option<Pos2> {
    camera.shows(stands(&cornered.standing, cornered.lies, corner))
}
