use super::*;

const SOME_WINDOW: usize = 0x1000;

#[test]
fn there_is_no_window_to_find_and_none_to_measure() {
    let mut rect = Rect {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    let mut process = 9;

    teb::enter().expect("a thread ready for Windows code");

    let enumerated = unsafe { enum_windows(0, 0) };
    let measured = unsafe { get_client_rect(SOME_WINDOW, &mut rect) };
    let owned = unsafe { get_window_thread_process_id(SOME_WINDOW, &mut process) };

    assert_eq!(enumerated, 1);
    assert_eq!(measured, 0);
    assert_eq!(teb::last_error(), ERROR_INVALID_WINDOW_HANDLE);
    assert_eq!(owned, 0);
    assert_eq!(process, 0);
    assert_eq!(unsafe { is_window_visible(SOME_WINDOW) }, 0);
    assert_eq!(unsafe { monitor_from_window(SOME_WINDOW, 0) }, 0);
}

#[test]
fn a_rect_is_moved_by_its_offset_and_compared_whole() {
    let mut moved = Rect {
        left: 1,
        top: 2,
        right: 11,
        bottom: 22,
    };
    let expected = Rect {
        left: 4,
        top: -3,
        right: 14,
        bottom: 17,
    };

    let offset = unsafe { offset_rect(&mut moved, 3, -5) };

    assert_eq!(offset, 1);
    assert_eq!(unsafe { equal_rect(&moved, &expected) }, 1);
    assert_eq!(
        unsafe {
            equal_rect(
                &moved,
                &Rect {
                    left: 0,
                    ..expected
                },
            )
        },
        0
    );
    assert_eq!(unsafe { equal_rect(&moved, std::ptr::null()) }, 0);
}
