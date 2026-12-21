use std::fmt;

use crate::brand::Brand;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    UltraPerformance = 100,
    Performance = 101,
    Balanced = 102,
    Quality = 103,
    UltraQuality = 104,
    UltraQualityPlus = 105,
    NativeAntiAliasing = 106,
}

impl Preset {
    pub(crate) const BEST_FIRST: [Self; 7] = [
        Self::NativeAntiAliasing,
        Self::UltraQualityPlus,
        Self::UltraQuality,
        Self::Quality,
        Self::Balanced,
        Self::Performance,
        Self::UltraPerformance,
    ];
}

impl fmt::Display for Preset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UltraPerformance => "Ultra Performance",
            Self::Performance => "Performance",
            Self::Balanced => "Balanced",
            Self::Quality => "Quality",
            Self::UltraQuality => "Ultra Quality",
            Self::UltraQualityPlus => "Ultra Quality Plus",
            Self::NativeAntiAliasing => "Native AA",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dlaa,
    Quality,
    Balanced,
    Performance,
    UltraPerformance,
}

impl Mode {
    pub const BEST_FIRST: [Self; 5] = [
        Self::Dlaa,
        Self::Quality,
        Self::Balanced,
        Self::Performance,
        Self::UltraPerformance,
    ];

    pub const fn model(self) -> Model {
        match self {
            Self::Dlaa | Self::Quality | Self::Balanced => Model::K,
            Self::Performance => Model::M,
            Self::UltraPerformance => Model::L,
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Dlaa => "DLAA",
            Self::Quality => "DLSS Quality",
            Self::Balanced => "DLSS Balanced",
            Self::Performance => "DLSS Performance",
            Self::UltraPerformance => "DLSS Ultra Performance",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    K,
    L,
    M,
}

impl Model {
    pub const ALL: [Self; 3] = [Self::K, Self::L, Self::M];

    pub const fn letter(self) -> &'static str {
        match self {
            Self::K => "K",
            Self::L => "L",
            Self::M => "M",
        }
    }

    pub const fn kind(self) -> &'static str {
        match self {
            Self::K => "transformer",
            Self::L | Self::M => "second-generation transformer",
        }
    }
}

impl fmt::Display for Model {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} ({})", self.letter(), self.kind())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runs {
    Dlss {
        mode: Mode,
        asked_for: Model,
        version: Option<&'static str>,
    },
    Fsr {
        version: String,
    },
    Xess {
        preset: Preset,
        version: String,
    },
}

impl Runs {
    pub const fn brand(&self) -> Brand {
        match self {
            Self::Dlss { .. } => Brand::Dlss,
            Self::Fsr { .. } => Brand::Fsr,
            Self::Xess { .. } => Brand::Xess,
        }
    }

    pub const fn may_run_another_model(&self) -> bool {
        matches!(self, Self::Dlss { .. })
    }
}

impl fmt::Display for Runs {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dlss {
                mode,
                asked_for,
                version,
            } => {
                write!(formatter, "{mode} · asked for model {asked_for} · ")?;
                formatter.write_str(version.unwrap_or("version not told"))
            }

            Self::Fsr { version } => write!(formatter, "FSR · {version}"),
            Self::Xess { preset, version } => write!(formatter, "XeSS {preset} · {version}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, Model, Preset, Runs};

    #[test]
    fn what_runs_is_said_with_its_mode_its_model_and_its_version() {
        let dlss = |mode: Mode, asked_for| Runs::Dlss {
            mode,
            asked_for,
            version: Some("310.9.16"),
        };
        let xess = |preset| Runs::Xess {
            preset,
            version: "2.0.2".to_owned(),
        };

        for (runs, said) in [
            (
                dlss(Mode::Dlaa, Model::K),
                "DLAA · asked for model K (transformer) · 310.9.16",
            ),
            (
                dlss(Mode::Quality, Model::K),
                "DLSS Quality · asked for model K (transformer) · 310.9.16",
            ),
            (
                dlss(Mode::Balanced, Model::L),
                "DLSS Balanced · asked for model L (second-generation transformer) · 310.9.16",
            ),
            (
                dlss(Mode::Performance, Model::M),
                "DLSS Performance · asked for model M (second-generation transformer) · 310.9.16",
            ),
            (
                dlss(Mode::UltraPerformance, Model::L),
                "DLSS Ultra Performance · asked for model L (second-generation transformer) · 310.9.16",
            ),
            (
                Runs::Dlss {
                    mode: Mode::Dlaa,
                    asked_for: Model::M,
                    version: None,
                },
                "DLAA · asked for model M (second-generation transformer) · version not told",
            ),
            (
                Runs::Fsr {
                    version: "4.1.2".to_owned(),
                },
                "FSR · 4.1.2",
            ),
            (xess(Preset::NativeAntiAliasing), "XeSS Native AA · 2.0.2"),
            (xess(Preset::Quality), "XeSS Quality · 2.0.2"),
            (
                xess(Preset::UltraQualityPlus),
                "XeSS Ultra Quality Plus · 2.0.2",
            ),
        ] {
            assert_eq!(runs.to_string(), said);
        }
    }

    #[test]
    fn each_mode_has_the_model_nvidia_makes_its_own_by_default() {
        let models = Mode::BEST_FIRST.map(Mode::model);

        assert_eq!(models, [Model::K, Model::K, Model::K, Model::M, Model::L]);
    }

    #[test]
    fn only_dlss_may_run_another_model_than_the_one_asked_for() {
        let dlss = Runs::Dlss {
            mode: Mode::Dlaa,
            asked_for: Model::K,
            version: None,
        };
        let fsr = Runs::Fsr {
            version: "4.1.2".to_owned(),
        };

        assert!(dlss.may_run_another_model());
        assert!(!fsr.may_run_another_model());
    }
}
