//! The built-in constraint classes for `new $class(...$arguments)`
//! ([`super::arguments`]): each constructor's parameters, as upstream
//! declares them, and how the bound arguments become the Rust
//! constructor's options.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::Value;

use crate::ConstraintRef;
use crate::constraints::arguments::{Bound, Factory, Signature};
use crate::constraints::callback::CallbackTarget;
use crate::constraints::choice::ChoiceCallback;
use crate::constraints::collection::Field;
use crate::constraints::expression::ExpressionSource;
use crate::constraints::length::CountUnit;
use crate::constraints::{
    Names, all, at_least_one_of, callback, choice, collection, email, existence, expression,
    is_true, length, not_blank, not_null, range, regex, sequentially, type_constraint, valid,
};
use crate::exception::{Class, Error};

const NS: &str = "Symfony\\Component\\Validator\\Constraints\\";

fn shared(constraint: impl crate::Constraint) -> ConstraintRef {
    Arc::new(constraint)
}

/// `string|callable|null $callback` of `Callback` and `Choice`: a name,
/// `[$classOrObject, $method]`, or `null`.
fn callable(bound: &mut Bound, name: &str) -> Result<Option<(Option<Value>, String)>, Error> {
    match bound.take(name) {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some((None, s.to_string_lossy().into_owned()))),
        Value::Array(array) if array.len() == 2 => {
            let mut values = array.values();
            let target = values.next().cloned().unwrap_or_default();
            let method = values
                .next()
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            Ok(Some((Some(target), method)))
        }
        value => Err(Error::new(
            Class::InvalidArgument,
            format!(
                "A \"{}\" value is not a callable this port can build from arguments.",
                value.debug_type()
            ),
        )),
    }
}

/// The `string|array` names of `Type`.
fn names(value: &Value) -> Option<Names> {
    match value {
        Value::Null => None,
        Value::Array(array) => Some(Names::Many(
            array
                .values()
                .map(|v| {
                    v.to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                })
                .collect(),
        )),
        other => Some(Names::One(
            other
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        )),
    }
}

macro_rules! factory {
    ($class:literal, [$($param:literal),* $(,)?], $required:expr, $build:expr) => {
        Factory {
            signature: Signature {
                class: concat!("Symfony\\Component\\Validator\\Constraints\\", $class),
                parameters: &[$($param),*],
                required: $required,
            },
            build: Arc::new($build),
        }
    };
}

/// The factory of the built-in constraint class `class` (a fully
/// qualified name, case-insensitive), if this port has it.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per constraint class, as upstream declares them"
)]
pub fn built_in(class: &str) -> Option<Factory> {
    let short = class
        .get(..NS.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(NS))
        .map(|_| &class[NS.len()..])?
        .to_ascii_lowercase();
    Some(match short.as_str() {
        "all" => factory!(
            "All",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(all::All::new(constraints, b.common()?)?))
            }
        ),
        "atleastoneof" => factory!(
            "AtLeastOneOf",
            [
                "constraints",
                "groups",
                "payload",
                "message",
                "messageCollection",
                "includeInternalMessages"
            ],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                let options = at_least_one_of::AtLeastOneOfOptions {
                    common: b.common()?,
                    message: b.string("message")?,
                    message_collection: b.string("messageCollection")?,
                    include_internal_messages: b.bool("includeInternalMessages")?,
                };
                Ok(shared(at_least_one_of::AtLeastOneOf::new(
                    constraints,
                    options,
                )?))
            }
        ),
        "callback" => factory!(
            "Callback",
            ["callback", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let target = match callable(b, "callback")? {
                    None => CallbackTarget::None,
                    Some((None, name)) => CallbackTarget::Method(name),
                    Some((Some(target), method)) => CallbackTarget::Array(target, method),
                };
                Ok(shared(callback::Callback::new(target, b.common()?)))
            }
        ),
        "choice" => factory!(
            "Choice",
            [
                "options",
                "choices",
                "callback",
                "multiple",
                "strict",
                "min",
                "max",
                "message",
                "multipleMessage",
                "minMessage",
                "maxMessage",
                "groups",
                "payload",
                "match"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("array|string|null")?;
                let choices = b.array("choices")?;
                let callback = match callable(b, "callback")? {
                    None => ChoiceCallback::None,
                    Some((None, name)) => ChoiceCallback::Name(name),
                    Some((Some(target), method)) => ChoiceCallback::Array(target, method),
                };
                Ok(shared(choice::Choice::new(choice::ChoiceOptions {
                    choices,
                    callback,
                    multiple: b.bool("multiple")?,
                    strict: b.bool("strict")?,
                    min: b.int("min")?,
                    max: b.int("max")?,
                    message: b.string("message")?,
                    multiple_message: b.string("multipleMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    common: b.common()?,
                    r#match: b.bool("match")?,
                })))
            }
        ),
        "collection" => factory!(
            "Collection",
            [
                "fields",
                "groups",
                "payload",
                "allowExtraFields",
                "allowMissingFields",
                "extraFieldsMessage",
                "missingFieldsMessage"
            ],
            0,
            |b: &mut Bound| {
                let fields = b.array("fields")?.map(|fields| {
                    fields
                        .iter()
                        .map(|(key, value)| {
                            let field = match value {
                                Value::Null => Field::Null,
                                Value::Array(_) => {
                                    Field::List(super::arguments::nested(value.clone()))
                                }
                                other => Field::One(super::arguments::nested_one(other.clone())),
                            };
                            (key.clone(), field)
                        })
                        .collect()
                });
                let common = b.common()?;
                Ok(shared(collection::Collection::new(
                    fields,
                    collection::CollectionOptions {
                        allow_extra_fields: b.bool("allowExtraFields")?,
                        allow_missing_fields: b.bool("allowMissingFields")?,
                        extra_fields_message: b.string("extraFieldsMessage")?,
                        missing_fields_message: b.string("missingFieldsMessage")?,
                        common,
                    },
                )?))
            }
        ),
        "email" => factory!(
            "Email",
            [
                "options",
                "message",
                "mode",
                "normalizer",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(email::Email::new(email::EmailOptions {
                    message: b.string("message")?,
                    mode: b.string("mode")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                })?))
            }
        ),
        "expression" => factory!(
            "Expression",
            [
                "expression",
                "message",
                "values",
                "groups",
                "payload",
                "options",
                "negate"
            ],
            1,
            |b: &mut Bound| {
                let expression = b.php_string("expression")?.map(ExpressionSource::String);
                let message = b.string("message")?;
                let values = b.array("values")?;
                let common = b.common()?;
                b.no_options("?array")?;
                Ok(shared(expression::Expression::new(
                    expression::ExpressionOptions {
                        expression,
                        message,
                        values,
                        negate: b.bool("negate")?,
                        common,
                    },
                )?))
            }
        ),
        "istrue" => factory!(
            "IsTrue",
            ["options", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                Ok(shared(is_true::IsTrue::new(
                    message.as_deref(),
                    b.common()?,
                )))
            }
        ),
        "length" => factory!(
            "Length",
            [
                "exactly",
                "min",
                "max",
                "charset",
                "normalizer",
                "countUnit",
                "exactMessage",
                "minMessage",
                "maxMessage",
                "charsetMessage",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                let exactly = b.int("exactly")?;
                let min = b.int("min")?;
                let max = b.int("max")?;
                let charset = b.string("charset")?;
                let normalizer = b.normalizer()?;
                let count_unit = b
                    .string("countUnit")?
                    .map(|unit| CountUnit::from_name(&unit))
                    .transpose()?;
                Ok(shared(length::Length::new(length::LengthOptions {
                    exactly,
                    min,
                    max,
                    charset,
                    normalizer,
                    count_unit,
                    exact_message: b.string("exactMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    charset_message: b.string("charsetMessage")?,
                    common: b.common()?,
                })?))
            }
        ),
        "notblank" => factory!(
            "NotBlank",
            [
                "options",
                "message",
                "allowNull",
                "normalizer",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(not_blank::NotBlank::new(
                    not_blank::NotBlankOptions {
                        message: b.string("message")?,
                        allow_null: b.bool("allowNull")?,
                        normalizer: b.normalizer()?,
                        common: b.common()?,
                    },
                )))
            }
        ),
        "notnull" => factory!(
            "NotNull",
            ["options", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                Ok(shared(not_null::NotNull::new(
                    message.as_deref(),
                    b.common()?,
                )))
            }
        ),
        "optional" => factory!(
            "Optional",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(existence::Optional::new(constraints, b.common()?)?))
            }
        ),
        "range" => factory!(
            "Range",
            [
                "options",
                "notInRangeMessage",
                "minMessage",
                "maxMessage",
                "invalidMessage",
                "invalidDateTimeMessage",
                "min",
                "minPropertyPath",
                "max",
                "maxPropertyPath",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(range::Range::new(range::RangeOptions {
                    not_in_range_message: b.string("notInRangeMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    invalid_message: b.string("invalidMessage")?,
                    invalid_date_time_message: b.string("invalidDateTimeMessage")?,
                    min: b.take("min"),
                    min_property_path: b.string("minPropertyPath")?,
                    max: b.take("max"),
                    max_property_path: b.string("maxPropertyPath")?,
                    common: b.common()?,
                })?))
            }
        ),
        "regex" => factory!(
            "Regex",
            [
                "pattern",
                "message",
                "htmlPattern",
                "match",
                "normalizer",
                "groups",
                "payload"
            ],
            1,
            |b: &mut Bound| {
                Ok(shared(regex::Regex::new(regex::RegexOptions {
                    pattern: b.string("pattern")?,
                    message: b.string("message")?,
                    html_pattern: b.string("htmlPattern")?,
                    r#match: b.bool("match")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                })?))
            }
        ),
        "required" => factory!(
            "Required",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(existence::Required::new(constraints, b.common()?)?))
            }
        ),
        "sequentially" => factory!(
            "Sequentially",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(sequentially::Sequentially::new(
                    constraints,
                    b.common()?,
                )?))
            }
        ),
        "type" => factory!(
            "Type",
            ["type", "message", "groups", "payload"],
            1,
            |b: &mut Bound| {
                let ty = names(&b.take("type"));
                let message = b.string("message")?;
                Ok(shared(type_constraint::Type::new(
                    ty,
                    message,
                    b.common()?,
                )?))
            }
        ),
        "valid" => factory!(
            "Valid",
            ["options", "groups", "payload", "traverse"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let common = b.common()?;
                Ok(shared(valid::Valid::new(common, b.bool("traverse")?)))
            }
        ),
        _ => return None,
    })
}
