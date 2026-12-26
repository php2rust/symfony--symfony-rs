//! Port of Symfony\Component\VarDumper\Cloner\VarCloner.php: clones a
//! value breadth-first into the queue a [`Data`] reads.
//!
//! PHP references (`&$value`) do not exist in a [`Value`], so no hard
//! reference stub is made. A class name at the top is not made a
//! `ClassDumpStub`: a Rust program has no class table to look it up in
//! (a caller can dump one made with `caster::class_dump_stub::new()`).
//! Object handles are [`object_id`]s.
//!
//! Upstream: symfony/var-dumper Cloner/VarCloner.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, PhpString, Value};

use super::abstract_cloner::{AbstractCloner, CasterFn, ClonerInterface};
use super::data::Data;
use super::stub::{Kind, Stub, StubObject};

/// `spl_object_id()`: a number for each live object, the same for the
/// same object while it lives.
pub fn object_id(object: &Object) -> i64 {
    type Registry = (i64, HashMap<usize, (Weak<dyn PhpObject>, i64)>);
    static IDS: Mutex<Option<Registry>> = Mutex::new(None);
    let mut ids = IDS.lock().unwrap_or_else(PoisonError::into_inner);
    let (last, map) = ids.get_or_insert_with(|| (0, HashMap::new()));
    let address = Arc::as_ptr(object).cast::<()>() as usize;
    if let Some((weak, id)) = map.get(&address)
        && weak.upgrade().is_some_and(|o| Arc::ptr_eq(&o, object))
    {
        return *id;
    }
    map.retain(|_, (weak, _)| weak.strong_count() > 0);
    *last += 1;
    map.insert(address, (Arc::downgrade(object), *last));
    *last
}

/// `VarCloner`.
#[derive(Clone)]
pub struct VarCloner {
    base: AbstractCloner,
}

impl Default for VarCloner {
    fn default() -> Self {
        Self::new(None)
    }
}

/// The stub an item becomes, if any.
enum Current {
    None,
    /// `$arrayStub`: an array, as `[class => position]`.
    Array {
        class: i64,
        position: i64,
        cut: i64,
    },
    Stub(Arc<StubObject>),
}

impl VarCloner {
    /// `new VarCloner($casters)`.
    pub fn new(casters: Option<Vec<(String, CasterFn)>>) -> Self {
        Self {
            base: AbstractCloner::new(casters),
        }
    }

    /// `addCasters()`.
    pub fn add_casters(&mut self, casters: impl IntoIterator<Item = (String, CasterFn)>) {
        self.base.add_casters(casters);
    }

    /// `setMaxItems()`.
    pub const fn set_max_items(&mut self, max_items: i64) {
        self.base.set_max_items(max_items);
    }

    /// `setMaxString()`.
    pub const fn set_max_string(&mut self, max_string: i64) {
        self.base.set_max_string(max_string);
    }

    /// `setMinDepth()`.
    pub const fn set_min_depth(&mut self, min_depth: i64) {
        self.base.set_min_depth(min_depth);
    }

    /// `cloneVar($var, $filter)`.
    pub fn clone_var_filtered(&mut self, var: &Value, filter: i64) -> Data {
        self.base.filter = filter;
        let data = Data::new(self.do_clone(var));
        self.base.previous_exceptions.clear();
        data
    }

    #[expect(clippy::too_many_lines, reason = "one loop, as doClone() is upstream")]
    fn do_clone(&mut self, var: &Value) -> Vec<PhpArray> {
        let mut len: i64 = 1;
        let mut pos: i64 = 0;
        let mut queue: Vec<PhpArray> = vec![PhpArray::list([var.clone()])];
        let mut obj_refs: HashMap<i64, Arc<StubObject>> = HashMap::new();
        let mut objects: Vec<Object> = Vec::new();
        let mut res_refs: HashMap<i64, Arc<StubObject>> = HashMap::new();
        let max_items = self.base.max_items;
        let max_string = self.base.max_string;
        let min_depth = self.base.min_depth;
        let mut current_depth = 0;
        let mut current_depth_final_index: i64 = 0;
        let mut minimum_depth_reached = min_depth == 0;

        let mut i: i64 = 0;
        while i < len {
            if i > current_depth_final_index {
                current_depth += 1;
                current_depth_final_index = len - 1;
                if current_depth >= min_depth {
                    minimum_depth_reached = true;
                }
            }

            let index = usize::try_from(i).unwrap_or(usize::MAX);
            let vals = queue.get(index).cloned().unwrap_or_default();
            let mut out = vals.clone();
            for (k, v) in vals.iter() {
                let mut a: Option<PhpArray> = None;
                let mut stub = Current::None;

                match v {
                    Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) => continue,
                    Value::String(s) => {
                        let bytes = s.as_bytes();
                        if bytes.is_empty() {
                            continue;
                        }
                        let new = match str::from_utf8(bytes) {
                            Err(_) => {
                                let mut new = Stub {
                                    r#type: Stub::TYPE_STRING,
                                    class: Value::Int(Stub::STRING_BINARY),
                                    ..Stub::default()
                                };
                                let cut =
                                    i64::try_from(bytes.len()).unwrap_or(i64::MAX) - max_string;
                                if max_string >= 0 && cut > 0 {
                                    new.cut = cut;
                                    let keep = usize::try_from(max_string).unwrap_or(0);
                                    new.value = Value::String(PhpString::from(&bytes[..keep]));
                                } else {
                                    new.value = v.clone();
                                }
                                new
                            }
                            Ok(text) => {
                                let long = usize::try_from(1 + (max_string >> 2))
                                    .is_ok_and(|at| bytes.len() > at);
                                let chars = i64::try_from(text.chars().count()).unwrap_or(0);
                                if max_string >= 0 && long && chars - max_string > 0 {
                                    let keep = usize::try_from(max_string).unwrap_or(0);
                                    Stub {
                                        r#type: Stub::TYPE_STRING,
                                        class: Value::Int(Stub::STRING_UTF8),
                                        cut: chars - max_string,
                                        value: Value::from(
                                            text.chars().take(keep).collect::<String>(),
                                        ),
                                        ..Stub::default()
                                    }
                                } else {
                                    continue;
                                }
                            }
                        };
                        stub = Current::Stub(StubObject::new(Kind::Stub, new));
                    }
                    Value::Array(array) => {
                        if array.is_empty() {
                            continue;
                        }
                        stub = Current::Array {
                            class: if array.is_list() {
                                Stub::ARRAY_INDEXED
                            } else {
                                Stub::ARRAY_ASSOC
                            },
                            position: 0,
                            cut: 0,
                        };
                        a = Some(array.clone());
                    }
                    Value::Object(object) => {
                        let mut h = object_id(object);
                        let mut registered = true;
                        if !obj_refs.contains_key(&h) {
                            let mut new = Stub {
                                r#type: Stub::TYPE_OBJECT,
                                class: Value::from(object.class()),
                                value: v.clone(),
                                handle: h,
                                ..Stub::default()
                            };
                            let mut cast = self.base.cast_object(&mut new, i > 0);
                            if !v.identical(&new.value) {
                                if new.r#type != Stub::TYPE_OBJECT
                                    || matches!(new.value, Value::Null)
                                {
                                    registered = false;
                                } else if let Value::Object(replaced) = &new.value {
                                    h = object_id(replaced);
                                    new.handle = h;
                                }
                            }
                            if registered {
                                new.value = Value::Null;
                                if max_items >= 0 && max_items <= pos && minimum_depth_reached {
                                    new.cut = i64::try_from(cast.len()).unwrap_or(i64::MAX);
                                    cast = PhpArray::new();
                                }
                            }
                            a = Some(cast);
                            stub = Current::Stub(StubObject::new(Kind::Stub, new));
                        }
                        if registered {
                            if let Some(existing) = obj_refs.get(&h) {
                                existing.lock().ref_count += 1;
                                stub = Current::Stub(existing.clone());
                                a = None;
                            } else if let Current::Stub(new) = &stub {
                                obj_refs.insert(h, new.clone());
                                objects.push(object.clone());
                            }
                        }
                    }
                    Value::Resource(resource) => {
                        let h = resource.id();
                        if let Some(existing) = res_refs.get(&h) {
                            existing.lock().ref_count += 1;
                            stub = Current::Stub(existing.clone());
                        } else {
                            let mut new = Stub {
                                r#type: Stub::TYPE_RESOURCE,
                                class: Value::from(match resource.resource_type() {
                                    "Unknown" => "Closed",
                                    other => other,
                                }),
                                value: v.clone(),
                                handle: h,
                                ..Stub::default()
                            };
                            let mut cast = self.base.cast_resource(&mut new, i > 0);
                            new.value = Value::Null;
                            if max_items >= 0 && max_items <= pos && minimum_depth_reached {
                                new.cut = i64::try_from(cast.len()).unwrap_or(i64::MAX);
                                cast = PhpArray::new();
                            }
                            a = Some(cast);
                            let new = StubObject::new(Kind::Stub, new);
                            res_refs.insert(h, new.clone());
                            stub = Current::Stub(new);
                        }
                    }
                }

                if let Some(mut items) = a.filter(|a| !a.is_empty()) {
                    let count = i64::try_from(items.len()).unwrap_or(i64::MAX);
                    let cut = match &stub {
                        Current::Array { cut, .. } => *cut,
                        Current::Stub(s) => s.lock().cut,
                        Current::None => 0,
                    };
                    let mut new_position = None;
                    let mut new_cut = cut;
                    if !minimum_depth_reached || max_items < 0 {
                        new_position = Some(len);
                    } else if pos < max_items {
                        pos += count;
                        if max_items < pos {
                            items = slice(&items, count + max_items - pos);
                            if cut >= 0 {
                                new_cut += pos - max_items;
                            }
                        }
                        new_position = Some(len);
                    } else if cut >= 0 {
                        new_cut += count;
                        new_position = Some(0);
                    }
                    if let Some(position) = new_position {
                        if position != 0 {
                            queue.push(items);
                            len += 1;
                        }
                        match &mut stub {
                            Current::Array {
                                position: p,
                                cut: c,
                                ..
                            } => {
                                *p = position;
                                *c = new_cut;
                            }
                            Current::Stub(s) => {
                                let mut s = s.lock();
                                s.position = position;
                                s.cut = new_cut;
                            }
                            Current::None => {}
                        }
                    }
                }

                let item = match stub {
                    Current::None => continue,
                    Current::Array {
                        class,
                        position,
                        cut,
                    } => {
                        let mut array = PhpArray::new();
                        if cut != 0 {
                            array.insert(Key::Int(0), Value::Int(cut));
                        }
                        array.insert(Key::Int(class), Value::Int(position));
                        Value::Array(array)
                    }
                    Current::Stub(s) => s.to_value(),
                };
                out.insert(k.clone(), item);
            }
            if let Some(slot) = queue.get_mut(index) {
                *slot = out;
            }
            i += 1;
        }
        drop(objects);
        queue
    }
}

/// `array_slice($a, 0, $length, true)` for a length below `count($a)`.
fn slice(a: &PhpArray, length: i64) -> PhpArray {
    let keep = usize::try_from(length).unwrap_or(0);
    let mut out = PhpArray::new();
    for (k, v) in a.iter().take(keep) {
        out.insert(k.clone(), v.clone());
    }
    out
}

impl ClonerInterface for VarCloner {
    fn clone_var(&mut self, var: &Value) -> Data {
        self.clone_var_filtered(var, 0)
    }
}
