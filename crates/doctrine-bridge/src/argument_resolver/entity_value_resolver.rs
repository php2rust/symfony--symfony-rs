//! Port of `EntityValueResolver` and `EntityValueResolverTrait`: yields
//! the entity matching the criteria provided in the route.
//!
//! `ExpressionLanguage` is a function that evaluates an expression with
//! variables ([`ExpressionEvaluator`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge ArgumentResolver/EntityValueResolver.php ArgumentResolver/EntityValueResolverTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rust_doctrine_dbal::Exception as DbalException;
use php2rust_doctrine_orm::entity_manager_interface::entity_manager_of;
use php2rust_doctrine_orm::exception::sql_state;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager, php_reflection};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::argument_resolver::ValueResolverInterface;
use symfony_http_kernel::controller_metadata::ArgumentMetadata;
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};

use crate::attribute::map_entity::{MAP_ENTITY, MapEntity, MapEntityExpr};
use crate::form::values::{EntityRepositoryObject, ObjectRepositoryObject};

/// `EntityValueResolver::class`.
pub const ENTITY_VALUE_RESOLVER: &str =
    "Symfony\\Bridge\\Doctrine\\ArgumentResolver\\EntityValueResolver";

/// `ExpressionLanguage::evaluate($expression, $variables)`.
pub type ExpressionEvaluator = Arc<dyn Fn(&str, &PhpArray) -> Result<Value, Thrown> + Send + Sync>;

/// The exceptions a lookup that finds nothing throws:
/// `NoResultException|ConversionException` (and the subclasses of
/// `ConversionException`).
const NOT_FOUND_EXCEPTIONS: [&str; 6] = [
    "Doctrine\\ORM\\NoResultException",
    "Doctrine\\DBAL\\Types\\ConversionException",
    "Doctrine\\DBAL\\Types\\Exception\\InvalidFormat",
    "Doctrine\\DBAL\\Types\\Exception\\InvalidType",
    "Doctrine\\DBAL\\Types\\Exception\\SerializationFailed",
    "Doctrine\\DBAL\\Types\\Exception\\ValueNotConvertible",
];

/// `$thrown instanceof ConversionException`.
pub(crate) fn is_conversion_exception(thrown: &Thrown) -> bool {
    NOT_FOUND_EXCEPTIONS[1..]
        .iter()
        .any(|class| thrown.class.eq_ignore_ascii_case(class))
}

/// Whether the database rejected a value that does not fit the type of its
/// column, as `PostgreSQL` does for `abc` or 4397945181 in an integer one:
/// `isInvalidValue()` of a `DriverException`.
pub(crate) fn is_invalid_value(thrown: &Thrown) -> bool {
    php_reflection::thrown_is_a(thrown, DbalException::DRIVER_EXCEPTION)
        && matches!(sql_state(thrown).as_deref(), Some("22003" | "22P02"))
}

/// `try { ... } catch (NoResultException|ConversionException) { return null; }`.
pub(crate) fn null_on_not_found(result: Result<Value, Thrown>) -> Result<Value, Thrown> {
    match result {
        Err(thrown)
            if NOT_FOUND_EXCEPTIONS
                .iter()
                .any(|class| thrown.class.eq_ignore_ascii_case(class)) =>
        {
            Ok(Value::Null)
        }
        other => other,
    }
}

/// The array key of a value (`$array[$value]`): an int, or a string
/// that is not a decimal int.
pub(crate) fn key(value: &Value) -> Key {
    Key::from_value(value).unwrap_or_else(|| Key::from(""))
}

fn throwable(thrown: Thrown) -> Throwable {
    Arc::new(thrown)
}

/// `EntityValueResolver`.
pub struct EntityValueResolver {
    registry: Arc<dyn ManagerRegistry>,
    expression_language: Option<ExpressionEvaluator>,
    defaults: MapEntity,
    type_aliases: Vec<(String, String)>,
}

impl std::fmt::Debug for EntityValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntityValueResolver")
            .field("defaults", &self.defaults)
            .field("type_aliases", &self.type_aliases)
            .finish_non_exhaustive()
    }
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

    fn try_resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        if matches!(
            request.with(|r| r.attributes().get(argument.get_name(), Value::Null)),
            Value::Object(_)
        ) {
            return Ok(Vec::new());
        }

        let options = argument.get_attributes_of_type(MAP_ENTITY, ArgumentMetadata::IS_INSTANCEOF);
        let mut options = options
            .first()
            .and_then(MapEntity::of)
            .unwrap_or(&self.defaults)
            .with_defaults(&self.defaults, argument.get_type())
            .map_err(throwable)?;

        let Some(class) = options.class.clone().filter(|_| !options.disabled) else {
            return Ok(Vec::new());
        };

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
        .map_err(throwable)?
        else {
            return Ok(Vec::new());
        };

        map_from_route(request, &mut options, argument);

        let is_array = argument.get_type() == Some("array");
        let mut message = String::new();
        let object = match options.expr.clone() {
            Some(MapEntityExpr::Closure(closure, _)) => {
                let object = find_via_closure(
                    &manager,
                    &class,
                    &closure,
                    RequestObject::value(request.clone()),
                )
                .map_err(throwable)?;
                if object.is_null() {
                    " The closure returned null.".clone_into(&mut message);
                }
                object
            }
            Some(MapEntityExpr::Expression(expr)) => {
                let mut variables = request.with(|r| r.attributes().all().clone());
                variables.insert("request", RequestObject::value(request.clone()));
                let object = find_via_expression(
                    self.expression_language.as_ref(),
                    &manager,
                    &class,
                    &expr,
                    variables,
                )
                .map_err(throwable)?;
                if object.is_null() {
                    message = format!(" The expression \"{expr}\" returned null.");
                }
                object
            }
            None => {
                // find by identifier? an array argument maps to a list, so the
                // single-entity identifier lookup does not apply
                let found = if is_array {
                    Value::Bool(false)
                } else {
                    let id = get_identifier(request, &options, argument);
                    find_by_id(&manager, &options, &class, &id).map_err(throwable)?
                };
                if matches!(found, Value::Bool(false)) {
                    // find by criteria
                    let criteria = get_criteria(request, &options, argument);
                    if criteria.is_empty() {
                        return Err(Arc::new(PhpException::new(
                            PhpClass::NearMissValueResolverException,
                            format!(
                                "Cannot find mapping for \"{class}\": declare one using either the #[MapEntity] attribute or mapped route parameters."
                            ),
                        )));
                    }
                    if is_array {
                        find_by_criteria(manager.as_ref(), &class, &criteria)
                    } else {
                        find_one_by_criteria(manager.as_ref(), &class, &criteria)
                    }
                    .map_err(throwable)?
                } else {
                    found
                }
            }
        };

        if object.is_null() && !argument.is_nullable() {
            return Err(Arc::new(HttpException::not_found(HttpArgs::message(
                options.message.clone().unwrap_or_else(|| {
                    format!("\"{class}\" object not found by \"{ENTITY_VALUE_RESOLVER}\".{message}")
                }),
            ))));
        }

        Ok(vec![object])
    }
}

impl ValueResolverInterface for EntityValueResolver {
    fn class(&self) -> &str {
        ENTITY_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        self.try_resolve(request, argument)
    }
}

/// Maps the argument to the route parameter that `_route_mapping` binds to
/// it, when the attribute has no `mapping` and no `id`.
fn map_from_route(request: &RequestHandle, options: &mut MapEntity, argument: &ArgumentMetadata) {
    if options
        .mapping
        .as_ref()
        .is_some_and(|mapping| !mapping.is_empty())
        || options.id.is_truthy()
    {
        return;
    }
    let name = argument.get_name();
    request.with(|r| {
        let attributes = r.attributes();
        if matches!(attributes.get(name, Value::Null), Value::Array(_)) {
            return;
        }
        let Value::Array(route_mapping) = attributes.get("_route_mapping", Value::Null) else {
            return;
        };
        if let Some((parameter, _)) = route_mapping
            .iter()
            .find(|(_, attribute)| attribute.identical(&Value::string(name)))
        {
            let mut mapping = PhpArray::new();
            mapping.insert(Key::from(name), parameter.to_value());
            options.mapping = Some(mapping);
        }
    });
}

/// `getIdentifier($request, $options, $argument)`: `false` when there is
/// none.
fn get_identifier(
    request: &RequestHandle,
    options: &MapEntity,
    argument: &ArgumentMetadata,
) -> Value {
    let strip_null = options.strip_null.unwrap_or(false);
    let or_null = |value: Value| {
        if value.is_null() && strip_null {
            Value::Bool(false)
        } else {
            value
        }
    };
    request.with(|r| {
        let attributes = r.attributes();
        if let Value::Array(fields) = &options.id {
            let mut id = PhpArray::new();
            for (_, field) in fields.iter() {
                let mut field = field
                    .to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                // Convert "%s_uuid" to "foobar_uuid"
                if field.contains("%s") {
                    field = field.replacen("%s", argument.get_name(), 1);
                }
                id.insert(
                    key(&Value::string(field.as_str())),
                    attributes.get(&field, Value::Null),
                );
            }
            return Value::Array(id);
        }

        if options.id.is_truthy() {
            let name = options
                .id
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned());
            return or_null(attributes.get(&name, Value::Null));
        }

        let name = argument.get_name();
        if attributes.has(name) {
            let id = attributes.get(name, Value::Null);
            if matches!(id, Value::Array(_)) {
                return Value::Bool(false);
            }

            return or_null(id);
        }

        if attributes.has("id") {
            return or_null(attributes.get("id", Value::Null));
        }

        Value::Bool(false)
    })
}

/// `getCriteria($request, $options, $manager, $argument)`.
fn get_criteria(
    request: &RequestHandle,
    options: &MapEntity,
    argument: &ArgumentMetadata,
) -> PhpArray {
    let mapping = options.mapping.clone().filter(|m| !m.is_empty());
    let criteria = request.with(|r| r.attributes().get(argument.get_name(), Value::Null));
    if mapping.is_none()
        && let Value::Array(mut criteria) = criteria
    {
        for exclude in options.exclude.iter().flatten() {
            criteria.remove(&key(&Value::string(exclude.as_str())));
        }

        if options.strip_null.unwrap_or(false) {
            criteria = strip_nulls(&criteria);
        }

        return criteria;
    }

    let Some(mapping) = mapping else {
        return PhpArray::new();
    };

    let values = request.with(|r| r.attributes().all().clone());
    build_criteria_from_mapping(options, mapping, &values)
}

/// `array_filter($criteria, static fn ($value) => null !== $value)`.
pub(crate) fn strip_nulls(criteria: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (key, value) in criteria.iter() {
        if !value.is_null() {
            filtered.insert(key.clone(), value.clone());
        }
    }
    filtered
}

/// `getManager($registry, $name, $class)`.
pub(crate) fn get_manager(
    registry: &dyn ManagerRegistry,
    name: Option<&str>,
    class: &str,
) -> Result<Option<Arc<dyn ObjectManager>>, Thrown> {
    let Some(name) = name else {
        return registry.get_manager_for_class(class);
    };

    let manager = match registry.get_manager(Some(name)) {
        Ok(manager) => manager,
        Err(thrown)
            if thrown
                .class
                .eq_ignore_ascii_case("InvalidArgumentException") =>
        {
            return Ok(None);
        }
        Err(thrown) => return Err(thrown),
    };

    Ok(if manager.get_metadata_factory().is_transient(class)? {
        None
    } else {
        Some(manager)
    })
}

/// `findById($manager, $options, $id)`: `false` when mapping/exclude are
/// set, null when not found, the object when found.
pub(crate) fn find_by_id(
    manager: &Arc<dyn ObjectManager>,
    options: &MapEntity,
    class: &str,
    id: &Value,
) -> Result<Value, Thrown> {
    if options.mapping.as_ref().is_some_and(|m| !m.is_empty())
        || options.exclude.as_ref().is_some_and(|e| !e.is_empty())
    {
        return Ok(Value::Bool(false));
    }

    if matches!(id, Value::Bool(false) | Value::Null) {
        return Ok(id.clone());
    }
    if let Value::Array(id) = id
        // Doctrine would load all the entities that match a list of values
        && id
            .values()
            .any(|value| matches!(value, Value::Null | Value::Array(_)))
    {
        return Ok(Value::Null);
    }

    if options.evict_cache.unwrap_or(false)
        && let Some(entity_manager) = entity_manager_of(Arc::clone(manager))
        && let Some(cache_provider) = entity_manager.get_cache()
        && cache_provider.contains_entity(class, id)?
    {
        cache_provider.evict_entity(class, id)?;
    }

    null_on_not_found_or_invalid(
        manager
            .get_repository(class)
            .and_then(|repository| repository.find(id))
            .map(|object| object.map_or(Value::Null, Value::Object)),
    )
}

/// `findViaExpression($expressionLanguage, $manager, $options,
/// $variables)`.
pub(crate) fn find_via_expression(
    expression_language: Option<&ExpressionEvaluator>,
    manager: &Arc<dyn ObjectManager>,
    class: &str,
    expr: &str,
    mut variables: PhpArray,
) -> Result<Value, Thrown> {
    let Some(expression_language) = expression_language else {
        return Err(Thrown::new(
            "LogicException",
            format!(
                "You cannot use the \"{ENTITY_VALUE_RESOLVER}\" if the ExpressionLanguage component is not available. Try running \"composer require symfony/expression-language\"."
            ),
            0,
        ));
    };

    variables.insert("repository", repository_object(manager, class)?);

    null_on_not_found(expression_language(expr, &variables))
}

/// The repository as a PHP object: the ORM's, or the other manager's.
pub(crate) fn repository_object(
    manager: &Arc<dyn ObjectManager>,
    class: &str,
) -> Result<Value, Thrown> {
    Ok(
        if let Some(entity_manager) = entity_manager_of(Arc::clone(manager)) {
            EntityRepositoryObject::value(entity_manager, class)
        } else {
            ObjectRepositoryObject::value(manager.get_repository(class)?)
        },
    )
}

/// `findViaClosure($manager, $options, $context)`: finds an entity via a
/// closure.
pub(crate) fn find_via_closure(
    manager: &Arc<dyn ObjectManager>,
    class: &str,
    closure: &Closure,
    context: Value,
) -> Result<Value, Thrown> {
    null_on_not_found(
        repository_object(manager, class)
            .and_then(|repository| closure.call(&[context, repository])),
    )
}

/// [`null_on_not_found()`], also for a value that the database rejects.
fn null_on_not_found_or_invalid(result: Result<Value, Thrown>) -> Result<Value, Thrown> {
    match result {
        Err(thrown) if is_invalid_value(&thrown) => Ok(Value::Null),
        other => null_on_not_found(other),
    }
}

/// `findByCriteria($manager, $options, $criteria)`: finds a list of
/// entities by criteria. (A `NoResultException` is not caught here.)
pub(crate) fn find_by_criteria(
    manager: &dyn ObjectManager,
    class: &str,
    criteria: &PhpArray,
) -> Result<Value, Thrown> {
    match manager
        .get_repository(class)
        .and_then(|repository| repository.find_by(criteria, None, None, None))
    {
        Ok(objects) => Ok(Value::Array(PhpArray::list(
            objects.into_iter().map(Value::Object),
        ))),
        Err(thrown) if is_conversion_exception(&thrown) || is_invalid_value(&thrown) => {
            Ok(Value::Array(PhpArray::new()))
        }
        Err(thrown) => Err(thrown),
    }
}

/// `findOneByCriteria($manager, $options, $criteria)`.
pub(crate) fn find_one_by_criteria(
    manager: &dyn ObjectManager,
    class: &str,
    criteria: &PhpArray,
) -> Result<Value, Thrown> {
    null_on_not_found_or_invalid(
        manager
            .get_repository(class)
            .and_then(|repository| repository.find_one_by(criteria))
            .map(|object| object.map_or(Value::Null, Value::Object)),
    )
}

/// `buildCriteriaFromMapping($manager, $options, $mapping, $values)`.
pub(crate) fn build_criteria_from_mapping(
    options: &MapEntity,
    mapping: PhpArray,
    values: &PhpArray,
) -> PhpArray {
    let mut mapping = if mapping.is_list() {
        let mut combined = PhpArray::new();
        for (_, value) in mapping.iter() {
            combined.insert(key(value), value.clone());
        }
        combined
    } else {
        mapping
    };

    for exclude in options.exclude.iter().flatten() {
        mapping.remove(&key(&Value::string(exclude.as_str())));
    }

    if mapping.is_empty() {
        return PhpArray::new();
    }

    let mut criteria = PhpArray::new();
    for (attribute, field) in mapping.iter() {
        let Some(value) = values.get(attribute) else {
            continue;
        };
        criteria.insert(key(field), value.clone());
    }

    if options.strip_null.unwrap_or(false) {
        criteria = strip_nulls(&criteria);
    }

    criteria
}
