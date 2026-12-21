use laurus_color::{ImageDescription, Transfer};
use laurus_vk::Carries;

use crate::display::display_for;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passing {
    Described,
    Through,
    ThroughPastOne,
}

pub fn encoding_for(preferred: &ImageDescription, passing: Passing) -> ImageDescription {
    let encoded = match (passing, preferred.transfer) {
        (Passing::Described, _) => return ImageDescription::UNDESCRIBED,
        (Passing::Through, Transfer::Linear) => ImageDescription {
            transfer: Transfer::Gamma22,
            ..*preferred
        },
        (Passing::Through | Passing::ThroughPastOne, _) => *preferred,
    };

    if display_for(&encoded).is_some() {
        encoded
    } else {
        ImageDescription::UNDESCRIBED
    }
}

pub fn carried(pixels: &ImageDescription) -> Carries {
    match pixels.transfer {
        Transfer::Linear => Carries::PastOne,
        Transfer::Srgb | Transfer::Gamma22 | Transfer::Pq => Carries::UpToOne,
    }
}

#[cfg(test)]
mod tests {
    use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};
    use laurus_vk::Carries;

    use super::{Passing, carried, encoding_for};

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
        for passing in [Passing::Through, Passing::ThroughPastOne] {
            for transfer in [Transfer::Gamma22, Transfer::Srgb, Transfer::Pq] {
                assert_eq!(
                    encoding_for(&preferring(transfer), passing),
                    preferring(transfer)
                );
            }
        }
    }

    #[test]
    fn linear_light_is_encoded_as_it_stands_where_values_past_one_are_carried() {
        let encoded = encoding_for(&preferring(Transfer::Linear), Passing::ThroughPastOne);

        assert_eq!(encoded, preferring(Transfer::Linear));
        assert_eq!(carried(&encoded), Carries::PastOne);
    }

    #[test]
    fn linear_light_is_not_put_into_a_format_that_holds_no_more_than_one() {
        let encoded = encoding_for(&preferring(Transfer::Linear), Passing::Through);

        assert_eq!(encoded, preferring(Transfer::Gamma22));
        assert_eq!(carried(&encoded), Carries::UpToOne);
    }

    #[test]
    fn only_linear_light_asks_for_values_past_one() {
        for transfer in [Transfer::Gamma22, Transfer::Srgb, Transfer::Pq] {
            assert_eq!(carried(&preferring(transfer)), Carries::UpToOne);
        }

        assert_eq!(carried(&ImageDescription::UNDESCRIBED), Carries::UpToOne);
    }

    #[test]
    fn pixels_the_driver_describes_are_what_an_undescribed_surface_is_taken_for() {
        for transfer in [Transfer::Pq, Transfer::Linear] {
            assert_eq!(
                encoding_for(&preferring(transfer), Passing::Described),
                ImageDescription::UNDESCRIBED
            );
        }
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

        for passing in [Passing::Through, Passing::ThroughPastOne] {
            assert_eq!(encoding_for(&flat, passing), ImageDescription::UNDESCRIBED);
        }
    }
}
