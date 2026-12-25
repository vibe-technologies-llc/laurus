use std::f32::consts::TAU;

use egui::{Color32, Painter, Pos2, Shape, Stroke, pos2};
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_scene::Standing;

use crate::{camera::Camera, look};

const COMPASS: f32 = 24.0;
const SHORTEST_ARROW: f32 = 6.0;
const LONG: f32 = 92.0;
const PLANE_FROM: f32 = 0.22;
const PLANE_TO: f32 = 0.42;
const WITHIN_REACH: f32 = 8.0;
const AROUND_THE_MIDDLE: f32 = 11.0;
const SIDES_OF_A_RING: usize = 72;
const EDGE_ON: f32 = 0.25;
const POINTS_TO_DOUBLE: f32 = 120.0;
const ON_ONE_ANOTHER: f32 = 1.0;
const THINNEST_PLANE: f32 = 48.0;

pub const METRES_OFFERED: [f64; 6] = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0];
pub const DEGREES_OFFERED: [f32; 4] = [5.0, 15.0, 45.0, 90.0];
pub const SCALES_OFFERED: [f32; 3] = [0.05, 0.1, 0.25];
const SMALLEST: f32 = 0.01;
const EVERY_AXIS: &[usize] = &[0, 1, 2];
const ACROSS_THE_PLANE: &[usize] = &[0, 1];
const OUT_OF_THE_PLANE: &[usize] = &[2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    pub metres: f64,
    pub degrees: f32,
    pub scale: f32,
}

impl Default for Steps {
    fn default() -> Self {
        Self {
            metres: 0.25,
            degrees: 15.0,
            scale: 0.1,
        }
    }
}

impl Steps {
    pub fn snapped(self, metres: f64, snaps: bool) -> f64 {
        if snaps {
            (metres / self.metres).round() * self.metres
        } else {
            metres
        }
    }

    pub fn radians(self) -> f32 {
        self.degrees.to_radians()
    }

    pub fn larger_metres(self) -> Self {
        let metres = METRES_OFFERED
            .into_iter()
            .find(|offered| *offered > self.metres)
            .unwrap_or(self.metres);

        Self { metres, ..self }
    }

    pub fn smaller_metres(self) -> Self {
        let metres = METRES_OFFERED
            .into_iter()
            .rev()
            .find(|offered| *offered < self.metres)
            .unwrap_or(self.metres);

        Self { metres, ..self }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    Select,
    #[default]
    Move,
    Turn,
    Scale,
    Shape,
    Rooms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Along(usize),
    Across(usize),
    Around(usize),
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Moved(DVec3),
    Turned(Quat),
    Scaled(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handles {
    pub at: DVec3,
    pub axes: Mat3,
    pub in_a_plane: bool,
}

fn off_a_line(point: Pos2, [from, to]: [Pos2; 2]) -> f32 {
    let along = to - from;
    let share = if along.length_sq() > 0.0 {
        ((point - from).dot(along) / along.length_sq()).clamp(0.0, 1.0)
    } else {
        0.0
    };

    point.distance(from + along * share)
}

fn others(axis: usize) -> [usize; 2] {
    [(axis + 1) % 3, (axis + 2) % 3]
}

impl Grip {
    pub const fn named(self) -> &'static str {
        match self {
            Self::Along(_) | Self::Across(_) => "move",
            Self::Around(_) => "turn",
            Self::Whole => "scale",
        }
    }
}

impl Change {
    #[must_use]
    pub fn made_to(&self, standing: &Standing, around: DVec3) -> Standing {
        match *self {
            Self::Moved(by) => Standing {
                at: standing.at + by,
                ..*standing
            },

            Self::Turned(turn) => Standing {
                at: around + turn.as_dquat() * (standing.at - around),
                turned: Mat3::from_quat(turn) * standing.turned,
            },

            Self::Scaled(times) => Standing {
                at: around + (standing.at - around) * f64::from(times),
                turned: standing.turned * times,
            },
        }
    }
}

impl Handles {
    fn axis(&self, axis: usize) -> Vec3 {
        self.axes.col(axis)
    }

    const fn moved_along(&self) -> &'static [usize] {
        if self.in_a_plane {
            ACROSS_THE_PLANE
        } else {
            EVERY_AXIS
        }
    }

    const fn facing(&self) -> &'static [usize] {
        if self.in_a_plane {
            OUT_OF_THE_PLANE
        } else {
            EVERY_AXIS
        }
    }

    fn length(&self, camera: &Camera) -> f32 {
        camera.metres_a_point_at(self.at) * LONG
    }

    fn tip(&self, camera: &Camera, axis: usize) -> DVec3 {
        self.at + (self.axis(axis) * self.length(camera)).as_dvec3()
    }

    fn plane(&self, camera: &Camera, facing: usize) -> Option<[Pos2; 4]> {
        let [one, other] = others(facing).map(|axis| self.axis(axis) * self.length(camera));

        let corner = |a: f32, b: f32| camera.shows(self.at + (one * a + other * b).as_dvec3());

        let corners = [
            corner(PLANE_FROM, PLANE_FROM)?,
            corner(PLANE_TO, PLANE_FROM)?,
            corner(PLANE_TO, PLANE_TO)?,
            corner(PLANE_FROM, PLANE_TO)?,
        ];

        (covered(corners) >= THINNEST_PLANE).then_some(corners)
    }

    fn ring(&self, camera: &Camera, around: usize) -> Vec<[Pos2; 2]> {
        let [one, other] = others(around).map(|axis| self.axis(axis));
        let radius = self.length(camera);
        let from_the_eye = (self.at - camera.at).as_vec3().normalize_or(camera.toward);

        let outward = |turn: usize| {
            let angle = turn as f32 / SIDES_OF_A_RING as f32 * TAU;

            one * angle.cos() + other * angle.sin()
        };

        (0..SIDES_OF_A_RING)
            .filter(|turn| outward(*turn).dot(from_the_eye) < 0.1)
            .filter_map(|turn| {
                let [from, to] =
                    [turn, turn + 1].map(|turn| self.at + (outward(turn) * radius).as_dvec3());

                camera.shows_line(from, to)
            })
            .collect()
    }

    pub fn grip_at(&self, tool: Tool, camera: &Camera, pointer: Pos2) -> Option<Grip> {
        let middle = camera.shows(self.at)?;
        let nearest = |found: Vec<(Grip, f32)>| {
            found
                .into_iter()
                .filter(|(_, off)| *off <= WITHIN_REACH)
                .min_by(|(_, one), (_, other)| one.total_cmp(other))
                .map(|(grip, _)| grip)
        };

        match tool {
            Tool::Select | Tool::Shape | Tool::Rooms => None,

            Tool::Move => {
                let within = self.facing().iter().copied().find(|axis| {
                    self.plane(camera, *axis).is_some_and(|corners| {
                        let centre = corners
                            .iter()
                            .fold(egui::Vec2::ZERO, |sum, corner| sum + corner.to_vec2())
                            * 0.25;

                        pointer.distance(centre.to_pos2()) <= WITHIN_REACH
                    })
                });

                if let Some(axis) = within {
                    return Some(Grip::Across(axis));
                }

                nearest(
                    self.moved_along()
                        .iter()
                        .filter_map(|&axis| {
                            let tip = camera
                                .shows(self.tip(camera, axis))
                                .filter(|tip| tip.distance(middle) >= SHORTEST_ARROW)?;

                            Some((Grip::Along(axis), off_a_line(pointer, [middle, tip])))
                        })
                        .collect(),
                )
            }

            Tool::Turn => nearest(
                self.facing()
                    .iter()
                    .flat_map(|&axis| {
                        self.ring(camera, axis)
                            .into_iter()
                            .map(move |side| (Grip::Around(axis), off_a_line(pointer, side)))
                    })
                    .collect(),
            ),

            Tool::Scale => (pointer.distance(middle) <= AROUND_THE_MIDDLE
                || self.moved_along().iter().any(|&axis| {
                    camera
                        .shows(self.tip(camera, axis))
                        .is_some_and(|tip| off_a_line(pointer, [middle, tip]) <= WITHIN_REACH)
                }))
            .then_some(Grip::Whole),
        }
    }

    pub fn change(
        &self,
        grip: Grip,
        camera: &Camera,
        from: Pos2,
        to: Pos2,
        (snaps, steps): (bool, Steps),
    ) -> Option<Change> {
        let rays = [from, to].map(|at| camera.ray(at));

        match grip {
            Grip::Along(axis) => {
                let axis = self.axis(axis);
                let [from, to] = rays.map(|ray| ray.nearest_along(self.at, axis));

                let metres = steps.snapped(to? - from?, snaps);

                Some(Change::Moved(axis.as_dvec3() * metres))
            }

            Grip::Across(facing) => {
                let [from, to] = rays.map(|ray| ray.meets_plane(self.at, self.axis(facing)));

                let moved = to? - from?;

                let moved = others(facing)
                    .into_iter()
                    .map(|axis| {
                        let axis = self.axis(axis).as_dvec3();

                        axis * steps.snapped(moved.dot(axis), snaps)
                    })
                    .sum();

                Some(Change::Moved(moved))
            }

            Grip::Around(around) => {
                let radians = self.turned_by(around, camera, from, to)?;
                let radians = if snaps {
                    (radians / steps.radians()).round() * steps.radians()
                } else {
                    radians
                };

                Some(Change::Turned(Quat::from_axis_angle(
                    self.axis(around),
                    radians,
                )))
            }

            Grip::Whole => {
                let moved = to - from;
                let times = ((moved.x - moved.y) / POINTS_TO_DOUBLE).exp2();
                let times = if snaps {
                    (times / steps.scale).round() * steps.scale
                } else {
                    times
                };

                Some(Change::Scaled(times.max(SMALLEST)))
            }
        }
    }

    fn turned_by(&self, around: usize, camera: &Camera, from: Pos2, to: Pos2) -> Option<f32> {
        let axis = self.axis(around);
        let seen_along = (self.at - camera.at).as_vec3().normalize_or(camera.toward);

        if axis.dot(seen_along).abs() > EDGE_ON {
            let [from, to] = [from, to].map(|at| {
                camera
                    .ray(at)
                    .meets_plane(self.at, axis)
                    .map(|met| (met - self.at).as_vec3())
            });

            let [from, to] = [from?, to?];

            return Some(axis.dot(from.cross(to)).atan2(from.dot(to)));
        }

        let sideways = axis.cross(-seen_along).normalize_or(camera.right);
        let radius = self.length(camera);

        let [middle, beside] = [
            camera.shows(self.at)?,
            camera.shows(self.at + (sideways * radius).as_dvec3())?,
        ];

        let along = (beside - middle).normalized();

        Some((to - from).dot(along) / LONG)
    }

    pub fn paint(&self, tool: Tool, held: Option<Grip>, camera: &Camera, painter: &Painter) {
        let Some(middle) = camera.shows(self.at) else {
            return;
        };
        let coloured = |grip: Grip, axis: usize| {
            if held == Some(grip) {
                look::ACCENT
            } else {
                look::AXES[axis]
            }
        };

        match tool {
            Tool::Select | Tool::Shape | Tool::Rooms => {}

            Tool::Move => {
                for &axis in self.facing() {
                    let colour = coloured(Grip::Across(axis), axis);

                    if let Some(corners) = self.plane(camera, axis) {
                        painter.add(Shape::convex_polygon(
                            corners.to_vec(),
                            colour.gamma_multiply(0.35),
                            look::hairline(painter.ctx(), colour),
                        ));
                    }
                }

                for &axis in self.moved_along() {
                    if let Some(tip) = camera.shows(self.tip(camera, axis)) {
                        let colour = coloured(Grip::Along(axis), axis);

                        painter.line_segment([middle, tip], Stroke::new(look::RULE, colour));
                        arrow_head(painter, middle, tip, colour);
                    }
                }
            }

            Tool::Turn => {
                for &axis in self.facing() {
                    let colour = coloured(Grip::Around(axis), axis);

                    for side in self.ring(camera, axis) {
                        painter.line_segment(side, Stroke::new(look::RULE, colour));
                    }
                }
            }

            Tool::Scale => {
                for &axis in self.moved_along() {
                    if let Some(tip) = camera.shows(self.tip(camera, axis)) {
                        let colour = coloured(Grip::Whole, axis);

                        painter.line_segment([middle, tip], Stroke::new(look::RULE, colour));
                        painter.rect_filled(
                            egui::Rect::from_center_size(tip, egui::Vec2::splat(9.0)),
                            1.0,
                            colour,
                        );
                    }
                }
            }
        }

        painter.circle(
            middle,
            3.5,
            look::BRIGHT,
            look::hairline(painter.ctx(), look::UNDER_ALL),
        );
    }
}

fn covered(corners: [Pos2; 4]) -> f32 {
    let twice: f32 = (0..4)
        .map(|at| {
            let (from, to) = (corners[at], corners[(at + 1) % 4]);

            from.x * to.y - to.x * from.y
        })
        .sum();

    twice.abs() * 0.5
}

fn arrow_head(painter: &Painter, from: Pos2, tip: Pos2, colour: Color32) {
    let along = (tip - from).normalized();
    let aside = along.rot90();

    if from.distance(tip) < SHORTEST_ARROW {
        return;
    }

    painter.add(Shape::convex_polygon(
        vec![tip + along * 11.0, tip + aside * 5.0, tip - aside * 5.0],
        colour,
        Stroke::NONE,
    ));
}

fn labels(mut tips: [Pos2; 3]) -> [Pos2; 3] {
    let apart = 2.0 * look::PAD + look::TIGHT;

    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        let between = tips[b] - tips[a];

        if between.length() < apart {
            let direction = if between.length() < ON_ONE_ANOTHER {
                egui::Vec2::Y
            } else {
                between.normalized()
            };
            let middle = tips[a].lerp(tips[b], 0.5);

            tips[a] = middle - direction * (apart * 0.5);
            tips[b] = middle + direction * (apart * 0.5);
        }
    }

    tips
}

pub fn paint_the_axes(camera: &Camera, at: Pos2, painter: &Painter) {
    let tips = [Vec3::X, Vec3::Y, Vec3::Z]
        .map(|axis| at + egui::vec2(axis.dot(camera.right), -axis.dot(camera.up)) * COMPASS);

    painter.circle_filled(
        at,
        COMPASS + look::SPACE,
        look::UNDER_ALL.gamma_multiply(0.72),
    );

    for (tip, colour) in tips.into_iter().zip(look::AXES) {
        painter.line_segment([at, tip], Stroke::new(look::RULE, colour));
    }

    for ((tip, colour), name) in labels(tips)
        .into_iter()
        .zip(look::AXES)
        .zip(["X", "Y", "Z"])
    {
        painter.circle_filled(tip, look::PAD, colour);
        painter.text(
            pos2(tip.x, tip.y - 0.5),
            egui::Align2::CENTER_CENTER,
            name,
            egui::FontId::proportional(look::SMALL_TYPE),
            look::UNDER_ALL,
        );
    }
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, Rect, pos2, vec2};
    use glam::{DVec3, Mat3, Vec3};
    use laurus_render::{Exposure, Flat, Grading, Lens, Shutter, View};
    use laurus_scene::Standing;

    use super::{
        Change, DEGREES_OFFERED, Grip, Handles, METRES_OFFERED, PLANE_FROM, PLANE_TO,
        SCALES_OFFERED, Steps, Tool, labels,
    };
    use crate::camera::Camera;

    const HANDLES: Handles = Handles {
        at: DVec3::new(0.5, 1.0, -6.0),
        axes: Mat3::IDENTITY,
        in_a_plane: false,
    };

    fn camera() -> Camera {
        camera_at(
            DVec3::new(3.0, 4.0, 1.0),
            Vec3::new(-2.5, -3.0, -7.0).normalize(),
        )
    }

    fn camera_at(position: DVec3, toward: Vec3) -> Camera {
        Camera::of(
            &View {
                position,
                toward,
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

    fn shown(point: DVec3) -> Pos2 {
        camera().shows(point).expect("a point ahead")
    }

    #[test]
    fn two_axes_seen_together_still_have_separate_labels() {
        let tips = [pos2(16.0, 0.0), pos2(0.0, -24.0), pos2(16.0, 0.0)];
        let [x, y, z] = labels(tips);

        assert!(x.distance(z) >= crate::look::ICON);
        assert_eq!(y, tips[1]);
        assert_eq!(x.lerp(z, 0.5), tips[0]);
    }

    #[test]
    fn what_is_dragged_along_an_axis_stays_under_the_pointer() {
        let camera = camera();
        let gripped = HANDLES.at + DVec3::X * 0.5;

        let from = shown(gripped);
        let to = shown(gripped + DVec3::X * 1.6);

        assert_eq!(
            HANDLES.grip_at(Tool::Move, &camera, from),
            Some(Grip::Along(0))
        );

        let Some(Change::Moved(by)) =
            HANDLES.change(Grip::Along(0), &camera, from, to, (false, Steps::default()))
        else {
            panic!("it moves");
        };
        let Some(Change::Moved(snapped)) =
            HANDLES.change(Grip::Along(0), &camera, from, to, (true, Steps::default()))
        else {
            panic!("it moves");
        };

        assert!((by - DVec3::X * 1.6).length() < 1e-3, "{by}");
        assert!((snapped - DVec3::X * 1.5).length() < 1e-6, "{snapped}");
    }

    #[test]
    fn what_is_dragged_across_a_plane_never_leaves_it() {
        let camera = camera();
        let gripped = HANDLES.at + DVec3::new(0.3, 0.0, 0.3);
        let moved = DVec3::new(-0.7, 0.0, 1.1);

        let change = HANDLES.change(
            Grip::Across(1),
            &camera,
            shown(gripped),
            shown(gripped + moved),
            (false, Steps::default()),
        );

        let Some(Change::Moved(by)) = change else {
            panic!("it moves");
        };

        assert!((by - moved).length() < 1e-3, "{by}");
        assert_eq!(by.y, 0.0);
    }

    #[test]
    fn a_plane_seen_from_its_edge_is_neither_drawn_nor_gripped() {
        let camera = camera_at(HANDLES.at + DVec3::X * 8.0, Vec3::NEG_X);

        let reach = f64::from(HANDLES.length(&camera) * (PLANE_FROM + PLANE_TO) * 0.5);
        let facing_the_eye = camera
            .shows(HANDLES.at + (DVec3::Y + DVec3::Z) * reach)
            .expect("a point ahead");
        let seen_from_its_edge = camera
            .shows(HANDLES.at + (DVec3::Z + DVec3::X) * reach)
            .expect("a point ahead");

        assert!(HANDLES.plane(&camera, 0).is_some());
        assert!(HANDLES.plane(&camera, 1).is_none());
        assert!(HANDLES.plane(&camera, 2).is_none());
        assert_eq!(
            HANDLES.grip_at(Tool::Move, &camera, facing_the_eye),
            Some(Grip::Across(0))
        );
        assert_ne!(
            HANDLES.grip_at(Tool::Move, &camera, seen_from_its_edge),
            Some(Grip::Across(1))
        );
    }

    #[test]
    fn a_turn_takes_what_was_gripped_to_where_it_is_held() {
        let camera = camera();
        let radius = HANDLES.length(&camera);
        let from = HANDLES.at + DVec3::X * f64::from(radius);
        let to = HANDLES.at - DVec3::Z * f64::from(radius);

        let change = HANDLES
            .change(
                Grip::Around(1),
                &camera,
                shown(from),
                shown(to),
                (false, Steps::default()),
            )
            .expect("it turns");
        let turned = change.made_to(
            &Standing {
                at: from,
                ..Standing::default()
            },
            HANDLES.at,
        );

        assert!((turned.at - to).length() < 1e-3, "{}", turned.at);
        assert!((turned.toward(Vec3::X) - Vec3::NEG_Z).length() < 1e-3);
    }

    #[test]
    fn a_ring_seen_from_its_edge_still_turns() {
        let camera = camera();
        let edge_on = Handles {
            axes: Mat3::from_cols(camera.right, camera.up, -camera.toward),
            at: camera.at + (camera.toward * 5.0).as_dvec3(),
            in_a_plane: false,
        };
        let middle = shown(edge_on.at);

        let change = edge_on.change(
            Grip::Around(1),
            &camera,
            middle,
            middle + vec2(46.0, 0.0),
            (false, Steps::default()),
        );

        let Some(Change::Turned(turn)) = change else {
            panic!("it turns");
        };
        let nearest = turn * -camera.toward;

        assert!(nearest.dot(camera.right) > 0.4, "{nearest}");
    }

    #[test]
    fn scaling_keeps_what_is_around_the_middle_around_it() {
        let camera = camera();
        let middle = shown(HANDLES.at);

        let change = HANDLES
            .change(
                Grip::Whole,
                &camera,
                middle,
                middle + vec2(120.0, 0.0),
                (true, Steps::default()),
            )
            .expect("it scales");
        let scaled = change.made_to(
            &Standing {
                at: HANDLES.at + DVec3::Y,
                ..Standing::default()
            },
            HANDLES.at,
        );

        assert_eq!(
            HANDLES.grip_at(Tool::Scale, &camera, middle),
            Some(Grip::Whole)
        );
        assert!((scaled.scale() - 2.0).abs() < 1e-5);
        assert!((scaled.at - HANDLES.at - DVec3::Y * 2.0).length() < 1e-5);
    }

    #[test]
    fn handles_in_a_plane_move_and_turn_what_they_hold_only_within_it() {
        let camera = Camera::of(
            &View {
                position: DVec3::ZERO,
                toward: Vec3::NEG_Z,
                up: Vec3::Y,
                vertical_field: 1.0,
                exposure: Exposure::Metered { brighter: 0.0 },
                white: None,
                flat: Some(Flat { high: 6.0 }),
                grade: Grading::NONE,
                lens: Lens::NONE,
                shutter: Shutter::NONE,
            },
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0)),
        );
        let flat = Handles {
            at: DVec3::new(0.5, 1.0, 0.2),
            axes: Mat3::IDENTITY,
            in_a_plane: true,
        };

        let middle = camera.shows(flat.at).expect("a point ahead");

        let grips = (-60..=60)
            .step_by(4)
            .flat_map(|x| {
                (-60..=60)
                    .step_by(4)
                    .map(move |y| middle + vec2(x as f32, y as f32))
            })
            .flat_map(|at| [Tool::Move, Tool::Turn].map(|tool| flat.grip_at(tool, &camera, at)))
            .flatten()
            .collect::<Vec<_>>();
        let moved = flat.change(
            Grip::Across(2),
            &camera,
            middle,
            middle + vec2(40.0, -25.0),
            (false, Steps::default()),
        );

        assert!(grips.contains(&Grip::Across(2)));
        assert!(grips.contains(&Grip::Around(2)));
        assert!(
            grips
                .iter()
                .all(|grip| matches!(grip, Grip::Along(0 | 1) | Grip::Across(2) | Grip::Around(2))),
            "{grips:?}"
        );

        let Some(Change::Moved(by)) = moved else {
            panic!("it moves");
        };

        assert!(by.z.abs() < 1e-9 && by.x > 0.0 && by.y > 0.0, "{by}");
    }

    #[test]
    fn what_is_dragged_goes_by_the_step_of_each_kind_that_is_chosen() {
        let camera = camera();
        let from = shown(HANDLES.at + DVec3::X * 0.5);
        let to = shown(HANDLES.at + DVec3::X * 2.1);

        for metres in METRES_OFFERED {
            let steps = Steps {
                metres,
                ..Steps::default()
            };
            let Some(Change::Moved(by)) =
                HANDLES.change(Grip::Along(0), &camera, from, to, (true, steps))
            else {
                panic!("it moves");
            };

            assert!(
                (by.x - (1.6 / metres).round() * metres).abs() < 1e-6,
                "{metres}: {by}"
            );
        }

        for degrees in DEGREES_OFFERED {
            let steps = Steps {
                degrees,
                ..Steps::default()
            };
            let Some(Change::Turned(turn)) =
                HANDLES.change(Grip::Around(1), &camera, from, to, (true, steps))
            else {
                panic!("it turns");
            };
            let turned = turn.to_axis_angle().1.to_degrees();

            assert!(
                (turned / degrees - (turned / degrees).round()).abs() < 1e-3,
                "{degrees}: {turned}"
            );
        }

        for scale in SCALES_OFFERED {
            let steps = Steps {
                scale,
                ..Steps::default()
            };
            let middle = shown(HANDLES.at);

            let Some(Change::Scaled(times)) = HANDLES.change(
                Grip::Whole,
                &camera,
                middle,
                middle + vec2(70.0, 0.0),
                (true, steps),
            ) else {
                panic!("it scales");
            };

            assert!(
                (times / scale - (times / scale).round()).abs() < 1e-3,
                "{scale}: {times}"
            );
        }
    }

    #[test]
    fn the_step_in_metres_is_taken_to_the_next_offered_and_stops_at_the_ends() {
        let mut steps = Steps::default();

        for metres in [0.5, 1.0, 2.0, 2.0] {
            steps = steps.larger_metres();

            assert_eq!(steps.metres, metres);
        }

        for metres in [1.0, 0.5, 0.25, 0.1, 0.05, 0.05] {
            steps = steps.smaller_metres();

            assert_eq!(steps.metres, metres);
        }
    }
}
