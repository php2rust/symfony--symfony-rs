//! Port of Symfony\Component\Validator\Constraints\Collection.php and
//! CollectionValidator.php: validates the fields of an array (or a
//! `\Traversable` that is also `\ArrayAccess`) against their constraints,
//! and reports missing and extra fields.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Collection.php Constraints/CollectionValidator.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::composite::{self, Nested};
use crate::constraints::existence::{Optional, Required};
use crate::constraints::{ClassName, Common, expect_constraint, iterate};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::validator::Constraints;

/// What a field of `fields` is given as.
#[derive(Debug, Clone)]
pub enum Field {
    /// One value: a constraint (`Required` and `Optional` are kept as
    /// they are), or another value.
    One(Nested),
    /// An array of values.
    List(Vec<Nested>),
    /// `null`: a required field without constraints.
    Null,
}

impl From<ConstraintRef> for Field {
    fn from(constraint: ConstraintRef) -> Self {
        Self::One(Nested::Constraint(constraint))
    }
}

impl From<Vec<ConstraintRef>> for Field {
    fn from(constraints: Vec<ConstraintRef>) -> Self {
        Self::List(composite::list(constraints))
    }
}

/// The options of `new Collection(...)` other than `fields`.
#[derive(Debug, Clone, Default)]
pub struct CollectionOptions {
    pub allow_extra_fields: Option<bool>,
    pub allow_missing_fields: Option<bool>,
    pub extra_fields_message: Option<String>,
    pub missing_fields_message: Option<String>,
    pub common: Common,
}

/// `Collection`.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public options allowExtraFields and allowMissingFields"
)]
pub struct Collection {
    pub base: ConstraintBase,
    /// Each field and its `Required` or `Optional` constraint.
    pub fields: Vec<(Key, ConstraintRef)>,
    pub allow_extra_fields: bool,
    pub allow_missing_fields: bool,
    pub extra_fields_message: String,
    pub missing_fields_message: String,
}

impl PartialEq for Collection {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base
            && self.fields.len() == other.fields.len()
            && self
                .fields
                .iter()
                .zip(&other.fields)
                .all(|((ka, a), (kb, b))| ka == kb && a.constraint_eq(&**b))
            && self.allow_extra_fields == other.allow_extra_fields
            && self.allow_missing_fields == other.allow_missing_fields
            && self.extra_fields_message == other.extra_fields_message
            && self.missing_fields_message == other.missing_fields_message
    }
}

impl Collection {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Collection";
    pub const MISSING_FIELD_ERROR: &'static str = "2fa2158c-2a7f-484b-98aa-975522539ff8";
    pub const NO_SUCH_FIELD_ERROR: &'static str = "7703c766-b5d5-4cef-ace7-ae0dd82304e9";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::MISSING_FIELD_ERROR, "MISSING_FIELD_ERROR"),
        (Self::NO_SUCH_FIELD_ERROR, "NO_SUCH_FIELD_ERROR"),
    ];

    /// `new Collection(fields: ..., ...)`; `None` for `fields` is
    /// `MissingOptionsException`.
    pub fn new(
        fields: Option<Vec<(Key, Field)>>,
        options: CollectionOptions,
    ) -> Result<Self, Error> {
        let Some(fields) = fields else {
            return Err(Error::new(
                Class::MissingOptions(vec!["fields".to_owned()]),
                format!(
                    "The options \"fields\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        };
        let base = ConstraintBase::new(options.common.groups, options.common.payload);

        // initializeNestedConstraints()
        // when the collection has explicit groups, nested constraints without
        // groups inherit them
        let inherited = || Common {
            groups: base.explicit_groups(),
            ..Common::default()
        };
        let mut keys = Vec::with_capacity(fields.len());
        let mut nested = Vec::with_capacity(fields.len());
        for (field_name, field) in fields {
            // the XmlFileLoader and YamlFileLoader pass the field Optional
            // and Required constraint as an array with exactly one element
            let field = match field {
                Field::List(mut list) if list.len() == 1 => Field::One(list.remove(0)),
                other => other,
            };
            let constraint: ConstraintRef = match field {
                Field::One(Nested::Constraint(constraint))
                    if constraint.downcast_ref::<Optional>().is_some()
                        || constraint.downcast_ref::<Required>().is_some() =>
                {
                    constraint
                }
                Field::One(item) => std::sync::Arc::new(Required::new(vec![item], inherited())?),
                Field::List(list) => std::sync::Arc::new(Required::new(list, inherited())?),
                Field::Null => std::sync::Arc::new(Required::new(Vec::new(), inherited())?),
            };
            keys.push(field_name);
            nested.push(Nested::Constraint(constraint));
        }

        let mut options_constraints = composite::init(&base, Self::CLASS, vec![nested])?;
        let constraints = options_constraints.pop().unwrap_or_default();

        Ok(Self {
            base,
            fields: keys.into_iter().zip(constraints).collect(),
            allow_extra_fields: options.allow_extra_fields.unwrap_or(false),
            allow_missing_fields: options.allow_missing_fields.unwrap_or(false),
            extra_fields_message: options
                .extra_fields_message
                .unwrap_or_else(|| "This field was not expected.".to_owned()),
            missing_fields_message: options
                .missing_fields_message
                .unwrap_or_else(|| "This field is missing.".to_owned()),
        })
    }

    /// The constraint of field `name` (`$constraint->fields[$name]`).
    pub fn field(&self, name: &Key) -> Option<&ConstraintRef> {
        self.fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, constraint)| constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        let mut fields = PhpArray::new();
        for (key, constraint) in &self.fields {
            let object: php2rs_compatibility_tools::value::Object = constraint.clone();
            fields.insert(key.clone(), Value::Object(object));
        }
        properties.insert("fields", Value::Array(fields));
        properties.insert("allowExtraFields", Value::Bool(self.allow_extra_fields));
        properties.insert("allowMissingFields", Value::Bool(self.allow_missing_fields));
        properties.insert(
            "extraFieldsMessage",
            Value::string(self.extra_fields_message.as_str()),
        );
        properties.insert(
            "missingFieldsMessage",
            Value::string(self.missing_fields_message.as_str()),
        );
        properties
    }
}

impl ClassName for Collection {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Collection, extends [composite::CLASS] {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }

    fn add_implicit_group_name(&self, group: &str) {
        composite::add_implicit_group_name(&self.base, &self.nested_constraints(), group);
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        self.fields.iter().map(|(_, constraint)| constraint.clone()).collect()
    }

    fn is_composite(&self) -> bool {
        true
    }
});

/// The nested constraints of a `Required` or `Optional` field.
fn field_constraints(field: &ConstraintRef) -> Vec<ConstraintRef> {
    field.nested_constraints()
}

/// `$value[$field]` and whether it exists, for an array or an
/// `\ArrayAccess` object.
fn lookup(value: &Value, field: &Key) -> Result<Option<Value>, Error> {
    match value {
        Value::Array(array) => Ok(array.get(field).cloned()),
        Value::Object(object) => {
            let offset = Value::from(field.clone());
            // `$value->offsetExists($field)`: the method, which for
            // `\ArrayObject` counts a null entry (`isset()` does not).
            let exists = match object.call_method("offsetExists", std::slice::from_ref(&offset)) {
                Some(result) => Some(result.map(|exists| exists.is_truthy())),
                None => object.offset_exists(&offset),
            };
            match exists {
                Some(Ok(true)) => match object.offset_get(&offset) {
                    Some(result) => result.map(Some).map_err(Error::php),
                    None => Ok(Some(Value::Null)),
                },
                Some(Ok(false)) | None => Ok(None),
                Some(Err(thrown)) => Err(Error::php(thrown)),
            }
        }
        _ => Ok(None),
    }
}

/// `CollectionValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CollectionValidator;

impl ConstraintValidatorInterface for CollectionValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Collection>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let is_array_like = match value {
            Value::Array(_) => true,
            Value::Object(object) => {
                object.instance_of("Traversable") && object.instance_of("ArrayAccess")
            }
            _ => false,
        };
        if !is_array_like {
            return Err(Error::unexpected_value(
                value,
                "array|(Traversable&ArrayAccess)",
            ));
        }

        for (field, field_constraint) in &constraint.fields {
            let path = format!("[{}]", String::from_utf8_lossy(&field.bytes()));
            match lookup(value, field)? {
                Some(field_value) => {
                    let constraints = field_constraints(field_constraint);
                    if !constraints.is_empty() {
                        let validator = context.get_validator();
                        let mut validator = validator.in_context(context);
                        validator.at_path(&path)?;
                        validator.validate(
                            &field_value,
                            Some(Constraints::List(constraints)),
                            None,
                        )?;
                    }
                }
                None => {
                    if field_constraint.downcast_ref::<Optional>().is_none()
                        && !constraint.allow_missing_fields
                    {
                        context
                            .build_violation(constraint.missing_fields_message.as_str())?
                            .at_path(&path)
                            .set_parameter(
                                "{{ field }}",
                                format_value(&Value::from(field.clone()), Format::NONE),
                            )
                            .set_invalid_value(Value::Null)
                            .set_code(Collection::MISSING_FIELD_ERROR)
                            .add_violation()?;
                    }
                }
            }
        }

        if !constraint.allow_extra_fields {
            let entries = iterate(value)?.unwrap_or_default();
            for (field, field_value) in entries {
                let key = Key::from_value(&field);
                if key
                    .as_ref()
                    .is_none_or(|key| constraint.field(key).is_none())
                {
                    context
                        .build_violation(constraint.extra_fields_message.as_str())?
                        .at_path(&format!("[{}]", composite::key_string(&field)))
                        .set_parameter("{{ field }}", format_value(&field, Format::NONE))
                        .set_invalid_value(field_value)
                        .set_code(Collection::NO_SUCH_FIELD_ERROR)
                        .add_violation()?;
                }
            }
        }
        Ok(())
    }
}
