use std::{
    sync::{
        LazyLock,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use parking_lot::{RawMutex, RawThreadId, lock_api::RawReentrantMutex};
use parking_lot_core::{DEFAULT_PARK_TOKEN, DEFAULT_UNPARK_TOKEN, ParkResult};

use crate::teb;

type Recursive = RawReentrantMutex<RawMutex, RawThreadId>;
type Chore = unsafe extern "win64" fn(usize);

const SUCCEEDED: i32 = 0;
const TIMED_OUT: i32 = 2;
const WORK_HANDED_OUT: usize = 1;
const EXCEPTION_POINTER_BYTES: usize = 16;

#[repr(C)]
struct ThreadpoolChore {
    work: usize,
    callback: Option<Chore>,
    data: usize,
}

#[repr(C)]
struct Moment {
    seconds: i64,
    nanoseconds: i32,
}

fn sequence<'a>(condition: *mut u8) -> &'a AtomicU32 {
    unsafe { &*(condition as *const AtomicU32) }
}

fn mutex<'a>(at: *mut u8) -> &'a Recursive {
    unsafe { &*(at as *const Recursive) }
}

fn wait(condition: *mut u8, held: *mut u8, until: Option<std::time::Instant>) -> i32 {
    let sequence = sequence(condition);
    let observed = sequence.load(Ordering::Acquire);

    unsafe { mutex(held).unlock() };

    let result = unsafe {
        parking_lot_core::park(
            condition as usize,
            || sequence.load(Ordering::Acquire) == observed,
            || {},
            |_, _| {},
            DEFAULT_PARK_TOKEN,
            until,
        )
    };

    mutex(held).lock();

    match result {
        ParkResult::TimedOut => TIMED_OUT,
        _ => SUCCEEDED,
    }
}

unsafe extern "win64" fn cnd_init_in_situ(condition: *mut u8) {
    sequence(condition).store(0, Ordering::Release);
}

unsafe extern "win64" fn cnd_destroy_in_situ(_condition: *mut u8) {}

unsafe extern "win64" fn cnd_wait(condition: *mut u8, held: *mut u8) -> i32 {
    wait(condition, held, None)
}

unsafe extern "win64" fn cnd_timedwait(
    condition: *mut u8,
    held: *mut u8,
    until: *const Moment,
) -> i32 {
    let until = unsafe { &*until };
    let at = UNIX_EPOCH
        + Duration::from_secs(until.seconds.max(0) as u64)
        + Duration::from_nanos(until.nanoseconds.max(0) as u64);
    let left = at
        .duration_since(SystemTime::now())
        .unwrap_or(Duration::ZERO);

    wait(condition, held, Some(std::time::Instant::now() + left))
}

unsafe extern "win64" fn cnd_broadcast(condition: *mut u8) -> i32 {
    sequence(condition).fetch_add(1, Ordering::Release);

    unsafe { parking_lot_core::unpark_all(condition as usize, DEFAULT_UNPARK_TOKEN) };

    SUCCEEDED
}

unsafe extern "win64" fn mtx_current_owns(held: *mut u8) -> bool {
    mutex(held).is_owned_by_current_thread()
}

unsafe extern "win64" fn mtx_destroy_in_situ(_held: *mut u8) {}

unsafe extern "win64" fn exception_pointer_create(pointer: *mut u8) {
    unsafe { std::ptr::write_bytes(pointer, 0, EXCEPTION_POINTER_BYTES) };
}

unsafe extern "win64" fn exception_pointer_destroy(_pointer: *mut u8) {}

unsafe extern "win64" fn exception_pointer_copy(to: *mut u8, from: *const u8) {
    unsafe { std::ptr::copy(from, to, EXCEPTION_POINTER_BYTES) };
}

unsafe extern "win64" fn exception_pointer_current(pointer: *mut u8) {
    unsafe { exception_pointer_create(pointer) };
}

unsafe extern "win64" fn exception_pointer_is_set(pointer: *const usize) -> bool {
    unsafe { *pointer != 0 }
}

unsafe extern "win64" fn exception_pointer_rethrow(_pointer: *const u8) {
    tracing::error!("Windows code rethrew a stored exception; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn schedule_chore(chore: *mut ThreadpoolChore) -> i32 {
    let chore = unsafe { &mut *chore };
    let (Some(callback), data) = (chore.callback, chore.data) else {
        return 1;
    };

    chore.work = WORK_HANDED_OUT;

    let spawned = std::thread::Builder::new()
        .name("laurus-pe chore".to_owned())
        .spawn(move || match teb::enter() {
            Ok(()) => unsafe { callback(data) },
            Err(wrong) => tracing::error!(%wrong, "a chore of Windows code could not run"),
        });

    match spawned {
        Ok(_) => SUCCEEDED,
        Err(_) => 1,
    }
}

unsafe extern "win64" fn release_chore(chore: *mut ThreadpoolChore) {
    unsafe { (*chore).work = 0 };
}

#[repr(C)]
struct ContinuationContext {
    context: usize,
    runs_inline: bool,
}

unsafe extern "win64" fn continuation_context(this: *mut ContinuationContext) -> usize {
    unsafe {
        this.write(ContinuationContext {
            context: 0,
            runs_inline: false,
        })
    };

    this as usize
}

unsafe extern "win64" fn context_unchanged(_this: usize) {}

unsafe extern "win64" fn task_logged(_this: usize) {}

unsafe extern "win64" fn task_scheduled(_this: usize, _is_a_continuation: bool) {}

unsafe extern "win64" fn uncaught_exception() -> bool {
    false
}

unsafe extern "win64" fn platform_thread_id() -> i32 {
    teb::thread_id() as i32
}

unsafe extern "win64" fn unobserved_exception() {
    tracing::error!("a task of Windows code failed and nothing observed it; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn xtime_get_ticks() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();

    (since.as_nanos() / 100) as i64
}

const TICKS_A_SECOND: i64 = 1_000_000_000;

static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

unsafe extern "win64" fn query_perf_counter() -> i64 {
    i64::try_from(ORIGIN.elapsed().as_nanos()).unwrap_or(i64::MAX)
}

unsafe extern "win64" fn query_perf_frequency() -> i64 {
    TICKS_A_SECOND
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        ("_Cnd_init_in_situ", cnd_init_in_situ as *const () as usize),
        (
            "_Cnd_destroy_in_situ",
            cnd_destroy_in_situ as *const () as usize,
        ),
        ("_Cnd_wait", cnd_wait as *const () as usize),
        ("_Cnd_timedwait", cnd_timedwait as *const () as usize),
        ("_Cnd_broadcast", cnd_broadcast as *const () as usize),
        ("_Mtx_current_owns", mtx_current_owns as *const () as usize),
        (
            "_Mtx_destroy_in_situ",
            mtx_destroy_in_situ as *const () as usize,
        ),
        (
            "?__ExceptionPtrCreate@@YAXPEAX@Z",
            exception_pointer_create as *const () as usize,
        ),
        (
            "?__ExceptionPtrDestroy@@YAXPEAX@Z",
            exception_pointer_destroy as *const () as usize,
        ),
        (
            "?__ExceptionPtrCopy@@YAXPEAXPEBX@Z",
            exception_pointer_copy as *const () as usize,
        ),
        (
            "?__ExceptionPtrAssign@@YAXPEAXPEBX@Z",
            exception_pointer_copy as *const () as usize,
        ),
        (
            "?__ExceptionPtrCurrentException@@YAXPEAX@Z",
            exception_pointer_current as *const () as usize,
        ),
        (
            "?__ExceptionPtrToBool@@YA_NPEBX@Z",
            exception_pointer_is_set as *const () as usize,
        ),
        (
            "?__ExceptionPtrRethrow@@YAXPEBX@Z",
            exception_pointer_rethrow as *const () as usize,
        ),
        (
            "?_Schedule_chore@details@Concurrency@@YAHPEAU_Threadpool_chore@12@@Z",
            schedule_chore as *const () as usize,
        ),
        (
            "?_Release_chore@details@Concurrency@@YAXPEAU_Threadpool_chore@12@@Z",
            release_chore as *const () as usize,
        ),
        ("_Xtime_get_ticks", xtime_get_ticks as *const () as usize),
        (
            "_Query_perf_counter",
            query_perf_counter as *const () as usize,
        ),
        (
            "_Query_perf_frequency",
            query_perf_frequency as *const () as usize,
        ),
        (
            "??0task_continuation_context@Concurrency@@AEAA@XZ",
            continuation_context as *const () as usize,
        ),
        (
            "?_Capture@_ContextCallback@details@Concurrency@@AEAAXXZ",
            context_unchanged as *const () as usize,
        ),
        (
            "?_Reset@_ContextCallback@details@Concurrency@@AEAAXXZ",
            context_unchanged as *const () as usize,
        ),
        (
            "?_LogScheduleTask@_TaskEventLogger@details@Concurrency@@QEAAX_N@Z",
            task_scheduled as *const () as usize,
        ),
        (
            "?_LogCancelTask@_TaskEventLogger@details@Concurrency@@QEAAXXZ",
            task_logged as *const () as usize,
        ),
        (
            "?_LogTaskCompleted@_TaskEventLogger@details@Concurrency@@QEAAXXZ",
            task_logged as *const () as usize,
        ),
        (
            "?_LogTaskExecutionCompleted@_TaskEventLogger@details@Concurrency@@QEAAXXZ",
            task_logged as *const () as usize,
        ),
        (
            "?_LogWorkItemStarted@_TaskEventLogger@details@Concurrency@@QEAAXXZ",
            task_logged as *const () as usize,
        ),
        (
            "?_LogWorkItemCompleted@_TaskEventLogger@details@Concurrency@@QEAAXXZ",
            task_logged as *const () as usize,
        ),
        (
            "?uncaught_exception@std@@YA_NXZ",
            uncaught_exception as *const () as usize,
        ),
        (
            "?GetCurrentThreadId@platform@details@Concurrency@@YAJXZ",
            platform_thread_id as *const () as usize,
        ),
        (
            "?_ReportUnobservedException@details@Concurrency@@YAXXZ",
            unobserved_exception as *const () as usize,
        ),
    ]
}
