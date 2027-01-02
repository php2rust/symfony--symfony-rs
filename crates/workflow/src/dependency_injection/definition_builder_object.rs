//! `DefinitionBuilder` as a PHP object, for code that makes a workflow
//! with `new` and calls the builder by name.
//!
//! Upstream: symfony/workflow DefinitionBuilder.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::exception::to_thrown;

use super::services::{METADATA_STORE_INTERFACE, argument, metadata_store_of, text, transition_of};
use super::workflow_object::definition_value;
use crate::definition::InitialPlaces;
use crate::definition_builder::DefinitionBuilder;
use crate::exception::Error;
use crate::php_object;
use crate::transition::Transition;

const METHODS: [&str; 8] = [
    "build",
    "clear",
    "setInitialPlaces",
    "addPlace",
    "addPlaces",
    "addTransitions",
    "addTransition",
    "setMetadataStore",
];

/// The builder; each of its methods but `build()` gives the same object.
#[derive(Debug)]
struct DefinitionBuilderObject {
    me: Weak<Self>,
    builder: Mutex<DefinitionBuilder>,
}

/// `new DefinitionBuilder(array $places = [], array $transitions = [])`.
pub(super) fn new_definition_builder(arguments: &PhpArray) -> DiResult<Value> {
    let object = Arc::new_cyclic(|me| DefinitionBuilderObject {
        me: Weak::clone(me),
        builder: Mutex::default(),
    });
    for (position, name, method) in [
        (0, "places", "addPlaces"),
        (1, "transitions", "addTransitions"),
    ] {
        let given = argument(arguments, position, name);
        if !given.is_null() {
            object
                .call(method, &given)
                .map_err(|thrown| symfony_dependency_injection::Error::from_thrown(&thrown))?;
        }
    }
    Ok(Value::Object(object))
}

fn type_error(method: &str, name: &str, expected: &str, given: &Value) -> Thrown {
    to_thrown(super::services::type_error(
        &format!("{}::{method}", DefinitionBuilder::CLASS),
        0,
        name,
        expected,
        given,
    ))
}

/// The items of an `array` argument.
fn items<'a>(method: &str, name: &str, given: &'a Value) -> Result<&'a PhpArray, Thrown> {
    given
        .as_array()
        .ok_or_else(|| type_error(method, name, "array", given))
}

fn transition(given: &Value) -> Result<Arc<Transition>, Thrown> {
    transition_of(given)
        .or_else(|| php_object::transition_of(given))
        .ok_or_else(|| type_error("addTransition", "transition", Transition::CLASS, given))
}

impl DefinitionBuilderObject {
    fn builder(&self) -> MutexGuard<'_, DefinitionBuilder> {
        self.builder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn call(&self, method: &str, given: &Value) -> Result<Value, Thrown> {
        let mut builder = self.builder();
        match method {
            "build" => {
                let definition = builder.build().map_err(Error::into_thrown)?;
                return Ok(definition_value(&Arc::new(definition)));
            }
            "clear" => {
                builder.clear();
            }
            "setInitialPlaces" => {
                builder.set_initial_places(match given {
                    Value::Null => InitialPlaces::None,
                    Value::Array(places) => {
                        InitialPlaces::Many(places.values().map(text).collect())
                    }
                    Value::Object(_) => {
                        return Err(type_error(
                            method,
                            "initialPlaces",
                            "array|string|null",
                            given,
                        ));
                    }
                    place => InitialPlaces::One(text(place)),
                });
            }
            "addPlace" => {
                builder.add_place(&text(given));
            }
            "addPlaces" => {
                builder.add_places(items(method, "places", given)?.values().map(text));
            }
            "addTransitions" => {
                for given in items(method, "transitions", given)?.values() {
                    builder.add_transition(transition(given)?);
                }
            }
            "addTransition" => {
                builder.add_transition(transition(given)?);
            }
            _ => {
                let store = metadata_store_of(given).ok_or_else(|| {
                    type_error(method, "metadataStore", METADATA_STORE_INTERFACE, given)
                })?;
                builder.set_metadata_store(store);
            }
        }
        Ok(self
            .me
            .upgrade()
            .map_or(Value::Null, |me| Value::Object(me)))
    }
}

impl PhpObject for DefinitionBuilderObject {
    fn class(&self) -> &str {
        DefinitionBuilder::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = METHODS
            .iter()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        Some(self.call(name, arguments.first().unwrap_or(&Value::Null)))
    }
}
