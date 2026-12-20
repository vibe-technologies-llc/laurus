use std::{
    cmp::Reverse,
    mem,
    sync::{Arc, Weak},
};

use parking_lot::Mutex;
use rayon::prelude::*;

use crate::{binding::Laid, device::Device, error::Error};

type Declared = Mutex<Vec<Arc<Laid>>>;

#[derive(Clone, Default)]
pub enum Compiling {
    #[default]
    AtOnce,
    Together(Weak<Declared>),
    OnceUsed,
}

impl Compiling {
    pub fn takes(&self, laid: Laid) -> Result<Arc<Laid>, Error> {
        let laid = Arc::new(laid);

        let others = match self {
            Self::AtOnce => None,
            Self::Together(declared) => declared.upgrade(),
            Self::OnceUsed => return Ok(laid),
        };

        match others {
            Some(others) => others.lock().push(Arc::clone(&laid)),

            None => {
                laid.compiled()?;
            }
        }

        Ok(laid)
    }
}

fn side_by_side<T: Sync, E: Send>(
    declared: &[T],
    length: impl Fn(&T) -> usize,
    compile: impl Fn(&T) -> Result<(), E> + Sync,
) -> Result<(), E> {
    let mut longest_first: Vec<_> = declared.iter().enumerate().collect();

    longest_first.sort_by_key(|(_, one)| Reverse(length(one)));

    let first_declared_that_failed = longest_first
        .into_iter()
        .par_bridge()
        .filter_map(|(at, one)| Some((at, compile(one).err()?)))
        .min_by_key(|(at, _)| *at);

    first_declared_that_failed.map_or(Ok(()), |(_, wrong)| Err(wrong))
}

impl Device {
    pub fn compiling_together<T, E: From<Error>>(
        &self,
        declares: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let declared = Arc::new(Declared::default());

        let made = declares(&self.compiling(Compiling::Together(Arc::downgrade(&declared))))?;
        let declared = mem::take(&mut *declared.lock());

        side_by_side(
            &declared,
            |laid| laid.spirv.len(),
            |laid| laid.compiled().map(drop),
        )?;

        Ok(made)
    }

    #[must_use]
    pub fn compiling_once_used(&self) -> Self {
        self.compiling(Compiling::OnceUsed)
    }
}

#[cfg(test)]
mod tests {
    use parking_lot::Mutex;

    use super::side_by_side;

    const LENGTHS: [usize; 6] = [3, 9, 1, 40, 2, 7];

    #[test]
    fn all_that_was_declared_is_compiled_and_once() {
        let compiled = Mutex::new(Vec::new());

        let done = side_by_side(
            &LENGTHS,
            |length| *length,
            |length| {
                compiled.lock().push(*length);

                Ok::<(), ()>(())
            },
        );

        let mut compiled = compiled.into_inner();

        compiled.sort_unstable();

        assert_eq!(done, Ok(()));
        assert_eq!(compiled, [1, 2, 3, 7, 9, 40]);
    }

    #[test]
    fn the_first_declared_of_those_that_fail_is_told_whichever_failed_first() {
        for _ in 0..100 {
            let told = side_by_side(
                &LENGTHS,
                |length| *length,
                |length| match length {
                    1 | 7 | 40 => Err(*length),
                    _ => Ok(()),
                },
            );

            assert_eq!(told, Err(1));
        }
    }
}
