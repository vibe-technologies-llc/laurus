use std::{
    ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use super::{
    ONCE_ONLY_ASKS, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, close_handle, create_event_w,
    enter_critical_section, init_once_begin_initialize, init_once_complete,
    initialize_critical_section, leave_critical_section, reset_event, set_event,
    wait_for_single_object,
};

const A_WHILE: u32 = 20;

#[test]
fn an_event_reset_by_itself_lets_one_wait_through_for_each_signal() {
    crate::enter().expect("a thread block");

    let event = unsafe { create_event_w(0, 0, 0, ptr::null()) };

    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_TIMEOUT
    );
    assert_eq!(unsafe { set_event(event) }, 1);
    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_OBJECT_0
    );
    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_TIMEOUT
    );
    assert_eq!(unsafe { close_handle(event) }, 1);
}

#[test]
fn an_event_reset_by_hand_stays_signalled_until_it_is_reset() {
    crate::enter().expect("a thread block");

    let event = unsafe { create_event_w(0, 1, 1, ptr::null()) };

    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_OBJECT_0
    );
    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_OBJECT_0
    );
    assert_eq!(unsafe { reset_event(event) }, 1);
    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_TIMEOUT
    );
    assert_eq!(unsafe { close_handle(event) }, 1);
}

#[test]
fn a_closed_or_unknown_handle_is_refused() {
    crate::enter().expect("a thread block");

    let event = unsafe { create_event_w(0, 0, 0, ptr::null()) };

    assert_eq!(unsafe { close_handle(event) }, 1);
    assert_eq!(unsafe { close_handle(event) }, 0);
    assert_eq!(
        unsafe { wait_for_single_object(event, A_WHILE) },
        WAIT_FAILED
    );
    assert_eq!(unsafe { set_event(event) }, 0);
}

#[test]
fn a_waiter_on_another_thread_is_woken_by_the_signal() {
    crate::enter().expect("a thread block");

    let event = unsafe { create_event_w(0, 0, 0, ptr::null()) };

    let waiter = thread::spawn(move || {
        crate::enter().expect("a thread block");

        unsafe { wait_for_single_object(event, u32::MAX) }
    });

    unsafe { set_event(event) };

    assert_eq!(waiter.join().expect("a waiter"), WAIT_OBJECT_0);
}

#[test]
fn a_one_time_initialisation_is_begun_once_and_hands_its_context_to_everyone_after() {
    crate::enter().expect("a thread block");

    let mut once = 0_usize;
    let mut pending = 0;
    let mut context = 0;
    let made = 0x1000;

    assert_eq!(
        unsafe {
            init_once_begin_initialize(
                &raw mut once,
                ONCE_ONLY_ASKS,
                &raw mut pending,
                ptr::null_mut(),
            )
        },
        1
    );
    assert_eq!(pending, 1);
    assert_eq!(
        unsafe { init_once_begin_initialize(&raw mut once, 0, &raw mut pending, ptr::null_mut()) },
        1
    );
    assert_eq!(pending, 1);
    assert_eq!(
        unsafe {
            init_once_begin_initialize(
                &raw mut once,
                ONCE_ONLY_ASKS,
                &raw mut pending,
                ptr::null_mut(),
            )
        },
        0
    );
    assert_eq!(unsafe { init_once_complete(&raw mut once, 0, made) }, 1);
    assert_eq!(
        unsafe { init_once_begin_initialize(&raw mut once, 0, &raw mut pending, &raw mut context) },
        1
    );
    assert_eq!(pending, 0);
    assert_eq!(context, made);
}

#[test]
fn a_critical_section_is_entered_again_by_its_holder_and_kept_from_every_other_thread() {
    let mut section = Box::new([0_u8; 40]);

    let at = section.as_mut_ptr() as usize;
    let other_entered = Arc::new(AtomicBool::new(false));

    unsafe {
        initialize_critical_section(at as *mut u8);
        enter_critical_section(at as *mut u8);
        enter_critical_section(at as *mut u8);
    }

    let other = {
        let other_entered = Arc::clone(&other_entered);

        thread::spawn(move || {
            unsafe { enter_critical_section(at as *mut u8) };

            other_entered.store(true, Ordering::Release);

            unsafe { leave_critical_section(at as *mut u8) };
        })
    };

    thread::sleep(Duration::from_millis(u64::from(A_WHILE)));

    let entered_while_held = other_entered.load(Ordering::Acquire);

    unsafe {
        leave_critical_section(at as *mut u8);
        leave_critical_section(at as *mut u8);
    }

    other.join().expect("the other thread");

    assert!(!entered_while_held);
    assert!(other_entered.load(Ordering::Acquire));
}
