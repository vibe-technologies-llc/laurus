use std::{
    ffi::c_char,
    sync::{
        LazyLock,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use parking_lot::{RawMutex, lock_api::RawMutex as RawMutexApi};
use parking_lot_core::{DEFAULT_PARK_TOKEN, DEFAULT_UNPARK_TOKEN, ParkResult};

use super::{Group, narrow, to_windows, wide};
use crate::{module, teb};

const INFINITE: u32 = u32::MAX;

const ERROR_MOD_NOT_FOUND: u32 = 126;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_TIMEOUT: u32 = 1460;
const ERROR_NOT_SUPPORTED: u32 = 50;

const HEAP_ZERO_MEMORY: u32 = 8;
const PROCESS_HEAP: usize = 0x7ffd_1000_0000;
const PAGE_BYTES: u32 = 4096;
const GRANULE_BYTES: u32 = 65_536;
const LOWEST_ADDRESS: usize = 0x1_0000;
const HIGHEST_ADDRESS: usize = 0x7fff_fffe_ffff;
const RUNS_ON_X64: u16 = 9;
const KIND_OF_AN_X64: u32 = 8664;

const FORMAT_MESSAGE_ALLOCATE_BUFFER: u32 = 0x100;
const MODULE_FROM_ADDRESS: u32 = 4;

const FILETIME_UNIX_EPOCH: u64 = 116_444_736_000_000_000;

const PROCESS_PSEUDO_HANDLE: usize = usize::MAX;
const EXECUTABLE_HANDLE: usize = 0x7ffd_0000_0000;

fn origin() -> Instant {
    static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

    *ORIGIN
}

const _: () = assert!(size_of::<RawMutex>() <= 8);

type Marker = <RawMutex as RawMutexApi>::Guard;

const _: () = assert!(size_of::<Marker>() == 0);

fn srw<'a>(lock: *mut usize) -> &'a RawMutex {
    unsafe { &*(lock as *const RawMutex) }
}

fn acquire(lock: *mut usize) {
    let _ = srw(lock).lock();
}

unsafe fn release(lock: *mut usize) {
    let marker: Marker = unsafe { std::mem::zeroed() };

    unsafe { srw(lock).unlock(marker) };
}

unsafe extern "win64" fn acquire_srw_lock_exclusive(lock: *mut usize) {
    acquire(lock);
}

unsafe extern "win64" fn release_srw_lock_exclusive(lock: *mut usize) {
    unsafe { release(lock) };
}

unsafe extern "win64" fn try_acquire_srw_lock(lock: *mut usize) -> u8 {
    u8::from(srw(lock).try_lock().is_some())
}

unsafe extern "win64" fn sleep_condition_variable_srw(
    condition: *mut usize,
    lock: *mut usize,
    milliseconds: u32,
    _flags: u32,
) -> i32 {
    let sequence = unsafe { &*(condition as *const AtomicU32) };
    let observed = sequence.load(Ordering::Acquire);

    let timeout = (milliseconds != INFINITE)
        .then(|| Instant::now() + Duration::from_millis(milliseconds as u64));

    unsafe { release(lock) };

    let result = unsafe {
        parking_lot_core::park(
            condition as usize,
            || sequence.load(Ordering::Acquire) == observed,
            || {},
            |_, _| {},
            DEFAULT_PARK_TOKEN,
            timeout,
        )
    };

    acquire(lock);

    match result {
        ParkResult::TimedOut => {
            teb::set_last_error(ERROR_TIMEOUT);
            0
        }

        _ => 1,
    }
}

unsafe extern "win64" fn wake_all_condition_variable(condition: *mut usize) {
    let sequence = unsafe { &*(condition as *const AtomicU32) };

    sequence.fetch_add(1, Ordering::Release);

    unsafe { parking_lot_core::unpark_all(condition as usize, DEFAULT_UNPARK_TOKEN) };
}

unsafe extern "win64" fn get_current_process() -> usize {
    PROCESS_PSEUDO_HANDLE
}

unsafe extern "win64" fn get_current_process_id() -> u32 {
    std::process::id()
}

unsafe extern "win64" fn get_current_thread_id() -> u32 {
    teb::thread_id()
}

unsafe extern "win64" fn get_last_error() -> u32 {
    teb::last_error()
}

unsafe extern "win64" fn debug_break() {
    tracing::warn!("Windows code asked for a debugger break");
}

unsafe extern "win64" fn is_debugger_present() -> i32 {
    0
}

unsafe extern "win64" fn disable_thread_library_calls(_module: usize) -> i32 {
    1
}

unsafe extern "win64" fn format_message_a(
    flags: u32,
    _source: usize,
    id: u32,
    _language: u32,
    buffer: *mut c_char,
    size: u32,
    _arguments: usize,
) -> u32 {
    let text = format!("Windows error {id}\0");

    let target = match flags & FORMAT_MESSAGE_ALLOCATE_BUFFER {
        0 if (size as usize) < text.len() => {
            teb::set_last_error(ERROR_INSUFFICIENT_BUFFER);
            return 0;
        }

        0 => buffer,

        _ => {
            let allocated = unsafe { libc::malloc(text.len()) } as *mut c_char;

            unsafe { *(buffer as *mut *mut c_char) = allocated };

            allocated
        }
    };

    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr().cast(), target, text.len()) };

    (text.len() - 1) as u32
}

unsafe extern "win64" fn local_free(memory: *mut libc::c_void) -> usize {
    unsafe { libc::free(memory) };

    0
}

unsafe extern "win64" fn free_library(_module: usize) -> i32 {
    1
}

fn module_path(handle: usize) -> Option<String> {
    if handle == 0 || handle == EXECUTABLE_HANDLE {
        return std::env::current_exe().ok().map(|path| to_windows(&path));
    }

    if let Some(group) = Group::from_handle(handle) {
        return Some(format!("C:\\Windows\\System32\\{group:?}.dll").to_ascii_lowercase());
    }

    module::by_base(handle).map(|module| to_windows(&module.path))
}

fn copy_out<T: Copy>(text: &[T], buffer: *mut T, size: u32, nul: T) -> u32 {
    if size == 0 {
        teb::set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return 0;
    }

    let fits = text.len().min(size as usize - 1);

    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), buffer, fits);
        *buffer.add(fits) = nul;
    }

    if fits < text.len() {
        teb::set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return size;
    }

    fits as u32
}

unsafe extern "win64" fn get_module_file_name_a(module: usize, buffer: *mut u8, size: u32) -> u32 {
    match module_path(module) {
        Some(path) => copy_out(path.as_bytes(), buffer, size, 0),

        None => {
            teb::set_last_error(ERROR_MOD_NOT_FOUND);
            0
        }
    }
}

unsafe extern "win64" fn get_module_file_name_w(module: usize, buffer: *mut u16, size: u32) -> u32 {
    match module_path(module) {
        Some(path) => copy_out(&path.encode_utf16().collect::<Vec<_>>(), buffer, size, 0),

        None => {
            teb::set_last_error(ERROR_MOD_NOT_FOUND);
            0
        }
    }
}

fn handle_of(name: &str) -> usize {
    match Group::of(name) {
        Some(group) => group.handle(),
        None => module::by_name(name).map_or(0, |module| module.base),
    }
}

unsafe extern "win64" fn get_module_handle_a(name: *const c_char) -> usize {
    if name.is_null() {
        return EXECUTABLE_HANDLE;
    }

    match handle_of(&unsafe { narrow(name) }) {
        0 => {
            teb::set_last_error(ERROR_MOD_NOT_FOUND);
            0
        }

        handle => handle,
    }
}

unsafe extern "win64" fn get_module_handle_w(name: *const u16) -> usize {
    if name.is_null() {
        return EXECUTABLE_HANDLE;
    }

    match handle_of(&unsafe { wide(name) }) {
        0 => {
            teb::set_last_error(ERROR_MOD_NOT_FOUND);
            0
        }

        handle => handle,
    }
}

fn module_handle_ex(
    flags: u32,
    name: usize,
    handle: *mut usize,
    named: impl FnOnce() -> String,
) -> i32 {
    let found = match (flags & MODULE_FROM_ADDRESS, name == 0) {
        (_, true) => EXECUTABLE_HANDLE,
        (0, false) => handle_of(&named()),
        (_, false) => module::containing(name).map_or(0, |module| module.base),
    };

    unsafe { *handle = found };

    match found {
        0 => {
            teb::set_last_error(ERROR_MOD_NOT_FOUND);
            0
        }

        _ => 1,
    }
}

unsafe extern "win64" fn get_module_handle_ex_w(
    flags: u32,
    name: *const u16,
    handle: *mut usize,
) -> i32 {
    module_handle_ex(flags, name as usize, handle, || unsafe { wide(name) })
}

unsafe extern "win64" fn get_module_handle_ex_a(
    flags: u32,
    name: *const c_char,
    handle: *mut usize,
) -> i32 {
    module_handle_ex(flags, name as usize, handle, || unsafe { narrow(name) })
}

unsafe extern "win64" fn get_proc_address(module: usize, name: *const c_char) -> usize {
    if (name as usize) < 0x1_0000 {
        tracing::debug!(
            "GetProcAddress by ordinal {} is not served",
            name as *const () as usize
        );
        return 0;
    }

    let name = unsafe { narrow(name) };

    match module::proc_address(module, &name) {
        Some(address) => address,

        None => {
            tracing::debug!("GetProcAddress({module:#x}, {name}) found nothing");
            teb::set_last_error(127);
            0
        }
    }
}

fn load_library(name: &str) -> usize {
    if let Some(group) = Group::of(name) {
        return group.handle();
    }

    let _loading = module::loading();

    if let Some(module) = module::by_name(name) {
        return module.base;
    }

    let Some(path) = module::search(name) else {
        tracing::debug!("LoadLibrary({name}) found no such file");
        teb::set_last_error(ERROR_MOD_NOT_FOUND);
        return 0;
    };

    match module::load_requested(&path) {
        Ok(module) => module.base,

        Err(error) => {
            tracing::warn!("LoadLibrary({name}) failed: {error}");
            teb::set_last_error(ERROR_MOD_NOT_FOUND);
            0
        }
    }
}

unsafe extern "win64" fn load_library_a(name: *const c_char) -> usize {
    load_library(&unsafe { narrow(name) })
}

unsafe extern "win64" fn load_library_ex_a(
    name: *const c_char,
    _file: usize,
    _flags: u32,
) -> usize {
    load_library(&unsafe { narrow(name) })
}

unsafe extern "win64" fn load_library_ex_w(name: *const u16, _file: usize, _flags: u32) -> usize {
    load_library(&unsafe { wide(name) })
}

unsafe extern "win64" fn load_library_w(name: *const u16) -> usize {
    load_library(&unsafe { wide(name) })
}

unsafe extern "win64" fn get_process_heap() -> usize {
    PROCESS_HEAP
}

unsafe extern "win64" fn heap_alloc(_heap: usize, flags: u32, bytes: usize) -> *mut libc::c_void {
    match flags & HEAP_ZERO_MEMORY {
        0 => unsafe { libc::malloc(bytes.max(1)) },
        _ => unsafe { libc::calloc(1, bytes.max(1)) },
    }
}

unsafe extern "win64" fn heap_free(_heap: usize, _flags: u32, memory: *mut libc::c_void) -> i32 {
    unsafe { libc::free(memory) };

    1
}

#[repr(C)]
struct SystemInfo {
    architecture: u16,
    reserved: u16,
    page_bytes: u32,
    lowest: usize,
    highest: usize,
    processors_active: usize,
    processors: u32,
    kind: u32,
    granule_bytes: u32,
    level: u16,
    revision: u16,
}

const _: () = assert!(size_of::<SystemInfo>() == 48);

fn processors() -> u32 {
    std::thread::available_parallelism()
        .map_or(1, |count| u32::try_from(count.get()).unwrap_or(u32::MAX))
        .min(usize::BITS)
}

unsafe extern "win64" fn get_system_info(info: *mut SystemInfo) {
    let processors = processors();

    unsafe {
        info.write(SystemInfo {
            architecture: RUNS_ON_X64,
            reserved: 0,
            page_bytes: PAGE_BYTES,
            lowest: LOWEST_ADDRESS,
            highest: HIGHEST_ADDRESS,
            processors_active: usize::MAX >> (usize::BITS - processors),
            processors,
            kind: KIND_OF_AN_X64,
            granule_bytes: GRANULE_BYTES,
            level: 0,
            revision: 0,
        });
    }
}

unsafe extern "win64" fn not_supported() -> i32 {
    teb::set_last_error(ERROR_NOT_SUPPORTED);

    0
}

unsafe extern "win64" fn get_system_time_as_file_time(time: *mut u64) {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();

    unsafe { *time = FILETIME_UNIX_EPOCH + (since.as_nanos() / 100) as u64 };
}

unsafe extern "win64" fn get_tick_count_64() -> u64 {
    origin().elapsed().as_millis() as u64
}

unsafe extern "win64" fn query_performance_counter(counter: *mut i64) -> i32 {
    unsafe { *counter = (origin().elapsed().as_nanos() / 100) as i64 };

    1
}

unsafe extern "win64" fn initialize_slist_head(head: *mut u8) {
    unsafe { std::ptr::write_bytes(head, 0, 16) };
}

unsafe extern "win64" fn is_processor_feature_present(feature: u32) -> i32 {
    let present = match feature {
        6 | 10 => true,
        8 => true,
        13 => std::arch::is_x86_feature_detected!("sse3"),
        14 => std::arch::is_x86_feature_detected!("cmpxchg16b"),
        36 => std::arch::is_x86_feature_detected!("ssse3"),
        37 => std::arch::is_x86_feature_detected!("sse4.1"),
        38 => std::arch::is_x86_feature_detected!("sse4.2"),
        39 => std::arch::is_x86_feature_detected!("avx"),
        40 => std::arch::is_x86_feature_detected!("avx2"),
        41 => std::arch::is_x86_feature_detected!("avx512f"),
        _ => false,
    };

    present as i32
}

fn source<'a, T: Copy + PartialEq + Default>(text: *const T, len: i32) -> &'a [T] {
    let len = match len {
        -1 => {
            (0..)
                .take_while(|&i| unsafe { *text.add(i) } != T::default())
                .count()
                + 1
        }

        len => len.max(0) as usize,
    };

    unsafe { std::slice::from_raw_parts(text, len) }
}

fn deliver<T: Copy>(converted: &[T], buffer: *mut T, size: i32) -> i32 {
    if size == 0 {
        return converted.len() as i32;
    }

    if converted.len() > size as usize {
        teb::set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return 0;
    }

    unsafe { std::ptr::copy_nonoverlapping(converted.as_ptr(), buffer, converted.len()) };

    converted.len() as i32
}

unsafe extern "win64" fn multi_byte_to_wide_char(
    _code_page: u32,
    _flags: u32,
    text: *const u8,
    len: i32,
    buffer: *mut u16,
    size: i32,
) -> i32 {
    if text.is_null() {
        teb::set_last_error(ERROR_INVALID_PARAMETER);
        return 0;
    }

    let converted: Vec<u16> = String::from_utf8_lossy(source(text, len))
        .encode_utf16()
        .collect();

    deliver(&converted, buffer, size)
}

unsafe extern "win64" fn wide_char_to_multi_byte(
    _code_page: u32,
    _flags: u32,
    text: *const u16,
    len: i32,
    buffer: *mut u8,
    size: i32,
    _default: *const c_char,
    used_default: *mut i32,
) -> i32 {
    if text.is_null() {
        teb::set_last_error(ERROR_INVALID_PARAMETER);
        return 0;
    }

    if !used_default.is_null() {
        unsafe { *used_default = 0 };
    }

    let converted = String::from_utf16_lossy(source(text, len));

    deliver(converted.as_bytes(), buffer, size)
}

unsafe extern "win64" fn output_debug_string_a(text: *const c_char) {
    tracing::debug!("{}", unsafe { narrow(text) }.trim_end());
}

unsafe extern "win64" fn output_debug_string_w(text: *const u16) {
    tracing::debug!("{}", unsafe { wide(text) }.trim_end());
}

unsafe extern "win64" fn rtl_capture_context(_context: *mut u8) {}

unsafe extern "win64" fn rtl_lookup_function_entry(
    _pc: u64,
    base: *mut u64,
    _history: usize,
) -> usize {
    if !base.is_null() {
        unsafe { *base = 0 };
    }

    0
}

unsafe extern "win64" fn rtl_virtual_unwind() -> usize {
    0
}

unsafe extern "win64" fn set_unhandled_exception_filter(_filter: usize) -> usize {
    0
}

unsafe extern "win64" fn unhandled_exception_filter(_pointers: usize) -> i32 {
    1
}

unsafe extern "win64" fn terminate_process(_process: usize, code: u32) -> i32 {
    tracing::error!("Windows code terminated the process with code {code:#x}");

    std::process::abort()
}

unsafe extern "win64" fn are_file_apis_ansi() -> i32 {
    1
}

unsafe extern "win64" fn get_locale_info_ex(
    _locale: *const u16,
    _kind: u32,
    _data: *mut u16,
    _size: i32,
) -> i32 {
    teb::set_last_error(ERROR_INVALID_PARAMETER);

    0
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        (
            "AcquireSRWLockExclusive",
            acquire_srw_lock_exclusive as *const () as usize,
        ),
        (
            "ReleaseSRWLockExclusive",
            release_srw_lock_exclusive as *const () as usize,
        ),
        (
            "AcquireSRWLockShared",
            acquire_srw_lock_exclusive as *const () as usize,
        ),
        (
            "ReleaseSRWLockShared",
            release_srw_lock_exclusive as *const () as usize,
        ),
        (
            "TryAcquireSRWLockExclusive",
            try_acquire_srw_lock as *const () as usize,
        ),
        (
            "TryAcquireSRWLockShared",
            try_acquire_srw_lock as *const () as usize,
        ),
        ("LoadLibraryW", load_library_w as *const () as usize),
        ("GetProcessHeap", get_process_heap as *const () as usize),
        ("HeapAlloc", heap_alloc as *const () as usize),
        ("HeapFree", heap_free as *const () as usize),
        ("GetSystemInfo", get_system_info as *const () as usize),
        ("K32EnumProcessModules", not_supported as *const () as usize),
        (
            "K32GetModuleFileNameExW",
            not_supported as *const () as usize,
        ),
        (
            "SleepConditionVariableSRW",
            sleep_condition_variable_srw as *const () as usize,
        ),
        (
            "WakeAllConditionVariable",
            wake_all_condition_variable as *const () as usize,
        ),
        (
            "GetCurrentProcess",
            get_current_process as *const () as usize,
        ),
        (
            "GetCurrentProcessId",
            get_current_process_id as *const () as usize,
        ),
        (
            "GetCurrentThreadId",
            get_current_thread_id as *const () as usize,
        ),
        ("GetLastError", get_last_error as *const () as usize),
        ("DebugBreak", debug_break as *const () as usize),
        (
            "IsDebuggerPresent",
            is_debugger_present as *const () as usize,
        ),
        (
            "DisableThreadLibraryCalls",
            disable_thread_library_calls as *const () as usize,
        ),
        ("FormatMessageA", format_message_a as *const () as usize),
        ("LocalFree", local_free as *const () as usize),
        ("FreeLibrary", free_library as *const () as usize),
        (
            "GetModuleFileNameA",
            get_module_file_name_a as *const () as usize,
        ),
        (
            "GetModuleFileNameW",
            get_module_file_name_w as *const () as usize,
        ),
        (
            "GetModuleHandleA",
            get_module_handle_a as *const () as usize,
        ),
        (
            "GetModuleHandleW",
            get_module_handle_w as *const () as usize,
        ),
        (
            "GetModuleHandleExA",
            get_module_handle_ex_a as *const () as usize,
        ),
        (
            "GetModuleHandleExW",
            get_module_handle_ex_w as *const () as usize,
        ),
        ("GetProcAddress", get_proc_address as *const () as usize),
        ("LoadLibraryA", load_library_a as *const () as usize),
        ("LoadLibraryExA", load_library_ex_a as *const () as usize),
        ("LoadLibraryExW", load_library_ex_w as *const () as usize),
        (
            "GetSystemTimeAsFileTime",
            get_system_time_as_file_time as *const () as usize,
        ),
        ("GetTickCount64", get_tick_count_64 as *const () as usize),
        (
            "QueryPerformanceCounter",
            query_performance_counter as *const () as usize,
        ),
        (
            "InitializeSListHead",
            initialize_slist_head as *const () as usize,
        ),
        (
            "IsProcessorFeaturePresent",
            is_processor_feature_present as *const () as usize,
        ),
        (
            "MultiByteToWideChar",
            multi_byte_to_wide_char as *const () as usize,
        ),
        (
            "WideCharToMultiByte",
            wide_char_to_multi_byte as *const () as usize,
        ),
        (
            "OutputDebugStringA",
            output_debug_string_a as *const () as usize,
        ),
        (
            "OutputDebugStringW",
            output_debug_string_w as *const () as usize,
        ),
        (
            "RtlCaptureContext",
            rtl_capture_context as *const () as usize,
        ),
        (
            "RtlLookupFunctionEntry",
            rtl_lookup_function_entry as *const () as usize,
        ),
        ("RtlVirtualUnwind", rtl_virtual_unwind as *const () as usize),
        (
            "SetUnhandledExceptionFilter",
            set_unhandled_exception_filter as *const () as usize,
        ),
        (
            "UnhandledExceptionFilter",
            unhandled_exception_filter as *const () as usize,
        ),
        ("TerminateProcess", terminate_process as *const () as usize),
        ("AreFileApisANSI", are_file_apis_ansi as *const () as usize),
        ("GetLocaleInfoEx", get_locale_info_ex as *const () as usize),
    ]
}
