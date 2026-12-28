//! PHP built-ins Console calls: `strip_tags()` (for `OUTPUT_PLAIN`), and
//! for Application's command lookup `levenshtein()`, `strnatcasecmp()`
//! (`ksort()` with `SORT_NATURAL | SORT_FLAG_CASE`) and `sort()`'s default
//! order of strings. They are written as symfony-config and
//! symfony-finder write them (from the manual and recorded PHP answers),
//! and checked here against `tests/data/builtins.json`, which found that
//! natural order does not skip whitespace right after a run of digits.
//!
//! Written from the PHP manual (no php-src, PLAN.md decision 8) and checked
//! against 6,137 recorded calls (`tests/data/strip_tags.json`,
//! `scripts/record.sh console`). The manual: HTML and PHP tags and
//! comments are removed. As observed:
//! - a `<` followed by whitespace opens nothing, in a tag or not;
//! - in a tag, `<` nests and `>` closes one level, and quotes hide both;
//!   once a nested `<` is followed by `!`, the rest of the tag is a
//!   declaration, in which `<` no longer nests;
//! - `<!--` runs to `-->`;
//! - `<?` at the top level runs to `?>` outside quotes, the opening `?`
//!   included (`<?>` is complete); inside a tag, quotes do not count, the
//!   first `>` is passed over and the next `?>` ends the whole tag, and in
//!   a nested tag it never ends;
//! - an unclosed tag runs to the end.
//!
//! Upstream: none

/// `strip_tags($string)` with no allowed tags.
pub fn strip_tags(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' || opens_nothing(b, i) {
            out.push(b[i]);
            i += 1;
            continue;
        }
        i = skip_tag(b, i);
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn opens_nothing(b: &[u8], at: usize) -> bool {
    b.get(at + 1).is_some_and(u8::is_ascii_whitespace)
}

/// From the `<` at `start`, the index after the tag (or the end).
fn skip_tag(b: &[u8], start: usize) -> usize {
    if b[start..].starts_with(b"<!--") {
        return find_after(b, start + 4, b"-->");
    }
    if b.get(start + 1) == Some(&b'?') {
        return skip_php(b, start + 1);
    }
    let mut declaration = b.get(start + 1) == Some(&b'!');
    let mut depth = 1;
    let mut quote: Option<u8> = None;
    let mut i = start + 1;
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                b'"' | b'\'' => quote = Some(c),
                b'<' if !declaration && !opens_nothing(b, i) => {
                    if b.get(i + 1) == Some(&b'?') {
                        return skip_nested_php(b, i + 2, depth);
                    }
                    depth += 1;
                    if b.get(i + 1) == Some(&b'!') {
                        declaration = true;
                    }
                }
                b'>' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                _ => {}
            },
        }
        i += 1;
    }
    b.len()
}

/// A PHP section from `from`: to the first `?>` outside quotes.
fn skip_php(b: &[u8], from: usize) -> usize {
    let mut quote: Option<u8> = None;
    let mut i = from;
    while i < b.len() {
        let c = b[i];
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                b'"' | b'\'' => quote = Some(c),
                b'?' if b.get(i + 1) == Some(&b'>') => return i + 2,
                _ => {}
            },
        }
        i += 1;
    }
    b.len()
}

/// A PHP section opened inside a tag, from after its `<?`: quotes do not
/// count, the first `>` is passed over, and the next `?>` ends the whole
/// tag; inside a nested tag (depth 2 or more) it never ends.
fn skip_nested_php(b: &[u8], from: usize, depth: usize) -> usize {
    if depth > 1 {
        return b.len();
    }
    let Some(first) = b[from.min(b.len())..].iter().position(|&c| c == b'>') else {
        return b.len();
    };
    find_after(b, from + first + 1, b"?>")
}

fn find_after(b: &[u8], from: usize, end: &[u8]) -> usize {
    b[from.min(b.len())..]
        .windows(end.len())
        .position(|w| w == end)
        .map_or(b.len(), |p| from + p + end.len())
}

use std::cmp::Ordering;

use php2rs_compatibility_tools::value::numeric::{is_numeric, string_to_float, string_to_int};
/// `levenshtein($a, $b)` with insertion, replacement and deletion costs 1,
/// on bytes.
pub use php2rs_compatibility_tools::value::string::levenshtein;

/// `$a <=> $b` for two strings, as `sort()` orders them by default (PHP
/// 8): as numbers when both are numeric, else byte by byte.
#[expect(
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub fn compare_strings(a: &[u8], b: &[u8]) -> Ordering {
    if is_numeric(a) && is_numeric(b) {
        let number = |s: &[u8]| {
            let integer_form = !s.iter().any(|&c| matches!(c, b'.' | b'e' | b'E'));
            let f = string_to_float(s);
            if integer_form {
                let i = string_to_int(s);
                if (i != i64::MAX && i != i64::MIN) || (i as f64) == f {
                    return (Some(i), f);
                }
            }
            (None, f)
        };
        return match (number(a), number(b)) {
            ((Some(x), _), (Some(y), _)) => x.cmp(&y),
            ((_, x), (_, y)) => x.partial_cmp(&y).unwrap_or(Ordering::Less),
        };
    }
    a.cmp(b)
}

/// `sort($strings)` with the default flags (stable, as PHP 8's is).
pub fn sort_strings(strings: &mut [String]) {
    strings.sort_by(|a, b| compare_strings(a.as_bytes(), b.as_bytes()));
}

/// The sign of `strnatcasecmp($a, $b)`.
pub use php2rs_compatibility_tools::value::string::strnatcasecmp;

/// `sprintf($format, ...$args)` for the formats Table and `SymfonyStyle`
/// use: `%s`, `%N$s` and `%%`. Another conversion is refused (PHP would
/// format a number, or throw a `ValueError` for an unknown one).
pub fn sprintf_s(format: &str, args: &[&str]) -> crate::exception::Result<String> {
    let mut out = String::with_capacity(format.len() + args.iter().map(|a| a.len()).sum::<usize>());
    let mut next = 0;
    let mut rest = format;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let spec = &rest[at + 1..];
        if let Some(after) = spec.strip_prefix('%') {
            out.push('%');
            rest = after;
            continue;
        }
        let digits = spec.bytes().take_while(u8::is_ascii_digit).count();
        let (index, conversion) = if digits > 0 && spec[digits..].starts_with('$') {
            let n: usize = spec[..digits].parse().unwrap_or(0);
            (n.checked_sub(1), &spec[digits + 1..])
        } else {
            let index = next;
            next += 1;
            (Some(index), spec)
        };
        let Some(after) = conversion.strip_prefix('s') else {
            return Err(crate::exception::ConsoleError::Other {
                class: "ValueError".to_owned(),
                message: format!("Unsupported format in \"{format}\""),
            });
        };
        match index.and_then(|i| args.get(i)) {
            Some(arg) => out.push_str(arg),
            None => {
                return Err(crate::exception::ConsoleError::Other {
                    class: "ArgumentCountError".to_owned(),
                    message: format!(
                        "{} arguments are required, {} given",
                        args.len() + 2,
                        args.len() + 1
                    ),
                });
            }
        }
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// `str_pad($string, $length, $padString, $padType)`, on bytes: the pad
/// string is repeated and cut to fill `$length` bytes. A cut multi-byte
/// pad string is repaired lossily (PHP would keep the partial bytes).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub fn str_pad(
    input: &str,
    length: i64,
    pad: &str,
    pad_type: crate::helper::table_style::PadType,
) -> String {
    use crate::helper::table_style::PadType;
    let missing = length - input.len() as i64;
    if missing <= 0 || pad.is_empty() {
        return input.to_owned();
    }
    let missing = missing as usize;
    let (left, right) = match pad_type {
        PadType::Left => (missing, 0),
        PadType::Right => (0, missing),
        PadType::Both => (missing / 2, missing - missing / 2),
    };
    let fill = |n: usize| -> Vec<u8> { pad.bytes().cycle().take(n).collect() };
    let mut bytes = fill(left);
    bytes.extend_from_slice(input.as_bytes());
    bytes.extend(fill(right));
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `mb_substr($string, $start, $length)` on code points, for a start and
/// length that are not negative.
pub fn mb_substr(s: &str, start: usize, length: Option<usize>) -> String {
    let chars = s.chars().skip(start);
    match length {
        Some(n) => chars.take(n).collect(),
        None => chars.collect(),
    }
}

/// `mb_str_split($string, $length)`: chunks of `$length` code points.
pub fn mb_str_split(s: &str, length: usize) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    chars
        .chunks(length.max(1))
        .map(|c| c.iter().collect())
        .collect()
}

/// `urlencode($string)`: letters, digits and `-_.` kept, a space as `+`,
/// every other byte as `%XX` (upper case).
pub fn urlencode(s: &str) -> String {
    // The shared encoder produces ASCII only.
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::urlencode(
        s.as_bytes(),
    ))
    .into_owned()
}

/// `http_build_query($pairs, '', $separator)` of string pairs.
pub fn http_build_query(pairs: &[(&str, &str)], separator: &str) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect::<Vec<_>>()
        .join(separator)
}

/// `var_export($value, true)` for the scalars and arrays an input
/// argument's or option's default holds, as symfony-expression-language
/// writes it (PHP manual; checked against the descriptor fixtures).
pub fn var_export(value: &php2rs_compatibility_tools::value::Value) -> String {
    let mut out = String::new();
    var_export_at(value, 0, &mut out);
    out
}

fn var_export_string(s: &str, out: &mut String) {
    // NUL bytes leave the quotes: 'a' . "\0" . 'b'
    out.push('\'');
    for c in s.chars() {
        match c {
            '\0' => out.push_str("' . \"\\0\" . '"),
            '\'' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push('\'');
}

fn var_export_at(
    value: &php2rs_compatibility_tools::value::Value,
    indent: usize,
    out: &mut String,
) {
    use php2rs_compatibility_tools::value::{Key, Value};
    match value {
        // PHP exports a resource as NULL (with a warning).
        Value::Null | Value::Resource(_) => out.push_str("NULL"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        // -PHP_INT_MAX - 1 has no literal
        Value::Int(i64::MIN) => out.push_str("-9223372036854775807-1"),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => {
            out.push_str(&php2rs_compatibility_tools::value::numeric::var_export_float(*f));
        }
        Value::String(s) => var_export_string(&s.to_string_lossy(), out),
        Value::Array(a) => {
            out.push_str("array (\n");
            for (k, v) in a {
                out.push_str(&" ".repeat(indent + 2));
                match k {
                    Key::Int(i) => out.push_str(&i.to_string()),
                    Key::Str(s) => var_export_string(&s.to_string_lossy(), out),
                }
                out.push_str(" => ");
                if matches!(v, Value::Array(_) | Value::Object(_)) {
                    out.push('\n');
                    out.push_str(&" ".repeat(indent + 2));
                }
                var_export_at(v, indent + 2, out);
                out.push_str(",\n");
            }
            out.push_str(&" ".repeat(indent));
            out.push(')');
        }
        Value::Object(o) => {
            out.push('\\');
            out.push_str(o.class());
            out.push_str("::__set_state(");
            var_export_at(&Value::Array(o.properties()), indent, out);
            out.push(')');
        }
    }
}

/// The enums the program declares, by lowercase class name: their cases
/// in declaration order. PHP knows every enum it loads; here an enum a
/// command's parameter uses is declared with [`register_enum`].
static ENUMS: std::sync::Mutex<
    Vec<(
        String,
        Vec<php2rs_compatibility_tools::value::object::EnumCase>,
    )>,
> = std::sync::Mutex::new(Vec::new());

/// Declares `enum $class { case ...; }` (a backing value makes it a
/// backed enum). Declaring a class again replaces its cases.
pub fn register_enum(
    class: &str,
    cases: &[(&str, Option<php2rs_compatibility_tools::value::Value>)],
) {
    let cases: Vec<(String, Option<php2rs_compatibility_tools::value::Value>)> = cases
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();
    let declared = php2rs_compatibility_tools::value::object::EnumCase::declare(class, &cases);
    let key = class.trim_start_matches('\\').to_ascii_lowercase();
    let mut enums = ENUMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    enums.retain(|(name, _)| *name != key);
    enums.push((key, declared));
}

/// `$class::cases()` of a declared enum.
pub fn enum_cases(class: &str) -> Option<Vec<php2rs_compatibility_tools::value::object::EnumCase>> {
    let key = class.trim_start_matches('\\').to_ascii_lowercase();
    ENUMS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, cases)| cases.clone())
}

/// `is_subclass_of($class, \BackedEnum::class)`.
pub fn is_backed_enum(class: &str) -> bool {
    enum_cases(class).is_some_and(|cases| cases.first().is_some_and(|c| c.value().is_some()))
}

/// `array_column($class::cases(), 'value')` of a declared backed enum.
pub fn backed_enum_values(class: &str) -> Option<Vec<php2rs_compatibility_tools::value::Value>> {
    if !is_backed_enum(class) {
        return None;
    }
    enum_cases(class).map(|cases| cases.iter().filter_map(|c| c.value().cloned()).collect())
}

/// `$value->value` of a backed enum case.
pub fn backed_enum_value(
    value: &php2rs_compatibility_tools::value::Value,
) -> Option<php2rs_compatibility_tools::value::Value> {
    let php2rs_compatibility_tools::value::Value::Object(object) = value else {
        return None;
    };
    if !object.instance_of("BackedEnum") {
        return None;
    }
    object
        .properties()
        .get(&php2rs_compatibility_tools::value::Key::from("value"))
        .cloned()
}

/// `$class::from($value)` of a declared backed enum: the case, or PHP's
/// `\TypeError` or `\ValueError`; `None` when `$class` is not a declared
/// backed enum.
pub fn backed_enum_from(
    class: &str,
    value: &php2rs_compatibility_tools::value::Value,
) -> Option<
    Result<
        php2rs_compatibility_tools::value::Value,
        php2rs_compatibility_tools::value::object::EnumFromError,
    >,
> {
    let cases: Vec<php2rs_compatibility_tools::value::Object> = enum_cases(class)?
        .into_iter()
        .map(php2rs_compatibility_tools::value::object::EnumCase::object)
        .collect();
    php2rs_compatibility_tools::value::object::backed_enum_from(class, &cases, value)
        .map(|found| found.map(php2rs_compatibility_tools::value::Value::Object))
}

/// `version_compare()`, for `CompleteCommand`'s API version check.
pub use php2rs_compatibility_tools::value::version::version_compare;
