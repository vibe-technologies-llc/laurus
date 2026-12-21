use std::sync::mpsc;

use super::{
    synch::{Raised, close_handle, raised_once_done},
    wide,
};
use crate::teb;

const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_NOT_SUPPORTED: u32 = 50;

const CREATE_SUSPENDED: u32 = 4;
const SMALLEST_STACK: usize = 1 << 20;

const TICKS_A_SECOND: i64 = 10_000_000;

type ThreadStart = unsafe extern "win64" fn(usize) -> u32;

struct Started {
    start: ThreadStart,
    argument: usize,
}

unsafe impl Send for Started {}

fn run(started: Started, finished: Raised) {
    match teb::enter() {
        Ok(()) => {
            let code = unsafe { (started.start)(started.argument) };

            tracing::trace!(code, "a thread of Windows code ended");
        }

        Err(error) => tracing::error!("a thread of Windows code could not be entered: {error}"),
    }

    finished.raise();
}

unsafe extern "win64" fn create_thread(
    _attributes: usize,
    stack: usize,
    start: ThreadStart,
    argument: usize,
    flags: u32,
    id: *mut u32,
) -> usize {
    if flags & CREATE_SUSPENDED != 0 {
        tracing::error!("Windows code asked for a thread that starts suspended");
        teb::set_last_error(ERROR_NOT_SUPPORTED);
        return 0;
    }

    let (handle, finished) = raised_once_done();
    let started = Started { start, argument };
    let (telling, told) = mpsc::sync_channel(1);

    let spawned = std::thread::Builder::new()
        .name("windows code".to_owned())
        .stack_size(stack.max(SMALLEST_STACK))
        .spawn(move || {
            telling.send(teb::thread_id()).ok();

            run(started, finished);
        });

    if let Err(error) = spawned {
        tracing::error!("a thread for Windows code would not start: {error}");
        unsafe { close_handle(handle) };
        teb::set_last_error(ERROR_NOT_ENOUGH_MEMORY);
        return 0;
    }

    let thread = told.recv().unwrap_or_default();

    if !id.is_null() {
        unsafe { *id = thread };
    }

    handle
}

unsafe extern "win64" fn set_thread_description(_thread: usize, name: *const u16) -> i32 {
    tracing::trace!(
        name = unsafe { wide(name) },
        "a thread of Windows code is named"
    );

    0
}

unsafe extern "win64" fn set_thread_priority(_thread: usize, _priority: i32) -> i32 {
    1
}

unsafe extern "win64" fn query_performance_frequency(frequency: *mut i64) -> i32 {
    unsafe { *frequency = TICKS_A_SECOND };

    1
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        ("CreateThread", create_thread as *const () as usize),
        (
            "SetThreadDescription",
            set_thread_description as *const () as usize,
        ),
        (
            "SetThreadPriority",
            set_thread_priority as *const () as usize,
        ),
        (
            "QueryPerformanceFrequency",
            query_performance_frequency as *const () as usize,
        ),
    ]
}

#[cfg(test)]
mod tests;
