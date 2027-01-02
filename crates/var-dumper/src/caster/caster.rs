//! Port of Symfony\Component\VarDumper\Caster\Caster.php: an object as an
//! array of its properties, with keys prefixed by visibility, and the
//! filter casters use.
//!
//! `(array) $object` is made from the object's class info and property
//! store when it has them (protected and private names mangled as PHP
//! does); an object without them gives its public properties.
//!
//! Upstream: symfony/var-dumper Caster/Caster.php

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, PropertyInfo, PropertyKind, Visibility,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};

use super::{uninitialized_stub, virtual_stub};
use crate::cloner::stub::{Kind, Stub, StubObject};

/// `Caster`: helpers for casters.
pub struct Caster;

impl Caster {
    pub const EXCLUDE_VERBOSE: i64 = 1;
    pub const EXCLUDE_VIRTUAL: i64 = 2;
    pub const EXCLUDE_DYNAMIC: i64 = 4;
    pub const EXCLUDE_PUBLIC: i64 = 8;
    pub const EXCLUDE_PROTECTED: i64 = 16;
    pub const EXCLUDE_PRIVATE: i64 = 32;
    pub const EXCLUDE_NULL: i64 = 64;
    pub const EXCLUDE_EMPTY: i64 = 128;
    pub const EXCLUDE_NOT_IMPORTANT: i64 = 256;
    pub const EXCLUDE_STRICT: i64 = 512;
    pub const EXCLUDE_UNINITIALIZED: i64 = 1024;

    pub const PREFIX_VIRTUAL: &str = "\0~\0";
    pub const PREFIX_DYNAMIC: &str = "\0+\0";
    pub const PREFIX_PROTECTED: &str = "\0*\0";

    /// `sprintf(Caster::PATTERN_PRIVATE, $class, $property)`.
    pub fn private_key(class: &str, property: &str) -> Key {
        Key::from_bytes(format!("\0{class}\0{property}").as_bytes())
    }

    /// `castObject()`: the properties of `obj` (of class `class`), the
    /// declared ones that are not set as `UninitializedStub`s, dynamic
    /// ones prefixed with `PREFIX_DYNAMIC`, and with `has_debug_info` the
    /// entries of `__debugInfo()` as virtual properties.
    pub fn cast_object(
        obj: &Object,
        class: &str,
        has_debug_info: bool,
        debug_class: Option<&str>,
    ) -> PhpArray {
        let mut debug_info = None;
        if has_debug_info {
            // a failing __debugInfo() is ignored
            if let Some(Ok(Value::Array(info))) = obj.call_method("__debugInfo", &[]) {
                debug_info = Some(info);
            }
        }

        let cast = if obj.instance_of("Closure") || obj.class() == "Closure" {
            PhpArray::new()
        } else {
            array_cast(obj)
        };
        let incomplete = obj.class() == "__PHP_Incomplete_Class";

        let class_properties = class_properties(obj, class);
        // array_replace($classProperties, $a)
        let mut a = class_properties.clone();
        for (k, v) in cast.iter() {
            a.insert(k.clone(), v.clone());
        }

        if !a.is_empty() {
            let debug_class = debug_class.map_or_else(
                || {
                    php2rs_compatibility_tools::value::value::debug_class_name(obj.class())
                        .to_owned()
                },
                str::to_owned,
            );
            let mut renamed = false;
            let mut keys: Vec<Key> = Vec::with_capacity(a.len());
            for k in a.keys() {
                let bytes = k.bytes();
                let key = if bytes.starts_with(b"\0~") {
                    // "\0~" is reserved for the virtual properties added by casters
                    renamed = true;
                    Key::from_bytes(&[Self::PREFIX_DYNAMIC.as_bytes(), &bytes].concat())
                } else if bytes.first() != Some(&0) {
                    if incomplete || class_properties.contains_key(k) {
                        k.clone()
                    } else {
                        renamed = true;
                        Key::from_bytes(&[Self::PREFIX_DYNAMIC.as_bytes(), &bytes].concat())
                    }
                } else if debug_class != class && bytes[1..].starts_with(class.as_bytes()) {
                    renamed = true;
                    let tail = bytes
                        .iter()
                        .rposition(|b| *b == 0)
                        .map_or(&[][..], |i| &bytes[i..]);
                    Key::from_bytes(&[b"\0", debug_class.as_bytes(), tail].concat())
                } else {
                    k.clone()
                };
                keys.push(key);
            }
            if renamed {
                let mut combined = PhpArray::new();
                for (key, value) in keys.into_iter().zip(a.values()) {
                    combined.insert(key, value.clone());
                }
                a = combined;
            }
        }

        if let Some(info) = debug_info {
            for (k, v) in info.iter() {
                let bytes = k.bytes();
                let key = if bytes.first() == Some(&0) {
                    k.clone()
                } else {
                    let dynamic =
                        Key::from_bytes(&[Self::PREFIX_DYNAMIC.as_bytes(), &bytes].concat());
                    if a.contains_key(&dynamic) {
                        continue;
                    }
                    Key::from_bytes(&[Self::PREFIX_VIRTUAL.as_bytes(), &bytes].concat())
                };
                a.remove(&key);
                a.insert(key, v.clone());
            }
        }

        a
    }

    /// `filter()`: `a` without the entries `filter` excludes, and their
    /// number.
    pub fn filter(a: &PhpArray, filter: i64, listed_properties: &[Key]) -> (PhpArray, i64) {
        let mut out = a.clone();
        let mut count = 0;
        for (k, v) in a.iter() {
            let mut r#type = Self::EXCLUDE_STRICT & filter;

            if v.is_null() {
                r#type |= Self::EXCLUDE_NULL & filter;
                r#type |= Self::EXCLUDE_EMPTY & filter;
            } else if is_empty_value(v) {
                r#type |= Self::EXCLUDE_EMPTY & filter;
            } else if StubObject::from_value(v)
                .is_some_and(|s| matches!(s.kind(), Kind::UninitializedStub))
            {
                r#type |= Self::EXCLUDE_UNINITIALIZED & filter;
            }
            if Self::EXCLUDE_NOT_IMPORTANT & filter != 0 && !listed_properties.contains(k) {
                r#type |= Self::EXCLUDE_NOT_IMPORTANT;
            }
            if Self::EXCLUDE_VERBOSE & filter != 0 && listed_properties.contains(k) {
                r#type |= Self::EXCLUDE_VERBOSE;
            }

            let bytes = k.bytes();
            if bytes.len() < 2 || bytes[0] != 0 {
                r#type |= Self::EXCLUDE_PUBLIC & filter;
            } else if bytes[1] == b'~' {
                r#type |= Self::EXCLUDE_VIRTUAL & filter;
            } else if bytes[1] == b'+' {
                r#type |= Self::EXCLUDE_DYNAMIC & filter;
            } else if bytes[1] == b'*' {
                r#type |= Self::EXCLUDE_PROTECTED & filter;
            } else {
                r#type |= Self::EXCLUDE_PRIVATE & filter;
            }

            let excluded = if Self::EXCLUDE_STRICT & filter != 0 {
                r#type == filter
            } else {
                r#type != 0
            };
            if excluded {
                out.remove(k);
                count += 1;
            }
        }
        (out, count)
    }

    /// `castPhpIncompleteClass()`: the class name the object had.
    pub fn cast_php_incomplete_class(
        _c: &Value,
        mut a: PhpArray,
        stub: &mut Stub,
        _is_nested: bool,
    ) -> PhpArray {
        let key = Key::from("__PHP_Incomplete_Class_Name");
        if let Some(name) = a.get(&key).filter(|v| !v.is_null()).cloned() {
            let class = format!(
                "{}({})",
                stub.class_str(),
                String::from_utf8_lossy(crate::string(&name).as_bytes())
            );
            stub.class = Value::from(class);
            a.remove(&key);
        }
        a
    }
}

/// `false`, `''`, `'0'`, `0`, `0.0` or `[]` (the values `EXCLUDE_EMPTY`
/// drops besides `null`).
fn is_empty_value(v: &Value) -> bool {
    match v {
        Value::Bool(b) => !b,
        Value::String(s) => s.as_bytes().is_empty() || s.as_bytes() == b"0",
        Value::Int(i) => *i == 0,
        Value::Float(f) => *f == 0.0,
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// The key of a declared property in `(array) $object`.
fn mangled(property: &PropertyInfo, class: &str) -> Key {
    match property.visibility {
        Visibility::Public => Key::from(property.name.as_str()),
        Visibility::Protected => {
            Key::from_bytes(format!("{}{}", Caster::PREFIX_PROTECTED, property.name).as_bytes())
        }
        Visibility::Private => {
            let declaring = if property.class.is_empty() {
                class
            } else {
                &property.class
            };
            Caster::private_key(declaring, &property.name)
        }
    }
}

fn declared<'a>(info: &'a ClassInfo, name: &[u8]) -> Option<&'a PropertyInfo> {
    info.properties
        .iter()
        .chain(&info.parent_private_properties)
        .find(|p| p.kind != PropertyKind::Static && p.name.as_bytes() == name)
}

/// `(array) $object`.
pub fn array_cast(obj: &Object) -> PhpArray {
    let (Some(info), Some(store)) = (obj.class_info(), obj.property_store()) else {
        return obj.properties();
    };
    let mut a = PhpArray::new();
    for (name, value) in store.to_array().iter() {
        let key =
            declared(info, &name.bytes()).map_or_else(|| name.clone(), |p| mangled(p, &info.name));
        a.insert(key, value.clone());
    }
    a
}

/// `getClassProperties()`: each declared instance property as an
/// `UninitializedStub` (a `VirtualStub` for a virtual one), parents'
/// first. Kept per class, as upstream does.
fn class_properties(obj: &Object, class: &str) -> PhpArray {
    static CACHE: Mutex<Option<HashMap<String, PhpArray>>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some(found) = cache.get(class) {
        return found.clone();
    }
    let mut properties = PhpArray::new();
    if let Some(info) = obj.class_info() {
        // the root class's properties first, as the recursion on
        // getParentClass() gives them; within a class, the non-private
        // ones then the private ones (ClassInfo keeps no declaration
        // order across the two)
        let all = || {
            info.properties
                .iter()
                .chain(&info.parent_private_properties)
        };
        let chain = info
            .parents
            .iter()
            .rev()
            .map(String::as_str)
            .chain([info.name.as_str()]);
        let declared_by = chain.flat_map(|class| {
            all().filter(move |p| !p.class.is_empty() && p.class.eq_ignore_ascii_case(class))
        });
        let rest = all().filter(|p| {
            p.class.is_empty()
                || (!p.class.eq_ignore_ascii_case(&info.name)
                    && !info
                        .parents
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(&p.class)))
        });
        for p in declared_by.chain(rest) {
            if p.kind == PropertyKind::Static {
                continue;
            }
            if p.visibility == Visibility::Public {
                // a subclass can make a protected property public
                let protected = [Caster::PREFIX_PROTECTED, p.name.as_str()].concat();
                properties.remove(&Key::from_bytes(protected.as_bytes()));
            }
            let key = mangled(p, &info.name);
            if properties.contains_key(&key) {
                continue;
            }
            let stub = if p.kind == PropertyKind::Virtual {
                virtual_stub::new(p)
            } else {
                uninitialized_stub::new(p)
            };
            properties.insert(key, stub.to_value());
        }
    } else if obj.as_ref().downcast_ref::<EnumCase>().is_some() {
        // an enum declares `name` (and `value` when backed), public readonly
        for (key, _) in obj.properties().iter() {
            let mut p = PropertyInfo::new(&String::from_utf8_lossy(&key.bytes()));
            p.kind = PropertyKind::Readonly;
            properties.insert(key.clone(), uninitialized_stub::new(&p).to_value());
        }
    }
    cache.insert(class.to_owned(), properties.clone());
    properties
}
