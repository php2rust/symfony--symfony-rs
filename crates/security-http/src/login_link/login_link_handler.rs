//! Port of Symfony\Component\Security\Http\LoginLink\LoginLinkHandler.php
//! and LoginLinkHandlerInterface.php: creates and consumes login links.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http LoginLink/LoginLinkHandler.php LoginLink/LoginLinkHandlerInterface.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_INT, filter_var};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_clock::PsrClockInterface;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_security_core::Error;
use symfony_security_core::signature::SignatureHasher;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

use super::exception::{expired_login_link, invalid_login_link};
use super::login_link_details::LoginLinkDetails;
use crate::parameter_bag_utils;

/// `LoginLinkHandlerInterface`: a handler for login links, which allow
/// a user to log in by clicking a link (instead of using a password).
pub trait LoginLinkHandlerInterface: Send + Sync {
    /// `createLoginLink($user, $request, $lifetime, $parameters)`: a login
    /// link valid `$lifetime` seconds (or the handler's default lifetime)
    /// for `$user`, generated in the context of `$request` when given.
    /// `$parameters` are extra query parameters (stringable objects or
    /// scalars) to add to the link and cover with its signature.
    ///
    /// # Errors
    ///
    /// What the hasher or the URL generator throws.
    fn create_login_link(
        &self,
        user: &UserRef,
        request: Option<&RequestHandle>,
        lifetime: Option<i64>,
        parameters: &PhpArray,
    ) -> Result<LoginLinkDetails, Error>;

    /// `consumeLoginLink($request)`: validates a login link and returns
    /// its user.
    ///
    /// # Errors
    ///
    /// An `InvalidLoginLinkExceptionInterface` error for a link that is
    /// not valid.
    fn consume_login_link(&self, request: &RequestHandle) -> Result<UserRef, Error>;
}

/// `UrlGeneratorInterface`, as `LoginLinkHandler` uses it.
pub trait LoginLinkUrlGenerator: Send + Sync {
    /// `generate($name, $parameters, $referenceType)`.
    ///
    /// # Errors
    ///
    /// The routing exception of a route that cannot be generated.
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError>;

    /// `getContext()`.
    fn get_context(&self) -> RequestContext;

    /// `setContext($context)`.
    fn set_context(&self, context: RequestContext);
}

impl<G: UrlGeneratorInterface + Send> LoginLinkUrlGenerator for Mutex<G> {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RoutingError> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .generate(name, parameters, reference_type)
    }

    fn get_context(&self) -> RequestContext {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .context()
            .clone()
    }

    fn set_context(&self, context: RequestContext) {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set_context(context);
    }
}

/// The `$options` of `LoginLinkHandler`.
#[derive(Debug, Clone)]
pub struct LoginLinkOptions {
    /// `route_name` (`null`): the route of the login link check.
    pub route_name: Option<String>,
    /// `lifetime` (`600`): seconds a link is valid.
    pub lifetime: i64,
}

impl Default for LoginLinkOptions {
    fn default() -> Self {
        Self {
            route_name: None,
            lifetime: 600,
        }
    }
}

/// `final class LoginLinkHandler implements LoginLinkHandlerInterface`.
pub struct LoginLinkHandler {
    url_generator: Arc<dyn LoginLinkUrlGenerator>,
    user_provider: Arc<dyn UserProviderInterface>,
    signature_hasher: Arc<SignatureHasher>,
    options: LoginLinkOptions,
    clock: Option<Arc<dyn PsrClockInterface>>,
}

/// `RESERVED_PARAMETERS`.
const RESERVED_PARAMETERS: [&str; 4] = ["user", "expires", "hash", "hash_parameters"];

/// What PHP code threw, as a security-core error.
fn error_of(e: &Throwable) -> Error {
    e.downcast_ref::<Error>()
        .cloned()
        .unwrap_or_else(|| Error::thrown(to_thrown(&**e)))
}

/// `ucfirst(str_ireplace('signature', 'login link', $message))`.
fn login_link_message(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    let mut replaced = String::with_capacity(message.len());
    let mut i = 0;
    while i < message.len() {
        if lower[i..].starts_with("signature") {
            replaced.push_str("login link");
            i += "signature".len();
        } else {
            let c = message[i..].chars().next().unwrap_or_default();
            replaced.push(c);
            i += c.len_utf8();
        }
    }

    let mut bytes = replaced.into_bytes();
    if let Some(first) = bytes.first_mut() {
        first.make_ascii_uppercase();
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

impl LoginLinkHandler {
    /// `new LoginLinkHandler($urlGenerator, $userProvider,
    /// $signatureHasher, $options)`.
    pub fn new(
        url_generator: Arc<dyn LoginLinkUrlGenerator>,
        user_provider: Arc<dyn UserProviderInterface>,
        signature_hasher: Arc<SignatureHasher>,
        options: LoginLinkOptions,
    ) -> Self {
        Self {
            url_generator,
            user_provider,
            signature_hasher,
            options,
            clock: None,
        }
    }

    /// `$clock`: the clock of the expiration times.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn PsrClockInterface>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// The request context of `$request`, with its locale.
    fn context_of(request: &RequestHandle) -> Result<RequestContext, Error> {
        request.with_mut(|r: &mut Request| {
            let mut context = RequestContext::default();
            context
                .from_request(r)
                .map_err(|e| Error::thrown(to_thrown(&e)))?
                .set_parameter(b"_locale", Value::String(r.get_locale()));
            Ok(context)
        })
    }

    /// `consumeLoginLink()` on the request itself.
    fn consume(&self, request: &mut Request) -> Result<UserRef, Error> {
        let user_identifier = parameter(request, "user")?;
        if user_identifier.is_null() || user_identifier.identical(&Value::from("")) {
            return Err(invalid_login_link("Missing \"user\" parameter.", None));
        }
        let Value::String(user_identifier) = user_identifier else {
            return Err(invalid_login_link("Invalid \"user\" parameter.", None));
        };

        let hash = parameter(request, "hash")?;
        if !hash.is_truthy() {
            return Err(invalid_login_link("Missing \"hash\" parameter.", None));
        }
        let Value::String(hash) = hash else {
            return Err(invalid_login_link("Invalid \"hash\" parameter.", None));
        };

        let expires = parameter(request, "expires")?;
        if !expires.is_truthy() {
            return Err(invalid_login_link("Missing \"expires\" parameter.", None));
        }
        let expires = match &expires {
            Value::String(digits) if digits.as_bytes().iter().all(u8::is_ascii_digit) => {
                filter_var(&expires, FILTER_VALIDATE_INT, &Value::Null)
            }
            _ => Ok(Value::Bool(false)),
        };
        let Ok(Value::Int(expires)) = expires else {
            return Err(invalid_login_link("Invalid \"expires\" parameter.", None));
        };

        let mut parameters = signed_parameters(request)?;

        let user_identifier = user_identifier.to_string_lossy().into_owned();
        let hash = hash.to_string_lossy().into_owned();
        let checked = self
            .signature_hasher
            .accept_signature_hash_with(&user_identifier, expires, &hash, &parameters)
            .and_then(|()| self.user_provider.load_user_by_identifier(&user_identifier))
            .and_then(|user| {
                self.signature_hasher
                    .verify_signature_hash_with(&user, expires, &hash, &parameters)
                    .map(|()| user)
            });

        let user = checked.map_err(|e| {
            if e.is_a("UserNotFoundException") {
                invalid_login_link("User not found.", Some(e))
            } else if e.is_a("Symfony\\Component\\Security\\Core\\Signature\\Exception\\ExpiredSignatureException") {
                expired_login_link(&login_link_message(&e.message), Some(e))
            } else if e.is_a("Symfony\\Component\\Security\\Core\\Signature\\Exception\\InvalidSignatureException") {
                invalid_login_link(&login_link_message(&e.message), Some(e))
            } else {
                e
            }
        })?;

        parameters.remove(&Key::from("hash_parameters"));
        request
            .attributes_mut()
            .set("_login_link_parameters", Value::Array(parameters));

        Ok(user)
    }
}

/// `preg_match('/^[A-Za-z0-9_.-]++$/', $name)`; the `$` also matches before
/// a last newline.
fn is_parameter_name(name: &[u8]) -> bool {
    let name = name.strip_suffix(b"\n").unwrap_or(name);
    !name.is_empty()
        && name
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// The value of a request parameter.
fn parameter(request: &mut Request, name: &str) -> Result<Value, Error> {
    parameter_bag_utils::get_request_parameter_value(request, name, &PhpArray::new())
        .map_err(|e| error_of(&e))
}

/// The extra parameters that `hash_parameters` names, with
/// `hash_parameters` itself.
fn signed_parameters(request: &mut Request) -> Result<PhpArray, Error> {
    let mut parameters = PhpArray::new();
    let names = parameter(request, "hash_parameters")?;
    if names.is_null() {
        return Ok(parameters);
    }
    let Value::String(names) = names else {
        return Err(invalid_login_link(
            "Invalid \"hash_parameters\" parameter.",
            None,
        ));
    };

    for name in names.as_bytes().split(|&b| b == b',') {
        let text = String::from_utf8_lossy(name);
        if !is_parameter_name(name) {
            return Err(invalid_login_link(
                &format!("Invalid \"{text}\" parameter."),
                None,
            ));
        }

        match parameter(request, &text)? {
            Value::Null => {
                return Err(invalid_login_link(
                    &format!("Missing \"{text}\" parameter."),
                    None,
                ));
            }
            value @ Value::String(_) => {
                parameters.insert(Key::from_bytes(name), value);
            }
            _ => {
                return Err(invalid_login_link(
                    &format!("Invalid \"{text}\" parameter."),
                    None,
                ));
            }
        }
    }

    parameters.insert("hash_parameters", Value::String(names));

    Ok(parameters)
}

impl LoginLinkHandlerInterface for LoginLinkHandler {
    fn create_login_link(
        &self,
        user: &UserRef,
        request: Option<&RequestHandle>,
        lifetime: Option<i64>,
        parameters: &PhpArray,
    ) -> Result<LoginLinkDetails, Error> {
        for (name, _) in parameters {
            let text = name.bytes();
            if !matches!(name, Key::Str(_)) || !is_parameter_name(&text) {
                return Err(Error::php(
                    "InvalidArgumentException",
                    format!(
                        "Login link parameter names must match \"[A-Za-z0-9_.-]+\", \"{}\" given.",
                        String::from_utf8_lossy(&text)
                    ),
                ));
            }

            if RESERVED_PARAMETERS
                .iter()
                .any(|reserved| reserved.as_bytes() == &*text)
            {
                return Err(Error::php(
                    "InvalidArgumentException",
                    format!(
                        "Login link parameter name \"{}\" is reserved.",
                        String::from_utf8_lossy(&text)
                    ),
                ));
            }
        }

        let lifetime = lifetime.filter(|&lifetime| lifetime != 0);
        let now = self
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });
        let expires = now + lifetime.unwrap_or(self.options.lifetime);
        let expires_at = DateTimeImmutable::from_timestamp(expires, 0, TimeZone::Offset(0));

        let mut extra = parameters.clone();
        if !extra.is_empty() {
            extra.ksort();
            let names: Vec<_> = extra
                .iter()
                .map(|(name, _)| name.bytes().into_owned())
                .collect();
            extra.insert("hash_parameters", Value::string(names.join(&b',')));
        }

        let mut parameters = PhpArray::new();
        parameters.insert("user", Value::from(user.get_user_identifier().as_str()));
        parameters.insert("expires", Value::Int(expires));
        for (name, value) in &extra {
            parameters.insert(name.clone(), value.clone());
        }
        parameters.insert(
            "hash",
            Value::from(
                self.signature_hasher
                    .compute_signature_hash_with(user, expires, &extra)?
                    .as_str(),
            ),
        );

        let current_request_context = match request {
            Some(request) => {
                let current = self.url_generator.get_context();
                self.url_generator.set_context(Self::context_of(request)?);
                Some(current)
            }
            None => None,
        };

        let url = match &self.options.route_name {
            Some(route_name) => self
                .url_generator
                .generate(
                    route_name.as_bytes(),
                    parameters,
                    ReferenceType::AbsoluteUrl,
                )
                .map_err(|e| Error::thrown(to_thrown(&e))),
            None => Err(Error::php(
                "TypeError",
                "UrlGeneratorInterface::generate(): Argument #1 ($name) must be of type string, null given",
            )),
        };

        // finally
        if let Some(current) = current_request_context {
            self.url_generator.set_context(current);
        }

        Ok(LoginLinkDetails::new(
            url?.to_string_lossy().into_owned(),
            expires_at,
        ))
    }

    fn consume_login_link(&self, request: &RequestHandle) -> Result<UserRef, Error> {
        request.with_mut(|r: &mut Request| self.consume(r))
    }
}
