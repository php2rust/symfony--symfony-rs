//! The fixture classes of upstream's tests that the tests use as Rust
//! code: the transformers of `Tests/Fixtures/Transformer`, the
//! `ServiceContainer` and `Tests/Fixtures/Mapping`'s
//! `SyntheticPropertyMetadataLoader`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_json_streamer::mapping::{
    Context, Metadata, PropertyMetadata, PropertyMetadataLoaderInterface, ValueTransformerRef,
};
use php2rs_rustfony_json_streamer::php::Closure;
use php2rs_rustfony_json_streamer::transformer::{
    PropertyValueTransformerInterface, ValueObjectTransformerInterface,
};
use php2rs_rustfony_json_streamer::transformers::{Transformer, TransformerMap};
use php2rs_rustfony_json_streamer::{Error, Result};
use symfony_type_info::Type;

use crate::declared::{self, fixture};

/// `Tests\Fixtures\Transformer\$name::class`.
pub fn transformer_class(name: &str) -> String {
    fixture(&format!("Transformer\\{name}"))
}

fn option_int(options: &PhpArray, name: &str) -> i64 {
    options
        .get(&Key::from(name))
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
}

/// `BooleanToStringValueTransformer`.
pub struct BooleanToStringValueTransformer;

impl PropertyValueTransformerInterface for BooleanToStringValueTransformer {
    fn transform(&self, value: &Value, _options: &PhpArray) -> Result<Value> {
        Ok(Value::string(if value.is_truthy() {
            "true"
        } else {
            "false"
        }))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

/// `StringToBooleanValueTransformer`.
pub struct StringToBooleanValueTransformer;

impl PropertyValueTransformerInterface for StringToBooleanValueTransformer {
    fn transform(&self, value: &Value, _options: &PhpArray) -> Result<Value> {
        Ok(Value::Bool(
            matches!(value, Value::String(s) if s.as_bytes() == b"true"),
        ))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

/// `DoubleIntAndCastToStringValueTransformer`: `(string) (2 *
/// $options['scale'] * $value)`.
pub struct DoubleIntAndCastToStringValueTransformer;

impl PropertyValueTransformerInterface for DoubleIntAndCastToStringValueTransformer {
    fn transform(&self, value: &Value, options: &PhpArray) -> Result<Value> {
        let product = 2
            * option_int(options, "scale")
            * php2rs_compatibility_tools::value::ops::to_int(value);
        Ok(Value::string(product.to_string()))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

/// `DivideStringAndCastToIntValueTransformer`: `(int) (((int) $value) /
/// (2 * $options['scale']))`.
pub struct DivideStringAndCastToIntValueTransformer;

impl PropertyValueTransformerInterface for DivideStringAndCastToIntValueTransformer {
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "PHP's int division gives a float, cast back to int"
    )]
    fn transform(&self, value: &Value, options: &PhpArray) -> Result<Value> {
        let divisor = 2 * option_int(options, "scale");
        if divisor == 0 {
            return Err(Error::php(Thrown::new(
                "DivisionByZeroError",
                "Division by zero",
                0,
            )));
        }
        let quotient =
            php2rs_compatibility_tools::value::ops::to_int(value) as f64 / divisor as f64;
        Ok(Value::Int(quotient as i64))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

/// `HeightValueObjectTransformer`.
pub struct HeightValueObjectTransformer;

impl ValueObjectTransformerInterface for HeightValueObjectTransformer {
    fn transform(&self, object: &Value, _options: &PhpArray) -> Result<Value> {
        let Value::Object(object) = object else {
            return Ok(Value::Null);
        };
        let text = |name| {
            declared::get(object, name)
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        };
        Ok(Value::string(format!("{} {}", text("value"), text("unit"))))
    }

    fn reverse_transform(&self, scalar: &Value, _options: &PhpArray) -> Result<Value> {
        let text = scalar
            .to_php_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let arguments: Vec<Value> = text.split(' ').map(Value::string).collect();
        declared::try_new(&fixture("ValueObject\\Height"), &arguments)
            .map(Value::Object)
            .map_err(Error::php)
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Tests\\Fixtures\\ValueObject\\Height"
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Tests\\Fixtures\\Transformer\\HeightValueObjectTransformer"
    }
}

/// `UnsupportedStreamValueTypeObjectTransformer`.
pub struct UnsupportedStreamValueTypeObjectTransformer;

impl ValueObjectTransformerInterface for UnsupportedStreamValueTypeObjectTransformer {
    fn transform(&self, _object: &Value, _options: &PhpArray) -> Result<Value> {
        Err(Error::php(Thrown::new(
            "BadMethodCallException",
            "Not implemented.",
            0,
        )))
    }

    fn reverse_transform(&self, _scalar: &Value, _options: &PhpArray) -> Result<Value> {
        Err(Error::php(Thrown::new(
            "BadMethodCallException",
            "Not implemented.",
            0,
        )))
    }

    fn stream_value_type(&self) -> Type {
        Type::mixed()
    }

    fn value_object_class_name(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Tests\\Fixtures\\Model\\DummyWithValueObjectAndUnion"
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Tests\\Fixtures\\Transformer\\UnsupportedStreamValueTypeObjectTransformer"
    }
}

/// A property value transformer service.
pub fn property(transformer: impl PropertyValueTransformerInterface + 'static) -> Transformer {
    Transformer::Property(Arc::new(transformer))
}

/// A value object transformer service.
pub fn value_object(transformer: impl ValueObjectTransformerInterface + 'static) -> Transformer {
    Transformer::ValueObject(Arc::new(transformer))
}

/// `new ServiceContainer([$id => $service, ...])`.
pub fn service_container(services: Vec<(String, Transformer)>) -> Arc<TransformerMap> {
    Arc::new(TransformerMap::new(services))
}

/// `SyntheticPropertyMetadataLoader`: one synthetic property, `true`,
/// made by `self::true(...)`.
pub struct SyntheticPropertyMetadataLoader;

impl PropertyMetadataLoaderInterface for SyntheticPropertyMetadataLoader {
    fn load(&self, _class_name: &str, _options: &PhpArray, _context: &Context) -> Result<Metadata> {
        declared::declare();
        let mut callable = PhpArray::new();
        callable
            .push(Value::string(fixture(
                "Mapping\\SyntheticPropertyMetadataLoader",
            )))
            .ok();
        callable.push(Value::string("true")).ok();
        let closure = Closure::from_callable(&Value::Array(callable)).ok_or_else(|| {
            Error::runtime("SyntheticPropertyMetadataLoader::true is not callable")
        })?;
        let mut metadata = Metadata::default();
        metadata.set(
            "synthetic",
            PropertyMetadata::create_synthetic(
                Type::true_type(),
                vec![ValueTransformerRef::Closure(closure)],
            ),
        );
        Ok(metadata)
    }
}
