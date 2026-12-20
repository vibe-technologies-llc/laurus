use crate::{description::ImageDescription, matrix::Matrix, primaries::Primaries};

const TOO_LITTLE_TO_TELL_APART_IN_EIGHT_BITS: f64 = 1.5e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gamut {
    from_working: Matrix,
    headroom: f64,
}

impl Gamut {
    pub fn of(primaries: Primaries, headroom: f64) -> Option<Self> {
        Some(Self {
            from_working: Primaries::WORKING.adapted_to(primaries)?,
            headroom: headroom.max(1.0),
        })
    }

    pub fn shown_by(display: &ImageDescription) -> Option<Self> {
        Self::of(display.gamut(), display.headroom())
    }

    pub fn holds(&self, working: [f64; 3]) -> bool {
        let least = -TOO_LITTLE_TO_TELL_APART_IN_EIGHT_BITS;
        let most = self.headroom + TOO_LITTLE_TO_TELL_APART_IN_EIGHT_BITS;

        (self.from_working * working)
            .iter()
            .all(|part| (least..=most).contains(part))
    }

    pub fn nearest(&self, working: [f64; 3]) -> [f64; 3] {
        let colour = self.from_working * working;
        let brightest = colour.into_iter().fold(f64::MIN, f64::max);
        let least = colour.into_iter().fold(0.0, f64::min);

        if brightest <= 0.0 {
            return [0.0; 3];
        }

        let dimmed = brightest.min(self.headroom) / (brightest - least);

        colour.map(|part| (part - least) * dimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::Gamut;
    use crate::{
        description::{ImageDescription, Luminances, Volume},
        primaries::{Chromaticity, Primaries},
        transfer::Transfer,
    };

    const RED_OF_BT709_AS_BT2087_PRINTS_IT: [f64; 3] = [0.6274, 0.0691, 0.0164];
    const GREEN_OF_BT709_AS_BT2087_PRINTS_IT: [f64; 3] = [0.3293, 0.9195, 0.0880];
    const BLUE_OF_BT709_AS_BT2087_PRINTS_IT: [f64; 3] = [0.0433, 0.0114, 0.8956];
    const GREEN_OF_DISPLAY_P3: [f64; 3] = [0.1986, 0.9417, 0.0176];

    fn gamut(primaries: Primaries) -> Gamut {
        Gamut::of(primaries, 1.0).expect("a gamut")
    }

    fn close(found: [f64; 3], wanted: [f64; 3], tolerance: f64) -> bool {
        (0..3).all(|part| (found[part] - wanted[part]).abs() < tolerance)
    }

    #[test]
    fn a_gamut_holds_its_own_primaries_and_none_that_are_purer() {
        let [bt709, p3, working] =
            [Primaries::BT709, Primaries::DISPLAY_P3, Primaries::WORKING].map(gamut);

        for own in [
            RED_OF_BT709_AS_BT2087_PRINTS_IT,
            GREEN_OF_BT709_AS_BT2087_PRINTS_IT,
            BLUE_OF_BT709_AS_BT2087_PRINTS_IT,
            [1.0; 3],
            [0.0; 3],
        ] {
            assert!(bt709.holds(own), "{own:?}");
            assert!(p3.holds(own), "{own:?}");
        }

        assert!(p3.holds(GREEN_OF_DISPLAY_P3) && !bt709.holds(GREEN_OF_DISPLAY_P3));

        for purest in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            assert!(working.holds(purest), "{purest:?}");
            assert!(!p3.holds(purest), "{purest:?}");
        }
    }

    #[test]
    fn what_is_past_a_gamut_is_made_paler_and_darker_whole_and_what_is_within_is_left_alone() {
        let bt709 = gamut(Primaries::BT709);

        let least = -0.1246;
        let blue_as_bt2407_prints_it = -0.0182;
        let reddest = bt709.nearest([1.0, 0.0, 0.0]);

        let paled = [
            1.0,
            0.0,
            (blue_as_bt2407_prints_it - least) / (1.6605 - least),
        ];

        assert!(close(reddest, paled, 1e-4), "{reddest:?}");
        assert!(close(
            bt709.nearest(RED_OF_BT709_AS_BT2087_PRINTS_IT),
            [1.0, 0.0, 0.0],
            1e-4
        ));
        assert!(close(bt709.nearest([0.25; 3]), [0.25; 3], 1e-12));
        assert_eq!(bt709.nearest([0.0; 3]), [0.0; 3]);
    }

    #[test]
    fn a_display_shows_what_its_target_holds_as_far_as_its_peak() {
        let display = ImageDescription {
            primaries: Primaries::BT2020,
            transfer: Transfer::Pq,
            luminances: Luminances {
                minimum: 0.005,
                maximum: 10_000.0,
                reference: 200.0,
            },
            target: Some(Volume {
                primaries: Primaries::DISPLAY_P3,
                minimum: 0.01,
                maximum: 400.0,
            }),
        };
        let gamut = Gamut::shown_by(&display).expect("a gamut");

        assert!(gamut.holds([2.0; 3]) && !gamut.holds([2.1; 3]));
        assert!(gamut.holds(GREEN_OF_DISPLAY_P3));
        assert!(!gamut.holds([0.0, 1.0, 0.0]));
        assert!(close(gamut.nearest([4.0; 3]), [2.0; 3], 1e-9));
    }

    #[test]
    fn primaries_that_span_nothing_are_no_gamut() {
        let flat = Primaries {
            green: Chromaticity::at(0.640, 0.330),
            ..Primaries::BT709
        };

        assert_eq!(Gamut::of(flat, 1.0), None);
    }
}
