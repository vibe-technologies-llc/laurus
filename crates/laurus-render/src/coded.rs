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

use crate::{
    error::{Error, Result},
    rays::{COUNTS_RAYS, Either},
    shaders::{basked, beyond, bounced, fogged, glazed, glinted, probed, surface, traced},
    shone::ByGlass,
};

const HOOK: &str = "laurusChosen";
const ANSWERS_AT: &CStr = c"computeMain";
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
    basked, beyond, bounced, fogged, glazed, glinted, probed, surface, traced,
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
    of: Each<Launch>,
    counting: Counting,
    with_decals: Launch,
    in_weather: Launch,
    beyond_by_stains: Launch,
}

struct Counting {
    traced: Launch,
    bounced: Launch,
    fogged: Launch,
    glazed: Launch,
    glinted: Launch,
}

impl Launches {
    fn of(device: &Device) -> Result<Self> {
        let _opens = span("open the shaders that meet materials' code");
        let words = Each::opened();
        let once_used = device.compiling_once_used();

        let plain =
            |program, words, entry| Launch::new(device, program, words, entry, Switches::NONE);
        let counting =
            |program, words, entry| Launch::new(&once_used, program, words, entry, COUNTS_RAYS);

        Ok(Self {
            with_decals: plain(&surface::PROGRAM, &words.surface, &surface::DECALLED_MAIN)?,
            in_weather: plain(&surface::PROGRAM, &words.surface, &surface::WEATHERED_MAIN)?,
            beyond_by_stains: plain(&beyond::PROGRAM, &words.beyond, &beyond::STAINED_MAIN)?,
            counting: Counting {
                traced: counting(&traced::PROGRAM, &words.traced, &traced::COMPUTE_MAIN)?,
                bounced: counting(&bounced::PROGRAM, &words.bounced, &bounced::COMPUTE_MAIN)?,
                fogged: counting(&fogged::PROGRAM, &words.fogged, &fogged::COMPUTE_MAIN)?,
                glazed: counting(&glazed::PROGRAM, &words.glazed, &glazed::COMPUTE_MAIN)?,
                glinted: counting(&glinted::PROGRAM, &words.glinted, &glinted::COMPUTE_MAIN)?,
            },
            of: Each {
                basked: plain(&basked::PROGRAM, &words.basked, &basked::COMPUTE_MAIN)?,
                beyond: plain(&beyond::PROGRAM, &words.beyond, &beyond::COMPUTE_MAIN)?,
                bounced: plain(&bounced::PROGRAM, &words.bounced, &bounced::COMPUTE_MAIN)?,
                fogged: plain(&fogged::PROGRAM, &words.fogged, &fogged::COMPUTE_MAIN)?,
                glazed: plain(&glazed::PROGRAM, &words.glazed, &glazed::COMPUTE_MAIN)?,
                glinted: plain(&glinted::PROGRAM, &words.glinted, &glinted::COMPUTE_MAIN)?,
                probed: plain(&probed::PROGRAM, &words.probed, &probed::COMPUTE_MAIN)?,
                surface: plain(&surface::PROGRAM, &words.surface, &surface::COMPUTE_MAIN)?,
                traced: Launch::new(
                    &once_used,
                    &traced::PROGRAM,
                    &words.traced,
                    &traced::COMPUTE_MAIN,
                    Switches::NONE,
                )?,
            },
        })
    }

    fn answered_by(&self, device: &Device, code: &Code) -> Result<Each<Answer>> {
        let words: Words = code::joined(&ANSWERS, HOOK, &SEAM, code)
            .map_err(|source| Error::NotJoined { source })?
            .into();
        let once_used = device.compiling_once_used();

        let answer = |launch: &Launch| launch.answered_by(device, &words, ANSWERS_AT);
        let of = &self.of;

        Ok(Each {
            basked: answer(&of.basked)?,
            beyond: answer(&of.beyond)?,
            bounced: answer(&of.bounced)?,
            fogged: answer(&of.fogged)?,
            glazed: answer(&of.glazed)?,
            glinted: answer(&of.glinted)?,
            probed: answer(&of.probed)?,
            surface: answer(&of.surface)?,
            traced: of.traced.answered_by(&once_used, &words, ANSWERS_AT)?,
        })
    }
}

pub(crate) struct Joint {
    numbers: BTreeSet<u32>,
    pub surface: Compute,
    pub surface_with_decals: Compute,
    pub surface_in_weather: Compute,
    pub traced: Either,
    pub bounced: Either,
    pub fogged: Either,
    pub glazed: Either,
    pub glinted: Either,
    pub beyond: ByGlass,
    pub probed: Compute,
    pub basked: Compute,
}

impl Joint {
    fn of(
        device: &Device,
        launches: &Launches,
        answers: &BTreeMap<u32, Each<Answer>>,
    ) -> Result<Self> {
        let once_used = device.compiling_once_used();

        let linked = |device: &Device, launch: &Launch, of: fn(&Each<Answer>) -> &Answer| {
            let answers: Vec<_> = answers
                .iter()
                .map(|(number, each)| (*number, of(each).clone()))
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
        } = launches;

        Ok(Self {
            numbers: answers.keys().copied().collect(),
            surface: alone(&of.surface, |each| &each.surface)?,
            surface_with_decals: alone(with_decals, |each| &each.surface)?,
            surface_in_weather: alone(in_weather, |each| &each.surface)?,
            traced: either(&once_used, &of.traced, &counting.traced, |each| {
                &each.traced
            })?,
            bounced: either(device, &of.bounced, &counting.bounced, |each| &each.bounced)?,
            fogged: either(device, &of.fogged, &counting.fogged, |each| &each.fogged)?,
            glazed: either(device, &of.glazed, &counting.glazed, |each| &each.glazed)?,
            glinted: either(device, &of.glinted, &counting.glinted, |each| &each.glinted)?,
            beyond: ByGlass {
                without: alone(&of.beyond, |each| &each.beyond)?,
                with: alone(beyond_by_stains, |each| &each.beyond)?,
            },
            probed: alone(&of.probed, |each| &each.probed)?,
            basked: alone(&of.basked, |each| &each.basked)?,
        })
    }
}

#[derive(Default)]
struct Kept {
    launches: Option<Launches>,
    answers: BTreeMap<u32, Each<Answer>>,
}

impl Kept {
    fn joint(&mut self, device: &Device, codes: &[CodeId]) -> Result<Joint> {
        let _joins = span("join materials' code");

        let launches = match &mut self.launches {
            Some(launches) => launches,
            none => none.insert(Launches::of(device)?),
        };

        self.answers
            .retain(|number, _| codes.iter().any(|id| id.number() == *number));

        for id in codes {
            if let Entry::Vacant(new) = self.answers.entry(id.number()) {
                new.insert(launches.answered_by(device, &id.code().0)?);
            }
        }

        Joint::of(device, launches, &self.answers)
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
