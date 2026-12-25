//! Port of Symfony\Component\Console\Attribute\Argument.php: the
//! `#[Argument]` of a command's parameter, which defines a console
//! `<argument>`.
//!
//! An `#[Ask]` or `#[AskChoice]` on the member is kept as the argument's
//! interactive attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/Argument.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::{Number, is_numeric, numeric_value};

use crate::attribute::ask::Ask;
use crate::attribute::ask_choice::AskChoice;
use crate::attribute::interact::InteractiveAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::SuggestedValues;
use crate::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL, REQUIRED};

/// `#[Argument]`.
#[derive(Clone, Default)]
pub struct Argument {
    pub description: String,
    pub name: String,
    pub default: Value,
    pub suggested_values: SuggestedValues,
    /// `$typeName` (`@internal`).
    pub type_name: String,
    mode: Option<i64>,
    interactive_attribute: Option<Box<InteractiveAttribute>>,
}

impl Argument {
    /// `Argument::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\Argument";

    /// `new Argument($description, $name, $suggestedValues)`.
    pub fn new(description: &str, name: &str, suggested_values: SuggestedValues) -> Self {
        Self {
            description: description.to_owned(),
            name: name.to_owned(),
            suggested_values,
            ..Self::default()
        }
    }

    /// `#[Argument(name: $name)]`.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self::new("", name, SuggestedValues::None)
    }

    /// `#[Argument(description: $description)]`.
    #[must_use]
    pub fn described(description: &str) -> Self {
        Self::new(description, "", SuggestedValues::None)
    }

    /// `Argument::tryFrom($member)`: the attribute on the member,
    /// completed from its declaration, or `None`.
    pub fn try_from(member: &ReflectionMember<'_>) -> Result<Option<Self>> {
        let Some(mut this) = member.argument_attribute() else {
            return Ok(None);
        };

        let name = member.get_name();
        let Some(type_name) = member.get_type_name() else {
            return Err(ConsoleError::Logic(format!(
                "The {} \"${name}\" of \"{}\" must have a named type. Untyped, Union or Intersection types are not supported for command arguments.",
                member.get_member_name(),
                member.get_source_name()
            )));
        };

        type_name.clone_into(&mut this.type_name);

        if this.name.is_empty() {
            this.name = member.get_input_name();
        }

        this.default = if member.has_default_value() {
            member.get_default_value()
        } else {
            Value::Null
        };

        let is_optional =
            member.has_default_value() || member.is_nullable() || member.is_variadic();
        let mut mode = if is_optional { OPTIONAL } else { REQUIRED };
        if this.type_name == "array" || member.is_variadic() {
            mode |= IS_ARRAY;
        }
        this.mode = Some(mode);

        this.suggested_values = bind_suggested_values(this.suggested_values, member);

        if this.suggested_values.is_empty()
            && let Some(values) = crate::php::backed_enum_values(&this.type_name)
        {
            this.suggested_values = SuggestedValues::list(values);
        }

        this.interactive_attribute = match Ask::try_from(member, &this.name)? {
            Some(ask) => Some(InteractiveAttribute::Ask(ask)),
            None => AskChoice::try_from(member, &this.name)?.map(InteractiveAttribute::AskChoice),
        }
        .map(Box::new);

        if this.interactive_attribute.is_some() && is_optional {
            return Err(ConsoleError::Logic(format!(
                "The {} \"${}\" argument of \"{}\" cannot be both interactive and optional.",
                member.get_member_name(),
                this.name,
                member.get_source_name()
            )));
        }

        Ok(Some(this))
    }

    /// `Argument::toInt($value)`: the int a numeric string holds without
    /// loss (`"007"`, `"1.0"`, `"1e3"`), `None` for any other string.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::float_cmp,
        reason = "a whole number inside the int range, as PHP compares it"
    )]
    pub fn to_int(value: &[u8]) -> Option<i64> {
        const LIMIT: f64 = 9_223_372_036_854_775_808.0; // (float) PHP_INT_MAX
        match numeric_value(value)? {
            Number::Int(number) => Some(number),
            Number::Float(number) => (value.iter().any(|b| b".eE".contains(b))
                && (-LIMIT..LIMIT).contains(&number)
                && number.floor() == number)
                .then_some(number as i64),
        }
    }

    /// `Argument::resolveBackedEnum($typeName, $value)`: the case of the
    /// backed enum for a string or an int, `None` when it has none.
    pub fn resolve_backed_enum(type_name: &str, value: &Value) -> Option<Value> {
        let is_int_backed = || {
            crate::php::backed_enum_values(type_name)
                .is_some_and(|values| matches!(values.first(), Some(Value::Int(_))))
        };
        let value = match value {
            Value::String(text) if is_numeric(text.as_bytes()) && is_int_backed() => {
                Value::Int(Self::to_int(text.as_bytes())?)
            }
            value => value.clone(),
        };
        crate::php::backed_enum_from(type_name, &value)?.ok()
    }

    /// `toInputArgument()`.
    pub fn to_input_argument(&self) -> Result<InputArgument> {
        InputArgument::new(
            &self.name,
            self.mode,
            &self.description,
            self.default.clone(),
            self.suggested_values.clone(),
        )
    }

    /// `getInteractiveAttribute()`.
    pub fn get_interactive_attribute(&self) -> Option<&InteractiveAttribute> {
        self.interactive_attribute.as_deref()
    }

    /// `isRequired()`.
    pub fn is_required(&self) -> bool {
        self.mode.is_some_and(|mode| mode & REQUIRED == REQUIRED)
    }
}

/// `[Foo::class, 'method']` given as suggested values, when the member's
/// callable runs on a `Foo` that has the method: the method of that
/// object (upstream's "transform the callback on the fly into a
/// non-static version").
pub(crate) fn bind_suggested_values(
    suggested_values: SuggestedValues,
    member: &ReflectionMember<'_>,
) -> SuggestedValues {
    let SuggestedValues::List(values) = &suggested_values else {
        return suggested_values;
    };
    let ([Value::String(class), Value::String(method)], Some(Value::Object(instance))) =
        (values.as_slice(), member.get_source_this())
    else {
        return suggested_values;
    };
    let method = method.to_string_lossy().into_owned();
    if instance.class() != class.to_string_lossy()
        || !instance
            .methods()
            .iter()
            .any(|m| m.eq_ignore_ascii_case(&method))
    {
        return suggested_values;
    }
    let instance = instance.clone();
    SuggestedValues::Closure(Arc::new(move |input| {
        let input = crate::completion::completion_input::completion_input_value(input);
        php_value::reflection::engine::call(&instance, &method, &[input]).unwrap_or(Value::Null)
    }))
}

impl std::fmt::Debug for Argument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Argument")
            .field("name", &self.name)
            .field("type_name", &self.type_name)
            .field("mode", &self.mode)
            .finish_non_exhaustive()
    }
}
