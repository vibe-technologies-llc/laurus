use laurus_platform::Size;
use laurus_vk::{
    Compute, Device, Format, Graph, Kept, Landed, Pass, Picture, Records, Switches,
    shader::{Binding, Entry, Program},
};

use crate::{
    error::Result,
    gpu::Gpu,
    likeness::THE_LIKENESS,
    shaders::{Raying, Unraying, rayed, unrayed},
    wanted::Telling,
};

pub(crate) const THE_RAYS: u64 = THE_LIKENESS + 1;

pub(crate) const COUNTS_RAYS: Switches = Switches::on(0);
const BYTES_OF_A_WORD: u64 = 4;
const WORDS_OF_THE_TOTALS: u64 = 3;
const BYTES_OF_ONE_NOT_COUNTED: u64 = BYTES_OF_A_WORD;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rays {
    pub total: u32,
    pub most: u32,
    pub pixels: u32,
}

impl Rays {
    pub(crate) fn landed(landed: &[Landed]) -> Option<Self> {
        let totals = landed.iter().find(|landed| landed.named == THE_RAYS)?;

        Self::read(totals.bytes())
    }

    pub(crate) fn read(totals: &[u8]) -> Option<Self> {
        let (words, _) = totals.as_chunks::<{ BYTES_OF_A_WORD as usize }>();
        let [total, most, pixels] = *words.first_chunk()?;

        Some(Self {
            total: u32::from_ne_bytes(total),
            most: u32::from_ne_bytes(most),
            pixels: u32::from_ne_bytes(pixels),
        })
    }

    pub fn mean(self) -> f32 {
        self.total as f32 / self.pixels.max(1) as f32
    }
}

pub(crate) struct Either {
    plain: Compute,
    counting: Compute,
}

pub(crate) struct Counter {
    unrayed: Compute,
    rayed: Compute,
}

pub(crate) struct Tally {
    counted: Option<Counted>,
    telling: Telling,
}

#[derive(Clone, Copy)]
pub(crate) struct Rooms {
    counts: Records,
    wanted: Records,
}

#[derive(Clone, Copy)]
struct Counted {
    counts: Records,
    totals: Records,
}

impl Either {
    pub fn new(device: &Device, program: &Program, entry: &Entry) -> Result<Self> {
        Self::switched(device, program, entry, Switches::NONE)
    }

    pub fn switched(
        device: &Device,
        program: &Program,
        entry: &Entry,
        switches: Switches,
    ) -> Result<Self> {
        Ok(Self {
            plain: Compute::switched(device, program, entry, switches)?,
            counting: Compute::switched(
                &device.compiling_once_used(),
                program,
                entry,
                switches.and(COUNTS_RAYS),
            )?,
        })
    }

    pub const fn of(plain: Compute, counting: Compute) -> Self {
        Self { plain, counting }
    }

    pub const fn by(&self, tally: &Tally) -> &Compute {
        if tally.counted.is_some() {
            &self.counting
        } else {
            &self.plain
        }
    }
}

impl Tally {
    pub const fn not_counting(telling: Telling) -> Self {
        Self {
            counted: None,
            telling,
        }
    }

    pub fn room(&self, graph: &mut Graph<'_>) -> Rooms {
        Rooms {
            counts: match self.counted {
                Some(counted) => counted.counts,
                None => graph.records(BYTES_OF_ONE_NOT_COUNTED),
            },
            wanted: self.telling.room(graph),
        }
    }

    pub fn writes<'a>(&mut self, pass: &mut Pass<'_, 'a>, binding: Binding, room: Rooms) {
        match &mut self.counted {
            Some(counted) => counted.counts = pass.writes_upon_records(binding, room.counts),

            None => {
                pass.writes_records(binding, room.counts);
            }
        }
    }

    pub fn tells<'a>(&mut self, pass: &mut Pass<'_, 'a>, binding: Binding, room: Rooms) {
        self.telling.writes(pass, binding, room.wanted);
    }

    pub const fn telling(&self) -> Telling {
        self.telling
    }

    pub const fn as_told(&mut self) -> &mut Telling {
        &mut self.telling
    }
}

impl Counter {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device().compiling_once_used();

        Ok(Self {
            unrayed: Compute::new(&device, &unrayed::PROGRAM, &unrayed::COMPUTE_MAIN)?,
            rayed: Compute::new(&device, &rayed::PROGRAM, &rayed::COMPUTE_MAIN)?,
        })
    }

    pub fn begins<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        size: Size,
        is_asked: bool,
        telling: Telling,
    ) -> Tally {
        if !is_asked {
            return Tally::not_counting(telling);
        }

        let counts =
            graph.records(u64::from(size.width) * u64::from(size.height) * BYTES_OF_A_WORD);
        let totals = graph.records(WORDS_OF_THE_TOTALS * BYTES_OF_A_WORD);
        let unraying = Unraying {
            size: [size.width, size.height],
        };

        let mut pass = graph.compute(&self.unrayed, size, &unraying.bytes());

        Tally {
            counted: Some(Counted {
                counts: pass.writes_records(unrayed::bound::COUNTS, counts),
                totals: pass.writes_records(unrayed::bound::TOTALS, totals),
            }),
            telling,
        }
    }

    pub fn ends<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        kept: &'a Kept,
        size: Size,
        remembered: u32,
        tally: Tally,
    ) -> Option<Picture> {
        let Counted { counts, totals } = tally.counted?;
        let bytes = u64::from(size.width) * u64::from(size.height) * BYTES_OF_A_WORD;
        let had = graph.records_staying_in(kept, bytes);
        let raying = Raying {
            size: [size.width, size.height],
            remembered: had.map_or(0, |_| remembered),
        };
        let heat = graph.picture(size, Format::FourHalves);

        let is_fresh = had.is_none();
        let room = had.unwrap_or_else(|| graph.records(bytes));

        let mut pass = graph.compute(&self.rayed, size, &raying.bytes());

        pass.reads_records(rayed::bound::COUNTS, counts);

        let totals = pass.writes_upon_records(rayed::bound::TOTALS, totals);
        let picture = pass.writes(rayed::bound::HEAT, heat);

        if is_fresh {
            let means = pass.writes_records(rayed::bound::MEANS, room);

            graph.keep_records(means, kept);
        } else {
            pass.writes_upon_records(rayed::bound::MEANS, room);
        }

        graph.read_records_once_they_land(totals, THE_RAYS);

        Some(picture)
    }
}
