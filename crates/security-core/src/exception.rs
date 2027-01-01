//! Port of Symfony\Component\Security\Core\Exception: the exception
//! classes as one [`Error`] type whose [`Class`] tells them apart.
//!
//! `instanceof` is [`Error::is_a`], over each class's parents. The
//! authentication exceptions carry their token ([`Error::token`]);
//! `getMessageKey()` and `getMessageData()` are [`Error::message_key`] and
//! [`Error::message_data`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Exception/AccessDeniedException.php Exception/AccountExpiredException.php Exception/AccountStatusException.php Exception/AuthenticationCredentialsNotFoundException.php Exception/AuthenticationException.php Exception/AuthenticationExpiredException.php Exception/AuthenticationServiceException.php Exception/BadCredentialsException.php Exception/CookieTheftException.php Exception/CredentialsExpiredException.php Exception/CustomUserMessageAccountStatusException.php Exception/CustomUserMessageAuthenticationException.php Exception/DisabledException.php Exception/ExceptionInterface.php Exception/InsufficientAuthenticationException.php Exception/InvalidArgumentException.php Exception/InvalidCsrfTokenException.php Exception/LockedException.php Exception/LazyResponseException.php Exception/LogicException.php Exception/LogoutException.php Exception/ProviderNotFoundException.php Exception/RuntimeException.php Exception/SessionUnavailableException.php Exception/TokenNotFoundException.php Exception/TooManyLoginAttemptsAuthenticationException.php Exception/UnsupportedUserException.php Exception/UserNotFoundException.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, ops};

use crate::authentication::token::TokenRef;
use crate::authorization::access_decision::AccessDecision;
use crate::user::UserRef;

/// The namespace of this component's exception classes.
const NAMESPACE: &str = "Symfony\\Component\\Security\\Core\\Exception\\";

/// The namespace of the signature exceptions.
const SIGNATURE_NAMESPACE: &str = "Symfony\\Component\\Security\\Core\\Signature\\Exception\\";

/// What an `AccessDeniedException` carries.
#[derive(Debug, Clone, Default)]
pub struct AccessDenied {
    /// `getAttributes()`.
    pub attributes: Vec<Value>,
    /// `getSubject()`.
    pub subject: Value,
    /// `getAccessDecision()`.
    pub access_decision: Option<AccessDecision>,
}

/// The safe message of a `CustomUserMessage*Exception`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SafeMessage {
    /// `getMessageKey()`.
    pub key: String,
    /// `getMessageData()`.
    pub data: PhpArray,
}

/// `LazyResponseException`'s response.
/// A class of another component that extends one of these classes
/// (security-http's login link exceptions): its name, its parent, the
/// interfaces it adds, and the message key it overrides.
#[derive(Debug, Clone)]
pub struct Subclass {
    /// The fully qualified class name.
    pub name: &'static str,
    /// The parent class.
    pub parent: Class,
    /// The fully qualified names of the interfaces it adds.
    pub interfaces: &'static [&'static str],
    /// Its own `getMessageKey()`, or the parent's.
    pub message_key: Option<&'static str>,
}

#[cfg(feature = "http-foundation")]
#[derive(Clone)]
pub struct LazyResponse(
    pub php2rs_compatibility_tools::value::Handle<symfony_http_foundation::response::Response>,
);

#[cfg(feature = "http-foundation")]
impl std::fmt::Debug for LazyResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LazyResponse").finish_non_exhaustive()
    }
}

/// The class of an [`Error`], with the data its getters return.
#[derive(Debug, Clone)]
pub enum Class {
    /// `AccessDeniedException` (extends `RuntimeException`).
    AccessDenied(Box<AccessDenied>),
    /// `AccountExpiredException` (extends `AccountStatusException`).
    AccountExpired,
    /// `AccountStatusException` (extends `AuthenticationException`;
    /// abstract upstream).
    AccountStatus,
    /// `AuthenticationCredentialsNotFoundException`.
    AuthenticationCredentialsNotFound,
    /// `AuthenticationException` (extends `RuntimeException`).
    Authentication,
    /// `AuthenticationExpiredException` (extends `AccountStatusException`).
    AuthenticationExpired,
    /// `AuthenticationServiceException`.
    AuthenticationService,
    /// `BadCredentialsException`.
    BadCredentials,
    /// `CookieTheftException`.
    CookieTheft,
    /// `CredentialsExpiredException` (extends `AccountStatusException`).
    CredentialsExpired,
    /// `Signature\Exception\ExpiredSignatureException` (extends
    /// `RuntimeException`).
    ExpiredSignature,
    /// `Signature\Exception\InvalidSignatureException` (extends
    /// `RuntimeException`).
    InvalidSignature,
    /// `CustomUserMessageAccountStatusException`.
    CustomUserMessageAccountStatus(Box<SafeMessage>),
    /// `CustomUserMessageAuthenticationException`.
    CustomUserMessageAuthentication(Box<SafeMessage>),
    /// `DisabledException` (extends `AccountStatusException`).
    Disabled,
    /// `InsufficientAuthenticationException`.
    InsufficientAuthentication,
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `InvalidCsrfTokenException`.
    InvalidCsrfToken,
    /// `LazyResponseException` (extends `\Exception`): the response a lazy
    /// firewall listener set.
    #[cfg(feature = "http-foundation")]
    LazyResponse(LazyResponse),
    /// `LockedException` (extends `AccountStatusException`).
    Locked,
    /// `LogicException` (extends `\LogicException`).
    Logic,
    /// `LogoutException` (extends `RuntimeException`).
    Logout,
    /// `ProviderNotFoundException`.
    ProviderNotFound,
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `SessionUnavailableException`.
    SessionUnavailable,
    /// `TokenNotFoundException`.
    TokenNotFound,
    /// `TooManyLoginAttemptsAuthenticationException`: its threshold (in
    /// minutes).
    TooManyLoginAttempts(Option<i64>),
    /// `UnsupportedUserException` (extends `AuthenticationServiceException`).
    UnsupportedUser,
    /// `UserNotFoundException`: `getUserIdentifier()`.
    UserNotFound(Option<String>),
    /// What user code or the engine threw, as it was thrown.
    Php(Box<Thrown>),
    /// A class of another component, extending one of these.
    Subclass(Box<Subclass>),
}

impl Class {
    /// The short name, without the namespace.
    fn short_name(&self) -> &'static str {
        match self {
            Self::AccessDenied(_) => "AccessDeniedException",
            Self::AccountExpired => "AccountExpiredException",
            Self::AccountStatus => "AccountStatusException",
            Self::AuthenticationCredentialsNotFound => "AuthenticationCredentialsNotFoundException",
            Self::Authentication => "AuthenticationException",
            Self::AuthenticationExpired => "AuthenticationExpiredException",
            Self::AuthenticationService => "AuthenticationServiceException",
            Self::BadCredentials => "BadCredentialsException",
            Self::CookieTheft => "CookieTheftException",
            Self::CredentialsExpired => "CredentialsExpiredException",
            Self::ExpiredSignature => "ExpiredSignatureException",
            Self::InvalidSignature => "InvalidSignatureException",
            Self::CustomUserMessageAccountStatus(_) => "CustomUserMessageAccountStatusException",
            Self::CustomUserMessageAuthentication(_) => "CustomUserMessageAuthenticationException",
            Self::Disabled => "DisabledException",
            Self::InsufficientAuthentication => "InsufficientAuthenticationException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::InvalidCsrfToken => "InvalidCsrfTokenException",
            #[cfg(feature = "http-foundation")]
            Self::LazyResponse(_) => "LazyResponseException",
            Self::Locked => "LockedException",
            Self::Logic => "LogicException",
            Self::Logout => "LogoutException",
            Self::ProviderNotFound => "ProviderNotFoundException",
            Self::Runtime => "RuntimeException",
            Self::SessionUnavailable => "SessionUnavailableException",
            Self::TokenNotFound => "TokenNotFoundException",
            Self::TooManyLoginAttempts(_) => "TooManyLoginAttemptsAuthenticationException",
            Self::UnsupportedUser => "UnsupportedUserException",
            Self::UserNotFound(_) => "UserNotFoundException",
            Self::Php(_) | Self::Subclass(_) => "",
        }
    }

    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> String {
        match self {
            Self::Php(thrown) => thrown.class.clone(),
            Self::Subclass(subclass) => subclass.name.to_owned(),
            Self::ExpiredSignature | Self::InvalidSignature => {
                format!("{SIGNATURE_NAMESPACE}{}", self.short_name())
            }
            _ => format!("{NAMESPACE}{}", self.short_name()),
        }
    }

    /// The class of this component with this full name.
    fn component_class(name: &str) -> Option<Self> {
        [
            Self::AccessDenied(Box::default()),
            Self::AccountExpired,
            Self::AccountStatus,
            Self::Authentication,
            Self::AuthenticationExpired,
            Self::AuthenticationCredentialsNotFound,
            Self::AuthenticationService,
            Self::BadCredentials,
            Self::CookieTheft,
            Self::CredentialsExpired,
            Self::ExpiredSignature,
            Self::InvalidSignature,
            Self::CustomUserMessageAccountStatus(Box::default()),
            Self::CustomUserMessageAuthentication(Box::default()),
            Self::Disabled,
            Self::InsufficientAuthentication,
            Self::InvalidArgument,
            Self::InvalidCsrfToken,
            Self::Locked,
            Self::Logic,
            Self::Logout,
            Self::ProviderNotFound,
            Self::Runtime,
            Self::SessionUnavailable,
            Self::TokenNotFound,
            Self::TooManyLoginAttempts(None),
            Self::UnsupportedUser,
            Self::UserNotFound(None),
        ]
        .into_iter()
        .find(|class| class.name() == name.trim_start_matches('\\'))
    }

    /// The class and its parents: short names for this component's
    /// classes, `\`-prefixed names for PHP's.
    fn ancestry(&self) -> Vec<&'static str> {
        const RUNTIME: [&str; 3] = ["RuntimeException", "\\RuntimeException", "\\Exception"];
        const AUTHENTICATION: [&str; 4] = [
            "AuthenticationException",
            "RuntimeException",
            "\\RuntimeException",
            "\\Exception",
        ];
        let mut classes: Vec<&'static str> = match self {
            Self::Php(thrown) => {
                return Self::component_class(&thrown.class)
                    .map_or_else(|| php_ancestry(&thrown.class), |class| class.ancestry());
            }
            Self::Subclass(subclass) => return subclass.parent.ancestry(),
            Self::AccessDenied(_)
            | Self::Logout
            | Self::ExpiredSignature
            | Self::InvalidSignature => [&[self.short_name()][..], &RUNTIME].concat(),
            Self::Authentication => AUTHENTICATION.to_vec(),
            Self::AccountStatus => [&["AccountStatusException"][..], &AUTHENTICATION].concat(),
            Self::AccountExpired
            | Self::AuthenticationExpired
            | Self::CredentialsExpired
            | Self::CustomUserMessageAccountStatus(_)
            | Self::Disabled
            | Self::Locked => [
                &[self.short_name(), "AccountStatusException"][..],
                &AUTHENTICATION,
            ]
            .concat(),
            Self::UnsupportedUser => [
                &["UnsupportedUserException", "AuthenticationServiceException"][..],
                &AUTHENTICATION,
            ]
            .concat(),
            Self::InvalidArgument => vec![
                "InvalidArgumentException",
                "\\InvalidArgumentException",
                "\\LogicException",
                "\\Exception",
            ],
            Self::Logic => vec!["LogicException", "\\LogicException", "\\Exception"],
            #[cfg(feature = "http-foundation")]
            Self::LazyResponse(_) => vec!["LazyResponseException", "\\Exception"],
            Self::Runtime => RUNTIME.to_vec(),
            _ => [&[self.short_name()][..], &AUTHENTICATION].concat(),
        };
        classes.extend(["ExceptionInterface", "\\Throwable"]);
        classes
    }
}

/// The parents of one of PHP's own exception classes.
fn php_ancestry(class: &str) -> Vec<&'static str> {
    let chain: &[&'static str] = match class.trim_start_matches('\\') {
        "ArgumentCountError" => &["\\ArgumentCountError", "\\TypeError", "\\Error"],
        "TypeError" => &["\\TypeError", "\\Error"],
        "ValueError" => &["\\ValueError", "\\Error"],
        "Error" => &["\\Error"],
        "InvalidArgumentException" => &[
            "\\InvalidArgumentException",
            "\\LogicException",
            "\\Exception",
        ],
        "BadMethodCallException" => &[
            "\\BadMethodCallException",
            "\\BadFunctionCallException",
            "\\LogicException",
            "\\Exception",
        ],
        "LogicException" => &["\\LogicException", "\\Exception"],
        "RuntimeException" => &["\\RuntimeException", "\\Exception"],
        _ => &["\\Exception"],
    };
    let mut classes = chain.to_vec();
    classes.push("\\Throwable");
    classes
}

/// An exception security-core throws.
#[derive(Debug, Clone)]
pub struct Error {
    /// The class and its data.
    pub class: Class,
    /// `getMessage()`.
    pub message: String,
    /// `getCode()`.
    pub code: i64,
    /// `getPrevious()`.
    pub previous: Option<Box<Self>>,
    /// `getToken()` of an authentication exception.
    pub token: Option<TokenRef>,
    /// `getUser()` of an account status exception.
    pub user: Option<UserRef>,
}

impl Error {
    /// `new $class($message)`.
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
            token: None,
            user: None,
        }
    }

    /// `new AccessDeniedException($message)` (code 403).
    pub fn access_denied(message: impl Into<String>) -> Self {
        Self {
            code: 403,
            ..Self::new(Class::AccessDenied(Box::default()), message)
        }
    }

    /// `new CustomUserMessageAuthenticationException($message,
    /// $messageData)`.
    pub fn custom_user_message(message: impl Into<String>, data: PhpArray) -> Self {
        let message = message.into();
        Self::new(
            Class::CustomUserMessageAuthentication(Box::new(SafeMessage {
                key: message.clone(),
                data,
            })),
            message,
        )
    }

    /// PHP's `new $class($message)` for one of its own classes
    /// (`\InvalidArgumentException`, `\BadMethodCallException`, ...).
    pub fn php(class: &str, message: impl Into<String>) -> Self {
        let message = message.into();
        Self::new(
            Class::Php(Box::new(Thrown::new(class, message.as_str(), 0))),
            message,
        )
    }

    /// What PHP code threw, passed through.
    pub fn thrown(thrown: Thrown) -> Self {
        let message = thrown.message.to_string_lossy().into_owned();
        let code = thrown.code;
        Self {
            code,
            ..Self::new(Class::Php(Box::new(thrown)), message)
        }
    }

    /// `new LazyResponseException($response)`.
    #[cfg(feature = "http-foundation")]
    pub fn lazy_response(
        response: php2rs_compatibility_tools::value::Handle<
            symfony_http_foundation::response::Response,
        >,
    ) -> Self {
        Self::new(Class::LazyResponse(LazyResponse(response)), "")
    }

    /// `getResponse()` of a `LazyResponseException`.
    #[cfg(feature = "http-foundation")]
    pub fn lazy_response_of(
        &self,
    ) -> Option<
        &php2rs_compatibility_tools::value::Handle<symfony_http_foundation::response::Response>,
    > {
        match &self.class {
            Class::LazyResponse(LazyResponse(response)) => Some(response),
            _ => None,
        }
    }

    /// With `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// With `$code`.
    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// `$e instanceof $class`: a short name for this component's classes
    /// (`AuthenticationException`), a `\`-prefixed name for PHP's
    /// (`\RuntimeException`), or a fully qualified name.
    pub fn is_a(&self, class: &str) -> bool {
        let short = class
            .trim_start_matches('\\')
            .strip_prefix(NAMESPACE)
            .or_else(|| {
                class
                    .trim_start_matches('\\')
                    .strip_prefix(SIGNATURE_NAMESPACE)
                    .filter(|_| {
                        matches!(
                            self.class,
                            Class::ExpiredSignature | Class::InvalidSignature
                        )
                    })
            })
            .unwrap_or(class);
        let php = if class.contains('\\') && !class.starts_with('\\') && short == class {
            format!("\\{class}")
        } else {
            short.to_owned()
        };
        if let Class::Php(thrown) = &self.class
            && (thrown.class.trim_start_matches('\\') == class.trim_start_matches('\\')
                || object_is_a(thrown, class))
        {
            return true;
        }
        let mut parent = &self.class;
        while let Class::Subclass(subclass) = parent {
            let name = class.trim_start_matches('\\');
            if subclass.name == name || subclass.interfaces.contains(&name) {
                return true;
            }
            parent = &subclass.parent;
        }
        if matches!(parent, Class::ExpiredSignature | Class::InvalidSignature)
            && let Some(short) = class
                .trim_start_matches('\\')
                .strip_prefix(SIGNATURE_NAMESPACE)
        {
            return parent.ancestry().contains(&short);
        }
        self.class
            .ancestry()
            .iter()
            .any(|c| *c == short || *c == php)
    }

    /// `getUserIdentifier()` of a `UserNotFoundException`.
    pub fn user_identifier(&self) -> Option<String> {
        match &self.class {
            Class::UserNotFound(identifier) => identifier.clone(),
            Class::Php(thrown) => object_getter(thrown, "getUserIdentifier")?
                .to_php_string()
                .map(|identifier| identifier.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    /// `$e instanceof AuthenticationException`.
    pub fn is_authentication_exception(&self) -> bool {
        self.is_a("AuthenticationException")
    }

    /// `getMessageKey()` of an authentication exception.
    pub fn message_key(&self) -> String {
        message_key_of(&self.class)
    }

    /// `getMessageData()` of an authentication exception.
    pub fn message_data(&self) -> PhpArray {
        message_data_of(&self.class)
    }

    /// `setSafeMessage($messageKey, $messageData)` of a
    /// `CustomUserMessage*Exception`; nothing for another class.
    pub fn set_safe_message(&mut self, key: impl Into<String>, data: PhpArray) {
        if let Class::CustomUserMessageAccountStatus(safe)
        | Class::CustomUserMessageAuthentication(safe) = &mut self.class
        {
            safe.key = key.into();
            safe.data = data;
        }
    }

    /// `setToken($token)` of an authentication exception.
    pub fn set_token(&mut self, token: TokenRef) {
        self.token = Some(token);
    }

    /// The exception as PHP code sees it thrown.
    pub fn to_thrown(&self) -> Thrown {
        if let Class::Php(thrown) = &self.class {
            return (**thrown).clone();
        }
        let mut thrown = Thrown::new(self.class.name(), self.message.as_str(), self.code);
        thrown.previous = self
            .previous
            .as_ref()
            .map(|previous| Box::new(previous.to_thrown()));
        thrown
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::thrown(thrown)
    }
}

/// `$e instanceof $class` for the exception object that PHP code threw. A
/// short name is one of this component's classes.
fn object_is_a(thrown: &Thrown, class: &str) -> bool {
    thrown.object.as_ref().is_some_and(|object| {
        if class.contains('\\') {
            object.instance_of(class.trim_start_matches('\\'))
        } else {
            object.instance_of(&format!("{NAMESPACE}{class}"))
        }
    })
}

/// `$e->$getter()` for the exception object that PHP code threw, when it
/// has the method.
fn object_getter(thrown: &Thrown, getter: &str) -> Option<Value> {
    thrown.object.as_ref()?.call_method(getter, &[])?.ok()
}

/// `getMessageKey()` of an authentication exception of this class.
fn message_key_of(class: &Class) -> String {
    match class {
        Class::CustomUserMessageAccountStatus(safe)
        | Class::CustomUserMessageAuthentication(safe) => safe.key.clone(),
        Class::AccountExpired => "Account has expired.".to_owned(),
        Class::AuthenticationCredentialsNotFound => {
            "Authentication credentials could not be found.".to_owned()
        }
        Class::AuthenticationExpired => {
            "Authentication expired because your account information has changed.".to_owned()
        }
        Class::AuthenticationService | Class::UnsupportedUser => {
            "Authentication request could not be processed due to a system problem.".to_owned()
        }
        Class::BadCredentials => "Invalid credentials.".to_owned(),
        Class::CookieTheft => "Cookie has already been used by someone else.".to_owned(),
        Class::CredentialsExpired => "Credentials have expired.".to_owned(),
        Class::Disabled => "Account is disabled.".to_owned(),
        Class::InsufficientAuthentication => "Not privileged to request the resource.".to_owned(),
        Class::InvalidCsrfToken => "Invalid CSRF token.".to_owned(),
        Class::Locked => "Account is locked.".to_owned(),
        Class::ProviderNotFound => {
            "No authentication provider found to support the authentication token.".to_owned()
        }
        Class::SessionUnavailable => {
            "No session available, it either timed out or cookies are not enabled.".to_owned()
        }
        Class::TokenNotFound => "No token could be found.".to_owned(),
        Class::TooManyLoginAttempts(threshold) => match threshold {
            Some(threshold) if *threshold != 0 => format!(
                "Too many failed login attempts, please try again in %minutes% minute{}.",
                if *threshold > 1 { "s" } else { "" }
            ),
            _ => "Too many failed login attempts, please try again later.".to_owned(),
        },
        Class::UserNotFound(_) => "Username could not be found.".to_owned(),
        Class::Php(thrown) => match object_getter(thrown, "getMessageKey") {
            Some(key) => {
                ops::to_string(&key).map_or_default(|key| key.to_string_lossy().into_owned())
            }
            None => Class::component_class(&thrown.class)
                .as_ref()
                .map_or_else(|| message_key_of(&Class::Authentication), message_key_of),
        },
        Class::Subclass(subclass) => subclass
            .message_key
            .map_or_else(|| message_key_of(&subclass.parent), str::to_owned),
        _ => "An authentication exception occurred.".to_owned(),
    }
}

/// `getMessageData()` of an authentication exception of this class.
fn message_data_of(class: &Class) -> PhpArray {
    match class {
        Class::CustomUserMessageAccountStatus(safe)
        | Class::CustomUserMessageAuthentication(safe) => safe.data.clone(),
        Class::TooManyLoginAttempts(threshold) => {
            let mut data = PhpArray::new();
            data.insert("%minutes%", threshold.map_or(Value::Null, Value::Int));
            data.insert("%count%", threshold.map_or(Value::Null, Value::Int));
            data
        }
        Class::UserNotFound(identifier) => {
            let identifier = identifier.clone().map_or(Value::Null, Value::from);
            let mut data = PhpArray::new();
            data.insert("{{ username }}", identifier.clone());
            data.insert("{{ user_identifier }}", identifier);
            data
        }
        Class::Subclass(subclass) => message_data_of(&subclass.parent),
        Class::Php(thrown) => object_getter(thrown, "getMessageData")
            .and_then(|data| data.as_array().cloned())
            .or_else(|| {
                let class = Class::component_class(&thrown.class)?;
                Some(message_data_of(&class))
            })
            .unwrap_or_default(),
        _ => PhpArray::new(),
    }
}
