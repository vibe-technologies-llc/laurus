use std::path::{Path, PathBuf};

use laurus_render::Aspect;

use crate::{
    dock::Pane,
    error::{Error, Result},
    shaping::Sculpt,
};

const SCENES: &str = "scenes";
const SIZE_OF_A_PICTURE: [u32; 2] = [1920, 1080];
const MOST_ACROSS: u32 = 16_384;

pub const HELP: &str = "laurus-editor [scene]
laurus-editor <scene> --picture file.png [--size WxH] [--selects entity]
              [--shows aspect] [--shapes brush] [--pane name]
              [--peeks pass.picture] [--picks part.colour]
              [--plays] [--project]

A scene is a path to its file, the name of one in the scenes folder, or the folder of a
project, which says what it opens. With none, the project one stands in is opened.
Open Settings from Edit or with Ctrl+, to adjust the editor and game.

With --picture no window is opened: the editor is drawn once, as it would show the
scene, and written into the file. With --selects an entity of it is selected first,
with --shows the view shows one aspect of the picture: colour, normals and so on, and
with --shapes a brush is held over the middle of it: raise, lower, smooth, flatten,
paint or unpaint. With --pane a pane is brought to the front: entities, view, parts,
files, messages, costs or graph, and with --plays the scene has played for a second.
With --peeks the graph pane is in front and the view shows one picture of the frame as it
was right after the pass that wrote it, named as that pane names it: surface.diffuse.
With --picks the picker of one of the colours the selected entity has is open: panel.colour.
With --project the settings of its project are open.

LAURUS_LOG says what is logged: warn, laurus_runtime=debug, or several with commas.";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stands {
    pub selects: Option<String>,
    pub shows: Option<Aspect>,
    pub shapes: Option<Sculpt>,
    pub pane: Option<Pane>,
    pub peeks: Option<String>,
    pub picks: Option<String>,
    pub plays: bool,
    pub project: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Help,

    Window {
        scene: Option<PathBuf>,
    },

    Picture {
        scene: PathBuf,
        size: [u32; 2],
        stands: Stands,
        into: PathBuf,
    },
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

    if path.extension().is_some() || path.exists() {
        path.to_owned()
    } else {
        Path::new(SCENES).join(word).with_extension("toml")
    }
}

impl Asked {
    pub fn by(words: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut words = words.into_iter();
        let mut named = None;
        let mut picture = None;
        let mut stands = Stands::default();
        let mut across = SIZE_OF_A_PICTURE;

        while let Some(word) = words.next() {
            let mut value = || {
                words.next().ok_or_else(|| Error::WithoutItsValue {
                    option: word.clone(),
                })
            };

            match word.as_str() {
                "help" | "--help" => return Ok(Self::Help),
                "--picture" => picture = Some(PathBuf::from(value()?)),
                "--plays" => stands.plays = true,
                "--project" => stands.project = true,
                "--selects" => stands.selects = Some(value()?),
                "--picks" => stands.picks = Some(value()?),

                "--peeks" => {
                    stands.peeks = Some(value()?);
                    stands.pane = Some(Pane::Graph);
                }

                "--shows" => {
                    let asked = value()?;

                    stands.shows =
                        Some(Aspect::named(&asked).ok_or(Error::NoSuchAspect { word: asked })?);
                }

                "--shapes" => {
                    let asked = value()?;

                    stands.shapes =
                        Some(Sculpt::named(&asked).ok_or(Error::NoSuchBrush { word: asked })?);
                }

                "--pane" => {
                    let asked = value()?;

                    stands.pane =
                        Some(Pane::named(&asked).ok_or(Error::NoSuchPane { word: asked })?);
                }

                "--size" => {
                    let asked = value()?;

                    across = size(&asked).ok_or(Error::NotASize { word: asked })?;
                }

                option if option.starts_with('-') => {
                    return Err(Error::UnknownOption { option: word });
                }

                _ if named.is_some() => return Err(Error::OneWordTooMany { word }),
                _ => named = Some(scene(&word)),
            }
        }

        match (picture, named) {
            (None, scene) => Ok(Self::Window { scene }),
            (Some(_), None) => Err(Error::NoScene),

            (Some(into), Some(scene)) => Ok(Self::Picture {
                scene,
                size: across,
                stands,
                into,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use laurus_render::Aspect;

    use super::{Asked, Stands};
    use crate::{
        dock::Pane,
        error::{Error, Result},
        shaping::Sculpt,
    };

    fn asked(line: &str) -> Result<Asked> {
        Asked::by(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_name_is_a_scene_in_the_folder_of_them() {
        assert_eq!(asked("").unwrap(), Asked::Window { scene: None });
        assert_eq!(
            asked("bistro").unwrap(),
            Asked::Window {
                scene: Some(PathBuf::from("scenes/bistro.toml"))
            }
        );
    }

    #[test]
    fn a_picture_takes_its_options_in_any_order() {
        assert_eq!(
            asked("--size 64x32 a/b.toml --picture b.png --selects lamp --shows normals --shapes paint --pane costs --plays --project --peeks surface.diffuse --picks panel.colour").unwrap(),
            Asked::Picture {
                scene: PathBuf::from("a/b.toml"),
                size: [64, 32],
                stands: Stands {
                    selects: Some("lamp".to_owned()),
                    shows: Some(Aspect::Normals),
                    shapes: Some(Sculpt::Paint),
                    pane: Some(Pane::Graph),
                    peeks: Some("surface.diffuse".to_owned()),
                    picks: Some("panel.colour".to_owned()),
                    plays: true,
                    project: true,
                },
                into: PathBuf::from("b.png"),
            }
        );
    }

    #[test]
    fn what_is_not_understood_is_refused_by_name() {
        assert!(matches!(asked("--picture a.png"), Err(Error::NoScene)));
        assert!(matches!(
            asked("bistro --sise 4x4"),
            Err(Error::UnknownOption { option }) if option == "--sise"
        ));
        assert!(matches!(
            asked("bistro --size 0x4"),
            Err(Error::NotASize { word }) if word == "0x4"
        ));
        assert!(matches!(
            asked("bistro --shows wonder"),
            Err(Error::NoSuchAspect { word }) if word == "wonder"
        ));
        assert!(matches!(
            asked("bistro --shapes dig"),
            Err(Error::NoSuchBrush { word }) if word == "dig"
        ));
        assert!(matches!(
            asked("bistro --pane doors"),
            Err(Error::NoSuchPane { word }) if word == "doors"
        ));
        assert!(matches!(
            asked("bistro --picture"),
            Err(Error::WithoutItsValue { option }) if option == "--picture"
        ));
        assert!(matches!(
            asked("bistro sponza"),
            Err(Error::OneWordTooMany { word }) if word == "sponza"
        ));
    }
}
