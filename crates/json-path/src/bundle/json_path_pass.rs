//! Port of `DependencyInjection\JsonPathPass`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-path DependencyInjection/JsonPathPass.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};

use crate::FunctionReturnType;

/// `FunctionReturnType::class`.
const FUNCTION_RETURN_TYPE: &str = "Symfony\\Component\\JsonPath\\FunctionReturnType";

/// Gives the crawler the arity and the return type of the functions.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonPathPass;

/// `FunctionReturnType::from($value)`.
fn return_type(value: &str) -> Result<Value> {
    let case = FunctionReturnType::from_value(value).ok_or_else(|| {
        Error::new(
            ErrorKind::Other("ValueError".to_owned()),
            format!("\"{value}\" is not a valid backing value for enum {FUNCTION_RETURN_TYPE}"),
        )
    })?;
    Ok(case_value(case))
}

/// The enum case as a PHP value.
pub fn case_value(case: FunctionReturnType) -> Value {
    Value::Object(
        EnumCase::new(
            FUNCTION_RETURN_TYPE,
            case.name(),
            Some(Value::from(case.value())),
        )
        .object(),
    )
}

impl CompilerPassInterface for JsonPathPass {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonPath\\DependencyInjection\\JsonPathPass"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("json_path.crawler") {
            return Ok(());
        }

        let mut metadata = PhpArray::new();
        for (_, tags) in container
            .find_tagged_service_ids("json_path.function", true)?
            .iter()
        {
            for attributes in tags.values().filter_map(Value::as_array) {
                let Some(name) = attributes.get(&Key::from("name")).and_then(Key::from_value)
                else {
                    continue;
                };

                let get = |key: &str| attributes.get(&Key::from(key)).cloned().unwrap_or_default();
                metadata.insert(
                    name,
                    Value::Array(php_array![
                        "arity" => get("arity"),
                        "return_type" => match get("return_type") {
                            Value::String(value) => return_type(&value.to_string_lossy())?,
                            other => other,
                        },
                    ]),
                );
            }
        }

        container
            .get_definition("json_path.crawler")?
            .set_argument(1, metadata);
        Ok(())
    }
}
