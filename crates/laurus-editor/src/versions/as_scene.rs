use std::{fmt, str::Utf8Error};

use laurus_git::{Contents, Diff, MOST_BYTES_READ_AS_TEXT};
use laurus_scene::{Registry, Scene, SceneDifference};

use super::reconciled::may_be_a_scene;

const BYTES_OF_A_MEGABYTE: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Before,
    After,
}

#[derive(Debug, thiserror::Error)]
pub enum NotCompared {
    #[error("it is over {} MB, more than is compared as a scene", most / BYTES_OF_A_MEGABYTE)]
    TooLarge { most: usize },
    #[error("{which} is no text")]
    NotText {
        which: Which,
        #[source]
        source: Utf8Error,
    },
    #[error("{which} does not read as a scene")]
    NotAScene {
        which: Which,
        #[source]
        source: laurus_scene::Error,
    },
}

pub struct Scenes {
    pub before: Scene,
    pub after: Scene,
    pub difference: SceneDifference,
}

#[derive(Default)]
pub enum AsScene {
    #[default]
    Not,
    OnlyText(NotCompared),
    Told(Box<Scenes>),
}

impl fmt::Display for Which {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Before => "the file before",
            Self::After => "the file after",
        })
    }
}

fn is_headed_as_a_scene(bytes: &[u8]) -> bool {
    Scene::is_one(&String::from_utf8_lossy(bytes))
}

fn read(which: Which, bytes: Option<&[u8]>, registry: &Registry) -> Result<Scene, NotCompared> {
    let Some(bytes) = bytes else {
        return Ok(Scene::default());
    };
    let text =
        std::str::from_utf8(bytes).map_err(|source| NotCompared::NotText { which, source })?;

    Scene::read(text, registry).map_err(|source| NotCompared::NotAScene { which, source })
}

fn scenes(contents: &Contents, registry: &Registry) -> Result<Scenes, NotCompared> {
    let before = read(Which::Before, contents.before.as_deref(), registry)?;
    let after = read(Which::After, contents.after.as_deref(), registry)?;

    let difference = SceneDifference::between(&before, &after, registry);

    Ok(Scenes {
        before,
        after,
        difference,
    })
}

impl AsScene {
    pub fn of(
        file: &str,
        lines: &Diff,
        contents: impl FnOnce() -> laurus_git::Result<Contents>,
        registry: &Registry,
    ) -> laurus_git::Result<Self> {
        if !may_be_a_scene(file) {
            return Ok(Self::Not);
        }

        match *lines {
            Diff::Large { .. } => return Ok(Self::Not),

            Diff::Binary { before, after } if before.max(after) > MOST_BYTES_READ_AS_TEXT => {
                return Ok(Self::OnlyText(NotCompared::TooLarge {
                    most: MOST_BYTES_READ_AS_TEXT,
                }));
            }

            Diff::Binary { .. } | Diff::Text(_) => {}
        }

        Ok(Self::from(&contents()?, registry))
    }

    pub fn from(contents: &Contents, registry: &Registry) -> Self {
        let is_one = [&contents.before, &contents.after]
            .into_iter()
            .flatten()
            .any(|bytes| is_headed_as_a_scene(bytes));

        if !is_one {
            return Self::Not;
        }

        match scenes(contents, registry) {
            Ok(scenes) => Self::Told(Box::new(scenes)),
            Err(why) => Self::OnlyText(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_git::{Contents, Diff, MOST_BYTES_READ_AS_TEXT};
    use laurus_scene::Registry;

    use super::AsScene;
    use crate::log::with_its_causes;

    const SCENE: &str = "laurus = \"scene\"\nversion = 1\n[entities.a]\n";

    fn contents(before: Option<&str>, after: Option<&str>) -> Contents {
        let bytes = |text: Option<&str>| text.map(|text| text.as_bytes().to_vec());

        Contents {
            before: bytes(before),
            after: bytes(after),
        }
    }

    fn found(before: Option<&str>, after: Option<&str>) -> Result<usize, Option<String>> {
        match AsScene::from(&contents(before, after), &Registry::default()) {
            AsScene::Told(scenes) => Ok(scenes.difference.entities.len()),
            AsScene::OnlyText(why) => Err(Some(with_its_causes(&why))),
            AsScene::Not => Err(None),
        }
    }

    #[test]
    fn a_side_that_does_not_read_as_a_scene_is_told_as_text_saying_why() {
        let later = SCENE.replace("version = 1", "version = 9");

        let after_later = found(Some(SCENE), Some(&later))
            .expect_err("text")
            .expect("why");
        let before_broken = found(Some("laurus = \"scene\"\n[["), Some(SCENE))
            .expect_err("text")
            .expect("why");

        assert!(
            after_later.starts_with("the file after does not read as a scene, because "),
            "{after_later}"
        );
        assert!(
            before_broken.starts_with("the file before does not read as a scene, because "),
            "{before_broken}"
        );
    }

    #[test]
    fn a_scene_that_is_new_or_gone_is_told_whole_and_another_file_is_no_scene() {
        let project = "laurus = \"project\"\nversion = 1\nname = \"A\"";

        assert_eq!(found(None, Some(SCENE)), Ok(1));
        assert_eq!(found(Some(SCENE), None), Ok(1));
        assert_eq!(found(Some(SCENE), Some(SCENE)), Ok(0));
        assert_eq!(found(Some(project), Some(project)), Err(None));
        assert_eq!(found(None, None), Err(None));
    }

    #[test]
    fn a_scene_over_the_bound_is_not_read_and_says_why() {
        let lines = Diff::Binary {
            before: 10,
            after: MOST_BYTES_READ_AS_TEXT + 1,
        };
        let never = || panic!("read");

        let told = AsScene::of("a.toml", &lines, never, &Registry::default());

        let Ok(AsScene::OnlyText(why)) = told else {
            panic!("not told as text");
        };

        assert_eq!(
            with_its_causes(&why),
            "it is over 8 MB, more than is compared as a scene"
        );
    }

    #[test]
    fn what_is_written_otherwise_than_toml_is_never_read() {
        let never = || panic!("read");

        let told = AsScene::of(
            "a.rhai",
            &Diff::Text(Vec::new()),
            never,
            &Registry::default(),
        );

        assert!(matches!(told, Ok(AsScene::Not)));
    }
}
