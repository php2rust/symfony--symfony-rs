//! Port of Symfony\Component\Security\Core\Authentication\Token\AbstractToken.php.
//!
//! A token class embeds an [`AbstractToken`] and implements
//! [`AbstractTokenSubclass`]: [`TokenInterface`] then comes from the
//! abstract class, as `extends AbstractToken` gives it in PHP.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/Token/AbstractToken.php

use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};

use super::token_interface::TokenInterface;
use crate::exception::Error;
use crate::user::user_interface::user_value;
use crate::user::{InMemoryUser, UserRef};

/// `AbstractToken::class`.
pub const ABSTRACT_TOKEN: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\AbstractToken";

/// `AbstractToken::AUTH_PROOFS_ATTRIBUTE`.
const AUTH_PROOFS_ATTRIBUTE: &str = "auth_proofs";

#[derive(Debug, Default)]
struct State {
    user: Option<UserRef>,
    role_names: Option<Vec<String>>,
    attributes: PhpArray,
}

/// The state of `abstract class AbstractToken`.
#[derive(Debug, Default)]
pub struct AbstractToken {
    state: Mutex<State>,
}

impl AbstractToken {
    /// `parent::__construct($roles)`.
    pub fn new(roles: Vec<String>) -> Self {
        Self {
            state: Mutex::new(State {
                user: None,
                role_names: Some(roles),
                attributes: PhpArray::new(),
            }),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getRoleNames()`.
    pub fn get_role_names(&self) -> Vec<String> {
        let mut state = self.state();
        if state.role_names.is_none() {
            let roles = state
                .user
                .as_ref()
                .map_or_else(Vec::new, |user| user.get_roles());
            state.role_names = Some(roles);
        }
        state.role_names.clone().unwrap_or_default()
    }

    /// `getUserIdentifier()`.
    pub fn get_user_identifier(&self) -> String {
        let user = self.get_user();
        user.map_or_else(String::new, |user| user.get_user_identifier())
    }

    /// `getUser()`.
    pub fn get_user(&self) -> Option<UserRef> {
        self.state().user.clone()
    }

    /// `setUser($user)`.
    pub fn set_user(&self, user: UserRef) {
        self.state().user = Some(user);
    }

    /// `__serialize()`: `[$user, true, null, $attributes, $roleNames]`.
    pub fn serialize_data(&self) -> PhpArray {
        let role_names = self.get_role_names();
        let state = self.state();
        PhpArray::list([
            state.user.as_ref().map_or(Value::Null, user_value),
            Value::Bool(true),
            Value::Null,
            Value::Array(state.attributes.clone()),
            Value::Array(PhpArray::list(
                role_names.iter().map(|r| Value::from(r.as_str())),
            )),
        ])
    }

    /// `__unserialize($data)`: the user is the value [`crate::php`]
    /// unserialized (a user name string gives a disabled `InMemoryUser`).
    pub fn unserialize_data(&self, data: &PhpArray, user: Option<UserRef>) -> Result<(), Error> {
        let mut state = self.state();
        state.attributes = match data.get(&Key::Int(3)) {
            Some(Value::Array(attributes)) => attributes.clone(),
            _ => PhpArray::new(),
        };
        if let Some(Value::Array(roles)) = data.get(&Key::Int(4)) {
            state.role_names = Some(
                roles
                    .values()
                    .map(|role| {
                        php2rs_compatibility_tools::value::ops::to_string(role)
                            .map_or_else(|_| String::new(), |r| r.to_string_lossy().into_owned())
                    })
                    .collect(),
            );
        }
        state.user = match (data.get(&Key::Int(0)), user) {
            (Some(Value::String(name)), _) => Some(
                InMemoryUser::new(
                    Some(&name.to_string_lossy()),
                    Some(""),
                    state.role_names.clone().unwrap_or_default(),
                    false,
                )?
                .into_ref(),
            ),
            (_, user) => user,
        };
        Ok(())
    }

    /// `getAttributes()`.
    pub fn get_attributes(&self) -> PhpArray {
        self.state().attributes.clone()
    }

    /// `setAttributes($attributes)`.
    pub fn set_attributes(&self, attributes: PhpArray) {
        self.state().attributes = attributes;
    }

    /// `hasAttribute($name)`.
    pub fn has_attribute(&self, name: &str) -> bool {
        self.state().attributes.get(&Key::from(name)).is_some()
    }

    /// `getAttribute($name)`.
    pub fn get_attribute(&self, name: &str) -> Result<Value, Error> {
        self.state()
            .attributes
            .get(&Key::from(name))
            .cloned()
            .ok_or_else(|| {
                Error::php(
                    "InvalidArgumentException",
                    format!("This token has no \"{name}\" attribute."),
                )
            })
    }

    /// `setAttribute($name, $value)`.
    pub fn set_attribute(&self, name: &str, value: Value) {
        self.state().attributes.insert(name, value);
    }

    /// `getAuthenticationProofs()`.
    pub fn get_authentication_proofs(&self) -> PhpArray {
        match self
            .state()
            .attributes
            .get(&Key::from(AUTH_PROOFS_ATTRIBUTE))
        {
            Some(Value::Array(proofs)) => proofs.clone(),
            _ => PhpArray::new(),
        }
    }

    /// `setAuthenticationProofs($proofs)`.
    pub fn set_authentication_proofs(&self, proofs: PhpArray) {
        self.set_attribute(AUTH_PROOFS_ATTRIBUTE, Value::Array(proofs));
    }

    /// `__toString()` for the class `$class`.
    pub fn to_string(&self, class: &str) -> String {
        let class = class.rsplit('\\').next().unwrap_or(class);
        format!(
            "{class}(user=\"{}\", roles=\"{}\")",
            self.get_user_identifier(),
            self.get_role_names().join(", ")
        )
    }
}

/// A class that `extends AbstractToken`.
pub trait AbstractTokenSubclass: PhpObject {
    /// The abstract class's state.
    fn abstract_token(&self) -> &AbstractToken;

    /// `__serialize()`; the abstract class's own by default.
    fn serialize_data(&self) -> PhpArray {
        self.abstract_token().serialize_data()
    }

    /// `getFirewallName()` of a class that has one.
    fn firewall_name(&self) -> Option<String> {
        None
    }
}

impl<T: AbstractTokenSubclass> TokenInterface for T {
    fn to_string(&self) -> String {
        self.abstract_token().to_string(self.class())
    }

    fn get_user_identifier(&self) -> String {
        self.abstract_token().get_user_identifier()
    }

    fn get_role_names(&self) -> Vec<String> {
        self.abstract_token().get_role_names()
    }

    fn get_user(&self) -> Option<UserRef> {
        self.abstract_token().get_user()
    }

    fn set_user(&self, user: UserRef) -> Result<(), Error> {
        self.abstract_token().set_user(user);
        Ok(())
    }

    fn get_attributes(&self) -> PhpArray {
        self.abstract_token().get_attributes()
    }

    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error> {
        self.abstract_token().set_attributes(attributes);
        Ok(())
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.abstract_token().has_attribute(name)
    }

    fn get_attribute(&self, name: &str) -> Result<Value, Error> {
        self.abstract_token().get_attribute(name)
    }

    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error> {
        self.abstract_token().set_attribute(name, value);
        Ok(())
    }

    fn get_authentication_proofs(&self) -> Option<PhpArray> {
        Some(self.abstract_token().get_authentication_proofs())
    }

    fn set_authentication_proofs(&self, proofs: PhpArray) -> Option<Result<(), Error>> {
        self.abstract_token().set_authentication_proofs(proofs);
        Some(Ok(()))
    }

    fn serialize_data(&self) -> PhpArray {
        AbstractTokenSubclass::serialize_data(self)
    }

    fn firewall_name(&self) -> Option<String> {
        AbstractTokenSubclass::firewall_name(self)
    }
}

/// The methods of a token class that PHP code calls
/// (`PhpObject::call_method()` of the token classes).
pub fn call_token_method(
    token: &dyn TokenInterface,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
    let string_argument = |index: usize| {
        arguments.get(index).map_or_else(String::new, |value| {
            php2rs_compatibility_tools::value::ops::to_string(value)
                .map_or_else(|_| String::new(), |v| v.to_string_lossy().into_owned())
        })
    };
    let result = match name.to_ascii_lowercase().as_str() {
        "__tostring" => Ok(Value::from(token.to_string())),
        "getuseridentifier" => Ok(Value::from(token.get_user_identifier())),
        "getrolenames" => Ok(Value::Array(PhpArray::list(
            token
                .get_role_names()
                .iter()
                .map(|r| Value::from(r.as_str())),
        ))),
        "getuser" => Ok(token.get_user().as_ref().map_or(Value::Null, user_value)),
        "getattributes" => Ok(Value::Array(token.get_attributes())),
        "hasattribute" => Ok(Value::Bool(token.has_attribute(&string_argument(0)))),
        "getattribute" => token.get_attribute(&string_argument(0)),
        "setattribute" => token
            .set_attribute(
                &string_argument(0),
                arguments.get(1).cloned().unwrap_or_default(),
            )
            .map(|()| Value::Null),
        "getauthenticationproofs" => {
            return token
                .get_authentication_proofs()
                .map(|proofs| Ok(Value::Array(proofs)));
        }
        "setauthenticationproofs" => {
            let proofs = match arguments.first() {
                Some(Value::Array(proofs)) => proofs.clone(),
                _ => PhpArray::new(),
            };
            return token
                .set_authentication_proofs(proofs)
                .map(|result| result.map(|()| Value::Null).map_err(|e| e.to_thrown()));
        }
        "getfirewallname" => return token.firewall_name().map(|name| Ok(Value::from(name))),
        "__serialize" => Ok(Value::Array(token.serialize_data())),
        _ => return None,
    };
    Some(result.map_err(|e| e.to_thrown()))
}

/// The method names [`call_token_method`] answers.
pub fn token_methods(firewall: bool) -> Vec<String> {
    let mut methods = vec![
        "__toString",
        "getUserIdentifier",
        "getRoleNames",
        "getUser",
        "setUser",
        "getAttributes",
        "setAttributes",
        "hasAttribute",
        "getAttribute",
        "setAttribute",
        "getAuthenticationProofs",
        "setAuthenticationProofs",
        "__serialize",
        "__unserialize",
    ];
    if firewall {
        methods.push("getFirewallName");
    }
    methods.into_iter().map(str::to_owned).collect()
}
