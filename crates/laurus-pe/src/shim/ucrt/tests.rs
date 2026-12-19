use std::ffi::CString;

use super::*;

fn unset_name() -> CString {
    CString::new(format!("HANS_PE_UNSET_{}", std::process::id())).expect("a name")
}

#[test]
fn an_unset_variable_empties_the_buffer_it_was_handed() {
    let name = unset_name();

    let mut buffer = [b'x' as c_char; 8];
    let mut required = 99usize;

    let answer = unsafe {
        getenv_s(
            &mut required,
            buffer.as_mut_ptr(),
            buffer.len(),
            name.as_ptr(),
        )
    };

    assert_eq!(answer, 0);
    assert_eq!(required, 0);
    assert_eq!(buffer[0], 0, "MSVC code read stale stack as the variable");
}

#[test]
fn a_buffer_too_small_for_the_value_is_emptied_and_refused() {
    let name = CString::new("PATH").expect("a name");

    let mut buffer = [b'x' as c_char; 1];
    let mut required = 0usize;

    let answer = unsafe {
        getenv_s(
            &mut required,
            buffer.as_mut_ptr(),
            buffer.len(),
            name.as_ptr(),
        )
    };

    assert_eq!(answer, ERANGE);
    assert!(required > 1);
    assert_eq!(buffer[0], 0);
}

#[test]
fn a_missing_count_out_pointer_is_refused_rather_than_written_through() {
    let name = unset_name();

    let mut buffer = [0 as c_char; 4];

    let answer = unsafe {
        getenv_s(
            std::ptr::null_mut(),
            buffer.as_mut_ptr(),
            buffer.len(),
            name.as_ptr(),
        )
    };

    assert_eq!(answer, EINVAL);
}

#[test]
fn a_truncating_copy_fills_what_fits_and_says_it_truncated() {
    let source = CString::new("fidelity").expect("a source");

    let mut target = [b'x' as c_char; 5];

    let answer = unsafe { strncpy_s(target.as_mut_ptr(), target.len(), source.as_ptr(), TRUNCATE) };

    assert_eq!(answer, STRUNCATE);

    let copied: Vec<u8> = target.iter().map(|&byte| byte as u8).collect();

    assert_eq!(copied, b"fide\0");
}

#[test]
fn a_copy_that_fits_is_whole_and_a_bounded_one_that_does_not_is_refused() {
    let source = CString::new("fx").expect("a source");

    let mut target = [b'x' as c_char; 4];

    let answer = unsafe { strncpy_s(target.as_mut_ptr(), target.len(), source.as_ptr(), 8) };

    assert_eq!(answer, 0);
    assert_eq!(
        target[..3].iter().map(|&b| b as u8).collect::<Vec<_>>(),
        b"fx\0"
    );

    let long = CString::new("fidelity").expect("a source");

    let answer = unsafe { strncpy_s(target.as_mut_ptr(), target.len(), long.as_ptr(), 8) };

    assert_eq!(answer, ERANGE);
    assert_eq!(target[0], 0);
}

static RAN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "win64" fn kept() -> i32 {
    RAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    0
}

unsafe extern "win64" fn unmapped() -> i32 {
    RAN.fetch_add(100, std::sync::atomic::Ordering::Relaxed);

    0
}

#[test]
fn an_image_that_failed_to_attach_leaves_no_exit_handler_or_table_behind() {
    let mut outside = [0usize; 3];
    let mut inside = [0usize; 3];

    let unmapped_at = unmapped as *const () as usize;
    let image = unmapped_at..unmapped_at + 1;

    unsafe {
        initialize_onexit_table(&mut outside);
        initialize_onexit_table(&mut inside);

        register_onexit_function(&mut outside, kept as *const () as usize);
        register_onexit_function(&mut outside, unmapped_at);
    }

    let inside_at = &mut inside as *mut [usize; 3] as usize;

    forget_exit_handlers(image);
    forget_exit_handlers(inside_at..inside_at + 1);

    assert!(!EXIT_TABLES.lock().contains_key(&inside_at));

    unsafe { execute_onexit_table(&mut outside) };

    assert_eq!(RAN.load(std::sync::atomic::Ordering::Relaxed), 1);
}
