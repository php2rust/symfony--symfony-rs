//! Port of Symfony\Bridge\Twig\Extension\SerializerExtension.php and
//! SerializerRuntime.php: the `normalize` and `serialize` filters, on the
//! runtime that holds the serializer.
//!
//! The runtime comes from the environment's runtime loaders, under
//! [`SerializerRuntime::CLASS`]. What the serializer throws is the
//! template's exception, of its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/SerializerExtension.php Extension/SerializerRuntime.php

pub mod definition;

use std::any::Any;
use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_serializer::Component;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{TwigCallable, named_functions};

use crate::php;

/// `Symfony\Bridge\Twig\Extension\SerializerExtension`.
#[derive(Debug, Default)]
pub struct SerializerExtension;

const NORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface";
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";

impl SerializerExtension {
    /// `Symfony\Bridge\Twig\Extension\SerializerExtension`.
    pub const CLASS: &str = definition::CLASS;
}

impl Extension for SerializerExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::serializer_extension",
            crate::extension::serializer_extension,
            [normalize, serialize]
        )
    }

    fn filters(&self) -> Vec<TwigCallable> {
        definition::filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `Symfony\Bridge\Twig\Extension\SerializerRuntime`.
pub struct SerializerRuntime {
    serializer: Component,
}

impl fmt::Debug for SerializerRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SerializerRuntime").finish_non_exhaustive()
    }
}

impl SerializerRuntime {
    /// `Symfony\Bridge\Twig\Extension\SerializerRuntime`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime";

    /// `new SerializerRuntime($serializer)`: `None` when the component is
    /// neither a `SerializerInterface` nor a `NormalizerInterface`.
    #[must_use]
    pub fn new(serializer: Component) -> Option<Self> {
        if serializer.as_serializer().is_none() && serializer.as_normalizer().is_none() {
            return None;
        }
        Some(Self { serializer })
    }

    /// `normalize($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when the serializer is no `NormalizerInterface`,
    /// and what it throws, as the template's exception.
    pub fn normalize(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &PhpArray,
    ) -> Result<Value, Error> {
        let Some(normalizer) = self.serializer.as_normalizer() else {
            return Err(self.requires("normalize", NORMALIZER_INTERFACE));
        };
        normalizer
            .normalize(data, format, context)
            .map_err(|e| Error::exception(e.class_name(), e.get_message().as_bytes()))
    }

    fn requires(&self, filter: &str, interface: &str) -> Error {
        Error::logic(format!(
            "The \"{filter}\" filter requires a serializer implementing \"{interface}\", but \"{}\" does not.",
            self.serializer.debug_type()
        ))
    }

    /// `serialize($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when the serializer is no `SerializerInterface`,
    /// and what it throws, as the template's exception.
    pub fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, Error> {
        let Some(serializer) = self.serializer.as_serializer() else {
            return Err(self.requires("serialize", SERIALIZER_INTERFACE));
        };
        serializer
            .serialize(data, format, context)
            .map_err(|e| Error::exception(e.class_name(), e.get_message().as_bytes()))
    }
}

/// `normalize`: `normalize()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn normalize(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime::normalize";
    let runtime = call
        .env
        .runtime_of::<SerializerRuntime>(SerializerRuntime::CLASS)?;
    let data = arguments.first().cloned().unwrap_or_default();
    let format = match arguments.get(1) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::string(value, METHOD, 2, "format")?),
    };
    let context = match arguments.get(2) {
        None => PhpArray::new(),
        Some(value) => php::array(value, METHOD, 3, "context")?,
    };
    runtime.normalize(
        &data,
        format.as_ref().map(PhpString::to_string_lossy).as_deref(),
        &context,
    )
}

/// `serialize`: `serialize()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn serialize(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime::serialize";
    let runtime = call
        .env
        .runtime_of::<SerializerRuntime>(SerializerRuntime::CLASS)?;
    let data = arguments.first().cloned().unwrap_or_default();
    let format = match arguments.get(1) {
        None => PhpString::from("json"),
        Some(value) => php::string(value, METHOD, 2, "format")?,
    };
    let context = match arguments.get(2) {
        None => PhpArray::new(),
        Some(value) => php::array(value, METHOD, 3, "context")?,
    };
    Ok(Value::String(runtime.serialize(
        &data,
        &format.to_string_lossy(),
        &context,
    )?))
}
