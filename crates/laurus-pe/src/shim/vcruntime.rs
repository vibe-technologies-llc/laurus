use std::{cell::Cell, ffi::c_char};

use super::narrow;
use crate::module;

#[repr(C)]
struct ExceptionData {
    what: *const c_char,
    owned: bool,
}

fn thrown_type(object: usize, info: usize) -> String {
    let Some(module) = module::containing(info) else {
        return format!("an object at {object:#x}");
    };

    let read = |address: usize| unsafe { std::ptr::read_unaligned(address as *const i32) };

    let array = module.base + read(info + 12) as usize;
    let first = module.base + read(array + 4) as usize;
    let descriptor = module.base + read(first + 4) as usize;

    unsafe { narrow((descriptor + 16) as *const c_char) }
}

unsafe extern "win64" fn cxx_throw_exception(object: usize, info: usize) {
    let kind = match info {
        0 => "a rethrow".to_owned(),
        info => thrown_type(object, info),
    };

    let what = match kind.contains("exception") || kind.contains("error") {
        true => {
            let data = unsafe { &*((object + 8) as *const ExceptionData) };

            format!(": {}", unsafe { narrow(data.what) })
        }

        false => String::new(),
    };

    tracing::error!(
        "Windows code threw {kind}{what}; this loader carries no unwinder, so the process stops"
    );

    std::process::abort()
}

const HAS_MANY_BASES: u32 = 1;
const IS_HIDDEN: u32 = 1;
const IS_AMBIGUOUS: u32 = 2;
const NAME_OF_A_TYPE: usize = 16;

#[repr(C)]
struct ObjectLocator {
    signature: u32,
    offset: u32,
    displacement_offset: u32,
    type_descriptor: i32,
    hierarchy: i32,
    itself: i32,
}

#[repr(C)]
struct Hierarchy {
    signature: u32,
    attributes: u32,
    bases: u32,
    base_array: i32,
}

#[repr(C)]
struct Member {
    within: i32,
    table_at: i32,
    within_table: i32,
}

#[repr(C)]
struct BaseClass {
    type_descriptor: i32,
    contained: u32,
    member: Member,
    attributes: u32,
    hierarchy: i32,
}

fn read_unaligned<T>(address: usize) -> T {
    unsafe { std::ptr::read_unaligned(address as *const T) }
}

fn is_same_type(one: usize, other: usize) -> bool {
    one == other
        || unsafe {
            libc::strcmp(
                (one + NAME_OF_A_TYPE) as *const c_char,
                (other + NAME_OF_A_TYPE) as *const c_char,
            ) == 0
        }
}

fn offset_of_a_member(object: usize, member: &Member) -> isize {
    let mut offset = 0;

    if member.table_at >= 0 {
        offset = member.table_at as isize;

        let table: usize = read_unaligned(object.wrapping_add_signed(offset));
        let shift: i32 = read_unaligned(table.wrapping_add_signed(member.within_table as isize));

        offset += shift as isize;
    }

    offset + member.within as isize
}

unsafe extern "win64" fn rt_dynamic_cast(
    object: usize,
    _table_shift: i32,
    _from: usize,
    to: usize,
    is_a_reference: i32,
) -> usize {
    if object == 0 {
        return 0;
    }

    let table: usize = read_unaligned(object);
    let locator_at: usize = read_unaligned(table - size_of::<usize>());
    let locator: ObjectLocator = read_unaligned(locator_at);

    let image = locator_at.wrapping_add_signed(-(locator.itself as isize));

    let mut whole = object - locator.offset as usize;

    if locator.displacement_offset != 0 {
        let shift: i32 = read_unaligned(object - locator.displacement_offset as usize);

        whole = whole.wrapping_add_signed(-(shift as isize));
    }

    let hierarchy: Hierarchy =
        read_unaligned(image.wrapping_add_signed(locator.hierarchy as isize));
    let bases = image.wrapping_add_signed(hierarchy.base_array as isize);
    let forbidden = match hierarchy.attributes & HAS_MANY_BASES {
        0 => IS_HIDDEN,
        _ => IS_HIDDEN | IS_AMBIGUOUS,
    };

    let found = (0..hierarchy.bases as usize)
        .map(|at| {
            let rva: i32 = read_unaligned(bases + at * size_of::<i32>());

            read_unaligned::<BaseClass>(image.wrapping_add_signed(rva as isize))
        })
        .find(|base| {
            base.attributes & forbidden == 0
                && is_same_type(image.wrapping_add_signed(base.type_descriptor as isize), to)
        });

    match found {
        Some(base) => whole.wrapping_add_signed(offset_of_a_member(whole, &base.member)),

        None if is_a_reference != 0 => {
            tracing::error!("Windows code failed a dynamic_cast of a reference; the process stops");

            std::process::abort()
        }

        None => 0,
    }
}

unsafe extern "win64" fn type_info_compare(one: usize, other: usize) -> i32 {
    if one == other {
        return 0;
    }

    unsafe {
        libc::strcmp(
            (one + NAME_OF_A_TYPE + 1) as *const c_char,
            (other + NAME_OF_A_TYPE + 1) as *const c_char,
        )
    }
}

unsafe extern "win64" fn unwinding_unsupported() -> i32 {
    tracing::error!("Windows code reached a structured exception handler; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn memcmp(left: *const u8, right: *const u8, len: usize) -> i32 {
    unsafe { libc::memcmp(left.cast(), right.cast(), len) }
}

unsafe extern "win64" fn memchr(within: *const u8, value: i32, len: usize) -> *const u8 {
    unsafe { libc::memchr(within.cast(), value, len) }.cast()
}

unsafe extern "win64" fn strchr(within: *const c_char, value: i32) -> *const c_char {
    unsafe { libc::strchr(within, value) }
}

fn wide_len(text: *const u16) -> usize {
    (0..)
        .take_while(|&at| unsafe { *text.add(at) } != 0)
        .count()
}

unsafe extern "win64" fn wcschr(within: *const u16, value: u16) -> *const u16 {
    let len = wide_len(within);

    (0..=len)
        .find(|&at| unsafe { *within.add(at) } == value)
        .map_or(std::ptr::null(), |at| unsafe { within.add(at) })
}

unsafe extern "win64" fn wcsrchr(within: *const u16, value: u16) -> *const u16 {
    let len = wide_len(within);

    (0..=len)
        .rev()
        .find(|&at| unsafe { *within.add(at) } == value)
        .map_or(std::ptr::null(), |at| unsafe { within.add(at) })
}

unsafe extern "win64" fn wcsstr(within: *const u16, wanted: *const u16) -> *const u16 {
    let haystack = unsafe { std::slice::from_raw_parts(within, wide_len(within)) };
    let needle = unsafe { std::slice::from_raw_parts(wanted, wide_len(wanted)) };

    if needle.is_empty() {
        return within;
    }

    haystack
        .windows(needle.len())
        .position(|window| window == needle)
        .map_or(std::ptr::null(), |at| unsafe { within.add(at) })
}

unsafe extern "win64" fn memcpy(target: *mut u8, source: *const u8, len: usize) -> *mut u8 {
    unsafe { std::ptr::copy(source, target, len) };

    target
}

unsafe extern "win64" fn memmove(target: *mut u8, source: *const u8, len: usize) -> *mut u8 {
    unsafe { std::ptr::copy(source, target, len) };

    target
}

unsafe extern "win64" fn memset(target: *mut u8, value: i32, len: usize) -> *mut u8 {
    unsafe { std::ptr::write_bytes(target, value as u8, len) };

    target
}

unsafe extern "win64" fn purecall() -> i32 {
    tracing::error!("Windows code called a pure virtual function");

    std::process::abort()
}

unsafe extern "win64" fn std_exception_copy(from: *const ExceptionData, to: *mut ExceptionData) {
    let from = unsafe { &*from };

    let (what, owned) = match (from.owned, from.what.is_null()) {
        (true, false) => (unsafe { libc::strdup(from.what) } as *const c_char, true),
        _ => (from.what, false),
    };

    unsafe { std::ptr::write(to, ExceptionData { what, owned }) };
}

unsafe extern "win64" fn std_exception_destroy(data: *mut ExceptionData) {
    let data = unsafe { &mut *data };

    if data.owned {
        unsafe { libc::free(data.what as *mut libc::c_void) };
    }

    data.what = std::ptr::null();
    data.owned = false;
}

unsafe extern "win64" fn std_terminate() {
    tracing::error!("Windows code called std::terminate");

    std::process::abort()
}

unsafe extern "win64" fn std_type_info_destroy_list(_list: usize) {}

thread_local! {
    static CURRENT_EXCEPTION: Cell<usize> = const { Cell::new(0) };
    static CURRENT_EXCEPTION_CONTEXT: Cell<usize> = const { Cell::new(0) };
}

unsafe extern "win64" fn current_exception() -> *mut usize {
    CURRENT_EXCEPTION.with(Cell::as_ptr)
}

unsafe extern "win64" fn current_exception_context() -> *mut usize {
    CURRENT_EXCEPTION_CONTEXT.with(Cell::as_ptr)
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        (
            "__std_type_info_compare",
            type_info_compare as *const () as usize,
        ),
        (
            "_CxxThrowException",
            cxx_throw_exception as *const () as usize,
        ),
        (
            "__C_specific_handler",
            unwinding_unsupported as *const () as usize,
        ),
        (
            "__CxxFrameHandler4",
            unwinding_unsupported as *const () as usize,
        ),
        ("__RTDynamicCast", rt_dynamic_cast as *const () as usize),
        ("memchr", memchr as *const () as usize),
        ("strchr", strchr as *const () as usize),
        ("wcschr", wcschr as *const () as usize),
        ("wcsrchr", wcsrchr as *const () as usize),
        ("wcsstr", wcsstr as *const () as usize),
        ("memcmp", memcmp as *const () as usize),
        ("memcpy", memcpy as *const () as usize),
        ("memmove", memmove as *const () as usize),
        ("memset", memset as *const () as usize),
        ("_purecall", purecall as *const () as usize),
        (
            "__std_exception_copy",
            std_exception_copy as *const () as usize,
        ),
        (
            "__std_exception_destroy",
            std_exception_destroy as *const () as usize,
        ),
        ("__std_terminate", std_terminate as *const () as usize),
        (
            "__current_exception",
            current_exception as *const () as usize,
        ),
        (
            "__current_exception_context",
            current_exception_context as *const () as usize,
        ),
        (
            "__std_type_info_destroy_list",
            std_type_info_destroy_list as *const () as usize,
        ),
    ]
}

#[cfg(test)]
mod tests;
