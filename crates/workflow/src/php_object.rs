//! The workflow's value types as PHP objects, for code that passes them
//! through PHP values (Twig templates, `WorkflowExtension`): a
//! [`Transition`] (`getName()`, `getFroms()`, `getTos()`), a [`Marking`]
//! (`has()`, `getPlaces()`, `getContext()`), a [`TransitionBlocker`]
//! (`getMessage()`, `getCode()`, `getParameters()`) and a
//! [`TransitionBlockerList`] (`has()`, `isEmpty()`, `count()`, and
//! `foreach` over its blockers). The properties are the private ones of
//! the PHP classes.
//!
//! A transition keeps its identity as a value: [`transition_of`] gives
//! back the same `Arc<Transition>` (the metadata store keys transitions by
//! identity).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::marking::Marking;
use crate::transition::Transition;
use crate::transition_blocker::{Parameter, TransitionBlocker};
use crate::transition_blocker_list::TransitionBlockerList;

/// The key of the private property `name` of `class` in `(array)`.
fn private_key(class: &str, name: &str) -> Key {
    let mut key = Vec::with_capacity(class.len() + name.len() + 2);
    key.push(0);
    key.extend_from_slice(class.as_bytes());
    key.push(0);
    key.extend_from_slice(name.as_bytes());
    Key::from(PhpString::from(key))
}

/// The `string` argument at `index`, as PHP coerces it.
fn string_argument(arguments: &[Value], index: usize) -> String {
    arguments
        .get(index)
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// A list of place names.
fn places(names: Vec<String>) -> Value {
    Value::Array(PhpArray::list(names.into_iter().map(Value::from)))
}

/// The arcs of a transition side, as `Arc` objects.
fn arcs(arcs: &[crate::arc::Arc]) -> Value {
    Value::Array(PhpArray::list(arcs.iter().map(|arc| {
        let mut properties = PhpArray::new();
        properties.insert("place", Value::from(arc.place.as_str()));
        properties.insert("weight", Value::Int(arc.weight));
        Value::new_object(
            php2rs_compatibility_tools::value::object::GenericObject::new(
                crate::arc::Arc::CLASS,
                properties,
            ),
        )
    })))
}

/// The transition a value holds (the same `Arc`).
#[must_use]
pub fn transition_of(value: &Value) -> Option<Arc<Transition>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> =
        php2rs_compatibility_tools::value::Object::clone(object);
    any.downcast::<Transition>().ok()
}

/// A transition as a value (the same `Arc`).
#[must_use]
pub fn transition_value(transition: &Arc<Transition>) -> Value {
    Value::Object(Arc::clone(transition) as php2rs_compatibility_tools::value::Object)
}

impl PhpObject for Transition {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private_key(Self::CLASS, "name"),
            Value::from(self.get_name()),
        );
        properties.insert(private_key(Self::CLASS, "fromArcs"), arcs(self.froms()));
        properties.insert(private_key(Self::CLASS, "toArcs"), arcs(self.tos()));
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["getName", "getFroms", "getTos"]
            .map(str::to_owned)
            .to_vec()
    }

    /// `getFroms($asArc = false)` and `getTos($asArc = false)`.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let as_arc = arguments.first().is_some_and(Value::is_truthy);
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.get_name()),
            "getfroms" if as_arc => arcs(self.froms()),
            "getfroms" => places(self.get_froms()),
            "gettos" if as_arc => arcs(self.tos()),
            "gettos" => places(self.get_tos()),
            _ => return None,
        }))
    }
}

/// A marking as a value.
#[must_use]
pub fn marking_value(marking: Marking) -> Value {
    Value::new_object(marking)
}

impl PhpObject for Marking {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private_key(Self::CLASS, "places"),
            Value::Array(self.get_places()),
        );
        properties.insert(
            private_key(Self::CLASS, "context"),
            self.get_context()
                .map_or(Value::Null, |context| Value::Array(context.clone())),
        );
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["has", "getPlaces", "getContext"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "has" => Value::Bool(self.has(&string_argument(arguments, 0))),
            "getplaces" => Value::Array(self.get_places()),
            "getcontext" => Value::Array(self.get_context().cloned().unwrap_or_default()),
            _ => return None,
        }))
    }
}

/// The parameters of a blocker as PHP's array.
fn blocker_parameters(blocker: &TransitionBlocker) -> PhpArray {
    let mut parameters = PhpArray::new();
    for (key, parameter) in blocker.get_parameters() {
        let value = match parameter {
            Parameter::Marking(marking) => marking_value(marking.clone()),
            Parameter::Value(value) => value.clone(),
        };
        parameters.insert(key.as_str(), value);
    }
    parameters
}

impl PhpObject for TransitionBlocker {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private_key(Self::CLASS, "message"),
            Value::from(self.get_message()),
        );
        properties.insert(
            private_key(Self::CLASS, "code"),
            Value::from(self.get_code()),
        );
        properties.insert(
            private_key(Self::CLASS, "parameters"),
            Value::Array(blocker_parameters(self)),
        );
        properties
    }

    fn methods(&self) -> Vec<String> {
        ["getMessage", "getCode", "getParameters"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::from(self.get_message()),
            "getcode" => Value::from(self.get_code()),
            "getparameters" => Value::Array(blocker_parameters(self)),
            _ => return None,
        }))
    }
}

/// The blockers of a list, as PHP's list of objects.
fn blockers(list: &TransitionBlockerList) -> PhpArray {
    PhpArray::list(
        list.iter()
            .map(|blocker| Value::new_object(blocker.clone())),
    )
}

impl PhpObject for TransitionBlockerList {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            private_key(Self::CLASS, "blockers"),
            Value::Array(blockers(self)),
        );
        properties
    }

    /// `implements \IteratorAggregate, \Countable`.
    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        ["IteratorAggregate", "Traversable", "Countable"]
            .iter()
            .any(|interface| class.eq_ignore_ascii_case(interface))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.count()).unwrap_or(i64::MAX)))
    }

    /// `getIterator()`: an `\ArrayIterator` of the blockers.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(blockers(self)
            .iter()
            .map(|(key, blocker)| (key.to_value(), blocker.clone()))
            .collect()))
    }

    fn methods(&self) -> Vec<String> {
        ["has", "isEmpty", "count"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "has" => Value::Bool(self.has(&string_argument(arguments, 0))),
            "isempty" => Value::Bool(self.is_empty()),
            "count" => Value::Int(i64::try_from(self.count()).unwrap_or(i64::MAX)),
            _ => return None,
        }))
    }
}
