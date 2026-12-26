//! Port of Symfony\Component\Console\Attribute\Option.php: the `#[Option]`
//! of a command's parameter, which defines a console `--option`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/Option.php

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Type;

use crate::attribute::argument::{
    bind_suggested_values, describe, possible_values, suggested_values_or,
};
use crate::attribute::reflection::reflection_member::{ReflectionMember, named_type};
use crate::exception::{ConsoleError, Result};
use crate::input::SuggestedValues;
use crate::input::input_option::{
    DEPRECATED, HIDDEN, InputOption, Shortcut, VALUE_IS_ARRAY, VALUE_NEGATABLE, VALUE_NONE,
    VALUE_OPTIONAL, VALUE_REQUIRED,
};

/// `Option::ALLOWED_UNION_TYPES`.
pub const ALLOWED_UNION_TYPES: [&str; 3] = ["bool|string", "bool|int", "bool|float"];

/// `#[Option]`.
#[derive(Clone, Default)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct Option {
    pub description: String,
    pub name: String,
    /// `$shortcut`: shortcuts delimited by `|`, or several.
    pub shortcut: Vec<String>,
    pub default: Value,
    pub suggested_values: SuggestedValues,
    /// `$deprecated`.
    pub deprecated: bool,
    /// `$hidden`.
    pub hidden: bool,
    /// `$typeName` (`@internal`).
    pub type_name: String,
    /// `$allowNull` (`@internal`).
    pub allow_null: bool,
    mode: std::option::Option<i64>,
    member_name: String,
    source_name: String,
    possible_values: Vec<Value>,
}

impl Option {
    /// `Option::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\Option";

    /// `new Option($description, $name, $shortcut, $suggestedValues)`.
    pub fn new(
        description: &str,
        name: &str,
        shortcut: &[&str],
        suggested_values: SuggestedValues,
    ) -> Self {
        Self {
            description: description.to_owned(),
            name: name.to_owned(),
            shortcut: shortcut.iter().map(|s| (*s).to_owned()).collect(),
            suggested_values,
            ..Self::default()
        }
    }

    /// `#[Option(name: $name)]`.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self::new("", name, &[], SuggestedValues::None)
    }

    /// `#[Option(description: $description)]`.
    #[must_use]
    pub fn described(description: &str) -> Self {
        Self::new(description, "", &[], SuggestedValues::None)
    }

    /// `#[Option(shortcut: $shortcut)]`.
    #[must_use]
    pub fn with_shortcut(shortcut: &str) -> Self {
        Self::new("", "", &[shortcut], SuggestedValues::None)
    }

    /// `deprecated: true`.
    #[must_use]
    pub fn deprecated(mut self) -> Self {
        self.deprecated = true;
        self
    }

    /// `hidden: true`.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    /// `Option::tryFrom($member)`: the attribute on the member, completed
    /// from its declaration, or `None`.
    pub fn try_from(member: &ReflectionMember<'_>) -> Result<std::option::Option<Self>> {
        let Some(mut this) = member.option_attribute() else {
            return Ok(None);
        };

        member.get_member_name().clone_into(&mut this.member_name);
        this.source_name = member.get_source_name();

        let name = member.get_name();

        // Variadic parameters implicitly default to an empty array
        if !member.is_variadic() && !member.has_default_value() {
            return Err(ConsoleError::Logic(format!(
                "The option {} \"${name}\" of \"{}\" must declare a default value.",
                this.member_name, this.source_name
            )));
        }

        if this.name.is_empty() {
            this.name = member.get_input_name();
        }

        this.default = if member.is_variadic() {
            Value::Array(php_value::PhpArray::new())
        } else {
            member.get_default_value()
        };
        this.allow_null = member.is_nullable();

        if let Some(ty @ Type::Union(members)) = member.get_type()
            && named_type(ty).is_none()
        {
            return this.handle_union(members).map(Some);
        }

        let Some(type_name) = member.get_type_name() else {
            return Err(ConsoleError::Logic(format!(
                "The {} \"${name}\" of \"{}\" must have a named type. Untyped or Intersection types are not supported for command options.",
                this.member_name, this.source_name
            )));
        };

        type_name.clone_into(&mut this.type_name);

        let default_is_bool = matches!(this.default, Value::Bool(_));
        if this.type_name == "bool" && this.allow_null && default_is_bool {
            return Err(ConsoleError::Logic(format!(
                "The option {} \"${name}\" of \"{}\" must not be nullable when it has a default boolean value.",
                this.member_name, this.source_name
            )));
        }

        if this.allow_null && !this.default.is_null() {
            return Err(ConsoleError::Logic(format!(
                "The option {} \"${name}\" of \"{}\" must either be not-nullable or have a default of null.",
                this.member_name, this.source_name
            )));
        }

        this.mode = Some(if this.type_name == "bool" {
            let mut mode = VALUE_NONE;
            if this.default != Value::Bool(false) {
                mode |= VALUE_NEGATABLE;
            }
            mode
        } else if this.type_name == "array" || member.is_variadic() {
            VALUE_REQUIRED | VALUE_IS_ARRAY
        } else {
            VALUE_REQUIRED
        });

        this.suggested_values = bind_suggested_values(this.suggested_values, member);

        this.possible_values = possible_values(&this.type_name, member);
        this.suggested_values =
            suggested_values_or(this.suggested_values, &this.possible_values, member);

        Ok(Some(this))
    }

    /// `toInputOption()`.
    pub fn to_input_option(&self) -> Result<InputOption> {
        let mode = self.mode.unwrap_or(VALUE_REQUIRED)
            | if self.deprecated { DEPRECATED } else { 0 }
            | if self.hidden { HIDDEN } else { 0 };
        let default = if mode & VALUE_NONE == VALUE_NONE {
            Value::Null
        } else {
            self.default.clone()
        };
        let shortcuts: Vec<&str> = self.shortcut.iter().map(String::as_str).collect();
        let shortcut = match shortcuts.as_slice() {
            [] => Shortcut::None,
            [one] => Shortcut::One(one),
            many => Shortcut::Many(many),
        };

        InputOption::new(
            &self.name,
            shortcut,
            Some(mode),
            &describe(&self.description, &self.possible_values),
            default,
            self.suggested_values.clone(),
        )
    }

    /// `handleUnion($type)`.
    fn handle_union(mut self, members: &[Type]) -> Result<Self> {
        let mut types: Vec<String> = members
            .iter()
            .filter_map(|member| match member {
                Type::Named(name) => Some(name.clone()),
                _ => None,
            })
            .collect();

        // sort($types)
        types.sort();

        self.type_name = types.join("|");

        if !ALLOWED_UNION_TYPES.contains(&self.type_name.as_str()) {
            return Err(ConsoleError::Logic(format!(
                "The union type for {} \"${}\" of \"{}\" is not supported as a command option. Only \"{}\" types are allowed.",
                self.member_name,
                self.name,
                self.source_name,
                ALLOWED_UNION_TYPES.join("\", \"")
            )));
        }

        if self.default != Value::Bool(false) {
            return Err(ConsoleError::Logic(format!(
                "The option {} \"${}\" of \"{}\" must have a default value of false.",
                self.member_name, self.name, self.source_name
            )));
        }

        self.mode = Some(VALUE_OPTIONAL);

        Ok(self)
    }
}

impl std::fmt::Debug for Option {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Option")
            .field("name", &self.name)
            .field("type_name", &self.type_name)
            .field("mode", &self.mode)
            .finish_non_exhaustive()
    }
}
