use laurus_color::{ImageDescription, Transfer};

use crate::display::display_for;

pub fn encoding_for(preferred: &ImageDescription, passed_through: bool) -> ImageDescription {
    if !passed_through {
        return ImageDescription::UNDESCRIBED;
    }

    let encoded = match preferred.transfer {
        Transfer::Linear => ImageDescription {
            transfer: Transfer::Gamma22,
            ..*preferred
        },
        Transfer::Srgb | Transfer::Gamma22 | Transfer::Pq => *preferred,
    };

    if display_for(&encoded).is_some() {
        encoded
    } else {
        ImageDescription::UNDESCRIBED
    }
}

#[cfg(test)]
mod tests {
    use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};

    use super::encoding_for;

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
    fn a_preference_that_cannot_be_encoded_for_is_not_followed() {
        let flat = ImageDescription {
            primaries: Primaries {
                green: Primaries::BT2020.red,
                ..Primaries::BT2020
            },
            ..preferring(Transfer::Pq)
        };

        assert_eq!(encoding_for(&flat, true), ImageDescription::UNDESCRIBED);
    }
}
