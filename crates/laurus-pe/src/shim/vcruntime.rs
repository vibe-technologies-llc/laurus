use std::ffi::c_char;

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

    let what = match kind.contains("exception") {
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

unsafe extern "win64" fn unwinding_unsupported() -> i32 {
    tracing::error!("Windows code reached a structured exception handler; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn memcmp(left: *const u8, right: *const u8, len: usize) -> i32 {
    unsafe { libc::memcmp(left.cast(), right.cast(), len) }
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

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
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
            "__std_type_info_destroy_list",
            std_type_info_destroy_list as *const () as usize,
        ),
    ]
}
