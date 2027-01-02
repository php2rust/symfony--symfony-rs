//! Port of Symfony\Bridge\Twig\Extension\YamlExtension.php: the
//! `yaml_encode` and `yaml_dump` filters, over the Yaml component's
//! dumper.
//!
//! PHP values have no resources here, so `yaml_dump` never gives
//! `%Resource%`. What the dumper throws is the template's exception, of
//! its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/YamlExtension.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_yaml::{Dumper, Flags};
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::node::Attr;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `Symfony\Bridge\Twig\Extension\YamlExtension`.
#[derive(Debug, Default)]
pub struct YamlExtension;

const ENCODE: &str = "Symfony\\Bridge\\Twig\\Extension\\YamlExtension::encode";
const DUMP: &str = "Symfony\\Bridge\\Twig\\Extension\\YamlExtension::dump";

impl YamlExtension {
    /// `Symfony\Bridge\Twig\Extension\YamlExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\YamlExtension";

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::yaml_extension",
            crate::extension::yaml_extension,
            [yaml_encode, yaml_dump]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(YamlExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &filters(),
            &[
                ("encode", Declaration::Filter("yaml_encode")),
                ("dump", Declaration::Filter("yaml_dump")),
            ],
        )
    }

    /// `encode($input, $inline, $dumpObjects)`.
    ///
    /// # Errors
    ///
    /// What the dumper throws, as the template's exception.
    pub fn encode(input: &Value, inline: i64, dump_objects: i64) -> Result<PhpString, Error> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "PHP's int flags, as bits"
        )]
        let flags = Flags(dump_objects as u32);
        Dumper::new(4)
            .map_err(|e| Error::exception("InvalidArgumentException", e.message.as_bytes()))?
            .dump(input, inline, 0, flags)
            .map_err(|e| Error::exception(e.class(), e.message().as_bytes()))
    }

    /// `dump($value, $inline, $dumpObjects)`: arrays and objects get
    /// their `gettype()` in front.
    ///
    /// # Errors
    ///
    /// What the dumper throws, as the template's exception.
    pub fn dump(value: &Value, inline: i64, dump_objects: i64) -> Result<PhpString, Error> {
        let encoded = Self::encode(value, inline, dump_objects)?;
        let kind: &[u8] = match value {
            Value::Array(_) => b"%array% ",
            Value::Object(_) => b"%object% ",
            _ => return Ok(encoded),
        };
        let mut bytes = kind.to_vec();
        bytes.extend_from_slice(encoded.as_bytes());
        Ok(PhpString::from(bytes))
    }
}

/// `getFilters()`.
fn filters() -> Vec<TwigCallable> {
    let parameters = |first: &str| {
        vec![
            Parameter::required(first),
            Parameter::with_default("inline", Attr::Int(0)),
            Parameter::with_default("dumpObjects", Attr::Int(0)),
        ]
    };
    vec![
        TwigCallable::filter("yaml_encode", Some(ENCODE)).rust(
            "::symfony_twig_bridge::extension::yaml_extension::yaml_encode",
            parameters("input"),
        ),
        TwigCallable::filter("yaml_dump", Some(DUMP)).rust(
            "::symfony_twig_bridge::extension::yaml_extension::yaml_dump",
            parameters("value"),
        ),
    ]
}

impl Extension for YamlExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The filter's value, `$inline` and `$dumpObjects`.
fn arguments(arguments: &[Value], method: &str) -> Result<(Value, i64, i64), Error> {
    let int = |i: usize, name: &str| match arguments.get(i) {
        None => Ok(0),
        Some(value) => php::int(value, method, i + 1, name),
    };
    Ok((
        arguments.first().cloned().unwrap_or_default(),
        int(1, "inline")?,
        int(2, "dumpObjects")?,
    ))
}

/// `yaml_encode`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn yaml_encode(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let (input, inline, dump_objects) = self::arguments(&arguments, ENCODE)?;
    Ok(Value::String(YamlExtension::encode(
        &input,
        inline,
        dump_objects,
    )?))
}

/// `yaml_dump`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn yaml_dump(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let (value, inline, dump_objects) = self::arguments(&arguments, DUMP)?;
    Ok(Value::String(YamlExtension::dump(
        &value,
        inline,
        dump_objects,
    )?))
}
