//! A passport and its badges as PHP values, for a listener that is a PHP
//! object: `$event->getPassport()->getBadge(UserBadge::class)`. An
//! application's own badge is a PHP object with `isResolved()`.
//!
//! Not there: `setUserLoader()` and `getUserLoader()` of the user badge, and
//! `getPasswordUpgrader()` of the password upgrade badge.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_security_core::user::user_interface::user_value;

use super::Passport;
use super::badge::{
    BadgeInterface, BadgeRef, CsrfTokenBadge, PasswordUpgradeBadge, RememberMeBadge, UserBadge,
    downcast,
};
use super::credentials::{PasswordCredentials, custom_credentials, password_credentials};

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
