use std::ffi::{CStr, CString};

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

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn a_whole_number_is_read_in_the_base_it_is_written_in() {
    assert_eq!(whole_number_in(&units("  -42x"), 10), (-42, 5));
    assert_eq!(whole_number_in(&units("0x1F"), 0), (31, 4));
    assert_eq!(whole_number_in(&units("017"), 0), (15, 3));
    assert_eq!(whole_number_in(&units("+9"), 0), (9, 2));
    assert_eq!(whole_number_in(&units("ff"), 16), (255, 2));
}

#[test]
fn what_is_no_number_reads_nothing_and_what_is_too_large_stops_at_the_bound() {
    assert_eq!(whole_number_in(&units("none"), 10), (0, 0));
    assert_eq!(whole_number_in(&units("-"), 10), (0, 0));
    assert_eq!(whole_number_in(&units("99999999999"), 10), (i32::MAX, 11));
    assert_eq!(whole_number_in(&units("-99999999999"), 10), (i32::MIN, 12));
}

#[test]
fn a_path_is_split_into_drive_folder_name_and_extension() {
    let split = |path: &str| {
        parts_of_a_path(path.as_bytes()).map(|part| String::from_utf8_lossy(part).into_owned())
    };

    assert_eq!(
        split("C:\\drivers\\store\\libxess.dll"),
        ["C:", "\\drivers\\store\\", "libxess", ".dll"]
    );
    assert_eq!(split("libxess"), ["", "", "libxess", ""]);
    assert_eq!(split("a.b/c"), ["", "a.b/", "c", ""]);
}

#[test]
fn a_secure_copy_or_join_refuses_what_would_not_fit_and_empties_the_room() {
    let mut room = [b'x' as c_char; 8];
    let lib = CString::new("lib").expect("text");
    let xess = CString::new("xess").expect("text");
    let long = CString::new("longer than eight").expect("text");

    assert_eq!(
        unsafe { strcpy_s(room.as_mut_ptr(), room.len(), lib.as_ptr()) },
        0
    );
    assert_eq!(
        unsafe { strcat_s(room.as_mut_ptr(), room.len(), xess.as_ptr()) },
        0
    );
    assert_eq!(
        unsafe { CStr::from_ptr(room.as_ptr()) }.to_bytes(),
        b"libxess"
    );
    assert_eq!(
        unsafe { strcat_s(room.as_mut_ptr(), room.len(), lib.as_ptr()) },
        ERANGE
    );
    assert_eq!(room[0], 0);
    assert_eq!(
        unsafe { strcpy_s(room.as_mut_ptr(), room.len(), long.as_ptr()) },
        ERANGE
    );
    assert_eq!(
        unsafe { strcpy_s(room.as_mut_ptr(), 0, lib.as_ptr()) },
        EINVAL
    );
}

#[test]
fn a_variable_is_duplicated_where_it_is_set_and_left_null_where_it_is_not() {
    let name = unset_name();
    let mut copied: *mut c_char = std::ptr::dangling_mut();
    let mut length = 99;

    assert_eq!(
        unsafe { dupenv_s(&raw mut copied, &raw mut length, name.as_ptr()) },
        0
    );
    assert!(copied.is_null());
    assert_eq!(length, 0);

    let path = CString::new("PATH").expect("a name");

    assert_eq!(
        unsafe { dupenv_s(&raw mut copied, &raw mut length, path.as_ptr()) },
        0
    );
    assert!(!copied.is_null());
    assert_eq!(length, unsafe { libc::strlen(copied) } + 1);

    unsafe { libc::free(copied.cast()) };
}

#[test]
fn a_square_root_is_taken_at_either_width() {
    assert_eq!(unsafe { sqrt(2.25) }, 1.5);
    assert_eq!(unsafe { sqrtf(6.25) }, 2.5);
}
