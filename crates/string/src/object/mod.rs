//! The strings as PHP objects.
//!
//! `UnicodeString`, `CodePointString` and `ByteString` as PHP objects whose
//! public methods a program calls by name: PHP-style code of an application,
//! and templates with Twig's `u` filter (twig/string-extra). This module
//! checks and coerces the arguments of each call as PHP does for the declared
//! parameters ([`methods`]) and turns what the method returns into PHP
//! values: a string result is a new object of the class, as `static` is
//! upstream.
//!
//! Upstream: symfony/string UnicodeString.php AbstractUnicodeString.php AbstractString.php CodePointString.php ByteString.php

mod arguments;
pub mod methods;

use std::cmp::Ordering;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::args::Parameter;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, compare, ops,
};

use self::arguments as php;
use self::methods::{BYTE, CODE_POINT, Method, Param, UNICODE};
use crate::{
    AbstractString, ByteString, CodePointString, Needle, Replacement, TruncateMode, UnicodeString,
    Wrapped,
};

/// `Symfony\Component\String\TruncateMode`.
pub const TRUNCATE_MODE: &str = "Symfony\\Component\\String\\TruncateMode";

/// `PREG_SPLIT_OFFSET_CAPTURE`.
const SPLIT_OFFSET_CAPTURE: i64 = 4;

/// A string of one of the three classes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Str {
    Unicode(UnicodeString),
    CodePoint(CodePointString),
    Byte(ByteString),
}

/// `$body` with `$s` bound to the string, whatever its class.
macro_rules! each {
    ($str:expr, $s:ident => $body:expr) => {
        match $str {
            Str::Unicode($s) => $body,
            Str::CodePoint($s) => $body,
            Str::Byte($s) => $body,
        }
    };
}

impl From<UnicodeString> for Str {
    fn from(s: UnicodeString) -> Self {
        Self::Unicode(s)
    }
}

impl From<CodePointString> for Str {
    fn from(s: CodePointString) -> Self {
        Self::CodePoint(s)
    }
}

impl From<ByteString> for Str {
    fn from(s: ByteString) -> Self {
        Self::Byte(s)
    }
}

impl Str {
    /// The class name.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Unicode(_) => UNICODE,
            Self::CodePoint(_) => CODE_POINT,
            Self::Byte(_) => BYTE,
        }
    }

    /// The class's public methods.
    #[must_use]
    pub const fn methods(&self) -> &'static [Method] {
        match self {
            Self::Unicode(_) => methods::UNICODE_STRING,
            Self::CodePoint(_) => methods::CODE_POINT_STRING,
            Self::Byte(_) => methods::BYTE_STRING,
        }
    }

    /// The string.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        each!(self, s => s.as_bytes())
    }

    /// `new static($string)`: a string of the same class.
    fn create(&self, string: &[u8]) -> Result<Self, Thrown> {
        Ok(match self {
            Self::Unicode(_) => UnicodeString::create(string).map_err(thrown)?.into(),
            Self::CodePoint(_) => CodePointString::create(string).map_err(thrown)?.into(),
            Self::Byte(_) => ByteString::create(string).map_err(thrown)?.into(),
        })
    }
}

/// A symfony/string exception as the PHP exception it is.
pub fn thrown(error: crate::Error) -> Thrown {
    use crate::Error;
    let (class, message) = match error {
        Error::InvalidArgument(e) => (
            "Symfony\\Component\\String\\Exception\\InvalidArgumentException",
            e.0,
        ),
        Error::Runtime(e) => (
            "Symfony\\Component\\String\\Exception\\RuntimeException",
            e.0,
        ),
        // a native function's \ValueError or \TypeError, uncaught upstream
        Error::Php(m) => ("ValueError", m),
        // what the port does not reproduce (docs/differences.md)
        Error::Unsupported(m) | Error::Logic(m) => ("LogicException", m),
    };
    Thrown::new(class, message.into_bytes(), 0)
}

/// A string object, as PHP holds it: `__construct()` and
/// `__unserialize()` change it in place.
#[derive(Debug)]
pub struct StringObject(RwLock<Str>);

impl StringObject {
    #[must_use]
    pub fn new(string: impl Into<Str>) -> Self {
        Self(RwLock::new(string.into()))
    }

    /// The object as a PHP value.
    #[must_use]
    pub fn value(string: impl Into<Str>) -> Value {
        Value::new_object(Self::new(string))
    }

    fn read(&self) -> RwLockReadGuard<'_, Str> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, string: Str) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = string;
    }

    /// The string it holds.
    #[must_use]
    pub fn get(&self) -> Str {
        self.read().clone()
    }

    /// The string of a string object, `None` for any other value.
    #[must_use]
    pub fn of(value: &Value) -> Option<Str> {
        match value {
            Value::Object(o) => o.downcast_ref::<Self>().map(Self::get),
            _ => None,
        }
    }
}

/// A call's argument, coerced to its parameter's type.
#[derive(Debug, Clone)]
enum Arg {
    Null,
    Int(i64),
    Bool(bool),
    Str(Vec<u8>),
    Array(PhpArray),
    Needle(Needle),
    Mode(TruncateMode),
    Mixed(Value),
}

/// The arguments of a call: one per declared parameter (`None` when not
/// passed), then the variadic ones.
struct Args {
    fixed: Vec<Option<Arg>>,
    rest: Vec<Arg>,
}

impl Args {
    fn get(&self, i: usize) -> Option<&Arg> {
        self.fixed.get(i).and_then(Option::as_ref)
    }

    fn int(&self, i: usize, default: i64) -> i64 {
        match self.get(i) {
            Some(Arg::Int(v)) => *v,
            _ => default,
        }
    }

    fn opt_int(&self, i: usize) -> Option<i64> {
        match self.get(i) {
            Some(Arg::Int(v)) => Some(*v),
            _ => None,
        }
    }

    fn bool(&self, i: usize, default: bool) -> bool {
        match self.get(i) {
            Some(Arg::Bool(v)) => *v,
            _ => default,
        }
    }

    fn bytes(&self, i: usize, default: &[u8]) -> Vec<u8> {
        match self.get(i) {
            Some(Arg::Str(v)) => v.clone(),
            _ => default.to_vec(),
        }
    }

    /// A `string $locale` parameter.
    fn locale(&self, i: usize) -> String {
        String::from_utf8_lossy(&self.bytes(i, b"")).into_owned()
    }

    fn opt_bytes(&self, i: usize) -> Option<Vec<u8>> {
        match self.get(i) {
            Some(Arg::Str(v)) => Some(v.clone()),
            _ => None,
        }
    }

    fn array(&self, i: usize) -> PhpArray {
        match self.get(i) {
            Some(Arg::Array(v)) => v.clone(),
            _ => PhpArray::new(),
        }
    }

    fn needle(&self, i: usize) -> Needle {
        match self.get(i) {
            Some(Arg::Needle(n)) => n.clone(),
            Some(Arg::Str(s)) => Needle::One(s.clone()),
            _ => Needle::One(Vec::new()),
        }
    }

    fn mode(&self, i: usize) -> TruncateMode {
        match self.get(i) {
            Some(Arg::Mode(m)) => *m,
            _ => TruncateMode::Char,
        }
    }

    fn mixed(&self, i: usize) -> Value {
        match self.get(i) {
            Some(Arg::Mixed(v)) => v.clone(),
            _ => Value::Null,
        }
    }

    fn rest_bytes(&self) -> Vec<Vec<u8>> {
        self.rest
            .iter()
            .filter_map(|a| match a {
                Arg::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect()
    }

    fn rest_ints(&self) -> Vec<i64> {
        self.rest
            .iter()
            .filter_map(|a| match a {
                Arg::Int(i) => Some(*i),
                _ => None,
            })
            .collect()
    }
}

/// `string|iterable` (`Traversable|array|string`): an array or a
/// `Traversable` gives its values, each `(string)`-cast; anything else
/// converts as a `string` parameter.
fn needle(value: &Value) -> Option<Result<Needle, Thrown>> {
    if let Some(values) = php::values(value) {
        return Some(values.and_then(|values| {
            values
                .iter()
                .map(php::cast)
                .collect::<Result<Vec<_>, _>>()
                .map(Needle::Many)
        }));
    }
    php::string(value).map(|s| Ok(Needle::One(s)))
}

/// The argument `value` for the parameter `param` (number `position`) of
/// `function`, coerced as PHP does in coercive typing mode.
fn coerce(function: &str, position: usize, param: &Param, value: &Value) -> Result<Arg, Thrown> {
    let arg = match param.ty {
        "?int" | "?string" if value.is_null() => Some(Arg::Null),
        "int" | "?int" => php::int(value).map(Arg::Int),
        "string" | "?string" => php::string(value).map(Arg::Str),
        "bool" => php::bool(value).map(Arg::Bool),
        "array" => match value {
            Value::Array(a) => Some(Arg::Array(a.clone())),
            _ => None,
        },
        "" => Some(Arg::Mixed(value.clone())),
        "callable|string" => match value {
            Value::Array(_) | Value::Object(_) if php::string(value).is_none() => {
                return Err(Thrown::new(
                    "LogicException",
                    format!(
                        "{function}(): a callable replacement that is not a \\Closure is not supported by this port"
                    ),
                    0,
                ));
            }
            _ => php::string(value).map(Arg::Str),
        },
        ty if ty.starts_with("Traversable|") => match needle(value) {
            Some(n) => Some(Arg::Needle(n?)),
            None => None,
        },
        ty if ty.starts_with(TRUNCATE_MODE) => match value {
            Value::Object(o) if o.class() == TRUNCATE_MODE => o
                .downcast_ref::<EnumCase>()
                .and_then(|case| match case.name() {
                    "Char" => Some(Arg::Mode(TruncateMode::Char)),
                    "WordBefore" => Some(Arg::Mode(TruncateMode::WordBefore)),
                    "WordAfter" => Some(Arg::Mode(TruncateMode::WordAfter)),
                    _ => None,
                }),
            _ => php::bool(value).map(|b| Arg::Mode(TruncateMode::from(b))),
        },
        _ => Some(Arg::Mixed(value.clone())),
    };
    arg.ok_or_else(|| {
        php::type_error(
            function,
            position,
            (!param.variadic).then_some(param.name),
            param.ty,
            value,
        )
    })
}

/// The arguments of a call of `method`, in order: each coerced, or the
/// `ArgumentCountError` for the first required one missing.
fn bind(method: &Method, arguments: &[Value]) -> Result<Args, Thrown> {
    let function = format!("{}::{}", method.class, method.name);
    let mut fixed = Vec::new();
    let mut rest = Vec::new();
    for (i, param) in method.params.iter().enumerate() {
        if param.variadic {
            for (j, value) in arguments.iter().enumerate().skip(i) {
                rest.push(coerce(&function, j + 1, param, value)?);
            }
            break;
        }
        match arguments.get(i) {
            Some(value) => fixed.push(Some(coerce(&function, i + 1, param, value)?)),
            None if param.default.is_none() => {
                let required = method.required();
                let exactly = method
                    .params
                    .iter()
                    .all(|p| p.default.is_none() && !p.variadic);
                return Err(php::too_few(&function, arguments.len(), required, exactly));
            }
            None => fixed.push(None),
        }
    }
    Ok(Args { fixed, rest })
}

fn bytes_value(bytes: impl Into<PhpString>) -> Value {
    Value::String(bytes.into())
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn objects<S: Into<Str>>(strings: Vec<S>) -> Value {
    list(strings.into_iter().map(StringObject::value))
}

fn index(i: Option<usize>) -> Value {
    i.and_then(|i| i64::try_from(i).ok())
        .map_or(Value::Null, Value::Int)
}

fn length(n: usize) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

fn slices(values: &[Vec<u8>]) -> Vec<&[u8]> {
    values.iter().map(Vec::as_slice).collect()
}

fn encoding(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

/// `AbstractString::unwrap($values)`: string objects back to strings,
/// in nested arrays too.
fn unwrap_values(values: &PhpArray) -> PhpArray {
    let mut out = values.clone();
    for (key, value) in values.iter() {
        let new = match value {
            Value::Object(_) => match StringObject::of(value) {
                Some(s) => bytes_value(s.as_bytes().to_vec()),
                None => continue,
            },
            Value::Array(a) => Value::Array(unwrap_values(a)),
            _ => continue,
        };
        out.insert(key.clone(), new);
    }
    out
}

fn wrapped<S: AbstractString + Into<Str>>(values: Vec<(Key, Wrapped<S>)>) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in values {
        let value = match value {
            Wrapped::String(s) => StringObject::value(s),
            Wrapped::Array(a) => Value::Array(wrapped(a)),
            Wrapped::Other(v) => v,
        };
        out.insert(key, value);
    }
    out
}

/// `static::wrap($values)` for the class of `str`.
fn wrap_values(str: &Str, values: &PhpArray) -> Result<Value, Thrown> {
    Ok(Value::Array(match str {
        Str::Unicode(_) => wrapped(UnicodeString::wrap(values).map_err(thrown)?),
        Str::CodePoint(_) => wrapped(CodePointString::wrap(values).map_err(thrown)?),
        Str::Byte(_) => wrapped(ByteString::wrap(values).map_err(thrown)?),
    }))
}

/// A method that returns a new string of the same class.
fn same<S: Into<Str>>(result: Result<S, crate::Error>) -> Result<Value, Thrown> {
    result.map(StringObject::value).map_err(thrown)
}

/// `split()`: the chunks, or with `PREG_SPLIT_OFFSET_CAPTURE` each chunk
/// with its offset.
fn split<S: AbstractString + Into<Str>>(s: &S, args: &Args) -> Result<Value, Thrown> {
    let delimiter = args.bytes(0, b"");
    let limit = args.opt_int(1);
    match args.opt_int(2) {
        Some(flags) if flags & SPLIT_OFFSET_CAPTURE != 0 => {
            let chunks = s.split_offsets(&delimiter, limit, flags).map_err(thrown)?;
            Ok(list(chunks.into_iter().map(|(chunk, offset)| {
                list([StringObject::value(chunk), Value::Int(offset)])
            })))
        }
        flags => Ok(objects(s.split(&delimiter, limit, flags).map_err(thrown)?)),
    }
}

/// The methods every class has, from `AbstractString` and the classes'
/// own versions of them.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per method, as the PHP classes list them"
)]
fn common<S: AbstractString + Into<Str>>(
    s: &S,
    name: &str,
    args: &Args,
) -> Option<Result<Value, Thrown>> {
    let int = |i| args.int(i, 0);
    let value = match name {
        "after" => Ok(StringObject::value(s.after(
            args.needle(0),
            args.bool(1, false),
            int(2),
        ))),
        "afterLast" => Ok(StringObject::value(s.after_last(
            args.needle(0),
            args.bool(1, false),
            int(2),
        ))),
        "before" => Ok(StringObject::value(s.before(
            args.needle(0),
            args.bool(1, false),
            int(2),
        ))),
        "beforeLast" => Ok(StringObject::value(s.before_last(
            args.needle(0),
            args.bool(1, false),
            int(2),
        ))),
        "append" => same(s.append(&slices(&args.rest_bytes()))),
        "prepend" => same(s.prepend(&slices(&args.rest_bytes()))),
        "bytesAt" => Ok(list(
            s.bytes_at(int(0))
                .into_iter()
                .map(|b| Value::Int(i64::from(b))),
        )),
        "camel" => same(s.camel()),
        "chunk" => s.chunk(args.int(0, 1)).map(objects).map_err(thrown),
        "collapseWhitespace" => Ok(StringObject::value(s.collapse_whitespace())),
        "containsAny" => Ok(Value::Bool(s.contains_any(args.needle(0)))),
        "endsWith" => Ok(Value::Bool(s.ends_with(args.needle(0)))),
        "startsWith" => Ok(Value::Bool(s.starts_with(args.needle(0)))),
        "equalsTo" => Ok(Value::Bool(s.equals_to(args.needle(0)))),
        "ensureEnd" => same(s.ensure_end(args.bytes(0, b""))),
        "ensureStart" => same(s.ensure_start(args.bytes(0, b""))),
        "ignoreCase" => Ok(StringObject::value(s.ignore_case())),
        "indexOf" => Ok(index(s.index_of(args.needle(0), int(1)))),
        "indexOfLast" => Ok(index(s.index_of_last(args.needle(0), int(1)))),
        "isEmpty" => Ok(Value::Bool(s.is_empty())),
        "join" => {
            let strings = args
                .array(0)
                .values()
                .map(php::cast)
                .collect::<Result<Vec<_>, _>>();
            match strings {
                Ok(strings) => same(s.join(&slices(&strings), args.opt_bytes(1).as_deref())),
                Err(e) => Err(e),
            }
        }
        "jsonSerialize" | "toString" | "__toString" => Ok(bytes_value(s.as_bytes().to_vec())),
        "kebab" => same(s.kebab()),
        "pascal" => same(s.pascal()),
        "length" => Ok(length(s.length())),
        "lower" => Ok(StringObject::value(s.lower())),
        "upper" => Ok(StringObject::value(s.upper())),
        "match" => s
            .matches(&args.bytes(0, b""), int(1), int(2))
            .map_err(thrown),
        "padBoth" => same(s.pad_both(int(0), &args.bytes(1, b" "))),
        "padEnd" => same(s.pad_end(int(0), &args.bytes(1, b" "))),
        "padStart" => same(s.pad_start(int(0), &args.bytes(1, b" "))),
        "repeat" => same(s.repeat(int(0))),
        "replace" => same(s.replace(&args.bytes(0, b""), &args.bytes(1, b""))),
        "replaceMatches" => {
            let to = args.bytes(1, b"");
            same(s.replace_matches(&args.bytes(0, b""), Replacement::Text(&to)))
        }
        "reverse" => Ok(StringObject::value(s.reverse())),
        "slice" => Ok(StringObject::value(s.slice(int(0), args.opt_int(1)))),
        "snake" => same(s.snake()),
        "splice" => same(s.splice(&args.bytes(0, b""), int(1), args.opt_int(2))),
        "split" => split(s, args),
        "title" => same(s.title(args.bool(0, false))),
        "trim" => same(s.trim(args.opt_bytes(0).as_deref())),
        "trimEnd" => same(s.trim_end(args.opt_bytes(0).as_deref())),
        "trimStart" => same(s.trim_start(args.opt_bytes(0).as_deref())),
        "trimPrefix" | "trimSuffix" => {
            let affix = args.mixed(0);
            let affix = match php::values(&affix) {
                Some(values) => values.and_then(|values| {
                    values
                        .iter()
                        .map(|v| {
                            StringObject::of(v)
                                .map_or_else(|| php::cast(v), |s| Ok(s.as_bytes().to_vec()))
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map(Needle::Many)
                }),
                None => StringObject::of(&affix)
                    .map_or_else(|| php::cast(&affix), |s| Ok(s.as_bytes().to_vec()))
                    .map(Needle::One),
            };
            match affix {
                Ok(affix) if name == "trimPrefix" => same(s.trim_prefix(affix)),
                Ok(affix) => same(s.trim_suffix(affix)),
                Err(e) => Err(e),
            }
        }
        "truncate" => same(s.truncate(int(0), args.bytes(1, b""), args.mode(2))),
        "width" => Ok(length(s.width(args.bool(0, true)))),
        "wordwrap" => same(s.wordwrap(args.int(0, 75), args.bytes(1, b"\n"), args.bool(2, false))),
        "toByteString" => s
            .to_byte_string(args.opt_bytes(0).map(|n| encoding(&n)).as_deref())
            .map(StringObject::value)
            .map_err(thrown),
        "__serialize" => Ok(Value::Array(s.serialize())),
        "__clone" => Ok(Value::Null),
        _ => return None,
    };
    Some(value)
}

/// What `AbstractUnicodeString` adds (or `CodePointString`,
/// `UnicodeString` declare): the same for both Unicode classes.
macro_rules! unicode {
    ($s:expr, $name:expr, $args:expr, $class:ty) => {
        match $name {
            "codePointsAt" => Some(Ok(list(
                $s.code_points_at($args.int(0, 0))
                    .into_iter()
                    .map(|c| Value::Int(i64::from(c))),
            ))),
            "folded" => Some(Ok(StringObject::value(
                $s.folded_compat($args.bool(0, true)),
            ))),
            "normalize" => Some(same($s.normalize($args.int(0, 16)))),
            "ascii" => Some(same($s.ascii(&[]))),
            "localeLower" => Some(Ok(StringObject::value($s.locale_lower(&$args.locale(0))))),
            "localeUpper" => Some(Ok(StringObject::value($s.locale_upper(&$args.locale(0))))),
            "localeTitle" => Some(Ok(StringObject::value($s.locale_title(&$args.locale(0))))),
            "fromCodePoints" => Some(same(<$class>::from_code_points(&$args.rest_ints()))),
            "toCodePointString" => Some(same($s.to_code_point_string())),
            "toUnicodeString" => Some(same($s.to_unicode_string())),
            _ => None,
        }
    };
}

/// `$object->replaceMatches($fromRegexp, $to)` with a `\Closure` as `$to`,
/// which `call` calls; `None` when `$to` is something else or `object` is not
/// a string object.
pub fn replace_matches_with<E: From<Thrown>>(
    object: &Value,
    arguments: &[Value],
    call: impl FnMut(&[Value]) -> Result<Value, E>,
) -> Option<Result<Value, E>> {
    replace_matches(&StringObject::of(object)?, arguments, call)
}

fn replace_matches<E: From<Thrown>>(
    str: &Str,
    arguments: &[Value],
    call: impl FnMut(&[Value]) -> Result<Value, E>,
) -> Option<Result<Value, E>> {
    let method = methods::find(str.methods(), "replaceMatches")?;
    let [from_regexp, Value::Object(to), ..] = arguments else {
        return None;
    };
    if to.class() != "Closure" {
        return None;
    }
    let function = format!("{}::{}", method.class, method.name);
    let from_regexp = match coerce(&function, 1, &method.params[0], from_regexp) {
        Ok(Arg::Str(from_regexp)) => from_regexp,
        Ok(_) => return None,
        Err(e) => return Some(Err(e.into())),
    };
    Some({
        let unicode = !matches!(str, Str::Byte(_));
        each!(str, s => replace_with(s, &from_regexp, unicode, call))
    })
}

/// The `$m` that `preg_replace_callback()` gives: the groups by number and
/// name, without the unmatched ones at the end; the others are `''`.
fn matched_groups(groups: &[Option<&[u8]>], names: &[Option<Vec<u8>>]) -> PhpArray {
    let count = groups
        .iter()
        .rposition(Option::is_some)
        .map_or(0, |last| last + 1);
    let mut out = PhpArray::new();
    for (i, group) in groups[..count].iter().enumerate() {
        let group = bytes_value(group.unwrap_or_default().to_vec());
        if let Some(Some(name)) = names.get(i) {
            out.insert(Key::from_bytes(name), group.clone());
        }
        let _ = out.push(group);
    }
    out
}

fn invalid_argument(message: &str) -> Thrown {
    Thrown::new(
        "Symfony\\Component\\String\\Exception\\InvalidArgumentException",
        message,
        0,
    )
}

/// What a callback of `replaceMatches()` returned, as the replacement.
fn replacement(value: &Value, unicode: bool) -> Result<Vec<u8>, Thrown> {
    match value {
        // Invalid UTF-8 is refused by symfony-string
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        _ if unicode => Err(invalid_argument(
            "Replace callback must return a valid UTF-8 string.",
        )),
        Value::Array(_) => Err(invalid_argument("Array to string conversion")),
        value => php::cast(value),
    }
}

/// `replaceMatches()` with a callback.
fn replace_with<S: AbstractString + Into<Str>, E: From<Thrown>>(
    s: &S,
    from_regexp: &[u8],
    unicode: bool,
    mut call: impl FnMut(&[Value]) -> Result<Value, E>,
) -> Result<Value, E> {
    // A pattern that does not compile is symfony-string's error
    let names: Vec<Option<Vec<u8>>> = Pcre::new(from_regexp).map_or_else(
        |_| Vec::new(),
        |pcre| {
            pcre.group_names()
                .into_iter()
                .map(|name| name.map(<[u8]>::to_vec))
                .collect()
        },
    );
    let mut error = None;
    let mut callback = |groups: &[Option<&[u8]>]| {
        if error.is_some() {
            return Vec::new();
        }
        call(&[Value::Array(matched_groups(groups, &names))])
            .and_then(|to| Ok(replacement(&to, unicode)?))
            .unwrap_or_else(|e| {
                error = Some(e);
                Vec::new()
            })
    };
    let result = s.replace_matches(from_regexp, Replacement::Callback(&mut callback));
    match error {
        Some(e) => Err(e),
        None => Ok(same(result)?),
    }
}

impl StringObject {
    /// `$this->$name(...$arguments)` for a method of `method`'s table.
    fn call(&self, method: &Method, arguments: &[Value]) -> Result<Value, Thrown> {
        let str = self.get();
        let name = method.name;
        if name == "replaceMatches"
            && let Some(Value::Object(to)) = arguments.get(1)
        {
            let call = |groups: &[Value]| {
                to.call_method("__invoke", groups)
                    .unwrap_or_else(|| Err(invalid_argument("The callback cannot be called.")))
            };
            if let Some(result) = replace_matches(&str, arguments, call) {
                return result;
            }
        }
        let args = bind(method, arguments)?;
        match name {
            "__construct" => {
                let new = str.create(&args.bytes(0, b""))?;
                self.set(new);
                return Ok(Value::Null);
            }
            "__unserialize" => {
                let data = args.array(0);
                let string = data
                    .get(&Key::from("string"))
                    .or_else(|| data.get(&Key::from("\0*\0string")));
                let Some(Value::String(string)) = string else {
                    return Err(Thrown::new(
                        "BadMethodCallException",
                        format!("Cannot unserialize {}", method.class),
                        0,
                    ));
                };
                let new = str.create(string.as_bytes())?;
                self.set(new);
                return Ok(Value::Null);
            }
            "wrap" => return wrap_values(&str, &args.array(0)),
            "unwrap" => return Ok(Value::Array(unwrap_values(&args.array(0)))),
            _ => {}
        }
        let specific = match &str {
            Str::Unicode(s) => unicode!(s, name, args, UnicodeString),
            Str::CodePoint(s) => unicode!(s, name, args, CodePointString),
            Str::Byte(s) => match name {
                "folded" => Some(Ok(Self::value(s.folded()))),
                "isUtf8" => Some(Ok(Value::Bool(s.is_utf8()))),
                "fromRandom" => Some(same(ByteString::from_random(
                    args.int(0, 16),
                    args.opt_bytes(1).as_deref(),
                ))),
                "toCodePointString" => Some(same(s.to_code_point_string_from(
                    args.opt_bytes(0).map(|n| encoding(&n)).as_deref(),
                ))),
                "toUnicodeString" => Some(same(
                    s.to_unicode_string_from(args.opt_bytes(0).map(|n| encoding(&n)).as_deref()),
                )),
                _ => None,
            },
        };
        if let Some(result) = specific {
            return result;
        }
        each!(&str, s => common(s, name, &args)).unwrap_or(Ok(Value::Null))
    }
}

impl PhpObject for StringObject {
    fn class(&self) -> &str {
        self.read().class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.read().as_bytes().to_vec()))
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(bytes_value(self.read().as_bytes().to_vec())))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let unicode = !matches!(*self.read(), Str::Byte(_));
        ["Stringable", "JsonSerializable", methods::ABSTRACT]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
            || (unicode && methods::ABSTRACT_UNICODE.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        self.read()
            .methods()
            .iter()
            .map(|m| m.name.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = methods::find(self.read().methods(), name)?;
        Some(self.call(method, arguments))
    }

    fn method_parameters(&self, name: &str) -> Option<Vec<Parameter>> {
        let method = methods::find(self.read().methods(), name)?;
        if method.params.iter().any(|p| p.variadic) {
            return None;
        }
        Some(
            method
                .params
                .iter()
                .map(|p| match p.default {
                    None => Parameter::required(p.name),
                    Some(default) => Parameter::optional(p.name, default_value(default)),
                })
                .collect(),
        )
    }

    fn compare_to(&self, other: &dyn PhpObject) -> Option<Ordering> {
        let other = other.downcast_ref::<Self>()?;
        let (a, b) = (self.get(), other.get());
        if a.class() != b.class() {
            return None;
        }
        let (a, b) = (
            bytes_value(a.as_bytes().to_vec()),
            bytes_value(b.as_bytes().to_vec()),
        );
        Some(if compare::loose_equals(&a, &b) {
            Ordering::Equal
        } else {
            ops::compare(&a, &b)
        })
    }
}

/// A parameter's default, from its `var_export()` text: the defaults of
/// these classes are ints, bools, `NULL`, strings, `[]` and
/// `TruncateMode::Char`.
fn default_value(export: &str) -> Value {
    match export {
        "NULL" => Value::Null,
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "array (\n)" => Value::Array(PhpArray::new()),
        "'\n'" => bytes_value("\n"),
        e if e.starts_with('\\') => Value::Bool(true),
        e if e.starts_with("' \t") => {
            // the default `trim()` list: `' \t\n\r' . "\0" . '...'`
            let extra = if e.contains('\u{a0}') {
                "\u{b}\u{c}\u{a0}\u{feff}"
            } else {
                "\u{b}\u{c}"
            };
            bytes_value(format!(" \t\n\r\0{extra}"))
        }
        e if e.len() >= 2 && e.starts_with('\'') && e.ends_with('\'') => {
            bytes_value(e[1..e.len() - 1].to_owned())
        }
        e => e.parse().map_or(Value::Null, Value::Int),
    }
}
