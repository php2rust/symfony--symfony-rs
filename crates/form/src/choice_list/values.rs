//! Choice lists and choice loaders as PHP values: options and config
//! attributes are PHP values, and PHP keeps these objects in them (the
//! `choice_loader` option, the `choice_list` attribute of a choice
//! field).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::callable::Callable;
use crate::choice_list::loader::{ChoiceLoaderRef, LazyChoiceLoader};
use crate::choice_list::{ArrayChoiceList, ChoiceListRef, LazyChoiceList};
use crate::exception::Error;

/// `ChoiceListInterface::class`.
pub const CHOICE_LIST_INTERFACE: &str = "Symfony\\Component\\Form\\ChoiceList\\ChoiceListInterface";

/// `ChoiceLoaderInterface::class`.
pub const CHOICE_LOADER_INTERFACE: &str =
    "Symfony\\Component\\Form\\ChoiceList\\Loader\\ChoiceLoaderInterface";

/// A choice list as a PHP object.
pub struct ChoiceListObject(ChoiceListRef);

impl std::fmt::Debug for ChoiceListObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ChoiceListObject")
            .field(&self.class())
            .finish()
    }
}

/// `list` as a PHP value.
pub fn choice_list_value(list: ChoiceListRef) -> Value {
    Value::new_object(ChoiceListObject(list))
}

/// The choice list a PHP value holds ([`choice_list_value`]).
pub fn choice_list_of(value: &Value) -> Option<ChoiceListRef> {
    let object = value.as_object()?.downcast_ref::<ChoiceListObject>()?;
    Some(Arc::clone(&object.0))
}

/// The array argument `n` of a method.
fn array_argument(arguments: &[Value], n: usize) -> Result<PhpArray, Thrown> {
    match arguments.get(n) {
        Some(Value::Array(array)) => Ok(array.clone()),
        _ => Err(Thrown::new(
            "TypeError",
            format!("Argument #{} must be of type array", n + 1),
            0,
        )),
    }
}

impl PhpObject for ChoiceListObject {
    fn class(&self) -> &str {
        let any = self.0.as_any();
        if any.is::<ArrayChoiceList>() {
            "Symfony\\Component\\Form\\ChoiceList\\ArrayChoiceList"
        } else if any.is::<LazyChoiceList>() {
            "Symfony\\Component\\Form\\ChoiceList\\LazyChoiceList"
        } else {
            CHOICE_LIST_INTERFACE
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CHOICE_LIST_INTERFACE)
            || class.eq_ignore_ascii_case(self.class())
    }

    fn methods(&self) -> Vec<String> {
        [
            "getChoices",
            "getValues",
            "getStructuredValues",
            "getOriginalKeys",
            "getChoicesForValues",
            "getValuesForChoices",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let list = &self.0;
        let result = match name.to_ascii_lowercase().as_str() {
            "getchoices" => list.get_choices(),
            "getvalues" => list.get_values(),
            "getstructuredvalues" => list.get_structured_values(),
            "getoriginalkeys" => list.get_original_keys(),
            "getchoicesforvalues" => {
                return Some(
                    array_argument(arguments, 0)
                        .and_then(|values| {
                            list.get_choices_for_values(&values)
                                .map_err(|e| e.to_thrown())
                        })
                        .map(Value::Array),
                );
            }
            "getvaluesforchoices" => {
                return Some(
                    array_argument(arguments, 0)
                        .and_then(|choices| {
                            list.get_values_for_choices(&choices)
                                .map_err(|e| e.to_thrown())
                        })
                        .map(Value::Array),
                );
            }
            _ => return None,
        };
        Some(result.map(Value::Array).map_err(|e| e.to_thrown()))
    }
}

/// A choice loader as a PHP object.
pub struct ChoiceLoaderObject(ChoiceLoaderRef);

impl std::fmt::Debug for ChoiceLoaderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ChoiceLoaderObject").finish_non_exhaustive()
    }
}

/// `loader` as a PHP value.
pub fn choice_loader_value(loader: ChoiceLoaderRef) -> Value {
    Value::new_object(ChoiceLoaderObject(loader))
}

/// The choice loader a PHP value holds ([`choice_loader_value`]).
pub fn choice_loader_of(value: &Value) -> Option<ChoiceLoaderRef> {
    let object = value.as_object()?.downcast_ref::<ChoiceLoaderObject>()?;
    Some(Arc::clone(&object.0))
}

impl PhpObject for ChoiceLoaderObject {
    fn class(&self) -> &str {
        let any = self.0.as_any();
        if any.is::<crate::choice_list::factory::cache::choice_loader::ChoiceLoader>() {
            crate::choice_list::factory::cache::choice_loader::ChoiceLoader::CLASS
        } else if any.is::<LazyChoiceLoader>() {
            "Symfony\\Component\\Form\\ChoiceList\\Loader\\LazyChoiceLoader"
        } else if any.is::<crate::choice_list::loader::CallbackChoiceLoader>() {
            "Symfony\\Component\\Form\\ChoiceList\\Loader\\CallbackChoiceLoader"
        } else {
            CHOICE_LOADER_INTERFACE
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CHOICE_LOADER_INTERFACE)
            || class.eq_ignore_ascii_case(self.class())
    }

    fn methods(&self) -> Vec<String> {
        [
            "loadChoiceList",
            "loadChoicesForValues",
            "loadValuesForChoices",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let loader = &self.0;
        let value = |n: usize| arguments.get(n).and_then(Callable::from_value);
        let result: Result<Value, Error> = match name.to_ascii_lowercase().as_str() {
            "loadchoicelist" => loader
                .load_choice_list(value(0).as_ref())
                .map(choice_list_value),
            "loadchoicesforvalues" => match array_argument(arguments, 0) {
                Ok(values) => loader
                    .load_choices_for_values(&values, value(1).as_ref())
                    .map(Value::Array),
                Err(thrown) => return Some(Err(thrown)),
            },
            "loadvaluesforchoices" => match array_argument(arguments, 0) {
                Ok(choices) => loader
                    .load_values_for_choices(&choices, value(1).as_ref())
                    .map(Value::Array),
                Err(thrown) => return Some(Err(thrown)),
            },
            _ => return None,
        };
        Some(result.map_err(|e| e.to_thrown()))
    }
}
