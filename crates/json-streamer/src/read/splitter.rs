//! Port of symfony/json-streamer Read/Splitter.php: the boundaries
//! (offset and length) of the items of a JSON list or dict in a stream,
//! read lazily from the lexer's tokens.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Splitter.php

use std::sync::Arc;

use php_value::Value;

use super::decoder::decode_string;
use super::lexer::{Lexer, Token, Tokens};
use crate::stream::Stream;
use crate::{Error, Result};

/// `MIN_TRACKED_LENGTH`: nested collections smaller than this are read
/// again rather than tracked.
const MIN_TRACKED_LENGTH: usize = 512;

/// An entry of a heavy path: a nested collection's offset, length and
/// depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub offset: usize,
    pub length: usize,
    pub depth: usize,
}

/// What a split tells about a collection nested in the split one, so that
/// splitting it in turn does not read all its content again (upstream's
/// `$nested` array: `[$path, $count, $depth]`, or `[]` for a value that is
/// not a collection).
///
/// A collection is described by its heavy path: the largest collection
/// nested in it, then the largest one nested in that one, and so on, from
/// the deepest to the shallowest, the count of the entries that belong to
/// it, and its own depth. Splitting it skips the shallowest entry, which is
/// then described by the same heavy path without its last entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Nested {
    path: Arc<[Entry]>,
    count: usize,
    depth: usize,
}

impl Nested {
    /// `[$path, $count, $depth]`.
    pub fn new(path: impl Into<Arc<[Entry]>>, count: usize, depth: usize) -> Self {
        Self {
            path: path.into(),
            count,
            depth,
        }
    }

    /// `$nested[2] ?? 0`: how deep the collection is, 0 for another value
    /// or when nothing is known yet.
    pub const fn depth(&self) -> usize {
        self.depth
    }

    /// `getSkippedCollection()`.
    fn skipped(&self) -> Option<Entry> {
        self.path.get(self.count.checked_sub(1)?).copied()
    }
}

/// What is known of an open collection's content.
#[derive(Default)]
struct Open {
    start: usize,
    path: Vec<Entry>,
    length: usize,
    depth: usize,
}

/// `createTracker()`: the collections nested in a split one.
struct Tracker {
    split: Nested,
    open: Vec<Open>,
    /// `$element`: the description of the current item.
    element: Nested,
}

impl Tracker {
    fn new(split: &Nested) -> Self {
        Self {
            split: split.clone(),
            open: Vec::new(),
            element: Nested::default(),
        }
    }

    /// `openCollection()`.
    fn open(&mut self, start: usize) {
        self.open.push(Open {
            start,
            ..Open::default()
        });
    }

    /// `closeCollection()`.
    fn close(&mut self, position: usize) {
        let Some(mut closed) = self.open.pop() else {
            return;
        };
        let depth = closed.depth + 1;
        if let Some(skipped) = self.split.skipped()
            && skipped.offset == closed.start
        {
            // only the shallowest entry is skipped, so it is an item
            self.element = Nested {
                path: Arc::clone(&self.split.path),
                count: self.split.count - 1,
                depth: skipped.depth,
            };
            return;
        }
        let Some(parent) = self.open.last_mut() else {
            let count = closed.path.len();
            self.element = Nested::new(closed.path, count, depth);
            return;
        };
        parent.depth = parent.depth.max(depth);
        let length = position + 1 - closed.start;
        if length >= MIN_TRACKED_LENGTH && length > parent.length {
            closed.path.push(Entry {
                offset: closed.start,
                length,
                depth,
            });
            parent.path = closed.path;
            parent.length = length;
        }
    }
}

/// The boundaries of a list's items.
pub struct ListBoundaries {
    tokens: Tokens,
    tracker: Option<Tracker>,
    nested: Nested,
    level: i64,
    offset: Option<usize>,
    last: Option<Token>,
    done: bool,
}

/// The boundaries of a dict's items, with their keys.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's generator state: `$firstValueToken`, and the end"
)]
pub struct DictBoundaries {
    tokens: Tokens,
    tracker: Option<Tracker>,
    nested: Nested,
    level: i64,
    offset: usize,
    first_value_token: bool,
    key: Option<Value>,
    last: Option<Token>,
    done: bool,
}

/// `splitCollection()`: a list's or a dict's boundaries.
pub enum Boundaries {
    /// A JSON list (`[`): the items' keys are 0, 1, ...
    List(ListBoundaries),
    /// A JSON dict.
    Dict(DictBoundaries),
}

/// The lexer's tokens with the first one read (`$tokens->current()`), or
/// `None` for a stream that is `null` alone.
fn tokens(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<(Token, Tokens)>> {
    let mut tokens = Lexer::new().get_tokens_around(
        stream,
        offset,
        length,
        nested
            .and_then(Nested::skipped)
            .map(|entry| (entry.offset, entry.length)),
    );
    let first = match tokens.next() {
        Some(token) => token?,
        // An empty stream: `current()` is null, and the boundaries find
        // no closing token.
        None => (Vec::new(), offset),
    };
    if first.0 == b"null" {
        // `1 === iterator_count($tokens)`: the rest is read (and checked).
        let mut count = 1;
        for token in tokens.by_ref() {
            token?;
            count += 1;
        }
        if count == 1 {
            return Ok(None);
        }
    }
    Ok(Some((first, tokens)))
}

/// `Splitter::splitList($stream, $offset, $length, $nested)`.
pub fn split_list(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<ListBoundaries>> {
    Ok(tokens(stream, offset, length, nested)?
        .map(|(_, tokens)| ListBoundaries::new(tokens, nested)))
}

/// `Splitter::splitDict($stream, $offset, $length, $nested)`.
pub fn split_dict(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<DictBoundaries>> {
    Ok(tokens(stream, offset, length, nested)?
        .map(|(_, tokens)| DictBoundaries::new(tokens, nested)))
}

/// `Splitter::splitCollection($stream, $offset, $length, $nested)`.
pub fn split_collection(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Result<Option<Boundaries>> {
    Ok(
        tokens(stream, offset, length, nested)?.map(|(first, tokens)| {
            if first.0 == b"[" {
                Boundaries::List(ListBoundaries::new(tokens, nested))
            } else {
                Boundaries::Dict(DictBoundaries::new(tokens, nested))
            }
        }),
    )
}

/// `isList()`: whether a JSON value is a list rather than an object,
/// without reading it entirely.
pub fn is_list(stream: &Stream, offset: usize, length: Option<usize>) -> Result<bool> {
    let first = Lexer::new().get_tokens(stream, offset, length).next();
    Ok(first.transpose()?.is_some_and(|(token, _)| token == b"["))
}

/// `hasListKeys()`: whether the keys of a JSON object are "0", "1", and so
/// on, which `json_decode()` turns into a list.
pub fn has_list_keys(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: &Nested,
) -> Result<bool> {
    let Some(boundaries) = split_dict(stream, offset, length, Some(nested))? else {
        return Ok(true);
    };
    for (index, item) in boundaries.enumerate() {
        let (key, ..) = item?;
        if !matches!(&key, Value::String(key) if key.as_bytes() == index.to_string().as_bytes()) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The description of the item that ends, for the next one to start anew.
fn take_element(tracker: &mut Option<Tracker>) -> Nested {
    tracker
        .as_mut()
        .map_or_default(|tracker| std::mem::take(&mut tracker.element))
}

fn invalid() -> Error {
    Error::unexpected_value("JSON is not valid.")
}

impl ListBoundaries {
    fn new(tokens: Tokens, nested: Option<&Nested>) -> Self {
        Self {
            tokens,
            tracker: nested.map(Tracker::new),
            nested: Nested::default(),
            level: 0,
            offset: None,
            last: None,
            done: false,
        }
    }

    /// The third element of the last item's boundaries (`$nested`), when
    /// the nested collections are tracked.
    pub fn nested(&self) -> Option<Nested> {
        self.tracker.is_some().then(|| self.nested.clone())
    }

    fn advance(&mut self) -> Result<Option<(usize, usize)>> {
        for token in self.tokens.by_ref() {
            let (value, position) = token?;
            let offset = *self.offset.get_or_insert(position);
            let item = match value.as_slice() {
                b"{" | b"[" => {
                    self.level += 1;
                    if let Some(tracker) = &mut self.tracker {
                        tracker.open(position);
                    }
                    None
                }
                b"}" | b"]" => {
                    self.level -= 1;
                    if let Some(tracker) = &mut self.tracker {
                        tracker.close(position);
                    }
                    None
                }
                b"," if self.level == 0 => {
                    self.offset = None;
                    self.nested = take_element(&mut self.tracker);
                    (position > offset).then(|| (offset, position - offset))
                }
                _ => None,
            };
            self.last = Some((value, position));
            if item.is_some() {
                return Ok(item);
            }
        }
        self.done = true;
        self.nested = take_element(&mut self.tracker);
        let (Some((value, position)), Some(offset)) = (&self.last, self.offset) else {
            return Err(invalid());
        };
        if self.level != -1 || value != b"]" {
            return Err(invalid());
        }
        Ok((*position > offset).then(|| (offset, position - offset)))
    }
}

impl Iterator for ListBoundaries {
    type Item = Result<(usize, usize)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        match self.advance() {
            Ok(Some(item)) => Some(Ok(item)),
            Ok(None) => None,
            Err(error) => {
                self.done = true;
                Some(Err(error))
            }
        }
    }
}

impl DictBoundaries {
    fn new(tokens: Tokens, nested: Option<&Nested>) -> Self {
        Self {
            tokens,
            tracker: nested.map(Tracker::new),
            nested: Nested::default(),
            level: 0,
            offset: 0,
            first_value_token: false,
            key: None,
            last: None,
            done: false,
        }
    }

    /// The third element of the last item's boundaries (`$nested`), when
    /// the nested collections are tracked.
    pub fn nested(&self) -> Option<Nested> {
        self.tracker.is_some().then(|| self.nested.clone())
    }

    fn advance(&mut self) -> Result<Option<(Value, usize, usize)>> {
        for token in self.tokens.by_ref() {
            let (value, position) = token?;
            if self.first_value_token {
                self.first_value_token = false;
                self.offset = position;
            }
            let mut item = None;
            match value.as_slice() {
                b"{" | b"[" => {
                    self.level += 1;
                    if let Some(tracker) = &mut self.tracker {
                        tracker.open(position);
                    }
                }
                b"}" | b"]" => {
                    self.level -= 1;
                    if let Some(tracker) = &mut self.tracker {
                        tracker.close(position);
                    }
                }
                _ if self.level != 0 => {}
                b":" => self.first_value_token = true,
                b"," => {
                    self.nested = take_element(&mut self.tracker);
                    if let Some(key) = self.key.take()
                        && position > self.offset
                    {
                        item = Some((key, self.offset, position - self.offset));
                    }
                }
                _ => {
                    if self.key.is_none() {
                        self.key = Some(decode_string(&value).unwrap_or(Value::Null));
                    }
                }
            }
            self.last = Some((value, position));
            if item.is_some() {
                return Ok(item);
            }
        }
        self.done = true;
        self.nested = take_element(&mut self.tracker);
        let Some((value, position)) = &self.last else {
            return Err(invalid());
        };
        if self.level != -1 || value != b"}" {
            return Err(invalid());
        }
        Ok(match self.key.take() {
            Some(key) if *position > self.offset => {
                Some((key, self.offset, position - self.offset))
            }
            _ => None,
        })
    }
}

impl Iterator for DictBoundaries {
    type Item = Result<(Value, usize, usize)>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        match self.advance() {
            Ok(Some(item)) => Some(Ok(item)),
            Ok(None) => None,
            Err(error) => {
                self.done = true;
                Some(Err(error))
            }
        }
    }
}
