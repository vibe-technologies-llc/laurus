use std::collections::VecDeque;

use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Landed, Picture};

use crate::{
    error::Result,
    gpu::Gpu,
    likeness::THE_LIKENESS,
    shaders::{SightAsked, sighted},
};

const MOST_LOOKED_FOR: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub whose: u64,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub metres_ahead: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seeable {
    pub whose: u64,
    pub share: f32,
}

pub(crate) struct Asked {
    named: u64,
    of: Vec<u64>,
}

pub(crate) struct Sights {
    sighted: Compute,
    named: u64,
    asked: VecDeque<Asked>,
    seen: Option<Vec<Seeable>>,
}

impl Sights {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            sighted: Compute::new(gpu.device(), &sighted::PROGRAM, &sighted::COMPUTE_MAIN)?,
            named: THE_LIKENESS,
            asked: VecDeque::new(),
            seen: None,
        })
    }

    pub fn looks<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        away: Picture,
        sights: &[Sight],
    ) -> Option<Asked> {
        let sights = &sights[..sights.len().min(MOST_LOOKED_FOR)];
        let size = Size {
            width: sights.len() as u32,
            height: 1,
        };

        if sights.is_empty() {
            return None;
        }

        let asked: Vec<u8> = sights
            .iter()
            .flat_map(|sight| {
                SightAsked {
                    at: sight.at,
                    size: sight.size,
                    ahead: sight.metres_ahead,
                    spare: 0,
                }
                .bytes()
            })
            .collect();
        let blank = graph.picture(size, Format::FourFloats);
        let mut pass = graph.compute(&self.sighted, size, &[]);

        pass.reads(sighted::bound::AWAY, away)
            .is_given(sighted::bound::ASKED, &asked);

        let seen = pass.writes(sighted::bound::SEEN, blank);
        let named = self.named + 1;

        graph.read_once_it_lands(seen, named);

        Some(Asked {
            named,
            of: sights.iter().map(|sight| sight.whose).collect(),
        })
    }

    pub fn hears(&mut self, asked: Option<Asked>, landed: &[Landed]) {
        if let Some(asked) = asked {
            self.named = asked.named;
            self.asked.push_back(asked);
        }

        for landed in landed {
            while let Some(asked) = self.asked.pop_front_if(|asked| asked.named <= landed.named) {
                if asked.named == landed.named {
                    self.seen = Some(
                        asked
                            .of
                            .into_iter()
                            .zip(landed.pixels())
                            .map(|(whose, [share, ..])| Seeable { whose, share })
                            .collect(),
                    );
                }
            }
        }
    }

    pub const fn take_what_was_seen(&mut self) -> Option<Vec<Seeable>> {
        self.seen.take()
    }
}
