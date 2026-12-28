//! Test helpers: `print_r()` of a cloned `Data`, PHPUnit's
//! `assertStringMatchesFormat()`, and objects declared with class info.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyStore};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::string_matches_format;
use php2rs_rustfony_var_dumper::{Data, VarCloner};

pub mod dump_server;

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
        php2rs_compatibility_tools::value::reflection::engine::public_properties(
            &self.info,
            &self.store,
        )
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
                php2rs_compatibility_tools::value::ops::to_string(other)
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

/// PHPUnit's `assertStringMatchesFormat()`.
pub fn assert_string_matches_format(format: &[u8], actual: &[u8]) {
    assert!(
        string_matches_format(format, actual),
        "Failed asserting that string matches format.\n--- format\n{}\n--- actual\n{}",
        String::from_utf8_lossy(format),
        String::from_utf8_lossy(actual)
    );
}
