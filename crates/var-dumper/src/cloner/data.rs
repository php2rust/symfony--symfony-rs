//! Port of Symfony\Component\VarDumper\Cloner\Data.php: a cloned value,
//! as the cloner's breadth-first queue, with a position in it.
//!
//! `Data` is a PHP object (`ArrayAccess`, `Countable`, `IteratorAggregate`,
//! `Stringable`): [`Data::to_value`] gives it as one, and the
//! [`PhpObject`] methods answer `$data[$key]`, `count($data)`, `foreach`,
//! `$data->key` and `(string) $data`. The queue is shared by the clones
//! `withMaxDepth()` and the child `Data` objects make, as it never
//! changes.
//!
//! Upstream: symfony/var-dumper Cloner/Data.php

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use super::cursor::Cursor;
use super::dumper_interface::DumperInterface;
use super::stub::{Kind, Stub, StubObject};
use crate::caster::caster::Caster;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\VarDumper\\Cloner\\Data";

pub(crate) const SOURCE_CONTEXT_PROVIDER: &str =
    "Symfony\\Component\\VarDumper\\Dumper\\ContextProvider\\SourceContextProvider";

/// A cloned value.
#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::struct_field_names, reason = "Data.php's private $data")]
pub struct Data {
    data: Arc<Vec<PhpArray>>,
    position: usize,
    key: Key,
    max_depth: i64,
    max_items_per_depth: i64,
    use_ref_handles: i64,
    context: PhpArray,
}

/// An item of the queue, with an array reference made a stub
/// (`getStub()`).
enum Item {
    Value(Value),
    Stub(Stub),
}

impl Data {
    /// `new Data($data)`: the queue of a clone.
    pub fn new(data: Vec<PhpArray>) -> Self {
        Self {
            data: Arc::new(data),
            position: 0,
            key: Key::Int(0),
            max_depth: 20,
            max_items_per_depth: -1,
            use_ref_handles: -1,
            context: PhpArray::new(),
        }
    }

    /// The `Data` of its serialized properties (what
    /// [`PhpObject::properties`] gives): `unserialize()` of a `Data`
    /// object. `None` when `$data` is not an array of arrays.
    pub fn from_properties(properties: &PhpArray) -> Option<Self> {
        let get =
            |name: &str| properties.get(&Key::from_bytes(format!("\0{CLASS}\0{name}").as_bytes()));
        let int = |name: &str, default: i64| match get(name) {
            Some(Value::Int(i)) => *i,
            _ => default,
        };
        let Some(Value::Array(rows)) = get("data") else {
            return None;
        };
        let rows = rows
            .values()
            .map(|row| {
                let row = row.as_array()?;
                Some(
                    row.iter()
                        .map(|(k, v)| (k.clone(), restore_stub(v)))
                        .collect(),
                )
            })
            .collect::<Option<Vec<PhpArray>>>()?;
        let mut data = Self::new(rows);
        data.position = usize::try_from(int("position", 0)).unwrap_or(0);
        data.key = match get("key") {
            Some(Value::Int(i)) => Key::Int(*i),
            Some(key) => key
                .to_php_string()
                .map_or(Key::Int(0), |s| Key::from_bytes(s.as_bytes())),
            None => Key::Int(0),
        };
        data.max_depth = int("maxDepth", 20);
        data.max_items_per_depth = int("maxItemsPerDepth", -1);
        data.use_ref_handles = int("useRefHandles", -1);
        data.context = get("context")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Some(data)
    }

    /// The queue (the private `$data`).
    pub fn raw(&self) -> &[PhpArray] {
        &self.data
    }

    /// The private `$position`.
    pub const fn position(&self) -> usize {
        self.position
    }

    /// The private `$key`.
    pub const fn key(&self) -> &Key {
        &self.key
    }

    /// The private `$maxDepth`.
    pub const fn max_depth(&self) -> i64 {
        self.max_depth
    }

    /// The private `$maxItemsPerDepth`.
    pub const fn max_items_per_depth(&self) -> i64 {
        self.max_items_per_depth
    }

    /// The private `$useRefHandles`.
    pub const fn use_ref_handles(&self) -> i64 {
        self.use_ref_handles
    }

    /// The data as a PHP object value.
    pub fn to_value(&self) -> Value {
        Value::new_object(self.clone())
    }

    /// The `Data` a value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }

    fn row(&self, position: usize) -> Option<&PhpArray> {
        self.data.get(position)
    }

    fn at(&self, position: usize, key: &Key) -> Value {
        self.row(position)
            .and_then(|row| row.get(key))
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// `$this->data[$this->position][$this->key]`, a reference without a
    /// position taken through.
    fn current(&self) -> Value {
        let item = self.at(self.position, &self.key);
        if let Some(stub) = StubObject::from_value(&item) {
            let stub = stub.get();
            if stub.r#type == Stub::TYPE_REF && stub.position == 0 {
                return stub.value;
            }
        }
        item
    }

    /// `getStub()`: an array reference (`[class => position]`, with the
    /// cut at index 0) as a stub; other items as they are.
    fn get_stub(&self, item: &Value) -> Item {
        if let Some(stub) = StubObject::from_value(item) {
            return Item::Stub(stub.get());
        }
        let Value::Array(array) = item else {
            return Item::Value(item.clone());
        };
        if array.is_empty() {
            return Item::Value(item.clone());
        }
        let mut stub = Stub {
            r#type: Stub::TYPE_ARRAY,
            ..Stub::default()
        };
        for (class, position) in array.iter() {
            stub.class = class.to_value();
            stub.position = int(position);
        }
        if let Some(cut) = array.get(&Key::Int(0)) {
            stub.cut = int(cut);
        }
        let len = usize::try_from(stub.position)
            .ok()
            .filter(|p| *p != 0)
            .and_then(|p| self.row(p))
            .map_or(0, PhpArray::len);
        stub.value = Value::Int(stub.cut + i64::try_from(len).unwrap_or(i64::MAX));
        Item::Stub(stub)
    }

    /// `getType()`: `gettype()` of a scalar, `string`, `array`, the class
    /// of an object, `<type> resource`.
    pub fn get_type(&self) -> Option<String> {
        match self.get_stub(&self.current()) {
            Item::Value(value) => Some(gettype(&value).to_owned()),
            Item::Stub(stub) => match stub.r#type {
                Stub::TYPE_STRING => Some("string".to_owned()),
                Stub::TYPE_ARRAY => Some("array".to_owned()),
                Stub::TYPE_OBJECT => Some(stub.class_str()),
                Stub::TYPE_RESOURCE => Some(format!("{} resource", stub.class_str())),
                _ => None,
            },
        }
    }

    /// `getValue($recursive)`: a scalar, a string, or for a structure the
    /// array of its children (each a `Data`, or with `recursive` its
    /// value).
    pub fn get_value(&self, recursive: bool) -> Value {
        self.value_of(recursive.then(|| BTreeSet::from([0])))
    }

    /// `getValue()` with `$recursive` as an array of positions seen (`true`
    /// is `[0 => true]` once PHP casts it).
    fn value_of(&self, mut recursive: Option<BTreeSet<i64>>) -> Value {
        let stub = match self.get_stub(&self.current()) {
            Item::Value(value) => return value,
            Item::Stub(stub) => stub,
        };
        if stub.r#type == Stub::TYPE_STRING {
            return stub.value;
        }
        let position = usize::try_from(stub.position).unwrap_or(0);
        let children = if position == 0 {
            PhpArray::new()
        } else {
            self.row(position).cloned().unwrap_or_default()
        };
        let mut out = children.clone();
        for (k, v) in children.iter() {
            let v = self.get_stub(v);
            if recursive.is_some() && matches!(v, Item::Value(_)) {
                continue;
            }
            let mut child = self.clone();
            child.key = k.clone();
            child.position = position;
            let Some(seen) = recursive.as_mut() else {
                out.insert(k.clone(), child.to_value());
                continue;
            };
            if let Item::Stub(v) = &v
                && v.r#type == Stub::TYPE_REF
                && let Item::Stub(target) = self.get_stub(&v.value)
                && !seen.insert(target.position)
            {
                continue;
            }
            out.insert(k.clone(), child.value_of(Some(seen.clone())));
        }
        Value::Array(out)
    }

    /// `count()`: the number of children.
    pub fn count(&self) -> Result<i64, Thrown> {
        match self.get_value(false) {
            Value::Array(a) => Ok(i64::try_from(a.len()).unwrap_or(i64::MAX)),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "count(): Argument #1 ($value) must be of type Countable|array, {} given",
                    debug_type(&other)
                ),
                0,
            )),
        }
    }

    /// `getIterator()`: the children, by key.
    pub fn get_iterator(&self) -> Result<Vec<(Value, Value)>, Thrown> {
        match self.get_value(false) {
            Value::Array(a) => Ok(a.iter().map(|(k, v)| (k.to_value(), v.clone())).collect()),
            other => Err(Thrown::new(
                "LogicException",
                format!(
                    "\"{CLASS}\" object holds non-iterable type \"{}\".",
                    debug_type(&other)
                ),
                0,
            )),
        }
    }

    /// `__get($key)` (and `offsetGet()`): the child's `Data` for a
    /// structure or a string stub, its value for a scalar, `null` when
    /// there is no such child.
    pub fn get(&self, key: &Key) -> Value {
        let Some(data) = self.seek(key) else {
            return Value::Null;
        };
        match data.get_stub(&data.at(data.position, &data.key)) {
            Item::Stub(_) => data.to_value(),
            Item::Value(Value::Array(a)) if a.is_empty() => data.to_value(),
            Item::Value(value) => value,
        }
    }

    /// `__isset($key)` (and `offsetExists()`).
    pub fn isset(&self, key: &Key) -> bool {
        self.seek(key).is_some()
    }

    fn immutable() -> Thrown {
        Thrown::new(
            "BadMethodCallException",
            format!("{CLASS} objects are immutable."),
            0,
        )
    }

    /// `offsetSet()`: refused.
    pub fn offset_set() -> Result<(), Thrown> {
        Err(Self::immutable())
    }

    /// `offsetUnset()`: refused.
    pub fn offset_unset() -> Result<(), Thrown> {
        Err(Self::immutable())
    }

    /// `__toString()`: the value of a scalar, `<type> (count=N)` for a
    /// structure.
    pub fn to_php_string(&self) -> PhpString {
        match self.get_value(false) {
            Value::Array(a) => PhpString::from(format!(
                "{} (count={})",
                self.get_type().unwrap_or_default(),
                a.len()
            )),
            value => crate::string(&value),
        }
    }

    /// `withMaxDepth()`: a copy with that depth limit.
    #[must_use]
    pub fn with_max_depth(&self, max_depth: i64) -> Self {
        let mut data = self.clone();
        data.max_depth = max_depth;
        data
    }

    /// `withMaxItemsPerDepth()`.
    #[must_use]
    pub fn with_max_items_per_depth(&self, max_items_per_depth: i64) -> Self {
        let mut data = self.clone();
        data.max_items_per_depth = max_items_per_depth;
        data
    }

    /// `withRefHandles()`.
    #[must_use]
    pub fn with_ref_handles(&self, use_ref_handles: bool) -> Self {
        let mut data = self.clone();
        data.use_ref_handles = if use_ref_handles { -1 } else { 0 };
        data
    }

    /// `withContext()`.
    #[must_use]
    pub fn with_context(&self, context: PhpArray) -> Self {
        let mut data = self.clone();
        data.context = context;
        data
    }

    /// `getContext()`.
    pub const fn get_context(&self) -> &PhpArray {
        &self.context
    }

    /// `seek($key)`: the `Data` of a child of an array, an object (the key
    /// as a public, dynamic, protected, virtual or private property) or a
    /// resource.
    pub fn seek(&self, key: &Key) -> Option<Self> {
        let Item::Stub(item) = self.get_stub(&self.current()) else {
            return None;
        };
        if item.position == 0 {
            return None;
        }
        let name = key.bytes();
        let mut keys = vec![key.clone()];
        match item.r#type {
            Stub::TYPE_OBJECT => {
                for prefix in [
                    Caster::PREFIX_DYNAMIC,
                    Caster::PREFIX_PROTECTED,
                    Caster::PREFIX_VIRTUAL,
                ] {
                    keys.push(Key::from_bytes(&[prefix.as_bytes(), &name].concat()));
                }
                keys.push(Key::from_bytes(
                    &[b"\0", item.class_str().as_bytes(), b"\0", &name].concat(),
                ));
            }
            Stub::TYPE_ARRAY | Stub::TYPE_RESOURCE => {}
            _ => return None,
        }
        let position = usize::try_from(item.position).ok()?;
        let children = self.row(position)?;
        let key = keys.into_iter().find(|k| children.contains_key(k))?;
        let mut data = self.clone();
        data.key = key;
        data.position = position;
        Some(data)
    }

    /// `dump()`: walks the value, calling the dumper for each item.
    pub fn dump(&self, dumper: &mut dyn DumperInterface) -> Result<(), Thrown> {
        let mut refs = Refs::default();
        let mut cursor = Cursor {
            hash_type: -1,
            ..Cursor::default()
        };
        cursor.attr = match self.context.get(&Key::from(SOURCE_CONTEXT_PROVIDER)) {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        };
        let label = self
            .context
            .get(&Key::from("label"))
            .map_or_else(PhpString::default, crate::string);
        if !cursor.attr.is_empty() || !label.as_bytes().is_empty() {
            dumper.dump_scalar(&mut cursor, "label", &Value::String(label));
        }
        cursor.hash_type = 0;
        let item = self.at(self.position, &self.key);
        self.dump_item(dumper, &mut cursor, &mut refs, &item)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one function, as dumpItem() is upstream"
    )]
    fn dump_item(
        &self,
        dumper: &mut dyn DumperInterface,
        cursor: &mut Cursor,
        refs: &mut Refs,
        item: &Value,
    ) -> Result<(), Thrown> {
        cursor.ref_index = 0;
        cursor.soft_ref_to = 0;
        cursor.soft_ref_handle = 0;
        cursor.soft_ref_count = 0;
        cursor.hard_ref_to = 0;
        cursor.hard_ref_handle = 0;
        cursor.hard_ref_count = 0;
        let mut first_seen = true;

        let r#type;
        let resolved = match StubObject::from_value(item) {
            None => {
                cursor.attr = PhpArray::new();
                r#type = gettype(item).to_owned();
                if matches!(item, Value::Array(a) if !a.is_empty()) {
                    self.get_stub(item)
                } else {
                    Item::Value(item.clone())
                }
            }
            Some(stub) => {
                let stub = stub.get();
                if stub.r#type == Stub::TYPE_REF {
                    if stub.handle != 0 {
                        let r = stub.handle - (i64::MAX >> 1);
                        if let Some(index) = refs.map.get(&r) {
                            first_seen = false;
                            cursor.hard_ref_to = *index;
                        } else {
                            let index = refs.next(cursor.ref_index);
                            cursor.ref_index = index;
                            refs.map.insert(r, index);
                            cursor.hard_ref_to = index;
                        }
                        cursor.hard_ref_handle = self.use_ref_handles & stub.handle;
                        cursor.hard_ref_count = if stub.handle > 0 { stub.ref_count } else { 0 };
                    }
                    cursor.attr = stub.attr.clone();
                    r#type = match &stub.class {
                        Value::String(s) if !s.as_bytes().is_empty() => stub.class_str(),
                        Value::Int(i) if *i != 0 => i.to_string(),
                        _ => gettype(&stub.value).to_owned(),
                    };
                    self.get_stub(&stub.value)
                } else {
                    r#type = String::new();
                    Item::Stub(stub)
                }
            }
        };

        match resolved {
            Item::Stub(mut item) => {
                if item.ref_count != 0 {
                    if let Some(index) = refs.map.get(&item.handle) {
                        first_seen = false;
                        cursor.soft_ref_to = *index;
                    } else {
                        let index = refs.next(cursor.ref_index);
                        cursor.ref_index = index;
                        refs.map.insert(item.handle, index);
                        cursor.soft_ref_to = index;
                    }
                }
                cursor.soft_ref_handle = self.use_ref_handles & item.handle;
                cursor.soft_ref_count = item.ref_count;
                cursor.attr = item.attr.clone();
                let mut cut = item.cut;

                let mut children = PhpArray::new();
                if item.position != 0 && first_seen {
                    let position = usize::try_from(item.position).unwrap_or(0);
                    children = self.row(position).cloned().unwrap_or_default();
                    if cursor.stop {
                        if cut >= 0 {
                            cut += len(&children);
                        }
                        children = PhpArray::new();
                    }
                }

                match item.r#type {
                    Stub::TYPE_STRING => {
                        let str = crate::string(&item.value);
                        dumper.dump_string(
                            cursor,
                            &str,
                            item.class == Value::Int(Stub::STRING_BINARY),
                            cut,
                        );
                    }
                    Stub::TYPE_ARRAY | Stub::TYPE_OBJECT | Stub::TYPE_RESOURCE => {
                        if item.r#type == Stub::TYPE_ARRAY {
                            item.r#type = int(&item.class);
                            item.class = item.value.clone();
                        }
                        let mut with_children = !children.is_empty()
                            && cursor.depth != self.max_depth
                            && self.max_items_per_depth != 0;
                        dumper.enter_hash(cursor, item.r#type, &item.class, with_children);
                        if with_children {
                            if cursor.skip_children {
                                with_children = false;
                                cut = -1;
                            } else {
                                cut = self.dump_children(
                                    dumper,
                                    cursor,
                                    refs,
                                    &children,
                                    cut,
                                    item.r#type,
                                    !item.class.is_null(),
                                )?;
                            }
                        } else if !children.is_empty() && cut >= 0 {
                            cut += len(&children);
                        }
                        cursor.skip_children = false;
                        dumper.leave_hash(cursor, item.r#type, &item.class, with_children, cut);
                    }
                    Stub::TYPE_SCALAR => {
                        let value = item
                            .attr
                            .get(&Key::from("value"))
                            .cloned()
                            .unwrap_or(Value::Null);
                        dumper.dump_scalar(cursor, "default", &value);
                    }
                    other => {
                        return Err(Thrown::new(
                            "RuntimeException",
                            format!("Unexpected Stub type: \"{other}\"."),
                            0,
                        ));
                    }
                }
            }
            Item::Value(value) => {
                if r#type == "array" {
                    dumper.enter_hash(cursor, Cursor::HASH_INDEXED, &Value::Int(0), false);
                    dumper.leave_hash(cursor, Cursor::HASH_INDEXED, &Value::Int(0), false, 0);
                } else if r#type == "string" {
                    dumper.dump_string(cursor, &crate::string(&value), false, 0);
                } else {
                    dumper.dump_scalar(cursor, &r#type, &value);
                }
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "dumpChildren()'s parameters, one for one"
    )]
    fn dump_children(
        &self,
        dumper: &mut dyn DumperInterface,
        parent_cursor: &mut Cursor,
        refs: &mut Refs,
        children: &PhpArray,
        hash_cut: i64,
        hash_type: i64,
        dump_keys: bool,
    ) -> Result<i64, Thrown> {
        let mut cursor = parent_cursor.clone();
        cursor.depth += 1;
        cursor.hash_type = hash_type;
        cursor.hash_index = 0;
        cursor.hash_length = len(children);
        cursor.hash_cut = hash_cut;

        for (key, child) in children.iter() {
            cursor.hash_key_is_binary = match key {
                Key::Str(s) => !s.as_bytes().is_empty() && str::from_utf8(s.as_bytes()).is_err(),
                Key::Int(_) => false,
            };
            cursor.hash_key = if dump_keys {
                key.to_value()
            } else {
                Value::Null
            };
            self.dump_item(dumper, &mut cursor, refs, child)?;
            cursor.hash_index += 1;
            if cursor.hash_index == self.max_items_per_depth || cursor.stop {
                parent_cursor.stop = true;
                return Ok(if hash_cut >= 0 {
                    hash_cut + cursor.hash_length - cursor.hash_index
                } else {
                    hash_cut
                });
            }
        }
        Ok(hash_cut)
    }
}

/// `$refs` of `dump()`: reference index by handle, `$refs[0]` the last
/// index given.
#[derive(Default)]
struct Refs {
    last: i64,
    map: HashMap<i64, i64>,
}

impl Refs {
    /// `$cursor->refIndex ?: ++$refs[0]`.
    const fn next(&mut self, ref_index: i64) -> i64 {
        if ref_index != 0 {
            ref_index
        } else {
            self.last += 1;
            self.last
        }
    }
}

fn len(array: &PhpArray) -> i64 {
    i64::try_from(array.len()).unwrap_or(i64::MAX)
}

fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        Value::Bool(b) => i64::from(*b),
        _ => 0,
    }
}

/// `gettype()`.
pub(crate) fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(r) => r.type_name(),
    }
}

/// `get_debug_type()`.
pub(crate) fn debug_type(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(o) => {
            php2rs_compatibility_tools::value::value::debug_class_name(o.class()).to_owned()
        }
        Value::Resource(r) => r.debug_type().to_owned(),
    }
}

impl PhpObject for Data {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let private = |name: &str| Key::from_bytes(format!("\0{CLASS}\0{name}").as_bytes());
        let mut a = PhpArray::new();
        a.insert(
            private("data"),
            Value::Array(PhpArray::list(self.data.iter().cloned().map(Value::Array))),
        );
        a.insert(
            private("position"),
            Value::Int(i64::try_from(self.position).unwrap_or(i64::MAX)),
        );
        a.insert(private("key"), self.key.to_value());
        a.insert(private("maxDepth"), Value::Int(self.max_depth));
        a.insert(
            private("maxItemsPerDepth"),
            Value::Int(self.max_items_per_depth),
        );
        a.insert(private("useRefHandles"), Value::Int(self.use_ref_handles));
        a.insert(private("context"), Value::Array(self.context.clone()));
        a
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(Self::to_php_string(self))
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "ArrayAccess",
            "Countable",
            "IteratorAggregate",
            "Traversable",
            "Stringable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    /// The public methods that templates call on a clone.
    fn methods(&self) -> Vec<String> {
        [
            "getType",
            "getValue",
            "withMaxDepth",
            "withMaxItemsPerDepth",
            "withRefHandles",
            "withContext",
            "getContext",
            "seek",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = |i: usize| arguments.get(i).unwrap_or(&Value::Null);
        let int = |i: usize| php2rs_compatibility_tools::value::ops::to_int(argument(i));
        let nullable = |data: Option<Self>| data.map_or(Value::Null, |data| data.to_value());
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "gettype" => self
                .get_type()
                .map_or(Value::Null, |kind| Value::from(kind.as_str())),
            "getvalue" => self.get_value(argument(0).is_truthy()),
            "withmaxdepth" => self.with_max_depth(int(0)).to_value(),
            "withmaxitemsperdepth" => self.with_max_items_per_depth(int(0)).to_value(),
            "withrefhandles" => self.with_ref_handles(argument(0).is_truthy()).to_value(),
            "withcontext" => self
                .with_context(argument(0).as_array().cloned().unwrap_or_default())
                .to_value(),
            "getcontext" => Value::Array(self.get_context().clone()),
            "seek" => nullable(self.seek(&Key::from_value(argument(0))?)),
            _ => return None,
        }))
    }

    /// `__isset()` and `__get()`: `None` for a key the data does not have.
    fn property(&self, name: &[u8]) -> Option<Value> {
        let key = Key::from_bytes(name);
        self.isset(&key).then(|| self.get(&key))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        Some(Ok(self.get(&string_key(offset))))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(self.isset(&string_key(offset))))
    }

    fn offset_set(&self, _offset: Option<&Value>, _value: Value) -> Option<Result<(), Thrown>> {
        Some(Self::offset_set())
    }

    fn offset_unset(&self, _offset: &Value) -> Option<Result<(), Thrown>> {
        Some(Self::offset_unset())
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(self.count())
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(self.get_iterator())
    }
}

/// `$item` as `unserialize()` makes it with the class `Stub` loaded: an
/// item that was read back as another object (a `__PHP_Incomplete_Class`
/// or a generic object) of the class `Stub` is a stub again.
fn restore_stub(item: &Value) -> Value {
    let Value::Object(object) = item else {
        return item.clone();
    };
    if StubObject::from_object(object).is_some() {
        return item.clone();
    }
    let properties = object.properties();
    let class = properties
        .get(&Key::from("__PHP_Incomplete_Class_Name"))
        .and_then(Value::to_php_string)
        .unwrap_or_else(|| PhpString::from(object.class()));
    if !class
        .as_bytes()
        .eq_ignore_ascii_case(Kind::Stub.class().as_bytes())
    {
        return item.clone();
    }
    let mut stub = Stub::from_serialized(&properties);
    stub.value = restore_stub(&stub.value);
    StubObject::new(Kind::Stub, stub).to_value()
}

/// The key `__isset(string $key)` / `__get(string $key)` look for: the
/// offset as a string, then as PHP keys it.
fn string_key(offset: &Value) -> Key {
    Key::from_bytes(crate::string(offset).as_bytes())
}
