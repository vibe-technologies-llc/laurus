use egui::{Rect, Vec2, vec2};
use glam::Vec3;
use laurus_render::{Aspect, Flat, Reveal, View};
use toml::{Table, Value};

use crate::{glyph::Icon, look};

pub const MOST_VIEWS: usize = 4;
pub const MOST_WHO_JOIN: usize = MOST_VIEWS - 1;
pub const FREELY_AT_FIRST: Vec3 = Vec3::new(-0.48, -0.6, -0.64);
const LEAST_A_VIEW: Vec2 = vec2(264.0, 150.0);
const LEAST_HIGH: f32 = 0.05;
const MOST_HIGH: f32 = 1e5;
const SPLIT: &str = "split";
const WORKED_IN: &str = "worked_in";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Split {
    #[default]
    One,
    Two,
    Four,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    #[default]
    Freely,
    FromAbove,
    FromTheFront,
    FromTheRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Divided {
    pub split: Split,
    pub worked_in: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Showing {
    pub seen: Facing,
    pub reveals: Option<Aspect>,
    pub reveals_beside: bool,
    pub what_is_not_seen: bool,
    pub what_is_felt: bool,
    pub where_one_walks: bool,
    pub what_scripts_draw: bool,
}

impl Split {
    pub const ALL: [Self; 3] = [Self::One, Self::Two, Self::Four];

    pub const fn word(self) -> &'static str {
        match self {
            Self::One => "one",
            Self::Two => "two",
            Self::Four => "four",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::One => "One view",
            Self::Two => "Two views",
            Self::Four => "Four views",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::One => Icon::OneView,
            Self::Two => Icon::TwoViews,
            Self::Four => Icon::FourViews,
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|split| split.word() == word)
    }

    fn first_and_many(self, worked_in: usize) -> (usize, usize) {
        match self {
            Self::One => (worked_in, 1),
            Self::Two => (worked_in / 2 * 2, 2),
            Self::Four => (0, MOST_VIEWS),
        }
    }

    fn across_and_down(self, whole: Rect) -> [usize; 2] {
        match self {
            Self::One => [1, 1],
            Self::Two if whole.width() >= whole.height() => [2, 1],
            Self::Two => [1, 2],
            Self::Four => [2, 2],
        }
    }

    fn with_room_in(self, whole: Rect) -> Self {
        let has_room = |split: &Self| {
            let [across, down] = split.across_and_down(whole);

            let one = whole.size() / vec2(across as f32, down as f32);

            one.x >= LEAST_A_VIEW.x && one.y >= LEAST_A_VIEW.y
        };

        [self, Self::Two]
            .into_iter()
            .filter(|_| self != Self::One)
            .find(has_room)
            .unwrap_or(Self::One)
    }
}

pub fn beside_one_another(whole: Rect, many: usize, pixels_a_point: f32) -> Vec<Rect> {
    let is_wide = whole.width() >= whole.height();
    let halves = |of: Rect, side_by_side: bool| {
        let cut = |from, to| cut(from, to, 2, pixels_a_point);

        if side_by_side {
            cut(of.left(), of.right())
                .into_iter()
                .map(|[left, right]| of.with_min_x(left).with_max_x(right))
                .collect::<Vec<_>>()
        } else {
            cut(of.top(), of.bottom())
                .into_iter()
                .map(|[top, bottom]| of.with_min_y(top).with_max_y(bottom))
                .collect()
        }
    };

    let sides = halves(whole, is_wide);

    match many {
        0 | 1 => vec![whole],
        2 => sides,

        3 => std::iter::once(sides[0])
            .chain(halves(sides[1], !is_wide))
            .collect(),

        _ => halves(whole, false)
            .into_iter()
            .flat_map(|row| halves(row, true))
            .collect(),
    }
}

fn cut(from: f32, to: f32, into: usize, pixels_a_point: f32) -> Vec<[f32; 2]> {
    let on_a_pixel = |at: f32| (at * pixels_a_point).round() / pixels_a_point;
    let wide = (to - from) / into as f32;

    (0..into)
        .map(|at| {
            let before = if at == 0 {
                from
            } else {
                on_a_pixel(from + wide * at as f32 + look::TIGHT * 0.5)
            };
            let after = if at + 1 == into {
                to
            } else {
                on_a_pixel(from + wide * (at + 1) as f32 - look::TIGHT * 0.5)
            };

            [before, after]
        })
        .collect()
}

impl Divided {
    pub fn within(self, whole: Rect, pixels_a_point: f32) -> Vec<(usize, Rect)> {
        let split = self.split.with_room_in(whole);
        let (first, many) = split.first_and_many(self.worked_in);
        let [across, down] = split.across_and_down(whole);

        let columns = cut(whole.left(), whole.right(), across, pixels_a_point);
        let rows = cut(whole.top(), whole.bottom(), down, pixels_a_point);

        (first..first + many)
            .zip(rows.iter().flat_map(|row| {
                columns.iter().map(move |column| {
                    Rect::from_x_y_ranges(column[0]..=column[1], row[0]..=row[1])
                })
            }))
            .collect()
    }

    pub fn works_in_the_next(&mut self) {
        let (first, many) = self.split.first_and_many(self.worked_in);

        self.worked_in = first + (self.worked_in - first + 1) % many;
    }

    pub fn read(written: &Value) -> Self {
        let worked_in = written
            .get(WORKED_IN)
            .and_then(Value::as_integer)
            .and_then(|number| usize::try_from(number).ok())
            .filter(|number| *number < MOST_VIEWS)
            .unwrap_or_default();

        Self {
            split: written
                .get(SPLIT)
                .and_then(Value::as_str)
                .and_then(Split::named)
                .unwrap_or_default(),
            worked_in,
        }
    }

    pub fn written(self) -> Value {
        Value::Table(Table::from_iter([
            (
                SPLIT.to_owned(),
                Value::String(self.split.word().to_owned()),
            ),
            (
                WORKED_IN.to_owned(),
                Value::Integer(i64::try_from(self.worked_in).unwrap_or_default()),
            ),
        ]))
    }
}

impl Default for Showing {
    fn default() -> Self {
        Self {
            seen: Facing::default(),
            reveals: None,
            reveals_beside: false,
            what_is_not_seen: true,
            what_is_felt: false,
            where_one_walks: false,
            what_scripts_draw: true,
        }
    }
}

impl Showing {
    pub fn reveal(&self) -> Option<Reveal> {
        self.reveals.map(|aspect| Reveal {
            aspect,
            from: if self.reveals_beside { 0.5 } else { 0.0 },
        })
    }
}

impl Facing {
    pub const ALL: [Self; MOST_VIEWS] = [
        Self::Freely,
        Self::FromAbove,
        Self::FromTheFront,
        Self::FromTheRight,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Freely => "free",
            Self::FromAbove => "above",
            Self::FromTheFront => "front",
            Self::FromTheRight => "right",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Freely => "Perspective",
            Self::FromAbove => "Top",
            Self::FromTheFront => "Front",
            Self::FromTheRight => "Right",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|facing| facing.word() == word)
    }

    pub const fn toward_and_up(self) -> Option<[Vec3; 2]> {
        match self {
            Self::Freely => None,
            Self::FromAbove => Some([Vec3::NEG_Y, Vec3::NEG_Z]),
            Self::FromTheFront => Some([Vec3::NEG_Z, Vec3::Y]),
            Self::FromTheRight => Some([Vec3::NEG_X, Vec3::Y]),
        }
    }
}

fn slope(view: &View) -> f32 {
    (view.vertical_field * 0.5).tan().max(1e-3)
}

pub fn stood_back(view: &View, toward: Vec3) -> View {
    let Some(flat) = view.flat else {
        return *view;
    };
    let toward = toward.normalize_or(FREELY_AT_FIRST);
    let back = flat.high * 0.5 / slope(view);

    View {
        position: view.position - (toward * back).as_dvec3(),
        toward,
        up: if toward.cross(Vec3::Y).length() < 1e-3 {
            view.up
        } else {
            Vec3::Y
        },
        flat: None,
        ..*view
    }
}

pub fn metres_to_the_middle(view: &View, otherwise: f32) -> f32 {
    view.flat
        .map_or(otherwise, |flat| flat.high * 0.5 / slope(view))
}

pub fn seen(view: &View, metres: f32, facing: Facing, freely: Vec3) -> View {
    match (facing.toward_and_up(), view.flat) {
        (None, None) => *view,
        (None, Some(_)) => stood_back(view, freely),

        (Some([toward, up]), flat) => {
            let toward_now = view.toward.normalize_or(Vec3::NEG_Z);
            let middle = match flat {
                Some(_) => view.position,
                None => view.position + (toward_now * metres).as_dvec3(),
            };
            let high = flat.map_or(2.0 * metres * slope(view), |flat| flat.high);

            View {
                position: middle,
                toward,
                up,
                flat: Some(Flat {
                    high: high.clamp(LEAST_HIGH, MOST_HIGH),
                }),
                ..*view
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2, vec2};
    use glam::{DVec3, Vec3};
    use laurus_render::{Exposure, Grading, Lens, Shutter, View};

    use super::{Divided, FREELY_AT_FIRST, Facing, LEAST_A_VIEW, MOST_VIEWS, Split, seen};

    const WHOLE: Rect = Rect::from_min_max(pos2(200.0, 40.0), pos2(1201.0, 640.0));

    fn looking() -> View {
        View {
            position: DVec3::new(1.0, 2.0, 3.0),
            toward: Vec3::new(0.0, -0.6, -0.8),
            up: Vec3::Y,
            vertical_field: 1.0,
            exposure: Exposure::Held { stops: 9.0 },
            white: None,
            flat: None,
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        }
    }

    #[test]
    fn views_part_the_whole_room_on_whole_pixels_and_none_lies_over_another() {
        for scale in [1.0, 1.25, 2.0] {
            for split in Split::ALL {
                for worked_in in 0..MOST_VIEWS {
                    let divided = Divided { split, worked_in };
                    let places = divided.within(WHOLE, scale);
                    let covered: f32 = places.iter().map(|(_, rect)| rect.area()).sum();

                    assert!(places.iter().any(|(number, _)| *number == worked_in));
                    assert!(covered > WHOLE.area() * 0.99 && covered <= WHOLE.area());

                    for (at, (_, one)) in places.iter().enumerate() {
                        assert!(WHOLE.contains_rect(*one));
                        assert!(
                            places[at + 1..]
                                .iter()
                                .all(|(_, other)| !one.intersect(*other).is_positive())
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_room_too_small_for_every_view_keeps_the_one_worked_in() {
        let divided = Divided {
            split: Split::Four,
            worked_in: 2,
        };
        let within = |size| {
            divided
                .within(Rect::from_min_size(pos2(0.0, 0.0), size), 1.0)
                .into_iter()
                .map(|(number, _)| number)
                .collect::<Vec<_>>()
        };

        assert_eq!(within(LEAST_A_VIEW * 2.0), [0, 1, 2, 3]);
        assert_eq!(
            within(vec2(LEAST_A_VIEW.x * 2.0, LEAST_A_VIEW.y * 1.5)),
            [2, 3]
        );
        assert_eq!(within(LEAST_A_VIEW), [2]);
    }

    #[test]
    fn the_next_view_is_one_of_those_shown_and_the_last_leads_to_the_first() {
        let next = |split, worked_in| {
            let mut divided = Divided { split, worked_in };

            divided.works_in_the_next();
            divided.worked_in
        };

        assert_eq!(next(Split::One, 2), 2);
        assert_eq!(next(Split::Two, 3), 2);
        assert_eq!(next(Split::Four, 3), 0);
    }

    #[test]
    fn what_is_read_is_what_was_written_and_what_makes_no_sense_is_one_view() {
        for split in Split::ALL {
            let divided = Divided {
                split,
                worked_in: 3,
            };

            assert_eq!(Divided::read(&divided.written()), divided);
        }

        let broken: toml::Table = "split = \"nine\"\nworked_in = -4\n"
            .parse()
            .expect("a table");

        assert_eq!(Divided::read(&broken.into()), Divided::default());
    }

    #[test]
    fn a_view_turned_straight_and_back_still_looks_at_the_same_spot_as_large() {
        let free = looking();
        let metres = 10.0;

        let spot = free.position + (free.toward * metres).as_dvec3();

        for facing in Facing::ALL.into_iter().skip(1) {
            let straight = seen(&free, metres, facing, free.toward);
            let back = seen(&straight, metres, Facing::Freely, free.toward);

            assert!(straight.position.distance(spot) < 1e-5);
            assert!((straight.flat.expect("flat").high - 20.0 * 0.5_f32.tan()).abs() < 1e-3);
            assert!(back.position.distance(free.position) < 1e-4, "{back:?}");
            assert_eq!(back.flat, None);
        }

        assert!((FREELY_AT_FIRST.length() - 1.0).abs() < 1e-3);
    }
}
