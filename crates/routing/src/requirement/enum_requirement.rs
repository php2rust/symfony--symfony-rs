//! Port of Symfony\Component\Routing\Requirement\EnumRequirement.php: the
//! `|`-separated, `preg_quote()`d backing values of a backed enum's cases,
//! as a `\Stringable` route requirement.
//!
//! PHP knows every enum by name; here a class name is looked up in a
//! [`Registry`] of declared enums (`define_enum()`). A class that is not a
//! declared enum with backing values is not a `BackedEnum`, as for PHP's
//! `is_subclass_of($cases, \BackedEnum::class, true)`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Requirement/EnumRequirement.php

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};

use crate::exception::{Class, Error};

/// The `$cases` argument: `class-string<T>|list<T>`.
#[derive(Debug, Clone, Copy)]
pub enum Cases<'a> {
    /// A class name, whose cases the registry declares.
    Class(&'a str, &'a Registry),
    /// A list of values, each to be a backed enum case.
    List(&'a [Value]),
}

impl Default for Cases<'_> {
    /// Upstream's default, `[]`.
    fn default() -> Self {
        Self::List(&[])
    }
}

/// `EnumRequirement`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumRequirement {
    requirement: PhpString,
}

impl EnumRequirement {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Routing\\Requirement\\EnumRequirement";

    /// `new EnumRequirement($cases)`.
    pub fn new(cases: Cases<'_>) -> Result<Self, Error> {
        let cases: Vec<Value> = match cases {
            Cases::Class(class, registry) => {
                let declared = registry.cases(class).filter(|cases| {
                    cases.iter().any(|case| {
                        case.downcast_ref::<EnumCase>()
                            .is_some_and(|case| case.value().is_some())
                    })
                });
                let Some(declared) = declared else {
                    return Err(Error::new(
                        Class::InvalidArgument,
                        format!("\"{class}\" is not a \"BackedEnum\" class."),
                    ));
                };
                declared.iter().cloned().map(Value::Object).collect()
            }
            Cases::List(cases) => {
                let mut enum_class: Option<String> = None;
                for case in cases {
                    let object = match case {
                        Value::Object(object) if object.instance_of("BackedEnum") => object,
                        other => {
                            return Err(Error::new(
                                Class::InvalidArgument,
                                format!(
                                    "Case must be a \"BackedEnum\" instance, \"{}\" given.",
                                    other.debug_type()
                                ),
                            ));
                        }
                    };
                    let class = enum_class.get_or_insert_with(|| object.class().to_owned());
                    if !object.instance_of(class) {
                        let name = object
                            .properties()
                            .get(&"name".into())
                            .and_then(Value::to_php_string)
                            .unwrap_or_default();
                        return Err(Error::new(
                            Class::InvalidArgument,
                            format!(
                                "\"{}::{}\" is not a case of \"{class}\".",
                                case.debug_type(),
                                String::from_utf8_lossy(name.as_bytes())
                            ),
                        ));
                    }
                }
                cases.to_vec()
            }
        };

        let mut requirement = Vec::new();
        for (i, case) in cases.iter().enumerate() {
            if i > 0 {
                requirement.push(b'|');
            }
            let value = match case {
                Value::Object(object) => object.properties().get(&"value".into()).cloned(),
                _ => None,
            };
            let value = value
                .as_ref()
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            requirement.extend(php2rs_compatibility_tools::regex::preg_quote(
                value.as_bytes(),
                None,
            ));
        }
        Ok(Self {
            requirement: PhpString::from(requirement),
        })
    }

    /// `__toString()`.
    pub fn as_php_string(&self) -> &PhpString {
        &self.requirement
    }

    /// The requirement as a `\Stringable` object value, for a route's
    /// requirements.
    pub fn into_value(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for EnumRequirement {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS) || class.eq_ignore_ascii_case("Stringable")
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.requirement.clone())
    }
}
