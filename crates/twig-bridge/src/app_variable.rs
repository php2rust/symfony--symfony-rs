//! Port of Symfony\Bridge\Twig\AppVariable.php: the `app` global of
//! templates (the request, the session and its flash messages, the
//! environment, the debug flag, the enabled locales, the current route).
//!
//! As a PHP object ([`PhpObject`]), `app` gives templates its getters of
//! values (`app.environment`, `app.debug`, `app.enabled_locales`,
//! `app.current_route`, `app.current_route_parameters`, `app.flashes`),
//! `app.request` (a [`RequestObject`]), `app.session` (a
//! [`SessionObject`]), `app.token`, `app.user` and `app.locale`, and a
//! container its setters.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge AppVariable.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::request_stack_object::{self, RequestStackObject};
use symfony_http_foundation::session::session_interface::SessionInterface;
use symfony_http_foundation::session_object::SessionObject;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::storage::token_storage::token_storage_of;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_interface::user_value;
use symfony_translation::locale_switcher::{self, LocaleSwitcher, LocaleSwitcherObject};

/// What `AppVariable`'s getters throw.
#[derive(Debug)]
pub enum Error {
    /// A `\RuntimeException`: the variable's service was not set.
    Runtime(String),
    /// An exception of the request or the session.
    Http(HttpError),
    /// An exception of the token storage.
    Security(symfony_security_core::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Runtime(message) => f.write_str(message),
            Self::Http(error) => error.fmt(f),
            Self::Security(error) => f.write_str(&error.message),
        }
    }
}

impl std::error::Error for Error {}

impl From<HttpError> for Error {
    fn from(error: HttpError) -> Self {
        Self::Http(error)
    }
}

fn not_available(name: &str) -> Error {
    Error::Runtime(format!("The \"app.{name}\" variable is not available."))
}

#[derive(Default)]
struct State {
    token_storage: Option<Arc<dyn TokenStorageInterface>>,
    request_stack: Option<RequestStack>,
    environment: Option<String>,
    debug: Option<bool>,
    enabled_locales: Option<PhpArray>,
    locale_switcher: Option<Arc<LocaleSwitcher>>,
}

/// `Symfony\Bridge\Twig\AppVariable`. Its setters take `&self`, as a
/// container calls them on the shared service.
#[derive(Debug, Default)]
pub struct AppVariable {
    state: Mutex<State>,
}

impl AppVariable {
    /// `Symfony\Bridge\Twig\AppVariable`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\AppVariable";

    /// `new AppVariable()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setTokenStorage($tokenStorage)`.
    pub fn set_token_storage(&self, token_storage: Arc<dyn TokenStorageInterface>) {
        self.state().token_storage = Some(token_storage);
    }

    /// `setRequestStack($requestStack)`.
    pub fn set_request_stack(&self, request_stack: RequestStack) {
        self.state().request_stack = Some(request_stack);
    }

    /// `setEnvironment($environment)`.
    pub fn set_environment(&self, environment: &str) {
        self.state().environment = Some(environment.to_owned());
    }

    /// `setDebug($debug)`.
    pub fn set_debug(&self, debug: bool) {
        self.state().debug = Some(debug);
    }

    /// `setLocaleSwitcher($localeSwitcher)`.
    pub fn set_locale_switcher(&self, locale_switcher: Arc<LocaleSwitcher>) {
        self.state().locale_switcher = Some(locale_switcher);
    }

    /// `getLocale()`: the locale switcher's locale.
    ///
    /// # Errors
    ///
    /// The `\RuntimeException` when no locale switcher was set.
    pub fn get_locale(&self) -> Result<String, Error> {
        self.state()
            .locale_switcher
            .as_ref()
            .map(|switcher| switcher.get_locale())
            .ok_or_else(|| not_available("locale"))
    }

    /// `setEnabledLocales($enabledLocales)`: the locales that are not `''`
    /// as strings, renumbered.
    pub fn set_enabled_locales(&self, enabled_locales: &PhpArray) {
        let kept = enabled_locales
            .values()
            .filter(|l| l.to_php_string().is_none_or(|s| !s.as_bytes().is_empty()))
            .cloned();
        self.state().enabled_locales = Some((0_i64..).map(Key::Int).zip(kept).collect());
    }

    fn request_stack(&self, name: &str) -> Result<RequestStack, Error> {
        self.state()
            .request_stack
            .clone()
            .ok_or_else(|| not_available(name))
    }

    fn token_storage(&self, name: &str) -> Result<Arc<dyn TokenStorageInterface>, Error> {
        self.state()
            .token_storage
            .clone()
            .ok_or_else(|| not_available(name))
    }

    /// `getToken()`: the current token.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` when the token storage is not available.
    pub fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        self.token_storage("token")?
            .get_token()
            .map_err(Error::Security)
    }

    /// `getUser()`: the current user.
    ///
    /// # Errors
    ///
    /// A `\RuntimeException` when the token storage is not available.
    pub fn get_user(&self) -> Result<Option<UserRef>, Error> {
        Ok(self
            .token_storage("user")?
            .get_token()
            .map_err(Error::Security)?
            .and_then(|token| token.get_user()))
    }

    /// `getRequest()`.
    pub fn get_request(&self) -> Result<Option<RequestHandle>, Error> {
        Ok(self.request_stack("request")?.get_current_request())
    }

    /// `getSession()`: the request's session, if it has one.
    pub fn get_session(&self) -> Result<Option<Arc<dyn SessionInterface>>, Error> {
        self.request_stack("session")?;
        let Some(request) = self.get_request()? else {
            return Ok(None);
        };

        if !request.with(|r| r.has_session(false)) {
            return Ok(None);
        }
        Ok(Some(request.with_mut(Request::get_session)?))
    }

    /// `getEnvironment()`.
    pub fn get_environment(&self) -> Result<String, Error> {
        self.state()
            .environment
            .clone()
            .ok_or_else(|| not_available("environment"))
    }

    /// `getDebug()`.
    pub fn get_debug(&self) -> Result<bool, Error> {
        self.state().debug.ok_or_else(|| not_available("debug"))
    }

    /// `getEnabled_locales()`.
    pub fn get_enabled_locales(&self) -> Result<PhpArray, Error> {
        self.state()
            .enabled_locales
            .clone()
            .ok_or_else(|| not_available("enabled_locales"))
    }

    /// `getFlashes($types)`: all the flash messages (`null`, `''` or
    /// `[]`), those of a type (a string), or those of each type (an
    /// array, by type); `[]` without a session that has a flash bag.
    pub fn get_flashes(&self, types: &Value) -> Result<PhpArray, Error> {
        let request = match self.get_request() {
            Ok(request) => request,
            Err(Error::Runtime(_)) => return Ok(PhpArray::new()),
            Err(error) => return Err(error),
        };
        let Some(request) = request.filter(|request| request.with(|r| r.has_session(false))) else {
            return Ok(PhpArray::new());
        };

        // A session with no cookie and no id is new, so it has no flash messages and there is no need to start it
        if (!request.with(|r| r.has_session(true))
            || request.with_mut(Request::get_session)?.get_id().is_empty())
            && !request.with_mut(Request::has_previous_session)?
        {
            return Ok(PhpArray::new());
        }

        let session = request.with_mut(Request::get_session)?;
        let Some(session) = session.as_flash_bag_aware() else {
            return Ok(PhpArray::new());
        };
        let flash_bag = session.get_flash_bag()?;

        match types {
            Value::Null => Ok(flash_bag.all()?),
            Value::String(s) if s.as_bytes().is_empty() => Ok(flash_bag.all()?),
            Value::Array(a) if a.is_empty() => Ok(flash_bag.all()?),
            Value::Array(types) => {
                let mut result = PhpArray::new();
                for kind in types.values() {
                    let name = kind.to_php_string().unwrap_or_default();
                    let messages = flash_bag
                        .get(&String::from_utf8_lossy(name.as_bytes()), PhpArray::new())?;
                    result.insert(Key::from_bytes(name.as_bytes()), Value::Array(messages));
                }
                Ok(result)
            }
            other => {
                let name = other.to_php_string().unwrap_or_default();
                Ok(flash_bag.get(&String::from_utf8_lossy(name.as_bytes()), PhpArray::new())?)
            }
        }
    }

    /// `getCurrent_route()`: the request's `_route` attribute.
    pub fn get_current_route(&self) -> Result<Value, Error> {
        self.request_stack("current_route")?;
        Ok(self.get_request()?.map_or(Value::Null, |r| {
            r.with(|r| r.attributes().get("_route", Value::Null))
        }))
    }

    /// `getCurrent_route_parameters()`: the request's `_route_params`
    /// attribute, or `[]`.
    pub fn get_current_route_parameters(&self) -> Result<Value, Error> {
        self.request_stack("current_route_parameters")?;
        let parameters = self.get_request()?.map_or(Value::Null, |r| {
            r.with(|r| r.attributes().get("_route_params", Value::Null))
        });
        Ok(match parameters {
            Value::Null => Value::Array(PhpArray::new()),
            parameters => parameters,
        })
    }
}

/// An error as the exception PHP throws.
fn thrown(error: Error) -> Thrown {
    match error {
        Error::Runtime(message) => Thrown::new("RuntimeException", PhpString::from(message), 0),
        Error::Http(error) => {
            Thrown::new("RuntimeException", PhpString::from(error.to_string()), 0)
        }
        Error::Security(error) => error.to_thrown(),
    }
}

impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("State")
            .field("token_storage", &self.token_storage.is_some())
            .field("environment", &self.environment)
            .field("debug", &self.debug)
            .finish_non_exhaustive()
    }
}

impl PhpObject for AppVariable {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "setTokenStorage",
            "getToken",
            "getUser",
            "setRequestStack",
            "setEnvironment",
            "setDebug",
            "setLocaleSwitcher",
            "setEnabledLocales",
            "getRequest",
            "getSession",
            "getEnvironment",
            "getDebug",
            "getLocale",
            "getEnabled_locales",
            "getFlashes",
            "getCurrent_route",
            "getCurrent_route_parameters",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first().cloned().unwrap_or(Value::Null);
        let result = match name.to_ascii_lowercase().as_str() {
            "settokenstorage" => match token_storage_of(&argument) {
                Some(storage) => {
                    self.set_token_storage(storage);
                    Ok(Value::Null)
                }
                None => {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        PhpString::from(format!(
                            "{}::setTokenStorage(): Argument #1 ($tokenStorage) must be of type Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface, {} given",
                            Self::CLASS,
                            argument.debug_type()
                        )),
                        0,
                    )));
                }
            },
            "gettoken" => self
                .get_token()
                .map(|token| token.map_or(Value::Null, |token| token_value(&token))),
            "getsession" => self
                .get_session()
                .map(|session| session.map_or(Value::Null, SessionObject::value)),
            "getuser" => self
                .get_user()
                .map(|user| user.map_or(Value::Null, |user| user_value(&user))),
            "setrequeststack" => match RequestStackObject::stack(&argument) {
                Some(stack) => {
                    self.set_request_stack(stack);
                    Ok(Value::Null)
                }
                None => {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        PhpString::from(format!(
                            "{}::setRequestStack(): Argument #1 ($requestStack) must be of type {}, {} given",
                            Self::CLASS,
                            request_stack_object::CLASS,
                            argument.debug_type()
                        )),
                        0,
                    )));
                }
            },
            "setenvironment" => {
                let environment = argument.to_php_string().unwrap_or_default();
                self.set_environment(&String::from_utf8_lossy(environment.as_bytes()));
                Ok(Value::Null)
            }
            "setdebug" => {
                self.set_debug(argument.is_truthy());
                Ok(Value::Null)
            }
            "setlocaleswitcher" => match LocaleSwitcherObject::of(&argument) {
                Some(switcher) => {
                    self.set_locale_switcher(switcher);
                    Ok(Value::Null)
                }
                None => {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        PhpString::from(format!(
                            "{}::setLocaleSwitcher(): Argument #1 ($localeSwitcher) must be of type {}, {} given",
                            Self::CLASS,
                            locale_switcher::CLASS,
                            argument.debug_type()
                        )),
                        0,
                    )));
                }
            },
            "setenabledlocales" => {
                if let Value::Array(locales) = &argument {
                    self.set_enabled_locales(locales);
                }
                Ok(Value::Null)
            }
            "getrequest" => self
                .get_request()
                .map(|r| r.map_or(Value::Null, RequestObject::value)),
            "getenvironment" => self
                .get_environment()
                .map(|e| Value::String(PhpString::from(e))),
            "getdebug" => self.get_debug().map(Value::Bool),
            "getlocale" => self.get_locale().map(|l| Value::String(PhpString::from(l))),
            "getenabled_locales" => self.get_enabled_locales().map(Value::Array),
            "getflashes" => self.get_flashes(&argument).map(Value::Array),
            "getcurrent_route" => self.get_current_route(),
            "getcurrent_route_parameters" => self.get_current_route_parameters(),
            _ => return None,
        };
        Some(result.map_err(thrown))
    }
}
