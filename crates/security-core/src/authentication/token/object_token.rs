//! A token that is a PHP object (a token class of an application) as a
//! security token ([`TokenInterface`]), whose methods are the object's.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

use super::token_interface::{TOKEN_INTERFACE, TokenInterface};
use crate::exception::Error;
use crate::user::UserRef;
use crate::user::user_interface::{user_of, user_value};

/// A token object.
pub struct ObjectToken(Object);

impl fmt::Debug for ObjectToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ObjectToken").field(&self.0.class()).finish()
    }
}

impl ObjectToken {
    /// The object as a token, when its class implements `TokenInterface`.
    pub(super) fn of(object: &Object) -> Option<Arc<Self>> {
        let is_token = object.instance_of(TOKEN_INTERFACE);
        is_token.then(|| Arc::new(Self(Arc::clone(object))))
    }

    /// `$token->$method(...$arguments)`; `None` without the method.
    fn try_call(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Error>> {
        let result = self.0.call_method(method, arguments)?;
        Some(result.map_err(Error::from))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Value, Error> {
        self.try_call(method, arguments).unwrap_or_else(|| {
            let message = format!("Call to undefined method {}::{method}()", self.0.class());
            Err(Error::php("Error", message))
        })
    }

    /// What a getter gives, `null` when it throws: the port's method has no
    /// error.
    fn read(&self, method: &str) -> Value {
        self.call(method, &[]).unwrap_or_default()
    }
}

fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

fn array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

impl PhpObject for ObjectToken {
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

impl TokenInterface for ObjectToken {
    fn object(&self) -> Option<Object> {
        Some(Arc::clone(&self.0))
    }

    fn to_string(&self) -> String {
        text(&self.read("__toString"))
    }

    fn get_user_identifier(&self) -> String {
        text(&self.read("getUserIdentifier"))
    }

    fn get_role_names(&self) -> Vec<String> {
        let names = array(self.read("getRoleNames"));
        names.values().map(text).collect()
    }

    fn get_user(&self) -> Option<UserRef> {
        user_of(&self.read("getUser"))
    }

    fn set_user(&self, user: UserRef) -> Result<(), Error> {
        self.call("setUser", &[user_value(&user)]).map(drop)
    }

    fn get_attributes(&self) -> PhpArray {
        array(self.read("getAttributes"))
    }

    fn set_attributes(&self, attributes: PhpArray) -> Result<(), Error> {
        self.call("setAttributes", &[attributes.into()]).map(drop)
    }

    fn has_attribute(&self, name: &str) -> bool {
        let has = self.call("hasAttribute", &[name.into()]);
        has.is_ok_and(|has| has.is_truthy())
    }

    fn get_attribute(&self, name: &str) -> Result<Value, Error> {
        self.call("getAttribute", &[name.into()])
    }

    fn set_attribute(&self, name: &str, value: Value) -> Result<(), Error> {
        self.call("setAttribute", &[name.into(), value]).map(drop)
    }

    fn get_authentication_proofs(&self) -> Option<PhpArray> {
        let proofs = self.try_call("getAuthenticationProofs", &[])?;
        Some(array(proofs.unwrap_or_default()))
    }

    fn set_authentication_proofs(&self, proofs: PhpArray) -> Option<Result<(), Error>> {
        let set = self.try_call("setAuthenticationProofs", &[proofs.into()])?;
        Some(set.map(drop))
    }

    fn serialize_data(&self) -> PhpArray {
        array(self.read("__serialize"))
    }

    fn firewall_name(&self) -> Option<String> {
        let name = self.try_call("getFirewallName", &[])?;
        name.ok().as_ref().map(text)
    }
}
