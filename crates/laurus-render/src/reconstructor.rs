use std::fmt;

use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Picture, Spot, Vendor};

use crate::{
    error::{Error, Result},
    gpu::Gpu,
    lasting::{Before, Finishing, Handed, Light},
    shaders::{
        Blending, Leaning, Owing, Shading, Smoothing, blended, leaned, owed, repaid, shaded,
        smoothed,
    },
};

const STEPS_OF_SMOOTHING: [u32; 5] = [1, 2, 4, 8, 16];
const STEPS_OF_OWING: [u32; 4] = [0, 1, 3, 8];
const STEPS_OF_LEANING: [u32; 2] = [1, 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconstructedBy {
    Laurus,
    RayRegeneration,
    RayReconstruction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreconstructed {
    AnotherMakersCard,
    OnlyOnDirect3d12,
    NotTakenIn,
}

impl ReconstructedBy {
    pub const ALL: [Self; 3] = [Self::Laurus, Self::RayRegeneration, Self::RayReconstruction];

    pub const fn by_default_on(vendor: Vendor) -> &'static [Self] {
        match vendor {
            Vendor::Amd => &[Self::RayRegeneration, Self::Laurus],
            Vendor::Nvidia => &[Self::RayReconstruction, Self::Laurus],
            Vendor::Intel | Vendor::Another(_) => &[Self::Laurus],
        }
    }

    pub const fn upscales(self) -> bool {
        matches!(self, Self::RayReconstruction)
    }

    pub const fn kept_from(self, vendor: Vendor) -> Option<Unreconstructed> {
        match (self, vendor) {
            (Self::Laurus, _) | (Self::RayReconstruction, Vendor::Nvidia) => None,
            (Self::RayRegeneration, Vendor::Amd) => Some(Unreconstructed::OnlyOnDirect3d12),

            (Self::RayRegeneration | Self::RayReconstruction, _) => {
                Some(Unreconstructed::AnotherMakersCard)
            }
        }
    }
}

impl fmt::Display for ReconstructedBy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Laurus => "Laurus",
            Self::RayRegeneration => "AMD's FSR Ray Regeneration",
            Self::RayReconstruction => "NVIDIA's DLSS Ray Reconstruction",
        })
    }
}

impl fmt::Display for Unreconstructed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AnotherMakersCard => "it runs on its maker's cards alone",
            Self::OnlyOnDirect3d12 => "it is shipped for Direct3D 12 alone",
            Self::NotTakenIn => "its library is not taken in",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guide {
    Scattered,
    Mirrored,
    Sun,
    Diffuse,
    Specular,
    Facing,
    Away,
    Motion,
}

impl Guide {
    pub const ALL: [Self; 8] = [
        Self::Scattered,
        Self::Mirrored,
        Self::Sun,
        Self::Diffuse,
        Self::Specular,
        Self::Facing,
        Self::Away,
        Self::Motion,
    ];

    pub const fn format(self) -> Format {
        match self {
            Self::Away => Format::OneFloat,

            Self::Scattered
            | Self::Mirrored
            | Self::Sun
            | Self::Diffuse
            | Self::Specular
            | Self::Facing
            | Self::Motion => Format::FourHalves,
        }
    }

    pub const fn written(self) -> Spot {
        let (pass, through) = match self {
            Self::Scattered => ("lit", "scattered_light"),
            Self::Mirrored => ("lit", "mirrored_light"),
            Self::Sun => ("lit", "sun_reached"),
            Self::Diffuse => ("surface", "diffuse"),
            Self::Specular => ("surface", "specular"),
            Self::Facing => ("surface", "facing"),
            Self::Away => ("surface", "away"),
            Self::Motion => ("surface", "motion"),
        };

        Spot {
            pass,
            nth: 0,
            through,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct History {
    pub before: Option<Before>,
    pub size_before: Size,
}

pub(crate) struct Remade {
    pub resolved: Picture,
    pub handed: Option<Handed>,
    pub light: Light,
    pub moments: Picture,
}

#[derive(Default)]
pub(crate) struct Filtered {
    sun: Kept,
    scattered: Kept,
    mirrored: Kept,
    moments: Kept,
    whole: Kept,
    leaned: Kept,
}

pub(crate) struct Filters {
    shaded: Compute,
    blended: Compute,
    smoothed: Compute,
    owed: Compute,
    repaid: Compute,
    leaned: Compute,
}

pub(crate) fn in_blocks(size: Size) -> Size {
    Size {
        width: size.width.div_ceil(2),
        height: size.height.div_ceil(2),
    }
}

pub(crate) enum Denoiser {
    Laurus(Filters),
}

impl Denoiser {
    pub fn chosen(gpu: &Gpu) -> Result<(Self, ReconstructedBy)> {
        for by in ReconstructedBy::by_default_on(gpu.vendor()) {
            match Self::opened(*by, gpu) {
                Ok(denoiser) => return Ok((denoiser, *by)),

                Err(Error::NotReconstructedBy { by, why }) => {
                    tracing::info!(%by, %why, "reconstructs by another");
                }

                Err(wrong) => return Err(wrong),
            }
        }

        Ok((Self::Laurus(Filters::new(gpu)?), ReconstructedBy::Laurus))
    }

    fn opened(by: ReconstructedBy, gpu: &Gpu) -> Result<Self> {
        if let Some(why) = by.kept_from(gpu.vendor()) {
            return Err(Error::NotReconstructedBy { by, why });
        }

        match by {
            ReconstructedBy::Laurus => Ok(Self::Laurus(Filters::new(gpu)?)),

            ReconstructedBy::RayRegeneration | ReconstructedBy::RayReconstruction => {
                Err(Error::NotReconstructedBy {
                    by,
                    why: Unreconstructed::NotTakenIn,
                })
            }
        }
    }

    pub fn reconstructed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        filtered: &'a Filtered,
        noisy: (Light, Picture),
        history: History,
        finishing: &Finishing<'a, '_>,
    ) -> Remade {
        match self {
            Self::Laurus(filters) => {
                filters.reconstructed(graph, filtered, noisy, history, finishing)
            }
        }
    }
}

impl Filters {
    fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            shaded: Compute::new(device, &shaded::PROGRAM, &shaded::COMPUTE_MAIN)?,
            blended: Compute::new(device, &blended::PROGRAM, &blended::COMPUTE_MAIN)?,
            smoothed: Compute::new(device, &smoothed::PROGRAM, &smoothed::COMPUTE_MAIN)?,
            owed: Compute::new(device, &owed::PROGRAM, &owed::COMPUTE_MAIN)?,
            repaid: Compute::new(device, &repaid::PROGRAM, &repaid::COMPUTE_MAIN)?,
            leaned: Compute::new(device, &leaned::PROGRAM, &leaned::COMPUTE_MAIN)?,
        })
    }

    fn reconstructed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        filtered: &'a Filtered,
        (noisy, leaning): (Light, Picture),
        history: History,
        finishing: &Finishing<'a, '_>,
    ) -> Remade {
        let light = self.shaded(graph, filtered, finishing, noisy, history);
        let leaned = self.leaned(graph, filtered, finishing, leaning, history);

        let (light, moments, whole) =
            self.blended(graph, filtered, finishing, (light, leaned), history);

        let light = self.smoothed(graph, filtered, finishing, light, moments);
        let light = self.repaid(graph, finishing, light, (moments, whole));
        let composed = finishing.composed(graph, light);
        let (resolved, handed) = finishing.resolved(graph, composed);

        Remade {
            resolved,
            handed,
            light,
            moments,
        }
    }

    fn shaded<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        filtered: &'a Filtered,
        finishing: &Finishing<'a, '_>,
        light: Light,
        history: History,
    ) -> Light {
        let (readied, surfaces) = (finishing.readied, &finishing.given.surfaces);
        let size = readied.size;
        let had = graph
            .picture_left_in(&filtered.sun, history.size_before, Format::FourHalves)
            .filter(|_| history.before.is_some());
        let shading = Shading {
            remembers: had.is_some().into(),
        };
        let before = history.before.unwrap_or_else(|| Before::of(surfaces));
        let blank = graph.picture(size, Format::FourHalves);

        let mut pass = graph.compute(&self.shaded, size, &shading.bytes());

        pass.shares(shaded::bound::FRAME, &readied.frame)
            .reads(shaded::bound::FACING, surfaces.facing)
            .reads(shaded::bound::AWAY, surfaces.away)
            .reads(shaded::bound::MOTION, surfaces.motion)
            .reads(shaded::bound::FACING_BEFORE, before.facing)
            .reads(shaded::bound::AWAY_BEFORE, before.away)
            .reads(shaded::bound::SUN_REACHED, light.sun)
            .reads(shaded::bound::SUN_BEFORE, had.unwrap_or(light.sun));

        let sun = pass.writes(shaded::bound::SUN_NOW, blank);

        graph.keep_picture(sun, &filtered.sun);

        Light { sun, ..light }
    }

    fn leaned<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        filtered: &'a Filtered,
        finishing: &Finishing<'a, '_>,
        leaning: Picture,
        history: History,
    ) -> Picture {
        let (readied, surfaces) = (finishing.readied, &finishing.given.surfaces);
        let blocks = in_blocks(readied.size);
        let had = history.before.zip(graph.picture_left_in(
            &filtered.leaned,
            in_blocks(history.size_before),
            Format::FourHalves,
        ));
        let remembers = had.is_some().into();

        let (before, had) = had.unwrap_or((Before::of(surfaces), leaning));

        let leaned = |graph: &mut Graph<'a>, from: Picture, step: u32| {
            let blank = graph.picture(blocks, Format::FourHalves);
            let mut pass =
                graph.compute(&self.leaned, blocks, &Leaning { step, remembers }.bytes());

            pass.shares(leaned::bound::FRAME, &readied.frame)
                .reads(leaned::bound::SPECULAR, surfaces.specular)
                .reads(leaned::bound::FACING, surfaces.facing)
                .reads(leaned::bound::AWAY, surfaces.away)
                .reads(leaned::bound::MOTION, surfaces.motion)
                .reads(leaned::bound::FACING_BEFORE, before.facing)
                .reads(leaned::bound::AWAY_BEFORE, before.away)
                .reads(leaned::bound::LEANING, from)
                .reads(leaned::bound::LEANED_BEFORE, had);

            pass.writes(leaned::bound::LEANED, blank)
        };
        let gathered = leaned(graph, leaning, 0);

        graph.keep_picture(gathered, &filtered.leaned);

        STEPS_OF_LEANING
            .into_iter()
            .fold(gathered, |from, step| leaned(graph, from, step))
    }

    fn blended<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        filtered: &'a Filtered,
        finishing: &Finishing<'a, '_>,
        (light, leaned): (Light, Picture),
        history: History,
    ) -> (Light, Picture, Picture) {
        let (readied, surfaces) = (finishing.readied, &finishing.given.surfaces);
        let size = readied.size;
        let [scattered, mirrored, moments, whole] = [
            &filtered.scattered,
            &filtered.mirrored,
            &filtered.moments,
            &filtered.whole,
        ]
        .map(|kept| graph.picture_left_in(kept, history.size_before, Format::FourHalves));

        let had = history
            .before
            .zip(scattered)
            .zip(mirrored)
            .zip(moments)
            .zip(whole);
        let blending = Blending {
            remembers: had.is_some().into(),
        };
        let spare = Before::of(surfaces);

        let ((((before, scattered), mirrored), moments), whole) = had.unwrap_or((
            (((spare, light.scattered), light.mirrored), light.scattered),
            light.scattered,
        ));
        let blank = [(); 4].map(|()| graph.picture(size, Format::FourHalves));
        let mut pass = graph.compute(&self.blended, size, &blending.bytes());

        pass.shares(blended::bound::FRAME, &readied.frame)
            .reads(blended::bound::DIFFUSE, surfaces.diffuse)
            .reads(blended::bound::SPECULAR, surfaces.specular)
            .reads(blended::bound::FACING, surfaces.facing)
            .reads(blended::bound::AWAY, surfaces.away)
            .reads(blended::bound::SCATTERED_LIGHT, light.scattered)
            .reads(blended::bound::MIRRORED_LIGHT, light.mirrored)
            .reads(blended::bound::MOTION, surfaces.motion)
            .reads(blended::bound::FACING_BEFORE, before.facing)
            .reads(blended::bound::AWAY_BEFORE, before.away)
            .reads(blended::bound::SCATTERED_BEFORE, scattered)
            .reads(blended::bound::MIRRORED_BEFORE, mirrored)
            .reads(blended::bound::MOMENTS_BEFORE, moments)
            .reads(blended::bound::WHOLE_BEFORE, whole)
            .reads(blended::bound::LEANED, leaned);

        let blended = Light {
            scattered: pass.writes(blended::bound::SCATTERED_NOW, blank[0]),
            mirrored: pass.writes(blended::bound::MIRRORED_NOW, blank[1]),
            ..light
        };
        let moments = pass.writes(blended::bound::MOMENTS, blank[2]);
        let whole = pass.writes(blended::bound::WHOLE, blank[3]);

        graph.keep_picture(moments, &filtered.moments);
        graph.keep_picture(whole, &filtered.whole);

        (blended, moments, whole)
    }

    fn repaid<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        finishing: &Finishing<'a, '_>,
        light: Light,
        (moments, whole): (Picture, Picture),
    ) -> Light {
        let (readied, surfaces) = (finishing.readied, &finishing.given.surfaces);
        let size = readied.size;
        let blocks = in_blocks(size);
        let mut owing = whole;

        for step in STEPS_OF_OWING {
            let blank = graph.picture(blocks, Format::FourHalves);
            let mut pass = graph.compute(&self.owed, blocks, &Owing { step }.bytes());

            pass.shares(owed::bound::FRAME, &readied.frame)
                .reads(owed::bound::SPECULAR, surfaces.specular)
                .reads(owed::bound::FACING, surfaces.facing)
                .reads(owed::bound::AWAY, surfaces.away)
                .reads(owed::bound::SCATTERED_LIGHT, light.scattered)
                .reads(owed::bound::MIRRORED_LIGHT, light.mirrored)
                .reads(owed::bound::WHOLE, whole)
                .reads(owed::bound::OWED_BEFORE, owing);

            owing = pass.writes(owed::bound::OWED, blank);
        }

        let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
        let mut pass = graph.compute(&self.repaid, size, &[]);

        pass.shares(repaid::bound::FRAME, &readied.frame)
            .reads(repaid::bound::DIFFUSE, surfaces.diffuse)
            .reads(repaid::bound::SPECULAR, surfaces.specular)
            .reads(repaid::bound::FACING, surfaces.facing)
            .reads(repaid::bound::AWAY, surfaces.away)
            .reads(repaid::bound::SCATTERED_LIGHT, light.scattered)
            .reads(repaid::bound::MIRRORED_LIGHT, light.mirrored)
            .reads(repaid::bound::OWED, owing)
            .reads(repaid::bound::WHOLE, whole)
            .reads(repaid::bound::MOMENTS, moments);

        Light {
            scattered: pass.writes(repaid::bound::SCATTERED_NOW, blank[0]),
            mirrored: pass.writes(repaid::bound::MIRRORED_NOW, blank[1]),
            ..light
        }
    }

    fn smoothed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        filtered: &'a Filtered,
        finishing: &Finishing<'a, '_>,
        light: Light,
        moments: Picture,
    ) -> Light {
        let (readied, surfaces) = (finishing.readied, &finishing.given.surfaces);
        let size = readied.size;
        let mut light = light;

        for (index, step) in STEPS_OF_SMOOTHING.into_iter().enumerate() {
            let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
            let mut pass = graph.compute(&self.smoothed, size, &Smoothing { step }.bytes());

            pass.shares(smoothed::bound::FRAME, &readied.frame)
                .reads(smoothed::bound::DIFFUSE, surfaces.diffuse)
                .reads(smoothed::bound::SPECULAR, surfaces.specular)
                .reads(smoothed::bound::FACING, surfaces.facing)
                .reads(smoothed::bound::AWAY, surfaces.away)
                .reads(smoothed::bound::SCATTERED_LIGHT, light.scattered)
                .reads(smoothed::bound::MIRRORED_LIGHT, light.mirrored)
                .reads(smoothed::bound::MOMENTS, moments)
                .reads(smoothed::bound::MOTION, surfaces.motion);

            light = Light {
                scattered: pass.writes(smoothed::bound::SCATTERED_NOW, blank[0]),
                mirrored: pass.writes(smoothed::bound::MIRRORED_NOW, blank[1]),
                ..light
            };

            if index == 0 {
                graph.keep_picture(light.scattered, &filtered.scattered);
                graph.keep_picture(light.mirrored, &filtered.mirrored);
            }
        }

        light
    }
}

#[cfg(test)]
mod tests {
    use laurus_vk::{Format, Vendor};

    use super::{Guide, ReconstructedBy, Unreconstructed};

    const VENDORS: [Vendor; 4] = [
        Vendor::Amd,
        Vendor::Intel,
        Vendor::Nvidia,
        Vendor::Another(0x13b5),
    ];

    #[test]
    fn the_default_is_the_makers_own_and_then_laurus() {
        assert_eq!(
            ReconstructedBy::by_default_on(Vendor::Amd),
            [ReconstructedBy::RayRegeneration, ReconstructedBy::Laurus]
        );
        assert_eq!(
            ReconstructedBy::by_default_on(Vendor::Nvidia),
            [ReconstructedBy::RayReconstruction, ReconstructedBy::Laurus]
        );

        for vendor in VENDORS {
            assert_eq!(
                ReconstructedBy::by_default_on(vendor).last(),
                Some(&ReconstructedBy::Laurus)
            );
        }

        for vendor in [Vendor::Intel, Vendor::Another(0x13b5)] {
            assert_eq!(
                ReconstructedBy::by_default_on(vendor),
                [ReconstructedBy::Laurus]
            );
        }
    }

    #[test]
    fn a_vendors_reconstruction_is_kept_from_another_makers_card_and_amds_from_vulkan() {
        let kept = |by: ReconstructedBy, vendor| by.kept_from(vendor);

        assert_eq!(
            kept(ReconstructedBy::RayRegeneration, Vendor::Amd),
            Some(Unreconstructed::OnlyOnDirect3d12)
        );
        assert_eq!(
            kept(ReconstructedBy::RayReconstruction, Vendor::Nvidia),
            None
        );

        for vendor in [Vendor::Intel, Vendor::Nvidia, Vendor::Another(0x13b5)] {
            assert_eq!(
                kept(ReconstructedBy::RayRegeneration, vendor),
                Some(Unreconstructed::AnotherMakersCard)
            );
        }

        for vendor in [Vendor::Amd, Vendor::Intel, Vendor::Another(0x13b5)] {
            assert_eq!(
                kept(ReconstructedBy::RayReconstruction, vendor),
                Some(Unreconstructed::AnotherMakersCard)
            );
        }

        for vendor in VENDORS {
            assert_eq!(kept(ReconstructedBy::Laurus, vendor), None);
        }
    }

    #[test]
    fn only_a_reconstruction_that_upscales_sets_the_upscaler_aside() {
        let upscaling: Vec<_> = ReconstructedBy::ALL
            .into_iter()
            .filter(|by| by.upscales())
            .collect();

        assert_eq!(upscaling, [ReconstructedBy::RayReconstruction]);
    }

    #[test]
    fn every_guide_is_written_once_and_only_depth_is_a_single_float() {
        let mut spots: Vec<_> = Guide::ALL
            .into_iter()
            .map(|guide| (guide.written().pass, guide.written().through))
            .collect();
        let single: Vec<_> = Guide::ALL
            .into_iter()
            .filter(|guide| guide.format() == Format::OneFloat)
            .collect();

        let count = spots.len();

        spots.sort_unstable();
        spots.dedup();

        assert_eq!(spots.len(), count);
        assert_eq!(single, [Guide::Away]);
    }
}
