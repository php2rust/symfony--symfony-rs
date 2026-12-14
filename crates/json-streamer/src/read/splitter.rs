//! Port of symfony/json-streamer Read/Splitter.php: the boundaries
//! (offset and length) of the items of a JSON list or dict in a stream,
//! read lazily from the lexer's tokens.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Splitter.php

use php_value::Value;

use super::decoder::decode_string;
use super::lexer::{Lexer, Token, Tokens};
use crate::stream::Stream;
use crate::{Error, Result};

/// The boundaries of a list's items.
pub struct ListBoundaries {
    tokens: Tokens,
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
) -> Result<Option<(Token, Tokens)>> {
    let mut tokens = Lexer::new().get_tokens(stream, offset, length);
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

/// `Splitter::splitList($stream, $offset, $length)`.
pub fn split_list(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
) -> Result<Option<ListBoundaries>> {
    Ok(tokens(stream, offset, length)?.map(|(_, tokens)| ListBoundaries::new(tokens)))
}

/// `Splitter::splitDict($stream, $offset, $length)`.
pub fn split_dict(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
) -> Result<Option<DictBoundaries>> {
    Ok(tokens(stream, offset, length)?.map(|(_, tokens)| DictBoundaries::new(tokens)))
}

/// `Splitter::splitCollection($stream, $offset, $length)`.
pub fn split_collection(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
) -> Result<Option<Boundaries>> {
    Ok(tokens(stream, offset, length)?.map(|(first, tokens)| {
        if first.0 == b"[" {
            Boundaries::List(ListBoundaries::new(tokens))
        } else {
            Boundaries::Dict(DictBoundaries::new(tokens))
        }
    }))
}

fn invalid() -> Error {
    Error::unexpected_value("JSON is not valid.")
}

impl ListBoundaries {
    const fn new(tokens: Tokens) -> Self {
        Self {
            tokens,
            level: 0,
            offset: None,
            last: None,
            done: false,
        }
    }

    fn advance(&mut self) -> Result<Option<(usize, usize)>> {
        for token in self.tokens.by_ref() {
            let (value, position) = token?;
            let offset = *self.offset.get_or_insert(position);
            let item = match value.as_slice() {
                b"{" | b"[" => {
                    self.level += 1;
                    None
                }
                b"}" | b"]" => {
                    self.level -= 1;
                    None
                }
                b"," if self.level == 0 => {
                    self.offset = None;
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
    const fn new(tokens: Tokens) -> Self {
        Self {
            tokens,
            level: 0,
            offset: 0,
            first_value_token: false,
            key: None,
            last: None,
            done: false,
        }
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
                b"{" | b"[" => self.level += 1,
                b"}" | b"]" => self.level -= 1,
                _ if self.level != 0 => {}
                b":" => self.first_value_token = true,
                b"," => {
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
