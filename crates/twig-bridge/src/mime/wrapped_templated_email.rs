//! Port of Symfony\Bridge\Twig\Mime\WrappedTemplatedEmail.php: the `email`
//! variable of the templates that render a `TemplatedEmail`.
//!
//! It is a PHP object ([`PhpObject`]): templates call its methods
//! (`email.image('@images/logo.png')`). It shares the e-mail with the
//! renderer ([`SharedEmail`]), as PHP shares the object: an image or an
//! attachment a template adds is in the e-mail after the rendering. The
//! addresses it gives are `Address` objects ([`AddressObject`]) with
//! `getAddress()`, `getName()` and `toString()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Mime/WrappedTemplatedEmail.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::args::Parameter;
use php2rs_compatibility_tools::value::path::basename;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_mime::part::{Body, DataPart, File};
use symfony_mime::{Address, Email};

use super::body_renderer::TwigEnvironment;

/// A `TemplatedEmail` shared by the renderer and the templates.
pub type SharedEmail = Arc<Mutex<Email>>;

/// `final class WrappedTemplatedEmail`.
#[derive(Clone)]
pub struct WrappedTemplatedEmail {
    twig: Arc<dyn TwigEnvironment>,
    message: SharedEmail,
    /// `$images`: the URL of each image already embedded.
    images: Arc<Mutex<HashMap<Vec<u8>, String>>>,
}

impl std::fmt::Debug for WrappedTemplatedEmail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WrappedTemplatedEmail")
            .finish_non_exhaustive()
    }
}

/// A mime exception as PHP throws it.
#[expect(clippy::needless_pass_by_value, reason = "used as map_err(thrown)")]
fn thrown(error: symfony_mime::Error) -> Thrown {
    Thrown::new(error.class_name(), error.message(), 0)
}

/// A string argument (`string $x`): `None` when missing or `null`.
fn string(arguments: &[Value], index: usize) -> Option<Vec<u8>> {
    match arguments.get(index) {
        None | Some(Value::Null) => None,
        Some(value) => value.to_php_string().map(|s| s.as_bytes().to_vec()),
    }
}

/// `$value ?: null` of a string argument.
fn non_empty(arguments: &[Value], index: usize) -> Option<Vec<u8>> {
    string(arguments, index).filter(|s| !s.is_empty() && s != b"0")
}

/// The text of bytes (header values are strings).
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl WrappedTemplatedEmail {
    /// `Symfony\Bridge\Twig\Mime\WrappedTemplatedEmail`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Twig\\Mime\\WrappedTemplatedEmail";

    /// `new WrappedTemplatedEmail($twig, $message)`.
    pub fn new(twig: Arc<dyn TwigEnvironment>, message: SharedEmail) -> Self {
        Self {
            twig,
            message,
            images: Arc::default(),
        }
    }

    fn message(&self) -> MutexGuard<'_, Email> {
        self.message.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The body of a file a Twig loader gives: the file when it has a
    /// path, else its code.
    fn source(&self, name: &[u8]) -> Result<Body, Thrown> {
        let environment = self
            .twig
            .environment()
            .map_err(|error| crate::service::thrown(&error))?;
        let loader = environment.loader().ok_or_else(|| {
            Thrown::new("LogicException", "The Twig environment has no loader.", 0)
        })?;
        let file = loader
            .source_context(name)
            .map_err(|error| crate::service::thrown(&error))?;
        Ok(if file.path().is_empty() {
            Body::from(file.code())
        } else {
            Body::File(File::new(file.path(), None))
        })
    }

    /// `toName()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` when the e-mail has no recipient.
    pub fn to_name(&self) -> Result<String, Thrown> {
        let to = self.message().get_to();
        to.first()
            .map(|address| text(address.get_name()))
            .ok_or_else(|| Thrown::new("Error", "Call to a member function getName() on null", 0))
    }

    /// `image($image, $contentType, $name)`: the image as an inline part;
    /// its `cid:` URL. The same image is embedded once.
    ///
    /// # Errors
    ///
    /// What the loader and `new DataPart()` throw.
    pub fn image(
        &self,
        image: &[u8],
        content_type: Option<&str>,
        name: Option<&[u8]>,
    ) -> Result<String, Thrown> {
        let key = [
            image,
            content_type.unwrap_or_default().as_bytes(),
            name.unwrap_or_default(),
        ]
        .join(&0);
        let images = || self.images.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(url) = images().get(&key) {
            return Ok(url.clone());
        }

        let body = self.source(image)?;
        let name = name.map_or_else(|| basename(image).to_vec(), <[u8]>::to_vec);
        let mut data_part = DataPart::new(body, Some(&name), content_type, None).map_err(thrown)?;
        data_part.as_inline();
        let content_id = data_part.get_content_id().map_err(thrown)?;
        self.message().add_part(data_part);
        let url = format!("cid:{content_id}");
        images().insert(key, url.clone());
        Ok(url)
    }

    /// `attach($file, $name, $contentType)`.
    ///
    /// # Errors
    ///
    /// What the loader and `new DataPart()` throw.
    pub fn attach(
        &self,
        file: &[u8],
        name: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> Result<(), Thrown> {
        let body = self.source(file)?;
        let data_part = DataPart::new(body, name, content_type, None).map_err(thrown)?;
        self.message().add_part(data_part);
        Ok(())
    }

    /// `getReturnPath()`: `''` when none is set.
    ///
    /// # Errors
    ///
    /// What `Address::toString()` throws.
    pub fn get_return_path(&self) -> Result<String, Thrown> {
        let return_path = self.message().get_return_path();
        match return_path {
            Some(address) => Ok(text(&address.to_string().map_err(thrown)?)),
            None => Ok(String::new()),
        }
    }

    fn addresses(addresses: Vec<Address>) -> Value {
        Value::Array(PhpArray::list(
            addresses
                .into_iter()
                .map(|address| Value::new_object(AddressObject(address))),
        ))
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let this = || Value::new_object(self.clone());
        let required = |index: usize| string(arguments, index).unwrap_or_default();
        let address = |index: usize| -> Result<Address, Thrown> {
            Address::new(
                required(index),
                string(arguments, index + 1).unwrap_or_default(),
            )
            .map_err(thrown)
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "toname" => self.to_name().map(Value::from),
            "image" => {
                let content_type = string(arguments, 1).map(|t| text(&t));
                self.image(
                    &required(0),
                    content_type.as_deref(),
                    non_empty(arguments, 2).as_deref(),
                )
                .map(Value::from)
            }
            "attach" => {
                let content_type = string(arguments, 2).map(|t| text(&t));
                self.attach(
                    &required(0),
                    string(arguments, 1).as_deref(),
                    content_type.as_deref(),
                )
                .map(|()| Value::Null)
            }
            "setsubject" => self
                .message()
                .subject(required(0))
                .map(|_| this())
                .map_err(thrown),
            "getsubject" => Ok(self.message().get_subject().map_or(Value::Null, |subject| {
                Value::String(PhpString::from(subject))
            })),
            "setreturnpath" => self
                .message()
                .return_path(required(0))
                .map(|_| this())
                .map_err(thrown),
            "getreturnpath" => self.get_return_path().map(Value::from),
            "addfrom" => address(0)
                .and_then(|a| self.message().add_from([a]).map(|_| this()).map_err(thrown)),
            "getfrom" => Ok(Self::addresses(self.message().get_from())),
            "addreplyto" => self
                .message()
                .add_reply_to([required(0)])
                .map(|_| this())
                .map_err(thrown),
            "getreplyto" => Ok(Self::addresses(self.message().get_reply_to())),
            "addto" => {
                address(0).and_then(|a| self.message().add_to([a]).map(|_| this()).map_err(thrown))
            }
            "getto" => Ok(Self::addresses(self.message().get_to())),
            "addcc" => {
                address(0).and_then(|a| self.message().add_cc([a]).map(|_| this()).map_err(thrown))
            }
            "getcc" => Ok(Self::addresses(self.message().get_cc())),
            "addbcc" => {
                address(0).and_then(|a| self.message().add_bcc([a]).map(|_| this()).map_err(thrown))
            }
            "getbcc" => Ok(Self::addresses(self.message().get_bcc())),
            "setpriority" => {
                let priority = arguments
                    .first()
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                self.message()
                    .priority(priority)
                    .map(|_| this())
                    .map_err(thrown)
            }
            "getpriority" => Ok(Value::Int(self.message().get_priority())),
            _ => return None,
        })
    }
}

/// The public methods, with their parameters.
const METHODS: &[(&str, &[&str])] = &[
    ("toName", &[]),
    ("image", &["image", "contentType", "name"]),
    ("attach", &["file", "name", "contentType"]),
    ("setSubject", &["subject"]),
    ("getSubject", &[]),
    ("setReturnPath", &["address"]),
    ("getReturnPath", &[]),
    ("addFrom", &["address", "name"]),
    ("getFrom", &[]),
    ("addReplyTo", &["address"]),
    ("getReplyTo", &[]),
    ("addTo", &["address", "name"]),
    ("getTo", &[]),
    ("addCc", &["address", "name"]),
    ("getCc", &[]),
    ("addBcc", &["address", "name"]),
    ("getBcc", &[]),
    ("setPriority", &["priority"]),
    ("getPriority", &[]),
];

impl PhpObject for WrappedTemplatedEmail {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|(name, _)| (*name).to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.call(name, arguments)
    }

    fn method_parameters(&self, name: &str) -> Option<Vec<Parameter>> {
        let (method, parameters) = METHODS
            .iter()
            .find(|(method, _)| method.eq_ignore_ascii_case(name))?;
        Some(
            parameters
                .iter()
                .enumerate()
                .map(|(index, parameter)| {
                    let required = match *method {
                        "image" | "attach" | "addFrom" | "addTo" | "addCc" | "addBcc" => index == 0,
                        _ => true,
                    };
                    if required {
                        Parameter::required(parameter)
                    } else if parameter == &"name" && method.starts_with("add") {
                        Parameter::optional(parameter, Value::from(""))
                    } else {
                        Parameter::optional(parameter, Value::Null)
                    }
                })
                .collect(),
        )
    }
}

/// A `Symfony\Component\Mime\Address` object of a template.
#[derive(Debug, Clone)]
pub struct AddressObject(pub Address);

impl PhpObject for AddressObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Mime\\Address"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["getAddress", "getName", "toString"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "getaddress" => Ok(Value::String(PhpString::from(self.0.get_address()))),
            "getname" => Ok(Value::String(PhpString::from(self.0.get_name()))),
            "tostring" => self
                .0
                .to_string()
                .map(|s| Value::String(PhpString::from(s)))
                .map_err(thrown),
            _ => return None,
        })
    }
}
