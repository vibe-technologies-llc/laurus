use egui::{Key, Modifiers, PointerButton, Response, Role, Ui, accesskit::Live};
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_render::{Flat, View};
use laurus_runtime::Stage;
use laurus_scene::Id;
use tracing::Level;

use super::{
    posing,
    settling::{Following, SetDown, falling, moved_with},
    viewport::{LEAST_HIGH, MOST_HIGH, Sight, Viewport, turned, where_it_stands},
};
use crate::{
    aloud::{self, Steps as Arrows},
    bench::{Ask, Bench},
    camera::Camera,
    document::{Document, Hand, Stood, TakenHold},
    handles::{Change, Grip, Handles, Steps, Tool},
    look,
    outlining::{
        adds_after_the_chosen, goes_to_a_corner, is_outlined, nudges_the_chosen,
        told as told_of_a_corner,
    },
    setting_down::Leans,
    timing::Keying,
};

const RADIANS_A_PRESS: f32 = 0.1;
const NEARER_A_PRESS: f32 = 0.85;
const SHARE_PANNED: f32 = 0.1;
const SHARE_OF_A_STEP_CAUGHT_WITHIN: f64 = 0.4;
const TIMES_A_LONG_STEP: i32 = 4;
const LEAST_METRES_TO_THE_MIDDLE: f32 = 0.2;

fn named<'a>(document: &'a Document, id: &'a Id) -> &'a str {
    document
        .scene()
        .entities
        .get(id)
        .and_then(|written| written.name.as_deref())
        .unwrap_or(id.as_str())
}

fn and_more(bench: &Bench) -> String {
    match bench.chosen.len().saturating_sub(1) {
        0 => String::new(),
        more => format!(" and {more} more"),
    }
}

fn where_it_is_in_the_game(document: &Document, stage: &Stage, id: &Id) -> String {
    let named = named(document, id);

    if stage.owes_the_game_a_change() {
        return format!("{named} is taken into the game as it runs on");
    }

    stage.standing_of(id).map_or_else(
        || format!("{named} is not in the game now"),
        |standing| {
            let [x, y, z] = standing.at.to_array().map(aloud::written);

            format!("{named} is at {x}, {y}, {z} in the game")
        },
    )
}

fn what_is_chosen_in_the_game(
    bench: &Bench,
    document: &Document,
    stage: &Stage,
    id: &Id,
) -> String {
    let stands = if stage.plays_what_is_edited() {
        format!(", {}", where_it_is_in_the_game(document, stage, id))
    } else {
        String::new()
    };

    format!(
        ", {}{} selected{stands}",
        named(document, id),
        and_more(bench)
    )
}

fn told(bench: &Bench, sight: Option<&Sight<'_>>, brush: Option<&str>) -> String {
    let Some((document, sight)) = bench.document.as_ref().zip(sight) else {
        return "View, with no scene open".to_owned();
    };

    if bench.plays {
        let chosen = bench
            .foremost
            .as_ref()
            .map(|id| what_is_chosen_in_the_game(bench, document, sight.stage, id))
            .unwrap_or_default();

        let (as_the_host, goes_on) = if bench.seats.is_anyone_there() {
            (" as Player 1, who hosts", ", F4 goes on to the next player")
        } else {
            ("", "")
        };

        return format!(
            "View, playing{as_the_host}{chosen}. Enter goes into the game, Escape comes out of it{goes_on}"
        );
    }

    if let Some(posed) = posing::told(bench, sight.stage) {
        return posed;
    }

    let Some(foremost) = &bench.foremost else {
        return brush.map_or_else(
            || "View, nothing selected".to_owned(),
            |brush| format!("View, nothing selected, {brush}"),
        );
    };
    let (named, more) = (named(document, foremost), and_more(bench));

    if let Some(brush) = brush {
        return format!("View, {named}{more} selected, {brush}");
    }

    let Some(standing) = sight.stage.standing_of(foremost) else {
        return format!("View, {named}{more} selected");
    };
    let [x, y, z] = standing.at.to_array().map(aloud::written);
    let away = aloud::written(standing.at.distance(sight.view.position));

    if sight.view.flat.is_some() {
        format!("View, {named}{more} selected, at {x}, {y}")
    } else {
        format!("View, {named}{more} selected, at {x}, {y}, {z}, {away} metres from the eye")
    }
}

fn goes_by_the_corners(ui: &Ui, response: &Response, bench: &mut Bench) -> bool {
    if response.has_focus() && is_outlined(bench) {
        let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));

        if pressed(Key::Period) {
            goes_to_a_corner(bench, 1);
        }

        if pressed(Key::Comma) {
            goes_to_a_corner(bench, -1);
        }

        if pressed(Key::A) {
            adds_after_the_chosen(bench);
        }
    }

    told_of_a_corner(bench).is_some()
}

pub fn is_told(
    ui: &Ui,
    response: &Response,
    (bench, sight): (&Bench, Option<&Sight<'_>>),
    brush: Option<&str>,
) {
    if response.clicked_by(PointerButton::Primary) || response.drag_started() {
        aloud::is_pressed_into(response);
    }

    aloud::ring(ui, response, response.rect);

    if !aloud::is_read(ui.ctx()) {
        return;
    }

    let corner = told_of_a_corner(bench)
        .map(|corner| format!(", {corner}"))
        .unwrap_or_default();

    look::named_as(
        ui,
        response,
        Role::Canvas,
        &(told(bench, sight, brush) + corner.as_str()),
    );

    if response.has_focus() && !bench.plays {
        aloud::told(ui, response, |node| node.set_live(Live::Polite));
    }
}

fn nearest_axis(axes: &Mat3, wanted: Vec3) -> (usize, Vec3) {
    let along = |axis: usize| axes.col(axis).dot(wanted);
    let axis = (0..3)
        .max_by(|one, other| along(*one).abs().total_cmp(&along(*other).abs()))
        .unwrap_or_default();

    (axis, axes.col(axis) * along(axis).signum())
}

fn changed(
    tool: Tool,
    handles: &Handles,
    camera: &Camera,
    (steps, lifts): (Arrows, i32),
    snap: Steps,
) -> Option<(Grip, Change)> {
    let up = if handles.in_a_plane { Vec3::Z } else { Vec3::Y };
    let ahead = if handles.in_a_plane {
        Vec3::Y
    } else {
        up.cross(camera.right)
    };

    let (by, wanted) = if steps.right != 0 {
        (steps.right, camera.right)
    } else if steps.down != 0 {
        (-steps.down, ahead)
    } else if lifts != 0 && !(handles.in_a_plane && tool == Tool::Move) {
        (lifts, up)
    } else {
        return None;
    };

    match tool {
        Tool::Move | Tool::Select => {
            let (axis, toward) = nearest_axis(&handles.axes, wanted);
            let metres = toward.as_dvec3() * f64::from(by) * snap.metres;

            Some((Grip::Along(axis), Change::Moved(metres)))
        }

        Tool::Turn => {
            let around = match (steps.right != 0, steps.down != 0) {
                (true, _) => up,
                (_, true) if handles.in_a_plane => return None,
                (_, true) => -camera.right,
                _ => ahead,
            };
            let (axis, toward) = nearest_axis(&handles.axes, around);

            Some((
                Grip::Around(axis),
                Change::Turned(Quat::from_axis_angle(toward, by as f32 * snap.radians())),
            ))
        }

        Tool::Scale => Some((Grip::Whole, Change::Scaled((1.0 + snap.scale).powi(by)))),
        Tool::Shape | Tool::Rooms => None,
    }
}

pub(super) fn leads(
    document: &mut Document,
    (named, hand): (&'static str, Hand),
    taken: Vec<TakenHold>,
    (change, handles): (Change, &Handles),
) {
    let moved = taken.into_iter().map(|taken| {
        let at = change.made_to(&taken.stood.at, handles.at);

        (taken, at)
    });

    document.stands_in_the_game(named, hand, moved);
}

impl Viewport {
    pub(super) fn reaches_into_the_game(
        &mut self,
        ui: &Ui,
        response: &Response,
        (bench, stage): (&mut Bench, &Stage),
        camera: &Camera,
    ) {
        let pressed = aloud::pressed(ui, response);

        self.asks_to_go_in = pressed.opens;
        self.is_on_a_handle = false;

        if let Some(moved) = self.moved_in_the_game.take()
            && let Some(document) = &bench.document
        {
            self.told_of_the_moved = where_it_is_in_the_game(document, stage, &moved);
        }

        aloud::says(ui, "what was moved in the game", &self.told_of_the_moved);

        if self.is_in_the_game || !stage.plays_what_is_edited() || bench.clipping.poses() {
            self.lets_go_of_the_handles(bench);

            return;
        }

        let moves = if pressed.stretches.are_any() {
            pressed.stretches.times(TIMES_A_LONG_STEP)
        } else {
            pressed.moves
        };

        if moves.are_any() || pressed.lifts != 0 {
            self.moves_what_is_chosen((bench, stage), camera, (moves, pressed.lifts));
        }

        let handles = self.handles(bench, stage);
        let pointer = ui
            .input(|input| input.pointer.latest_pos())
            .filter(|_| response.hovered() || self.is_at_work());

        let held = self
            .grip_held()
            .or_else(|| handles.as_ref()?.grip_at(bench.tool, camera, pointer?));

        if let Some(handles) = &handles {
            handles.paint(bench.tool, held, camera, &ui.painter_at(self.shown_in));
        }

        self.is_on_a_handle = held.is_some();
        self.drags(ui, response, (bench, stage), handles, held, camera);
    }

    pub(super) fn steps(
        &mut self,
        ui: &Ui,
        response: &Response,
        (bench, stage): (&mut Bench, &Stage),
        camera: &Camera,
        view: &mut View,
    ) -> bool {
        let mut pressed = aloud::pressed(ui, response);

        if bench.tool == Tool::Rooms && !bench.edits_a_flat_scene() {
            self.brushes.rooms.hears_the_keys(bench, &mut pressed);
        }

        self.brushes.guided.is_heard(ui, response, &mut pressed);

        if pressed.opens && !bench.chosen.is_empty() {
            bench.asks.push(Ask::Frame);
        }

        let moved = if pressed.stretches.are_any() {
            pressed.stretches.times(TIMES_A_LONG_STEP)
        } else {
            pressed.moves
        };

        let has_a_corner = goes_by_the_corners(ui, response, bench);

        if has_a_corner && moved.are_any() {
            nudges_the_chosen(bench, camera, moved);
        } else if !has_a_corner && (moved.are_any() || pressed.lifts != 0) {
            self.moves_what_is_chosen((bench, stage), camera, (moved, pressed.lifts));
        }

        let is_moved = pressed.goes.are_any()
            || pressed.adds.are_any()
            || pressed.pages != 0
            || pressed.zooms != 0;

        if !is_moved {
            return false;
        }

        if let Some(flat) = view.flat {
            let steps = if pressed.adds.are_any() {
                pressed.adds
            } else {
                pressed.goes
            };
            let by = flat.high * SHARE_PANNED;
            let high = (flat.high * NEARER_A_PRESS.powi(pressed.zooms - pressed.pages))
                .clamp(LEAST_HIGH, MOST_HIGH);

            view.position += DVec3::new(
                f64::from(steps.right as f32 * by),
                f64::from(-steps.down as f32 * by),
                0.0,
            );
            view.flat = Some(Flat { high });

            return true;
        }

        if pressed.goes.are_any() {
            let turned = turned(
                view,
                pressed.goes.right as f32 * RADIANS_A_PRESS,
                -pressed.goes.down as f32 * RADIANS_A_PRESS,
            );

            view.toward = turned * Vec3::NEG_Z;
            view.up = Vec3::Y;
        }

        let far = self.metres_to_the_middle;
        let aside = camera.right * pressed.adds.right as f32 - camera.up * pressed.adds.down as f32;
        let ahead = camera.toward * -pressed.pages as f32;
        let nearer = NEARER_A_PRESS.powi(pressed.zooms);

        view.position += ((aside + ahead) * far * SHARE_PANNED).as_dvec3();
        view.position += (camera.toward * far * (1.0 - nearer)).as_dvec3();
        self.metres_to_the_middle = (far * nearer).max(LEAST_METRES_TO_THE_MIDDLE);

        true
    }

    fn moves_what_is_chosen(
        &mut self,
        (bench, stage): (&mut Bench, &Stage),
        camera: &Camera,
        steps: (Arrows, i32),
    ) {
        let snap = bench.steps;

        if bench.clipping.poses() {
            let tool = bench.tool;

            self.poses_by_keys((bench, stage), |handles| {
                changed(tool, handles, camera, steps, snap)
            });

            return;
        }

        if let Some(document) = &bench.document {
            let chosen = document.outermost(&bench.chosen);

            if let (_, Some(stays)) = bench.kept_back.movable(document, chosen) {
                bench.messages.say(Level::WARN, stays.to_string());
            }
        }

        let hand = bench.hand();
        let plays = bench.plays;
        let follows = bench.follows_surfaces && !self.in_a_plane && !plays;
        let Some(handles) = self.handles(bench, stage) else {
            return;
        };
        let Some((grip, change)) = changed(bench.tool, &handles, camera, steps, snap) else {
            return;
        };
        let Some(document) = &mut bench.document else {
            return;
        };

        let (movable, _) = bench
            .kept_back
            .movable(document, document.outermost(&bench.chosen));

        if movable.is_empty() {
            return;
        }

        let stood: Vec<Stood> = movable
            .into_iter()
            .filter(|id| !plays || stage.hangs_as_written(id))
            .filter_map(|id| where_it_stands(document, stage, id))
            .collect();

        if plays {
            let taken = stood
                .into_iter()
                .filter_map(|stood| document.takes_hold_of(stood))
                .collect();

            leads(document, (grip.named(), hand), taken, (change, &handles));
            self.moved_in_the_game = bench.foremost.clone();

            return;
        }

        let (change, along) = match change {
            Change::Moved(by) if follows && by.y == 0.0 => {
                let caught = Following::begins(document, stage, &stood)
                    .caught_after(by, by.length() * SHARE_OF_A_STEP_CAUGHT_WITHIN)
                    .unwrap_or_default();

                (Change::Moved(by + caught), Some(by.length() as f32))
            }

            change => (change, None),
        };
        let keying = stage
            .moment()
            .map(|moment| Keying::begins(document, moment, grip, &stood));
        let to: Vec<Stood> = stood
            .iter()
            .map(|stood| Stood {
                at: change.made_to(&stood.at, handles.at),
                ..stood.clone()
            })
            .collect();

        match keying {
            Some(keying) => keying.stands(document, hand, &to),
            None => document.stand(grip.named(), hand, &to),
        }

        if let Some(climbs) = along {
            let how = SetDown {
                leans: Leans::AsItStands,
                climbs,
                named: grip.named(),
                hand,
                grip: Some(grip),
            };
            let falling = moved_with(falling(document, stage, &stood), change, handles.at);

            self.lets_down_what_moved(document, how, (falling, to));
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};
    use glam::{DVec3, Mat3, Vec3};
    use laurus_render::{Exposure, Grading, Lens, Shutter, View};

    use super::{Arrows, changed};
    use crate::{
        camera::Camera,
        handles::{Change, DEGREES_OFFERED, Handles, METRES_OFFERED, SCALES_OFFERED, Steps, Tool},
    };

    fn camera() -> Camera {
        Camera::of(
            &View {
                position: DVec3::new(0.0, 2.0, 6.0),
                toward: Vec3::new(0.0, -0.3, -1.0).normalize(),
                up: Vec3::Y,
                vertical_field: 1.0,
                exposure: Exposure::Metered { brighter: 0.0 },
                white: None,
                flat: None,
                grade: Grading::NONE,
                lens: Lens::NONE,
                shutter: Shutter::NONE,
            },
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0)),
        )
    }

    fn pressed_right(tool: Tool, steps: Steps) -> Change {
        let handles = Handles {
            at: DVec3::ZERO,
            axes: Mat3::IDENTITY,
            in_a_plane: false,
        };
        let right = Arrows { right: 1, down: 0 };

        changed(tool, &handles, &camera(), (right, 0), steps)
            .expect("a change")
            .1
    }

    #[test]
    fn a_nudge_goes_by_the_step_of_each_kind_that_is_chosen() {
        for metres in METRES_OFFERED {
            let steps = Steps {
                metres,
                ..Steps::default()
            };
            let Change::Moved(by) = pressed_right(Tool::Move, steps) else {
                panic!("it moves");
            };

            assert!((by - DVec3::X * metres).length() < 1e-9, "{by}");
        }

        for degrees in DEGREES_OFFERED {
            let steps = Steps {
                degrees,
                ..Steps::default()
            };
            let Change::Turned(turn) = pressed_right(Tool::Turn, steps) else {
                panic!("it turns");
            };

            assert!((turn.to_axis_angle().1.to_degrees() - degrees).abs() < 1e-3);
        }

        for scale in SCALES_OFFERED {
            let steps = Steps {
                scale,
                ..Steps::default()
            };
            let Change::Scaled(times) = pressed_right(Tool::Scale, steps) else {
                panic!("it scales");
            };

            assert!((times - (1.0 + scale)).abs() < 1e-6);
        }
    }
}
