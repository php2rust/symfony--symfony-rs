//! Port of Symfony\Component\VarDumper\Caster\SplCaster.php: casts SPL
//! classes (`ArrayObject`, `ArrayIterator`, `SplDoublyLinkedList`,
//! `SplFileInfo`, `SplFileObject`, `SplObjectStorage`, `WeakMap`,
//! `WeakReference`, outer iterators and heaps) to arrays, through their
//! PHP methods.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/SplCaster.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::{class_stub, const_stub, cut_array_stub, enum_stub, link_stub};
use crate::cloner::stub::Stub;

/// `\ArrayObject::STD_PROP_LIST`.
const STD_PROP_LIST: i64 = 1;
/// `\ArrayObject::ARRAY_AS_PROPS`.
const ARRAY_AS_PROPS: i64 = 2;
/// `\SplDoublyLinkedList::IT_MODE_LIFO`.
const IT_MODE_LIFO: i64 = 2;
/// `\SplDoublyLinkedList::IT_MODE_DELETE`.
const IT_MODE_DELETE: i64 = 1;

const SPL_FILE_OBJECT_FLAGS: [(i64, &str); 4] = [
    (1, "DROP_NEW_LINE"),
    (2, "READ_AHEAD"),
    (4, "SKIP_EMPTY"),
    (8, "READ_CSV"),
];

const FILE_INFO_MAP: [(&str, &str); 22] = [
    ("path", "getPath"),
    ("filename", "getFilename"),
    ("basename", "getBasename"),
    ("pathname", "getPathname"),
    ("extension", "getExtension"),
    ("realPath", "getRealPath"),
    ("aTime", "getATime"),
    ("mTime", "getMTime"),
    ("cTime", "getCTime"),
    ("inode", "getInode"),
    ("size", "getSize"),
    ("perms", "getPerms"),
    ("owner", "getOwner"),
    ("group", "getGroup"),
    ("type", "getType"),
    ("writable", "isWritable"),
    ("readable", "isReadable"),
    ("executable", "isExecutable"),
    ("file", "isFile"),
    ("dir", "isDir"),
    ("link", "isLink"),
    ("linkTarget", "getLinkTarget"),
];

const FILE_OBJECT_MAP: [(&str, &str); 5] = [
    ("flags", "getFlags"),
    ("maxLineLen", "getMaxLineLen"),
    ("fstat", "fstat"),
    ("eof", "eof"),
    ("key", "key"),
];

fn virtual_key(name: &str) -> Key {
    Key::from(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_str())
}

fn object(c: &Value) -> Result<&Object, Thrown> {
    match c {
        Value::Object(o) => Ok(o),
        _ => Err(Thrown::new("TypeError", "SplCaster casts objects", 0)),
    }
}

/// `$c->$method(...$arguments)`; a method the object does not have is
/// PHP's `Error`.
fn call(o: &Object, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    o.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", o.class()),
            0,
        ))
    })
}

/// Whether `e` is an `\Exception` (not an `\Error`), which the caster
/// catches.
fn is_exception(e: &Thrown) -> bool {
    !(e.class == "Error" || e.class.ends_with("Error"))
}

/// `castArrayObject()` and `castArrayIterator()` (`castSplArray()`).
///
/// # Errors
///
/// What a method of the object threw.
pub fn cast_spl_array(
    c: &Value,
    mut a: PhpArray,
    stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    let has_debug_info = o
        .methods()
        .iter()
        .any(|m| m.eq_ignore_ascii_case("__debugInfo"));
    let is_array_object = o.instance_of("ArrayObject");
    let flags;
    if is_array_object {
        flags = to_int(&call(o, "getFlags", &[])?);
        if flags & STD_PROP_LIST == 0 {
            call(o, "setFlags", &[Value::Int(STD_PROP_LIST)])?;
            let debug_class = stub.class_str();
            a = Caster::cast_object(o, o.class(), has_debug_info, Some(&debug_class));
            call(o, "setFlags", &[Value::Int(flags)])?;
        }
    } else {
        // ArrayIterator::getFlags() is deprecated as of PHP 8.6
        let serialized = call(o, "__serialize", &[])?;
        let Value::Array(serialized) = serialized else {
            return Err(Thrown::new(
                "TypeError",
                "ArrayIterator::__serialize() must return an array",
                0,
            ));
        };
        flags = serialized.get(&Key::from(0)).map_or(0, to_int);
        if flags & STD_PROP_LIST == 0 {
            a = match serialized.get(&Key::from(2)) {
                Some(Value::Array(properties)) => properties.clone(),
                _ => PhpArray::new(),
            };
        }
    }

    a.remove(&Key::from("\0ArrayObject\0storage"));
    a.remove(&Key::from("\0ArrayIterator\0storage"));

    let added = [
        ("storage", call(o, "getArrayCopy", &[])?),
        (
            "flag::STD_PROP_LIST",
            Value::Bool(flags & STD_PROP_LIST != 0),
        ),
        (
            "flag::ARRAY_AS_PROPS",
            Value::Bool(flags & ARRAY_AS_PROPS != 0),
        ),
    ];
    for (name, value) in added {
        let key = virtual_key(name);
        if !a.contains_key(&key) {
            a.insert(key, value);
        }
    }
    if is_array_object {
        let class = call(o, "getIteratorClass", &[])?
            .to_php_string()
            .unwrap_or_default();
        a.insert(
            virtual_key("iteratorClass"),
            class_stub::new(&String::from_utf8_lossy(class.as_bytes())).to_value(),
        );
    }
    Ok(a)
}

/// `castDoublyLinkedList()`.
///
/// # Errors
///
/// What a method of the list threw.
pub fn cast_doubly_linked_list(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    let mode = to_int(&call(o, "getIteratorMode", &[])?);
    call(o, "setIteratorMode", &[Value::Int(mode & !IT_MODE_DELETE)])?;
    let name = format!(
        "{} | {}",
        if mode & IT_MODE_LIFO == 0 {
            "IT_MODE_FIFO"
        } else {
            "IT_MODE_LIFO"
        },
        if mode & IT_MODE_DELETE == 0 {
            "IT_MODE_KEEP"
        } else {
            "IT_MODE_DELETE"
        },
    );
    let list = iterator_to_array(o);
    call(o, "setIteratorMode", &[Value::Int(mode)])?;
    let list = list?;
    for (key, value) in [
        (
            virtual_key("mode"),
            const_stub::new(&name, Some(Value::Int(mode))).to_value(),
        ),
        (virtual_key("dllist"), Value::Array(list)),
    ] {
        if !a.contains_key(&key) {
            a.insert(key, value);
        }
    }
    Ok(a)
}

/// `iterator_to_array($o)`: a later pair with the same key replaces an
/// earlier one.
fn iterator_to_array(o: &Object) -> Result<PhpArray, Thrown> {
    let pairs = o
        .traverse()
        .unwrap_or_else(|| Err(Thrown::new("Error", "the object is not traversable", 0)))?;
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        let key = Key::from_value(&key)
            .ok_or_else(|| Thrown::new("TypeError", "Illegal offset type", 0))?;
        array.insert(key, value);
    }
    Ok(array)
}

/// `date('Y-m-d H:i:s', $timestamp)` in the default time zone.
fn date(timestamp: i64) -> Option<String> {
    let date = DateTimeImmutable::new(&format!("@{timestamp}"), None).ok()?;
    let date = date.set_timezone(&date_default_timezone_get());
    Some(date.format("Y-m-d H:i:s"))
}

/// `castFileInfo()`.
///
/// # Errors
///
/// What `isReadable()` threw other than "Object not initialized".
pub fn cast_file_info(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    a.remove(&Key::from("\0SplFileInfo\0fileName"));
    a.remove(&Key::from("\0SplFileInfo\0pathName"));

    if let Err(e) = call(o, "isReadable", &[]) {
        if e.message.as_bytes() != b"Object not initialized" {
            return Err(e);
        }
        a.insert(
            virtual_key("⚠"),
            Value::from("The parent constructor was not called: the object is in an invalid state"),
        );
        return Ok(a);
    }

    for (key, accessor) in FILE_INFO_MAP {
        match call(o, accessor, &[]) {
            Ok(value) => a.insert(virtual_key(key), value),
            Err(e) if is_exception(&e) => {}
            Err(e) => return Err(e),
        }
    }

    let real_path = virtual_key("realPath");
    if let Some(path) = a.get(&real_path).filter(|p| p.is_truthy()).cloned() {
        let path = path.to_php_string().unwrap_or_default();
        a.insert(
            real_path,
            link_stub::new(path.as_bytes(), 0, None).to_value(),
        );
    }

    let perms = virtual_key("perms");
    if let Some(value) = a.get(&perms).filter(|p| !p.is_null()).cloned() {
        let n = to_int(&value);
        a.insert(
            perms,
            const_stub::new(&format!("0{n:o}"), Some(value)).to_value(),
        );
    }

    for key in ["aTime", "mTime", "cTime"] {
        let key = virtual_key(key);
        if let Some(value) = a.get(&key).filter(|t| !t.is_null()).cloned()
            && let Some(shown) = date(to_int(&value))
        {
            a.insert(key, const_stub::new(&shown, Some(value)).to_value());
        }
    }
    Ok(a)
}

/// `castFileObject()`.
///
/// # Errors
///
/// What an accessor threw that is not an `\Exception`.
pub fn cast_file_object(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    // PHP < 9 (its deprecation is silenced)
    match call(o, "getCsvControl", &[]) {
        Ok(value) => a.insert(virtual_key("csvControl"), value),
        Err(e) if is_exception(&e) => {}
        Err(e) => return Err(e),
    }
    for (key, accessor) in FILE_OBJECT_MAP {
        match call(o, accessor, &[]) {
            Ok(value) => a.insert(virtual_key(key), value),
            Err(e) if is_exception(&e) => {}
            Err(e) => return Err(e),
        }
    }

    let flags_key = virtual_key("flags");
    if let Some(value) = a.get(&flags_key).filter(|f| !f.is_null()).cloned() {
        let flags = to_int(&value);
        let names: Vec<&str> = SPL_FILE_OBJECT_FLAGS
            .iter()
            .filter(|(bit, _)| flags & bit != 0)
            .map(|(_, name)| *name)
            .collect();
        a.insert(
            flags_key,
            const_stub::new(&names.join("|"), Some(value)).to_value(),
        );
    }

    let fstat_key = virtual_key("fstat");
    if let Some(Value::Array(fstat)) = a.get(&fstat_key).cloned() {
        let preserved = ["dev", "ino", "nlink", "rdev", "blksize", "blocks"].map(Key::from);
        a.insert(
            fstat_key,
            cut_array_stub::new(&fstat, &preserved).to_value(),
        );
    }
    Ok(a)
}

/// `castObjectStorage()`: the objects and their info, from
/// `__serialize()` (so the storage's iterator does not move).
///
/// # Errors
///
/// What `__serialize()` threw.
pub fn cast_object_storage(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    a.remove(&Key::from(
        format!("{}\0gcdata", Caster::PREFIX_DYNAMIC).as_str(),
    ));
    a.remove(&Key::from("\0SplObjectStorage\0storage"));

    let mut storage = Vec::new();
    if let Value::Array(serialized) = call(o, "__serialize", &[])?
        && let Some(Value::Array(flat)) = serialized.get(&Key::from(0))
    {
        let values: Vec<Value> = flat.iter().map(|(_, v)| v.clone()).collect();
        for pair in values.chunks(2) {
            let mut entry = PhpArray::new();
            entry.insert("object", pair.first().cloned().unwrap_or_default());
            entry.insert("info", pair.get(1).cloned().unwrap_or_default());
            storage.push(enum_stub::new(entry, true).to_value());
        }
    }
    let key = virtual_key("storage");
    if !a.contains_key(&key) {
        a.insert(key, Value::Array(PhpArray::list(storage)));
    }
    Ok(a)
}

/// `castOuterIterator()`.
///
/// # Errors
///
/// What `getInnerIterator()` threw.
pub fn cast_outer_iterator(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    a.insert(
        virtual_key("innerIterator"),
        call(o, "getInnerIterator", &[])?,
    );
    Ok(a)
}

/// `castWeakReference()`.
///
/// # Errors
///
/// What `get()` threw.
pub fn cast_weak_reference(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    a.insert(virtual_key("object"), call(o, "get", &[])?);
    Ok(a)
}

/// `castWeakMap()`.
///
/// # Errors
///
/// What iterating the map threw.
pub fn cast_weak_map(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    let pairs = o
        .traverse()
        .unwrap_or_else(|| Err(Thrown::new("Error", "the object is not traversable", 0)))?;
    let mut map = Vec::new();
    for (object, data) in pairs {
        let mut entry = PhpArray::new();
        entry.insert("object", object);
        entry.insert("data", data);
        map.push(enum_stub::new(entry, true).to_value());
    }
    let key = virtual_key("map");
    if !a.contains_key(&key) {
        a.insert(key, Value::Array(PhpArray::list(map)));
    }
    Ok(a)
}

/// `castHeap()`: `iterator_to_array(clone $c)`; the heap's `traverse()`
/// must leave it whole.
///
/// # Errors
///
/// What iterating the heap threw.
pub fn cast_heap(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let o = object(c)?;
    let key = virtual_key("heap");
    if !a.contains_key(&key) {
        a.insert(key, Value::Array(iterator_to_array(o)?));
    }
    Ok(a)
}
