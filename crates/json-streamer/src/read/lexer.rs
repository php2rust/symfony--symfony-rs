//! Port of symfony/json-streamer Read/Lexer.php: the tokens of a JSON
//! stream, with their positions, checked as they come.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Lexer.php

use std::collections::{HashSet, VecDeque};

use php_value::Value;
use php_value::json::decode_assoc;

use crate::stream::Stream;
use crate::{Error, Result};

const MAX_CHUNK_LENGTH: usize = 8192;
const MAX_DEPTH: usize = 512;

const TOKEN_DICT_START: u16 = 1;
const TOKEN_DICT_END: u16 = 2;
const TOKEN_LIST_START: u16 = 4;
const TOKEN_LIST_END: u16 = 8;
const TOKEN_KEY: u16 = 16;
const TOKEN_COLUMN: u16 = 32;
const TOKEN_COMMA: u16 = 64;
const TOKEN_SCALAR: u16 = 128;
const TOKEN_END: u16 = 256;
const TOKEN_VALUE: u16 = TOKEN_DICT_START | TOKEN_LIST_START | TOKEN_SCALAR;

/// A token and its position in the stream.
pub type Token = (Vec<u8>, usize);

/// `Lexer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lexer;

impl Lexer {
    /// `new Lexer()`.
    pub const fn new() -> Self {
        Self
    }

    /// `getTokens($stream, $offset, $length)`: the tokens, read lazily;
    /// the first error ends them.
    pub fn get_tokens(self, stream: &Stream, offset: usize, length: Option<usize>) -> Tokens {
        self.get_tokens_around(stream, offset, length, None)
    }

    /// `getTokens($stream, $offset, $length, $skip)`: `skip` is the offset
    /// and the length of a collection that was validated already, which is
    /// returned as an empty one instead of being read again.
    #[expect(
        clippy::unused_self,
        reason = "upstream's instance method; the lexer keeps no state"
    )]
    pub fn get_tokens_around(
        self,
        stream: &Stream,
        offset: usize,
        length: Option<usize>,
        skip: Option<(usize, usize)>,
    ) -> Tokens {
        Tokens {
            chunks: Chunks {
                stream: stream.clone(),
                offset,
                length: skip.map_or(length, |(start, _)| Some(start.saturating_sub(offset))),
                started: false,
            },
            skipped: skip.map(|(start, skipped)| Skipped {
                offset: start,
                end: start + skipped,
                remaining: length.map(|l| (offset + l).saturating_sub(start + skipped)),
            }),
            chunk: Vec::new(),
            index: 0,
            current_token_position: offset,
            token: Vec::new(),
            string: InString::No,
            context: Context {
                expected_token: TOKEN_VALUE,
                structures: Vec::new(),
                keys: Vec::new(),
            },
            pending: VecDeque::new(),
            error: None,
            done: false,
        }
    }
}

/// `getChunks()`.
struct Chunks {
    stream: Stream,
    offset: usize,
    length: Option<usize>,
    started: bool,
}

impl Chunks {
    fn next_chunk(&mut self) -> Result<Option<Vec<u8>>> {
        if !self.started {
            self.started = true;
            if self.stream.seekable() {
                self.stream.rewind();
            }
        }
        let chunk_length = self
            .length
            .map_or(MAX_CHUNK_LENGTH, |l| l.min(MAX_CHUNK_LENGTH));
        let more = match self.length {
            None => !self.stream.eof(),
            Some(to_read) => to_read > 0,
        };
        if !more {
            return Ok(None);
        }
        let want = self
            .length
            .map_or(chunk_length, |to_read| chunk_length.min(to_read));
        let Some(chunk) = self.stream.get_contents(Some(want), Some(self.offset)) else {
            return Err(Error::runtime("Failed to read JSON stream."));
        };
        if chunk.is_empty() {
            return Ok(None);
        }
        if let Some(to_read) = &mut self.length {
            *to_read = to_read.saturating_sub(chunk.len());
        }
        self.offset += chunk.len();
        Ok(Some(chunk))
    }
}

/// A structure being read: a dict or a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Structure {
    Dict,
    List,
}

/// The lexer's `$context`: the expected tokens, the open structures (the
/// last is `$context['pointer']`) and the keys read in each dict.
struct Context {
    expected_token: u16,
    structures: Vec<Structure>,
    keys: Vec<HashSet<Vec<u8>>>,
}

impl Context {
    fn after_close(&mut self) {
        self.expected_token = match self.structures.last() {
            None => TOKEN_END,
            Some(Structure::List) => TOKEN_LIST_END | TOKEN_COMMA,
            Some(Structure::Dict) => TOKEN_DICT_END | TOKEN_COMMA,
        };
    }

    fn open(&mut self, structure: Structure) -> Result<()> {
        // `++$context['pointer'] >= self::MAX_DEPTH - 1`
        if self.structures.len() >= MAX_DEPTH - 1 {
            return Err(Error::invalid_stream(format!(
                "Maximum stack depth of {MAX_DEPTH} exceeded."
            )));
        }
        self.structures.push(structure);
        self.keys.push(HashSet::new());
        Ok(())
    }

    /// `validateToken()`.
    fn validate(&mut self, token: &[u8]) -> Result<()> {
        if self.validate_structure(token)? {
            return Ok(());
        }
        self.validate_value(token)
    }

    /// `validateToken()` for the structure tokens: whether `token` is one.
    fn validate_structure(&mut self, token: &[u8]) -> Result<bool> {
        let unexpected = || unexpected(token);
        match token {
            b"{" => {
                if TOKEN_DICT_START & self.expected_token == 0 {
                    return Err(unexpected());
                }
                self.open(Structure::Dict)?;
                self.expected_token = TOKEN_DICT_END | TOKEN_KEY;
            }
            b"}" | b"]" => {
                let end = if token == b"}" {
                    TOKEN_DICT_END
                } else {
                    TOKEN_LIST_END
                };
                if end & self.expected_token == 0 || self.structures.is_empty() {
                    return Err(unexpected());
                }
                self.structures.pop();
                self.keys.pop();
                self.after_close();
            }
            b"[" => {
                if TOKEN_LIST_START & self.expected_token == 0 {
                    return Err(unexpected());
                }
                self.open(Structure::List)?;
                self.expected_token = TOKEN_LIST_END | TOKEN_VALUE;
            }
            b"," => {
                let Some(structure) = self.structures.last() else {
                    return Err(unexpected());
                };
                if TOKEN_COMMA & self.expected_token == 0 {
                    return Err(unexpected());
                }
                self.expected_token = if *structure == Structure::Dict {
                    TOKEN_KEY
                } else {
                    TOKEN_VALUE
                };
            }
            b":" => {
                if TOKEN_COLUMN & self.expected_token == 0
                    || self.structures.last() != Some(&Structure::Dict)
                {
                    return Err(unexpected());
                }
                self.expected_token = TOKEN_VALUE;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// `validateToken()` for a scalar or a key.
    fn validate_value(&mut self, token: &[u8]) -> Result<()> {
        let is_string = token.first() == Some(&b'"')
            && matches!(decode_assoc(token, 512, false), Ok(Value::String(_)));
        if TOKEN_VALUE & self.expected_token != 0 && !is_string && !is_scalar(token) {
            return Err(Error::invalid_stream(format!(
                "Expected scalar value, but got \"{}\".",
                String::from_utf8_lossy(token)
            )));
        }
        let Some(structure) = self.structures.last().copied() else {
            if TOKEN_VALUE & self.expected_token != 0 {
                self.expected_token = TOKEN_END;
                return Ok(());
            }
            return Err(Error::invalid_stream(format!(
                "Expected end, but got \"{}\".",
                String::from_utf8_lossy(token)
            )));
        };
        match structure {
            Structure::Dict => {
                if TOKEN_KEY & self.expected_token != 0 {
                    if !is_string {
                        return Err(Error::invalid_stream(format!(
                            "Expected dict key, but got \"{}\".",
                            String::from_utf8_lossy(token)
                        )));
                    }
                    let keys = self.keys.last_mut().ok_or_else(|| unexpected(token))?;
                    if !keys.insert(token.to_vec()) {
                        return Err(Error::invalid_stream(format!(
                            "Got {} dict key twice.",
                            String::from_utf8_lossy(token)
                        )));
                    }
                    self.expected_token = TOKEN_COLUMN;
                    return Ok(());
                }
                if TOKEN_VALUE & self.expected_token != 0 {
                    self.expected_token = TOKEN_DICT_END | TOKEN_COMMA;
                    return Ok(());
                }
            }
            Structure::List => {
                if TOKEN_VALUE & self.expected_token != 0 {
                    self.expected_token = TOKEN_LIST_END | TOKEN_COMMA;
                    return Ok(());
                }
            }
        }
        Err(unexpected(token))
    }
}

/// `Unexpected "%s" token.`
fn unexpected(token: &[u8]) -> Error {
    Error::invalid_stream(format!(
        "Unexpected \"{}\" token.",
        String::from_utf8_lossy(token)
    ))
}

/// `SCALAR_REGEX`: `/^(?:(?>-?(?>0|[1-9][0-9]*)(?>\.[0-9]+)?(?>[eE][+-]?[0-9]+)?)|true|false|null)$/u`.
fn is_scalar(token: &[u8]) -> bool {
    if matches!(token, b"true" | b"false" | b"null") {
        return true;
    }
    let digits = |bytes: &[u8], from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let mut i = usize::from(token.first() == Some(&b'-'));
    match token.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => i += 1 + digits(token, i + 1),
        _ => return false,
    }
    if token.get(i) == Some(&b'.') {
        let n = digits(token, i + 1);
        if n == 0 {
            return false;
        }
        i += 1 + n;
    }
    if matches!(token.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(token.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let n = digits(token, i);
        if n == 0 {
            return false;
        }
        i += n;
    }
    // PCRE's `$` also matches before a final newline.
    i == token.len() || (i + 1 == token.len() && token[i] == b'\n')
}

/// `$inString` and `$escaping`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InString {
    No,
    Yes,
    Escaping,
}

/// A collection the lexer returns as an empty one, and the length to read
/// after it.
struct Skipped {
    offset: usize,
    end: usize,
    remaining: Option<usize>,
}

/// The tokens of [`Lexer::get_tokens`].
pub struct Tokens {
    chunks: Chunks,
    skipped: Option<Skipped>,
    chunk: Vec<u8>,
    index: usize,
    current_token_position: usize,
    token: Vec<u8>,
    string: InString,
    context: Context,
    pending: VecDeque<Token>,
    error: Option<Error>,
    done: bool,
}

impl Tokens {
    /// `getSkippedCollectionTokens()`, then the chunks after the
    /// collection. It follows a structure or a whitespace character, so no
    /// token is pending.
    fn skip_collection(&mut self, skipped: &Skipped) -> Result<()> {
        let start = self
            .chunks
            .stream
            .get_contents(Some(1), Some(skipped.offset))
            .ok_or_else(|| Error::runtime("Failed to read JSON stream."))?;
        let end = if start == b"{" { b"}" } else { b"]" };
        self.context.validate(&start)?;
        self.pending.push_back((start, skipped.offset));
        self.context.validate(end)?;
        self.pending.push_back((end.to_vec(), skipped.end - 1));
        self.current_token_position = skipped.end;
        self.chunks.offset = skipped.end;
        self.chunks.length = skipped.remaining;
        Ok(())
    }

    fn step(&mut self) -> Result<()> {
        loop {
            if !self.pending.is_empty() {
                return Ok(());
            }
            if self.index >= self.chunk.len() {
                if let Some(chunk) = self.chunks.next_chunk()? {
                    self.chunk = chunk;
                    self.index = 0;
                    continue;
                }
                if let Some(skipped) = self.skipped.take() {
                    self.skip_collection(&skipped)?;
                    continue;
                }
                if !self.token.is_empty() {
                    let token = std::mem::take(&mut self.token);
                    self.context.validate(&token)?;
                    self.pending.push_back((token, self.current_token_position));
                }
                if TOKEN_END & self.context.expected_token == 0 {
                    return Err(Error::invalid_stream("Unterminated JSON."));
                }
                self.done = true;
                return Ok(());
            }
            let byte = self.chunk[self.index];
            self.index += 1;
            match self.string {
                InString::Escaping => {
                    self.string = InString::Yes;
                    self.token.push(byte);
                    continue;
                }
                InString::Yes => {
                    self.token.push(byte);
                    if byte == b'"' {
                        self.string = InString::No;
                    } else if byte == b'\\' {
                        self.string = InString::Escaping;
                    }
                    continue;
                }
                InString::No if byte == b'"' => {
                    self.token.push(byte);
                    self.string = InString::Yes;
                    continue;
                }
                InString::No => {}
            }
            let structure = matches!(byte, b',' | b':' | b'{' | b'}' | b'[' | b']');
            let whitespace = matches!(byte, b' ' | b'\r' | b'\t' | b'\n');
            if structure || whitespace {
                if !self.token.is_empty() {
                    let token = std::mem::take(&mut self.token);
                    self.context.validate(&token)?;
                    let length = token.len();
                    self.pending.push_back((token, self.current_token_position));
                    self.current_token_position += length;
                }
                if structure {
                    self.context.validate(&[byte])?;
                    self.pending
                        .push_back((vec![byte], self.current_token_position));
                }
                self.current_token_position += 1;
                continue;
            }
            self.token.push(byte);
        }
    }
}

impl Iterator for Tokens {
    type Item = Result<Token>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            // The tokens read before an error come first, as PHP yields
            // them before it throws.
            if let Some(token) = self.pending.pop_front() {
                return Some(Ok(token));
            }
            if let Some(error) = self.error.take() {
                return Some(Err(error));
            }
            if self.done {
                return None;
            }
            if let Err(error) = self.step() {
                self.done = true;
                self.error = Some(error);
            }
        }
    }
}
