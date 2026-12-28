//! Port of Symfony\Component\Validator\Constraints\Unique.php and
//! UniqueValidator.php: the elements of a collection (or the chosen fields
//! of its elements) are unique, compared with `===`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Unique.php Constraints/UniqueValidator.php

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_property_access::PropertyAccess;
use symfony_property_access::exception::Class as AccessClass;
use symfony_property_access::property_accessor::{PropertyAccessor, PropertyAccessorInterface};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::range::is_date_time;
use crate::constraints::{ClassName, Common, expect_constraint, iterate};
use crate::context::execution_context::{ExecutionContext, object_id};
use crate::exception::Error;

/// The function of a [`ValueNormalizer`].
pub type ValueNormalizerFn = dyn Fn(&Value) -> Result<Value, Error> + Send + Sync;

/// `Unique`'s `normalizer` option: a callable applied to each element
/// (any value, not only a string as for the other constraints).
#[derive(Clone)]
pub struct ValueNormalizer {
    function: Arc<ValueNormalizerFn>,
    name: Option<&'static str>,
}

impl ValueNormalizer {
    pub fn new(
        normalizer: impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            function: Arc::new(normalizer),
            name: None,
        }
    }

    /// A callable given as a function name, such as `'intval'`.
    pub fn named(
        name: &'static str,
        normalizer: impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: Some(name),
            ..Self::new(normalizer)
        }
    }

    /// The `'intval'` callable.
    pub fn intval() -> Self {
        Self::named("intval", |value| {
            Ok(Value::Int(php2rs_compatibility_tools::value::ops::to_int(
                value,
            )))
        })
    }

    /// The function name, for a callable given as a string.
    pub fn name(&self) -> Option<&'static str> {
        self.name
    }

    /// `($normalizer)($value)`.
    pub fn call(&self, value: &Value) -> Result<Value, Error> {
        (self.function)(value)
    }
}

impl std::fmt::Debug for ValueNormalizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ValueNormalizer")
    }
}

/// Callables are equal when they are the same callable.
impl PartialEq for ValueNormalizer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.function, &other.function)
            || (self.name.is_some() && self.name == other.name)
    }
}

/// The named arguments of `new Unique(...)`.
#[derive(Debug, Clone, Default)]
pub struct UniqueOptions {
    pub message: Option<String>,
    pub normalizer: Option<ValueNormalizer>,
    pub common: Common,
    /// `array|string|null $fields`: a string or an array of field names.
    pub fields: Option<Value>,
    pub error_path: Option<String>,
    pub stop_on_first_error: Option<bool>,
}

/// `Unique`.
#[derive(Debug, Clone, PartialEq)]
pub struct Unique {
    pub base: ConstraintBase,
    /// `array|string $fields`.
    pub fields: Value,
    pub error_path: Option<String>,
    pub stop_on_first_error: bool,
    pub message: String,
    pub normalizer: Option<ValueNormalizer>,
}

impl Unique {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Unique";

    pub const IS_NOT_UNIQUE: &'static str = "7911c98d-b845-4da0-94b7-a8dac36bc55a";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::IS_NOT_UNIQUE, "IS_NOT_UNIQUE")];

    /// `new Unique(...)`. A normalizer is a callable by its type here, so
    /// upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: UniqueOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            fields: options
                .fields
                .unwrap_or_else(|| Value::Array(PhpArray::new())),
            error_path: options.error_path,
            stop_on_first_error: options.stop_on_first_error.unwrap_or(true),
            message: options.message.unwrap_or_else(|| {
                "This collection should contain only unique elements.".to_owned()
            }),
            normalizer: options.normalizer,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("fields", self.fields.clone());
        properties.insert(
            "errorPath",
            self.error_path.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("stopOnFirstError", Value::Bool(self.stop_on_first_error));
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert(
            "normalizer",
            self.normalizer
                .as_ref()
                .and_then(ValueNormalizer::name)
                .map_or(Value::Null, Value::from),
        );
        properties
    }
}

impl ClassName for Unique {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Unique {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `getIdentityKey($value)`: writes a key that two values share if and only
/// if they are identical (`===`). `false` for values holding NAN, as they
/// are identical to no other value.
fn write_identity_key(value: &Value, key: &mut Vec<u8>) -> bool {
    let mut write = |tag: u8, bytes: &[u8]| {
        key.push(tag);
        key.extend_from_slice(&bytes.len().to_be_bytes());
        key.extend_from_slice(bytes);
    };
    match value {
        Value::Null => write(b'N', &[]),
        Value::Bool(b) => write(b'b', &[u8::from(*b)]),
        Value::Int(i) => write(b'i', &i.to_be_bytes()),
        Value::Float(f) if f.is_nan() => return false,
        // 0.0 and -0.0 are identical
        Value::Float(f) => write(b'd', &(f + 0.0).to_be_bytes()),
        Value::String(s) => write(b's', s.as_bytes()),
        Value::Resource(r) => write(b'r', r.id().to_string().as_bytes()),
        Value::Object(object) => match object.downcast_ref::<EnumCase>() {
            // Enum cases are singletons in PHP.
            Some(case) => write(
                b'e',
                format!("{}::{}", object.class(), case.name()).as_bytes(),
            ),
            None => write(b'o', &object_id(object).to_be_bytes()),
        },
        Value::Array(array) => {
            write(b'[', &array.len().to_be_bytes());
            for (k, v) in array {
                if !write_identity_key(&Value::from(k.clone()), key) || !write_identity_key(v, key)
                {
                    return false;
                }
            }
        }
    }
    true
}

const ACCESS_EXCEPTION: &str = "Symfony\\Component\\PropertyAccess\\Exception\\AccessException";

/// `UniqueValidator`. The property accessor is always
/// `PropertyAccess::createPropertyAccessor()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UniqueValidator;

impl UniqueValidator {
    /// `reduceElementKeys()`: the fields of `element` that it has: its keys
    /// or public properties, else what the property accessor reads.
    fn reduce_element_keys(
        accessor: &PropertyAccessor,
        fields: &[Value],
        element: &Value,
    ) -> Result<PhpArray, Error> {
        let mut output = PhpArray::new();
        for field in fields {
            let Value::String(field) = field else {
                return Err(Error::unexpected_type(field, "string"));
            };
            let key = Key::from_bytes(field.as_bytes());
            let name = field.to_string_lossy();
            let own = match element {
                Value::Array(array) => array.get(&key).cloned(),
                Value::Object(object) if engine::in_array_cast(object, &name) => {
                    Some(engine::read_property(object, &name).map_err(Error::php)?)
                }
                _ => None,
            };
            if let Some(value) = own {
                output.insert(key, value);
                continue;
            }

            match accessor.get_value(element, (&*name).into()) {
                Ok(value) => {
                    output.insert(key, value);
                }
                // fields are optional
                Err(error) if error.is_a(ACCESS_EXCEPTION) => {}
                Err(error) => {
                    return Err(match error.class {
                        AccessClass::Php(thrown) => Error::php(thrown),
                        class => Error::php(Thrown::new(class.name(), error.message, 0)),
                    });
                }
            }
        }
        Ok(output)
    }

    /// `canonicalizeDateTimes($value, $instants)`: replaces date-time
    /// objects by the first one seen for the same instant, so that `===`
    /// finds them identical.
    fn canonicalize_date_times(
        value: Value,
        instants: &mut HashMap<String, Value>,
    ) -> Result<Value, Error> {
        if is_date_time(&value) {
            let instant = match (&value, date_of(&value)) {
                (_, Some(date)) => date.format("U.u"),
                (Value::Object(object), None) => object
                    .call_method("format", &[Value::from("U.u")])
                    .transpose()
                    .map_err(Error::php)?
                    .and_then(|text| text.to_php_string())
                    .map_or_default(|text| text.to_string_lossy().into_owned()),
                _ => String::new(),
            };
            return Ok(instants.entry(instant).or_insert(value).clone());
        }
        let Value::Array(array) = &value else {
            return Ok(value);
        };
        let mut canonical = PhpArray::new();
        for (key, item) in array {
            canonical.insert(
                key.clone(),
                Self::canonicalize_date_times(item.clone(), instants)?,
            );
        }
        Ok(Value::Array(canonical))
    }
}

impl ConstraintValidatorInterface for UniqueValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Unique>(constraint)?;

        // `(array) $constraint->fields`.
        let fields: Vec<Value> = match &constraint.fields {
            Value::Array(fields) => fields.values().cloned().collect(),
            Value::Null => Vec::new(),
            field => vec![field.clone()],
        };

        if value.is_null() {
            return Ok(());
        }

        let iterable = matches!(value, Value::Array(_))
            || matches!(value, Value::Object(object) if object.instance_of("IteratorAggregate"));
        let elements = match iterate(value)? {
            Some(elements) if iterable => elements,
            _ => return Err(Error::unexpected_value(value, "array|IteratorAggregate")),
        };

        let accessor = PropertyAccess::create_property_accessor();
        let mut instants = HashMap::new();
        let mut collection_elements: HashMap<Vec<u8>, Value> = HashMap::new();
        for (index, element) in elements {
            let mut element = match &constraint.normalizer {
                Some(normalizer) => normalizer.call(&element)?,
                None => element,
            };

            if !fields.is_empty() {
                let reduced = match &element {
                    Value::Array(_) | Value::Object(_) => {
                        Self::reduce_element_keys(&accessor, &fields, &element)?
                    }
                    _ => continue,
                };
                if reduced.is_empty() {
                    continue;
                }
                element = Value::Array(reduced);
            }

            let element = Self::canonicalize_date_times(element, &mut instants)?;

            let mut key = Vec::new();
            if !write_identity_key(&element, &mut key) {
                continue;
            }

            if let Entry::Vacant(entry) = collection_elements.entry(key) {
                // keep the element so that its objects keep their ids
                entry.insert(element);
                continue;
            }

            let mut violation_builder = context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(&element, Format::NONE))
                .set_code(Unique::IS_NOT_UNIQUE);

            if !constraint.stop_on_first_error || constraint.error_path.is_some() {
                let index = index.to_php_string().unwrap_or_default();
                let mut path = format!("[{}]", String::from_utf8_lossy(index.as_bytes()));
                if let Some(error_path) = &constraint.error_path {
                    path.push('.');
                    path.push_str(error_path);
                }
                violation_builder = violation_builder.at_path(&path);
            }

            violation_builder.add_violation()?;

            if constraint.stop_on_first_error {
                return Ok(());
            }
        }
        Ok(())
    }
}
