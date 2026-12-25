use glam::DVec3;

const TURNS_ITS_SCALE_IS_SOUGHT_OVER: usize = 32;
const SHARE_IT_IS_LONGER_BY_WHEN_IT_SAGS: f64 = 1e-7;
const LEAST_SHARE_ITS_ENDS_ARE_ASIDE_BY: f64 = 1e-4;
const NEAR_ENOUGH: f64 = 1e-12;
const SHORTEST: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Straight {
        goes: DVec3,
    },

    Sags {
        aside: DVec3,
        up: DVec3,
        scale: f64,
        begins: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Catenary {
    from: DVec3,
    metres: f64,
    shape: Shape,
}

fn half_as_wide_in_its_own_scale(slack: f64) -> f64 {
    let mut wide = if slack < 3.0 {
        (6.0 * (slack - 1.0)).sqrt()
    } else {
        (2.0 * slack).ln() + (2.0 * slack).ln().ln()
    };

    for _ in 0..TURNS_ITS_SCALE_IS_SOUGHT_OVER {
        let step = (wide.sinh() - slack * wide) / (wide.cosh() - slack);

        wide -= step;

        if step.abs() <= NEAR_ENOUGH * wide {
            break;
        }
    }

    wide
}

impl Catenary {
    pub fn loose(from: DVec3, metres: f64, falls: DVec3) -> Self {
        Self {
            from,
            metres,
            shape: Shape::Straight {
                goes: falls * metres,
            },
        }
    }

    pub fn loose_by_its_end(to: DVec3, metres: f64, falls: DVec3) -> Self {
        Self {
            from: to + falls * metres,
            metres,
            shape: Shape::Straight {
                goes: -falls * metres,
            },
        }
    }

    pub fn between([from, to]: [DVec3; 2], metres: f64, falls: DVec3) -> Self {
        let apart = to - from;
        let up = -falls;

        if metres <= apart.length() * (1.0 + SHARE_IT_IS_LONGER_BY_WHEN_IT_SAGS)
            || metres < SHORTEST
        {
            return Self {
                from,
                metres: apart.length(),
                shape: Shape::Straight { goes: apart },
            };
        }

        let rises = apart.dot(up);
        let across = apart - up * rises;
        let least = metres * LEAST_SHARE_ITS_ENDS_ARE_ASIDE_BY;

        let wide = across.length().max(least);
        let aside = across
            .try_normalize()
            .unwrap_or_else(|| up.any_orthonormal_vector())
            * (across.length() / wide);

        let slack = (metres * metres - rises * rises).sqrt() / wide;
        let half = half_as_wide_in_its_own_scale(slack);
        let scale = wide * 0.5 / half;
        let middle = scale * (rises / metres).atanh();

        Self {
            from,
            metres,
            shape: Shape::Sags {
                aside,
                up,
                scale,
                begins: scale * ((middle - wide * 0.5) / scale).sinh(),
            },
        }
    }

    pub const fn metres(&self) -> f64 {
        self.metres
    }

    pub fn at(&self, share: f64) -> DVec3 {
        match self.shape {
            Shape::Straight { goes } => self.from + goes * share,

            Shape::Sags {
                aside,
                up,
                scale,
                begins,
            } => {
                let along = begins + self.metres * share;
                let height = |along: f64| scale.hypot(along);

                let across = scale * ((along / scale).asinh() - (begins / scale).asinh());
                let rises = (along - begins) * (along + begins) / (height(along) + height(begins));

                self.from + aside * across + up * rises
            }
        }
    }

    pub fn turns_by(&self) -> f64 {
        match self.shape {
            Shape::Straight { .. } => 0.0,

            Shape::Sags { scale, begins, .. } => {
                ((begins + self.metres) / scale).atan() - (begins / scale).atan()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use glam::DVec3;

    use super::Catenary;

    const PLACES: u32 = 4000;

    fn long(hangs: &Catenary) -> f64 {
        let at = |place: u32| hangs.at(f64::from(place) / f64::from(PLACES));

        (0..PLACES)
            .map(|place| at(place).distance(at(place + 1)))
            .sum()
    }

    #[test]
    fn it_goes_from_end_to_end_and_is_as_long_as_it_says_however_its_ends_stand() {
        let from = DVec3::new(4.0e5, 12.0, -3.0e5);

        for to in [
            DVec3::new(50.0, 0.0, 0.0),
            DVec3::new(0.0, 0.0, 3.0),
            DVec3::new(3.0, -9.0, 1.0),
            DVec3::new(0.01, 6.0, 0.0),
            DVec3::new(0.0, 6.0, 0.0),
            DVec3::ZERO,
        ] {
            for longer in [1.0 + 1e-6, 1.002, 1.02, 1.5, 4.0, 60.0] {
                let metres = to.length().max(0.5) * longer;
                let hangs = Catenary::between([from, from + to], metres, DVec3::NEG_Y);

                let ends = [hangs.at(0.0) - from, hangs.at(1.0) - from - to];

                assert!(
                    ends.iter().all(|end| end.length() < 1e-6 * metres.max(1.0)),
                    "{to} {longer}: {ends:?}"
                );
                assert!(
                    (long(&hangs) / metres - 1.0).abs() < 2e-3,
                    "{to} {longer}: {} for {metres}",
                    long(&hangs)
                );
                assert!(hangs.turns_by() >= 0.0 && hangs.turns_by() < PI);
            }
        }
    }

    #[test]
    fn it_sags_as_the_arithmetic_of_a_chain_has_it() {
        let scale = 40.0_f64;
        let half = 30.0_f64;

        let metres = 2.0 * scale * (half / scale).sinh();
        let hangs = Catenary::between([DVec3::ZERO, DVec3::X * half * 2.0], metres, DVec3::NEG_Y);

        for share in [0.0, 0.1, 0.35, 0.5, 0.9] {
            let at = hangs.at(share);
            let height = scale * (((at.x - half) / scale).cosh() - (half / scale).cosh());

            assert!((at.y - height).abs() < 1e-9, "{share}: {at} for {height}");
        }
    }

    #[test]
    fn one_that_is_too_short_is_straight_and_one_with_a_single_end_hangs_down() {
        let taut = Catenary::between([DVec3::ZERO, DVec3::X * 5.0], 4.0, DVec3::NEG_Y);
        let loose = Catenary::loose(DVec3::Y, 2.0, DVec3::NEG_Y);

        assert_eq!(taut.at(0.5), DVec3::X * 2.5);
        assert!((taut.metres() - 5.0).abs() < 1e-12 && taut.turns_by() == 0.0);
        assert_eq!(loose.at(1.0), DVec3::NEG_Y);
    }
}
