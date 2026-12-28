//! The run-time constructors of the services that `html_sanitizer.php` and
//! the `framework.html_sanitizer` configuration define:
//! `HtmlSanitizerConfig`, whose methods each give a changed copy, and
//! `HtmlSanitizer`.
//!
//! An attribute sanitizer service is an [`AttributeSanitizerObject`]: a
//! program gives its own classes with it.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::{Error, ErrorKind, Result};

use crate::html_sanitizer_config::Names;
use crate::{AttributeSanitizer, HtmlSanitizer, HtmlSanitizerAction, HtmlSanitizerConfig};

/// `HtmlSanitizerConfig::class`.
pub const HTML_SANITIZER_CONFIG: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig";
/// `HtmlSanitizer::class`.
pub const HTML_SANITIZER: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer";
/// `HtmlSanitizerInterface::class`.
pub const HTML_SANITIZER_INTERFACE: &str =
    "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface";
/// `AttributeSanitizerInterface::class`.
pub const ATTRIBUTE_SANITIZER_INTERFACE: &str =
    "Symfony\\Component\\HtmlSanitizer\\Visitor\\AttributeSanitizer\\AttributeSanitizerInterface";

/// An attribute sanitizer service of the class `class`.
#[derive(Clone)]
pub struct AttributeSanitizerObject {
    class: String,
    sanitizer: Arc<dyn AttributeSanitizer>,
}

impl fmt::Debug for AttributeSanitizerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AttributeSanitizerObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl AttributeSanitizerObject {
    /// The sanitizer as a PHP value of `class`.
    pub fn value(class: impl Into<String>, sanitizer: Arc<dyn AttributeSanitizer>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            sanitizer,
        })
    }
}

impl PhpObject for AttributeSanitizerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(ATTRIBUTE_SANITIZER_INTERFACE)
    }
}

/// A `HtmlSanitizerConfig` service.
#[derive(Debug, Clone)]
pub struct HtmlSanitizerConfigObject(pub HtmlSanitizerConfig);

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map_or_default(|array| array.values().map(text).collect())
}

/// `array|string`: `'*'` is every name, another string one name.
fn names(value: &Value) -> Names {
    match value {
        Value::Array(_) => Names::List(texts(value)),
        other => Names::from(text(other).as_str()),
    }
}

fn type_error(method: &str, position: usize, name: &str, expected: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// `HtmlSanitizerAction $action`.
fn action(value: &Value) -> Option<HtmlSanitizerAction> {
    let case = value.as_object()?.downcast_ref::<EnumCase>()?;
    [
        HtmlSanitizerAction::Drop,
        HtmlSanitizerAction::Block,
        HtmlSanitizerAction::Allow,
    ]
    .into_iter()
    .find(|action| case.name().eq_ignore_ascii_case(action.value()))
}

impl HtmlSanitizerConfigObject {
    /// `$this->$name(...$arguments)` for a method that gives a copy.
    fn with(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<HtmlSanitizerConfig, Thrown>> {
        let config = &self.0;
        let argument = |i: usize| arguments.get(i).cloned().unwrap_or_default();
        // `bool $allow = true`
        let flag = || arguments.first().is_none_or(Value::is_truthy);
        let method = || format!("{HTML_SANITIZER_CONFIG}::{name}");
        let list = |i: usize| texts(&argument(i));
        let attribute_sanitizer = || {
            let given = argument(0);
            given
                .as_object()
                .and_then(|object| object.downcast_ref::<AttributeSanitizerObject>())
                .map(|object| Arc::clone(&object.sanitizer))
                .ok_or_else(|| {
                    type_error(
                        &method(),
                        1,
                        "sanitizer",
                        ATTRIBUTE_SANITIZER_INTERFACE,
                        &given,
                    )
                })
        };
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "defaultaction" => match action(&argument(0)) {
                Some(action) => config.default_action(action),
                None => {
                    return Some(Err(type_error(
                        &method(),
                        1,
                        "action",
                        "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerAction",
                        &argument(0),
                    )));
                }
            },
            "allowstaticelements" => config.allow_static_elements(),
            "allowsafeelements" => config.allow_safe_elements(),
            "allowlinkschemes" => config.allow_link_schemes(&refs(&list(0))),
            "allowlinkhosts" => {
                let hosts = list(0);
                let hosts = refs(&hosts);
                config.allow_link_hosts((!argument(0).is_null()).then_some(hosts.as_slice()))
            }
            "allowrelativelinks" => config.allow_relative_links(flag()),
            "allowmediaschemes" => config.allow_media_schemes(&refs(&list(0))),
            "allowmediahosts" => {
                let hosts = list(0);
                let hosts = refs(&hosts);
                config.allow_media_hosts((!argument(0).is_null()).then_some(hosts.as_slice()))
            }
            "allowrelativemedias" => config.allow_relative_medias(flag()),
            "forcehttpsurls" => config.force_https_urls(flag()),
            "allowelement" => {
                let attributes = arguments
                    .get(1)
                    .map_or_else(|| Names::List(Vec::new()), names);
                config.allow_element(&text(&argument(0)), attributes)
            }
            "blockelement" => config.block_element(&text(&argument(0))),
            "dropelement" => config.drop_element(&text(&argument(0))),
            "allowattribute" => config.allow_attribute(&text(&argument(0)), names(&argument(1))),
            "dropattribute" => config.drop_attribute(&text(&argument(0)), names(&argument(1))),
            "forceattribute" => config.force_attribute(
                &text(&argument(0)),
                &text(&argument(1)),
                &text(&argument(2)),
            ),
            "withattributesanitizer" => match attribute_sanitizer() {
                Ok(sanitizer) => config.with_attribute_sanitizer(sanitizer),
                Err(error) => return Some(Err(error)),
            },
            "withoutattributesanitizer" => match attribute_sanitizer() {
                Ok(sanitizer) => config.without_attribute_sanitizer(&sanitizer),
                Err(error) => return Some(Err(error)),
            },
            "withmaxinputlength" => {
                match config.with_max_input_length(php2rs_compatibility_tools::value::ops::to_int(
                    &argument(0),
                )) {
                    Ok(config) => config,
                    Err(error) => {
                        return Some(Err(Thrown::new("InvalidArgumentException", error.0, 0)));
                    }
                }
            }
            _ => return None,
        }))
    }
}

fn refs(texts: &[String]) -> Vec<&str> {
    texts.iter().map(String::as_str).collect()
}

/// The methods of `HtmlSanitizerConfig` that give a changed copy.
const CONFIG_METHODS: &[&str] = &[
    "defaultAction",
    "allowStaticElements",
    "allowSafeElements",
    "allowLinkSchemes",
    "allowLinkHosts",
    "allowRelativeLinks",
    "allowMediaSchemes",
    "allowMediaHosts",
    "allowRelativeMedias",
    "forceHttpsUrls",
    "allowElement",
    "blockElement",
    "dropElement",
    "allowAttribute",
    "dropAttribute",
    "forceAttribute",
    "withAttributeSanitizer",
    "withoutAttributeSanitizer",
    "withMaxInputLength",
];

impl PhpObject for HtmlSanitizerConfigObject {
    fn class(&self) -> &str {
        HTML_SANITIZER_CONFIG
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        CONFIG_METHODS.iter().map(|m| (*m).to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        self.with(name, arguments)
            .map(|config| config.map(|config| Value::new_object(Self(config))))
    }
}

/// A `HtmlSanitizer` service: `sanitize($input)` and
/// `sanitizeFor($element, $input)`.
#[derive(Debug, Clone)]
pub struct HtmlSanitizerObject(pub Arc<HtmlSanitizer>);

impl HtmlSanitizerObject {
    /// The sanitizer of a service, or `None` for another value.
    pub fn of(value: &Value) -> Option<Arc<HtmlSanitizer>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|sanitizer| Arc::clone(&sanitizer.0))
    }
}

impl PhpObject for HtmlSanitizerObject {
    fn class(&self) -> &str {
        HTML_SANITIZER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(HTML_SANITIZER)
            || class.eq_ignore_ascii_case(HTML_SANITIZER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        ["sanitize", "sanitizeFor"].map(str::to_owned).to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let bytes = |i: usize| {
            arguments
                .get(i)
                .and_then(Value::to_php_string)
                .unwrap_or_default()
        };
        if name.eq_ignore_ascii_case("sanitize") {
            return Some(Ok(Value::from(self.0.sanitize(bytes(0).as_bytes()))));
        }
        if name.eq_ignore_ascii_case("sanitizeFor") {
            let element = bytes(0).to_string_lossy().into_owned();
            return Some(Ok(Value::from(
                self.0.sanitize_for(&element, bytes(1).as_bytes()),
            )));
        }
        None
    }
}

/// `new HtmlSanitizer($config, $parser = null)`; a parser service is not
/// ported.
fn new_html_sanitizer(arguments: &PhpArray) -> Result<Value> {
    let argument = |position: i64, name: &str| {
        arguments
            .get(&Key::Int(position))
            .or_else(|| arguments.get(&Key::from(name)))
            .cloned()
            .unwrap_or_default()
    };
    let error = |thrown: Thrown| {
        Error::new(
            ErrorKind::Other(thrown.class.clone()),
            thrown.message.to_string_lossy().into_owned(),
        )
    };
    let method = format!("{HTML_SANITIZER}::__construct");
    let config = argument(0, "config");
    let config = config
        .as_object()
        .and_then(|object| object.downcast_ref::<HtmlSanitizerConfigObject>())
        .ok_or_else(|| {
            error(type_error(
                &method,
                1,
                "config",
                HTML_SANITIZER_CONFIG,
                &config,
            ))
        })?;
    let parser = argument(1, "parser");
    if !parser.is_null() {
        return Err(Error::logic(format!(
            "A parser service of type \"{}\" is not ported: HtmlSanitizer takes only null.",
            parser.debug_type()
        )));
    }
    Ok(Value::new_object(HtmlSanitizerObject(Arc::new(
        HtmlSanitizer::new(config.0.clone()),
    ))))
}

/// Declares to `registry` the constructors of `HtmlSanitizerConfig` and
/// `HtmlSanitizer`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let config: fn(&PhpArray) -> Result<Value> = |_| {
        Ok(Value::new_object(HtmlSanitizerConfigObject(
            HtmlSanitizerConfig::new(),
        )))
    };
    for (class, constructor) in [
        (HTML_SANITIZER_CONFIG, config),
        (HTML_SANITIZER, new_html_sanitizer),
    ] {
        let metadata = registry
            .class(class)
            .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
            .with_constructor(constructor);
        registry.add_class(metadata);
    }
}
