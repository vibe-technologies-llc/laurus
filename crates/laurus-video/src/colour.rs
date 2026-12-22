use laurus_color::{Coded, Curve, Mixing, Primaries, Range};
use laurus_core::av1::Described;

use crate::error::{Error, Result};

fn primaries(code: u8) -> Result<Primaries> {
    match code {
        1 | 2 => Ok(Primaries::BT709),
        5 => Ok(Primaries::BT470BG),
        6 | 7 => Ok(Primaries::SMPTE_170M),
        9 => Ok(Primaries::BT2020),
        12 => Ok(Primaries::DISPLAY_P3),
        _ => Err(Error::UnknownPrimaries { code }),
    }
}

fn curve(code: u8) -> Result<Curve> {
    match code {
        1 | 2 | 6 | 14 | 15 => Ok(Curve::Bt1886),
        8 => Ok(Curve::Linear),
        13 => Ok(Curve::Srgb),
        16 => Ok(Curve::Pq),
        18 => Ok(Curve::Hlg),
        _ => Err(Error::UnknownCurve { code }),
    }
}

fn mixing(code: u8) -> Result<Mixing> {
    let weighed = |primaries| Mixing::weighed_as(primaries).ok_or(Error::UnknownMatrix { code });

    match code {
        0 => Ok(Mixing::Rgb),
        1 | 2 => weighed(Primaries::BT709),
        5 | 6 => Ok(Mixing::BT601),
        9 => weighed(Primaries::BT2020),
        _ => Err(Error::UnknownMatrix { code }),
    }
}

pub fn coded(described: Described) -> Result<Coded> {
    Ok(Coded {
        primaries: primaries(described.primaries)?,
        curve: curve(described.curve)?,
        mixing: mixing(described.matrix)?,
        range: if described.is_full_range {
            Range::Full
        } else {
            Range::Limited
        },
    })
}

#[cfg(test)]
mod tests {
    use laurus_color::{Curve, Mixing, Primaries, Range};
    use laurus_core::av1::Described;

    use super::coded;
    use crate::error::Error;

    #[test]
    fn what_is_left_unsaid_is_taken_for_bt709_and_never_for_srgb() {
        let unsaid = coded(Described {
            primaries: 2,
            curve: 2,
            matrix: 2,
            is_full_range: false,
        })
        .expect("a colour");

        assert_eq!(unsaid.primaries, Primaries::BT709);
        assert_eq!(unsaid.curve, Curve::Bt1886);
        assert_eq!(unsaid.mixing, Mixing::weighed_as(Primaries::BT709).unwrap());
        assert_eq!(unsaid.range, Range::Limited);
    }

    #[test]
    fn a_colour_nothing_here_shows_is_refused_by_name() {
        let with = |primaries, curve, matrix| {
            coded(Described {
                primaries,
                curve,
                matrix,
                is_full_range: true,
            })
        };

        assert!(matches!(
            with(11, 1, 1),
            Err(Error::UnknownPrimaries { code: 11 })
        ));
        assert!(matches!(
            with(1, 17, 1),
            Err(Error::UnknownCurve { code: 17 })
        ));
        assert!(matches!(
            with(1, 1, 14),
            Err(Error::UnknownMatrix { code: 14 })
        ));
        assert_eq!(
            with(9, 16, 9).map(|coded| coded.curve).ok(),
            Some(Curve::Pq)
        );
    }
}
