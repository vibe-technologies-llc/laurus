use std::{collections::HashMap, ffi::c_char, sync::LazyLock};

use parking_lot::Mutex;

use super::{narrow, printf, wide};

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

fn value_of(name: &str) -> Option<String> {
    std::env::var_os(name).map(|value| value.to_string_lossy().into_owned())
}

unsafe extern "win64" fn dupenv_s(
    buffer: *mut *mut c_char,
    length: *mut usize,
    name: *const c_char,
) -> i32 {
    if buffer.is_null() || name.is_null() {
        return EINVAL;
    }

    let value = value_of(&unsafe { narrow(name) });
    let copied = value.map_or(std::ptr::null_mut(), |value| {
        let bytes = value.len() + 1;
        let into = unsafe { libc::calloc(bytes, 1) }.cast::<c_char>();

        if !into.is_null() {
            unsafe { into.copy_from_nonoverlapping(value.as_ptr().cast(), value.len()) };
        }

        into
    });

    unsafe { buffer.write(copied) };

    if !length.is_null() {
        let bytes = match copied.is_null() {
            true => 0,
            false => unsafe { libc::strlen(copied) + 1 },
        };

        unsafe { length.write(bytes) };
    }

    0
}

unsafe extern "win64" fn wgetenv_s(
    required: *mut usize,
    buffer: *mut u16,
    room: usize,
    name: *const u16,
) -> i32 {
    if required.is_null() || name.is_null() || (buffer.is_null() && room != 0) {
        return EINVAL;
    }

    let value: Vec<u16> = value_of(&unsafe { wide(name) })
        .map(|value| value.encode_utf16().chain([0]).collect())
        .unwrap_or_default();

    unsafe { required.write(value.len()) };

    if buffer.is_null() {
        return 0;
    }

    unsafe { buffer.write(0) };

    if value.len() > room {
        return ERANGE;
    }

    unsafe { buffer.copy_from_nonoverlapping(value.as_ptr(), value.len()) };

    0
}

unsafe extern "win64" fn errno() -> *mut i32 {
    unsafe { libc::__errno_location() }
}

unsafe extern "win64" fn abort() -> ! {
    tracing::error!("Windows code called abort; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn invalid_parameter() -> ! {
    tracing::error!("Windows code passed an invalid parameter to the C runtime; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn crt_at_quick_exit(_handler: usize) -> i32 {
    0
}

unsafe extern "win64" fn atoi(text: *const c_char) -> i32 {
    unsafe { libc::atoi(text) }
}

unsafe extern "win64" fn atof(text: *const c_char) -> f64 {
    unsafe { libc::atof(text) }
}

const LONGEST_NUMBER: usize = 512;

unsafe extern "win64" fn wcstol(text: *const u16, end: *mut *const u16, base: i32) -> i32 {
    let units: Vec<u16> = (0..LONGEST_NUMBER)
        .map(|at| unsafe { text.add(at).read() })
        .take_while(|unit| *unit != 0)
        .collect();
    let (value, read) = whole_number_in(&units, base);

    if !end.is_null() {
        unsafe { end.write(text.add(read)) };
    }

    value
}

pub fn whole_number_in(units: &[u16], base: i32) -> (i32, usize) {
    let char_at = |at: usize| {
        units
            .get(at)
            .and_then(|unit| char::from_u32(u32::from(*unit)))
    };

    let mut at = 0;

    while char_at(at).is_some_and(char::is_whitespace) {
        at += 1;
    }

    let is_negative = char_at(at) == Some('-');

    if matches!(char_at(at), Some('-' | '+')) {
        at += 1;
    }

    let has_a_hex_prefix = char_at(at) == Some('0')
        && matches!(char_at(at + 1), Some('x' | 'X'))
        && char_at(at + 2).is_some_and(|letter| letter.is_ascii_hexdigit());
    let radix = match base {
        0 if has_a_hex_prefix => 16,
        0 if char_at(at) == Some('0') => 8,
        0 => 10,
        base => base.unsigned_abs(),
    };

    if radix == 16 && has_a_hex_prefix {
        at += 2;
    }

    let first = at;
    let mut value: i64 = 0;

    while let Some(digit) = char_at(at).and_then(|letter| letter.to_digit(radix)) {
        value = (value * i64::from(radix) + i64::from(digit)).min(i64::from(i32::MAX) + 1);
        at += 1;
    }

    if at == first {
        return (0, 0);
    }

    let value = if is_negative { -value } else { value };

    (
        value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        at,
    )
}

unsafe extern "win64" fn strcpy_s(into: *mut c_char, room: usize, from: *const c_char) -> i32 {
    unsafe { copied_after(into, room, 0, from) }
}

unsafe extern "win64" fn strcat_s(into: *mut c_char, room: usize, from: *const c_char) -> i32 {
    if into.is_null() {
        return EINVAL;
    }

    let already = unsafe { libc::strnlen(into, room) };

    unsafe { copied_after(into, room, already, from) }
}

unsafe fn copied_after(into: *mut c_char, room: usize, at: usize, from: *const c_char) -> i32 {
    if into.is_null() || room == 0 {
        return EINVAL;
    }

    if from.is_null() || at >= room {
        unsafe { into.write(0) };

        return EINVAL;
    }

    let length = unsafe { libc::strlen(from) };

    if at + length + 1 > room {
        unsafe { into.write(0) };

        return ERANGE;
    }

    unsafe { into.add(at).copy_from_nonoverlapping(from, length + 1) };

    0
}

unsafe extern "win64" fn getenv(name: *const c_char) -> *const c_char {
    unsafe { libc::getenv(name) }
}

unsafe extern "win64" fn lc_codepage() -> u32 {
    0
}

unsafe extern "win64" fn strcmp(left: *const c_char, right: *const c_char) -> i32 {
    unsafe { libc::strcmp(left, right) }
}

unsafe extern "win64" fn strncmp(left: *const c_char, right: *const c_char, count: usize) -> i32 {
    unsafe { libc::strncmp(left, right, count) }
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

unsafe extern "win64" fn stricmp(left: *const c_char, right: *const c_char) -> i32 {
    unsafe { libc::strcasecmp(left, right) }
}

fn parts_of_a_path(path: &[u8]) -> [&[u8]; 4] {
    let (drive, rest) = match path {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => path.split_at(2),
        _ => path.split_at(0),
    };

    let (folder, file) = match rest.iter().rposition(|&byte| byte == b'\\' || byte == b'/') {
        Some(at) => rest.split_at(at + 1),
        None => rest.split_at(0),
    };

    let (name, extension) = match file.iter().rposition(|&byte| byte == b'.') {
        Some(at) => file.split_at(at),
        None => file.split_at(file.len()),
    };

    [drive, folder, name, extension]
}

#[allow(clippy::too_many_arguments)]
unsafe extern "win64" fn splitpath_s(
    path: *const c_char,
    drive: *mut u8,
    drive_size: usize,
    folder: *mut u8,
    folder_size: usize,
    name: *mut u8,
    name_size: usize,
    extension: *mut u8,
    extension_size: usize,
) -> i32 {
    let targets = [
        (drive, drive_size),
        (folder, folder_size),
        (name, name_size),
        (extension, extension_size),
    ];

    if path.is_null() {
        return EINVAL;
    }

    let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_bytes();
    let parts = parts_of_a_path(path);

    let fits = targets
        .iter()
        .zip(parts)
        .all(|(&(target, size), part)| target.is_null() || part.len() < size);

    for (&(target, size), part) in targets.iter().zip(parts) {
        if target.is_null() || size == 0 {
            continue;
        }

        let copied = if fits { part.len() } else { 0 };

        unsafe {
            std::ptr::copy_nonoverlapping(part.as_ptr(), target, copied);
            *target.add(copied) = 0;
        }
    }

    match fits {
        true => 0,
        false => ERANGE,
    }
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

unsafe extern "win64" fn ceilf(value: f32) -> f32 {
    value.ceil()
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

unsafe extern "win64" fn sqrt(value: f64) -> f64 {
    value.sqrt()
}

unsafe extern "win64" fn sqrtf(value: f32) -> f32 {
    value.sqrt()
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
        ("getenv", getenv as *const () as usize),
        ("_dupenv_s", dupenv_s as *const () as usize),
        ("_wgetenv_s", wgetenv_s as *const () as usize),
        ("_errno", errno as *const () as usize),
        ("abort", abort as *const () as usize),
        ("terminate", abort as *const () as usize),
        (
            "_invalid_parameter_noinfo",
            invalid_parameter as *const () as usize,
        ),
        (
            "_invalid_parameter_noinfo_noreturn",
            invalid_parameter as *const () as usize,
        ),
        (
            "_crt_at_quick_exit",
            crt_at_quick_exit as *const () as usize,
        ),
        ("atoi", atoi as *const () as usize),
        ("atof", atof as *const () as usize),
        ("wcstol", wcstol as *const () as usize),
        ("strcpy_s", strcpy_s as *const () as usize),
        ("strcat_s", strcat_s as *const () as usize),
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
        ("strncmp", strncmp as *const () as usize),
        ("strlen", strlen as *const () as usize),
        ("strncpy_s", strncpy_s as *const () as usize),
        ("_stricmp", stricmp as *const () as usize),
        ("_splitpath_s", splitpath_s as *const () as usize),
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
        ("ceilf", ceilf as *const () as usize),
        ("floorf", floorf as *const () as usize),
        ("log2", log2 as *const () as usize),
        ("log2f", log2f as *const () as usize),
        ("powf", powf as *const () as usize),
        ("roundf", roundf as *const () as usize),
        ("sqrt", sqrt as *const () as usize),
        ("sqrtf", sqrtf as *const () as usize),
    ]
}

#[cfg(test)]
mod tests;
