//! Port of Symfony\Bridge\Twig\Extension\TranslationExtension.php: the
//! `trans` filter, the `t()` function, the `trans` and
//! `trans_default_domain` tags and the node visitors (their compile-time
//! part is [`definition`]); [`trans_node`] is what a compiled `trans` tag
//! calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/TranslationExtension.php

pub mod definition;

use std::any::Any;
use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Extension trait shares token parsers (Rc)"
)]
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use definition::{CREATE_TRANSLATABLE, TRANS, TranslationNodeVisitor};
use php_value::{PhpArray, PhpString, Value};
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface, TranslatorTrait};
use twig::compiler::Compiler;
use twig::error::Error;
use twig::extension::Extension;
use twig::node_visitor::NodeVisitor;
use twig::runtime::{Call, R};
use twig::token_parser::TokenParser;
use twig::{Environment, Node, TwigCallable};

use crate::php;

const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// `TranslationExtension`.
pub struct TranslationExtension {
    translator: OnceLock<Arc<dyn TranslatorInterface>>,
    translation_node_visitor: TranslationNodeVisitor,
}

impl fmt::Debug for TranslationExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TranslationExtension")
            .finish_non_exhaustive()
    }
}

impl TranslationExtension {
    /// `Symfony\Bridge\Twig\Extension\TranslationExtension`.
    pub const CLASS: &str = definition::CLASS;

    /// `new TranslationExtension($translator)`.
    #[must_use]
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        let cell = OnceLock::new();
        if let Some(translator) = translator {
            let _ = cell.set(translator);
        }
        Self {
            translator: cell,
            translation_node_visitor: TranslationNodeVisitor::default(),
        }
    }

    /// `getTranslationNodeVisitor()`: the visitor the extractor enables
    /// (shared with the parsers of the environment).
    #[must_use]
    pub fn get_translation_node_visitor(&self) -> &TranslationNodeVisitor {
        &self.translation_node_visitor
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
        let message_object = TranslatableMessage::of(message);
        let translatable: Option<Arc<dyn TranslatableInterface>> = match &message_object {
            Some(message) => Some(Arc::clone(message) as Arc<dyn TranslatableInterface>),
            None => TranslatableObject::of(message),
        };
        if let Some(translatable) = translatable {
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
            if message_object.is_some_and(|message| message.get_message().is_empty()) {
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
        definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        definition::filters()
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        definition::token_parsers()
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        definition::node_visitors(&self.translation_node_visitor)
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        definition::compile_statement(compiler, node)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

fn with_extension<T>(
    env: &Environment,
    f: impl FnOnce(&TranslationExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension = env.extension(TranslationExtension::CLASS)?;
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
    with_extension(call.env, |extension| {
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
    with_extension(call.env, |extension| {
        Ok(extension
            .create_translatable(message, parameters, domain.as_deref())
            .value())
    })
}

/// `array_merge($defaults, $vars)`: a string key of `$vars` replaces the
/// same key; integer keys are renumbered.
fn array_merge(defaults: &Value, vars: &Value) -> Result<PhpArray, Error> {
    let mut merged = PhpArray::new();
    for (position, array) in [(1, defaults), (2, vars)] {
        let Value::Array(array) = array else {
            return Err(Error::exception(
                "TypeError",
                format!(
                    "array_merge(): Argument #{position} must be of type array, {} given",
                    array.debug_type()
                ),
            ));
        };
        for (key, value) in array.iter() {
            match key {
                php_value::Key::Int(_) => {
                    let _ = merged.push(value.clone());
                }
                php_value::Key::Str(_) => merged.insert(key.clone(), value.clone()),
            }
        }
    }
    Ok(merged)
}

/// What a `trans` tag compiles to (`TransNode::compile()`): `yield
/// $this->env->getExtension(TranslationExtension::class)->trans($message,
/// array_merge($defaults, $vars), $domain, $locale, $count)`, written to
/// `out`.
///
/// # Errors
///
/// `array_merge()`'s `TypeError`, `trans()`'s argument `TypeError`s and
/// what the translator throws.
#[expect(
    clippy::too_many_arguments,
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call: TransNode's arguments"
)]
pub fn trans_node(
    env: &Environment,
    out: &mut Vec<u8>,
    message: Value,
    defaults: Value,
    vars: Option<Value>,
    domain: Value,
    locale: Value,
    count: Value,
) -> Result<(), Error> {
    let arguments = match &vars {
        Some(vars) => Value::Array(array_merge(&defaults, vars)?),
        None => defaults,
    };
    let domain = nullable_string(Some(&domain), TRANS, 3, "domain")?;
    let locale = nullable_string(Some(&locale), TRANS, 4, "locale")?;
    let count = match count {
        Value::Null => None,
        value => Some(php::int(&value, TRANS, 5, "count")?),
    };
    let translated = with_extension(env, |extension| {
        extension.trans(
            &message,
            &arguments,
            domain.as_deref(),
            locale.as_deref(),
            count,
        )
    })?;
    out.extend_from_slice(translated.as_bytes());
    Ok(())
}
