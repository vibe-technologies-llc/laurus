use std::sync::atomic::{AtomicU32, Ordering};

use super::{
    super::synch::wait_for_single_object, CREATE_SUSPENDED, TICKS_A_SECOND, create_thread,
    query_performance_frequency,
};
use crate::teb;

const INFINITE: u32 = u32::MAX;
const WAIT_OBJECT_0: u32 = 0;

static RAN: AtomicU32 = AtomicU32::new(0);

unsafe extern "win64" fn counted(by: usize) -> u32 {
    RAN.fetch_add(by as u32, Ordering::AcqRel);

    7
}

#[test]
fn a_thread_runs_what_it_was_handed_and_its_handle_is_set_once_it_ends() {
    let mut id = 0;

    let thread = unsafe { create_thread(0, 0, counted, 3, 0, &mut id) };
    let ended = unsafe { wait_for_single_object(thread, INFINITE) };
    let again = unsafe { wait_for_single_object(thread, 0) };

    assert_ne!(thread, 0);
    assert_ne!(id, 0);
    assert_ne!(id, teb::thread_id());
    assert_eq!(ended, WAIT_OBJECT_0);
    assert_eq!(again, WAIT_OBJECT_0);
    assert_eq!(RAN.load(Ordering::Acquire), 3);
}

#[test]
fn a_thread_asked_to_start_suspended_is_refused() {
    let thread = unsafe { create_thread(0, 0, counted, 0, CREATE_SUSPENDED, std::ptr::null_mut()) };

    assert_eq!(thread, 0);
}

#[test]
fn the_performance_counter_ticks_ten_million_times_a_second() {
    let mut frequency = 0;

    assert_eq!(unsafe { query_performance_frequency(&mut frequency) }, 1);
    assert_eq!(frequency, TICKS_A_SECOND);
}
