use std::sync::Arc;

use laurus_core::span;
use parking_lot::{Condvar, Mutex};

type Work<T> = Box<dyn FnOnce() -> T + Send>;

pub struct Promised<T> {
    work: Mutex<Option<Work<T>>>,
    made: Mutex<Option<T>>,
    done: Condvar,
}

impl<T: Send + 'static> Promised<T> {
    fn of(work: impl FnOnce() -> T + Send + 'static) -> Arc<Self> {
        Arc::new(Self {
            work: Mutex::new(Some(Box::new(work))),
            made: Mutex::new(None),
            done: Condvar::new(),
        })
    }

    pub fn to(called: &'static str, work: impl FnOnce() -> T + Send + 'static) -> Arc<Self> {
        let promised = Self::of(work);
        let taken_up = Arc::clone(&promised);

        rayon::spawn(move || {
            let _works = span(called);

            taken_up.is_taken_up();
        });

        promised
    }

    fn is_taken_up(&self) {
        let work = self.work.lock().take();

        if let Some(work) = work {
            let made = work();

            *self.made.lock() = Some(made);
            self.done.notify_all();
        }
    }

    pub fn is_made(&self) -> bool {
        self.made.lock().is_some()
    }

    pub fn kept(&self) -> T {
        self.is_taken_up();

        let mut made = self.made.lock();

        loop {
            if let Some(made) = made.take() {
                return made;
            }

            self.done.wait(&mut made);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, mpsc},
        thread,
    };

    use super::Promised;

    #[test]
    fn what_nobody_took_up_is_made_by_who_asks_for_it() {
        let promised = Promised::of(|| thread::current().id());

        assert_eq!(promised.kept(), thread::current().id());
    }

    #[test]
    fn what_another_has_taken_up_is_waited_for_and_made_once() {
        let (begins, begun) = mpsc::channel();
        let (lets_go, goes) = mpsc::channel();

        let promised = Promised::of(move || {
            begins.send(()).expect("one who waits for the beginning");
            goes.recv().expect("one who lets it go on");

            thread::current().id()
        });
        let another = Arc::clone(&promised);
        let works = thread::spawn(move || another.is_taken_up());
        let its = works.thread().id();

        begun.recv().expect("the work begins");
        lets_go.send(()).expect("the work waits");

        assert_eq!(promised.kept(), its);

        works.join().expect("the work ends");
    }
}
