use glam::{DVec3, Vec3};

use super::{
    METRES_ONE_AT_REST_CREEPS, Rod, SHORTEST_BONE, Trail, Trails, keeps_its_lengths,
    nearest_between,
};

pub const MOST_PAIRS_KEPT_APART: usize = 48;

const TURNS_THEY_ARE_KEPT_APART_OVER: usize = 2;
const METRES_ONE_IS_IN_ANOTHER_THAT_ARE_NOTHING: f64 = 1e-9;

pub struct Kin<'a> {
    pub trail: &'a mut Trail,
    pub hangs: Trails,
    pub bones: &'a [Vec3],
    pub rests: &'a [DVec3],
}

#[derive(Clone, Copy)]
struct Pair {
    far: f64,
    least: f64,
    of: [usize; 2],
    bones: [usize; 2],
}

fn nodes_of(trail: &Trail, origin: DVec3) -> Vec<DVec3> {
    let root = trail.at - origin;

    std::iter::once(root)
        .chain(trail.ends.iter().map(|end| root + *end))
        .collect()
}

fn bone_of(nodes: &[DVec3], bone: usize) -> [DVec3; 2] {
    [nodes[bone], nodes[bone + 1]]
}

fn overlapping(kin: &[Kin<'_>], nodes: &[Vec<DVec3>]) -> Vec<Pair> {
    let mut pairs = Vec::new();

    for one in 0..kin.len() {
        for other in one + 1..kin.len() {
            let thick = kin[one].hangs.thick + kin[other].hangs.thick;

            for first in 0..nodes[one].len() - 1 {
                for second in 0..nodes[other].len() - 1 {
                    let [ours, theirs] =
                        [bone_of(&nodes[one], first), bone_of(&nodes[other], second)];

                    let far = nearest_between(ours, theirs).out.length();

                    if far >= thick {
                        continue;
                    }

                    let rests = nearest_between(
                        bone_of(kin[one].rests, first),
                        bone_of(kin[other].rests, second),
                    );
                    let least = thick.min(rests.out.length());

                    if far < least - METRES_ONE_IS_IN_ANOTHER_THAT_ARE_NOTHING {
                        pairs.push(Pair {
                            far,
                            least,
                            of: [one, other],
                            bones: [first, second],
                        });
                    }
                }
            }
        }
    }

    pairs.sort_by(|one, other| one.far.total_cmp(&other.far));
    pairs.truncate(MOST_PAIRS_KEPT_APART);
    pairs
}

fn parts(pair: &Pair, nodes: &mut [Vec<DVec3>]) {
    let [one, other] = pair.of;
    let [first, second] = pair.bones;

    let nearest = nearest_between(bone_of(&nodes[one], first), bone_of(&nodes[other], second));
    let far = nearest.out.length();

    if far >= pair.least {
        return;
    }

    let way = nearest.out.try_normalize().unwrap_or(DVec3::X);
    let weighed = [
        (one, first, 1.0 - nearest.share, 1.0),
        (one, first + 1, nearest.share, 1.0),
        (other, second, 1.0 - nearest.other, -1.0),
        (other, second + 1, nearest.other, -1.0),
    ]
    .map(|(chain, node, share, side)| (chain, node, if node == 0 { 0.0 } else { share }, side));
    let whole: f64 = weighed.iter().map(|(.., share, _)| share * share).sum();

    if whole <= SHORTEST_BONE {
        return;
    }

    for (chain, node, share, side) in weighed {
        nodes[chain][node] += way * ((pair.least - far) * share * side / whole);
    }
}

impl Trail {
    fn is_put_apart(&mut self, ends: &[DVec3]) {
        let mut farthest = 0.0_f64;

        for ((end, speed), put) in self.ends.iter_mut().zip(&mut self.speeds).zip(ends) {
            let moved = *put - *end;

            if let Some(way) = moved.try_normalize() {
                *speed -= way * speed.dot(way).min(0.0);
            }

            *end = *put;
        }

        for (end, was) in self.ends.iter().zip(&self.were) {
            farthest = farthest.max(end.distance(*was));
        }

        self.still_for = if farthest < METRES_ONE_AT_REST_CREEPS {
            self.still_before.saturating_add(1)
        } else {
            0
        };
    }
}

pub fn kept_apart(kin: &mut [Kin<'_>], seconds: f64) {
    let Some(origin) = kin.first().map(|kin| kin.trail.at) else {
        return;
    };
    let mut nodes: Vec<Vec<DVec3>> = kin.iter().map(|kin| nodes_of(kin.trail, origin)).collect();
    let mut is_touched = vec![false; kin.len()];

    for _ in 0..TURNS_THEY_ARE_KEPT_APART_OVER {
        let pairs = overlapping(kin, &nodes);

        if pairs.is_empty() {
            break;
        }

        for pair in &pairs {
            parts(pair, &mut nodes);

            for chain in pair.of {
                is_touched[chain] = true;
            }
        }

        for (kin, nodes) in kin.iter().zip(&mut nodes) {
            let rod = Rod::of(&kin.hangs, kin.bones, seconds);
            let root = nodes[0];
            let mut ends: Vec<DVec3> = nodes[1..].iter().map(|node| *node - root).collect();

            keeps_its_lengths(&rod, &mut ends);

            for (node, end) in nodes[1..].iter_mut().zip(ends) {
                *node = root + end;
            }
        }
    }

    for ((kin, nodes), is_touched) in kin.iter_mut().zip(nodes).zip(is_touched) {
        if is_touched {
            let ends: Vec<DVec3> = nodes[1..].iter().map(|node| *node - nodes[0]).collect();

            kin.trail.is_put_apart(&ends);
        }
    }
}
