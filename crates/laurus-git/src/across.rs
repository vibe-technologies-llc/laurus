use std::{
    num::NonZero,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
};

use crate::error::Result;

const FEWEST_AT_ONCE: usize = 4;
const MOST_AT_ONCE: usize = 16;

pub(crate) fn across<T: Sync, R: Send>(
    all: &[T],
    does: impl Fn(&T) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let at_once = thread::available_parallelism()
        .map_or(FEWEST_AT_ONCE, NonZero::get)
        .clamp(FEWEST_AT_ONCE, MOST_AT_ONCE)
        .min(all.len());

    if at_once <= 1 {
        return all.iter().map(does).collect();
    }

    let next = AtomicUsize::new(0);
    let has_failed = AtomicBool::new(false);

    let worked = || {
        let mut done = Vec::new();

        while !has_failed.load(Ordering::Relaxed) {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(one) = all.get(at) else {
                break;
            };

            let result = does(one);

            has_failed.fetch_or(result.is_err(), Ordering::Relaxed);
            done.push((at, result));
        }

        done
    };

    let mut done = thread::scope(|scope| {
        let others: Vec<_> = (1..at_once).map(|_| scope.spawn(worked)).collect();
        let mut done = worked();

        for other in others {
            match other.join() {
                Ok(theirs) => done.extend(theirs),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }

        done
    });

    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::across;
    use crate::error::Error;

    #[test]
    fn what_is_done_across_threads_comes_back_in_the_order_it_was_given() {
        let all: Vec<usize> = (0..1000).collect();

        let doubled = across(&all, |one| Ok(one * 2)).expect("nothing fails");

        assert_eq!(doubled, all.iter().map(|one| one * 2).collect::<Vec<_>>());
        assert!(
            across(&[], |one: &usize| Ok(*one))
                .expect("none")
                .is_empty()
        );
    }

    #[test]
    fn the_first_of_what_failed_across_threads_is_told() {
        let all: Vec<usize> = (0..1000).collect();
        let fails = |one: &usize| {
            if *one >= 3 {
                Err(Error::OutsideTheRepository {
                    folder: PathBuf::from(one.to_string()),
                })
            } else {
                Ok(*one)
            }
        };

        assert!(matches!(
            across(&all, fails),
            Err(Error::OutsideTheRepository { folder }) if folder.as_os_str() == "3"
        ));
    }
}
