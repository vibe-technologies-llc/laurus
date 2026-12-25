use glam::{DVec3, Vec3};

use super::Led;
use crate::cloth::Meets;

const TURNS_IT_IS_LAID_AGAINST_OVER: usize = 2;
const LEAST_SHARE_OF_A_BONE_MET_ALONG_IT: f64 = 0.25;

struct Against {
    bone: usize,
    share: f64,
    facing: DVec3,
    lies_at: f64,
}

pub(super) struct Solids(Vec<Against>);

fn turned_to_reach(way: DVec3, facing: DVec3, needs: f64) -> DVec3 {
    if way.dot(facing) >= needs {
        return way;
    }

    let needs = needs.min(1.0);
    let across = way
        .reject_from_normalized(facing)
        .try_normalize()
        .unwrap_or_else(|| facing.any_orthonormal_vector());

    facing * needs + across * (1.0 - needs * needs).max(0.0).sqrt()
}

impl Solids {
    pub fn about(led: &Led<'_>, thick: f64, ends: &[DVec3], speeds: &[DVec3]) -> Self {
        if led.nearby.is_empty() {
            return Self(Vec::new());
        }

        let meets = Meets {
            origin: led.at,
            seconds: led.seconds as f32,
            thick: thick as f32,
            is_in_a_plane: led.is_in_a_plane,
        };
        let at: Vec<Vec3> = std::iter::once(Vec3::ZERO)
            .chain(ends.iter().map(|end| end.as_vec3()))
            .collect();
        let speeds: Vec<Vec3> = std::iter::once(Vec3::ZERO)
            .chain(speeds.iter().map(|speed| speed.as_vec3()))
            .collect();
        let lightness: Vec<f32> = (0..at.len())
            .map(|corner| if corner == 0 { 0.0 } else { 1.0 })
            .collect();
        let spans: Vec<[u32; 2]> = (0..ends.len() as u32)
            .map(|bone| [bone, bone + 1])
            .collect();
        let longest = led
            .bones
            .iter()
            .map(|bone| bone.length())
            .fold(0.0, f32::max);

        let corners = meets
            .solids(&at, &speeds, &lightness, led.nearby)
            .into_iter()
            .map(|touching| Against {
                bone: touching.corner as usize - 1,
                share: 1.0,
                facing: touching.kept.facing.as_dvec3(),
                lies_at: f64::from(touching.kept.lies_at),
            });
        let along = meets
            .thin_solids((&at, &speeds), &spans, longest, led.nearby)
            .into_iter()
            .map(|across| Against {
                bone: across.corners[0] as usize,
                share: f64::from(across.shares[1]).max(LEAST_SHARE_OF_A_BONE_MET_ALONG_IT),
                facing: across.kept.facing.as_dvec3(),
                lies_at: f64::from(across.kept.lies_at),
            });

        Self(corners.chain(along).collect())
    }

    pub fn lays(&self, bone: usize, from: DVec3, way: DVec3, long: f64) -> DVec3 {
        let mut way = way;

        for _ in 0..TURNS_IT_IS_LAID_AGAINST_OVER {
            for against in self.0.iter().filter(|against| against.bone == bone) {
                let needs = (against.lies_at - from.dot(against.facing)) / (long * against.share);

                way = turned_to_reach(way, against.facing, needs);
            }
        }

        way
    }
}
