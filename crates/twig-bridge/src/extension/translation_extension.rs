//! Port of Symfony\Bridge\Twig\Extension\TranslationExtension.php: the
//! `trans` and `trans_html` filters, the `t()` function, the `trans` and
//! `trans_default_domain` tags and the node visitors (their compile-time
//! part is [`definition`]); [`trans_node`] is what a compiled `trans` tag
//! calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/TranslationExtension.php

pub mod definition;
mod interpreted;

use std::any::Any;
use std::fmt;
#[expect(
    clippy::disallowed_types,
    reason = "twig's Extension trait shares token parsers (Rc)"
)]
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use definition::{
    CREATE_TRANSLATABLE, TRANS, TRANS_HTML, TransDefaultDomainRegistry, TranslationNodeVisitor,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_translation::html_translator::HtmlTranslator;
use symfony_translation::translatable_message::TranslatableMessage;
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface, TranslatorTrait};
use twig::compiler::Compiler;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::interpreter::{Interpreter, Statement};
use twig::markup::Markup;
use twig::node_visitor::NodeVisitor;
use twig::runtime::{Call, R, to_php_string};
use twig::token_parser::TokenParser;
use twig::{Environment, Node, TwigCallable, named_functions};

use crate::php;

const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

const TRANSLATABLE_MESSAGE: &str = "Symfony\\Component\\Translation\\TranslatableMessage";

/// `self::$placeholderPrefix`: a secret drawn once per process.
static PLACEHOLDER_PREFIX: OnceLock<String> = OnceLock::new();

/// `self::$placeholderCount`.
static PLACEHOLDER_COUNT: AtomicU32 = AtomicU32::new(0);

/// `TranslationExtension`.
pub struct TranslationExtension {
    translator: OnceLock<Arc<dyn TranslatorInterface>>,
    translation_node_visitor: TranslationNodeVisitor,
    html_translator: OnceLock<Arc<HtmlTranslator>>,
    trans_default_domain_registry: TransDefaultDomainRegistry,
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
            html_translator: OnceLock::new(),
            trans_default_domain_registry: TransDefaultDomainRegistry::default(),
        }
    }

    /// The constructor's `$htmlTranslator`, for the `trans_html` filter.
    #[must_use]
    pub fn with_html_translator(self, html_translator: Arc<HtmlTranslator>) -> Self {
        Self {
            html_translator: OnceLock::from(html_translator),
            ..self
        }
    }

    /// The constructor's `$transDefaultDomainRegistry`.
    #[must_use]
    pub fn with_trans_default_domain_registry(self, registry: TransDefaultDomainRegistry) -> Self {
        Self {
            trans_default_domain_registry: registry,
            ..self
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
        self.shared_translator().as_ref()
    }

    fn shared_translator(&self) -> &Arc<dyn TranslatorInterface> {
        self.translator
            .get_or_init(|| Arc::new(TranslatorTrait::new()))
    }

    /// `getHtmlTranslator($charset)`: the HTML translator given, else one
    /// of the translator, with the charset of its first use.
    fn get_html_translator(&self, charset: &str) -> &HtmlTranslator {
        self.html_translator.get_or_init(|| {
            Arc::new(
                HtmlTranslator::with_translator(Arc::clone(self.shared_translator()))
                    .with_charset(charset),
            )
        })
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

    /// `transHtml($charset, $message, $tags, $arguments, $domain, $locale,
    /// $count)`: a translated message whose `<name>` tags are the HTML
    /// elements of `$tags`, all the rest being escaped.
    ///
    /// # Errors
    ///
    /// Upstream's `TypeError`s for the arguments, its `LogicException` for
    /// tags of a translatable that is no `TranslatableMessage`, and what the
    /// HTML translator throws.
    #[expect(clippy::too_many_arguments, reason = "upstream's parameters")]
    pub fn trans_html(
        &self,
        charset: &str,
        message: &Value,
        tags: &PhpArray,
        arguments: &Value,
        domain: Option<&str>,
        locale: Option<&str>,
        count: Option<i64>,
    ) -> Result<PhpString, Error> {
        let message_object = TranslatableMessage::of(message);
        let other_translatable = if message_object.is_none() {
            TranslatableObject::of(message)
        } else {
            None
        };
        let mut locale = locale.map(str::to_owned);
        let mut domain = domain.map(str::to_owned);
        if message_object.is_some() || other_translatable.is_some() {
            match arguments {
                Value::String(argument) => {
                    locale.get_or_insert_with(|| argument.to_string_lossy().into_owned());
                }
                Value::Array(arguments) if arguments.is_empty() => {}
                other => {
                    return Err(Error::exception(
                        "TypeError",
                        format!(
                            "The arguments of the \"trans_html\" filter must be a locale passed as a string when the message is a \"{TRANSLATABLE_INTERFACE}\", \"{}\" given.",
                            other.debug_type()
                        ),
                    ));
                }
            }
        }
        if let Some(translatable) = other_translatable {
            if !tags.is_empty() {
                return Err(Error::logic(format!(
                    "The \"trans_html\" filter cannot render the tags of a \"{}\": only strings and \"{TRANSLATABLE_MESSAGE}\" messages are supported.",
                    message.debug_type()
                )));
            }
            let translated = translatable.trans(self.get_translator(), locale.as_deref())?;
            return Ok(PhpString::new(
                HtmlTranslator::with_translator(Arc::clone(self.shared_translator()))
                    .with_charset(charset)
                    .escape(translated.as_bytes(), true)?,
            ));
        }

        let (message, mut arguments) = match (message_object, arguments) {
            (Some(message), _) => {
                domain = message.get_domain().map(ToOwned::to_owned);
                (
                    message.get_message().clone(),
                    message.get_parameters().clone(),
                )
            }
            (None, Value::Array(arguments)) => (
                match message {
                    Value::Null => PhpString::from(""),
                    other => php::string(other, TRANS_HTML, 2, "message")?,
                },
                arguments.clone(),
            ),
            (None, arguments) => {
                return Err(Error::exception(
                    "TypeError",
                    format!(
                        "Unless the message is a \"{TRANSLATABLE_INTERFACE}\", the arguments of the \"trans_html\" filter must be an array of parameters, \"{}\" given.",
                        arguments.debug_type()
                    ),
                ));
            }
        };
        if message.is_empty() {
            return Ok(message);
        }
        if let Some(count) = count {
            arguments.insert("%count%", Value::Int(count));
        }

        let mut placeholders = Vec::new();
        for (key, value) in arguments.clone().iter() {
            if Markup::is(value) {
                let placeholder = placeholder()?;
                placeholders.push((placeholder.clone(), to_php_string(value)?));
                arguments.insert(key.clone(), Value::from(placeholder.as_str()));
            }
        }

        let translated = self.get_html_translator(charset).trans(
            message.as_bytes(),
            tags,
            &arguments,
            domain.as_deref(),
            locale.as_deref(),
        )?;
        Ok(PhpString::new(replace_placeholders(
            translated.as_bytes(),
            &placeholders,
        )))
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

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::translation_extension",
            crate::extension::translation_extension,
            [trans, trans_html, t]
        )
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
        definition::token_parsers(&self.trans_default_domain_registry)
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        definition::node_visitors(
            &self.translation_node_visitor,
            &self.trans_default_domain_registry,
        )
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        definition::compile_statement(compiler, node)
    }

    fn interpret_statement(
        &self,
        interpreter: &mut Interpreter<'_>,
        node: &Node,
    ) -> Result<Statement, Error> {
        interpreted::statement(interpreter, node)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// A placeholder of a `Markup` parameter: private-use characters only, so
/// that translators rewriting ASCII (e.g. pseudo-localization) leave it
/// intact. A secret prefix drawn once per process, so that other parameters
/// cannot forge it, then a counter, so that each one is unique.
fn placeholder() -> Result<String, Error> {
    let prefix = if let Some(prefix) = PLACEHOLDER_PREFIX.get() {
        prefix
    } else {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|_| {
            Error::exception("Random\\RandomException", "Cannot open source device")
        })?;
        PLACEHOLDER_PREFIX.get_or_init(|| {
            bytes
                .iter()
                .filter_map(|&byte| char::from_u32(0xe100 + u32::from(byte)))
                .collect()
        })
    };
    let count = PLACEHOLDER_COUNT
        .fetch_add(1, Ordering::Relaxed)
        .wrapping_add(1);
    let mut placeholder = prefix.clone();
    placeholder.extend(char::from_u32(0xf_0000 | (count & 0x7fff)));
    placeholder.extend(char::from_u32(0xf_0000 | ((count >> 15) & 0x7fff)));
    Ok(placeholder)
}

/// `strtr($subject, $placeholders)`.
fn replace_placeholders(subject: &[u8], placeholders: &[(String, PhpString)]) -> Vec<u8> {
    if placeholders.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(&byte) = rest.first() {
        if let Some((placeholder, value)) = placeholders
            .iter()
            .find(|(placeholder, _)| rest.starts_with(placeholder.as_bytes()))
        {
            out.extend_from_slice(value.as_bytes());
            rest = &rest[placeholder.len()..];
        } else {
            out.push(byte);
            rest = &rest[1..];
        }
    }
    out
}

fn with_extension<T>(
    env: &Environment,
    f: impl FnOnce(&TranslationExtension) -> Result<T, Error>,
) -> Result<T, Error> {
    let extension =
        crate::service::extension_of::<TranslationExtension>(env, TranslationExtension::CLASS)?;
    let extension = &*extension;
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

/// The `trans_html` filter.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn trans_html(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let message = arguments.first().cloned().unwrap_or_default();
    let tags = php::array(
        arguments.get(1).unwrap_or(&Value::Null),
        TRANS_HTML,
        3,
        "tags",
    )?;
    let parameters = arguments
        .get(2)
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()));
    let domain = nullable_string(arguments.get(3), TRANS_HTML, 5, "domain")?;
    let locale = nullable_string(arguments.get(4), TRANS_HTML, 6, "locale")?;
    let count = match arguments.get(5) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::int(value, TRANS_HTML, 7, "count")?),
    };
    let charset = call.charset();
    with_extension(call.env, |extension| {
        extension
            .trans_html(
                &String::from_utf8_lossy(charset.as_ref()),
                &message,
                &tags,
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
                php2rs_compatibility_tools::value::Key::Int(_) => {
                    let _ = merged.push(value.clone());
                }
                php2rs_compatibility_tools::value::Key::Str(_) => {
                    merged.insert(key.clone(), value.clone());
                }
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
