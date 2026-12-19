use std::io;

use crate::image::{Headers, SECTION_EXECUTE, SECTION_READ, SECTION_WRITE};

pub struct Mapping {
    base: *mut u8,
    len: usize,
}

unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}

impl Mapping {
    pub fn reserve(hint: u64, len: usize) -> io::Result<Self> {
        let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;

        let preferred = unsafe {
            libc::mmap(
                hint as *mut libc::c_void,
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                flags | libc::MAP_FIXED_NOREPLACE,
                -1,
                0,
            )
        };

        let base = match preferred {
            libc::MAP_FAILED => unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    flags,
                    -1,
                    0,
                )
            },

            base => base,
        };

        match base {
            libc::MAP_FAILED => Err(io::Error::last_os_error()),
            base => Ok(Self {
                base: base.cast(),
                len,
            }),
        }
    }

    pub fn base(&self) -> usize {
        self.base as usize
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.base, self.len) }
    }

    pub fn protect(&self, headers: &Headers) -> io::Result<()> {
        let page = page_size();

        self.set(0, headers.size_of_headers as usize, libc::PROT_READ, page)?;

        for section in &headers.sections {
            let span = section.virtual_size.max(section.raw_size) as usize;

            self.set(
                section.virtual_address as usize,
                span,
                protection(section.characteristics),
                page,
            )?;
        }

        Ok(())
    }

    fn set(&self, offset: usize, len: usize, prot: i32, page: usize) -> io::Result<()> {
        let start = offset & !(page - 1);
        let end = (offset + len).div_ceil(page) * page;
        let end = end.min(self.len);

        if end <= start {
            return Ok(());
        }

        let code = unsafe { libc::mprotect(self.base.add(start).cast(), end - start, prot) };

        match code {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.base.cast(), self.len);
        }
    }
}

pub fn page_size() -> usize {
    match unsafe { libc::sysconf(libc::_SC_PAGESIZE) } {
        size if size > 0 => size as usize,
        _ => 4096,
    }
}

fn protection(characteristics: u32) -> i32 {
    let mut prot = libc::PROT_NONE;

    if characteristics & SECTION_READ != 0 {
        prot |= libc::PROT_READ;
    }

    if characteristics & SECTION_WRITE != 0 {
        prot |= libc::PROT_WRITE;
    }

    if characteristics & SECTION_EXECUTE != 0 {
        prot |= libc::PROT_EXEC | libc::PROT_READ;
    }

    prot
}
