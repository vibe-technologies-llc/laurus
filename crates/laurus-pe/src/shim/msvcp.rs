use std::{
    ffi::c_char,
    sync::{
        LazyLock,
        atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering},
    },
};

use parking_lot::{RawMutex, RawThreadId, lock_api::RawReentrantMutex};

use super::narrow;

type Recursive = RawReentrantMutex<RawMutex, RawThreadId>;

const _: () = assert!(size_of::<Recursive>() <= 80);

const LOCK_KINDS: usize = 8;
const LOCINFO_KNOWN_BYTES: usize = 104;
const FACET_REFS: usize = 8;

static LOCKS: [Recursive; LOCK_KINDS] = [const { Recursive::INIT }; LOCK_KINDS];

static ID_COUNT: AtomicI32 = AtomicI32::new(0);
static NUMPUNCT_CHAR_ID: AtomicU64 = AtomicU64::new(0);
static NUMPUNCT_WIDE_ID: AtomicU64 = AtomicU64::new(0);

#[repr(C)]
struct Vtable {
    destroy: unsafe extern "win64" fn(usize, u32) -> usize,
    incref: unsafe extern "win64" fn(usize),
    decref: unsafe extern "win64" fn(usize) -> usize,
}

#[repr(C)]
struct Locimp {
    vtable: usize,
    refs: AtomicU32,
    facets: usize,
    facet_count: usize,
    category_mask: i32,
    parent: bool,
    name: usize,
    name_nul: u8,
}

#[repr(C)]
struct Lconv {
    narrow: [usize; 10],
    flags: [u8; 8],
    wide: [usize; 8],
}

#[repr(C)]
struct Cvtvec {
    page: u32,
    max_bytes: u32,
    c_locale: i32,
    lead_bytes: [u8; 32],
}

static VTABLE: Vtable = Vtable {
    destroy: facet_destroy,
    incref: facet_incref,
    decref: facet_decref,
};

static LOCIMP: LazyLock<Box<Locimp>> = LazyLock::new(|| {
    Box::new(Locimp {
        vtable: &raw const VTABLE as usize,
        refs: AtomicU32::new(1 << 30),
        facets: 0,
        facet_count: 0,
        category_mask: 0x3f,
        parent: false,
        name: c"C".as_ptr() as usize,
        name_nul: 0,
    })
});

static WIDE_DOT: [u16; 2] = [b'.' as u16, 0];
static WIDE_EMPTY: [u16; 1] = [0];

static LCONV: LazyLock<Box<Lconv>> = LazyLock::new(|| {
    let empty = c"".as_ptr() as usize;
    let wide_empty = WIDE_EMPTY.as_ptr() as usize;

    Box::new(Lconv {
        narrow: [
            c".".as_ptr() as usize,
            empty,
            empty,
            empty,
            empty,
            empty,
            empty,
            empty,
            empty,
            empty,
        ],
        flags: [u8::MAX; 8],
        wide: [
            WIDE_DOT.as_ptr() as usize,
            wide_empty,
            wide_empty,
            wide_empty,
            wide_empty,
            wide_empty,
            wide_empty,
            wide_empty,
        ],
    })
});

fn locimp() -> usize {
    &**LOCIMP as *const Locimp as usize
}

const LOCALE_BYTES: usize = size_of::<usize>();

fn facet_call<T>(facet: usize, pick: impl FnOnce(&Vtable) -> T) -> T {
    let table = unsafe { &**(facet as *const *const Vtable) };

    pick(table)
}

pub fn locale_made() -> usize {
    let locale = unsafe { libc::malloc(LOCALE_BYTES) } as usize;
    let imp = locimp();

    unsafe {
        facet_call(imp, |table| (table.incref)(imp));
        *(locale as *mut usize) = imp;
    }

    locale
}

pub fn locale_copy(from: usize, to: usize) {
    let imp = unsafe { *(from as *const usize) };

    if imp != 0 {
        unsafe { facet_call(imp, |table| (table.incref)(imp)) };
    }

    unsafe { *(to as *mut usize) = imp };
}

pub fn locale_drop(locale: usize) {
    if locale == 0 {
        return;
    }

    let imp = unsafe { *(locale as *const usize) };

    if imp != 0 {
        let gone = unsafe { facet_call(imp, |table| (table.decref)(imp)) };

        if gone != 0 {
            unsafe { facet_call(gone, |table| (table.destroy)(gone, 1)) };
        }
    }

    unsafe { libc::free(locale as *mut libc::c_void) };
}

unsafe extern "win64" fn facet_destroy(this: usize, _flags: u32) -> usize {
    this
}

unsafe extern "win64" fn facet_incref(this: usize) {
    let refs = unsafe { &*((this + FACET_REFS) as *const AtomicU32) };

    refs.fetch_add(1, Ordering::AcqRel);
}

unsafe extern "win64" fn facet_decref(this: usize) -> usize {
    let refs = unsafe { &*((this + FACET_REFS) as *const AtomicU32) };

    let _ = refs.try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
        (count > 1).then(|| count - 1)
    });

    0
}

unsafe extern "win64" fn facet_construct(this: usize, refs: usize) -> usize {
    unsafe {
        *(this as *mut usize) = &raw const VTABLE as usize;
        *((this + FACET_REFS) as *mut u32) = refs as u32;
    }

    this
}

unsafe extern "win64" fn facet_drop(_this: usize) {}

unsafe extern "win64" fn locinfo_construct(this: usize, _name: *const c_char) -> usize {
    unsafe { std::ptr::write_bytes(this as *mut u8, 0, LOCINFO_KNOWN_BYTES) };

    this
}

unsafe extern "win64" fn locinfo_drop(_this: usize) {}

unsafe extern "win64" fn locinfo_lconv(_this: usize) -> usize {
    &**LCONV as *const Lconv as usize
}

unsafe extern "win64" fn locinfo_true(_this: usize) -> *const c_char {
    c"true".as_ptr()
}

unsafe extern "win64" fn locinfo_false(_this: usize) -> *const c_char {
    c"false".as_ptr()
}

unsafe extern "win64" fn locinfo_cvt(_this: usize, out: *mut Cvtvec) -> *mut Cvtvec {
    unsafe {
        std::ptr::write(
            out,
            Cvtvec {
                page: 0,
                max_bytes: 1,
                c_locale: 1,
                lead_bytes: [0; 32],
            },
        )
    };

    out
}

unsafe extern "win64" fn locale_global() -> usize {
    locimp()
}

unsafe extern "win64" fn locale_init(_global: bool) -> usize {
    locimp()
}

unsafe extern "win64" fn mbrtowc(
    target: *mut u16,
    source: *const u8,
    len: usize,
    _state: usize,
    _cvt: usize,
) -> i32 {
    if source.is_null() {
        return 0;
    }

    if len == 0 {
        return -2;
    }

    let byte = unsafe { *source };

    if !target.is_null() {
        unsafe { *target = byte as u16 };
    }

    (byte != 0) as i32
}

unsafe extern "win64" fn lockit_construct(this: *mut i32, kind: i32) -> *mut i32 {
    let kind = (kind.max(0) as usize).min(LOCK_KINDS - 1);

    LOCKS[kind].lock();

    unsafe { *this = kind as i32 };

    this
}

unsafe extern "win64" fn lockit_drop(this: *mut i32) {
    let kind = unsafe { *this } as usize;

    unsafe { LOCKS[kind.min(LOCK_KINDS - 1)].unlock() };
}

unsafe extern "win64" fn mtx_init_in_situ(mutex: *mut u8, _flags: i32) {
    unsafe { std::ptr::write(mutex as *mut Recursive, Recursive::INIT) };
}

unsafe extern "win64" fn mtx_lock(mutex: *mut u8) -> i32 {
    unsafe { &*(mutex as *const Recursive) }.lock();

    0
}

unsafe extern "win64" fn mtx_unlock(mutex: *mut u8) -> i32 {
    unsafe { (*(mutex as *const Recursive)).unlock() };

    0
}

unsafe extern "win64" fn throw_cpp_error(code: i32) {
    tracing::error!("Windows code raised C++ error {code}; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn throw_bad_alloc() {
    tracing::error!("Windows code ran out of memory; the process stops");

    std::process::abort()
}

unsafe extern "win64" fn throw_length_error(message: *const c_char) {
    tracing::error!("Windows code raised length_error: {}", unsafe {
        narrow(message)
    });

    std::process::abort()
}

unsafe extern "win64" fn throw_out_of_range(message: *const c_char) {
    tracing::error!("Windows code raised out_of_range: {}", unsafe {
        narrow(message)
    });

    std::process::abort()
}

unsafe extern "win64" fn syserror_map(_code: i32) -> *const c_char {
    c"unknown error".as_ptr()
}

unsafe extern "win64" fn winerror_map(_code: i32) -> i32 {
    0
}

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        (
            "??0facet@locale@std@@IEAA@_K@Z",
            facet_construct as *const () as usize,
        ),
        (
            "??1facet@locale@std@@MEAA@XZ",
            facet_drop as *const () as usize,
        ),
        (
            "?_Incref@facet@locale@std@@UEAAXXZ",
            facet_incref as *const () as usize,
        ),
        (
            "?_Decref@facet@locale@std@@UEAAPEAV_Facet_base@3@XZ",
            facet_decref as *const () as usize,
        ),
        (
            "??0_Locinfo@std@@QEAA@PEBD@Z",
            locinfo_construct as *const () as usize,
        ),
        (
            "??1_Locinfo@std@@QEAA@XZ",
            locinfo_drop as *const () as usize,
        ),
        (
            "?_Getlconv@_Locinfo@std@@QEBAPEBUlconv@@XZ",
            locinfo_lconv as *const () as usize,
        ),
        (
            "?_Gettrue@_Locinfo@std@@QEBAPEBDXZ",
            locinfo_true as *const () as usize,
        ),
        (
            "?_Getfalse@_Locinfo@std@@QEBAPEBDXZ",
            locinfo_false as *const () as usize,
        ),
        (
            "?_Getcvt@_Locinfo@std@@QEBA?AU_Cvtvec@@XZ",
            locinfo_cvt as *const () as usize,
        ),
        (
            "?_Getgloballocale@locale@std@@CAPEAV_Locimp@12@XZ",
            locale_global as *const () as usize,
        ),
        (
            "?_Init@locale@std@@CAPEAV_Locimp@12@_N@Z",
            locale_init as *const () as usize,
        ),
        ("?_Id_cnt@id@locale@std@@0HA", ID_COUNT.as_ptr() as usize),
        (
            "?id@?$numpunct@D@std@@2V0locale@2@A",
            NUMPUNCT_CHAR_ID.as_ptr() as usize,
        ),
        (
            "?id@?$numpunct@_W@std@@2V0locale@2@A",
            NUMPUNCT_WIDE_ID.as_ptr() as usize,
        ),
        ("_Mbrtowc", mbrtowc as *const () as usize),
        (
            "??0_Lockit@std@@QEAA@H@Z",
            lockit_construct as *const () as usize,
        ),
        ("??1_Lockit@std@@QEAA@XZ", lockit_drop as *const () as usize),
        ("_Mtx_init_in_situ", mtx_init_in_situ as *const () as usize),
        ("_Mtx_lock", mtx_lock as *const () as usize),
        ("_Mtx_unlock", mtx_unlock as *const () as usize),
        (
            "?_Throw_Cpp_error@std@@YAXH@Z",
            throw_cpp_error as *const () as usize,
        ),
        (
            "?_Xbad_alloc@std@@YAXXZ",
            throw_bad_alloc as *const () as usize,
        ),
        (
            "?_Xlength_error@std@@YAXPEBD@Z",
            throw_length_error as *const () as usize,
        ),
        (
            "?_Xout_of_range@std@@YAXPEBD@Z",
            throw_out_of_range as *const () as usize,
        ),
        (
            "?_Syserror_map@std@@YAPEBDH@Z",
            syserror_map as *const () as usize,
        ),
        (
            "?_Winerror_map@std@@YAHH@Z",
            winerror_map as *const () as usize,
        ),
    ]
}
