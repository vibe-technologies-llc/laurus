use glam::Vec3;

use crate::terrain::{Ground, TileId};

const LONGEST_WALK: usize = 1 << 16;
const ROOM_ABOUT_A_TILE: f32 = 1e-3;

fn enters(from: Vec3, toward: Vec3, [least, most]: [Vec3; 2]) -> Option<[f32; 2]> {
    let room = ROOM_ABOUT_A_TILE * (1.0 + (most - least).max_element());
    let mut between = [0.0_f32, f32::INFINITY];

    for axis in 0..3 {
        let [near, far] = [least[axis] - room, most[axis] + room];

        if toward[axis] == 0.0 {
            if from[axis] < near || from[axis] > far {
                return None;
            }

            continue;
        }

        let [one, other] = [near, far].map(|side| (side - from[axis]) / toward[axis]);

        between = [
            between[0].max(one.min(other)),
            between[1].min(one.max(other)),
        ];
    }

    (between[0] <= between[1]).then_some(between)
}

struct Lines {
    next: f32,
    apart: f32,
}

impl Lines {
    fn crossed(from: f32, toward: f32, after: f32) -> Self {
        if toward == 0.0 {
            return Self {
                next: f32::INFINITY,
                apart: f32::INFINITY,
            };
        }

        let here = from + toward * after;
        let line = if toward > 0.0 {
            here.floor() + 1.0
        } else {
            here.ceil() - 1.0
        };

        Self {
            next: (line - from) / toward,
            apart: toward.recip().abs(),
        }
    }
}

impl Ground {
    pub fn met_by(&self, from: Vec3, toward: Vec3) -> Option<Vec3> {
        let toward = toward.try_normalize()?;
        let into = |tile: TileId| enters(from, toward, self.around(tile)).map(|way| (way, tile));

        let mut ahead: Vec<([f32; 2], TileId)> = into(self.whole()).into_iter().collect();

        while let Some((way, tile)) = ahead.pop() {
            if tile.level == 0 {
                if let Some(met) = self.met_between(from, toward, way) {
                    return Some(met);
                }

                continue;
            }

            let mut parts: Vec<_> = self.parts_of(tile).filter_map(into).collect();

            parts.sort_by(|(one, _), (other, _)| other[0].total_cmp(&one[0]));
            ahead.extend(parts);
        }

        None
    }

    fn met_between(&self, from: Vec3, toward: Vec3, [first, last]: [f32; 2]) -> Option<Vec3> {
        let half = self.size() * 0.5;
        let spacing = self.lay().spacing(self.heights());

        let [x, z] = [from.x + half.x, from.z + half.z].map(|along| along / spacing);
        let [right, down] = [toward.x / spacing, toward.z / spacing];
        let above = |at: f32| {
            let point = from + toward * at;
            let within = point.clamp(-half, half);

            Some(point.y - self.height_as_if_whole(within.x, within.z)?)
        };

        let mut lines = [(x, right), (z, down), (x + z, right + down)]
            .map(|(from, toward)| Lines::crossed(from, toward, first));
        let mut before = (first, above(first)?);

        for _ in 0..LONGEST_WALK {
            let nearest =
                (0..3).min_by(|one, other| lines[*one].next.total_cmp(&lines[*other].next))?;
            let at = lines[nearest].next.min(last);
            let height = above(at)?;

            if before.1 >= 0.0 && height <= 0.0 {
                let share = before.1 / (before.1 - height).max(f32::MIN_POSITIVE);
                let met = from + toward * (before.0 + (at - before.0) * share);

                return Some(met);
            }

            if at >= last {
                return None;
            }

            before = (at, height);
            lines[nearest].next += lines[nearest].apart;
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec2, Vec3};

    use crate::terrain::{Ground, Heights, Lay};

    const LAY: Lay = Lay {
        across: 400.0,
        rises: 60.0,
        aside: Vec2::ZERO,
    };

    fn hills() -> Ground {
        let heights = Heights::made(201, 151, |x, z| {
            0.5 + 0.3 * (x as f32 * 0.11).sin() * (z as f32 * 0.07).cos()
        });

        Ground::of(Arc::new(heights), LAY, &[])
    }

    #[test]
    fn a_ray_meets_the_ground_where_it_first_goes_under_it() {
        let ground = hills();
        let eye = Vec3::new(-190.0, 70.0, 20.0);

        for turn in 0..200 {
            let aside = turn as f32 * 0.7 - 70.0;
            let toward = Vec3::new(1.0, -0.12 - turn as f32 * 0.001, aside * 0.01).normalize();

            let steps = (0..80_000).map(|step| eye + toward * (step as f32 * 0.01));
            let walked = steps
                .take_while(|at| ground.height_at(at.x, at.z).is_some())
                .find(|at| {
                    ground
                        .height_at(at.x, at.z)
                        .is_some_and(|height| at.y <= height)
                });
            let met = ground.met_by(eye, toward);

            match (walked, met) {
                (Some(walked), Some(met)) => {
                    assert!(walked.distance(met) < 0.05, "{walked} {met}");
                }

                (walked, met) => assert_eq!(walked, met),
            }
        }
    }

    #[test]
    fn a_ray_that_looks_away_or_comes_from_below_meets_nothing() {
        let ground = hills();

        assert_eq!(ground.met_by(Vec3::Y * 100.0, Vec3::Y), None);
        assert_eq!(ground.met_by(Vec3::Y * -100.0, Vec3::Y), None);
        assert_eq!(
            ground.met_by(Vec3::new(900.0, 100.0, 0.0), Vec3::NEG_Y),
            None
        );
        assert_eq!(ground.met_by(Vec3::Y * 100.0, Vec3::ZERO), None);

        let straight_down = ground
            .met_by(Vec3::new(10.0, 100.0, 5.0), Vec3::NEG_Y)
            .expect("the ground");
        let height = ground.height_at(10.0, 5.0).expect("within it");

        assert!((straight_down - Vec3::new(10.0, height, 5.0)).length() < 1e-3);
    }
}
