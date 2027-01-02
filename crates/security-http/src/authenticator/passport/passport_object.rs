//! A passport and its badges as PHP values, for a listener that is a PHP
//! object: `$event->getPassport()->getBadge(UserBadge::class)`. An
//! application's own badge is a PHP object with `isResolved()`. An
//! authenticator of an application makes them with [`construct`].
//!
//! Not there: `setUserLoader()` and `getUserLoader()` of the user badge, and
//! `getPasswordUpgrader()` of the password upgrade badge.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_security_core::exception::{Class, Error};
use symfony_security_core::user::UserRef;
use symfony_security_core::user::user_interface::{user_of, user_value};

use super::Passport;
use super::badge::user_badge::{IdentifierNormalizer, UserLoader};
use super::badge::{
    AuthenticationMethodBadge, BadgeInterface, BadgeRef, CsrfTokenBadge, PasswordUpgradeBadge,
    RememberMeBadge, UserBadge, authentication_method_badge, csrf_token_badge, downcast,
    remember_me_badge, user_badge,
};
use super::credentials::{
    CustomCredentials, PasswordCredentials, custom_credentials, password_credentials,
};

/// `Passport::class`.
pub const PASSPORT: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Passport";

/// `SelfValidatingPassport::class`.
pub const SELF_VALIDATING_PASSPORT: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\SelfValidatingPassport";

/// `BadgeInterface::class`.
pub const BADGE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Badge\\BadgeInterface";

/// `CredentialsInterface::class`.
pub const CREDENTIALS_INTERFACE: &str = "Symfony\\Component\\Security\\Http\\Authenticator\\Passport\\Credentials\\CredentialsInterface";

const PASSPORT_METHODS: [&str; 8] = [
    "getUser",
    "addBadge",
    "hasBadge",
    "getBadge",
    "getBadges",
    "setAttribute",
    "getAttribute",
    "getAttributes",
];

/// The name that `methods` has for the method `name`.
pub(crate) fn known(methods: &[&'static str], name: &str) -> Option<&'static str> {
    let found = methods.iter().find(|own| own.eq_ignore_ascii_case(name));
    found.copied()
}

/// The argument `position` as a string; `None` for null or no argument.
pub(crate) fn text(arguments: &[Value], position: usize) -> Option<String> {
    let given = arguments.get(position).filter(|given| !given.is_null())?;
    let text = given.to_php_string()?;
    Some(text.to_string_lossy().into_owned())
}

/// PHP's error for an argument of another type.
pub(crate) fn wrong_type(
    method: &str,
    (position, parameter, expected): (usize, &str, &str),
    arguments: &[Value],
) -> Thrown {
    let given = arguments.get(position).unwrap_or(&Value::Null);
    let position = position + 1;
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${parameter}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// A passport as a PHP value. The event that gives it takes the passport
/// back when its listener is done.
#[derive(Clone)]
pub struct PassportObject(Arc<Mutex<Passport>>);

impl PassportObject {
    /// The object of `passport`.
    pub fn new(passport: Passport) -> Self {
        Self(Arc::new(Mutex::new(passport)))
    }

    /// The passport, as the calls left it.
    pub fn passport(&self) -> MutexGuard<'_, Passport> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let name_of = || text(arguments, 0).unwrap_or_default();
        Ok(match name {
            "getUser" => {
                let user = self.passport().get_user();
                user_value(&user.map_err(|error| error.to_thrown())?)
            }
            "addBadge" => {
                let Some(badge) = BadgeObject::badge(arguments.first()) else {
                    return Err(wrong_type(
                        &format!("{PASSPORT}::{name}"),
                        (0, "badge", BADGE_INTERFACE),
                        arguments,
                    ));
                };
                self.passport()
                    .add_badge(badge, text(arguments, 1).as_deref());
                Value::new_object(self.clone())
            }
            "hasBadge" => self.passport().has_badge(&name_of()).into(),
            "getBadge" => {
                let passport = self.passport();
                let badge = passport.get_badge(&name_of());
                badge.map_or(Value::Null, BadgeObject::value)
            }
            "getBadges" => {
                let mut badges = PhpArray::new();
                for (class, badge) in self.passport().get_badges() {
                    badges.insert(class.as_str(), BadgeObject::value(badge));
                }
                badges.into()
            }
            "setAttribute" => {
                let value = arguments.get(1).cloned().unwrap_or_default();
                self.passport().set_attribute(&name_of(), value);
                Value::Null
            }
            "getAttribute" => {
                let default = arguments.get(1).cloned().unwrap_or_default();
                self.passport().get_attribute(&name_of(), default)
            }
            _ => self.passport().get_attributes().clone().into(),
        })
    }
}

impl fmt::Debug for PassportObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PassportObject")
    }
}

impl PhpObject for PassportObject {
    fn class(&self) -> &str {
        if self.passport().is_self_validating() {
            SELF_VALIDATING_PASSPORT
        } else {
            PASSPORT
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        PASSPORT_METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = known(&PASSPORT_METHODS, name)?;
        Some(self.call(name, arguments))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(PASSPORT) || class.eq_ignore_ascii_case(self.class())
    }
}

/// `new $class(...$arguments)` of a passport, a badge or credentials;
/// `None` for another class.
///
/// # Errors
///
/// What the constructor throws.
pub fn construct(class: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
    let given = |position: usize| arguments.get(position).filter(|given| !given.is_null());
    let string = |position: usize| text(arguments, position).unwrap_or_default();
    let array = |position: usize| given(position).and_then(Value::as_array).cloned();
    let badge: BadgeRef = match class {
        PASSPORT | SELF_VALIDATING_PASSPORT => return Some(new_passport(class, arguments)),
        user_badge::CLASS => {
            let loader = given(1).cloned().map(user_loader);
            let normalizer = given(3).cloned().map(identifier_normalizer);
            match UserBadge::new(&string(0), loader, array(2), normalizer) {
                Ok(badge) => Arc::new(badge),
                Err(error) => return Some(Err(error.to_thrown())),
            }
        }
        csrf_token_badge::CLASS => Arc::new(CsrfTokenBadge::new(string(0), text(arguments, 1))),
        authentication_method_badge::CLASS => {
            let methods = (0..arguments.len()).filter_map(|position| text(arguments, position));
            match AuthenticationMethodBadge::new(methods) {
                Ok(badge) => Arc::new(badge),
                Err(error) => return Some(Err(error.to_thrown())),
            }
        }
        remember_me_badge::CLASS => Arc::new(RememberMeBadge::new(array(0).unwrap_or_default())),
        password_credentials::CLASS => Arc::new(PasswordCredentials::new(string(0))),
        custom_credentials::CLASS => {
            let checker = given(0).cloned().unwrap_or_default();
            let check = move |credentials: &Value, user: &UserRef| {
                Ok(call(&checker, &[credentials.clone(), user_value(user)])?)
            };
            let credentials = given(1).cloned().unwrap_or_default();
            Arc::new(CustomCredentials::new(check, credentials))
        }
        _ => return None,
    };
    Some(Ok(BadgeObject::value(&badge)))
}

/// `new Passport($userBadge, $credentials, $badges)` and
/// `new SelfValidatingPassport($userBadge, $badges)`.
fn new_passport(class: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let method = format!("{class}::__construct");
    let badge = |position: usize, parameter: &str, expected: &str| {
        BadgeObject::badge(arguments.get(position))
            .filter(|_| {
                let object = arguments[position].as_object();
                object.is_some_and(|object| object.instance_of(expected))
            })
            .ok_or_else(|| wrong_type(&method, (position, parameter, expected), arguments))
    };
    let user_badge = badge(0, "userBadge", user_badge::CLASS)?;
    let mut passport = Passport::empty(class == SELF_VALIDATING_PASSPORT);
    passport.add_badge(user_badge, None);
    if class == PASSPORT {
        passport.add_badge(badge(1, "credentials", CREDENTIALS_INTERFACE)?, None);
    }
    let badges = arguments.get(if class == PASSPORT { 2 } else { 1 });
    let badges = badges.and_then(Value::as_array);
    for given in badges.into_iter().flat_map(PhpArray::values) {
        let badge = BadgeObject::badge(Some(given)).ok_or_else(|| {
            let given = std::slice::from_ref(given);
            wrong_type(
                &format!("{PASSPORT}::addBadge"),
                (0, "badge", BADGE_INTERFACE),
                given,
            )
        })?;
        passport.add_badge(badge, None);
    }
    Ok(Value::new_object(PassportObject::new(passport)))
}

/// `$callable(...$arguments)` of a closure, an object with `__invoke()` or
/// `[$object, 'method']`.
fn call(callable: &Value, arguments: &[Value]) -> Result<Value, Thrown> {
    let method = callable.as_array().and_then(|pair| {
        let method = pair.get(&1.into())?.to_php_string()?;
        let object = pair.get(&0.into())?.as_object()?;
        Some((object, method.to_string_lossy().into_owned()))
    });
    let called = match (method, callable.as_object()) {
        (Some((object, method)), _) => object.call_method(&method, arguments),
        (None, Some(object)) => object.call_method("__invoke", arguments),
        (None, None) => None,
    };
    called.unwrap_or_else(|| Err(Thrown::new("Error", "Value not callable", 0)))
}

/// `$userLoader` of a user badge.
fn user_loader(loader: Value) -> UserLoader {
    Arc::new(move |identifier, attributes| {
        let arguments: Vec<Value> = std::iter::once(identifier.into())
            .chain(attributes.cloned().map(Value::from))
            .collect();
        let user = call(&loader, &arguments)?;
        if user.is_null() {
            return Ok(None);
        }
        user_of(&user).map(Some).ok_or_else(|| {
            let given = user.debug_type();
            let message =
                format!("The user provider must return a UserInterface object, \"{given}\" given.");
            Error::new(Class::AuthenticationService, message)
        })
    })
}

/// `$identifierNormalizer` of a user badge.
fn identifier_normalizer(normalizer: Value) -> IdentifierNormalizer {
    Arc::new(move |identifier| {
        let normalized = call(&normalizer, &[identifier.into()]);
        text(&[normalized.unwrap_or_default()], 0).unwrap_or_default()
    })
}

/// A badge of the port as a PHP value.
#[derive(Debug)]
struct BadgeObject(BadgeRef);

/// A badge that is a PHP object: a badge class of an application.
#[derive(Debug)]
struct PhpBadge(Object);

impl BadgeInterface for PhpBadge {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn is_resolved(&self) -> bool {
        let resolved = self.0.call_method("isResolved", &[]);
        matches!(resolved, Some(Ok(resolved)) if resolved.is_truthy())
    }
}

impl BadgeObject {
    fn value(badge: &BadgeRef) -> Value {
        downcast::<PhpBadge>(badge).map_or_else(
            || Value::new_object(Self(Arc::clone(badge))),
            |own| Value::Object(Arc::clone(&own.0)),
        )
    }

    fn badge(value: Option<&Value>) -> Option<BadgeRef> {
        let object = value?.as_object()?;
        if let Some(known) = object.downcast_ref::<Self>() {
            return Some(Arc::clone(&known.0));
        }
        let is_badge = object.instance_of(BADGE_INTERFACE);
        is_badge.then(|| Arc::new(PhpBadge(Arc::clone(object))) as BadgeRef)
    }

    /// The methods of the badge's own class.
    fn own(&self, name: &str) -> Option<Result<Value, Thrown>> {
        let badge = &self.0;
        let string = |found: Option<&str>| found.map_or(Value::Null, Value::from);
        if let Some(badge) = downcast::<UserBadge>(badge) {
            return Some(
                match known(&["getUserIdentifier", "getAttributes", "getUser"], name)? {
                    "getUserIdentifier" => badge.get_user_identifier().map(Value::from),
                    "getUser" => badge.get_user().map(|user| user_value(&user)),
                    _ => Ok(badge
                        .get_attributes()
                        .cloned()
                        .map_or(Value::Null, Value::from)),
                },
            )
            .map(|result| result.map_err(|error| error.to_thrown()));
        }
        if let Some(badge) = downcast::<CsrfTokenBadge>(badge) {
            return Some(Ok(
                match known(&["getCsrfTokenId", "getCsrfToken", "markResolved"], name)? {
                    "getCsrfTokenId" => badge.get_csrf_token_id().into(),
                    "getCsrfToken" => string(badge.get_csrf_token()),
                    _ => {
                        badge.mark_resolved();
                        Value::Null
                    }
                },
            ));
        }
        if let Some(badge) = downcast::<PasswordCredentials>(badge) {
            if known(&["getPassword", "markResolved"], name)? == "markResolved" {
                badge.mark_resolved();
                return Some(Ok(Value::Null));
            }
            let password = badge.get_password();
            return Some(password.map(Value::from).map_err(|error| error.to_thrown()));
        }
        if let Some(badge) = downcast::<PasswordUpgradeBadge>(badge) {
            known(&["getAndErasePlaintextPassword"], name)?;
            let password = badge.get_and_erase_plaintext_password();
            return Some(password.map(Value::from).map_err(|error| error.to_thrown()));
        }
        let remember = downcast::<RememberMeBadge>(badge)?;
        match known(&["enable", "disable", "isEnabled"], name)? {
            "enable" => remember.enable(),
            "disable" => remember.disable(),
            _ => return Some(Ok(remember.is_enabled().into())),
        };
        Some(Ok(Self::value(badge)))
    }
}

impl PhpObject for BadgeObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        if let Some(badge) = downcast::<RememberMeBadge>(&self.0) {
            properties.insert("parameters", badge.parameters.clone().into());
        }
        properties
    }

    fn methods(&self) -> Vec<String> {
        let own: &[&str] = match self.class() {
            super::badge::user_badge::CLASS => &["getUserIdentifier", "getAttributes", "getUser"],
            super::badge::csrf_token_badge::CLASS => {
                &["getCsrfTokenId", "getCsrfToken", "markResolved"]
            }
            super::badge::password_upgrade_badge::CLASS => &["getAndErasePlaintextPassword"],
            super::badge::remember_me_badge::CLASS => &["enable", "disable", "isEnabled"],
            password_credentials::CLASS => &["getPassword", "markResolved"],
            _ => &[],
        };
        let all = std::iter::once(&"isResolved").chain(own);
        all.map(|name| (*name).to_owned()).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("isResolved") {
            return Some(Ok(self.0.is_resolved().into()));
        }
        self.own(name)
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let is_credentials =
            [password_credentials::CLASS, custom_credentials::CLASS].contains(&self.class());
        class.eq_ignore_ascii_case(self.class())
            || class.eq_ignore_ascii_case(BADGE_INTERFACE)
            || is_credentials && class.eq_ignore_ascii_case(CREDENTIALS_INTERFACE)
    }
}
