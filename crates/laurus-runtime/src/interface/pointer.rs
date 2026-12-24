use std::{
    collections::BTreeMap,
    sync::{Arc, mpsc::Receiver},
};

use laurus_interface::Pointer;
use laurus_platform::{PointerPicture, Scale, Size};

use super::pictures::{Bringing, Held, Levels};
use crate::{
    roots::Roots,
    watch::{Eye, Watcher},
};

const WHOLE: f32 = 255.0;

#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    pointer: Pointer,
    scale: Scale,
}

pub struct PointerDrawn {
    bringing: Bringing,
    eye: Eye,
    written_again: Receiver<String>,
    held: BTreeMap<String, Option<Levels<u8>>>,
    drawn: Option<(Wanted, Arc<PointerPicture>)>,
}

impl PointerDrawn {
    pub fn new(watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringing: Bringing::default(),
            eye,
            written_again,
            held: BTreeMap::new(),
            drawn: None,
        }
    }

    pub fn starts_over(&mut self) {
        self.bringing.starts_over();
        self.held.clear();
        self.drawn = None;
    }

    pub fn follows(
        &mut self,
        roots: &Arc<Roots>,
        pointer: Option<&Pointer>,
        scale: Scale,
    ) -> Option<Arc<PointerPicture>> {
        while let Ok(file) = self.written_again.try_recv() {
            if self.held.contains_key(&file) {
                self.bringing.brings(roots, file, None);
            }
        }

        self.takes_what_has_come();

        let wanted = Wanted {
            pointer: pointer?.clone(),
            scale,
        };
        let file = &wanted.pointer.file;

        if !self.held.contains_key(file) {
            self.held.insert(file.clone(), None);
            self.eye.on(file);
            self.bringing.brings(roots, file.clone(), None);
        }

        if let Some((before, picture)) = &self.drawn
            && *before == wanted
        {
            return Some(Arc::clone(picture));
        }

        let levels = self.held.get(file)?.as_ref()?;
        let picture = Arc::new(drawn_as(levels, &wanted)?);

        self.drawn = Some((wanted, Arc::clone(&picture)));

        Some(picture)
    }

    fn takes_what_has_come(&mut self) {
        for come in self.bringing.have_come() {
            match come.picture {
                Ok(picture) => {
                    self.held
                        .insert(come.file, Some(as_the_window_takes_it(picture)));
                    self.drawn = None;
                }

                Err(error) => tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the pointer is not drawn by its picture"
                ),
            }
        }
    }
}

fn as_the_window_takes_it(picture: Held) -> Levels<u8> {
    match picture {
        Held::Bytes(levels) => levels,

        Held::PastBt709(Levels { size, levels }) => Levels {
            size,
            levels: levels
                .into_iter()
                .map(|level| {
                    level
                        .into_iter()
                        .map(|pixel| pixel.map(|part| (part.clamp(0.0, 1.0) * WHOLE).round() as u8))
                        .collect()
                })
                .collect(),
        },
    }
}

fn drawn_as(levels: &Levels<u8>, Wanted { pointer, scale }: &Wanted) -> Option<PointerPicture> {
    let most = PointerPicture::MOST_POINTS as f32;
    let [wide, high] = [levels.size.width, levels.size.height].map(|side| side as f32);

    let as_high_as_it_says = pointer.high.clamp(1.0, most);
    let that_fits = as_high_as_it_says.min(most * high / wide);
    let points = [that_fits * wide / high, that_fits].map(|side| (side.round() as u32).max(1));

    let [width, height] = points.map(|side| {
        ((f64::from(side) * scale.factor()).round() as u32).clamp(1, PointerPicture::LONGEST_SIDE)
    });

    let size = Size { width, height };

    let [hot_across, hot_down] = [(points[0], pointer.across), (points[1], pointer.down)]
        .map(|(side, share)| ((side as f32 * share.clamp(0.0, 1.0)) as u32).min(side - 1));

    PointerPicture::of(size, fitted(levels, size), points, [hot_across, hot_down])
}

fn fitted(levels: &Levels<u8>, to: Size) -> Vec<[u8; 4]> {
    let halved = |times: usize| {
        [levels.size.width, levels.size.height].map(|side| (side >> times).max(1) as usize)
    };
    let finest_needed = (0..levels.levels.len())
        .rev()
        .find(|times| {
            let [wide, high] = halved(*times);

            wide >= to.width as usize && high >= to.height as usize
        })
        .unwrap_or(0);

    let [wide, high] = halved(finest_needed);
    let pixels = &levels.levels[finest_needed];

    let between = |at: u32, of: u32, from: usize| {
        let along = ((at as f32 + 0.5) * from as f32 / of as f32 - 0.5).max(0.0);
        let first = (along as usize).min(from - 1);

        (first, (first + 1).min(from - 1), along - first as f32)
    };

    (0..to.height)
        .flat_map(|y| (0..to.width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (left, right, across) = between(x, to.width, wide);
            let (above, below, down) = between(y, to.height, high);

            let mixed = |one: f32, other: f32, share: f32| one + (other - one) * share;
            let part = |row: usize, column: usize, part: usize| {
                f32::from(pixels[row * wide + column][part])
            };

            std::array::from_fn(|at| {
                let upper = mixed(part(above, left, at), part(above, right, at), across);
                let lower = mixed(part(below, left, at), part(below, right, at), across);

                mixed(upper, lower, down).round() as u8
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{
        num::NonZeroU32,
        path::Path,
        sync::Arc,
        thread,
        time::{Duration, Instant},
    };

    use laurus_interface::Pointer;
    use laurus_platform::{PointerPicture, Scale, Size};

    use super::{PointerDrawn, Wanted, drawn_as};
    use crate::{interface::pictures::Levels, roots::Roots, watch::Watcher};

    const LONG_ENOUGH: Duration = Duration::from_secs(20);
    const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(5);

    const RED: [u8; 4] = [255, 0, 0, 255];

    fn wanted(high: f32, [across, down]: [f32; 2]) -> Wanted {
        Wanted {
            pointer: Pointer {
                high,
                across,
                down,
                ..Pointer::default()
            },
            scale: Scale::ONE,
        }
    }

    fn of_one_colour(width: u32, height: u32) -> Levels<u8> {
        Levels::of(
            Size { width, height },
            &vec![RED; width as usize * height as usize],
        )
    }

    #[test]
    fn a_pointer_is_as_high_as_it_says_in_points_and_as_sharp_as_the_display() {
        let sharp = Wanted {
            scale: Scale::of_parts(NonZeroU32::new(180).expect("a scale")),
            ..wanted(32.0, [0.5, 1.0])
        };

        let picture = drawn_as(&of_one_colour(512, 256), &sharp).expect("a picture");

        assert_eq!(picture.points(), [64, 32]);
        assert_eq!(
            picture.size(),
            Size {
                width: 96,
                height: 48
            }
        );
        assert_eq!(picture.hot(), [32, 31]);
        assert!(picture.covered().iter().all(|pixel| *pixel == RED));
    }

    #[test]
    fn a_pointer_is_the_persons_own_until_its_picture_has_come_and_where_none_is_there() {
        let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
        let roots = Arc::new(Roots::of(&scenes.join("satchel.toml"), None, &scenes));
        let mut drawn = PointerDrawn::new(&Watcher::within(Roots::clone(&roots)));
        let of = |file: &str| Pointer {
            file: file.to_owned(),
            ..Pointer::default()
        };

        assert!(drawn.follows(&roots, None, Scale::ONE).is_none());

        let missing = of("satchel/no-such-hand.png");
        let there = of("satchel/pointer.png");
        let began = Instant::now();
        let mut follows = |pointer: &Pointer| drawn.follows(&roots, Some(pointer), Scale::ONE);

        assert!(follows(&missing).is_none());

        let first = loop {
            if let Some(picture) = follows(&there) {
                break picture;
            }

            assert!(began.elapsed() < LONG_ENOUGH, "its picture never came");

            thread::sleep(LOOKED_AGAIN_AFTER);
        };

        assert_eq!(first.points()[1], 32);
        assert!(Arc::ptr_eq(&first, &follows(&there).expect("a picture")));
        assert!(follows(&missing).is_none());
    }

    #[test]
    fn a_picture_of_the_size_it_is_drawn_at_is_drawn_pixel_for_pixel() {
        let size = Size {
            width: 16,
            height: 16,
        };
        let pixels: Vec<[u8; 4]> = (0..=255).map(|step| [step, 255 - step, 7, 255]).collect();

        let picture =
            drawn_as(&Levels::of(size, &pixels), &wanted(16.0, [0.0; 2])).expect("a picture");

        assert_eq!(picture.covered(), pixels);
    }

    #[test]
    fn a_pointer_of_any_shape_and_any_numbers_is_no_larger_than_a_window_takes() {
        for (width, height) in [(1, 1), (1, 2000), (2000, 1), (300, 200)] {
            for high in [0.0, 32.0, 256.0, 1e9, f32::MAX] {
                for spot in [[0.0; 2], [1.0; 2], [-5.0, 9.0], [f32::NAN; 2]] {
                    let picture = drawn_as(&of_one_colour(width, height), &wanted(high, spot))
                        .unwrap_or_else(|| panic!("{width} by {height}, {high} high"));

                    assert!(
                        picture
                            .points()
                            .iter()
                            .all(|side| *side <= PointerPicture::MOST_POINTS)
                    );
                }
            }
        }
    }
}
