use glam::Vec2;

use super::MOST_JOINTS_OF_A_PIECE;

pub const MOST_CELLS: u32 = 128;

const CELLS_A_BAND: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    at: Vec2,
    along: Vec2,
    band: f32,
}

fn eased(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

pub fn bends_of(joints: &[Vec2], smaller_side: f32) -> Vec<Bend> {
    joints
        .iter()
        .enumerate()
        .skip(1)
        .map(|(number, at)| {
            let before = *at - joints[number - 1];
            let after = joints.get(number + 1).map(|next| *next - *at);

            let [come, go] = [before, after.unwrap_or(before)].map(Vec2::normalize_or_zero);
            let nearest =
                after.map_or(before.length(), |after| after.length().min(before.length()));

            Bend {
                at: *at,
                along: (come + go).try_normalize().unwrap_or(come),
                band: smaller_side.min(nearest) / 2.0,
            }
        })
        .collect()
}

pub fn shares_at(at: Vec2, bends: &[Bend]) -> [f32; MOST_JOINTS_OF_A_PIECE] {
    let mut shares = [0.0; MOST_JOINTS_OF_A_PIECE];
    let mut left = 1.0;

    for (share, bend) in shares.iter_mut().zip(bends) {
        let beyond = eased(-bend.band, bend.band, (at - bend.at).dot(bend.along));

        *share = left * (1.0 - beyond);
        left *= beyond;
    }

    shares[bends.len().min(MOST_JOINTS_OF_A_PIECE - 1)] = left;
    shares
}

pub fn cells_of(size: Vec2, axes: [Vec2; 2], bends: &[Bend]) -> [u32; 2] {
    let wanted = [0, 1].map(|axis| {
        let finest = bends
            .iter()
            .map(|bend| bend.along.dot(axes[axis]).abs() * CELLS_A_BAND / (2.0 * bend.band))
            .fold(0.0, f32::max);

        (size[axis] * finest).ceil().clamp(1.0, MOST_CELLS as f32)
    });
    let in_all = wanted[0] * wanted[1];
    let most = MOST_CELLS as f32;

    if in_all <= most {
        return wanted.map(|cells| cells as u32);
    }

    let fewer = (most / in_all).sqrt();
    let across = (wanted[0] * fewer).floor().max(1.0);
    let up = (most / across).floor().min(wanted[1]).max(1.0);

    [across as u32, up as u32]
}
