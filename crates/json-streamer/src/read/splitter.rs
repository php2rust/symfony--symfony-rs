//! Port of symfony/json-streamer Read/Splitter.php: the boundaries
//! (offset and length) of the items of a JSON list or dict in a stream,
//! read lazily, a chunk of the stream at a time.
//!
//! Only the structure of the split collection is validated. Elements are
//! validated when decoded.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Splitter.php

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};

use super::decoder;
use crate::exception::Class;
use crate::stream::Stream;
use crate::{Error, Result};

const CHUNK_LENGTH: usize = 65536;
const MAX_DEPTH: usize = 512;
/// Nested collections smaller than this are read again rather than
/// tracked.
const MIN_TRACKED_LENGTH: usize = 512;

/// An entry of a heavy path: a nested collection's offset and length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub offset: usize,
    pub length: usize,
}

/// What a split tells about an item, so that splitting it in turn skips
/// what was read already (upstream's `$nested` array: `[$path, $count]` for
/// a collection, or `[]` for another value and when nothing is known).
///
/// A collection is described by a heavy path: the largest collection nested
/// in it, then the largest collection nested in the previous entry, and so
/// on, from the deepest to the shallowest, and the count of the entries that
/// belong to it. Splitting the collection skips its shallowest entry, which
/// is then described by the same heavy path without its last entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Nested(Option<(Arc<[Entry]>, usize)>);

impl Nested {
    /// `[$path, $count]`.
    pub fn new(path: impl Into<Arc<[Entry]>>, count: usize) -> Self {
        Self(Some((path.into(), count)))
    }

    /// `[]`: nothing is known.
    pub const fn unknown() -> Self {
        Self(None)
    }

    /// `(bool) $nested`: whether a split described the value, which is then
    /// a collection.
    pub const fn is_described(&self) -> bool {
        self.0.is_some()
    }

    /// `getSkippedCollection()`: the entry to skip, and its description.
    fn skipped(&self) -> Option<(Entry, Self)> {
        let (path, count) = self.0.as_ref()?;
        let count = count.checked_sub(1)?;
        Some((*path.get(count)?, Self(Some((Arc::clone(path), count)))))
    }
}

/// An open collection, with what is known of its content: the heavy path of
/// its largest nested collection, and the length of that collection.
#[derive(Default)]
struct Open {
    start: usize,
    path: Vec<Entry>,
    length: usize,
}

/// `createTracker()`: the collections nested in a split one.
struct Tracker {
    skipped: Option<(Entry, Nested)>,
    open: Vec<Open>,
}

impl Tracker {
    fn open(&mut self, start: usize) {
        self.open.push(Open {
            start,
            ..Open::default()
        });
    }

    /// `closeCollection()`: the description of the collection when it is an
    /// element of the split one.
    fn close(&mut self, position: usize) -> Option<Nested> {
        let mut closed = self.open.pop()?;
        if let Some((entry, described)) = &self.skipped
            && entry.offset == closed.start
        {
            return Some(described.clone());
        }
        let Some(parent) = self.open.last_mut() else {
            let count = closed.path.len();
            return Some(Nested::new(closed.path, count));
        };
        let length = position + 1 - closed.start;
        if length >= MIN_TRACKED_LENGTH && length > parent.length {
            closed.path.push(Entry {
                offset: closed.start,
                length,
            });
            parent.path = closed.path;
            parent.length = length;
        }
        None
    }
}

/// `getChunks()`, for one part of the stream or for the two parts around a
/// skipped collection (`getChunksAround()`).
struct Chunks {
    stream: Stream,
    /// The offset and the length that remains of each part.
    parts: VecDeque<(usize, Option<usize>)>,
    started: bool,
}

impl Chunks {
    fn new(stream: &Stream, offset: usize, length: Option<usize>, skipped: Option<Entry>) -> Self {
        let parts = if let Some(skipped) = skipped {
            // up to the opening bracket of the skipped collection, then from
            // its closing bracket, so that the collection looks empty
            let closing = skipped.offset + skipped.length - 1;
            VecDeque::from([
                (offset, Some((skipped.offset + 1).saturating_sub(offset))),
                (
                    closing,
                    length.map(|length| (offset + length).saturating_sub(closing)),
                ),
            ])
        } else {
            VecDeque::from([(offset, length)])
        };
        Self {
            stream: stream.clone(),
            parts,
            started: false,
        }
    }

    /// The next chunk and its offset.
    fn next(&mut self) -> Result<Option<(usize, Vec<u8>)>> {
        while let Some((offset, length)) = self.parts.front_mut() {
            if !self.started {
                self.started = true;
                if self.stream.seekable() {
                    self.stream.rewind();
                }
            }
            let more = length.map_or_else(|| !self.stream.eof(), |length| length > 0);
            if more {
                let wanted = length.map_or(CHUNK_LENGTH, |length| length.min(CHUNK_LENGTH));
                let Some(chunk) = self.stream.get_contents(Some(wanted), Some(*offset)) else {
                    return Err(Error::runtime("Failed to read JSON stream."));
                };
                if !chunk.is_empty() {
                    let position = *offset;
                    *offset += chunk.len();
                    if let Some(length) = length {
                        *length -= chunk.len();
                    }
                    return Ok(Some((position, chunk)));
                }
            }
            self.parts.pop_front();
            self.started = false;
        }
        Ok(None)
    }
}

const fn is_whitespace(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

const fn is_structural(byte: u8) -> bool {
    matches!(byte, b'"' | b'{' | b'}' | b'[' | b']' | b',' | b':')
}

/// `strspn()` or `strcspn()`: how many bytes from the start of `bytes`
/// match.
fn span(bytes: &[u8], matches: impl Fn(u8) -> bool) -> usize {
    bytes
        .iter()
        .position(|byte| !matches(*byte))
        .unwrap_or(bytes.len())
}

fn invalid(message: impl Into<String>) -> Error {
    Error::invalid_stream(message)
}

fn unexpected(token: &[u8]) -> Error {
    invalid(format!(
        "Unexpected \"{}\" token.",
        String::from_utf8_lossy(token)
    ))
}

fn expected(what: &str, token: &[u8]) -> Error {
    invalid(format!(
        "Expected {what}, but got \"{}\".",
        String::from_utf8_lossy(token)
    ))
}

/// `getToken()`.
fn token(chunk: &[u8], offset: usize) -> &[u8] {
    let rest = chunk.get(offset + 1..).unwrap_or_default();
    let length = 1 + span(rest, |byte| {
        !is_whitespace(byte) && !matches!(byte, b',' | b':' | b'{' | b'}' | b'[' | b']')
    });
    &chunk[offset..(offset + length).min(chunk.len())]
}

/// `decodeKey()`.
fn decode_key(raw: &[u8]) -> Result<Vec<u8>> {
    if raw
        .iter()
        .all(|byte| matches!(byte, b' '..=b'[' | b']'..=b'~'))
    {
        return Ok(raw.to_vec());
    }
    let json = [b"\"", raw, b"\""].concat();
    match php2rs_compatibility_tools::value::json::decode_assoc(&json, MAX_DEPTH, false) {
        Ok(Value::String(key)) => Ok(key.as_bytes().to_vec()),
        _ => Err(expected("dict key", &json)),
    }
}

/// `NESTED_STRINGS_PATTERN`, matched at the start of `bytes`: the length of
/// the complete strings and of what stands between them, up to the next
/// bracket or to a string that does not end.
fn nested_strings(bytes: &[u8]) -> usize {
    let mut i = 0;
    loop {
        i += span(&bytes[i..], |byte| {
            !matches!(byte, b'"' | b'{' | b'}' | b'[' | b']')
        });
        if bytes.get(i) != Some(&b'"') {
            return i;
        }
        let mut end = i + 1;
        loop {
            end += span(&bytes[end..], |byte| !matches!(byte, b'"' | b'\\'));
            match bytes.get(end) {
                Some(b'"') => break,
                Some(_) if end + 1 < bytes.len() => end += 2,
                _ => return i,
            }
        }
        i = end + 1;
    }
}

/// `$expected`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    Value,
    ValueOrEnd,
    Key,
    KeyOrEnd,
    Colon,
    Separator,
    End,
}

/// The boundaries of an item of a split collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boundary {
    pub offset: usize,
    pub length: usize,
    /// The description of the item, when the nested collections are tracked.
    pub nested: Option<Nested>,
}

/// What `scan()` yields: the root token first, then the elements.
enum Scanned {
    Root(Vec<u8>),
    Element(Option<Vec<u8>>, Boundary),
}

/// `scan()`, suspended at each `yield`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the local variables of the upstream generator"
)]
struct Scan {
    chunks: Chunks,
    chunk: Vec<u8>,
    chunk_offset: usize,
    i: usize,
    depth: usize,
    expected: Expect,
    in_string: bool,
    escaping: bool,
    dict: bool,
    root_token: Option<Vec<u8>>,
    raw_key: Option<Vec<u8>>,
    key: Option<Vec<u8>>,
    keys: HashSet<Vec<u8>>,
    closers: Vec<u8>,
    value_start: usize,
    tracker: Option<Tracker>,
    element: Nested,
    done: bool,
}

impl Scan {
    fn new(stream: &Stream, offset: usize, length: Option<usize>, nested: Option<&Nested>) -> Self {
        let tracker = nested.map(|nested| Tracker {
            skipped: nested.skipped(),
            open: Vec::new(),
        });
        let skipped = tracker
            .as_ref()
            .and_then(|tracker| tracker.skipped.as_ref())
            .map(|(entry, _)| *entry);
        Self {
            chunks: Chunks::new(stream, offset, length, skipped),
            chunk: Vec::new(),
            chunk_offset: 0,
            i: 0,
            depth: 0,
            expected: Expect::Value,
            in_string: false,
            escaping: false,
            dict: false,
            root_token: None,
            raw_key: None,
            key: None,
            keys: HashSet::new(),
            closers: Vec::new(),
            value_start: 0,
            tracker,
            element: Nested::default(),
            done: false,
        }
    }

    /// Runs the scan up to its next `yield`; `None` at the end.
    fn next(&mut self) -> Result<Option<Scanned>> {
        if self.done {
            return Ok(None);
        }
        let scanned = self.advance();
        if !matches!(scanned, Ok(Some(_))) {
            self.done = true;
        }
        scanned
    }

    fn advance(&mut self) -> Result<Option<Scanned>> {
        loop {
            while self.i < self.chunk.len() {
                if self.in_string {
                    self.scan_string()?;
                    continue;
                }
                if self.root_token.is_some() {
                    if let Some(token) = self.scan_root_token()? {
                        return Ok(Some(Scanned::Root(token)));
                    }
                    continue;
                }
                if !self.skip_to_structure()? {
                    continue;
                }
                if let Some(scanned) = self.scan_structure()? {
                    return Ok(Some(scanned));
                }
            }
            let Some((offset, chunk)) = self.chunks.next()? else {
                break;
            };
            self.chunk_offset = offset;
            self.chunk = chunk;
            self.i = 0;
        }
        if let Some(token) = self.root_token.take() {
            self.expected = Expect::End;
            return Ok(Some(Scanned::Root(token)));
        }
        if self.depth > 0 || self.in_string || self.expected != Expect::End {
            return Err(invalid("Unterminated JSON."));
        }
        Ok(None)
    }

    /// The content of a string, up to its end or to an escape.
    fn scan_string(&mut self) -> Result<()> {
        if self.escaping {
            if let Some(raw_key) = &mut self.raw_key {
                raw_key.push(self.chunk[self.i]);
            }
            self.escaping = false;
            self.i += 1;
            return Ok(());
        }
        let length = span(&self.chunk[self.i..], |byte| !matches!(byte, b'"' | b'\\'));
        if let Some(raw_key) = &mut self.raw_key {
            raw_key.extend_from_slice(&self.chunk[self.i..self.i + length]);
        }
        self.i += length;
        let Some(byte) = self.chunk.get(self.i) else {
            return Ok(());
        };
        let escape = *byte == b'\\';
        self.i += 1;
        if escape {
            if let Some(raw_key) = &mut self.raw_key {
                raw_key.push(b'\\');
            }
            self.escaping = true;
            return Ok(());
        }
        self.in_string = false;
        if let Some(raw_key) = self.raw_key.take() {
            let key = decode_key(&raw_key)?;
            if !self.keys.insert(key.clone()) {
                return Err(invalid(format!(
                    "Got \"{}\" dict key twice.",
                    String::from_utf8_lossy(&raw_key)
                )));
            }
            self.key = Some(key);
            self.expected = Expect::Colon;
        }
        Ok(())
    }

    /// A scalar root, once it is complete: the only valid one for a
    /// collection is "null".
    fn scan_root_token(&mut self) -> Result<Option<Vec<u8>>> {
        let length = span(&self.chunk[self.i..], |byte| {
            !is_whitespace(byte) && !is_structural(byte)
        });
        let Some(root_token) = &mut self.root_token else {
            return Ok(None);
        };
        root_token.extend_from_slice(&self.chunk[self.i..self.i + length]);
        if root_token.len() > 4 {
            return Err(invalid("JSON is not valid."));
        }
        self.i += length;
        if self.i >= self.chunk.len() {
            return Ok(None);
        }
        self.expected = Expect::End;
        Ok(self.root_token.take())
    }

    /// Goes to the next structural character; whether there is one here.
    fn skip_to_structure(&mut self) -> Result<bool> {
        let rest = &self.chunk[self.i..];
        match self.depth {
            0 => {
                self.i += span(rest, is_whitespace);
                let Some(byte) = self.chunk.get(self.i) else {
                    return Ok(false);
                };
                if !is_structural(*byte) {
                    if self.expected == Expect::End {
                        return Err(expected("end", token(&self.chunk, self.i)));
                    }
                    self.root_token = Some(Vec::new());
                    return Ok(false);
                }
            }
            1 => {
                let length = span(rest, |byte| !is_structural(byte));
                let whitespaces = span(&rest[..length], is_whitespace);
                if whitespaces < length {
                    let start = self.i + whitespaces;
                    match self.expected {
                        Expect::Value | Expect::ValueOrEnd => {
                            self.value_start = self.chunk_offset + start;
                            self.expected = Expect::Separator;
                        }
                        Expect::Key | Expect::KeyOrEnd => {
                            return Err(expected("dict key", token(&self.chunk, start)));
                        }
                        Expect::Separator => {}
                        Expect::Colon | Expect::End => {
                            return Err(unexpected(token(&self.chunk, start)));
                        }
                    }
                }
                self.i += length;
            }
            _ => {
                self.i += span(rest, |byte| {
                    !matches!(byte, b'"' | b'{' | b'}' | b'[' | b']')
                });
            }
        }
        Ok(self.i < self.chunk.len())
    }

    fn scan_structure(&mut self) -> Result<Option<Scanned>> {
        let char = self.chunk[self.i];
        let position = self.chunk_offset + self.i;
        self.i += 1;
        match self.depth {
            0 => self.scan_root(char).map(Some),
            1 => self.scan_collection(char, position),
            _ => self.scan_nested(char, position).map(|()| None),
        }
    }

    /// A structural character inside a nested collection.
    fn scan_nested(&mut self, char: u8, position: usize) -> Result<()> {
        match char {
            b'"' => {
                // skip the string and everything up to the next bracket in
                // one go; a string cut by the chunk end falls back to the
                // string state
                let length = nested_strings(&self.chunk[self.i - 1..]);
                if length > 0 {
                    self.i += length - 1;
                } else {
                    self.in_string = true;
                }
            }
            b'}' | b']' => {
                if self.closers.pop() != Some(char) {
                    return Err(unexpected(&[char]));
                }
                self.depth -= 1;
                if let Some(tracker) = &mut self.tracker
                    && let Some(element) = tracker.close(position)
                {
                    self.element = element;
                }
            }
            _ => {
                self.depth += 1;
                if self.depth >= MAX_DEPTH {
                    return Err(invalid(format!(
                        "Maximum stack depth of {MAX_DEPTH} exceeded."
                    )));
                }
                self.open(char, position);
            }
        }
        Ok(())
    }

    fn open(&mut self, char: u8, position: usize) {
        self.closers.push(if char == b'{' { b'}' } else { b']' });
        if let Some(tracker) = &mut self.tracker {
            tracker.open(position);
        }
    }

    /// A structural character outside of the collection.
    fn scan_root(&mut self, char: u8) -> Result<Scanned> {
        if self.expected == Expect::End && char == b'"' {
            return Err(expected("end", token(&self.chunk, self.i - 1)));
        }
        if self.expected == Expect::End || !matches!(char, b'{' | b'[' | b'"') {
            return Err(unexpected(&[char]));
        }
        if char == b'"' {
            self.done = true;
        }
        self.depth = 1;
        self.dict = char == b'{';
        self.expected = if self.dict {
            Expect::KeyOrEnd
        } else {
            Expect::ValueOrEnd
        };
        Ok(Scanned::Root(vec![char]))
    }

    /// A structural character of the split collection.
    fn scan_collection(&mut self, char: u8, position: usize) -> Result<Option<Scanned>> {
        match char {
            b'"' => {
                match self.expected {
                    Expect::Key | Expect::KeyOrEnd => self.raw_key = Some(Vec::new()),
                    Expect::Value | Expect::ValueOrEnd => {
                        self.value_start = position;
                        self.expected = Expect::Separator;
                    }
                    _ => return Err(unexpected(token(&self.chunk, self.i - 1))),
                }
                self.in_string = true;
            }
            b'{' | b'[' => {
                if !matches!(self.expected, Expect::Value | Expect::ValueOrEnd) {
                    return Err(unexpected(&[char]));
                }
                self.value_start = position;
                self.expected = Expect::Separator;
                self.depth = 2;
                self.open(char, position);
            }
            b'}' | b']' => {
                if (char == b'}') != self.dict
                    || !matches!(
                        self.expected,
                        Expect::Separator | Expect::ValueOrEnd | Expect::KeyOrEnd
                    )
                {
                    return Err(unexpected(&[char]));
                }
                let element = (self.expected == Expect::Separator).then(|| self.element(position));
                self.depth = 0;
                self.expected = Expect::End;
                return Ok(element);
            }
            b',' => {
                if self.expected != Expect::Separator {
                    return Err(unexpected(b","));
                }
                let element = self.element(position);
                self.expected = if self.dict {
                    Expect::Key
                } else {
                    Expect::Value
                };
                return Ok(Some(element));
            }
            _ => {
                if self.expected != Expect::Colon {
                    return Err(unexpected(b":"));
                }
                self.expected = Expect::Value;
            }
        }
        Ok(None)
    }

    /// The element that ends at `position`.
    fn element(&mut self, position: usize) -> Scanned {
        let element = std::mem::take(&mut self.element);
        Scanned::Element(
            self.key.take(),
            Boundary {
                offset: self.value_start,
                length: position - self.value_start,
                nested: self.tracker.is_some().then_some(element),
            },
        )
    }
}

/// The items of a split collection, read lazily, with their keys: 0, 1, ...
/// for a JSON list, strings for a JSON dict.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the state of a PHP generator"
)]
pub struct Boundaries {
    scan: Scan,
    dict: bool,
    /// Whether the root token was read (and checked) already.
    opened: bool,
    index: i64,
    done: bool,
}

impl Boundaries {
    /// Whether the collection is a JSON dict.
    pub const fn is_dict(&self) -> bool {
        self.dict
    }

    const fn opening(&self) -> u8 {
        if self.dict { b'{' } else { b'[' }
    }

    fn advance(&mut self) -> Result<Option<(Value, Boundary)>> {
        if !self.opened {
            self.opened = true;
            // the stream may have changed since it has been peeked
            if !matches!(self.scan.next()?, Some(Scanned::Root(root)) if root == [self.opening()]) {
                return Err(invalid("JSON is not valid."));
            }
        }
        Ok(match self.scan.next()? {
            Some(Scanned::Element(key, boundary)) => {
                let key = key.map_or_else(
                    || {
                        self.index += 1;
                        Value::Int(self.index - 1)
                    },
                    |key| Value::String(PhpString::from(key)),
                );
                Some((key, boundary))
            }
            _ => None,
        })
    }
}

impl Iterator for Boundaries {
    type Item = Result<(Value, Boundary)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let item = self.advance().transpose();
        self.done = !matches!(item, Some(Ok(_)));
        item
    }
}

/// `getFirstChar()`.
fn first_char(stream: &Stream, mut offset: usize, mut length: Option<usize>) -> Result<Option<u8>> {
    while length.is_none_or(|length| length > 0) {
        let wanted = length.map_or(64, |length| length.min(64));
        let Some(chunk) = stream.get_contents(Some(wanted), Some(offset)) else {
            return Err(Error::runtime("Failed to read JSON stream."));
        };
        if chunk.is_empty() {
            return Ok(None);
        }
        let whitespaces = span(&chunk, is_whitespace);
        if let Some(byte) = chunk.get(whitespaces) {
            return Ok(Some(*byte));
        }
        offset += whitespaces;
        length = length.map(|length| length - whitespaces);
    }
    Ok(None)
}

/// `split()`: `dict` is `None` for a list or a dict.
fn split(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    dict: Option<bool>,
    nested: Option<&Nested>,
) -> Result<Option<Boundaries>> {
    let mut boundaries = Boundaries {
        scan: Scan::new(stream, offset, length, nested),
        dict: false,
        opened: false,
        index: 0,
        done: false,
    };
    let mut dict = dict;
    // non-seekable streams cannot be read twice, so their root is checked
    // eagerly
    if stream.seekable() {
        let opening = first_char(stream, offset, length)?;
        boundaries.dict = *dict.get_or_insert_with(|| opening == Some(b'{'));
        if opening == Some(boundaries.opening()) {
            return Ok(Some(boundaries));
        }
    }
    let opening = match boundaries.scan.next()? {
        Some(Scanned::Root(root)) => root,
        _ => Vec::new(),
    };
    if opening == b"null" {
        boundaries.scan.next()?;
        return Ok(None);
    }
    boundaries.dict = dict.unwrap_or(opening == b"{");
    if opening != [boundaries.opening()] {
        // "json_encode()" writes an empty dict as "[]"
        if boundaries.dict && opening == b"[" && boundaries.scan.next()?.is_none() {
            boundaries.done = true;
            return Ok(Some(boundaries));
        }
        return Err(invalid("JSON is not valid."));
    }
    boundaries.opened = true;
    Ok(Some(boundaries))
}

/// `Splitter::splitList($stream, $offset, $length, $nested)`; `None` for a
/// JSON null.
///
/// # Errors
///
/// `InvalidStreamException` for a root that is not a list, and
/// `RuntimeException` when the stream cannot be read.
pub fn split_list(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<Boundaries>> {
    split(stream, offset, length, Some(false), nested)
}

/// `Splitter::splitCollection($stream, $offset, $length, $nested)`; `None`
/// for a JSON null.
///
/// # Errors
///
/// `InvalidStreamException` for a root that is not a list or a dict, and
/// `RuntimeException` when the stream cannot be read.
pub fn split_collection(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<Boundaries>> {
    split(stream, offset, length, None, nested)
}

/// `Splitter::splitDict($stream, $offset, $length, $nested)`; `None` for a
/// JSON null.
///
/// # Errors
///
/// `InvalidStreamException` for a root that is not a dict, and
/// `RuntimeException` when the stream cannot be read.
pub fn split_dict(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<Boundaries>> {
    split(stream, offset, length, Some(true), nested)
}

/// `isList()`: whether a JSON value is a list rather than an object,
/// without reading it entirely.
///
/// # Errors
///
/// `RuntimeException` when the stream cannot be read.
pub fn is_list(stream: &Stream, offset: usize, length: Option<usize>) -> Result<bool> {
    Ok(first_char(stream, offset, length)? == Some(b'['))
}

/// `hasListKeys()`: whether the keys of a valid JSON object are "0", "1",
/// and so on, which `json_decode()` turns into a list.
///
/// # Errors
///
/// `InvalidStreamException` for a JSON that is not valid, and
/// `RuntimeException` when the stream cannot be read.
pub fn has_list_keys(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: &Nested,
) -> Result<bool> {
    let list_keys = || -> Result<bool> {
        let Some(boundaries) = split_dict(stream, offset, length, Some(nested))? else {
            return Ok(true);
        };
        for (index, item) in boundaries.enumerate() {
            let (key, _) = item?;
            if !matches!(&key, Value::String(key) if key.as_bytes() == index.to_string().as_bytes())
            {
                return Ok(false);
            }
        }
        Ok(true)
    };
    match list_keys() {
        // unlike the splitter, "json_decode" accepts duplicated keys
        Err(error) if error.class() == Class::InvalidStream => {
            let data = decoder::decode_stream(stream, offset, length)?;
            Ok(matches!(data, Value::Array(data) if data.is_list()))
        }
        list_keys => list_keys,
    }
}
