use crate::{matrix::Matrix, primaries::Primaries};

const CONES_OF_SMITH_AND_POKORNY: Matrix = Matrix::of_rows([
    [0.15514, 0.54312, -0.03286],
    [-0.15514, 0.45684, 0.03286],
    [0.0, 0.0, 0.01608],
]);

const RED: usize = 0;
const BLUE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dichromacy {
    Protan,
    Deutan,
    Tritan,
}

struct Lacks {
    cone: usize,
    seen_alike: usize,
    told_apart_by: usize,
}

impl Dichromacy {
    pub const ALL: [Self; 3] = [Self::Protan, Self::Deutan, Self::Tritan];

    const fn lacks(self) -> Lacks {
        match self {
            Self::Protan => Lacks {
                cone: 0,
                seen_alike: BLUE,
                told_apart_by: BLUE,
            },
            Self::Deutan => Lacks {
                cone: 1,
                seen_alike: BLUE,
                told_apart_by: BLUE,
            },
            Self::Tritan => Lacks {
                cone: 2,
                seen_alike: RED,
                told_apart_by: RED,
            },
        }
    }

    fn cone_stood_in_for(self, cones: Matrix) -> Option<[f64; 3]> {
        let Lacks {
            cone, seen_alike, ..
        } = self.lacks();
        let [first, second] = [(cone + 1) % 3, (cone + 2) % 3];

        let white = cones * [1.0; 3];
        let anchor = cones.rows.map(|row| row[seen_alike]);

        let across = white[first] * anchor[second] - anchor[first] * white[second];
        let of_the_first = (white[cone] * anchor[second] - anchor[cone] * white[second]) / across;
        let of_the_second = (white[first] * anchor[cone] - anchor[first] * white[cone]) / across;

        let mut stands_in = [0.0; 3];

        stands_in[first] = of_the_first;
        stands_in[second] = of_the_second;

        stands_in
            .iter()
            .all(|share| share.is_finite())
            .then_some(stands_in)
    }

    fn seen_on_a_display(self) -> Option<Matrix> {
        let cones = CONES_OF_SMITH_AND_POKORNY * Primaries::BT709.to_xyz()?;

        let mut with_one_stood_in_for = Matrix::IDENTITY;

        with_one_stood_in_for.rows[self.lacks().cone] = self.cone_stood_in_for(cones)?;

        Some(cones.inverse()? * with_one_stood_in_for * cones)
    }

    fn helped_on_a_display(self, strength: f64) -> Option<Matrix> {
        let Lacks {
            cone,
            told_apart_by,
            ..
        } = self.lacks();
        let cones = CONES_OF_SMITH_AND_POKORNY * Primaries::BT709.to_xyz()?;
        let weights = Primaries::BT709.luminance_weights()?;

        let stands_in = self.cone_stood_in_for(cones)?;
        let not_told = [0, 1, 2].map(|primary| {
            let stood_in_for: f64 = (0..3)
                .map(|other| stands_in[other] * cones.rows[other][primary])
                .sum();

            cones.rows[cone][primary] - stood_in_for
        });
        let most_confused = not_told[if cone == BLUE { BLUE } else { RED }];

        let shifts = [0, 1, 2].map(|part| {
            let axis = f64::from(u8::from(part == told_apart_by));

            (axis - weights[told_apart_by]) / (1.0 - weights[told_apart_by])
        });

        let mut helped = Matrix::IDENTITY;

        for (row, shift) in helped.rows.iter_mut().zip(shifts) {
            for (entry, lost) in row.iter_mut().zip(not_told) {
                *entry += strength.clamp(0.0, 1.0) * shift * lost / most_confused;
            }
        }

        Some(helped)
    }

    pub fn sees(self, primaries: Primaries) -> Option<Matrix> {
        in_the_light_of(primaries, self.seen_on_a_display()?)
    }

    pub fn is_helped_by(self, strength: f64, primaries: Primaries) -> Option<Matrix> {
        in_the_light_of(primaries, self.helped_on_a_display(strength)?)
    }
}

fn in_the_light_of(primaries: Primaries, on_a_display: Matrix) -> Option<Matrix> {
    let from_a_display = Primaries::BT709.adapted_to(primaries)?;

    Some(from_a_display * on_a_display * from_a_display.inverse()?)
}

#[cfg(test)]
mod tests {
    use super::{CONES_OF_SMITH_AND_POKORNY, Dichromacy};
    use crate::{matrix::Matrix, primaries::Primaries};

    const DISPLAY_OF_VIENOT_BRETTEL_AND_MOLLON: Matrix = Matrix::of_rows([
        [40.9568, 35.5041, 17.9167],
        [21.3389, 70.6743, 7.98680],
        [1.86297, 11.4620, 91.2367],
    ]);
    const THEIR_CONES: [[f64; 3]; 3] = [
        [17.8824, 43.5161, 4.11935],
        [3.45565, 27.1554, 3.86714],
        [0.0299566, 0.184309, 1.46709],
    ];
    const SPACES: [Primaries; 3] = [Primaries::BT709, Primaries::DISPLAY_P3, Primaries::WORKING];

    fn near(found: [f64; 3], wanted: [f64; 3], tolerance: f64) -> bool {
        found
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| (found - wanted).abs() < tolerance)
    }

    fn apart(one: [f64; 3], other: [f64; 3]) -> f64 {
        one.iter()
            .zip(other)
            .map(|(one, other)| (one.max(0.0).cbrt() - other.max(0.0).cbrt()).powi(2))
            .sum::<f64>()
            .sqrt()
    }

    #[test]
    fn the_cone_that_is_missing_is_stood_in_for_as_vienot_brettel_and_mollon_published() {
        let cones = CONES_OF_SMITH_AND_POKORNY * DISPLAY_OF_VIENOT_BRETTEL_AND_MOLLON;

        for (found, published) in cones.rows.iter().zip(THEIR_CONES) {
            assert!(near(*found, published, 2e-4), "{found:?} {published:?}");
        }

        for (dichromacy, published) in [
            (Dichromacy::Protan, [0.0, 2.02344, -2.52581]),
            (Dichromacy::Deutan, [0.494207, 0.0, 1.24827]),
            (Dichromacy::Tritan, [-0.0122449, 0.0720345, 0.0]),
        ] {
            let found = dichromacy.cone_stood_in_for(cones).expect("a cone");

            assert!(near(found, published, 1e-4), "{dichromacy:?} {found:?}");
        }
    }

    #[test]
    fn grey_is_seen_as_grey_and_stays_so_when_it_is_helped() {
        for (dichromacy, primaries) in Dichromacy::ALL
            .into_iter()
            .flat_map(|one| SPACES.map(|primaries| (one, primaries)))
        {
            let sees = dichromacy.sees(primaries).expect("what is seen");
            let helped = dichromacy.is_helped_by(1.0, primaries).expect("a help");

            assert!(near(sees * [0.5; 3], [0.5; 3], 1e-9), "{dichromacy:?}");
            assert!(near(helped * [0.5; 3], [0.5; 3], 1e-9), "{dichromacy:?}");
        }
    }

    #[test]
    fn what_is_helped_is_as_light_as_it_was_and_with_no_strength_what_it_was() {
        let light = [0.7, 0.2, 0.4];

        for (dichromacy, primaries) in Dichromacy::ALL
            .into_iter()
            .flat_map(|one| SPACES.map(|primaries| (one, primaries)))
        {
            let weights = primaries.luminance_weights().expect("weights");
            let luminance = |light: [f64; 3]| -> f64 {
                light.iter().zip(weights).map(|(part, by)| part * by).sum()
            };
            let helped = dichromacy.is_helped_by(0.8, primaries).expect("a help");
            let left_alone = dichromacy.is_helped_by(0.0, primaries).expect("no help");

            assert!((luminance(helped * light) - luminance(light)).abs() < 1e-9);
            assert!(near(left_alone * light, light, 1e-12));
            assert!(!near(helped * light, light, 0.02));
        }
    }

    #[test]
    fn a_colour_is_helped_alike_in_whichever_primaries_it_is_held() {
        let light = [0.7, 0.2, 0.4];

        for dichromacy in Dichromacy::ALL {
            let here = dichromacy
                .is_helped_by(0.6, Primaries::BT709)
                .expect("a help");
            let there = dichromacy
                .is_helped_by(0.6, Primaries::WORKING)
                .expect("a help");
            let goes = Primaries::BT709.to(Primaries::WORKING).expect("a matrix");

            assert!(near(goes * (here * light), there * (goes * light), 1e-12));
        }
    }

    #[test]
    fn colours_that_look_alike_are_told_apart_the_better_the_stronger_the_help() {
        let red_and_green = [[0.60, 0.05, 0.02], [0.10, 0.20, 0.02]];
        let blue_and_green = [[0.05, 0.20, 0.45], [0.05, 0.24, 0.10]];

        for (dichromacy, [one, other]) in [
            (Dichromacy::Protan, red_and_green),
            (Dichromacy::Deutan, red_and_green),
            (Dichromacy::Tritan, blue_and_green),
        ] {
            let sees = dichromacy.sees(Primaries::BT709).expect("what is seen");
            let told_apart_at = |strength: f64| {
                let helped = dichromacy
                    .is_helped_by(strength, Primaries::BT709)
                    .expect("a help");

                apart(sees * (helped * one), sees * (helped * other))
            };
            let [never, some, all] = [0.0, 0.5, 1.0].map(told_apart_at);

            assert!(some > never * 1.5, "{dichromacy:?} {never} {some}");
            assert!(all > some, "{dichromacy:?} {some} {all}");
        }
    }
}
