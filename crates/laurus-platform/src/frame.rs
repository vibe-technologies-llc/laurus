use crate::window::{Edge, Framing, Steer};

pub type Halves = [i8; 2];

pub const HIGH: f32 = 40.0;
pub const A_CONTROL_IS_WIDE: f32 = 44.0;
pub const LETTERS_ARE_HIGH: f32 = 13.0;
pub const PEN: f32 = 1.1;

pub const GROUND: [u8; 3] = [8, 8, 8];
pub const GROUND_BEHIND_OTHERS: [u8; 3] = [18, 18, 18];
pub const LINE: [u8; 3] = [36, 36, 36];
pub const PRESSED: [u8; 3] = [29, 29, 29];
pub const RAISED: [u8; 3] = [35, 35, 35];
pub const TEXT: [u8; 3] = [228, 228, 228];
pub const QUIET: [u8; 3] = [178, 178, 178];
pub const DIM: [u8; 3] = [154, 154, 154];
pub const BRIGHT: [u8; 3] = [255, 255, 255];
pub const WRONG: [u8; 3] = [250, 141, 132];

pub const MINIMIZES: [Halves; 2] = [[-6, 0], [6, 0]];
pub const MAXIMIZES: [Halves; 2] = [[-6, -6], [6, 6]];
pub const RESTORES: [Halves; 2] = [[-6, -2], [2, 6]];
pub const RESTORES_OVER: [Halves; 5] = [[-2, -2], [-2, -6], [6, -6], [6, 2], [2, 2]];
pub const CLOSES: [[Halves; 2]; 2] = [[[-6, -6], [6, 6]], [[-6, 6], [6, -6]]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub inside: f32,
    pub outside: f32,
    pub along_a_corner: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lettering {
    pub size: [u32; 2],
    pub covered: Vec<[u8; 4]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Letters(pub fn(&str, f32) -> Lettering);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Near {
    Less,
    More,
}

impl Control {
    pub const fn steers(self) -> Option<Steer> {
        match self {
            Self::Minimize => Some(Steer::Minimize),
            Self::Maximize => Some(Steer::Maximize),
            Self::Restore => Some(Steer::Restore),
            Self::Close => None,
        }
    }
}

impl Framing {
    pub const fn controls(self) -> [Option<Control>; 3] {
        let maximizes = if self.is_maximized {
            Control::Restore
        } else {
            Control::Maximize
        };

        [
            if self.can_be_minimized {
                Some(Control::Minimize)
            } else {
                None
            },
            if self.can_be_maximized {
                Some(maximizes)
            } else {
                None
            },
            Some(Control::Close),
        ]
    }

    pub fn width_of_the_controls(self) -> f32 {
        self.controls().iter().flatten().count() as f32 * A_CONTROL_IS_WIDE
    }

    pub const fn turned_over(self) -> Option<Steer> {
        match (self.can_be_maximized, self.is_maximized) {
            (false, _) => None,
            (true, true) => Some(Steer::Restore),
            (true, false) => Some(Steer::Maximize),
        }
    }
}

fn near(along: f32, length: f32, within: f32) -> Option<Near> {
    if along < within {
        Some(Near::Less)
    } else if along >= length - within {
        Some(Near::More)
    } else {
        None
    }
}

impl Edge {
    pub fn held_at([x, y]: [f32; 2], [width, height]: [f32; 2], grip: Grip) -> Option<Self> {
        let Grip {
            inside,
            outside,
            along_a_corner,
        } = grip;

        let is_in_reach = |along: f32, length: f32| (-outside..length + outside).contains(&along);

        let across = near(x, width, inside);
        let down = near(y, height, inside);

        if !is_in_reach(x, width) || !is_in_reach(y, height) || (across.is_none() && down.is_none())
        {
            return None;
        }

        let across = across.or_else(|| near(x, width, along_a_corner));
        let down = down.or_else(|| near(y, height, along_a_corner));

        match (across, down) {
            (Some(Near::Less), None) => Some(Self::Left),
            (Some(Near::More), None) => Some(Self::Right),
            (None, Some(Near::Less)) => Some(Self::Top),
            (None, Some(Near::More)) => Some(Self::Bottom),
            (Some(Near::Less), Some(Near::Less)) => Some(Self::TopLeft),
            (Some(Near::More), Some(Near::Less)) => Some(Self::TopRight),
            (Some(Near::Less), Some(Near::More)) => Some(Self::BottomLeft),
            (Some(Near::More), Some(Near::More)) => Some(Self::BottomRight),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{A_CONTROL_IS_WIDE, Control, Grip};
    use crate::window::{Edge, Framing, Steer};

    const WINDOW: [f32; 2] = [1280.0, 720.0];
    const WITHIN: Grip = Grip {
        inside: 4.0,
        outside: 0.0,
        along_a_corner: 16.0,
    };
    const AROUND: Grip = Grip {
        inside: 0.0,
        outside: 8.0,
        ..WITHIN
    };

    fn at(x: f32, y: f32) -> Option<Edge> {
        Edge::held_at([x, y], WINDOW, WITHIN)
    }

    fn around(x: f32, y: f32) -> Option<Edge> {
        Edge::held_at([x, y], WINDOW, AROUND)
    }

    #[test]
    fn each_edge_is_held_a_few_points_in_and_nothing_further() {
        let [across, down] = WINDOW.map(|side| side / 2.0);
        let [right, bottom] = WINDOW;
        let inside = WITHIN.inside;

        assert_eq!(at(0.0, down), Some(Edge::Left));
        assert_eq!(at(inside - 0.5, down), Some(Edge::Left));
        assert_eq!(at(inside, down), None);
        assert_eq!(at(right - 1.0, down), Some(Edge::Right));
        assert_eq!(at(right - inside - 0.5, down), None);
        assert_eq!(at(across, 0.0), Some(Edge::Top));
        assert_eq!(at(across, bottom - 1.0), Some(Edge::Bottom));
        assert_eq!(at(across, down), None);
    }

    #[test]
    fn a_corner_reaches_further_along_both_edges_it_joins() {
        let [right, bottom] = WINDOW;
        let along = WITHIN.along_a_corner - 1.0;

        assert_eq!(at(0.0, 0.0), Some(Edge::TopLeft));
        assert_eq!(at(0.0, along), Some(Edge::TopLeft));
        assert_eq!(at(along, 0.0), Some(Edge::TopLeft));
        assert_eq!(at(0.0, WITHIN.along_a_corner), Some(Edge::Left));
        assert_eq!(at(right - 1.0, along), Some(Edge::TopRight));
        assert_eq!(at(right - along, 0.0), Some(Edge::TopRight));
        assert_eq!(at(1.0, bottom - along), Some(Edge::BottomLeft));
        assert_eq!(at(right - along, bottom - 1.0), Some(Edge::BottomRight));
        assert_eq!(at(along, along), None);
    }

    #[test]
    fn a_point_out_of_reach_is_on_no_edge() {
        let [_, bottom] = WINDOW;

        assert_eq!(at(-1.0, 100.0), None);
        assert_eq!(at(100.0, bottom + 1.0), None);
        assert_eq!(at(f32::NAN, 10.0), None);
        assert_eq!(around(-9.0, 100.0), None);
        assert_eq!(around(0.0, 0.0), None);
    }

    #[test]
    fn an_edge_held_from_outside_leaves_all_that_is_within_alone() {
        let [right, bottom] = WINDOW;

        assert_eq!(around(-1.0, 300.0), Some(Edge::Left));
        assert_eq!(around(right, 300.0), Some(Edge::Right));
        assert_eq!(around(300.0, -8.0), Some(Edge::Top));
        assert_eq!(around(300.0, bottom + 7.0), Some(Edge::Bottom));
        assert_eq!(around(-1.0, -1.0), Some(Edge::TopLeft));
        assert_eq!(around(right - 15.0, -1.0), Some(Edge::TopRight));
        assert_eq!(around(-3.0, bottom - 2.0), Some(Edge::BottomLeft));
        assert_eq!(around(right + 7.0, bottom + 7.0), Some(Edge::BottomRight));
        assert_eq!(around(right - 1.0, bottom - 1.0), None);
    }

    #[test]
    fn the_controls_offered_are_shown_and_the_close_always() {
        let maximized = Framing {
            is_maximized: true,
            ..Framing::default()
        };
        let bare = Framing {
            can_be_minimized: false,
            can_be_maximized: false,
            ..Framing::default()
        };

        assert_eq!(
            Framing::default().controls(),
            [
                Some(Control::Minimize),
                Some(Control::Maximize),
                Some(Control::Close)
            ]
        );
        assert_eq!(maximized.controls()[1], Some(Control::Restore));
        assert_eq!(bare.controls(), [None, None, Some(Control::Close)]);
        assert!((bare.width_of_the_controls() - A_CONTROL_IS_WIDE).abs() < f32::EPSILON);

        assert_eq!(Framing::default().turned_over(), Some(Steer::Maximize));
        assert_eq!(maximized.turned_over(), Some(Steer::Restore));
        assert_eq!(bare.turned_over(), None);
    }
}
