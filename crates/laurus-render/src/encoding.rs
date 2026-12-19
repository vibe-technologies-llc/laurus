use laurus_color::{ImageDescription, Transfer};

const OPAQUE: f32 = 1.0;

pub fn encoding_for(preferred: &ImageDescription, passed_through: bool) -> ImageDescription {
    if !passed_through {
        return ImageDescription::UNDESCRIBED;
    }

    match preferred.transfer {
        Transfer::Linear => ImageDescription {
            transfer: Transfer::Gamma22,
            ..*preferred
        },
        Transfer::Srgb | Transfer::Gamma22 | Transfer::Pq => *preferred,
    }
}

pub fn black_in(pixels: &ImageDescription) -> [f32; 4] {
    let black = pixels.transfer.encoded(0.0) as f32;

    [black, black, black, OPAQUE]
}

#[cfg(test)]
mod tests {
    use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};

    use super::{black_in, encoding_for};

    fn preferring(transfer: Transfer) -> ImageDescription {
        ImageDescription {
            primaries: Primaries::BT2020,
            transfer,
            luminances: Luminances {
                minimum: 0.01,
                maximum: 1000.0,
                reference: 203.0,
            },
            target: None,
        }
    }

    #[test]
    fn what_the_compositor_prefers_is_encoded_as_it_stands() {
        for transfer in [Transfer::Gamma22, Transfer::Srgb, Transfer::Pq] {
            assert_eq!(
                encoding_for(&preferring(transfer), true),
                preferring(transfer)
            );
        }
    }

    #[test]
    fn linear_light_is_not_put_into_a_format_that_holds_no_more_than_one() {
        let encoded = encoding_for(&preferring(Transfer::Linear), true);

        assert_eq!(encoded, preferring(Transfer::Gamma22));
    }

    #[test]
    fn pixels_the_driver_describes_are_what_an_undescribed_surface_is_taken_for() {
        assert_eq!(
            encoding_for(&preferring(Transfer::Pq), false),
            ImageDescription::UNDESCRIBED
        );
    }

    #[test]
    fn black_is_no_light_in_every_encoding_and_hides_nothing_behind_it() {
        for transfer in [Transfer::Gamma22, Transfer::Srgb, Transfer::Pq] {
            let [red, green, blue, alpha] = black_in(&preferring(transfer));

            assert!((0.0..1e-6).contains(&red), "{transfer:?}: {red}");
            assert!((red - green).abs() < f32::EPSILON && (red - blue).abs() < f32::EPSILON);
            assert!((alpha - 1.0).abs() < f32::EPSILON);
        }
    }
}
