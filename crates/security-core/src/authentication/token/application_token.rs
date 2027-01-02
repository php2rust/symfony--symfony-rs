//! A token that is a PHP object: an object of an application's own class
//! that implements `TokenInterface`, whose methods the Security component
//! calls by name.
//!
//! The methods of [`TokenInterface`] that cannot fail have no place for an
//! exception of the object: they give an empty value then.
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use super::token_interface::{TOKEN_INTERFACE, TokenInterface, TokenRef};
use crate::exception::Error;
use crate::user::UserRef;
use crate::user::user_interface::{user_of, user_value};

/// An object that implements `TokenInterface`.
#[derive(Debug)]
pub struct ApplicationToken(Object);

impl ApplicationToken {
    /// The token that `object` is, when its class implements
    /// `TokenInterface`.
    #[must_use]
    pub fn of(object: &Object) -> Option<TokenRef> {
        object
            .instance_of(TOKEN_INTERFACE)
            .then(|| Arc::new(Self(Arc::clone(object))) as TokenRef)
    }

    /// The application's object behind `token`, when it is one.
    pub(super) fn object(token: &TokenRef) -> Option<Object> {
        let token: &dyn Any = token.as_ref();
        token
            .downcast_ref::<Self>()
            .map(|token| Arc::clone(&token.0))
    }

    /// The result of a method, or `None` if the class does not have it.
    fn optional(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Error>> {
        let called = self.0.call_method(method, arguments)?;
        Some(called.map_err(Error::thrown))
    }

    /// `$token->$method(...$arguments)`.
    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        self.optional(method, arguments).unwrap_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Err(Error::thrown(Thrown::new("Error", message, 0)))
        })
    }

    /// The value of a method that cannot fail.
    fn given(&self, method: &str) -> Value {
        self.call(method, &[]).unwrap_or_default()
    }

    fn text(&self, method: &str) -> String {
        let text = self.given(method).to_php_string();
        text.map_or_else(String::new, |text| text.to_string_lossy().into_owned())
    }

    fn array(&self, method: &str) -> PhpArray {
        self.given(method).as_array().cloned().unwrap_or_default()
    }
}

impl TokenInterface for ApplicationToken {
    fn to_string(&self) -> String {
        self.text("__toString")
    }

    fn get_user_identifier(&self) -> String {
        self.text("getUserIdentifier")
    }

    fn get_role_names(&self) -> Vec<String> {
        let names = self.array("getRoleNames");
        let names = names.values().filter_map(Value::to_php_string);
        names
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }

    fn get_user(&self) -> Option<UserRef> {
        user_of(&self.given("getUser"))
    }

    fn set_user(&self, user: UserRef) -> Result<(), Error> {
        self.call("setUser", &[user_value(&user)]).map(drop)
    }

    fn get_attributes(&self) -> PhpArray {
        self.array("getAttributes")
    }

    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error> {
        self.call("setAttributes", &[attributes.into()]).map(drop)
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.call("hasAttribute", &[name.into()])
            .is_ok_and(|has| has.is_truthy())
    }

    fn get_attribute(&self, name: &str) -> Result<Value, Error> {
        self.call("getAttribute", &[name.into()])
    }

    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error> {
        self.call("setAttribute", &[name.into(), value]).map(drop)
    }

    fn get_authentication_proofs(&self) -> Option<PhpArray> {
        let proofs = self.optional("getAuthenticationProofs", &[])?;
        Some(
            proofs
                .ok()
                .and_then(|proofs| proofs.as_array().cloned())
                .unwrap_or_default(),
        )
    }

    fn set_authentication_proofs(&self, proofs: PhpArray) -> Option<Result<(), Error>> {
        let set = self.optional("setAuthenticationProofs", &[proofs.into()])?;
        Some(set.map(drop))
    }

    fn serialize_data(&self) -> PhpArray {
        self.array("__serialize")
    }

    fn firewall_name(&self) -> Option<String> {
        let name = self.optional("getFirewallName", &[])?.ok()?;
        let name = name.to_php_string()?;
        Some(name.to_string_lossy().into_owned())
    }
}

impl PhpObject for ApplicationToken {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        self.0.magic_serialize()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.0.to_php_string()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.0.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }
}
