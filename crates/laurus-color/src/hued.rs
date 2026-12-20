const DEGREES_OF_A_SIXTH: f64 = 60.0;
const SIXTHS: f64 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hued {
    pub degrees: f64,
    pub saturation: f64,
    pub value: f64,
}

impl Hued {
    pub fn of(signal: [f64; 3]) -> Self {
        let [red, green, blue] = signal;

        let brightest = red.max(green).max(blue);
        let apart = brightest - red.min(green).min(blue);

        if brightest <= 0.0 || apart <= 0.0 {
            return Self {
                degrees: 0.0,
                saturation: 0.0,
                value: brightest.max(0.0),
            };
        }

        let sixths = if brightest == red {
            (green - blue) / apart
        } else if brightest == green {
            (blue - red) / apart + 2.0
        } else {
            (red - green) / apart + 4.0
        };

        Self {
            degrees: sixths.rem_euclid(SIXTHS) * DEGREES_OF_A_SIXTH,
            saturation: apart / brightest,
            value: brightest,
        }
    }

    pub fn signal(self) -> [f64; 3] {
        let sixths = self.degrees / DEGREES_OF_A_SIXTH;

        [5.0, 3.0, 1.0].map(|ahead| {
            let along = (sixths + ahead).rem_euclid(SIXTHS);
            let taken = along.min(4.0 - along).clamp(0.0, 1.0);

            self.value * (1.0 - self.saturation * taken)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Hued;

    const PUBLISHED: [([f64; 3], [f64; 3]); 13] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 1.0]),
        ([0.75, 0.75, 0.0], [60.0, 1.0, 0.75]),
        ([0.5, 0.5, 1.0], [240.0, 0.5, 1.0]),
        ([0.628, 0.643, 0.142], [61.8, 0.779, 0.643]),
        ([0.255, 0.104, 0.918], [251.1, 0.887, 0.918]),
        ([0.116, 0.675, 0.255], [134.9, 0.828, 0.675]),
        ([0.941, 0.785, 0.053], [49.5, 0.944, 0.941]),
        ([0.704, 0.187, 0.897], [283.7, 0.792, 0.897]),
        ([0.931, 0.463, 0.316], [14.3, 0.661, 0.931]),
        ([0.998, 0.974, 0.532], [56.9, 0.467, 0.998]),
        ([0.099, 0.795, 0.591], [162.4, 0.875, 0.795]),
        ([0.211, 0.149, 0.597], [248.3, 0.750, 0.597]),
        ([0.495, 0.493, 0.721], [240.5, 0.316, 0.721]),
    ];

    fn close(found: [f64; 3], published: [f64; 3], tolerance: [f64; 3]) -> bool {
        (0..3).all(|part| (found[part] - published[part]).abs() <= tolerance[part])
    }

    #[test]
    fn a_colour_has_the_hue_saturation_and_value_published_of_it() {
        for (signal, published) in PUBLISHED {
            let hued = Hued::of(signal);
            let found = [hued.degrees, hued.saturation, hued.value];

            assert!(
                close(found, published, [0.051, 0.00051, 1e-12]),
                "{hued:?} of {signal:?}"
            );
        }
    }

    #[test]
    fn a_colour_comes_back_from_its_hue_and_every_hue_lies_within_the_cube() {
        for (signal, _) in PUBLISHED {
            assert!(
                close(Hued::of(signal).signal(), signal, [1e-12; 3]),
                "{signal:?}"
            );
        }

        for degrees in (0..=360).map(f64::from) {
            let purest = Hued {
                degrees,
                saturation: 1.0,
                value: 1.0,
            }
            .signal();

            assert!(purest.contains(&0.0), "{degrees} {purest:?}");
            assert!(purest.contains(&1.0), "{degrees} {purest:?}");
        }
    }

    #[test]
    fn what_is_grey_or_black_has_no_saturation_and_no_hue() {
        let grey = Hued::of([0.4; 3]);

        assert_eq!([grey.degrees, grey.saturation, grey.value], [0.0, 0.0, 0.4]);
        assert_eq!(Hued::of([0.0; 3]), Hued::default());
    }
}
