use std::sync::Arc;

use laurus_vk::{Compute, Device, Format, Raster, Switches, code, shader::Entry};

use super::{CodeId, HOOK, SEAM, SurfaceCode, Words, opened};
use crate::{
    error::{Error, Result},
    rays::{COUNTS_RAYS, Either},
    shaders::{bathed, cut, flown, holed, lit, pierced, plumbed, reused, roofed, silhouette, sunk},
    shone::ByGlass,
    uncommonly::Uncommonly,
    watered::Watered,
};

macro_rules! asking {
    ($codes:expr, $program:ident) => {
        (
            &$program::PROGRAM,
            &asking(
                stringify!($program),
                include_bytes!(concat!(
                    env!("OUT_DIR"),
                    "/holing/",
                    stringify!($program),
                    ".lz4"
                )),
                $codes,
            )?,
        )
    };
}

fn asking(name: &str, packed: &[u8], codes: &[(u32, SurfaceCode)]) -> Result<Words> {
    let codes: Vec<_> = codes
        .iter()
        .map(|(number, code)| (*number, code.0.as_ref()))
        .collect();

    Ok(
        code::joined_among(&opened(name, packed), HOOK, &SEAM, &codes)
            .map_err(|source| Error::NotJoined { source })?
            .into(),
    )
}

pub(crate) struct Holes {
    numbers: Vec<u32>,
    pub cut: Raster,
    pub holed: Raster,
    pub pierced: Raster,
    pub silhouette: Raster,
    pub lit: Uncommonly<Watered<Either>>,
    pub reused: Uncommonly<Watered<Either>>,
    pub flown: Compute,
    pub flown_by_steps: Compute,
    pub bathed: Compute,
    pub bathed_where_some_lie: Compute,
    pub bathed_in_falling_weather: Compute,
    pub roofs_that_stand: Compute,
    pub roofs_that_move: Compute,
    pub plumbed: Compute,
    pub sunk: ByGlass,
}

fn numbers_of(codes: &[(u32, SurfaceCode)]) -> Vec<u32> {
    codes.iter().map(|(number, _)| *number).collect()
}

impl Holes {
    fn of(device: &Device, codes: &[(u32, SurfaceCode)]) -> Result<Self> {
        let seen = [Format::TwoUints];
        let depth = Some(Format::Depth);
        let once_used = device.compiling_once_used();

        let [cut, holed, pierced, silhouette] = [
            asking!(codes, cut),
            asking!(codes, holed),
            asking!(codes, pierced),
            asking!(codes, silhouette),
        ];
        let [lit, reused, flown, bathed, roofed, plumbed, sunk] = [
            asking!(codes, lit),
            asking!(codes, reused),
            asking!(codes, flown),
            asking!(codes, bathed),
            asking!(codes, roofed),
            asking!(codes, plumbed),
            asking!(codes, sunk),
        ];

        let once_there = |of, entry: &Entry| Compute::joined(&once_used, of, entry, Switches::NONE);
        let either = |(program, words): (_, _), entry: &Entry| {
            Uncommonly::made(|sheens| {
                Watered::made(|waters| {
                    let switches = sheens.and(waters);

                    Ok::<_, Error>(Either::of(
                        Compute::joined(device, (program, words), entry, switches)?,
                        Compute::joined(
                            &once_used,
                            (program, words),
                            entry,
                            switches.and(COUNTS_RAYS),
                        )?,
                    ))
                })
            })
        };

        Ok(Self {
            numbers: numbers_of(codes),
            cut: Raster::joined(
                device,
                cut,
                [&cut::VERTEX_MAIN, &cut::FRAGMENT_MAIN],
                &seen,
                depth,
            )?,
            holed: Raster::joined(
                device,
                holed,
                [&holed::VERTEX_MAIN, &holed::FRAGMENT_MAIN],
                &[],
                depth,
            )?,
            pierced: Raster::joined(
                device,
                pierced,
                [&pierced::VERTEX_MAIN, &pierced::FRAGMENT_MAIN],
                &[],
                depth,
            )?,
            silhouette: Raster::joined(
                &once_used,
                silhouette,
                [&silhouette::VERTEX_MAIN, &silhouette::FRAGMENT_MAIN],
                &seen,
                depth,
            )?,
            lit: either(lit, &lit::COMPUTE_MAIN)?,
            reused: either(reused, &reused::COMPUTE_MAIN)?,
            flown: once_there(flown, &flown::COMPUTE_MAIN)?,
            flown_by_steps: once_there(flown, &flown::STEPPED_MAIN)?,
            bathed: once_there(bathed, &bathed::COMPUTE_MAIN)?,
            bathed_where_some_lie: once_there(bathed, &bathed::LYING_MAIN)?,
            bathed_in_falling_weather: once_there(bathed, &bathed::FALLING_MAIN)?,
            roofs_that_stand: once_there(roofed, &roofed::COMPUTE_MAIN)?,
            roofs_that_move: once_there(roofed, &roofed::MOVING_MAIN)?,
            plumbed: once_there(plumbed, &plumbed::COMPUTE_MAIN)?,
            sunk: ByGlass {
                without: Compute::joined(device, sunk, &sunk::COMPUTE_MAIN, Switches::NONE)?,
                with: Compute::joined(device, sunk, &sunk::STAINED_MAIN, Switches::NONE)?,
            },
        })
    }

    pub fn kept(
        had: &mut Option<Arc<Self>>,
        device: &Device,
        codes: &[CodeId],
    ) -> Result<Option<Arc<Self>>> {
        let cutting: Vec<_> = codes
            .iter()
            .filter(|id| id.code().cuts())
            .map(|id| (id.number(), id.code().clone()))
            .collect();

        if cutting.is_empty() {
            *had = None;
        } else if had
            .as_ref()
            .is_none_or(|had| had.numbers != numbers_of(&cutting))
        {
            *had = Some(Arc::new(Self::of(device, &cutting)?));
        }

        Ok(had.clone())
    }
}
