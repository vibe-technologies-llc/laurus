mod holes;

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    ffi::CStr,
    sync::{
        Arc, LazyLock, Weak,
        atomic::{AtomicU32, Ordering},
    },
};

use laurus_core::span;
use laurus_vk::{
    Answer, Behind, Compute, Device, Launch, Switches,
    code::{self, Code, Passed, Seam, Signature},
};
use lz4_flex::block::decompress_size_prepended;

pub(crate) use self::holes::Holes;
use crate::{
    error::{Error, Result},
    rays::{COUNTS_RAYS, Either},
    shaders::{
        basked, beyond, bounced, fogged, followed, glazed, glinted, probed, seeped, surface, traced,
    },
    shone::ByGlass,
};

const HOOK: &str = "laurusChosen";
const ANSWERS_AT: &CStr = c"computeMain";
const TELLS_OF_HOLES_AT: &CStr = c"holedMain";
const SOME_ARE_CUT: Switches = Switches::on(3);
const ANSWERS_OF_A_CODE: u32 = 2;
const WHETHER_IT_IS_THERE: u32 = 1;
const CUTS: &str = "laurusCut";
const CUTS_IN_TIME: &str = "laurusCutInTime";
const LETS_THROUGH: &str = "laurusLets";
const SHEENS: &str = "laurusSheens";
const SEEPS: &str = "laurusSeeps";
const COATS: &str = "laurusCoats";
const GRAINS: &str = "laurusGrains";
const SEAM: Seam = Seam {
    works: Signature {
        name: "laurusWorks",
        gives: Passed::Nothing,
        takes: &[
            Passed::Unsigned(4),
            Passed::Unsigned(1),
            Passed::Unsigned(1),
            Passed::Unsigned(3),
            Passed::Float(2),
            Passed::Float(4),
            Passed::Float(1),
            Passed::Float(2),
            Passed::Float(4),
            Passed::Float(1),
            Passed::Float(4),
            Passed::Float(4),
            Passed::Float(4),
            Passed::Float(3),
            Passed::Float(3),
            Passed::Float(3),
            Passed::Float(4),
            Passed::Float(1),
            Passed::Unsigned(1),
            Passed::ChangedFloat(3),
            Passed::ChangedFloat(3),
            Passed::ChangedFloat(3),
            Passed::ChangedFloat(4),
        ],
    },
    asks: &[
        Signature {
            name: "laurusWord",
            gives: Passed::Unsigned(1),
            takes: &[Passed::Unsigned(4), Passed::Unsigned(1)],
        },
        Signature {
            name: "laurusReads",
            gives: Passed::Float(4),
            takes: &[
                Passed::Unsigned(1),
                Passed::Unsigned(1),
                Passed::Float(2),
                Passed::Float(4),
                Passed::Float(1),
            ],
        },
        Signature {
            name: "laurusTint",
            gives: Passed::Float(4),
            takes: &[Passed::Unsigned(1), Passed::Unsigned(3), Passed::Float(2)],
        },
        Signature {
            name: "laurusSet",
            gives: Passed::Unsigned(1),
            takes: &[
                Passed::Unsigned(1),
                Passed::Unsigned(1),
                Passed::Unsigned(3),
                Passed::Float(2),
                Passed::Float(4),
                Passed::Float(1),
                Passed::ChangedFloat(2),
                Passed::ChangedFloat(4),
                Passed::ChangedFloat(1),
            ],
        },
        Signature {
            name: "laurusHeld",
            gives: Passed::Float(2),
            takes: &[Passed::Float(2)],
        },
        Signature {
            name: "laurusCorner",
            gives: Passed::Float(3),
            takes: &[Passed::Unsigned(1), Passed::Unsigned(1)],
        },
        Signature {
            name: CUTS,
            gives: Passed::Float(1),
            takes: &[Passed::Float(1), Passed::Float(1)],
        },
        Signature {
            name: CUTS_IN_TIME,
            gives: Passed::Float(1),
            takes: &[Passed::Float(1), Passed::Float(1)],
        },
        Signature {
            name: LETS_THROUGH,
            gives: Passed::Float(1),
            takes: &[Passed::Float(1), Passed::Float(1)],
        },
        Signature {
            name: SHEENS,
            gives: Passed::Float(1),
            takes: &[Passed::Float(3), Passed::Float(1), Passed::Float(1)],
        },
        Signature {
            name: SEEPS,
            gives: Passed::Float(1),
            takes: &[
                Passed::Float(3),
                Passed::Float(1),
                Passed::Float(1),
                Passed::Float(1),
            ],
        },
        Signature {
            name: COATS,
            gives: Passed::Float(1),
            takes: &[
                Passed::Float(1),
                Passed::Float(1),
                Passed::Float(3),
                Passed::Float(1),
            ],
        },
        Signature {
            name: GRAINS,
            gives: Passed::Float(1),
            takes: &[Passed::Float(1), Passed::Float(3), Passed::Float(1)],
        },
    ],
};

pub const VOCABULARY: Vocabulary = Vocabulary {
    module: include_str!("../shaders/vocabulary/laurus.slang"),
    worked: include_str!("../shaders/vocabulary/worked.slang"),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vocabulary {
    pub module: &'static str,
    pub worked: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceCode(Arc<Code>);

impl SurfaceCode {
    pub fn read(words: &[u32]) -> code::Result<Self> {
        Ok(Self(Arc::new(Code::read(words, &SEAM)?)))
    }

    pub fn words(&self) -> usize {
        self.0.words()
    }

    pub fn cuts(&self) -> bool {
        self.0.asks_for(&SEAM, CUTS) || self.cuts_in_time()
    }

    pub fn cuts_in_time(&self) -> bool {
        self.0.asks_for(&SEAM, CUTS_IN_TIME)
    }

    pub fn lets_through(&self) -> bool {
        self.0.asks_for(&SEAM, LETS_THROUGH)
    }

    pub fn sheens(&self) -> bool {
        self.0.asks_for(&SEAM, SHEENS)
    }

    pub fn seeps(&self) -> bool {
        self.0.asks_for(&SEAM, SEEPS)
    }

    pub fn coats(&self) -> bool {
        self.0.asks_for(&SEAM, COATS)
    }

    pub fn grains(&self) -> bool {
        self.0.asks_for(&SEAM, GRAINS)
    }
}

#[derive(Debug)]
struct Numbered {
    number: u32,
    code: SurfaceCode,
}

#[derive(Clone, Debug)]
pub struct CodeId(Arc<Numbered>);

impl CodeId {
    pub fn of(code: &SurfaceCode) -> Self {
        Self(Arc::new(Numbered {
            number: GIVEN.fetch_add(1, Ordering::Relaxed),
            code: code.clone(),
        }))
    }

    pub(crate) fn number(&self) -> u32 {
        self.0.number
    }

    pub fn code(&self) -> &SurfaceCode {
        &self.0.code
    }
}

impl PartialEq for CodeId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for CodeId {}

type Words = Arc<[u32]>;

macro_rules! those_that_meet_surfaces {
    ($($program:ident),+ $(,)?) => {
        struct Each<T> {
            $($program: T,)+
        }

        impl Each<Words> {
            fn opened() -> Self {
                Self {
                    $($program: opened(
                        stringify!($program),
                        include_bytes!(concat!(
                            env!("OUT_DIR"),
                            "/coded/",
                            stringify!($program),
                            ".lz4"
                        )),
                    ),)+
                }
            }
        }
    };
}

those_that_meet_surfaces!(
    basked, beyond, bounced, fogged, followed, glazed, glinted, probed, seeped, surface, traced,
);

static GIVEN: AtomicU32 = AtomicU32::new(0);
static ANSWERS: LazyLock<Words> = LazyLock::new(|| {
    opened(
        "answered",
        include_bytes!(concat!(env!("OUT_DIR"), "/coded/answered.lz4")),
    )
});

fn opened(name: &str, packed: &[u8]) -> Words {
    let bytes = decompress_size_prepended(packed)
        .unwrap_or_else(|why| panic!("{name} shipped with the engine is packed whole: {why}"));

    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

struct Launches {
    some_are_cut: bool,
    of: Each<Launch>,
    counting: Counting,
    with_decals: Launch,
    in_weather: Launch,
    beyond_by_stains: Launch,
}

struct Counting {
    traced: Launch,
    bounced: Launch,
    seeped: Launch,
    fogged: Launch,
    glazed: Launch,
    glinted: Launch,
}

impl Launches {
    fn of(device: &Device, some_are_cut: bool) -> Result<Self> {
        let _opens = span("open the shaders that meet materials' code");
        let words = Each::opened();
        let once_used = device.compiling_once_used();
        let switches = if some_are_cut {
            SOME_ARE_CUT
        } else {
            Switches::NONE
        };

        let plain = |program, words, entry| Launch::new(device, program, words, entry, switches);
        let counting = |program, words, entry| {
            Launch::new(&once_used, program, words, entry, switches.and(COUNTS_RAYS))
        };

        Ok(Self {
            some_are_cut,
            with_decals: plain(&surface::PROGRAM, &words.surface, &surface::DECALLED_MAIN)?,
            in_weather: plain(&surface::PROGRAM, &words.surface, &surface::WEATHERED_MAIN)?,
            beyond_by_stains: plain(&beyond::PROGRAM, &words.beyond, &beyond::STAINED_MAIN)?,
            counting: Counting {
                traced: counting(&traced::PROGRAM, &words.traced, &traced::SEEPING_MAIN)?,
                bounced: counting(&bounced::PROGRAM, &words.bounced, &bounced::SEEPING_MAIN)?,
                seeped: counting(&seeped::PROGRAM, &words.seeped, &seeped::COMPUTE_MAIN)?,
                fogged: counting(&fogged::PROGRAM, &words.fogged, &fogged::SEEPING_MAIN)?,
                glazed: counting(&glazed::PROGRAM, &words.glazed, &glazed::COMPUTE_MAIN)?,
                glinted: counting(&glinted::PROGRAM, &words.glinted, &glinted::SEEPING_MAIN)?,
            },
            of: Each {
                basked: plain(&basked::PROGRAM, &words.basked, &basked::SEEPING_MAIN)?,
                beyond: plain(&beyond::PROGRAM, &words.beyond, &beyond::COMPUTE_MAIN)?,
                bounced: plain(&bounced::PROGRAM, &words.bounced, &bounced::SEEPING_MAIN)?,
                seeped: plain(&seeped::PROGRAM, &words.seeped, &seeped::COMPUTE_MAIN)?,
                fogged: plain(&fogged::PROGRAM, &words.fogged, &fogged::SEEPING_MAIN)?,
                followed: plain(&followed::PROGRAM, &words.followed, &followed::COMPUTE_MAIN)?,
                glazed: plain(&glazed::PROGRAM, &words.glazed, &glazed::COMPUTE_MAIN)?,
                glinted: plain(&glinted::PROGRAM, &words.glinted, &glinted::SEEPING_MAIN)?,
                probed: plain(&probed::PROGRAM, &words.probed, &probed::COMPUTE_MAIN)?,
                surface: plain(&surface::PROGRAM, &words.surface, &surface::COMPUTE_MAIN)?,
                traced: Launch::new(
                    &once_used,
                    &traced::PROGRAM,
                    &words.traced,
                    &traced::SEEPING_MAIN,
                    switches,
                )?,
            },
        })
    }

    fn answered_by(&self, device: &Device, code: &SurfaceCode) -> Result<Answers> {
        let words: Words = code::joined(&ANSWERS, HOOK, &SEAM, &code.0)
            .map_err(|source| Error::NotJoined { source })?
            .into();

        Ok(Answers {
            how_it_looks: self.answered_at(ANSWERS_AT, device, &words)?,
            whether_it_is_there: code
                .cuts()
                .then(|| self.answered_at(TELLS_OF_HOLES_AT, device, &words))
                .transpose()?,
        })
    }

    fn answered_at(
        &self,
        entry: &'static CStr,
        device: &Device,
        words: &Words,
    ) -> Result<Each<Answer>> {
        let once_used = device.compiling_once_used();

        let answer = |launch: &Launch| launch.answered_by(device, words, entry);
        let of = &self.of;

        Ok(Each {
            basked: answer(&of.basked)?,
            beyond: answer(&of.beyond)?,
            bounced: answer(&of.bounced)?,
            seeped: answer(&of.seeped)?,
            fogged: answer(&of.fogged)?,
            followed: answer(&of.followed)?,
            glazed: answer(&of.glazed)?,
            glinted: answer(&of.glinted)?,
            probed: answer(&of.probed)?,
            surface: answer(&of.surface)?,
            traced: of.traced.answered_by(&once_used, words, entry)?,
        })
    }
}

struct Answers {
    how_it_looks: Each<Answer>,
    whether_it_is_there: Option<Each<Answer>>,
}

impl Answers {
    fn numbered(&self, code: u32) -> impl Iterator<Item = (u32, &Each<Answer>)> {
        let first = code * ANSWERS_OF_A_CODE;
        let of_holes = self
            .whether_it_is_there
            .as_ref()
            .map(|each| (first + WHETHER_IT_IS_THERE, each));

        std::iter::once((first, &self.how_it_looks)).chain(of_holes)
    }
}

pub(crate) struct Joint {
    numbers: BTreeSet<u32>,
    pub holes: Option<Arc<Holes>>,
    pub surface: Compute,
    pub surface_with_decals: Compute,
    pub surface_in_weather: Compute,
    pub traced: Either,
    pub bounced: Either,
    pub seeped: Either,
    pub fogged: Either,
    pub glazed: Either,
    pub glinted: Either,
    pub beyond: ByGlass,
    pub followed: Compute,
    pub probed: Compute,
    pub basked: Compute,
}

impl Joint {
    fn of(
        device: &Device,
        launches: &Launches,
        answers: &BTreeMap<u32, Answers>,
        holes: Option<Arc<Holes>>,
    ) -> Result<Self> {
        let once_used = device.compiling_once_used();

        let linked = |device: &Device, launch: &Launch, of: fn(&Each<Answer>) -> &Answer| {
            let answers: Vec<_> = answers
                .iter()
                .flat_map(|(code, answers)| answers.numbered(*code))
                .map(|(number, each)| (number, of(each).clone()))
                .collect();

            launch.linked(device, &answers)
        };
        let alone = |launch, of| Ok::<_, Error>(linked(device, launch, of)?);
        let either = |device: &Device, plain, counting, of| {
            Ok::<_, Error>(Either::of(
                linked(device, plain, of)?,
                linked(&once_used, counting, of)?,
            ))
        };
        let Launches {
            of,
            counting,
            with_decals,
            in_weather,
            beyond_by_stains,
            ..
        } = launches;

        Ok(Self {
            numbers: answers.keys().copied().collect(),
            holes,
            surface: alone(&of.surface, |each| &each.surface)?,
            surface_with_decals: alone(with_decals, |each| &each.surface)?,
            surface_in_weather: alone(in_weather, |each| &each.surface)?,
            traced: either(&once_used, &of.traced, &counting.traced, |each| {
                &each.traced
            })?,
            bounced: either(device, &of.bounced, &counting.bounced, |each| &each.bounced)?,
            seeped: either(device, &of.seeped, &counting.seeped, |each| &each.seeped)?,
            fogged: either(device, &of.fogged, &counting.fogged, |each| &each.fogged)?,
            glazed: either(device, &of.glazed, &counting.glazed, |each| &each.glazed)?,
            glinted: either(device, &of.glinted, &counting.glinted, |each| &each.glinted)?,
            beyond: ByGlass {
                without: alone(&of.beyond, |each| &each.beyond)?,
                with: alone(beyond_by_stains, |each| &each.beyond)?,
            },
            followed: alone(&of.followed, |each| &each.followed)?,
            probed: alone(&of.probed, |each| &each.probed)?,
            basked: alone(&of.basked, |each| &each.basked)?,
        })
    }
}

#[derive(Default)]
struct Kept {
    launches: Option<Launches>,
    answers: BTreeMap<u32, Answers>,
    holes: Option<Arc<Holes>>,
}

impl Kept {
    fn joint(&mut self, device: &Device, codes: &[CodeId]) -> Result<Joint> {
        let _joins = span("join materials' code");

        let some_are_cut = codes.iter().any(|id| id.code().cuts());

        let launches = match &mut self.launches {
            Some(launches) if launches.some_are_cut == some_are_cut => launches,
            others => others.insert(Launches::of(device, some_are_cut)?),
        };

        self.answers
            .retain(|number, _| codes.iter().any(|id| id.number() == *number));

        for id in codes {
            if let Entry::Vacant(new) = self.answers.entry(id.number()) {
                new.insert(launches.answered_by(device, id.code())?);
            }
        }

        let holes = Holes::kept(&mut self.holes, device, codes)?;

        Joint::of(device, launches, &self.answers, holes)
    }
}

#[derive(Default)]
pub(crate) struct Codes {
    awaited: Vec<Weak<Numbered>>,
    kept: Kept,
    joint: Option<Box<Joint>>,
    coming: Option<(Box<Joint>, Behind)>,
}

impl Codes {
    pub fn awaits(&mut self, id: &CodeId) {
        self.awaited.push(Arc::downgrade(&id.0));
    }

    pub const fn joint(&self) -> Option<&Joint> {
        match &self.joint {
            Some(joint) => Some(joint),
            None => None,
        }
    }

    pub fn holes(&self) -> Option<&Holes> {
        self.joint().and_then(|joint| joint.holes.as_deref())
    }

    pub fn shown(&self) -> BTreeSet<u32> {
        self.joint()
            .map(|joint| joint.numbers.clone())
            .unwrap_or_default()
    }

    pub fn is_shown(&self, id: &CodeId) -> bool {
        self.joint()
            .is_some_and(|joint| joint.numbers.contains(&id.number()))
    }

    fn wanted(&mut self, worn: Vec<CodeId>) -> Vec<CodeId> {
        self.awaited.retain(|awaited| awaited.strong_count() > 0);

        let wanted: BTreeMap<u32, CodeId> = self
            .awaited
            .iter()
            .filter_map(Weak::upgrade)
            .map(CodeId)
            .chain(worn)
            .map(|id| (id.number(), id))
            .collect();

        wanted.into_values().collect()
    }

    pub fn follow(&mut self, device: &Device, worn: Vec<CodeId>) -> Result<bool> {
        if let Some((_, behind)) = &mut self.coming {
            if !behind.is_done()? {
                return Ok(false);
            }

            self.joint = self.coming.take().map(|(joint, _)| joint);
        }

        let wanted = self.wanted(worn);

        if wanted.is_empty() {
            self.joint = None;

            return Ok(true);
        }

        if wanted.iter().all(|id| self.is_shown(id)) {
            return Ok(true);
        }

        let kept = &mut self.kept;
        let (joint, behind) = device.compiling_behind(|device| kept.joint(device, &wanted))?;

        self.coming = Some((Box::new(joint), behind));

        Ok(false)
    }

    pub fn finish(&mut self, device: &Device, worn: Vec<CodeId>) -> Result<()> {
        self.coming = None;

        let wanted = self.wanted(worn);

        if wanted.is_empty() {
            self.joint = None;
        } else if !wanted.iter().all(|id| self.is_shown(id)) {
            let kept = &mut self.kept;

            self.joint = Some(Box::new(
                device.compiling_together(|device| kept.joint(device, &wanted))?,
            ));
        }

        Ok(())
    }
}
