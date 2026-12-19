use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
};

use crate::error::{Error, Result};

const SCENES: &str = "scenes";
const FRAMES_OF_A_CAPTURE: u32 = 256;
const SIZE_OF_A_CAPTURE: [u32; 2] = [1920, 1080];
const MOST_ACROSS: u32 = 16_384;

pub const HELP: &str = "laurus [scene] [--view name]
laurus capture <scene> [--view name] [--frames n] [--size WxH] [--hdr] [--out file.png]
laurus views <scene>

A scene is a path to its file, or the name of one in the scenes folder.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Help,

    Views {
        scene: PathBuf,
    },

    Window {
        scene: Option<PathBuf>,
        view: Option<String>,
    },

    Capture {
        scene: PathBuf,
        view: Option<String>,
        frames: u32,
        size: [u32; 2],
        hdr: bool,
        into: PathBuf,
    },
}

#[derive(Default)]
struct Options {
    words: Vec<String>,
    view: Option<String>,
    frames: Option<u32>,
    size: Option<[u32; 2]>,
    hdr: bool,
    out: Option<PathBuf>,
}

fn size(value: &str) -> Option<[u32; 2]> {
    let (width, height) = value.split_once('x')?;
    let across = |part: &str| {
        part.parse::<u32>()
            .ok()
            .filter(|part| (1..=MOST_ACROSS).contains(part))
    };

    Some([across(width)?, across(height)?])
}

fn scene(word: &str) -> PathBuf {
    let path = Path::new(word);

    if path.extension().is_some() || path.is_file() {
        path.to_owned()
    } else {
        Path::new(SCENES).join(word).with_extension("toml")
    }
}

impl Options {
    fn parsed(words: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut options = Self::default();
        let mut words = words.into_iter();

        while let Some(word) = words.next() {
            let mut value = || {
                words.next().ok_or_else(|| Error::WithoutItsValue {
                    option: word.clone(),
                })
            };

            match word.as_str() {
                "--view" => options.view = Some(value()?),
                "--hdr" => options.hdr = true,
                "--out" => options.out = Some(value()?.into()),

                "--frames" => {
                    let frames = value()?;

                    options.frames = Some(
                        frames
                            .parse::<NonZeroU32>()
                            .map_err(|_| Error::NotACount { word: frames })?
                            .get(),
                    );
                }

                "--size" => {
                    let asked = value()?;

                    options.size = Some(size(&asked).ok_or(Error::NotASize { word: asked })?);
                }

                option if option.starts_with('-') => {
                    return Err(Error::UnknownOption { option: word });
                }

                _ => options.words.push(word),
            }
        }

        Ok(options)
    }
}

impl Asked {
    pub fn by(words: impl IntoIterator<Item = String>) -> Result<Self> {
        let options = Options::parsed(words)?;
        let words = options.words.iter().map(String::as_str).collect::<Vec<_>>();

        match words.as_slice() {
            ["help"] => Ok(Self::Help),
            ["capture" | "views"] => Err(Error::NoScene),

            [] => Ok(Self::Window {
                scene: None,
                view: options.view,
            }),

            ["views", named] => Ok(Self::Views {
                scene: scene(named),
            }),

            ["capture", named] => Ok(Self::Capture {
                scene: scene(named),
                view: options.view,
                frames: options.frames.unwrap_or(FRAMES_OF_A_CAPTURE),
                size: options.size.unwrap_or(SIZE_OF_A_CAPTURE),
                hdr: options.hdr,
                into: options.out.unwrap_or_else(|| {
                    Path::new(Path::new(named).file_stem().unwrap_or_default())
                        .with_extension("png")
                }),
            }),

            [named] => Ok(Self::Window {
                scene: Some(scene(named)),
                view: options.view,
            }),

            [_, extra, ..] => Err(Error::OneWordTooMany {
                word: (*extra).to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::Asked;
    use crate::error::{Error, Result};

    fn asked(line: &str) -> Result<Asked> {
        Asked::by(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_name_is_a_scene_in_the_folder_of_them_and_a_file_is_itself() {
        let window = |path: &str| Asked::Window {
            scene: Some(PathBuf::from(path)),
            view: None,
        };

        assert_eq!(asked("bistro").unwrap(), window("scenes/bistro.toml"));
        assert_eq!(
            asked("elsewhere/my.toml").unwrap(),
            window("elsewhere/my.toml")
        );
    }

    #[test]
    fn a_capture_takes_its_options_in_any_order() {
        assert_eq!(
            asked("capture --size 64x32 bistro --hdr --frames 8 --view Camera --out a.png")
                .unwrap(),
            Asked::Capture {
                scene: PathBuf::from("scenes/bistro.toml"),
                view: Some("Camera".to_owned()),
                frames: 8,
                size: [64, 32],
                hdr: true,
                into: PathBuf::from("a.png"),
            }
        );
    }

    #[test]
    fn what_is_not_understood_is_refused_by_name() {
        assert!(matches!(asked("capture"), Err(Error::NoScene)));
        assert!(matches!(
            asked("bistro --sise 4x4"),
            Err(Error::UnknownOption { option }) if option == "--sise"
        ));
        assert!(matches!(
            asked("capture bistro --size 0x4"),
            Err(Error::NotASize { word }) if word == "0x4"
        ));
        assert!(matches!(
            asked("capture bistro --frames 0"),
            Err(Error::NotACount { word }) if word == "0"
        ));
        assert!(matches!(
            asked("bistro --view"),
            Err(Error::WithoutItsValue { option }) if option == "--view"
        ));
        assert!(matches!(
            asked("bistro sponza"),
            Err(Error::OneWordTooMany { word }) if word == "sponza"
        ));
    }
}
