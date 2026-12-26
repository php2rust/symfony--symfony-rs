//! What the mailer services of `FrameworkBundle` (`mailer.php`) and
//! `TwigBundle` take from this component, as PHP object values: the
//! default headers of the `mailer.message_listener` service (`new
//! Headers()`, then an `addHeader()` call for each), the DKIM and S/MIME
//! signers, and a body renderer with its HTML to text converter.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::service_object::call_method;

use crate::address::AddressArg;
use crate::body_renderer_interface::BodyRendererInterface;
use crate::crypto::{DkimOptions, DkimSigner, SMimeSigner};
use crate::exception::{Error, Result};
use crate::header::{HeaderArg, Headers};
use crate::html_to_text_converter::HtmlToTextConverterInterface;

/// `Headers::class`.
pub const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";
/// `DkimSigner::class`.
pub const DKIM_SIGNER: &str = "Symfony\\Component\\Mime\\Crypto\\DkimSigner";
/// `BodyRendererInterface::class`.
pub const BODY_RENDERER_INTERFACE: &str = "Symfony\\Component\\Mime\\BodyRendererInterface";
/// `HtmlToTextConverterInterface::class`.
pub const HTML_TO_TEXT_CONVERTER_INTERFACE: &str =
    "Symfony\\Component\\Mime\\HtmlToTextConverter\\HtmlToTextConverterInterface";

type DiError = symfony_dependency_injection::Error;

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `None` for `null`, else the string.
fn optional_text(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| text(value))
}

/// `None` for `null`, else the integer.
fn optional_int(value: &Value) -> Option<i64> {
    (!value.is_null()).then(|| php_value::ops::to_int(value))
}

fn container_error(error: &Error) -> DiError {
    DiError::new(
        symfony_dependency_injection::ErrorKind::Other(error.class_name().to_owned()),
        error.message(),
    )
}

/// What a service of another class threw, as this component's error.
fn thrown_error(error: &DiError) -> Error {
    Error::foreign(
        vec![
            error.class().to_owned(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ],
        error.message(),
    )
}

/// Shared [`Headers`] as a PHP object, to which `addHeader()` adds.
#[derive(Debug, Default)]
pub struct HeadersObject(Mutex<Headers>);

impl HeadersObject {
    /// A copy of the headers a value holds.
    pub fn of(value: &Value) -> Option<Headers> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(
            object
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        )
    }
}

impl PhpObject for HeadersObject {
    fn class(&self) -> &str {
        HEADERS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["addHeader".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("addHeader") {
            return None;
        }
        let header = arguments.first().map(text).unwrap_or_default();
        let body = match arguments.get(1) {
            Some(Value::Array(addresses)) => HeaderArg::Array(
                addresses
                    .values()
                    .map(|address| AddressArg::from(text(address)))
                    .collect(),
            ),
            other => HeaderArg::from(other.map(text).unwrap_or_default().as_str()),
        };
        let added = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add_header(&header, body)
            .map(|_| Value::Null);
        Some(added.map_err(|e| Thrown::new(e.class_name(), e.message(), 0)))
    }
}

macro_rules! signer_object {
    ($object:ident, $signer:ty, $class:expr) => {
        #[doc = concat!("A shared [`", stringify!($signer), "`] as a PHP object.")]
        pub struct $object(Arc<$signer>);

        impl std::fmt::Debug for $object {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($object)).finish_non_exhaustive()
            }
        }

        impl $object {
            /// The signer a value holds.
            pub fn of(value: &Value) -> Option<Arc<$signer>> {
                let object = value.as_object()?.downcast_ref::<Self>()?;
                Some(Arc::clone(&object.0))
            }
        }

        impl PhpObject for $object {
            fn class(&self) -> &str {
                $class
            }

            fn properties(&self) -> PhpArray {
                PhpArray::new()
            }
        }
    };
}

signer_object!(DkimSignerObject, DkimSigner, DKIM_SIGNER);
signer_object!(SMimeSignerObject, SMimeSigner, SMimeSigner::CLASS);

/// The options of a `DkimSigner` from their PHP array
/// (`DkimOptions::toArray()`).
fn dkim_options(options: &Value) -> DkimOptions {
    let option = |name: &str| {
        options
            .as_array()
            .and_then(|options| options.get(&Key::from(name)))
            .cloned()
            .unwrap_or_default()
    };
    DkimOptions {
        algorithm: optional_text(&option("algorithm")),
        signature_expiration_delay: optional_int(&option("signature_expiration_delay")),
        body_max_length: optional_int(&option("body_max_length")),
        body_show_length: Some(option("body_show_length"))
            .filter(|show| !show.is_null())
            .map(|show| show.is_truthy()),
        header_canon: optional_text(&option("header_canon")),
        body_canon: optional_text(&option("body_canon")),
        headers_to_ignore: option("headers_to_ignore")
            .as_array()
            .map(|headers| headers.values().map(text).collect()),
    }
}

/// `new DkimSigner($pk, $domainName, $selector, $defaultOptions,
/// $passphrase)`.
pub(super) fn construct_dkim_signer(
    arguments: &PhpArray,
) -> symfony_dependency_injection::Result<Value> {
    let signer = DkimSigner::new(
        &text(&argument(arguments, 0, "pk")),
        &text(&argument(arguments, 1, "domainName")),
        &text(&argument(arguments, 2, "selector")),
        &dkim_options(&argument(arguments, 3, "defaultOptions")),
        &text(&argument(arguments, 4, "passphrase")),
    )
    .map_err(|e| container_error(&e))?;
    Ok(Value::new_object(DkimSignerObject(Arc::new(signer))))
}

/// `new SMimeSigner($certificate, $privateKey, $privateKeyPassphrase,
/// $extraCerts, $signOptions)`.
pub(super) fn construct_smime_signer(
    arguments: &PhpArray,
) -> symfony_dependency_injection::Result<Value> {
    let signer = SMimeSigner::new(
        &text(&argument(arguments, 0, "certificate")),
        &text(&argument(arguments, 1, "privateKey")),
        optional_text(&argument(arguments, 2, "privateKeyPassphrase")).as_deref(),
        optional_text(&argument(arguments, 3, "extraCerts")).as_deref(),
        optional_int(&argument(arguments, 4, "signOptions")),
    )
    .map_err(|e| container_error(&e))?;
    Ok(Value::new_object(SMimeSignerObject(Arc::new(signer))))
}

/// A body renderer of `class` as a PHP object.
pub struct BodyRendererObject {
    class: String,
    renderer: Arc<dyn BodyRendererInterface>,
}

impl std::fmt::Debug for BodyRendererObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BodyRendererObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl BodyRendererObject {
    /// `renderer` as a value of class `class`.
    pub fn value(class: &str, renderer: Arc<dyn BodyRendererInterface>) -> Value {
        Value::new_object(Self {
            class: class.to_owned(),
            renderer,
        })
    }

    /// The renderer a value holds.
    pub fn of(value: &Value) -> Option<Arc<dyn BodyRendererInterface>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.renderer))
    }
}

impl PhpObject for BodyRendererObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class.eq_ignore_ascii_case(BODY_RENDERER_INTERFACE)
    }
}

/// A converter service: an object with a `convert($html, $charset)`
/// method.
#[derive(Debug)]
struct ObjectConverter(Value);

impl HtmlToTextConverterInterface for ObjectConverter {
    fn convert(&self, html: &[u8], charset: &str) -> Result<Vec<u8>> {
        let converted = call_method(
            &self.0,
            "convert",
            &[
                Value::String(html.to_vec().into()),
                Value::from(charset.to_owned()),
            ],
        )
        .map_err(|e| thrown_error(&e))?;
        Ok(converted
            .to_php_string()
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec()))
    }
}

/// The converter a service is: any `HtmlToTextConverterInterface` object,
/// called by the name of its method.
pub fn converter_of(value: &Value) -> Option<Arc<dyn HtmlToTextConverterInterface + Send + Sync>> {
    value
        .as_object()
        .filter(|object| object.instance_of(HTML_TO_TEXT_CONVERTER_INTERFACE))
        .map(|_| Arc::new(ObjectConverter(value.clone())) as _)
}

/// A converter of this component as a PHP object.
struct ConverterObject {
    class: &'static str,
    converter: Box<dyn HtmlToTextConverterInterface + Send + Sync>,
}

impl std::fmt::Debug for ConverterObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConverterObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl PhpObject for ConverterObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || class.eq_ignore_ascii_case(HTML_TO_TEXT_CONVERTER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["convert".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("convert") {
            return None;
        }
        let html = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        let charset = arguments.get(1).map(text).unwrap_or_default();
        Some(
            self.converter
                .convert(html.as_bytes(), &charset)
                .map(|converted| Value::String(converted.into()))
                .map_err(|e| Thrown::new(e.class_name(), e.message(), 0)),
        )
    }
}

/// `converter` as a PHP object of class `class`.
pub(super) fn converter_value(
    class: &'static str,
    converter: Box<dyn HtmlToTextConverterInterface + Send + Sync>,
) -> Value {
    Value::new_object(ConverterObject { class, converter })
}
