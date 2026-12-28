//! Port of `Console\EntityValueResolver`: resolves a command parameter
//! that holds the `#[MapEntity]` attribute to an entity.
//!
//! The lookups are the ones of `EntityValueResolverTrait`
//! ([`crate::argument_resolver::entity_value_resolver`]). The `input`
//! variable of an expression is the input as a PHP object
//! ([`InputObject`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge ArgumentResolver/Console/EntityValueResolver.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::Type;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_persistence::ManagerRegistry;
use symfony_console::argument_resolver::argument_resolver::near_miss;
use symfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use symfony_console::attribute::argument::Argument;
use symfony_console::attribute::option::Option as OptionAttribute;
use symfony_console::attribute::reflection::reflection_member::{
    MemberAttribute, ReflectionMember, kebab,
};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;

use crate::argument_resolver::entity_value_resolver::{
    ExpressionEvaluator, build_criteria_from_mapping, find_by_criteria, find_by_id,
    find_one_by_criteria, find_via_closure, find_via_expression, get_manager, key, strip_nulls,
};
use crate::attribute::map_entity::{MAP_ENTITY, MapEntity, MapEntityExpr};

/// `Console\EntityValueResolver::class`.
pub const CONSOLE_ENTITY_VALUE_RESOLVER: &str =
    "Symfony\\Bridge\\Doctrine\\ArgumentResolver\\Console\\EntityValueResolver";

/// `Symfony\Component\Console\Input\InputInterface`.
pub const INPUT_INTERFACE: &str = "Symfony\\Component\\Console\\Input\\InputInterface";

fn console_error(thrown: Thrown) -> ConsoleError {
    ConsoleError::Thrown(thrown)
}

/// `Console\EntityValueResolver`.
pub struct EntityValueResolver {
    registry: Arc<dyn ManagerRegistry>,
    expression_language: Option<ExpressionEvaluator>,
    defaults: MapEntity,
    type_aliases: Vec<(String, String)>,
}

impl fmt::Debug for EntityValueResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntityValueResolver")
            .field("defaults", &self.defaults)
            .field("type_aliases", &self.type_aliases)
            .finish_non_exhaustive()
    }
}

/// `getInputAccessors($input, $isOption)`: looks up inputs of the same
/// kind as the parameter first, then inputs of the other kind.
#[derive(Clone, Copy)]
struct Accessor<'a> {
    input: &'a Input,
    is_option: bool,
}

impl Accessor<'_> {
    fn has(self, name: &str) -> bool {
        self.input.has_argument(name) || self.input.has_option(name)
    }

    fn get(self, name: &str) -> Result<Value> {
        let is_option = if self.is_option {
            self.input.has_option(name)
        } else {
            !self.input.has_argument(name)
        };
        if is_option {
            self.input.get_option(name)
        } else {
            self.input.get_argument(name)
        }
    }
}

/// Whether the input of the parameter is an object already.
fn is_resolved(input: &Input, name: &str, is_option: bool) -> Result<bool> {
    let given = if is_option {
        input.has_option(name).then(|| input.get_option(name))
    } else {
        input.has_argument(name).then(|| input.get_argument(name))
    };
    Ok(matches!(given.transpose()?, Some(Value::Object(_))))
}

/// `$options->stripNull ? false : null`.
fn missing(options: &MapEntity) -> Value {
    if options.strip_null.unwrap_or(false) {
        Value::Bool(false)
    } else {
        Value::Null
    }
}

fn to_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl EntityValueResolver {
    /// `new EntityValueResolver($registry, $expressionLanguage, $defaults,
    /// $typeAliases)`.
    #[must_use]
    pub fn new(
        registry: Arc<dyn ManagerRegistry>,
        expression_language: Option<ExpressionEvaluator>,
        defaults: MapEntity,
        type_aliases: Vec<(String, String)>,
    ) -> Self {
        Self {
            registry,
            expression_language,
            defaults,
            type_aliases,
        }
    }

    /// `getIdentifier($inputName, $input, $options, $isOption)`: `false`
    /// when there is none.
    fn get_identifier(
        input_name: &str,
        input: &Input,
        options: &MapEntity,
        is_option: bool,
    ) -> Result<Value> {
        let access = Accessor { input, is_option };

        if let Value::Array(fields) = &options.id {
            let mut id = PhpArray::new();
            for (_, field) in fields.iter() {
                let mut field = to_string(field);
                if field.contains("%s") {
                    field = field.replacen("%s", input_name, 1);
                }

                let field_name = kebab(&field);

                if !access.has(&field_name) {
                    return Ok(missing(options));
                }

                id.insert(
                    key(&Value::string(field.as_str())),
                    access.get(&field_name)?,
                );
            }

            return Ok(Value::Array(id));
        }

        if options.id.is_truthy() {
            let id_name = kebab(&to_string(&options.id));

            return if access.has(&id_name) {
                access.get(&id_name)
            } else {
                Ok(missing(options))
            };
        }

        if access.has(input_name) {
            let value = access.get(input_name)?;
            if matches!(value, Value::Array(_)) {
                return Ok(Value::Bool(false));
            }

            return Ok(if value.is_null() {
                missing(options)
            } else {
                value
            });
        }

        if !is_option && input.has_argument("id") {
            let id = input.get_argument("id")?;
            return Ok(if id.is_null() { missing(options) } else { id });
        }

        Ok(Value::Bool(false))
    }

    /// `getCriteria($inputName, $input, $options, $manager, $isOption)`.
    fn get_criteria(
        input_name: &str,
        input: &Input,
        options: &MapEntity,
        is_option: bool,
    ) -> Result<PhpArray> {
        let access = Accessor { input, is_option };
        let mapping = options.mapping.clone().filter(|m| !m.is_empty());

        if mapping.is_none()
            && access.has(input_name)
            && let Value::Array(mut criteria) = access.get(input_name)?
        {
            for exclude in options.exclude.iter().flatten() {
                criteria.remove(&key(&Value::string(exclude.as_str())));
            }

            if options.strip_null.unwrap_or(false) {
                criteria = strip_nulls(&criteria);
            }

            return Ok(criteria);
        }

        let Some(mapping) = mapping else {
            return Ok(PhpArray::new());
        };

        let mut values = PhpArray::new();
        let attributes: Vec<Value> = if mapping.is_list() {
            mapping.iter().map(|(_, value)| value.clone()).collect()
        } else {
            mapping
                .iter()
                .map(|(attribute, _)| attribute.to_value())
                .collect()
        };
        for attribute in attributes {
            let attribute_name = kebab(&to_string(&attribute));
            if access.has(&attribute_name) {
                values.insert(key(&attribute), access.get(&attribute_name)?);
            }
        }

        Ok(build_criteria_from_mapping(options, mapping, &values))
    }
}

impl ValueResolverInterface for EntityValueResolver {
    fn class(&self) -> &str {
        CONSOLE_ENTITY_VALUE_RESOLVER
    }

    #[expect(clippy::too_many_lines, reason = "one step per PHP statement")]
    fn resolve(
        &self,
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        let _ = argument_name;
        let (input_name, is_option) = if let Some(argument) = Argument::try_from(member)? {
            (argument.name, false)
        } else if let Some(option) = OptionAttribute::try_from(member)? {
            (option.name, true)
        } else {
            return Ok(Vec::new());
        };

        let Some(type_name) = member
            .get_type_name()
            .filter(|t| *t == "array" || !Type::named(t).is_builtin())
        else {
            return Ok(Vec::new());
        };

        if is_resolved(input, &input_name, is_option)? {
            return Ok(Vec::new());
        }

        // #[MapEntity] is optional
        let attribute = member
            .parameter()
            .attributes
            .iter()
            .find_map(|attribute| match attribute {
                MemberAttribute::Other { class, object } if class == MAP_ENTITY => {
                    MapEntity::of(object)
                }
                _ => None,
            })
            .unwrap_or(&self.defaults);

        let mut options = attribute
            .with_defaults(&self.defaults, Some(type_name))
            .map_err(console_error)?;

        let Some(class) = options.class.clone().filter(|class| !class.is_empty()) else {
            return Ok(Vec::new());
        };
        if options.disabled {
            return Ok(Vec::new());
        }

        let class = self
            .type_aliases
            .iter()
            .find(|(alias, _)| *alias == class)
            .map_or(class, |(_, class)| class.clone());
        options.class = Some(class.clone());

        let Some(manager) = get_manager(
            self.registry.as_ref(),
            options.object_manager.as_deref(),
            &class,
        )
        .map_err(console_error)?
        else {
            return Ok(Vec::new());
        };

        let mut message = String::new();
        let is_array = type_name == "array";
        let object = match options.expr.clone() {
            Some(MapEntityExpr::Closure(closure, _)) => {
                let object = find_via_closure(
                    &manager,
                    &class,
                    &closure,
                    InputObject::value(input.clone()),
                )
                .map_err(console_error)?;
                if object.is_null() {
                    " The closure returned null.".clone_into(&mut message);
                }
                object
            }
            Some(MapEntityExpr::Expression(expr)) => {
                let mut variables = input.get_arguments();
                for (name, value) in input.get_options().iter() {
                    variables.insert(name.clone(), value.clone());
                }
                variables.insert("input", InputObject::value(input.clone()));
                let object = find_via_expression(
                    self.expression_language.as_ref(),
                    &manager,
                    &class,
                    &expr,
                    variables,
                )
                .map_err(console_error)?;
                if object.is_null() {
                    message = format!(" The expression \"{expr}\" returned null.");
                }
                object
            }
            None => {
                let found = if is_array {
                    Value::Bool(false)
                } else {
                    let id = Self::get_identifier(&input_name, input, &options, is_option)?;
                    find_by_id(&manager, &options, &class, &id).map_err(console_error)?
                };
                if matches!(found, Value::Bool(false)) {
                    let criteria = Self::get_criteria(&input_name, input, &options, is_option)?;
                    if criteria.is_empty() {
                        return Err(near_miss(format!(
                            "Cannot find mapping for \"{class}\": use the #[MapEntity] attribute to configure entity resolution."
                        )));
                    }
                    if is_array {
                        find_by_criteria(manager.as_ref(), &class, &criteria)
                    } else {
                        find_one_by_criteria(manager.as_ref(), &class, &criteria)
                    }
                    .map_err(console_error)?
                } else {
                    found
                }
            }
        };

        if object.is_null() && !member.is_nullable() {
            return Err(ConsoleError::Runtime(options.message.clone().unwrap_or_else(
                || {
                    format!(
                        "\"{class}\" object not found by \"{CONSOLE_ENTITY_VALUE_RESOLVER}\".{message}"
                    )
                },
            )));
        }

        Ok(vec![object])
    }
}

/// The input of a command as a PHP object (`$input` of an expression):
/// `getArgument()`, `getArguments()`, `hasArgument()`, `getOption()`,
/// `getOptions()` and `hasOption()`.
#[derive(Debug)]
pub struct InputObject(Input);

impl InputObject {
    /// The input as a PHP object.
    #[must_use]
    pub fn value(input: Input) -> Value {
        Value::new_object(Self(input))
    }

    /// The input of a value that holds an `InputObject`.
    #[must_use]
    pub fn input(value: &Value) -> Option<&Input> {
        let Value::Object(object) = value else {
            return None;
        };
        object.downcast_ref::<Self>().map(|object| &object.0)
    }
}

fn thrown(error: &ConsoleError) -> Thrown {
    Thrown::new(error.class(), error.to_string(), 0)
}

impl PhpObject for InputObject {
    fn class(&self) -> &str {
        INPUT_INTERFACE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let input = &self.0;
        let name_argument = || arguments.first().map_or_default(to_string);
        Some(match name.to_ascii_lowercase().as_str() {
            "getarguments" => Ok(Value::Array(input.get_arguments())),
            "getoptions" => Ok(Value::Array(input.get_options())),
            "getargument" => input.get_argument(&name_argument()).map_err(|e| thrown(&e)),
            "getoption" => input.get_option(&name_argument()).map_err(|e| thrown(&e)),
            "hasargument" => Ok(Value::Bool(input.has_argument(&name_argument()))),
            "hasoption" => Ok(Value::Bool(input.has_option(&name_argument()))),
            _ => return None,
        })
    }
}
