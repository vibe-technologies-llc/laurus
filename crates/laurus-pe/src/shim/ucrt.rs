use std::{collections::HashMap, ffi::c_char, sync::LazyLock};

use parking_lot::Mutex;

use super::{narrow, printf};

const EINVAL: i32 = 22;
const ERANGE: i32 = 34;
const STRUNCATE: i32 = 80;

const TRUNCATE: usize = usize::MAX;

const FP_NORMAL: i16 = -1;
const FP_INFINITE: i16 = 1;
const FP_NAN: i16 = 2;
const FP_SUBNORMAL: i16 = -2;
const FP_ZERO: i16 = 0;

type Initializer = unsafe extern "win64" fn();
type CheckedInitializer = unsafe extern "win64" fn() -> i32;
type ExitHandler = unsafe extern "win64" fn() -> i32;

static EXIT_TABLES: LazyLock<Mutex<HashMap<usize, Vec<usize>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn forget_exit_handlers(image: std::ops::Range<usize>) {
    let mut tables = EXIT_TABLES.lock();

    tables.retain(|table, _| !image.contains(table));

    for handlers in tables.values_mut() {
        handlers.retain(|handler| !image.contains(handler));
    }
}

unsafe extern "win64" fn malloc(size: usize) -> *mut libc::c_void {
    unsafe { libc::malloc(size.max(1)) }
}

unsafe extern "win64" fn calloc(count: usize, size: usize) -> *mut libc::c_void {
    unsafe { libc::calloc(count.max(1), size.max(1)) }
}

unsafe extern "win64" fn free(memory: *mut libc::c_void) {
    unsafe { libc::free(memory) };
}

unsafe extern "win64" fn callnewh(_size: usize) -> i32 {
    0
}

unsafe extern "win64" fn initterm(start: *const usize, end: *const usize) {
    let mut at = start;

    while at < end {
        let entry = unsafe { *at };

        if entry != 0 {
            let initializer: Initializer = unsafe { std::mem::transmute(entry) };

            unsafe { initializer() };
        }

        at = unsafe { at.add(1) };
    }
}

unsafe extern "win64" fn initterm_e(start: *const usize, end: *const usize) -> i32 {
    let mut at = start;

    while at < end {
        let entry = unsafe { *at };

        if entry != 0 {
            let initializer: CheckedInitializer = unsafe { std::mem::transmute(entry) };

            match unsafe { initializer() } {
                0 => {}
                code => return code,
            }
        }

        at = unsafe { at.add(1) };
    }

    0
}

unsafe extern "win64" fn initialize_onexit_table(table: *mut [usize; 3]) -> i32 {
    unsafe { *table = [0; 3] };

    EXIT_TABLES.lock().insert(table as usize, Vec::new());

    0
}

unsafe extern "win64" fn register_onexit_function(table: *mut [usize; 3], handler: usize) -> i32 {
    EXIT_TABLES
        .lock()
        .entry(table as usize)
        .or_default()
        .push(handler);

    0
}

unsafe extern "win64" fn execute_onexit_table(table: *mut [usize; 3]) -> i32 {
    let handlers = EXIT_TABLES
        .lock()
        .remove(&(table as usize))
        .unwrap_or_default();

    for handler in handlers.into_iter().rev() {
        let handler: ExitHandler = unsafe { std::mem::transmute(handler) };

        unsafe { handler() };
    }

    0
}

unsafe extern "win64" fn crt_atexit(handler: usize) -> i32 {
    EXIT_TABLES.lock().entry(0).or_default().push(handler);

    0
}

unsafe extern "win64" fn cexit() {}

unsafe extern "win64" fn configure_narrow_argv(_mode: i32) -> i32 {
    0
}

unsafe extern "win64" fn initialize_narrow_environment() -> i32 {
    0
}

unsafe extern "win64" fn invoke_watson(
    _expression: usize,
    _function: usize,
    _file: usize,
    _line: u32,
    _reserved: usize,
) {
    tracing::error!("Windows code invoked Watson on an invalid parameter");

    std::process::abort()
}

unsafe extern "win64" fn seh_filter_dll(_code: u32, _pointers: usize) -> i32 {
    0
}

unsafe extern "win64" fn getenv_s(
    required: *mut usize,
    buffer: *mut c_char,
    size: usize,
    name: *const c_char,
) -> i32 {
    let value = std::env::var_os(unsafe { narrow(name) })
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();

    let needed = match value.is_empty() {
        true => 0,
        false => value.len() + 1,
    };

    if required.is_null() || (buffer.is_null() && size != 0) {
        return EINVAL;
    }

    unsafe { *required = needed };

    if buffer.is_null() {
        return 0;
    }

    unsafe { *buffer = 0 };

    if needed > size {
        return ERANGE;
    }

    unsafe {
        std::ptr::copy_nonoverlapping(value.as_ptr().cast(), buffer, value.len());
        *buffer.add(value.len()) = 0;
    }

    0
}

unsafe extern "win64" fn lc_codepage() -> u32 {
    0
}

unsafe extern "win64" fn strcmp(left: *const c_char, right: *const c_char) -> i32 {
    unsafe { libc::strcmp(left, right) }
}

unsafe extern "win64" fn strlen(text: *const c_char) -> usize {
    unsafe { libc::strlen(text) }
}

unsafe extern "win64" fn strncpy_s(
    target: *mut c_char,
    size: usize,
    source: *const c_char,
    count: usize,
) -> i32 {
    if target.is_null() || size == 0 {
        return EINVAL;
    }

    if source.is_null() {
        unsafe { *target = 0 };

        return EINVAL;
    }

    let len = unsafe { libc::strnlen(source, count) };

    let (copied, answer) = match (len < size, count == TRUNCATE) {
        (true, _) => (len, 0),
        (false, true) => (size - 1, STRUNCATE),
        (false, false) => (0, ERANGE),
    };

    unsafe {
        std::ptr::copy_nonoverlapping(source, target, copied);
        *target.add(copied) = 0;
    }

    answer
}

unsafe extern "win64" fn wcscpy_s(target: *mut u16, size: usize, source: *const u16) -> i32 {
    if target.is_null() || size == 0 {
        return EINVAL;
    }

    let len = (0..)
        .take_while(|&i| unsafe { *source.add(i) } != 0)
        .count();

    match len < size {
        true => {
            unsafe {
                std::ptr::copy_nonoverlapping(source, target, len);
                *target.add(len) = 0;
            }

            0
        }

        false => {
            unsafe { *target = 0 };

            ERANGE
        }
    }
}

fn classify_f64(value: f64) -> i16 {
    match value.classify() {
        std::num::FpCategory::Nan => FP_NAN,
        std::num::FpCategory::Infinite => FP_INFINITE,
        std::num::FpCategory::Zero => FP_ZERO,
        std::num::FpCategory::Subnormal => FP_SUBNORMAL,
        std::num::FpCategory::Normal => FP_NORMAL,
    }
}

unsafe extern "win64" fn dclass(value: f64) -> i16 {
    classify_f64(value)
}

unsafe extern "win64" fn fdclass(value: f32) -> i16 {
    classify_f64(value as f64)
}

unsafe extern "win64" fn dsign(value: f64) -> i32 {
    value.is_sign_negative() as i32
}

unsafe extern "win64" fn fdsign(value: f32) -> i32 {
    value.is_sign_negative() as i32
}

unsafe extern "win64" fn atanf(value: f32) -> f32 {
    value.atan()
}

unsafe extern "win64" fn cosf(value: f32) -> f32 {
    value.cos()
}

unsafe extern "win64" fn sinf(value: f32) -> f32 {
    value.sin()
}

unsafe extern "win64" fn tanf(value: f32) -> f32 {
    value.tan()
}

unsafe extern "win64" fn exp2f(value: f32) -> f32 {
    value.exp2()
}

unsafe extern "win64" fn floor(value: f64) -> f64 {
    value.floor()
}

unsafe extern "win64" fn floorf(value: f32) -> f32 {
    value.floor()
}

unsafe extern "win64" fn log2(value: f64) -> f64 {
    value.log2()
}

unsafe extern "win64" fn log2f(value: f32) -> f32 {
    value.log2()
}

unsafe extern "win64" fn powf(base: f32, exponent: f32) -> f32 {
    base.powf(exponent)
}

unsafe extern "win64" fn roundf(value: f32) -> f32 {
    value.round()
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        ("malloc", malloc as *const () as usize),
        ("calloc", calloc as *const () as usize),
        ("free", free as *const () as usize),
        ("_callnewh", callnewh as *const () as usize),
        ("_initterm", initterm as *const () as usize),
        ("_initterm_e", initterm_e as *const () as usize),
        (
            "_initialize_onexit_table",
            initialize_onexit_table as *const () as usize,
        ),
        (
            "_register_onexit_function",
            register_onexit_function as *const () as usize,
        ),
        (
            "_execute_onexit_table",
            execute_onexit_table as *const () as usize,
        ),
        ("_crt_atexit", crt_atexit as *const () as usize),
        ("_cexit", cexit as *const () as usize),
        (
            "_configure_narrow_argv",
            configure_narrow_argv as *const () as usize,
        ),
        (
            "_initialize_narrow_environment",
            initialize_narrow_environment as *const () as usize,
        ),
        ("_invoke_watson", invoke_watson as *const () as usize),
        ("_seh_filter_dll", seh_filter_dll as *const () as usize),
        ("getenv_s", getenv_s as *const () as usize),
        ("___lc_codepage_func", lc_codepage as *const () as usize),
        (
            "__stdio_common_vsprintf",
            printf::vsprintf as *const () as usize,
        ),
        (
            "__stdio_common_vswprintf",
            printf::vswprintf as *const () as usize,
        ),
        (
            "__stdio_common_vswprintf_s",
            printf::vswprintf_s as *const () as usize,
        ),
        ("strcmp", strcmp as *const () as usize),
        ("strlen", strlen as *const () as usize),
        ("strncpy_s", strncpy_s as *const () as usize),
        ("wcscpy_s", wcscpy_s as *const () as usize),
        ("_dclass", dclass as *const () as usize),
        ("_ldclass", dclass as *const () as usize),
        ("_fdclass", fdclass as *const () as usize),
        ("_dsign", dsign as *const () as usize),
        ("_ldsign", dsign as *const () as usize),
        ("_fdsign", fdsign as *const () as usize),
        ("atanf", atanf as *const () as usize),
        ("cosf", cosf as *const () as usize),
        ("sinf", sinf as *const () as usize),
        ("tanf", tanf as *const () as usize),
        ("exp2f", exp2f as *const () as usize),
        ("floor", floor as *const () as usize),
        ("floorf", floorf as *const () as usize),
        ("log2", log2 as *const () as usize),
        ("log2f", log2f as *const () as usize),
        ("powf", powf as *const () as usize),
        ("roundf", roundf as *const () as usize),
    ]
}

#[cfg(test)]
mod tests;
