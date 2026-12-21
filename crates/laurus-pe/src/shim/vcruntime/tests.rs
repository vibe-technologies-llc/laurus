use super::*;

#[test]
fn each_thread_keeps_its_own_exception_being_handled() {
    let here = unsafe { current_exception() };
    let context = unsafe { current_exception_context() };

    unsafe { *here = 5 };

    let elsewhere = std::thread::spawn(|| unsafe { *current_exception() })
        .join()
        .expect("a thread");

    assert_ne!(here, context);
    assert_eq!(unsafe { *current_exception() }, 5);
    assert_eq!(elsewhere, 0);
}
