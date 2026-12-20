use egui::{Atom, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, vec2};

use crate::look;

macro_rules! glyphs {
    ($($name:ident = $glyph:literal;)*) => {
        $(pub const $name: &str = $glyph;)*

        #[cfg(test)]
        const ALL: &[&str] = &[$($glyph,)*];
    };
}

glyphs! {
    REMOVE = "×";
    PLAY = "▶";
    STOP = "■";
    PAUSE = "⏸";
    UNSAVED = "•";
    MORE = "…";
}

#[derive(Clone, Copy)]
pub enum Icon {
    Laurus,
    Tree,
    Viewport,
    Inspector,
    Folder,
    Messages,
    Costs,
    Graph,
    Scene,
    Model,
    Sound,
    Script,
    Camera,
    Lamp,
    Person,
    Entity,
    Panel,
    Words,
    Picture,
    Search,
    Add,
    Refresh,
    Select,
    Move,
    Turn,
    Scale,
    Marks,
    Shape,
    Raise,
    Lower,
    Smooth,
    Flatten,
    Paint,
    Unpaint,
    Open,
    Closed,
}

impl Icon {
    pub fn atom(self) -> Atom<'static> {
        Atom::paint(Vec2::splat(look::ICON), move |ui, args| {
            self.paint(ui.painter(), args.rect.center(), args.fallback_text_color);
        })
    }

    pub fn paint(self, painter: &Painter, centre: Pos2, colour: Color32) {
        let stroke = Stroke::new(look::PEN, colour);
        let at = |[x, y]: [i8; 2]| centre + vec2(f32::from(x), f32::from(y));

        let path = |points: &[[i8; 2]]| {
            painter.add(Shape::line(
                points.iter().copied().map(at).collect(),
                stroke,
            ));
        };
        let circle = |point, radius| {
            painter.circle_stroke(at(point), radius, stroke);
        };
        let outline = |a, b| {
            painter.rect_stroke(
                Rect::from_two_pos(at(a), at(b)),
                look::TIGHT,
                stroke,
                StrokeKind::Middle,
            );
        };

        match self {
            Self::Laurus => {
                for (points, fill) in [
                    ([[-10, 9], [-3, -9], [3, -9], [-4, 9]], look::ACCENT),
                    ([[-2, 9], [0, 4], [10, 4], [8, 9]], look::DOWN),
                ] {
                    painter.add(Shape::convex_polygon(
                        points.map(at).to_vec(),
                        fill,
                        Stroke::NONE,
                    ));
                }
            }

            Self::Tree => {
                path(&[[-5, -6], [-5, 5], [2, 5]]);
                path(&[[-5, -3], [1, -3]]);
                outline([1, -5], [6, -1]);
                outline([1, 3], [6, 7]);
            }

            Self::Viewport => {
                outline([-7, -6], [7, 4]);
                path(&[[0, 4], [0, 7]]);
                path(&[[-4, 7], [4, 7]]);
            }

            Self::Inspector => {
                for (x, y) in [(-2, -4), (2, 4)] {
                    path(&[[-7, y], [x - 2, y]]);
                    circle([x, y], 2.0);
                    path(&[[x + 2, y], [7, y]]);
                }
            }

            Self::Folder => path(&[
                [-7, 5],
                [-7, -6],
                [-2, -6],
                [0, -4],
                [7, -4],
                [7, 5],
                [-7, 5],
            ]),

            Self::Messages => {
                outline([-7, -6], [7, 6]);
                path(&[[-4, -3], [-1, 0], [-4, 3]]);
                path(&[[0, 3], [4, 3]]);
            }

            Self::Costs => {
                path(&[[-7, 6], [7, 6]]);
                path(&[[-5, 6], [-5, 1]]);
                path(&[[0, 6], [0, -6]]);
                path(&[[5, 6], [5, -2]]);
            }

            Self::Graph => {
                circle([-5, 0], 2.0);
                circle([5, -4], 2.0);
                circle([5, 4], 2.0);
                path(&[[-3, -1], [3, -4]]);
                path(&[[-3, 1], [3, 4]]);
            }

            Self::Scene => {
                circle([0, 0], 6.5);
                path(&[[-6, 0], [6, 0]]);
                path(&[[0, -6], [-2, -3], [-2, 3], [0, 6], [2, 3], [2, -3], [0, -6]]);
            }

            Self::Model => {
                path(&[[0, -7], [6, -4], [6, 4], [0, 7], [-6, 4], [-6, -4], [0, -7]]);
                path(&[[-6, -4], [0, -1], [6, -4]]);
                path(&[[0, -1], [0, 7]]);
            }

            Self::Sound => {
                path(&[
                    [-7, -2],
                    [-4, -2],
                    [0, -6],
                    [0, 6],
                    [-4, 2],
                    [-7, 2],
                    [-7, -2],
                ]);
                path(&[[3, -3], [4, 0], [3, 3]]);
                path(&[[5, -5], [7, 0], [5, 5]]);
            }

            Self::Script => {
                path(&[[-4, -4], [-7, 0], [-4, 4]]);
                path(&[[4, -4], [7, 0], [4, 4]]);
                path(&[[2, -6], [-2, 6]]);
            }

            Self::Camera => {
                outline([-7, -5], [2, 5]);
                path(&[[2, -1], [7, -4], [7, 4], [2, 1]]);
            }

            Self::Lamp => {
                circle([0, -2], 4.5);
                path(&[[-2, 4], [2, 4]]);
                path(&[[-1, 6], [1, 6]]);
            }

            Self::Person => {
                circle([0, -4], 2.5);
                path(&[[-6, 6], [-5, 3], [-2, 1], [2, 1], [5, 3], [6, 6]]);
            }

            Self::Entity => circle([0, 0], 4.0),

            Self::Panel => {
                outline([-6, -6], [6, 6]);
                path(&[[-6, -2], [6, -2]]);
            }

            Self::Words => {
                path(&[[-5, -3], [-5, -5], [5, -5], [5, -3]]);
                path(&[[0, -5], [0, 6]]);
                path(&[[-3, 6], [3, 6]]);
            }

            Self::Picture => {
                outline([-7, -6], [7, 6]);
                path(&[[-7, 4], [-2, -1], [4, 5]]);
                circle([3, -2], 1.0);
            }

            Self::Search => {
                circle([-1, -1], 4.5);
                path(&[[2, 2], [6, 6]]);
            }

            Self::Add => {
                path(&[[0, -6], [0, 6]]);
                path(&[[-6, 0], [6, 0]]);
            }

            Self::Refresh | Self::Turn => {
                let arc = (0..=20).map(|step| {
                    let angle = -0.65 + step as f32 * 0.26;
                    centre + Vec2::angled(angle) * 5.5
                });

                painter.add(Shape::line(arc.collect(), stroke));
                path(&[[0, -4], [5, -3], [5, -8]]);
            }

            Self::Select => path(&[
                [-5, -7],
                [6, 0],
                [1, 1],
                [4, 6],
                [1, 7],
                [-2, 2],
                [-5, 5],
                [-5, -7],
            ]),

            Self::Move => {
                path(&[[0, -7], [0, 7]]);
                path(&[[-7, 0], [7, 0]]);

                for sign in [-1, 1] {
                    path(&[[-3, 4 * sign], [0, 7 * sign], [3, 4 * sign]]);
                    path(&[[4 * sign, -3], [7 * sign, 0], [4 * sign, 3]]);
                }
            }

            Self::Scale => {
                outline([-6, 0], [0, 6]);
                path(&[[0, 0], [6, -6]]);
                path(&[[1, -6], [6, -6], [6, -1]]);
            }

            Self::Marks => {
                path(&[
                    [-7, 0],
                    [-4, -4],
                    [0, -5],
                    [4, -4],
                    [7, 0],
                    [4, 4],
                    [0, 5],
                    [-4, 4],
                    [-7, 0],
                ]);
                circle([0, 0], 2.0);
            }

            Self::Shape => {
                path(&[[-7, 6], [-3, -2], [0, 2], [3, -5], [7, 6], [-7, 6]]);
            }

            Self::Raise => {
                path(&[[-7, 6], [-3, 5], [0, 0], [3, 5], [7, 6]]);
                path(&[[-3, -4], [0, -7], [3, -4]]);
            }

            Self::Lower => {
                path(&[[-7, 1], [-3, 2], [0, 6], [3, 2], [7, 1]]);
                path(&[[-3, -6], [0, -3], [3, -6]]);
            }

            Self::Smooth => {
                path(&[[-7, -2], [-4, -5], [-1, -2], [2, -5], [5, -2]]);
                path(&[[-7, 4], [-3, 3], [1, 4], [5, 3], [7, 4]]);
            }

            Self::Flatten => {
                path(&[[-7, 2], [7, 2]]);
                path(&[[0, -7], [0, -2]]);
                path(&[[-3, -5], [0, -2], [3, -5]]);
            }

            Self::Paint => {
                path(&[[7, -7], [0, 0]]);
                path(&[[0, 0], [-4, 1], [-6, 6], [-1, 4], [0, 0]]);
            }

            Self::Unpaint => {
                path(&[[-6, 2], [1, -5], [6, 0], [0, 6], [-3, 6], [-6, 2]]);
                path(&[[-2, -2], [3, 3]]);
            }

            Self::Open => path(&[[-4, -2], [0, 2], [4, -2]]),
            Self::Closed => path(&[[-2, -4], [2, 0], [-2, 4]]),
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, FontId, RawInput};

    use super::ALL;

    #[test]
    fn the_fonts_have_every_glyph_that_is_shown() {
        let context = Context::default();

        crate::look::dressed(&context);

        let mut missing = Vec::new();

        let mut output = context.run_ui(RawInput::default(), |ui| {
            ui.fonts_mut(|fonts| {
                missing = ALL
                    .iter()
                    .filter(|glyph| {
                        !fonts.has_glyphs(&FontId::proportional(crate::look::BODY), glyph)
                    })
                    .collect();
            });
        });

        output.textures_delta.clear();

        assert!(missing.is_empty(), "{missing:?}");
    }
}
