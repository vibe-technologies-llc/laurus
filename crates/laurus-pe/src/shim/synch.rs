use std::{
    collections::BTreeMap,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use parking_lot::{Condvar, Mutex, RawMutex, RawThreadId, lock_api::RawReentrantMutex};
use parking_lot_core::{DEFAULT_PARK_TOKEN, DEFAULT_UNPARK_TOKEN};

use crate::teb;

const INFINITE: u32 = u32::MAX;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_TIMEOUT: u32 = 258;
const WAIT_FAILED: u32 = u32::MAX;
const ERROR_INVALID_HANDLE: u32 = 6;
const FIRST_HANDLE: usize = 0x7ffc_0000_0000;
const HANDLE_STRIDE: usize = 4;

struct Event {
    resets_by_hand: bool,
    signalled: Mutex<bool>,
    changed: Condvar,
}

struct Handles {
    next: usize,
    events: BTreeMap<usize, Arc<Event>>,
}

static HANDLES: LazyLock<Mutex<Handles>> = LazyLock::new(|| {
    Mutex::new(Handles {
        next: FIRST_HANDLE,
        events: BTreeMap::new(),
    })
});

fn event(handle: usize) -> Option<Arc<Event>> {
    HANDLES.lock().events.get(&handle).cloned()
}

unsafe extern "win64" fn create_event_w(
    _attributes: usize,
    resets_by_hand: i32,
    signalled: i32,
    _name: *const u16,
) -> usize {
    let mut handles = HANDLES.lock();

    let handle = handles.next;

    handles.next += HANDLE_STRIDE;
    handles.events.insert(
        handle,
        Arc::new(Event {
            resets_by_hand: resets_by_hand != 0,
            signalled: Mutex::new(signalled != 0),
            changed: Condvar::new(),
        }),
    );

    handle
}

pub(super) struct Raised(Arc<Event>);

impl Raised {
    pub(super) fn raise(self) {
        *self.0.signalled.lock() = true;
        self.0.changed.notify_all();
    }
}

pub(super) fn raised_once_done() -> (usize, Raised) {
    let mut handles = HANDLES.lock();

    let handle = handles.next;
    let event = Arc::new(Event {
        resets_by_hand: true,
        signalled: Mutex::new(false),
        changed: Condvar::new(),
    });

    handles.next += HANDLE_STRIDE;
    handles.events.insert(handle, Arc::clone(&event));

    (handle, Raised(event))
}

fn signal(handle: usize, to: bool) -> i32 {
    match event(handle) {
        Some(event) => {
            *event.signalled.lock() = to;

            if to {
                event.changed.notify_all();
            }

            1
        }

        None => {
            teb::set_last_error(ERROR_INVALID_HANDLE);
            0
        }
    }
}

unsafe extern "win64" fn set_event(handle: usize) -> i32 {
    signal(handle, true)
}

unsafe extern "win64" fn reset_event(handle: usize) -> i32 {
    signal(handle, false)
}

unsafe extern "win64" fn wait_for_single_object_ex(
    handle: usize,
    milliseconds: u32,
    _alertable: i32,
) -> u32 {
    let Some(event) = event(handle) else {
        teb::set_last_error(ERROR_INVALID_HANDLE);
        return WAIT_FAILED;
    };

    let deadline = (milliseconds != INFINITE)
        .then(|| Instant::now() + Duration::from_millis(milliseconds as u64));
    let mut signalled = event.signalled.lock();

    while !*signalled {
        match deadline {
            Some(deadline) => {
                if event
                    .changed
                    .wait_until(&mut signalled, deadline)
                    .timed_out()
                    && !*signalled
                {
                    return WAIT_TIMEOUT;
                }
            }

            None => event.changed.wait(&mut signalled),
        }
    }

    if !event.resets_by_hand {
        *signalled = false;
    }

    WAIT_OBJECT_0
}

pub(super) unsafe extern "win64" fn wait_for_single_object(
    handle: usize,
    milliseconds: u32,
) -> u32 {
    unsafe { wait_for_single_object_ex(handle, milliseconds, 0) }
}

const ONCE_UNTOUCHED: usize = 0;
const ONCE_UNDER_WAY: usize = 1;
const ONCE_DONE: usize = 2;
const ONCE_STATE: usize = 3;
const ONCE_FAILED: u32 = 4;
const ONCE_ONLY_ASKS: u32 = 2;
const ERROR_GEN_FAILURE: u32 = 31;

fn once<'a>(at: *mut usize) -> &'a AtomicUsize {
    unsafe { &*(at as *const AtomicUsize) }
}

unsafe extern "win64" fn init_once_begin_initialize(
    at: *mut usize,
    flags: u32,
    pending: *mut i32,
    context: *mut usize,
) -> i32 {
    let state = once(at);

    loop {
        let now = state.load(Ordering::Acquire);

        match now & ONCE_STATE {
            ONCE_DONE => {
                unsafe { *pending = 0 };

                if !context.is_null() {
                    unsafe { *context = now & !ONCE_STATE };
                }

                return 1;
            }

            ONCE_UNTOUCHED if flags & ONCE_ONLY_ASKS != 0 => {
                unsafe { *pending = 1 };

                return 1;
            }

            ONCE_UNTOUCHED => {
                if state
                    .compare_exchange(now, ONCE_UNDER_WAY, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    unsafe { *pending = 1 };

                    return 1;
                }
            }

            _ if flags & ONCE_ONLY_ASKS != 0 => {
                teb::set_last_error(ERROR_GEN_FAILURE);

                return 0;
            }

            _ => unsafe {
                parking_lot_core::park(
                    at as usize,
                    || state.load(Ordering::Acquire) & ONCE_STATE == ONCE_UNDER_WAY,
                    || {},
                    |_, _| {},
                    DEFAULT_PARK_TOKEN,
                    None,
                );
            },
        }
    }
}

unsafe extern "win64" fn init_once_complete(at: *mut usize, flags: u32, context: usize) -> i32 {
    let finished = match flags & ONCE_FAILED {
        0 => (context & !ONCE_STATE) | ONCE_DONE,
        _ => ONCE_UNTOUCHED,
    };

    once(at).store(finished, Ordering::Release);

    unsafe { parking_lot_core::unpark_all(at as usize, DEFAULT_UNPARK_TOKEN) };

    1
}

pub(super) unsafe extern "win64" fn close_handle(handle: usize) -> i32 {
    match HANDLES.lock().events.remove(&handle) {
        Some(_) => 1,

        None => {
            teb::set_last_error(ERROR_INVALID_HANDLE);

            0
        }
    }
}

type Recursive = RawReentrantMutex<RawMutex, RawThreadId>;

const CRITICAL_SECTION_BYTES: usize = 40;

const _: () = assert!(size_of::<Recursive>() <= CRITICAL_SECTION_BYTES);

fn section<'a>(at: *mut u8) -> &'a Recursive {
    unsafe { &*(at as *const Recursive) }
}

unsafe extern "win64" fn initialize_critical_section(at: *mut u8) {
    unsafe { std::ptr::write(at as *mut Recursive, Recursive::INIT) };
}

unsafe extern "win64" fn initialize_critical_section_with_spin(at: *mut u8, _spins: u32) -> i32 {
    unsafe { initialize_critical_section(at) };

    1
}

unsafe extern "win64" fn enter_critical_section(at: *mut u8) {
    section(at).lock();
}

unsafe extern "win64" fn leave_critical_section(at: *mut u8) {
    unsafe { section(at).unlock() };
}

unsafe extern "win64" fn delete_critical_section(_at: *mut u8) {}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        (
            "InitOnceBeginInitialize",
            init_once_begin_initialize as *const () as usize,
        ),
        ("InitOnceComplete", init_once_complete as *const () as usize),
        ("CreateEventW", create_event_w as *const () as usize),
        ("CloseHandle", close_handle as *const () as usize),
        ("SetEvent", set_event as *const () as usize),
        ("ResetEvent", reset_event as *const () as usize),
        (
            "WaitForSingleObject",
            wait_for_single_object as *const () as usize,
        ),
        (
            "WaitForSingleObjectEx",
            wait_for_single_object_ex as *const () as usize,
        ),
        (
            "InitializeCriticalSection",
            initialize_critical_section as *const () as usize,
        ),
        (
            "InitializeCriticalSectionAndSpinCount",
            initialize_critical_section_with_spin as *const () as usize,
        ),
        (
            "EnterCriticalSection",
            enter_critical_section as *const () as usize,
        ),
        (
            "LeaveCriticalSection",
            leave_critical_section as *const () as usize,
        ),
        (
            "DeleteCriticalSection",
            delete_critical_section as *const () as usize,
        ),
    ]
}

#[cfg(test)]
mod tests;
