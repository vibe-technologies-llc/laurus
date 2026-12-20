use crate::{primaries::Primaries, transfer::Transfer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luminances {
    pub minimum: f64,
    pub maximum: f64,
    pub reference: f64,
}

impl Luminances {
    pub fn are_sound(self) -> bool {
        let finite =
            self.minimum.is_finite() && self.maximum.is_finite() && self.reference.is_finite();

        finite
            && self.minimum >= 0.0
            && self.maximum > self.minimum
            && self.reference > self.minimum
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub primaries: Primaries,
    pub minimum: f64,
    pub maximum: f64,
}

impl Volume {
    pub fn is_sound(self) -> bool {
        let finite = self.minimum.is_finite() && self.maximum.is_finite();

        finite
            && self.minimum >= 0.0
            && self.maximum > self.minimum
            && self.primaries.to_xyz().is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageDescription {
    pub primaries: Primaries,
    pub transfer: Transfer,
    pub luminances: Luminances,
    pub target: Option<Volume>,
}

impl ImageDescription {
    pub const UNDESCRIBED: Self = Self {
        primaries: Primaries::BT709,
        transfer: Transfer::Gamma22,
        luminances: Luminances {
            minimum: 0.2,
            maximum: 80.0,
            reference: 80.0,
        },
        target: None,
    };

    pub fn is_sound(&self) -> bool {
        self.primaries.to_xyz().is_some()
            && self.luminances.are_sound()
            && self.target.is_none_or(Volume::is_sound)
    }

    pub fn gamut(&self) -> Primaries {
        self.target
            .map_or(self.primaries, |target| target.primaries)
    }

    pub fn peak(&self) -> f64 {
        self.target
            .map_or(self.luminances.maximum, |target| target.maximum)
    }

    pub fn headroom(&self) -> f64 {
        (self.peak() / self.luminances.reference).max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{ImageDescription, Luminances, Volume};
    use crate::{
        primaries::{Chromaticity, Primaries},
        transfer::Transfer,
    };

    const HDR: ImageDescription = ImageDescription {
        primaries: Primaries::BT2020,
        transfer: Transfer::Pq,
        luminances: Luminances {
            minimum: 0.005,
            maximum: 10_000.0,
            reference: 203.0,
        },
        target: Some(Volume {
            primaries: Primaries::DISPLAY_P3,
            minimum: 0.01,
            maximum: 812.0,
        }),
    };

    #[test]
    fn what_an_undescribed_surface_is_taken_for_is_sound_and_has_no_headroom() {
        assert!(ImageDescription::UNDESCRIBED.is_sound());
        assert!((ImageDescription::UNDESCRIBED.headroom() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn headroom_is_the_peak_of_the_target_over_reference_white() {
        let without_a_target = ImageDescription {
            target: None,
            ..HDR
        };

        assert!(HDR.is_sound());
        assert!((HDR.headroom() - 4.0).abs() < 1e-12);
        assert!((without_a_target.peak() - 10_000.0).abs() < 1e-12);
    }

    #[test]
    fn a_display_dimmer_than_reference_white_has_no_headroom_and_not_less() {
        let dim = ImageDescription {
            luminances: Luminances {
                minimum: 0.1,
                maximum: 150.0,
                reference: 203.0,
            },
            target: None,
            ..HDR
        };

        assert!(dim.is_sound());
        assert!((dim.headroom() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn luminances_out_of_order_or_not_numbers_are_unsound() {
        let sound = HDR.luminances;

        for luminances in [
            Luminances {
                maximum: sound.minimum,
                ..sound
            },
            Luminances {
                reference: 0.0,
                ..sound
            },
            Luminances {
                minimum: -1.0,
                ..sound
            },
            Luminances {
                maximum: f64::INFINITY,
                ..sound
            },
            Luminances {
                reference: f64::NAN,
                ..sound
            },
        ] {
            assert!(
                !ImageDescription { luminances, ..HDR }.is_sound(),
                "{luminances:?}"
            );
        }
    }

    #[test]
    fn primaries_that_span_nothing_make_a_description_unsound_wherever_they_sit() {
        let flat = Primaries {
            green: Primaries::BT709.red,
            ..Primaries::BT709
        };
        let dark = Primaries {
            white: Chromaticity::at(0.3, 0.0),
            ..Primaries::BT709
        };
        let aimed_at_nothing = Volume {
            primaries: flat,
            minimum: 0.0,
            maximum: 100.0,
        };

        assert!(
            !ImageDescription {
                primaries: dark,
                ..HDR
            }
            .is_sound()
        );
        assert!(
            !ImageDescription {
                target: Some(aimed_at_nothing),
                ..HDR
            }
            .is_sound()
        );
    }
}
