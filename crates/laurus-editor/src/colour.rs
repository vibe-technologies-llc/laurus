use egui::Color32;
use laurus_color::{Gamut, Hued, ImageDescription, Primaries, Transfer};

const HALVINGS_TO_AN_EDGE: usize = 12;
const DIGITS_KEPT: f64 = 1e4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shades {
    pub panel: Gamut,
    pub display: Gamut,
}

impl Shades {
    pub fn on(display: &ImageDescription) -> Option<Self> {
        let panel = Gamut::of(Primaries::BT709, 1.0)?;

        Some(Self {
            panel,
            display: Gamut::shown_by(display).unwrap_or(panel),
        })
    }

    pub fn drawn(&self, working: [f64; 3]) -> Color32 {
        let [red, green, blue] = self
            .panel
            .nearest(working)
            .map(|part| (Transfer::Srgb.encoded(part) * 255.0).round() as u8);

        Color32::from_rgb(red, green, blue)
    }
}

pub fn hued(working: [f64; 3]) -> Hued {
    Hued::of(working.map(|part| Transfer::Srgb.encoded(part)))
}

pub fn lit(hued: Hued) -> [f64; 3] {
    hued.signal().map(|part| Transfer::Srgb.decoded(part))
}

pub fn kept(hued: Hued) -> [f64; 3] {
    lit(hued).map(|part| (part.clamp(0.0, 1.0) * DIGITS_KEPT).round() / DIGITS_KEPT)
}

pub fn most_saturated_within(gamut: &Gamut, degrees: f64, value: f64) -> f64 {
    let holds = |saturation| {
        gamut.holds(lit(Hued {
            degrees,
            saturation,
            value,
        }))
    };

    if holds(1.0) {
        return 1.0;
    }

    let [within, _] = (0..HALVINGS_TO_AN_EDGE).fold([0.0, 1.0], |[within, past], _| {
        let middle = f64::midpoint(within, past);

        if holds(middle) {
            [middle, past]
        } else {
            [within, middle]
        }
    });

    within
}

#[cfg(test)]
mod tests {
    use egui::Color32;
    use laurus_color::{Hued, ImageDescription, Primaries};

    use super::{Shades, hued, kept, lit, most_saturated_within};

    const WIDE: ImageDescription = ImageDescription {
        primaries: Primaries::DISPLAY_P3,
        ..ImageDescription::UNDESCRIBED
    };

    fn shades() -> Shades {
        Shades::on(&WIDE).expect("shades")
    }

    #[test]
    fn every_colour_a_field_may_hold_is_reached_and_kept_to_its_last_digit() {
        for colour in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0; 3],
            [0.0; 3],
            [0.0123, 0.9876, 0.4321],
            [0.0001, 0.0002, 0.0001],
            [0.16, 0.16, 0.2],
        ] {
            assert_eq!(kept(hued(colour)), colour);
        }
    }

    #[test]
    fn what_lies_past_bt709_is_drawn_paler_and_what_lies_within_as_it_is() {
        let shades = shades();

        assert_eq!(shades.drawn([1.0; 3]), Color32::WHITE);
        assert_eq!(shades.drawn([0.0; 3]), Color32::BLACK);
        assert_eq!(
            shades.drawn([0.6274, 0.0691, 0.0164]),
            Color32::from_rgb(255, 0, 0)
        );

        let [red, green, blue, _] = shades.drawn([1.0, 0.0, 0.0]).to_array();

        assert_eq!([red, green], [255, 0]);
        assert!(blue > 50, "{blue}");
    }

    #[test]
    fn one_edge_parts_what_a_gamut_holds_from_what_it_does_not_along_every_row() {
        let shades = shades();

        for degrees in (0..360).step_by(15).map(f64::from) {
            for value in (1..=20).map(|step| f64::from(step) / 20.0) {
                let [panel, display] = [shades.panel, shades.display].map(|gamut| {
                    let edge = most_saturated_within(&gamut, degrees, value);

                    for saturation in (0..=100).map(|step| f64::from(step) / 100.0) {
                        let colour = lit(Hued {
                            degrees,
                            saturation,
                            value,
                        });

                        assert!(
                            gamut.holds(colour) == (saturation <= edge)
                                || (saturation - edge).abs() < 1e-3,
                            "{degrees} {saturation} {value}, {edge}"
                        );
                    }

                    edge
                });

                assert!(panel <= display + 1e-3, "{degrees} {value}");
            }
        }
    }
}
