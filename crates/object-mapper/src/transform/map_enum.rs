//! Port of
//! Symfony\Component\ObjectMapper\Transform\MapEnum.php:
//! converts a backed enum case to its value, or a value to the case of a
//! backed enum.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Transform/MapEnum.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::exception::{Class, Error, Result};
use crate::{php, transform_callable_interface};

/// `Symfony\Component\ObjectMapper\Transform\MapEnum`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Transform\\MapEnum";

/// `final class MapEnum implements TransformCallableInterface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEnum {
    /// The type of the target property: a scalar type or the class of a
    /// backed enum.
    target_type: String,
}

impl MapEnum {
    /// `new MapEnum($targetType)`.
    pub fn new(target_type: impl Into<String>) -> Self {
        Self {
            target_type: target_type.into(),
        }
    }

    /// `__invoke($value, $source, $target)`.
    ///
    /// # Errors
    ///
    /// A `MappingTransformException` for a value that no case has.
    pub fn invoke(&self, value: &Value) -> Result<Value> {
        if value.is_null() {
            return Ok(Value::Null);
        }
        let case = value.as_object().and_then(|o| o.downcast_ref::<EnumCase>());
        // the value can differ from the declared type of the source, for
        // example when it is read through a getter
        if matches!(self.target_type.as_str(), "int" | "string") {
            return Ok(case.and_then(EnumCase::value).unwrap_or(value).clone());
        }
        if value
            .as_object()
            .is_some_and(|object| php::instance_of(object, &self.target_type))
        {
            return Ok(value.clone());
        }
        match php::enum_from(&self.target_type, value) {
            Ok(case) => Ok(Value::Object(case)),
            Err(thrown) if thrown.class == "ValueError" => {
                let mut error = Thrown::from(Error::new(
                    Class::MappingTransform,
                    format!(
                        "Invalid value \"{}\" for enum \"{}\": \"{}\".",
                        value
                            .to_php_string()
                            .as_ref()
                            .map_or_default(PhpString::to_string_lossy),
                        self.target_type,
                        thrown.message.to_string_lossy()
                    ),
                ));
                error.previous = Some(Box::new(thrown));
                Err(error.into())
            }
            Err(thrown) => Err(thrown.into()),
        }
    }
}

impl PhpObject for MapEnum {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("targetType", self.target_type.as_str().into());
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        transform_callable_interface::INTERFACE.eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            self.invoke(arguments.first().unwrap_or(&Value::Null))
                .map_err(Error::into_thrown)
        })
    }
}
