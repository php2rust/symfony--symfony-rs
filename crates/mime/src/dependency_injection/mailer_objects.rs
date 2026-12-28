//! What the mailer services of `FrameworkBundle` (`mailer.php`) and
//! `TwigBundle` take from this component, as PHP object values: the
//! default headers of the `mailer.message_listener` service (`new
//! Headers()`, then an `addHeader()` call for each), the DKIM and S/MIME
//! signers, the PGP/MIME signer and encrypter (feature `pgp`), and a body
//! renderer with its HTML to text converter.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::service_object::call_method;

use crate::address::AddressArg;
use crate::body_renderer_interface::BodyRendererInterface;
use crate::crypto::{DkimOptions, DkimSigner, SMimeSigner};
#[cfg(feature = "pgp")]
use crate::crypto::{PgpEncrypter, PgpOptions, PgpSigner};
use crate::exception::{Error, Result};
use crate::header::{Header, HeaderArg, Headers};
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
    (!value.is_null()).then(|| php2rs_compatibility_tools::value::ops::to_int(value))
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
            error.class(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ],
        error.message(),
    )
}

/// A header as a PHP object of `class`.
#[derive(Debug)]
struct HeaderObject {
    class: &'static str,
    header: Header,
}

impl PhpObject for HeaderObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `header`, an object of the PHP class `class`, as a PHP value, which
/// `add()` of a `Headers` service takes.
pub fn header_value(class: &'static str, header: Header) -> Value {
    Value::new_object(HeaderObject { class, header })
}

/// Shared [`Headers`] as a PHP object, to which `add()` and `addHeader()`
/// add.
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
        vec!["add".to_owned(), "addHeader".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("add") {
            let given = arguments.first().cloned().unwrap_or_default();
            let Some(header) = given
                .as_object()
                .and_then(|object| object.downcast_ref::<HeaderObject>())
            else {
                return Some(Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{HEADERS}::add(): Argument #1 ($header) must be of type Symfony\\Component\\Mime\\Header\\HeaderInterface, {} given",
                        given.debug_type()
                    ),
                    0,
                )));
            };
            let added = self
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .add(header.header.clone())
                .map(|_| Value::Null);
            return Some(added.map_err(|e| Thrown::new(e.class_name(), e.message(), 0)));
        }
        if !name.eq_ignore_ascii_case("addHeader") {
            return None;
        }
        let header = arguments.first().map_or_default(text);
        let body = match arguments.get(1) {
            Some(Value::Array(addresses)) => HeaderArg::Array(
                addresses
                    .values()
                    .map(|address| AddressArg::from(text(address)).into())
                    .collect(),
            ),
            other => HeaderArg::from(other.map_or_default(text).as_str()),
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
#[cfg(feature = "pgp")]
signer_object!(PgpSignerObject, PgpSigner, PgpSigner::CLASS);
#[cfg(feature = "pgp")]
signer_object!(PgpEncrypterObject, PgpEncrypter, PgpEncrypter::CLASS);

/// The `$options` of `PgpSigner` and `PgpEncrypter`: the ones that are not
/// given keep their default.
#[cfg(feature = "pgp")]
fn pgp_options(options: &Value) -> PgpOptions {
    let option = |name: &str| {
        options
            .as_array()
            .and_then(|options| options.get(&Key::from(name)))
    };
    let string = |name: &str, default: String| option(name).map_or(default, text);
    let default = PgpOptions::default();
    PgpOptions {
        binary: string("binary", default.binary),
        temp_prefix: string("temp_prefix", default.temp_prefix),
        cipher_algorithm: string("cipher_algorithm", default.cipher_algorithm),
        digest_algorithm: string("digest_algorithm", default.digest_algorithm),
        timeout: option("timeout").map_or(default.timeout, |timeout| {
            (!timeout.is_null()).then(|| php2rs_compatibility_tools::value::ops::to_float(timeout))
        }),
        hide_recipients: option("hide_recipients")
            .map_or(default.hide_recipients, Value::is_truthy),
    }
}

/// `new PgpSigner($signingKey, $publicKey, $secretKeyPassphrase,
/// $options)`.
#[cfg(feature = "pgp")]
pub(super) fn construct_pgp_signer(arguments: &PhpArray) -> Value {
    let signer = PgpSigner::new(
        &text(&argument(arguments, 0, "signingKey")),
        optional_text(&argument(arguments, 1, "publicKey")).as_deref(),
        optional_text(&argument(arguments, 2, "secretKeyPassphrase")).as_deref(),
        pgp_options(&argument(arguments, 3, "options")),
    );
    Value::new_object(PgpSignerObject(Arc::new(signer)))
}

/// `new PgpEncrypter($options)`.
#[cfg(feature = "pgp")]
pub(super) fn construct_pgp_encrypter(arguments: &PhpArray) -> Value {
    let encrypter = PgpEncrypter::new(pgp_options(&argument(arguments, 0, "options")));
    Value::new_object(PgpEncrypterObject(Arc::new(encrypter)))
}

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
        let charset = arguments.get(1).map_or_default(text);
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
