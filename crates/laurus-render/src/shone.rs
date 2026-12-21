use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Picture, Records, Sampler};

use crate::{
    culling::Culler,
    error::Result,
    eye::{Basis, Readied, Shone},
    gpu::Gpu,
    heavens::knows_the_heavens,
    lasting::Given,
    scene::Lamp,
    shaders::{Cascade, Shining, shone, skyward},
    sunward::{CASCADES, MAP},
    world::World,
};

pub(crate) const MOST_LAMPS_SHONE: usize = 256;
const LEAST_LIGHT_A_LAMP_REACHES: f32 = 1e-4;
const TERMS_OF_THE_SKY: u64 = 9;
const BYTES_OF_A_TERM: u64 = 16;
const THREADS_OVER_THE_SKY: Size = Size {
    width: 64,
    height: 1,
};

pub struct Shiner {
    skyward: Compute,
    shone: Compute,
}

fn reach_of(lamp: &Lamp, exposure: f32) -> f32 {
    (lamp.candela.max_element().max(0.0) * exposure / LEAST_LIGHT_A_LAMP_REACHES).sqrt()
}

fn may_be_seen(centre: Vec3, reach: f32, basis: &Basis) -> bool {
    let ahead = centre.dot(basis.forward);
    let sides = [
        basis.right - basis.forward * basis.tangents.x,
        -basis.right - basis.forward * basis.tangents.x,
        basis.down - basis.forward * basis.tangents.y,
        -basis.down - basis.forward * basis.tangents.y,
    ];

    ahead >= -reach
        && sides
            .iter()
            .all(|side| centre.dot(side.normalize_or_zero()) <= reach)
}

pub(crate) fn lamps_shone<'a>(
    lamps: &'a [Lamp],
    basis: &Basis,
    eye: DVec3,
    exposure: f32,
) -> Vec<&'a Lamp> {
    let mut seen: Vec<(f64, &Lamp)> = lamps
        .iter()
        .filter(|lamp| {
            let reach = reach_of(lamp, exposure);

            reach > 0.0 && may_be_seen((lamp.at - eye).as_vec3(), reach, basis)
        })
        .map(|lamp| (lamp.at.distance_squared(eye), lamp))
        .collect();

    seen.sort_by(|one, other| one.0.total_cmp(&other.0));
    seen.truncate(MOST_LAMPS_SHONE);

    seen.into_iter().map(|(_, lamp)| lamp).collect()
}

impl Shiner {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            skyward: Compute::new(device, &skyward::PROGRAM, &skyward::COMPUTE_MAIN)?,
            shone: Compute::new(device, &shone::PROGRAM, &shone::COMPUTE_MAIN)?,
        })
    }

    fn skyward<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, given: &Given) -> Records {
        let blank = graph.records(TERMS_OF_THE_SKY * BYTES_OF_A_TERM);
        let mut pass = graph.compute(&self.skyward, THREADS_OVER_THE_SKY, &[]);

        pass.shares(skyward::bound::FRAME, &readied.frame)
            .samples_with(skyward::bound::REPEATED, Sampler::SmoothRepeated);
        knows_the_heavens(&mut pass, &given.charts);

        pass.writes_records(skyward::bound::HARMONICS, blank)
    }

    fn cast<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, culler): (&'a World, &'a Culler),
        readied: &Readied,
        shone: &Shone,
        boxes: Records,
    ) -> Option<[Picture; CASCADES]> {
        let sunward = shone.sunward.as_ref()?;

        Some(
            sunward
                .frames
                .each_ref()
                .map(|frame| culler.cast_from(graph, world, (readied, frame), boxes, MAP)),
        )
    }

    pub(crate) fn shone<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, culler): (&'a World, &'a Culler),
        readied: &Readied,
        given: &Given,
        boxes: Records,
    ) -> Option<Picture> {
        let shone = readied.shone.as_ref()?;

        let harmonics = self.skyward(graph, readied, given);
        let cast = self.cast(graph, (world, culler), readied, shone, boxes);
        let shining = Shining {
            lamps: shone.lamps_shone,
            shadowed: cast.is_some().into(),
            starry: (!readied.reconstructs()).into(),
        };
        let cascades = shone.sunward.as_ref().map_or_else(
            || Cascade::ZEROED.bytes().to_vec(),
            |sunward| sunward.cascades.clone(),
        );
        let [nearest, near, far, farthest] = cast.unwrap_or([given.surfaces.away; CASCADES]);
        let blank = graph.picture(readied.size, Format::FourFloats);

        let mut pass = graph.compute(&self.shone, readied.size, &shining.bytes());

        pass.shares(shone::bound::FRAME, &readied.frame)
            .samples_with(shone::bound::REPEATED, Sampler::SmoothRepeated)
            .shares(shone::bound::LAMPS, &shone.lamps)
            .reads(shone::bound::DIFFUSE, given.surfaces.diffuse)
            .reads(shone::bound::SPECULAR, given.surfaces.specular)
            .reads(shone::bound::GLOW, given.surfaces.glow)
            .reads(shone::bound::FACING, given.surfaces.facing)
            .reads(shone::bound::AWAY, given.surfaces.away)
            .reads(
                shone::bound::CLOUDS_SEEN,
                given.clouded.unwrap_or(given.charts.sky),
            )
            .reads_records(shone::bound::HARMONICS, harmonics)
            .is_given(shone::bound::CASCADES, &cascades)
            .reads(shone::bound::NEAREST_CASCADE, nearest)
            .reads(shone::bound::NEAR_CASCADE, near)
            .reads(shone::bound::FAR_CASCADE, far)
            .reads(shone::bound::FARTHEST_CASCADE, farthest);
        knows_the_heavens(&mut pass, &given.charts);

        Some(pass.writes(shone::bound::LIGHT, blank))
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Vec2, Vec3};

    use super::{MOST_LAMPS_SHONE, lamps_shone};
    use crate::{eye::Basis, scene::Lamp};

    fn ahead() -> Basis {
        Basis {
            forward: Vec3::NEG_Z,
            right: Vec3::X,
            down: Vec3::NEG_Y,
            tangents: Vec2::new(0.8, 0.45),
        }
    }

    fn lamp(at: DVec3, candela: f32) -> Lamp {
        Lamp {
            at,
            toward: Vec3::NEG_Y,
            candela: Vec3::splat(candela),
            radius: 0.05,
            cone: None,
        }
    }

    #[test]
    fn a_lamp_is_shone_where_its_light_may_reach_what_is_seen_and_the_nearest_first() {
        let eye = DVec3::new(100.0, 2.0, 100.0);
        let lamps = [
            lamp(eye + DVec3::new(0.0, 0.0, -30.0), 100.0),
            lamp(eye + DVec3::new(0.0, 0.0, 400.0), 100.0),
            lamp(eye + DVec3::new(0.0, 0.0, 3.0), 100.0),
            lamp(eye + DVec3::new(0.0, 0.0, -5.0), 100.0),
            lamp(eye + DVec3::new(0.0, 0.0, -9.0), 0.0),
        ];

        let shone = lamps_shone(&lamps, &ahead(), eye, 1e-3);

        assert_eq!(shone, [&lamps[2], &lamps[3], &lamps[0]]);
    }

    #[test]
    fn no_more_lamps_are_shone_than_the_most_however_many_are_seen() {
        let lamps: Vec<Lamp> = (0..MOST_LAMPS_SHONE * 2)
            .map(|away| lamp(DVec3::new(0.0, 0.0, -(away as f64) - 1.0), 1000.0))
            .collect();

        let shone = lamps_shone(&lamps, &ahead(), DVec3::ZERO, 1.0);

        assert_eq!(shone.len(), MOST_LAMPS_SHONE);
        assert!(shone.iter().zip(&lamps).all(|(one, other)| *one == other));
    }
}
