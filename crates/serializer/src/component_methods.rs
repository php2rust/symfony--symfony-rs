//! The methods of a normalizer, an encoder or a serializer of this port,
//! called by name, as the PHP-style code of an application calls them.
//!
//! Upstream: symfony/serializer SerializerInterface.php Normalizer/NormalizerInterface.php Normalizer/DenormalizerInterface.php Encoder/EncoderInterface.php Encoder/DecoderInterface.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use crate::{Context, Result, SerializerComponent};

/// The arguments of a call.
struct Arguments<'a>(&'a [Value]);

impl Arguments<'_> {
    fn value(&self, index: usize) -> Value {
        self.0.get(index).cloned().unwrap_or_default()
    }

    /// A `?string` argument.
    fn optional(&self, index: usize) -> Option<String> {
        let value = self.0.get(index).filter(|value| !value.is_null())?;
        value
            .to_php_string()
            .map(|text| text.to_string_lossy().into_owned())
    }

    /// A `string` argument.
    fn string(&self, index: usize) -> String {
        self.optional(index).unwrap_or_default()
    }

    /// The `array $context = []` argument.
    fn context(&self, index: usize) -> Context {
        let value = self.0.get(index).and_then(Value::as_array);
        value.cloned().unwrap_or_default()
    }
}

/// The methods that `component` has.
pub(crate) fn names(component: &dyn SerializerComponent) -> Vec<&'static str> {
    let normalizer = component.as_normalizer().is_some();
    let denormalizer = component.as_denormalizer().is_some();
    [
        (
            component.as_serializer().is_some(),
            &["serialize", "deserialize"] as &[_],
        ),
        (normalizer, &["normalize", "supportsNormalization"]),
        (denormalizer, &["denormalize", "supportsDenormalization"]),
        (normalizer || denormalizer, &["getSupportedTypes"]),
        (
            component.as_encoder().is_some(),
            &["encode", "supportsEncoding"],
        ),
        (
            component.as_decoder().is_some(),
            &["decode", "supportsDecoding"],
        ),
        (
            component.as_serializer_aware().is_some(),
            &["setSerializer"],
        ),
        (
            component.as_normalizer_aware().is_some(),
            &["setNormalizer"],
        ),
        (
            component.as_denormalizer_aware().is_some(),
            &["setDenormalizer"],
        ),
        (component.as_shutdown().is_some(), &["shutdown"]),
        (component.as_resettable().is_some(), &["reset"]),
    ]
    .into_iter()
    .filter(|(has, _)| *has)
    .flat_map(|(_, names)| names.iter().copied())
    .collect()
}

/// `$component->$name(...$arguments)`, `None` for a method that it does not
/// have.
pub(crate) fn call(
    component: &dyn SerializerComponent,
    name: &str,
    arguments: &[Value],
) -> Option<std::result::Result<Value, Thrown>> {
    let given = Arguments(arguments);
    let result = match name.to_ascii_lowercase().as_str() {
        "serialize" => component
            .as_serializer()?
            .serialize(&given.value(0), &given.string(1), &given.context(2))
            .map(Value::String),
        "deserialize" => component.as_serializer()?.deserialize(
            &given.value(0),
            &given.string(1),
            &given.string(2),
            &given.context(3),
        ),
        "encode" => component
            .as_encoder()?
            .encode(&given.value(0), &given.string(1), &given.context(2))
            .map(Value::String),
        "supportsencoding" => Ok(component
            .as_encoder()?
            .supports_encoding(&given.string(0), &given.context(1))
            .into()),
        "decode" => {
            let data = given.value(0).to_php_string().unwrap_or_default();
            let (format, context) = (given.string(1), given.context(2));
            component
                .as_decoder()?
                .decode(PhpString::as_bytes(&data), &format, &context)
        }
        "supportsdecoding" => Ok(component
            .as_decoder()?
            .supports_decoding(&given.string(0), &given.context(1))
            .into()),
        name => normalization(component, name, &given)?,
    };
    Some(result.map_err(|error| error.to_thrown()))
}

/// The methods of the normalizers and denormalizers.
fn normalization(
    component: &dyn SerializerComponent,
    name: &str,
    given: &Arguments<'_>,
) -> Option<Result<Value>> {
    Some(match name {
        "normalize" => component.as_normalizer()?.normalize(
            &given.value(0),
            given.optional(1).as_deref(),
            &given.context(2),
        ),
        "supportsnormalization" => component
            .as_normalizer()?
            .supports_normalization(
                &given.value(0),
                given.optional(1).as_deref(),
                &given.context(2),
            )
            .map(Value::from),
        "denormalize" => component.as_denormalizer()?.denormalize(
            given.value(0),
            &given.string(1),
            given.optional(2).as_deref(),
            &given.context(3),
        ),
        "supportsdenormalization" => component
            .as_denormalizer()?
            .supports_denormalization(
                &given.value(0),
                &given.string(1),
                given.optional(2).as_deref(),
                &given.context(3),
            )
            .map(Value::from),
        "getsupportedtypes" => {
            let format = given.optional(0);
            let types = match component.as_normalizer() {
                Some(normalizer) => normalizer.get_supported_types(format.as_deref()),
                None => component
                    .as_denormalizer()?
                    .get_supported_types(format.as_deref()),
            };
            let mut array = PhpArray::new();
            for (ty, cacheable) in types {
                array.insert(ty.as_str(), cacheable.map_or(Value::Null, Value::from));
            }
            Ok(array.into())
        }
        _ => return None,
    })
}
