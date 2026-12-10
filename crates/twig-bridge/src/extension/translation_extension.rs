//! Port of Symfony\Bridge\Twig\Extension\TranslationExtension.php: the
//! `trans` filter and the `t()` function. Its `trans` and
//! `trans_default_domain` tags and node visitors are not ported yet: a
//! template that uses them does not compile.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/TranslationExtension.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, OnceLock};

use php_value::{PhpArray, PhpString, Value};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface, TranslatorTrait};
use twig::TwigCallable;
use twig::error::Error;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;

use crate::php;

const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";
const TRANS: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::trans";
const CREATE_TRANSLATABLE: &str =
    "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::createTranslatable";

/// `TranslationExtension`.
pub struct TranslationExtension {
    translator: OnceLock<Arc<dyn TranslatorInterface>>,
}

impl fmt::Debug for TranslationExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranslationExtension")
            .finish_non_exhaustive()
    }
}

impl TranslationExtension {
    /// `Symfony\Bridge\Twig\Extension\TranslationExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension";

    /// `new TranslationExtension($translator)`.
    #[must_use]
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        let cell = OnceLock::new();
        if let Some(translator) = translator {
            let _ = cell.set(translator);
        }
        Self { translator: cell }
    }

    /// `getTranslator()`: the translator given, else one that uses
    /// `TranslatorTrait`.
    pub fn get_translator(&self) -> &dyn TranslatorInterface {
        self.translator
            .get_or_init(|| Arc::new(TranslatorTrait::new()))
            .as_ref()
    }

    /// `trans($message, $arguments, $domain, $locale, $count)`.
    ///
    /// # Errors
    ///
    /// Upstream's `TypeError`s for the arguments, and what the translator
    /// throws.
    pub fn trans(
        &self,
        message: &Value,
        arguments: &Value,
        domain: Option<&str>,
        locale: Option<&str>,
        count: Option<i64>,
    ) -> Result<PhpString, Error> {
        if let Some(translatable) = TranslatableMessage::of(message) {
            let locale_argument = match arguments {
                Value::String(locale) => Some(locale.to_string_lossy().into_owned()),
                Value::Array(arguments) if arguments.is_empty() => None,
                other => {
                    return Err(Error::exception(
                        "TypeError",
                        format!(
                            "Argument 2 passed to \"{TRANS}()\" must be a locale passed as a string when the message is a \"{TRANSLATABLE_INTERFACE}\", \"{}\" given.",
                            other.debug_type()
                        ),
                    ));
                }
            };
            if translatable.get_message().is_empty() {
                return Ok(PhpString::from(""));
            }
            let locale = locale.map(str::to_owned).or(locale_argument);
            return translatable
                .trans(self.get_translator(), locale.as_deref())
                .map_err(Error::from);
        }

        let Value::Array(arguments) = arguments else {
            return Err(Error::exception(
                "TypeError",
                format!(
                    "Unless the message is a \"{TRANSLATABLE_INTERFACE}\", argument 2 passed to \"{TRANS}()\" must be an array of parameters, \"{}\" given.",
                    arguments.debug_type()
                ),
            ));
        };
        let message = match message {
            Value::Null => PhpString::from(""),
            other => php::string(other, TRANS, 1, "message")?,
        };
        if message.is_empty() {
            return Ok(message);
        }
        let mut arguments = arguments.clone();
        if let Some(count) = count {
            arguments.insert("%count%", Value::Int(count));
        }
        self.get_translator()
            .trans(Some(message.as_bytes()), &arguments, domain, locale)
            .map_err(Error::from)
    }

    /// `createTranslatable($message, $parameters, $domain)`.
    #[must_use]
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn create_translatable(
        &self,
        message: PhpString,
        parameters: PhpArray,
        domain: Option<&str>,
    ) -> TranslatableMessage {
        TranslatableMessage::new(message, parameters, domain)
    }
}

impl Extension for TranslationExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::function("t", Some(CREATE_TRANSLATABLE)).rust(
            "::symfony_twig_bridge::extension::translation_extension::t",
            vec![
                Parameter::required("message"),
                Parameter::array_default("parameters"),
                Parameter::optional_null("domain"),
            ],
        )]
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::filter("trans", Some(TRANS)).rust(
            "::symfony_twig_bridge::extension::translation_extension::trans",
            vec![
                Parameter::required("message"),
                Parameter::array_default("arguments"),
                Parameter::optional_null("domain"),
                Parameter::optional_null("locale"),
                Parameter::optional_null("count"),
            ],
        )]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

fn with_extension<T>(
    call: &Call<'_>,
    f: impl FnOnce(&TranslationExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension = call.env.extension(TranslationExtension::CLASS)?;
    let extension = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<TranslationExtension>())
        .ok_or_else(|| {
            Error::logic(format!(
                "The \"{}\" extension is not this port's.",
                TranslationExtension::CLASS
            ))
        })?;
    f(extension)
}

/// A `?string` parameter.
fn nullable_string(
    value: Option<&Value>,
    method: &str,
    position: usize,
    name: &str,
) -> Result<Option<String>, Error> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => php::string(value, method, position, name)
            .map(|s| Some(s.to_string_lossy().into_owned())),
    }
}

/// The `trans` filter.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn trans(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let message = arguments.first().cloned().unwrap_or_default();
    let parameters = arguments
        .get(1)
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()));
    let domain = nullable_string(arguments.get(2), TRANS, 3, "domain")?;
    let locale = nullable_string(arguments.get(3), TRANS, 4, "locale")?;
    let count = match arguments.get(4) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::int(value, TRANS, 5, "count")?),
    };
    with_extension(call, |extension| {
        extension
            .trans(
                &message,
                &parameters,
                domain.as_deref(),
                locale.as_deref(),
                count,
            )
            .map(Value::String)
    })
}

/// The `t()` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn t(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let message = php::string(
        arguments.first().unwrap_or(&Value::Null),
        CREATE_TRANSLATABLE,
        1,
        "message",
    )?;
    let parameters = match arguments.get(1) {
        None => PhpArray::new(),
        Some(value) => php::array(value, CREATE_TRANSLATABLE, 2, "parameters")?,
    };
    let domain = nullable_string(arguments.get(2), CREATE_TRANSLATABLE, 3, "domain")?;
    with_extension(call, |extension| {
        Ok(extension
            .create_translatable(message, parameters, domain.as_deref())
            .value())
    })
}
