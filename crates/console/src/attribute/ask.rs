//! Port of Symfony\Component\Console\Attribute\Ask.php: `#[Ask]` on an
//! `#[Argument]` parameter or property asks for its value when the
//! command runs interactively and the value is missing.
//!
//! PHP builds a closure in `tryFrom()` and binds it to the object that
//! owns the member. Here `try_from()` keeps what the closure captures (the
//! member's names, type and nullability: [`InteractiveMember`]), and
//! [`Ask::interact`] runs the closure's body with the object as `this`.
//! The validator constraints (`$constraints`, which need
//! symfony/validator) are not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/Ask.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::argument_resolver::argument_resolver::uid_value_resolver;
use crate::argument_resolver::value_resolver::backed_enum_value_resolver::invalid_argument_enum;
use crate::argument_resolver::value_resolver::builtin_type_value_resolver::{
    invalid_argument_type, is_builtin_type,
};
use crate::argument_resolver::value_resolver::date_time_value_resolver::DateTimeValueResolver;
use crate::argument_resolver::value_resolver::map_input_value_resolver::is_date_time;
use crate::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::map_input::assign;
use crate::attribute::reflection::reflection_member::{
    AttributeKind, MemberAttribute, Parameter, ReflectionMember,
};
use crate::exception::{ConsoleError, Result};
use crate::input::SuggestedValues;
use crate::input::file::input_file::INPUT_FILE_CLASS;
use crate::input::file::input_file_type::is_input_file_collection;
use crate::input::input::Input;
use crate::output::output::OutputInterface;
use crate::question::question::{Callback, Constraint, Question};
use crate::style::symfony_style::SymfonyStyle;

/// What the closure of an interactive attribute captures of its member.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "what reflection reports of the member"
)]
pub struct InteractiveMember {
    /// `$name`: the input argument's name.
    pub name: String,
    /// `$reflection->getName()`: the parameter's or property's name.
    pub member_name: String,
    /// `$type->getName()`.
    pub type_name: String,
    /// `$reflection->isNullable()`.
    pub nullable: bool,
    /// `$reflection->isProperty()`.
    pub is_property: bool,
    /// `InputFileType::isInputFileCollection($reflection)`.
    pub is_file_collection: bool,
    /// `$reflection->getMemberName()`.
    pub kind: &'static str,
    /// `$reflection->getSourceName()`.
    pub source_name: String,
    /// The property itself, which a uid or a date is resolved for.
    parameter: Option<Parameter>,
}

impl InteractiveMember {
    /// What `tryFrom()` reads of the member, or the `LogicException` for a
    /// member without a named type (`what`: "interactive questions",
    /// "choice questions").
    pub(crate) fn of(member: &ReflectionMember<'_>, name: &str, what: &str) -> Result<Self> {
        let Some(type_name) = member.get_type_name() else {
            return Err(ConsoleError::Logic(format!(
                "The {} \"${name}\" of \"{}\" must have a named type. Untyped, Union or Intersection types are not supported for {what}.",
                member.get_member_name(),
                member.get_source_name()
            )));
        };
        Ok(Self {
            name: name.to_owned(),
            member_name: member.get_name().to_owned(),
            type_name: type_name.to_owned(),
            nullable: member.is_nullable(),
            is_property: member.is_property(),
            is_file_collection: is_input_file_collection(member),
            kind: member.get_member_name(),
            source_name: member.get_source_name(),
            parameter: member.is_property().then(|| member.parameter().clone()),
        })
    }

    /// The start of the closure: whether the value is there already
    /// (`isset($this->{$name})` for a property, a non-empty argument for
    /// a parameter).
    pub(crate) fn is_answered(&self, this: Option<&Value>, input: &Input) -> Result<bool> {
        if self.is_property {
            return Ok(this
                .and_then(|this| property(this, &self.member_name))
                .is_some_and(|v| !v.is_null()));
        }
        Ok(!is_empty(&input.get_argument(&self.name)?))
    }

    /// `$resolver->resolve(...)`: the answer for a uid or date property as
    /// its object; any other answer as it is.
    pub(crate) fn resolve(&self, input: &Input, value: Value) -> Result<Value> {
        let Some(parameter) = &self.parameter else {
            return Ok(value);
        };
        // A property's source is its class.
        let member = ReflectionMember::property(parameter, &self.source_name);
        let date_time_resolver = DateTimeValueResolver::default();
        let uid_resolver = uid_value_resolver();
        let resolver: &dyn ValueResolverInterface = if is_date_time(&self.type_name) {
            &date_time_resolver
        } else if let Some(uid_resolver) = uid_resolver.as_deref()
            && !is_builtin_type(&self.type_name)
        {
            // It gives nothing for a class that is not a uid.
            uid_resolver
        } else {
            return Ok(value);
        };

        // resolve from a copy so that a rejected answer is not left in the input
        let mut input = input.clone();
        input.set_argument(&self.name, value.clone())?;

        let values = resolver.resolve(&self.member_name, &input, &member)?;
        Ok(values.into_iter().next().unwrap_or(value))
    }

    /// The end of the closure: the answer to the property or the input
    /// argument; nothing for a `null` answer to a member that is not
    /// nullable.
    pub(crate) fn store(
        &self,
        this: Option<&Value>,
        input: &mut Input,
        value: Value,
    ) -> Result<()> {
        if value.is_null() && !self.nullable {
            return Ok(());
        }

        if self.is_property {
            if let Some(this) = this {
                set_property(this, &self.member_name, value)?;
            }
            Ok(())
        } else {
            input.set_argument(&self.name, value)
        }
    }

    /// The validator of a property's question that has none: it sets the
    /// property, and says so when the answer does not fit its type.
    fn property_setter(&self, this: Option<&Value>, input: &Input) -> Option<Callback> {
        let this = this?.clone();
        let member = self.clone();
        let input = input.clone();
        Some(Arc::new(move |value: Value| {
            let text = match &value {
                Value::String(text) => Some(text.to_string_lossy().into_owned()),
                _ => None,
            };
            if member.type_name == "int"
                && let Value::String(string) = &value
                && Argument::to_int(string.as_bytes()).is_none()
            {
                return Err(invalid_argument_type(
                    &member.name,
                    &string.to_string_lossy(),
                    "int",
                ));
            }

            let is_null = value.is_null();
            let value = if is_null {
                value
            } else {
                member.resolve(&input, value)?
            };
            set_property(&this, &member.member_name, value).map_err(|error| {
                if error.class() != "TypeError" {
                    error
                } else if is_null {
                    ConsoleError::InvalidArgument(format!(
                        "The \"{}\" argument requires a value.",
                        member.name
                    ))
                } else if let Some(text) = &text {
                    invalid_argument_type(&member.name, text, &member.type_name)
                } else {
                    error
                }
            })
        }))
    }
}

/// `\in_array($value, [null, []], true)`.
pub(crate) fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(array) => array.is_empty(),
        _ => false,
    }
}

/// `$this->{$name}`: `None` when the property is not initialized.
pub(crate) fn property(this: &Value, name: &str) -> Option<Value> {
    let Value::Object(object) = this else {
        return None;
    };
    match object.property_store() {
        Some(store) => store.get(name),
        None => object.property(name.as_bytes()),
    }
}

/// `$this->{$name} = $value`: the value the property got.
fn set_property(this: &Value, name: &str, value: Value) -> Result<Value> {
    if let Value::Object(object) = this
        && let Some(store) = object.property_store()
    {
        if let Some(class) = object.class_info() {
            return assign(class, store, name, value);
        }
        store.set(name, value.clone());
    }
    Ok(value)
}

/// `#[Ask]`.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the attribute's arguments, as upstream declares them"
)]
pub struct Ask {
    /// The question to ask the user.
    pub question: String,
    /// The default answer to return if the user enters nothing.
    pub default: Value,
    /// Whether the user response must be hidden or not.
    pub hidden: bool,
    /// Whether the user response should accept newline characters.
    pub multiline: bool,
    /// Whether the user response must be trimmed or not.
    pub trimmable: bool,
    /// The maximum time the user has to answer the question in seconds.
    pub timeout: Option<i64>,
    /// `$normalizer`.
    pub normalizer: Option<Callback>,
    /// `$validator`.
    pub validator: Option<Callback>,
    /// The maximum number of attempts allowed to answer the question;
    /// `None` means an unlimited number of attempts.
    pub max_attempts: Option<i64>,
    /// `$constraints`: symfony/validator constraints.
    pub constraints: Vec<Constraint>,
    member: InteractiveMember,
}

impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ask")
            .field("question", &self.question)
            .field("member", &self.member)
            .finish_non_exhaustive()
    }
}

impl Ask {
    /// `Ask::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\Ask";

    /// `new Ask($question)`.
    pub fn new(question: &str) -> Self {
        Self {
            question: question.to_owned(),
            default: Value::Null,
            hidden: false,
            multiline: false,
            trimmable: true,
            timeout: None,
            normalizer: None,
            validator: None,
            max_attempts: None,
            constraints: Vec::new(),
            member: InteractiveMember::default(),
        }
    }

    /// `default: $default`.
    #[must_use]
    pub fn with_default(mut self, default: impl Into<Value>) -> Self {
        self.default = default.into();
        self
    }

    /// `hidden: true`.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    /// `validator: $validator`.
    #[must_use]
    pub fn with_validator(
        mut self,
        validator: impl Fn(Value) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.validator = Some(Arc::new(validator));
        self
    }

    /// `constraints: $constraints`.
    #[must_use]
    pub fn with_constraints(mut self, constraints: Vec<Constraint>) -> Self {
        self.constraints = constraints;
        self
    }

    /// `normalizer: $normalizer`.
    #[must_use]
    pub fn with_normalizer(
        mut self,
        normalizer: impl Fn(Value) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.normalizer = Some(Arc::new(normalizer));
        self
    }

    /// `Ask::tryFrom($member, $name)`: the attribute on the member, ready
    /// to ask for the argument `$name`, or `None`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a member without a named type, or an array
    /// with a default answer.
    pub fn try_from(member: &ReflectionMember<'_>, name: &str) -> Result<Option<Self>> {
        let Some(MemberAttribute::Ask(mut this)) = member.get_attribute(AttributeKind::Ask) else {
            return Ok(None);
        };

        this.member = InteractiveMember::of(member, name, "interactive questions")?;

        if this.member.type_name == "array" && !this.default.is_null() {
            return Err(ConsoleError::Logic(format!(
                "The \"{}::$default\" value is not supported for the array \"${name}\" of \"{}\", because an empty answer ends the collection.",
                Self::CLASS,
                this.member.source_name
            )));
        }

        Ok(Some(this))
    }

    /// The closure `tryFrom()` makes, bound to `this` (the object that owns
    /// a property).
    ///
    /// # Errors
    ///
    /// What asking throws; a `LogicException` for a boolean member whose
    /// default is not a boolean.
    pub fn interact(
        &self,
        this: Option<&Value>,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        let member = &self.member;
        if member.is_answered(this, input)? {
            return Ok(());
        }

        let type_name = member.type_name.as_str();

        // A collection keeps prompting until an empty answer, so a single call returns every
        // file dropped at once or stacked across answers.
        let collection = member.is_file_collection;
        if collection || type_name.trim_start_matches('\\') == INPUT_FILE_CLASS {
            let mut question =
                Question::file(self.question.clone(), true, true)?.with_multiple(collection);
            question.set_validator(self.validator.clone());
            question.set_max_attempts(self.max_attempts)?;
            question.set_constraints(self.constraints.clone());
            let value = SymfonyStyle::new(input, output)?.ask_question(&question)?;

            return member.store(this, input, value);
        }

        let mut question = if type_name == "bool" {
            let default = match &self.default {
                Value::Null => false,
                Value::Bool(default) => *default,
                _ => {
                    return Err(ConsoleError::Logic(format!(
                        "The \"{}::$default\" value for the {} \"${}\" of \"{}\" must be a boolean.",
                        Self::CLASS,
                        member.kind,
                        member.name,
                        member.source_name
                    )));
                }
            };
            Question::confirmation(self.question.clone(), default, None)
        } else {
            Question::new(self.question.clone(), self.default.clone())
        };
        question.set_hidden(self.hidden)?;
        question.set_multiline(self.multiline);
        question.set_trimmable(self.trimmable);
        question.set_timeout(self.timeout);

        let validator = match &self.validator {
            None if member.is_property && type_name != "array" => {
                member.property_setter(this, input)
            }
            validator => validator.clone(),
        };

        question.set_validator(validator);
        question.set_max_attempts(self.max_attempts)?;
        question.set_constraints(self.constraints.clone());

        if let Some(normalizer) = &self.normalizer {
            question.set_normalizer(normalizer.clone());
        } else if crate::php::is_backed_enum(type_name) {
            question.set_normalizer(enum_normalizer(type_name, &member.member_name));
        }

        let value = if type_name == "array" {
            let mut values = Vec::new();
            let mut io = SymfonyStyle::new(input, output)?;
            loop {
                let answer = io.ask_question(&question)?;
                if answer.is_null() {
                    break;
                }
                let mut answer = answer
                    .to_php_string()
                    .map_or_default(|s| s.as_bytes().to_vec());
                if question.is_trimmable() {
                    answer = php2rs_compatibility_tools::value::string::trim(&answer).to_vec();
                }
                if answer == b"\x04" || answer == b"\n" || answer.is_empty() {
                    break;
                }
                values.push(Value::String(
                    php2rs_compatibility_tools::value::PhpString::from(answer),
                ));
            }
            Value::Array(PhpArray::list(values))
        } else {
            SymfonyStyle::new(input, output)?.ask_question(&question)?
        };

        // $this->{$name} ??= $value
        if member.is_property && member.is_answered(this, input)? {
            return Ok(());
        }
        let value = if member.is_property && !value.is_null() {
            member.resolve(input, value)?
        } else {
            value
        };

        member.store(this, input, value)
    }
}

/// `static function (string|int|null $value): ?\BackedEnum`: the case of
/// the answer, or `InvalidArgumentException::fromEnumValue()`.
fn enum_normalizer(type_name: &str, name: &str) -> Callback {
    let type_name = type_name.to_owned();
    let name = name.to_owned();
    Arc::new(move |value: Value| {
        if value.is_null() {
            return Ok(Value::Null);
        }

        if !matches!(value, Value::String(_) | Value::Int(_)) {
            return Err(ConsoleError::Thrown(
                php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "{{closure}}(): Argument #1 ($value) must be of type string|int|null, {} given",
                        value.debug_type()
                    ),
                    0,
                ),
            ));
        }
        Argument::resolve_backed_enum(&type_name, &value).ok_or_else(|| {
            let text = value
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned());
            let values = crate::php::backed_enum_values(&type_name).unwrap_or_default();
            invalid_argument_enum(&name, &text, &SuggestedValues::list(values))
        })
    })
}
