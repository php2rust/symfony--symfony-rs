//! One map of `Resources/data/` (`data/<id>.tsv`) and PHP's
//! `strtr($string, $map)` over it.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::{fs, io};

/// The maps read so far (upstream's `static $maps`), by id.
static MAPS: LazyLock<Mutex<HashMap<String, Arc<Map>>>> = LazyLock::new(Mutex::default);

/// A map from emoji (or short codes) to their replacements.
#[derive(Debug)]
pub(crate) struct Map {
    entries: HashMap<Box<[u8]>, Box<[u8]>>,
    /// The key lengths, longest first.
    lengths: Vec<usize>,
    /// The bytes a key starts with.
    first_bytes: [bool; 256],
    /// Whether the first key (`array_key_first()`) starts with `:`.
    first_key_is_short_code: bool,
}

impl Map {
    /// The map `id` (`data/<id>.tsv`), read once per process.
    pub(crate) fn load(path: &str, id: &str) -> io::Result<Arc<Self>> {
        let mut maps = MAPS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(map) = maps.get(id) {
            return Ok(Arc::clone(map));
        }
        let map = Arc::new(Self::parse(&fs::read(path)?).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{path}: not an emoji map"),
            )
        })?);
        maps.insert(id.to_owned(), Arc::clone(&map));
        Ok(map)
    }

    /// Reads the TSV form: a `# ` header line, then `key TAB value` rows
    /// with `\\`, `\t`, `\r` and `\n` escaped.
    fn parse(data: &[u8]) -> Option<Self> {
        let mut lines = data.split(|&b| b == b'\n');
        if !lines.next()?.starts_with(b"# symfony/emoji ") {
            return None;
        }
        let mut entries = HashMap::new();
        let mut first_key_is_short_code = None;
        for line in lines.filter(|line| !line.is_empty()) {
            let tab = line.iter().position(|&b| b == b'\t')?;
            let key = unescape(&line[..tab]);
            first_key_is_short_code.get_or_insert_with(|| key.first() == Some(&b':'));
            entries.insert(
                key.into_boxed_slice(),
                unescape(&line[tab + 1..]).into_boxed_slice(),
            );
        }
        // strtr() ignores an empty key.
        entries.remove(&b""[..]);
        let mut lengths: Vec<usize> = entries.keys().map(|key| key.len()).collect();
        lengths.sort_unstable_by(|a, b| b.cmp(a));
        lengths.dedup();
        let mut first_bytes = [false; 256];
        for key in entries.keys() {
            first_bytes[usize::from(key[0])] = true;
        }
        Some(Self {
            entries,
            lengths,
            first_bytes,
            first_key_is_short_code: first_key_is_short_code.unwrap_or(false),
        })
    }

    /// Whether `array_key_first($map)` starts with `:`.
    pub(crate) const fn first_key_is_short_code(&self) -> bool {
        self.first_key_is_short_code
    }

    /// `isset($map[$key])`.
    pub(crate) fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key.as_bytes())
    }

    /// `strtr($string, $map)`: at each offset, the longest key that
    /// matches is replaced; elsewhere bytes are copied.
    pub(crate) fn strtr(&self, string: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(string.len());
        let mut i = 0;
        'outer: while i < string.len() {
            if self.first_bytes[usize::from(string[i])] {
                let rest = &string[i..];
                for &length in self.lengths.iter().filter(|&&length| length <= rest.len()) {
                    if let Some(value) = self.entries.get(&rest[..length]) {
                        out.extend_from_slice(value);
                        i += length;
                        continue 'outer;
                    }
                }
            }
            out.push(string[i]);
            i += 1;
        }
        out
    }
}

fn unescape(field: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(field.len());
    let mut bytes = field.iter();
    while let Some(&b) = bytes.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        match bytes.next() {
            Some(b't') => out.push(b'\t'),
            Some(b'r') => out.push(b'\r'),
            Some(b'n') => out.push(b'\n'),
            Some(&other) => out.push(other),
            None => out.push(b'\\'),
        }
    }
    out
}
