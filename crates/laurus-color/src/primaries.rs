use crate::{
    matrix::Matrix,
    spectrum::{of_a_black_body, whole},
};

const KELVIN_OF_DAYLIGHT: f64 = 6504.0;
const COOLEST_THAT_GLOWS: f64 = 800.0;
const HOTTEST_TOLD_APART: f64 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chromaticity {
    pub x: f64,
    pub y: f64,
}

impl Chromaticity {
    pub const D65: Self = Self::at(0.3127, 0.3290);
    pub const OF_A_PROFILE: Self = Self::of_xyz([0.9642, 1.0, 0.8249]);

    const fn of_xyz([x, y, z]: [f64; 3]) -> Self {
        let sum = x + y + z;

        Self::at(x / sum, y / sum)
    }

    pub fn of_a_black_body(kelvin: f64) -> Self {
        let kelvin = kelvin.clamp(COOLEST_THAT_GLOWS, HOTTEST_TOLD_APART);
        let [x, y, z] = whole(|nanometres| of_a_black_body(kelvin, nanometres));

        let sum = x + y + z;

        Self::at(x / sum, y / sum)
    }

    pub const fn at(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn with_a_luminance_of_one(self) -> [f64; 3] {
        [self.x / self.y, 1.0, (1.0 - self.x - self.y) / self.y]
    }
}

const BRADFORD: Matrix = Matrix::of_rows([
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
]);

pub fn adaptation(from: Chromaticity, to: Chromaticity) -> Option<Matrix> {
    let seen = BRADFORD * from.with_a_luminance_of_one();
    let wanted = BRADFORD * to.with_a_luminance_of_one();

    let gains = [
        wanted[0] / seen[0],
        wanted[1] / seen[1],
        wanted[2] / seen[2],
    ];

    let adapted = BRADFORD.inverse()? * Matrix::IDENTITY.scaling_columns(gains) * BRADFORD;

    adapted
        .rows
        .iter()
        .flatten()
        .all(|entry| entry.is_finite())
        .then_some(adapted)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Primaries {
    pub red: Chromaticity,
    pub green: Chromaticity,
    pub blue: Chromaticity,
    pub white: Chromaticity,
}

impl Primaries {
    pub const BT709: Self = Self {
        red: Chromaticity::at(0.640, 0.330),
        green: Chromaticity::at(0.300, 0.600),
        blue: Chromaticity::at(0.150, 0.060),
        white: Chromaticity::D65,
    };
    pub const DISPLAY_P3: Self = Self {
        red: Chromaticity::at(0.680, 0.320),
        green: Chromaticity::at(0.265, 0.690),
        blue: Chromaticity::at(0.150, 0.060),
        white: Chromaticity::D65,
    };
    pub const BT2020: Self = Self {
        red: Chromaticity::at(0.708, 0.292),
        green: Chromaticity::at(0.170, 0.797),
        blue: Chromaticity::at(0.131, 0.046),
        white: Chromaticity::D65,
    };
    pub const SMPTE_170M: Self = Self {
        red: Chromaticity::at(0.630, 0.340),
        green: Chromaticity::at(0.310, 0.595),
        blue: Chromaticity::at(0.155, 0.070),
        white: Chromaticity::D65,
    };
    pub const BT470BG: Self = Self {
        red: Chromaticity::at(0.640, 0.330),
        green: Chromaticity::at(0.290, 0.600),
        blue: Chromaticity::at(0.150, 0.060),
        white: Chromaticity::D65,
    };
    pub const WORKING: Self = Self::BT2020;

    pub const fn numbered(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::BT709),
            5 => Some(Self::BT470BG),
            6 | 7 => Some(Self::SMPTE_170M),
            9 => Some(Self::BT2020),
            12 => Some(Self::DISPLAY_P3),
            _ => None,
        }
    }

    pub fn to_xyz(self) -> Option<Matrix> {
        let unscaled = Matrix::of_columns([
            self.red.with_a_luminance_of_one(),
            self.green.with_a_luminance_of_one(),
            self.blue.with_a_luminance_of_one(),
        ]);
        let scales = unscaled.inverse()? * self.white.with_a_luminance_of_one();

        let scaled = unscaled.scaling_columns(scales);

        scaled
            .rows
            .iter()
            .flatten()
            .all(|entry| entry.is_finite())
            .then_some(scaled)
    }

    pub fn from_xyz(self) -> Option<Matrix> {
        self.to_xyz()?.inverse()
    }

    pub fn to(self, other: Self) -> Option<Matrix> {
        (self.white == other.white).then_some(())?;

        Some(other.from_xyz()? * self.to_xyz()?)
    }

    pub fn adapted_to(self, other: Self) -> Option<Matrix> {
        let adapted = adaptation(self.white, other.white)?;

        Some(other.from_xyz()? * adapted * self.to_xyz()?)
    }

    pub fn light_of(self, chromaticity: Chromaticity) -> Option<[f64; 3]> {
        let Chromaticity { x, y } = chromaticity;

        if y <= 0.0 {
            return None;
        }

        Some(self.from_xyz()? * [x / y, 1.0, (1.0 - x - y) / y])
    }

    pub fn seen_under(self, kelvin: f64) -> Option<Matrix> {
        let adapted = adaptation(
            Chromaticity::of_a_black_body(kelvin),
            Chromaticity::of_a_black_body(KELVIN_OF_DAYLIGHT),
        )?;

        Some(self.from_xyz()? * adapted * self.to_xyz()?)
    }

    pub fn luminance_weights(self) -> Option<[f64; 3]> {
        self.to_xyz().map(|to_xyz| to_xyz.rows[1])
    }
}

#[cfg(test)]
mod tests {
    use super::{Chromaticity, Primaries, adaptation};
    use crate::matrix::Matrix;

    const D50: Chromaticity = Chromaticity::at(0.3457, 0.3585);

    fn within(tolerance: f64, found: Matrix, published: [[f64; 3]; 3]) -> bool {
        found
            .rows
            .iter()
            .flatten()
            .zip(published.iter().flatten())
            .all(|(found, published)| (found - published).abs() < tolerance)
    }

    #[test]
    fn a_black_body_is_as_warm_as_its_temperature_is_published_to_be() {
        for (kelvin, x, y) in [
            (2856.0, 0.4476, 0.4074),
            (5000.0, 0.3451, 0.3516),
            (6500.0, 0.3135, 0.3237),
        ] {
            let found = Chromaticity::of_a_black_body(kelvin);

            assert!((found.x - x).abs() < 1.5e-3, "{kelvin} {found:?}");
            assert!((found.y - y).abs() < 1.5e-3, "{kelvin} {found:?}");
        }

        let warm = Primaries::WORKING
            .light_of(Chromaticity::of_a_black_body(2700.0))
            .expect("light of a colour");
        let weights = Primaries::WORKING.luminance_weights().expect("weights");

        let luminance: f64 = warm.iter().zip(weights).map(|(part, by)| part * by).sum();

        assert!(warm[0] > warm[1] && warm[1] > warm[2]);
        assert!((luminance - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_lamp_is_white_to_one_who_has_got_used_to_it() {
        let working = Primaries::WORKING;
        let light = |kelvin| {
            working
                .light_of(Chromaticity::of_a_black_body(kelvin))
                .expect("light of a colour")
        };

        let seen = working.seen_under(2700.0).expect("a matrix") * light(2700.0);
        let daylight = working.seen_under(6504.0).expect("a matrix");

        assert!((0..3).all(|part| (seen[part] - light(6504.0)[part]).abs() < 1e-9));
        assert!(within(1e-9, daylight, Matrix::IDENTITY.rows));
    }

    #[test]
    fn bt709_to_xyz_is_the_matrix_of_iec_61966_2_1() {
        let published = [
            [0.4124, 0.3576, 0.1805],
            [0.2126, 0.7152, 0.0722],
            [0.0193, 0.1192, 0.9505],
        ];
        let found = Primaries::BT709.to_xyz().expect("a matrix");

        assert!(within(1e-4, found, published), "{found:?}");
    }

    #[test]
    fn bt2020_to_xyz_is_the_matrix_of_bt_2087() {
        let published = [
            [0.6370, 0.1446, 0.1689],
            [0.2627, 0.6780, 0.0593],
            [0.0000, 0.0281, 1.0610],
        ];
        let found = Primaries::BT2020.to_xyz().expect("a matrix");

        assert!(within(1e-4, found, published), "{found:?}");
    }

    #[test]
    fn display_p3_to_xyz_is_the_matrix_its_profile_carries() {
        let published = [
            [0.4866, 0.2657, 0.1982],
            [0.2290, 0.6917, 0.0793],
            [0.0000, 0.0451, 1.0439],
        ];
        let found = Primaries::DISPLAY_P3.to_xyz().expect("a matrix");

        assert!(within(1e-4, found, published), "{found:?}");
    }

    #[test]
    fn bt709_to_bt2020_is_the_matrix_of_bt_2087() {
        let published = [
            [0.6274, 0.3293, 0.0433],
            [0.0691, 0.9195, 0.0114],
            [0.0164, 0.0880, 0.8956],
        ];
        let found = Primaries::BT709.to(Primaries::BT2020).expect("a matrix");

        assert!(within(1e-4, found, published), "{found:?}");
    }

    #[test]
    fn luminance_weights_are_the_luma_coefficients_each_standard_prints() {
        let of_709 = Primaries::BT709.luminance_weights().expect("weights");
        let of_2020 = Primaries::BT2020.luminance_weights().expect("weights");

        for (found, published) in of_709.iter().zip([0.2126, 0.7152, 0.0722]) {
            assert!((found - published).abs() < 1e-4, "{of_709:?}");
        }

        for (found, published) in of_2020.iter().zip([0.2627, 0.6780, 0.0593]) {
            assert!((found - published).abs() < 1e-4, "{of_2020:?}");
        }
    }

    #[test]
    fn white_in_any_space_is_the_same_light() {
        let white = [1.0, 1.0, 1.0];

        for primaries in [Primaries::BT709, Primaries::DISPLAY_P3, Primaries::BT2020] {
            let [x, y, z] = primaries.to_xyz().expect("a matrix") * white;

            let sum = x + y + z;

            assert!((y - 1.0).abs() < 1e-12);
            assert!((x / sum - Chromaticity::D65.x).abs() < 1e-12);
            assert!((y / sum - Chromaticity::D65.y).abs() < 1e-12);
        }
    }

    #[test]
    fn a_colour_taken_to_a_wider_space_and_back_is_itself() {
        let there = Primaries::BT709.to(Primaries::WORKING).expect("a matrix");
        let back = Primaries::WORKING.to(Primaries::BT709).expect("a matrix");
        let colour = [0.25, 0.5, 0.75];

        for (found, was) in (back * (there * colour)).iter().zip(colour) {
            assert!((found - was).abs() < 1e-12);
        }
    }

    #[test]
    fn every_colour_of_bt709_sits_inside_the_working_space() {
        let to_working = Primaries::BT709.to(Primaries::WORKING).expect("a matrix");

        for primary in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            assert!((to_working * primary).iter().all(|part| *part > 0.0));
        }
    }

    #[test]
    fn display_p3_sits_inside_the_working_space_but_for_a_sliver_at_its_red() {
        let to_working = Primaries::DISPLAY_P3
            .to(Primaries::WORKING)
            .expect("a matrix");
        let red = to_working * [1.0, 0.0, 0.0];

        assert!(red[2] < 0.0);
        assert!(red[2] > -0.0013, "{red:?}");

        for primary in [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            assert!((to_working * primary).iter().all(|part| *part > 0.0));
        }
    }

    #[test]
    fn the_purest_working_red_is_outside_bt709_and_is_not_clipped_away() {
        let narrowed = Primaries::WORKING.to(Primaries::BT709).expect("a matrix") * [1.0, 0.0, 0.0];

        assert!(narrowed[0] > 1.0);
        assert!(narrowed[1] < 0.0);
        assert!(narrowed[2] < 0.0);
    }

    #[test]
    fn primaries_that_lie_on_one_line_have_no_matrix() {
        let flat = Primaries {
            green: Primaries::BT709.red,
            ..Primaries::BT709
        };
        let dark = Primaries {
            white: Chromaticity::at(0.3, 0.0),
            ..Primaries::BT709
        };

        assert_eq!(flat.to_xyz(), None);
        assert_eq!(dark.to_xyz(), None);
    }

    #[test]
    fn adapting_from_d65_to_d50_is_the_bradford_matrix_as_published() {
        let published = [
            [1.047_811, 0.022_887, -0.050_127],
            [0.029_542, 0.990_484, -0.017_049],
            [-0.009_234, 0.015_044, 0.752_132],
        ];
        let found = adaptation(Chromaticity::D65, D50).expect("a matrix");

        assert!(within(1e-3, found, published), "{found:?}");
    }

    #[test]
    fn bt709_adapted_to_a_d50_white_is_the_matrix_its_profile_carries() {
        let published = [
            [0.436_075, 0.385_065, 0.143_080],
            [0.222_504, 0.716_879, 0.060_617],
            [0.013_932, 0.097_105, 0.714_173],
        ];
        let found = adaptation(Chromaticity::D65, D50).expect("a matrix")
            * Primaries::BT709.to_xyz().expect("a matrix");

        assert!(within(1e-3, found, published), "{found:?}");
    }

    #[test]
    fn white_stays_white_when_a_space_is_adapted_to_another_white() {
        let warmer = Primaries {
            white: D50,
            ..Primaries::DISPLAY_P3
        };
        let nearly = Primaries {
            white: Chromaticity::at(0.313_477, 0.329_102),
            ..Primaries::BT709
        };

        for display in [warmer, nearly, Primaries::BT709] {
            let white = Primaries::WORKING.adapted_to(display).expect("a matrix") * [1.0, 1.0, 1.0];

            assert!(
                white.iter().all(|part| (part - 1.0).abs() < 1e-9),
                "{white:?}"
            );
        }
    }

    #[test]
    fn adapting_between_equal_whites_changes_nothing() {
        let adapted = Primaries::BT709
            .adapted_to(Primaries::WORKING)
            .expect("a matrix");
        let plain = Primaries::BT709.to(Primaries::WORKING).expect("a matrix");

        assert!(within(1e-12, adapted, plain.rows), "{adapted:?}");
    }

    #[test]
    fn a_white_with_no_luminance_cannot_be_adapted_to() {
        assert_eq!(
            adaptation(Chromaticity::D65, Chromaticity::at(0.3, 0.0)),
            None
        );
    }

    #[test]
    fn spaces_with_different_whites_are_not_converted_without_adaptation() {
        let warmer = Primaries {
            white: D50,
            ..Primaries::BT709
        };

        assert_eq!(warmer.to(Primaries::BT709), None);
    }
}
