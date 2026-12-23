use std::sync::Arc;

use glam::DVec3;
use laurus_vk::Shared;

use crate::shaders;

const CELLS_ACROSS: i32 = 128;
const FARTHEST_FROM_WHERE_IT_WAS_LAID: f64 = 16.0;
const REACHES_PAST_ITS_EDGE: f64 = 0.4;
const NARROWEST: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f32,
    pub pressed: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Tracked {
    laid: Arc<[Track]>,
    from: DVec3,
    pub cells: Shared,
    pub tracks: Shared,
    pub count: u32,
}

impl Track {
    fn cells(&self, from: DVec3) -> impl Iterator<Item = usize> + use<> {
        let reach = DVec3::splat(f64::from(self.radius) + REACHES_PAST_ITS_EDGE);
        let half = CELLS_ACROSS / 2;
        let [least, most] = [
            self.from.min(self.to) - reach - from,
            self.from.max(self.to) + reach - from,
        ]
        .map(|corner| corner.floor().as_vec3().to_array().map(|cell| cell as i32));

        let along = move |axis: usize| {
            least[axis].saturating_add(half).max(0)
                ..=most[axis].saturating_add(half).min(CELLS_ACROSS - 1)
        };

        along(2).flat_map(move |z| along(0).map(move |x| (z * CELLS_ACROSS + x) as usize))
    }

    fn written(&self, from: DVec3) -> shaders::Track {
        let [one, other] = [self.from, self.to].map(|at| (at - from).as_vec3().to_array());

        shaders::Track {
            from: one,
            radius: self.radius.max(NARROWEST),
            to: other,
            pressed: self.pressed,
        }
    }
}

impl Tracked {
    fn of(laid: &Arc<[Track]>, from: DVec3) -> Self {
        let mut over = vec![0_u32; (CELLS_ACROSS * CELLS_ACROSS) as usize];

        for cell in laid.iter().flat_map(|track| track.cells(from)) {
            over[cell] += 1;
        }

        let mut count = 0;
        let mut cells = Vec::with_capacity(over.len() * size_of::<shaders::Tracks>());
        let mut next: Vec<u32> = Vec::with_capacity(over.len());

        for over in over {
            cells.extend(
                shaders::Tracks {
                    first: count,
                    count: over,
                }
                .bytes(),
            );
            next.push(count);
            count += over;
        }

        let mut tracks = vec![shaders::Track::ZEROED; count.max(1) as usize];

        for track in laid.iter() {
            let written = track.written(from);

            for cell in track.cells(from) {
                tracks[next[cell] as usize] = written;
                next[cell] += 1;
            }
        }

        Self {
            laid: Arc::clone(laid),
            from,
            cells: Shared::of(&cells),
            tracks: Shared::of(
                &tracks
                    .iter()
                    .flat_map(shaders::Track::bytes)
                    .collect::<Vec<u8>>(),
            ),
            count,
        }
    }

    pub fn follows(before: Option<Self>, laid: &Arc<[Track]>, eye: DVec3) -> Option<Self> {
        (!laid.is_empty()).then(|| {
            before
                .filter(|before| {
                    Arc::ptr_eq(&before.laid, laid)
                        && before.from.distance(eye) < FARTHEST_FROM_WHERE_IT_WAS_LAID
                })
                .unwrap_or_else(|| Self::of(laid, eye))
        })
    }

    pub fn eye_among(&self, eye: DVec3) -> [f32; 3] {
        (eye - self.from).as_vec3().to_array()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::DVec3;

    use super::{Track, Tracked};

    fn track(x: f64) -> Track {
        Track {
            from: DVec3::new(x, 0.0, 0.0),
            to: DVec3::new(x + 2.0, 0.0, 0.0),
            radius: 0.1,
            pressed: 0.1,
        }
    }

    #[test]
    fn a_track_is_in_every_cell_it_reaches_and_one_far_off_in_none() {
        let near: Arc<[Track]> = [track(0.6)].into();
        let far: Arc<[Track]> = [track(500.0), track(f64::MAX)].into();

        assert_eq!(
            Tracked::follows(None, &near, DVec3::ZERO).unwrap().count,
            4 * 2
        );
        assert_eq!(Tracked::follows(None, &far, DVec3::ZERO).unwrap().count, 0);
        assert!(Tracked::follows(None, &Arc::from([]), DVec3::ZERO).is_none());
    }

    #[test]
    fn what_was_laid_out_stays_until_there_are_others_or_the_eye_is_far() {
        let laid: Arc<[Track]> = [track(0.5)].into();
        let first = Tracked::follows(None, &laid, DVec3::ZERO);

        let near = Tracked::follows(first.clone(), &laid, DVec3::X * 10.0).unwrap();
        let far = Tracked::follows(first.clone(), &laid, DVec3::X * 20.0).unwrap();
        let others = Tracked::follows(first, &[track(1.0)].into(), DVec3::X).unwrap();

        assert_eq!(near.eye_among(DVec3::X * 10.0), [10.0, 0.0, 0.0]);
        assert_eq!(far.eye_among(DVec3::X * 20.0), [0.0; 3]);
        assert_eq!(others.eye_among(DVec3::X), [0.0; 3]);
    }
}
