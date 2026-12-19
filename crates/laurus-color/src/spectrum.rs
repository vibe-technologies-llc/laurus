const PLANCK_TIMES_LIGHT_OVER_BOLTZMANN: f64 = 1.438_776_877e7;
const SHORTEST: f64 = 360.0;
const LONGEST: f64 = 830.0;

struct Lobe {
    strength: f64,
    centre: f64,
    below: f64,
    above: f64,
}

const fn lobe(strength: f64, centre: f64, below: f64, above: f64) -> Lobe {
    Lobe {
        strength,
        centre,
        below,
        above,
    }
}

const SEEN: [&[Lobe]; 3] = [
    &[
        lobe(1.056, 599.8, 37.9, 31.0),
        lobe(0.362, 442.0, 16.0, 26.7),
        lobe(-0.065, 501.1, 20.4, 26.2),
    ],
    &[
        lobe(0.821, 568.8, 46.9, 40.5),
        lobe(0.286, 530.9, 16.3, 31.1),
    ],
    &[
        lobe(1.217, 437.0, 11.8, 36.0),
        lobe(0.681, 459.0, 26.0, 13.8),
    ],
];

impl Lobe {
    fn at(&self, nanometres: f64) -> f64 {
        let spread = if nanometres < self.centre {
            self.below
        } else {
            self.above
        };
        let away = (nanometres - self.centre) / spread;

        self.strength * (-0.5 * away * away).exp()
    }
}

pub fn seen(nanometres: f64) -> [f64; 3] {
    SEEN.map(|lobes| lobes.iter().map(|lobe| lobe.at(nanometres)).sum())
}

pub fn of_a_black_body(kelvin: f64, nanometres: f64) -> f64 {
    let exponent = PLANCK_TIMES_LIGHT_OVER_BOLTZMANN / (nanometres * kelvin);

    (nanometres / 560.0).powi(-5) / (exponent.exp() - 1.0)
}

pub fn gathered(spectrum: impl Fn(f64) -> f64, from: f64, to: f64) -> [f64; 3] {
    let from = from.max(SHORTEST);
    let to = to.min(LONGEST);

    let steps = (to - from).max(0.0).round() as u32;
    let mut xyz = [0.0; 3];

    for step in 0..steps {
        let nanometres = from + (f64::from(step) + 0.5) * (to - from) / f64::from(steps);
        let strength = spectrum(nanometres);

        for (sum, part) in xyz.iter_mut().zip(seen(nanometres)) {
            *sum += part * strength;
        }
    }

    xyz
}

pub fn whole(spectrum: impl Fn(f64) -> f64) -> [f64; 3] {
    gathered(spectrum, SHORTEST, LONGEST)
}

#[cfg(test)]
mod tests {
    use super::whole;

    #[test]
    fn an_even_spectrum_is_neither_warm_nor_cold() {
        let [x, y, z] = whole(|_| 1.0);

        let sum = x + y + z;

        assert!((x / sum - 1.0 / 3.0).abs() < 0.003, "{}", x / sum);
        assert!((y / sum - 1.0 / 3.0).abs() < 0.003, "{}", y / sum);
    }
}
