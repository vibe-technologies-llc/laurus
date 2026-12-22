use crate::{geometry::Position, pad::Lean};

const A_QUARTER_TURN: f64 = 90.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum PenEnd {
    #[default]
    Tip,
    Eraser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PenButton {
    Lower,
    Upper,
    Third,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pen {
    pub end: PenEnd,
    pub at: Position,
    pub touches: bool,
    pub pressure: f32,
    pub tilt: Lean,
}

pub fn tilted_by(degrees_right: f64, degrees_down: f64) -> Lean {
    let of_a_quarter_turn = |degrees: f64| {
        let part = degrees / A_QUARTER_TURN;

        if part.is_finite() {
            part.clamp(-1.0, 1.0) as f32
        } else {
            0.0
        }
    };

    Lean {
        right: of_a_quarter_turn(degrees_right),
        up: of_a_quarter_turn(-degrees_down),
    }
}

#[cfg(test)]
mod tests {
    use super::tilted_by;
    use crate::pad::Lean;

    #[test]
    fn a_tilt_is_a_part_of_lying_flat_and_never_more_or_no_number() {
        let to_the_right_and_away = Lean {
            right: 0.5,
            up: 0.25,
        };

        assert_eq!(tilted_by(45.0, -22.5), to_the_right_and_away);
        assert_eq!(
            tilted_by(400.0, 400.0),
            Lean {
                right: 1.0,
                up: -1.0
            }
        );
        assert_eq!(tilted_by(f64::NAN, f64::INFINITY), Lean::default());
    }
}
