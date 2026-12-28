//! `Type::getMismatches()`: where and why a type does not accept a value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Type.php Type/ArrayShapeType.php Type/CollectionType.php Type/ObjectShapeType.php Type/UnionType.php

use php2rs_compatibility_tools::value::{Key, Thrown, Value};

use super::{ArrayShapeType, CollectionType, ObjectShapeType, ShapeItem, base_accepts};
use crate::{Type, TypeMismatch};

type Mismatches = Result<Vec<TypeMismatch>, Thrown>;

impl Type {
    /// `getMismatches($value)`: where and why the type does not accept
    /// `value`; none when it accepts it. Errs with what user code threw
    /// while the value was iterated.
    pub fn get_mismatches(&self, value: &Value) -> Mismatches {
        match self {
            Self::Collection(t) => collection_mismatches(self, t, value),
            Self::ArrayShape(t) => array_shape_mismatches(self, t, value),
            Self::ObjectShape(t) => object_shape_mismatches(self, t, value),
            Self::Union(_) | Self::Nullable(_) => {
                union_mismatches(self, self.get_types().unwrap_or_default(), value)
            }
            _ => self.own_mismatches(value),
        }
    }

    /// `getMismatches()` of the base class.
    fn own_mismatches(&self, value: &Value) -> Mismatches {
        Ok(if self.accepts(value)? {
            Vec::new()
        } else {
            vec![self.mismatch(value)]
        })
    }

    /// `new TypeMismatch('', $this, get_debug_type($value))`.
    fn mismatch(&self, value: &Value) -> TypeMismatch {
        TypeMismatch::new("", self.clone(), Some(value.debug_type()))
    }
}

fn key_text(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

fn item_path(key: &Key) -> String {
    format!("[{}]", key_text(key))
}

fn item_of<'a>(shape: &'a [(Key, ShapeItem)], key: &Key) -> Option<&'a ShapeItem> {
    shape.iter().find(|(k, _)| k == key).map(|(_, item)| item)
}

fn add_below(mismatches: &mut Vec<TypeMismatch>, path: &str, below: Vec<TypeMismatch>) {
    mismatches.extend(below.into_iter().map(|m| m.with_parent_path(path)));
}

fn collection_mismatches(this: &Type, collection: &CollectionType, value: &Value) -> Mismatches {
    let Value::Array(array) = value else {
        return this.own_mismatches(value);
    };
    if (collection.is_list() && !array.is_list()) || !base_accepts(this, value)? {
        return this.own_mismatches(value);
    }

    let key_type = collection.get_collection_key_type();
    let value_type = collection.get_collection_value_type();
    let mut mismatches = Vec::new();
    for (key, item) in array.iter() {
        if !key_type.accepts(&key.to_value())? {
            return Ok(vec![this.mismatch(value)]);
        }
        add_below(
            &mut mismatches,
            &item_path(key),
            value_type.get_mismatches(item)?,
        );
    }
    Ok(mismatches)
}

fn array_shape_mismatches(this: &Type, shape: &ArrayShapeType, value: &Value) -> Mismatches {
    let array = match value {
        Value::Array(array) if !shape.as_collection().is_list() || array.is_list() => array,
        _ => return Ok(vec![this.mismatch(value)]),
    };

    let mut mismatches = Vec::new();
    for (key, item) in shape.get_shape() {
        let path = item_path(key);
        if let Some(item_value) = array.get(key) {
            add_below(&mut mismatches, &path, item.ty.get_mismatches(item_value)?);
        } else if !item.optional {
            mismatches.push(TypeMismatch::new(path, item.ty.clone(), None::<String>));
        }
    }

    for (key, item_value) in array.iter() {
        if item_of(shape.get_shape(), key).is_some() {
            continue;
        }
        let path = item_path(key);
        match (shape.get_extra_key_type(), shape.get_extra_value_type()) {
            (Some(extra_key), Some(extra_value)) if extra_key.accepts(&key.to_value())? => {
                add_below(
                    &mut mismatches,
                    &path,
                    extra_value.get_mismatches(item_value)?,
                );
            }
            _ => mismatches.push(TypeMismatch::new(
                path,
                Type::never(),
                Some(item_value.debug_type()),
            )),
        }
    }
    Ok(mismatches)
}

fn object_shape_mismatches(this: &Type, shape: &ObjectShapeType, value: &Value) -> Mismatches {
    let Value::Object(object) = value else {
        return Ok(vec![this.mismatch(value)]);
    };

    let vars = ObjectShapeType::object_vars(&**object);
    let mut mismatches = Vec::new();
    for (key, item) in shape.get_shape() {
        if let Some(item_value) = vars.get(key) {
            add_below(
                &mut mismatches,
                &key_text(key),
                item.ty.get_mismatches(item_value)?,
            );
        } else if !item.optional {
            mismatches.push(TypeMismatch::new(
                key_text(key),
                item.ty.clone(),
                None::<String>,
            ));
        }
    }
    for (key, item_value) in vars.iter() {
        if item_of(shape.get_shape(), key).is_none() {
            mismatches.push(TypeMismatch::new(
                key_text(key),
                Type::never(),
                Some(item_value.debug_type()),
            ));
        }
    }
    Ok(mismatches)
}

fn union_mismatches(this: &Type, types: &[Type], value: &Value) -> Mismatches {
    // the mismatches of the members of the same kind as the value, e.g. an
    // array for an array shape, whose contents mismatch
    let mut same_kind = Vec::new();
    for ty in types {
        let mismatches = ty.get_mismatches(value)?;
        if mismatches.is_empty() {
            return Ok(mismatches);
        }
        if mismatches.iter().all(|m| !m.path.is_empty()) {
            same_kind.push(mismatches);
        }
    }
    Ok(if same_kind.len() == 1 {
        same_kind.remove(0)
    } else {
        vec![this.mismatch(value)]
    })
}
