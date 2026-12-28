//! Port of the fixtures `Tests/Fixtures/CustomUser.php`,
//! `Tests/Fixtures/NullUserToken.php` and
//! `Tests/Authenticator/Fixtures/PasswordUpgraderProvider.php`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::{Classes, TryConstructor};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};
use php2rs_rustfony_security_http::firewall::context_listener::crc32c_hex;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::abstract_token::{ABSTRACT_TOKEN, AbstractToken};
use symfony_security_core::authentication::token::token_interface::{
    TOKEN_INTERFACE, register_token_class,
};
use symfony_security_core::authentication::token::{TokenInterface, TokenRef};
use symfony_security_core::php::parent_user;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::password_upgrader_interface::PasswordUpgraderInterface;
use symfony_security_core::user::user_interface::{
    LegacyPasswordAuthenticatedUserInterface, PASSWORD_AUTHENTICATED_USER_INTERFACE,
    PasswordAuthenticatedUserInterface, USER_INTERFACE, UserInterface, UserRef,
    register_user_class,
};
use symfony_security_core::user::user_provider_interface::UserProviderInterface;

/// `CustomUser::class`.
pub const CUSTOM_USER: &str = "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\CustomUser";

/// `final class CustomUser implements UserInterface,
/// PasswordAuthenticatedUserInterface`.
#[derive(Debug, Clone)]
pub struct CustomUser {
    pub username: String,
    pub roles: Vec<String>,
    pub password: Option<String>,
    pub hash_password: Option<bool>,
}

impl CustomUser {
    /// `new CustomUser($username, $roles, $password, $hashPassword)`.
    pub fn new_ref(
        username: &str,
        roles: &[&str],
        password: Option<&str>,
        hash_password: Option<bool>,
    ) -> UserRef {
        register_user_class::<Self>();
        Arc::new(Self {
            username: username.to_owned(),
            roles: roles.iter().map(|r| (*r).to_owned()).collect(),
            password: password.map(str::to_owned),
            hash_password,
        })
    }
}

impl PhpObject for CustomUser {
    fn class(&self) -> &str {
        CUSTOM_USER
    }

    fn properties(&self) -> PhpArray {
        let private = |name: &str| format!("\0{CUSTOM_USER}\0{name}");
        let mut properties = PhpArray::new();
        properties.insert(
            private("username").as_str(),
            Value::from(self.username.as_str()),
        );
        properties.insert(
            private("roles").as_str(),
            Value::Array(PhpArray::list(
                self.roles.iter().map(|r| Value::from(r.as_str())),
            )),
        );
        // `__serialize()`: hashes the password with crc32c, or drops it.
        match self.hash_password {
            Some(true) => properties.insert(
                private("password").as_str(),
                Value::from(crc32c_hex(self.password.as_deref().unwrap_or("").as_bytes()).as_str()),
            ),
            Some(false) => {}
            None => properties.insert(
                private("password").as_str(),
                self.password.as_deref().map_or(Value::Null, Value::from),
            ),
        }
        properties.insert(
            private("hashPassword").as_str(),
            self.hash_password.map_or(Value::Null, Value::Bool),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CUSTOM_USER,
            USER_INTERFACE,
            PASSWORD_AUTHENTICATED_USER_INTERFACE,
        ]
        .contains(&class)
    }
}

/// A private property's key in `(array) $this`.
fn private(name: &str) -> String {
    format!("\0{CUSTOM_USER}\0{name}")
}

/// Lets `unserialize()` create `CustomUser`s (no `__unserialize()`: the
/// properties are set; a left-out password stays unset, so `null`).
pub fn allow_custom_user(classes: &mut Classes) {
    let constructor: TryConstructor = Arc::new(|data: PhpArray| {
        let get = |name: &str| data.get(&Key::from(private(name).as_str())).cloned();
        let string = |value: Option<Value>| match value {
            Some(Value::String(s)) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
            _ => None,
        };
        let roles = match get("roles") {
            Some(Value::Array(roles)) => roles
                .iter()
                .filter_map(|(_, role)| string(Some(role.clone())))
                .collect(),
            _ => Vec::new(),
        };
        let user = CustomUser {
            username: string(get("username")).unwrap_or_default(),
            roles,
            password: string(get("password")),
            hash_password: match get("hashPassword") {
                Some(Value::Bool(b)) => Some(b),
                _ => None,
            },
        };
        Ok(Arc::new(user) as Object)
    });
    classes.allow_with_try(CUSTOM_USER, constructor);
}

impl UserInterface for CustomUser {
    fn get_roles(&self) -> Vec<String> {
        self.roles.clone()
    }

    fn get_user_identifier(&self) -> String {
        self.username.clone()
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for CustomUser {
    fn get_password(&self) -> Option<String> {
        self.password.clone()
    }
}

/// A `LegacyPasswordAuthenticatedUserInterface`.
#[derive(Debug)]
pub struct SaltedUser {
    pub password: String,
    pub salt: &'static str,
}

impl PhpObject for SaltedUser {
    fn class(&self) -> &'static str {
        "SaltedUser"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl UserInterface for SaltedUser {
    fn get_roles(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_user_identifier(&self) -> String {
        "salted".to_owned()
    }

    fn as_password_authenticated(&self) -> Option<&dyn PasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl PasswordAuthenticatedUserInterface for SaltedUser {
    fn get_password(&self) -> Option<String> {
        Some(self.password.clone())
    }

    fn as_legacy(&self) -> Option<&dyn LegacyPasswordAuthenticatedUserInterface> {
        Some(self)
    }
}

impl LegacyPasswordAuthenticatedUserInterface for SaltedUser {
    fn get_salt(&self) -> Option<String> {
        Some(self.salt.to_owned())
    }
}

/// `class PasswordUpgraderProvider extends InMemoryUserProvider implements
/// PasswordUpgraderInterface`.
pub struct PasswordUpgraderProvider(pub InMemoryUserProvider);

impl UserProviderInterface for PasswordUpgraderProvider {
    fn refresh_user(&self, user: &UserRef) -> Result<UserRef, Error> {
        self.0.refresh_user(user)
    }

    fn supports_class(&self, class: &str) -> bool {
        self.0.supports_class(class)
    }

    fn load_user_by_identifier(&self, identifier: &str) -> Result<UserRef, Error> {
        self.0.load_user_by_identifier(identifier)
    }

    fn as_password_upgrader(&self) -> Option<&dyn PasswordUpgraderInterface> {
        Some(self)
    }
}

impl PasswordUpgraderInterface for PasswordUpgraderProvider {
    fn upgrade_password(&self, _user: &UserRef, _new_hashed_password: &str) -> Result<(), Error> {
        Ok(())
    }
}

/// `DummyAuthenticator::class`.
pub const DUMMY_AUTHENTICATOR: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\DummyAuthenticator";

/// `class DummyAuthenticator implements AuthenticatorInterface`
/// (`Tests/Fixtures/DummyAuthenticator.php`): lazy, and the methods with
/// an empty body fail as PHP's missing return values do.
pub struct DummyAuthenticator;

impl DummyAuthenticator {
    /// `new DummyAuthenticator()`, shared.
    pub fn shared() -> Arc<dyn php2rs_rustfony_security_http::authentication::AuthenticatorInterface>
    {
        Arc::new(Self)
    }

    fn no_return(method: &str, class: &str) -> symfony_http_kernel::exception::Throwable {
        symfony_http_kernel::exception::PhpException::new(
            symfony_http_kernel::exception::PhpClass::TypeError,
            format!("{DUMMY_AUTHENTICATOR}::{method}(): Return value must be of type {class}, none returned"),
        )
        .throwable()
    }
}

impl php2rs_rustfony_security_http::authentication::AuthenticatorInterface for DummyAuthenticator {
    fn class(&self) -> &str {
        DUMMY_AUTHENTICATOR
    }

    fn supports(
        &self,
        _request: &symfony_http_foundation::request_stack::RequestHandle,
    ) -> Result<Option<bool>, symfony_http_kernel::exception::Throwable> {
        Ok(None)
    }

    fn authenticate(
        &self,
        _request: &symfony_http_foundation::request_stack::RequestHandle,
    ) -> Result<
        php2rs_rustfony_security_http::authenticator::passport::Passport,
        symfony_http_kernel::exception::Throwable,
    > {
        Err(Self::no_return("authenticate", "Passport"))
    }

    fn create_token(
        &self,
        _passport: &mut php2rs_rustfony_security_http::authenticator::passport::Passport,
        _firewall_name: &str,
    ) -> Result<
        symfony_security_core::authentication::token::TokenRef,
        symfony_http_kernel::exception::Throwable,
    > {
        Err(Self::no_return("createToken", "TokenInterface"))
    }

    fn on_authentication_success(
        &self,
        _request: &symfony_http_foundation::request_stack::RequestHandle,
        _token: &symfony_security_core::authentication::token::TokenRef,
        _firewall_name: &str,
    ) -> Result<
        Option<symfony_http_kernel::controller::ResponseHandle>,
        symfony_http_kernel::exception::Throwable,
    > {
        Ok(None)
    }

    fn on_authentication_failure(
        &self,
        _request: &symfony_http_foundation::request_stack::RequestHandle,
        _exception: &Error,
    ) -> Result<
        Option<symfony_http_kernel::controller::ResponseHandle>,
        symfony_http_kernel::exception::Throwable,
    > {
        Ok(None)
    }
}

/// `Tests/Authenticator/InMemoryAccessTokenHandler.php`: the badges of
/// known access tokens (kept as their user identifiers: a badge is made
/// at each call).
#[derive(Debug, Default)]
pub struct InMemoryAccessTokenHandler {
    access_tokens: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
}

impl InMemoryAccessTokenHandler {
    /// `add($accessToken, new UserBadge($userIdentifier))`.
    pub fn add(&self, access_token: &str, user_identifier: &str) -> &Self {
        self.access_tokens
            .lock()
            .unwrap()
            .insert(access_token.to_owned(), user_identifier.to_owned());
        self
    }
}

impl php2rs_rustfony_security_http::access_token::AccessTokenHandlerInterface
    for InMemoryAccessTokenHandler
{
    fn get_user_badge_from(
        &self,
        access_token: &str,
    ) -> Result<php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge, Error>
    {
        let Some(user_identifier) = self
            .access_tokens
            .lock()
            .unwrap()
            .get(access_token)
            .cloned()
        else {
            return Err(Error::new(
                symfony_security_core::exception::Class::BadCredentials,
                "Invalid access token or invalid user.",
            ));
        };

        php2rs_rustfony_security_http::authenticator::passport::badge::UserBadge::new(
            &user_identifier,
            None,
            None,
            None,
        )
    }
}

/// `NullUserToken::class`.
pub const NULL_USER_TOKEN: &str =
    "Symfony\\Component\\Security\\Http\\Tests\\Fixtures\\NullUserToken";

/// `class NullUserToken extends AbstractToken`: `getUser()` returns
/// `null` (an override, so the token implements [`TokenInterface`] over
/// the abstract class's state itself).
#[derive(Debug, Default)]
pub struct NullUserToken {
    base: AbstractToken,
}

impl NullUserToken {
    /// `new NullUserToken()`.
    pub fn new_ref() -> TokenRef {
        register_token_class::<Self>();
        Arc::new(Self::default())
    }
}

impl TokenInterface for NullUserToken {
    fn to_string(&self) -> String {
        self.base.to_string(NULL_USER_TOKEN)
    }

    fn get_user_identifier(&self) -> String {
        self.base.get_user_identifier()
    }

    fn get_role_names(&self) -> Vec<String> {
        self.base.get_role_names()
    }

    fn get_user(&self) -> Option<UserRef> {
        None
    }

    fn set_user(&self, user: UserRef) -> Result<(), Error> {
        self.base.set_user(user);
        Ok(())
    }

    fn get_attributes(&self) -> PhpArray {
        self.base.get_attributes()
    }

    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error> {
        self.base.set_attributes(attributes);
        Ok(())
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.base.has_attribute(name)
    }

    fn get_attribute(&self, name: &str) -> Result<Value, Error> {
        self.base.get_attribute(name)
    }

    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error> {
        self.base.set_attribute(name, value);
        Ok(())
    }

    fn serialize_data(&self) -> PhpArray {
        self.base.serialize_data()
    }
}

impl PhpObject for NullUserToken {
    fn class(&self) -> &str {
        NULL_USER_TOKEN
    }

    fn properties(&self) -> PhpArray {
        self.base.serialize_data()
    }

    fn instance_of(&self, class: &str) -> bool {
        [NULL_USER_TOKEN, ABSTRACT_TOKEN, TOKEN_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }
}

/// Lets `unserialize()` create `NullUserToken`s
/// (`AbstractToken::__unserialize()`).
pub fn allow_null_user_token(classes: &mut Classes) {
    let constructor: TryConstructor = Arc::new(|data: PhpArray| {
        register_token_class::<NullUserToken>();
        let token = NullUserToken::default();
        token
            .base
            .unserialize_data(&data, parent_user(&data))
            .map_err(|e| e.to_thrown())?;
        Ok(Arc::new(token) as Object)
    });
    classes.allow_with_try(NULL_USER_TOKEN, constructor);
}
