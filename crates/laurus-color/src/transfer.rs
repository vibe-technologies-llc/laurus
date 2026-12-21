const SRGB_LINEAR_BELOW: f64 = 0.040_45;
const SRGB_SLOPE: f64 = 12.92;
const SRGB_OFFSET: f64 = 0.055;
const SRGB_EXPONENT: f64 = 2.4;
const GAMMA_22: f64 = 2.2;
const PQ_M1: f64 = 2610.0 / 16384.0;
const PQ_M2: f64 = 2523.0 / 4096.0 * 128.0;
const PQ_C1: f64 = 3424.0 / 4096.0;
const PQ_C2: f64 = 2413.0 / 4096.0 * 32.0;
const PQ_C3: f64 = 2392.0 / 4096.0 * 32.0;

pub(crate) const CONSTANTS: [(&str, f64); 12] = [
    ("SRGB_ENCODED_LINEAR_BELOW", SRGB_LINEAR_BELOW),
    ("SRGB_LINEAR_BELOW", SRGB_LINEAR_BELOW / SRGB_SLOPE),
    ("SRGB_SLOPE", SRGB_SLOPE),
    ("SRGB_OFFSET", SRGB_OFFSET),
    ("SRGB_EXPONENT", SRGB_EXPONENT),
    ("GAMMA_22", GAMMA_22),
    ("PQ_M1", PQ_M1),
    ("PQ_M2", PQ_M2),
    ("PQ_C1", PQ_C1),
    ("PQ_C2", PQ_C2),
    ("PQ_C3", PQ_C3),
    ("PQ_PEAK_NITS", Transfer::PQ_PEAK_NITS),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transfer {
    Linear,
    Srgb,
    Gamma22,
    Pq,
}

impl Transfer {
    pub const PQ_PEAK_NITS: f64 = 10_000.0;

    pub const fn in_a_shader(self) -> u32 {
        match self {
            Self::Linear => 0,
            Self::Srgb => 1,
            Self::Gamma22 => 2,
            Self::Pq => 3,
        }
    }

    pub fn decoded(self, encoded: f64) -> f64 {
        match self {
            Self::Linear => encoded,
            Self::Srgb => mirrored(encoded, |encoded| {
                if encoded <= SRGB_LINEAR_BELOW {
                    encoded / SRGB_SLOPE
                } else {
                    ((encoded + SRGB_OFFSET) / (1.0 + SRGB_OFFSET)).powf(SRGB_EXPONENT)
                }
            }),
            Self::Gamma22 => mirrored(encoded, |encoded| encoded.powf(GAMMA_22)),

            Self::Pq => {
                let powered = encoded.clamp(0.0, 1.0).powf(1.0 / PQ_M2);

                ((powered - PQ_C1).max(0.0) / (PQ_C2 - PQ_C3 * powered)).powf(1.0 / PQ_M1)
            }
        }
    }

    pub fn encoded(self, linear: f64) -> f64 {
        match self {
            Self::Linear => linear,
            Self::Srgb => mirrored(linear, |linear| {
                if linear <= SRGB_LINEAR_BELOW / SRGB_SLOPE {
                    linear * SRGB_SLOPE
                } else {
                    (1.0 + SRGB_OFFSET) * linear.powf(1.0 / SRGB_EXPONENT) - SRGB_OFFSET
                }
            }),
            Self::Gamma22 => mirrored(linear, |linear| linear.powf(1.0 / GAMMA_22)),

            Self::Pq => {
                let powered = linear.clamp(0.0, 1.0).powf(PQ_M1);

                ((PQ_C1 + PQ_C2 * powered) / (1.0 + PQ_C3 * powered)).powf(PQ_M2)
            }
        }
    }
}

fn mirrored(value: f64, curve: impl Fn(f64) -> f64) -> f64 {
    curve(value.abs()).copysign(value)
}

#[cfg(test)]
mod tests {
    use super::Transfer;

    const CURVES: [Transfer; 4] = [
        Transfer::Linear,
        Transfer::Srgb,
        Transfer::Gamma22,
        Transfer::Pq,
    ];

    const PQ_CODE_OF_NO_LIGHT: f64 = 7.309_559e-7;

    fn close(found: f64, published: f64, tolerance: f64) -> bool {
        (found - published).abs() < tolerance
    }

    #[test]
    fn every_curve_keeps_black_and_its_own_peak() {
        for curve in CURVES {
            assert!(close(curve.decoded(0.0), 0.0, 1e-12), "{curve:?}");
            assert!(close(curve.encoded(0.0), 0.0, 1e-6), "{curve:?}");
            assert!(close(curve.decoded(1.0), 1.0, 1e-12), "{curve:?}");
            assert!(close(curve.encoded(1.0), 1.0, 1e-12), "{curve:?}");
        }
    }

    #[test]
    fn every_curve_undoes_itself_across_its_range() {
        for curve in CURVES {
            for step in 0..=1000 {
                let encoded = f64::from(step) / 1000.0;

                assert!(
                    close(
                        curve.encoded(curve.decoded(encoded)),
                        encoded,
                        PQ_CODE_OF_NO_LIGHT * 1.01
                    ),
                    "{curve:?} at {encoded}"
                );
            }
        }
    }

    #[test]
    fn every_curve_rises_and_never_turns_back() {
        for curve in CURVES {
            let mut before = curve.decoded(0.0);

            for step in 1..=1000 {
                let now = curve.decoded(f64::from(step) / 1000.0);

                assert!(now > before, "{curve:?} at step {step}");

                before = now;
            }
        }
    }

    #[test]
    fn pq_encodes_no_light_just_above_its_lowest_code() {
        assert!(close(Transfer::Pq.encoded(0.0), PQ_CODE_OF_NO_LIGHT, 1e-12));
        assert!(Transfer::Pq.decoded(0.0).abs() < 1e-300);
    }

    #[test]
    fn a_step_of_ten_bits_of_pq_parts_light_by_under_one_percent_above_a_hundred_nits() {
        let step_of_ten_bits = 1.0 / 1023.0;
        let parted_at = |nits: f64| {
            let code = Transfer::Pq.encoded(nits / Transfer::PQ_PEAK_NITS);

            Transfer::Pq.decoded(code + step_of_ten_bits) / Transfer::Pq.decoded(code) - 1.0
        };

        for nits in [100.0, 203.0, 1000.0, 4000.0] {
            assert!((0.008..0.01).contains(&parted_at(nits)), "{nits}");
        }

        assert!(parted_at(1.0) > 0.019);
        assert!(parted_at(0.1) > 0.037);
    }

    #[test]
    fn srgb_decodes_to_the_values_of_iec_61966_2_1() {
        assert!(close(Transfer::Srgb.decoded(0.040_45), 0.003_130_8, 1e-7));
        assert!(close(Transfer::Srgb.decoded(0.5), 0.214_041_14, 1e-8));
        assert!(close(
            Transfer::Srgb.decoded(128.0 / 255.0),
            0.215_860_5,
            1e-7
        ));
        assert!(close(Transfer::Srgb.encoded(0.18), 0.461_356_1, 1e-7));
    }

    #[test]
    fn srgb_meets_itself_where_its_two_pieces_join() {
        let below = Transfer::Srgb.decoded(0.040_45 - 1e-9);
        let above = Transfer::Srgb.decoded(0.040_45 + 1e-9);

        assert!(close(below, above, 1e-8));
    }

    #[test]
    fn srgb_and_gamma_22_are_two_curves_and_part_most_near_black() {
        let srgb = Transfer::Srgb.decoded(0.02);
        let power = Transfer::Gamma22.decoded(0.02);

        assert!(srgb > power * 5.0);
        assert!(close(Transfer::Gamma22.decoded(0.5), 0.217_637_64, 1e-8));
    }

    #[test]
    fn pq_puts_the_levels_of_bt_2100_and_bt_2408_where_they_are_published() {
        let nits = |nits: f64| nits / Transfer::PQ_PEAK_NITS;

        assert!(close(Transfer::Pq.encoded(nits(100.0)), 0.5081, 1e-4));
        assert!(close(Transfer::Pq.encoded(nits(203.0)), 0.5807, 1e-4));
        assert!(close(Transfer::Pq.encoded(nits(1000.0)), 0.7518, 1e-4));
        assert!(close(Transfer::Pq.encoded(nits(4000.0)), 0.9026, 1e-4));
        assert!(close(
            Transfer::Pq.decoded(0.5) * Transfer::PQ_PEAK_NITS,
            92.2457,
            1e-3
        ));
    }

    #[test]
    fn a_colour_outside_the_range_keeps_its_sign_through_a_mirrored_curve() {
        for curve in [Transfer::Srgb, Transfer::Gamma22] {
            let decoded = curve.decoded(-0.5);

            assert!(close(decoded, -curve.decoded(0.5), 1e-15));
            assert!(close(curve.encoded(decoded), -0.5, 1e-12));
            assert!(curve.decoded(1.25) > 1.0);
        }
    }

    #[test]
    fn pq_holds_what_lies_outside_its_range_at_its_ends() {
        assert!(close(
            Transfer::Pq.encoded(-1.0),
            Transfer::Pq.encoded(0.0),
            1e-15
        ));
        assert!(close(Transfer::Pq.encoded(2.0), 1.0, 1e-15));
        assert!(close(Transfer::Pq.decoded(1.5), 1.0, 1e-15));
        assert!(Transfer::Pq.decoded(-0.5).abs() < 1e-15);
    }

    #[test]
    fn nothing_that_is_not_a_number_comes_out_of_a_finite_input() {
        for curve in CURVES {
            for value in [-10.0, -1.0, -1e-30, 0.0, 1e-30, 0.5, 1.0, 10.0, 1e30] {
                assert!(
                    curve.decoded(value).is_finite(),
                    "{curve:?} decoding {value}"
                );
                assert!(
                    curve.encoded(value).is_finite(),
                    "{curve:?} encoding {value}"
                );
            }
        }
    }
}
