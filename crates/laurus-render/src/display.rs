use laurus_color::{ImageDescription, Primaries, Transfer};

use crate::shaders::Display;

const LARGEST_HALF_FLOAT: f64 = 65_504.0;

fn largest_signal(transfer: Transfer) -> f64 {
    match transfer {
        Transfer::Linear => LARGEST_HALF_FLOAT,
        Transfer::Srgb | Transfer::Gamma22 | Transfer::Pq => 1.0,
    }
}

impl Display {
    pub fn dithered_in(self, bits_of_a_channel: Option<u32>, frame: u32) -> Self {
        Self {
            step_of_the_code: bits_of_a_channel.map_or(0.0, step_of_a_code),
            frame,
            ..self
        }
    }

    pub fn grained(self, strength: f32, frame: u32) -> Self {
        Self {
            grain: strength,
            frame,
            ..self
        }
    }
}

fn step_of_a_code(bits: u32) -> f32 {
    1.0 / ((1_u64 << bits) - 1) as f32
}

pub fn display_for(pixels: &ImageDescription) -> Option<Display> {
    display_seen_under(pixels, None)
}

pub fn display_seen_under(pixels: &ImageDescription, white: Option<f32>) -> Option<Display> {
    let from_working = Primaries::WORKING.adapted_to(pixels.primaries)?;
    let from_working = match white {
        Some(kelvin) => from_working * Primaries::WORKING.seen_under(f64::from(kelvin))?,
        None => from_working,
    };
    let nits_of_one = match pixels.transfer {
        Transfer::Pq => Transfer::PQ_PEAK_NITS,
        Transfer::Linear | Transfer::Srgb | Transfer::Gamma22 => pixels.luminances.maximum,
    };

    let peak = pixels
        .peak()
        .min(nits_of_one * largest_signal(pixels.transfer));
    let reference = pixels.luminances.reference.min(peak);
    let [first, second, third] = from_working.rows;

    let display = Display {
        encoded_from_working: [
            [first[0] as f32, second[0] as f32, third[0] as f32],
            [first[1] as f32, second[1] as f32, third[1] as f32],
            [first[2] as f32, second[2] as f32, third[2] as f32],
        ],
        signal_of_reference_white: (reference / nits_of_one) as f32,
        signal_of_peak: (peak / nits_of_one) as f32,
        headroom: (peak / reference) as f32,
        transfer: pixels.transfer.in_a_shader(),
        step_of_the_code: 0.0,
        frame: 0,
        grain: 0.0,
    };
    let finite = [
        display.signal_of_reference_white,
        display.signal_of_peak,
        display.headroom,
    ]
    .iter()
    .all(|value| value.is_finite() && *value > 0.0);

    finite.then_some(display)
}

#[cfg(test)]
mod tests {
    use laurus_color::{Chromaticity, ImageDescription, Luminances, Primaries, Transfer, Volume};

    use super::{display_for, step_of_a_code};

    fn hdr(transfer: Transfer) -> ImageDescription {
        ImageDescription {
            primaries: Primaries::BT2020,
            transfer,
            luminances: Luminances {
                minimum: 0.01,
                maximum: 1000.0,
                reference: 250.0,
            },
            target: Some(Volume {
                primaries: Primaries::DISPLAY_P3,
                minimum: 0.01,
                maximum: 750.0,
            }),
        }
    }

    fn close(found: f32, wanted: f32) -> bool {
        (found - wanted).abs() < 1e-6
    }

    #[test]
    fn a_step_is_one_code_of_the_bits_a_channel_has() {
        assert!(close(step_of_a_code(8), 1.0 / 255.0));
        assert!(close(step_of_a_code(10), 1.0 / 1023.0));
    }

    #[test]
    fn only_a_target_counted_in_bits_is_given_a_step_and_every_frame_its_number() {
        let display = display_for(&ImageDescription::UNDESCRIBED).expect("a display");

        let bytes = display.dithered_in(Some(8), 5);
        let floats = display.dithered_in(None, 5);

        assert!(close(bytes.step_of_the_code, 1.0 / 255.0));
        assert_eq!(bytes.frame, 5);
        assert_eq!(floats.step_of_the_code, 0.0);
        assert_eq!(floats.frame, 5);
        assert_eq!(display.step_of_the_code, 0.0);
    }

    #[test]
    fn what_is_undescribed_puts_reference_white_at_the_top_of_the_signal() {
        let display = display_for(&ImageDescription::UNDESCRIBED).expect("a display");

        assert!(close(display.signal_of_reference_white, 1.0));
        assert!(close(display.signal_of_peak, 1.0));
        assert!(close(display.headroom, 1.0));
        assert_eq!(display.transfer, Transfer::Gamma22.in_a_shader());
    }

    #[test]
    fn a_power_curve_reaches_one_at_the_brightest_the_description_holds() {
        let display = display_for(&hdr(Transfer::Gamma22)).expect("a display");

        assert!(close(display.signal_of_reference_white, 0.25));
        assert!(close(display.signal_of_peak, 0.75));
        assert!(close(display.headroom, 3.0));
    }

    #[test]
    fn pq_counts_from_its_own_peak_whatever_the_display_reaches() {
        let display = display_for(&hdr(Transfer::Pq)).expect("a display");

        assert!(close(display.signal_of_reference_white, 0.025));
        assert!(close(display.signal_of_peak, 0.075));
        assert!(close(display.headroom, 3.0));
        assert_eq!(display.transfer, Transfer::Pq.in_a_shader());
    }

    #[test]
    fn extended_linear_counts_one_at_its_maximum_and_goes_on_past_it_to_the_peak() {
        let scrgb = ImageDescription {
            primaries: Primaries::BT709,
            transfer: Transfer::Linear,
            luminances: Luminances {
                minimum: 0.0,
                maximum: 80.0,
                reference: 80.0,
            },
            target: Some(Volume {
                primaries: Primaries::DISPLAY_P3,
                minimum: 0.01,
                maximum: 800.0,
            }),
        };

        let display = display_for(&scrgb).expect("a display");

        assert!(close(display.signal_of_reference_white, 1.0));
        assert!(close(display.signal_of_peak, 10.0));
        assert!(close(display.headroom, 10.0));
        assert_eq!(display.transfer, Transfer::Linear.in_a_shader());
    }

    #[test]
    fn extended_linear_is_held_to_what_a_half_float_holds() {
        let far_past_one = ImageDescription {
            transfer: Transfer::Linear,
            luminances: Luminances {
                minimum: 0.0001,
                maximum: 1.0,
                reference: 1.0,
            },
            target: Some(Volume {
                primaries: Primaries::BT2020,
                minimum: 0.0001,
                maximum: 1_000_000.0,
            }),
            ..hdr(Transfer::Linear)
        };

        let display = display_for(&far_past_one).expect("a display");

        assert!(close(display.signal_of_peak, 65_504.0));
        assert!(close(display.headroom, 65_504.0));
    }

    #[test]
    fn a_reference_white_brighter_than_the_display_lands_on_its_peak() {
        let dim = ImageDescription {
            luminances: Luminances {
                minimum: 0.1,
                maximum: 150.0,
                reference: 203.0,
            },
            target: None,
            ..hdr(Transfer::Gamma22)
        };
        let display = display_for(&dim).expect("a display");

        assert!(close(display.signal_of_reference_white, 1.0));
        assert!(close(display.headroom, 1.0));
    }

    #[test]
    fn the_matrix_is_stored_a_column_at_a_time_and_keeps_white_white() {
        let nearly_d65 = Primaries {
            white: Chromaticity::at(0.313_477, 0.329_102),
            ..Primaries::BT709
        };
        let narrow = ImageDescription {
            primaries: nearly_d65,
            ..ImageDescription::UNDESCRIBED
        };

        let display = display_for(&narrow).expect("a display");
        let derived = Primaries::WORKING.adapted_to(nearly_d65).expect("a matrix");
        let columns = display.encoded_from_working;

        let white = columns.iter().fold([0.0_f32; 3], |sum, column| {
            [sum[0] + column[0], sum[1] + column[1], sum[2] + column[2]]
        });

        assert!(
            white.iter().all(|part| (part - 1.0).abs() < 1e-5),
            "{white:?}"
        );

        assert!(close(columns[1][0], derived.rows[0][1] as f32));
        assert!(close(columns[0][2], derived.rows[2][0] as f32));
    }

    #[test]
    fn pixels_whose_primaries_span_nothing_have_no_display() {
        let flat = ImageDescription {
            primaries: Primaries {
                green: Primaries::BT709.red,
                ..Primaries::BT709
            },
            ..ImageDescription::UNDESCRIBED
        };

        assert_eq!(display_for(&flat), None);
    }
}
