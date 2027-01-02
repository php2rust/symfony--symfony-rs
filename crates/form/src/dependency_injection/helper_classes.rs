//! The constructors of the classes that an application's own form types
//! make: `new CallbackTransformer(...)`, `new DataMapper()` and the like.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::Result as DiResult;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Error as DiError;

use super::services::add;
use crate::callable::Callable;
use crate::callback_transformer::CallbackTransformer;
use crate::data_mapper_interface::DataMapperRef;
use crate::data_transformer_interface::DataTransformerRef;
use crate::exception::Error;
use crate::extension::core::data_mapper::DataMapper;
use crate::extension::core::data_transformer::{
    MoneyToLocalizedStringTransformer, NumberToLocalizedStringTransformer,
    PercentToLocalizedStringTransformer,
};
use crate::form_error::{CLASS as FORM_ERROR, FormError, FormErrorObject};
use crate::objects::failure::{FAILED, failure_value};
use crate::objects::mapper::{DATA_MAPPER, mapper_value};
use crate::objects::transformer::{INTERFACE, transformer_of, transformer_value};
use crate::objects::{Arguments, type_error};
use crate::reversed_transformer::ReversedTransformer;

const CALLBACK: &str = "Symfony\\Component\\Form\\CallbackTransformer";
const REVERSED: &str = "Symfony\\Component\\Form\\ReversedTransformer";
const MONEY: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\DataTransformer\\MoneyToLocalizedStringTransformer";
const NUMBER: &str = "Symfony\\Component\\Form\\Extension\\Core\\DataTransformer\\NumberToLocalizedStringTransformer";
const PERCENT: &str = "Symfony\\Component\\Form\\Extension\\Core\\DataTransformer\\PercentToLocalizedStringTransformer";

/// The arguments in the order of the parameters `names`, which a definition
/// can also give by name.
fn ordered(arguments: &PhpArray, names: &[&str]) -> Vec<Value> {
    (0..)
        .zip(names)
        .map(|(position, name)| super::services::argument(arguments, position, name))
        .collect()
}

/// A rounding mode of `NumberFormatter`.
fn rounding(arguments: Arguments<'_>, index: usize) -> Option<i32> {
    i32::try_from(arguments.integer(index)?).ok()
}

/// A `?bool`.
fn flag(arguments: Arguments<'_>, index: usize) -> Option<bool> {
    let value = arguments.get(index);
    (!value.is_null()).then(|| value.is_truthy())
}

fn callback_transformer(arguments: &PhpArray) -> DiResult<Value> {
    let arguments = ordered(arguments, &["transform", "reverseTransform"]);
    let callable = |index: usize, name: &str| {
        Callable::from_value(&arguments[index]).ok_or_else(|| {
            let method = format!("{CALLBACK}::__construct");
            let error = type_error(&method, (index, name), "callable", &arguments[index]);
            DiError::from_thrown(&error)
        })
    };
    let (there, back) = (callable(0, "transform")?, callable(1, "reverseTransform")?);
    let transformer: DataTransformerRef = Arc::new(CallbackTransformer::new(
        move |value| call(&there, value),
        move |value| call(&back, value),
    ));
    Ok(transformer_value(CALLBACK, &transformer))
}

/// A callback of a `CallbackTransformer`.
fn call(callable: &Callable, value: &Value) -> Result<Value, Error> {
    callable
        .call(std::slice::from_ref(value))
        .map_err(|error| crate::objects::transformer::failure(error.to_thrown()))
}

fn reversed_transformer(arguments: &PhpArray) -> DiResult<Value> {
    let arguments = ordered(arguments, &["reversedTransformer"]);
    let reversed = transformer_of(&arguments[0]).ok_or_else(|| {
        let method = format!("{REVERSED}::__construct");
        let parameter = (0, "reversedTransformer");
        DiError::from_thrown(&type_error(&method, parameter, INTERFACE, &arguments[0]))
    })?;
    let transformer: DataTransformerRef = Arc::new(ReversedTransformer::new(reversed));
    Ok(transformer_value(REVERSED, &transformer))
}

fn money_transformer(arguments: &PhpArray) -> Value {
    let names = [
        "scale",
        "grouping",
        "roundingMode",
        "divisor",
        "locale",
        "input",
    ];
    let arguments = ordered(arguments, &names);
    let arguments = Arguments(&arguments);
    let transformer: DataTransformerRef = Arc::new(MoneyToLocalizedStringTransformer::new(
        arguments.integer(0),
        flag(arguments, 1),
        rounding(arguments, 2),
        arguments.integer(3),
        arguments.optional_text(4).as_deref(),
        arguments.optional_text(5).as_deref(),
    ));
    transformer_value(MONEY, &transformer)
}

fn number_transformer(arguments: &PhpArray) -> Value {
    let names = ["scale", "grouping", "roundingMode", "locale"];
    let arguments = ordered(arguments, &names);
    let arguments = Arguments(&arguments);
    let transformer: DataTransformerRef = Arc::new(NumberToLocalizedStringTransformer::new(
        arguments.integer(0),
        flag(arguments, 1),
        rounding(arguments, 2),
        arguments.optional_text(3).as_deref(),
    ));
    transformer_value(NUMBER, &transformer)
}

fn percent_transformer(arguments: &PhpArray) -> DiResult<Value> {
    let arguments = ordered(arguments, &["scale", "type", "roundingMode", "html5Format"]);
    let arguments = Arguments(&arguments);
    let transformer = PercentToLocalizedStringTransformer::new(
        arguments.integer(0),
        arguments.optional_text(1).as_deref(),
        rounding(arguments, 2),
        flag(arguments, 3),
    )
    .map_err(|error| DiError::from_thrown(&error.to_thrown()))?;
    let transformer: DataTransformerRef = Arc::new(transformer);
    Ok(transformer_value(PERCENT, &transformer))
}

fn form_error(arguments: &PhpArray) -> Value {
    let names = [
        "message",
        "messageTemplate",
        "messageParameters",
        "messagePluralization",
        "cause",
    ];
    let arguments = ordered(arguments, &names);
    let arguments = Arguments(&arguments);
    FormErrorObject::value(&FormError::new(
        arguments.text(0),
        arguments.optional_text(1).as_deref(),
        arguments.array(2),
        arguments.integer(3),
        arguments.get(4),
    ))
}

/// Gives the classes their constructors.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, CALLBACK, callback_transformer);
    add(registry, REVERSED, reversed_transformer);
    add(registry, MONEY, |arguments| {
        Ok(money_transformer(arguments))
    });
    add(registry, NUMBER, |arguments| {
        Ok(number_transformer(arguments))
    });
    add(registry, PERCENT, percent_transformer);
    add(registry, FORM_ERROR, |arguments| Ok(form_error(arguments)));
    add(registry, FAILED, |arguments| {
        let names = [
            "message",
            "code",
            "previous",
            "invalidMessage",
            "invalidMessageParameters",
        ];
        Ok(failure_value(&ordered(arguments, &names)))
    });
    add(registry, DATA_MAPPER, |_| {
        let mapper: DataMapperRef = Arc::new(DataMapper::new(None));
        Ok(mapper_value(DATA_MAPPER, &mapper))
    });
}
