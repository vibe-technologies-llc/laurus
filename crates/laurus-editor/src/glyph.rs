use egui::{
    Atom, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, epaint::CircleShape, pos2,
};

use crate::look;

const HALVES_A_POINT: f32 = 2.0;
const PEN: f32 = 1.1;
const DEGREES_A_STEP: f32 = 6.0;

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
    Sound,
    Script,
    Camera,
    Lamp,
    Person,
    Entity,
    Panel,
    Button,
    Words,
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
    Paint,
    Unpaint,
    Open,
    Closed,
    Minimize,
    Maximize,
    Restore,
    Close,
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
    across: f32,
    colour: Color32,
}

impl Pen {
    fn at(pixels_a_point: f32, centre: Pos2, colour: Color32) -> Self {
        Self {
            centre,
            pixels_a_point,
            across: (PEN * pixels_a_point).round().max(1.0),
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

    fn drawn([x, y]: [i8; 2]) -> Vec2 {
        Vec2::new(f32::from(x), f32::from(y)) / HALVES_A_POINT
    }

    fn inked(&self, at: [i8; 2]) -> Pos2 {
        let at = self.centre + Self::drawn(at) + Vec2::splat(0.5);

        pos2(self.on_a_line(at.x), self.on_a_line(at.y))
    }

    fn filled(&self, at: [i8; 2]) -> Pos2 {
        let at = self.centre + Self::drawn(at);

        pos2(self.on_an_edge(at.x), self.on_an_edge(at.y))
    }

    fn reach(&self, halves: i8) -> f32 {
        let pixels = f32::from(halves) / HALVES_A_POINT * self.pixels_a_point;

        pixels.round().max(1.0) / self.pixels_a_point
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
                painter.add(CircleShape::stroke(
                    self.inked(middle),
                    self.reach(radius),
                    self.stroke(),
                ));
            }

            Mark::Arc(middle, radius, [from, to]) => {
                let (middle, radius) = (self.inked(middle), self.reach(radius));
                let (from, to) = (f32::from(from), f32::from(to));

                let steps = ((to - from).abs() / DEGREES_A_STEP).ceil().max(1.0);
                let along = (0..=steps as u16).map(|step| {
                    let turned = from + (to - from) * f32::from(step) / steps;

                    middle + Vec2::angled(turned.to_radians()) * radius
                });

                painter.add(Shape::line(along.collect(), self.stroke()));
            }

            Mark::Frame(one, other, round) => {
                painter.rect_stroke(
                    Rect::from_two_pos(self.inked(one), self.inked(other)),
                    f32::from(round) / HALVES_A_POINT,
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

    pub fn paint(self, painter: &Painter, centre: Pos2, colour: Color32) {
        let pen = Pen::at(painter.pixels_per_point(), centre, colour);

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
            Self::Paint => &[
                Line(&[[12, -12], [0, 0]]),
                Loop(&[[0, 0], [-8, 2], [-12, 12], [-2, 8]]),
            ],
            Self::Unpaint => &[
                Loop(&[[-12, 4], [2, -10], [12, 0], [0, 12], [-6, 12]]),
                Line(&[[-4, -4], [6, 6]]),
            ],
            Self::Open => &[Line(&[[-6, -2], [0, 4], [6, -2]])],
            Self::Closed => &[Line(&[[-2, -6], [4, 0], [-2, 6]])],
            Self::Minimize => &[Line(&[[-6, 0], [6, 0]])],
            Self::Maximize => &[Frame([-6, -6], [6, 6], 0)],
            Self::Restore => &[
                Frame([-6, -2], [2, 6], 0),
                Line(&[[-2, -2], [-2, -6], [6, -6], [6, 2], [2, 2]]),
            ],
            Self::Close => &[Line(&[[-6, -6], [6, 6]]), Line(&[[-6, 6], [6, -6]])],
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Color32, Context, FontId, RawInput, pos2};

    use super::{ALL, Icon, Mark, Pen};
    use crate::look;

    const WRITTEN_BESIDE_ICONS: [&str; 5] = ["×", "°", "²", "…", "·"];
    const SCALES: [f32; 6] = [0.85, 1.0, 1.25, 1.5, 2.0, 3.0];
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
        for scale in SCALES {
            for middle in [10.0, 10.5, 33.3] {
                let pen = Pen::at(scale, pos2(middle, middle), Color32::WHITE);

                let across = pen.stroke().width * scale;

                assert!((across - across.round()).abs() < 1e-4 && across.round() >= 1.0);

                for drawn in -14..=14 {
                    let edge = pen.inked([drawn, 0]).x * scale - across / 2.0;
                    let side = pen.filled([drawn, 0]).x * scale;

                    assert!((edge - edge.round()).abs() < 1e-3, "{drawn} at {scale}");
                    assert!((side - side.round()).abs() < 1e-3, "{drawn} at {scale}");
                }
            }
        }
    }

    #[test]
    fn a_line_drawn_on_a_whole_point_is_where_it_was_drawn_at_scale_one_and_two() {
        for scale in [1.0, 2.0] {
            let pen = Pen::at(scale, pos2(8.0, 8.0), Color32::WHITE);

            assert_eq!(pen.inked([-12, 12]), pos2(2.5, 14.5));
            assert_eq!(pen.filled([-12, 12]), pos2(2.0, 14.0));
        }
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
