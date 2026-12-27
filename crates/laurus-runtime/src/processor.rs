use std::{hint::black_box, io, process::ExitCode};

pub(crate) const BASELINE: Level = Level::V3;

const EXIT_OF_A_PROCESSOR_THAT_LACKS: u8 = 69;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    V1,
    V2,
    V3,
    V4,
    Alone,
}

impl Level {
    pub const fn name(self) -> &'static str {
        match self {
            Self::V1 => "x86-64",
            Self::V2 => "x86-64-v2",
            Self::V3 => "x86-64-v3",
            Self::V4 => "x86-64-v4",
            Self::Alone => "this kind of processor alone",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Processors {
    pub level: Level,
    pub past_the_baseline: Vec<String>,
}

impl Processors {
    pub(crate) fn needing<'a>(features: impl IntoIterator<Item = &'a str>) -> Self {
        let mut level = Level::V1;
        let mut past_the_baseline = Vec::new();

        for name in features {
            let of_this = level_of(name);

            level = level.max(of_this);

            if of_this > BASELINE {
                past_the_baseline.push(name.to_owned());
            }
        }

        past_the_baseline.sort();

        Self {
            level,
            past_the_baseline,
        }
    }

    pub fn is_past_the_baseline(&self) -> bool {
        !self.past_the_baseline.is_empty()
    }

    pub fn said(&self) -> String {
        let past = self.past_the_baseline.join(", ");
        let baseline = BASELINE.name();

        match self.level {
            Level::Alone => format!(
                "runs on processors like the one it was built for alone, needing {past} past {baseline}"
            ),

            level if self.is_past_the_baseline() => format!(
                "runs on {} processors and later only, needing {past} past {baseline}",
                level.name()
            ),

            level => format!("runs on {} processors and later", level.name()),
        }
    }
}

#[derive(Clone, Copy)]
enum Word {
    BasicEcx,
    BasicEdx,
    SeventhEbx,
    SeventhEcx,
    SeventhEdx,
    SeventhNextEax,
    SeventhNextEdx,
    Saved,
    Extended,
}

#[derive(Clone, Copy)]
struct Feature {
    name: &'static str,
    word: Word,
    bits: u32,
    level: Level,
    is_compiled_in: bool,
}

macro_rules! features {
    ($($name:tt in $word:ident bits $($bit:literal)+ of $level:ident;)+) => {
        const FEATURES: &[Feature] = &[$(Feature {
            name: $name,
            word: Word::$word,
            bits: $((1 << $bit))|+,
            level: Level::$level,
            is_compiled_in: cfg!(target_feature = $name),
        }),+];
    };
}

features! {
    "fxsr" in BasicEdx bits 24 of V1;
    "sse" in BasicEdx bits 25 of V1;
    "sse2" in BasicEdx bits 26 of V1;
    "sse3" in BasicEcx bits 0 of V2;
    "ssse3" in BasicEcx bits 9 of V2;
    "cmpxchg16b" in BasicEcx bits 13 of V2;
    "sse4.1" in BasicEcx bits 19 of V2;
    "sse4.2" in BasicEcx bits 20 of V2;
    "popcnt" in BasicEcx bits 23 of V2;
    "avx" in BasicEcx bits 27 28 of V3;
    "avx2" in SeventhEbx bits 5 of V3;
    "bmi1" in SeventhEbx bits 3 of V3;
    "bmi2" in SeventhEbx bits 8 of V3;
    "f16c" in BasicEcx bits 29 of V3;
    "fma" in BasicEcx bits 12 of V3;
    "lzcnt" in Extended bits 5 of V3;
    "movbe" in BasicEcx bits 22 of V3;
    "xsave" in BasicEcx bits 26 of V3;
    "avx512f" in SeventhEbx bits 16 of V4;
    "avx512bw" in SeventhEbx bits 30 of V4;
    "avx512cd" in SeventhEbx bits 28 of V4;
    "avx512dq" in SeventhEbx bits 17 of V4;
    "avx512vl" in SeventhEbx bits 31 of V4;
    "pclmulqdq" in BasicEcx bits 1 of Alone;
    "aes" in BasicEcx bits 25 of Alone;
    "rdrand" in BasicEcx bits 30 of Alone;
    "rtm" in SeventhEbx bits 11 of Alone;
    "rdseed" in SeventhEbx bits 18 of Alone;
    "adx" in SeventhEbx bits 19 of Alone;
    "avx512ifma" in SeventhEbx bits 21 of Alone;
    "sha" in SeventhEbx bits 29 of Alone;
    "avx512vbmi" in SeventhEcx bits 1 of Alone;
    "avx512vbmi2" in SeventhEcx bits 6 of Alone;
    "gfni" in SeventhEcx bits 8 of Alone;
    "vaes" in SeventhEcx bits 9 of Alone;
    "vpclmulqdq" in SeventhEcx bits 10 of Alone;
    "avx512vnni" in SeventhEcx bits 11 of Alone;
    "avx512bitalg" in SeventhEcx bits 12 of Alone;
    "avx512vpopcntdq" in SeventhEcx bits 14 of Alone;
    "avx512vp2intersect" in SeventhEdx bits 8 of Alone;
    "avx512fp16" in SeventhEdx bits 23 of Alone;
    "sha512" in SeventhNextEax bits 0 of Alone;
    "sm3" in SeventhNextEax bits 1 of Alone;
    "sm4" in SeventhNextEax bits 2 of Alone;
    "avxvnni" in SeventhNextEax bits 4 of Alone;
    "avx512bf16" in SeventhNextEax bits 5 of Alone;
    "avxifma" in SeventhNextEax bits 23 of Alone;
    "avxvnniint8" in SeventhNextEdx bits 4 of Alone;
    "avxneconvert" in SeventhNextEdx bits 5 of Alone;
    "avxvnniint16" in SeventhNextEdx bits 10 of Alone;
    "xsaveopt" in Saved bits 0 of Alone;
    "xsavec" in Saved bits 1 of Alone;
    "xsaves" in Saved bits 3 of Alone;
    "sse4a" in Extended bits 6 of Alone;
    "tbm" in Extended bits 21 of Alone;
}

fn level_of(name: &str) -> Level {
    FEATURES
        .iter()
        .find(|feature| feature.name == name)
        .map_or(Level::Alone, |feature| feature.level)
}

#[cfg(target_arch = "x86_64")]
fn read_here(word: Word) -> u32 {
    use core::arch::x86_64::{__cpuid, __cpuid_count};

    const EXTENDED: u32 = 0x8000_0000;

    let has_leaf = |base: u32, leaf: u32| __cpuid(base).eax >= leaf;
    let seventh = |subleaf: u32| {
        (has_leaf(0, 7) && __cpuid_count(7, 0).eax >= subleaf).then(|| __cpuid_count(7, subleaf))
    };

    match word {
        Word::BasicEcx => __cpuid(1).ecx,
        Word::BasicEdx => __cpuid(1).edx,
        Word::SeventhEbx => seventh(0).map_or(0, |read| read.ebx),
        Word::SeventhEcx => seventh(0).map_or(0, |read| read.ecx),
        Word::SeventhEdx => seventh(0).map_or(0, |read| read.edx),
        Word::SeventhNextEax => seventh(1).map_or(0, |read| read.eax),
        Word::SeventhNextEdx => seventh(1).map_or(0, |read| read.edx),

        Word::Saved if has_leaf(0, 0xd) => __cpuid_count(0xd, 1).eax,

        Word::Extended if has_leaf(EXTENDED, EXTENDED + 1) => __cpuid(EXTENDED + 1).ecx,

        Word::Saved | Word::Extended => 0,
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn read_here(_: Word) -> u32 {
    u32::MAX
}

fn lacking(features: &[Feature], read: impl Fn(Word) -> u32) -> u64 {
    let mut lacking = 0;

    for (at, feature) in features.iter().enumerate() {
        if feature.is_compiled_in && black_box(read(feature.word) & feature.bits) != feature.bits {
            lacking |= 1 << at;
        }
    }

    lacking
}

fn told(program: &str, lacking: u64, into: &mut dyn io::Write) -> io::Result<()> {
    into.write_all(program.as_bytes())?;
    into.write_all(
        b": this processor cannot run this program, which needs what it does not have:",
    )?;

    for (at, feature) in FEATURES.iter().enumerate() {
        if lacking & (1 << at) != 0 {
            into.write_all(b" ")?;
            into.write_all(feature.name.as_bytes())?;
        }
    }

    into.write_all(b"\n")
}

pub fn refused_by_the_processor(program: &str) -> Option<ExitCode> {
    let lacking = lacking(FEATURES, read_here);

    if lacking == 0 {
        return None;
    }

    told(program, lacking, &mut io::stderr()).ok();

    Some(ExitCode::from(EXIT_OF_A_PROCESSOR_THAT_LACKS))
}

#[cfg(test)]
mod tests;
