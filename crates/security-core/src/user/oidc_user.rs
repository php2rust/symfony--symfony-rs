//! Port of Symfony\Component\Security\Core\User\OidcUser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core User/OidcUser.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::claims::{self, Parameter, Type};
use super::user_interface::{UserInterface, UserRef};
use crate::exception::Error;

/// `OidcUser::class`.
pub const OIDC_USER: &str = "Symfony\\Component\\Security\\Core\\User\\OidcUser";

/// The constructor's parameters before `...$additionalClaims`, with the
/// getter of each claim.
const PARAMETERS: [(Parameter, Option<&str>); 22] = [
    (p("userIdentifier", Type::String), None),
    (
        Parameter {
            name: "roles",
            kind: Type::Array,
            default: claims::role_user,
        },
        Some("getRoles"),
    ),
    (p("sub", Type::String), Some("getSub")),
    (p("name", Type::String), Some("getName")),
    (p("givenName", Type::String), Some("getGivenName")),
    (p("familyName", Type::String), Some("getFamilyName")),
    (p("middleName", Type::String), Some("getMiddleName")),
    (p("nickname", Type::String), Some("getNickname")),
    (
        p("preferredUsername", Type::String),
        Some("getPreferredUsername"),
    ),
    (p("profile", Type::String), Some("getProfile")),
    (p("picture", Type::String), Some("getPicture")),
    (p("website", Type::String), Some("getWebsite")),
    (p("email", Type::String), Some("getEmail")),
    (p("emailVerified", Type::Bool), Some("getEmailVerified")),
    (p("gender", Type::String), Some("getGender")),
    (p("birthdate", Type::String), Some("getBirthdate")),
    (p("zoneinfo", Type::String), Some("getZoneinfo")),
    (p("locale", Type::String), Some("getLocale")),
    (p("phoneNumber", Type::String), Some("getPhoneNumber")),
    (
        p("phoneNumberVerified", Type::Bool),
        Some("getphoneNumberVerified"),
    ),
    (p("address", Type::NullableArray), Some("getAddress")),
    (p("updatedAt", Type::Date), Some("getUpdatedAt")),
];

/// A nullable parameter with a `null` default.
const fn p(name: &'static str, kind: Type) -> Parameter {
    Parameter {
        name,
        kind,
        default: claims::null,
    }
}

/// `class OidcUser`: the user of the access-token workflow with an OIDC
/// server; the standard claims, then the additional ones.
#[derive(Debug, Clone, PartialEq)]
pub struct OidcUser {
    /// The declared parameters' values, in [`PARAMETERS`] order.
    values: Vec<Value>,
    additional_claims: PhpArray,
}

impl OidcUser {
    /// `new OidcUser(...$arguments)`: int keys are positional arguments,
    /// string keys named ones; unknown names are additional claims.
    ///
    /// # Errors
    ///
    /// `\InvalidArgumentException` when the "sub" claim is empty, and the
    /// `TypeError` or `Error` of a call PHP refuses.
    pub fn new(arguments: &PhpArray) -> Result<Self, Error> {
        let parameters: Vec<Parameter> =
            PARAMETERS.iter().map(|(parameter, _)| *parameter).collect();
        let bound = claims::bind(OIDC_USER, &parameters, arguments)?;
        if matches!(&bound.values[2], Value::Null)
            || claims::string(&bound.values[2]).is_some_and(|sub| sub.is_empty())
        {
            return Err(Error::php(
                "InvalidArgumentException",
                "The \"sub\" claim cannot be empty.",
            ));
        }

        Ok(Self {
            values: bound.values,
            additional_claims: claims::additional_claims(OIDC_USER, bound.additional)?,
        })
    }

    /// `OidcUser::fromClaims($claims)`: a user from the claims that an OIDC
    /// provider returned.
    ///
    /// The camel-cased claim names are the constructor's arguments, and the
    /// ones that match no argument become additional claims. Every claim is
    /// mapped this way, so a "roles" claim does grant the roles it holds:
    /// only pass claims you decided to trust. A claim whose value does not
    /// match the type of its argument is ignored.
    ///
    /// # Errors
    ///
    /// Those of [`OidcUser::new`].
    #[cfg(feature = "string")]
    pub fn from_claims(claims: &PhpArray) -> Result<Self, Error> {
        Self::new(&claims::from_oidc(claims))
    }

    /// The user, shared.
    pub fn into_ref(self) -> UserRef {
        std::sync::Arc::new(self)
    }

    /// The value of a declared parameter.
    fn value(&self, name: &str) -> &Value {
        PARAMETERS
            .iter()
            .position(|(parameter, _)| parameter.name == name)
            .and_then(|index| self.values.get(index))
            .unwrap_or(&Value::Null)
    }

    /// `getSub()`.
    pub fn get_sub(&self) -> Option<String> {
        claims::string(self.value("sub"))
    }

    /// `getEmail()`.
    pub fn get_email(&self) -> Option<String> {
        claims::string(self.value("email"))
    }

    /// The claim a getter returns (`getName()`, `getAddress()`, ...).
    pub fn claim(&self, name: &str) -> Value {
        self.value(name).clone()
    }

    /// `getAdditionalClaims()`.
    pub const fn get_additional_claims(&self) -> &PhpArray {
        &self.additional_claims
    }
}

impl UserInterface for OidcUser {
    /// OIDC or OAuth specs don't have any "role" notion: the roles are the
    /// "roles" constructor argument.
    fn get_roles(&self) -> Vec<String> {
        claims::roles(self.value("roles"))
    }

    /// `(string) ($this->userIdentifier ?? $this->getSub())`.
    fn get_user_identifier(&self) -> String {
        claims::string(self.value("userIdentifier"))
            .or_else(|| self.get_sub())
            .unwrap_or_default()
    }
}

impl PhpObject for OidcUser {
    fn class(&self) -> &str {
        OIDC_USER
    }

    /// The private properties: `$additionalClaims`, then the promoted
    /// ones.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        let private = |name: &str| format!("\0{OIDC_USER}\0{name}");
        properties.insert(
            private("additionalClaims").as_str(),
            Value::Array(self.additional_claims.clone()),
        );
        for ((parameter, _), value) in PARAMETERS.iter().zip(&self.values) {
            properties.insert(private(parameter.name).as_str(), value.clone());
        }
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == super::user_interface::USER_INTERFACE
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["__construct".to_owned(), "getUserIdentifier".to_owned()];
        methods.extend(
            PARAMETERS
                .iter()
                .filter_map(|(_, getter)| getter.map(str::to_owned)),
        );
        methods.push("getAdditionalClaims".to_owned());
        methods
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getUserIdentifier") {
            return Some(Ok(Value::from(self.get_user_identifier().as_str())));
        }
        if name.eq_ignore_ascii_case("getAdditionalClaims") {
            return Some(Ok(Value::Array(self.additional_claims.clone())));
        }
        let index = PARAMETERS.iter().position(|(_, getter)| {
            getter.is_some_and(|getter| getter.eq_ignore_ascii_case(name))
        })?;
        Some(Ok(self.values[index].clone()))
    }
}
