use std::{
    cmp::Reverse,
    mem, panic,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread::{Builder, JoinHandle},
};

use laurus_core::span;
use parking_lot::Mutex;
use rayon::prelude::*;

use crate::{binding::Laid, device::Device, error::Error};

const COMPILES_BEHIND: &str = "laurus-compiles";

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

fn compiled_side_by_side(declared: &[Arc<Laid>], is_given_up: &AtomicBool) -> Result<(), Error> {
    side_by_side(
        declared,
        |laid| laid.spirv.len(),
        |laid| {
            if is_given_up.load(Ordering::Relaxed) {
                return Ok(());
            }

            laid.compiled().map(drop)
        },
    )
}

pub struct Behind {
    compiles: Option<JoinHandle<Result<(), Error>>>,
    is_given_up: Arc<AtomicBool>,
}

impl Behind {
    fn doing(
        compiles: impl FnOnce(&AtomicBool) -> Result<(), Error> + Send + 'static,
    ) -> Result<Self, Error> {
        let is_given_up = Arc::new(AtomicBool::new(false));
        let heeded = Arc::clone(&is_given_up);

        let compiles = Builder::new()
            .name(COMPILES_BEHIND.to_owned())
            .spawn(move || {
                let _compiles = span("compile pipelines");

                compiles(&heeded)
            })
            .map_err(|source| Error::NoThreadToCompileOn { source })?;

        Ok(Self {
            compiles: Some(compiles),
            is_given_up,
        })
    }

    pub fn is_done(&mut self) -> Result<bool, Error> {
        if self
            .compiles
            .as_ref()
            .is_some_and(|compiles| !compiles.is_finished())
        {
            return Ok(false);
        }

        if let Some(compiles) = self.compiles.take() {
            compiles
                .join()
                .unwrap_or_else(|why| panic::resume_unwind(why))?;
        }

        Ok(true)
    }

    pub fn give_up(&self) {
        self.is_given_up.store(true, Ordering::Relaxed);
    }
}

impl Drop for Behind {
    fn drop(&mut self) {
        self.give_up();

        if let Some(compiles) = self.compiles.take() {
            compiles.join().ok();
        }
    }
}

impl Device {
    fn declaring<T, E>(
        &self,
        declares: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<(T, Vec<Arc<Laid>>), E> {
        if matches!(self.compiles(), Compiling::OnceUsed) {
            return Ok((declares(self)?, Vec::new()));
        }

        let declared = Arc::new(Declared::default());

        let made = declares(&self.compiling(Compiling::Together(Arc::downgrade(&declared))))?;
        let declared = mem::take(&mut *declared.lock());

        Ok((made, declared))
    }

    pub fn compiling_together<T, E: From<Error>>(
        &self,
        declares: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let (made, declared) = self.declaring(declares)?;

        compiled_side_by_side(&declared, &AtomicBool::new(false))?;

        Ok(made)
    }

    pub fn compiling_behind<T, E: From<Error>>(
        &self,
        declares: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<(T, Behind), E> {
        let (made, declared) = self.declaring(declares)?;
        let device = self.clone();

        let behind = Behind::doing(move |is_given_up| {
            compiled_side_by_side(&declared, is_given_up)?;

            if !is_given_up.load(Ordering::Relaxed) {
                device.keep_what_is_compiled();
            }

            Ok(())
        })?;

        Ok((made, behind))
    }

    #[must_use]
    pub fn compiling_once_used(&self) -> Self {
        self.compiling(Compiling::OnceUsed)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };

    use parking_lot::Mutex;

    use super::{Behind, side_by_side};
    use crate::error::Error;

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

    #[test]
    fn what_compiles_behind_is_done_once_it_ended_and_not_before() {
        let (goes_on, waits) = mpsc::channel();

        let mut behind = Behind::doing(move |_| {
            waits.recv().ok();

            Ok(())
        })
        .expect("a thread");

        for _ in 0..100 {
            assert!(!behind.is_done().expect("nothing wrong"));
        }

        goes_on.send(()).expect("one that waits");

        while !behind.is_done().expect("nothing wrong") {}

        assert!(behind.is_done().expect("nothing wrong"));
    }

    #[test]
    fn what_fails_to_compile_behind_is_told_to_who_asks_after_it() {
        let mut behind = Behind::doing(|_| Err(Error::NoPresentableFormat)).expect("a thread");

        let told = loop {
            match behind.is_done() {
                Ok(false) => {}
                told => break told,
            }
        };

        assert!(matches!(told, Err(Error::NoPresentableFormat)));
    }

    #[test]
    fn letting_go_of_what_compiles_behind_gives_it_up_and_waits_for_it() {
        let has_ended = Arc::new(AtomicBool::new(false));
        let ends = Arc::clone(&has_ended);

        let behind = Behind::doing(move |is_given_up| {
            while !is_given_up.load(Ordering::Relaxed) {}

            ends.store(true, Ordering::Relaxed);

            Ok(())
        })
        .expect("a thread");

        drop(behind);

        assert!(has_ended.load(Ordering::Relaxed));
    }
}
