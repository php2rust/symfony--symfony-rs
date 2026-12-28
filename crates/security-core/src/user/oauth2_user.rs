//! Port of Symfony\Component\Security\Core\User\OAuth2User.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/OAuth2User.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::claims::{self, Parameter, Type};
use super::user_interface::{UserInterface, UserRef};
use crate::exception::Error;

/// `OAuth2User::class`.
pub const OAUTH2_USER: &str = "Symfony\\Component\\Security\\Core\\User\\OAuth2User";

/// The constructor's parameters before `...$additionalClaims`: the
/// private `$roles`, then the public readonly standard claims
/// (RFC 7662, section 2.2).
const PARAMETERS: [Parameter; 12] = [
    Parameter {
        name: "roles",
        kind: Type::Array,
        default: claims::role_user,
    },
    p("scope", Type::String),
    p("clientId", Type::String),
    p("username", Type::String),
    p("tokenType", Type::String),
    p("exp", Type::Int),
    p("iat", Type::Int),
    p("nbf", Type::Int),
    p("sub", Type::String),
    // RFC 7662, section 2.2: "a service-specific string identifier or list
    // of string identifiers"
    p("aud", Type::StringOrArray),
    p("iss", Type::String),
    p("jti", Type::String),
];

/// A nullable parameter with a `null` default.
const fn p(name: &'static str, kind: Type) -> Parameter {
    Parameter {
        name,
        kind,
        default: claims::null,
    }
}

/// `class OAuth2User`: the user of the access-token workflow with an
/// `OAuth2` introspection endpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct OAuth2User {
    /// The declared parameters' values, in [`PARAMETERS`] order.
    values: Vec<Value>,
    /// `public readonly array $additionalClaims`.
    pub additional_claims: PhpArray,
}

impl OAuth2User {
    /// `new OAuth2User(...$arguments)`: int keys are positional
    /// arguments, string keys named ones; unknown names (e.g. `client_id`)
    /// are additional claims.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when neither "sub" nor "username" is
    /// given, and the `TypeError` or `Error` of a call PHP refuses.
    pub fn new(arguments: &PhpArray) -> Result<Self, Error> {
        let bound = claims::bind(OAUTH2_USER, &PARAMETERS, arguments)?;
        let empty = |value: &Value| claims::string(value).is_none_or(|s| s.is_empty());
        if empty(&bound.values[8]) && empty(&bound.values[3]) {
            return Err(Error::php(
                "InvalidArgumentException",
                "The claim \"sub\" or \"username\" must be provided.",
            ));
        }

        Ok(Self {
            values: bound.values,
            additional_claims: claims::additional_claims(OAUTH2_USER, bound.additional)?,
        })
    }

    /// The user, shared.
    pub fn into_ref(self) -> UserRef {
        std::sync::Arc::new(self)
    }

    /// A public readonly claim (`$user->scope`, `$user->exp`, ...).
    pub fn claim(&self, name: &str) -> Value {
        PARAMETERS[1..]
            .iter()
            .position(|parameter| parameter.name == name)
            .and_then(|index| self.values.get(index + 1))
            .cloned()
            .unwrap_or(Value::Null)
    }
}

impl UserInterface for OAuth2User {
    /// OIDC or OAuth specs don't have any "role" notion: the roles are the
    /// "roles" constructor argument.
    fn get_roles(&self) -> Vec<String> {
        claims::roles(&self.values[0])
    }

    /// `(string) ($this->sub ?? $this->username)`.
    fn get_user_identifier(&self) -> String {
        claims::string(&self.claim("sub"))
            .or_else(|| claims::string(&self.claim("username")))
            .unwrap_or_default()
    }
}

impl PhpObject for OAuth2User {
    fn class(&self) -> &str {
        OAUTH2_USER
    }

    /// `$additionalClaims`, the private `$roles`, then the public claims.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "additionalClaims",
            Value::Array(self.additional_claims.clone()),
        );
        properties.insert(
            format!("\0{OAUTH2_USER}\0roles").as_str(),
            self.values[0].clone(),
        );
        for (parameter, value) in PARAMETERS[1..].iter().zip(&self.values[1..]) {
            properties.insert(parameter.name, value.clone());
        }
        properties
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        if name == b"additionalClaims" {
            return Some(Value::Array(self.additional_claims.clone()));
        }
        let name = std::str::from_utf8(name).ok()?;
        PARAMETERS[1..]
            .iter()
            .any(|parameter| parameter.name == name)
            .then(|| self.claim(name))
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == super::user_interface::USER_INTERFACE
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "getRoles", "getUserIdentifier"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "getroles" => Some(Ok(self.values[0].clone())),
            "getuseridentifier" => Some(Ok(Value::from(self.get_user_identifier().as_str()))),
            _ => None,
        }
    }
}
