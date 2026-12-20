use thiserror::Error;

const DOS_MAGIC: u16 = 0x5a4d;
const PE_SIGNATURE: u32 = 0x0000_4550;
const MACHINE_AMD64: u16 = 0x8664;
const PE32_PLUS: u16 = 0x020b;

const DIRECTORY_COUNT: usize = 16;
const SECTION_HEADER_SIZE: usize = 40;
const IMPORT_SIZE: usize = 20;
const DELAYED_IMPORT_SIZE: usize = 32;

const RELOCATION_ABSOLUTE: u16 = 0;
const RELOCATION_DIR64: u16 = 10;

const ORDINAL_FLAG: u64 = 1 << 63;
const RESOURCE_SUBDIRECTORY: u32 = 1 << 31;

pub const MAX_IMAGE_BYTES: u32 = 512 << 20;

pub const MAX_TLS_ZERO_FILL: u32 = 16 << 20;
const VERSION_RESOURCE_TYPE: u32 = 16;

const MOST_IMPORTS: usize = 1 << 16;
const MOST_EXPORTS: usize = 1 << 16;
const LONGEST_NAME: usize = 1 << 12;

pub const SECTION_EXECUTE: u32 = 0x2000_0000;
pub const SECTION_READ: u32 = 0x4000_0000;
pub const SECTION_WRITE: u32 = 0x8000_0000;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("the image ends at {len} bytes, before the {needed} bytes read at {offset}")]
    TooShort {
        offset: usize,
        needed: usize,
        len: usize,
    },

    #[error("the file does not open with an MZ header")]
    NotMz,

    #[error("the file carries no PE signature")]
    NotPe,

    #[error("the image targets machine {0:#06x}, not x86-64")]
    Machine(u16),

    #[error("the optional header has magic {0:#06x}, not PE32+")]
    Magic(u16),

    #[error("relocation type {0} is not one an x86-64 image carries")]
    RelocationType(u16),

    #[error("the name at {0:#x} is not UTF-8")]
    Name(u32),

    #[error("the name at {0:#x} is longer than the {LONGEST_NAME} bytes a name may take")]
    NameTooLong(u32),

    #[error("the image imports more than the {MOST_IMPORTS} symbols it may")]
    TooManyImports,

    #[error("the image exports {0} names, past the {MOST_EXPORTS} it may")]
    TooManyExports(usize),

    #[error("{base:#x} + {offset:#x} runs past a 32-bit address")]
    RvaOverflow { base: u32, offset: usize },

    #[error(
        "the image names address {address:#x}, outside the {size:#x} bytes mapped at {base:#x}"
    )]
    OutsideImage {
        address: u64,
        base: u64,
        size: usize,
    },

    #[error(
        "the image asks for {0:#x} bytes, past the {MAX_IMAGE_BYTES:#x} a loaded image may take"
    )]
    ImageTooLarge(u32),

    #[error(
        "the TLS template asks for {0:#x} zeroed bytes, past the {MAX_TLS_ZERO_FILL:#x} allowed"
    )]
    TlsTooLarge(u32),

    #[error("export {name} names {rva:#x}, past the {size:#x}-byte image")]
    ExportPastImage { name: String, rva: u32, size: usize },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Directory {
    pub rva: u32,
    pub size: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryKind {
    Export = 0,
    Import = 1,
    Resource = 2,
    Relocation = 5,
    Tls = 9,
    DelayImport = 13,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub virtual_address: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub characteristics: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headers {
    pub image_base: u64,
    pub entry: u32,
    pub section_alignment: u32,
    pub size_of_image: u32,
    pub size_of_headers: u32,
    pub directories: [Directory; DIRECTORY_COUNT],
    pub sections: Vec<Section>,
}

impl Headers {
    pub fn directory(&self, kind: DirectoryKind) -> Option<Directory> {
        let directory = self.directories[kind as usize];

        match directory.rva {
            0 => None,
            _ => Some(directory),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Symbol {
    Name(String),
    Ordinal(u16),
}

impl std::fmt::Display for Symbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Symbol::Name(name) => f.write_str(name),
            Symbol::Ordinal(ordinal) => write!(f, "#{ordinal}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub slot: u32,
    pub symbol: Symbol,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedLibrary {
    pub name: String,
    pub imports: Vec<Import>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: String,
    pub rva: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tls {
    pub start: u64,
    pub end: u64,
    pub index: u64,
    pub callbacks: u64,
    pub zero_fill: u32,
}

pub fn read<const N: usize>(bytes: &[u8], offset: usize) -> Result<[u8; N], ImageError> {
    bytes
        .get(offset..offset.saturating_add(N))
        .and_then(|slice| slice.try_into().ok())
        .ok_or(ImageError::TooShort {
            offset,
            needed: N,
            len: bytes.len(),
        })
}

pub fn write<const N: usize>(
    bytes: &mut [u8],
    offset: usize,
    value: [u8; N],
) -> Result<(), ImageError> {
    let len = bytes.len();

    bytes
        .get_mut(offset..offset.saturating_add(N))
        .ok_or(ImageError::TooShort {
            offset,
            needed: N,
            len,
        })?
        .copy_from_slice(&value);

    Ok(())
}

pub fn rva_plus(base: u32, offset: usize) -> Result<u32, ImageError> {
    u32::try_from(offset)
        .ok()
        .and_then(|step| base.checked_add(step))
        .ok_or(ImageError::RvaOverflow { base, offset })
}

pub fn offset_of(address: u64, base: u64, size: usize) -> Result<usize, ImageError> {
    address
        .checked_sub(base)
        .and_then(|offset| usize::try_from(offset).ok())
        .filter(|&offset| offset < size)
        .ok_or(ImageError::OutsideImage {
            address,
            base,
            size,
        })
}

pub fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, ImageError> {
    read(bytes, offset).map(u16::from_le_bytes)
}

pub fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, ImageError> {
    read(bytes, offset).map(u32::from_le_bytes)
}

pub fn u64_at(bytes: &[u8], offset: usize) -> Result<u64, ImageError> {
    read(bytes, offset).map(u64::from_le_bytes)
}

pub fn c_string_at(bytes: &[u8], rva: u32) -> Result<String, ImageError> {
    let start = rva as usize;

    let tail = bytes.get(start..).ok_or(ImageError::TooShort {
        offset: start,
        needed: 1,
        len: bytes.len(),
    })?;

    let end = match tail.iter().take(LONGEST_NAME).position(|&byte| byte == 0) {
        Some(end) => end,
        None if tail.len() >= LONGEST_NAME => return Err(ImageError::NameTooLong(rva)),

        None => {
            return Err(ImageError::TooShort {
                offset: start,
                needed: tail.len() + 1,
                len: bytes.len(),
            });
        }
    };

    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|_| ImageError::Name(rva))
}

pub fn headers(bytes: &[u8]) -> Result<Headers, ImageError> {
    if u16_at(bytes, 0)? != DOS_MAGIC {
        return Err(ImageError::NotMz);
    }

    let pe = u32_at(bytes, 0x3c)? as usize;

    if u32_at(bytes, pe)? != PE_SIGNATURE {
        return Err(ImageError::NotPe);
    }

    let coff = pe + 4;
    let machine = u16_at(bytes, coff)?;

    if machine != MACHINE_AMD64 {
        return Err(ImageError::Machine(machine));
    }

    let section_count = u16_at(bytes, coff + 2)? as usize;
    let optional_size = u16_at(bytes, coff + 16)? as usize;

    let optional = coff + 20;
    let magic = u16_at(bytes, optional)?;

    if magic != PE32_PLUS {
        return Err(ImageError::Magic(magic));
    }

    let directory_count = (u32_at(bytes, optional + 108)? as usize).min(DIRECTORY_COUNT);

    let mut directories = [Directory::default(); DIRECTORY_COUNT];

    for (index, directory) in directories.iter_mut().enumerate().take(directory_count) {
        let at = optional + 112 + index * 8;

        *directory = Directory {
            rva: u32_at(bytes, at)?,
            size: u32_at(bytes, at + 4)?,
        };
    }

    let table = optional + optional_size;

    let sections = (0..section_count)
        .map(|index| {
            let at = table + index * SECTION_HEADER_SIZE;

            Ok(Section {
                virtual_size: u32_at(bytes, at + 8)?,
                virtual_address: u32_at(bytes, at + 12)?,
                raw_size: u32_at(bytes, at + 16)?,
                raw_offset: u32_at(bytes, at + 20)?,
                characteristics: u32_at(bytes, at + 36)?,
            })
        })
        .collect::<Result<Vec<_>, ImageError>>()?;

    Ok(Headers {
        image_base: u64_at(bytes, optional + 24)?,
        entry: u32_at(bytes, optional + 16)?,
        section_alignment: u32_at(bytes, optional + 32)?,
        size_of_image: bounded_image(u32_at(bytes, optional + 56)?)?,
        size_of_headers: u32_at(bytes, optional + 60)?,
        directories,
        sections,
    })
}

pub fn lay_out(bytes: &[u8], headers: &Headers, image: &mut [u8]) -> Result<(), ImageError> {
    let head = (headers.size_of_headers as usize)
        .min(bytes.len())
        .min(image.len());

    image[..head].copy_from_slice(&bytes[..head]);

    for section in &headers.sections {
        let raw = match section.virtual_size {
            0 => section.raw_size,
            size => section.raw_size.min(size),
        } as usize;
        let source = section.raw_offset as usize;
        let target = section.virtual_address as usize;

        let from = bytes
            .get(source..source + raw)
            .ok_or(ImageError::TooShort {
                offset: source,
                needed: raw,
                len: bytes.len(),
            })?;

        let available = image.len();
        let len = raw.min(available.saturating_sub(target));

        image
            .get_mut(target..target + len)
            .ok_or(ImageError::TooShort {
                offset: target,
                needed: len,
                len: available,
            })?
            .copy_from_slice(&from[..len]);
    }

    Ok(())
}

pub fn flatten(bytes: &[u8]) -> Result<(Headers, Vec<u8>), ImageError> {
    let headers = headers(bytes)?;
    let mut image = vec![0; headers.size_of_image as usize];

    lay_out(bytes, &headers, &mut image)?;

    Ok((headers, image))
}

pub fn relocate(image: &mut [u8], directory: Directory, delta: u64) -> Result<usize, ImageError> {
    let mut at = directory.rva as usize;

    let end = at + directory.size as usize;
    let mut applied = 0;

    while at + 8 <= end {
        let page = u32_at(image, at)? as usize;
        let block = u32_at(image, at + 4)? as usize;

        if block < 8 {
            break;
        }

        for entry in (at + 8..at + block).step_by(2) {
            let word = u16_at(image, entry)?;
            let kind = word >> 12;
            let offset = page + (word & 0x0fff) as usize;

            match kind {
                RELOCATION_ABSOLUTE => {}

                RELOCATION_DIR64 => {
                    let value = u64_at(image, offset)?.wrapping_add(delta);

                    write(image, offset, value.to_le_bytes())?;
                    applied += 1;
                }

                other => return Err(ImageError::RelocationType(other)),
            }
        }

        at += block;
    }

    Ok(applied)
}

pub fn imports(image: &[u8], directory: Directory) -> Result<Vec<ImportedLibrary>, ImageError> {
    let mut libraries = Vec::new();
    let mut left = MOST_IMPORTS;
    let mut at = directory.rva as usize;

    loop {
        let lookup = u32_at(image, at)?;
        let name = u32_at(image, at + 12)?;
        let slots = u32_at(image, at + 16)?;

        if name == 0 && slots == 0 {
            return Ok(libraries);
        }

        let table = match lookup {
            0 => slots,
            _ => lookup,
        };

        libraries.push(imported(image, name, table, slots, &mut left)?);
        at += IMPORT_SIZE;
    }
}

pub fn delay_imports(
    image: &[u8],
    directory: Directory,
) -> Result<Vec<ImportedLibrary>, ImageError> {
    let mut libraries = Vec::new();
    let mut left = MOST_IMPORTS;
    let mut at = directory.rva as usize;

    loop {
        let name = u32_at(image, at + 4)?;
        let slots = u32_at(image, at + 12)?;
        let table = u32_at(image, at + 16)?;

        if name == 0 {
            return Ok(libraries);
        }

        libraries.push(imported(image, name, table, slots, &mut left)?);
        at += DELAYED_IMPORT_SIZE;
    }
}

fn imported(
    image: &[u8],
    name: u32,
    table: u32,
    slots: u32,
    left: &mut usize,
) -> Result<ImportedLibrary, ImageError> {
    let mut imports = Vec::new();

    *left = left.checked_sub(1).ok_or(ImageError::TooManyImports)?;

    for index in 0.. {
        let thunk = u64_at(image, table as usize + index * 8)?;

        if thunk == 0 {
            break;
        }

        *left = left.checked_sub(1).ok_or(ImageError::TooManyImports)?;

        let symbol = match thunk & ORDINAL_FLAG {
            0 => Symbol::Name(c_string_at(image, rva_plus(thunk as u32, 2)?)?),
            _ => Symbol::Ordinal(thunk as u16),
        };

        imports.push(Import {
            slot: rva_plus(slots, index * 8)?,
            symbol,
        });
    }

    Ok(ImportedLibrary {
        name: c_string_at(image, name)?,
        imports,
    })
}

pub fn exports(image: &[u8], directory: Directory) -> Result<Vec<Export>, ImageError> {
    let at = directory.rva as usize;

    let names = u32_at(image, at + 24)? as usize;
    let functions = u32_at(image, at + 28)? as usize;
    let name_table = u32_at(image, at + 32)? as usize;
    let ordinal_table = u32_at(image, at + 36)? as usize;

    let forwarded = directory.rva..rva_plus(directory.rva, directory.size as usize)?;

    if names > MOST_EXPORTS {
        return Err(ImageError::TooManyExports(names));
    }

    let mut exports = Vec::with_capacity(names.min(image.len() / 4));

    for index in 0..names {
        let name = u32_at(image, name_table + index * 4)?;
        let ordinal = u16_at(image, ordinal_table + index * 2)? as usize;
        let rva = u32_at(image, functions + ordinal * 4)?;

        if forwarded.contains(&rva) {
            continue;
        }

        let name = c_string_at(image, name)?;

        if rva as usize >= image.len() {
            return Err(ImageError::ExportPastImage {
                name,
                rva,
                size: image.len(),
            });
        }

        exports.push(Export { name, rva });
    }

    Ok(exports)
}

pub fn tls(image: &[u8], directory: Directory) -> Result<Tls, ImageError> {
    let at = directory.rva as usize;

    Ok(Tls {
        start: u64_at(image, at)?,
        end: u64_at(image, at + 8)?,
        index: u64_at(image, at + 16)?,
        callbacks: u64_at(image, at + 24)?,
        zero_fill: bounded_zero_fill(u32_at(image, at + 32)?)?,
    })
}

pub fn tls_callbacks(image: &[u8], tls: &Tls, base: u64) -> Result<Vec<u64>, ImageError> {
    let mut callbacks = Vec::new();

    if tls.callbacks == 0 {
        return Ok(callbacks);
    }

    let mut at = offset_of(tls.callbacks, base, image.len())?;

    loop {
        let callback = u64_at(image, at)?;

        if callback == 0 {
            return Ok(callbacks);
        }

        offset_of(callback, base, image.len())?;

        callbacks.push(callback);
        at += 8;
    }
}

fn bounded_image(size: u32) -> Result<u32, ImageError> {
    match size <= MAX_IMAGE_BYTES {
        true => Ok(size),
        false => Err(ImageError::ImageTooLarge(size)),
    }
}

fn bounded_zero_fill(zero_fill: u32) -> Result<u32, ImageError> {
    match zero_fill <= MAX_TLS_ZERO_FILL {
        true => Ok(zero_fill),
        false => Err(ImageError::TlsTooLarge(zero_fill)),
    }
}

pub fn tls_index_slot(image: &[u8], tls: &Tls, base: u64) -> Result<Option<usize>, ImageError> {
    if tls.index == 0 {
        return Ok(None);
    }

    let at = offset_of(tls.index, base, image.len())?;

    read::<4>(image, at).map(|_| Some(at))
}

fn resource_child(image: &[u8], root: usize, at: usize, id: Option<u32>) -> Option<u32> {
    let named = u16_at(image, at + 12).ok()? as usize;
    let numbered = u16_at(image, at + 14).ok()? as usize;

    (0..named + numbered)
        .map(|index| at + 16 + index * 8)
        .find(|&entry| id.is_none_or(|id| u32_at(image, entry).ok() == Some(id)))
        .and_then(|entry| u32_at(image, entry + 4).ok())
        .and_then(|offset| (offset & !RESOURCE_SUBDIRECTORY).checked_add(root as u32))
}

pub fn version_resource(image: &[u8], directory: Directory) -> Option<&[u8]> {
    let root = directory.rva as usize;

    let kind = resource_child(image, root, root, Some(VERSION_RESOURCE_TYPE))?;
    let name = resource_child(image, root, kind as usize, None)?;
    let language = resource_child(image, root, name as usize, None)?;

    let entry = language as usize;
    let data = u32_at(image, entry).ok()? as usize;
    let size = u32_at(image, entry + 4).ok()? as usize;

    let block = image.get(data..data.checked_add(size)?)?;
    let length = u16_at(block, 0).ok()? as usize;

    block.get(..length)
}

#[cfg(test)]
pub mod tests;
