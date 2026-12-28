//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\UidValueResolver.php:
//! a symfony/uid object from a command's `#[Argument]` or `#[Option]`
//! typed with a subclass of `AbstractUid`.
//!
//! symfony/uid depends on symfony/console (its commands), so the resolver
//! lives here, behind the `console` feature, and is among console's
//! default resolvers once [`UidValueResolver::register`] is called. The classes it knows are the component's own
//! (`Uuid`, `UuidV1` ... `UuidV8`, `NilUuid`, `MaxUuid`, `Ulid`,
//! `NilUlid`, `MaxUlid`); the uids are [`UidValue`] objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/UidValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::argument_resolver::argument_resolver::register_uid_value_resolver;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::ReflectionMember;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;

use crate::value::{Uid, UidValue};
use crate::{Ulid, UlidClass, Uuid, UuidClass, ulid, uuid};

/// The UUID classes of symfony/uid.
const UUID_CLASSES: [UuidClass; 10] = [
    UuidClass::Uuid,
    UuidClass::Nil,
    UuidClass::Max,
    UuidClass::V1,
    UuidClass::V3,
    UuidClass::V4,
    UuidClass::V5,
    UuidClass::V6,
    UuidClass::V7,
    UuidClass::V8,
];

/// The ULID classes of symfony/uid.
const ULID_CLASSES: [UlidClass; 3] = [UlidClass::Ulid, UlidClass::Nil, UlidClass::Max];

/// A class `is_subclass_of($typeName, AbstractUid::class)`.
#[derive(Debug, Clone, Copy)]
enum UidClass {
    Uuid(UuidClass),
    Ulid(UlidClass),
}

impl UidClass {
    /// The component class named `name`, if it is one.
    fn of(name: &str) -> Option<Self> {
        let is = |class: &str| class.eq_ignore_ascii_case(name.trim_start_matches('\\'));
        UUID_CLASSES
            .into_iter()
            .find(|c| is(c.name()))
            .map(Self::Uuid)
            .or_else(|| {
                ULID_CLASSES
                    .into_iter()
                    .find(|c| is(c.name()))
                    .map(Self::Ulid)
            })
    }

    /// `$typeName::isValid($value, $typeName::FORMAT_ALL)`.
    fn is_valid(self, value: &[u8]) -> bool {
        match self {
            Self::Uuid(class) => {
                Uuid::is_valid_as(uuid::Static::Class(class), value, uuid::FORMAT_ALL)
            }
            Self::Ulid(class) => {
                Ulid::is_valid_as(ulid::Static::Class(class), value, ulid::FORMAT_ALL)
            }
        }
    }

    /// `$typeName::fromString($value)`.
    fn uid_from_string(self, value: &[u8]) -> Result<Value> {
        let uid = match self {
            Self::Uuid(class) => {
                Uuid::from_string_as(uuid::Static::Class(class), value).map(Uid::Uuid)
            }
            Self::Ulid(class) => {
                Ulid::from_string_as(ulid::Static::Class(class), value).map(Uid::Ulid)
            }
        };
        uid.map(UidValue::value).map_err(|e| {
            ConsoleError::Thrown(php2rs_compatibility_tools::value::Thrown::new(
                e.class().name(),
                e.message(),
                0,
            ))
        })
    }
}

/// `(array) $value`.
fn to_list(value: Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other],
    }
}

/// `resolveArgument()` and `resolveOption()`: `$value` as a uid of
/// `$typeName`, or the exception `invalid` makes.
fn resolve_value(
    type_name: &str,
    class: UidClass,
    value: Value,
    invalid: &dyn Fn() -> ConsoleError,
) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }

    if let Value::Object(object) = &value
        && object.instance_of(type_name)
    {
        return Ok(value);
    }

    let Value::String(text) = &value else {
        return Err(invalid());
    };
    if !class.is_valid(text.as_bytes()) {
        return Err(invalid());
    }

    class.uid_from_string(text.as_bytes())
}

/// `UidValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UidValueResolver;

impl UidValueResolver {
    /// `UidValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\UidValueResolver";
}

impl UidValueResolver {
    /// Makes this resolver one of console's default resolvers, and the one
    /// of `#[MapInput]` classes. Upstream has it there always; here
    /// console cannot depend on symfony-uid, so the program calls this
    /// once.
    pub fn register() {
        register_uid_value_resolver(Arc::new(Self));
    }
}

impl ValueResolverInterface for UidValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        let (type_name, value, invalid): (String, Value, Box<dyn Fn() -> ConsoleError>) =
            if let Some(argument) = Argument::try_from(member)? {
                if UidClass::of(&argument.type_name).is_none() {
                    return Ok(Vec::new());
                }
                let value = input.get_argument(&argument.name)?;
                let name = argument.name;
                (
                    argument.type_name,
                    value,
                    Box::new(move || {
                        ConsoleError::InvalidArgument(format!(
                            "The uid for the \"{name}\" argument is invalid."
                        ))
                    }),
                )
            } else if let Some(option) = OptionAttribute::try_from(member)? {
                if UidClass::of(&option.type_name).is_none() {
                    return Ok(Vec::new());
                }
                let value = input.get_option(&option.name)?;
                let name = option.name;
                (
                    option.type_name,
                    value,
                    Box::new(move || {
                        ConsoleError::InvalidOption(format!(
                            "The uid for the \"--{name}\" option is invalid."
                        ))
                    }),
                )
            } else {
                return Ok(Vec::new());
            };

        let Some(class) = UidClass::of(&type_name) else {
            return Ok(Vec::new());
        };

        if member.is_variadic() {
            return to_list(value)
                .into_iter()
                .map(|value| resolve_value(&type_name, class, value, &invalid))
                .collect();
        }

        Ok(vec![resolve_value(&type_name, class, value, &invalid)?])
    }
}
