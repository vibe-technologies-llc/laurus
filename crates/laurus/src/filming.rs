use laurus_runtime::{
    Effort, Filming, GRAIN_TOO_FINE_TO_SEE, MOST_FRAMES_UNTIL_CLEAN, OnShow, Traced,
};

const FRAMES_OF_WHAT_NEVER_SETTLES: u32 = 256;

#[derive(Clone, Copy, Debug)]
pub struct Asked {
    pub pace: Option<f32>,
    pub traced: Option<u32>,
    pub frames: Option<u32>,
    pub shows: Option<OnShow>,
}

pub fn filming_of(asked: Asked) -> (Filming, u32) {
    let Asked {
        pace,
        traced,
        frames,
        shows,
    } = asked;

    if let Some(metres_a_second) = pace {
        let effort = Effort {
            traced: traced.map_or(Traced::WHOLE, Traced::percent_of_each_side),
            ..Effort::LIVE
        };

        return (
            Filming::Walking {
                metres_a_second,
                effort,
            },
            frames.unwrap_or(FRAMES_OF_WHAT_NEVER_SETTLES),
        );
    }

    match (frames, shows) {
        (Some(frames), _) => (Filming::Settled, frames),
        (None, Some(_)) => (Filming::Settled, FRAMES_OF_WHAT_NEVER_SETTLES),

        (None, None) => (
            Filming::UntilClean {
                grain: GRAIN_TOO_FINE_TO_SEE,
            },
            MOST_FRAMES_UNTIL_CLEAN,
        ),
    }
}

pub fn grain_told(left: f32, filming: Filming) -> String {
    let left_where = format!("grain: {left:.2} of 255 left in all but the grainiest hundredth");

    match filming {
        Filming::Settled | Filming::Walking { .. } => left_where,

        Filming::UntilClean { grain } if left <= grain => {
            format!("{left_where}, too fine to be seen")
        }

        Filming::UntilClean { grain } => format!(
            "{left_where}, over the {grain:.2} it is to come under, and it took the most frames it does unasked: --frames takes more"
        ),
    }
}

#[cfg(test)]
mod tests {
    use laurus_runtime::{Aspect, Filming, MOST_FRAMES_UNTIL_CLEAN, OnShow};

    use super::{Asked, FRAMES_OF_WHAT_NEVER_SETTLES, filming_of, grain_told};

    const NOTHING_SAID: Asked = Asked {
        pace: None,
        traced: None,
        frames: None,
        shows: None,
    };

    #[test]
    fn a_still_goes_on_until_it_is_clean_unless_told_how_many_frames_to_take() {
        let (unasked, most) = filming_of(NOTHING_SAID);
        let (asked, frames) = filming_of(Asked {
            frames: Some(8),
            ..NOTHING_SAID
        });

        assert!(matches!(unasked, Filming::UntilClean { .. }));
        assert_eq!(most, MOST_FRAMES_UNTIL_CLEAN);
        assert_eq!((asked, frames), (Filming::Settled, 8));
    }

    #[test]
    fn a_walk_and_a_picture_of_one_aspect_take_as_many_frames_as_ever() {
        let (walk, frames_of_a_walk) = filming_of(Asked {
            pace: Some(1.5),
            ..NOTHING_SAID
        });
        let shown = filming_of(Asked {
            shows: Some(OnShow::Aspect(Aspect::MirroredColour)),
            ..NOTHING_SAID
        });

        assert!(matches!(walk, Filming::Walking { .. }));
        assert_eq!(frames_of_a_walk, FRAMES_OF_WHAT_NEVER_SETTLES);
        assert_eq!(shown, (Filming::Settled, FRAMES_OF_WHAT_NEVER_SETTLES));
    }

    #[test]
    fn what_is_told_says_whether_it_came_clean_or_took_the_most() {
        let until_clean = Filming::UntilClean { grain: 1.0 };

        assert_eq!(
            grain_told(0.97, until_clean),
            "grain: 0.97 of 255 left in all but the grainiest hundredth, too fine to be seen"
        );
        assert!(grain_told(6.2, until_clean).contains("the most frames it does unasked"));
        assert_eq!(
            grain_told(6.2, Filming::Settled),
            "grain: 6.20 of 255 left in all but the grainiest hundredth"
        );
    }
}
