use egui::{Key, Painter, Pos2, Response, Stroke, Ui};
use glam::{DVec3, Mat3};
use laurus_runtime::Stage;

use super::{timeline, viewport::Viewport};
use crate::{
    aloud,
    bench::Bench,
    camera::Camera,
    clipping::{Posed, Whose},
    document::Hand,
    handles::{Change, Grip, Handles, Tool},
    look,
};

const HALF_A_JOINT: f32 = 3.5;
const HALF_A_CHOSEN_JOINT: f32 = 5.0;
const NEAR_ENOUGH_TO_TAKE: f32 = 9.0;
const ON_THE_DOT: f32 = 6.0;
const POINTS_BEFORE_IT_MOVES: f32 = 3.0;
const FACING_THE_EYE: usize = 2;

struct Spot {
    name: String,
    under: Option<usize>,
    at: DVec3,
}

pub struct Joints {
    spots: Vec<Option<Spot>>,
}

struct Held {
    grip: Grip,
    handles: Handles,
    from: Pos2,
    posed: Posed,
    hand: Hand,
    is_moved: bool,
}

#[derive(Default)]
pub struct Posing {
    held: Option<Held>,
}

impl Joints {
    pub fn seen(bench: &Bench, stage: &Stage) -> Option<Self> {
        let clipping = &bench.clipping;

        if !clipping.poses() || matches!(bench.tool, Tool::Shape | Tool::Rooms) {
            return None;
        }

        let of = clipping.of.as_ref()?;
        let rig = stage.clips_of(&clipping.model)?.as_it_came();
        let standing = stage.standing_of(of)?;
        let stands = stage.joints_of(of)?;

        let is_shown = |joint: usize| {
            rig.skins.is_empty()
                || clipping.joint.as_ref() == Some(&rig.joints[joint].name)
                || rig
                    .skins
                    .iter()
                    .any(|skin| skin.joints.contains(&(joint as u32)))
        };
        let spots = rig
            .joints
            .iter()
            .zip(stands)
            .enumerate()
            .map(|(at, (joint, stands))| {
                is_shown(at).then(|| Spot {
                    name: joint.name.clone(),
                    under: joint.under.map(|under| under as usize),
                    at: standing.at
                        + (standing.turned * glam::Vec3::from(stands.translation)).as_dvec3(),
                })
            })
            .collect();

        Some(Self { spots })
    }

    pub fn under(&self, camera: &Camera, pointer: Pos2) -> Option<&str> {
        self.within(camera, pointer, NEAR_ENOUGH_TO_TAKE)
    }

    pub fn are_led_from(&self, camera: &Camera, pointer: Pos2) -> bool {
        self.within(camera, pointer, ON_THE_DOT).is_some()
    }

    fn within(&self, camera: &Camera, pointer: Pos2, reach: f32) -> Option<&str> {
        self.spots
            .iter()
            .flatten()
            .filter_map(|spot| Some((spot, camera.shows(spot.at)?.distance(pointer))))
            .filter(|(_, away)| *away <= reach)
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(spot, _)| spot.name.as_str())
    }

    pub fn paint(
        &self,
        camera: &Camera,
        painter: &Painter,
        chosen: Option<&str>,
        pointed: Option<&str>,
    ) {
        for spot in self.spots.iter().flatten() {
            let above = spot.under.and_then(|under| self.spots[under].as_ref());

            if let Some(above) = above
                && let Some(bone) = camera.shows_line(above.at, spot.at)
            {
                painter.line_segment(bone, Stroke::new(look::RULE * 2.0, look::GLASS));
                painter.line_segment(bone, Stroke::new(1.0, look::TEXT));
            }
        }

        for spot in self.spots.iter().flatten() {
            let Some(at) = camera.shows(spot.at) else {
                continue;
            };
            let (half, colour) = if chosen == Some(&spot.name) {
                (HALF_A_CHOSEN_JOINT, look::ACCENT)
            } else if pointed == Some(&spot.name) {
                (HALF_A_CHOSEN_JOINT, look::BRIGHT)
            } else {
                (HALF_A_JOINT, look::TEXT)
            };

            painter.circle(
                at,
                half,
                colour,
                look::hairline(painter.ctx(), look::UNDER_ALL),
            );
        }
    }
}

fn facing_the_eye(at: DVec3, camera: &Camera) -> Handles {
    Handles {
        at,
        axes: Mat3::from_cols(camera.right, camera.up, -camera.toward),
        in_a_plane: false,
    }
}

pub fn handles_of_the_joint(bench: &Bench, stage: &Stage) -> Option<Handles> {
    let standing = Posed::of(bench, stage)?.standing();

    Some(Handles {
        at: standing.at,
        axes: if bench.in_its_own_axes {
            standing.turned
        } else {
            Mat3::IDENTITY
        },
        in_a_plane: bench.edits_a_flat_scene(),
    })
}

pub fn told(bench: &Bench, stage: &Stage) -> Option<String> {
    let clipping = &bench.clipping;
    let clip = &clipping.opened.as_ref().filter(|_| clipping.poses())?.clip;
    let moment = timeline::told(clipping.at);

    let Some((joint, posed)) = clipping.joint.as_ref().zip(Posed::of(bench, stage)) else {
        return Some(format!(
            "View, posing {clip} at {moment}, no joint selected"
        ));
    };
    let [x, y, z] = posed.standing().at.to_array().map(aloud::written);

    Some(format!(
        "View, posing {joint} of {clip} at {moment}, at {x}, {y}, {z}"
    ))
}

impl Posing {
    pub const fn holds_a_joint(&self) -> bool {
        self.held.is_some()
    }

    pub fn grip(&self) -> Option<Grip> {
        self.held.as_ref().map(|held| held.grip)
    }

    pub fn lets_go(&mut self) {
        self.held = None;
    }

    fn takes_hold(
        &mut self,
        (bench, stage): (&mut Bench, &Stage),
        (joints, camera): (&Joints, &Camera),
        (handles, grip): (Option<Handles>, Option<Grip>),
        from: Pos2,
    ) {
        let hand = bench.hand();
        let by_a_handle = handles.zip(grip);

        let (handles, grip) = if let Some(by_a_handle) = by_a_handle {
            by_a_handle
        } else {
            let Some(joint) = joints.under(camera, from) else {
                return;
            };

            bench.clipping.chosen = None;
            bench.clipping.stands_on(&Whose::Joint(joint.to_owned()));

            if !matches!(bench.tool, Tool::Move | Tool::Select) {
                return;
            }

            let Some(posed) = Posed::of(bench, stage) else {
                return;
            };

            (
                facing_the_eye(posed.standing().at, camera),
                Grip::Across(FACING_THE_EYE),
            )
        };

        if bench.keeps_the_posed_still() {
            return;
        }

        self.held = Posed::of(bench, stage).map(|posed| Held {
            grip,
            handles,
            from,
            posed,
            hand,
            is_moved: false,
        });
    }

    pub fn goes_on(
        &mut self,
        (ui, response): (&Ui, &Response),
        (bench, stage): (&mut Bench, &Stage),
        (joints, camera): (&Joints, &Camera),
        handles: (Option<Handles>, Option<Grip>),
    ) -> bool {
        let (pressed, down, pointer, snaps, stops, orbits) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers.command,
                input.key_pressed(Key::Escape),
                input.modifiers.alt,
            )
        });

        if let (true, true, false, Some(from)) = (pressed, response.hovered(), orbits, pointer) {
            self.takes_hold((bench, stage), (joints, camera), handles, from);
        }

        let Some(held) = &mut self.held else {
            return self.is_clicked(response, bench, (joints, camera), orbits);
        };

        if stops {
            if let Some(document) = &mut bench.document {
                document.takes_back(held.hand);
            }

            self.held = None;

            return true;
        }

        if let Some(to) = pointer {
            held.is_moved |= to.distance(held.from) > POINTS_BEFORE_IT_MOVES;

            let change = held
                .handles
                .change(held.grip, camera, held.from, to, (snaps, bench.steps))
                .filter(|_| held.is_moved);

            if let Some(change) = change {
                bench.poses(&held.posed, change);
            }
        }

        if !down {
            if let Some(document) = &mut bench.document {
                document.lets_go();
            }

            self.held = None;
        }

        true
    }

    fn is_clicked(
        &self,
        response: &Response,
        bench: &mut Bench,
        (joints, camera): (&Joints, &Camera),
        orbits: bool,
    ) -> bool {
        let Some(at) = response
            .interact_pointer_pos()
            .filter(|_| response.clicked() && !orbits)
        else {
            return false;
        };

        joints.under(camera, at).is_some() || bench.clipping.joint.take().is_some()
    }
}

impl Viewport {
    pub(super) fn poses_by_keys(
        &self,
        (bench, stage): (&mut Bench, &Stage),
        change: impl FnOnce(&Handles) -> Option<(Grip, Change)>,
    ) {
        if let Some(handles) = self.handles(bench, stage)
            && let Some((_, change)) = change(&handles)
            && !bench.keeps_the_posed_still()
            && let Some(posed) = Posed::of(bench, stage)
        {
            bench.poses(&posed, change);
        }
    }
}
