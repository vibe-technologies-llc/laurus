use std::f32::consts::PI;

use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, Quat, Vec3};
use laurus_scene::Standing;

use super::footing::Tread;

const DOWN_WITHIN_METRES: f32 = 0.01;
const UP_FROM_METRES: f32 = 0.02;
const MOST_TURNED: f32 = 0.7;
const LEAST_OF_A_FOOT_SEEN_FROM_ABOVE: f32 = 0.02;
const PUT_ELSEWHERE_PAST: f32 = 3.0;
const TIMES_AS_QUICK_AS_IT_EASES: f32 = 5.0;
const SHARE_OF_THE_TIME_FOR_A_FOOT: f32 = 0.6;
const GONE_WITHIN: f32 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Print {
    at: DVec3,
    faces: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    by: Entity,
    print: Option<Print>,
    off: Vec3,
    turned: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Holding(Vec<Hold>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kept {
    pub moved: Vec3,
    pub turned: f32,
}

impl Kept {
    const NOTHING: Self = Self {
        moved: Vec3::ZERO,
        turned: 0.0,
    };
}

fn the_short_way(angle: f32) -> f32 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

fn from_above(way: Vec3) -> Option<f32> {
    (way.with_y(0.0).length() > LEAST_OF_A_FOOT_SEEN_FROM_ABOVE).then(|| way.x.atan2(way.z))
}

impl Holding {
    pub fn lets_go(&mut self) {
        self.0.clear();
    }

    pub fn keeps(
        &mut self,
        stands: &Standing,
        tread: &Tread,
        clip: &[Affine3A],
        carried: DVec3,
        passed: f32,
    ) -> Kept {
        if tread.holds <= 0.0 {
            return Kept::NOTHING;
        }

        let known = self.0.iter().position(|hold| hold.by == tread.by);
        let known = known.unwrap_or_else(|| {
            self.0.push(Hold {
                by: tread.by,
                print: None,
                off: Vec3::ZERO,
                turned: 0.0,
            });

            self.0.len() - 1
        });
        let hold = &mut self.0[known];

        let [ankle, ball] = [tread.joint, tread.ball].map(|joint| clip[joint].translation);
        let up = (ball.y - tread.ball_height) * stands.scale();
        let ball_at = stands.point(ball.into());

        let from_ball = stands.turned * Vec3::from(ankle - ball);
        let faces = from_above(-from_ball);

        let is_down = up
            <= if hold.print.is_some() {
                UP_FROM_METRES
            } else {
                DOWN_WITHIN_METRES
            };

        if is_down {
            let print = hold.print.map_or_else(
                || Print {
                    at: ball_at + hold.off.as_dvec3(),
                    faces: faces.map(|faces| faces + hold.turned),
                },
                |print| Print {
                    at: print.at + carried.with_y(0.0),
                    ..print
                },
            );
            let off = (print.at - ball_at).as_vec3().with_y(0.0);

            if off.length() > tread.holds * PUT_ELSEWHERE_PAST {
                *hold = Hold {
                    by: tread.by,
                    print: None,
                    off: Vec3::ZERO,
                    turned: 0.0,
                };

                return Kept::NOTHING;
            }

            let turned = print
                .faces
                .zip(faces)
                .map_or(0.0, |(was, is)| the_short_way(was - is));

            hold.off = off.clamp_length_max(tread.holds);
            hold.turned = turned.clamp(-MOST_TURNED, MOST_TURNED);
            hold.print = Some(Print {
                at: ball_at + hold.off.as_dvec3(),
                faces: faces.map(|faces| faces + hold.turned),
            });
        } else {
            let over = tread.eases_over * SHARE_OF_THE_TIME_FOR_A_FOOT;
            let left = if over > 0.0 {
                (-TIMES_AS_QUICK_AS_IT_EASES * passed / over).exp()
            } else {
                0.0
            };

            hold.print = None;
            hold.off *= left;
            hold.turned *= left;

            if hold.off.length() < GONE_WITHIN && hold.turned.abs() < GONE_WITHIN {
                hold.off = Vec3::ZERO;
                hold.turned = 0.0;
            }
        }

        Kept {
            moved: hold.off + Quat::from_rotation_y(hold.turned) * from_ball - from_ball,
            turned: hold.turned,
        }
    }
}
