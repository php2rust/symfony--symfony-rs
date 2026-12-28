//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\JsonPathPass.php:
//! the arity and return type of each custom `JsonPath` function, as the
//! second argument of `json_path.crawler`.
//!
//! `FunctionReturnType::from($returnType)` reads the enum's cases from
//! the container's class registry: a class the registry does not know is
//! PHP's `Error`, a value no case has is its `ValueError`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/JsonPathPass.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, ErrorKind, Result};

/// `FunctionReturnType::class`.
const FUNCTION_RETURN_TYPE: &str = "Symfony\\Component\\JsonPath\\FunctionReturnType";

/// `JsonPathPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonPathPass;

impl JsonPathPass {
    /// `JsonPathPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\JsonPathPass";

    /// `new JsonPathPass()`. Upstream reports the deprecation when it
    /// loads the class's file.
    #[must_use]
    pub fn new() -> Self {
        let message = format!(
            "The \"{}\" class is deprecated, use \"{}\" from the JsonPath component instead.",
            Self::CLASS,
            "Symfony\\Component\\JsonPath\\DependencyInjection\\JsonPathPass"
        );
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/framework-bundle",
            b"8.2",
            message.as_bytes(),
        );
        Self
    }
}

/// `FunctionReturnType::from($value)`.
fn function_return_type(container: &ContainerBuilder, value: &str) -> Result<Value> {
    let registry = container.class_registry();
    let Some(class) = registry.class(FUNCTION_RETURN_TYPE) else {
        return Err(Error::new(
            ErrorKind::Other("Error".to_owned()),
            format!("Class \"{FUNCTION_RETURN_TYPE}\" not found"),
        ));
    };
    let case = class.constants.iter().find_map(|(_, constant)| {
        let case = constant.as_object()?.downcast_ref::<EnumCase>()?;
        let backing = case.value()?.to_php_string()?;
        (matches!(case.value(), Some(Value::String(_))) && backing.as_bytes() == value.as_bytes())
            .then(|| constant.clone())
    });
    case.ok_or_else(|| {
        Error::new(
            ErrorKind::Other("ValueError".to_owned()),
            format!("\"{value}\" is not a valid backing value for enum {FUNCTION_RETURN_TYPE}"),
        )
    })
}

impl CompilerPassInterface for JsonPathPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("json_path.crawler") {
            return Ok(());
        }

        let mut metadata = PhpArray::new();
        for (_, tags) in container
            .find_tagged_service_ids("json_path.function", false)?
            .iter()
        {
            for attributes in tags.values() {
                let Value::Array(attributes) = attributes else {
                    continue;
                };
                let Some(name) = attributes.get(&"name".into()).filter(|v| !v.is_null()) else {
                    continue;
                };
                let return_type = attributes
                    .get(&"return_type".into())
                    .cloned()
                    .unwrap_or(Value::Null);
                let return_type = match &return_type {
                    Value::String(s) => function_return_type(container, &s.to_string_lossy())?,
                    _ => return_type,
                };
                let mut entry = PhpArray::new();
                entry.insert(
                    "arity",
                    attributes
                        .get(&"arity".into())
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                entry.insert("return_type", return_type);
                metadata.insert(
                    php2rs_compatibility_tools::value::array::Key::from_value(name).ok_or_else(
                        || {
                            Error::new(
                                ErrorKind::Other("TypeError".to_owned()),
                                format!(
                                    "Cannot access offset of type {} on array",
                                    name.debug_type()
                                ),
                            )
                        },
                    )?,
                    Value::Array(entry),
                );
            }
        }

        container
            .get_definition("json_path.crawler")?
            .set_argument(1, Value::Array(metadata));
        Ok(())
    }
}
