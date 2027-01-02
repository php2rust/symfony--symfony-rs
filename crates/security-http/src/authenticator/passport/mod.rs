//! Port of Symfony\Component\Security\Http\Authenticator\Passport\Passport.php
//! and SelfValidatingPassport.php: what an authenticator gives for a
//! request, the user badge, the credentials and other badges.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authenticator/Passport/Passport.php Authenticator/Passport/SelfValidatingPassport.php

pub mod badge;
pub mod credentials;
pub mod passport_object;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_security_core::exception::Error;
use symfony_security_core::user::UserRef;

use self::badge::{BadgeInterface, BadgeRef, UserBadge, downcast, user_badge};
use self::credentials::CredentialsInterface;

/// A passport. A `SelfValidatingPassport` is one without credentials
/// ([`Passport::self_validating`]).
#[derive(Debug, Clone, Default)]
pub struct Passport {
    user: Option<UserRef>,
    /// The badges by class, in the order they were added.
    badges: Vec<(String, BadgeRef)>,
    attributes: PhpArray,
    /// Whether it is a `SelfValidatingPassport`.
    self_validating: bool,
}

impl Passport {
    /// `new Passport($userBadge, $credentials, $badges)`.
    pub fn new(
        user_badge: UserBadge,
        credentials: impl CredentialsInterface,
        badges: Vec<BadgeRef>,
    ) -> Self {
        let mut passport = Self::default();
        passport.add_badge(Arc::new(user_badge), None);
        passport.add_badge(Arc::new(credentials), None);
        for badge in badges {
            passport.add_badge(badge, None);
        }
        passport
    }

    /// `new SelfValidatingPassport($userBadge, $badges)`.
    pub fn self_validating(user_badge: UserBadge, badges: Vec<BadgeRef>) -> Self {
        let mut passport = Self::empty(true);
        passport.add_badge(Arc::new(user_badge), None);
        for badge in badges {
            passport.add_badge(badge, None);
        }
        passport
    }

    /// A passport without badges, to which its constructor adds them.
    fn empty(self_validating: bool) -> Self {
        Self {
            self_validating,
            ..Self::default()
        }
    }

    /// `$passport instanceof SelfValidatingPassport`.
    pub const fn is_self_validating(&self) -> bool {
        self.self_validating
    }

    /// `getUser()`: the user badge's user, kept once loaded.
    ///
    /// # Errors
    ///
    /// `\LogicException` without a user badge, or what loading the user
    /// throws.
    pub fn get_user(&mut self) -> Result<UserRef, Error> {
        if let Some(user) = &self.user {
            return Ok(user.clone());
        }
        let Some(badge) = self.badge::<UserBadge>(user_badge::CLASS) else {
            return Err(Error::php(
                "LogicException",
                "Cannot get the Security user, no username or UserBadge configured for this passport.",
            ));
        };
        let user = badge.get_user()?;
        self.user = Some(user.clone());
        Ok(user)
    }

    /// `$user`: the user, when [`Self::get_user`] has loaded it.
    pub const fn loaded_user(&self) -> Option<&UserRef> {
        self.user.as_ref()
    }

    /// `addBadge($badge, $badgeFqcn)`: replaces a badge of the same class
    /// (or of `badge_fqcn`).
    pub fn add_badge(&mut self, badge: BadgeRef, badge_fqcn: Option<&str>) -> &mut Self {
        let fqcn = badge_fqcn.map_or_else(|| badge.class().to_owned(), str::to_owned);
        if let Some(slot) = self.badges.iter_mut().find(|(c, _)| *c == fqcn) {
            slot.1 = badge;
        } else {
            self.badges.push((fqcn, badge));
        }
        self
    }

    /// `hasBadge($badgeFqcn)`.
    pub fn has_badge(&self, badge_fqcn: &str) -> bool {
        self.badges.iter().any(|(c, _)| c == badge_fqcn)
    }

    /// `getBadge($badgeFqcn)`.
    pub fn get_badge(&self, badge_fqcn: &str) -> Option<&BadgeRef> {
        self.badges
            .iter()
            .find(|(c, _)| c == badge_fqcn)
            .map(|(_, b)| b)
    }

    /// `getBadge($badgeFqcn)` as the badge's own type.
    pub fn badge<T: BadgeInterface>(&self, badge_fqcn: &str) -> Option<Arc<T>> {
        self.get_badge(badge_fqcn).and_then(downcast::<T>)
    }

    /// `getBadges()`.
    pub fn get_badges(&self) -> &[(String, BadgeRef)] {
        &self.badges
    }

    /// `setAttribute($name, $value)`.
    pub fn set_attribute(&mut self, name: &str, value: Value) {
        self.attributes.insert(name, value);
    }

    /// `getAttribute($name, $default)`.
    pub fn get_attribute(&self, name: &str, default: Value) -> Value {
        match self.attributes.get(&Key::from(name)) {
            Some(Value::Null) | None => default,
            Some(value) => value.clone(),
        }
    }

    /// `getAttributes()`.
    pub fn get_attributes(&self) -> &PhpArray {
        &self.attributes
    }
}
