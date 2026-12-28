//! `new \ResourceBundle($locale, $bundleName)` (PHP intl on ICU) as the
//! ICU loaders use it: a bundle's `.res` file found in a directory or in
//! an ICU common data package (`$bundleName.dat`), and its items as
//! `foreach` gives them.
//!
//! The locale is found as ICU finds it with fallback on: the locale, its
//! parents (the last `_` part dropped), then the default locale and its
//! parents, then `root`; the first bundle that exists is read, without
//! its parents' items (`ResourceBundle` iterates only its own). A
//! `%%Parent` entry is not followed.
//!
//! The binary format is ICU's `ResB` (formats 1 to 3: tables with 16 and
//! 32-bit keys, `Table16` and `Array16` of 16-bit strings, strings, binary
//! data, integers and integer vectors) and the `CmnD` package format
//! (a table of contents of item names and offsets), both little-endian
//! with ASCII keys, as `genrb` and `pkgdata` write them on a
//! little-endian machine. Big-endian data, aliases and pool bundles are
//! refused.
//!
//! Upstream: none

use std::path::{Path, PathBuf};

/// A resource item, as PHP's `ResourceBundle` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Item {
    /// A string or binary data (`string`).
    String(Vec<u8>),
    /// An integer (`int`).
    Int(i64),
    /// An integer vector (an `array` of `int`).
    IntVector(Vec<i64>),
    /// A table or an array: a nested `ResourceBundle`, its items keyed by
    /// name or by position.
    Bundle(Vec<(Key, Self)>),
}

/// The key of an item in a [`Item::Bundle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Key {
    /// A table's key.
    Name(String),
    /// An array's position.
    Index(i64),
}

/// Why a bundle could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// ICU finds no bundle, or the data is not a bundle ICU reads: PHP's
    /// constructor fails.
    NotLoaded,
    /// A part of the format this port does not read.
    Unsupported(&'static str),
}

/// Where the bundles are.
enum Source {
    /// `.res` files of a directory.
    Directory(PathBuf),
    /// A `CmnD` package: its bytes and its name (the items' prefix).
    Package { data: Vec<u8>, name: String },
}

impl Source {
    fn open(bundle_name: &Path) -> Result<Self, Failure> {
        if bundle_name.is_dir() {
            return Ok(Self::Directory(bundle_name.to_path_buf()));
        }
        let mut file = bundle_name.as_os_str().to_owned();
        file.push(".dat");
        let data = std::fs::read(&file).map_err(|_| Failure::NotLoaded)?;
        let name = bundle_name
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or(Failure::NotLoaded)?;
        Ok(Self::Package { data, name })
    }

    /// The `$locale.res` data, if there is one.
    fn res(&self, locale: &str) -> Result<Option<Vec<u8>>, Failure> {
        match self {
            Self::Directory(directory) => {
                Ok(std::fs::read(directory.join(format!("{locale}.res"))).ok())
            }
            Self::Package { data, name } => package_item(data, &format!("{name}/{locale}.res"))
                .map(|item| item.map(<[u8]>::to_vec)),
        }
    }
}

/// `new \ResourceBundle($locale, $bundleName)`: the items of the bundle
/// ICU finds for the locale.
pub(crate) fn open(locale: &str, bundle_name: &Path) -> Result<Vec<(Key, Item)>, Failure> {
    let source = Source::open(bundle_name)?;
    let default = php2rs_compatibility_tools::intl::Locale::get_default();
    let mut tried: Vec<String> = Vec::new();
    for start in [locale, default.as_str()] {
        let mut name = start.replace('-', "_");
        while !name.is_empty() {
            if !tried.contains(&name) {
                if let Some(data) = source.res(&name)? {
                    return read_res(&data);
                }
                tried.push(name.clone());
            }
            name = name
                .rfind('_')
                .map_or_else(String::new, |at| name[..at].to_owned());
        }
    }
    match source.res("root")? {
        Some(data) => read_res(&data),
        None => Err(Failure::NotLoaded),
    }
}

/// The header of an ICU data file: its size and the data format.
fn header(data: &[u8], format: [u8; 4]) -> Result<usize, Failure> {
    let header_size = usize::from(u16_at(data, 0).ok_or(Failure::NotLoaded)?);
    if data.get(2..4) != Some(&[0xda, 0x27][..]) || header_size > data.len() {
        return Err(Failure::NotLoaded);
    }
    // UDataInfo: size, reserved, isBigEndian, charsetFamily, sizeofUChar,
    // reserved, dataFormat.
    let info = data.get(4..20).ok_or(Failure::NotLoaded)?;
    if info[8..12] != format[..] {
        return Err(Failure::NotLoaded);
    }
    if info[4] != 0 {
        return Err(Failure::Unsupported("big-endian ICU data"));
    }
    if info[5] != 0 || info[6] != 2 {
        return Err(Failure::Unsupported(
            "ICU data that is not ASCII with 16-bit UChars",
        ));
    }
    Ok(header_size)
}

/// The item of a `CmnD` package.
fn package_item<'a>(data: &'a [u8], item_name: &str) -> Result<Option<&'a [u8]>, Failure> {
    let start = header(data, *b"CmnD")?;
    let toc = data.get(start..).ok_or(Failure::NotLoaded)?;
    let count = u32_at(toc, 0).ok_or(Failure::NotLoaded)?;
    let entry = |i: u32| -> Option<(usize, usize)> {
        let at = 4 + 8 * usize::try_from(i).ok()?;
        Some((
            usize::try_from(u32_at(toc, at)?).ok()?,
            usize::try_from(u32_at(toc, at + 4)?).ok()?,
        ))
    };
    for i in 0..count {
        let (name_offset, data_offset) = entry(i).ok_or(Failure::NotLoaded)?;
        let name = c_string(toc, name_offset).ok_or(Failure::NotLoaded)?;
        if name != item_name.as_bytes() {
            continue;
        }
        // The item ends where the next one starts, or at the end.
        let end = if i + 1 < count {
            entry(i + 1).ok_or(Failure::NotLoaded)?.1
        } else {
            toc.len()
        };
        return toc
            .get(data_offset..end)
            .map(Some)
            .ok_or(Failure::NotLoaded);
    }
    Ok(None)
}

/// The resource types of `ResB` (`UResType`).
mod res_type {
    pub const STRING: u32 = 0;
    pub const BINARY: u32 = 1;
    pub const TABLE: u32 = 2;
    pub const ALIAS: u32 = 3;
    pub const TABLE32: u32 = 4;
    pub const TABLE16: u32 = 5;
    pub const STRING_V2: u32 = 6;
    pub const INT: u32 = 7;
    pub const ARRAY: u32 = 8;
    pub const ARRAY16: u32 = 9;
    pub const INT_VECTOR: u32 = 14;
}

/// A `ResB` bundle's data.
struct Res<'a> {
    /// The data after the header.
    data: &'a [u8],
    /// Where the 16-bit units start (format 2 and later), in bytes.
    units16: usize,
}

/// The items of a `.res` file's root table.
fn read_res(file: &[u8]) -> Result<Vec<(Key, Item)>, Failure> {
    let start = header(file, *b"ResB")?;
    let format_version = file.get(16).copied().ok_or(Failure::NotLoaded)?;
    let data = file.get(start..).ok_or(Failure::NotLoaded)?;
    let root = u32_at(data, 0).ok_or(Failure::NotLoaded)?;
    let units16 = if format_version >= 2 {
        // indexes[0] & 0xff is their count; indexes[1] is keysTop (the
        // 16-bit units start there), indexes[5] the attributes.
        let index_count = u32_at(data, 4).ok_or(Failure::NotLoaded)? & 0xff;
        let keys_top = u32_at(data, 8).ok_or(Failure::NotLoaded)?;
        if index_count > 5 {
            let attributes = u32_at(data, 24).ok_or(Failure::NotLoaded)?;
            // URES_ATT_USES_POOL_BUNDLE.
            if attributes & 2 != 0 {
                return Err(Failure::Unsupported("ICU pool bundles"));
            }
        }
        to_usize(keys_top)? * 4
    } else {
        0
    };
    let res = Res { data, units16 };
    match res.item(root, 0)? {
        Item::Bundle(items) => Ok(items),
        _ => Err(Failure::NotLoaded),
    }
}

impl Res<'_> {
    fn item(&self, resource: u32, depth: usize) -> Result<Item, Failure> {
        if depth > 64 {
            return Err(Failure::NotLoaded);
        }
        let offset = to_usize(resource & 0x0fff_ffff)?;
        let at = offset * 4;
        match resource >> 28 {
            res_type::STRING => self.string32(offset).map(Item::String),
            res_type::BINARY => {
                if offset == 0 {
                    return Ok(Item::String(Vec::new()));
                }
                let length = to_usize(self.u32(at)?)?;
                let bytes = self
                    .data
                    .get(at + 4..at + 4 + length)
                    .ok_or(Failure::NotLoaded)?;
                Ok(Item::String(bytes.to_vec()))
            }
            res_type::STRING_V2 => self.string16(offset).map(Item::String),
            res_type::INT => {
                // A signed 28-bit integer.
                let value = i32::from_ne_bytes((resource << 4).to_ne_bytes()) >> 4;
                Ok(Item::Int(i64::from(value)))
            }
            res_type::INT_VECTOR => {
                if offset == 0 {
                    return Ok(Item::IntVector(Vec::new()));
                }
                let count = to_usize(self.u32(at)?)?;
                (0..count)
                    .map(|i| {
                        let word = self.u32(at + 4 + 4 * i)?;
                        Ok(i64::from(i32::from_ne_bytes(word.to_ne_bytes())))
                    })
                    .collect::<Result<_, _>>()
                    .map(Item::IntVector)
            }
            res_type::TABLE => {
                if offset == 0 {
                    return Ok(Item::Bundle(Vec::new()));
                }
                let count = usize::from(self.u16(at)?);
                let items_at = (at + 2 + 2 * count).next_multiple_of(4);
                (0..count)
                    .map(|i| {
                        let key = self.key(usize::from(self.u16(at + 2 + 2 * i)?))?;
                        let item = self.item(self.u32(items_at + 4 * i)?, depth + 1)?;
                        Ok((Key::Name(key), item))
                    })
                    .collect::<Result<_, _>>()
                    .map(Item::Bundle)
            }
            res_type::TABLE32 => {
                if offset == 0 {
                    return Ok(Item::Bundle(Vec::new()));
                }
                let count = to_usize(self.u32(at)?)?;
                let items_at = at + 4 + 4 * count;
                (0..count)
                    .map(|i| {
                        let key = self.key(to_usize(self.u32(at + 4 + 4 * i)?)?)?;
                        let item = self.item(self.u32(items_at + 4 * i)?, depth + 1)?;
                        Ok((Key::Name(key), item))
                    })
                    .collect::<Result<_, _>>()
                    .map(Item::Bundle)
            }
            res_type::TABLE16 => self.table16(offset),
            res_type::ARRAY => {
                if offset == 0 {
                    return Ok(Item::Bundle(Vec::new()));
                }
                let count = to_usize(self.u32(at)?)?;
                (0..count)
                    .map(|i| {
                        let item = self.item(self.u32(at + 4 + 4 * i)?, depth + 1)?;
                        Ok((index(i)?, item))
                    })
                    .collect::<Result<_, _>>()
                    .map(Item::Bundle)
            }
            res_type::ARRAY16 => self.array16(offset),
            res_type::ALIAS => Err(Failure::Unsupported("ICU resource aliases")),
            _ => Err(Failure::NotLoaded),
        }
    }

    /// A `Table16`: 16-bit keys and 16-bit string items.
    fn table16(&self, offset: usize) -> Result<Item, Failure> {
        let at = self.units16 + 2 * offset;
        let count = usize::from(self.u16(at)?);
        (0..count)
            .map(|i| {
                let key = self.key(usize::from(self.u16(at + 2 + 2 * i)?))?;
                let unit = self.u16(at + 2 + 2 * count + 2 * i)?;
                let item = self.string16(usize::from(unit)).map(Item::String)?;
                Ok((Key::Name(key), item))
            })
            .collect::<Result<_, _>>()
            .map(Item::Bundle)
    }

    /// An `Array16`: 16-bit string items.
    fn array16(&self, offset: usize) -> Result<Item, Failure> {
        let at = self.units16 + 2 * offset;
        let count = usize::from(self.u16(at)?);
        (0..count)
            .map(|i| {
                let unit = self.u16(at + 2 + 2 * i)?;
                Ok((index(i)?, Item::String(self.string16(usize::from(unit))?)))
            })
            .collect::<Result<_, _>>()
            .map(Item::Bundle)
    }

    /// A 32-bit string resource: its length, then its UTF-16 units.
    fn string32(&self, offset: usize) -> Result<Vec<u8>, Failure> {
        if offset == 0 {
            return Ok(Vec::new());
        }
        let at = offset * 4;
        let length = to_usize(self.u32(at)?)?;
        let units = (0..length)
            .map(|i| self.u16(at + 4 + 2 * i))
            .collect::<Result<Vec<_>, _>>()?;
        utf8(&units)
    }

    /// A string of the 16-bit units: NUL-terminated, or after a length
    /// of one to three units (the first one a trail surrogate,
    /// `0xdc00..`).
    fn string16(&self, offset: usize) -> Result<Vec<u8>, Failure> {
        let at = self.units16 + 2 * offset;
        let first = self.u16(at)?;
        let (start, length) = if first & 0xfc00 != 0xdc00 {
            let mut length = 0;
            while self.u16(at + 2 * length)? != 0 {
                length += 1;
            }
            (at, length)
        } else if first < 0xdfef {
            (at + 2, usize::from(first & 0x3ff))
        } else if first < 0xdfff {
            let high = usize::from(first - 0xdfef);
            (at + 4, (high << 16) | usize::from(self.u16(at + 2)?))
        } else {
            let high = usize::from(self.u16(at + 2)?);
            (at + 6, (high << 16) | usize::from(self.u16(at + 4)?))
        };
        let units = (0..length)
            .map(|i| self.u16(start + 2 * i))
            .collect::<Result<Vec<_>, _>>()?;
        utf8(&units)
    }

    /// A key: an ASCII string at a byte offset of the data.
    fn key(&self, offset: usize) -> Result<String, Failure> {
        let key = c_string(self.data, offset).ok_or(Failure::NotLoaded)?;
        String::from_utf8(key.to_vec()).map_err(|_| Failure::NotLoaded)
    }

    fn u16(&self, at: usize) -> Result<u16, Failure> {
        u16_at(self.data, at).ok_or(Failure::NotLoaded)
    }

    fn u32(&self, at: usize) -> Result<u32, Failure> {
        u32_at(self.data, at).ok_or(Failure::NotLoaded)
    }
}

/// UTF-16 units as UTF-8 (PHP intl's strings).
fn utf8(units: &[u16]) -> Result<Vec<u8>, Failure> {
    String::from_utf16(units)
        .map(String::into_bytes)
        .map_err(|_| Failure::NotLoaded)
}

fn index(i: usize) -> Result<Key, Failure> {
    i64::try_from(i)
        .map(Key::Index)
        .map_err(|_| Failure::NotLoaded)
}

fn to_usize(value: u32) -> Result<usize, Failure> {
    usize::try_from(value).map_err(|_| Failure::NotLoaded)
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// The NUL-terminated bytes at an offset.
fn c_string(data: &[u8], offset: usize) -> Option<&[u8]> {
    let rest = data.get(offset..)?;
    let end = rest.iter().position(|&b| b == 0)?;
    Some(&rest[..end])
}
