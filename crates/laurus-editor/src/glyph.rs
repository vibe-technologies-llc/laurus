use std::f32::consts::TAU;

use egui::{
    Atom, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, emath::Rot2, pos2, vec2,
};
use laurus_platform::frame::{CLOSES, MAXIMIZES, MINIMIZES, PEN, RESTORES, RESTORES_OVER};

use crate::look;

const HALVES_A_POINT: f32 = 2.0;
const PIXELS_OFF_A_ROUND: f32 = 0.1;
const PEN_GROWS_BY_A_TIME: f32 = 0.5;
const PARTS: [(&str, Icon); 141] = [
    ("place", Icon::Place),
    ("model", Icon::Model),
    ("static", Icon::Stop),
    ("hidden", Icon::Unseen),
    ("resting", Icon::Pause),
    ("known_as", Icon::Words),
    ("terrain", Icon::Terrain),
    ("ground", Icon::Paint),
    ("strewn", Icon::Plant),
    ("wind", Icon::Wind),
    ("water", Icon::Water),
    ("river", Icon::Water),
    ("road", Icon::Terrain),
    ("row", Icon::Tiles),
    ("profile", Icon::Dolly),
    ("moulding", Icon::Tiles),
    ("cable", Icon::Joint),
    ("fluid", Icon::Water),
    ("basin", Icon::Water),
    ("opening", Icon::Water),
    ("gauge", Icon::Water),
    ("region", Icon::Region),
    ("shared", Icon::Region),
    ("lamp", Icon::Lamp),
    ("spot", Icon::Spot),
    ("view", Icon::Camera),
    ("sky", Icon::Sun),
    ("day", Icon::Sun),
    ("fog", Icon::Fog),
    ("murk", Icon::Fog),
    ("patch", Icon::Cloud),
    ("particles", Icon::Fire),
    ("effect", Icon::Fire),
    ("decal", Icon::Paint),
    ("clouds", Icon::Cloud),
    ("weather", Icon::Cloud),
    ("flat", Icon::Picture),
    ("figure", Icon::Person),
    ("among", Icon::Tiles),
    ("parallax", Icon::Picture),
    ("grain", Icon::Picture),
    ("sprite", Icon::Picture),
    ("tilemap", Icon::Tiles),
    ("shape", Icon::Rectangle),
    ("flipbook", Icon::Film),
    ("video", Icon::Film),
    ("sound", Icon::Sound),
    ("music", Icon::Sound),
    ("talkover", Icon::Sound),
    ("layer", Icon::Sound),
    ("meter", Icon::Sound),
    ("engine", Icon::Sound),
    ("storm", Icon::Sound),
    ("gives_way", Icon::Sound),
    ("treats", Icon::Sound),
    ("ears", Icon::Sound),
    ("ring", Icon::Sound),
    ("script", Icon::Script),
    ("person", Icon::Person),
    ("walker", Icon::Person),
    ("trails", Icon::Camera),
    ("carried", Icon::Camera),
    ("pans", Icon::Camera),
    ("heads", Icon::Turn),
    ("outline", Icon::Rectangle),
    ("block", Icon::Block),
    ("solid", Icon::Solid),
    ("body", Icon::Body),
    ("hinge", Icon::Joint),
    ("rail", Icon::Joint),
    ("socket", Icon::Joint),
    ("weld", Icon::Joint),
    ("rope", Icon::Joint),
    ("spring", Icon::Joint),
    ("vehicle", Icon::Body),
    ("wheel", Icon::Turn),
    ("boat", Icon::Water),
    ("screw", Icon::Turn),
    ("rudder", Icon::Turn),
    ("seat", Icon::Person),
    ("cloth", Icon::Wind),
    ("soft", Icon::Body),
    ("pin", Icon::Joint),
    ("breaks", Icon::Tiles),
    ("shard", Icon::Tiles),
    ("ragdoll", Icon::Person),
    ("bone", Icon::Joint),
    ("navigates", Icon::Move),
    ("crossing", Icon::Joint),
    ("footing", Icon::Terrain),
    ("mind", Icon::Mind),
    ("intent", Icon::States),
    ("turn", Icon::States),
    ("panel", Icon::Panel),
    ("words", Icon::Words),
    ("label", Icon::Words),
    ("button", Icon::Button),
    ("picture", Icon::Picture),
    ("eye", Icon::Camera),
    ("tick", Icon::Check),
    ("choice", Icon::List),
    ("option", Icon::Check),
    ("aside", Icon::Panel),
    ("drags", Icon::Move),
    ("takes", Icon::Place),
    ("pointer", Icon::Move),
    ("slider", Icon::Adjust),
    ("bar", Icon::Adjust),
    ("field", Icon::Field),
    ("scrolls", Icon::Panel),
    ("follows", Icon::Script),
    ("style", Icon::Paint),
    ("wears", Icon::Paint),
    ("motion", Icon::Motion),
    ("over", Icon::Motion),
    ("gait", Icon::Motion),
    ("reach", Icon::Motion),
    ("landing", Icon::Motion),
    ("foot", Icon::Motion),
    ("swing", Icon::Motion),
    ("morph", Icon::Motion),
    ("lips", Icon::Words),
    ("grip", Icon::Motion),
    ("mark", Icon::Motion),
    ("gaze", Icon::Marks),
    ("repertoire", Icon::Motion),
    ("space", Icon::States),
    ("state", Icon::States),
    ("way", Icon::States),
    ("value", Icon::States),
    ("cutscene", Icon::Timeline),
    ("shot", Icon::Camera),
    ("dolly", Icon::Dolly),
    ("point", Icon::Dolly),
    ("act", Icon::Motion),
    ("cue", Icon::Sound),
    ("line", Icon::Words),
    ("prompt", Icon::Messages),
    ("story", Icon::Talk),
    ("lane", Icon::Key),
    ("sets", Icon::List),
];

macro_rules! icons {
    ($($name:ident,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($name,)*
        }

        #[cfg(test)]
        const ALL: &[Icon] = &[$(Icon::$name,)*];
    };
}

icons! {
    Folder,
    Scene,
    Model,
    Solid,
    Block,
    Ramp,
    Stairs,
    Doorway,
    Window,
    Rooms,
    Ball,
    Sound,
    Script,
    Camera,
    Lamp,
    Person,
    Entity,
    Panel,
    Button,
    Words,
    Font,
    Picture,
    Terrain,
    Water,
    Search,
    Add,
    Remove,
    More,
    Check,
    Play,
    Stop,
    Pause,
    Refresh,
    Select,
    Move,
    Turn,
    Scale,
    Marks,
    Raise,
    Lower,
    Smooth,
    Flatten,
    Level,
    Terrace,
    Roughen,
    Wear,
    Slope,
    Stamp,
    Paint,
    Unpaint,
    Pierce,
    Mend,
    Open,
    Closed,
    Minimize,
    Maximize,
    Restore,
    Close,
    Place,
    Part,
    Sun,
    Cloud,
    Fog,
    Fire,
    Wind,
    Plant,
    Region,
    Spot,
    Tiles,
    Film,
    Body,
    Joint,
    Adjust,
    Field,
    States,
    Motion,
    Pose,
    Flag,
    Mind,
    Messages,
    Talk,
    Notice,
    Warning,
    Failure,
    Gauge,
    Lanes,
    Timeline,
    Dolly,
    Key,
    Pack,
    Fetch,
    Branch,
    Locked,
    Unseen,
    Hierarchy,
    Grid,
    OneView,
    TwoViews,
    FourViews,
    List,
    Edit,
    Rectangle,
    Bucket,
    Pick,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Delete,
    NextLine,
    StepBack,
    StepOn,
    LastThatHappened,
    NextThatHappened,
    Return,
    IntoTheCall,
    OutOfTheCall,
    TurnLeft,
    TurnRight,
    Mirror,
    Hammer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Line(&'static [[i8; 2]]),
    Loop(&'static [[i8; 2]]),
    Solid(&'static [[i8; 2]]),
    Ring([i8; 2], i8),
    Arc([i8; 2], i8, [i16; 2]),
    Frame([i8; 2], [i8; 2], i8),
}

struct Pen {
    centre: Pos2,
    pixels_a_point: f32,
    times: f32,
    across: f32,
    colour: Color32,
}

impl Pen {
    fn times(pixels_a_point: f32, centre: Pos2, colour: Color32, times: u8) -> Self {
        let times = f32::from(times.max(1));
        let grown = 1.0 + (times - 1.0) * PEN_GROWS_BY_A_TIME;

        Self {
            centre,
            pixels_a_point,
            times,
            across: (PEN * grown * pixels_a_point).round().max(1.0),
            colour,
        }
    }

    fn stroke(&self) -> Stroke {
        Stroke::new(self.across / self.pixels_a_point, self.colour)
    }

    fn falls_between_pixels(&self) -> bool {
        self.across % 2.0 == 0.0
    }

    fn on_a_line(&self, at: f32) -> f32 {
        let pixels = at * self.pixels_a_point;
        let snapped = if self.falls_between_pixels() {
            pixels.round()
        } else {
            pixels.floor() + 0.5
        };

        snapped / self.pixels_a_point
    }

    fn on_an_edge(&self, at: f32) -> f32 {
        (at * self.pixels_a_point).round() / self.pixels_a_point
    }

    fn drawn(&self, [x, y]: [i8; 2]) -> Vec2 {
        Vec2::new(f32::from(x), f32::from(y)) / HALVES_A_POINT * self.times
    }

    fn inked(&self, at: [i8; 2]) -> Pos2 {
        let at = self.centre + self.drawn(at) + Vec2::splat(0.5);

        pos2(self.on_a_line(at.x), self.on_a_line(at.y))
    }

    fn filled(&self, at: [i8; 2]) -> Pos2 {
        let at = self.centre + self.drawn(at);

        pos2(self.on_an_edge(at.x), self.on_an_edge(at.y))
    }

    fn reach(&self, halves: i8) -> f32 {
        let pixels = f32::from(halves) / HALVES_A_POINT * self.times * self.pixels_a_point;

        pixels.round().max(1.0) / self.pixels_a_point
    }

    fn steps_round(&self, radius: f32, degrees: f32) -> u16 {
        let within = PIXELS_OFF_A_ROUND / (radius * self.pixels_a_point);
        let a_step = 2.0 * (1.0 - within.min(1.0)).acos();

        (degrees.to_radians() / a_step).ceil().max(1.0) as u16
    }

    fn draws(&self, painter: &Painter, mark: Mark) {
        let inked = |points: &[[i8; 2]]| points.iter().map(|at| self.inked(*at)).collect();

        match mark {
            Mark::Line(points) => {
                painter.add(Shape::line(inked(points), self.stroke()));
            }

            Mark::Loop(points) => {
                painter.add(Shape::closed_line(inked(points), self.stroke()));
            }

            Mark::Solid(points) => {
                painter.add(Shape::convex_polygon(
                    points.iter().map(|at| self.filled(*at)).collect(),
                    self.colour,
                    Stroke::NONE,
                ));
            }

            Mark::Ring(middle, radius) => {
                let (middle, radius) = (self.inked(middle), self.reach(radius));
                let steps = self.steps_round(radius, 360.0).next_multiple_of(4);
                let turns = Rot2::from_angle(TAU / f32::from(steps));
                let mut reaches = vec2(radius, 0.0);

                let around = (0..steps).map(|_| {
                    let at = middle + reaches;

                    reaches = turns * reaches;
                    at
                });

                painter.add(Shape::closed_line(around.collect(), self.stroke()));
            }

            Mark::Arc(middle, radius, [from, to]) => {
                let (middle, radius) = (self.inked(middle), self.reach(radius));
                let (from, to) = (f32::from(from), f32::from(to));

                let steps = self.steps_round(radius, (to - from).abs());
                let turns = Rot2::from_angle((to - from).to_radians() / f32::from(steps));
                let mut reaches = Vec2::angled(from.to_radians()) * radius;

                let along = (0..=steps).map(|_| {
                    let at = middle + reaches;

                    reaches = turns * reaches;
                    at
                });

                painter.add(Shape::line(along.collect(), self.stroke()));
            }

            Mark::Frame(one, other, round) => {
                painter.rect_stroke(
                    Rect::from_two_pos(self.inked(one), self.inked(other)),
                    f32::from(round) / HALVES_A_POINT * self.times,
                    self.stroke(),
                    StrokeKind::Middle,
                );
            }
        }
    }
}

impl Icon {
    pub fn atom(self) -> Atom<'static> {
        Atom::paint(Vec2::splat(look::ICON), move |ui, args| {
            self.paint(ui.painter(), args.rect.center(), args.fallback_text_color);
        })
    }

    pub fn toned(self, colour: Color32) -> Atom<'static> {
        Atom::paint(Vec2::splat(look::ICON), move |ui, args| {
            self.paint(ui.painter(), args.rect.center(), colour);
        })
    }

    pub fn of_part(name: &str) -> Self {
        PARTS
            .into_iter()
            .find(|(part, _)| *part == name)
            .map_or(Self::Part, |(_, icon)| icon)
    }

    pub fn paint(self, painter: &Painter, centre: Pos2, colour: Color32) {
        self.paint_times(painter, centre, colour, 1);
    }

    pub fn paint_times(self, painter: &Painter, centre: Pos2, colour: Color32, times: u8) {
        let pen = Pen::times(painter.pixels_per_point(), centre, colour, times);

        for mark in self.marks() {
            pen.draws(painter, *mark);
        }
    }

    const fn marks(self) -> &'static [Mark] {
        use Mark::{Arc, Frame, Line, Loop, Ring, Solid};

        match self {
            Self::Folder => &[Loop(&[
                [-12, -10],
                [-4, -10],
                [0, -6],
                [12, -6],
                [12, 10],
                [-12, 10],
            ])],
            Self::Scene => &[
                Ring([0, 0], 12),
                Line(&[[-12, 0], [12, 0]]),
                Arc([-14, 0], 19, [-39, 39]),
                Arc([14, 0], 19, [141, 219]),
            ],
            Self::Model => &[
                Loop(&[[0, -12], [10, -6], [10, 6], [0, 12], [-10, 6], [-10, -6]]),
                Line(&[[-10, -6], [0, 0], [10, -6]]),
                Line(&[[0, 0], [0, 12]]),
            ],
            Self::Solid => &[
                Frame([-10, -10], [10, 10], 3),
                Line(&[[-10, 2], [2, -10]]),
                Line(&[[-2, 10], [10, -2]]),
                Line(&[[-10, 10], [10, -10]]),
            ],
            Self::Block => &[
                Loop(&[[0, -12], [12, -6], [12, 6], [0, 12], [-12, 6], [-12, -6]]),
                Line(&[[-12, -6], [0, 0], [12, -6]]),
                Line(&[[0, 0], [0, 12]]),
            ],
            Self::Ramp => &[Loop(&[[-12, 8], [12, 8], [12, -8]])],
            Self::Stairs => &[Line(&[
                [-12, 10],
                [-12, 4],
                [-4, 4],
                [-4, -4],
                [4, -4],
                [4, -10],
                [12, -10],
                [12, 10],
                [-12, 10],
            ])],
            Self::Doorway => &[
                Line(&[[-12, 12], [-12, -12], [12, -12], [12, 12]]),
                Line(&[[-6, 12], [-6, -4], [6, -4], [6, 12]]),
            ],
            Self::Window => &[Frame([-12, -12], [12, 12], 0), Frame([-6, -6], [6, 4], 0)],
            Self::Rooms => &[
                Line(&[
                    [-4, 12],
                    [-12, 12],
                    [-12, -12],
                    [12, -12],
                    [12, 12],
                    [4, 12],
                ]),
                Line(&[[0, -12], [0, -2]]),
                Line(&[[0, 4], [12, 4]]),
            ],
            Self::Ball => &[Ring([0, 0], 12), Arc([0, 0], 6, [180, 270])],
            Self::Sound => &[
                Loop(&[[-12, -4], [-6, -4], [0, -10], [0, 10], [-6, 4], [-12, 4]]),
                Arc([0, 0], 6, [-50, 50]),
                Arc([0, 0], 12, [-50, 50]),
            ],
            Self::Script => &[
                Line(&[[-4, -8], [-12, 0], [-4, 8]]),
                Line(&[[4, -8], [12, 0], [4, 8]]),
            ],
            Self::Camera => &[
                Frame([-12, -8], [4, 8], 3),
                Loop(&[[4, -2], [12, -8], [12, 8], [4, 2]]),
            ],
            Self::Lamp => &[
                Ring([0, -4], 8),
                Line(&[[-4, 8], [4, 8]]),
                Line(&[[-2, 12], [2, 12]]),
            ],
            Self::Person => &[Ring([0, -6], 4), Arc([0, 12], 10, [180, 360])],
            Self::Entity => &[Ring([0, 0], 6)],
            Self::Panel => &[Frame([-12, -10], [12, 10], 3), Line(&[[-12, -4], [12, -4]])],
            Self::Button => &[Frame([-12, -6], [12, 6], 6), Line(&[[-6, 0], [6, 0]])],
            Self::Words => &[
                Line(&[[-10, -6], [-10, -10], [10, -10], [10, -6]]),
                Line(&[[0, -10], [0, 10]]),
                Line(&[[-4, 10], [4, 10]]),
            ],
            Self::Font => &[
                Line(&[[-10, 10], [0, -10], [10, 10]]),
                Line(&[[-6, 4], [6, 4]]),
            ],
            Self::Picture => &[
                Frame([-12, -10], [12, 10], 3),
                Line(&[[-12, 6], [-4, -2], [2, 4], [6, 0], [12, 6]]),
                Solid(&[[4, -6], [8, -6], [8, -2], [4, -2]]),
            ],
            Self::Terrain => &[
                Line(&[[-12, 10], [-4, -6], [2, 4], [6, -2], [12, 10]]),
                Line(&[[-12, 10], [12, 10]]),
            ],
            Self::Water => &[
                Line(&[[-12, -6], [-6, -10], [0, -6], [6, -10], [12, -6]]),
                Line(&[[-12, 2], [-6, -2], [0, 2], [6, -2], [12, 2]]),
                Line(&[[-12, 10], [-6, 6], [0, 10], [6, 6], [12, 10]]),
            ],
            Self::Search => &[Ring([-2, -2], 8), Line(&[[4, 4], [12, 12]])],
            Self::Add => &[Line(&[[0, -10], [0, 10]]), Line(&[[-10, 0], [10, 0]])],
            Self::Remove => &[Line(&[[-8, -8], [8, 8]]), Line(&[[-8, 8], [8, -8]])],
            Self::More => &[
                Solid(&[[-12, -2], [-8, -2], [-8, 2], [-12, 2]]),
                Solid(&[[-2, -2], [2, -2], [2, 2], [-2, 2]]),
                Solid(&[[8, -2], [12, -2], [12, 2], [8, 2]]),
            ],
            Self::Check => &[Line(&[[-8, 0], [-2, 6], [10, -6]])],
            Self::Play => &[Solid(&[[-6, -10], [10, 0], [-6, 10]])],
            Self::Stop => &[Solid(&[[-8, -8], [8, -8], [8, 8], [-8, 8]])],
            Self::Pause => &[
                Solid(&[[-8, -10], [-2, -10], [-2, 10], [-8, 10]]),
                Solid(&[[2, -10], [8, -10], [8, 10], [2, 10]]),
            ],
            Self::StepBack => &[
                Solid(&[[8, -10], [-6, 0], [8, 10]]),
                Line(&[[-10, -10], [-10, 10]]),
            ],
            Self::StepOn => &[
                Solid(&[[-8, -10], [6, 0], [-8, 10]]),
                Line(&[[10, -10], [10, 10]]),
            ],
            Self::LastThatHappened => &[
                Line(&[[-2, -8], [-10, 0], [-2, 8]]),
                Line(&[[-10, 0], [2, 0]]),
                Ring([8, 0], 4),
            ],
            Self::NextThatHappened => &[
                Line(&[[2, -8], [10, 0], [2, 8]]),
                Line(&[[10, 0], [-2, 0]]),
                Ring([-8, 0], 4),
            ],
            Self::Return => &[
                Line(&[[-10, 0], [6, 0]]),
                Line(&[[-2, -8], [6, 0], [-2, 8]]),
                Line(&[[12, -10], [12, 10]]),
            ],
            Self::NextLine => &[
                Line(&[[-12, -4], [-8, -8], [0, -10], [8, -8], [12, -2]]),
                Line(&[[4, -2], [12, -2], [12, -10]]),
                Ring([0, 8], 4),
            ],
            Self::IntoTheCall => &[
                Line(&[[0, -12], [0, 0]]),
                Line(&[[-6, -6], [0, 0], [6, -6]]),
                Ring([0, 8], 4),
            ],
            Self::OutOfTheCall => &[
                Line(&[[0, -12], [0, 0]]),
                Line(&[[-6, -6], [0, -12], [6, -6]]),
                Ring([0, 8], 4),
            ],
            Self::Refresh => &[
                Arc([0, 0], 10, [40, 338]),
                Line(&[[10, -12], [10, -4], [2, -4]]),
            ],
            Self::Select => &[Loop(&[
                [-8, -12],
                [-8, 10],
                [-2, 4],
                [2, 12],
                [6, 10],
                [2, 2],
                [10, 2],
            ])],
            Self::Move => &[
                Line(&[[0, -12], [0, 12]]),
                Line(&[[-12, 0], [12, 0]]),
                Line(&[[-4, -8], [0, -12], [4, -8]]),
                Line(&[[-4, 8], [0, 12], [4, 8]]),
                Line(&[[-8, -4], [-12, 0], [-8, 4]]),
                Line(&[[8, -4], [12, 0], [8, 4]]),
            ],
            Self::Turn => &[
                Arc([0, 0], 10, [202, 500]),
                Line(&[[-10, -12], [-10, -4], [-2, -4]]),
                Solid(&[[-2, -2], [4, -2], [4, 4], [-2, 4]]),
            ],
            Self::Scale => &[
                Frame([-12, 2], [-2, 12], 2),
                Line(&[[0, 0], [12, -12]]),
                Line(&[[4, -12], [12, -12], [12, -4]]),
            ],
            Self::Marks => &[
                Loop(&[
                    [-14, 0],
                    [-8, -6],
                    [0, -8],
                    [8, -6],
                    [14, 0],
                    [8, 6],
                    [0, 8],
                    [-8, 6],
                ]),
                Ring([0, 0], 4),
            ],
            Self::Raise => &[
                Line(&[[-12, 12], [-6, 10], [0, 4], [6, 10], [12, 12]]),
                Line(&[[0, -12], [0, -2]]),
                Line(&[[-4, -8], [0, -12], [4, -8]]),
            ],
            Self::Lower => &[
                Line(&[[-12, 2], [-6, 4], [0, 12], [6, 4], [12, 2]]),
                Line(&[[0, -12], [0, -2]]),
                Line(&[[-4, -6], [0, -2], [4, -6]]),
            ],
            Self::Smooth => &[
                Line(&[[-12, -4], [-6, -10], [0, -4], [6, -10], [12, -4]]),
                Line(&[[-12, 8], [-6, 6], [0, 8], [6, 6], [12, 8]]),
            ],
            Self::Flatten => &[
                Line(&[[-12, 8], [12, 8]]),
                Line(&[[0, -12], [0, 0]]),
                Line(&[[-6, -6], [0, 0], [6, -6]]),
            ],
            Self::Level => &[
                Line(&[[-12, -2], [12, -2]]),
                Line(&[[-12, -2], [-12, 4]]),
                Line(&[[12, -2], [12, 4]]),
                Line(&[[0, -2], [0, 12]]),
                Line(&[[-6, -10], [6, -10]]),
            ],
            Self::Terrace => &[Line(&[
                [-12, 10],
                [-6, 10],
                [-6, 2],
                [2, 2],
                [2, -6],
                [12, -6],
            ])],
            Self::Roughen => &[Line(&[
                [-12, 6],
                [-8, -6],
                [-4, 4],
                [0, -10],
                [4, 6],
                [8, -4],
                [12, 10],
            ])],
            Self::Wear => &[
                Line(&[[-12, 12], [-4, -8], [0, -2], [12, 12]]),
                Line(&[[6, -12], [4, -6]]),
                Line(&[[12, -8], [10, -2]]),
            ],
            Self::Slope => &[Loop(&[[-12, 10], [12, -10], [12, 10]])],
            Self::Stamp => &[
                Line(&[[-10, 12], [10, 12]]),
                Loop(&[[-10, 4], [10, 4], [10, 8], [-10, 8]]),
                Line(&[[-4, 4], [-4, -8], [4, -8], [4, 4]]),
            ],
            Self::Paint => &[
                Line(&[[12, -12], [0, 0]]),
                Loop(&[[0, 0], [-8, 2], [-12, 12], [-2, 8]]),
            ],
            Self::Unpaint => &[
                Loop(&[[-12, 4], [2, -10], [12, 0], [0, 12], [-6, 12]]),
                Line(&[[-4, -4], [6, 6]]),
            ],
            Self::Pierce => &[
                Line(&[[-12, -6], [-6, -6], [-6, 6]]),
                Line(&[[12, -6], [6, -6], [6, 6]]),
            ],
            Self::Mend => &[
                Line(&[[-12, -6], [12, -6]]),
                Line(&[[-6, 0], [-6, 6]]),
                Line(&[[6, 0], [6, 6]]),
            ],
            Self::Open => &[Line(&[[-6, -2], [0, 4], [6, -2]])],
            Self::Closed => &[Line(&[[-2, -6], [4, 0], [-2, 6]])],
            Self::Minimize => &[Line(&MINIMIZES)],
            Self::Maximize => &[Frame(MAXIMIZES[0], MAXIMIZES[1], 0)],
            Self::Restore => &[Frame(RESTORES[0], RESTORES[1], 0), Line(&RESTORES_OVER)],
            Self::Close => &[Line(&CLOSES[0]), Line(&CLOSES[1])],
            Self::Place => &[
                Ring([0, 0], 6),
                Line(&[[0, -12], [0, -8]]),
                Line(&[[0, 8], [0, 12]]),
                Line(&[[-12, 0], [-8, 0]]),
                Line(&[[8, 0], [12, 0]]),
            ],
            Self::Part => &[Loop(&[[0, -10], [10, 0], [0, 10], [-10, 0]])],
            Self::Sun => &[
                Ring([0, 0], 4),
                Line(&[[0, -12], [0, -8]]),
                Line(&[[0, 8], [0, 12]]),
                Line(&[[-12, 0], [-8, 0]]),
                Line(&[[8, 0], [12, 0]]),
                Line(&[[-9, -9], [-6, -6]]),
                Line(&[[9, -9], [6, -6]]),
                Line(&[[-9, 9], [-6, 6]]),
                Line(&[[9, 9], [6, 6]]),
            ],
            Self::Cloud => &[
                Line(&[[-6, 8], [8, 8]]),
                Arc([-6, 2], 6, [90, 272]),
                Arc([2, -2], 8, [194, 377]),
                Arc([8, 4], 4, [-66, 90]),
            ],
            Self::Fog => &[
                Line(&[[-12, -6], [8, -6]]),
                Line(&[[-8, 0], [12, 0]]),
                Line(&[[-12, 6], [8, 6]]),
            ],
            Self::Fire => &[
                Loop(&[
                    [0, -12],
                    [4, -4],
                    [8, 0],
                    [8, 6],
                    [4, 12],
                    [-4, 12],
                    [-8, 6],
                    [-8, 0],
                    [-4, -4],
                ]),
                Line(&[[-2, 12], [-2, 6], [2, 2]]),
            ],
            Self::Wind => &[
                Line(&[[-12, -2], [8, -2]]),
                Arc([8, -6], 4, [-150, 90]),
                Line(&[[-12, 4], [4, 4]]),
                Arc([4, 8], 4, [-90, 150]),
            ],
            Self::Plant => &[
                Line(&[[0, 12], [0, -2]]),
                Loop(&[[0, 4], [-6, 2], [-10, -4], [-4, -2]]),
                Loop(&[[0, -2], [2, -8], [10, -12], [8, -4]]),
            ],
            Self::OneView => &[Frame([-12, -10], [12, 10], 3)],
            Self::TwoViews => &[Frame([-12, -10], [12, 10], 3), Line(&[[0, -10], [0, 10]])],
            Self::FourViews => &[
                Frame([-12, -10], [12, 10], 3),
                Line(&[[0, -10], [0, 10]]),
                Line(&[[-12, 0], [12, 0]]),
            ],
            Self::Region => &[
                Line(&[[-12, -6], [-12, -12], [-6, -12]]),
                Line(&[[6, -12], [12, -12], [12, -6]]),
                Line(&[[12, 6], [12, 12], [6, 12]]),
                Line(&[[-6, 12], [-12, 12], [-12, 6]]),
            ],
            Self::Spot => &[
                Loop(&[[-4, -12], [4, -12], [6, -4], [-6, -4]]),
                Line(&[[-8, 2], [-12, 10]]),
                Line(&[[0, 2], [0, 12]]),
                Line(&[[8, 2], [12, 10]]),
            ],
            Self::Tiles => &[
                Frame([-12, -12], [12, 12], 2),
                Line(&[[0, -12], [0, 12]]),
                Line(&[[-12, 0], [12, 0]]),
            ],
            Self::Film => &[
                Frame([-12, -10], [12, 10], 3),
                Solid(&[[-4, -6], [6, 0], [-4, 6]]),
            ],
            Self::Body => &[
                Ring([2, 0], 8),
                Line(&[[-12, -4], [-8, -4]]),
                Line(&[[-12, 4], [-8, 4]]),
            ],
            Self::Joint => &[
                Ring([-6, 6], 4),
                Ring([6, -6], 4),
                Line(&[[-3, 3], [3, -3]]),
            ],
            Self::Adjust => &[
                Line(&[[-12, -8], [12, -8]]),
                Line(&[[-12, 0], [12, 0]]),
                Line(&[[-12, 8], [12, 8]]),
                Solid(&[[-8, -10], [-4, -10], [-4, -6], [-8, -6]]),
                Solid(&[[2, -2], [6, -2], [6, 2], [2, 2]]),
                Solid(&[[-4, 6], [0, 6], [0, 10], [-4, 10]]),
            ],
            Self::Field => &[Frame([-12, -6], [12, 6], 2), Line(&[[-6, -2], [-6, 2]])],
            Self::States => &[
                Frame([-12, -12], [-2, -4], 2),
                Frame([2, 4], [12, 12], 2),
                Line(&[[-6, -4], [-6, 8], [2, 8]]),
            ],
            Self::Motion => &[
                Line(&[[-12, 10], [-4, -2], [4, 2], [12, -10]]),
                Solid(&[[-4, -6], [0, -2], [-4, 2], [-8, -2]]),
                Solid(&[[4, -2], [8, 2], [4, 6], [0, 2]]),
            ],
            Self::Pose => &[
                Ring([-6, -8], 4),
                Line(&[[-3, -5], [6, 2], [-6, 12]]),
                Solid(&[[6, -2], [10, 2], [6, 6], [2, 2]]),
            ],
            Self::Flag => &[
                Line(&[[-6, 12], [-6, -12]]),
                Solid(&[[-6, -12], [8, -6], [-6, 0]]),
            ],
            Self::Mind => &[
                Loop(&[
                    [-2, -12],
                    [4, -10],
                    [8, -6],
                    [8, -2],
                    [12, 2],
                    [8, 4],
                    [8, 8],
                    [2, 8],
                    [2, 12],
                    [-8, 12],
                    [-8, 6],
                    [-12, 0],
                    [-12, -4],
                    [-8, -10],
                ]),
                Ring([-2, -2], 4),
            ],
            Self::Notice => &[
                Ring([0, 0], 10),
                Line(&[[0, -2], [0, 6]]),
                Line(&[[0, -6], [0, -5]]),
            ],
            Self::Warning => &[
                Loop(&[[0, -10], [12, 10], [-12, 10]]),
                Line(&[[0, -2], [0, 4]]),
                Line(&[[0, 6], [0, 7]]),
            ],
            Self::Failure => &[
                Ring([0, 0], 10),
                Line(&[[-4, -4], [4, 4]]),
                Line(&[[-4, 4], [4, -4]]),
            ],
            Self::Messages => &[Loop(&[
                [-12, -10],
                [12, -10],
                [12, 6],
                [-2, 6],
                [-8, 12],
                [-8, 6],
                [-12, 6],
            ])],
            Self::Talk => &[
                Loop(&[
                    [-12, -10],
                    [12, -10],
                    [12, 6],
                    [-2, 6],
                    [-8, 12],
                    [-8, 6],
                    [-12, 6],
                ]),
                Line(&[[-6, -6], [6, -6]]),
                Line(&[[-6, 0], [2, 0]]),
            ],
            Self::Gauge => &[
                Arc([0, 6], 12, [180, 360]),
                Line(&[[-12, 6], [12, 6]]),
                Line(&[[0, 6], [6, -2]]),
            ],
            Self::Lanes => &[
                Line(&[[-12, -8], [0, -8]]),
                Line(&[[-6, 0], [8, 0]]),
                Line(&[[2, 8], [12, 8]]),
            ],
            Self::Timeline => &[
                Line(&[[-12, -8], [-4, -8]]),
                Line(&[[4, 0], [12, 0]]),
                Line(&[[-12, 8], [-4, 8]]),
                Line(&[[0, -12], [0, 12]]),
            ],
            Self::Dolly => &[
                Ring([-8, 8], 4),
                Ring([8, -8], 4),
                Line(&[[-4, 8], [0, 8], [0, -8], [4, -8]]),
            ],
            Self::Key => &[Loop(&[[0, -8], [8, 0], [0, 8], [-8, 0]])],
            Self::Pack => &[
                Frame([-12, -4], [12, 10], 2),
                Line(&[[-12, -4], [-8, -10], [8, -10], [12, -4]]),
                Line(&[[-4, 2], [4, 2]]),
            ],
            Self::Fetch => &[
                Line(&[[0, -12], [0, 4]]),
                Line(&[[-6, -2], [0, 4], [6, -2]]),
                Line(&[[-10, 6], [-10, 12], [10, 12], [10, 6]]),
            ],
            Self::Locked => &[
                Frame([-8, -2], [8, 10], 2),
                Line(&[[-6, -2], [-6, -4]]),
                Line(&[[6, -2], [6, -4]]),
                Arc([0, -4], 6, [180, 360]),
            ],
            Self::Unseen => &[
                Loop(&[
                    [-14, 0],
                    [-8, -6],
                    [0, -8],
                    [8, -6],
                    [14, 0],
                    [8, 6],
                    [0, 8],
                    [-8, 6],
                ]),
                Ring([0, 0], 4),
                Line(&[[-12, 12], [12, -12]]),
            ],
            Self::Branch => &[
                Ring([-6, -8], 4),
                Ring([-6, 8], 4),
                Ring([6, -4], 4),
                Line(&[[-6, -4], [-6, 4]]),
                Line(&[[6, 0], [-2, 8]]),
            ],
            Self::Hierarchy => &[
                Line(&[[-12, -10], [4, -10]]),
                Line(&[[-8, -10], [-8, 8], [0, 8]]),
                Line(&[[-8, 0], [0, 0]]),
                Line(&[[4, 0], [12, 0]]),
                Line(&[[4, 8], [12, 8]]),
            ],
            Self::Grid => &[
                Frame([-12, -12], [-2, -2], 2),
                Frame([2, -12], [12, -2], 2),
                Frame([-12, 2], [-2, 12], 2),
                Frame([2, 2], [12, 12], 2),
            ],
            Self::Edit => &[
                Loop(&[[4, -10], [10, -4], [-6, 12], [-12, 12], [-12, 6]]),
                Line(&[[0, -6], [6, 0]]),
            ],
            Self::Rectangle => &[
                Frame([-12, -10], [12, 10], 0),
                Solid(&[[-6, -4], [6, -4], [6, 4], [-6, 4]]),
            ],
            Self::Bucket => &[
                Loop(&[[-12, -2], [-2, -12], [8, -2], [-2, 8]]),
                Line(&[[-7, -7], [-12, -12]]),
                Solid(&[[10, 4], [12, 8], [10, 12], [8, 8]]),
            ],
            Self::Pick => &[
                Line(&[[-12, 12], [-12, 8], [2, -6]]),
                Line(&[[-12, 12], [-8, 12], [6, -2]]),
                Ring([8, -8], 4),
            ],
            Self::TurnLeft => &[
                Arc([0, 0], 10, [200, 340]),
                Line(&[[-10, -10], [-10, -4], [-4, -4]]),
                Frame([-6, 2], [6, 12], 2),
            ],
            Self::TurnRight => &[
                Arc([0, 0], 10, [200, 340]),
                Line(&[[10, -10], [10, -4], [4, -4]]),
                Frame([-6, 2], [6, 12], 2),
            ],
            Self::Hammer => &[
                Loop(&[[-10, -12], [6, -12], [12, -6], [12, -2], [-10, -2]]),
                Line(&[[-2, -2], [-2, 12]]),
            ],
            Self::Mirror => &[
                Line(&[[0, -12], [0, 12]]),
                Loop(&[[-12, 8], [-4, -8], [-4, 8]]),
                Solid(&[[4, -8], [12, 8], [4, 8]]),
            ],
            Self::Undo => &[
                Line(&[[-6, -10], [-12, -4], [-6, 2]]),
                Line(&[[-12, -4], [4, -4]]),
                Arc([4, 2], 6, [-90, 90]),
                Line(&[[4, 8], [-4, 8]]),
            ],
            Self::Redo => &[
                Line(&[[6, -10], [12, -4], [6, 2]]),
                Line(&[[12, -4], [-4, -4]]),
                Arc([-4, 2], 6, [90, 270]),
                Line(&[[-4, 8], [4, 8]]),
            ],
            Self::Copy => &[
                Frame([-4, -4], [12, 12], 3),
                Line(&[[-8, 4], [-12, 4], [-12, -12], [4, -12], [4, -8]]),
            ],
            Self::Duplicate => &[
                Frame([-12, -12], [4, 4], 3),
                Line(&[[8, -4], [12, -4], [12, 12], [-4, 12], [-4, 8]]),
                Line(&[[-4, -8], [-4, 0]]),
                Line(&[[-8, -4], [0, -4]]),
            ],
            Self::Cut => &[
                Ring([-6, 8], 4),
                Ring([6, 8], 4),
                Line(&[[-4, 4], [6, -12]]),
                Line(&[[4, 4], [-6, -12]]),
            ],
            Self::Paste => &[
                Frame([-10, -10], [10, 12], 3),
                Solid(&[[-4, -12], [4, -12], [4, -8], [-4, -8]]),
            ],
            Self::Delete => &[
                Line(&[[-10, -8], [10, -8]]),
                Line(&[[-8, -8], [-6, 12], [6, 12], [8, -8]]),
                Line(&[[-4, -8], [-4, -12], [4, -12], [4, -8]]),
            ],
            Self::List => &[
                Line(&[[-12, -8], [-8, -8]]),
                Line(&[[-4, -8], [12, -8]]),
                Line(&[[-12, 0], [-8, 0]]),
                Line(&[[-4, 0], [12, 0]]),
                Line(&[[-12, 8], [-8, 8]]),
                Line(&[[-4, 8], [12, 8]]),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Color32, Context, FontId, RawInput, pos2};
    use laurus_runtime::Game;

    use super::{ALL, Icon, Mark, PARTS, Pen};
    use crate::look;

    const WRITTEN_BESIDE_ICONS: [&str; 5] = ["×", "°", "²", "…", "·"];
    const SCALES: [f32; 6] = [0.85, 1.0, 1.25, 1.5, 2.0, 3.0];
    const TIMES: [u8; 4] = [1, 2, 3, 4];
    const HALF_A_BOX: i16 = 14;
    const OFF_THE_MIDDLE: i16 = 2;

    fn reached(mark: Mark) -> Vec<[i16; 2]> {
        let wide = |[x, y]: [i8; 2]| [i16::from(x), i16::from(y)];

        match mark {
            Mark::Line(points) | Mark::Loop(points) | Mark::Solid(points) => {
                points.iter().copied().map(wide).collect()
            }

            Mark::Ring(middle, radius) => {
                let ([x, y], radius) = (wide(middle), i16::from(radius));

                vec![[x - radius, y - radius], [x + radius, y + radius]]
            }

            Mark::Arc(middle, radius, [from, to]) => {
                let ([x, y], radius) = (wide(middle), f32::from(radius));

                (from..=to)
                    .map(|turned| {
                        let (down, across) = f32::from(turned).to_radians().sin_cos();

                        [
                            x + (across * radius).round() as i16,
                            y + (down * radius).round() as i16,
                        ]
                    })
                    .collect()
            }

            Mark::Frame(one, other, _) => vec![wide(one), wide(other)],
        }
    }

    fn bounds(icon: Icon) -> [[i16; 2]; 2] {
        let reached = icon
            .marks()
            .iter()
            .flat_map(|mark| reached(*mark))
            .collect::<Vec<_>>();
        let along = |axis: usize| {
            let values = reached.iter().map(move |at| at[axis]);

            [values.clone().min().unwrap(), values.max().unwrap()]
        };

        [along(0), along(1)]
    }

    fn off_whole_points(mark: Mark) -> bool {
        let is_whole = |value: i8| value % 2 == 0;
        let all_whole = |points: &[[i8; 2]]| points.iter().flatten().all(|value| is_whole(*value));

        match mark {
            Mark::Line(points) | Mark::Loop(points) => {
                let closes =
                    matches!(mark, Mark::Loop(_)).then(|| [points[points.len() - 1], points[0]]);

                points
                    .windows(2)
                    .map(|pair| [pair[0], pair[1]])
                    .chain(closes)
                    .any(|[from, to]| {
                        (from[0] == to[0] && !is_whole(from[0]))
                            || (from[1] == to[1] && !is_whole(from[1]))
                    })
            }

            Mark::Solid(points) => !all_whole(points),
            Mark::Ring(middle, radius) => !all_whole(&[middle, [radius, 0]]),
            Mark::Frame(one, other, _) => !all_whole(&[one, other]),
            Mark::Arc(..) => false,
        }
    }

    #[test]
    fn every_icon_stays_inside_its_box_and_stands_in_the_middle_of_it() {
        for icon in ALL {
            let bounds = bounds(*icon);

            for [least, most] in bounds {
                assert!(least >= -HALF_A_BOX && most <= HALF_A_BOX, "{icon:?}");
                assert!((least + most).abs() <= 2 * OFF_THE_MIDDLE, "{icon:?}");
            }
        }

        assert!(
            ALL.iter()
                .all(|icon| bounds(*icon).iter().any(|[least, most]| most - least >= 12))
        );
    }

    #[test]
    fn what_an_icon_draws_along_an_axis_falls_on_whole_points() {
        let off = ALL
            .iter()
            .filter(|icon| icon.marks().iter().any(|mark| off_whole_points(*mark)))
            .collect::<Vec<_>>();

        assert!(off.is_empty(), "{off:?}");
        assert!(off_whole_points(Mark::Line(&[[1, 0], [1, 8]])));
        assert!(off_whole_points(Mark::Loop(&[[1, 0], [4, 4], [1, 3]])));
        assert!(off_whole_points(Mark::Ring([0, 0], 5)));
        assert!(!off_whole_points(Mark::Line(&[[1, 0], [3, 8]])));
    }

    #[test]
    fn no_two_icons_are_drawn_alike() {
        for (index, icon) in ALL.iter().enumerate() {
            assert!(!icon.marks().is_empty(), "{icon:?}");

            for other in &ALL[index + 1..] {
                assert_ne!(icon.marks(), other.marks(), "{icon:?} and {other:?}");
            }
        }
    }

    #[test]
    fn a_pen_is_whole_pixels_across_and_its_lines_cover_whole_pixels_at_every_scale() {
        for (scale, times) in SCALES
            .into_iter()
            .flat_map(|scale| TIMES.map(|times| (scale, times)))
        {
            for middle in [10.0, 10.5, 33.3] {
                let pen = Pen::times(scale, pos2(middle, middle), Color32::WHITE, times);

                let across = pen.stroke().width * scale;

                assert!((across - across.round()).abs() < 1e-4 && across.round() >= 1.0);

                for drawn in -14..=14 {
                    let edge = pen.inked([drawn, 0]).x * scale - across / 2.0;
                    let side = pen.filled([drawn, 0]).x * scale;

                    assert!(
                        (edge - edge.round()).abs() < 1e-3,
                        "{drawn} at {scale} {times}"
                    );
                    assert!(
                        (side - side.round()).abs() < 1e-3,
                        "{drawn} at {scale} {times}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_line_drawn_on_a_whole_point_is_where_it_was_drawn_at_scale_one_and_two() {
        for scale in [1.0, 2.0] {
            let pen = Pen::times(scale, pos2(8.0, 8.0), Color32::WHITE, 1);

            assert_eq!(pen.inked([-12, 12]), pos2(2.5, 14.5));
            assert_eq!(pen.filled([-12, 12]), pos2(2.0, 14.0));
        }
    }

    #[test]
    fn an_icon_drawn_larger_keeps_its_shape_and_a_bolder_pen() {
        let middle = pos2(40.0, 40.0);
        let once = Pen::times(1.0, middle, Color32::WHITE, 1);
        let thrice = Pen::times(1.0, middle, Color32::WHITE, 3);

        assert_eq!(
            thrice.filled([12, -8]) - middle,
            (once.filled([12, -8]) - middle) * 3.0
        );
        assert!(thrice.stroke().width > once.stroke().width);
        assert!(thrice.stroke().width < once.stroke().width * 3.0);
    }

    #[test]
    fn every_part_the_engine_declares_has_an_icon_of_its_kind() {
        let game = Game::default();
        let names = game
            .registry()
            .parts()
            .map(|part| part.name)
            .collect::<Vec<_>>();

        let plain = names
            .iter()
            .filter(|name| Icon::of_part(name) == Icon::Part)
            .collect::<Vec<_>>();
        let unknown = PARTS
            .iter()
            .filter(|(name, _)| !names.contains(name))
            .collect::<Vec<_>>();

        assert!(plain.is_empty(), "{plain:?}");
        assert!(unknown.is_empty(), "{unknown:?}");
        assert_eq!(Icon::of_part("a part of a game"), Icon::Part);
    }

    #[test]
    fn a_round_is_drawn_with_as_few_corners_as_keep_it_within_a_tenth_of_a_pixel() {
        let off = |scale: f32, radius: f32| {
            let pen = Pen::times(scale, pos2(0.0, 0.0), Color32::WHITE, 1);
            let steps = pen.steps_round(radius, 360.0);
            let half_a_step = std::f32::consts::PI / f32::from(steps);

            (steps, radius * scale * (1.0 - half_a_step.cos()))
        };

        for (scale, radius) in SCALES
            .into_iter()
            .flat_map(|scale| [1.0, 3.0, 6.0, 10.0].map(|radius| (scale, radius)))
        {
            let (steps, off) = off(scale, radius);

            assert!(off <= 0.1, "{off} of {radius} at {scale}");
            assert!(steps >= 3);
        }

        assert!(off(1.0, 6.0).0 < 20);
        assert!(off(3.0, 6.0).0 > off(1.0, 6.0).0);
    }

    #[test]
    fn the_fonts_have_every_glyph_that_is_written() {
        let context = Context::default();

        look::dressed(&context);

        let mut missing: Vec<&str> = Vec::new();

        let mut output = context.run_ui(RawInput::default(), |ui| {
            ui.fonts_mut(|fonts| {
                for family in [
                    FontId::proportional(look::BODY),
                    FontId::new(look::BODY, look::medium()),
                    FontId::new(look::HEADING, look::strong()),
                ] {
                    missing.extend(
                        WRITTEN_BESIDE_ICONS
                            .into_iter()
                            .filter(|glyph| !fonts.has_glyphs(&family, glyph)),
                    );
                }
            });
        });

        output.textures_delta.clear();

        assert!(missing.is_empty(), "{missing:?}");
    }
}
