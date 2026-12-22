use std::{error::Error as _, fmt, str::Utf8Error};

use laurus_git::Sides;
use laurus_scene::{Merge, Registry, Scene, Whose};

const WRITTEN_AS_SCENES: &str = ".toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    Base,
    Ours,
    Theirs,
}

#[derive(Debug, thiserror::Error)]
pub enum NotReconciled {
    #[error("{} deleted the file", of(*whose))]
    Deleted { whose: Whose },
    #[error("{version} is no text")]
    NotText {
        version: Version,
        #[source]
        source: Utf8Error,
    },
    #[error("{version} does not read as a scene")]
    NotAScene {
        version: Version,
        #[source]
        source: laurus_scene::Error,
    },
    #[error("what both changed comes to no scene together")]
    NoSceneTogether {
        #[source]
        source: laurus_scene::Error,
    },
}

pub enum Reconciled {
    NoScene,
    AsAWhole(NotReconciled),
    ByEntity(Box<Merge>),
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Base => "what both began from",
            Self::Ours => of(Whose::Ours),
            Self::Theirs => of(Whose::Theirs),
        })
    }
}

impl NotReconciled {
    pub fn said_whole(&self) -> String {
        let mut said = self.to_string();
        let mut cause = self.source();

        while let Some(because) = cause {
            said.push_str(": ");
            said.push_str(because.to_string().trim_end());
            cause = because.source();
        }

        said
    }

    const fn is_of_another_kind(&self) -> bool {
        matches!(
            self,
            Self::NotAScene {
                source: laurus_scene::Error::NotOfItsKind { .. },
                ..
            }
        )
    }
}

pub const fn of(whose: Whose) -> &'static str {
    match whose {
        Whose::Ours => "ours",
        Whose::Theirs => "theirs",
    }
}

pub fn may_be_a_scene(file: &str) -> bool {
    file.ends_with(WRITTEN_AS_SCENES)
}

fn read(version: Version, bytes: &[u8], registry: &Registry) -> Result<Scene, NotReconciled> {
    let text =
        std::str::from_utf8(bytes).map_err(|source| NotReconciled::NotText { version, source })?;

    Scene::read(text, registry).map_err(|source| NotReconciled::NotAScene { version, source })
}

fn merged(sides: &Sides, registry: &Registry) -> Result<Merge, NotReconciled> {
    let side = |version, whose, bytes: &Option<Vec<u8>>| match bytes {
        Some(bytes) => read(version, bytes, registry),
        None => Err(NotReconciled::Deleted { whose }),
    };

    let ours = side(Version::Ours, Whose::Ours, &sides.ours)?;
    let theirs = side(Version::Theirs, Whose::Theirs, &sides.theirs)?;
    let base = match &sides.base {
        Some(bytes) => read(Version::Base, bytes, registry)?,
        None => Scene::default(),
    };

    Merge::of(&base, &ours, &theirs, registry)
        .map_err(|source| NotReconciled::NoSceneTogether { source })
}

impl Reconciled {
    pub fn from(sides: &Sides, registry: &Registry) -> Self {
        match merged(sides, registry) {
            Ok(merge) => Self::ByEntity(Box::new(merge)),
            Err(why) if why.is_of_another_kind() => Self::NoScene,
            Err(why) => Self::AsAWhole(why),
        }
    }

    pub fn merge(&self) -> Option<&Merge> {
        match self {
            Self::ByEntity(merge) => Some(merge),
            Self::NoScene | Self::AsAWhole(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_git::Sides;
    use laurus_scene::Registry;

    use super::Reconciled;

    const SCENE: &str = "laurus = \"scene\"\nversion = 1\n[entities.a]\n";

    fn why(base: Option<&str>, ours: Option<&str>, theirs: Option<&str>) -> Option<String> {
        let bytes = |text: Option<&str>| text.map(|text| text.as_bytes().to_vec());

        let sides = Sides {
            base: bytes(base),
            ours: bytes(ours),
            theirs: bytes(theirs),
        };

        match Reconciled::from(&sides, &Registry::default()) {
            Reconciled::ByEntity(_) => None,
            Reconciled::NoScene => Some(String::new()),
            Reconciled::AsAWhole(why) => Some(why.said_whole()),
        }
    }

    #[test]
    fn a_side_that_does_not_read_as_a_scene_is_named_with_what_is_wrong_with_it() {
        let later = SCENE.replace("version = 1", "version = 9");

        let theirs_later = why(Some(SCENE), Some(SCENE), Some(&later)).expect("a reason");
        let ours_broken = why(Some(SCENE), Some("laurus = "), Some(SCENE)).expect("a reason");
        let base_broken = why(Some("[["), Some(SCENE), Some(SCENE)).expect("a reason");
        let theirs_gone = why(Some(SCENE), Some(SCENE), None);

        assert_eq!(why(Some(SCENE), Some(SCENE), Some(SCENE)), None);
        assert_eq!(why(None, Some(SCENE), Some(SCENE)), None);
        assert_eq!(
            theirs_later,
            "theirs does not read as a scene: this scene was written by a newer laurus, as version 9 where 1 is known"
        );
        assert!(
            ours_broken.starts_with("ours does not read as a scene: "),
            "{ours_broken}"
        );
        assert!(base_broken.starts_with("what both began from does not read as a scene: "));
        assert_eq!(theirs_gone.as_deref(), Some("theirs deleted the file"));
    }

    #[test]
    fn what_is_written_as_a_scene_is_and_is_none_is_left_to_the_whole_file() {
        let project = "laurus = \"project\"\nversion = 1\nname = \"A\"";

        assert_eq!(
            why(Some(project), Some(project), Some(project)).as_deref(),
            Some("")
        );
    }
}
