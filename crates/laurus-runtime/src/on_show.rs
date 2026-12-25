use std::time::Duration;

use laurus_render::{Aspect, Reveal};

use crate::pace::A_SIXTIETH;

const NAVIGATION: &str = "navigation";
const SKETCHES: &str = "sketches";
const SOLIDS: &str = "solids";
const SOUNDS: &str = "sounds";
const UNTIL_A_SOUND_IS_READ: Duration = Duration::from_millis(500);
const UNTIL_ONE_SEES_WHERE_TO_WALK: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnShow {
    Aspect(Aspect),
    Navigation,
    Sketches,
    Solids,
    Sounds,
}

impl OnShow {
    pub fn all() -> impl Iterator<Item = Self> {
        Aspect::ALL.into_iter().map(Self::Aspect).chain([
            Self::Navigation,
            Self::Sketches,
            Self::Solids,
            Self::Sounds,
        ])
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::all().find(|shown| shown.name() == name)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Aspect(aspect) => aspect.name(),
            Self::Navigation => NAVIGATION,
            Self::Sketches => SKETCHES,
            Self::Solids => SOLIDS,
            Self::Sounds => SOUNDS,
        }
    }

    pub const fn said(self) -> &'static str {
        match self {
            Self::Aspect(aspect) => aspect.said(),

            Self::Navigation => {
                "where walkers sent somewhere can stand, the links between and the ways they are on"
            }

            Self::Sketches => "what scripts draw and watch while a game is made",

            Self::Solids => "what is solid, as physics holds it, while a game is made",

            Self::Sounds => {
                "which sounds play, how loud they come and what shuts them off, while a game is made"
            }
        }
    }

    pub const fn reveal(self) -> Option<Reveal> {
        match self {
            Self::Aspect(aspect) => Some(Reveal::of(aspect)),
            Self::Navigation | Self::Sketches | Self::Solids | Self::Sounds => None,
        }
    }

    pub fn played_for(shown: Option<Self>, asked: Duration) -> Duration {
        match shown {
            Some(Self::Navigation) => asked.max(UNTIL_ONE_SEES_WHERE_TO_WALK),
            Some(Self::Sketches | Self::Solids) => asked.max(A_SIXTIETH),
            Some(Self::Sounds) => asked.max(UNTIL_A_SOUND_IS_READ),
            Some(Self::Aspect(_)) | None => asked,
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_render::Aspect;

    use super::OnShow;

    #[test]
    fn everything_there_is_to_show_is_found_by_its_name() {
        for shown in OnShow::all() {
            assert_eq!(OnShow::named(shown.name()), Some(shown));
            assert!(!shown.said().is_empty());
        }

        assert_eq!(OnShow::all().count(), Aspect::ALL.len() + 4);
        assert_eq!(OnShow::named("wonder"), None);
    }
}
