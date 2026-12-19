//! A copy of the definitions and arguments a container holds, down to the
//! inline ones: what `PhpDumper` writes and `require` builds again, so
//! that no change reaches from one loaded container to another.
//!
//! An object met twice is copied once (an inline definition used in two
//! places stays one service). References, expressions, enum cases and the
//! other immutable objects are kept as they are.
//!
//! Upstream: none

use std::collections::HashMap;

use php_value::object::StdClass;
use php_value::{Object, PhpArray, PhpObject as _, Value};

use crate::argument::{Argument, IteratorArgument, ServiceClosureArgument, ServiceLocatorArgument};
use crate::definition::Definition;
use crate::object::{address, downcast};

/// One copy: the objects copied so far, by their address.
#[derive(Default)]
pub(crate) struct DeepCopy {
    copies: HashMap<usize, Value>,
}

impl DeepCopy {
    pub(crate) fn definition(&mut self, definition: &Definition) -> Definition {
        let copy = self.value(&definition.to_value());
        Definition::from_value(&copy).unwrap_or_else(|| definition.clone_object())
    }

    pub(crate) fn array(&mut self, array: &PhpArray) -> PhpArray {
        let mut copy = PhpArray::new();
        for (key, value) in array.iter() {
            copy.insert(key.clone(), self.value(value));
        }
        copy
    }

    fn value(&mut self, value: &Value) -> Value {
        match value {
            Value::Array(array) => Value::Array(self.array(array)),
            Value::Object(object) => {
                if let Some(copy) = self.copies.get(&address(object)) {
                    return copy.clone();
                }
                self.object(value, object)
            }
            scalar => scalar.clone(),
        }
    }

    fn object(&mut self, value: &Value, object: &Object) -> Value {
        let copy = if let Some(definition) = Definition::from_value(value) {
            let copy = definition.clone_object();
            // before its values, which may hold the definition itself
            self.copies.insert(address(object), copy.to_value());
            copy.map_values(&mut |value| self.value(value));
            return copy.to_value();
        } else if let Some(argument) = Argument::from_value(value) {
            match argument {
                Argument::Iterator(argument) => {
                    let copy: IteratorArgument = argument.clone_object();
                    copy.set_values(self.array(&argument.values()));
                    copy.to_value()
                }
                Argument::ServiceClosure(argument) => {
                    ServiceClosureArgument::new(self.value(&argument.value())).to_value()
                }
                Argument::ServiceLocator(argument) => {
                    ServiceLocatorArgument::new(self.array(&argument.values())).to_value()
                }
                Argument::Bound(_) | Argument::EnvClosure(_) => value.clone(),
            }
        } else if let Some(object) = downcast::<StdClass>(value) {
            StdClass::object(self.array(&object.properties()))
        } else {
            return value.clone();
        };
        self.copies.insert(address(object), copy.clone());
        copy
    }
}
