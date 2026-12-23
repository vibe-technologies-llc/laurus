use std::collections::BTreeMap;

use laurus_asset::Rig;
use laurus_audio::Mouth;

use super::Lips;

const LONG_ENOUGH_TO_END_A_NAME: usize = 6;
const PARTS_OF_A_NAME: [char; 5] = ['.', ':', '|', '/', '\\'];
const MOST_OF_A_SHAPE: f32 = 10.0;
const MOST_SHAPES_SAID: usize = 64;
const JAW: &str = "jaw";
const NO_LOWER_JAW: [&str; 7] = ["upper", "end", "nub", "tip", "ik", "target", "pole"];

const FACETS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facet {
    Closed,
    Open,
    Wide,
    Round,
    Teeth,
    Tongue,
    Hiss,
    OpenAndWide,
    OpenAndRound,
}

struct Family {
    needs: &'static [&'static str],
    shapes: &'static [(&'static str, Facet, f32)],
    is_of_whole_mouths: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Moved {
    morph: usize,
    by: Vec<(Facet, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jaw {
    pub joint: usize,
    pub opens: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Speaks {
    moved: Vec<Moved>,
    jaw: Option<Jaw>,
    is_of_whole_mouths: bool,
    tells_pairs: bool,
}

use Facet::{Closed, Hiss, Open, OpenAndRound, OpenAndWide, Round, Teeth, Tongue, Wide};

const VISEMES: Family = Family {
    needs: &["visemeaa"],
    shapes: &[
        ("visemepp", Closed, 1.0),
        ("visemeff", Teeth, 1.0),
        ("visemenn", Tongue, 1.0),
        ("visemess", Hiss, 1.0),
        ("visemeaa", Open, 1.0),
        ("visemee", OpenAndWide, 1.0),
        ("visemeih", Wide, 1.0),
        ("visemei", Wide, 1.0),
        ("visemeoh", OpenAndRound, 1.0),
        ("visemeo", OpenAndRound, 1.0),
        ("visemeou", Round, 1.0),
        ("visemeu", Round, 1.0),
    ],
    is_of_whole_mouths: true,
};

const FIVE_OF_VRM: Family = Family {
    needs: &["aa", "ih", "ou", "ee", "oh"],
    shapes: &[
        ("aa", Open, 1.0),
        ("aa", Tongue, 0.15),
        ("ih", Wide, 1.0),
        ("ih", Hiss, 0.45),
        ("ih", Teeth, 0.15),
        ("ou", Round, 1.0),
        ("ee", OpenAndWide, 1.0),
        ("oh", OpenAndRound, 1.0),
    ],
    is_of_whole_mouths: true,
};

const FIVE_OF_VROID: Family = Family {
    needs: &["fclmtha", "fclmthi", "fclmthu", "fclmthe", "fclmtho"],
    shapes: &[
        ("fclmtha", Open, 1.0),
        ("fclmtha", Tongue, 0.15),
        ("fclmthi", Wide, 1.0),
        ("fclmthi", Hiss, 0.45),
        ("fclmthi", Teeth, 0.15),
        ("fclmthu", Round, 1.0),
        ("fclmthe", OpenAndWide, 1.0),
        ("fclmtho", OpenAndRound, 1.0),
    ],
    is_of_whole_mouths: true,
};

const FIVE_VOWELS: Family = Family {
    needs: &["a", "i", "u", "e", "o"],
    shapes: &[
        ("a", Open, 1.0),
        ("a", Tongue, 0.15),
        ("i", Wide, 1.0),
        ("i", Hiss, 0.45),
        ("i", Teeth, 0.15),
        ("u", Round, 1.0),
        ("e", OpenAndWide, 1.0),
        ("o", OpenAndRound, 1.0),
    ],
    is_of_whole_mouths: true,
};

const FIFTY_TWO_OF_ARKIT: Family = Family {
    needs: &["jawopen"],
    shapes: &[
        ("jawopen", Open, 0.65),
        ("jawopen", Round, 0.12),
        ("jawopen", Wide, 0.08),
        ("jawopen", Tongue, 0.18),
        ("jawopen", Hiss, 0.06),
        ("jawopen", Teeth, 0.05),
        ("mouthfunnel", Round, 0.35),
        ("mouthpucker", Round, 0.65),
        ("mouthstretchl", Wide, 0.45),
        ("mouthstretchl", Hiss, 0.3),
        ("mouthstretchr", Wide, 0.45),
        ("mouthstretchr", Hiss, 0.3),
        ("mouthlowerdownl", Open, 0.35),
        ("mouthlowerdownl", Wide, 0.2),
        ("mouthlowerdownl", Hiss, 0.3),
        ("mouthlowerdownr", Open, 0.35),
        ("mouthlowerdownr", Wide, 0.2),
        ("mouthlowerdownr", Hiss, 0.3),
        ("mouthupperupl", Open, 0.15),
        ("mouthupperupl", Hiss, 0.2),
        ("mouthupperupl", Teeth, 0.25),
        ("mouthupperupr", Open, 0.15),
        ("mouthupperupr", Hiss, 0.2),
        ("mouthupperupr", Teeth, 0.25),
        ("mouthrolllower", Teeth, 0.6),
        ("mouthrolllower", Closed, 0.25),
        ("mouthrollupper", Closed, 0.2),
        ("mouthpressl", Closed, 0.5),
        ("mouthpressr", Closed, 0.5),
    ],
    is_of_whole_mouths: false,
};

const LETTERS_OF_RHUBARB: Family = Family {
    needs: &["a", "b", "c", "d", "e", "f"],
    shapes: &[
        ("a", Closed, 1.0),
        ("b", Wide, 1.0),
        ("b", Hiss, 1.0),
        ("c", OpenAndWide, 1.0),
        ("d", Open, 1.0),
        ("e", OpenAndRound, 1.0),
        ("f", Round, 1.0),
        ("g", Teeth, 1.0),
        ("h", Tongue, 1.0),
    ],
    is_of_whole_mouths: true,
};

const A_MOUTH_THAT_ONLY_OPENS: Family = Family {
    needs: &["mouthopen"],
    shapes: &[
        ("mouthopen", Open, 1.0),
        ("mouthopen", Round, 0.35),
        ("mouthopen", Wide, 0.2),
        ("mouthopen", Tongue, 0.15),
        ("mouthopen", Hiss, 0.1),
    ],
    is_of_whole_mouths: false,
};

const AN_OPEN_MOUTH_ALONE: Family = Family {
    needs: &["openmouth"],
    shapes: &[
        ("openmouth", Open, 1.0),
        ("openmouth", Round, 0.35),
        ("openmouth", Wide, 0.2),
        ("openmouth", Tongue, 0.15),
        ("openmouth", Hiss, 0.1),
    ],
    is_of_whole_mouths: false,
};

const FAMILIES: [&Family; 8] = [
    &VISEMES,
    &FIVE_OF_VRM,
    &FIVE_OF_VROID,
    &FIFTY_TWO_OF_ARKIT,
    &FIVE_VOWELS,
    &LETTERS_OF_RHUBARB,
    &A_MOUTH_THAT_ONLY_OPENS,
    &AN_OPEN_MOUTH_ALONE,
];

const A_JAW: [(Facet, f32); 5] = [
    (Open, 1.0),
    (Round, 0.3),
    (Wide, 0.2),
    (Tongue, 0.2),
    (Hiss, 0.12),
];

fn plainly(name: &str) -> String {
    let last = name
        .rsplit(PARTS_OF_A_NAME)
        .find(|part| part.chars().any(char::is_alphabetic))
        .unwrap_or(name);

    let plain: String = last
        .chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();

    [("left", "l"), ("right", "r")]
        .into_iter()
        .find_map(|(side, letter)| Some(format!("{}{letter}", plain.strip_suffix(side)?)))
        .unwrap_or(plain)
}

fn is_called(plain: &str, wanted: &str) -> bool {
    plain == wanted || wanted.len() >= LONG_ENOUGH_TO_END_A_NAME && plain.ends_with(wanted)
}

fn facets_of(mouth: Mouth, tells_pairs: bool) -> [f32; FACETS] {
    let (with_wide, with_round) = if tells_pairs {
        (mouth.open.min(mouth.wide), mouth.open.min(mouth.round))
    } else {
        (0.0, 0.0)
    };

    [
        mouth.closed,
        (mouth.open - with_wide - with_round).max(0.0),
        mouth.wide - with_wide,
        mouth.round - with_round,
        mouth.teeth,
        mouth.tongue,
        mouth.hiss,
        2.0 * with_wide,
        2.0 * with_round,
    ]
}

fn said_of(text: &str) -> impl Iterator<Item = (&str, f32)> {
    text.split(',')
        .map(str::trim)
        .filter(|said| !said.is_empty())
        .take(MOST_SHAPES_SAID)
        .map(|said| {
            said.rsplit_once(':')
                .and_then(|(name, share)| {
                    let share: f32 = share.trim().parse().ok()?;

                    share
                        .is_finite()
                        .then(|| (name.trim(), share.clamp(-MOST_OF_A_SHAPE, MOST_OF_A_SHAPE)))
                })
                .unwrap_or((said, 1.0))
        })
}

#[derive(Default)]
struct Gathered(BTreeMap<usize, Vec<(Facet, f32)>>);

impl Gathered {
    fn takes(&mut self, morph: usize, facet: Facet, share: f32) {
        self.0.entry(morph).or_default().push((facet, share));
    }

    fn told(self) -> Vec<Moved> {
        self.0
            .into_iter()
            .map(|(morph, by)| Moved { morph, by })
            .collect()
    }
}

fn guessed(names: &[String]) -> Option<&'static Family> {
    FAMILIES.into_iter().find(|family| {
        family
            .needs
            .iter()
            .all(|wanted| names.iter().any(|plain| is_called(plain, wanted)))
    })
}

fn jaw_by_its_name(rig: &Rig) -> Option<usize> {
    rig.joints.iter().position(|joint| {
        let plain = plainly(&joint.name);

        plain.contains(JAW) && !NO_LOWER_JAW.iter().any(|other| plain.contains(other))
    })
}

impl Speaks {
    pub fn of(rig: &Rig, lips: &Lips) -> Option<Self> {
        let names: Vec<String> = rig
            .morphs
            .iter()
            .map(|morph| plainly(&morph.name))
            .collect();
        let family = guessed(&names);
        let said = lips.said();
        let is_said = |facet: Facet| {
            said.iter()
                .any(|(said, text)| *said == facet && !text.trim().is_empty())
        };

        let mut moved = Gathered::default();

        for (wanted, facet, share) in family.into_iter().flat_map(|family| family.shapes) {
            if is_said(*facet) {
                continue;
            }

            names
                .iter()
                .enumerate()
                .filter(|(_, plain)| is_called(plain, wanted))
                .for_each(|(morph, _)| moved.takes(morph, *facet, *share));
        }

        for (facet, text) in said {
            for (name, share) in said_of(text) {
                rig.morphs
                    .iter()
                    .enumerate()
                    .filter(|(_, morph)| morph.name == name)
                    .for_each(|(morph, _)| moved.takes(morph, facet, share));

                if rig.morph_named(name).is_none() {
                    tracing::warn!(name, "a face has no shape its lips name");
                }
            }
        }

        let moved = moved.told();
        let joint = if lips.jaw.is_empty() {
            moved.is_empty().then(|| jaw_by_its_name(rig)).flatten()
        } else {
            let joint = rig.joint_named(&lips.jaw);

            if joint.is_none() {
                tracing::warn!(name = lips.jaw, "a face has no jaw of that name");
            }

            joint
        };
        let jaw = joint.map(|joint| Jaw {
            joint,
            opens: lips.opens.to_radians(),
        });

        (!moved.is_empty() || jaw.is_some()).then(|| Self {
            moved,
            jaw,
            is_of_whole_mouths: family.is_some_and(|family| family.is_of_whole_mouths),
            tells_pairs: family.is_some_and(|family| family.is_of_whole_mouths)
                && said.iter().all(|(_, text)| text.trim().is_empty()),
        })
    }

    pub fn weights(&self, mouth: Mouth) -> impl Iterator<Item = (usize, f32)> {
        let facets = facets_of(mouth, self.tells_pairs);
        let whole: f32 = facets.iter().sum();
        let held = if self.is_of_whole_mouths {
            1.0 / whole.max(1.0)
        } else {
            1.0
        };

        self.moved.iter().map(move |moved| {
            let weight: f32 = moved
                .by
                .iter()
                .map(|(facet, share)| facets[*facet as usize] * share)
                .sum();

            (moved.morph, weight * held)
        })
    }

    pub fn jaw_in(&self, mouth: Mouth) -> Option<Jaw> {
        let facets = facets_of(mouth, false);
        let opens: f32 = A_JAW
            .iter()
            .map(|(facet, share)| facets[*facet as usize] * share)
            .sum();

        self.jaw.map(|jaw| Jaw {
            opens: jaw.opens * opens.min(1.0) * mouth.speaks,
            ..jaw
        })
    }
}
