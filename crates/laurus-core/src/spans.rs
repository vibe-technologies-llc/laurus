use std::{
    cell::{Cell, RefCell},
    marker::PhantomData,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use rtrb::{Consumer, Producer, RingBuffer};

pub const MOST_SPANS_OF_A_THREAD: usize = 2048;
const MARKS_OF_A_SPAN: usize = 2;

static ARE_RECORDED: AtomicBool = AtomicBool::new(false);
static THREADS: Mutex<Threads> = Mutex::new(Threads {
    known: Vec::new(),
    next: 0,
});

thread_local! {
    static DEPTH: Cell<u16> = const { Cell::new(0) };
    static WRITES: RefCell<Option<Writes>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Working,
    Waiting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub name: &'static str,
    pub began: Instant,
    pub took: Duration,
    pub depth: u16,
    pub doing: Doing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    pub name: &'static str,
    pub began: Instant,
    pub depth: u16,
    pub doing: Doing,
}

#[derive(Clone, Copy)]
enum Mark {
    Began(Running),
    Ended(Span),
}

impl Span {
    pub fn ended(&self) -> Instant {
        self.began + self.took
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfAThread {
    pub thread: u32,
    pub named: Option<Arc<str>>,
    pub took_them: bool,
    pub spans: Vec<Span>,
    pub running: Vec<Running>,
    pub missed: u32,
}

struct Writes {
    ring: Producer<Mark>,
    missed: Arc<AtomicU32>,
}

struct Known {
    thread: u32,
    named: Option<Arc<str>>,
    id: ThreadId,
    ring: Consumer<Mark>,
    running: Vec<Running>,
    missed: Arc<AtomicU32>,
}

struct Threads {
    known: Vec<Known>,
    next: u32,
}

struct Begun {
    name: &'static str,
    at: Instant,
    doing: Doing,
}

#[must_use = "a span lasts as long as it is held"]
pub struct Spanning {
    begun: Option<Begun>,
    stays_on_its_thread: PhantomData<*const ()>,
}

impl Threads {
    fn takes_in_this_one(&mut self) -> Writes {
        let (ring, read) = RingBuffer::new(MARKS_OF_A_SPAN * MOST_SPANS_OF_A_THREAD);
        let missed = Arc::new(AtomicU32::new(0));

        self.known.push(Known {
            thread: self.next,
            named: thread::current().name().map(Arc::from),
            id: thread::current().id(),
            ring: read,
            running: Vec::new(),
            missed: Arc::clone(&missed),
        });
        self.next = self.next.wrapping_add(1);

        Writes { ring, missed }
    }
}

impl Known {
    fn ends_down_to(&mut self, depth: u16) {
        while self
            .running
            .last()
            .is_some_and(|running| running.depth >= depth)
        {
            self.running.pop();
        }
    }

    fn read(&mut self) -> OfAThread {
        let mut spans = Vec::with_capacity(self.ring.slots().div_ceil(MARKS_OF_A_SPAN));
        let missed = self.missed.swap(0, Ordering::Relaxed);

        while let Ok(mark) = self.ring.pop() {
            match mark {
                Mark::Began(running) => {
                    self.ends_down_to(running.depth);
                    self.running.push(running);
                }

                Mark::Ended(span) => {
                    self.ends_down_to(span.depth);
                    spans.push(span);
                }
            }
        }

        if missed > 0 || self.ring.is_abandoned() {
            self.running.clear();
        }

        OfAThread {
            thread: self.thread,
            named: self.named.clone(),
            took_them: self.id == thread::current().id(),
            spans,
            running: self.running.clone(),
            missed,
        }
    }
}

impl Writes {
    fn begins(&mut self, running: Running) {
        if self.ring.slots() > MARKS_OF_A_SPAN + usize::from(running.depth) {
            self.ring.push(Mark::Began(running)).ok();
        }
    }

    fn ends(&mut self, span: Span) {
        if self.ring.push(Mark::Ended(span)).is_err() {
            self.missed.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn told(tells: impl FnOnce(&mut Writes)) {
    WRITES
        .try_with(|writes| {
            writes
                .borrow_mut()
                .take_if(|writes| writes.ring.is_abandoned());
            tells(
                writes
                    .borrow_mut()
                    .get_or_insert_with(|| THREADS.lock().takes_in_this_one()),
            );
        })
        .ok();
}

#[inline(never)]
fn told_as_begun(name: &'static str, doing: Doing) -> Begun {
    let depth = DEPTH.get();
    let at = Instant::now();

    DEPTH.set(depth.saturating_add(1));
    told(|writes| {
        writes.begins(Running {
            name,
            began: at,
            depth,
            doing,
        });
    });

    Begun { name, at, doing }
}

#[inline(never)]
fn told_as_ended(Begun { name, at, doing }: Begun) {
    let took = at.elapsed();
    let depth = DEPTH.get().saturating_sub(1);

    DEPTH.set(depth);

    if are_spans_recorded() {
        told(|writes| {
            writes.ends(Span {
                name,
                began: at,
                took,
                depth,
                doing,
            });
        });
    }
}

#[inline]
fn begun(name: &'static str, doing: Doing) -> Spanning {
    Spanning {
        begun: are_spans_recorded().then(|| told_as_begun(name, doing)),
        stays_on_its_thread: PhantomData,
    }
}

#[inline]
pub fn span(name: &'static str) -> Spanning {
    begun(name, Doing::Working)
}

#[inline]
pub fn waiting(name: &'static str) -> Spanning {
    begun(name, Doing::Waiting)
}

impl Drop for Spanning {
    #[inline]
    fn drop(&mut self) {
        if let Some(begun) = self.begun.take() {
            told_as_ended(begun);
        }
    }
}

#[inline]
pub fn are_spans_recorded() -> bool {
    ARE_RECORDED.load(Ordering::Relaxed)
}

pub fn records_spans(is_asked: bool) {
    if are_spans_recorded() == is_asked {
        return;
    }

    let mut threads = THREADS.lock();

    threads.known.clear();
    ARE_RECORDED.store(is_asked, Ordering::Relaxed);
}

pub fn takes_spans() -> Vec<OfAThread> {
    let mut threads = THREADS.lock();
    let mut taken = Vec::new();

    threads.known.retain_mut(|known| {
        let is_gone = known.ring.is_abandoned();
        let read = known.read();

        if !read.spans.is_empty() || !read.running.is_empty() || read.missed > 0 {
            taken.push(read);
        }

        !is_gone
    });

    taken
}

#[cfg(test)]
mod tests;
