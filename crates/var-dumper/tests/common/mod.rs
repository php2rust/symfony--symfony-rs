//! Test helpers: `print_r()` of a cloned `Data`, PHPUnit's
//! `assertStringMatchesFormat()`, and objects declared with class info.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::reflection::{ClassInfo, PropertyStore};
use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_var_dumper::{Data, VarCloner};

/// `(new VarCloner())->cloneVar($value)`.
pub fn clone_var(value: &Value) -> Data {
    VarCloner::default().clone_var_filtered(value, 0)
}

/// An object of a declared class: its class info and property values.
#[derive(Debug)]
pub struct Fixture {
    info: Arc<ClassInfo>,
    store: PropertyStore,
}

impl Fixture {
    /// A new object of `info` (its properties at their initial values),
    /// then `set` applied.
    pub fn object(info: &Arc<ClassInfo>, set: &[(&str, Value)]) -> Value {
        let store = PropertyStore::new(info);
        for (name, value) in set {
            store.set(name, value.clone());
        }
        Value::new_object(Self {
            info: info.clone(),
            store,
        })
    }
}

impl PhpObject for Fixture {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        php_value::reflection::engine::public_properties(&self.info, &self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn instance_of(&self, class: &str) -> bool {
        self.info.is_a(class)
    }
}

/// `print_r($value, true)`.
pub fn print_r(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    write(value, 0, &mut out);
    out
}

fn write(value: &Value, pad: usize, out: &mut Vec<u8>) {
    let (header, entries): (Vec<u8>, PhpArray) = match value {
        Value::Array(a) => (b"Array".to_vec(), a.clone()),
        Value::Object(o) => (
            format!("{} Object", o.class()).into_bytes(),
            named(o.as_ref()),
        ),
        Value::Bool(true) => {
            out.push(b'1');
            return;
        }
        Value::Null | Value::Bool(false) => return,
        other => {
            out.extend_from_slice(
                php_value::ops::to_string(other)
                    .unwrap_or_default()
                    .as_bytes(),
            );
            return;
        }
    };
    out.extend_from_slice(&header);
    out.push(b'\n');
    out.extend(std::iter::repeat_n(b' ', pad));
    out.extend_from_slice(b"(\n");
    for (k, v) in entries.iter() {
        out.extend(std::iter::repeat_n(b' ', pad + 4));
        out.push(b'[');
        out.extend_from_slice(&k.bytes());
        out.extend_from_slice(b"] => ");
        write(v, pad + 8, out);
        out.push(b'\n');
    }
    out.extend(std::iter::repeat_n(b' ', pad));
    out.extend_from_slice(b")\n");
}

/// The properties as `print_r()` names them: `name:protected`,
/// `name:Class:private`.
fn named(object: &dyn PhpObject) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in object.properties().iter() {
        let bytes = k.bytes();
        let key = match bytes.strip_prefix(b"\0") {
            Some(rest) => {
                let at = rest.iter().position(|b| *b == 0).unwrap_or(0);
                let (class, name) = (&rest[..at], &rest[at + 1..]);
                if class == b"*" {
                    [name, b":protected"].concat()
                } else {
                    [name, b":", class, b":private"].concat()
                }
            }
            None => bytes.to_vec(),
        };
        out.insert(Key::Str(key.as_slice().into()), v.clone());
    }
    out
}

/// PHPUnit's `assertStringMatchesFormat()`: `%s` `%S` `%a` `%A` `%w`
/// `%i` `%d` `%x` `%f` `%c` `%e` `%%`.
pub fn assert_string_matches_format(format: &[u8], actual: &[u8]) {
    assert!(
        matches(format, actual),
        "Failed asserting that string matches format.\n--- format\n{}\n--- actual\n{}",
        String::from_utf8_lossy(format),
        String::from_utf8_lossy(actual)
    );
}

fn matches(f: &[u8], s: &[u8]) -> bool {
    match f {
        [] => s.is_empty(),
        [b'%', b'%', rest @ ..] => s.first() == Some(&b'%') && matches(rest, &s[1..]),
        [b'%', b'e', rest @ ..] => s.first() == Some(&b'/') && matches(rest, &s[1..]),
        [b'%', c @ (b's' | b'S' | b'a' | b'A' | b'w'), rest @ ..] => {
            let min = usize::from(matches!(c, b's' | b'a'));
            let allowed = |b: u8| match c {
                b's' | b'S' => b != b'\n' && b != b'\r',
                b'w' => b.is_ascii_whitespace(),
                _ => true,
            };
            (min..=s.len())
                .take_while(|n| *n == 0 || allowed(s[n - 1]))
                .filter(|n| *n >= min)
                .any(|n| matches(rest, &s[n..]))
        }
        [b'%', c @ (b'i' | b'd' | b'x' | b'f' | b'c'), rest @ ..] => {
            let start = usize::from(*c == b'i' && matches!(s.first(), Some(b'+' | b'-')));
            if *c == b'c' {
                return !s.is_empty() && matches(rest, &s[1..]);
            }
            let allowed = |b: u8| match c {
                b'x' => b.is_ascii_hexdigit(),
                b'f' => {
                    b.is_ascii_digit()
                        || b == b'.'
                        || b == b'e'
                        || b == b'E'
                        || b == b'-'
                        || b == b'+'
                }
                _ => b.is_ascii_digit(),
            };
            (start + 1..=s.len())
                .take_while(|n| allowed(s[n - 1]))
                .any(|n| matches(rest, &s[n..]))
        }
        [b, rest @ ..] => s.first() == Some(b) && matches(rest, &s[1..]),
    }
}
