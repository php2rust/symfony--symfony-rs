//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\MapInputValueResolver.php
//! and Exception\InputValidationFailedException.php: resolves a
//! `#[MapInput]` parameter to an object of its class, filled from the
//! input through the built-in type, backed enum, date-time, input file
//! and uid resolvers, then validated when there is a validator.
//!
//! symfony/validator depends on this crate, so the validator is an
//! [`InputValidator`], which that crate implements. The exception's
//! `getViolations()` is its `violations` property, as the validator gives
//! it (symfony/validator's adapter: the list of the messages; the port
//! has no `ConstraintViolationList` object).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/MapInputValueResolver.php Exception/InputValidationFailedException.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::backed_enum_class;
use crate::attribute::map_input::{InputClass, MapInput, Spec};
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::file::input_file_type::{is_input_file, is_input_file_collection};
use crate::input::input::Input;

/// `InputValidationFailedException::class`.
pub const INPUT_VALIDATION_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Console\\Exception\\InputValidationFailedException";

/// What a validation found.
#[derive(Debug, Clone, Default)]
pub struct InputViolations {
    /// The violation list as a PHP value (`getViolations()`), which
    /// counts the violations.
    pub list: Value,
    /// Each violation's property path and message, in order.
    pub violations: Vec<(String, String)>,
}

/// symfony/validator's `ValidatorInterface`, as the resolver uses it.
pub trait InputValidator: Send + Sync {
    /// `validate($value, null, $groups)`.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    fn validate(&self, value: &Value, groups: Option<&[String]>) -> Result<InputViolations>;
}

/// `MapInputValueResolver`.
#[derive(Clone)]
pub struct MapInputValueResolver {
    builtin_type_resolver: Arc<dyn ValueResolverInterface>,
    backed_enum_resolver: Arc<dyn ValueResolverInterface>,
    date_time_resolver: Arc<dyn ValueResolverInterface>,
    validator: Option<Arc<dyn InputValidator>>,
    input_file_resolver: Option<Arc<dyn ValueResolverInterface>>,
    uid_resolver: Option<Arc<dyn ValueResolverInterface>>,
}

impl std::fmt::Debug for MapInputValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapInputValueResolver")
            .field("validator", &self.validator.is_some())
            .finish_non_exhaustive()
    }
}

/// `is_a($typeName, \DateTimeInterface::class, true)` for PHP's own date
/// classes.
pub(crate) fn is_date_time(type_name: &str) -> bool {
    ["DateTimeInterface", "DateTime", "DateTimeImmutable"]
        .iter()
        .any(|class| class.eq_ignore_ascii_case(type_name.trim_start_matches('\\')))
}

impl MapInputValueResolver {
    /// `MapInputValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\MapInputValueResolver";

    /// `new MapInputValueResolver($builtinTypeResolver,
    /// $backedEnumResolver, $dateTimeResolver, $validator)`.
    pub fn new(
        builtin_type_resolver: Arc<dyn ValueResolverInterface>,
        backed_enum_resolver: Arc<dyn ValueResolverInterface>,
        date_time_resolver: Arc<dyn ValueResolverInterface>,
        validator: Option<Arc<dyn InputValidator>>,
    ) -> Self {
        Self {
            builtin_type_resolver,
            backed_enum_resolver,
            date_time_resolver,
            validator,
            input_file_resolver: None,
            uid_resolver: None,
        }
    }

    /// The resolver with `$inputFileResolver`.
    #[must_use]
    pub fn with_input_file_resolver(
        mut self,
        resolver: Option<Arc<dyn ValueResolverInterface>>,
    ) -> Self {
        self.input_file_resolver = resolver;
        self
    }

    /// The resolver with `$uidResolver`.
    #[must_use]
    pub fn with_uid_resolver(mut self, resolver: Option<Arc<dyn ValueResolverInterface>>) -> Self {
        self.uid_resolver = resolver;
        self
    }

    /// `resolveMapInput($mapInput, $input)`.
    fn resolve_map_input(&self, map_input: &MapInput, input: &Input) -> Result<Value> {
        let Some(class) = map_input.get_class() else {
            return Err(ConsoleError::Logic(
                "Unexpected specification type.".to_owned(),
            ));
        };
        let instance = class.new_instance_without_constructor();

        for (name, spec) in map_input.get_definition() {
            // ignore required arguments that are not set yet (may happen in interactive mode)
            if let Spec::Argument(argument) = spec
                && argument.is_required()
                && is_empty(&input.get_argument(&argument.name)?)
            {
                continue;
            }

            let value = match spec {
                Spec::Argument(argument) => {
                    self.resolve_spec(&argument.type_name, class, name, input)?
                }
                Spec::Option(option) => self.resolve_spec(&option.type_name, class, name, input)?,
                Spec::MapInput(nested) => self.resolve_map_input(nested, input)?,
            };
            instance.assign(name, value)?;
        }

        Ok(instance.into_value())
    }

    /// `resolveArgumentSpec()` and `resolveOptionSpec()`: the first value
    /// the resolver of the type gives for the property `name`.
    fn resolve_spec(
        &self,
        type_name: &str,
        input_class: &InputClass,
        name: &str,
        input: &Input,
    ) -> Result<Value> {
        let Some(property) = input_class
            .properties
            .iter()
            .find(|p| p.parameter.info.name == name)
        else {
            // The definition is read from the class's properties.
            return Err(ConsoleError::Logic(
                "Unexpected specification type.".to_owned(),
            ));
        };
        let member = ReflectionMember::property(&property.parameter, input_class.name());

        // is_subclass_of($typeName, AbstractUid::class): the resolver gives
        // a value for such a type only
        if let Some(uid_resolver) = &self.uid_resolver
            && let Some(value) = uid_resolver
                .resolve(name, input, &member)?
                .into_iter()
                .next()
        {
            return Ok(value);
        }

        let is_file = is_input_file(&member) || is_input_file_collection(&member);
        let is_enum = || backed_enum_class(type_name, &member).is_some();
        let resolver = if let Some(input_file_resolver) = &self.input_file_resolver
            && is_file
        {
            input_file_resolver
        } else if is_enum() {
            &self.backed_enum_resolver
        } else if is_date_time(type_name) {
            &self.date_time_resolver
        } else {
            &self.builtin_type_resolver
        };

        Ok(resolver
            .resolve(name, input, &member)?
            .into_iter()
            .next()
            .unwrap_or(Value::Null))
    }

    /// `buildPropertyToInputMap($mapInput, $prefix)`.
    fn build_property_to_input_map(map_input: &MapInput, prefix: &str) -> Vec<(String, String)> {
        let mut map: Vec<(String, String)> = Vec::new();
        for (property_name, spec) in map_input.get_definition() {
            let path = format!("{prefix}{property_name}");
            let label = match spec {
                Spec::Argument(argument) => argument.name.clone(),
                Spec::Option(option) => format!("--{}", option.name),
                Spec::MapInput(_) => path.clone(),
            };
            map.push((path.clone(), label));
            if let Spec::MapInput(nested) = spec {
                // $map += ...: the keys already there are kept
                for (key, label) in Self::build_property_to_input_map(nested, &format!("{path}.")) {
                    if !map.iter().any(|(k, _)| *k == key) {
                        map.push((key, label));
                    }
                }
            }
        }
        map
    }
}

/// `\in_array($value, [null, []], true)`.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(array) => array.is_empty(),
        _ => false,
    }
}

impl ValueResolverInterface for MapInputValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        _argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        let Some(attribute) = MapInput::try_from(member)? else {
            return Ok(Vec::new());
        };

        let instance = self.resolve_map_input(&attribute, input)?;
        let violations = match &self.validator {
            Some(validator) => {
                validator.validate(&instance, attribute.validation_groups.as_deref())?
            }
            None => InputViolations::default(),
        };

        if violations.violations.is_empty() {
            return Ok(vec![instance]);
        }

        let map = Self::build_property_to_input_map(&attribute, "");
        let messages: Vec<String> = violations
            .violations
            .iter()
            .map(|(path, message)| {
                let label = map
                    .iter()
                    .find(|(key, _)| key == path)
                    .map_or(path.as_str(), |(_, label)| label.as_str());
                format!("{label}: {message}")
            })
            .collect();

        Err(ConsoleError::Thrown(
            Thrown::new(INPUT_VALIDATION_FAILED_EXCEPTION, messages.join("\n"), 0)
                .with_property("violations", violations.list),
        ))
    }
}
