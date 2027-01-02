//! A security-core exception as a PHP object: what a request attribute or
//! the session holds (`SecurityRequestAttributes::AUTHENTICATION_ERROR`,
//! ...), with `serialize()` and `unserialize()` as the exception classes'
//! `__serialize()` and `__unserialize()` write and read them.
//!
//! An exception has the file and line it was thrown at; a Rust error has
//! none, so a new one serializes `''` and `0`, and an unserialized one
//! keeps what it read.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::authentication::token::token_interface::{token_of, token_value};
use crate::exception::{Class, Error, SafeMessage};
use crate::user::user_interface::{user_of, user_value};

/// The namespace of the exception classes.
const NAMESPACE: &str = "Symfony\\Component\\Security\\Core\\Exception\\";

/// How a class's `__serialize()` nests its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// `AuthenticationException`: `[$token, $code, $message, $file,
    /// $line]`.
    Authentication,
    /// `AccountStatusException`: `[$user, parent]`.
    AccountStatus,
    /// `CustomUserMessageAccountStatusException`: `[[$user, parent],
    /// $messageKey, $messageData]`.
    CustomAccountStatus,
    /// `CustomUserMessageAuthenticationException`: `[parent, $messageKey,
    /// $messageData]`.
    CustomAuthentication,
    /// `UserNotFoundException`: `[$identifier, parent]`.
    UserNotFound,
    /// `TooManyLoginAttemptsAuthenticationException`: `[$threshold,
    /// parent]`.
    TooManyLoginAttempts,
}

/// The class of an authentication exception and its layout, by the
/// class's short name.
fn class_named(short: &str) -> Option<(Class, Layout)> {
    Some(match short {
        "AuthenticationException" => (Class::Authentication, Layout::Authentication),
        "AuthenticationCredentialsNotFoundException" => (
            Class::AuthenticationCredentialsNotFound,
            Layout::Authentication,
        ),
        "AuthenticationServiceException" => (Class::AuthenticationService, Layout::Authentication),
        "BadCredentialsException" => (Class::BadCredentials, Layout::Authentication),
        "CookieTheftException" => (Class::CookieTheft, Layout::Authentication),
        "InsufficientAuthenticationException" => {
            (Class::InsufficientAuthentication, Layout::Authentication)
        }
        "InvalidCsrfTokenException" => (Class::InvalidCsrfToken, Layout::Authentication),
        "ProviderNotFoundException" => (Class::ProviderNotFound, Layout::Authentication),
        "SessionUnavailableException" => (Class::SessionUnavailable, Layout::Authentication),
        "TokenNotFoundException" => (Class::TokenNotFound, Layout::Authentication),
        "UnsupportedUserException" => (Class::UnsupportedUser, Layout::Authentication),
        "AccountStatusException" => (Class::AccountStatus, Layout::AccountStatus),
        "AccountExpiredException" => (Class::AccountExpired, Layout::AccountStatus),
        "AuthenticationExpiredException" => (Class::AuthenticationExpired, Layout::AccountStatus),
        "CredentialsExpiredException" => (Class::CredentialsExpired, Layout::AccountStatus),
        "DisabledException" => (Class::Disabled, Layout::AccountStatus),
        "LockedException" => (Class::Locked, Layout::AccountStatus),
        "CustomUserMessageAccountStatusException" => (
            Class::CustomUserMessageAccountStatus(Box::default()),
            Layout::CustomAccountStatus,
        ),
        "CustomUserMessageAuthenticationException" => (
            Class::CustomUserMessageAuthentication(Box::default()),
            Layout::CustomAuthentication,
        ),
        "UserNotFoundException" => (Class::UserNotFound(None), Layout::UserNotFound),
        "TooManyLoginAttemptsAuthenticationException" => (
            Class::TooManyLoginAttempts(None),
            Layout::TooManyLoginAttempts,
        ),
        _ => return None,
    })
}

/// The layout of a class. A class that extends an authentication exception
/// and does not write its own data has the layout of its parent.
fn layout_of(class: &Class) -> Option<Layout> {
    if let Class::Subclass(subclass) = class {
        return layout_of(&subclass.parent);
    }
    let name = class.name();
    class_named(name.strip_prefix(NAMESPACE)?).map(|(_, layout)| layout)
}

/// The short class names of the authentication exceptions, which
/// `unserialize()` reads with [`ExceptionObject::unserialize`].
pub const AUTHENTICATION_EXCEPTION_CLASSES: [&str; 21] = [
    "AuthenticationException",
    "AuthenticationCredentialsNotFoundException",
    "AuthenticationServiceException",
    "BadCredentialsException",
    "CookieTheftException",
    "InsufficientAuthenticationException",
    "InvalidCsrfTokenException",
    "ProviderNotFoundException",
    "SessionUnavailableException",
    "TokenNotFoundException",
    "UnsupportedUserException",
    "AccountStatusException",
    "AccountExpiredException",
    "AuthenticationExpiredException",
    "CredentialsExpiredException",
    "DisabledException",
    "LockedException",
    "CustomUserMessageAccountStatusException",
    "CustomUserMessageAuthenticationException",
    "UserNotFoundException",
    "TooManyLoginAttemptsAuthenticationException",
];

/// The exception object: `getMessage()`, `getCode()`, `getToken()`,
/// `getMessageKey()` and `getMessageData()` as methods, `instanceof` as
/// the exception's class chain.
#[derive(Debug, Clone)]
pub struct ExceptionObject {
    error: Error,
    class: String,
    file: PhpString,
    line: i64,
}

impl ExceptionObject {
    /// The object of an exception.
    pub fn new(error: Error) -> Self {
        let class = error.class.name();
        Self {
            error,
            class,
            file: PhpString::from(""),
            line: 0,
        }
    }

    /// The exception as a PHP value: the object that PHP code threw, when
    /// it is one.
    pub fn value(error: Error) -> Value {
        if let Class::Php(thrown) = &error.class
            && let Some(object) = &thrown.object
        {
            if let Some(token) = &error.token {
                drop(object.call_method("setToken", &[token_value(token)]));
            }
            return Value::Object(Arc::clone(object));
        }
        Value::new_object(Self::new(error))
    }

    /// The authentication exception that `value` is: one of this port, or an
    /// object of PHP-style code.
    pub fn exception_of(value: &Value) -> Option<Error> {
        if let Some(error) = Self::of(value) {
            return Some(error.clone());
        }
        let object = value.as_object()?;
        let class = format!("{NAMESPACE}AuthenticationException");
        object
            .instance_of(&class)
            .then(|| Error::thrown(Thrown::from_object(Arc::clone(object))))
    }

    /// The exception a PHP value holds, when it is one.
    pub fn of(value: &Value) -> Option<&Error> {
        let Value::Object(object) = value else {
            return None;
        };
        (&**object as &dyn PhpObject)
            .downcast_ref::<Self>()
            .map(|object| &object.error)
    }

    /// The exception.
    pub const fn error(&self) -> &Error {
        &self.error
    }

    /// `getFile()`.
    pub const fn file(&self) -> &PhpString {
        &self.file
    }

    /// `getLine()`.
    pub const fn line(&self) -> i64 {
        self.line
    }

    /// How the exception's class nests its data: `None` for a class that
    /// is not an authentication exception.
    fn layout(&self) -> Option<Layout> {
        layout_of(&self.error.class)
    }

    /// `AuthenticationException::__serialize()`.
    fn authentication_data(&self) -> PhpArray {
        PhpArray::list([
            self.error.token.as_ref().map_or(Value::Null, token_value),
            Value::Int(self.error.code),
            Value::from(self.error.message.as_str()),
            Value::String(self.file.clone()),
            Value::Int(self.line),
        ])
    }

    /// `AccountStatusException::__serialize()`.
    fn account_status_data(&self) -> PhpArray {
        PhpArray::list([
            self.error.user.as_ref().map_or(Value::Null, user_value),
            Value::Array(self.authentication_data()),
        ])
    }

    /// `__serialize()` of the exception's class: `None` for a class that
    /// is not an authentication exception.
    pub fn serialize_data(&self) -> Option<PhpArray> {
        let safe = |parent: PhpArray| {
            PhpArray::list([
                Value::Array(parent),
                Value::from(self.error.message_key().as_str()),
                Value::Array(self.error.message_data()),
            ])
        };
        Some(match self.layout()? {
            Layout::Authentication => self.authentication_data(),
            Layout::AccountStatus => self.account_status_data(),
            Layout::CustomAccountStatus => safe(self.account_status_data()),
            Layout::CustomAuthentication => safe(self.authentication_data()),
            Layout::UserNotFound => PhpArray::list([
                self.error
                    .user_identifier()
                    .map_or(Value::Null, |identifier| Value::from(identifier.as_str())),
                Value::Array(self.authentication_data()),
            ]),
            Layout::TooManyLoginAttempts => {
                let threshold = match &self.error.class {
                    Class::TooManyLoginAttempts(threshold) => *threshold,
                    _ => None,
                };
                PhpArray::list([
                    threshold.map_or(Value::Null, Value::Int),
                    Value::Array(self.authentication_data()),
                ])
            }
        })
    }

    /// `unserialize()` of an object of the authentication exception class
    /// `$class`: a new exception, then `__unserialize($data)`.
    ///
    /// # Errors
    ///
    /// `\BadMethodCallException` when a string slot holds a `\Stringable`
    /// object (a forged payload), and `\Error` for a class that is not an
    /// authentication exception.
    pub fn unserialize(class: &str, data: &PhpArray) -> Result<Self, Error> {
        let short = class.trim_start_matches('\\').strip_prefix(NAMESPACE);
        let Some((class_value, layout)) = short.and_then(class_named) else {
            return Err(Error::php(
                "Error",
                format!("{class} is not an authentication exception"),
            ));
        };
        Self::new(Error::new(class_value, "")).read(layout, data)
    }

    /// `unserialize()` of an object of a class of another crate that extends
    /// an authentication exception ([`Class::Subclass`]): `exception` is a
    /// new exception of this class.
    ///
    /// # Errors
    ///
    /// As [`Self::unserialize`].
    pub fn unserialize_subclass(exception: Error, data: &PhpArray) -> Result<Self, Error> {
        let object = Self::new(exception);
        let Some(layout) = object.layout() else {
            return Err(Error::php(
                "Error",
                format!("{} is not an authentication exception", object.class),
            ));
        };
        object.read(layout, data)
    }

    /// `__unserialize($data)` of the exception's class.
    fn read(self, layout: Layout, data: &PhpArray) -> Result<Self, Error> {
        let mut object = self;
        match layout {
            Layout::Authentication => object.unserialize_authentication(data)?,
            Layout::AccountStatus => object.unserialize_account_status(data)?,
            Layout::CustomAccountStatus | Layout::CustomAuthentication => {
                if stringable(data, 1) {
                    let short = if layout == Layout::CustomAccountStatus {
                        "CustomUserMessageAccountStatusException"
                    } else {
                        "CustomUserMessageAuthenticationException"
                    };
                    return Err(cannot_unserialize(short));
                }
                let parent = array_at(data, 0);
                if layout == Layout::CustomAccountStatus {
                    object.unserialize_account_status(&parent)?;
                } else {
                    object.unserialize_authentication(&parent)?;
                }
                let key = to_text(&at(data, 1));
                let message_data = match at(data, 2) {
                    Value::Array(data) => data,
                    _ => PhpArray::new(),
                };
                if let Class::CustomUserMessageAccountStatus(safe)
                | Class::CustomUserMessageAuthentication(safe) = &mut object.error.class
                {
                    **safe = SafeMessage {
                        key,
                        data: message_data,
                    };
                }
            }
            Layout::UserNotFound => {
                if stringable(data, 0) {
                    return Err(cannot_unserialize("UserNotFoundException"));
                }
                let identifier = match at(data, 0) {
                    Value::Null => None,
                    value => Some(to_text(&value)),
                };
                object.error.class = Class::UserNotFound(identifier);
                object.unserialize_authentication(&array_at(data, 1))?;
            }
            Layout::TooManyLoginAttempts => {
                let threshold = match at(data, 0) {
                    Value::Int(threshold) => Some(threshold),
                    _ => None,
                };
                object.error.class = Class::TooManyLoginAttempts(threshold);
                object.unserialize_authentication(&array_at(data, 1))?;
            }
        }
        Ok(object)
    }

    /// `AuthenticationException::__unserialize($data)`.
    fn unserialize_authentication(&mut self, data: &PhpArray) -> Result<(), Error> {
        if stringable(data, 2) || stringable(data, 3) {
            return Err(cannot_unserialize("AuthenticationException"));
        }
        self.error.token = token_of(&at(data, 0));
        self.error.code = php2rs_compatibility_tools::value::ops::to_int(&at(data, 1));
        self.error.message = to_text(&at(data, 2));
        self.file = match at(data, 3) {
            Value::String(file) => file,
            _ => PhpString::from(""),
        };
        self.line = php2rs_compatibility_tools::value::ops::to_int(&at(data, 4));
        Ok(())
    }

    /// `AccountStatusException::__unserialize($data)`.
    fn unserialize_account_status(&mut self, data: &PhpArray) -> Result<(), Error> {
        self.error.user = user_of(&at(data, 0));
        self.unserialize_authentication(&array_at(data, 1))
    }
}

/// `$data[$index] ?? null`.
fn at(data: &PhpArray, index: i64) -> Value {
    data.get(&Key::Int(index)).cloned().unwrap_or(Value::Null)
}

/// The parent data at `$data[$index]`.
fn array_at(data: &PhpArray, index: i64) -> PhpArray {
    match at(data, index) {
        Value::Array(data) => data,
        _ => PhpArray::new(),
    }
}

/// `($data[$index] ?? null) instanceof \Stringable`.
fn stringable(data: &PhpArray, index: i64) -> bool {
    matches!(at(data, index), Value::Object(object) if object.is_stringable() || object.instance_of("Stringable"))
}

/// A scalar as text (what a string property holds).
fn to_text(value: &Value) -> String {
    match value {
        Value::Object(_) | Value::Array(_) => String::new(),
        value => php2rs_compatibility_tools::value::ops::to_string(value)
            .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned()),
    }
}

/// `new \BadMethodCallException('Cannot unserialize '.self::class)`.
fn cannot_unserialize(short: &str) -> Error {
    Error::php(
        "BadMethodCallException",
        format!("Cannot unserialize {NAMESPACE}{short}"),
    )
}

impl PhpObject for ExceptionObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        self.serialize_data()
    }

    fn instance_of(&self, class: &str) -> bool {
        // `is_a()` reads a name without a namespace as a short name of
        // this component.
        let name = class.trim_start_matches('\\');
        name == "Throwable"
            || name == "Stringable"
            || self.error.is_a(name)
            || self.error.is_a(&format!("\\{name}"))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec![
            "getMessage".to_owned(),
            "getCode".to_owned(),
            "getFile".to_owned(),
            "getLine".to_owned(),
        ];
        let layout = self.layout();
        if layout.is_some() {
            methods.extend(["getToken", "getMessageKey", "getMessageData"].map(str::to_owned));
        }
        if matches!(
            layout,
            Some(Layout::AccountStatus | Layout::CustomAccountStatus)
        ) {
            methods.push("getUser".to_owned());
        }
        if layout == Some(Layout::UserNotFound) {
            methods.push("getUserIdentifier".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let authentication = self.layout().is_some();
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::String(PhpString::from(self.error.message.as_str())),
            "getcode" => Value::Int(self.error.code),
            "getfile" => Value::String(self.file.clone()),
            "getline" => Value::Int(self.line),
            "gettoken" if authentication => {
                self.error.token.as_ref().map_or(Value::Null, token_value)
            }
            "getmessagekey" if authentication => Value::from(self.error.message_key().as_str()),
            "getmessagedata" if authentication => Value::Array(self.error.message_data()),
            "getuser"
                if matches!(
                    self.layout(),
                    Some(Layout::AccountStatus | Layout::CustomAccountStatus)
                ) =>
            {
                self.error.user.as_ref().map_or(Value::Null, user_value)
            }
            "getuseridentifier" if self.layout() == Some(Layout::UserNotFound) => self
                .error
                .user_identifier()
                .map_or(Value::Null, |identifier| Value::from(identifier.as_str())),
            _ => return None,
        }))
    }
}
