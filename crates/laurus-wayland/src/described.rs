use laurus_color::{Chromaticity, ImageDescription, Luminances, Primaries, Transfer, Volume};
use wayland_protocols::wp::color_management::v1::client::wp_color_manager_v1::{
    Feature, TransferFunction,
};

use crate::error::Undeclarable;

const MILLIONTHS: f64 = 1_000_000.0;
const TEN_THOUSANDTHS: f64 = 10_000.0;
const POWER_OF_GAMMA_22: u32 = 22_000;
const NEEDED: [Feature; 3] = [
    Feature::Parametric,
    Feature::SetPrimaries,
    Feature::SetLuminances,
];
const ENCODED_INSTEAD: [Transfer; 2] = [Transfer::Gamma22, Transfer::Srgb];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accepted {
    pub features: Vec<Feature>,
    pub transfers: Vec<TransferFunction>,
}

impl Accepted {
    pub fn lacks(&self) -> Option<Feature> {
        NEEDED
            .into_iter()
            .find(|needed| !self.features.contains(needed))
    }

    pub fn names(&self, transfer: Transfer) -> Option<TransferFunction> {
        let names: &[TransferFunction] = match transfer {
            Transfer::Linear => &[TransferFunction::ExtLinear],
            Transfer::Srgb => &[TransferFunction::CompoundPower24, TransferFunction::Srgb],
            Transfer::Gamma22 => &[TransferFunction::Gamma22],
            Transfer::Pq => &[TransferFunction::St2084Pq],
        };

        names
            .iter()
            .copied()
            .find(|name| self.transfers.contains(name))
    }

    pub fn takes_a_target(&self) -> bool {
        self.features
            .contains(&Feature::SetMasteringDisplayPrimaries)
    }

    pub fn encodable(&self, wanted: Option<Transfer>) -> Option<Transfer> {
        wanted
            .into_iter()
            .chain(ENCODED_INSTEAD)
            .find(|transfer| self.names(*transfer).is_some())
    }

    pub fn nearest_to_undescribed(&self) -> ImageDescription {
        let undescribed = ImageDescription::UNDESCRIBED;

        ImageDescription {
            transfer: self
                .encodable(Some(undescribed.transfer))
                .unwrap_or(undescribed.transfer),
            ..undescribed
        }
    }
}

pub fn transfer_named(name: TransferFunction) -> Option<Transfer> {
    match name {
        TransferFunction::ExtLinear => Some(Transfer::Linear),
        TransferFunction::CompoundPower24 | TransferFunction::Srgb => Some(Transfer::Srgb),
        TransferFunction::Gamma22 => Some(Transfer::Gamma22),
        TransferFunction::St2084Pq => Some(Transfer::Pq),
        _ => None,
    }
}

pub fn transfer_of_power(ten_thousandths: u32) -> Option<Transfer> {
    (ten_thousandths == POWER_OF_GAMMA_22).then_some(Transfer::Gamma22)
}

pub fn primaries_told(millionths: [i32; 8]) -> Primaries {
    let [
        red_x,
        red_y,
        green_x,
        green_y,
        blue_x,
        blue_y,
        white_x,
        white_y,
    ] = millionths.map(|coordinate| f64::from(coordinate) / MILLIONTHS);

    Primaries {
        red: Chromaticity::at(red_x, red_y),
        green: Chromaticity::at(green_x, green_y),
        blue: Chromaticity::at(blue_x, blue_y),
        white: Chromaticity::at(white_x, white_y),
    }
}

pub fn dimmest_told(ten_thousandths: u32) -> f64 {
    f64::from(ten_thousandths) / TEN_THOUSANDTHS
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    pub primaries: Option<Primaries>,
    pub transfer: Option<Transfer>,
    pub luminances: Option<Luminances>,
    pub target_primaries: Option<Primaries>,
    pub target_range: Option<(f64, f64)>,
}

impl Told {
    fn target(&self, primaries: Primaries, luminances: Luminances) -> Option<Volume> {
        if self.target_primaries.is_none() && self.target_range.is_none() {
            return None;
        }

        let (minimum, maximum) = self
            .target_range
            .unwrap_or((luminances.minimum, luminances.maximum));

        Some(Volume {
            primaries: self.target_primaries.unwrap_or(primaries),
            minimum,
            maximum,
        })
    }

    pub fn description(&self, accepted: &Accepted) -> Option<ImageDescription> {
        let primaries = self.primaries?;
        let luminances = self.luminances?;

        let description = ImageDescription {
            primaries,
            transfer: accepted.encodable(self.transfer)?,
            luminances,
            target: self
                .target(primaries, luminances)
                .filter(|_| accepted.takes_a_target()),
        };

        description.is_sound().then_some(description)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub minimum_in_ten_thousandths: u32,
    pub maximum: u32,
}

impl Range {
    fn of(minimum: f64, maximum: f64) -> Result<Self, Undeclarable> {
        let range = Self {
            minimum_in_ten_thousandths: rounded(minimum * TEN_THOUSANDTHS),
            maximum: rounded(maximum),
        };

        if range.is_under(range.maximum) {
            Ok(range)
        } else {
            Err(Undeclarable::LuminancesTooCloseToTellApart)
        }
    }

    fn is_under(self, nits: u32) -> bool {
        u64::from(nits) * 10_000 > u64::from(self.minimum_in_ten_thousandths)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wire {
    pub transfer: TransferFunction,
    pub primaries: [i32; 8],
    pub range: Range,
    pub reference: u32,
    pub target: Option<([i32; 8], Range)>,
}

impl Wire {
    pub fn of(pixels: &ImageDescription, accepted: &Accepted) -> Result<Self, Undeclarable> {
        if !pixels.is_sound() {
            return Err(Undeclarable::Unsound);
        }

        let transfer = accepted
            .names(pixels.transfer)
            .ok_or(Undeclarable::TransferNotAccepted(pixels.transfer))?;
        let range = Range::of(pixels.luminances.minimum, pixels.luminances.maximum)?;
        let reference = rounded(pixels.luminances.reference);

        if !range.is_under(reference) {
            return Err(Undeclarable::LuminancesTooCloseToTellApart);
        }

        let target = match pixels.target {
            None => None,
            Some(_) if !accepted.takes_a_target() => return Err(Undeclarable::TargetNotAccepted),
            Some(volume) => Some((
                in_millionths(volume.primaries),
                Range::of(volume.minimum, volume.maximum)?,
            )),
        };

        Ok(Self {
            transfer,
            primaries: in_millionths(pixels.primaries),
            range,
            reference,
            target,
        })
    }
}

fn in_millionths(primaries: Primaries) -> [i32; 8] {
    [
        primaries.red.x,
        primaries.red.y,
        primaries.green.x,
        primaries.green.y,
        primaries.blue.x,
        primaries.blue.y,
        primaries.white.x,
        primaries.white.y,
    ]
    .map(|coordinate| (coordinate * MILLIONTHS).round() as i32)
}

fn rounded(value: f64) -> u32 {
    value.round() as u32
}

#[cfg(test)]
pub mod tests {
    use laurus_color::{ImageDescription, Luminances, Primaries, Transfer, Volume};
    use wayland_protocols::wp::color_management::v1::client::wp_color_manager_v1::{
        Feature, TransferFunction,
    };

    use super::{
        Accepted, Told, Wire, dimmest_told, primaries_told, transfer_named, transfer_of_power,
    };
    use crate::error::Undeclarable;

    pub const KWIN_DISPLAY: [i32; 8] = [
        641_602, 329_102, 308_594, 625_977, 150_391, 53_711, 313_477, 329_102,
    ];

    pub fn as_kwin_accepts() -> Accepted {
        Accepted {
            features: vec![
                Feature::Parametric,
                Feature::ExtendedTargetVolume,
                Feature::SetMasteringDisplayPrimaries,
                Feature::SetPrimaries,
                Feature::SetLuminances,
                Feature::WindowsScrgb,
                Feature::WindowsBt2100,
            ],
            transfers: vec![
                TransferFunction::Gamma22,
                TransferFunction::St2084Pq,
                TransferFunction::ExtLinear,
                TransferFunction::Bt1886,
                TransferFunction::Hlg,
                TransferFunction::CompoundPower24,
            ],
        }
    }

    fn taking_only(transfers: &[TransferFunction]) -> Accepted {
        Accepted {
            transfers: transfers.to_vec(),
            ..as_kwin_accepts()
        }
    }

    fn without(feature: Feature) -> Accepted {
        let mut accepted = as_kwin_accepts();

        accepted.features.retain(|kept| *kept != feature);
        accepted
    }

    fn told_by_kwin() -> Told {
        Told {
            primaries: Some(primaries_told(KWIN_DISPLAY)),
            transfer: transfer_named(TransferFunction::Gamma22),
            luminances: Some(Luminances {
                minimum: dimmest_told(100),
                maximum: 200.0,
                reference: 200.0,
            }),
            target_primaries: Some(primaries_told(KWIN_DISPLAY)),
            target_range: Some((dimmest_told(100), 200.0)),
        }
    }

    fn hdr() -> ImageDescription {
        ImageDescription {
            primaries: Primaries::BT2020,
            transfer: Transfer::Pq,
            luminances: Luminances {
                minimum: 0.005,
                maximum: 10_000.0,
                reference: 203.0,
            },
            target: Some(Volume {
                primaries: Primaries::DISPLAY_P3,
                minimum: 0.01,
                maximum: 1000.0,
            }),
        }
    }

    #[test]
    fn a_compositor_that_takes_all_three_parts_lacks_nothing() {
        assert_eq!(as_kwin_accepts().lacks(), None);
    }

    #[test]
    fn each_part_a_description_is_made_of_is_missed_when_it_is_not_taken() {
        for needed in [
            Feature::Parametric,
            Feature::SetPrimaries,
            Feature::SetLuminances,
        ] {
            assert_eq!(without(needed).lacks(), Some(needed));
        }

        assert_eq!(without(Feature::WindowsScrgb).lacks(), None);
        assert_eq!(Accepted::default().lacks(), Some(Feature::Parametric));
    }

    #[test]
    fn the_piecewise_curve_goes_by_its_newer_name_where_both_are_taken() {
        let neither = taking_only(&[TransferFunction::Gamma22, TransferFunction::ExtLinear]);
        let the_older = taking_only(&[TransferFunction::Srgb]);
        let both = taking_only(&[TransferFunction::Srgb, TransferFunction::CompoundPower24]);

        assert_eq!(neither.names(Transfer::Srgb), None);
        assert_eq!(
            the_older.names(Transfer::Srgb),
            Some(TransferFunction::Srgb)
        );
        assert_eq!(
            both.names(Transfer::Srgb),
            Some(TransferFunction::CompoundPower24)
        );
        assert_eq!(
            neither.names(Transfer::Linear),
            Some(TransferFunction::ExtLinear)
        );
    }

    #[test]
    fn a_curve_that_cannot_be_encoded_gives_way_to_one_that_can() {
        let accepted = as_kwin_accepts();
        let no_piecewise = taking_only(&[TransferFunction::Gamma22, TransferFunction::St2084Pq]);
        let only_the_piecewise = taking_only(&[TransferFunction::Srgb]);

        assert_eq!(accepted.encodable(Some(Transfer::Pq)), Some(Transfer::Pq));
        assert_eq!(
            accepted.encodable(Some(Transfer::Srgb)),
            Some(Transfer::Srgb)
        );
        assert_eq!(
            no_piecewise.encodable(Some(Transfer::Srgb)),
            Some(Transfer::Gamma22)
        );
        assert_eq!(accepted.encodable(None), Some(Transfer::Gamma22));
        assert_eq!(only_the_piecewise.encodable(None), Some(Transfer::Srgb));
        assert_eq!(
            only_the_piecewise.nearest_to_undescribed().transfer,
            Transfer::Srgb
        );
        assert_eq!(taking_only(&[]).encodable(Some(Transfer::Pq)), None);
    }

    #[test]
    fn only_the_power_of_two_point_two_is_a_curve_laurus_encodes() {
        assert_eq!(transfer_of_power(22_000), Some(Transfer::Gamma22));
        assert_eq!(transfer_of_power(24_000), None);
        assert_eq!(transfer_named(TransferFunction::Hlg), None);
        assert_eq!(transfer_named(TransferFunction::Bt1886), None);
        assert_eq!(
            transfer_named(TransferFunction::CompoundPower24),
            Some(Transfer::Srgb)
        );
    }

    #[test]
    fn what_kwin_tells_of_a_display_becomes_its_description() {
        let description = told_by_kwin()
            .description(&as_kwin_accepts())
            .expect("a description");

        assert!((description.primaries.red.x - 0.641_602).abs() < 1e-12);
        assert!((description.primaries.white.y - 0.329_102).abs() < 1e-12);
        assert!((description.luminances.minimum - 0.01).abs() < 1e-12);
        assert_eq!(description.transfer, Transfer::Gamma22);
        assert_eq!(description.target.map(|target| target.maximum), Some(200.0));
    }

    #[test]
    fn a_description_missing_a_part_or_unsound_is_no_description() {
        let accepted = as_kwin_accepts();
        let upside_down = Luminances {
            minimum: 300.0,
            maximum: 200.0,
            reference: 200.0,
        };
        let flat = [
            640_000, 330_000, 640_000, 330_000, 150_000, 60_000, 312_700, 329_000,
        ];

        for told in [
            Told {
                primaries: None,
                ..told_by_kwin()
            },
            Told {
                luminances: None,
                ..told_by_kwin()
            },
            Told {
                luminances: Some(upside_down),
                ..told_by_kwin()
            },
            Told {
                primaries: Some(primaries_told(flat)),
                ..told_by_kwin()
            },
            Told {
                target_range: Some((5.0, 1.0)),
                ..told_by_kwin()
            },
        ] {
            assert_eq!(told.description(&accepted), None, "{told:?}");
        }
    }

    #[test]
    fn a_curve_laurus_does_not_encode_is_answered_with_one_it_does() {
        let told = Told {
            transfer: transfer_named(TransferFunction::Hlg),
            ..told_by_kwin()
        };

        assert_eq!(
            told.description(&as_kwin_accepts())
                .map(|description| description.transfer),
            Some(Transfer::Gamma22)
        );
    }

    #[test]
    fn a_target_is_kept_only_where_one_can_be_declared_back() {
        let without_targets = without(Feature::SetMasteringDisplayPrimaries);
        let only_a_range = Told {
            target_primaries: None,
            target_range: Some((0.0, 600.0)),
            ..told_by_kwin()
        };
        let no_target = Told {
            target_primaries: None,
            target_range: None,
            ..told_by_kwin()
        };

        let kept = only_a_range
            .description(&as_kwin_accepts())
            .and_then(|description| description.target)
            .expect("a target");

        assert_eq!(kept.primaries, primaries_told(KWIN_DISPLAY));
        assert!((kept.maximum - 600.0).abs() < 1e-12);
        assert_eq!(
            told_by_kwin()
                .description(&without_targets)
                .map(|description| description.target),
            Some(None)
        );
        assert_eq!(
            no_target
                .description(&as_kwin_accepts())
                .map(|description| description.target),
            Some(None)
        );
    }

    #[test]
    fn a_description_goes_on_the_wire_in_the_units_the_protocol_counts_in() {
        let wire = Wire::of(&hdr(), &as_kwin_accepts()).expect("a description for the wire");
        let (target, range) = wire.target.expect("a target");

        assert_eq!(wire.transfer, TransferFunction::St2084Pq);
        assert_eq!(
            wire.primaries,
            [
                708_000, 292_000, 170_000, 797_000, 131_000, 46_000, 312_700, 329_000
            ]
        );
        assert_eq!(wire.range.minimum_in_ten_thousandths, 50);
        assert_eq!(wire.range.maximum, 10_000);
        assert_eq!(wire.reference, 203);
        assert_eq!(target[0], 680_000);
        assert_eq!(range.minimum_in_ten_thousandths, 100);
        assert_eq!(range.maximum, 1000);
    }

    #[test]
    fn what_was_told_goes_back_on_the_wire_as_it_came() {
        let described = told_by_kwin()
            .description(&as_kwin_accepts())
            .expect("a description");
        let wire = Wire::of(&described, &as_kwin_accepts()).expect("a description for the wire");

        assert_eq!(wire.primaries, KWIN_DISPLAY);
        assert_eq!(wire.range.minimum_in_ten_thousandths, 100);
        assert_eq!(
            wire.target.map(|(primaries, _)| primaries),
            Some(KWIN_DISPLAY)
        );
    }

    #[test]
    fn extended_linear_told_is_declared_back_as_extended_linear_with_its_peak_past_one() {
        let told = Told {
            transfer: transfer_named(TransferFunction::ExtLinear),
            luminances: Some(Luminances {
                minimum: 0.0,
                maximum: 80.0,
                reference: 80.0,
            }),
            target_range: Some((dimmest_told(100), 800.0)),
            ..told_by_kwin()
        };

        let described = told.description(&as_kwin_accepts()).expect("a description");
        let wire = Wire::of(&described, &as_kwin_accepts()).expect("a description for the wire");

        assert_eq!(described.transfer, Transfer::Linear);
        assert_eq!(wire.transfer, TransferFunction::ExtLinear);
        assert_eq!(wire.range.maximum, 80);
        assert_eq!(wire.reference, 80);
        assert_eq!(wire.target.map(|(_, range)| range.maximum), Some(800));
    }

    #[test]
    fn what_the_compositor_would_answer_with_a_protocol_error_is_refused_first() {
        let accepted = as_kwin_accepts();
        let piecewise = ImageDescription {
            transfer: Transfer::Srgb,
            ..hdr()
        };
        let not_a_number = ImageDescription {
            luminances: Luminances {
                reference: f64::NAN,
                ..hdr().luminances
            },
            ..hdr()
        };
        let a_hair_apart = ImageDescription {
            luminances: Luminances {
                minimum: 0.2,
                maximum: 0.4,
                reference: 0.3,
            },
            target: None,
            ..hdr()
        };
        let reference_lost_in_rounding = ImageDescription {
            luminances: Luminances {
                minimum: 0.6,
                maximum: 100.0,
                reference: 1.2,
            },
            target: None,
            ..hdr()
        };

        assert_eq!(
            Wire::of(&piecewise, &taking_only(&[TransferFunction::St2084Pq])),
            Err(Undeclarable::TransferNotAccepted(Transfer::Srgb))
        );
        assert!(Wire::of(&piecewise, &accepted).is_ok());
        assert_eq!(
            Wire::of(&not_a_number, &accepted),
            Err(Undeclarable::Unsound)
        );
        assert_eq!(
            Wire::of(&a_hair_apart, &accepted),
            Err(Undeclarable::LuminancesTooCloseToTellApart)
        );
        assert!(Wire::of(&reference_lost_in_rounding, &accepted).is_ok());
        assert_eq!(
            Wire::of(&hdr(), &without(Feature::SetMasteringDisplayPrimaries)),
            Err(Undeclarable::TargetNotAccepted)
        );
    }
}
