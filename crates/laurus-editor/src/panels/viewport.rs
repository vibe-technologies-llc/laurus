use std::{collections::BTreeSet, f32::consts::FRAC_PI_2, iter::successors, mem, time::Duration};

use egui::{
    Color32, Event as Heard, FontId, Key, PointerButton, Pos2, Rect, Response, Role, Sense, Stroke,
    TextureId, Ui, Vec2, pos2, vec2,
};
use glam::{DVec3, EulerRot, Mat3, Quat, Vec3};
use laurus_render::{Flat, Reveal, Sounded, Standing as InTheWorld, View};
use laurus_runtime::{EyeId, InPixels, PanelThere, Pointed, PointedOut, Reach, RoomToPan, Stage};
use laurus_scene::{
    Block, BlockSort, DEEPEST, Decal, Id, Lamp, Parallax, Spot, Standing, Strewn, View as Seen,
    Written,
};
use tracing::Level;

use super::{
    dollies::Dollies,
    nudging, outlining, over,
    passing::{Passing, closest_named},
    posing::{self, Joints, Posing},
    reaches::Reaches,
    rooms::Beneath as BeneathAPress,
    run::Strip,
    seats, senses,
    settling::{Dragged, Following, Settler},
    shaping::{Brushes, Pointed as PointedAt},
    touch::AllFelt,
    tree::{chosen_menu, glyph_of, named},
};
use crate::{
    aloud,
    bench::Bench,
    bringing::{Beneath, Goes, Landing, Ticket},
    camera::Camera,
    document::{Document, Hand, Stood, TakenHold},
    dragging::{Does, Load, Mark, Refused, Where, Would},
    files::{Found, Kind},
    glyph::Icon,
    handles::{Grip, Handles, Tool, paint_the_axes},
    in_the_game::{as_it_stands, waits},
    in_the_plane::{Flatness, flatness_of},
    look,
    memory::{Eyed, Standpoint, Stood as Remembered},
    moving::is_held_by_a_joint,
    outlining::Outlining,
    timing::Keying,
    views::{
        Divided, FREELY_AT_FIRST, Facing, MOST_VIEWS, Showing, Split, metres_to_the_middle, seen,
    },
};

const AROUND_WHERE_FILES_GO: f32 = 26.0;
const MOST_MARKS: usize = 4096;
pub const METRES_A_MARK_STANDS_OUT: f32 = 0.5;
pub const SHARE_OF_WHAT_IS_HIDDEN: f32 = 0.25;
pub const MOST_OUTLINED: usize = 256;
const METRES_AN_OPEN_LEVEL_IS_DRAWN: f64 = 1000.0;
const FARTHEST_MARK: f64 = 250.0;
pub const AROUND_A_MARK: f32 = 13.0;
const METRES_AHEAD_AT_FIRST: f32 = 5.0;
const FARTHEST_PLACED: f32 = 60.0;
const NEARER_A_POINT: f32 = 0.0025;
const TURNED_A_POINT: f32 = 0.006;
const STEEPEST: f32 = 1.55;
const RADIUS_OF_WHAT_HAS_NONE: f32 = 0.4;
const SIDES_OF_A_CIRCLE: usize = 32;
const ON_THE_SCREEN: [&str; 3] = ["panel", "words", "picture"];
const PLACE: &str = "place";
const MARKED: [&str; 7] = [
    "view",
    "lamp",
    "sound",
    "walker",
    "particles",
    "point",
    "decal",
];
const SHOWN_BY_THEIR_REACH: [&str; 2] = ["basin", "opening"];
const IN_THE_WORLD: [&str; 2] = [PLACE, "label"];
const THE_SKY: &str = "the sky";
const THE_SAME_SPOT: f32 = 4.0;
const NEARER_THAN_A_LABEL: f32 = 0.99;
pub const LEAST_HIGH: f32 = 0.05;
pub const MOST_HIGH: f32 = 1e5;
const EYES_OF_THE_VIEWS: u64 = u64::MAX - MOST_VIEWS as u64;
const TIMES_WIDER_AT_FIRST: f32 = 3.0;
const LEAST_SHARE_BROUGHT_TO_THE_MIDDLE: f64 = 0.01;
const WHOLE_PICTURE: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

fn would_land_in_the_view(load: &Load) -> Option<Would> {
    match load {
        Load::Entities(_) | Load::Pack { .. } => None,
        load if load.is_a_sky() => Some(Would::Do(Does::Sets(THE_SKY.to_owned()))),

        Load::File(_) | Load::Outside(_) | Load::Folder(_) => Some(
            load.refused_by_a_scene()
                .map_or(Would::Do(Does::Places(Where::InTheView)), Would::Not),
        ),
    }
}

fn dresses_all(ui: &Ui) -> bool {
    ui.input(|input| input.modifiers.shift)
}

fn is_passed_over(bench: &Bench, why: &Why, found: Option<&Pointed>) -> bool {
    let picks_the_thing = match why {
        Why::Choosing { .. } | Why::Dressing { .. } => true,
        Why::Carrying => bench.dragging.load().is_some_and(Load::is_a_material),
        Why::Placing(_) | Why::Dropping(_) | Why::Drawing => false,
    };

    picks_the_thing
        && bench
            .document
            .as_ref()
            .zip(found)
            .is_some_and(|(document, pointed)| bench.kept_back.holds(document, &pointed.id))
}

fn beneath(bench: &Bench, found: Option<&Pointed>) -> UnderAMaterial {
    found
        .filter(|pointed| bench.wears_a_material(&pointed.id))
        .map_or(UnderAMaterial::NothingThatWears, |pointed| {
            UnderAMaterial::Model {
                id: pointed.id.clone(),
                slot: pointed.slot.clone(),
            }
        })
}

fn has_a_place(written: &Written) -> bool {
    written.parts.contains_key(PLACE)
}

fn stands_on_the_screen_alone(written: &Written) -> bool {
    let has = |part: &str| written.parts.contains_key(part);

    ON_THE_SCREEN.iter().any(|part| has(part)) && !IN_THE_WORLD.iter().any(|part| has(part))
}

fn beside_its_layer(stage: &Stage, parent: Option<(&Id, Standing)>, id: &Id) -> Standing {
    let (stands, gone_by) = parent.map_or_else(Default::default, |(parent, stands)| {
        (stands, stage.gone_by(parent))
    });

    Standing {
        at: stands.at - gone_by + stage.gone_by(id),
        ..stands
    }
}

fn shares_of_the_way(document: &Document, id: &Id) -> [f64; 2] {
    let entities = &document.scene().entities;
    let written = successors(entities.get(id), |written| {
        written
            .parent
            .as_ref()
            .and_then(|parent| entities.get(parent))
    });

    written
        .take(DEEPEST)
        .find_map(Written::part::<Parallax>)
        .map_or([1.0; 2], |parallax| {
            [parallax.across, parallax.up].map(f64::from)
        })
}

fn brings_to_the_middle(from: f64, seen: f64, share: f64) -> f64 {
    if share < LEAST_SHARE_BROUGHT_TO_THE_MIDDLE {
        from
    } else {
        from + (seen - from) / share
    }
}

pub fn written_where_it_stands(document: &Document, id: Id) -> Option<Stood> {
    let written = document.scene().entities.get(&id)?;

    if !has_a_place(written) || stands_on_the_screen_alone(written) {
        return None;
    }

    Some(Stood {
        under: written
            .parent
            .as_ref()
            .map_or_else(Standing::default, |parent| document.standing(parent)),
        at: document.standing(&id),
        id,
    })
}

pub fn where_it_stands(document: &Document, stage: &Stage, id: Id) -> Option<Stood> {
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
        under: beside_its_layer(
            stage,
            written.parent.as_ref().map(|parent| (parent, seen(parent))),
            &id,
        ),
        at: seen(&id),
        id,
    })
}

struct Gripped {
    grip: Grip,
    from: Pos2,
    handles: Handles,
    stood: Vec<Stood>,
    taken: Vec<TakenHold>,
    keying: Option<Keying>,
    hand: Hand,
    following: Option<Following>,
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
    Drawing,
    Dressing {
        with: Dressing,
        all: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
enum Dressing {
    AFile(String),
    WhatComes(Ticket),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum UnderAMaterial {
    NotLookedAt,
    NothingThatWears,
    Model { id: Id, slot: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pointing {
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

#[derive(Default)]
struct Boxes {
    made_of: Option<([u64; 2], BTreeSet<Id>)>,
    around: Vec<(Id, Id)>,
}

#[derive(Clone, Copy)]
struct Held {
    stands: View,
    shows: Showing,
    metres_to_the_middle: f32,
    freely: Vec3,
}

pub struct Onlooker {
    pub eye: EyeId,
    pub view: View,
    pub shown_in: Rect,
    pub reveals: Option<Reveal>,
}

pub struct Viewport {
    pub shown_in: Rect,
    pub is_shown: bool,
    pub is_flying: bool,
    pub is_hovered: bool,
    pub is_in_the_game: bool,
    pub(super) is_on_a_handle: bool,
    is_on_a_brush: bool,
    pub(super) moved_in_the_game: Option<Id>,
    pub(super) told_of_the_moved: String,
    pub asks_to_go_in: bool,
    pub canvas: Option<egui::Id>,
    pub stands_at: Option<View>,
    pub brushes: Brushes,
    run: Strip,
    outlining: Outlining,
    pub would_stand: Option<DVec3>,
    under_a_material: UnderAMaterial,
    pub beside: Vec<Onlooker>,
    held: [Option<Held>; MOST_VIEWS],
    worked_in: usize,
    gripped: Option<Gripped>,
    posing: Posing,
    pointing: Option<Pointing>,
    stepped: Option<Stepped>,
    marks: Marks,
    boxes: Boxes,
    all_felt: AllFelt,
    dollies: Dollies,
    reaches: Reaches,
    pub metres_to_the_middle: f32,
    freely: Vec3,
    had_the_keys: Option<usize>,
    pub(super) in_a_plane: bool,
    pub(super) settler: Settler,
    pub(super) passing: Passing<Pointing>,
    caught: Option<DVec3>,
}

pub struct Sight<'a> {
    pub stage: &'a Stage,
    pub view: View,
    pub stood: View,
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
            is_in_the_game: false,
            is_on_a_handle: false,
            is_on_a_brush: false,
            moved_in_the_game: None,
            told_of_the_moved: String::new(),
            asks_to_go_in: false,
            canvas: None,
            stands_at: None,
            brushes: Brushes::default(),
            run: Strip::default(),
            outlining: Outlining::default(),
            gripped: None,
            posing: Posing::default(),
            pointing: None,
            stepped: None,
            marks: Marks::default(),
            boxes: Boxes::default(),
            all_felt: AllFelt::default(),
            dollies: Dollies::default(),
            reaches: Reaches::default(),
            metres_to_the_middle: METRES_AHEAD_AT_FIRST,
            freely: FREELY_AT_FIRST,
            had_the_keys: None,
            would_stand: None,
            under_a_material: UnderAMaterial::NotLookedAt,
            beside: Vec::new(),
            held: [None; MOST_VIEWS],
            worked_in: 0,
            in_a_plane: false,
            settler: Settler::default(),
            passing: Passing::default(),
            caught: None,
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
                let is_marked = || MARKED.iter().any(|part| written.parts.contains_key(*part));

                has_a_place(written)
                    && !written.parts.contains_key("model")
                    && (is_marked() || is_an_opening(written))
            })
            .take(MOST_MARKS)
            .map(|(id, written)| (id.clone(), glyph_of(written)))
            .collect();
    }
}

impl Boxes {
    fn follow(&mut self, document: &Document, chosen: &BTreeSet<Id>) {
        let now = [document.serial(), document.revision()];
        let is_the_same = self
            .made_of
            .as_ref()
            .is_some_and(|(made_of, of)| *made_of == now && of == chosen);

        if is_the_same {
            return;
        }

        self.made_of = Some((now, chosen.clone()));
        self.around = chosen
            .iter()
            .flat_map(|id| {
                document
                    .with_all_below([id.clone()])
                    .into_iter()
                    .map(|below| (below, id.clone()))
            })
            .take(MOST_OUTLINED)
            .collect();
    }
}

pub fn corners_of(reach: &Reach) -> [DVec3; 8] {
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

pub fn bounds_of(stage: &Stage, id: &Id) -> Option<[DVec3; 2]> {
    corners_of(&stage.reach_of(id)?)
        .into_iter()
        .map(|corner| [corner; 2])
        .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)])
}

pub fn around(stage: &Stage, document: &Document, ids: &BTreeSet<Id>) -> Option<(DVec3, f32)> {
    let entities = &document.scene().entities;
    let mut holding = BTreeSet::new();
    let mut points = Vec::new();

    for id in document.with_all_below(ids.iter().cloned()) {
        let Some(reach) = stage.reach_of(&id) else {
            continue;
        };
        let mut next = Some(&id);

        points.extend(corners_of(&reach));

        while let Some(id) = next.filter(|id| holding.insert((*id).clone())) {
            next = entities.get(id).and_then(|written| written.parent.as_ref());
        }
    }

    for standing in ids
        .iter()
        .filter(|id| !holding.contains(*id))
        .filter_map(|id| stage.standing_of(id))
    {
        let room = DVec3::splat(f64::from(RADIUS_OF_WHAT_HAS_NONE));

        points.extend([standing.at - room, standing.at + room]);
    }

    let [least, most] = points
        .into_iter()
        .map(|point| [point; 2])
        .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)])?;

    Some(((least + most) * 0.5, ((most - least).length() * 0.5) as f32))
}

fn in_the_plane_of(view: View, flat: Option<&laurus_scene::Flat>, facing: Facing) -> View {
    match (view.flat, flat) {
        (None, None) if facing == Facing::Freely => view,
        (Some(_), None) if facing == Facing::Freely => View { flat: None, ..view },
        (_, None) => seen(&view, METRES_AHEAD_AT_FIRST, facing, view.toward),

        (held, Some(flat)) => View {
            toward: Vec3::NEG_Z,
            up: Vec3::Y,
            flat: held.or(Some(Flat { high: flat.high })),
            ..view
        },
    }
}

fn is_the_same_stand(first: &View, second: &View) -> bool {
    first.position == second.position
        && first.toward == second.toward
        && first.up == second.up
        && first.vertical_field == second.vertical_field
        && first.flat == second.flat
}

fn with_the_authored_display(
    held: View,
    was_held: bool,
    is_playing: bool,
    views: &[(String, View)],
) -> View {
    if is_playing {
        return held;
    }

    let authored = if was_held {
        views.iter().map(|(_, view)| view).min_by(|first, second| {
            let first_distance = first.position.distance_squared(held.position);
            let second_distance = second.position.distance_squared(held.position);

            first_distance
                .partial_cmp(&second_distance)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    } else {
        views
            .iter()
            .map(|(_, view)| view)
            .find(|view| is_the_same_stand(&held, view))
    };

    authored.map_or(held, |authored| View {
        exposure: authored.exposure,
        white: authored.white,
        grade: authored.grade,
        ..held
    })
}

pub fn turned(view: &View, right: f32, up: f32) -> Mat3 {
    let toward = view.toward.normalize_or(Vec3::NEG_Z);
    let bearing = toward.x.atan2(-toward.z) + right;
    let pitch = (toward.y.clamp(-1.0, 1.0).asin() + up).clamp(-STEEPEST, STEEPEST);

    Mat3::from_euler(EulerRot::YXZ, -bearing, pitch, 0.0)
}

impl Viewport {
    pub fn forgets(&mut self, bench: &mut Bench) {
        bench.shows.seen = Facing::default();
        *self = Self {
            shown_in: self.shown_in,
            ..Self::default()
        };
    }

    pub fn sees_from(&mut self, facing: Facing, view: &View, bench: &mut Bench) {
        if view.flat.is_none() {
            self.freely = view.toward;
        }

        self.stands_at = Some(seen(view, self.metres_to_the_middle, facing, self.freely));
        self.metres_to_the_middle = metres_to_the_middle(view, self.metres_to_the_middle);
        bench.shows.seen = facing;
    }

    pub fn standpoint(&self, view: &View, bench: &Bench) -> Standpoint {
        Standpoint {
            at: view.position,
            toward: view.toward,
            from: bench.shows.seen,
            high: view.flat.map(|flat| flat.high),
            metres: self.metres_to_the_middle,
        }
    }

    pub fn goes_to_a_standpoint(&mut self, stands: Standpoint, view: &View, bench: &mut Bench) {
        let up = stands.from.toward_and_up().map_or(Vec3::Y, |[_, up]| up);

        if stands.high.is_none() {
            self.freely = stands.toward;
        }

        self.stands_at = Some(View {
            position: stands.at,
            toward: stands.toward,
            up,
            flat: stands.high.map(|high| Flat { high }),
            ..view.without_a_lens()
        });
        self.metres_to_the_middle = stands.metres;
        bench.shows.seen = stands.from;
    }

    pub fn views_stood(&self, view: &View, bench: &Bench) -> Vec<Eyed> {
        let stood: Vec<Eyed> = (0..MOST_VIEWS)
            .filter_map(|number| {
                let (stands, from) = if number == self.worked_in {
                    (*view, bench.shows.seen)
                } else {
                    let held = self.held[number]?;

                    (held.stands, held.shows.seen)
                };

                Some(Eyed {
                    view: number,
                    at: stands.position,
                    toward: stands.toward,
                    from,
                    high: stands.flat.map(|flat| flat.high),
                })
            })
            .collect();

        match stood.as_slice() {
            [
                Eyed {
                    view: 0,
                    from: Facing::Freely,
                    high: None,
                    ..
                },
            ] => Vec::new(),
            _ => stood,
        }
    }

    pub fn stands_where_it_stood(&mut self, stood: &Remembered, view: &View, bench: &mut Bench) {
        let stands = |at, toward, high: Option<f32>| View {
            position: at,
            toward,
            up: Vec3::Y,
            flat: high.map(|high| Flat { high }),
            ..view.without_a_lens()
        };

        for eyed in &stood.views {
            self.held[eyed.view] = Some(Held {
                stands: stands(eyed.at, eyed.toward, eyed.high),
                shows: Showing {
                    seen: eyed.from,
                    ..Showing::default()
                },
                metres_to_the_middle: METRES_AHEAD_AT_FIRST,
                freely: FREELY_AT_FIRST,
            });
        }

        self.worked_in = 0;
        self.stands_at = Some(match self.held[0].take() {
            Some(first) => {
                bench.shows.seen = first.shows.seen;

                first.stands
            }

            None => stands(stood.at, stood.toward, None),
        });
    }

    fn worked_in_as_held(&self, bench: &Bench, sight: &Sight<'_>) -> Held {
        let stands = self.stands_at.unwrap_or(sight.stood);

        Held {
            stands,
            shows: bench.shows,
            metres_to_the_middle: self.metres_to_the_middle,
            freely: if stands.flat.is_some() {
                self.freely
            } else {
                stands.toward
            },
        }
    }

    fn begins(&self, number: usize, bench: &Bench, sight: &Sight<'_>) -> Held {
        let beside = self.worked_in_as_held(bench, sight);
        let facing = Facing::ALL[number];

        let straight = seen(
            &beside.stands,
            beside.metres_to_the_middle,
            facing,
            beside.freely,
        );
        let times = if beside.stands.flat.is_some() {
            1.0
        } else {
            TIMES_WIDER_AT_FIRST
        };
        let wider = |flat: Flat| Flat {
            high: flat.high * times,
        };

        Held {
            stands: if sight.stage.flat().is_some() {
                beside.stands
            } else {
                View {
                    flat: straight.flat.map(wider),
                    ..straight
                }
            },
            shows: Showing {
                seen: facing,
                ..Showing::default()
            },
            metres_to_the_middle: metres_to_the_middle(&beside.stands, beside.metres_to_the_middle),
            freely: beside.freely,
        }
    }

    fn turns_to(&mut self, number: usize, bench: &mut Bench, sight: &Sight<'_>) {
        let left = self.worked_in_as_held(bench, sight);
        let taken = self.held[number]
            .take()
            .unwrap_or_else(|| self.begins(number, bench, sight));

        self.held[self.worked_in] = Some(left);
        self.worked_in = number;
        self.stands_at = Some(taken.stands);
        self.metres_to_the_middle = taken.metres_to_the_middle;
        self.freely = taken.freely;
        self.pointing = None;
        self.stepped = None;
        bench.shows = taken.shows;
        bench.divided.worked_in = number;
    }

    fn is_turned_to(&self, ui: &Ui, bench: &Bench, views: &[(usize, Response)]) -> Option<usize> {
        let awaits_a_spot = self
            .pointing
            .as_ref()
            .is_some_and(|pointing| !matches!(pointing.why, Why::Choosing { .. } | Why::Carrying));

        if self.is_at_work() || self.is_flying || awaits_a_spot {
            return None;
        }

        let is_meant = ui.input(|input| {
            input.pointer.any_pressed()
                || input
                    .events
                    .iter()
                    .any(|event| matches!(event, Heard::MouseWheel { .. }))
        });

        views
            .iter()
            .find(|(_, response)| {
                is_meant && response.hovered()
                    || bench
                        .dragging
                        .over(ui, response.rect)
                        .and_then(would_land_in_the_view)
                        .is_some()
            })
            .map(|(number, _)| *number)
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

    pub fn frames(&mut self, stage: &Stage, view: &View, document: &Document, ids: &BTreeSet<Id>) {
        let Some((centre, radius)) = around(stage, document, ids) else {
            return;
        };
        let camera = Camera::of(view, self.shown_in);

        if view.flat.is_some() {
            let [across, up] = ids
                .first()
                .filter(|_| self.in_a_plane)
                .map_or([1.0; 2], |id| shares_of_the_way(document, id));

            let centre = DVec3::new(
                brings_to_the_middle(view.position.x, centre.x, across),
                brings_to_the_middle(view.position.y, centre.y, up),
                centre.z,
            );

            self.stands_at = Some(View {
                position: if self.in_a_plane {
                    DVec3::new(centre.x, centre.y, view.position.z)
                } else {
                    centre
                },
                flat: Some(Flat {
                    high: camera.high_to_see(radius.max(0.05)),
                }),
                ..view.without_a_lens()
            });

            return;
        }

        let position = camera.stands_back_to_see(centre, radius.max(0.05));

        self.metres_to_the_middle = (centre - position).length() as f32;
        self.stands_at = Some(View {
            position,
            ..view.without_a_lens()
        });
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        sight: Option<&Sight<'_>>,
        views: &[(String, View)],
    ) {
        let whole = ui.available_rect_before_wrap();
        let hears = Sense::click_and_drag() | Sense::hover();

        self.is_shown = true;

        let Some(sight) = sight else {
            let response = ui.allocate_rect(whole, hears);

            self.shown_in = whole;
            self.is_hovered = response.hovered();
            self.is_flying = false;
            nudging::is_told(ui, &response, (bench, None), None);

            return;
        };

        ui.allocate_rect(whole, Sense::hover());

        let whole = seats::shares_the_view(ui, bench, whole);
        let divided = if bench.seats.is_anyone_there() {
            Divided {
                split: Split::One,
                ..bench.divided
            }
        } else {
            bench.divided
        };

        let mut views_there: Vec<(usize, Response)> = divided
            .within(whole, ui.pixels_per_point())
            .into_iter()
            .map(|(number, rect)| {
                let id = ui.scope_id().with(("view", number));

                (number, ui.interact(rect, id, hears))
            })
            .collect();

        let with_the_keys = views_there
            .iter()
            .find(|(_, response)| response.has_focus())
            .map(|(number, _)| *number);

        if !bench.plays {
            let turned = self
                .is_turned_to(ui, bench, &views_there)
                .or(with_the_keys.filter(|number| self.had_the_keys != Some(*number)))
                .unwrap_or(bench.divided.worked_in);

            if turned != self.worked_in {
                self.turns_to(turned, bench, sight);
            }
        }

        let worked_in = views_there
            .iter()
            .position(|(number, _)| *number == bench.divided.worked_in)
            .unwrap_or_default();
        let is_divided = views_there.len() > 1;
        let (_, response) = views_there.remove(worked_in);

        self.shown_in = response.rect;
        self.canvas = Some(response.id);
        self.is_hovered = response.hovered();
        self.had_the_keys = with_the_keys.map(|_| bench.divided.worked_in);

        if !bench.plays && with_the_keys.is_some_and(|number| number != bench.divided.worked_in) {
            response.request_focus();
        }

        nudging::is_told(
            ui,
            &response,
            (bench, Some(sight)),
            self.brushes.guided.said(),
        );

        if !views_there.is_empty() {
            self.looks_on(ui, bench, sight, (whole, &views_there));
        }

        let was_held = self.stands_at.is_some();
        let held = self.stands_at.unwrap_or(sight.view);

        let held = with_the_authored_display(held, was_held, bench.plays, views);

        let mut view = in_the_plane_of(held, sight.stage.flat().as_ref(), bench.shows.seen);

        if view != held || view != sight.view {
            self.stands_at = Some(view);
        }

        self.in_a_plane = sight.stage.flat().is_some();

        let camera = Camera::of(&view, self.shown_in);

        bench.ahead = if view.flat.is_some() {
            view.position
        } else {
            camera.at + (camera.toward * self.metres_to_the_middle.min(FARTHEST_PLACED)).as_dvec3()
        };

        if bench.plays {
            self.shows_a_played_game(ui, &response, (bench, sight), (&camera, &mut view, views));

            return;
        }

        self.is_on_a_brush = false;
        self.is_on_a_handle = false;
        self.told_of_the_moved.clear();
        self.answer(bench, sight, &camera);
        self.takes_what_is_carried(ui, (bench, sight.stage), &camera);
        self.brushes.hear_the_wheel(ui, bench, response.hovered());

        let is_stepped = self.steps(ui, &response, (bench, sight.stage), &camera, &mut view);

        if self.moves(ui, &response, &camera, &mut view, bench.orbit) || is_stepped {
            view = view.without_a_lens();
            self.stands_at = Some(view);
        }

        let painter = ui.painter_at(self.shown_in);
        let pointer = ui
            .input(|input| input.pointer.latest_pos())
            .filter(|_| response.hovered() || self.is_at_work());

        self.outline(bench, sight.stage, &camera, &painter);

        if let Some(at) = self.caught.and_then(|caught| camera.shows(caught)) {
            painter.circle(
                at,
                look::PAD * 0.5,
                look::ACCENT,
                look::hairline(painter.ctx(), look::UNDER_ALL),
            );
        }

        self.dollies.paint(bench, sight.stage, &camera, &painter);
        self.reaches.paint(bench, sight.stage, &camera, &painter);
        self.shows_what_is_felt(bench, sight.stage, &camera, &painter);
        senses::paint(bench, sight.stage, &camera, &painter);
        self.shows_where_files_go(bench, &camera, &painter);

        self.outline_the_panels(bench, sight.stage, &painter);

        let marked = self.mark(bench, sight.stage, &camera, &painter, pointer);
        let is_under_a_panel = pointer.is_some_and(|at| {
            !sight
                .stage
                .panels_at(self.in_pixels(ui.ctx(), at))
                .is_empty()
        });
        let outline = outlining::outline_there(bench, sight.stage);
        let reached = outlining::reached(ui, pointer, response.hovered());

        let on_a_corner = self
            .outlining
            .goes(bench, outline.as_ref(), &camera, reached);
        let handles = self.handles(bench, sight.stage);
        let joints = Joints::seen(bench, sight.stage);
        let gripped = self
            .posing
            .grip()
            .or(self.gripped.as_ref().map(|gripped| gripped.grip));
        let is_on_a_joint = joints
            .as_ref()
            .filter(|_| bench.tool == Tool::Move)
            .zip(pointer)
            .is_some_and(|(joints, pointer)| joints.are_led_from(&camera, pointer));

        let held = match (gripped, &handles, pointer) {
            (Some(gripped), ..) => Some(gripped),

            (None, Some(handles), Some(pointer)) if !is_on_a_joint && on_a_corner.is_none() => {
                handles.grip_at(bench.tool, &camera, pointer)
            }

            _ => None,
        };

        let joint_under = joints
            .as_ref()
            .zip(pointer)
            .and_then(|(joints, pointer)| joints.under(&camera, pointer).map(str::to_owned));

        if let Some(joints) = &joints {
            joints.paint(
                &camera,
                &painter,
                bench.clipping.joint.as_deref(),
                joint_under.as_deref(),
            );
        }

        if let Some(handles) = &handles {
            handles.paint(bench.tool, held, &camera, &painter);
        }

        if let Some(cornered) = outlining::outline_there(bench, sight.stage) {
            outlining::paint(
                bench,
                &self.outlining,
                &cornered,
                (on_a_corner, &camera),
                &painter,
            );
            outlining::tells(ui, &response, bench, &cornered, &camera);
        }

        paint_the_axes(
            &camera,
            self.shown_in.left_bottom() + vec2(42.0, -42.0),
            &painter,
        );

        let named = joint_under
            .as_deref()
            .or(marked.as_ref().map(laurus_scene::Id::as_str));

        if let (Some(named), Some(pointer), None, false) =
            (named, pointer, gripped, is_under_a_panel)
        {
            let text = egui::WidgetText::from(named).into_galley(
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

        if is_divided {
            painter.rect_stroke(
                self.shown_in,
                0.0,
                look::hairline(ui.ctx(), look::ACCENT),
                egui::StrokeKind::Inside,
            );
        }

        let pointed = PointedAt {
            at: pointer,
            is_over_it: response.hovered(),
            clicked: response.clicked(),
            is_on_a_mark: marked.is_some(),
        };
        let within = self.shown_in.shrink(look::PAD);
        let took = over::bars(ui, bench, within, views);

        let below = within.with_min_y(within.top() + took + look::GAP);
        let shapes = self
            .brushes
            .show(ui, bench, sight, (&camera, self.shown_in, below), &pointed);

        if let Some(at) = self.brushes.rooms.looks_at() {
            self.pointing = Some(Pointing {
                at,
                why: Why::Drawing,
            });
        }

        if self.brushes.guided.is_to_have_the_focus() {
            response.request_focus();
        }

        if let Some(by) = self.brushes.guided.takes_the_eye_along() {
            view.position += by;
            view = view.without_a_lens();
            self.stands_at = Some(view);
        }

        if let Some(joints) = &joints
            && !is_under_a_panel
            && self.posing.goes_on(
                (ui, &response),
                (bench, sight.stage),
                (joints, &camera),
                (handles, held),
            )
        {
            return;
        }

        self.drags(ui, &response, (bench, sight.stage), handles, held, &camera);
        self.clicks(
            ui,
            &response,
            (bench, sight.stage),
            Under {
                mark: marked,
                is_shaped: shapes || on_a_corner.is_some(),
            },
        );
    }

    fn looks_on(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        sight: &Sight<'_>,
        (whole, others): (Rect, &[(usize, Response)]),
    ) {
        let between = ui.painter_at(whole);

        for gap in [
            whole.with_min_x(self.shown_in.right()),
            whole.with_max_x(self.shown_in.left()),
            whole.with_min_y(self.shown_in.bottom()),
            whole.with_max_y(self.shown_in.top()),
        ] {
            between.rect_filled(gap, 0.0, look::UNDER_ALL);
        }

        for (number, response) in others {
            let mut held = match self.held[*number] {
                Some(held) => held,
                None => self.begins(*number, bench, sight),
            };

            held.stands =
                in_the_plane_of(held.stands, sight.stage.flat().as_ref(), held.shows.seen);
            self.held[*number] = Some(held);
            self.shows_an_onlooker(ui, bench, sight, (*number, response, held));
        }
    }

    fn shows_an_onlooker(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        sight: &Sight<'_>,
        (number, response, held): (usize, &Response, Held),
    ) {
        let shown_in = response.rect;
        let eye = EyeId(EYES_OF_THE_VIEWS + number as u64);
        let painter = ui.painter_at(shown_in);

        painter.image(
            TextureId::User(eye.0),
            shown_in,
            WHOLE_PICTURE,
            Color32::WHITE,
        );
        self.beside.push(Onlooker {
            eye,
            view: held.stands,
            shown_in,
            reveals: held.shows.reveal(),
        });

        if !bench.plays {
            let camera = Camera::of_an_onlooker(&held.stands, shown_in);
            let of_the_view_worked_in = mem::replace(&mut bench.shows, held.shows);

            self.box_what_is_chosen(bench, sight.stage, &camera, &painter);
            self.outline(bench, sight.stage, &camera, &painter);
            self.dollies.paint(bench, sight.stage, &camera, &painter);
            self.reaches.paint(bench, sight.stage, &camera, &painter);
            self.shows_what_is_felt(bench, sight.stage, &camera, &painter);
            senses::paint(bench, sight.stage, &camera, &painter);
            self.mark(bench, sight.stage, &camera, &painter, None);

            if let Some(handles) = self.handles(bench, sight.stage) {
                let held = self.gripped.as_ref().map(|gripped| gripped.grip);

                handles.paint(bench.tool, held, &camera, &painter);
            }

            bench.shows = of_the_view_worked_in;
            paint_the_axes(
                &camera,
                shown_in.left_bottom() + vec2(42.0, -42.0),
                &painter,
            );
        }

        self.names(ui, (number, response, held), &painter);
    }

    fn names(
        &self,
        ui: &Ui,
        (number, response, held): (usize, &Response, Held),
        painter: &egui::Painter,
    ) {
        let seen =
            if held.stands.flat.is_some() && held.stands.toward == Vec3::NEG_Z && self.in_a_plane {
                format!("View {}", number + 1)
            } else {
                held.shows.seen.title().to_owned()
            };
        let said = match held.shows.reveals {
            Some(aspect) => format!("{seen}: {}", look::spoken(aspect.name())),
            None => seen,
        };
        let text = painter.layout_no_wrap(
            said.clone(),
            FontId::new(look::BODY, look::medium()),
            look::TEXT,
        );
        let size = text.size() + vec2(2.0 * look::PAD, 2.0 * look::SMALL);
        let within = Rect::from_min_size(response.rect.left_top() + Vec2::splat(look::PAD), size);

        aloud::ring(ui, response, response.rect);
        look::named_as(ui, response, Role::Canvas, &said);
        painter.rect_filled(within, look::ROUND, look::GLASS);
        painter.galley(within.min + vec2(look::PAD, look::SMALL), text, look::TEXT);
    }

    fn shows_a_played_game(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        (bench, sight): (&mut Bench, &Sight<'_>),
        (camera, view, views): (&Camera, &mut View, &[(String, View)]),
    ) {
        let looks_about = (bench.is_held || bench.looking_back.is_back()) && !self.is_in_the_game;
        let wait = waits(true, sight.stage);
        let brushes =
            wait.is_none() && !self.is_in_the_game && Brushes::works_while_a_game_plays(bench);

        self.posing.lets_go();

        if !looks_about {
            self.is_flying = false;

            if self
                .pointing
                .as_ref()
                .is_some_and(|pointing| matches!(pointing.why, Why::Choosing { .. }))
            {
                self.pointing = None;
                self.passing.gives_up();
            }
        }

        if !brushes {
            self.brushes.let_go(bench);
        }

        self.outlining.let_go(bench);

        if wait.is_some()
            && self
                .pointing
                .as_ref()
                .is_some_and(|pointing| !matches!(pointing.why, Why::Choosing { .. }))
        {
            self.pointing = None;
            self.passing.gives_up();
        }

        self.answer(bench, sight, camera);

        match wait {
            None => self.takes_what_is_carried(ui, (bench, sight.stage), camera),

            Some(wait) => {
                self.would_stand = None;

                if Brushes::works_while_a_game_plays(bench)
                    && response.is_pointer_button_down_on()
                    && ui.input(|input| input.pointer.primary_pressed())
                {
                    bench.messages.say(Level::INFO, wait.to_string());
                }

                if bench.dragging.over(ui, self.shown_in).is_some() {
                    bench.dragging.aims(
                        ui,
                        Mark::Around(self.shown_in),
                        Would::Not(Refused::Waits(wait)),
                    );
                }
            }
        }

        if brushes {
            self.brushes.hear_the_wheel(ui, bench, response.hovered());
        }

        let painter = ui.painter_at(self.shown_in);

        self.shows_where_files_go(bench, camera, &painter);
        senses::paint(bench, sight.stage, camera, &painter);

        if bench.seats.has_the_keys.is_none() {
            seats::has_the_keys(ui, self.shown_in);
        }

        self.reaches_into_the_game(ui, response, (bench, sight.stage), camera);

        if looks_about {
            self.looks_about_a_held_game(ui, response, bench, (camera, view));
        }

        self.is_on_a_brush = false;

        if self.is_in_the_game {
            return;
        }

        let within = self.shown_in.shrink(look::PAD);
        let took = over::bars(ui, bench, within, views);

        let left = within.with_min_y((within.top() + took + look::GAP).min(within.bottom()));

        self.run.show(ui, bench, left);

        if !brushes {
            return;
        }

        let pointed = PointedAt {
            at: ui
                .input(|input| input.pointer.latest_pos())
                .filter(|_| response.hovered() || self.is_at_work()),
            is_over_it: response.hovered(),
            clicked: response.clicked(),
            is_on_a_mark: false,
        };
        let below = within.with_min_y(within.top() + took + look::GAP);

        self.is_on_a_brush =
            self.brushes
                .show(ui, bench, sight, (camera, self.shown_in, below), &pointed);

        if self.brushes.guided.is_to_have_the_focus() {
            response.request_focus();
        }

        if looks_about && let Some(by) = self.brushes.guided.takes_the_eye_along() {
            view.position += by;
            *view = view.without_a_lens();
            self.stands_at = Some(*view);
        }
    }

    fn answer(&mut self, bench: &mut Bench, sight: &Sight<'_>, camera: &Camera) {
        if let Some((pointing, found)) = self.passing.takes_what_was_behind() {
            self.is_answered(bench, sight.stage, camera, pointing, found.as_ref());
        }

        let Some(found) = &sight.found else {
            return;
        };
        let Some(pointing) = self.pointing.take() else {
            return;
        };

        if is_passed_over(bench, &pointing.why, found.as_ref()) {
            self.looks_behind(bench, sight.stage, camera, pointing);

            return;
        }

        if pointing.why != Why::Carrying {
            self.passing.gives_up();
        }

        self.is_answered(bench, sight.stage, camera, pointing, found.as_ref());
    }

    fn looks_behind(&mut self, bench: &Bench, stage: &Stage, camera: &Camera, pointing: Pointing) {
        let is_looking_for_it = pointing.why == Why::Carrying
            && self
                .passing
                .waits_for()
                .is_some_and(|waits| waits.why == Why::Carrying);
        let Some(document) = bench.document.as_ref().filter(|_| !is_looking_for_it) else {
            return;
        };
        let held = stage.things_with_all_below(bench.kept_back.all_held(document));

        self.passing.looks_behind(
            (self.settler.number(), pointing.clone()),
            (camera, pointing.at),
            held,
        );
    }

    pub(super) fn hears_what_was_behind(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        sounded: &[Sounded],
    ) {
        let Some(document) = &bench.document else {
            return;
        };

        self.passing.hears(
            sounded,
            |thing| {
                closest_named(
                    document.scene().entities.keys(),
                    |id| stage.things_with_all_below([id.clone()]),
                    thing,
                )
            },
            |id, part| stage.slot_of_part(id, part),
        );
    }

    fn is_answered(
        &mut self,
        bench: &mut Bench,
        stage: &Stage,
        camera: &Camera,
        Pointing { at, why }: Pointing,
        found: Option<&Pointed>,
    ) {
        match (why, found) {
            (
                Why::Choosing {
                    adds,
                    label: Some(label),
                },
                found,
            ) if !is_hidden_by(&label, found) => {
                bench.choose(&label.id, adds);
                bench.scrolls_to_the_foremost = true;
            }

            (Why::Choosing { adds, .. }, Some(pointed)) => {
                if !camera.is_flat() {
                    self.metres_to_the_middle = pointed.metres_ahead;
                }

                bench.choose(&pointed.id, adds);
                bench.scrolls_to_the_foremost = true;
            }

            (Why::Choosing { adds: false, .. }, None) => bench.choose_nothing(),
            (Why::Choosing { adds: true, .. }, None) => {}

            (Why::Placing(file), found) => {
                let spot = self.spot_under((bench, stage), camera, at, found);

                bench.place(&file, spot);
            }

            (Why::Carrying, found) if bench.dragging.load().is_some_and(Load::is_a_material) => {
                self.under_a_material = beneath(bench, found);
            }

            (Why::Dressing { with, all }, found) => {
                let (id, slot) = match beneath(bench, found) {
                    UnderAMaterial::Model { id, slot } => (Some(id), slot.filter(|_| !all)),
                    UnderAMaterial::NotLookedAt | UnderAMaterial::NothingThatWears => (None, None),
                };

                match with {
                    Dressing::AFile(file) => {
                        let by = id.into_iter().collect();

                        bench.has_worn(&by, slot.as_deref(), &file);
                    }

                    Dressing::WhatComes(ticket) => bench
                        .bringing
                        .is_seen_to_be_worn(ticket, (id.as_ref(), slot.as_deref())),
                }
            }

            (Why::Carrying, found) => {
                self.would_stand = Some(self.point_under(camera, at, found));
            }

            (Why::Drawing, found) => {
                let beneath = BeneathAPress {
                    at: self.point_under(camera, at, found),
                    on: found.map(|pointed| (pointed.id.clone(), pointed.facing)),
                };

                self.brushes.rooms.hears_what_is_beneath(beneath);
            }

            (Why::Dropping(ticket), found) => {
                let spot = self.spot_under((bench, stage), camera, at, found);

                bench.bringing.is_seen_to_stand(ticket, &spot);
            }
        }
    }

    fn spot_under(
        &self,
        (bench, stage): (&Bench, &Stage),
        camera: &Camera,
        at: Pos2,
        found: Option<&Pointed>,
    ) -> Landing {
        let stands = |id: &Id| {
            bench
                .document
                .as_ref()
                .filter(|_| bench.plays)
                .map(|document| as_it_stands(document, stage, id))
        };

        Landing {
            at: rounded(self.point_under(camera, at, found)),
            under: found.map(|pointed| Beneath {
                id: pointed.id.clone(),
                facing: pointed.facing,
                stands: stands(&pointed.id),
            }),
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

        if camera.is_flat() {
            let (through, facing) = if camera.toward == Vec3::NEG_Y {
                (DVec3::ZERO, Vec3::Y)
            } else {
                (camera.about(), camera.toward)
            };

            return ray
                .meets_plane(through, facing)
                .unwrap_or_else(|| camera.about());
        }

        ray.meets_plane(DVec3::ZERO, Vec3::Y)
            .filter(|met| (*met - ray.from).length() < f64::from(FARTHEST_PLACED))
            .unwrap_or_else(|| ray.point(self.metres_to_the_middle))
    }

    pub fn still_learns_where(&self, ticket: Ticket) -> bool {
        self.pointing
            .as_ref()
            .is_some_and(|pointing| match &pointing.why {
                Why::Dropping(waits)
                | Why::Dressing {
                    with: Dressing::WhatComes(waits),
                    ..
                } => *waits == ticket,

                _ => false,
            })
    }

    fn would_dress(&self, ui: &Ui, bench: &Bench) -> Would {
        let named = |id: &Id| {
            bench
                .document
                .as_ref()
                .map_or_else(|| id.to_string(), |document| named(document, id))
        };

        match &self.under_a_material {
            UnderAMaterial::NotLookedAt => Would::Do(Does::IsWornWhereItIsDropped),
            UnderAMaterial::NothingThatWears => Would::Not(Refused::NothingWears),

            UnderAMaterial::Model {
                id,
                slot: Some(slot),
            } if !dresses_all(ui) => Would::Do(Does::IsWornBySlot {
                slot: slot.clone(),
                of: named(id),
            }),

            UnderAMaterial::Model { id, .. } => Would::Do(Does::IsWornByAllOf(named(id))),
        }
    }

    pub fn is_taken_by_a_handle(&self) -> bool {
        self.is_on_a_handle || self.is_on_a_brush || self.holds_a_handle()
    }

    pub fn held_by_hand(&self) -> BTreeSet<Id> {
        self.gripped
            .iter()
            .flat_map(|gripped| &gripped.taken)
            .map(|taken| taken.stood.id.clone())
            .collect()
    }

    pub(super) fn grip_held(&self) -> Option<Grip> {
        self.gripped.as_ref().map(|gripped| gripped.grip)
    }

    pub(super) fn lets_go_of_the_handles(&mut self, bench: &mut Bench) {
        if self.gripped.take().is_some()
            && let Some(document) = &mut bench.document
        {
            document.lets_go();
        }
    }

    pub const fn holds_a_handle(&self) -> bool {
        self.gripped.is_some() || self.posing.holds_a_joint()
    }

    pub const fn is_at_work(&self) -> bool {
        self.holds_a_handle() || self.brushes.are_at_work() || self.outlining.is_at_work()
    }

    fn takes_what_is_carried(
        &mut self,
        ui: &Ui,
        (bench, stage): (&mut Bench, &Stage),
        camera: &Camera,
    ) {
        let carried = bench.dragging.over(ui, self.shown_in);
        let is_a_material = carried.is_some_and(Load::is_a_material);

        let would = if is_a_material {
            Some(self.would_dress(ui, bench))
        } else {
            carried.and_then(would_land_in_the_view)
        };
        let over = bench.dragging.at().filter(|_| {
            (is_a_material || matches!(would, Some(Would::Do(Does::Places(_)))))
                && !bench.dragging.lets_go()
        });
        let is_free = self
            .pointing
            .as_ref()
            .is_none_or(|pointing| pointing.why == Why::Carrying);

        if over.is_none() || is_a_material {
            self.would_stand = None;
        }

        if !is_a_material {
            self.under_a_material = UnderAMaterial::NotLookedAt;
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
            Load::File(found) if is_a_material => {
                self.pointing = Some(Pointing {
                    at,
                    why: Why::Dressing {
                        with: Dressing::AFile(found.file),
                        all: dresses_all(ui),
                    },
                });
            }

            Load::Outside(files) if is_a_material => {
                let all = dresses_all(ui);

                self.pointing = bench
                    .brings_to_be_worn(files, BTreeSet::new())
                    .map(|ticket| Pointing {
                        at,
                        why: Why::Dressing {
                            with: Dressing::WhatComes(ticket),
                            all,
                        },
                    });
            }

            Load::File(Found {
                kind: Kind::Sky,
                file,
            }) => bench.sets_the_sky(&file),

            Load::File(found) => {
                self.pointing = Some(Pointing {
                    at,
                    why: Why::Placing(found),
                });
            }

            Load::Outside(files) => {
                let spot = self.spot_under((bench, stage), camera, at, None);

                self.pointing = bench
                    .brings_into_the_view(files, spot)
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
                Goes::IntoTheView(ref spot) => Some(DVec3::from(spot.at)),
                Goes::IntoAField { .. }
                | Goes::AmongFiles { .. }
                | Goes::IntoAMaterial { .. }
                | Goes::IntoAValue { .. }
                | Goes::IntoANode { .. }
                | Goes::IntoAStory { .. }
                | Goes::AmongTheNodes { .. }
                | Goes::IsWorn { .. }
                | Goes::ToTheTree { .. }
                | Goes::ToAFolder { .. } => None,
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

    fn looks_about_a_held_game(
        &mut self,
        ui: &Ui,
        response: &Response,
        bench: &mut Bench,
        (camera, view): (&Camera, &mut View),
    ) {
        if !self.is_on_a_handle
            && !self.brushes.are_at_work()
            && self.moves(ui, response, camera, view, bench.orbit)
        {
            *view = view.without_a_lens();
            self.stands_at = Some(*view);
        }

        let alt = ui.input(|input| input.modifiers.alt);

        if response.clicked()
            && !alt
            && !self.is_on_a_handle
            && !self.is_on_a_brush
            && !self.pointing.as_ref().is_some_and(|pointing| {
                matches!(pointing.why, Why::Dropping(_) | Why::Dressing { .. })
            })
            && let Some(at) = response.interact_pointer_pos()
        {
            let adds = ui.input(|input| input.modifiers.command || input.modifiers.shift);

            self.pointing = Some(Pointing {
                at,
                why: Why::Choosing { adds, label: None },
            });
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

            view.position += (camera.up * moved_by.y - camera.right * moved_by.x).as_dvec3();
            moved = true;
        }

        let scrolled = ui.input(|input| input.smooth_scroll_delta().y);

        if response.hovered()
            && scrolled != 0.0
            && !self.brushes.hold_the_wheel
            && let Some(pointer) = response.hover_pos()
            && let Some(under) = camera
                .ray(pointer)
                .meets_plane(view.position, camera.toward)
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

    pub fn handles(&self, bench: &Bench, stage: &Stage) -> Option<Handles> {
        if bench.clipping.poses() {
            return posing::handles_of_the_joint(bench, stage);
        }

        let foremost = bench.foremost.as_ref()?;
        let written = bench.document.as_ref()?.scene().entities.get(foremost)?;

        let standing = stage
            .standing_of(foremost)
            .filter(|_| !bench.plays || stage.hangs_as_written(foremost))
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

    pub(super) fn drags(
        &mut self,
        ui: &Ui,
        response: &Response,
        (bench, stage): (&mut Bench, &Stage),
        handles: Option<Handles>,
        held: Option<Grip>,
        camera: &Camera,
    ) {
        let hand = bench.hand();

        let plays = bench.plays;
        let along_surfaces = bench.tool == Tool::Move;
        let is_always_along = bench.follows_surfaces;
        let turns_to_surfaces = bench.turns_to_surfaces;
        let foremost = bench.foremost.clone();
        let steps = bench.steps;

        let Some(document) = &mut bench.document else {
            return;
        };
        let (pressed, down, pointer, snaps, stops, holds_shift) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers.command,
                input.key_pressed(Key::Escape),
                input.modifiers.shift,
            )
        });

        let follows = along_surfaces
            && flatness_of(document) != Flatness::FromAbove
            && (holds_shift || is_always_along);

        if let (true, true, Some(handles), Some(grip), Some(from)) =
            (pressed, response.hovered(), handles, held, pointer)
            && !ui.input(|input| input.modifiers.alt)
        {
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
            let taken = stood
                .iter()
                .filter(|_| plays)
                .filter_map(|stood| document.takes_hold_of(stood.clone()))
                .collect();

            self.gripped = Some(Gripped {
                grip,
                from,
                handles,
                taken,
                keying: stage
                    .moment()
                    .map(|moment| Keying::begins(document, moment, grip, &stood)),
                stood,
                hand,
                following: None,
            });
        }

        let to = self.follows_the_surface(
            (document, stage),
            camera,
            (pointer, down),
            follows.then_some((turns_to_surfaces, foremost.as_ref())),
        );

        let Some(gripped) = &self.gripped else {
            self.caught = None;

            return;
        };

        if stops {
            document.takes_back(gripped.hand);
            self.gripped = None;
            self.caught = None;

            return;
        }

        let landed = gripped
            .following
            .as_ref()
            .and_then(|following| following.change(gripped.handles.at, camera));
        let freely = || {
            gripped
                .handles
                .change(gripped.grip, camera, gripped.from, to?, (snaps, steps))
        };
        let is_yet_to_hear = gripped
            .following
            .as_ref()
            .is_some_and(|following| !following.has_heard());

        self.caught = landed.as_ref().and_then(|dragged| dragged.caught);

        let dragged = landed.or_else(|| {
            (!is_yet_to_hear)
                .then(freely)
                .flatten()
                .map(|change| Dragged {
                    change,
                    turn: Quat::IDENTITY,
                    caught: None,
                })
        });

        if let Some(Dragged { change, turn, .. }) = &dragged
            && plays
        {
            let moved = gripped.taken.iter().map(|taken| {
                let at = Dragged {
                    change: *change,
                    turn: *turn,
                    caught: None,
                }
                .stands(&taken.stood.at, gripped.handles.at);

                (taken.clone(), at)
            });

            document.stands_in_the_game(gripped.grip.named(), gripped.hand, moved);
        } else if let Some(dragged) = dragged {
            let stood = gripped
                .stood
                .iter()
                .map(|stood| Stood {
                    at: dragged.stands(&stood.at, gripped.handles.at),
                    ..stood.clone()
                })
                .collect::<Vec<_>>();

            match &gripped.keying {
                Some(keying) => keying.stands(document, gripped.hand, &stood),
                None => document.stand(gripped.grip.named(), gripped.hand, &stood),
            }
        }

        let is_let_go = !down
            && self
                .gripped
                .as_mut()
                .and_then(|gripped| gripped.following.as_mut())
                .zip(pointer)
                .is_none_or(|(following, at)| following.is_let_go_at(at));

        if is_let_go {
            document.lets_go();
            self.moved_in_the_game = bench.foremost.clone().filter(|_| plays);
            self.gripped = None;
            self.caught = None;
        }
    }

    fn follows_the_surface(
        &mut self,
        (document, stage): (&Document, &Stage),
        camera: &Camera,
        (pointer, down): (Option<Pos2>, bool),
        follows: Option<(bool, Option<&Id>)>,
    ) -> Option<Pos2> {
        let gripped = self.gripped.as_mut()?;

        if let Some((turns, foremost)) = follows {
            let stood = &gripped.stood;

            gripped.following.get_or_insert_with(|| {
                let following = Following::begins(document, stage, stood);

                if turns {
                    following.turning(foremost, stood)
                } else {
                    following
                }
            });
        } else if down {
            gripped.following = None;
        }

        let Some(following) = &mut gripped.following else {
            return pointer;
        };
        let to = pointer.map(|pointer| following.follows_to(pointer));

        if let Some(to) = to
            && !following.lands_in_the_plane(camera, to)
        {
            self.looks_past_what_is_dragged(camera, to);
        }

        to
    }

    pub(super) fn following_mut(&mut self) -> Option<&mut Following> {
        self.gripped.as_mut()?.following.as_mut()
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

        let learns_where_files_go = self.pointing.as_ref().is_some_and(|pointing| {
            matches!(pointing.why, Why::Dropping(_) | Why::Dressing { .. })
        });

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
        let mut there = stage.panels_at(self.in_pixels(context, at));

        if let Some(document) = &bench.document {
            there.retain(|panel| !bench.kept_back.holds(document, &panel.id));
        }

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
        if camera.is_flat() {
            f64::from(camera.metres_a_point_at(at) * camera.shown_in().height())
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

        if !bench.shows.what_is_not_seen {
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

            if !camera.shown_in().expand(AROUND_A_MARK).contains(at) {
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
                .intersect(camera.shown_in());
            let ahead = (standing.at - camera.at).dot(camera.toward.as_dvec3()) as f32;

            let within = camera.amid_the_world(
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

            if let Some(pointer) = pointer.filter(|_| !bench.kept_back.holds(document, id)) {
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

        if bench.shows.what_is_felt && self.gripped.is_none() {
            self.all_felt.follow(document);
        }

        self.all_felt.paint(bench, stage, camera, painter);
    }

    fn box_what_is_chosen(
        &mut self,
        bench: &Bench,
        stage: &Stage,
        camera: &Camera,
        painter: &egui::Painter,
    ) {
        let Some(document) = &bench.document else {
            return;
        };

        if self.gripped.is_none() {
            self.boxes.follow(document, &bench.chosen);
        }

        for (id, chosen) in &self.boxes.around {
            let Some(reach) = stage.reach_of(id) else {
                continue;
            };
            let stroke = look::hairline(painter.ctx(), colour_around(bench, chosen));

            edges_between(corners_of(&reach), |from, to| {
                if let Some(shown) = camera.shows_line(from, to) {
                    painter.line_segment(shown, stroke);
                }
            });
        }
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
                frustum(
                    &standing,
                    view.field,
                    camera.shown_in().aspect_ratio(),
                    line,
                );
            }

            if let Some(room) = stage.room_to_pan(id) {
                room_and_edges(&room, standing.at.z, line);
            }

            for [from, to] in stage.edges_of_a_footing(id) {
                line(from, to);
            }

            if let Some(decal) = written.part::<Decal>() {
                box_of_a_decal(&standing, &decal, line);
            }

            if let Some(size) = written.part::<Strewn>().and_then(|strewn| strewn.size) {
                box_about(&standing, size, line);
            }

            if is_shown_by_its_reach(written)
                && let Some(reach) = stage.reach_of(id)
            {
                edges_between(corners_of(&reach), line);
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

fn is_an_opening(written: &Written) -> bool {
    written
        .part::<Block>()
        .is_some_and(|block| block.sorted() == BlockSort::Doorway)
}

fn is_shown_by_its_reach(written: &Written) -> bool {
    SHOWN_BY_THEIR_REACH
        .iter()
        .any(|part| written.parts.contains_key(*part))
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

fn room_and_edges(room: &RoomToPan, deep: f64, line: impl Fn(DVec3, DVec3)) {
    let at = |[across, up]: [f64; 2]| DVec3::new(across, up, deep);
    let about = |[least, most]: [[f64; 2]; 2], drawn: [bool; 4]| {
        let corners = [
            [least[0], least[1]],
            [most[0], least[1]],
            [most[0], most[1]],
            [least[0], most[1]],
        ];

        for (side, is_drawn) in drawn.into_iter().enumerate() {
            if is_drawn {
                line(at(corners[side]), at(corners[(side + 1) % corners.len()]));
            }
        }
    };

    let [least, most] = room.moves_in.map(|corner| corner.to_array());
    let ends = |said: [Option<f64>; 2], otherwise: [f64; 2]| {
        [0, 1].map(|axis| said[axis].unwrap_or(otherwise[axis]))
    };

    about([least, most], [true; 4]);
    about(
        [
            ends(
                room.least,
                least.map(|side| side - METRES_AN_OPEN_LEVEL_IS_DRAWN),
            ),
            ends(
                room.most,
                most.map(|side| side + METRES_AN_OPEN_LEVEL_IS_DRAWN),
            ),
        ],
        [
            room.least[1].is_some(),
            room.most[0].is_some(),
            room.most[1].is_some(),
            room.least[0].is_some(),
        ],
    );
}

fn edges_between(corners: [DVec3; 8], line: impl Fn(DVec3, DVec3)) {
    for from in 0..corners.len() {
        for axis in (0..3).filter(|axis| from >> axis & 1 == 0) {
            line(corners[from], corners[from | 1 << axis]);
        }
    }
}

fn box_about(standing: &Standing, size: [f64; 3], line: impl Fn(DVec3, DVec3)) {
    let half = DVec3::from(size).as_vec3() * 0.5;
    let corners = corners_of(&Reach {
        standing: *standing,
        within: [-half, half],
    });

    edges_between(corners, line);
}

fn box_of_a_decal(standing: &Standing, decal: &Decal, line: impl Fn(DVec3, DVec3)) {
    let deep = DVec3::from(decal.size).as_vec3().z;

    box_about(standing, decal.size, &line);
    line(standing.at, standing.point(Vec3::Z * deep * 0.5));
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
