use std::{collections::BTreeSet, f32::consts::FRAC_PI_2, time::Duration};

use egui::{Color32, Key, PointerButton, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, vec2};
use glam::{DVec3, EulerRot, Mat3, Quat, Vec3};
use laurus_render::{Aspect, Flat, Standing as InTheWorld, View};
use laurus_runtime::{InPixels, PanelThere, Pointed, PointedOut, Reach, Stage};
use laurus_scene::{Id, Lamp, Spot, Standing, View as Seen, Written};

use super::{
    dollies::Dollies,
    shaping::{Brushes, Pointed as PointedAt},
    touch::AllFelt,
    tree::{chosen_menu, glyph_of},
};
use crate::{
    bench::{Ask, Bench},
    bringing::{Goes, Ticket},
    camera::Camera,
    document::{Document, Hand, Stood},
    dragging::{Does, Load, Mark, Refused, Where, Would},
    face::stands_in_the_world,
    files::Found,
    glyph::Icon,
    handles::{Grip, Handles, paint_the_axes},
    look,
    moving::is_held_by_a_joint,
    panels::spoken,
};

const AROUND_WHERE_FILES_GO: f32 = 26.0;
const MOST_MARKS: usize = 4096;
const METRES_A_MARK_STANDS_OUT: f32 = 0.5;
pub const SHARE_OF_WHAT_IS_HIDDEN: f32 = 0.25;
pub const MOST_OUTLINED: usize = 256;
const FARTHEST_MARK: f64 = 250.0;
const AROUND_A_MARK: f32 = 13.0;
const METRES_AHEAD_AT_FIRST: f32 = 5.0;
const FARTHEST_PLACED: f32 = 60.0;
const NEARER_A_POINT: f32 = 0.0025;
const TURNED_A_POINT: f32 = 0.006;
const STEEPEST: f32 = 1.55;
const RADIUS_OF_WHAT_HAS_NONE: f32 = 0.4;
const SIDES_OF_A_CIRCLE: usize = 32;
const ON_THE_SCREEN: [&str; 3] = ["panel", "words", "picture"];
const PLACE: &str = "place";
const IN_THE_WORLD: [&str; 2] = [PLACE, "label"];
const THE_SAME_SPOT: f32 = 4.0;
const NEARER_THAN_A_LABEL: f32 = 0.99;
const LEAST_HIGH: f32 = 0.05;
const MOST_HIGH: f32 = 1e5;

fn would_land_in_the_view(load: &Load) -> Option<Would> {
    match load {
        Load::Entities(_) | Load::Pack { .. } => None,

        Load::File(_) | Load::Outside(_) | Load::Folder(_) => Some(
            load.refused_by_a_scene()
                .map_or(Would::Do(Does::Places(Where::InTheView)), Would::Not),
        ),
    }
}

fn has_a_place(written: &Written) -> bool {
    written.parts.contains_key(PLACE)
}

fn stands_on_the_screen_alone(written: &Written) -> bool {
    let has = |part: &str| written.parts.contains_key(part);

    ON_THE_SCREEN.iter().any(|part| has(part)) && !IN_THE_WORLD.iter().any(|part| has(part))
}

fn where_it_stands(document: &Document, stage: &Stage, id: Id) -> Option<Stood> {
    let written = document.scene().entities.get(&id)?;
    let seen = |id: &Id| {
        stage
            .standing_of(id)
            .unwrap_or_else(|| document.standing(id))
    };

    if !has_a_place(written)
        || is_held_by_a_joint(written, stage)
        || stands_on_the_screen_alone(written)
    {
        return None;
    }

    Some(Stood {
        under: written.parent.as_ref().map(seen).unwrap_or_default(),
        at: seen(&id),
        id,
    })
}

struct Gripped {
    grip: Grip,
    from: Pos2,
    handles: Handles,
    stood: Vec<Stood>,
    hand: Hand,
}

#[derive(Clone, Debug, PartialEq)]
enum Why {
    Choosing {
        adds: bool,
        label: Option<PanelThere>,
    },
    Placing(Found),
    Carrying,
    Dropping(Ticket),
}

#[derive(Clone, Debug, PartialEq)]
struct Pointing {
    at: Pos2,
    why: Why,
}

#[derive(Clone, Debug, PartialEq)]
struct Stepped {
    at: Pos2,
    to: Option<Id>,
}

struct Under {
    mark: Option<Id>,
    is_shaped: bool,
}

#[derive(Default)]
struct Marks {
    made_of: Option<u64>,
    marks: Vec<(Id, Icon)>,
}

pub struct Viewport {
    pub shown_in: Rect,
    pub is_shown: bool,
    pub is_flying: bool,
    pub is_hovered: bool,
    pub stands_at: Option<View>,
    pub brushes: Brushes,
    pub would_stand: Option<DVec3>,
    gripped: Option<Gripped>,
    pointing: Option<Pointing>,
    stepped: Option<Stepped>,
    marks: Marks,
    all_felt: AllFelt,
    dollies: Dollies,
    metres_to_the_middle: f32,
    in_a_plane: bool,
}

pub struct Sight<'a> {
    pub stage: &'a Stage,
    pub view: View,
    pub found: Option<Option<Pointed>>,
    pub passed: Duration,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            shown_in: Rect::ZERO,
            is_shown: false,
            is_flying: false,
            is_hovered: false,
            stands_at: None,
            brushes: Brushes::default(),
            gripped: None,
            pointing: None,
            stepped: None,
            marks: Marks::default(),
            all_felt: AllFelt::default(),
            dollies: Dollies::default(),
            metres_to_the_middle: METRES_AHEAD_AT_FIRST,
            would_stand: None,
            in_a_plane: false,
        }
    }
}

impl Marks {
    fn follow(&mut self, document: &Document) {
        if self.made_of == Some(document.revision()) {
            return;
        }

        self.made_of = Some(document.revision());
        self.marks = document
            .scene()
            .entities
            .iter()
            .filter(|(_, written)| {
                has_a_place(written)
                    && !written.parts.contains_key("model")
                    && ["view", "lamp", "sound", "walker", "particles", "point"]
                        .iter()
                        .any(|part| written.parts.contains_key(*part))
            })
            .take(MOST_MARKS)
            .map(|(id, written)| (id.clone(), glyph_of(written)))
            .collect();
    }
}

fn corners_of(reach: &Reach) -> [DVec3; 8] {
    let [least, most] = reach.within;

    std::array::from_fn(|corner| {
        let side = |axis: usize| {
            if corner >> axis & 1 == 0 {
                least[axis]
            } else {
                most[axis]
            }
        };

        reach.standing.point(Vec3::new(side(0), side(1), side(2)))
    })
}

pub fn around(stage: &Stage, ids: &BTreeSet<Id>) -> Option<(DVec3, f32)> {
    let mut least = DVec3::INFINITY;
    let mut most = DVec3::NEG_INFINITY;

    for id in ids {
        let points = match stage.reach_of(id) {
            Some(reach) => corners_of(&reach).to_vec(),
            None => stage
                .standing_of(id)
                .map(|standing| standing.at)
                .into_iter()
                .flat_map(|at| {
                    let room = DVec3::splat(f64::from(RADIUS_OF_WHAT_HAS_NONE));

                    [at - room, at + room]
                })
                .collect(),
        };

        for point in points {
            least = least.min(point);
            most = most.max(point);
        }
    }

    least
        .is_finite()
        .then(|| ((least + most) * 0.5, ((most - least).length() * 0.5) as f32))
}

fn in_the_plane_of(view: View, flat: Option<&laurus_scene::Flat>) -> View {
    match (view.flat, flat) {
        (Some(_), None) => View { flat: None, ..view },
        (None, None) => view,

        (held, Some(flat)) => View {
            toward: Vec3::NEG_Z,
            up: Vec3::Y,
            flat: held.or(Some(Flat { high: flat.high })),
            ..view
        },
    }
}

fn turned(view: &View, right: f32, up: f32) -> Mat3 {
    let toward = view.toward.normalize_or(Vec3::NEG_Z);
    let bearing = toward.x.atan2(-toward.z) + right;
    let pitch = (toward.y.clamp(-1.0, 1.0).asin() + up).clamp(-STEEPEST, STEEPEST);

    Mat3::from_euler(EulerRot::YXZ, -bearing, pitch, 0.0)
}

impl Viewport {
    pub fn forgets(&mut self) {
        *self = Self {
            shown_in: self.shown_in,
            ..Self::default()
        };
    }

    pub fn asks_what_is_at(&self, pixels_a_point: f32) -> Option<[u32; 2]> {
        let at = self.pointing.as_ref()?.at - self.shown_in.min;

        Some([at.x, at.y].map(|side| (side * pixels_a_point).max(0.0) as u32))
    }

    pub fn places_in_the_middle(&mut self, found: Found) {
        self.pointing = Some(Pointing {
            at: self.shown_in.center(),
            why: Why::Placing(found),
        });
    }

    pub fn frames(&mut self, stage: &Stage, view: &View, ids: &BTreeSet<Id>) {
        let Some((centre, radius)) = around(stage, ids) else {
            return;
        };
        let camera = Camera::of(view, self.shown_in);

        if view.flat.is_some() {
            self.stands_at = Some(View {
                position: DVec3::new(centre.x, centre.y, view.position.z),
                flat: Some(Flat {
                    high: camera.high_to_see(radius.max(0.05)),
                }),
                ..*view
            });

            return;
        }

        let position = camera.stands_back_to_see(centre, radius.max(0.05));

        self.metres_to_the_middle = (centre - position).length() as f32;
        self.stands_at = Some(View { position, ..*view });
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
        let response = ui.allocate_rect(
            ui.available_rect_before_wrap(),
            Sense::click_and_drag() | Sense::hover(),
        );

        self.shown_in = response.rect;
        self.is_shown = true;
        self.is_hovered = response.hovered();

        let Some(sight) = sight else {
            self.is_flying = false;

            return;
        };
        let held = self.stands_at.unwrap_or(sight.view);

        let mut view = in_the_plane_of(held, sight.stage.flat().as_ref());

        if view != held {
            self.stands_at = Some(view);
        }

        self.in_a_plane = view.flat.is_some();

        let camera = Camera::of(&view, self.shown_in);

        bench.ahead = if self.in_a_plane {
            view.position
        } else {
            camera.at + (camera.toward * self.metres_to_the_middle.min(FARTHEST_PLACED)).as_dvec3()
        };

        if bench.plays {
            self.is_flying = false;
            self.gripped = None;
            self.pointing = None;
            self.would_stand = None;
            self.brushes.let_go(bench);

            if bench.dragging.over(ui, self.shown_in).is_some() {
                bench.dragging.aims(
                    ui,
                    Mark::Around(self.shown_in),
                    Would::Not(Refused::WhilePlaying),
                );
            }

            return;
        }

        self.answer(bench, sight, &camera);
        self.takes_what_is_carried(ui, bench, &camera);
        self.brushes.hear_the_wheel(ui, bench, response.hovered());

        if self.moves(ui, &response, &camera, &mut view, bench.orbit) {
            self.stands_at = Some(view);
        }

        let painter = ui.painter_at(self.shown_in);
        let pointer = ui
            .input(|input| input.pointer.latest_pos())
            .filter(|_| response.hovered() || self.gripped.is_some() || self.brushes.are_at_work());

        self.outline(bench, sight.stage, &camera, &painter);
        self.dollies.paint(bench, sight.stage, &camera, &painter);
        self.shows_what_is_felt(bench, sight.stage, &camera, &painter);
        self.shows_where_files_go(bench, &camera, &painter);

        self.outline_the_panels(bench, sight.stage, &painter);

        let marked = self.mark(bench, sight.stage, &camera, &painter, pointer);
        let is_under_a_panel = pointer.is_some_and(|at| {
            !sight
                .stage
                .panels_at(self.in_pixels(ui.ctx(), at))
                .is_empty()
        });
        let handles = self.handles(bench, sight.stage);
        let held = match (&self.gripped, &handles, pointer) {
            (Some(gripped), ..) => Some(gripped.grip),
            (None, Some(handles), Some(pointer)) => handles.grip_at(bench.tool, &camera, pointer),
            _ => None,
        };

        if let Some(handles) = &handles {
            handles.paint(bench.tool, held, &camera, &painter);
        }

        paint_the_axes(
            &camera,
            self.shown_in.left_bottom() + vec2(42.0, -42.0),
            &painter,
        );

        if let (Some(id), Some(pointer), None, false) =
            (&marked, pointer, &self.gripped, is_under_a_panel)
        {
            let text = egui::WidgetText::from(id.as_str()).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                (self.shown_in.width() - 2.0 * look::INDENT).max(0.0),
                egui::TextStyle::Body,
            );
            let size = text.size() + vec2(2.0 * look::PAD, 2.0 * look::SMALL);
            let corner = pointer + vec2(look::INDENT, -look::INDENT - size.y);
            let bounds = self.shown_in.shrink(look::SMALL);

            let start = corner.min(bounds.max - size).max(bounds.min);
            let label = Rect::from_min_size(start, size);

            painter.rect(
                label,
                look::ROUND,
                look::WINDOW,
                look::hairline(ui.ctx(), look::BORDER),
                egui::StrokeKind::Inside,
            );
            painter.galley(start + vec2(look::PAD, look::SMALL), text, look::TEXT);
        }

        let pointed = PointedAt {
            at: pointer,
            is_over_it: response.hovered(),
            clicked: response.clicked(),
        };
        let shapes = self
            .brushes
            .show(ui, bench, sight, (&camera, self.shown_in), &pointed);

        self.drags(ui, &response, (bench, sight.stage), handles, held, &camera);
        self.clicks(
            ui,
            &response,
            (bench, sight.stage),
            Under {
                mark: marked,
                is_shaped: shapes,
            },
        );
    }

    fn answer(&mut self, bench: &mut Bench, sight: &Sight<'_>, camera: &Camera) {
        let Some(found) = &sight.found else {
            return;
        };
        let Some(Pointing { at, why }) = self.pointing.take() else {
            return;
        };

        match (why, found) {
            (
                Why::Choosing {
                    adds,
                    label: Some(label),
                },
                found,
            ) if !is_hidden_by(&label, found.as_ref()) => {
                bench.choose(&label.id, adds);
                bench.scrolls_to_the_foremost = true;
            }

            (Why::Choosing { adds, .. }, Some(pointed)) => {
                self.metres_to_the_middle = pointed.metres_ahead;
                bench.choose(&pointed.id, adds);
                bench.scrolls_to_the_foremost = true;
            }

            (Why::Choosing { adds: false, .. }, None) => bench.choose_nothing(),
            (Why::Choosing { adds: true, .. }, None) => {}

            (Why::Placing(file), found) => {
                bench.place(&file, rounded(self.point_under(camera, at, found.as_ref())));
            }

            (Why::Carrying, found) => {
                self.would_stand = Some(self.point_under(camera, at, found.as_ref()));
            }

            (Why::Dropping(ticket), found) => {
                let stands = rounded(self.point_under(camera, at, found.as_ref()));

                bench.bringing.is_seen_to_stand(ticket, stands);
            }
        }
    }

    fn point_under(&self, camera: &Camera, at: Pos2, found: Option<&Pointed>) -> DVec3 {
        if let Some(pointed) = found {
            return camera.point_shown_at(at, pointed.metres_ahead);
        }

        let ray = camera.ray(at);

        if self.in_a_plane {
            return ray
                .meets_plane(DVec3::ZERO, Vec3::Z)
                .unwrap_or_else(|| ray.point(self.metres_to_the_middle));
        }

        ray.meets_plane(DVec3::ZERO, Vec3::Y)
            .filter(|met| (*met - ray.from).length() < f64::from(FARTHEST_PLACED))
            .unwrap_or_else(|| ray.point(self.metres_to_the_middle))
    }

    pub fn still_learns_where(&self, ticket: Ticket) -> bool {
        self.pointing
            .as_ref()
            .is_some_and(|pointing| pointing.why == Why::Dropping(ticket))
    }

    pub const fn is_at_work(&self) -> bool {
        self.gripped.is_some() || self.brushes.are_at_work()
    }

    fn takes_what_is_carried(&mut self, ui: &Ui, bench: &mut Bench, camera: &Camera) {
        let would = bench
            .dragging
            .over(ui, self.shown_in)
            .and_then(would_land_in_the_view);
        let over = bench
            .dragging
            .at()
            .filter(|_| matches!(would, Some(Would::Do(_))) && !bench.dragging.lets_go());
        let is_free = self
            .pointing
            .as_ref()
            .is_none_or(|pointing| pointing.why == Why::Carrying);

        if over.is_none() {
            self.would_stand = None;
        }

        if is_free {
            self.pointing = over.map(|at| Pointing {
                at,
                why: Why::Carrying,
            });
        }

        let Some(would) = would else {
            return;
        };
        let (Some(load), Some(at)) = (
            bench.dragging.aims(ui, Mark::Around(self.shown_in), would),
            bench.dragging.at(),
        ) else {
            return;
        };

        match load {
            Load::File(found) => {
                self.pointing = Some(Pointing {
                    at,
                    why: Why::Placing(found),
                });
            }

            Load::Outside(files) => {
                let stands = rounded(self.point_under(camera, at, None));

                self.pointing = bench
                    .brings_into_the_view(files, stands)
                    .map(|ticket| Pointing {
                        at,
                        why: Why::Dropping(ticket),
                    });
            }

            Load::Folder(_) | Load::Entities(_) | Load::Pack { .. } => {}
        }
    }

    fn shows_where_files_go(&self, bench: &Bench, camera: &Camera, painter: &egui::Painter) {
        let coming = bench
            .bringing
            .coming()
            .iter()
            .filter_map(|coming| match coming.goes {
                Goes::IntoTheView { stands } => Some(DVec3::from(stands)),
                Goes::IntoAField { .. } | Goes::ToTheTree { .. } | Goes::ToAFolder { .. } => None,
            });

        for stands in self.would_stand.into_iter().chain(coming) {
            let radius = camera.metres_a_point_at(stands) * AROUND_WHERE_FILES_GO;
            let flat = Standing {
                at: stands,
                turned: if self.in_a_plane {
                    Mat3::IDENTITY
                } else {
                    Mat3::from_rotation_x(FRAC_PI_2)
                },
            };
            let line = |from, to| {
                if let Some(shown) = camera.shows_line(from, to) {
                    painter.line_segment(shown, Stroke::new(look::RULE, look::ACCENT));
                }
            };

            circle(&flat, 0.0, radius, line);
            line(stands, stands + DVec3::Y * f64::from(radius));

            if let Some(at) = camera.shows(stands) {
                painter.circle_filled(at, look::RULE, look::ACCENT);
            }
        }
    }

    fn moves(
        &mut self,
        ui: &Ui,
        response: &Response,
        camera: &Camera,
        view: &mut View,
        orbit: [f32; 2],
    ) -> bool {
        if let Some(flat) = view.flat {
            self.is_flying = false;

            return self.moves_over_the_plane(ui, response, camera, view, flat);
        }

        self.is_flying = if self.is_flying {
            ui.input(|input| input.pointer.secondary_down())
        } else {
            response.hovered()
                && ui.input(|input| {
                    input.pointer.button_pressed(PointerButton::Secondary) && !input.modifiers.any()
                })
        };

        if self.is_flying {
            return false;
        }

        let mut moved = false;
        let moved_by = response.drag_delta();
        let metres_a_point = camera
            .metres_a_point_at(camera.at + (camera.toward * self.metres_to_the_middle).as_dvec3());

        if response.dragged_by(PointerButton::Middle) {
            let aside = camera.up * moved_by.y - camera.right * moved_by.x;

            view.position += (aside * metres_a_point).as_dvec3();
            moved = true;
        }

        let orbits = ui.input(|input| input.modifiers.alt);

        if orbits && response.dragged_by(PointerButton::Primary) {
            let middle = view.position + (camera.toward * self.metres_to_the_middle).as_dvec3();
            let turned = turned(
                view,
                moved_by.x * TURNED_A_POINT * orbit[0],
                -moved_by.y * TURNED_A_POINT * orbit[1],
            );

            view.toward = turned * Vec3::NEG_Z;
            view.up = Vec3::Y;
            view.position = middle - (view.toward * self.metres_to_the_middle).as_dvec3();
            moved = true;
        }

        let scrolled = ui.input(|input| input.smooth_scroll_delta().y);

        if response.hovered()
            && scrolled != 0.0
            && !self.brushes.hold_the_wheel
            && let Some(pointer) = response.hover_pos()
        {
            let nearer = (-scrolled * NEARER_A_POINT).exp();
            let gone = self.metres_to_the_middle * (1.0 - nearer);

            view.position += (camera.ray(pointer).toward * gone).as_dvec3();
            self.metres_to_the_middle = (self.metres_to_the_middle * nearer).max(0.2);
            moved = true;
        }

        moved
    }

    fn moves_over_the_plane(
        &self,
        ui: &Ui,
        response: &Response,
        camera: &Camera,
        view: &mut View,
        flat: Flat,
    ) -> bool {
        let mut moved = false;
        let metres_a_point = flat.high / self.shown_in.height().max(1.0);
        let pans = response.dragged_by(PointerButton::Middle)
            || response.dragged_by(PointerButton::Secondary)
            || (ui.input(|input| input.modifiers.alt)
                && response.dragged_by(PointerButton::Primary));

        if pans {
            let moved_by = response.drag_delta() * metres_a_point;

            view.position += DVec3::new(f64::from(-moved_by.x), f64::from(moved_by.y), 0.0);
            moved = true;
        }

        let scrolled = ui.input(|input| input.smooth_scroll_delta().y);

        if response.hovered()
            && scrolled != 0.0
            && !self.brushes.hold_the_wheel
            && let Some(pointer) = response.hover_pos()
            && let Some(under) = camera.ray(pointer).meets_plane(view.position, Vec3::Z)
        {
            let high =
                (flat.high * (-scrolled * NEARER_A_POINT).exp()).clamp(LEAST_HIGH, MOST_HIGH);
            let kept = f64::from(high / flat.high);

            view.position = under + (view.position - under) * kept;
            view.flat = Some(Flat { high });
            moved = true;
        }

        moved
    }

    fn handles(&self, bench: &Bench, stage: &Stage) -> Option<Handles> {
        let foremost = bench.foremost.as_ref()?;
        let written = bench.document.as_ref()?.scene().entities.get(foremost)?;

        let standing = stage
            .standing_of(foremost)
            .filter(|_| has_a_place(written))
            .filter(|_| !is_held_by_a_joint(written, stage))
            .filter(|_| !stands_on_the_screen_alone(written))?;

        let axes = if bench.in_its_own_axes {
            standing.turned * (1.0 / standing.scale())
        } else {
            Mat3::IDENTITY
        };

        Some(Handles {
            at: standing.at,
            axes,
            in_a_plane: self.in_a_plane,
        })
    }

    fn drags(
        &mut self,
        ui: &Ui,
        response: &Response,
        (bench, stage): (&mut Bench, &Stage),
        handles: Option<Handles>,
        held: Option<Grip>,
        camera: &Camera,
    ) {
        let hand = bench.hand();

        let Some(document) = &mut bench.document else {
            return;
        };
        let (pressed, down, pointer, snaps, stops) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers.command,
                input.key_pressed(Key::Escape),
            )
        });

        if let (true, true, Some(handles), Some(grip), Some(from)) =
            (pressed, response.hovered(), handles, held, pointer)
            && !ui.input(|input| input.modifiers.alt)
        {
            self.gripped = Some(Gripped {
                grip,
                from,
                handles,
                stood: document
                    .outermost(&bench.chosen)
                    .into_iter()
                    .filter_map(|id| where_it_stands(document, stage, id))
                    .collect(),
                hand,
            });
        }

        let Some(gripped) = &self.gripped else {
            return;
        };

        if stops {
            document.takes_back(gripped.hand);
            self.gripped = None;

            return;
        }

        if let Some(change) = pointer.and_then(|to| {
            gripped
                .handles
                .change(gripped.grip, camera, gripped.from, to, snaps)
        }) {
            let stood = gripped
                .stood
                .iter()
                .map(|stood| Stood {
                    at: change.made_to(&stood.at, gripped.handles.at),
                    ..stood.clone()
                })
                .collect::<Vec<_>>();

            document.stand(
                match gripped.grip {
                    Grip::Along(_) | Grip::Across(_) => "move",
                    Grip::Around(_) => "turn",
                    Grip::Whole => "scale",
                },
                gripped.hand,
                &stood,
            );
        }

        if !down {
            document.lets_go();
            self.gripped = None;
        }
    }

    fn clicks(
        &mut self,
        ui: &Ui,
        response: &Response,
        (bench, stage): (&mut Bench, &Stage),
        under: Under,
    ) {
        let (adds, orbits) = ui.input(|input| {
            (
                input.modifiers.command || input.modifiers.shift,
                input.modifiers.alt,
            )
        });

        response.context_menu(|ui| {
            ui.set_min_width(150.0);

            if bench.chosen.is_empty() {
                look::quiet(ui, "Nothing selected");
            } else {
                chosen_menu(ui, bench);
            }
        });

        let learns_where_files_go = self
            .pointing
            .as_ref()
            .is_some_and(|pointing| matches!(pointing.why, Why::Dropping(_)));

        if !response.clicked()
            || orbits
            || under.is_shaped
            || learns_where_files_go
            || self.gripped.is_some()
        {
            return;
        }

        let Some(at) = response.interact_pointer_pos() else {
            return;
        };
        let panel = self.next_panel_at(bench, stage, (ui.ctx(), at), adds);

        self.stepped = Some(Stepped {
            at,
            to: panel.as_ref().map(|panel| panel.id.clone()),
        });

        let chosen = match &panel {
            Some(panel) if panel.ahead.is_none() => Some(&panel.id),
            Some(_) => None,
            None => under.mark.as_ref(),
        };

        if let Some(id) = chosen {
            bench.choose(id, adds);
            bench.scrolls_to_the_foremost = true;

            return;
        }

        self.pointing = Some(Pointing {
            at,
            why: Why::Choosing { adds, label: panel },
        });
    }

    fn in_pixels(&self, context: &egui::Context, at: Pos2) -> [f32; 2] {
        let pixels_a_point = context.pixels_per_point();
        let corner = (self.shown_in.min.to_vec2() * pixels_a_point).round();

        let at = at.to_vec2() * pixels_a_point - corner;

        at.into()
    }

    fn next_panel_at(
        &self,
        bench: &Bench,
        stage: &Stage,
        (context, at): (&egui::Context, Pos2),
        adds: bool,
    ) -> Option<PanelThere> {
        let there = stage.panels_at(self.in_pixels(context, at));

        let stepped_to = self
            .stepped
            .as_ref()
            .filter(|stepped| !adds && stepped.at.distance(at) <= THE_SAME_SPOT)
            .and_then(|stepped| stepped.to.as_ref())
            .filter(|to| bench.foremost.as_ref() == Some(*to));

        let already = stepped_to
            .and_then(|last| there.iter().position(|panel| panel.id == *last))
            .map_or(0, |last| last + 1);

        there.into_iter().nth(already)
    }

    fn outline_the_panels(&self, bench: &Bench, stage: &Stage, painter: &egui::Painter) {
        let pixels_a_point = painter.ctx().pixels_per_point();
        let corner = (self.shown_in.min.to_vec2() * pixels_a_point).round();
        let inside = self.shown_in.shrink(look::RULE);

        for id in bench.chosen.iter().take(MOST_OUTLINED) {
            let Some(InPixels { at, size }) = stage.panel_of(id) else {
                continue;
            };
            let from = (Vec2::from(at) + corner).round();

            let to = (Vec2::from(at) + Vec2::from(size) + corner).round();

            let rect = Rect::from_min_max(
                (from / pixels_a_point).to_pos2(),
                (to / pixels_a_point).to_pos2(),
            )
            .intersect(inside);

            if rect.is_positive() {
                painter.rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(look::RULE, colour_around(bench, id)),
                    egui::StrokeKind::Outside,
                );
            }
        }
    }

    fn metres_off(&self, camera: &Camera, at: DVec3) -> f64 {
        if self.in_a_plane {
            f64::from(camera.metres_a_point_at(at) * self.shown_in.height())
        } else {
            (at - camera.at).length()
        }
    }

    fn mark(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        camera: &Camera,
        painter: &egui::Painter,
        pointer: Option<Pos2>,
    ) -> Option<Id> {
        let document = bench.document.as_ref()?;

        if !bench.shows_what_is_not_seen {
            return None;
        }

        if self.gripped.is_none() {
            self.marks.follow(document);
        }

        let mut marked: Option<(f32, &Id)> = None;

        for (id, glyph) in &self.marks.marks {
            let Some(standing) = stage.standing_of(id) else {
                continue;
            };
            let away = self.metres_off(camera, standing.at);

            if away > FARTHEST_MARK {
                continue;
            }

            let Some(at) = camera.shows(standing.at) else {
                continue;
            };

            if !self.shown_in.expand(AROUND_A_MARK).contains(at) {
                continue;
            }

            let is_chosen = bench.chosen.contains(id);
            let faint = (1.0 - away / FARTHEST_MARK) as f32;
            let hovered = pointer.is_some_and(|point| point.distance(at) <= AROUND_A_MARK);

            let colour = match (is_chosen, hovered) {
                (true, _) => look::ACCENT,
                (false, true) => look::BRIGHT,
                (false, false) => look::TEXT,
            };

            let within = Rect::from_center_size(at, Vec2::splat(AROUND_A_MARK * 2.0 + 2.0))
                .intersect(self.shown_in);
            let ahead = (standing.at - camera.at).dot(camera.toward.as_dvec3()) as f32;

            let within = stands_in_the_world(
                painter.ctx(),
                within,
                InTheWorld {
                    ahead: (ahead - METRES_A_MARK_STANDS_OUT).max(f32::MIN_POSITIVE),
                    left_behind: SHARE_OF_WHAT_IS_HIDDEN,
                },
            );
            let painter = painter.with_clip_rect(within);

            painter.circle(
                at,
                AROUND_A_MARK,
                look::UNDER_ALL.gamma_multiply(0.88 * faint),
                look::hairline(painter.ctx(), colour.gamma_multiply(0.8 * faint)),
            );
            glyph.paint(&painter, at, colour.gamma_multiply(faint));

            if let Some(pointer) = pointer {
                let off = pointer.distance(at);

                if off <= AROUND_A_MARK && marked.is_none_or(|(nearest, _)| off < nearest) {
                    marked = Some((off, id));
                }
            }
        }

        marked.map(|(_, id)| id.clone())
    }

    fn shows_what_is_felt(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        camera: &Camera,
        painter: &egui::Painter,
    ) {
        let Some(document) = &bench.document else {
            return;
        };

        if bench.shows_what_is_felt && self.gripped.is_none() {
            self.all_felt.follow(document);
        }

        self.all_felt.paint(bench, stage, camera, painter);
    }

    fn outline(&self, bench: &Bench, stage: &Stage, camera: &Camera, painter: &egui::Painter) {
        let Some(document) = &bench.document else {
            return;
        };

        for id in bench.chosen.iter().take(MOST_OUTLINED) {
            let stroke = Stroke::new(look::RULE, colour_around(bench, id));
            let line = |from, to| {
                if let Some(shown) = camera.shows_line(from, to) {
                    painter.line_segment(shown, stroke);
                }
            };

            let (Some(written), Some(standing)) =
                (document.scene().entities.get(id), stage.standing_of(id))
            else {
                continue;
            };

            if let Some(view) = written.part::<Seen>() {
                frustum(&standing, view.field, self.shown_in.aspect_ratio(), line);
            }

            if let Some(lamp) = written.part::<Lamp>() {
                circle(&standing, 0.0, lamp.radius, line);

                if let Some(spot) = written.part::<Spot>() {
                    cone(&standing, spot.outer, line);
                }
            }
        }
    }
}

fn is_hidden_by(label: &PanelThere, found: Option<&Pointed>) -> bool {
    label
        .ahead
        .zip(found)
        .is_some_and(|(ahead, found)| found.metres_ahead < ahead * NEARER_THAN_A_LABEL)
}

pub fn colour_around(bench: &Bench, id: &Id) -> Color32 {
    if Some(id) == bench.foremost.as_ref() {
        look::ACCENT
    } else {
        look::ACCENT.gamma_multiply(0.55)
    }
}

pub fn pointed_out(bench: &Bench, pixels_a_point: f32) -> PointedOut {
    if bench.plays {
        return PointedOut::default();
    }

    PointedOut {
        of: bench
            .chosen
            .iter()
            .map(|id| (id.clone(), colour_around(bench, id).to_array()))
            .collect(),
        wide: look::RULE * pixels_a_point,
    }
}

fn rounded(stands: DVec3) -> [f64; 3] {
    stands
        .to_array()
        .map(|part| (part * 1000.0).round() / 1000.0)
}

fn circle(standing: &Standing, ahead: f32, radius: f32, line: impl Fn(DVec3, DVec3)) {
    let point = |turn: usize| {
        let angle = turn as f32 / SIDES_OF_A_CIRCLE as f32 * std::f32::consts::TAU;
        let turn = Quat::from_rotation_z(angle) * Vec3::X * radius;

        standing.at + standing.turned.as_dmat3() * (turn - Vec3::Z * ahead).as_dvec3()
    };

    for turn in 0..SIDES_OF_A_CIRCLE {
        line(point(turn), point(turn + 1));
    }
}

fn cone(standing: &Standing, outer: f32, line: impl Fn(DVec3, DVec3)) {
    const LONG: f32 = 1.5;

    let half = outer.to_radians();
    let [ahead, aside] = [half.cos() * LONG, half.sin() * LONG];

    circle(standing, ahead, aside, &line);

    for rim in [Vec3::X, Vec3::Y, Vec3::NEG_X, Vec3::NEG_Y] {
        let along = standing.toward(rim * aside - Vec3::Z * ahead) * LONG;

        line(standing.at, standing.at + along.as_dvec3());
    }
}

fn frustum(standing: &Standing, field: f32, aspect: f32, line: impl Fn(DVec3, DVec3)) {
    const LONG: f32 = 0.8;

    let high = (field.to_radians() * 0.5).tan() * LONG;
    let wide = high * aspect;

    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .map(|[x, y]| standing.point(Vec3::new(x * wide, y * high, -LONG)));

    for (turn, corner) in corners.iter().enumerate() {
        line(standing.at, *corner);
        line(*corner, corners[(turn + 1) % 4]);
    }
}

pub const ROOM_FOR_EVERY_CONTROL: f32 = 464.0;
const FOLLOWS_ITS_OWN_AXES: &str = "Axes the handles follow (X)";
const MARKS_WHAT_IS_NOT_SEEN: &str = "Marks of lamps, views, sounds and people";

pub fn tools(ui: &mut Ui, bench: &mut Bench, is_folded: bool) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    for ((setting, tool, icon, more), key) in
        crate::settings::TOOLS.into_iter().zip(bench.tool_keys)
    {
        let named = setting.label;
        let hint = format!("{named} ({}){more}", key.name());

        if look::icon_toggle(ui, icon, named, bench.tool == tool)
            .on_hover_text(hint)
            .clicked()
        {
            bench.tool = tool;
        }
    }

    if is_folded {
        return;
    }

    ui.add_space(look::PAD);

    let own = if bench.in_its_own_axes {
        "Local"
    } else {
        "World"
    };

    if look::flat(ui, |ui| ui.button(own))
        .on_hover_text(FOLLOWS_ITS_OWN_AXES)
        .clicked()
    {
        bench.in_its_own_axes = !bench.in_its_own_axes;
    }

    if look::icon_toggle(ui, Icon::Marks, "Marks", bench.shows_what_is_not_seen)
        .on_hover_text(MARKS_WHAT_IS_NOT_SEEN)
        .clicked()
    {
        bench.shows_what_is_not_seen = !bench.shows_what_is_not_seen;
    }
}

fn aspects(ui: &mut Ui, bench: &mut Bench) {
    look::choice(ui, &mut bench.reveals, None, "Picture");
    ui.separator();

    look::long_menu(ui, |ui| {
        for aspect in Aspect::ALL {
            look::choice(
                ui,
                &mut bench.reveals,
                Some(aspect),
                look::spoken(aspect.name()),
            )
            .on_hover_text(aspect.said());
        }
    });

    ui.separator();
    look::checkbox(ui, &mut bench.shows_what_is_felt, "Solids and joints").on_hover_text(
        "The shapes things are solid in and what their joints allow, of all that is near",
    );
    look::checkbox(ui, &mut bench.reveals_beside, "Side by side")
        .on_hover_text("The picture on the left, what is shown of it on the right");
    look::checkbox(ui, &mut bench.hides_the_interface, "Hide game interface")
        .on_hover_text("Leaves out the panels, words and buttons of the game");
    look::submenu(ui, "Language", |ui| {
        spoken::languages(ui, &mut bench.speaking)
    });
}

fn views(ui: &mut Ui, bench: &mut Bench, views: &[(String, View)]) {
    for (name, view) in views {
        if ui.button(name).clicked() {
            bench.asks.push(Ask::StandAt(*view));
        }
    }

    if views.is_empty() {
        look::quiet(ui, "No views in the scene");
    }

    ui.separator();

    if ui
        .button("Add view from here")
        .on_hover_text("A view that stands and looks as you do now")
        .clicked()
    {
        bench.asks.push(Ask::ViewFromHere);
    }
}

pub fn menus_of_the_view(
    ui: &mut Ui,
    bench: &mut Bench,
    standing: &[(String, View)],
    is_folded: bool,
) {
    ui.spacing_mut().item_spacing.x = look::TIGHT;

    if is_folded {
        look::icon_menu(ui, Icon::More, "Display, views and axes", |ui| {
            look::submenu(ui, "Display", |ui| aspects(ui, bench));
            look::submenu(ui, "Views", |ui| views(ui, bench, standing));
            ui.separator();
            look::checkbox(ui, &mut bench.in_its_own_axes, "Local axes")
                .on_hover_text(FOLLOWS_ITS_OWN_AXES);
            look::checkbox(ui, &mut bench.shows_what_is_not_seen, "Marks")
                .on_hover_text(MARKS_WHAT_IS_NOT_SEEN);
        });

        return;
    }

    look::flat(ui, |ui| {
        ui.menu_button(("Views", Icon::Open.atom()), |ui| {
            views(ui, bench, standing);
        });
    });

    let shown = bench.reveals.map(|aspect| look::spoken(aspect.name()));
    let said = shown.as_deref().unwrap_or("Display");
    let shows_the_picture = shown.is_none();

    ui.scope(|ui| {
        if shows_the_picture {
            look::flatten(ui);
        } else {
            look::lift(ui);
        }

        ui.menu_button((said, Icon::Open.atom()), |ui| aspects(ui, bench));
    });
}
