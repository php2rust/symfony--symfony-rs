//! What `include 'importmap.php'` returns, for files that only return
//! data: `<?php`, comments, and `return` of an array literal (`[...]` or
//! `array(...)`) of strings, integers, floats (`NAN` and `INF` too),
//! booleans and null, with
//! an optional closing `?>`. That is what `importmap:require` writes
//! (`VarExporter::export()`) and what people write by hand. PHP code
//! beyond that (constants, variables, calls, string interpolation,
//! `declare`, `namespace`) is refused with its line and column, never
//! approximated: a Rust program has no PHP to run.
//!
//! Strings follow PHP's syntax: single-quoted (`\'` and `\\` escapes),
//! double-quoted (`\n`, `\t`, `\r`, `\v`, `\e`, `\f`, `\\`, `\$`, `\"`,
//! octal, `\x` and `\u{}` escapes) without `$` interpolation, and
//! adjacent literals joined with `.`.
//!
//! [`evaluate_file`] reads a file by its path. It also knows `__DIR__`,
//! `__FILE__`, `dirname(...)` of a string (with a number of levels) and a
//! `declare(strict_types=1);`, which changes nothing in such a file:
//! configuration files name other files from their own directory.
//!
//! [`Parser`] reads the same syntax piece by piece, for files with a
//! fixed shape around such values (symfony/cache's `PhpArrayAdapter`),
//! and the `\deepclone_from_array([...], null, true)` call of a value with
//! objects. [`include_exported`] reads a file of exported code as PHP runs
//! it: the `\deepclone_from_array()` call builds its objects, and the
//! `Internal\Hydrator::hydrate()` call that var-exporter < 8.1 wrote
//! throws.
//!
//! Upstream: none

use std::{fs, io};

use php2rs_compatibility_tools::value::path::{dirname, realpath, to_path};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::{Exception, deep_clone, legacy_hydrate};

/// What the file returned: a value, or nothing (`include` gives `1`).
#[derive(Debug, Clone, PartialEq)]
pub enum Returned {
    /// `return <value>;`.
    Value(Value),
    /// No `return`: `include` gives `1`.
    Nothing,
}

/// Why a file was refused: the message, with its line and column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// Reads a PHP file that returns data.
pub fn evaluate(source: &[u8]) -> Result<Returned, Unsupported> {
    returned(Parser::new(source))
}

/// `include $path`, for a PHP file that returns data. Its `__DIR__` and
/// `__FILE__` are of the file without links, as in PHP.
///
/// # Errors
///
/// The file cannot be read. The inner error is for PHP code that is not
/// supported.
pub fn evaluate_file(path: &[u8]) -> io::Result<Result<Returned, Unsupported>> {
    let missing = || io::Error::from(io::ErrorKind::NotFound);
    let file = realpath(path).ok_or_else(missing)?;
    let source = fs::read(to_path(&file).ok_or_else(missing)?)?;
    Ok(returned(Parser {
        file: Some(&file),
        ..Parser::new(&source)
    }))
}

fn returned(mut parser: Parser<'_>) -> Result<Returned, Unsupported> {
    parser.open_tag()?;
    if parser.file.is_some() {
        parser.strict_types()?;
    }
    parser.skip_trivia();
    if parser.at_end() || parser.closing_tag() {
        return Ok(Returned::Nothing);
    }
    if !parser.keyword(b"return") {
        return Err(parser.error("only `return <array>;` is supported"));
    }
    parser.skip_trivia();
    let value = if parser.peek() == Some(b';') {
        Value::Null
    } else {
        parser.expression()?
    };
    parser.skip_trivia();
    if !parser.eat(b';') && !parser.closing_tag() {
        return Err(parser.error("expected `;`"));
    }
    parser.skip_trivia();
    let _ = parser.closing_tag();
    Ok(Returned::Value(value))
}

/// The call that code exported by var-exporter < 8.1 returns.
const LEGACY_HYDRATE: &[u8] = b"Symfony\\Component\\VarExporter\\Internal\\Hydrator::hydrate(";

/// What `include` of a file of code that `VarExporter::export()` wrote
/// returns (`<?php return <code>;`): `Err` with what PHP throws, such as
/// var-exporter's `LogicException` for code exported before 8.1.
///
/// # Errors
///
/// [`Unsupported`] for PHP code this reader does not run.
pub fn include_exported(source: &[u8]) -> Result<Result<Value, Exception>, Unsupported> {
    let mut parser = Parser::new(source);
    parser.open_tag()?;
    parser.skip_trivia();
    if !parser.keyword(b"return") {
        return Err(parser.error("only `return <exported value>;` is supported"));
    }
    parser.skip_trivia();
    let rest = parser.rest();
    if rest
        .strip_prefix(b"\\")
        .unwrap_or(rest)
        .starts_with(LEGACY_HYDRATE)
    {
        // Its arguments only clone empty objects: the call throws
        return Ok(legacy_hydrate().map(|()| Value::Null));
    }
    let value = match parser.deepclone_payload() {
        Some(payload) => match deep_clone::from_array(&payload?) {
            Ok(value) => value,
            Err(error) => return Ok(Err(Exception::from(error))),
        },
        None => parser.expression()?,
    };
    parser.skip_trivia();
    if !parser.eat(b';') {
        return Err(parser.error("expected `;`"));
    }
    Ok(Ok(value))
}

/// A reader of PHP data syntax over a file's bytes, at a position.
#[derive(Debug, Clone)]
pub struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    /// `__FILE__`, when the source is a file's.
    file: Option<&'a [u8]>,
    /// Inside the payload of a `\deepclone_from_array()` call, which can
    /// name enum cases.
    exported: bool,
}

impl<'a> Parser<'a> {
    /// A parser at the start of `src`.
    pub const fn new(src: &'a [u8]) -> Self {
        Self {
            src,
            pos: 0,
            file: None,
            exported: false,
        }
    }

    /// The bytes after the position starts with `text`: moves past it.
    pub fn eat_bytes(&mut self, text: &[u8]) -> bool {
        if self.rest().starts_with(text) {
            self.pos += text.len();
            true
        } else {
            false
        }
    }

    /// An error at the position.
    pub fn error(&self, message: &str) -> Unsupported {
        let before = &self.src[..self.pos.min(self.src.len())];
        #[expect(
            clippy::naive_bytecount,
            reason = "an error path; no dependency for it"
        )]
        let line = before.iter().filter(|&&c| c == b'\n').count() + 1;
        let column = before.iter().rev().take_while(|&&c| c != b'\n').count() + 1;
        Unsupported {
            line,
            column,
            message: format!("unsupported PHP in a data file: {message}"),
        }
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.src.len()
    }

    pub fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn rest(&self) -> &[u8] {
        self.src.get(self.pos..).unwrap_or_default()
    }

    pub fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    pub fn open_tag(&mut self) -> Result<(), Unsupported> {
        let rest = self.rest();
        if rest.len() >= 5
            && rest[..5].eq_ignore_ascii_case(b"<?php")
            && rest.get(5).is_none_or(u8::is_ascii_whitespace)
        {
            self.pos += 5;
            return Ok(());
        }
        Err(self.error("the file must start with `<?php`"))
    }

    pub fn closing_tag(&mut self) -> bool {
        if self.rest().starts_with(b"?>") {
            self.pos += 2;
            // a single new line after it is part of the tag; what
            // follows is output, which a data file must not have
            return true;
        }
        false
    }

    /// Whitespace and comments.
    pub fn skip_trivia(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() => self.pos += 1,
                Some(b'#') if self.src.get(self.pos + 1) != Some(&b'[') => self.line_comment(),
                Some(b'/') if self.src.get(self.pos + 1) == Some(&b'/') => self.line_comment(),
                Some(b'/') if self.src.get(self.pos + 1) == Some(&b'*') => {
                    let end = self.src[self.pos + 2..]
                        .windows(2)
                        .position(|w| w == b"*/")
                        .map_or(self.src.len(), |at| self.pos + 2 + at + 2);
                    self.pos = end;
                }
                _ => return,
            }
        }
    }

    /// A `//` or `#` comment: up to the end of the line or a `?>`.
    fn line_comment(&mut self) {
        while let Some(c) = self.peek() {
            if c == b'\n' || self.rest().starts_with(b"?>") {
                return;
            }
            self.pos += 1;
        }
    }

    /// A case-insensitive keyword not followed by a name character.
    pub fn keyword(&mut self, word: &[u8]) -> bool {
        let rest = self.rest();
        if rest.len() >= word.len()
            && rest[..word.len()].eq_ignore_ascii_case(word)
            && !rest.get(word.len()).is_some_and(|&c| is_name_char(c))
        {
            self.pos += word.len();
            return true;
        }
        false
    }

    /// A case-sensitive constant name (`NAN`, `INF`, which `var_export()`
    /// writes for those floats) not followed by a name character.
    fn constant(&mut self, name: &[u8]) -> bool {
        let rest = self.rest();
        if rest.starts_with(name) && !rest.get(name.len()).is_some_and(|&c| is_name_char(c)) {
            self.pos += name.len();
            return true;
        }
        false
    }

    /// The payload of `\deepclone_from_array([...], null, true)`, the call
    /// `VarExporter::export()` writes for a value with objects (build it
    /// with [`crate::deep_clone::from_array`]); `None`, the position kept,
    /// when the call is not there.
    pub fn deepclone_payload(&mut self) -> Option<Result<PhpArray, Unsupported>> {
        self.skip_trivia();
        if !self.eat_bytes(b"\\deepclone_from_array") {
            return None;
        }
        Some(self.deepclone_arguments())
    }

    fn deepclone_arguments(&mut self) -> Result<PhpArray, Unsupported> {
        self.skip_trivia();
        if !self.eat(b'(') {
            return Err(self.error("expected `(`"));
        }
        let exported = std::mem::replace(&mut self.exported, true);
        let payload = self.expression();
        self.exported = exported;
        let Value::Array(payload) = payload? else {
            return Err(self.error("deepclone_from_array() takes an array"));
        };
        for word in [&b","[..], b"null", b",", b"true", b")"] {
            self.skip_trivia();
            if !self.eat_bytes(word) {
                return Err(self.error(&format!("expected `{}`", String::from_utf8_lossy(word))));
            }
        }
        Ok(payload)
    }

    /// `declare(strict_types=1);`, if it is there.
    fn strict_types(&mut self) -> Result<(), Unsupported> {
        self.skip_trivia();
        if !self.keyword(b"declare") {
            return Ok(());
        }
        for word in [&b"("[..], b"strict_types", b"="] {
            self.skip_trivia();
            if !self.eat_bytes(word) {
                return Err(self.error("only `declare(strict_types=1);` is supported"));
            }
        }
        self.skip_trivia();
        if !self.eat(b'0') && !self.eat(b'1') {
            return Err(self.error("strict_types must be 0 or 1"));
        }
        for c in *b");" {
            self.skip_trivia();
            if !self.eat(c) {
                return Err(self.error("only `declare(strict_types=1);` is supported"));
            }
        }
        Ok(())
    }

    /// `__DIR__`, `__FILE__` or a `dirname(...)` call, in a file.
    fn path(&mut self) -> Option<Result<Value, Unsupported>> {
        let file = self.file?;
        if self.keyword(b"__FILE__") {
            return Some(Ok(Value::from(PhpString::from(file))));
        }
        if self.keyword(b"__DIR__") {
            return Some(Ok(Value::from(PhpString::from(dirname(file)))));
        }
        let start = self.pos;
        self.eat(b'\\');
        if self.keyword(b"dirname") {
            return Some(self.dirname());
        }
        self.pos = start;
        None
    }

    /// `\App\Suit::Hearts` in exported code, for an enum that
    /// [`deep_clone::register_enum`] declares.
    fn enum_case(&mut self) -> Option<Result<Value, Unsupported>> {
        if !self.exported || self.peek() != Some(b'\\') {
            return None;
        }
        let rest = self.src.get(self.pos + 1..)?;
        let end = rest
            .iter()
            .position(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'\\' | b':' | 0x80..)))
            .unwrap_or(rest.len());
        let (class, name) = std::str::from_utf8(rest.get(..end)?)
            .ok()?
            .split_once("::")?;
        let case = deep_clone::enum_case(class, name)?;
        self.pos += 1 + end;
        Some(Ok(case))
    }

    fn dirname(&mut self) -> Result<Value, Unsupported> {
        self.skip_trivia();
        if !self.eat(b'(') {
            return Err(self.error("expected `(` after `dirname`"));
        }
        let Value::String(path) = self.expression()? else {
            return Err(self.error("dirname() takes a string"));
        };
        self.skip_trivia();
        let mut levels = 1;
        if self.eat(b',') {
            self.skip_trivia();
            if self.peek() != Some(b')') {
                levels = match self.expression()? {
                    Value::Int(levels) if levels > 0 => {
                        usize::try_from(levels).unwrap_or(usize::MAX)
                    }
                    _ => return Err(self.error("dirname() takes a number of levels from 1")),
                };
                self.skip_trivia();
                self.eat(b',');
                self.skip_trivia();
            }
        }
        if !self.eat(b')') {
            return Err(self.error("expected `)`"));
        }
        Ok(Value::from(PhpString::from(dirname_levels(
            path.as_bytes(),
            levels,
        ))))
    }

    /// An expression: a literal, an array, or string literals joined with
    /// `.`.
    pub fn expression(&mut self) -> Result<Value, Unsupported> {
        let mut value = self.term()?;
        loop {
            self.skip_trivia();
            // concatenation of string literals
            if self.peek() == Some(b'.')
                && !self.src.get(self.pos + 1).is_some_and(u8::is_ascii_digit)
            {
                self.pos += 1;
                self.skip_trivia();
                let start = self.pos;
                let right = self.term()?;
                let (Value::String(a), Value::String(b)) = (&value, &right) else {
                    self.pos = start;
                    return Err(self.error("`.` joins string literals only"));
                };
                value = Value::from(php2rs_compatibility_tools::value::PhpString::from(
                    [a.as_bytes(), b.as_bytes()].concat(),
                ));
                continue;
            }
            return Ok(value);
        }
    }

    fn term(&mut self) -> Result<Value, Unsupported> {
        self.skip_trivia();
        match self.peek() {
            Some(b'[') => {
                self.pos += 1;
                self.array(b']')
            }
            Some(b'\'') => self.single_quoted(),
            Some(b'"') => self.double_quoted(),
            Some(b'-' | b'+') => {
                let negative = self.peek() == Some(b'-');
                self.pos += 1;
                self.skip_trivia();
                let number = if self.constant(b"INF") {
                    Value::Float(f64::INFINITY)
                } else {
                    self.number()?
                };
                match number {
                    Value::Int(i) if negative => Ok(i
                        .checked_neg()
                        .map_or(Value::Float(-9_223_372_036_854_775_808.0), Value::Int)),
                    Value::Float(f) if negative => Ok(Value::Float(-f)),
                    v => Ok(v),
                }
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => self.number(),
            _ => {
                if self.keyword(b"true") {
                    Ok(Value::Bool(true))
                } else if self.keyword(b"false") {
                    Ok(Value::Bool(false))
                } else if self.keyword(b"null") {
                    Ok(Value::Null)
                } else if self.constant(b"NAN") {
                    Ok(Value::Float(f64::NAN))
                } else if self.constant(b"INF") {
                    Ok(Value::Float(f64::INFINITY))
                } else if self.keyword(b"array") {
                    self.skip_trivia();
                    if !self.eat(b'(') {
                        return Err(self.error("expected `(` after `array`"));
                    }
                    self.array(b')')
                } else {
                    self.path().or_else(|| self.enum_case()).unwrap_or_else(|| {
                        Err(self.error("only literals and arrays are supported"))
                    })
                }
            }
        }
    }

    fn array(&mut self, close: u8) -> Result<Value, Unsupported> {
        let mut array = PhpArray::new();
        loop {
            self.skip_trivia();
            if self.eat(close) {
                return Ok(Value::Array(array));
            }
            let first = self.expression()?;
            self.skip_trivia();
            if self.rest().starts_with(b"=>") {
                self.pos += 2;
                let key_at = self.pos;
                let value = self.expression()?;
                let key = to_key(&first).ok_or_else(|| {
                    Parser {
                        pos: key_at,
                        ..self.clone()
                    }
                    .error("an array key must be a string, an integer, a boolean or null")
                })?;
                array.insert(key, value);
            } else if array.push(first).is_err() {
                return Err(self.error("no next array index"));
            }
            self.skip_trivia();
            if self.eat(b',') {
                continue;
            }
            if self.eat(close) {
                return Ok(Value::Array(array));
            }
            return Err(self.error("expected `,` or the end of the array"));
        }
    }

    fn number(&mut self) -> Result<Value, Unsupported> {
        let start = self.pos;
        let rest = self.rest();
        let mut len = 0;
        while let Some(&c) = rest.get(len) {
            let exponent_sign = matches!(c, b'+' | b'-')
                && len > 0
                && matches!(rest[len - 1], b'e' | b'E')
                && !rest.starts_with(b"0x")
                && !rest.starts_with(b"0X");
            if !(c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || exponent_sign) {
                break;
            }
            len += 1;
        }
        let text: String = String::from_utf8_lossy(&rest[..len]).replace('_', "");
        self.pos += len;
        let parsed = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"))
        {
            i64::from_str_radix(hex, 16).ok().map(Value::Int)
        } else if let Some(bin) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
            i64::from_str_radix(bin, 2).ok().map(Value::Int)
        } else if text.contains(['.', 'e', 'E']) {
            text.parse::<f64>().ok().map(Value::Float)
        } else if let Some(oct) = text
            .strip_prefix("0o")
            .or_else(|| text.strip_prefix("0O"))
            .or_else(|| (text.len() > 1 && text.starts_with('0')).then(|| &text[1..]))
        {
            i64::from_str_radix(oct, 8).ok().map(Value::Int)
        } else {
            match text.parse::<i64>() {
                Ok(i) => Some(Value::Int(i)),
                Err(_) => text.parse::<f64>().ok().map(Value::Float),
            }
        };
        parsed.ok_or_else(|| {
            Parser {
                pos: start,
                ..*self
            }
            .error("not a number literal")
        })
    }

    fn single_quoted(&mut self) -> Result<Value, Unsupported> {
        let start = self.pos;
        self.pos += 1;
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.pos += 1;
            match c {
                b'\'' => {
                    return Ok(Value::from(
                        php2rs_compatibility_tools::value::PhpString::from(out),
                    ));
                }
                b'\\' if matches!(self.peek(), Some(b'\'' | b'\\')) => {
                    out.push(self.src[self.pos]);
                    self.pos += 1;
                }
                c => out.push(c),
            }
        }
        Err(Parser {
            pos: start,
            ..*self
        }
        .error("unterminated string"))
    }

    fn double_quoted(&mut self) -> Result<Value, Unsupported> {
        let start = self.pos;
        self.pos += 1;
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            match c {
                b'"' => {
                    self.pos += 1;
                    return Ok(Value::from(
                        php2rs_compatibility_tools::value::PhpString::from(out),
                    ));
                }
                b'$' if self.src.get(self.pos + 1).is_some_and(|&n| {
                    n == b'{' || n.is_ascii_alphabetic() || n == b'_' || n >= 0x80
                }) =>
                {
                    return Err(self.error("string interpolation is not supported"));
                }
                b'{' if self.src.get(self.pos + 1) == Some(&b'$') => {
                    return Err(self.error("string interpolation is not supported"));
                }
                b'\\' => {
                    self.pos += 1;
                    self.escape(&mut out)?;
                }
                c => {
                    out.push(c);
                    self.pos += 1;
                }
            }
        }
        Err(Parser {
            pos: start,
            ..*self
        }
        .error("unterminated string"))
    }

    /// The escape after a `\` in a double-quoted string.
    fn escape(&mut self, out: &mut Vec<u8>) -> Result<(), Unsupported> {
        let Some(c) = self.peek() else {
            out.push(b'\\');
            return Ok(());
        };
        let simple = match c {
            b'n' => Some(b'\n'),
            b't' => Some(b'\t'),
            b'r' => Some(b'\r'),
            b'v' => Some(0x0b),
            b'e' => Some(0x1b),
            b'f' => Some(0x0c),
            b'\\' => Some(b'\\'),
            b'$' => Some(b'$'),
            b'"' => Some(b'"'),
            _ => None,
        };
        if let Some(byte) = simple {
            out.push(byte);
            self.pos += 1;
            return Ok(());
        }
        if (b'0'..=b'7').contains(&c) {
            let digits: Vec<u8> = self
                .rest()
                .iter()
                .take(3)
                .take_while(|d| (b'0'..=b'7').contains(d))
                .copied()
                .collect();
            self.pos += digits.len();
            let value = digits
                .iter()
                .fold(0u32, |acc, d| acc * 8 + u32::from(d - b'0'));
            out.push((value & 0xff) as u8);
            return Ok(());
        }
        if c == b'x'
            && self
                .src
                .get(self.pos + 1)
                .is_some_and(u8::is_ascii_hexdigit)
        {
            self.pos += 1;
            let digits: Vec<u8> = self
                .rest()
                .iter()
                .take(2)
                .take_while(|d| d.is_ascii_hexdigit())
                .copied()
                .collect();
            self.pos += digits.len();
            let text = String::from_utf8_lossy(&digits).into_owned();
            out.push(u8::from_str_radix(&text, 16).unwrap_or(0));
            return Ok(());
        }
        if c == b'u' && self.src.get(self.pos + 1) == Some(&b'{') {
            let open = self.pos;
            let Some(close) = self.rest().iter().position(|&d| d == b'}') else {
                return Err(self.error("invalid \\u{} escape"));
            };
            let hex = String::from_utf8_lossy(&self.src[open + 2..open + close]).into_owned();
            let ch = u32::from_str_radix(&hex, 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| self.error("invalid \\u{} escape"))?;
            let mut buf = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            self.pos = open + close + 1;
            return Ok(());
        }
        // an unknown escape keeps its backslash
        out.push(b'\\');
        Ok(())
    }
}

/// PHP's `dirname($path, $levels)`.
fn dirname_levels(path: &[u8], levels: usize) -> Vec<u8> {
    let mut path = path.to_vec();
    for _ in 0..levels {
        let parent = dirname(&path);
        if parent == path {
            break;
        }
        path = parent;
    }
    path
}

fn is_name_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The array key PHP makes of a literal.
fn to_key(value: &Value) -> Option<Key> {
    match value {
        Value::String(s) => Some(Key::from_bytes(s.as_bytes())),
        Value::Int(i) => Some(Key::Int(*i)),
        Value::Bool(b) => Some(Key::Int(i64::from(*b))),
        Value::Null => Some(Key::from_bytes(b"")),
        #[expect(clippy::cast_possible_truncation, reason = "PHP truncates a float key")]
        Value::Float(f) => Some(Key::Int(*f as i64)),
        Value::Array(_) | Value::Object(_) | Value::Resource(_) => None,
    }
}
