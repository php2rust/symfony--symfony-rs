//! Port of Symfony\Bridge\Twig\Extension\SerializerExtension.php and
//! SerializerRuntime.php: the `serialize` filter, on the runtime that
//! holds the serializer.
//!
//! The runtime comes from the environment's runtime loaders, under
//! [`SerializerRuntime::CLASS`]. What the serializer throws is the
//! template's exception, of its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/SerializerExtension.php Extension/SerializerRuntime.php

use std::any::Any;
use std::fmt;

use php_value::{PhpArray, PhpString, Value};
use symfony_serializer::Component;
use twig::TwigCallable;
use twig::error::Error;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;

use crate::php;

/// `Symfony\Bridge\Twig\Extension\SerializerExtension`.
#[derive(Debug, Default)]
pub struct SerializerExtension;

const SERIALIZE: &str = "[Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime, serialize]";

impl SerializerExtension {
    /// `Symfony\Bridge\Twig\Extension\SerializerExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerExtension";
}

impl Extension for SerializerExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::filter("serialize", Some(SERIALIZE)).rust(
            "::symfony_twig_bridge::extension::serializer_extension::serialize",
            vec![
                Parameter::required("data"),
                Parameter::with_default("format", twig::node::Attr::Str(b"json".to_vec())),
                Parameter::array_default("context"),
            ],
        )]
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

    /// `new SerializerRuntime($serializer)`: `None` when the component
    /// is not a `SerializerInterface`.
    #[must_use]
    pub fn new(serializer: Component) -> Option<Self> {
        serializer.as_serializer()?;
        Some(Self { serializer })
    }

    /// `serialize($data, $format, $context)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws, as the template's exception.
    pub fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &PhpArray,
    ) -> Result<PhpString, Error> {
        let Some(serializer) = self.serializer.as_serializer() else {
            return Err(Error::exception(
                "Error",
                "Call to undefined method SerializerInterface::serialize()",
            ));
        };
        serializer
            .serialize(data, format, context)
            .map_err(|e| Error::exception(e.class_name(), e.get_message().as_bytes()))
    }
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
