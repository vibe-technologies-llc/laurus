use std::{cell::RefCell, io, sync::OnceLock};

use parking_lot::Mutex;

const TEB_SIZE: usize = 0x2000;
const PEB_SIZE: usize = 0x1000;
const TLS_SLOTS: usize = 64;

const STACK_BASE: usize = 0x08;
const STACK_LIMIT: usize = 0x10;
const SELF_POINTER: usize = 0x30;
const PROCESS_ID: usize = 0x40;
const THREAD_ID: usize = 0x48;
const TLS_POINTER: usize = 0x58;
const PEB_POINTER: usize = 0x60;
const LAST_ERROR: usize = 0x68;

const ARCH_SET_GS: libc::c_int = 0x1001;

pub const TLS_PROCESS_ATTACH: u32 = 1;
pub const TLS_THREAD_ATTACH: u32 = 2;

pub type TlsCallback = unsafe extern "win64" fn(usize, u32, usize);

#[derive(Debug, thiserror::Error)]
pub enum ThreadError {
    #[error("pointing a thread at its environment block failed")]
    GsBase {
        #[source]
        source: io::Error,
    },

    #[error("every one of the {TLS_SLOTS} thread-local storage slots is taken")]
    SlotsExhausted,
}

struct Template {
    data: Vec<u8>,
    zero_fill: usize,
    module: usize,
    callbacks: Vec<usize>,
}

static TEMPLATES: Mutex<Vec<Template>> = Mutex::new(Vec::new());

#[repr(C, align(16))]
struct Block([u8; TEB_SIZE]);

struct ThreadBlock {
    teb: Box<Block>,
    slots: Box<[usize; TLS_SLOTS]>,
    filled: usize,
    storage: Vec<Box<[u8]>>,
}

thread_local! {
    static THREAD: RefCell<Option<ThreadBlock>> = const { RefCell::new(None) };
}

fn peb() -> usize {
    static PEB: OnceLock<usize> = OnceLock::new();

    *PEB.get_or_init(|| Box::leak(vec![0u8; PEB_SIZE].into_boxed_slice()).as_mut_ptr() as usize)
}

fn write(teb: &mut Block, offset: usize, value: usize) {
    teb.0[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn stack_bounds() -> (usize, usize) {
    let mut attr = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();

    unsafe {
        if libc::pthread_getattr_np(libc::pthread_self(), attr.as_mut_ptr()) != 0 {
            return (usize::MAX, 0);
        }

        let mut low: *mut libc::c_void = std::ptr::null_mut();
        let mut size: libc::size_t = 0;

        libc::pthread_attr_getstack(attr.as_ptr(), &mut low, &mut size);
        libc::pthread_attr_destroy(attr.as_mut_ptr());

        (low as usize + size, low as usize)
    }
}

fn build() -> Result<ThreadBlock, ThreadError> {
    let mut teb = Box::new(Block([0; TEB_SIZE]));
    let slots = Box::new([0usize; TLS_SLOTS]);

    let (base, limit) = stack_bounds();
    let address = teb.0.as_ptr() as usize;

    write(&mut teb, STACK_BASE, base);
    write(&mut teb, STACK_LIMIT, limit);
    write(&mut teb, SELF_POINTER, address);
    write(&mut teb, PROCESS_ID, std::process::id() as usize);
    write(&mut teb, THREAD_ID, thread_id() as usize);
    write(&mut teb, TLS_POINTER, slots.as_ptr() as usize);
    write(&mut teb, PEB_POINTER, peb());

    let code = unsafe { libc::syscall(libc::SYS_arch_prctl, ARCH_SET_GS, address) };

    if code != 0 {
        return Err(ThreadError::GsBase {
            source: io::Error::last_os_error(),
        });
    }

    Ok(ThreadBlock {
        teb,
        slots,
        filled: 0,
        storage: Vec::new(),
    })
}

pub fn thread_id() -> u32 {
    unsafe { libc::gettid() as u32 }
}

fn fill(block: &mut ThreadBlock, templates: &[Template]) -> Vec<(usize, Vec<usize>)> {
    let mut filled = Vec::new();

    for (index, template) in templates.iter().enumerate().skip(block.filled) {
        let mut storage = vec![0u8; template.data.len() + template.zero_fill].into_boxed_slice();

        storage[..template.data.len()].copy_from_slice(&template.data);
        block.slots[index] = storage.as_mut_ptr() as usize;
        block.storage.push(storage);

        filled.push((template.module, template.callbacks.clone()));
    }

    block.filled = templates.len();

    filled
}

fn with_block<T>(work: impl FnOnce(&mut ThreadBlock) -> T) -> Result<T, ThreadError> {
    THREAD.with(|thread| {
        let mut thread = thread.borrow_mut();

        let block = match thread.as_mut() {
            Some(block) => block,
            None => thread.insert(build()?),
        };

        Ok(work(block))
    })
}

pub fn enter() -> Result<(), ThreadError> {
    let attached = with_block(|block| fill(block, &TEMPLATES.lock()))?;

    for (module, callbacks) in attached {
        run_callbacks(module, &callbacks, TLS_THREAD_ATTACH);
    }

    Ok(())
}

pub fn register(
    data: Vec<u8>,
    zero_fill: usize,
    module: usize,
    callbacks: Vec<usize>,
) -> Result<u32, ThreadError> {
    let mut templates = TEMPLATES.lock();

    if templates.len() == TLS_SLOTS {
        return Err(ThreadError::SlotsExhausted);
    }

    templates.push(Template {
        data,
        zero_fill,
        module,
        callbacks,
    });

    let index = (templates.len() - 1) as u32;

    with_block(|block| fill(block, &templates))?;

    Ok(index)
}

pub fn retire(module: usize) {
    for template in TEMPLATES
        .lock()
        .iter_mut()
        .filter(|template| template.module == module)
    {
        *template = Template {
            data: Vec::new(),
            zero_fill: 0,
            module: 0,
            callbacks: Vec::new(),
        };
    }
}

pub fn run_callbacks(module: usize, callbacks: &[usize], reason: u32) {
    for &callback in callbacks {
        let callback: TlsCallback = unsafe { std::mem::transmute(callback) };

        unsafe { callback(module, reason, 0) };
    }
}

pub fn last_error() -> u32 {
    THREAD.with(|thread| {
        thread.borrow().as_ref().map_or(0, |block| {
            u32::from_le_bytes(
                block.teb.0[LAST_ERROR..LAST_ERROR + 4]
                    .try_into()
                    .expect("four bytes"),
            )
        })
    })
}

pub fn set_last_error(code: u32) {
    THREAD.with(|thread| {
        if let Some(block) = thread.borrow_mut().as_mut() {
            block.teb.0[LAST_ERROR..LAST_ERROR + 4].copy_from_slice(&code.to_le_bytes());
        }
    });
}
